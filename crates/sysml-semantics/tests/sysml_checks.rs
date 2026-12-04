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

// ---- Actions (SysML 8.3.17) ----

/// A transition usage `t` from the state `s1` to `s2`, with a trigger.
const TRANSITION: &str =
    "state def S { state s1; state s2; transition t first s1 accept x then s2; }";

/// A check that the element at `path` in `text` satisfies with the libraries and violates
/// without them: the constraint names a library feature.
fn holds_with_library(text: &str, path: &str, check: Check) {
    let m = sysml_model_with_library(text);
    assert!(holds(&m, check, m.get(path)), "{path} violates the check");
    let bare = sysml_model(text);
    assert!(
        !holds(&bare, check, bare.get(path)),
        "{path} satisfies the check without the libraries"
    );
}

/// The implied relationships of the element at `path`, with the libraries.
fn implied_at(text: &str, path: &str) -> Vec<String> {
    let m = sysml_model_with_library(text);
    implied(&m, m.get(path))
}

/// The implied binding connectors that the element at `path` owns, with the libraries.
fn implied_bindings(text: &str, path: &str) -> usize {
    let m = sysml_model_with_library(text);
    let x = m.get(path);
    d::owned_member(&m.db, m.project, x)
        .into_iter()
        .filter(|e| {
            let v = sysml_semantics::view(&m.db, m.project, e.file);
            v.metaclass(e.ix()) == sysml_model::Metaclass::BindingConnector
                && v.owning_relationship(e.ix())
                    .is_some_and(|r| v.flag(r, Attr::IsImplied))
        })
        .count()
}

#[test]
fn check_accept_action_usage_receiver_binding_connector() {
    // a payloadArgument that is a TriggerInvocationExpression implies a binding of the second
    // parameter (the receiver) to the invocation's second parameter (SysML 8.4.13.6)
    let text = "action def A { ref t; action acpt accept at t; }";
    holds_with_library(
        text,
        "A::acpt",
        c::check_accept_action_usage_receiver_binding_connector,
    );
    assert_eq!(implied_bindings(text, "A::acpt"), 1);
    not_applicable(
        "action def A { action acpt accept x; }",
        "A::acpt",
        c::check_accept_action_usage_receiver_binding_connector,
    );
}

#[test]
fn check_accept_action_usage_specialization() {
    // not isTriggerAction() implies specializesFromLibrary('Actions::acceptActions')
    golden(
        "action def A { action acpt accept x; }",
        "A::acpt",
        c::check_accept_action_usage_specialization,
        "Subsetting Actions::Action::acceptSubactions",
    );
    not_applicable(
        TRANSITION,
        "S::t::AcceptActionUsage#1",
        c::check_accept_action_usage_specialization,
    );
}

#[test]
fn check_accept_action_usage_subaction_specialization() {
    // isSubactionUsage() and not isTriggerAction() implies
    // specializesFromLibrary('Actions::Action::acceptSubactions')
    golden(
        "action def A { action acpt accept x; }",
        "A::acpt",
        c::check_accept_action_usage_subaction_specialization,
        "Subsetting Actions::Action::acceptSubactions",
    );
    not_applicable(
        TRANSITION,
        "S::t::AcceptActionUsage#1",
        c::check_accept_action_usage_subaction_specialization,
    );
}

#[test]
fn check_accept_action_usage_trigger_action_specialization() {
    // isTriggerAction() implies specializesFromLibrary('Actions::TransitionAction::accepter')
    golden(
        TRANSITION,
        "S::t::AcceptActionUsage#1",
        c::check_accept_action_usage_trigger_action_specialization,
        "Subsetting Actions::TransitionAction::accepter",
    );
    not_applicable(
        "action def A { action acpt accept x; }",
        "A::acpt",
        c::check_accept_action_usage_trigger_action_specialization,
    );
}

#[test]
fn check_action_definition_specialization() {
    // specializesFromLibrary('Actions::Action')
    golden(
        "action def A;",
        "A",
        c::check_action_definition_specialization,
        "Subclassification Actions::Action",
    );
}

#[test]
fn check_action_usage_owned_action_specialization() {
    // isComposite and owningType is a PartDefinition or PartUsage implies
    // specializesFromLibrary('Parts::Part::ownedActions')
    golden(
        "part def P { action a; }",
        "P::a",
        c::check_action_usage_owned_action_specialization,
        "Subsetting Parts::Part::ownedActions",
    );
    not_applicable(
        "part def P { ref action a; }",
        "P::a",
        c::check_action_usage_owned_action_specialization,
    );
}

#[test]
fn check_action_usage_specialization() {
    // specializesFromLibrary('Actions::actions')
    golden(
        "action a;",
        "a",
        c::check_action_usage_specialization,
        "Subsetting Actions::actions",
    );
}

