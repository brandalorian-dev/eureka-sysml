// SPDX-License-Identifier: Apache-2.0
//! The SysML libraries against the KerML libraries of the snapshot (step 1b.3's criterion): the
//! Systems Library and the six domain libraries resolve with zero diagnostics, and every element
//! of them, implied ones included, satisfies every check (SysML 8.4; ADR 0028).

use sysml_model::FileId;
use sysml_semantics::{checks, validate, Project, SourceFile};
use sysml_syntax::Language;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

#[test]
fn the_sysml_libraries_produce_zero_diagnostics() {
    let corpus = sysml_corpus::Corpus::load().unwrap();
    let mut db = sysml_semantics::Database::default();
    let libraries = sysml_libraries::load_builtin(&mut db, FileId(0));
    let mut files = libraries.files.clone();
    let mut sysml = Vec::new();
    for s in corpus
        .sources()
        .filter(|s| s.language == sysml_corpus::Language::SysML && s.id.starts_with("SysML "))
    {
        let id = FileId(1000 + sysml.len() as u32);
        let f = SourceFile::new(&db, id, s.id.clone(), Language::SysML, s.text.clone());
        files.push(f);
        sysml.push(f);
    }
    // The Systems Library and the six domain libraries: 58 files in the pinned release.
    assert_eq!(sysml.len(), 58);
    let project = Project::new(&db, files);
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
