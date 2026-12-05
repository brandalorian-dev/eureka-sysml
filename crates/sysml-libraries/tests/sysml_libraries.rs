// SPDX-License-Identifier: Apache-2.0
//! The SysML corpus against the snapshot (step 1b.3's criterion, and step 1b.4's): the Systems
//! Library and the six domain libraries are those of the corpus, and they and the example models
//! resolve with zero diagnostics, and every element of them, implied ones included, satisfies
//! every check (SysML 8.4; ADRs 0028, 0029).

use sysml_model::FileId;
use sysml_semantics::{checks, validate};
use sysml_syntax::Language;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

#[test]
fn the_sysml_libraries_produce_zero_diagnostics() {
    let corpus = sysml_corpus::Corpus::load().unwrap();
    let mut db = sysml_semantics::Database::default();
    let libraries = sysml_libraries::load_builtin(&mut db, FileId(0));
    let project = libraries.project;
    let sysml: Vec<_> = libraries
        .files
        .iter()
        .copied()
        .filter(|f| *f.language(&db) == Language::SysML)
        .collect();
    // The Systems Library and the six domain libraries: 58 files in the pinned release, each the
    // text of the corpus file of its path.
    assert_eq!(sysml.len(), 58);
    for f in &sysml {
        let source = corpus.sources().find(|s| s.id == *f.path(&db));
        assert_eq!(
            source.map(|s| &s.text),
            Some(f.text(&db)),
            "{}",
            f.path(&db)
        );
    }
    let mut found = Vec::new();
    for f in &sysml {
        let path = f.path(&db);
        for d in validate::diagnostics(&db, project, *f) {
            found.push(format!("{path} {}: {}", d.code, d.message));
        }
        for c in checks::violations(&db, project, *f) {
            found.push(format!("{path} {}", c.constraint));
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
fn the_example_models_produce_zero_diagnostics() {
    // step 1b.4's criterion with the libraries: the example models of the corpus, SimpleVehicleModel
    // (SysML Annex A), resolve against the libraries with zero diagnostics, and every element,
    // implied ones included, satisfies every check (ADR 0029)
    let corpus = sysml_corpus::Corpus::load().unwrap();
    let mut db = sysml_semantics::Database::default();
    let libraries = sysml_libraries::load_builtin(&mut db, FileId(0));
    let models: Vec<_> = corpus
        .sources()
        .filter(|s| s.language == sysml_corpus::Language::SysML && !s.id.starts_with("SysML "))
        .collect();
    assert_eq!(
        models.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(),
        ["informative/ptc-25-04-31.sysml"]
    );
    let mut found = Vec::new();
    for (i, s) in models.iter().enumerate() {
        let f = sysml_semantics::SourceFile::new(
            &db,
            FileId(1000 + i as u32),
            s.id.clone(),
            Language::SysML,
            s.text.clone(),
        );
        let mut files = libraries.files.clone();
        files.push(f);
        let project = sysml_semantics::Project::new(&db, files);
        for d in validate::diagnostics(&db, project, f) {
            found.push(format!("{} {}: {}", s.id, d.code, d.message));
        }
        for c in checks::violations(&db, project, f) {
            found.push(format!("{} {}", s.id, c.constraint));
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}