#[test]
fn check_action_usage_state_action_redefinition() {
    // an action usage owned through a StateSubactionMembership redefines the entryAction,
    // doAction or exitAction of States::StateAction, by its kind
    let text = "state def S { entry action en; do action du; exit action ex; }";
    for (path, feature) in [
        ("S::en", "entryAction"),
        ("S::du", "doAction"),
        ("S::ex", "exitAction"),
    ] {
        golden(
            text,
            path,
            c::check_action_usage_state_action_redefinition,
            &format!("Redefinition States::StateAction::{feature}"),
        );
    }
    not_applicable(
        "state def S { action a; }",
        "S::a",
        c::check_action_usage_state_action_redefinition,
    );
}

#[test]
fn check_action_usage_subaction_specialization() {
    // isSubactionUsage() implies specializesFromLibrary('Actions::Action::subactions'): not the
    // entry or exit action of a state
    golden(
        "action def A { action a1; }",
        "A::a1",
        c::check_action_usage_subaction_specialization,
        "Subsetting Actions::Action::subactions",
    );
    not_applicable(
        "state def S { entry action en; }",
        "S::en",
        c::check_action_usage_subaction_specialization,
    );
}

/// An assignment `asg` of the variable `x`, whose target parameter owns the features that the
/// constraints of 8.3.17.5 redefine.
const ASSIGNMENT: &str = "action def A { attribute x; action asg assign x := 1; }";

#[test]
fn check_assignment_action_usage_accessed_feature_redefinition() {
    // the first owned feature of the first owned feature of the target parameter redefines
    // AssignmentAction::target::startingAt::accessedFeature
    holds_with_library(
        ASSIGNMENT,
        "A::asg",
        c::check_assignment_action_usage_accessed_feature_redefinition,
    );
    let i = implied_at(
        ASSIGNMENT,
        "A::asg::ReferenceUsage#1::ReferenceUsage#1::ReferenceUsage#1",
    );
    assert!(i.iter().any(|s| s.ends_with("::accessedFeature")), "{i:?}");
}

#[test]
fn check_assignment_action_usage_referent_redefinition() {
    // that feature also redefines the referent
    let m = sysml_model_with_library(ASSIGNMENT);
    assert!(holds(
        &m,
        c::check_assignment_action_usage_referent_redefinition,
        m.get("A::asg")
    ));
    let i = implied_at(
        ASSIGNMENT,
        "A::asg::ReferenceUsage#1::ReferenceUsage#1::ReferenceUsage#1",
    );
    assert!(i.iter().any(|s| s == "Redefinition A::x"), "{i:?}");
}

#[test]
fn check_assignment_action_usage_specialization() {
    // specializesFromLibrary('Actions::assignmentActions'), which `assignments` subsets
    golden(
        ASSIGNMENT,
        "A::asg",
        c::check_assignment_action_usage_specialization,
        "Subsetting Actions::Action::assignments",
    );
}

#[test]
fn check_assignment_action_usage_starting_at_redefinition() {
    // the first owned feature of the target parameter redefines
    // AssignmentAction::target::startingAt
    holds_with_library(
        ASSIGNMENT,
        "A::asg",
        c::check_assignment_action_usage_starting_at_redefinition,
    );
    let i = implied_at(ASSIGNMENT, "A::asg::ReferenceUsage#1::ReferenceUsage#1");
    assert!(i.iter().any(|s| s.ends_with("::startingAt")), "{i:?}");
}

#[test]
fn check_assignment_action_usage_subaction_specialization() {
    // isSubactionUsage() implies specializesFromLibrary('Actions::Action::assignments')
    golden(
        ASSIGNMENT,
        "A::asg",
        c::check_assignment_action_usage_subaction_specialization,
        "Subsetting Actions::Action::assignments",
    );
}

#[test]
fn check_control_node_specialization() {
    // specializesFromLibrary('Actions::Action::controls'), which `merges` subsets
    golden(
        "action def A { merge m; }",
        "A::m",
        c::check_control_node_specialization,
        "Subsetting Actions::Action::merges",
    );
}

#[test]
fn check_decision_node_outgoing_succession_specialization() {
    // the successions out of a decision node subset its outgoingHBLink (8.4.13.4): here the
    // target succession `then a1`, whose source is the decision node lexically before it
    holds_with_library(
        "action def A { action a1; decide d; then a1; }",
        "A::d",
        c::check_decision_node_outgoing_succession_specialization,
    );
}

#[test]
fn check_decision_node_specialization() {
    // specializesFromLibrary('Actions::Action::decisions')
    golden(
        "action def A { decide d; }",
        "A::d",
        c::check_decision_node_specialization,
        "Subsetting Actions::Action::decisions",
    );
}

/// A for loop `l` over a sequence, with its loop variable `v`.
const FOR_LOOP: &str = "action def A { action l for v in (1, 2) { } }";

#[test]
fn check_for_loop_action_usage_specialization() {
    // specializesFromLibrary('Actions::forLoopActions'), which `forLoops` subsets
    golden(
        FOR_LOOP,
        "A::l",
        c::check_for_loop_action_usage_specialization,
        "Subsetting Actions::Action::forLoops",
    );
}

