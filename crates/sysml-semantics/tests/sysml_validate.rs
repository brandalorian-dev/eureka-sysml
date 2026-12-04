// SPDX-License-Identifier: Apache-2.0
//! The SysML validation constraints (SysML 8.3; step 1b.3): one test per `validate…` constraint
//! of `SysML.xmi`, named after it (`tests/sysml_validations_inventory.rs` checks), with a model
//! that satisfies it and, where the textual notation can express one, a model that violates it. A
//! constraint that no text can violate, because the grammar or the lowering already ensures it,
//! has its negative test in step 1b.6, with interchange input (`sysml_validations.json`).

mod common;

use common::{sysml_model, sysml_model_with_library, Model};
use sysml_model::Metaclass;
use sysml_semantics::validate as v;
use sysml_semantics::Global;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

/// The constraints that an element violates.
fn violated(m: &Model, x: Global) -> Vec<&'static str> {
    v::violations(&m.db, m.project, m.file)
        .iter()
        .filter(|v| v.element == x)
        .map(|v| v.constraint)
        .collect()
}

/// The element at `path` in `text`, with the libraries, satisfies `constraint`.
fn satisfies(text: &str, path: &str, constraint: &str) {
    let m = sysml_model_with_library(text);
    let found = violated(&m, m.get(path));
    assert!(!found.contains(&constraint), "{path} in {text}: {found:?}");
}

/// The element at `path` in `text`, with the libraries, violates `constraint`.
fn violates(text: &str, path: &str, constraint: &str) {
    let m = sysml_model_with_library(text);
    let found = violated(&m, m.get(path));
    assert!(found.contains(&constraint), "{path} in {text}: {found:?}");
}

/// The element at `path` in `text`, without the libraries, violates `constraint`.
fn bare_violates(text: &str, path: &str, constraint: &str) {
    let m = sysml_model(text);
    let found = violated(&m, m.get(path));
    assert!(found.contains(&constraint), "{path} in {text}: {found:?}");
}

/// The n-th relationship of a metaclass at `path` violates `constraint` (or, with `false`,
/// satisfies it).
fn relationship_violates(
    text: &str,
    path: &str,
    kind: Metaclass,
    violated_too: bool,
    constraint: &str,
) {
    let m = sysml_model_with_library(text);
    let r = m.relationship(path, kind, 1);
    let found = violated(&m, r);
    assert_eq!(
        found.contains(&constraint),
        violated_too,
        "{kind:?} of {path}: {found:?}"
    );
}

// ---- Definition and usage (SysML 8.3.6) ----

#[test]
fn validate_definition_variation_is_abstract() {
    // isVariation implies isAbstract: a variation is always abstract (SysML 7.6.7), and an
    // enumeration definition is a variation (8.3.8.2)
    satisfies(
        "variation part def P { variant part a; }",
        "P",
        "validateDefinitionVariationIsAbstract",
    );
    satisfies(
        "enum def E { enum a; }",
        "E",
        "validateDefinitionVariationIsAbstract",
    );
}

#[test]
fn validate_definition_variation_owned_feature_membership() {
    // isVariation implies ownedFeatureMembership->isEmpty()
    satisfies(
        "variation part def P { variant part a; }",
        "P",
        "validateDefinitionVariationOwnedFeatureMembership",
    );
    violates(
        "variation part def P { part q; }",
        "P",
        "validateDefinitionVariationOwnedFeatureMembership",
    );
}

#[test]
fn validate_definition_variation_specialization() {
    // a variation does not specialize another variation (SysML 8.4.2.3; ADR 0028)
    let text = "variation part def A { variant part a1; }
        variation part def B :> A { variant part b1; }
        part def C :> A;";
    violates(text, "B", "validateDefinitionVariationSpecialization");
    satisfies(text, "C", "validateDefinitionVariationSpecialization");
    satisfies(text, "A", "validateDefinitionVariationSpecialization");
}

#[test]
fn validate_reference_usage_is_reference() {
    // isReference
    satisfies(
        "part def P { ref r; }",
        "P::r",
        "validateReferenceUsageIsReference",
    );
}

#[test]
fn validate_usage_is_referential() {
    // direction <> null or isEnd or featuringType->isEmpty() implies isReference
    let text = "part def P { in item i; part q; } part p;";
    satisfies(text, "P::i", "validateUsageIsReferential");
    satisfies(text, "P::q", "validateUsageIsReferential");
    satisfies(text, "p", "validateUsageIsReferential");
}

#[test]
fn validate_usage_variation_is_abstract() {
    // isVariation implies isAbstract (SysML 7.6.7)
    satisfies(
        "variation part v { variant part a; }",
        "v",
        "validateUsageVariationIsAbstract",
    );
}

#[test]
fn validate_usage_variation_owned_feature_membership() {
    // isVariation implies ownedFeatureMembership->isEmpty()
    satisfies(
        "variation part v { variant part a; }",
        "v",
        "validateUsageVariationOwnedFeatureMembership",
    );
    violates(
        "variation part v { part q; }",
        "v",
        "validateUsageVariationOwnedFeatureMembership",
    );
}

#[test]
fn validate_usage_variation_specialization() {
    // a variation usage does not specialize a variation definition or usage (SysML 8.4.2.3;
    // ADR 0028)
    let text = "variation part def D { variant part d1; }
        variation part a { variant part a1; }
        variation part b :> a { variant part b1; }
        variation part c : D { variant part c1; }
        variation part e { variant part e1; }";
    violates(text, "b", "validateUsageVariationSpecialization");
    violates(text, "c", "validateUsageVariationSpecialization");
    satisfies(text, "e", "validateUsageVariationSpecialization");
}

