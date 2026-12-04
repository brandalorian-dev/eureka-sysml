// SPDX-License-Identifier: Apache-2.0
//! Derived properties and operations of the SysML metaclasses (SysML 8.3) that the SysML
//! semantic and validation constraints read (step 1b.3), each citing its `derive…` rule, or the
//! property it is the opposite or redefinition of where `SysML.xmi` gives no rule.

use sysml_model::{Attr, Metaclass as M, Value};

use super::{
    end_feature, metaclass, owned_conjugator, owned_feature, owned_member,
    owned_reference_subsetting, owning_membership, owning_namespace, r#type, target,
};
use crate::materialize::view;
use crate::resolve::{Global, Project};

fn is(db: &dyn salsa::Database, project: Project, x: Global, m: M) -> bool {
    metaclass(db, project, x).specializes(m)
}

fn flag(db: &dyn salsa::Database, project: Project, x: Global, a: Attr) -> bool {
    view(db, project, x.file).flag(x.ix(), a)
}

/// SysML 8.3.6.4 deriveUsageIsReference: `isReference = not isComposite`.
pub fn is_reference(db: &dyn salsa::Database, project: Project, u: Global) -> bool {
    !flag(db, project, u, Attr::IsComposite)
}

/// SysML 8.3.6.4 deriveUsageMayTimeVary: `owningType <> null and
/// owningType.specializesFromLibrary('Occurrences::Occurrence') and not (isPortion or
/// specializesFromLibrary('Links::SelfLink') or specializesFromLibrary('Occurrences::HappensLink')
/// or isComposite and specializesFromLibrary('Actions::Action'))`.
pub fn may_time_vary(db: &dyn salsa::Database, project: Project, u: Global) -> bool {
    crate::implied::may_time_vary(db, project, u)
}

/// `isVariable` (KerML 8.3.3.3.4): a usage's is its `mayTimeVary`, which redefines it (SysML
/// 8.3.6.4, 8.4.2.2).
pub fn is_variable(db: &dyn salsa::Database, project: Project, f: Global) -> bool {
    crate::implied::is_variable(db, project, f)
}

/// `isConstant` (KerML 8.3.3.3.4), which an end usage that may time vary has even when it is not
/// written (SysML 8.4.2.2).
pub fn is_constant(db: &dyn salsa::Database, project: Project, f: Global) -> bool {
    crate::implied::is_constant(db, project, f)
}

/// The namespace that owns `x` through a VariantMembership, if it is of metaclass `m`.
fn owning_variation(db: &dyn salsa::Database, project: Project, x: Global, m: M) -> Option<Global> {
    owning_membership(db, project, x)
        .filter(|r| is(db, project, *r, M::VariantMembership))
        .and_then(|_| owning_namespace(db, project, x))
        .filter(|n| is(db, project, *n, m))
}

/// SysML 8.3.6.4 `owningVariationUsage`, the opposite of `Usage::variant`
/// (`variantMembership.ownedVariantUsage`, deriveUsageVariant): the usage that owns this one as
/// a variant.
pub fn owning_variation_usage(
    db: &dyn salsa::Database,
    project: Project,
    u: Global,
) -> Option<Global> {
    owning_variation(db, project, u, M::Usage)
}

/// SysML 8.3.6.4 `owningVariationDefinition`, the opposite of `Definition::variant`
/// (deriveDefinitionVariant): the definition that owns this usage as a variant.
pub fn owning_variation_definition(
    db: &dyn salsa::Database,
    project: Project,
    u: Global,
) -> Option<Global> {
    owning_variation(db, project, u, M::Definition)
}

/// SysML 8.3.6.2 deriveDefinitionOwnedUsage (`ownedFeature->selectByKind(Usage)`) and 8.3.6.4
/// deriveUsageNestedUsage (the same, for a usage).
pub fn owned_usage(db: &dyn salsa::Database, project: Project, t: Global) -> Vec<Global> {
    owned_feature(db, project, t)
        .into_iter()
        .filter(|f| is(db, project, *f, M::Usage))
        .collect()
}

/// SysML 8.3.9.4 `occurrenceDefinition`, which redefines `Usage::definition` and so `type`: the
/// types that are Classes.
pub fn occurrence_definition(db: &dyn salsa::Database, project: Project, u: Global) -> Vec<Global> {
    r#type(db, project, u)
        .into_iter()
        .filter(|t| is(db, project, *t, M::Class))
        .collect()
}