#[test]
fn check_for_loop_action_usage_subaction_specialization() {
    // isSubactionUsage() implies specializesFromLibrary('Actions::Action::forLoops')
    golden(
        FOR_LOOP,
        "A::l",
        c::check_for_loop_action_usage_subaction_specialization,
        "Subsetting Actions::Action::forLoops",
    );
}

#[test]
fn check_for_loop_action_usage_var_redefinition() {
    // loopVariable <> null and loopVariable.redefinesFromLibrary('Actions::ForLoopAction::var')
    holds_with_library(
        FOR_LOOP,
        "A::l",
        c::check_for_loop_action_usage_var_redefinition,
    );
    let i = implied_at(FOR_LOOP, "A::l::v");
    assert!(
        i.iter()
            .any(|s| s == "Redefinition Actions::ForLoopAction::var"),
        "{i:?}"
    );
}

#[test]
fn check_fork_node_specialization() {
    // specializesFromLibrary('Actions::Action::forks')
    golden(
        "action def A { fork f; }",
        "A::f",
        c::check_fork_node_specialization,
        "Subsetting Actions::Action::forks",
    );
}

#[test]
fn check_if_action_usage_specialization() {
    // ifThenActions without an elseAction (which ifSubactions subsets), ifThenElseActions with one
    golden(
        "action def A { action i if true { } }",
        "A::i",
        c::check_if_action_usage_specialization,
        "Subsetting Actions::Action::ifSubactions",
    );
    golden(
        "action def A { action i if true { } else { } }",
        "A::i",
        c::check_if_action_usage_specialization,
        "Subsetting Actions::ifThenElseActions",
    );
}

#[test]
fn check_if_action_usage_subaction_specialization() {
    // isSubactionUsage() implies specializesFromLibrary('Actions::Action::ifSubactions')
    golden(
        "action def A { action i if true { } }",
        "A::i",
        c::check_if_action_usage_subaction_specialization,
        "Subsetting Actions::Action::ifSubactions",
    );
}

#[test]
fn check_join_node_specialization() {
    // specializesFromLibrary('Actions::Action::joins')
    golden(
        "action def A { join j; }",
        "A::j",
        c::check_join_node_specialization,
        "Subsetting Actions::Action::joins",
    );
}

#[test]
fn check_merge_node_incoming_succession_specialization() {
    // the successions into a merge node subset its incomingHBLink (8.4.13.4): here the source
    // succession `then merge m`, from the action lexically before it to the merge node
    holds_with_library(
        "action def A { action a1; then merge m; }",
        "A::m",
        c::check_merge_node_incoming_succession_specialization,
    );
}

#[test]
fn check_merge_node_specialization() {
    // specializesFromLibrary('Actions::Action::merges')
    golden(
        "action def A { merge m; }",
        "A::m",
        c::check_merge_node_specialization,
        "Subsetting Actions::Action::merges",
    );
}

#[test]
fn check_perform_action_usage_specialization() {
    // owningType is a PartDefinition or PartUsage implies
    // specializesFromLibrary('Parts::Part::performedActions')
    golden(
        "action act; part p { perform act; }",
        "p::PerformActionUsage#1",
        c::check_perform_action_usage_specialization,
        "Subsetting Parts::Part::performedActions",
    );
}

#[test]
fn check_send_action_usage_specialization() {
    // specializesFromLibrary('Actions::sendActions'), which `sendSubactions` subsets
    golden(
        "action def A { action s send 1; }",
        "A::s",
        c::check_send_action_usage_specialization,
        "Subsetting Actions::Action::sendSubactions",
    );
}

#[test]
fn check_send_action_usage_subaction_specialization() {
    // isSubactionUsage() implies specializesFromLibrary('Actions::Action::sendSubactions') (the
    // OCL names acceptSubactions; ADR 0028)
    golden(
        "action def A { action s send 1; }",
        "A::s",
        c::check_send_action_usage_subaction_specialization,
        "Subsetting Actions::Action::sendSubactions",
    );
}

#[test]
fn check_terminate_action_usage_specialization() {
    // specializesFromLibrary('Actions::terminateActions'), which `terminateSubactions` subsets
    golden(
        "action def A { action e terminate; }",
        "A::e",
        c::check_terminate_action_usage_specialization,
        "Subsetting Actions::Action::terminateSubactions",
    );
}

#[test]
fn check_terminate_action_usage_subaction_specialization() {
    // isSubactionUsage() implies specializesFromLibrary('Actions::Action::terminateSubactions')
    golden(
        "action def A { action e terminate; }",
        "A::e",
        c::check_terminate_action_usage_subaction_specialization,
        "Subsetting Actions::Action::terminateSubactions",
    );
}

#[test]
fn check_while_loop_action_usage_specialization() {
    // specializesFromLibrary('Actions::whileLoopActions'), which `whileLoops` subsets
    golden(
        "action def A { action w while true { } }",
        "A::w",
        c::check_while_loop_action_usage_specialization,
        "Subsetting Actions::Action::whileLoops",
    );
}

