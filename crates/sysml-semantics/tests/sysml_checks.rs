// SPDX-License-Identifier: Apache-2.0
//! The SysML semantic constraints (SysML 8.4; step 1b.3): one golden test per `check…`
//! constraint of `SysML.xmi`, named after it (`tests/sysml_checks_inventory.rs` checks).
//!
//! Each test takes a model to which the constraint applies and shows that the implied
//! relationship of its row of SysML 8.4.1 Tables 31–33 is in the overlay (ADR 0022) and that the
//! check then holds. Where the constraint names a library type, the check fails on the same model
//! without the libraries, so it is not satisfied by accident.

mod common;

use common::{sysml_model, sysml_model_with_library, Model};
use sysml_model::Attr;
use sysml_semantics::checks::Check;
use sysml_semantics::derived as d;
use sysml_semantics::sysml_checks as c;
use sysml_semantics::Global;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

/// An element as its qualified name, or its `path()`.
fn name(m: &Model, x: Global) -> String {
    d::qualified_name(&m.db, m.project, x)
        .as_deref()
        .map(str::to_owned)
        .unwrap_or_else(|| d::path(&m.db, m.project, x).to_string())
}

/// The implied relationships an element owns, as `Kind target`.
fn implied(m: &Model, x: Global) -> Vec<String> {
    let v = sysml_semantics::view(&m.db, m.project, x.file);
    v.all_owned_relationships(x.ix())
        .filter(|r| v.flag(*r, Attr::IsImplied))
        .map(|r| {
            let rel = Global {
                file: x.file,
                index: r.index() as u32,
            };
            let target = d::target(&m.db, m.project, rel);
            let t = target.first().map(|t| name(m, *t)).unwrap_or_default();
            format!("{} {t}", v.metaclass(r).name())
        })
        .collect()
}

fn holds(m: &Model, check: Check, x: Global) -> bool {
    check(&m.db, m.project, x)
}

/// In `text`, with the libraries, the element at `path` has the implied relationship `expected`
/// and satisfies the check.
fn implies(text: &str, path: &str, check: Check, expected: &str) -> Model {
    let m = sysml_model_with_library(text);
    let x = m.get(path);
    let i = implied(&m, x);
    assert!(i.iter().any(|s| s == expected), "{path}: {i:?}");
    assert!(holds(&m, check, x), "{path} violates the check");
    m
}

/// The golden test of a constraint whose target is a library type: `implies`, and the element
/// violates the check without the libraries.
fn golden(text: &str, path: &str, check: Check, expected: &str) {
    implies(text, path, check, expected);
    let bare = sysml_model(text);
    assert!(
        !holds(&bare, check, bare.get(path)),
        "{path} satisfies the check without the libraries"
    );
}

/// A check that does not apply holds, with or without the libraries.
fn not_applicable(text: &str, path: &str, check: Check) {
    let m = sysml_model(text);
    assert!(holds(&m, check, m.get(path)), "{path}");
    let m = sysml_model_with_library(text);
    assert!(holds(&m, check, m.get(path)), "{path}");
}

// ---- Definition and usage (SysML 8.3.6) ----

#[test]
fn check_usage_variation_definition_specialization() {
    // owningVariationDefinition <> null implies specializes(owningVariationDefinition): a variant
    // is typed by its variation definition (SysML 8.4.2.3)
    implies(
        "variation part def P { variant part p1; }",
        "P::p1",
        c::check_usage_variation_definition_specialization,
        "FeatureTyping P",
    );
    not_applicable(
        "part def P { part p1; }",
        "P::p1",
        c::check_usage_variation_definition_specialization,
    );
}

#[test]
fn check_usage_variation_usage_specialization() {
    // owningVariationUsage <> null implies specializes(owningVariationUsage): a variant subsets
    // its variation usage (SysML 8.4.2.3)
    implies(
        "variation part v { variant part p1; }",
        "v::p1",
        c::check_usage_variation_usage_specialization,
        "Subsetting v",
    );
    not_applicable(
        "part v { part p1; }",
        "v::p1",
        c::check_usage_variation_usage_specialization,
    );
}

