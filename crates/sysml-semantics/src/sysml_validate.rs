// SPDX-License-Identifier: Apache-2.0
//! The validation constraints of SysML (8.3; step 1b.3): one function per `validate…` constraint
//! of `SysML.xmi`, from its OCL, read on the view of a file (ADR 0022).
//!
//! A validation holds for an element when the constraint does not apply to it (its metaclass is
//! not the constraint's) or when the element satisfies it; `validate::violations` reports these
//! with the KerML ones, as errors whose code is the constraint's name and whose clause is that of
//! the constraint's metaclass (ADR 0012). The inventory of every constraint, with its status, is
//! `crates/sysml-semantics/sysml_validations.json`, kept equal to `SysML.xmi` by
//! `tests/sysml_validations_inventory.rs`. ADR 0028 records the readings of the OCL.

use sysml_model::{Attr, Metaclass as M};

use crate::derived as d;
use crate::derived::metaclass;
use crate::resolve::{Global, Project};
use crate::validate::Validation;

/// The validations implemented: metaclass, constraint name, the clause of the metaclass, and the
/// function, in the order of the clauses of SysML 8.3.
pub const VALIDATIONS: &[(M, &str, &str, Validation)] = &[
    // ---- Definition and usage (SysML 8.3.6) ----
    (
        M::Definition,
        "validateDefinitionVariationIsAbstract",
        "SysML 8.3.6.2",
        validate_definition_variation_is_abstract,
    ),
    (
        M::Definition,
        "validateDefinitionVariationOwnedFeatureMembership",
        "SysML 8.3.6.2",
        validate_definition_variation_owned_feature_membership,
    ),
    (
        M::Definition,
        "validateDefinitionVariationSpecialization",
        "SysML 8.3.6.2",
        validate_definition_variation_specialization,
    ),
    (
        M::ReferenceUsage,
        "validateReferenceUsageIsReference",
        "SysML 8.3.6.3",
        validate_reference_usage_is_reference,
    ),
    (
        M::Usage,
        "validateUsageIsReferential",
        "SysML 8.3.6.4",
        validate_usage_is_referential,
    ),
    (
        M::Usage,
        "validateUsageVariationIsAbstract",
        "SysML 8.3.6.4",
        validate_usage_variation_is_abstract,
    ),
    (
        M::Usage,
        "validateUsageVariationOwnedFeatureMembership",
        "SysML 8.3.6.4",
        validate_usage_variation_owned_feature_membership,
    ),
    (
        M::Usage,
        "validateUsageVariationSpecialization",
        "SysML 8.3.6.4",
        validate_usage_variation_specialization,
    ),
    (
        M::VariantMembership,
        "validateVariantMembershipOwningNamespace",
        "SysML 8.3.6.5",
        validate_variant_membership_owning_namespace,
    ),
    // ---- Attributes (SysML 8.3.7) ----
    (
        M::AttributeDefinition,
        "validateAttributeDefinitionFeatures",
        "SysML 8.3.7.2",
        validate_attribute_definition_features,
    ),
    (
        M::AttributeUsage,
        "validateAttributeUsageFeatures",
        "SysML 8.3.7.3",
        validate_attribute_usage_features,
    ),
    (
        M::AttributeUsage,
        "validateAttributeUsageIsReference",
        "SysML 8.3.7.3",
        validate_attribute_usage_is_reference,
    ),
    // ---- Enumerations (SysML 8.3.8) ----
    (
        M::EnumerationDefinition,
        "validateEnumerationDefinitionIsVariation",
        "SysML 8.3.8.2",
        validate_enumeration_definition_is_variation,
    ),
    // ---- Occurrences (SysML 8.3.9) ----
    (
        M::EventOccurrenceUsage,
        "validateEventOccurrenceUsageIsReference",
        "SysML 8.3.9.2",
        validate_event_occurrence_usage_is_reference,
    ),
    (
        M::EventOccurrenceUsage,
        "validateEventOccurrenceUsageReference",
        "SysML 8.3.9.2",
        validate_event_occurrence_usage_reference,
    ),
    (
        M::OccurrenceUsage,
        "validateOccurrenceUsageIndividualDefinition",
        "SysML 8.3.9.4",
        validate_occurrence_usage_individual_definition,
    ),
    (
        M::OccurrenceUsage,
        "validateOccurrenceUsageIndividualUsage",
        "SysML 8.3.9.4",
        validate_occurrence_usage_individual_usage,
    ),
    (
        M::OccurrenceUsage,
        "validateOccurrenceUsageIsPortion",
        "SysML 8.3.9.4",
        validate_occurrence_usage_is_portion,
    ),
    (
        M::OccurrenceUsage,
        "validateOccurrenceUsagePortionKind",
        "SysML 8.3.9.4",
        validate_occurrence_usage_portion_kind,
    ),
    // ---- Parts (SysML 8.3.11) ----
    (
        M::PartUsage,
        "validatePartUsagePartDefinition",
        "SysML 8.3.11.3",
        validate_part_usage_part_definition,
    ),
    // ---- Ports (SysML 8.3.12) ----
    (
        M::ConjugatedPortDefinition,
        "validateConjugatedPortDefinitionConjugatedPortDefinitionIsEmpty",
        "SysML 8.3.12.2",
        validate_conjugated_port_definition_conjugated_port_definition_is_empty,
    ),
    (
        M::ConjugatedPortDefinition,
        "validateConjugatedPortDefinitionOriginalPortDefinition",
        "SysML 8.3.12.2",
        validate_conjugated_port_definition_original_port_definition,
    ),
    (
        M::PortDefinition,
        "validatePortDefinitionConjugatedPortDefinition",
        "SysML 8.3.12.5",
        validate_port_definition_conjugated_port_definition,
    ),
    (
        M::PortDefinition,
        "validatePortDefinitionOwnedUsagesNotComposite",
        "SysML 8.3.12.5",
        validate_port_definition_owned_usages_not_composite,
    ),
    (
        M::PortUsage,
        "validatePortUsageIsReference",
        "SysML 8.3.12.6",
        validate_port_usage_is_reference,
    ),
    (
        M::PortUsage,
        "validatePortUsageNestedUsagesNotComposite",
        "SysML 8.3.12.6",
        validate_port_usage_nested_usages_not_composite,
    ),
    // ---- Connections (SysML 8.3.13) ----
    (
        M::ConnectionDefinition,
        "validateConnectionDefinitionIsSufficient",
        "SysML 8.3.13.3",
        validate_connection_definition_is_sufficient,
    ),
    // ---- Flows (SysML 8.3.16) ----
    (
        M::FlowDefinition,
        "validateFlowDefinitionFlowEnds",
        "SysML 8.3.16.2",
        validate_flow_definition_flow_ends,
    ),
];

