// SPDX-License-Identifier: Apache-2.0
//! The formatter (step 1b.5, ADR 0030): it changes white space only, so every token and every
//! diagnostic of a source stays, a valid source lowers to the same model (its comments and
//! documentation included), and formatting is idempotent. That the printer's text is already
//! formatted is checked by `tests/text.rs`. `FORMAT=<source id>` shows the formatted text of the
//! sources whose id contains it.

mod common;

use common::{difference, model};
use sysml_interchange::text;
use sysml_syntax::{parse, Language, SyntaxKind};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

/// The tree of `text`: its nodes and tokens, without white space, and the later lines of a
/// comment or multiline note without their leading white space; and its diagnostics.
fn shape(language: Language, text: &str) -> (Vec<String>, Vec<&'static str>) {
    let p = parse(language, text);
    let tree = p
        .syntax()
        .descendants_with_tokens()
        .filter_map(|e| {
            if let Some(n) = e.as_node() {
                return Some(format!("{:?}", n.kind()));
            }
            let t = e.as_token()?;
            (t.kind() != SyntaxKind::Whitespace).then(|| {
                let lines: Vec<&str> = t
                    .text()
                    .lines()
                    .enumerate()
                    .map(|(i, l)| if i == 0 { l } else { l.trim_start() })
                    .collect();
                lines.join("\n")
            })
        })
        .collect();
    let codes = p.diagnostics().iter().map(|d| d.code).collect();
    (tree, codes)
}

/// Whether formatting `source` keeps it: `None`, or what goes wrong.
fn check(language: Language, id: &str, source: &str, valid: bool) -> Option<String> {
    let formatted = text::format(source, language);
    if std::env::var("FORMAT").is_ok_and(|p| id.contains(&p)) {
        eprintln!("=== {id}\n{formatted}");
    }
    if shape(language, source) != shape(language, &formatted) {
        return Some(format!(
            "{id}: the formatted text parses otherwise\n{formatted}"
        ));
    }
    if valid {
        let (_, a) = model(language, source);
        let (_, b) = model(language, &formatted);
        if let Some(d) = difference(&a.graph, &b.graph) {
            return Some(format!("{id}: the formatted text lowers otherwise: {d}"));
        }
    }
    if text::format(&formatted, language) != formatted {
        return Some(format!("{id}: formatting is not idempotent\n{formatted}"));
    }
    // white space at the end of a line of a comment is in its body; of a note, kept
    let p = parse(language, &formatted);
    let outside: String = p
        .syntax()
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .map(|t| match t.kind() {
            SyntaxKind::RegularComment | SyntaxKind::MultilineNote | SyntaxKind::SingleLineNote => {
                "_".to_owned()
            }
            _ => t.text().to_owned(),
        })
        .collect();
    if outside.lines().any(|l| l.ends_with([' ', '\t'])) {
        return Some(format!("{id}: a line ends with white space\n{formatted}"));
    }
    None
}

fn language(l: sysml_corpus::Language) -> Language {
    match l {
        sysml_corpus::Language::KerML => Language::KerML,
        sysml_corpus::Language::SysML => Language::SysML,
    }
}