#[test]
fn check_usage_variation_usage_type_featuring() {
    // owningVariationUsage <> null implies featuringType->asSet() =
    // owningVariationUsage.featuringType->asSet(): the variant is featured by A, as v is
    implies(
        "attribute def A { variation attribute v { variant attribute p1; } }",
        "A::v::p1",
        c::check_usage_variation_usage_type_featuring,
        "TypeFeaturing A",
    );
    // A variation usage that may time vary is featured by the snapshots of its owner (SysML
    // 8.4.2.2), and so is its variant.
    let m = sysml_model_with_library("part def A { variation part v { variant part p1; } }");
    let (v, p1) = (m.get("A::v"), m.get("A::v::p1"));
    let featuring = |x| d::featuring_type(&m.db, m.project, x).clone();
    assert!(!featuring(v).is_empty());
    assert_eq!(featuring(p1), featuring(v));
    assert!(holds(&m, c::check_usage_variation_usage_type_featuring, p1));
    not_applicable(
        "part def A { part v { part p1; } }",
        "A::v::p1",
        c::check_usage_variation_usage_type_featuring,
    );
}

// ---- Attributes (SysML 8.3.7) ----

#[test]
fn check_attribute_usage_specialization() {
    // specializesFromLibrary('Base::dataValues'), also for an attribute without a type
    golden(
        "attribute a;",
        "a",
        c::check_attribute_usage_specialization,
        "Subsetting Base::dataValues",
    );
}

// ---- Occurrences (SysML 8.3.9) ----

#[test]
fn check_event_occurrence_usage_specialization() {
    // an event occurrence usage of an occurrence definition or usage specializes
    // Occurrences::Occurrence::timeEnclosedOccurrences (SysML 8.4.5.3)
    golden(
        "occurrence o1; occurrence def O { event occurrence e ::> o1; }",
        "O::e",
        c::check_event_occurrence_usage_specialization,
        "Subsetting Occurrences::Occurrence::timeEnclosedOccurrences",
    );
    not_applicable(
        "occurrence o1; event occurrence e ::> o1;",
        "e",
        c::check_event_occurrence_usage_specialization,
    );
}

#[test]
fn check_occurrence_definition_individual_specialization() {
    // isIndividual implies specializesFromLibrary('Occurrences::Life')
    golden(
        "individual occurrence def I;",
        "I",
        c::check_occurrence_definition_individual_specialization,
        "Subclassification Occurrences::Life",
    );
    not_applicable(
        "occurrence def O;",
        "O",
        c::check_occurrence_definition_individual_specialization,
    );
}

#[test]
fn check_occurrence_definition_multiplicity_specialization() {
    // isIndividual implies multiplicity <> null and
    // multiplicity.specializesFromLibrary('Base::zeroOrOne'): the multiplicity that the grammar
    // gives an individual definition subsets zeroOrOne (SysML 8.4.5.1)
    let text = "individual occurrence def I;";
    let m = sysml_model_with_library(text);
    let multiplicity = m.get("I::Multiplicity#1");
    let i = implied(&m, multiplicity);
    assert!(i.iter().any(|s| s == "Subsetting Base::zeroOrOne"), "{i:?}");
    assert!(holds(
        &m,
        c::check_occurrence_definition_multiplicity_specialization,
        m.get("I")
    ));
    let bare = sysml_model(text);
    assert!(!holds(
        &bare,
        c::check_occurrence_definition_multiplicity_specialization,
        bare.get("I")
    ));
    not_applicable(
        "occurrence def O;",
        "O",
        c::check_occurrence_definition_multiplicity_specialization,
    );
}

#[test]
fn check_occurrence_usage_snapshot_specialization() {
    // portionKind = snapshot implies
    // specializesFromLibrary('Occurrences::Occurrence::snapshots') (SysML 8.4.5.2)
    golden(
        "occurrence def O { snapshot occurrence s; }",
        "O::s",
        c::check_occurrence_usage_snapshot_specialization,
        "Subsetting Occurrences::Occurrence::snapshots",
    );
    not_applicable(
        "occurrence def O { occurrence s; }",
        "O::s",
        c::check_occurrence_usage_snapshot_specialization,
    );
}

#[test]
fn check_occurrence_usage_specialization() {
    // specializesFromLibrary('Occurrences::occurrences')
    golden(
        "occurrence o;",
        "o",
        c::check_occurrence_usage_specialization,
        "Subsetting Occurrences::occurrences",
    );
}