fn is_individual(db: &dyn salsa::Database, project: Project, d: Global) -> bool {
    is(db, project, d, M::OccurrenceDefinition) && flag(db, project, d, Attr::IsIndividual)
}

/// SysML 8.3.9.4 deriveOccurrenceUsageIndividualDefinition: the first occurrenceDefinition that
/// is an individual OccurrenceDefinition.
pub fn individual_definition(
    db: &dyn salsa::Database,
    project: Project,
    u: Global,
) -> Option<Global> {
    occurrence_definition(db, project, u)
        .into_iter()
        .find(|d| is_individual(db, project, *d))
}

/// The individual definitions among the occurrenceDefinitions of `u`
/// (`occurrenceDefinition->selectByKind(OccurrenceDefinition)->select(isIndividual)`).
pub fn individual_definitions(
    db: &dyn salsa::Database,
    project: Project,
    u: Global,
) -> Vec<Global> {
    occurrence_definition(db, project, u)
        .into_iter()
        .filter(|d| is_individual(db, project, *d))
        .collect()
}

/// SysML 8.3.11.3 derivePartUsagePartDefinition: `itemDefinition->selectByKind(PartDefinition)`,
/// where 8.3.10.3 deriveItemUsageItemDefinition is `occurrenceDefinition->selectByKind(Structure)`.
pub fn part_definition(db: &dyn salsa::Database, project: Project, u: Global) -> Vec<Global> {
    occurrence_definition(db, project, u)
        .into_iter()
        .filter(|d| is(db, project, *d, M::PartDefinition))
        .collect()
}

/// SysML 8.3.6.4 `referencedFeatureTarget()`: `ownedReferenceSubsetting.referencedFeature
/// .featureTarget`, or null without an owned reference subsetting.
pub fn referenced_feature_target(
    db: &dyn salsa::Database,
    project: Project,
    u: Global,
) -> Option<Global> {
    let r = owned_reference_subsetting(db, project, u)?;
    let referenced = target(db, project, r).first().copied()?;
    Some(super::feature_target(db, project, referenced))
}

/// SysML 8.3.9.4 `portionKind`, stored.
pub fn portion_kind(db: &dyn salsa::Database, project: Project, u: Global) -> Option<&'static str> {
    match view(db, project, u.file)
        .values(u.ix(), Attr::PortionKind)
        .next()
    {
        Some(Value::Enumeration(k)) => Some(k),
        _ => None,
    }
}

/// SysML 8.3.12.5 derivePortDefinitionConjugatedPortDefinition: the first owned member that is a
/// ConjugatedPortDefinition.
pub fn conjugated_port_definition(
    db: &dyn salsa::Database,
    project: Project,
    p: Global,
) -> Option<Global> {
    owned_member(db, project, p)
        .into_iter()
        .find(|m| is(db, project, *m, M::ConjugatedPortDefinition))
}

/// SysML 8.3.12.2 `originalPortDefinition`, which redefines `owningNamespace`.
pub fn original_port_definition(
    db: &dyn salsa::Database,
    project: Project,
    c: Global,
) -> Option<Global> {
    owning_namespace(db, project, c)
}

/// SysML 8.3.12.2 `ownedPortConjugator`, which redefines `ownedConjugator`.
pub fn owned_port_conjugator(
    db: &dyn salsa::Database,
    project: Project,
    c: Global,
) -> Option<Global> {
    owned_conjugator(db, project, c).filter(|r| is(db, project, *r, M::PortConjugation))
}

/// SysML 8.3.12.4 `PortConjugation::originalPortDefinition`, which redefines
/// `Conjugation::originalType`, the conjugation's target.
pub fn conjugation_original_port_definition(
    db: &dyn salsa::Database,
    project: Project,
    r: Global,
) -> Option<Global> {
    target(db, project, r).first().copied()
}

/// SysML 8.3.16.2 `FlowDefinition::flowEnd`, which redefines `associationEnd` (KerML 8.3.4.4.2,
/// itself `endFeature`): the end features, owned or inherited, that are Usages. `SysML.xmi` gives
/// no rule.
pub fn flow_definition_end(db: &dyn salsa::Database, project: Project, f: Global) -> Vec<Global> {
    end_feature(db, project, f)
        .into_iter()
        .filter(|e| is(db, project, *e, M::Usage))
        .collect()
}