#[test]
fn check_while_loop_action_usage_subaction_specialization() {
    // isSubactionUsage() implies specializesFromLibrary('Actions::Action::whileLoops')
    golden(
        "action def A { action w while true { } }",
        "A::w",
        c::check_while_loop_action_usage_subaction_specialization,
        "Subsetting Actions::Action::whileLoops",
    );
}

// ---- States (SysML 8.3.18) ----

#[test]
fn check_exhibit_state_usage_specialization() {
    // owningType is a PartDefinition or PartUsage implies
    // specializesFromLibrary('Parts::Part::exhibitedStates')
    golden(
        "state st; part p { exhibit st; }",
        "p::ExhibitStateUsage#1",
        c::check_exhibit_state_usage_specialization,
        "Subsetting Parts::Part::exhibitedStates",
    );
}

#[test]
fn check_state_definition_specialization() {
    // specializesFromLibrary('States::StateAction')
    golden(
        "state def S;",
        "S",
        c::check_state_definition_specialization,
        "Subclassification States::StateAction",
    );
}

#[test]
fn check_state_usage_exclusive_state_specialization() {
    // isSubstateUsage(false) implies specializesFromLibrary('States::StateAction::exclusiveStates')
    golden(
        "state def S { state s1; }",
        "S::s1",
        c::check_state_usage_exclusive_state_specialization,
        "Subsetting States::StateAction::exclusiveStates",
    );
    not_applicable(
        "state def S parallel { state s1; }",
        "S::s1",
        c::check_state_usage_exclusive_state_specialization,
    );
}

#[test]
fn check_state_usage_owned_state_specialization() {
    // isComposite and owningType is a PartDefinition or PartUsage implies
    // specializesFromLibrary('Parts::Part::ownedStates')
    golden(
        "part def P { state s; }",
        "P::s",
        c::check_state_usage_owned_state_specialization,
        "Subsetting Parts::Part::ownedStates",
    );
}

#[test]
fn check_state_usage_specialization() {
    // specializesFromLibrary('States::stateActions')
    golden(
        "state s;",
        "s",
        c::check_state_usage_specialization,
        "Subsetting States::stateActions",
    );
}

#[test]
fn check_state_usage_substate_specialization() {
    // isSubstateUsage(true) implies specializesFromLibrary('States::StateAction::substates')
    golden(
        "state def S parallel { state s1; }",
        "S::s1",
        c::check_state_usage_substate_specialization,
        "Subsetting States::StateAction::substates",
    );
    not_applicable(
        "state def S { state s1; }",
        "S::s1",
        c::check_state_usage_substate_specialization,
    );
}

#[test]
fn check_transition_usage_action_specialization() {
    // a composite transition usage of an action whose source is not a state specializes
    // Actions::Action::decisionTransitions: a guarded succession (8.4.13.3)
    golden(
        "action def A { action a1; action a2; succession t first a1 if true then a2; }",
        "A::t",
        c::check_transition_usage_action_specialization,
        "Subsetting Actions::Action::decisionTransitions",
    );
    not_applicable(
        TRANSITION,
        "S::t",
        c::check_transition_usage_action_specialization,
    );
}

#[test]
fn check_transition_usage_payload_specialization() {
    // the payload parameter (the second input parameter) subsets the chain of the triggerAction
    // and its payloadParameter
    let m = sysml_model_with_library(TRANSITION);
    assert!(holds(
        &m,
        c::check_transition_usage_payload_specialization,
        m.get("S::t")
    ));
    let i = implied(&m, m.get("S::t::ReferenceUsage#2"));
    assert!(i.iter().any(|s| s.starts_with("Subsetting ")), "{i:?}");
    not_applicable(
        "state def S { state s1; state s2; transition t first s1 then s2; }",
        "S::t",
        c::check_transition_usage_payload_specialization,
    );
}

#[test]
fn check_transition_usage_source_binding_connector() {
    // a binding of the source and the transitionLinkSource parameter
    let m = sysml_model_with_library(TRANSITION);
    assert!(holds(
        &m,
        c::check_transition_usage_source_binding_connector,
        m.get("S::t")
    ));
    assert_eq!(implied_bindings(TRANSITION, "S::t"), 2);
}

#[test]
fn check_transition_usage_specialization() {
    // specializesFromLibrary('Actions::transitionActions'), which `stateTransitions` subsets
    golden(
        TRANSITION,
        "S::t",
        c::check_transition_usage_specialization,
        "Subsetting States::StateAction::stateTransitions",
    );
}

#[test]
fn check_transition_usage_state_specialization() {
    // a composite transition usage of a state whose source is a state specializes
    // States::StateAction::stateTransitions
    golden(
        TRANSITION,
        "S::t",
        c::check_transition_usage_state_specialization,
        "Subsetting States::StateAction::stateTransitions",
    );
}

#[test]
fn check_transition_usage_succession_binding_connector() {
    // a binding of the succession and TransitionPerformance::transitionLink
    holds_with_library(
        TRANSITION,
        "S::t",
        c::check_transition_usage_succession_binding_connector,
    );
}