// ---- helpers ----

fn is(db: &dyn salsa::Database, project: Project, x: Global, m: M) -> bool {
    metaclass(db, project, x).specializes(m)
}

fn flag(db: &dyn salsa::Database, project: Project, x: Global, a: Attr) -> bool {
    crate::view(db, project, x.file).flag(x.ix(), a)
}

fn variation(db: &dyn salsa::Database, project: Project, x: Global) -> bool {
    flag(db, project, x, Attr::IsVariation)
}

/// `isVariation implies isAbstract`, for an element of metaclass `m`.
fn variation_is_abstract(db: &dyn salsa::Database, project: Project, x: Global, m: M) -> bool {
    !is(db, project, x, m) || !variation(db, project, x) || flag(db, project, x, Attr::IsAbstract)
}

/// `isVariation implies ownedFeatureMembership->isEmpty()`, for an element of metaclass `m`.
fn variation_owns_no_features(db: &dyn salsa::Database, project: Project, x: Global, m: M) -> bool {
    !is(db, project, x, m)
        || !variation(db, project, x)
        || d::owned_feature_membership(db, project, x).is_empty()
}

/// `isVariation implies not ownedSpecialization.specific->exists(…)`, for variations of the
/// metaclasses `kinds`. The specific of an owned specialization is the element itself, so the OCL
/// is read with the general, as SysML 8.4.2.3 states the rule: "it is not valid for a variation to
/// specialize another variation" (ADR 0028).
fn variation_specializes_no_variation(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
    m: M,
    kinds: &[M],
) -> bool {
    !is(db, project, x, m)
        || !variation(db, project, x)
        || !d::owned_specialization(db, project, x)
            .into_iter()
            .any(|r| {
                d::target(db, project, r).into_iter().any(|s| {
                    kinds.iter().any(|k| is(db, project, s, *k)) && variation(db, project, s)
                })
            })
}

