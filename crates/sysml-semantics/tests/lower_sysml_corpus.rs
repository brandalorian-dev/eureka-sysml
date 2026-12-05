// SPDX-License-Identifier: Apache-2.0
//! The criterion of step 1b.2 (PHASE_1_EXECUTION_PLAN): every SysML source of the corpus (the 58
//! standard library files and SimpleVehicleModel) and every valid SysML spec snippet lowers to
//! elements without errors.

use sysml_corpus::Expectation;
use sysml_model::FileId;
use sysml_syntax::{parse, Language};
use uuid::Uuid;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

/// Lower `text` as SysML; panic, naming `id`, at its first diagnostic. Returns the element count.
fn lowers(id: &str, text: &str) -> usize {
    let p = parse(Language::SysML, text);
    let mut n = 0u128;
    let l = sysml_semantics::lower(FileId(0), Language::SysML, &p.syntax(), &mut || {
        n += 1;
        Uuid::from_u128(n)
    });
    if let Some(d) = l.diagnostics.first() {
        panic!("{id}: {} {}", d.code, d.message);
    }
    l.graph.len()
}

#[test]
fn every_sysml_source_of_the_corpus_lowers() {
    let corpus = sysml_corpus::Corpus::load().unwrap();
    let mut files = 0;
    for s in corpus
        .sources()
        .filter(|s| s.language == sysml_corpus::Language::SysML)
    {
        assert!(lowers(&s.id, &s.text) > 1, "{}", s.id);
        files += 1;
    }
    // the 58 SysML library files and SimpleVehicleModel
    assert_eq!(files, 59);
}

#[test]
fn the_valid_sysml_snippets_lower() {
    let mut valid = 0;
    for s in sysml_corpus::snippets().unwrap() {
        if s.source.language == sysml_corpus::Language::SysML && s.expect == Expectation::Valid {
            lowers(&s.source.id, &s.source.text);
            valid += 1;
        }
    }
    // 319 since step 1b.4, which marks four fragments
    assert_eq!(valid, 319);
}