#[test]
fn validate_variant_membership_owning_namespace() {
    // the owning namespace of a VariantMembership is a variation definition or usage
    relationship_violates(
        "variation part def P { variant part a; }",
        "P",
        Metaclass::VariantMembership,
        false,
        "validateVariantMembershipOwningNamespace",
    );
    relationship_violates(
        "part def P { variant part a; }",
        "P",
        Metaclass::VariantMembership,
        true,
        "validateVariantMembershipOwningNamespace",
    );
}

// ---- Attributes (SysML 8.3.7) ----

#[test]
fn validate_attribute_definition_features() {
    // feature->forAll(not isComposite), the inherited features included
    let text = "part def P { part q; } attribute def A { attribute x; } attribute def B :> P;";
    satisfies(text, "A", "validateAttributeDefinitionFeatures");
    violates(text, "B", "validateAttributeDefinitionFeatures");
}

#[test]
fn validate_attribute_usage_features() {
    // feature->forAll(not isComposite), the features of its types included
    let text = "part def P { part q; } attribute def A; attribute a : A; attribute b : P;";
    satisfies(text, "a", "validateAttributeUsageFeatures");
    violates(text, "b", "validateAttributeUsageFeatures");
}

#[test]
fn validate_attribute_usage_is_reference() {
    // isReference: the lowering makes every attribute usage referential (ADR 0027, 1)
    satisfies(
        "part def P { attribute a; }",
        "P::a",
        "validateAttributeUsageIsReference",
    );
}

// ---- Enumerations (SysML 8.3.8) ----

#[test]
fn validate_enumeration_definition_is_variation() {
    // isVariation, which EnumerationDefinition redefines to be true (SysML 8.3.8.2)
    satisfies(
        "enum def E { enum a; enum b; }",
        "E",
        "validateEnumerationDefinitionIsVariation",
    );
}

// ---- Occurrences (SysML 8.3.9) ----

#[test]
fn validate_event_occurrence_usage_is_reference() {
    // isReference
    satisfies(
        "occurrence o; occurrence def O { event occurrence e ::> o; }",
        "O::e",
        "validateEventOccurrenceUsageIsReference",
    );
}

#[test]
fn validate_event_occurrence_usage_reference() {
    // referencedFeatureTarget() <> null implies
    // referencedFeatureTarget().oclIsKindOf(OccurrenceUsage)
    let text = "occurrence o; attribute a;
        occurrence def O { event occurrence e ::> o; event occurrence f ::> a; }";
    satisfies(text, "O::e", "validateEventOccurrenceUsageReference");
    violates(text, "O::f", "validateEventOccurrenceUsageReference");
    // an end of a message, as SimpleVehicleModel references them: `source` is the occurrence
    // usage Flows::messages::source, which the message specializes (ADR 0028, decision 10)
    let text = "occurrence def O {
            part p { event m.source; }
            message m;
        }";
    satisfies(
        text,
        "O::p::EventOccurrenceUsage#1",
        "validateEventOccurrenceUsageReference",
    );
}

#[test]
fn validate_occurrence_usage_individual_definition() {
    // occurrenceDefinition->selectByKind(OccurrenceDefinition)->select(isIndividual).size() <= 1
    let text = "individual occurrence def I1; individual occurrence def I2;
        occurrence a : I1; occurrence b : I1, I2;";
    satisfies(text, "a", "validateOccurrenceUsageIndividualDefinition");
    violates(text, "b", "validateOccurrenceUsageIndividualDefinition");
}

#[test]
fn validate_occurrence_usage_individual_usage() {
    // isIndividual implies individualDefinition <> null
    let text = "individual occurrence def I; individual occurrence a : I; individual occurrence b;";
    satisfies(text, "a", "validateOccurrenceUsageIndividualUsage");
    violates(text, "b", "validateOccurrenceUsageIndividualUsage");
}

#[test]
fn validate_occurrence_usage_is_portion() {
    // portionKind <> null implies isPortion, which the lowering sets with the portion kind
    // (SysML 8.2.2.9.2)
    satisfies(
        "occurrence def O { snapshot occurrence s; }",
        "O::s",
        "validateOccurrenceUsageIsPortion",
    );
}

#[test]
fn validate_occurrence_usage_portion_kind() {
    // portionKind <> null implies owningType is an OccurrenceDefinition or OccurrenceUsage
    satisfies(
        "occurrence def O { timeslice occurrence t; }",
        "O::t",
        "validateOccurrenceUsagePortionKind",
    );
    violates(
        "timeslice occurrence t;",
        "t",
        "validateOccurrenceUsagePortionKind",
    );
}

// ---- Parts (SysML 8.3.11) ----

#[test]
fn validate_part_usage_part_definition() {
    // partDefinition->notEmpty(): a part usage is typed by Parts::Part through its implied
    // subsetting of Parts::parts (SysML 8.4.7.2), which needs the libraries
    satisfies("part p;", "p", "validatePartUsagePartDefinition");
    satisfies(
        "item def I; part q : I;",
        "q",
        "validatePartUsagePartDefinition",
    );
    bare_violates("part p;", "p", "validatePartUsagePartDefinition");
}

// ---- Ports (SysML 8.3.12) ----

