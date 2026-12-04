// SPDX-License-Identifier: Apache-2.0
//! The pre-resolved image of a library file (ADR 0024; step 1a.11): what loading the libraries
//! would otherwise compute. That is the file's lowered fragment, the resolution of each of its
//! name ends, and its overlay of implied relationships (ADR 0022).
//!
//! A [`SourceFile`] that carries a [`Loaded`] image is not parsed: [`lowered`](crate::lowered),
//! [`resolve_end`](crate::resolve_end) and [`overlay`](crate::overlay) answer from the image, and
//! every other query is computed from those, as for any file. A reference to an element of another
//! file is the position of that file among the image's files and the element's index, so an image
//! can be loaded into any database (the `sysml-libraries` crate writes and loads them).

use std::collections::HashMap;
use std::sync::Arc;
use sysml_model::{Endpoint, Slot};

use crate::lower::Lowered;
use crate::materialize::{Overlay, OverlayImage};
use crate::resolve::{Entry, Global, Project, SourceFile, Visibility};

/// A reference to an element: the position of its file among the image's files, and its index.
pub type At = (u32, u32);

/// The image of one file, as the snapshot holds it.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct FileImage {
    /// The lowered fragment, its spans included.
    pub lowered: Lowered,
    /// The resolution of each name end: the relationship, whether the end is a source, its
    /// position, and the membership the name resolves to, if any (KerML 8.2.3.5).
    pub ends: Vec<(u32, bool, u32, Option<EntryImage>)>,
    /// The overlay.
    pub overlay: OverlayImage,
    /// The number of the snapshot's first files it was resolved among, which its references lead
    /// into: the image answers in a project that holds them all (ADR 0024). The KerML libraries
    /// are resolved among themselves, so a KerML project needs none of the SysML ones.
    pub scope: u32,
}

/// A membership entry, as the snapshot holds it.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct EntryImage {
    /// The member name.
    pub name: Option<String>,
    /// The member short name.
    pub short_name: Option<String>,
    /// The membership.
    pub membership: At,
    /// The member element, if the membership owns it.
    pub owned_element: Option<At>,
    /// The membership's visibility.
    pub visibility: Visibility,
    /// Whether a nearer name hides it.
    pub hidden: bool,
}

/// An image loaded into a database, with its references mapped to the database's files.
pub struct Loaded {
    /// The text the image was made from: the image stands for the file only while it has it.
    text: String,
    /// The files of the snapshot within its scope, which its references lead to.
    files: Arc<[SourceFile]>,
    pub(crate) lowered: Arc<Lowered>,
    ends: HashMap<(u32, bool, u32), Option<Entry>>,
    pub(crate) overlay: Overlay,
}

impl Loaded {
    /// The resolution of a name end of the file.
    pub(crate) fn end(&self, rel: u32, slot: Slot, position: u32) -> Option<Entry> {
        self.ends
            .get(&(rel, slot == Slot::Source, position))
            .cloned()
            .flatten()
    }
}

/// The file's image, if it has one and its text is still the one the image was made from; an
/// edited library file is parsed and lowered from its text like any other (ADR 0024). Lowering
/// reads one file only, so this is what [`lowered`](crate::lowered) needs.
#[salsa::tracked(returns(ref), no_eq)]
pub(crate) fn current(db: &dyn salsa::Database, file: SourceFile) -> Option<Arc<Loaded>> {
    file.image(db)
        .as_ref()
        .filter(|i| i.text == *file.text(db))
        .cloned()
}

/// The file's image, if it may answer for resolution and the overlay in `project`: every file of
/// its snapshot still has its own text, since its references lead into them, and `project` holds
/// them all, since the image resolved names among them (ADR 0024). Otherwise the file is resolved
/// from its text, as in any project.
#[salsa::tracked(returns(ref), no_eq)]
pub(crate) fn resolving(
    db: &dyn salsa::Database,
    project: Project,
    file: SourceFile,
) -> Option<Arc<Loaded>> {
    let image = current(db, file).as_ref()?;
    let members: std::collections::HashSet<&SourceFile> = project.files(db).iter().collect();
    image
        .files
        .iter()
        .all(|f| members.contains(f) && current(db, *f).is_some())
        .then(|| image.clone())
}

impl std::fmt::Debug for Loaded {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Loaded")
    }
}

