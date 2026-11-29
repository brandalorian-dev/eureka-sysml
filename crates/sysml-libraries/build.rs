// SPDX-License-Identifier: Apache-2.0
//! Writes the library snapshot (ADR 0024) into `OUT_DIR`: the KerML standard libraries, from the
//! archives pinned in `specs.lock.json`, loaded from text, resolved, and saved as images. It is
//! made at build time and never committed (CLAUDE.md). The SysML libraries join it when they
//! can be loaded (Phase 1b).

#[path = "src/format.rs"]
mod format;

use format::{fingerprint, Header, Snapshot, SnapshotFile, FORMAT};
use sysml_model::FileId;
use sysml_semantics::{Database, Project, SourceFile};
use sysml_syntax::Language;

fn main() {
    println!("cargo:rerun-if-env-changed=EUREKA_SPECS_DIR");
    println!("cargo:rerun-if-changed=../../specs.lock.json");
    println!("cargo:rerun-if-changed=src/format.rs");
    let corpus = sysml_corpus::Corpus::load().unwrap_or_else(|e| {
        panic!("the library snapshot needs the spec files: run `python scripts/fetch_specs.py fetch` ({e})")
    });
    // the archives the corpus reads, which `rerun-if-changed` above would otherwise leave out
    let specs = sysml_corpus::specs_dir();
    for entry in std::fs::read_dir(specs.join("KerML/normative"))
        .into_iter()
        .flatten()
    {
        let path = entry.expect("the spec folder lists").path();
        if path.extension().is_some_and(|e| e == "kpar") {
            println!("cargo:rerun-if-changed={}", path.display());
        }
    }
    let sources: Vec<_> = corpus
        .sources()
        .filter(|s| s.language == sysml_corpus::Language::KerML)
        .collect();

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

/// The header: the KerML archives as `specs.lock.json` pins them, and the files' fingerprint.
fn header(files: String) -> Header {
    let lock: serde_json::Value = serde_json::from_str(sysml_corpus::LOCK).unwrap();
    let mut archives = Vec::new();
    let mut release = String::new();
    for f in lock["files"].as_array().into_iter().flatten() {
        let path = f["path"].as_str().unwrap_or_default();
        if path.starts_with("KerML/normative/") && path.ends_with(".kpar") {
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