#[test]
fn check_occurrence_usage_suboccurrence_specialization() {
    // a composite occurrence usage owned by a Class, an OccurrenceUsage or a Feature typed by a
    // Class specializes Occurrences::Occurrence::suboccurrences (SysML 8.4.5.2)
    golden(
        "occurrence def O { occurrence b; }",
        "O::b",
        c::check_occurrence_usage_suboccurrence_specialization,
        "Subsetting Occurrences::Occurrence::suboccurrences",
    );
    golden(
        "occurrence o { occurrence b; }",
        "o::b",
        c::check_occurrence_usage_suboccurrence_specialization,
        "Subsetting Occurrences::Occurrence::suboccurrences",
    );
    // a referential one is not a suboccurrence
    not_applicable(
        "occurrence def O { ref occurrence a; }",
        "O::a",
        c::check_occurrence_usage_suboccurrence_specialization,
    );
}

#[test]
fn check_occurrence_usage_time_slice_specialization() {
    // portionKind = timeslice implies
    // specializesFromLibrary('Occurrences::Occurrence::timeSlices') (SysML 8.4.5.2)
    golden(
        "occurrence def O { timeslice occurrence t; }",
        "O::t",
        c::check_occurrence_usage_time_slice_specialization,
        "Subsetting Occurrences::Occurrence::timeSlices",
    );
    not_applicable(
        "occurrence def O { snapshot occurrence s; }",
        "O::s",
        c::check_occurrence_usage_time_slice_specialization,
    );
}

// ---- Items (SysML 8.3.10) ----

#[test]
fn check_item_definition_specialization() {
    // specializesFromLibrary('Items::Item')
    golden(
        "item def I;",
        "I",
        c::check_item_definition_specialization,
        "Subclassification Items::Item",
    );
}

#[test]
fn check_item_usage_specialization() {
    // specializesFromLibrary('Items::items')
    golden(
        "item i;",
        "i",
        c::check_item_usage_specialization,
        "Subsetting Items::items",
    );
}

#[test]
fn check_item_usage_subitem_specialization() {
    // a composite item usage of an item definition or usage specializes Items::Item::subitems
    // (the OCL's `subitem`; ADR 0028)
    golden(
        "item def I { item s; }",
        "I::s",
        c::check_item_usage_subitem_specialization,
        "Subsetting Items::Item::subitems",
    );
    not_applicable(
        "item def I { ref item r; }",
        "I::r",
        c::check_item_usage_subitem_specialization,
    );
}

// ---- Parts (SysML 8.3.11) ----

#[test]
fn check_part_definition_specialization() {
    // specializesFromLibrary('Parts::Part')
    golden(
        "part def P;",
        "P",
        c::check_part_definition_specialization,
        "Subclassification Parts::Part",
    );
}

#[test]
fn check_part_usage_actor_specialization() {
    // an actor of a requirement specializes Requirements::RequirementCheck::actors, and of a case
    // Cases::Case::actors
    golden(
        "requirement def R { actor a; }",
        "R::a",
        c::check_part_usage_actor_specialization,
        "Subsetting Requirements::RequirementCheck::actors",
    );
    golden(
        "use case def U { actor a; }",
        "U::a",
        c::check_part_usage_actor_specialization,
        "Subsetting Cases::Case::actors",
    );
    not_applicable(
        "part def P { part a; }",
        "P::a",
        c::check_part_usage_actor_specialization,
    );
}

#[test]
fn check_part_usage_specialization() {
    // specializesFromLibrary('Parts::parts')
    golden(
        "part p;",
        "p",
        c::check_part_usage_specialization,
        "Subsetting Parts::parts",
    );
}

#[test]
fn check_part_usage_stakeholder_specialization() {
    // a stakeholder specializes Requirements::RequirementCheck::stakeholders
    golden(
        "requirement def R { stakeholder s; }",
        "R::s",
        c::check_part_usage_stakeholder_specialization,
        "Subsetting Requirements::RequirementCheck::stakeholders",
    );
    not_applicable(
        "part def P { part s; }",
        "P::s",
        c::check_part_usage_stakeholder_specialization,
    );
}

