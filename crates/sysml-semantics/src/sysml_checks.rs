// SPDX-License-Identifier: Apache-2.0
//! The semantic constraints of SysML (8.4; step 1b.3): one function per `check…` constraint of
//! `SysML.xmi`, from its OCL, read on the view of a file (ADR 0022), the implied relationships
//! included.
//!
//! A check holds for an element when the constraint does not apply to it (its metaclass is not
//! the constraint's, or the OCL's condition is false) or when the element satisfies it, as the
//! KerML checks of `checks.rs` do; `checks::violations` reports both. The inventory of every
//! constraint, with its status, is `crates/sysml-semantics/sysml_checks.json`, kept equal to
//! `SysML.xmi` by `tests/sysml_checks_inventory.rs`. ADR 0028 records the readings of the OCL.

use sysml_model::{Attr, Metaclass as M};

use crate::checks::Check;
use crate::derived as d;
use crate::derived::metaclass;
use crate::resolve::{Global, Project};

/// The checks implemented, by metaclass and constraint name, in the order of the clauses of
/// SysML 8.3.
pub const CHECKS: &[(M, &str, Check)] = &[
    // ---- Definition and usage (SysML 8.3.6) ----
    (
        M::Usage,
        "checkUsageVariationDefinitionSpecialization",
        check_usage_variation_definition_specialization,
    ),
    (
        M::Usage,
        "checkUsageVariationUsageSpecialization",
        check_usage_variation_usage_specialization,
    ),
    (
        M::Usage,
        "checkUsageVariationUsageTypeFeaturing",
        check_usage_variation_usage_type_featuring,
    ),
    // ---- Attributes (SysML 8.3.7) ----
    (
        M::AttributeUsage,
        "checkAttributeUsageSpecialization",
        check_attribute_usage_specialization,
    ),
    // ---- Occurrences (SysML 8.3.9) ----
    (
        M::EventOccurrenceUsage,
        "checkEventOccurrenceUsageSpecialization",
        check_event_occurrence_usage_specialization,
    ),
    (
        M::OccurrenceDefinition,
        "checkOccurrenceDefinitionIndividualSpecialization",
        check_occurrence_definition_individual_specialization,
    ),
    (
        M::OccurrenceDefinition,
        "checkOccurrenceDefinitionMultiplicitySpecialization",
        check_occurrence_definition_multiplicity_specialization,
    ),
    (
        M::OccurrenceUsage,
        "checkOccurrenceUsageSnapshotSpecialization",
        check_occurrence_usage_snapshot_specialization,
    ),
    (
        M::OccurrenceUsage,
        "checkOccurrenceUsageSpecialization",
        check_occurrence_usage_specialization,
    ),
    (
        M::OccurrenceUsage,
        "checkOccurrenceUsageSuboccurrenceSpecialization",
        check_occurrence_usage_suboccurrence_specialization,
    ),
    (
        M::OccurrenceUsage,
        "checkOccurrenceUsageTimeSliceSpecialization",
        check_occurrence_usage_time_slice_specialization,
    ),
    // ---- Items (SysML 8.3.10) ----
    (
        M::ItemDefinition,
        "checkItemDefinitionSpecialization",
        check_item_definition_specialization,
    ),
    (
        M::ItemUsage,
        "checkItemUsageSpecialization",
        check_item_usage_specialization,
    ),
    (
        M::ItemUsage,
        "checkItemUsageSubitemSpecialization",
        check_item_usage_subitem_specialization,
    ),
    // ---- Parts (SysML 8.3.11) ----
    (
        M::PartDefinition,
        "checkPartDefinitionSpecialization",
        check_part_definition_specialization,
    ),
    (
        M::PartUsage,
        "checkPartUsageActorSpecialization",
        check_part_usage_actor_specialization,
    ),
    (
        M::PartUsage,
        "checkPartUsageSpecialization",
        check_part_usage_specialization,
    ),
    (
        M::PartUsage,
        "checkPartUsageStakeholderSpecialization",
        check_part_usage_stakeholder_specialization,
    ),
    (
        M::PartUsage,
        "checkPartUsageSubpartSpecialization",
        check_part_usage_subpart_specialization,
    ),
    // ---- Ports (SysML 8.3.12) ----
    (
        M::PortDefinition,
        "checkPortDefinitionSpecialization",
        check_port_definition_specialization,
    ),
    (
        M::PortUsage,
        "checkPortUsageOwnedPortSpecialization",
        check_port_usage_owned_port_specialization,
    ),
    (
        M::PortUsage,
        "checkPortUsageSpecialization",
        check_port_usage_specialization,
    ),
    (
        M::PortUsage,
        "checkPortUsageSubportSpecialization",
        check_port_usage_subport_specialization,
    ),
];

