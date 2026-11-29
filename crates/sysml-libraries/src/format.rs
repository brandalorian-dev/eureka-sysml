// SPDX-License-Identifier: Apache-2.0
//! The library snapshot's format (ADR 0024), shared by the build script that writes it and the
//! crate that reads it.

use sysml_semantics::image::FileImage;

/// The version of this format. Changing [`Snapshot`] or what it holds changes it.
pub const FORMAT: u32 = 1;

/// What a snapshot was made from. A snapshot whose header is not the crate's own is not loaded.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Header {
    /// [`FORMAT`].
    pub format: u32,
    /// The release of the libraries, as the URL of their archives gives it, for example
    /// `https://www.omg.org/spec/KerML/20250201`.
    pub release: String,
    /// The archives, as the path and the SHA-256 that `specs.lock.json` pins.
    pub archives: Vec<(String, String)>,
    /// The version of the crate that wrote it, whose metamodel and queries the images follow.
    pub crate_version: String,
}

/// A file of the snapshot.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct SnapshotFile {
    /// Its path in its archive, as the corpus names it.
    pub path: String,
    /// `kerml` or `sysml`.
    pub language: String,
    /// Its text, for spans and for showing the library.
    pub text: String,
    /// Its pre-resolved image.
    pub image: FileImage,
}

/// The snapshot: a header, then the files, in the order their images refer to them.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Snapshot {
    /// What it was made from.
    pub header: Header,
    /// The files.
    pub files: Vec<SnapshotFile>,
}
