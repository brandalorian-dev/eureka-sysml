// SPDX-License-Identifier: Apache-2.0
//! Printing with the source (step 1b.5, ADR 0030): a model printed with the source it was lowered
//! from is that source when it is unchanged; after an edit, the printed text lowers to the edited
//! model, keeps the text of every member the edit did not change, and keeps the source's notes.
//!
//! The edits are made on the model, as a diagram or a form makes them, keeping the ids of the
//! elements they do not create. Two models are compared through the canonical printer, which
//! writes equivalent models alike, whatever the order their elements were made in.
//! `SOURCE=<source id>` shows the text printed after each edit.

mod common;

use common::model;
use sysml_interchange::text::{self, Source};
use sysml_model::{Attr, ElementIx, Graph, Metaclass as M, Value};
use sysml_syntax::{parse, Language, SyntaxKind};
use uuid::Uuid;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

/// The notes of `text`, each line without its leading white space.
fn notes(language: Language, text: &str) -> Vec<String> {
    parse(language, text)
        .syntax()
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .filter(|t| {
            matches!(
                t.kind(),
                SyntaxKind::SingleLineNote | SyntaxKind::MultilineNote
            )
        })
        .map(|t| {
            t.text()
                .lines()
                .map(str::trim_start)
                .collect::<Vec<_>>()
                .join("\n")
        })
        .collect()
}

/// An edit of a model; `None` if the model has nothing to edit.
type Edit = fn(&mut Graph, ElementIx, Language) -> Option<()>;

/// Rename the middle element of those with a name.
fn rename(g: &mut Graph, _: ElementIx, _: Language) -> Option<()> {
    let named: Vec<ElementIx> = g
        .elements()
        .filter(|x| g.string(*x, Attr::DeclaredName).is_some())
        .collect();
    let x = *named.get(named.len() / 2)?;
    let name = format!("{}_renamed", g.string(x, Attr::DeclaredName)?);
    g.set(x, Attr::DeclaredName, Value::String(name.into()));
    Some(())
}

/// Add a member at the end of the root namespace.
fn append(g: &mut Graph, root: ElementIx, _: Language) -> Option<()> {
    let m = g
        .add(M::OwningMembership, Uuid::from_u128(u128::MAX))
        .ok()?;
    let p = g.add(M::Package, Uuid::from_u128(u128::MAX - 1)).ok()?;
    g.add_owned_relationship(root, m);
    g.add_owned_related_element(m, p);
    g.set(p, Attr::DeclaredName, Value::String("Added".into()));
    Some(())
}

/// Whether printing `source`'s model with it gives it back, and printing an edited model with it
/// keeps what the edit did not change: `None`, or what goes wrong.
fn check(language: Language, id: &str, source: &str) -> Vec<String> {
    let (_, original) = model(language, source);
    let mut failures = Vec::new();
    let unchanged = text::print_with_source(
        &original.graph,
        original.root,
        language,
        Source {
            text: source,
            graph: &original.graph,
        },
    );
    if unchanged != source {
        failures.push(format!(
            "{id}: the unchanged model is not printed as its source"
        ));
    }
    let edits: [(&str, Edit); 2] = [("rename", rename), ("append", append)];
    for (name, edit) in edits {
        let mut edited = original.graph.clone();
        if edit(&mut edited, original.root, language).is_none() {
            continue;
        }
        let printed = text::print_with_source(
            &edited,
            original.root,
            language,
            Source {
                text: source,
                graph: &original.graph,
            },
        );
        if std::env::var("SOURCE").is_ok_and(|p| id.contains(&p)) {
            eprintln!("=== {id}, {name}\n{printed}");
        }
        let (diagnostics, reparsed) = model(language, &printed);
        if !diagnostics.is_empty() {
            failures.push(format!(
                "{id}, {name}: the printed text does not parse: {}",
                diagnostics.join("; ")
            ));
            continue;
        }
        let expected = text::print(&edited, original.root, language);
        let got = text::print(&reparsed.graph, reparsed.root, language);
        if expected != got {
            let line = expected
                .lines()
                .zip(got.lines())
                .position(|(a, b)| a != b)
                .unwrap_or(0);
            failures.push(format!(
                "{id}, {name}: the printed text lowers otherwise, line {}:\nedited: {}\nprinted: {}",
                line + 1,
                expected.lines().nth(line).unwrap_or(""),
                got.lines().nth(line).unwrap_or("")
            ));
            continue;
        }
        let kept = notes(language, &printed);
        let lost: Vec<String> = notes(language, source)
            .into_iter()
            .filter(|n| !kept.contains(n))
            .collect();
        if !lost.is_empty() {
            failures.push(format!("{id}, {name}: notes are lost: {lost:?}"));
        }
    }
    failures
}

fn language(l: sysml_corpus::Language) -> Language {
    match l {
        sysml_corpus::Language::KerML => Language::KerML,
        sysml_corpus::Language::SysML => Language::SysML,
    }
}