#[test]
fn validate_conjugated_port_definition_conjugated_port_definition_is_empty() {
    // conjugatedPortDefinition = null: the conjugated port definition owns no other
    satisfies(
        "port def Q;",
        "Q::ConjugatedPortDefinition#1",
        "validateConjugatedPortDefinitionConjugatedPortDefinitionIsEmpty",
    );
}

#[test]
fn validate_conjugated_port_definition_original_port_definition() {
    // ownedPortConjugator.originalPortDefinition = originalPortDefinition
    satisfies(
        "port def Q;",
        "Q::ConjugatedPortDefinition#1",
        "validateConjugatedPortDefinitionOriginalPortDefinition",
    );
}

#[test]
fn validate_port_definition_conjugated_port_definition() {
    // not oclIsKindOf(ConjugatedPortDefinition) implies
    // ownedMember->selectByKind(ConjugatedPortDefinition)->size() = 1
    satisfies(
        "port def Q;",
        "Q",
        "validatePortDefinitionConjugatedPortDefinition",
    );
    satisfies(
        "port def Q;",
        "Q::ConjugatedPortDefinition#1",
        "validatePortDefinitionConjugatedPortDefinition",
    );
}

#[test]
fn validate_port_definition_owned_usages_not_composite() {
    // ownedUsage->reject(oclIsKindOf(PortUsage))->forAll(not isComposite)
    satisfies(
        "port def Q { item i; port p; }",
        "Q",
        "validatePortDefinitionOwnedUsagesNotComposite",
    );
}

#[test]
fn validate_port_usage_is_reference() {
    // a port usage outside a port definition or usage is referential (SysML 8.4.8.2)
    let text = "part def P { port p; } port def Q { port s; }";
    satisfies(text, "P::p", "validatePortUsageIsReference");
    satisfies(text, "Q::s", "validatePortUsageIsReference");
}

#[test]
fn validate_port_usage_nested_usages_not_composite() {
    // nestedUsage->reject(oclIsKindOf(PortUsage))->forAll(not isComposite)
    satisfies(
        "port q { item i; port s; }",
        "q",
        "validatePortUsageNestedUsagesNotComposite",
    );
}

// ---- Connections (SysML 8.3.13) ----

#[test]
fn validate_connection_definition_is_sufficient() {
    // isSufficient: a connection definition always is (no text declares it otherwise)
    satisfies(
        "connection def C { end part a; end part b; }",
        "C",
        "validateConnectionDefinitionIsSufficient",
    );
}

// ---- Flows (SysML 8.3.16) ----

#[test]
fn validate_flow_definition_flow_ends() {
    // flowEnd->size() <= 2
    let c = "validateFlowDefinitionFlowEnds";
    satisfies("flow def F { end part a; end part b; }", "F", c);
    violates("flow def F { end part a; end part b; end part c; }", "F", c);
    // an inherited end counts, unless an owned end redefines it (KerML
    // checkFeatureEndRedefinition)
    satisfies(
        "flow def F { end part a; end part b; } flow def G :> F { end part c; }",
        "G",
        c,
    );
    violates(
        "flow def F { end part a; end part b; } flow def G :> F { end part c; end part d; end part e; }",
        "G",
        c,
    );
}

// ---- KerML validations of SysML's implied relationships (ADR 0028) ----

#[test]
fn an_implied_subsetting_of_a_unique_library_feature_needs_a_unique_usage() {
    // KerML validateSubsettingUniquenessConformance on the implied subsetting of
    // Parts::Part::ownedPorts (checkPortUsageOwnedPortSpecialization); only the libraries'
    // implied subsettings are exempt (decision 9)
    let c = "validateSubsettingUniquenessConformance";
    let implied_violates = |text: &str| {
        let m = sysml_model_with_library(text);
        let q = m.get("P::q");
        let view = sysml_semantics::view(&m.db, m.project, m.file);
        let subsetting = view
            .all_owned_relationships(q.ix())
            .find(|r| view.is_implied(*r) && view.metaclass(*r) == Metaclass::Subsetting)
            .expect("an implied subsetting");
        violated(&m, m.at(subsetting)).contains(&c)
    };
    assert!(implied_violates("part def P { port q[*] nonunique; }"));
    assert!(!implied_violates("part def P { port q[*]; }"));
}

// ---- Actions (SysML 8.3.17) ----

#[test]
fn validate_accept_action_usage_parameters() {
    // inputParameters()->size() >= 2, read with the inputs inherited from AcceptAction, which an
    // accept without `via` leaves its receiver to (ADR 0028)
    let text = "action def A { action acpt accept x; }";
    satisfies(text, "A::acpt", "validateAcceptActionUsageParameters");
    bare_violates(text, "A::acpt", "validateAcceptActionUsageParameters");
}

#[test]
fn validate_assignment_action_usage() {
    // referent <> null implies referent.featureTarget.mayTimeVary: a feature of an occurrence may
    // be assigned, one of a package not
    satisfies(
        "part def P { attribute x; action a { action asg assign x := 1; } }",
        "P::a::asg",
        "validateAssignmentActionUsage",
    );
    violates(
        "attribute x; action def A { action asg assign x := 1; }",
        "A::asg",
        "validateAssignmentActionUsage",
    );
}

#[test]
fn validate_assignment_action_usage_referent() {
    // ownedMembership->exists(not oclIsKindOf(OwningMembership) and
    // memberElement.oclIsKindOf(Feature)): the grammar always writes the referent
    satisfies(
        "action def A { attribute x; action asg assign x := 1; }",
        "A::asg",
        "validateAssignmentActionUsageReferent",
    );
}