#[test]
fn formatting_the_corpus_keeps_it_and_is_idempotent() {
    // the 36 KerML and 58 SysML library files and SimpleVehicleModel
    let corpus = sysml_corpus::Corpus::load().unwrap();
    let mut files = 0;
    let mut failures = Vec::new();
    for s in corpus.sources() {
        files += 1;
        failures.extend(check(language(s.language), &s.id, &s.text, true));
    }
    assert_eq!(files, 95);
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

#[test]
fn formatting_the_snippets_keeps_them_and_is_idempotent() {
    // every snippet, the invalid ones too: their diagnostics stay
    let mut snippets = 0;
    let mut failures = Vec::new();
    for s in sysml_corpus::snippets().unwrap() {
        snippets += 1;
        let valid = s.expect == sysml_corpus::Expectation::Valid;
        failures.extend(check(
            language(s.source.language),
            &s.source.id,
            &s.source.text,
            valid,
        ));
    }
    assert!(snippets >= 510, "{snippets} snippets");
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

#[test]
fn formatting_the_synthetic_models_keeps_them_and_is_idempotent() {
    // the 1k model and the 50k working set (ADR 0007)
    let mut failures = Vec::new();
    for target in [1_000, 50_000] {
        let synthetic = sysml_synth::generate(&sysml_synth::Config::with_target_elements(target));
        assert!(!synthetic.files.is_empty());
        for f in &synthetic.files {
            let id = format!("synthetic {target}: {}", f.name);
            failures.extend(check(Language::SysML, &id, &f.text, true));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

#[test]
fn the_layout_of_what_the_printer_does_not_write() {
    // what the source chose and the model does not hold: blank lines between members, notes
    // where they are, comments moved with their lines; and text that does not parse
    let cases: [(Language, &str, &str); 13] = [
        // members on lines of their own, one blank line kept of several, none at a body's ends
        (
            Language::KerML,
            "package P{\n\n  class A;class B ;\n\n\n\n  class C{}\n\n}",
            "package P {\n    class A;\n    class B;\n\n    class C {}\n}\n",
        ),
        // a note after a token stays on its line; a note on a line of its own goes with what
        // follows it; a break inside a member indents what follows
        (
            Language::KerML,
            "package P { // p\n// before A\nclass A; //* after A */\nfeature x // x\n: A;\n}",
            "package P { // p\n    // before A\n    class A; //* after A */\n    feature x // x\n        : A;\n}\n",
        ),
        // a comment's later lines move with its first; its body stays (KerML 8.2.3.3.2)
        (
            Language::KerML,
            "package P {\n        /*\n         * a\n         *   b\n         */\nclass A;\n}",
            "package P {\n    /*\n     * a\n     *   b\n     */\n    class A;\n}\n",
        ),
        // punctuation: names, chains, multiplicities, invocations, prefix operators, short names
        (
            Language::KerML,
            "feature < x > y [ 0 .. * ] : A :: B = f ( a . b , - c , 1 .. 2 ) ;",
            "feature <x> y [0..*] : A::B = f(a.b, -c, 1 .. 2);\n",
        ),
        // a body expression is on one line, unless it holds a comment
        (
            Language::KerML,
            "feature x = xs -> select {\n in y; y\n};\nfeature z = xs->select { /* c */ in y; y };",
            "feature x = xs->select { in y; y };\nfeature z = xs->select {\n    /* c */\n    in y;\n    y\n};\n",
        ),
        // a member with a body of its own makes a block of a body expression, unless that body
        // is a body expression's too
        (
            Language::KerML,
            "feature x = { in a; feature y { feature z; } a };\nfeature w = xs->select { in y; ys->exists { in z; z } };",
            "feature x = {\n    in a;\n    feature y {\n        feature z;\n    }\n    a\n};\nfeature w = xs->select { in y; ys->exists { in z; z } };\n",
        ),
        // `then` and the member after it (SysML 8.2.2.17.8)
        (
            Language::SysML,
            "action def A { action a;\nthen\naction b; }",
            "action def A {\n    action a;\n    then action b;\n}\n",
        ),
        // metadata, filters and units (SysML 8.2.2.27, KerML 8.2.3.4.2, 8.2.5.8.1)
        (
            Language::SysML,
            "package P { import Q :: * [ @ M ] ; # M part p { @ M ; } attribute m = 2 [ kg ] ; }",
            "package P {\n    import Q::*[@ M];\n    #M part p {\n        @M;\n    }\n    attribute m = 2[kg];\n}\n",
        ),
        // text that does not parse keeps its tokens and its diagnostics
        (
            Language::KerML,
            "package P {  class ;  feature x : ; ",
            "package P {\n    class;\n    feature x :;\n",
        ),
        // lines end with the source's line terminator, as its comments' lines do (KerML 8.2.2.1)
        (
            Language::KerML,
            "package P {\r\n/* a\r\n * b */ class A;}",
            "package P {\r\n    /* a\r\n     * b */\r\n    class A;\r\n}\r\n",
        ),
        // a comment keeps its own line terminators, which are in its body
        (
            Language::KerML,
            "package P {\n/* a\r\n b */\n}",
            "package P {\n    /* a\r\n     b */\n}\n",
        ),
        // a byte-order mark takes no column: a comment after it stays where it is (ADR 0013)
        (
            Language::KerML,
            "\u{feff}/* a\n    b */ package P;",
            "\u{feff}/* a\n    b */\npackage P;\n",
        ),
        // a byte-order mark stays first (ADR 0013); nothing but white space is nothing
        (Language::KerML, "\u{feff}package P;", "\u{feff}package P;\n"),
    ];
    let failures: Vec<String> = cases
        .iter()
        .enumerate()
        .filter_map(|(i, (language, source, expected))| {
            let formatted = text::format(source, *language);
            let failure = (formatted != *expected)
                .then(|| format!("case {i}:\nexpected:\n{expected}\nformatted:\n{formatted}"));
            failure.or_else(|| check(*language, &format!("case {i}"), source, false))
        })
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
    assert_eq!(text::format(" \n\t\n", Language::KerML), "");
}
