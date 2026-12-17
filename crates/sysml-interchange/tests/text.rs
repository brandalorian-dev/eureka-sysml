// SPDX-License-Identifier: Apache-2.0
//! The canonical printer (KerML 10.2, step 1b.5, ADR 0030): text → model → text is stable. Each
//! source is parsed and lowered; its model is printed without the source; the printed text parses
//! without diagnostics and lowers to an equivalent model; and printing that model gives the same
//! text again.
//!
//! Two models are equivalent when they have the same elements in the same order, each with the
//! same metaclass and the same value for every stored attribute: values with their metamodel
//! defaults (so `public` written or left out is the same), names by their segments, and elements
//! by position. Spans and ids are not compared. `PRINT=<source id>` shows the printed text of the
//! sources whose id contains it.

use sysml_interchange::text;
use sysml_model::{ElementIx, Endpoint, FileId, Graph, Property};
use sysml_semantics::{lower, Lowered};
use sysml_syntax::{parse, Language};
use uuid::Uuid;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

/// Parse and lower `text`, with ids from a counter: the syntax diagnostics and the model.
fn model(language: Language, text: &str) -> (Vec<String>, Lowered) {
    let p = parse(language, text);
    let diagnostics = p
        .diagnostics()
        .iter()
        .map(|d| {
            let at = usize::from(d.range.start());
            let line_start = text[..at].rfind('\n').map_or(0, |i| i + 1);
            let line_end = text[at..].find('\n').map_or(text.len(), |i| at + i);
            format!(
                "{}: {} in `{}`",
                d.code,
                d.message,
                &text[line_start..line_end]
            )
        })
        .collect();
    let mut n = 0u128;
    let lowered = lower(FileId(0), language, &p.syntax(), &mut || {
        n += 1;
        Uuid::from_u128(n)
    });
    (diagnostics, lowered)
}

/// The first difference between two models, if any.
fn difference(a: &Graph, b: &Graph) -> Option<String> {
    // The first element of another metaclass shows where the elements diverge.
    if let Some(x) = a
        .elements()
        .take(b.len())
        .find(|x| a.metaclass(*x) != b.metaclass(*x))
    {
        return Some(format!(
            "#{}: {} then {}",
            x.index(),
            a.metaclass(x).name(),
            b.metaclass(x).name()
        ));
    }
    let end = |g: &Graph, e: &Endpoint| match e {
        Endpoint::Element(x) => format!("#{}", x.index()),
        Endpoint::Name(n) => {
            let q = g.name(*n);
            format!(
                "{}{}",
                if q.global { "$::" } else { "" },
                q.segments.join("::")
            )
        }
    };
    for x in a.elements().take(b.len()) {
        let (ma, mb) = (a.metaclass(x), b.metaclass(x));
        if ma != mb {
            return Some(format!("#{}: {} then {}", x.index(), ma.name(), mb.name()));
        }
        for attr in ma.stored_attributes() {
            let same = match (a.get(x, attr.name), b.get(x, attr.name)) {
                (Some(Property::References(p)), Some(Property::References(q))) => {
                    p.len() == q.len() && p.iter().zip(q).all(|(e, f)| end(a, e) == end(b, f))
                }
                (p, q) => p == q,
            };
            if !same {
                return Some(format!(
                    "#{} {} {}: {:?} then {:?}",
                    x.index(),
                    ma.name(),
                    attr.name,
                    a.get(x, attr.name),
                    b.get(x, attr.name)
                ));
            }
        }
    }
    (a.len() != b.len()).then(|| format!("{} elements, then {}", a.len(), b.len()))
}