#[test]
fn validate_control_node_incoming_successions() {
    // every incoming succession has target multiplicity 1..1: its end's default (ADR 0028,
    // decision 14) or the one written
    let c = "validateControlNodeIncomingSuccessions";
    satisfies(
        "action def A { action a1; first a1 then j; join j; }",
        "A::j",
        c,
    );
    violates(
        "action def A { action a1; first a1 then [0..1] j; join j; }",
        "A::j",
        c,
    );
}

#[test]
fn validate_control_node_is_composite() {
    // isComposite: the grammar writes a control node composite
    satisfies(
        "action def A { merge m; }",
        "A::m",
        "validateControlNodeIsComposite",
    );
}

#[test]
fn validate_control_node_outgoing_successions() {
    // every outgoing succession has source multiplicity 1..1
    let c = "validateControlNodeOutgoingSuccessions";
    satisfies(
        "action def A { action a1; fork f; first f then a1; }",
        "A::f",
        c,
    );
    violates(
        "action def A { action a1; fork f; first [0..1] f then a1; }",
        "A::f",
        c,
    );
}

#[test]
fn validate_control_node_owning_type() {
    // the owningType is an ActionDefinition or ActionUsage: the grammar writes control nodes only
    // in action bodies
    satisfies(
        "action def A { merge m; }",
        "A::m",
        "validateControlNodeOwningType",
    );
    satisfies(
        "action a { decide d; }",
        "a::d",
        "validateControlNodeOwningType",
    );
}

#[test]
fn validate_decision_node_incoming_successions() {
    // at most one incoming succession
    let c = "validateDecisionNodeIncomingSuccessions";
    satisfies(
        "action def A { action a1; first a1 then d; decide d; }",
        "A::d",
        c,
    );
    violates(
        "action def A { action a1; action a2; first a1 then d; first a2 then d; decide d; }",
        "A::d",
        c,
    );
}

#[test]
fn validate_decision_node_outgoing_successions() {
    // every outgoing succession has target multiplicity 0..1, written on its end (8.4.13.4)
    let c = "validateDecisionNodeOutgoingSuccessions";
    satisfies(
        "action def A { action a1; action a2; decide d; first d then [0..1] a1; first d then [0..1] a2; }",
        "A::d",
        c,
    );
    // the guarded notation (8.2.2.17.8) writes no multiplicity; its transitions are exempt (ADR
    // 0028)
    satisfies(
        "action def A { action a1; action a2; decide d; if true then a1; else a2; }",
        "A::d",
        c,
    );
    violates(
        "action def A { action a1; decide d; first d then a1; }",
        "A::d",
        c,
    );
}

#[test]
fn validate_fork_node_incoming_successions() {
    // at most one incoming succession
    let c = "validateForkNodeIncomingSuccessions";
    satisfies(
        "action def A { action a1; first a1 then f; fork f; }",
        "A::f",
        c,
    );
    violates(
        "action def A { action a1; action a2; first a1 then f; first a2 then f; fork f; }",
        "A::f",
        c,
    );
}

#[test]
fn validate_for_loop_action_usage_loop_variable() {
    // the first owned feature is a ReferenceUsage: the grammar writes the loop variable first
    satisfies(
        "action def A { action l for v in (1, 2) { } }",
        "A::l",
        "validateForLoopActionUsageLoopVariable",
    );
}

#[test]
fn validate_for_loop_action_usage_parameters() {
    // inputParameters()->size() = 2: the grammar writes the sequence and the body
    satisfies(
        "action def A { action l for v in (1, 2) { } }",
        "A::l",
        "validateForLoopActionUsageParameters",
    );
}

#[test]
fn validate_if_action_usage_parameters() {
    // inputParameters()->size() >= 2: the grammar writes the test and the then clause
    satisfies(
        "action def A { action i if true { } }",
        "A::i",
        "validateIfActionUsageParameters",
    );
}

#[test]
fn validate_join_node_outgoing_successions() {
    // at most one outgoing succession
    let c = "validateJoinNodeOutgoingSuccessions";
    satisfies(
        "action def A { action a1; join j; first j then a1; }",
        "A::j",
        c,
    );
    violates(
        "action def A { action a1; action a2; join j; first j then a1; first j then a2; }",
        "A::j",
        c,
    );
}

#[test]
fn validate_merge_node_incoming_successions() {
    // every incoming succession has source multiplicity 0..1, written on its end (8.4.13.4)
    let c = "validateMergeNodeIncomingSuccessions";
    satisfies(
        "action def A { action a1; action a2; first [0..1] a1 then m; first [0..1] a2 then m; merge m; }",
        "A::m",
        c,
    );
    satisfies(
        "action def A { action a1; action a2; first [0..1] a1 then m; if true then m; merge m; }",
        "A::m",
        c,
    );
    violates(
        "action def A { action a1; first a1 then m; merge m; }",
        "A::m",
        c,
    );
}

#[test]
fn validate_merge_node_outgoing_successions() {
    // at most one outgoing succession
    let c = "validateMergeNodeOutgoingSuccessions";
    satisfies(
        "action def A { action a1; merge m; first m then a1; }",
        "A::m",
        c,
    );
    violates(
        "action def A { action a1; action a2; merge m; first m then a1; first m then a2; }",
        "A::m",
        c,
    );
}