// ---- helpers ----

fn is(db: &dyn salsa::Database, project: Project, x: Global, m: M) -> bool {
    metaclass(db, project, x).specializes(m)
}

fn flag(db: &dyn salsa::Database, project: Project, x: Global, a: Attr) -> bool {
    crate::view(db, project, x.file).flag(x.ix(), a)
}

/// `specializesFromLibrary(name)` for an element of a metaclass; true for any other element.
fn from_library(db: &dyn salsa::Database, project: Project, x: Global, m: M, name: &str) -> bool {
    !is(db, project, x, m) || d::specializes_from_library(db, project, x, name)
}

/// `owningType <> null and (owningType.oclIsKindOf(a) or …)`.
fn owned_by(db: &dyn salsa::Database, project: Project, x: Global, kinds: &[M]) -> bool {
    d::owning_type(db, project, x).is_some_and(|t| kinds.iter().any(|k| is(db, project, t, *k)))
}

/// `isComposite and owningType <> null and (owningType.oclIsKindOf(a) or …) implies
/// specializesFromLibrary(name)`, for an element of a metaclass.
fn composite_in(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
    m: M,
    kinds: &[M],
    name: &str,
) -> bool {
    !is(db, project, x, m)
        || !flag(db, project, x, Attr::IsComposite)
        || !owned_by(db, project, x, kinds)
        || d::specializes_from_library(db, project, x, name)
}

/// Whether the owning membership of `x` is of metaclass `m`.
fn owned_through(db: &dyn salsa::Database, project: Project, x: Global, m: M) -> bool {
    d::owning_membership(db, project, x).is_some_and(|r| is(db, project, r, m))
}

// ---- Definition and usage (SysML 8.3.6) ----

/// SysML 8.3.6.4 checkUsageVariationDefinitionSpecialization: `owningVariationDefinition <> null
/// implies specializes(owningVariationDefinition)`.
pub fn check_usage_variation_definition_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::Usage)
        || d::owning_variation_definition(db, project, x)
            .is_none_or(|v| d::specializes(db, project, x, v))
}

/// SysML 8.3.6.4 checkUsageVariationUsageSpecialization: `owningVariationUsage <> null implies
/// specializes(owningVariationUsage)`.
pub fn check_usage_variation_usage_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::Usage)
        || d::owning_variation_usage(db, project, x)
            .is_none_or(|v| d::specializes(db, project, x, v))
}

/// SysML 8.3.6.4 checkUsageVariationUsageTypeFeaturing: `owningVariationUsage <> null implies
/// featuringType->asSet() = owningVariationUsage.featuringType->asSet()`.
pub fn check_usage_variation_usage_type_featuring(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    use std::collections::HashSet;
    !is(db, project, x, M::Usage)
        || d::owning_variation_usage(db, project, x).is_none_or(|v| {
            let own: HashSet<Global> = d::featuring_type(db, project, x).iter().copied().collect();
            let theirs: HashSet<Global> =
                d::featuring_type(db, project, v).iter().copied().collect();
            own == theirs
        })
}

// ---- Attributes (SysML 8.3.7) ----

/// SysML 8.3.7.3 checkAttributeUsageSpecialization: `specializesFromLibrary('Base::dataValues')`.
pub fn check_attribute_usage_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(db, project, x, M::AttributeUsage, "Base::dataValues")
}

// ---- Occurrences (SysML 8.3.9) ----

