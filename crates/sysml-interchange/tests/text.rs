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
