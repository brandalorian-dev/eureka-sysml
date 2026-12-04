// SPDX-License-Identifier: Apache-2.0
//! The library snapshot's format (ADR 0024), shared by the build script that writes it and the
//! crate that reads it.

use sysml_semantics::image::FileImage;

/// The version of this format. Changing [`Snapshot`] or what it holds changes it.
pub const FORMAT: u32 = 3;

/// What a snapshot was made from. A snapshot whose header is not the crate's own is not loaded.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Header {
    /// [`FORMAT`].
    pub format: u32,
    /// The releases of the libraries, as the URLs of their archives give them, in order: for
    /// example `https://www.omg.org/spec/KerML/20250201` and `https://www.omg.org/spec/SysML/20250201`.
    pub releases: Vec<String>,
    /// The archives, as the path and the SHA-256 that `specs.lock.json` pins.
    pub archives: Vec<(String, String)>,
    /// The version of the crate that wrote it, whose metamodel and queries the images follow.
    pub crate_version: String,
    /// The fingerprint of the files as they are encoded ([`fingerprint`]): the same libraries,
    /// imaged by other code (another layout of the image, other rules of resolution or of the
    /// overlay) under the same crate version, give other files, and so another header.
    pub files: String,
}

/// The fingerprint of encoded files: FNV-1a, 64 bits, in hexadecimal. It is a key, not a
/// checksum against tampering; [`load`](crate::load) does not recompute it.
pub fn fingerprint(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h = (h ^ u64::from(*b)).wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{h:016x}")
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

/// The snapshot: a header, then the files, in the order their images refer to them: the KerML
/// libraries, then the SysML ones.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct Snapshot {
    /// What it was made from.
    pub header: Header,
    /// The files.
    pub files: Vec<SnapshotFile>,
}
