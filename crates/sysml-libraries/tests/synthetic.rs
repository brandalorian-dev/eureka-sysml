// SPDX-License-Identifier: Apache-2.0
//! The synthetic models of `sysml-synth` against the engine (step 1b.4, ADR 0007): they parse and
//! lower without diagnostics to exactly the elements `Stats::elements` counts, and resolve against
//! the libraries of the snapshot with every name resolved and zero diagnostics. The 1k model is
//! checked whole, the 50k working set lowered; the 1M branch is the same check, run on demand:
//! `cargo test --release -p sysml-libraries --test synthetic -- --ignored` (minutes, and about
//! 8 GB of memory).

use sysml_model::FileId;
use sysml_semantics::{lowered, resolved_names, validate, Database, Project, SourceFile};
use sysml_syntax::Language;
use sysml_synth::Config;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

/// The model of about `target` elements, as files of a database: its lowered element count, and
/// its estimate.
fn lower(db: &Database, target: usize) -> (Vec<SourceFile>, usize, usize) {
    let model = sysml_synth::generate(&Config::with_target_elements(target));
    let files: Vec<SourceFile> = model
        .files
        .iter()
        .enumerate()
        .map(|(i, f)| {
            let id = FileId(1000 + i as u32);
            SourceFile::new(db, id, f.name.clone(), Language::SysML, f.text.clone())
        })
        .collect();
    let mut elements = 0;
    for f in &files {
        let l = lowered(db, *f);
        assert!(
            l.diagnostics.is_empty(),
            "{}: {:?}",
            f.path(db),
            l.diagnostics
        );
        elements += l.graph.len();
    }
    (files, elements, model.stats.elements())
}

/// Lower and resolve the model of about `target` elements, and check it.
fn check(target: usize) {
    let mut db = Database::default();
    let libraries = sysml_libraries::load_builtin(&mut db, FileId(0));
    let (files, elements, estimate) = lower(&db, target);
    assert_eq!(
        elements, estimate,
        "the elements of the {target}-element model"
    );
    let mut all = libraries.files.clone();
    all.extend(files.iter().copied());
    let project = Project::new(&db, all);
    let mut found = Vec::new();
    for f in &files {
        let open = resolved_names(&db, project, *f)
            .iter()
            .filter(|n| n.target.is_none())
            .count();
        if open > 0 {
            found.push(format!("{}: {open} names unresolved", f.path(&db)));
        }
        for d in validate::diagnostics(&db, project, *f) {
            found.push(format!("{} {}: {}", f.path(&db), d.code, d.message));
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
fn the_small_synthetic_model_lowers_to_its_estimate_and_resolves() {
    // about 1,000 elements (Config::SMALL)
    check(Config::SMALL);
}

#[test]
fn the_working_set_lowers_to_its_estimate() {
    // 50,000 elements (Config::WORKING_SET), which the sizing hits exactly now that the estimate
    // is the count; resolving it takes minutes in a debug build
    let db = Database::default();
    let (_, elements, estimate) = lower(&db, Config::WORKING_SET);
    assert_eq!((elements, estimate), (50_000, 50_000));
}

#[test]
#[ignore = "the 1M-element branch: run on demand, in a release build"]
fn the_large_synthetic_model_lowers_to_its_estimate_and_resolves() {
    // about 1,000,000 elements (Config::LARGE)
    check(Config::LARGE);
}
