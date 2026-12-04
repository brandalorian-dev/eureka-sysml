// SPDX-License-Identifier: Apache-2.0
//! The standard libraries, pre-resolved (PROJECT_PLAN §4.2; step 1a.11, ADR 0024).
//!
//! The build script loads the KerML and SysML libraries from the archives pinned in
//! `specs.lock.json`, resolves them, and writes a snapshot: per file, its text and its image (the
//! lowered fragment, every name end resolved, and the overlay of implied relationships;
//! `sysml_semantics::image`). [`load`] puts them into a database without parsing or resolving
//! anything: the files' queries answer from the images. The KerML libraries are resolved among
//! themselves, so their images answer in a project without the SysML ones, and the SysML
//! libraries among all (step 1b.4).
//!
//! The libraries' element ids are those of KerML 9.1 and SysML 9.1, from
//! `sysml_semantics::identity`.

mod format;

pub use format::{fingerprint, Header, Snapshot, SnapshotFile, FORMAT};
use salsa::Setter;
use sysml_model::FileId;
use sysml_semantics::{Database, Project, SourceFile};
use sysml_syntax::Language;

/// The snapshot, written by the build script.
pub const SNAPSHOT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/libraries.snapshot"));

/// Why a snapshot could not be loaded.
#[derive(Debug)]
pub enum Error {
    /// It does not decode.
    Decode(postcard::Error),
    /// It was made from other libraries, by another format or by another version of the crate:
    /// load the libraries from their text instead.
    Header {
        /// This crate's.
        expected: Box<Header>,
        /// The snapshot's.
        found: Box<Header>,
    },
    /// It decodes, but refers to a file or an element it does not have.
    Invalid(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Decode(e) => write!(f, "the library snapshot does not decode: {e}"),
            Error::Invalid(e) => write!(f, "the library snapshot is not consistent: {e}"),
            Error::Header { expected, found } => {
                write!(f, "the library snapshot was made otherwise:")?;
                let fields = [
                    (
                        "format",
                        found.format.to_string(),
                        expected.format.to_string(),
                    ),
                    (
                        "releases",
                        format!("{:?}", found.releases),
                        format!("{:?}", expected.releases),
                    ),
                    (
                        "archives",
                        format!("{:?}", found.archives),
                        format!("{:?}", expected.archives),
                    ),
                    (
                        "crate",
                        found.crate_version.clone(),
                        expected.crate_version.clone(),
                    ),
                    ("files", found.files.clone(), expected.files.clone()),
                ];
                for (name, found, expected) in fields.iter().filter(|(_, a, b)| a != b) {
                    write!(f, " its {name} is {found}, not {expected};")?;
                }
                write!(f, " load the libraries from their text")
            }
        }
    }
}

impl std::error::Error for Error {}

/// The libraries loaded into a database.
pub struct Libraries {
    /// Their files, in the snapshot's order.
    pub files: Vec<SourceFile>,
    /// A project of the libraries alone, which they resolve in.
    pub project: Project,
    /// The files of the KerML libraries, which come first. Their images were resolved among
    /// them alone, so a KerML project needs no other library file.
    pub kerml: Vec<SourceFile>,
}

/// The header of the crate's own snapshot.
pub fn header() -> Header {
    read_header(SNAPSHOT).expect("the crate's own snapshot has a header")
}

/// A snapshot's header, which comes first, read without decoding the rest.
fn read_header(bytes: &[u8]) -> Result<Header, Error> {
    postcard::take_from_bytes::<Header>(bytes)
        .map(|(h, _)| h)
        .map_err(Error::Decode)
}

/// Decode a snapshot.
pub fn decode(bytes: &[u8]) -> Result<Snapshot, Error> {
    postcard::from_bytes(bytes).map_err(Error::Decode)
}

/// Load the crate's own snapshot into a database, with file ids from `first`.
pub fn load_builtin(db: &mut Database, first: FileId) -> Libraries {
    load(db, SNAPSHOT, first).expect("the crate's own snapshot loads")
}

/// Load a snapshot into a database, with file ids from `first`, if its header is the crate's
/// own. A user project resolves against the libraries by including their files; what their
/// images give does not depend on the project that asks (ADR 0024).
pub fn load(db: &mut Database, bytes: &[u8], first: FileId) -> Result<Libraries, Error> {
    // The header first: a snapshot of another format may not decode as this one.
    let (expected, found) = (header(), read_header(bytes)?);
    if found != expected {
        return Err(Error::Header {
            expected: Box::new(expected),
            found: Box::new(found),
        });
    }
    let snapshot = decode(bytes)?;
    let (texts, images): (Vec<(String, Language, String)>, Vec<_>) = snapshot
        .files
        .into_iter()
        .map(
            |SnapshotFile {
                 path,
                 language,
                 text,
                 image,
             }| {
                let language = if language == "sysml" {
                    Language::SysML
                } else {
                    Language::KerML
                };
                ((path, language, text), image)
            },
        )
        .unzip();
    let files: Vec<SourceFile> = texts
        .into_iter()
        .enumerate()
        .map(|(i, (path, language, text))| {
            SourceFile::new(&*db, FileId(first.0 + i as u32), path, language, text)
        })
        .collect();
    let images = sysml_semantics::image::load(&*db, images, &files).map_err(Error::Invalid)?;
    for (file, image) in files.iter().zip(images) {
        file.set_image(db).to(Some(image));
    }
    let project = Project::new(&*db, files.clone());
    let kerml = files
        .iter()
        .copied()
        .filter(|f| *f.language(&*db) == Language::KerML)
        .collect();
    Ok(Libraries {
        files,
        project,
        kerml,
    })
}