/// Whether `source` survives text → model → text: `None`, or what goes wrong.
fn round_trip(language: Language, id: &str, source: &str) -> Option<String> {
    let (_, original) = model(language, source);
    let printed = text::print(&original.graph, original.root, language);
    if std::env::var("PRINT").is_ok_and(|p| id.contains(&p)) {
        eprintln!("=== {id}\n{printed}");
    }
    let (diagnostics, reparsed) = model(language, &printed);
    if !diagnostics.is_empty() {
        return Some(format!(
            "{id}: the printed text does not parse: {}\n{printed}",
            diagnostics.join("; ")
        ));
    }
    if let Some(d) = difference(&original.graph, &reparsed.graph) {
        let at = |g: &Graph, ix: usize| {
            g.span(ElementIx::from_index(ix))
                .map(|s| (s.start as usize, s.end as usize))
        };
        let index: Option<usize> = d
            .strip_prefix('#')
            .and_then(|r| r.split([' ', ':']).next())
            .and_then(|n| n.parse().ok());
        let context = index
            .and_then(|i| Some((at(&original.graph, i)?, at(&reparsed.graph, i))))
            .map(|((s, e), r)| {
                let printed_at = r
                    .map(|(s, e)| printed[s..e.min(printed.len())].to_owned())
                    .unwrap_or_default();
                format!("\nwritten: {}\nprinted: {printed_at}", &source[s..e])
            })
            .unwrap_or_default();
        return Some(format!(
            "{id}: the printed text lowers otherwise: {d}{context}"
        ));
    }
    let again = text::print(&reparsed.graph, reparsed.root, language);
    if again != printed {
        return Some(format!("{id}: printing is not a fixpoint"));
    }
    None
}

#[test]
fn the_kerml_libraries_survive_text_to_model_to_text() {
    let corpus = sysml_corpus::Corpus::load().unwrap();
    let mut failures = Vec::new();
    let mut files = 0;
    for s in corpus
        .sources()
        .filter(|s| s.language == sysml_corpus::Language::KerML)
    {
        files += 1;
        failures.extend(round_trip(Language::KerML, &s.id, &s.text));
    }
    assert_eq!(files, 36);
    assert!(
        failures.is_empty(),
        "{} of 36 files:\n\n{}",
        failures.len(),
        failures.join("\n\n")
    );
}

#[test]
fn the_valid_kerml_snippets_survive_text_to_model_to_text() {
    let mut failures = Vec::new();
    let mut valid = 0;
    for s in sysml_corpus::snippets().unwrap() {
        if s.source.language != sysml_corpus::Language::KerML
            || s.expect != sysml_corpus::Expectation::Valid
        {
            continue;
        }
        valid += 1;
        failures.extend(round_trip(Language::KerML, &s.source.id, &s.source.text));
    }
    assert_eq!(valid, 191);
    assert!(
        failures.is_empty(),
        "{} of 191 snippets:\n\n{}",
        failures.len(),
        failures.join("\n\n")
    );
}

#[test]
fn the_sysml_libraries_and_simple_vehicle_model_survive_text_to_model_to_text() {
    // the 58 SysML library files and SimpleVehicleModel (SysML 8.2.2)
    let corpus = sysml_corpus::Corpus::load().unwrap();
    let mut failures = Vec::new();
    let mut files = 0;
    for s in corpus
        .sources()
        .filter(|s| s.language == sysml_corpus::Language::SysML)
    {
        files += 1;
        failures.extend(round_trip(Language::SysML, &s.id, &s.text));
    }
    assert_eq!(files, 59);
    assert!(
        failures.is_empty(),
        "{} of 59 files:\n\n{}",
        failures.len(),
        failures.join("\n\n")
    );
}

#[test]
fn the_valid_sysml_snippets_survive_text_to_model_to_text() {
    let mut failures = Vec::new();
    let mut valid = 0;
    for s in sysml_corpus::snippets().unwrap() {
        if s.source.language != sysml_corpus::Language::SysML
            || s.expect != sysml_corpus::Expectation::Valid
        {
            continue;
        }
        valid += 1;
        failures.extend(round_trip(Language::SysML, &s.source.id, &s.source.text));
    }
    assert_eq!(valid, 319);
    assert!(
        failures.is_empty(),
        "{} of 319 snippets:\n\n{}",
        failures.len(),
        failures.join("\n\n")
    );
}