/// The image of each file of a project, in the project's order, from its queries, each resolved
/// among all the project's files (its scope). Every file a reference leads to must be one of the
/// project's.
///
/// # Panics
///
/// If a file has lowering diagnostics: the image does not hold them, so a file loaded from it
/// would not report them (ADR 0024). The standard libraries have none.
pub fn build(db: &dyn salsa::Database, project: Project) -> Vec<FileImage> {
    let files = project.files(db).clone();
    let position: HashMap<SourceFile, u32> = files
        .iter()
        .enumerate()
        .map(|(i, f)| (*f, i as u32))
        .collect();
    let at = |g: Global| (position[&g.file], g.index);
    let scope = files.len() as u32;
    files
        .iter()
        .map(|f| {
            let s = crate::resolve::structure(db, *f);
            let g = s.graph();
            let mut ends = Vec::new();
            for e in g.elements() {
                for (source, list) in [(true, g.source(e)), (false, g.target(e))] {
                    for (i, end) in list.iter().enumerate() {
                        if !matches!(end, Endpoint::Name(_)) {
                            continue;
                        }
                        let slot = if source { Slot::Source } else { Slot::Target };
                        let rel = Global {
                            file: *f,
                            index: e.index() as u32,
                        };
                        let entry = crate::resolve::resolve_end(db, project, rel, slot, i as u32);
                        let image = entry.as_ref().map(|r| EntryImage {
                            name: r.name.as_deref().map(str::to_owned),
                            short_name: r.short_name.as_deref().map(str::to_owned),
                            membership: at(r.membership),
                            owned_element: r.owned_element.map(at),
                            visibility: r.visibility,
                            hidden: r.hidden,
                        });
                        ends.push((rel.index, source, i as u32, image));
                    }
                }
            }
            let l = crate::resolve::lowered(db, *f);
            assert!(
                l.diagnostics.is_empty(),
                "{}: a file with lowering diagnostics has no image",
                f.path(db)
            );
            FileImage {
                lowered: Lowered {
                    graph: l.graph.clone(),
                    root: l.root,
                    diagnostics: Vec::new(),
                },
                ends,
                overlay: crate::materialize::overlay(db, project, *f).to_image(&at),
                scope,
            }
        })
        .collect()
}

/// The images of a snapshot, loaded for `files`, the database's files at the images' positions,
/// with their texts. Each graph's spans are put in its file, and each reference is checked: a
/// snapshot that refers to a file or an element it does not have, or to a file beyond an image's
/// scope, is refused.
pub fn load(
    db: &dyn salsa::Database,
    images: Vec<FileImage>,
    files: &[SourceFile],
) -> Result<Vec<Arc<Loaded>>, String> {
    if images.len() != files.len() {
        return Err(format!("{} images for {} files", images.len(), files.len()));
    }
    // each overlay follows its fragment, and refers within its file to what is there
    for (n, i) in images.iter().enumerate() {
        i.overlay
            .check(i.lowered.graph.len())
            .map_err(|e| format!("file {n}: {e}"))?;
        if i.scope as usize > files.len() || (i.scope as usize) <= n {
            return Err(format!(
                "file {n}: a scope of {} files, of {}",
                i.scope,
                files.len()
            ));
        }
        let rels = i.lowered.graph.len();
        if let Some((r, ..)) = i.ends.iter().find(|(r, ..)| *r as usize >= rels) {
            return Err(format!(
                "file {n}: a name end of relationship {r}, which is not there"
            ));
        }
    }
    // the elements of each file, implied ones included
    let sizes: Vec<usize> = images
        .iter()
        .map(|i| i.lowered.graph.len() + i.overlay.len())
        .collect();
    for image in &images {
        let check = |(f, i): At| match sizes[..image.scope as usize].get(f as usize) {
            Some(n) if (i as usize) < *n => Ok(()),
            _ => Err(format!(
                "a reference to element {i} of file {f}, which is not there"
            )),
        };
        let ats = image.ends.iter().flat_map(|(_, _, _, e)| {
            e.iter()
                .flat_map(|e| std::iter::once(e.membership).chain(e.owned_element))
        });
        ats.chain(image.overlay.references()).try_for_each(check)?;
    }
    let global = |(f, i): At| Global {
        file: files[f as usize],
        index: i,
    };
    Ok(images
        .into_iter()
        .zip(files)
        .map(|(i, file)| {
            let ends = i
                .ends
                .into_iter()
                .map(|(r, s, p, e)| {
                    let entry = e.map(|e| Entry {
                        name: e.name.map(Arc::from),
                        short_name: e.short_name.map(Arc::from),
                        membership: global(e.membership),
                        owned_element: e.owned_element.map(global),
                        visibility: e.visibility,
                        hidden: e.hidden,
                    });
                    ((r, s, p), entry)
                })
                .collect();
            let id = *file.file_id(db);
            let mut lowered = i.lowered;
            lowered.graph.set_file(id);
            let mut overlay = i.overlay;
            overlay.set_file(id);
            let scope: Arc<[SourceFile]> = files[..i.scope as usize].into();
            Arc::new(Loaded {
                text: file.text(db).clone(),
                files: scope,
                lowered: Arc::new(lowered),
                ends,
                overlay: Overlay::from_image(overlay, &global),
            })
        })
        .collect())
}
