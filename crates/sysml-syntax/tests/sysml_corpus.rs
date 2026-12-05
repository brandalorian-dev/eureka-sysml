// SPDX-License-Identifier: Apache-2.0
//! The corpus criterion of step 1b.1 (PHASE_1_EXECUTION_PLAN): every SysML source of the corpus
//! (the 58 standard library files and SimpleVehicleModel), the SysML spec snippets as
//! `snippets.json` expects them (ADR 0016), and synthetic models of 1k and 50k elements parse with
//! zero diagnostics and round-trip byte for byte.

use sysml_corpus::Expectation;
use sysml_syntax::{parse, Language};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

/// Parse `text` as SysML; panic, naming `id` and the line, at a lost byte or the first diagnostic.
fn parses(id: &str, text: &str) {
    let p = parse(Language::SysML, text);
    assert_eq!(p.syntax().text().to_string(), text, "{id}: not lossless");
    if let Some(d) = p.diagnostics().first() {
        let line = text[..usize::from(d.range.start())].matches('\n').count() + 1;
        panic!("{id}:{line}: {} {}", d.code, d.message);
    }
}

#[test]
fn every_sysml_source_of_the_corpus_parses() {
    let corpus = sysml_corpus::Corpus::load().unwrap();
    let mut libraries = 0;
    let mut examples = 0;
    for s in corpus
        .sources()
        .filter(|s| s.language == sysml_corpus::Language::SysML)
    {
        parses(&s.id, &s.text);
        if s.id.starts_with("informative/") {
            examples += 1;
        } else {
            libraries += 1;
        }
    }
    // the 58 SysML library files and SimpleVehicleModel
    assert_eq!((libraries, examples), (58, 1));
}

#[test]
fn the_sysml_spec_snippets_parse_as_expected() {
    // ADR 0016: every SysML snippet marked valid parses with zero diagnostics, every one marked
    // invalid has at least one, and every snippet parses losslessly.
    let mut counts = (0, 0, 0);
    for s in sysml_corpus::snippets().unwrap() {
        if s.source.language != sysml_corpus::Language::SysML {
            continue;
        }
        let p = parse(Language::SysML, &s.source.text);
        assert_eq!(
            p.syntax().text().to_string(),
            s.source.text,
            "{}",
            s.source.id
        );
        match s.expect {
            Expectation::Valid => {
                counts.0 += 1;
                if let Some(d) = p.diagnostics().first() {
                    panic!(
                        "{} (page {}): {} {}\n{}",
                        s.source.id, s.page, d.code, d.message, s.source.text
                    );
                }
            }
            Expectation::Fragment => counts.1 += 1,
            Expectation::Invalid => {
                counts.2 += 1;
                assert!(
                    !p.diagnostics().is_empty(),
                    "{} is marked invalid but parses: update crates/sysml-corpus/snippets.json",
                    s.source.id
                );
            }
        }
    }
    // the 702 SysML snippets: 319 valid, 371 fragments (most of them cells of the textual
    // notation tables of the overview clauses; four more since step 1b.4, which valid models
    // they are not), 12 invalid
    assert_eq!(counts, (319, 371, 12));
}

#[test]
fn the_synthetic_models_parse() {
    for target in [1_000, 50_000] {
        let model = sysml_synth::generate(&sysml_synth::Config::with_target_elements(target));
        for f in &model.files {
            parses(&format!("synthetic {target}: {}", f.name), &f.text);
        }
        // within half a definition of the target (ADR 0007), as `sysml-synth`'s size test checks
        let elements = model.stats.elements();
        assert!(elements.abs_diff(target) <= 28, "{target}: {elements}");
    }
}