#[test]
fn the_corpus_printed_with_its_source_keeps_it() {
    // the 36 KerML and 58 SysML library files and SimpleVehicleModel
    let corpus = sysml_corpus::Corpus::load().unwrap();
    let mut files = 0;
    let mut failures = Vec::new();
    for s in corpus.sources() {
        files += 1;
        failures.extend(check(language(s.language), &s.id, &s.text));
    }
    assert_eq!(files, 95);
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

#[test]
fn the_snippets_printed_with_their_source_keep_it() {
    let mut failures = Vec::new();
    let mut valid = 0;
    for s in sysml_corpus::snippets().unwrap() {
        if s.expect != sysml_corpus::Expectation::Valid {
            continue;
        }
        valid += 1;
        failures.extend(check(
            language(s.source.language),
            &s.source.id,
            &s.source.text,
        ));
    }
    assert_eq!(valid, 510);
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

#[test]
fn the_synthetic_models_printed_with_their_source_keep_it() {
    // the 1k model and the 50k working set (ADR 0007)
    let mut failures = Vec::new();
    for target in [1_000, 50_000] {
        let synthetic = sysml_synth::generate(&sysml_synth::Config::with_target_elements(target));
        assert!(!synthetic.files.is_empty());
        for f in &synthetic.files {
            let id = format!("synthetic {target}: {}", f.name);
            failures.extend(check(Language::SysML, &id, &f.text));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

/// `source`'s model with the element named `from` renamed `to`, printed with `source`.
fn renamed(language: Language, source: &str, from: &str, to: &str) -> String {
    let (_, original) = model(language, source);
    let mut edited = original.graph.clone();
    let x = edited
        .elements()
        .find(|x| edited.string(*x, Attr::DeclaredName) == Some(from))
        .unwrap();
    edited.set(x, Attr::DeclaredName, Value::String(to.into()));
    text::print_with_source(
        &edited,
        original.root,
        language,
        Source {
            text: source,
            graph: &original.graph,
        },
    )
}

#[test]
fn what_an_edit_keeps_of_the_source() {
    // an unchanged member is copied with the notes and blank lines before it and the note after
    // it; a changed one is printed, with the notes around it; the notes on the line of a
    // reprinted body's `{` go first in it, and those at the end of a body or the text stay
    let cases: [(Language, &str, &str, &str, &str); 8] = [
        (
            Language::KerML,
            "package P { // p\n  // before A\n  class A; // after A\n\n  /* doc */\n  class B {\n      feature x; // x\n  }\n  // at the end of P\n}\n// at the end\n",
            "B",
            "C",
            "package P {\n    // p\n    // before A\n    class A; // after A\n\n    /* doc */\n    class C {\n        feature x; // x\n    }\n    // at the end of P\n}\n// at the end\n",
        ),
        // a byte-order mark and `\r\n` (ADR 0013, KerML 8.2.2.1)
        (
            Language::KerML,
            "\u{feff}// head\r\npackage P;\r\npackage Q; // q\r\n",
            "Q",
            "R",
            "\u{feff}// head\r\npackage P;\r\npackage R {} // q\r\n",
        ),
        // `then` and its member, copied together (SysML 8.2.2.17.8)
        (
            Language::SysML,
            "action def A {\n    action a;\n    then  action b; // b\n    action c;\n}\n",
            "c",
            "d",
            "action def A {\n    action a;\n    then  action b; // b\n    action d;\n}\n",
        ),
        // a note on the line of a changed member, before it
        (
            Language::KerML,
            "package P {\n    //* n */ class B;\n}\n",
            "B",
            "C",
            "package P {\n    //* n */ class C;\n}\n",
        ),
        // the notes before a changed `then` and its member
        (
            Language::SysML,
            "action def A {\n    action a;\n    // why b\n    then action b;\n}\n",
            "b",
            "c",
            "action def A {\n    action a;\n    // why b\n    then action c;\n}\n",
        ),
        // a copied blank line is empty, with `\r\n` too
        (
            Language::KerML,
            "package P {\r\n    class A {\r\n        feature x;\r\n   \r\n        feature y;\r\n    }\r\n}\r\n",
            "P",
            "Q",
            "package Q {\r\n    class A {\r\n        feature x;\r\n\r\n        feature y;\r\n    }\r\n}\r\n",
        ),
        // the notes of a body expression stay in it, once, when its feature changes
        (
            Language::KerML,
            "package P {\n    feature f = xs->select { in x; x > 0\n        // note\n    };\n}\n",
            "f",
            "g",
            "package P {\n    feature g = xs->select {\n        in x;\n        x > 0\n        // note\n    };\n}\n",
        ),
        // the byte-order mark stays first when the first member changes (ADR 0013)
        (
            Language::KerML,
            "\u{feff}package P;\npackage Q;\n",
            "P",
            "R",
            "\u{feff}package R {}\npackage Q;\n",
        ),
    ];
    let failures: Vec<String> = cases
        .iter()
        .enumerate()
        .filter_map(|(i, (language, source, from, to, expected))| {
            let printed = renamed(*language, source, from, to);
            (printed != *expected)
                .then(|| format!("case {i}:\nexpected:\n{expected}\nprinted:\n{printed}"))
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

#[test]
fn a_string_with_two_slashes_does_not_make_a_body_expression_a_block() {
    // `//` in a string or a name is no note (KerML 8.2.2.1, 8.2.2.5): the body stays inline, as
    // the formatter writes it
    let source = "feature f = xs->select { in x; x == \"a//b\" };\n";
    let (_, lowered) = model(Language::KerML, source);
    let printed = text::print(&lowered.graph, lowered.root, Language::KerML);
    assert!(
        printed.contains("{ in feature x; x == \"a//b\" }"),
        "printed:\n{printed}"
    );
}