/// `feature->forAll(not isComposite)`.
fn no_composite_features(db: &dyn salsa::Database, project: Project, x: Global) -> bool {
    d::feature(db, project, x)
        .into_iter()
        .all(|f| !flag(db, project, f, Attr::IsComposite))
}

/// `usages->reject(oclIsKindOf(PortUsage))->forAll(not isComposite)`.
fn only_ports_composite(db: &dyn salsa::Database, project: Project, usages: Vec<Global>) -> bool {
    usages
        .into_iter()
        .filter(|u| !is(db, project, *u, M::PortUsage))
        .all(|u| !flag(db, project, u, Attr::IsComposite))
}

// ---- Definition and usage (SysML 8.3.6) ----

/// SysML 8.3.6.2 validateDefinitionVariationIsAbstract: `isVariation implies isAbstract`.
pub fn validate_definition_variation_is_abstract(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    variation_is_abstract(db, project, x, M::Definition)
}

/// SysML 8.3.6.2 validateDefinitionVariationOwnedFeatureMembership: `isVariation implies
/// ownedFeatureMembership->isEmpty()`.
pub fn validate_definition_variation_owned_feature_membership(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    variation_owns_no_features(db, project, x, M::Definition)
}

/// SysML 8.3.6.2 validateDefinitionVariationSpecialization: `isVariation implies not
/// ownedSpecialization.specific->exists(oclIsKindOf(Definition) and
/// oclAsType(Definition).isVariation)`.
pub fn validate_definition_variation_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    variation_specializes_no_variation(db, project, x, M::Definition, &[M::Definition])
}

/// SysML 8.3.6.3 validateReferenceUsageIsReference: `isReference`.
pub fn validate_reference_usage_is_reference(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::ReferenceUsage) || d::is_reference(db, project, x)
}

/// SysML 8.3.6.4 validateUsageIsReferential: `direction <> null or isEnd or
/// featuringType->isEmpty() implies isReference`.
pub fn validate_usage_is_referential(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    if !is(db, project, x, M::Usage) {
        return true;
    }
    let directed = crate::view(db, project, x.file)
        .values(x.ix(), Attr::Direction)
        .next()
        .is_some();
    let applies = directed
        || flag(db, project, x, Attr::IsEnd)
        || d::featuring_type(db, project, x).is_empty();
    !applies || d::is_reference(db, project, x)
}

/// SysML 8.3.6.4 validateUsageVariationIsAbstract: `isVariation implies isAbstract`.
pub fn validate_usage_variation_is_abstract(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    variation_is_abstract(db, project, x, M::Usage)
}

/// SysML 8.3.6.4 validateUsageVariationOwnedFeatureMembership: `isVariation implies
/// ownedFeatureMembership->isEmpty()`.
pub fn validate_usage_variation_owned_feature_membership(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    variation_owns_no_features(db, project, x, M::Usage)
}

/// SysML 8.3.6.4 validateUsageVariationSpecialization: `isVariation implies not
/// ownedSpecialization.specific->exists(oclIsKindOf(Definition) and
/// oclAsType(Definition).isVariation or oclIsKindOf(Usage) and oclAsType(Usage).isVariation)`.
pub fn validate_usage_variation_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    variation_specializes_no_variation(db, project, x, M::Usage, &[M::Definition, M::Usage])
}

