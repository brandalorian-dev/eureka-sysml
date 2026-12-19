// SPDX-License-Identifier: Apache-2.0
//! What the text tests share: lowering a text, and comparing two models (ADR 0030).
#![allow(dead_code)] // each test binary uses some of the helpers

use sysml_model::{Endpoint, FileId, Graph, Property};
use sysml_semantics::{lower, Lowered};
use sysml_syntax::{parse, Language};
use uuid::Uuid;

/// Parse and lower `text`, with ids from a counter: the syntax diagnostics and the model.
pub fn model(language: Language, text: &str) -> (Vec<String>, Lowered) {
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
pub fn difference(a: &Graph, b: &Graph) -> Option<String> {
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
