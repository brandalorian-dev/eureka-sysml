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