#[test]
fn check_transition_usage_succession_source_specialization() {
    // succession.sourceFeature = source: the succession's first end, written empty, references
    // the source
    let m = sysml_model_with_library(TRANSITION);
    assert!(holds(
        &m,
        c::check_transition_usage_succession_source_specialization,
        m.get("S::t")
    ));
    let i = implied(&m, m.get("S::t::Succession#1::ReferenceUsage#1"));
    assert!(i.iter().any(|s| s == "ReferenceSubsetting S::s1"), "{i:?}");
}

#[test]
fn check_transition_usage_transition_feature_specialization() {
    // the trigger, guard and effect specialize the accepter, guard and effect of
    // Actions::TransitionAction
    let text = "state def S { state s1; state s2; transition t first s1 accept x if true do send 1 then s2; }";
    holds_with_library(
        text,
        "S::t",
        c::check_transition_usage_transition_feature_specialization,
    );
}

// ---- Calculations (SysML 8.3.19) ----

#[test]
fn check_calculation_definition_specialization() {
    // specializesFromLibrary('Calculations::Calculation')
    golden(
        "calc def C;",
        "C",
        c::check_calculation_definition_specialization,
        "Subclassification Calculations::Calculation",
    );
}

#[test]
fn check_calculation_usage_specialization() {
    // specializesFromLibrary('Calculations::calculations')
    golden(
        "calc c;",
        "c",
        c::check_calculation_usage_specialization,
        "Subsetting Calculations::calculations",
    );
}

#[test]
fn check_calculation_usage_subcalculation_specialization() {
    // owningType is a CalculationDefinition or CalculationUsage implies
    // specializesFromLibrary('Calculations::Calculation::subcalculations')
    golden(
        "calc def C { calc s; }",
        "C::s",
        c::check_calculation_usage_subcalculation_specialization,
        "Subsetting Calculations::Calculation::subcalculations",
    );
    not_applicable(
        "action def A { calc s; }",
        "A::s",
        c::check_calculation_usage_subcalculation_specialization,
    );
}

// ---- Constraints (SysML 8.3.20) ----

#[test]
fn check_assert_constraint_usage_specialization() {
    // Constraints::assertedConstraintChecks, or negatedConstraintChecks if negated
    let text = "part def P { assert constraint a; assert not constraint b; }";
    golden(
        text,
        "P::a",
        c::check_assert_constraint_usage_specialization,
        "Subsetting Constraints::assertedConstraintChecks",
    );
    golden(
        text,
        "P::b",
        c::check_assert_constraint_usage_specialization,
        "Subsetting Constraints::negatedConstraintChecks",
    );
}

#[test]
fn check_constraint_definition_specialization() {
    // specializesFromLibrary('Constraints::ConstraintCheck')
    golden(
        "constraint def C;",
        "C",
        c::check_constraint_definition_specialization,
        "Subclassification Constraints::ConstraintCheck",
    );
}

#[test]
fn check_constraint_usage_checked_constraint_specialization() {
    // owningType is an ItemDefinition or ItemUsage implies
    // specializesFromLibrary('Items::Item::checkedConstraints')
    golden(
        "item def I { constraint c; }",
        "I::c",
        c::check_constraint_usage_checked_constraint_specialization,
        "Subsetting Items::Item::checkedConstraints",
    );
    not_applicable(
        "action def A { constraint c; }",
        "A::c",
        c::check_constraint_usage_checked_constraint_specialization,
    );
}

#[test]
fn check_constraint_usage_requirement_constraint_specialization() {
    // an assumed constraint specializes Requirements::RequirementCheck::assumptions, a required
    // one Requirements::RequirementCheck::constraints
    let text = "requirement def R { assume constraint a; require constraint b; }";
    golden(
        text,
        "R::a",
        c::check_constraint_usage_requirement_constraint_specialization,
        "Subsetting Requirements::RequirementCheck::assumptions",
    );
    golden(
        text,
        "R::b",
        c::check_constraint_usage_requirement_constraint_specialization,
        "Subsetting Requirements::RequirementCheck::constraints",
    );
}

#[test]
fn check_constraint_usage_specialization() {
    // specializesFromLibrary('Constraints::constraintChecks')
    golden(
        "constraint c;",
        "c",
        c::check_constraint_usage_specialization,
        "Subsetting Constraints::constraintChecks",
    );
}

// ---- Requirements (SysML 8.3.21) ----

#[test]
fn check_concern_definition_specialization() {
    // specializesFromLibrary('Requirements::ConcernCheck')
    golden(
        "concern def C;",
        "C",
        c::check_concern_definition_specialization,
        "Subclassification Requirements::ConcernCheck",
    );
}

#[test]
fn check_concern_usage_framed_concern_specialization() {
    // a concern owned through a FramedConcernMembership specializes
    // Requirements::RequirementCheck::concerns
    golden(
        "requirement def R { frame concern c; }",
        "R::c",
        c::check_concern_usage_framed_concern_specialization,
        "Subsetting Requirements::RequirementCheck::concerns",
    );
    not_applicable(
        "part def P { concern c; }",
        "P::c",
        c::check_concern_usage_framed_concern_specialization,
    );
}

