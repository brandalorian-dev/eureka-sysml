// SPDX-License-Identifier: Apache-2.0
//! Helpers of the lowering tests: lower a text, and show the graph below its root namespace as an
//! indented tree of elements, their attributes and their ends.

#![allow(dead_code)]

use expect_test::Expect;
use sysml_model::{Attr, ElementIx, Endpoint, FileId, Graph, Slot, Value};
use sysml_semantics::{lower, Lowered};
use sysml_syntax::{parse, Language};
use uuid::Uuid;

/// Parse `text`, which must have no syntax errors, and lower it.
pub fn lowered(language: Language, text: &str) -> Lowered {
    let p = parse(language, text);
    assert!(p.diagnostics().is_empty(), "{text}: {:?}", p.diagnostics());
    let mut n = 0u128;
    lower(FileId(0), language, &p.syntax(), &mut || {
        n += 1;
        Uuid::from_u128(n)
    })
}

/// An end as text: a name as written, `owner` for the element that owns the relationship, or the
/// metaclass of an element the relationship owns (a feature chain).
pub fn end(g: &Graph, rel: ElementIx, e: &Endpoint) -> String {
    match e {
        Endpoint::Name(n) => {
            let name = g.name(*n);
            let segments: Vec<&str> = name.segments.iter().map(|s| &**s).collect();
            format!(
                "{}{}",
                if name.global { "$::" } else { "" },
                segments.join("::")
            )
        }
        Endpoint::Element(x) if g.owning_related_element(rel) == Some(*x) => "owner".to_owned(),
        Endpoint::Element(x) => format!("<{}>", g.metaclass(*x).name()),
    }
}

pub fn dump(g: &Graph, ix: ElementIx, depth: usize, role: &str, out: &mut String) {
    let m = g.metaclass(ix);
    let mut line = format!("{}{role}{}", "  ".repeat(depth), m.name());
    for attr in Attr::ALL {
        for v in g.values(ix, *attr) {
            let v = match v {
                Value::Boolean(b) => b.to_string(),
                Value::String(s) => format!("{s:?}"),
                Value::Integer(i) => i.to_string(),
                Value::Real(r) => format!("{r:?}"),
                Value::Enumeration(e) => (*e).to_owned(),
            };
            line.push_str(&format!(" {}={v}", attr.name()));
        }
    }
    for (slot, ends) in [(Slot::Source, g.source(ix)), (Slot::Target, g.target(ix))] {
        if ends.is_empty() {
            continue;
        }
        let name = m
            .stored_attributes()
            .iter()
            .find(|a| a.slot == slot)
            .map_or("?", |a| a.name);
        let ends: Vec<String> = ends.iter().map(|e| end(g, ix, e)).collect();
        line.push_str(&format!(" {name}->{}", ends.join(",")));
    }
    out.push_str(&line);
    out.push('\n');
    for r in g.owned_relationships(ix) {
        dump(g, *r, depth + 1, "", out);
    }
    for e in g.owned_related_elements(ix) {
        dump(g, *e, depth + 1, "· ", out);
    }
}

/// Lower `text` and compare the graph, below the root namespace, with the snapshot.
pub fn check(language: Language, text: &str, expect: Expect) {
    let l = lowered(language, text);
    assert!(l.diagnostics.is_empty(), "{:?}", l.diagnostics);
    let mut out = String::new();
    for r in l.graph.owned_relationships(l.root) {
        dump(&l.graph, *r, 0, "", &mut out);
    }
    expect.assert_eq(&out);
}