#[test]
fn validate_perform_action_usage_reference() {
    // referencedFeatureTarget() <> null implies referencedFeatureTarget().oclIsKindOf(ActionUsage)
    let c = "validatePerformActionUsageReference";
    satisfies(
        "action act; part p { perform act; }",
        "p::PerformActionUsage#1",
        c,
    );
    violates(
        "part q; part p { perform q; }",
        "p::PerformActionUsage#1",
        c,
    );
}

#[test]
fn validate_send_action_parameters() {
    // inputParameters()->size() >= 3, read with the inputs inherited from SendAction, which a send
    // without `via` or `to` leaves its sender and receiver to (ADR 0028)
    let text = "action def A { action s send 1; }";
    satisfies(text, "A::s", "validateSendActionParameters");
    bare_violates(text, "A::s", "validateSendActionParameters");
}

#[test]
fn validate_trigger_invocation_expression_after_argument() {
    // kind = after implies the argument is a ScalarQuantityValue with a DurationUnit as its mRef,
    // as the model types it: a DurationValue
    let c = "validateTriggerInvocationExpressionAfterArgument";
    satisfies(
        "action def A { attribute d : ISQBase::DurationValue; action acpt accept after d; }",
        "A::acpt::ReferenceUsage#1::TriggerInvocationExpression#1",
        c,
    );
    violates(
        "action def A { action acpt accept after 30; }",
        "A::acpt::ReferenceUsage#1::TriggerInvocationExpression#1",
        c,
    );
}

#[test]
fn validate_trigger_invocation_expression_at_argument() {
    // kind = at implies the argument's result specializes Time::TimeInstantValue
    let c = "validateTriggerInvocationExpressionAtArgument";
    satisfies(
        "action def A { attribute t : Time::TimeInstantValue; action acpt accept at t; }",
        "A::acpt::ReferenceUsage#1::TriggerInvocationExpression#1",
        c,
    );
    violates(
        "action def A { action acpt accept at 1; }",
        "A::acpt::ReferenceUsage#1::TriggerInvocationExpression#1",
        c,
    );
}

#[test]
fn validate_trigger_invocation_expression_when_argument() {
    // kind = when implies the argument refers to an Expression whose result is a Boolean
    let c = "validateTriggerInvocationExpressionWhenArgument";
    satisfies(
        "action def A { attribute n : ScalarValues::Integer; action acpt accept when n > 0; }",
        "A::acpt::ReferenceUsage#1::TriggerInvocationExpression#1",
        c,
    );
    violates(
        "action def A { action acpt accept when 1; }",
        "A::acpt::ReferenceUsage#1::TriggerInvocationExpression#1",
        c,
    );
}

#[test]
fn validate_while_loop_action_usage() {
    // inputParameters()->size() >= 2: the grammar writes the test (or an empty parameter for
    // `loop`) and the body
    satisfies(
        "action def A { action w while true { } }",
        "A::w",
        "validateWhileLoopActionUsage",
    );
    satisfies(
        "action def A { action w loop { } }",
        "A::w",
        "validateWhileLoopActionUsage",
    );
}

// ---- States (SysML 8.3.18) ----

#[test]
fn validate_exhibit_state_usage_reference() {
    // referencedFeatureTarget() <> null implies referencedFeatureTarget().oclIsKindOf(StateUsage)
    let c = "validateExhibitStateUsageReference";
    satisfies(
        "state st; part p { exhibit st; }",
        "p::ExhibitStateUsage#1",
        c,
    );
    violates(
        "action act; part p { exhibit act; }",
        "p::ExhibitStateUsage#1",
        c,
    );
}

#[test]
fn validate_state_definition_parallel_subactions() {
    // isParallel implies ownedAction.incomingTransition->isEmpty() and
    // ownedAction.outgoingTransition->isEmpty()
    let c = "validateStateDefinitionParallelSubactions";
    satisfies("state def S parallel { state s1; state s2; }", "S", c);
    violates(
        "state def S parallel { state s1; state s2; transition first s1 then s2; }",
        "S",
        c,
    );
}

#[test]
fn validate_state_definition_state_subaction_kind() {
    // the StateSubactionMemberships have distinct kinds
    let c = "validateStateDefinitionStateSubactionKind";
    satisfies(
        "state def S { entry action a; do action b; exit action e; }",
        "S",
        c,
    );
    violates("state def S { entry action a; entry action b; }", "S", c);
}

#[test]
fn validate_state_subaction_membership_owning_type() {
    // the owningType is a StateDefinition or StateUsage: the grammar writes entry, do and exit
    // actions only in state bodies
    let m = sysml_model_with_library("state def S { entry action a; }");
    let r = m.relationship("S", Metaclass::StateSubactionMembership, 1);
    assert!(!violated(&m, r).contains(&"validateStateSubactionMembershipOwningType"));
}

#[test]
fn validate_state_usage_parallel_subactions() {
    // isParallel implies nestedAction.incomingTransition->isEmpty() and
    // nestedAction.outgoingTransition->isEmpty()
    let c = "validateStateUsageParallelSubactions";
    satisfies("state s parallel { state s1; state s2; }", "s", c);
    violates(
        "state s parallel { state s1; state s2; transition first s1 then s2; }",
        "s",
        c,
    );
}

#[test]
fn validate_state_usage_state_subaction_kind() {
    // the StateSubactionMemberships have distinct kinds
    let c = "validateStateUsageStateSubactionKind";
    satisfies("state s { entry action a; exit action e; }", "s", c);
    violates("state s { exit action a; exit action b; }", "s", c);
}

