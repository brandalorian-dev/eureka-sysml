// SPDX-License-Identifier: Apache-2.0
//! The lowering of the 36 KerML and 58 SysML library files against the abstract syntax the OMG pilot
//! implementation built from them: its XMI serialization (the oracle of ADR 0009), used as a
//! behavioral reference (CLAUDE.md).
//!
//! Both are rendered as canonical lines, one per element in ownership order: the depth, the role
//! (`rel` for an `ownedRelationship`, `el` for an `ownedRelatedElement`), the metaclass, the
//! attributes that differ from their default, and which relationship ends are present. The values
//! of the ends are left out: resolving names is step 1a.7. The differences that come from a
//! reading of the spec are listed, with their reason, in ADR 0018 and in `ACCEPTED` below.

#[path = "../../sysml-model/xmi.rs"]
#[allow(dead_code)]
mod xmi;

use sysml_model::{Attr, ElementIx, FileId, Graph, Metaclass, PropertyKind, Slot, Value};
use sysml_syntax::{parse, Language};
use uuid::Uuid;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

/// The canonical line of an element: its attributes and ends.
fn line(
    depth: usize,
    role: &str,
    metaclass: &str,
    attrs: Vec<(String, String)>,
    ends: Vec<String>,
) -> String {
    let mut attrs = attrs;
    attrs.sort();
    let mut ends = ends;
    ends.sort();
    ends.dedup();
    let attrs: Vec<String> = attrs
        .into_iter()
        .map(|(k, v)| format!("{k}={v:?}"))
        .collect();
    format!(
        "{}{role} {metaclass}{}{}",
        "  ".repeat(depth),
        attrs.iter().map(|a| format!(" {a}")).collect::<String>(),
        ends.iter().map(|e| format!(" ->{e}")).collect::<String>()
    )
}

/// Whether a value is the metamodel default, or the implicit default of the XMI serialization
/// (EMF leaves out `false`, `0` and unset values).
fn is_default(metaclass: Metaclass, name: &str, value: &str) -> bool {
    let default = metaclass
        .stored_attributes()
        .iter()
        .find(|a| a.name == name)
        .and_then(|a| a.default);
    match default {
        Some(d) => d == value,
        None => value == "false" || value == "0" || value == "0.0",
    }
}

fn kind(metaclass: Metaclass, name: &str) -> Option<PropertyKind> {
    metaclass
        .stored_attributes()
        .iter()
        .find(|a| a.name == name)
        .map(|a| a.kind)
}

/// A Real as the oracle and our values both print it.
fn real(text: &str) -> String {
    text.parse::<f64>()
        .map_or_else(|_| text.to_owned(), |r| format!("{r:?}"))
}

fn ours(g: &Graph, ix: ElementIx, depth: usize, role: &str, out: &mut Vec<(String, ElementIx)>) {
    let m = g.metaclass(ix);
    let mut attrs = Vec::new();
    for attr in Attr::ALL {
        for v in g.values(ix, *attr) {
            let text = match v {
                Value::Boolean(b) => b.to_string(),
                Value::String(s) => s.to_string(),
                Value::Integer(i) => i.to_string(),
                Value::Real(r) => format!("{r:?}"),
                Value::Enumeration(e) => (*e).to_owned(),
            };
            if !is_default(m, attr.name(), &text) {
                attrs.push((attr.name().to_owned(), text));
            }
        }
    }
    // The name of an end is the most specific stored attribute for its slot (`type` for the
    // target of a FeatureTyping).
    let end_name = |slot: Slot| {
        m.stored_attributes()
            .iter()
            .find(|a| a.slot == slot)
            .map(|a| a.name.to_owned())
    };
    let mut ends = Vec::new();
    if !g.source(ix).is_empty() {
        ends.extend(end_name(Slot::Source));
    }
    if !g.target(ix).is_empty() {
        ends.extend(end_name(Slot::Target));
    }
    out.push((line(depth, role, m.name(), attrs, ends), ix));
    for r in g.owned_relationships(ix) {
        ours(g, *r, depth + 1, "rel", out);
    }
    for e in g.owned_related_elements(ix) {
        ours(g, *e, depth + 1, "el", out);
    }
}