#[test]
fn check_part_usage_subpart_specialization() {
    // a composite part usage of an item definition or usage specializes Items::Item::subparts
    golden(
        "part def P { part q; }",
        "P::q",
        c::check_part_usage_subpart_specialization,
        "Subsetting Items::Item::subparts",
    );
    not_applicable(
        "part def P { ref part r; }",
        "P::r",
        c::check_part_usage_subpart_specialization,
    );
}

// ---- Ports (SysML 8.3.12) ----

#[test]
fn check_port_definition_specialization() {
    // specializesFromLibrary('Ports::Port')
    golden(
        "port def Q;",
        "Q",
        c::check_port_definition_specialization,
        "Subclassification Ports::Port",
    );
    // the conjugated port definition has no specialization of its own (KerML
    // validateSpecificationSpecificNotConjugated), and satisfies the check through its original
    // (SysML 8.4.8.1)
    let m = sysml_model_with_library("port def Q;");
    let conjugated = m.get("Q::ConjugatedPortDefinition#1");
    assert!(implied(&m, conjugated).is_empty());
    assert!(holds(
        &m,
        c::check_port_definition_specialization,
        conjugated
    ));
}

#[test]
fn check_port_usage_owned_port_specialization() {
    // a port usage of a part definition or usage specializes Parts::Part::ownedPorts
    golden(
        "part def P { port q; }",
        "P::q",
        c::check_port_usage_owned_port_specialization,
        "Subsetting Parts::Part::ownedPorts",
    );
    not_applicable(
        "port q;",
        "q",
        c::check_port_usage_owned_port_specialization,
    );
}

#[test]
fn check_port_usage_specialization() {
    // specializesFromLibrary('Ports::ports')
    golden(
        "port q;",
        "q",
        c::check_port_usage_specialization,
        "Subsetting Ports::ports",
    );
}

#[test]
fn check_port_usage_subport_specialization() {
    // a composite port usage of a port definition or usage specializes Ports::Port::subports
    golden(
        "port def Q { port s; }",
        "Q::s",
        c::check_port_usage_subport_specialization,
        "Subsetting Ports::Port::subports",
    );
    not_applicable(
        "port def Q { ref port r; }",
        "Q::r",
        c::check_port_usage_subport_specialization,
    );
}

// ---- Connections (SysML 8.3.13) ----

#[test]
fn check_connection_definition_binary_specialization() {
    // ownedEndFeature->size() = 2 implies specializesFromLibrary('Connections::BinaryConnection')
    // (the OCL's `BinaryConnections`; ADR 0028)
    golden(
        "connection def C { end part a; end part b; }",
        "C",
        c::check_connection_definition_binary_specialization,
        "Subclassification Connections::BinaryConnection",
    );
    not_applicable(
        "connection def T { end part a; end part b; end part c; }",
        "T",
        c::check_connection_definition_binary_specialization,
    );
}

#[test]
fn check_connection_definition_specializations() {
    // specializesFromLibrary('Connections::Connection')
    golden(
        "connection def C;",
        "C",
        c::check_connection_definition_specializations,
        "Subclassification Connections::Connection",
    );
}

#[test]
fn check_connection_usage_binary_specialization() {
    // ownedEndFeature->size() = 2 implies specializesFromLibrary('Connections::binaryConnections')
    golden(
        "part p; part q; connection k connect p to q;",
        "k",
        c::check_connection_usage_binary_specialization,
        "Subsetting Connections::binaryConnections",
    );
    not_applicable(
        "part p; part q; part r; connection k connect (p, q, r);",
        "k",
        c::check_connection_usage_binary_specialization,
    );
}

#[test]
fn check_connection_usage_specialization() {
    // specializesFromLibrary('Connections::connections')
    golden(
        "connection k;",
        "k",
        c::check_connection_usage_specialization,
        "Subsetting Connections::connections",
    );
}

// ---- Interfaces (SysML 8.3.14) ----

#[test]
fn check_interface_definition_binary_specialization() {
    // ownedEndFeature->size() = 2 implies specializesFromLibrary('Interfaces::BinaryInterface')
    golden(
        "port def P; interface def I { end port a : P; end port b : P; }",
        "I",
        c::check_interface_definition_binary_specialization,
        "Subclassification Interfaces::BinaryInterface",
    );
    not_applicable(
        "interface def I;",
        "I",
        c::check_interface_definition_binary_specialization,
    );
}