/// The n-th TransitionFeatureMembership of the transition `t` in a state definition `S`.
fn transition_feature_violated(text: &str, n: usize, constraint: &str) -> bool {
    let m = sysml_model_with_library(text);
    let r = m.relationship("S::t", Metaclass::TransitionFeatureMembership, n);
    violated(&m, r).contains(&constraint)
}

#[test]
fn validate_transition_feature_membership_effect_action() {
    // kind = effect implies transitionFeature.oclIsKindOf(ActionUsage): the grammar writes an
    // action usage
    let text = "state def S { state s1; transition t first s1 do send 1 then s1; }";
    assert!(!transition_feature_violated(
        text,
        1,
        "validateTransitionFeatureMembershipEffectAction"
    ));
}

#[test]
fn validate_transition_feature_membership_guard_expression() {
    // kind = guard implies the guard is an Expression with a Boolean result of multiplicity 1..1.
    // A guard subsets `TransitionAction::guard`, whose result its result redefines, so with the
    // libraries every guard's result is a Boolean; without them it is not
    let c = "validateTransitionFeatureMembershipGuardExpression";
    let text = "state def S { state s1; transition t first s1 if true then s1; }";
    assert!(!transition_feature_violated(text, 1, c));
    let bare = sysml_model(text);
    let r = bare.relationship("S::t", Metaclass::TransitionFeatureMembership, 1);
    assert!(violated(&bare, r).contains(&c));
}

#[test]
fn validate_transition_feature_membership_owning_type() {
    // the owningType is a TransitionUsage: the grammar writes transition features only there
    let text = "state def S { state s1; transition t first s1 accept x then s1; }";
    assert!(!transition_feature_violated(
        text,
        1,
        "validateTransitionFeatureMembershipOwningType"
    ));
}

#[test]
fn validate_transition_feature_membership_trigger_action() {
    // kind = trigger implies transitionFeature.oclIsKindOf(AcceptActionUsage): the grammar writes
    // an accept action usage
    let text = "state def S { state s1; transition t first s1 accept x then s1; }";
    assert!(!transition_feature_violated(
        text,
        1,
        "validateTransitionFeatureMembershipTriggerAction"
    ));
}

#[test]
fn validate_transition_usage_parameters() {
    // inputParameters()->size() >= 1, or >= 2 with a triggerAction: the lowering writes the
    // transitionLinkSource parameter, and the payload one with a trigger (ADR 0027)
    let c = "validateTransitionUsageParameters";
    satisfies(
        "state def S { state s1; transition t first s1 then s1; }",
        "S::t",
        c,
    );
    satisfies(
        "state def S { state s1; transition t first s1 accept x then s1; }",
        "S::t",
        c,
    );
}

#[test]
fn validate_transition_usage_succession() {
    // the first owned Succession has an ActionUsage as the featureTarget of its targetFeature
    let c = "validateTransitionUsageSuccession";
    satisfies(
        "state def S { state s1; transition t first s1 then s1; }",
        "S::t",
        c,
    );
    violates(
        "state def S { state s1; attribute x; transition t first s1 then x; }",
        "S::t",
        c,
    );
}

#[test]
fn validate_transition_usage_trigger_actions() {
    // a transition whose source is not a state has no triggerAction
    let c = "validateTransitionUsageTriggerActions";
    satisfies(
        "state def S { state s1; transition t first s1 accept x then s1; }",
        "S::t",
        c,
    );
    violates(
        "state def S { entry action e; state s1; transition t first e accept x then s1; }",
        "S::t",
        c,
    );
}

// ---- Constraints (SysML 8.3.20) ----

#[test]
fn validate_assert_constraint_usage_reference() {
    // referencedFeatureTarget() <> null implies referencedFeatureTarget().oclIsKindOf(
    // ConstraintUsage) (the OCL's `referencedFeaureTarget` read as `referencedFeatureTarget`)
    let c = "validateAssertConstraintUsageReference";
    satisfies(
        "constraint k; part def P { assert k; }",
        "P::AssertConstraintUsage#1",
        c,
    );
    violates(
        "part q; part def P { assert q; }",
        "P::AssertConstraintUsage#1",
        c,
    );
}

// ---- Requirements (SysML 8.3.21) ----

#[test]
fn validate_actor_membership_owning_type() {
    // the owningType is a requirement or case definition or usage: the grammar writes actors only
    // in their bodies
    let m = sysml_model_with_library("requirement def R { actor a; } use case u { actor b; }");
    for p in ["R", "u"] {
        let r = m.relationship(p, Metaclass::ActorMembership, 1);
        assert!(!violated(&m, r).contains(&"validateActorMembershipOwningType"));
    }
}

#[test]
fn validate_framed_concern_membership_constraint_kind() {
    // kind = requirement: the grammar gives every framed concern that kind
    let m = sysml_model_with_library("requirement def R { frame concern c; }");
    let r = m.relationship("R", Metaclass::FramedConcernMembership, 1);
    assert!(!violated(&m, r).contains(&"validateFramedConcernMembershipConstraintKind"));
}

#[test]
fn validate_requirement_constraint_membership_is_composite() {
    // ownedConstraint.isComposite: the grammar writes no `ref` before `assume` or `require`
    let m = sysml_model_with_library(
        "constraint k; requirement def R { require k; assume constraint a; }",
    );
    for i in [1, 2] {
        let r = m.relationship("R", Metaclass::RequirementConstraintMembership, i);
        assert!(!violated(&m, r).contains(&"validateRequirementConstraintMembershipIsComposite"));
    }
}