/// SysML 8.3.6.5 validateVariantMembershipOwningNamespace: the membership's owning namespace is
/// a variation definition or usage.
pub fn validate_variant_membership_owning_namespace(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    if !is(db, project, x, M::VariantMembership) {
        return true;
    }
    let v = crate::view(db, project, x.file);
    v.owning_related_element(x.ix()).is_some_and(|n| {
        let n = Global {
            file: x.file,
            index: n.index() as u32,
        };
        (is(db, project, n, M::Definition) || is(db, project, n, M::Usage))
            && variation(db, project, n)
    })
}

// ---- Attributes (SysML 8.3.7) ----

/// SysML 8.3.7.2 validateAttributeDefinitionFeatures: `feature->forAll(not isComposite)`.
pub fn validate_attribute_definition_features(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::AttributeDefinition) || no_composite_features(db, project, x)
}

/// SysML 8.3.7.3 validateAttributeUsageFeatures: `feature->forAll(not isComposite)`.
pub fn validate_attribute_usage_features(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::AttributeUsage) || no_composite_features(db, project, x)
}

/// SysML 8.3.7.3 validateAttributeUsageIsReference: `isReference`.
pub fn validate_attribute_usage_is_reference(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::AttributeUsage) || d::is_reference(db, project, x)
}

// ---- Enumerations (SysML 8.3.8) ----

/// SysML 8.3.8.2 validateEnumerationDefinitionIsVariation: `isVariation`.
pub fn validate_enumeration_definition_is_variation(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::EnumerationDefinition) || variation(db, project, x)
}

// ---- Occurrences (SysML 8.3.9) ----

/// SysML 8.3.9.2 validateEventOccurrenceUsageIsReference: `isReference`.
pub fn validate_event_occurrence_usage_is_reference(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::EventOccurrenceUsage) || d::is_reference(db, project, x)
}

/// SysML 8.3.9.2 validateEventOccurrenceUsageReference: `referencedFeatureTarget() <> null implies
/// referencedFeatureTarget().oclIsKindOf(OccurrenceUsage)`.
pub fn validate_event_occurrence_usage_reference(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::EventOccurrenceUsage)
        || d::referenced_feature_target(db, project, x)
            .is_none_or(|t| is(db, project, t, M::OccurrenceUsage))
}

/// SysML 8.3.9.4 validateOccurrenceUsageIndividualDefinition:
/// `occurrenceDefinition->selectByKind(OccurrenceDefinition)->select(isIndividual).size() <= 1`.
pub fn validate_occurrence_usage_individual_definition(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::OccurrenceUsage) || d::individual_definitions(db, project, x).len() <= 1
}

/// SysML 8.3.9.4 validateOccurrenceUsageIndividualUsage: `isIndividual implies
/// individualDefinition <> null`.
pub fn validate_occurrence_usage_individual_usage(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::OccurrenceUsage)
        || !flag(db, project, x, Attr::IsIndividual)
        || d::individual_definition(db, project, x).is_some()
}

/// SysML 8.3.9.4 validateOccurrenceUsageIsPortion: `portionKind <> null implies isPortion`.
pub fn validate_occurrence_usage_is_portion(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::OccurrenceUsage)
        || d::portion_kind(db, project, x).is_none()
        || flag(db, project, x, Attr::IsPortion)
}

/// SysML 8.3.9.4 validateOccurrenceUsagePortionKind: `portionKind <> null implies owningType <>
/// null and (owningType.oclIsKindOf(OccurrenceDefinition) or
/// owningType.oclIsKindOf(OccurrenceUsage))`.
pub fn validate_occurrence_usage_portion_kind(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::OccurrenceUsage)
        || d::portion_kind(db, project, x).is_none()
        || d::owning_type(db, project, x).is_some_and(|t| {
            is(db, project, t, M::OccurrenceDefinition) || is(db, project, t, M::OccurrenceUsage)
        })
}