#[test]
fn the_synthetic_models_survive_text_to_model_to_text() {
    // the 1k model and the 50k working set (ADR 0007), every element of them: the files lower to
    // the count Stats::elements gives
    let mut failures = Vec::new();
    for target in [1_000, 50_000] {
        let synthetic = sysml_synth::generate(&sysml_synth::Config::with_target_elements(target));
        let mut elements = 0;
        for f in &synthetic.files {
            let id = format!("synthetic {target}: {}", f.name);
            elements += model(Language::SysML, &f.text).1.graph.len();
            failures.extend(round_trip(Language::SysML, &id, &f.text));
        }
        assert_eq!(
            elements,
            synthetic.stats.elements(),
            "the {target}-element model"
        );
        assert!(
            elements >= target / 2,
            "the {target}-element model has {elements}"
        );
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

#[test]
fn what_the_corpus_does_not_show_survives_text_to_model_to_text() {
    // metadata in the body of an alias, an import and a standalone relationship, which have no
    // prefix metadata (KerML 8.2.3.1, 8.2.3.4); an end feature whose first member is no cross
    // feature (8.2.4.3.1); an unnamed multiplicity member where the declaration takes none
    // (8.2.4.2.1, 8.2.4.3.1); end features in a connector's body (8.2.5.5.1)
    let cases = [
        "package P { metaclass T; alias A for P { @T; } }",
        "package P { metaclass T; private import P::* { @T; } }",
        "package P { metaclass T; specialization subtype P :> P { @T; } }",
        "classifier C { end feature e { private member feature x { feature y; } } }",
        "class D; class C :> D { multiplicity [1]; }",
        "classifier C { feature x = 1 { multiplicity [1]; } }",
        "classifier C { feature a; feature x ordered chains a.a { multiplicity [1]; } }",
        "classifier T; connector c { end feature a : T; end feature b : T; }",
    ];
    let failures: Vec<String> = cases
        .iter()
        .enumerate()
        .filter_map(|(i, t)| round_trip(Language::KerML, &format!("case {i}"), t))
        .collect();
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

#[test]
fn what_the_corpus_does_not_show_survives_text_to_model_to_text_in_sysml() {
    // the members, prefixes and declarations of SysML 8.2.2 the corpus does not write, or not
    // in every form; each case is valid, and parses without diagnostics
    let cases = [
        // successions and the initial node (8.2.2.9.3, 8.2.2.13.3, 8.2.2.17.1, 8.2.2.17.8)
        "action def A { first start; then action x; then y; action y; first x then y; \
         succession s first x then y; }",
        // guarded and default target successions (8.2.2.17.8)
        "action def A { action x; decide d; if true then x; else x; first d if false then x; \
         succession s first d if true then x; }",
        // if, while, loop and for nodes (8.2.2.17.7)
        "action def A { if true { action b; } else if false { } else { action c; } \
         while true { action d; } until false; loop { } \
         for i : Integer in (1, 2) { action e; } if true action f { } }",
        // assignment, send, terminate and accept nodes (8.2.2.17.4–8.2.2.17.6)
        "part def S; action def A { attribute v; part p; assign v := 1; assign p.v := 2; \
         send v to p; send via p; send v via p to p; action s send v; terminate; terminate p; \
         accept at 1; accept s : S via p; accept after 5; accept when v > 1; \
         action ac accept S; }",
        // states: entry, do and exit, transitions and parallel states (8.2.2.18)
        "part def S; state def T parallel { } state def St { entry action e1; then off; \
         do send 1 to off; exit e1; state off; state on parallel { state a; state b; } \
         transition t first off accept S if true do send 2 to on then on; \
         transition first off then on; transition on then off; accept S then on; \
         if true then off; transition then on; \
         transition first on do action e2 { action e3; } then off; }",
        // an effect's body with a string like a comment, and with a comment deeper in it
        // (KerML 8.2.3.3.2)
        "state def St { state a; transition first a do action e { attribute s = \"/*\"; \
         action f; } then a; transition first a do action g { action h { /* c */ } } then a; }",
        // views: expose and render (8.2.2.26)
        "package P { metadata def M; view def VD; view v : VD { expose P::*; expose P::VD; \
         expose P::**[@M]; render asTreeDiagram; render rendering r; } }",
        // requirements and cases (8.2.2.21–8.2.2.25)
        "part def V; concern def C; requirement def R { subject v : V; actor a; \
         stakeholder s; assume constraint c { true } require r1; frame concern c2; \
         frame C; } requirement r : R { subject; } verification def VD { subject x; \
         objective { verify requirement q; verify r; } } use case def U { include U2; \
         include use case u3; } use case def U2; part w { satisfy r by w; \
         not satisfy R; assert not c; assert constraint c2 { true } } constraint c;",
        // `ref`, directions and the other usage prefixes (8.2.2.6.2)
        "part def A { ref part b; part c; port p { ref port q; port r; } attribute x; \
         derived attribute y; constant attribute z = 1; abstract part w; } \
         action def B { in x; out y; inout z; in part q; }",
        // individuals and portions (8.2.2.9)
        "individual part def I; individual def J; individual occurrence def K; \
         part p : I { snapshot part s; timeslice t; individual part u; }",
        // variations, variants and enumerations (8.2.2.6.3, 8.2.2.8)
        "part def V { variation part x { variant part a; variant b; variant ref c : V; } } \
         part b; enum def E { enum a; b; c = 1; }",
        // events and messages (8.2.2.9.2, 8.2.2.16)
        "item def Sig; occurrence def O { part a { event occurrence e; } part b { \
         event occurrence f; } message m of Sig from a.e to b.f; message n; \
         event a.e; message of Sig; abstract flow f2 from a.e to b.f; }",
        // connections, bindings, interfaces, allocations and flows (8.2.2.13–8.2.2.16)
        "part def P { part a { port x; } part b { port y; } part c; connect a to b; \
         connection k connect (a, b, c); bind a = b; binding bd bind a = b; \
         interface a.x to b.y; interface i connect a.x to b.y; allocate a to b; \
         allocation al allocate a to b; flow a.x to b.y; flow fl of Integer from a.x to b.y; \
         succession flow a.x to b.y; }",
        // metadata (8.2.2.27)
        "metadata def M { attribute x; } part p { @M { x = 1; } metadata m : M about p; \
         #M part q; #M y; ref #M z; }",
        // ends of connection and interface definitions (8.2.2.13.1, 8.2.2.14.1)
        "part def B; port def P; connection def C { end part a; end b : B; \
         end [1] ref c : B; } interface def I { end p : P; end q : ~P; }",
        // calculations and constraints (8.2.2.19, 8.2.2.20)
        "calc def C { in x : Real; return r : Real; x + 1 } constraint def K { in x : Real; \
         x > 0 } part p { calc c : C { in x = 1; } constraint k : K; }",
        // perform and exhibit (8.2.2.17.2, 8.2.2.18.2)
        "action def A; state def S; part p { action a : A; state s : S; perform a; \
         perform action b : A; exhibit s; exhibit state t : S; }",
        // the relationship bodies of aliases, imports and dependencies (8.2.2.2–8.2.2.5)
        "package P { metadata def M; alias A for P { @M; } private import P::* { @M; } \
         dependency from A to P { @M; } }",
    ];
    let mut failures = Vec::new();
    for (i, t) in cases.iter().enumerate() {
        let (diagnostics, _) = model(Language::SysML, t);
        if !diagnostics.is_empty() {
            failures.push(format!("case {i} is not valid: {}", diagnostics.join("; ")));
            continue;
        }
        failures.extend(round_trip(Language::SysML, &format!("case {i}"), t));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n\n"));
}

#[test]
fn nested_comments_are_indented_line_by_line() {
    // every line of a comment follows its nesting (ADR 0030); the body rules of KerML
    // 8.2.3.3.2 drop the white space before each ` * `
    let (_, m) = model(
        Language::KerML,
        "package P { class C { doc /* first\n * second*/ } }",
    );
    let printed = text::print(&m.graph, m.root, Language::KerML);
    assert!(
        printed.contains("        doc /*\n         * first\n         * second*/"),
        "{printed}"
    );
}