#[test]
fn validate_requirement_constraint_membership_owning_type() {
    // the owningType is a RequirementDefinition or RequirementUsage: the grammar writes assumed
    // and required constraints only in requirement bodies
    let m = sysml_model_with_library("requirement r { require constraint a; }");
    let r = m.relationship("r", Metaclass::RequirementConstraintMembership, 1);
    assert!(!violated(&m, r).contains(&"validateRequirementConstraintMembershipOwningType"));
}

#[test]
fn validate_requirement_definition_only_one_subject() {
    // featureMembership->selectByKind(SubjectMembership)->size() <= 1
    let c = "validateRequirementDefinitionOnlyOneSubject";
    satisfies("requirement def R { subject s; }", "R", c);
    satisfies("requirement def R;", "R", c);
    violates("requirement def R { subject s1; subject s2; }", "R", c);
}

#[test]
fn validate_requirement_definition_subject_parameter_position() {
    // input->notEmpty() and input->first() = subjectParameter
    let c = "validateRequirementDefinitionSubjectParameterPosition";
    satisfies("requirement def R { subject s; in x; }", "R", c);
    satisfies("requirement def R;", "R", c);
    violates("requirement def R { in x; subject s; }", "R", c);
}

#[test]
fn validate_requirement_usage_only_one_subject() {
    // featureMembership->selectByKind(SubjectMembership)->size() <= 1
    let c = "validateRequirementUsageOnlyOneSubject";
    satisfies("requirement r { subject s; }", "r", c);
    violates("requirement r { subject s1; subject s2; }", "r", c);
}

#[test]
fn validate_requirement_usage_subject_parameter_position() {
    // input->notEmpty() and input->first() = subjectParameter
    let c = "validateRequirementUsageSubjectParameterPosition";
    satisfies("requirement r { subject s; in x; }", "r", c);
    violates("requirement r { in x; subject s; }", "r", c);
}

#[test]
fn validate_satisfy_requirement_usage_reference() {
    // referencedFeatureTarget() <> null implies referencedFeatureTarget().oclIsKindOf(
    // RequirementUsage)
    let c = "validateSatisfyRequirementUsageReference";
    satisfies(
        "requirement r; part def P { satisfy r; }",
        "P::SatisfyRequirementUsage#1",
        c,
    );
    violates(
        "part q; part def P { satisfy q; }",
        "P::SatisfyRequirementUsage#1",
        c,
    );
}

#[test]
fn validate_stakeholder_membership_owning_type() {
    // the owningType is a RequirementDefinition or RequirementUsage: the grammar writes
    // stakeholders only in requirement bodies
    let m = sysml_model_with_library("requirement def R { stakeholder s; }");
    let r = m.relationship("R", Metaclass::StakeholderMembership, 1);
    assert!(!violated(&m, r).contains(&"validateStakeholderMembershipOwningType"));
}

#[test]
fn validate_subject_membership_owning_type() {
    // the owningType is a requirement or case definition or usage (the OCL's oclIsType, and its
    // `RequiremenCaseRequirementDefinition`, read as in ADR 0028): the grammar writes subjects
    // only in their bodies, and a satisfy requirement usage's subject is in a requirement usage
    let m = sysml_model_with_library(
        "requirement def R { subject s; } analysis a { subject t; } \
         part def P { part q; satisfy R by q; }",
    );
    for p in ["R", "a", "P::SatisfyRequirementUsage#1"] {
        let r = m.relationship(p, Metaclass::SubjectMembership, 1);
        assert!(
            !violated(&m, r).contains(&"validateSubjectMembershipOwningType"),
            "{p}"
        );
    }
}

// ---- Cases (SysML 8.3.22) ----

#[test]
fn validate_case_definition_only_one_objective() {
    // featureMembership->selectByKind(ObjectiveMembership)->size() <= 1: an objective redefines
    // the inherited Cases::Case::obj
    let c = "validateCaseDefinitionOnlyOneObjective";
    satisfies("case def C { objective o; }", "C", c);
    satisfies("case def C;", "C", c);
    violates("case def C { objective o1; objective o2; }", "C", c);
}

#[test]
fn validate_case_definition_only_one_subject() {
    // featureMembership->selectByKind(SubjectMembership)->size() <= 1
    let c = "validateCaseDefinitionOnlyOneSubject";
    satisfies("case def C { subject s; }", "C", c);
    satisfies("case def C;", "C", c);
    violates("case def C { subject s1; subject s2; }", "C", c);
}

#[test]
fn validate_case_definition_subject_parameter_position() {
    // input->notEmpty() and input->first() = subjectParameter
    let c = "validateCaseDefinitionSubjectParameterPosition";
    satisfies("case def C { subject s; in x; }", "C", c);
    satisfies("case def C;", "C", c);
    violates("case def C { in x; subject s; }", "C", c);
}

#[test]
fn validate_case_usage_only_one_objective() {
    // featureMembership->selectByKind(ObjectiveMembership)->size() <= 1
    let c = "validateCaseUsageOnlyOneObjective";
    satisfies("case c { objective o; }", "c", c);
    violates("case c { objective o1; objective o2; }", "c", c);
}

#[test]
fn validate_case_usage_only_one_subject() {
    // featureMembership->selectByKind(SubjectMembership)->size() <= 1
    let c = "validateCaseUsageOnlyOneSubject";
    satisfies("case c { subject s; }", "c", c);
    violates("case c { subject s1; subject s2; }", "c", c);
}