// ---- Parts (SysML 8.3.11) ----

/// SysML 8.3.11.3 validatePartUsagePartDefinition: `partDefinition->notEmpty()`.
pub fn validate_part_usage_part_definition(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::PartUsage) || !d::part_definition(db, project, x).is_empty()
}

// ---- Ports (SysML 8.3.12) ----

/// SysML 8.3.12.2 validateConjugatedPortDefinitionConjugatedPortDefinitionIsEmpty:
/// `conjugatedPortDefinition = null`.
pub fn validate_conjugated_port_definition_conjugated_port_definition_is_empty(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::ConjugatedPortDefinition)
        || d::conjugated_port_definition(db, project, x).is_none()
}

/// SysML 8.3.12.2 validateConjugatedPortDefinitionOriginalPortDefinition:
/// `ownedPortConjugator.originalPortDefinition = originalPortDefinition`.
pub fn validate_conjugated_port_definition_original_port_definition(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    if !is(db, project, x, M::ConjugatedPortDefinition) {
        return true;
    }
    let original = d::original_port_definition(db, project, x);
    let conjugated = d::owned_port_conjugator(db, project, x)
        .and_then(|r| d::conjugation_original_port_definition(db, project, r));
    conjugated == original
}

/// SysML 8.3.12.5 validatePortDefinitionConjugatedPortDefinition: `not
/// oclIsKindOf(ConjugatedPortDefinition) implies
/// ownedMember->selectByKind(ConjugatedPortDefinition)->size() = 1`.
pub fn validate_port_definition_conjugated_port_definition(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::PortDefinition)
        || is(db, project, x, M::ConjugatedPortDefinition)
        || d::owned_member(db, project, x)
            .into_iter()
            .filter(|m| is(db, project, *m, M::ConjugatedPortDefinition))
            .count()
            == 1
}

/// SysML 8.3.12.5 validatePortDefinitionOwnedUsagesNotComposite:
/// `ownedUsage->reject(oclIsKindOf(PortUsage))->forAll(not isComposite)`.
pub fn validate_port_definition_owned_usages_not_composite(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::PortDefinition)
        || only_ports_composite(db, project, d::owned_usage(db, project, x))
}

/// SysML 8.3.12.6 validatePortUsageIsReference: `owningType = null or not
/// owningType.oclIsKindOf(PortDefinition) and not owningType.oclIsKindOf(PortUsage) implies
/// isReference`.
pub fn validate_port_usage_is_reference(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    if !is(db, project, x, M::PortUsage) {
        return true;
    }
    let in_port = d::owning_type(db, project, x)
        .is_some_and(|t| is(db, project, t, M::PortDefinition) || is(db, project, t, M::PortUsage));
    in_port || d::is_reference(db, project, x)
}

/// SysML 8.3.12.6 validatePortUsageNestedUsagesNotComposite:
/// `nestedUsage->reject(oclIsKindOf(PortUsage))->forAll(not isComposite)`.
pub fn validate_port_usage_nested_usages_not_composite(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::PortUsage)
        || only_ports_composite(db, project, d::owned_usage(db, project, x))
}

// ---- Connections (SysML 8.3.13) ----

/// SysML 8.3.13.3 validateConnectionDefinitionIsSufficient: `isSufficient`, which a connection
/// definition always has (its default, redefined from KerML's).
pub fn validate_connection_definition_is_sufficient(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::ConnectionDefinition) || flag(db, project, x, Attr::IsSufficient)
}

// ---- Flows (SysML 8.3.16) ----

/// SysML 8.3.16.2 validateFlowDefinitionFlowEnds: `flowEnd->size() <= 2`.
pub fn validate_flow_definition_flow_ends(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::FlowDefinition) || d::flow_definition_end(db, project, x).len() <= 2
}