/// The oracle's lines below `node`. `owner` is the metaclass of the element that owns `node`'s
/// owning relationship, when `node` is an owned related element.
fn theirs(
    node: &xmi::Node,
    depth: usize,
    role: &str,
    owner: Option<Metaclass>,
    place: Place,
    out: &mut Vec<String>,
) {
    let name = node
        .attr("xsi:type")
        .unwrap_or(&node.tag)
        .trim_start_matches("sysml:");
    let mut m = Metaclass::parse(name).unwrap_or_else(|| panic!("unknown metaclass {name}"));
    // The pilot builds the succession of a transition usage as a SuccessionAsUsage;
    // TransitionSuccession is a Succession (SysML 8.2.2.18.3, 8.4.14.3; ADR 0027).
    if m == Metaclass::SuccessionAsUsage && owner == Some(Metaclass::TransitionUsage) {
        m = Metaclass::Succession;
    }
    let mut attrs = Vec::new();
    let mut ends = Vec::new();
    for (k, v) in &node.attrs {
        if k.contains(':') || k == "elementId" {
            continue;
        }
        match kind(m, k) {
            Some(PropertyKind::Reference { .. }) => ends.push(k.clone()),
            Some(PropertyKind::Real) => attrs.push((k.clone(), real(v))),
            _ if is_default(m, k, v) => {}
            _ if k == "isComposite"
                && m == Metaclass::Succession
                && owner == Some(Metaclass::TransitionUsage) => {}
            // The pilot gives the payload parameter of a transition usage the name of the
            // trigger's payload; its effective name is that name (SysML 8.4.14.3), so it declares
            // none (ADR 0027).
            _ if k == "declaredName" && role == "el" && place == Place::Payload => {}
            // The pilot makes some features of attribute definitions and usages composite (`assert
            // constraint` in `Quantities.sysml`, `item :>> elements` in `SpatialItems.sysml`);
            // SysML 8.3.7.2 validateAttributeDefinitionFeatures and 8.3.7.3
            // validateAttributeUsageFeatures require every one to be non-composite, so the
            // lowering makes none composite, and the comparison leaves `isComposite` out for them
            // (ADR 0027).
            _ if k == "isComposite"
                && owner.is_some_and(|o| {
                    o.specializes(Metaclass::AttributeDefinition)
                        || o.specializes(Metaclass::AttributeUsage)
                }) => {}
            _ => attrs.push((k.clone(), v.clone())),
        }
    }
    for c in &node.children {
        if c.attr("href").is_some() {
            ends.push(c.tag.clone());
        }
    }
    out.push(line(depth, role, m.name(), attrs, ends));
    // An element owns its relationships; a relationship's related elements are owned through it
    // by the element that owns it.
    let child_owner = if role == "rel" { owner } else { Some(m) };
    let rels: Vec<&xmi::Node> = node.children("ownedRelationship").collect();
    let first_parameter = rels
        .iter()
        .position(|r| xsi_type(r) == "ParameterMembership");
    for (i, c) in rels.iter().enumerate() {
        let parameter = xsi_type(c) == "ParameterMembership";
        // The payload parameter comes right before the trigger (SysML 8.2.2.18.3), and the
        // target parameter is an assignment's first (8.2.2.17.5).
        let child_place = if m == Metaclass::TransitionUsage
            && parameter
            && rels.get(i + 1).is_some_and(|n| {
                xsi_type(n) == "TransitionFeatureMembership" && n.attr("kind") == Some("trigger")
            }) {
            Place::Payload
        } else if m == Metaclass::AssignmentActionUsage && first_parameter == Some(i) {
            Place::Target
        } else {
            Place::Other
        };
        if implied_by_pilot(node, place, c).is_none() {
            theirs(c, depth + 1, "rel", child_owner, child_place, out);
        }
    }
    // A relationship passes its place to its related element.
    let el_place = if role == "rel" { place } else { Place::Other };
    for c in node.children("ownedRelatedElement") {
        theirs(c, depth + 1, "el", child_owner, el_place, out);
    }
}

/// Where an oracle element is, for the differences that depend on it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    /// The payload parameter of a transition usage.
    Payload,
    /// The target parameter of an assignment action usage.
    Target,
    Other,
}

fn xsi_type(n: &xmi::Node) -> &str {
    n.attr("xsi:type")
        .unwrap_or_default()
        .trim_start_matches("sysml:")
}

/// The single owned related element of a relationship, if it has one.
fn related_element(rel: &xmi::Node) -> Option<&xmi::Node> {
    let mut els = rel.children("ownedRelatedElement");
    let e = els.next()?;
    els.next().is_none().then_some(e)
}