#[test]
fn validate_case_usage_subject_parameter_position() {
    // input->notEmpty() and input->first() = subjectParameter
    let c = "validateCaseUsageSubjectParameterPosition";
    satisfies("case c { subject s; in x; }", "c", c);
    violates("case c { in x; subject s; }", "c", c);
}

#[test]
fn validate_objective_membership_is_composite() {
    // ownedObjectiveRequirement.isComposite: the grammar writes no `ref` before `objective`
    let m = sysml_model_with_library("case def C { objective o; }");
    let r = m.relationship("C", Metaclass::ObjectiveMembership, 1);
    assert!(!violated(&m, r).contains(&"validateObjectiveMembershipIsComposite"));
}

#[test]
fn validate_objective_membership_owning_type() {
    // the owningType is a case definition or usage (the OCL's oclIsType read as oclIsKindOf, as
    // the library's VerificationCase owns an objective; ADR 0028): the grammar writes objectives
    // only in case bodies
    let m = sysml_model_with_library("case def C { objective o; } verification v { objective p; }");
    for p in ["C", "v"] {
        let r = m.relationship(p, Metaclass::ObjectiveMembership, 1);
        assert!(
            !violated(&m, r).contains(&"validateObjectiveMembershipOwningType"),
            "{p}"
        );
    }
}

// ---- Use cases (SysML 8.3.25) ----

#[test]
fn validate_include_use_case_usage_reference() {
    // referencedFeatureTarget() <> null implies referencedFeatureTarget().oclIsKindOf(
    // UseCaseUsage)
    let c = "validateIncludeUseCaseUsageReference";
    satisfies(
        "use case u; use case def U { include u; }",
        "U::IncludeUseCaseUsage#1",
        c,
    );
    violates(
        "part q; use case def U { include q; }",
        "U::IncludeUseCaseUsage#1",
        c,
    );
}

// ---- Verification cases (SysML 8.3.24) ----

#[test]
fn validate_requirement_verification_membership_kind() {
    // kind = requirement: the grammar gives every verified requirement that kind
    let m =
        sysml_model_with_library("requirement r; verification def V { objective o { verify r; } }");
    let rel = m.relationship("V::o", Metaclass::RequirementVerificationMembership, 1);
    assert!(!violated(&m, rel).contains(&"validateRequirementVerificationMembershipKind"));
}

#[test]
fn validate_requirement_verification_membership_owning_type() {
    // the owningType is a RequirementUsage owned through an ObjectiveMembership
    let c = "validateRequirementVerificationMembershipOwningType";
    let m =
        sysml_model_with_library("requirement r; verification def V { objective o { verify r; } }");
    let rel = m.relationship("V::o", Metaclass::RequirementVerificationMembership, 1);
    assert!(!violated(&m, rel).contains(&c));
    let m = sysml_model_with_library("requirement r; requirement q { verify r; }");
    let rel = m.relationship("q", Metaclass::RequirementVerificationMembership, 1);
    assert!(violated(&m, rel).contains(&c));
}

// ---- Views and viewpoints (SysML 8.3.26) ----

#[test]
fn validate_expose_is_import_all() {
    // isImportAll: the grammar makes every expose import all
    let m = sysml_model_with_library("package Q { part a; } view v { expose Q::*; }");
    let r = m.relationship("v", Metaclass::NamespaceExpose, 1);
    assert!(!violated(&m, r).contains(&"validateExposeIsImportAll"));
}

#[test]
fn validate_expose_owning_namespace() {
    // importOwningNamespace.oclIsType(ViewUsage): the grammar writes exposes only in view usages
    let m = sysml_model_with_library("package Q { part a; } view v { expose Q::a; }");
    let r = m.relationship("v", Metaclass::MembershipExpose, 1);
    assert!(!violated(&m, r).contains(&"validateExposeOwningNamespace"));
}

#[test]
fn validate_expose_visibility() {
    // visibility = protected: the grammar writes no visibility on an expose, which is protected
    let m = sysml_model_with_library("package Q { part a; } view v { expose Q::a; }");
    let r = m.relationship("v", Metaclass::MembershipExpose, 1);
    assert!(!violated(&m, r).contains(&"validateExposeVisibility"));
}

#[test]
fn validate_view_definition_only_one_view_rendering() {
    // featureMembership->selectByKind(ViewRenderingMembership)->size() <= 1
    let c = "validateViewDefinitionOnlyOneViewRendering";
    satisfies("view def V { render rendering r; }", "V", c);
    violates(
        "view def V { render rendering r1; render rendering r2; }",
        "V",
        c,
    );
}

#[test]
fn validate_view_rendering_membership_owning_type() {
    // the owningType is a ViewDefinition or ViewUsage: the grammar writes renderings only in view
    // bodies
    let m = sysml_model_with_library(
        "view def V { render rendering r; } view v { render rendering s; }",
    );
    for p in ["V", "v"] {
        let r = m.relationship(p, Metaclass::ViewRenderingMembership, 1);
        assert!(
            !violated(&m, r).contains(&"validateViewRenderingMembershipOwningType"),
            "{p}"
        );
    }
}

#[test]
fn validate_view_usage_only_one_view_rendering() {
    // featureMembership->selectByKind(ViewRenderingMembership)->size() <= 1
    let c = "validateViewUsageOnlyOneViewRendering";
    satisfies("view v { render rendering r; }", "v", c);
    violates(
        "view v { render rendering r1; render rendering r2; }",
        "v",
        c,
    );
}