#[test]
fn check_concern_usage_specialization() {
    // specializesFromLibrary('Requirements::concernChecks')
    golden(
        "concern c;",
        "c",
        c::check_concern_usage_specialization,
        "Subsetting Requirements::concernChecks",
    );
}

#[test]
fn check_requirement_definition_specialization() {
    // specializesFromLibrary('Requirements::RequirementCheck')
    golden(
        "requirement def R;",
        "R",
        c::check_requirement_definition_specialization,
        "Subclassification Requirements::RequirementCheck",
    );
}

#[test]
fn check_requirement_usage_objective_redefinition() {
    // the objective of a case redefines the objectiveRequirement of each case its owning type
    // specializes: Cases::Case::obj by implication, or that of a written general, owned or
    // inherited
    implies(
        "case def C { objective o; }",
        "C::o",
        c::check_requirement_usage_objective_redefinition,
        "Redefinition Cases::Case::obj",
    );
    let text = "case def C1 { objective o1; } case def C2 :> C1 { objective o2; } \
                case def C3 :> C1; case def C4 :> C3 { objective o4; }";
    implies(
        text,
        "C2::o2",
        c::check_requirement_usage_objective_redefinition,
        "Redefinition C1::o1",
    );
    implies(
        text,
        "C4::o4",
        c::check_requirement_usage_objective_redefinition,
        "Redefinition C1::o1",
    );
    // the first objective of the general's featureMembership: its first general's inherited
    // objective comes before its second general's owned one
    implies(
        "case def A11 { objective a; } case def A1 :> A11; case def A2 { objective b; } \
         case def A :> A1, A2; case def C :> A { objective o; }",
        "C::o",
        c::check_requirement_usage_objective_redefinition,
        "Redefinition A11::a",
    );
    not_applicable(
        "requirement def R { requirement o; }",
        "R::o",
        c::check_requirement_usage_objective_redefinition,
    );
}

#[test]
fn check_requirement_usage_requirement_verification_specialization() {
    // a requirement owned through a RequirementVerificationMembership specializes
    // VerificationCases::VerificationCase::obj::requirementVerifications
    golden(
        "verification def V { objective o { verify requirement r; } }",
        "V::o::r",
        c::check_requirement_usage_requirement_verification_specialization,
        "Subsetting VerificationCases::VerificationCase::obj::requirementVerifications",
    );
    not_applicable(
        "requirement def R { requirement r; }",
        "R::r",
        c::check_requirement_usage_requirement_verification_specialization,
    );
}

#[test]
fn check_requirement_usage_specialization() {
    // specializesFromLibrary('Requirements::requirementChecks')
    golden(
        "requirement r;",
        "r",
        c::check_requirement_usage_specialization,
        "Subsetting Requirements::requirementChecks",
    );
}

#[test]
fn check_requirement_usage_subrequirement_specialization() {
    // isComposite and owningType is a RequirementDefinition or RequirementUsage implies
    // specializesFromLibrary('Requirements::RequirementCheck::subrequirements')
    golden(
        "requirement def R { requirement s; }",
        "R::s",
        c::check_requirement_usage_subrequirement_specialization,
        "Subsetting Requirements::RequirementCheck::subrequirements",
    );
    not_applicable(
        "part def P { requirement s; }",
        "P::s",
        c::check_requirement_usage_subrequirement_specialization,
    );
}

#[test]
fn check_satisfy_requirement_usage_binding_connector() {
    // a binding of the subject parameter to another feature: the satisfying feature written after
    // `by`, through the binding of its FeatureValue, or else `Base::things::that` (SysML 8.4.17.3;
    // ADR 0028)
    let text = "requirement def R; part def P { satisfy requirement s : R; }";
    holds_with_library(
        text,
        "P::s",
        c::check_satisfy_requirement_usage_binding_connector,
    );
    assert_eq!(implied_bindings(text, "P::s"), 1);
    let by = "requirement def R; part def P { part q; satisfy requirement s : R by q; }";
    implies(
        by,
        "P::s",
        c::check_satisfy_requirement_usage_binding_connector,
        "Subsetting Requirements::satisfiedRequirementChecks",
    );
    assert_eq!(implied_bindings(by, "P::s"), 0);
    // a `bind` of the subject written in the usage meets the constraint itself (8.4.17.3)
    let bind = "requirement def R; part def P { part q; \
                satisfy requirement s : R { subject subj; bind subj = q; } }";
    let m = sysml_model_with_library(bind);
    assert!(holds(
        &m,
        c::check_satisfy_requirement_usage_binding_connector,
        m.get("P::s")
    ));
    assert_eq!(implied_bindings(bind, "P::s"), 0);
}