/// Owned relationships of the oracle that the lowering does not build, and why (ADR 0027): the
/// pilot adds them, but they are implied elements, which no production of SysML 8.2.2 synthesizes
/// and step 1b.3 adds with the semantics. They are left out of the oracle's lines with their
/// subtrees, so that any other difference still fails. `owner`, at `place`, owns `rel`.
fn implied_by_pilot(owner: &xmi::Node, place: Place, rel: &xmi::Node) -> Option<&'static str> {
    let e = related_element(rel)?;
    let empty = |n: &xmi::Node| n.children.iter().all(|c| c.tag != "ownedRelationship");
    match (xsi_type(rel), xsi_type(e)) {
        // The empty multiplicity of an individual definition is written by its production
        // (EmptyMultiplicityMember, SysML 8.2.2.9.1), so it is compared; the implied default is a
        // usage's or a connector end's.
        ("OwningMembership", "Multiplicity")
            if empty(e) && !xsi_type(owner).ends_with("Definition") =>
        {
            Some(
                "the pilot gives a feature the default multiplicity [1..1] that SysML 7.6.3 \
             describes (an attribute, item, part or port usage owned by a type, with no owned \
             subsetting or redefinition) and a connector end has, as an empty Multiplicity whose \
             subsetting of Base::exactlyOne is implied: an implied element, of step 1b.3",
            )
        }
        // The target parameter of an assignment: its redefinition of
        // `AssignmentAction::target::startingAt`, owning that of `accessedFeature`.
        ("FeatureMembership", "ReferenceUsage")
            if place == Place::Target
                && e.attr("declaredName").is_none()
                && e.children("ownedRelationship").count() == 1
                && e.children("ownedRelationship").all(|r| {
                    xsi_type(r) == "FeatureMembership"
                        && related_element(r).is_some_and(|f| {
                            xsi_type(f) == "ReferenceUsage" && empty(f) && f.attr("declaredName").is_none()
                        })
                }) =>
        {
            Some(
                "the pilot gives the target parameter of an assignment the redefinitions of \
                 startingAt and accessedFeature that checkAssignmentActionUsageStartingAtRedefinition \
                 and checkAssignmentActionUsageAccessedFeatureRedefinition (SysML 8.3.17.5) imply: \
                 implied elements, of step 1b.3",
            )
        }
        // A source succession's end at the occurrence it leads to.
        ("EndFeatureMembership", "ReferenceUsage")
            if xsi_type(owner) == "SuccessionAsUsage"
                && e.children("ownedRelationship")
                    .all(|r| xsi_type(r) != "ReferenceSubsetting")
                && owner
                    .children("ownedRelationship")
                    .filter(|r| xsi_type(r) == "EndFeatureMembership")
                    .position(|r| std::ptr::eq(r, rel))
                    .is_some_and(|i| i > 0) =>
        {
            Some(
                "the pilot gives a source succession a second end, at the usage it leads to; \
                 SourceSuccession synthesizes only its SourceEndMember (SysML 8.2.2.9.3), and the \
                 target is found with the semantics (SysML 7.17.4): an implied element, of step 1b.3",
            )
        }
        // An empty reference usage at the end of a transition usage.
        ("FeatureMembership", "ReferenceUsage")
            if xsi_type(owner) == "TransitionUsage" && empty(e) && e.attr("declaredName").is_none() =>
        {
            Some(
                "the pilot gives a transition usage a last FeatureMembership of an empty \
                 ReferenceUsage, which no production of SysML 8.2.2.18.3 synthesizes and no \
                 constraint of 8.3.18.9 implies",
            )
        }
        ("ObjectiveMembership", "RequirementUsage")
            if e.attr("declaredName").is_none()
                && e.children("ownedRelationship")
                    .all(|r| xsi_type(r) == "SubjectMembership") =>
        {
            Some(
                "the pilot gives a case without an objective an empty one, which \
                 checkRequirementUsageObjectiveRedefinition (SysML 8.3.21.9) implies to redefine \
                 the objective of the case it specializes: an implied element, of step 1b.3; \
                 objectiveRequirement is [0..1], so a case need not have one",
            )
        }
        _ => None,
    }
}

/// Differences between the lowering and the oracle that come from a reading of the spec
/// (ADR 0018): what the oracle's line has, what the lowering has instead, and why. The oracle's
/// lines are rewritten by these before the comparison, so that any other difference still fails.
const ACCEPTED: &[(&str, &str, &str)] = &[(
    "rel ParameterMembership visibility=\"private\"",
    "rel ParameterMembership",
    "the pilot makes the membership of an argument private; KerML 8.2.5.8.1 (ArgumentMember) \
     sets no visibility, so it is the default, public",
), (
    "el Feature declaredName=\"\"",
    "el Feature",
    "the pilot names the sourceTargetFeature of a FeatureChainExpression with the empty string; \
     KerML 8.3.4.8.4 gives it no name",
)];

/// The same for our lines: what the lowering has, what the oracle has instead, and why.
const ACCEPTED_OURS: &[(&str, &str, &str)] = &[(
    "\\r\\n",
    "\\n",
    "a comment body keeps its line terminators as entered (KerML 8.2.3.3.2, Note 2), so a CR LF \
     stays one; the pilot stores an LF",
)];