/// SysML 8.3.9.2 checkEventOccurrenceUsageSpecialization: an event occurrence usage owned by an
/// occurrence definition or usage specializes `Occurrences::Occurrence::timeEnclosedOccurrences`.
pub fn check_event_occurrence_usage_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::EventOccurrenceUsage)
        || !owned_by(
            db,
            project,
            x,
            &[M::OccurrenceDefinition, M::OccurrenceUsage],
        )
        || d::specializes_from_library(
            db,
            project,
            x,
            "Occurrences::Occurrence::timeEnclosedOccurrences",
        )
}

/// SysML 8.3.9.3 checkOccurrenceDefinitionIndividualSpecialization: `isIndividual implies
/// specializesFromLibrary('Occurrences::Life')`.
pub fn check_occurrence_definition_individual_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::OccurrenceDefinition)
        || !flag(db, project, x, Attr::IsIndividual)
        || d::specializes_from_library(db, project, x, "Occurrences::Life")
}

/// SysML 8.3.9.3 checkOccurrenceDefinitionMultiplicitySpecialization: `isIndividual implies
/// multiplicity <> null and multiplicity.specializesFromLibrary('Base::zeroOrOne')`.
pub fn check_occurrence_definition_multiplicity_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::OccurrenceDefinition)
        || !flag(db, project, x, Attr::IsIndividual)
        || d::multiplicity(db, project, x)
            .is_some_and(|m| d::specializes_from_library(db, project, m, "Base::zeroOrOne"))
}

fn portion(db: &dyn salsa::Database, project: Project, x: Global, kind: &str, name: &str) -> bool {
    !is(db, project, x, M::OccurrenceUsage)
        || d::portion_kind(db, project, x) != Some(kind)
        || d::specializes_from_library(db, project, x, name)
}

/// SysML 8.3.9.4 checkOccurrenceUsageSnapshotSpecialization: `portionKind = PortionKind::snapshot
/// implies specializesFromLibrary('Occurrences::Occurrence::snapshots')`.
pub fn check_occurrence_usage_snapshot_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    portion(
        db,
        project,
        x,
        "snapshot",
        "Occurrences::Occurrence::snapshots",
    )
}

/// SysML 8.3.9.4 checkOccurrenceUsageSpecialization:
/// `specializesFromLibrary('Occurrences::occurrences')`.
pub fn check_occurrence_usage_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(
        db,
        project,
        x,
        M::OccurrenceUsage,
        "Occurrences::occurrences",
    )
}

/// SysML 8.3.9.4 checkOccurrenceUsageSuboccurrenceSpecialization: a composite occurrence usage
/// whose owning type is a Class, an OccurrenceUsage, or a Feature typed by a Class specializes
/// `Occurrences::Occurrence::suboccurrences`.
pub fn check_occurrence_usage_suboccurrence_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    let owner_applies = |t: Global| {
        is(db, project, t, M::Class)
            || is(db, project, t, M::OccurrenceUsage)
            || (is(db, project, t, M::Feature)
                && d::r#type(db, project, t)
                    .into_iter()
                    .any(|c| is(db, project, c, M::Class)))
    };
    !is(db, project, x, M::OccurrenceUsage)
        || !flag(db, project, x, Attr::IsComposite)
        || !d::owning_type(db, project, x).is_some_and(owner_applies)
        || d::specializes_from_library(db, project, x, "Occurrences::Occurrence::suboccurrences")
}

/// SysML 8.3.9.4 checkOccurrenceUsageTimeSliceSpecialization: `portionKind =
/// PortionKind::timeslice implies specializesFromLibrary('Occurrences::Occurrence::timeSlices')`.
pub fn check_occurrence_usage_time_slice_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    portion(
        db,
        project,
        x,
        "timeslice",
        "Occurrences::Occurrence::timeSlices",
    )
}

// ---- Items (SysML 8.3.10) ----

/// SysML 8.3.10.2 checkItemDefinitionSpecialization: `specializesFromLibrary('Items::Item')`.
pub fn check_item_definition_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(db, project, x, M::ItemDefinition, "Items::Item")
}