#[test]
fn check_satisfy_requirement_usage_specialization() {
    // Requirements::satisfiedRequirementChecks, or notSatisfiedRequirementChecks if negated
    let text = "requirement def R; part def P { part q; satisfy requirement s1 : R by q; \
                assert not satisfy requirement s2 : R by q; }";
    golden(
        text,
        "P::s1",
        c::check_satisfy_requirement_usage_specialization,
        "Subsetting Requirements::satisfiedRequirementChecks",
    );
    golden(
        text,
        "P::s2",
        c::check_satisfy_requirement_usage_specialization,
        "Subsetting Requirements::notSatisfiedRequirementChecks",
    );
}

// ---- Cases (SysML 8.3.22) ----

#[test]
fn check_case_definition_specialization() {
    // specializesFromLibrary('Cases::Case')
    golden(
        "case def C;",
        "C",
        c::check_case_definition_specialization,
        "Subclassification Cases::Case",
    );
}

#[test]
fn check_case_usage_specialization() {
    // specializesFromLibrary('Cases::cases')
    golden(
        "case c;",
        "c",
        c::check_case_usage_specialization,
        "Subsetting Cases::cases",
    );
}

#[test]
fn check_case_usage_subcase_specialization() {
    // isComposite and owningType is a CaseDefinition or CaseUsage implies
    // specializesFromLibrary('Cases::Case::subcases')
    golden(
        "case def C { case s; }",
        "C::s",
        c::check_case_usage_subcase_specialization,
        "Subsetting Cases::Case::subcases",
    );
    not_applicable(
        "calc def C { case s; }",
        "C::s",
        c::check_case_usage_subcase_specialization,
    );
}

// ---- Analysis cases (SysML 8.3.23) ----

#[test]
fn check_analysis_case_definition_specialization() {
    // specializesFromLibrary('AnalysisCases::AnalysisCase')
    golden(
        "analysis def A;",
        "A",
        c::check_analysis_case_definition_specialization,
        "Subclassification AnalysisCases::AnalysisCase",
    );
}

#[test]
fn check_analysis_case_usage_specialization() {
    // specializesFromLibrary('AnalysisCases::analysisCases')
    golden(
        "analysis a;",
        "a",
        c::check_analysis_case_usage_specialization,
        "Subsetting AnalysisCases::analysisCases",
    );
}

#[test]
fn check_analysis_case_usage_sub_analysis_case_specialization() {
    // isComposite and owningType is an AnalysisCaseDefinition or AnalysisCaseUsage implies
    // specializesFromLibrary('AnalysisCases::AnalysisCase::subAnalysisCases')
    golden(
        "analysis def A { analysis s; }",
        "A::s",
        c::check_analysis_case_usage_sub_analysis_case_specialization,
        "Subsetting AnalysisCases::AnalysisCase::subAnalysisCases",
    );
    not_applicable(
        "case def C { analysis s; }",
        "C::s",
        c::check_analysis_case_usage_sub_analysis_case_specialization,
    );
}

// ---- Verification cases (SysML 8.3.24) ----

#[test]
fn check_verification_case_specialization() {
    // specializesFromLibrary('VerificationCases::VerificationCase')
    golden(
        "verification def V;",
        "V",
        c::check_verification_case_specialization,
        "Subclassification VerificationCases::VerificationCase",
    );
}

#[test]
fn check_verification_case_usage_specialization() {
    // specializesFromLibrary('VerificationCases::verificationCases')
    golden(
        "verification v;",
        "v",
        c::check_verification_case_usage_specialization,
        "Subsetting VerificationCases::verificationCases",
    );
}

#[test]
fn check_verification_case_usage_sub_verification_case_specialization() {
    // isComposite and owningType is a VerificationCaseDefinition or VerificationCaseUsage implies
    // specializesFromLibrary('VerificationCases::VerificationCase::subVerificationCases')
    golden(
        "verification def V { verification s; }",
        "V::s",
        c::check_verification_case_usage_sub_verification_case_specialization,
        "Subsetting VerificationCases::VerificationCase::subVerificationCases",
    );
    not_applicable(
        "case def C { verification s; }",
        "C::s",
        c::check_verification_case_usage_sub_verification_case_specialization,
    );
}

// ---- Use cases (SysML 8.3.25) ----

#[test]
fn check_include_use_case_specialization() {
    // owningType is a UseCaseDefinition or UseCaseUsage implies
    // specializesFromLibrary('UseCases::UseCase::includedUseCases')
    golden(
        "use case def U { include use case i; }",
        "U::i",
        c::check_include_use_case_specialization,
        "Subsetting UseCases::UseCase::includedUseCases",
    );
    not_applicable(
        "action def A { include use case i; }",
        "A::i",
        c::check_include_use_case_specialization,
    );
}

#[test]
fn check_use_case_definition_specialization() {
    // specializesFromLibrary('UseCases::UseCase')
    golden(
        "use case def U;",
        "U",
        c::check_use_case_definition_specialization,
        "Subclassification UseCases::UseCase",
    );
}

#[test]
fn check_use_case_usage_specialization() {
    // specializesFromLibrary('UseCases::useCases')
    golden(
        "use case u;",
        "u",
        c::check_use_case_usage_specialization,
        "Subsetting UseCases::useCases",
    );
}

