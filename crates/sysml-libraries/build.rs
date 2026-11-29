// SPDX-License-Identifier: Apache-2.0
//! Writes the library snapshot (ADR 0024) into `OUT_DIR`: the KerML standard libraries, from the
//! archives pinned in `specs.lock.json`, loaded from text, resolved, and saved as images. It is
//! made at build time and never committed (CLAUDE.md). The SysML libraries join it when they
//! can be loaded (Phase 1b).

#[path = "src/format.rs"]
mod format;

use format::{fingerprint, Header, Snapshot, SnapshotFile, FORMAT};
use sysml_interchange::kpar::{self, Source};
use sysml_model::FileId;
use sysml_semantics::{Database, Project, SourceFile};
use sysml_syntax::Language;

fn main() {
    println!("cargo:rerun-if-env-changed=EUREKA_SPECS_DIR");
    println!("cargo:rerun-if-changed=../../specs.lock.json");
    println!("cargo:rerun-if-changed=src/format.rs");
    let sources = kerml_sources();

    let db = Database::default();
    let files: Vec<SourceFile> = sources
        .iter()
        .enumerate()
        .map(|(i, s)| {
            SourceFile::new(
                &db,
                FileId(i as u32),
                s.id.clone(),
                Language::KerML,
                s.text.clone(),
            )
        })
        .collect();
    let project = Project::new(&db, files);
    let images = sysml_semantics::image::build(&db, project);

    let files: Vec<SnapshotFile> = sources
        .iter()
        .zip(images)
        .map(|(s, image)| SnapshotFile {
            path: s.id.clone(),
            language: "kerml".to_owned(),
            text: s.text.clone(),
            image,
        })
        .collect();
    let encoded = postcard::to_stdvec(&files).expect("the files encode");
    let snapshot = Snapshot {
        header: header(fingerprint(&encoded)),
        files,
    };
    let bytes = postcard::to_stdvec(&snapshot).expect("the snapshot encodes");
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    std::fs::write(out.join("libraries.snapshot"), bytes).unwrap();
}

/// The repository's `specs.lock.json`.
const LOCK: &str = include_str!("../../specs.lock.json");

/// The local spec folder: `EUREKA_SPECS_DIR` if set, otherwise `docs/specs/` in this repository.
fn specs_dir() -> std::path::PathBuf {
    std::env::var_os("EUREKA_SPECS_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| {
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/specs")
        })
}

/// The model files of the KerML library archives that `specs.lock.json` pins, in its order, each
/// archive checked against its SHA-256 there and read as a project interchange file (KerML
/// 10.3).
fn kerml_sources() -> Vec<Source> {
    let lock: serde_json::Value = serde_json::from_str(LOCK).expect("specs.lock.json is JSON");
    let mut sources = Vec::new();
    for f in lock["files"].as_array().into_iter().flatten() {
        let path = f["path"].as_str().unwrap_or_default();
        if !is_kerml_archive(path) {
            continue;
        }
        let full = specs_dir().join(path);
        println!("cargo:rerun-if-changed={}", full.display());
        let bytes = std::fs::read(&full).unwrap_or_else(|e| {
            panic!(
                "{}: {e}. The library snapshot needs the spec files: run \
                 `python scripts/fetch_specs.py fetch`",
                full.display()
            )
        });
        let pinned = f["sha256"].as_str().unwrap_or_default();
        assert!(
            kpar::sha256_hex(&bytes).eq_ignore_ascii_case(pinned),
            "{path} does not match its sha256 in specs.lock.json: run \
             `python scripts/fetch_specs.py verify`"
        );
        let url = f["url"].as_str().unwrap_or_default();
        let library = kpar::Library::from_archive(&bytes, path, url)
            .unwrap_or_else(|e| panic!("{path}: {e}"));
        assert_eq!(library.language, kpar::Language::KerML, "{path}");
        sources.extend(library.sources);
    }
    sources
}

/// A KerML library archive, as `specs.lock.json` names it.
fn is_kerml_archive(path: &str) -> bool {
    path.starts_with("KerML/normative/") && kpar::is_library_archive(path)
}

/// The header: the KerML archives as `specs.lock.json` pins them, and the files' fingerprint.
fn header(files: String) -> Header {
    let lock: serde_json::Value = serde_json::from_str(LOCK).unwrap();
    let mut archives = Vec::new();
    let mut release = String::new();
    for f in lock["files"].as_array().into_iter().flatten() {
        let path = f["path"].as_str().unwrap_or_default();
        if is_kerml_archive(path) {
            archives.push((
                path.to_owned(),
                f["sha256"].as_str().unwrap_or_default().to_owned(),
            ));
            let url = f["url"].as_str().unwrap_or_default();
            release = url[..url.rfind('/').unwrap_or(0)].to_owned();
        }
    }
    archives.sort();
    Header {
        format: FORMAT,
        release,
        archives,
        crate_version: env!("CARGO_PKG_VERSION").to_owned(),
        files,
    }
}