/// SysML 8.3.10.3 checkItemUsageSpecialization: `specializesFromLibrary('Items::items')`.
pub fn check_item_usage_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(db, project, x, M::ItemUsage, "Items::items")
}

/// SysML 8.3.10.3 checkItemUsageSubitemSpecialization: a composite item usage owned by an item
/// definition or usage specializes `Items::Item::subitems` (the OCL's `subitem` is the library's
/// `subitems`; ADR 0028).
pub fn check_item_usage_subitem_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    composite_in(
        db,
        project,
        x,
        M::ItemUsage,
        &[M::ItemDefinition, M::ItemUsage],
        "Items::Item::subitems",
    )
}

// ---- Parts (SysML 8.3.11) ----

/// SysML 8.3.11.2 checkPartDefinitionSpecialization: `specializesFromLibrary('Parts::Part')`.
pub fn check_part_definition_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(db, project, x, M::PartDefinition, "Parts::Part")
}

/// SysML 8.3.11.3 checkPartUsageActorSpecialization: a part usage owned through an
/// ActorMembership specializes `Requirements::RequirementCheck::actors` in a requirement
/// definition or usage, and `Cases::Case::actors` elsewhere.
pub fn check_part_usage_actor_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    if !is(db, project, x, M::PartUsage) || !owned_through(db, project, x, M::ActorMembership) {
        return true;
    }
    let name = if owned_by(
        db,
        project,
        x,
        &[M::RequirementDefinition, M::RequirementUsage],
    ) {
        "Requirements::RequirementCheck::actors"
    } else {
        "Cases::Case::actors"
    };
    d::specializes_from_library(db, project, x, name)
}

/// SysML 8.3.11.3 checkPartUsageSpecialization: `specializesFromLibrary('Parts::parts')`.
pub fn check_part_usage_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(db, project, x, M::PartUsage, "Parts::parts")
}

/// SysML 8.3.11.3 checkPartUsageStakeholderSpecialization: a part usage owned through a
/// StakeholderMembership specializes `Requirements::RequirementCheck::stakeholders`.
pub fn check_part_usage_stakeholder_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::PartUsage)
        || !owned_through(db, project, x, M::StakeholderMembership)
        || d::specializes_from_library(
            db,
            project,
            x,
            "Requirements::RequirementCheck::stakeholders",
        )
}

/// SysML 8.3.11.3 checkPartUsageSubpartSpecialization: a composite part usage owned by an item
/// definition or usage specializes `Items::Item::subparts`.
pub fn check_part_usage_subpart_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    composite_in(
        db,
        project,
        x,
        M::PartUsage,
        &[M::ItemDefinition, M::ItemUsage],
        "Items::Item::subparts",
    )
}

// ---- Ports (SysML 8.3.12) ----

/// SysML 8.3.12.5 checkPortDefinitionSpecialization: `specializesFromLibrary('Ports::Port')`. A
/// conjugated port definition satisfies it through its original (SysML 8.4.8.1).
pub fn check_port_definition_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(db, project, x, M::PortDefinition, "Ports::Port")
}

/// SysML 8.3.12.6 checkPortUsageOwnedPortSpecialization: a port usage owned by a part definition
/// or usage specializes `Parts::Part::ownedPorts`.
pub fn check_port_usage_owned_port_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::PortUsage)
        || !owned_by(db, project, x, &[M::PartDefinition, M::PartUsage])
        || d::specializes_from_library(db, project, x, "Parts::Part::ownedPorts")
}

/// SysML 8.3.12.6 checkPortUsageSpecialization: `specializesFromLibrary('Ports::ports')`.
pub fn check_port_usage_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(db, project, x, M::PortUsage, "Ports::ports")
}

/// SysML 8.3.12.6 checkPortUsageSubportSpecialization: a composite port usage owned by a port
/// definition or usage specializes `Ports::Port::subports`.
pub fn check_port_usage_subport_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    composite_in(
        db,
        project,
        x,
        M::PortUsage,
        &[M::PortDefinition, M::PortUsage],
        "Ports::Port::subports",
    )
}