#[test]
fn check_use_case_usage_sub_use_case_specialization() {
    // isComposite and owningType is a UseCaseDefinition or UseCaseUsage implies
    // specializesFromLibrary('UseCases::UseCase::subUseCases')
    golden(
        "use case def U { use case s; }",
        "U::s",
        c::check_use_case_usage_sub_use_case_specialization,
        "Subsetting UseCases::UseCase::subUseCases",
    );
    not_applicable(
        "case def C { use case s; }",
        "C::s",
        c::check_use_case_usage_sub_use_case_specialization,
    );
}

// ---- Views and viewpoints (SysML 8.3.26) ----

#[test]
fn check_rendering_definition_specialization() {
    // specializesFromLibrary('Views::Rendering')
    golden(
        "rendering def R;",
        "R",
        c::check_rendering_definition_specialization,
        "Subclassification Views::Rendering",
    );
}

#[test]
fn check_rendering_usage_redefinition() {
    // a rendering owned through a ViewRenderingMembership redefines Views::View::viewRendering
    golden(
        "view def V { render rendering r; }",
        "V::r",
        c::check_rendering_usage_redefinition,
        "Redefinition Views::View::viewRendering",
    );
    not_applicable(
        "view def V { rendering r; }",
        "V::r",
        c::check_rendering_usage_redefinition,
    );
}

#[test]
fn check_rendering_usage_specialization() {
    // specializesFromLibrary('Views::renderings')
    golden(
        "rendering r;",
        "r",
        c::check_rendering_usage_specialization,
        "Subsetting Views::renderings",
    );
}

#[test]
fn check_rendering_usage_subrendering_specialization() {
    // owningType is a RenderingDefinition or RenderingUsage implies
    // specializesFromLibrary('Views::Rendering::subrenderings')
    golden(
        "rendering def R { rendering s; }",
        "R::s",
        c::check_rendering_usage_subrendering_specialization,
        "Subsetting Views::Rendering::subrenderings",
    );
    not_applicable(
        "part def P { rendering s; }",
        "P::s",
        c::check_rendering_usage_subrendering_specialization,
    );
}

#[test]
fn check_view_definition_specialization() {
    // specializesFromLibrary('Views::View')
    golden(
        "view def V;",
        "V",
        c::check_view_definition_specialization,
        "Subclassification Views::View",
    );
}

#[test]
fn check_view_usage_specialization() {
    // specializesFromLibrary('Views::views')
    golden(
        "view v;",
        "v",
        c::check_view_usage_specialization,
        "Subsetting Views::views",
    );
}

#[test]
fn check_view_usage_subview_specialization() {
    // owningType is a ViewDefinition or ViewUsage implies
    // specializesFromLibrary('Views::View::subviews')
    golden(
        "view def V { view s; }",
        "V::s",
        c::check_view_usage_subview_specialization,
        "Subsetting Views::View::subviews",
    );
    not_applicable(
        "part def P { view s; }",
        "P::s",
        c::check_view_usage_subview_specialization,
    );
}

#[test]
fn check_viewpoint_definition_specialization() {
    // specializesFromLibrary('Views::Viewpoint'), read as Views::ViewpointCheck (ADR 0028)
    golden(
        "viewpoint def VP;",
        "VP",
        c::check_viewpoint_definition_specialization,
        "Subclassification Views::ViewpointCheck",
    );
}

#[test]
fn check_viewpoint_usage_specialization() {
    // specializesFromLibrary('Views::viewpoints'), read as Views::viewpointChecks (ADR 0028)
    golden(
        "viewpoint vp;",
        "vp",
        c::check_viewpoint_usage_specialization,
        "Subsetting Views::viewpointChecks",
    );
}

#[test]
fn check_viewpoint_usage_viewpoint_satisfaction_specialization() {
    // isComposite and owningType is a ViewDefinition or ViewUsage implies
    // specializesFromLibrary('Views::View::viewpointSatisfactions')
    golden(
        "view def V { viewpoint vp; }",
        "V::vp",
        c::check_viewpoint_usage_viewpoint_satisfaction_specialization,
        "Subsetting Views::View::viewpointSatisfactions",
    );
    not_applicable(
        "part def P { viewpoint vp; }",
        "P::vp",
        c::check_viewpoint_usage_viewpoint_satisfaction_specialization,
    );
}

// ---- Metadata (SysML 8.3.27) ----

#[test]
fn check_metadata_definition_specialization() {
    // specializesFromLibrary('Metadata::MetadataItem')
    golden(
        "metadata def M;",
        "M",
        c::check_metadata_definition_specialization,
        "Subclassification Metadata::MetadataItem",
    );
}

#[test]
fn check_metadata_usage_specialization() {
    // specializesFromLibrary('Metadata::metadataItems')
    golden(
        "metadata def M; part p { metadata m : M; }",
        "p::m",
        c::check_metadata_usage_specialization,
        "Subsetting Metadata::metadataItems",
    );
}
