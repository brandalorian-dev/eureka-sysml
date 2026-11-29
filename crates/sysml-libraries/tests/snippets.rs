// SPDX-License-Identifier: Apache-2.0
//! The valid KerML spec snippets against the KerML libraries (Phase 1a exit criterion X1.2;
//! step 1a.12, ADR 0016). Each snippet is one file in a project with the libraries, loaded from
//! the snapshot. A snippet that declares everything it names resolves with zero diagnostics.
//! One that names what the specification declares elsewhere, or nowhere, leaves exactly the names
//! that `snippet_open_names.json` records open: a name the engine fails to resolve, or a recorded
//! one it now resolves, fails the test.

use std::collections::BTreeMap;
use sysml_corpus::{Expectation, Language};
use sysml_model::{ElementIx, Endpoint, FileId, Slot};
use sysml_semantics::{lowered, resolved_names, validate, Project, SourceFile};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

#[test]
fn the_valid_kerml_snippets_resolve_or_leave_their_recorded_names_open() {
    let recorded = sysml_corpus::snippet_open_names().unwrap();
    let mut db = sysml_semantics::Database::default();
    let libraries = sysml_libraries::load_builtin(&mut db, FileId(0));
    let mut open = BTreeMap::new();
    let mut problems = Vec::new();
    let (mut closed, mut valid) = (0, 0);
    for (i, s) in sysml_corpus::snippets().unwrap().into_iter().enumerate() {
        if s.source.language != Language::KerML || s.expect != Expectation::Valid {
            continue;
        }
        valid += 1;
        let file = SourceFile::new(
            &db,
            FileId(1000 + i as u32),
            s.source.id.clone(),
            sysml_syntax::Language::KerML,
            s.source.text.clone(),
        );
        let mut files = libraries.files.clone();
        files.push(file);
        let project = Project::new(&db, files);
        let g = &lowered(&db, file).graph;
        let mut names: Vec<String> = resolved_names(&db, project, file)
            .iter()
            .filter(|n| n.target.is_none())
            .filter_map(|n| {
                let rel = ElementIx::from_index(n.relationship as usize);
                let ends = match n.slot {
                    Slot::Source => g.source(rel),
                    _ => g.target(rel),
                };
                match ends[n.position as usize] {
                    Endpoint::Name(q) => {
                        let q = g.name(q);
                        let global = if q.global { "$::" } else { "" };
                        Some(format!("{global}{}", q.segments.join("::")))
                    }
                    Endpoint::Element(_) => None,
                }
            })
            .collect();
        names.sort();
        names.dedup();
        if names.is_empty() {
            closed += 1;
            for d in validate::diagnostics(&db, project, file) {
                problems.push(format!("{}: {} {}", s.source.id, d.code, d.message));
            }
        } else {
            open.insert(s.source.id.clone(), names);
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    for (id, names) in &open {
        assert_eq!(Some(names), recorded.get(id), "the open names of {id}");
    }
    for id in recorded.keys() {
        assert!(
            open.contains_key(id),
            "{id} is recorded but leaves no name open"
        );
    }
    // the 191 valid KerML snippets: 43 resolve with zero diagnostics, 148 leave 428 names open
    let names: usize = open.values().map(Vec::len).sum();
    assert_eq!((valid, closed, open.len(), names), (191, 43, 148, 428));
}