/// The first difference between the lowering of `s` and the oracle at `xmi`, if any.
fn difference(s: &sysml_corpus::Source, xmi: &str) -> Option<String> {
    let language = match s.language {
        sysml_corpus::Language::KerML => Language::KerML,
        sysml_corpus::Language::SysML => Language::SysML,
    };
    let p = parse(language, &s.text);
    let mut n = 0u128;
    let lowered = sysml_semantics::lower(FileId(0), language, &p.syntax(), &mut || {
        n += 1;
        Uuid::from_u128(n)
    });
    assert!(
        lowered.diagnostics.is_empty(),
        "{}: {:?}",
        s.id,
        lowered.diagnostics
    );
    let mut lines = Vec::new();
    ours(&lowered.graph, lowered.root, 0, "root", &mut lines);
    let (mut got, elements): (Vec<String>, Vec<ElementIx>) = lines.into_iter().unzip();
    for line in &mut got {
        for (ours, theirs, _) in ACCEPTED_OURS {
            if line.contains(ours) {
                *line = line.replace(ours, theirs);
            }
        }
    }

    let xml = sysml_corpus::read_spec(xmi).unwrap();
    let root = xmi::parse(std::str::from_utf8(&xml).unwrap());
    let mut expected = Vec::new();
    theirs(&root, 0, "root", None, Place::Other, &mut expected);

    for line in &mut expected {
        for (theirs, ours, _) in ACCEPTED {
            if line.contains(theirs) {
                *line = line.replace(theirs, ours);
            }
        }
    }
    let first = got
        .iter()
        .zip(&expected)
        .position(|(g, e)| g != e)
        .or_else(|| (got.len() != expected.len()).then(|| got.len().min(expected.len())))?;
    let from = first.saturating_sub(6);
    // The source text of the nearest element of ours before the difference.
    let text = elements[..first.min(elements.len())]
        .iter()
        .rev()
        .find_map(|e| lowered.graph.span(*e))
        .map(|sp| {
            s.text[sp.start as usize..sp.end as usize]
                .chars()
                .take(160)
                .collect::<String>()
        })
        .unwrap_or_default();
    Some(format!(
        "{} (element {first} of {}), near `{}`:\n  expected:\n{}\n  got:\n{}",
        s.id,
        expected.len(),
        text.replace('\n', " "),
        expected[from..(first + 2).min(expected.len())].join("\n"),
        got[from..(first + 2).min(got.len())].join("\n")
    ))
}

#[test]
fn the_kerml_library_lowers_as_the_oracle() {
    let corpus = sysml_corpus::Corpus::load().unwrap();
    let mut failures = Vec::new();
    let mut files = 0;
    for s in corpus.sources() {
        if s.language != sysml_corpus::Language::KerML {
            continue;
        }
        files += 1;
        failures.extend(difference(s, &sysml_corpus::kerml_library_xmi(&s.id)));
    }
    assert_eq!(files, 36);
    assert!(
        failures.is_empty(),
        "{} of 36 files differ:\n\n{}",
        failures.len(),
        failures.join("\n\n")
    );
}

/// SysML library files whose lowering still differs from the oracle, with the clauses whose
/// productions they need first (step 1b.2 is done in four parts by clause group, as step 1b.1 was).
/// Each must still differ, so that the list shrinks as the parts land.
const PENDING: &[(&str, &str)] = &[(
    "SysML Systems Library/Views.sysml",
    "the subject of a satisfy (SysML 8.2.2.21.2), the fourth part",
)];

#[test]
fn the_sysml_library_lowers_as_the_oracle() {
    // SysML 8.2.2: the 58 SysML library files against the pilot's `.sysmlx` (step 1b.2).
    let corpus = sysml_corpus::Corpus::load().unwrap();
    let mut failures = Vec::new();
    let mut files = 0;
    for s in corpus.sources() {
        let Some(xmi) = sysml_corpus::sysml_library_xmi(&s.id) else {
            continue;
        };
        files += 1;
        let difference = difference(s, &xmi);
        match (PENDING.iter().any(|(id, _)| *id == s.id), difference) {
            (false, Some(d)) => failures.push(d),
            (true, None) => failures.push(format!(
                "{} now lowers as the oracle: take it off PENDING",
                s.id
            )),
            _ => {}
        }
    }
    assert_eq!(files, 58);
    assert!(
        failures.is_empty(),
        "{} of 58 files:\n\n{}",
        failures.len(),
        failures.join("\n\n")
    );
}