#[test]
fn check_interface_definition_specialization() {
    // specializesFromLibrary('Interfaces::Interface')
    golden(
        "interface def I;",
        "I",
        c::check_interface_definition_specialization,
        "Subclassification Interfaces::Interface",
    );
}

#[test]
fn check_interface_usage_binary_specialization() {
    // ownedEndFeature->size() = 2 implies specializesFromLibrary('Interfaces::binaryInterfaces')
    golden(
        "port p; port q; interface i connect p to q;",
        "i",
        c::check_interface_usage_binary_specialization,
        "Subsetting Interfaces::binaryInterfaces",
    );
    not_applicable(
        "interface i;",
        "i",
        c::check_interface_usage_binary_specialization,
    );
}

#[test]
fn check_interface_usage_specialization() {
    // specializesFromLibrary('Interfaces::interfaces')
    golden(
        "interface i;",
        "i",
        c::check_interface_usage_specialization,
        "Subsetting Interfaces::interfaces",
    );
}

// ---- Allocations (SysML 8.3.15) ----

#[test]
fn check_allocation_definition_specialization() {
    // specializesFromLibrary('Allocations::Allocation')
    golden(
        "allocation def A;",
        "A",
        c::check_allocation_definition_specialization,
        "Subclassification Allocations::Allocation",
    );
}

#[test]
fn check_allocation_usage_specialization() {
    // specializesFromLibrary('Allocations::allocations')
    golden(
        "part p; part q; allocation a allocate p to q;",
        "a",
        c::check_allocation_usage_specialization,
        "Subsetting Allocations::allocations",
    );
}

// ---- Flows (SysML 8.3.16) ----

#[test]
fn check_flow_definition_binary_specialization() {
    // flowEnd->size() = 2 implies specializesFromLibrary('Flows::Message')
    golden(
        "flow def F { end part a; end part b; }",
        "F",
        c::check_flow_definition_binary_specialization,
        "Subclassification Flows::Message",
    );
    not_applicable(
        "flow def M;",
        "M",
        c::check_flow_definition_binary_specialization,
    );
    // the ends may be inherited, from each general: one from F1 and one from F2
    let both = "flow def F1 { end part a; } flow def F2 { end part b; }";
    golden(
        &format!("{both} flow def G :> F1, F2;"),
        "G",
        c::check_flow_definition_binary_specialization,
        "Subclassification Flows::Message",
    );
    // an owned end redefines the inherited one at its position, so G2 has one end, not two
    let m = sysml_model_with_library(&format!("{both} flow def G2 :> F1 {{ end part c; }}"));
    let g2 = m.get("G2");
    assert!(!implied(&m, g2)
        .iter()
        .any(|s| s == "Subclassification Flows::Message"));
    assert!(holds(
        &m,
        c::check_flow_definition_binary_specialization,
        g2
    ));
}

#[test]
fn check_flow_definition_specialization() {
    // specializesFromLibrary('Flows::MessageAction')
    golden(
        "flow def M;",
        "M",
        c::check_flow_definition_specialization,
        "Subclassification Flows::MessageAction",
    );
}

#[test]
fn check_flow_usage_flow_specialization() {
    // ownedEndFeatures->notEmpty() implies specializesFromLibrary('Flows::flows'), with the owned
    // end features read as the FlowEnds (ADR 0028): a message has none
    golden(
        "part a { out item x; } part b { in item y; } flow f from a.x to b.y;",
        "f",
        c::check_flow_usage_flow_specialization,
        "Subsetting Flows::flows",
    );
    not_applicable("message m;", "m", c::check_flow_usage_flow_specialization);
}

#[test]
fn check_flow_usage_specialization() {
    // specializesFromLibrary('Flows::messages')
    golden(
        "message m;",
        "m",
        c::check_flow_usage_specialization,
        "Subsetting Flows::messages",
    );
}

#[test]
fn check_succession_flow_usage_specialization() {
    // specializesFromLibrary('Flows::successionFlows')
    golden(
        "part a { out item x; } part b { in item y; } succession flow s from a.x to b.y;",
        "s",
        c::check_succession_flow_usage_specialization,
        "Subsetting Flows::successionFlows",
    );
}
