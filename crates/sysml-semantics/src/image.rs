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
}

/// A membership entry, as the snapshot holds it.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct EntryImage {
    name: Option<String>,
    short_name: Option<String>,
    membership: At,
    owned_element: Option<At>,
    visibility: Visibility,
    hidden: bool,
}

/// An image loaded into a database, with its references mapped to the database's files.
pub struct Loaded {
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

impl std::fmt::Debug for Loaded {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Loaded")
    }
}

/// The image of each file of a project, in the project's order, from its queries. Every file a
/// reference leads to must be one of the project's.
pub fn build(db: &dyn salsa::Database, project: Project) -> Vec<FileImage> {
    let files = project.files(db).clone();
    let position: HashMap<SourceFile, u32> = files
        .iter()
        .enumerate()
        .map(|(i, f)| (*f, i as u32))
        .collect();
    let at = |g: Global| (position[&g.file], g.index);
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
            FileImage {
                lowered: Lowered {
                    graph: l.graph.clone(),
                    root: l.root,
                    diagnostics: Vec::new(),
                },
                ends,
                overlay: crate::materialize::overlay(db, project, *f).to_image(&at),
            }
        })
        .collect()
}

/// The images of a snapshot, loaded for `files`, the database's files at the images' positions.
pub fn load(images: Vec<FileImage>, files: &[SourceFile]) -> Vec<Arc<Loaded>> {
    let global = |(f, i): At| Global {
        file: files[f as usize],
        index: i,
    };
    images
        .into_iter()
        .map(|i| {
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
            Arc::new(Loaded {
                lowered: Arc::new(i.lowered),
                ends,
                overlay: Overlay::from_image(i.overlay, &global),
            })
        })
        .collect()
}
