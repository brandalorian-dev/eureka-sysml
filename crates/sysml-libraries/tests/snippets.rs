// SPDX-License-Identifier: Apache-2.0
//! The valid KerML spec snippets against the KerML libraries (Phase 1a exit criterion X1.2;
//! step 1a.12, ADR 0016). Each snippet is one file in a project with the libraries, loaded from
//! the snapshot. A snippet that declares everything it names resolves with zero diagnostics.
//! One that names what the specification declares elsewhere, or nowhere, gives exactly what
//! `snippet_open_names.json` records: every occurrence of a name left open, and the code of every
//! diagnostic. Any change, a name the engine stops or starts resolving or a diagnostic it gains or
//! loses, fails the test.

use std::collections::BTreeMap;
use sysml_corpus::{Expectation, Language, OpenSnippet};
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
        let diagnostics = validate::diagnostics(&db, project, file);
        if names.is_empty() {
            closed += 1;
            for d in diagnostics {
                problems.push(format!("{}: {} {}", s.source.id, d.code, d.message));
            }
        } else {
            let mut codes: Vec<String> = diagnostics.iter().map(|d| d.code.to_string()).collect();
            codes.sort();
            let observed = OpenSnippet {
                open: names,
                diagnostics: codes,
            };
            open.insert(s.source.id.clone(), observed);
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    for (id, observed) in &open {
        assert_eq!(Some(observed), recorded.get(id), "what {id} gives");
    }
    for id in recorded.keys() {
        assert!(
            open.contains_key(id),
            "{id} is recorded but leaves no name open"
        );
    }
    // the 191 valid KerML snippets: 43 resolve with zero diagnostics; 148 leave names open, with
    // 507 occurrences of them and 114 diagnostics in all
    let occurrences: usize = open.values().map(|o| o.open.len()).sum();
    let diagnostics: usize = open.values().map(|o| o.diagnostics.len()).sum();
    assert_eq!(
        (valid, closed, open.len(), occurrences, diagnostics),
        (191, 43, 148, 507, 114)
    );
}
