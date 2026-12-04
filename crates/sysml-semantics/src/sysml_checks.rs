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
    // ---- Connections (SysML 8.3.13) ----
    (
        M::ConnectionDefinition,
        "checkConnectionDefinitionBinarySpecialization",
        check_connection_definition_binary_specialization,
    ),
    (
        M::ConnectionDefinition,
        "checkConnectionDefinitionSpecializations",
        check_connection_definition_specializations,
    ),
    (
        M::ConnectionUsage,
        "checkConnectionUsageBinarySpecialization",
        check_connection_usage_binary_specialization,
    ),
    (
        M::ConnectionUsage,
        "checkConnectionUsageSpecialization",
        check_connection_usage_specialization,
    ),
    // ---- Interfaces (SysML 8.3.14) ----
    (
        M::InterfaceDefinition,
        "checkInterfaceDefinitionBinarySpecialization",
        check_interface_definition_binary_specialization,
    ),
    (
        M::InterfaceDefinition,
        "checkInterfaceDefinitionSpecialization",
        check_interface_definition_specialization,
    ),
    (
        M::InterfaceUsage,
        "checkInterfaceUsageBinarySpecialization",
        check_interface_usage_binary_specialization,
    ),
    (
        M::InterfaceUsage,
        "checkInterfaceUsageSpecialization",
        check_interface_usage_specialization,
    ),
    // ---- Allocations (SysML 8.3.15) ----
    (
        M::AllocationDefinition,
        "checkAllocationDefinitionSpecialization",
        check_allocation_definition_specialization,
    ),
    (
        M::AllocationUsage,
        "checkAllocationUsageSpecialization",
        check_allocation_usage_specialization,
    ),
    // ---- Flows (SysML 8.3.16) ----
    (
        M::FlowDefinition,
        "checkFlowDefinitionBinarySpecialization",
        check_flow_definition_binary_specialization,
    ),
    (
        M::FlowDefinition,
        "checkFlowDefinitionSpecialization",
        check_flow_definition_specialization,
    ),
    (
        M::FlowUsage,
        "checkFlowUsageFlowSpecialization",
        check_flow_usage_flow_specialization,
    ),
    (
        M::FlowUsage,
        "checkFlowUsageSpecialization",
        check_flow_usage_specialization,
    ),
    (
        M::SuccessionFlowUsage,
        "checkSuccessionFlowUsageSpecialization",
        check_succession_flow_usage_specialization,
    ),
    // ---- Actions (SysML 8.3.17) ----
    (
        M::AcceptActionUsage,
        "checkAcceptActionUsageReceiverBindingConnector",
        check_accept_action_usage_receiver_binding_connector,
    ),
    (
        M::AcceptActionUsage,
        "checkAcceptActionUsageSpecialization",
        check_accept_action_usage_specialization,
    ),
    (
        M::AcceptActionUsage,
        "checkAcceptActionUsageSubactionSpecialization",
        check_accept_action_usage_subaction_specialization,
    ),
    (
        M::AcceptActionUsage,
        "checkAcceptActionUsageTriggerActionSpecialization",
        check_accept_action_usage_trigger_action_specialization,
    ),
    (
        M::ActionDefinition,
        "checkActionDefinitionSpecialization",
        check_action_definition_specialization,
    ),
    (
        M::ActionUsage,
        "checkActionUsageOwnedActionSpecialization",
        check_action_usage_owned_action_specialization,
    ),
    (
        M::ActionUsage,
        "checkActionUsageSpecialization",
        check_action_usage_specialization,
    ),
    (
        M::ActionUsage,
        "checkActionUsageStateActionRedefinition",
        check_action_usage_state_action_redefinition,
    ),
    (
        M::ActionUsage,
        "checkActionUsageSubactionSpecialization",
        check_action_usage_subaction_specialization,
    ),
    (
        M::AssignmentActionUsage,
        "checkAssignmentActionUsageAccessedFeatureRedefinition",
        check_assignment_action_usage_accessed_feature_redefinition,
    ),
    (
        M::AssignmentActionUsage,
        "checkAssignmentActionUsageReferentRedefinition",
        check_assignment_action_usage_referent_redefinition,
    ),
    (
        M::AssignmentActionUsage,
        "checkAssignmentActionUsageSpecialization",
        check_assignment_action_usage_specialization,
    ),
    (
        M::AssignmentActionUsage,
        "checkAssignmentActionUsageStartingAtRedefinition",
        check_assignment_action_usage_starting_at_redefinition,
    ),
    (
        M::AssignmentActionUsage,
        "checkAssignmentActionUsageSubactionSpecialization",
        check_assignment_action_usage_subaction_specialization,
    ),
    (
        M::ControlNode,
        "checkControlNodeSpecialization",
        check_control_node_specialization,
    ),
    (
        M::DecisionNode,
        "checkDecisionNodeOutgoingSuccessionSpecialization",
        check_decision_node_outgoing_succession_specialization,
    ),
    (
        M::DecisionNode,
        "checkDecisionNodeSpecialization",
        check_decision_node_specialization,
    ),
    (
        M::ForLoopActionUsage,
        "checkForLoopActionUsageSpecialization",
        check_for_loop_action_usage_specialization,
    ),
    (
        M::ForLoopActionUsage,
        "checkForLoopActionUsageSubactionSpecialization",
        check_for_loop_action_usage_subaction_specialization,
    ),
    (
        M::ForLoopActionUsage,
        "checkForLoopActionUsageVarRedefinition",
        check_for_loop_action_usage_var_redefinition,
    ),
    (
        M::ForkNode,
        "checkForkNodeSpecialization",
        check_fork_node_specialization,
    ),
    (
        M::IfActionUsage,
        "checkIfActionUsageSpecialization",
        check_if_action_usage_specialization,
    ),
    (
        M::IfActionUsage,
        "checkIfActionUsageSubactionSpecialization",
        check_if_action_usage_subaction_specialization,
    ),
    (
        M::JoinNode,
        "checkJoinNodeSpecialization",
        check_join_node_specialization,
    ),
    (
        M::MergeNode,
        "checkMergeNodeIncomingSuccessionSpecialization",
        check_merge_node_incoming_succession_specialization,
    ),
    (
        M::MergeNode,
        "checkMergeNodeSpecialization",
        check_merge_node_specialization,
    ),
    (
        M::PerformActionUsage,
        "checkPerformActionUsageSpecialization",
        check_perform_action_usage_specialization,
    ),
    (
        M::SendActionUsage,
        "checkSendActionUsageSpecialization",
        check_send_action_usage_specialization,
    ),
    (
        M::SendActionUsage,
        "checkSendActionUsageSubactionSpecialization",
        check_send_action_usage_subaction_specialization,
    ),
    (
        M::TerminateActionUsage,
        "checkTerminateActionUsageSpecialization",
        check_terminate_action_usage_specialization,
    ),
    (
        M::TerminateActionUsage,
        "checkTerminateActionUsageSubactionSpecialization",
        check_terminate_action_usage_subaction_specialization,
    ),
    (
        M::WhileLoopActionUsage,
        "checkWhileLoopActionUsageSpecialization",
        check_while_loop_action_usage_specialization,
    ),
    (
        M::WhileLoopActionUsage,
        "checkWhileLoopActionUsageSubactionSpecialization",
        check_while_loop_action_usage_subaction_specialization,
    ),
    // ---- States (SysML 8.3.18) ----
    (
        M::ExhibitStateUsage,
        "checkExhibitStateUsageSpecialization",
        check_exhibit_state_usage_specialization,
    ),
    (
        M::StateDefinition,
        "checkStateDefinitionSpecialization",
        check_state_definition_specialization,
    ),
    (
        M::StateUsage,
        "checkStateUsageExclusiveStateSpecialization",
        check_state_usage_exclusive_state_specialization,
    ),
    (
        M::StateUsage,
        "checkStateUsageOwnedStateSpecialization",
        check_state_usage_owned_state_specialization,
    ),
    (
        M::StateUsage,
        "checkStateUsageSpecialization",
        check_state_usage_specialization,
    ),
    (
        M::StateUsage,
        "checkStateUsageSubstateSpecialization",
        check_state_usage_substate_specialization,
    ),
    (
        M::TransitionUsage,
        "checkTransitionUsageActionSpecialization",
        check_transition_usage_action_specialization,
    ),
    (
        M::TransitionUsage,
        "checkTransitionUsagePayloadSpecialization",
        check_transition_usage_payload_specialization,
    ),
    (
        M::TransitionUsage,
        "checkTransitionUsageSourceBindingConnector",
        check_transition_usage_source_binding_connector,
    ),
    (
        M::TransitionUsage,
        "checkTransitionUsageSpecialization",
        check_transition_usage_specialization,
    ),
    (
        M::TransitionUsage,
        "checkTransitionUsageStateSpecialization",
        check_transition_usage_state_specialization,
    ),
    (
        M::TransitionUsage,
        "checkTransitionUsageSuccessionBindingConnector",
        check_transition_usage_succession_binding_connector,
    ),
    (
        M::TransitionUsage,
        "checkTransitionUsageSuccessionSourceSpecialization",
        check_transition_usage_succession_source_specialization,
    ),
    (
        M::TransitionUsage,
        "checkTransitionUsageTransitionFeatureSpecialization",
        check_transition_usage_transition_feature_specialization,
    ),
    // ---- Calculations (SysML 8.3.19) ----
    (
        M::CalculationDefinition,
        "checkCalculationDefinitionSpecialization",
        check_calculation_definition_specialization,
    ),
    (
        M::CalculationUsage,
        "checkCalculationUsageSpecialization",
        check_calculation_usage_specialization,
    ),
    (
        M::CalculationUsage,
        "checkCalculationUsageSubcalculationSpecialization",
        check_calculation_usage_subcalculation_specialization,
    ),
    // ---- Constraints (SysML 8.3.20) ----
    (
        M::AssertConstraintUsage,
        "checkAssertConstraintUsageSpecialization",
        check_assert_constraint_usage_specialization,
    ),
    (
        M::ConstraintDefinition,
        "checkConstraintDefinitionSpecialization",
        check_constraint_definition_specialization,
    ),
    (
        M::ConstraintUsage,
        "checkConstraintUsageCheckedConstraintSpecialization",
        check_constraint_usage_checked_constraint_specialization,
    ),
    (
        M::ConstraintUsage,
        "checkConstraintUsageRequirementConstraintSpecialization",
        check_constraint_usage_requirement_constraint_specialization,
    ),
    (
        M::ConstraintUsage,
        "checkConstraintUsageSpecialization",
        check_constraint_usage_specialization,
    ),
    // ---- Requirements (SysML 8.3.21) ----
    (
        M::ConcernDefinition,
        "checkConcernDefinitionSpecialization",
        check_concern_definition_specialization,
    ),
    (
        M::ConcernUsage,
        "checkConcernUsageFramedConcernSpecialization",
        check_concern_usage_framed_concern_specialization,
    ),
    (
        M::ConcernUsage,
        "checkConcernUsageSpecialization",
        check_concern_usage_specialization,
    ),
    (
        M::RequirementDefinition,
        "checkRequirementDefinitionSpecialization",
        check_requirement_definition_specialization,
    ),
    (
        M::RequirementUsage,
        "checkRequirementUsageObjectiveRedefinition",
        check_requirement_usage_objective_redefinition,
    ),
    (
        M::RequirementUsage,
        "checkRequirementUsageRequirementVerificationSpecialization",
        check_requirement_usage_requirement_verification_specialization,
    ),
    (
        M::RequirementUsage,
        "checkRequirementUsageSpecialization",
        check_requirement_usage_specialization,
    ),
    (
        M::RequirementUsage,
        "checkRequirementUsageSubrequirementSpecialization",
        check_requirement_usage_subrequirement_specialization,
    ),
    (
        M::SatisfyRequirementUsage,
        "checkSatisfyRequirementUsageBindingConnector",
        check_satisfy_requirement_usage_binding_connector,
    ),
    (
        M::SatisfyRequirementUsage,
        "checkSatisfyRequirementUsageSpecialization",
        check_satisfy_requirement_usage_specialization,
    ),
    // ---- Cases (SysML 8.3.22) ----
    (
        M::CaseDefinition,
        "checkCaseDefinitionSpecialization",
        check_case_definition_specialization,
    ),
    (
        M::CaseUsage,
        "checkCaseUsageSpecialization",
        check_case_usage_specialization,
    ),
    (
        M::CaseUsage,
        "checkCaseUsageSubcaseSpecialization",
        check_case_usage_subcase_specialization,
    ),
    // ---- Analysis cases (SysML 8.3.23) ----
    (
        M::AnalysisCaseDefinition,
        "checkAnalysisCaseDefinitionSpecialization",
        check_analysis_case_definition_specialization,
    ),
    (
        M::AnalysisCaseUsage,
        "checkAnalysisCaseUsageSpecialization",
        check_analysis_case_usage_specialization,
    ),
    (
        M::AnalysisCaseUsage,
        "checkAnalysisCaseUsageSubAnalysisCaseSpecialization",
        check_analysis_case_usage_sub_analysis_case_specialization,
    ),
    // ---- Verification cases (SysML 8.3.24) ----
    (
        M::VerificationCaseDefinition,
        "checkVerificationCaseSpecialization",
        check_verification_case_specialization,
    ),
    (
        M::VerificationCaseUsage,
        "checkVerificationCaseUsageSpecialization",
        check_verification_case_usage_specialization,
    ),
    (
        M::VerificationCaseUsage,
        "checkVerificationCaseUsageSubVerificationCaseSpecialization",
        check_verification_case_usage_sub_verification_case_specialization,
    ),
    // ---- Use cases (SysML 8.3.25) ----
    (
        M::IncludeUseCaseUsage,
        "checkIncludeUseCaseSpecialization",
        check_include_use_case_specialization,
    ),
    (
        M::UseCaseDefinition,
        "checkUseCaseDefinitionSpecialization",
        check_use_case_definition_specialization,
    ),
    (
        M::UseCaseUsage,
        "checkUseCaseUsageSpecialization",
        check_use_case_usage_specialization,
    ),
    (
        M::UseCaseUsage,
        "checkUseCaseUsageSubUseCaseSpecialization",
        check_use_case_usage_sub_use_case_specialization,
    ),
    // ---- Views and viewpoints (SysML 8.3.26) ----
    (
        M::RenderingDefinition,
        "checkRenderingDefinitionSpecialization",
        check_rendering_definition_specialization,
    ),
    (
        M::RenderingUsage,
        "checkRenderingUsageRedefinition",
        check_rendering_usage_redefinition,
    ),
    (
        M::RenderingUsage,
        "checkRenderingUsageSpecialization",
        check_rendering_usage_specialization,
    ),
    (
        M::RenderingUsage,
        "checkRenderingUsageSubrenderingSpecialization",
        check_rendering_usage_subrendering_specialization,
    ),
    (
        M::ViewDefinition,
        "checkViewDefinitionSpecialization",
        check_view_definition_specialization,
    ),
    (
        M::ViewUsage,
        "checkViewUsageSpecialization",
        check_view_usage_specialization,
    ),
    (
        M::ViewUsage,
        "checkViewUsageSubviewSpecialization",
        check_view_usage_subview_specialization,
    ),
    (
        M::ViewpointDefinition,
        "checkViewpointDefinitionSpecialization",
        check_viewpoint_definition_specialization,
    ),
    (
        M::ViewpointUsage,
        "checkViewpointUsageSpecialization",
        check_viewpoint_usage_specialization,
    ),
    (
        M::ViewpointUsage,
        "checkViewpointUsageViewpointSatisfactionSpecialization",
        check_viewpoint_usage_viewpoint_satisfaction_specialization,
    ),
    // ---- Metadata (SysML 8.3.27) ----
    (
        M::MetadataDefinition,
        "checkMetadataDefinitionSpecialization",
        check_metadata_definition_specialization,
    ),
    (
        M::MetadataUsage,
        "checkMetadataUsageSpecialization",
        check_metadata_usage_specialization,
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

/// `ownedEndFeature->size() = 2 implies specializesFromLibrary(name)`, for an element of a
/// metaclass.
fn binary_from_library(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
    m: M,
    name: &str,
) -> bool {
    !is(db, project, x, m)
        || d::owned_end_feature(db, project, x).len() != 2
        || d::specializes_from_library(db, project, x, name)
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

// ---- Connections (SysML 8.3.13) ----

/// SysML 8.3.13.3 checkConnectionDefinitionBinarySpecialization: `ownedEndFeature->size() = 2
/// implies specializesFromLibrary('Connections::BinaryConnection')`; the OCL's
/// `BinaryConnections` is not in the library (ADR 0028).
pub fn check_connection_definition_binary_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    binary_from_library(
        db,
        project,
        x,
        M::ConnectionDefinition,
        "Connections::BinaryConnection",
    )
}

/// SysML 8.3.13.3 checkConnectionDefinitionSpecializations:
/// `specializesFromLibrary('Connections::Connection')`.
pub fn check_connection_definition_specializations(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(
        db,
        project,
        x,
        M::ConnectionDefinition,
        "Connections::Connection",
    )
}

/// SysML 8.3.13.4 checkConnectionUsageBinarySpecialization: `ownedEndFeature->size() = 2 implies
/// specializesFromLibrary('Connections::binaryConnections')`.
pub fn check_connection_usage_binary_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    binary_from_library(
        db,
        project,
        x,
        M::ConnectionUsage,
        "Connections::binaryConnections",
    )
}

/// SysML 8.3.13.4 checkConnectionUsageSpecialization:
/// `specializesFromLibrary('Connections::connections')`.
pub fn check_connection_usage_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(
        db,
        project,
        x,
        M::ConnectionUsage,
        "Connections::connections",
    )
}

// ---- Interfaces (SysML 8.3.14) ----

/// SysML 8.3.14.2 checkInterfaceDefinitionBinarySpecialization: `ownedEndFeature->size() = 2
/// implies specializesFromLibrary('Interfaces::BinaryInterface')`.
pub fn check_interface_definition_binary_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    binary_from_library(
        db,
        project,
        x,
        M::InterfaceDefinition,
        "Interfaces::BinaryInterface",
    )
}

/// SysML 8.3.14.2 checkInterfaceDefinitionSpecialization:
/// `specializesFromLibrary('Interfaces::Interface')`.
pub fn check_interface_definition_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(
        db,
        project,
        x,
        M::InterfaceDefinition,
        "Interfaces::Interface",
    )
}

/// SysML 8.3.14.3 checkInterfaceUsageBinarySpecialization: `ownedEndFeature->size() = 2 implies
/// specializesFromLibrary('Interfaces::binaryInterfaces')`.
pub fn check_interface_usage_binary_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    binary_from_library(
        db,
        project,
        x,
        M::InterfaceUsage,
        "Interfaces::binaryInterfaces",
    )
}

/// SysML 8.3.14.3 checkInterfaceUsageSpecialization:
/// `specializesFromLibrary('Interfaces::interfaces')`.
pub fn check_interface_usage_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(db, project, x, M::InterfaceUsage, "Interfaces::interfaces")
}

// ---- Allocations (SysML 8.3.15) ----

/// SysML 8.3.15.2 checkAllocationDefinitionSpecialization:
/// `specializesFromLibrary('Allocations::Allocation')`.
pub fn check_allocation_definition_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(
        db,
        project,
        x,
        M::AllocationDefinition,
        "Allocations::Allocation",
    )
}

/// SysML 8.3.15.3 checkAllocationUsageSpecialization:
/// `specializesFromLibrary('Allocations::allocations')`.
pub fn check_allocation_usage_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(
        db,
        project,
        x,
        M::AllocationUsage,
        "Allocations::allocations",
    )
}

// ---- Flows (SysML 8.3.16) ----

/// SysML 8.3.16.2 checkFlowDefinitionBinarySpecialization: `flowEnd->size() = 2 implies
/// specializesFromLibrary('Flows::Message')`.
pub fn check_flow_definition_binary_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::FlowDefinition)
        || d::flow_definition_end(db, project, x).len() != 2
        || d::specializes_from_library(db, project, x, "Flows::Message")
}

/// SysML 8.3.16.2 checkFlowDefinitionSpecialization:
/// `specializesFromLibrary('Flows::MessageAction')`.
pub fn check_flow_definition_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(db, project, x, M::FlowDefinition, "Flows::MessageAction")
}

/// SysML 8.3.16.3 checkFlowUsageFlowSpecialization: `ownedEndFeatures->notEmpty() implies
/// specializesFromLibrary('Flows::flows')`, with the owned end features read as the FlowEnds, as
/// for KerML's flows (ADR 0020): the library's `Flows::messages` owns ends and cannot specialize
/// `flows`, which subsets it (ADR 0028).
pub fn check_flow_usage_flow_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::FlowUsage)
        || !d::owned_end_feature(db, project, x)
            .into_iter()
            .any(|e| is(db, project, e, M::FlowEnd))
        || d::specializes_from_library(db, project, x, "Flows::flows")
}

/// SysML 8.3.16.3 checkFlowUsageSpecialization: `specializesFromLibrary('Flows::messages')`.
pub fn check_flow_usage_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(db, project, x, M::FlowUsage, "Flows::messages")
}

/// SysML 8.3.16.4 checkSuccessionFlowUsageSpecialization:
/// `specializesFromLibrary('Flows::successionFlows')`.
pub fn check_succession_flow_usage_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(
        db,
        project,
        x,
        M::SuccessionFlowUsage,
        "Flows::successionFlows",
    )
}

// ---- Actions (SysML 8.3.17) ----

/// Whether one of the binding connectors among `xs` relates features whose featureTargets are
/// `a` and `b`: an end bound through a chain the overlay builds is its last feature (ADR 0028).
fn binds(
    db: &dyn salsa::Database,
    project: Project,
    xs: Vec<Global>,
    a: Global,
    b: Global,
) -> bool {
    xs.into_iter()
        .filter(|c| is(db, project, *c, M::BindingConnector))
        .any(|c| {
            let related: Vec<Global> = d::related_feature(db, project, c)
                .into_iter()
                .map(|f| d::feature_target(db, project, f))
                .collect();
            related.contains(&a) && related.contains(&b)
        })
}

/// `isSubactionUsage() implies specializesFromLibrary(name)`, for an element of a metaclass.
fn subaction(db: &dyn salsa::Database, project: Project, x: Global, m: M, name: &str) -> bool {
    !is(db, project, x, m)
        || !d::is_subaction_usage(db, project, x)
        || d::specializes_from_library(db, project, x, name)
}

/// SysML 8.3.17.2 checkAcceptActionUsageReceiverBindingConnector: `payloadArgument <> null and
/// payloadArgument.oclIsKindOf(TriggerInvocationExpression) implies … parameter->size() >= 2 and
/// invocation.parameter->size() >= 2 and ownedFeature->selectByKind(BindingConnector)->exists(b |
/// b.relatedFeatures->includes(parameter->at(2)) and
/// b.relatedFeatures->includes(invocation.parameter->at(2)))`, the second parameters read as the
/// receivers, as Table 33 names them (`implied::receiver_parameter`; ADR 0028).
pub fn check_accept_action_usage_receiver_binding_connector(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    if !is(db, project, x, M::AcceptActionUsage) {
        return true;
    }
    let Some(i) = d::payload_argument(db, project, x)
        .filter(|a| is(db, project, *a, M::TriggerInvocationExpression))
    else {
        return true;
    };
    let (own, its) = (d::parameter(db, project, x), d::parameter(db, project, i));
    let receivers = (
        crate::implied::receiver_parameter(db, project, x),
        crate::implied::receiver_parameter(db, project, i),
    );
    own.len() >= 2
        && its.len() >= 2
        && match receivers {
            (Some(a), Some(b)) => binds(db, project, d::owned_feature(db, project, x), a, b),
            _ => false,
        }
}

/// SysML 8.3.17.2 checkAcceptActionUsageSpecialization: `not isTriggerAction() implies
/// specializesFromLibrary('Actions::acceptActions')`.
pub fn check_accept_action_usage_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::AcceptActionUsage)
        || d::is_trigger_action(db, project, x)
        || d::specializes_from_library(db, project, x, "Actions::acceptActions")
}

/// SysML 8.3.17.2 checkAcceptActionUsageSubactionSpecialization: `isSubactionUsage() and not
/// isTriggerAction() implies specializesFromLibrary('Actions::Action::acceptSubactions')`.
pub fn check_accept_action_usage_subaction_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    d::is_trigger_action(db, project, x)
        || subaction(
            db,
            project,
            x,
            M::AcceptActionUsage,
            "Actions::Action::acceptSubactions",
        )
}

/// SysML 8.3.17.2 checkAcceptActionUsageTriggerActionSpecialization: `isTriggerAction() implies
/// specializesFromLibrary('Actions::TransitionAction::accepter')`.
pub fn check_accept_action_usage_trigger_action_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !d::is_trigger_action(db, project, x)
        || d::specializes_from_library(db, project, x, "Actions::TransitionAction::accepter")
}

/// SysML 8.3.17.3 checkActionDefinitionSpecialization: `specializesFromLibrary('Actions::Action')`.
pub fn check_action_definition_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(db, project, x, M::ActionDefinition, "Actions::Action")
}

/// SysML 8.3.17.4 checkActionUsageOwnedActionSpecialization: `isComposite and owningType <> null
/// and (owningType.oclIsKindOf(PartDefinition) or owningType.oclIsKindOf(PartUsage)) implies
/// specializesFromLibrary('Parts::Part::ownedActions')`.
pub fn check_action_usage_owned_action_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    composite_in(
        db,
        project,
        x,
        M::ActionUsage,
        &[M::PartDefinition, M::PartUsage],
        "Parts::Part::ownedActions",
    )
}

/// SysML 8.3.17.4 checkActionUsageSpecialization: `specializesFromLibrary('Actions::actions')`.
pub fn check_action_usage_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(db, project, x, M::ActionUsage, "Actions::actions")
}

/// SysML 8.3.17.4 checkActionUsageStateActionRedefinition: an action usage owned through a
/// StateSubactionMembership redefines `States::StateAction::entryAction`, `doAction` or
/// `exitAction`, by the membership's kind; those features themselves, which no feature can
/// redefine, satisfy it (ADR 0028).
pub fn check_action_usage_state_action_redefinition(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    if !is(db, project, x, M::ActionUsage) {
        return true;
    }
    let Some(r) = d::owning_membership(db, project, x)
        .filter(|r| is(db, project, *r, M::StateSubactionMembership))
    else {
        return true;
    };
    let name = match d::kind(db, project, r) {
        Some("entry") => "States::StateAction::entryAction",
        Some("do") => "States::StateAction::doAction",
        _ => "States::StateAction::exitAction",
    };
    d::library(db, project, name) == Some(x) || d::redefines_from_library(db, project, x, name)
}

/// SysML 8.3.17.4 checkActionUsageSubactionSpecialization: `isSubactionUsage() implies
/// specializesFromLibrary('Actions::Action::subactions')`.
pub fn check_action_usage_subaction_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    subaction(
        db,
        project,
        x,
        M::ActionUsage,
        "Actions::Action::subactions",
    )
}

/// The first owned feature of the target parameter (the first input parameter) of an
/// assignment, and the first owned feature of that one (SysML 8.3.17.5).
fn assignment_target_features(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> (Option<Global>, Option<Global>) {
    let starting_at = d::input_parameter(db, project, x, 1)
        .and_then(|p| d::owned_feature(db, project, p).first().copied());
    let accessed = starting_at.and_then(|s| d::owned_feature(db, project, s).first().copied());
    (starting_at, accessed)
}

/// SysML 8.3.17.5 checkAssignmentActionUsageAccessedFeatureRedefinition: the first owned feature
/// of the first owned feature of the target parameter redefines
/// `AssignmentAction::target::startingAt::accessedFeature` (which the OCL spells
/// `AssigmentAction`; ADR 0028).
pub fn check_assignment_action_usage_accessed_feature_redefinition(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::AssignmentActionUsage)
        || assignment_target_features(db, project, x)
            .1
            .is_some_and(|f| {
                d::redefines_from_library(
                    db,
                    project,
                    f,
                    "Actions::AssignmentAction::target::startingAt::accessedFeature",
                )
            })
}

/// SysML 8.3.17.5 checkAssignmentActionUsageReferentRedefinition: that feature redefines the
/// referent.
pub fn check_assignment_action_usage_referent_redefinition(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    if !is(db, project, x, M::AssignmentActionUsage) {
        return true;
    }
    let referent = d::referent_of_assignment(db, project, x);
    match (assignment_target_features(db, project, x).1, referent) {
        (Some(f), Some(r)) => d::redefines(db, project, f, r),
        _ => false,
    }
}

/// SysML 8.3.17.5 checkAssignmentActionUsageSpecialization:
/// `specializesFromLibrary('Actions::assignmentActions')`.
pub fn check_assignment_action_usage_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(
        db,
        project,
        x,
        M::AssignmentActionUsage,
        "Actions::assignmentActions",
    )
}

/// SysML 8.3.17.5 checkAssignmentActionUsageStartingAtRedefinition: the first owned feature of
/// the target parameter redefines `AssignmentAction::target::startingAt`.
pub fn check_assignment_action_usage_starting_at_redefinition(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::AssignmentActionUsage)
        || assignment_target_features(db, project, x)
            .0
            .is_some_and(|f| {
                d::redefines_from_library(
                    db,
                    project,
                    f,
                    "Actions::AssignmentAction::target::startingAt",
                )
            })
}

/// SysML 8.3.17.5 checkAssignmentActionUsageSubactionSpecialization: `isSubactionUsage()
/// implies specializesFromLibrary('Actions::Action::assignments')`.
pub fn check_assignment_action_usage_subaction_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    subaction(
        db,
        project,
        x,
        M::AssignmentActionUsage,
        "Actions::Action::assignments",
    )
}

/// SysML 8.3.17.6 checkControlNodeSpecialization: `specializesFromLibrary('Action::Action::
/// controls')`, read as `Actions::Action::controls` (ADR 0028).
pub fn check_control_node_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(db, project, x, M::ControlNode, "Actions::Action::controls")
}

/// Whether a succession subsets the chain of a node and a feature of the libraries.
fn subsets_link(
    db: &dyn salsa::Database,
    project: Project,
    s: Global,
    node: Global,
    link: &str,
) -> bool {
    d::library(db, project, link).is_some_and(|l| d::subsets_chain(db, project, s, node, l))
}

/// SysML 8.3.17.7 checkDecisionNodeOutgoingSuccessionSpecialization:
/// `sourceConnector->selectByKind(Succession)->forAll(subsetsChain(self,
/// resolveGlobal('ControlPerformances::MergePerformance::outgoingHBLink')))`, read with
/// DecisionPerformance's (ADR 0028).
pub fn check_decision_node_outgoing_succession_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::DecisionNode)
        || d::source_successions(db, project, x).into_iter().all(|s| {
            subsets_link(
                db,
                project,
                s,
                x,
                "ControlPerformances::DecisionPerformance::outgoingHBLink",
            )
        })
}

/// SysML 8.3.17.7 checkDecisionNodeSpecialization:
/// `specializesFromLibrary('Actions::Action::decisions')`.
pub fn check_decision_node_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(
        db,
        project,
        x,
        M::DecisionNode,
        "Actions::Action::decisions",
    )
}

/// SysML 8.3.17.9 checkForLoopActionUsageSpecialization:
/// `specializesFromLibrary('Actions::forLoopActions')`.
pub fn check_for_loop_action_usage_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(
        db,
        project,
        x,
        M::ForLoopActionUsage,
        "Actions::forLoopActions",
    )
}

/// SysML 8.3.17.9 checkForLoopActionUsageSubactionSpecialization: `isSubactionUsage() implies
/// specializesFromLibrary('Actions::Action::forLoops')`.
pub fn check_for_loop_action_usage_subaction_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    subaction(
        db,
        project,
        x,
        M::ForLoopActionUsage,
        "Actions::Action::forLoops",
    )
}

/// SysML 8.3.17.9 checkForLoopActionUsageVarRedefinition: `loopVariable <> null and
/// loopVariable.redefinesFromLibrary('Actions::ForLoopAction::var')`. `var` is protected, which
/// `resolveGlobal` would not see from outside `ForLoopAction`; the library feature is found by its
/// qualified name whatever its visibility (ADR 0028).
pub fn check_for_loop_action_usage_var_redefinition(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    if !is(db, project, x, M::ForLoopActionUsage) {
        return true;
    }
    let var = *crate::implied::library(db, project, "Actions::ForLoopAction::var");
    match (d::loop_variable(db, project, x), var) {
        (Some(v), Some(var)) => d::redefines(db, project, v, var),
        _ => false,
    }
}

/// SysML 8.3.17.8 checkForkNodeSpecialization: `specializesFromLibrary('Actions::Action::forks')`.
pub fn check_fork_node_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(db, project, x, M::ForkNode, "Actions::Action::forks")
}

/// SysML 8.3.17.10 checkIfActionUsageSpecialization: `if elseAction = null then
/// specializesFromLibrary('Actions::ifThenActions') else
/// specializesFromLibrary('Actions::ifThenElseActions') endif`.
pub fn check_if_action_usage_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    if !is(db, project, x, M::IfActionUsage) {
        return true;
    }
    let name = if d::else_action(db, project, x).is_none() {
        "Actions::ifThenActions"
    } else {
        "Actions::ifThenElseActions"
    };
    d::specializes_from_library(db, project, x, name)
}

/// SysML 8.3.17.10 checkIfActionUsageSubactionSpecialization: `isSubactionUsage() implies
/// specializesFromLibrary('Actions::Action::ifSubactions')`.
pub fn check_if_action_usage_subaction_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    subaction(
        db,
        project,
        x,
        M::IfActionUsage,
        "Actions::Action::ifSubactions",
    )
}

/// SysML 8.3.17.11 checkJoinNodeSpecialization: `specializesFromLibrary('Actions::Action::join')`,
/// read as `joins` (ADR 0028).
pub fn check_join_node_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(db, project, x, M::JoinNode, "Actions::Action::joins")
}

/// SysML 8.3.17.13 checkMergeNodeIncomingSuccessionSpecialization:
/// `targetConnector->selectByKind(Succession)->forAll(subsetsChain(self,
/// resolveGlobal('ControlPerformances::MergePerformance::incomingHBLink')))`.
pub fn check_merge_node_incoming_succession_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::MergeNode)
        || d::target_successions(db, project, x).into_iter().all(|s| {
            subsets_link(
                db,
                project,
                s,
                x,
                "ControlPerformances::MergePerformance::incomingHBLink",
            )
        })
}

/// SysML 8.3.17.13 checkMergeNodeSpecialization:
/// `specializesFromLibrary('Actions::Action::merges')`.
pub fn check_merge_node_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(db, project, x, M::MergeNode, "Actions::Action::merges")
}

/// SysML 8.3.17.14 checkPerformActionUsageSpecialization: `owningType <> null and
/// (owningType.oclIsKindOf(PartDefinition) or owningType.oclIsKindOf(PartUsage)) implies
/// specializesFromLibrary('Parts::Part::performedActions')`.
pub fn check_perform_action_usage_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::PerformActionUsage)
        || !owned_by(db, project, x, &[M::PartDefinition, M::PartUsage])
        || d::specializes_from_library(db, project, x, "Parts::Part::performedActions")
}

/// SysML 8.3.17.15 checkSendActionUsageSpecialization:
/// `specializesFromLibrary('Actions::sendActions')`.
pub fn check_send_action_usage_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(db, project, x, M::SendActionUsage, "Actions::sendActions")
}

/// SysML 8.3.17.15 checkSendActionUsageSubactionSpecialization: `isSubactionUsage() implies
/// specializesFromLibrary('Actions::Action::acceptSubactions')`, read with `sendSubactions`, as
/// the description and 8.4.13.5 say (ADR 0028).
pub fn check_send_action_usage_subaction_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    subaction(
        db,
        project,
        x,
        M::SendActionUsage,
        "Actions::Action::sendSubactions",
    )
}

/// SysML 8.3.17.16 checkTerminateActionUsageSpecialization:
/// `specializesFromLibrary('Actions::terminateActions')`.
pub fn check_terminate_action_usage_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(
        db,
        project,
        x,
        M::TerminateActionUsage,
        "Actions::terminateActions",
    )
}

/// SysML 8.3.17.16 checkTerminateActionUsageSubactionSpecialization: `isSubactionUsage()
/// implies specializesFromLibrary('Actions::Action::terminateSubactions')`.
pub fn check_terminate_action_usage_subaction_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    subaction(
        db,
        project,
        x,
        M::TerminateActionUsage,
        "Actions::Action::terminateSubactions",
    )
}

/// SysML 8.3.17.19 checkWhileLoopActionUsageSpecialization:
/// `specializesFromLibrary('Actions::whileLoopActions')`.
pub fn check_while_loop_action_usage_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(
        db,
        project,
        x,
        M::WhileLoopActionUsage,
        "Actions::whileLoopActions",
    )
}

/// SysML 8.3.17.19 checkWhileLoopActionUsageSubactionSpecialization: `isSubactionUsage()
/// implies specializesFromLibrary('Actions::Action::whileLoops')`.
pub fn check_while_loop_action_usage_subaction_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    subaction(
        db,
        project,
        x,
        M::WhileLoopActionUsage,
        "Actions::Action::whileLoops",
    )
}

// ---- States (SysML 8.3.18) ----

/// SysML 8.3.18.2 checkExhibitStateUsageSpecialization: `owningType <> null and
/// (owningType.oclIsKindOf(PartDefinition) or owningType.oclIsKindOf(PartUsage)) implies
/// specializesFromLibrary('Parts::Part::exhibitedStates')`.
pub fn check_exhibit_state_usage_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::ExhibitStateUsage)
        || !owned_by(db, project, x, &[M::PartDefinition, M::PartUsage])
        || d::specializes_from_library(db, project, x, "Parts::Part::exhibitedStates")
}

/// SysML 8.3.18.5 checkStateDefinitionSpecialization:
/// `specializesFromLibrary('States::StateAction')`.
pub fn check_state_definition_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(db, project, x, M::StateDefinition, "States::StateAction")
}

/// SysML 8.3.18.6 checkStateUsageExclusiveStateSpecialization: `isSubstateUsage(false) implies
/// specializesFromLibrary('States::StateAction::exclusiveStates')`.
pub fn check_state_usage_exclusive_state_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::StateUsage)
        || !d::is_substate_usage(db, project, x, false)
        || d::specializes_from_library(db, project, x, "States::StateAction::exclusiveStates")
}

/// SysML 8.3.18.6 checkStateUsageOwnedStateSpecialization: `isComposite and owningType <> null
/// and (owningType.oclIsKindOf(PartDefinition) or owningType.oclIsKindOf(PartUsage)) implies
/// specializesFromLibrary('Parts::Part::ownedStates')`.
pub fn check_state_usage_owned_state_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    composite_in(
        db,
        project,
        x,
        M::StateUsage,
        &[M::PartDefinition, M::PartUsage],
        "Parts::Part::ownedStates",
    )
}

/// SysML 8.3.18.6 checkStateUsageSpecialization: `specializesFromLibrary('States::stateActions')`.
pub fn check_state_usage_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(db, project, x, M::StateUsage, "States::stateActions")
}

/// SysML 8.3.18.6 checkStateUsageSubstateSpecialization: `isSubstateUsage(true) implies
/// specializesFromLibrary('States::StateAction::substates')`.
pub fn check_state_usage_substate_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::StateUsage)
        || !d::is_substate_usage(db, project, x, true)
        || d::specializes_from_library(db, project, x, "States::StateAction::substates")
}

/// The metaclass of a transition usage's source, if it has one.
fn source_is_state(db: &dyn salsa::Database, project: Project, x: Global) -> Option<bool> {
    d::transition_source(db, project, x).map(|s| is(db, project, s, M::StateUsage))
}

/// SysML 8.3.18.9 checkTransitionUsageActionSpecialization: `isComposite and owningType <> null
/// and (owningType.oclIsKindOf(ActionDefinition) or owningType.oclIsKindOf(ActionUsage)) and
/// source <> null and not source.oclIsKindOf(StateUsage) implies
/// specializesFromLibrary('Actions::Action::decisionTransitions')`.
pub fn check_transition_usage_action_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::TransitionUsage)
        || source_is_state(db, project, x) != Some(false)
        || composite_in(
            db,
            project,
            x,
            M::TransitionUsage,
            &[M::ActionDefinition, M::ActionUsage],
            "Actions::Action::decisionTransitions",
        )
}

/// SysML 8.3.18.9 checkTransitionUsagePayloadSpecialization: `triggerAction->notEmpty() implies
/// let payloadParameter : Feature = inputParameter(2) in payloadParameter <> null and
/// payloadParameter.subsetsChain(triggerAction->at(1), triggerPayloadParameter())`.
pub fn check_transition_usage_payload_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    if !is(db, project, x, M::TransitionUsage) {
        return true;
    }
    let Some(trigger) = d::trigger_action(db, project, x).first().copied() else {
        return true;
    };
    match (
        d::input_parameter(db, project, x, 2),
        d::trigger_payload_parameter(db, project, x),
    ) {
        (Some(p), Some(tp)) => d::subsets_chain(db, project, p, trigger, tp),
        _ => false,
    }
}

/// SysML 8.3.18.9 checkTransitionUsageSourceBindingConnector:
/// `ownedMember->selectByKind(BindingConnector)->exists(b | b.relatedFeatures->includes(source)
/// and b.relatedFeatures->includes(inputParameter(1)))`.
pub fn check_transition_usage_source_binding_connector(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    if !is(db, project, x, M::TransitionUsage) {
        return true;
    }
    match (
        d::transition_source(db, project, x),
        d::input_parameter(db, project, x, 1),
    ) {
        (Some(s), Some(p)) => binds(db, project, d::owned_member(db, project, x), s, p),
        _ => false,
    }
}

/// SysML 8.3.18.9 checkTransitionUsageSpecialization:
/// `specializesFromLibrary('Actions::transitionActions')`.
pub fn check_transition_usage_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(
        db,
        project,
        x,
        M::TransitionUsage,
        "Actions::transitionActions",
    )
}

/// SysML 8.3.18.9 checkTransitionUsageStateSpecialization: `isComposite and owningType <> null
/// and (owningType.oclIsKindOf(StateDefinition) or owningType.oclIsKindOf(StateUsage)) and
/// source <> null and source.oclIsKindOf(StateUsage) implies
/// specializesFromLibrary('States::StateAction::stateTransitions')`.
pub fn check_transition_usage_state_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::TransitionUsage)
        || source_is_state(db, project, x) != Some(true)
        || composite_in(
            db,
            project,
            x,
            M::TransitionUsage,
            &[M::StateDefinition, M::StateUsage],
            "States::StateAction::stateTransitions",
        )
}

/// SysML 8.3.18.9 checkTransitionUsageSuccessionBindingConnector:
/// `ownedMember->selectByKind(BindingConnector)->exists(b | b.relatedFeatures->includes(succession)
/// and b.relatedFeatures->includes(resolveGlobal(
/// 'TransitionPerformances::TransitionPerformance::transitionLink')))`.
pub fn check_transition_usage_succession_binding_connector(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    if !is(db, project, x, M::TransitionUsage) {
        return true;
    }
    let link = d::library(
        db,
        project,
        "TransitionPerformances::TransitionPerformance::transitionLink",
    );
    match (d::succession(db, project, x), link) {
        (Some(s), Some(l)) => binds(db, project, d::owned_member(db, project, x), s, l),
        _ => false,
    }
}

/// SysML 8.3.18.9 checkTransitionUsageSuccessionSourceSpecialization: `succession.sourceFeature
/// = source`.
pub fn check_transition_usage_succession_source_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    if !is(db, project, x, M::TransitionUsage) {
        return true;
    }
    let source_feature = d::succession(db, project, x)
        .and_then(|s| d::source_feature(db, project, s))
        .map(|f| d::feature_target(db, project, f));
    source_feature == d::transition_source(db, project, x)
}

/// SysML 8.3.18.9 checkTransitionUsageTransitionFeatureSpecialization: the triggerActions,
/// guardExpressions and effectActions specialize `Actions::TransitionAction::accepter`, `guard`
/// and `effect` (the OCL's unbalanced parentheses read as three `forAll`s; ADR 0028).
pub fn check_transition_usage_transition_feature_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    if !is(db, project, x, M::TransitionUsage) {
        return true;
    }
    let all = |fs: Vec<Global>, name: &str| {
        fs.into_iter()
            .all(|f| d::specializes_from_library(db, project, f, name))
    };
    all(
        d::trigger_action(db, project, x),
        "Actions::TransitionAction::accepter",
    ) && all(
        d::guard_expression(db, project, x),
        "Actions::TransitionAction::guard",
    ) && all(
        d::effect_action(db, project, x),
        "Actions::TransitionAction::effect",
    )
}

/// `owningType <> null and (owningType.oclIsKindOf(a) or …) implies
/// specializesFromLibrary(name)`, for an element of a metaclass.
fn owned_in(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
    m: M,
    kinds: &[M],
    name: &str,
) -> bool {
    !is(db, project, x, m)
        || !owned_by(db, project, x, kinds)
        || d::specializes_from_library(db, project, x, name)
}

/// `if isNegated then specializesFromLibrary(negated) else specializesFromLibrary(asserted)`,
/// for an element of a metaclass.
fn negated_or_not(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
    m: M,
    negated: &str,
    asserted: &str,
) -> bool {
    if !is(db, project, x, m) {
        return true;
    }
    let name = if flag(db, project, x, Attr::IsNegated) {
        negated
    } else {
        asserted
    };
    d::specializes_from_library(db, project, x, name)
}

/// `owningFeatureMembership.oclIsKindOf(k) implies specializesFromLibrary(name)`, for an
/// element of a metaclass.
fn through_from_library(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
    m: M,
    k: M,
    name: &str,
) -> bool {
    !is(db, project, x, m)
        || !owned_through(db, project, x, k)
        || d::specializes_from_library(db, project, x, name)
}

// ---- Calculations (SysML 8.3.19) ----

/// SysML 8.3.19.2 checkCalculationDefinitionSpecialization:
/// `specializesFromLibrary('Calculations::Calculation')`.
pub fn check_calculation_definition_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(
        db,
        project,
        x,
        M::CalculationDefinition,
        "Calculations::Calculation",
    )
}

/// SysML 8.3.19.3 checkCalculationUsageSpecialization:
/// `specializesFromLibrary('Calculations::calculations')`.
pub fn check_calculation_usage_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(
        db,
        project,
        x,
        M::CalculationUsage,
        "Calculations::calculations",
    )
}

/// SysML 8.3.19.3 checkCalculationUsageSubcalculationSpecialization: `owningType` a
/// CalculationDefinition or CalculationUsage implies
/// `specializesFromLibrary('Calculations::Calculation::subcalculations')`.
pub fn check_calculation_usage_subcalculation_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    owned_in(
        db,
        project,
        x,
        M::CalculationUsage,
        &[M::CalculationDefinition, M::CalculationUsage],
        "Calculations::Calculation::subcalculations",
    )
}

// ---- Constraints (SysML 8.3.20) ----

/// SysML 8.3.20.2 checkAssertConstraintUsageSpecialization: `Constraints::negatedConstraintChecks`
/// if `isNegated`, else `Constraints::assertedConstraintChecks`.
pub fn check_assert_constraint_usage_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    negated_or_not(
        db,
        project,
        x,
        M::AssertConstraintUsage,
        "Constraints::negatedConstraintChecks",
        "Constraints::assertedConstraintChecks",
    )
}

/// SysML 8.3.20.3 checkConstraintDefinitionSpecialization:
/// `specializesFromLibrary('Constraints::ConstraintCheck')`.
pub fn check_constraint_definition_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(
        db,
        project,
        x,
        M::ConstraintDefinition,
        "Constraints::ConstraintCheck",
    )
}

/// SysML 8.3.20.4 checkConstraintUsageCheckedConstraintSpecialization: `owningType` an
/// ItemDefinition or ItemUsage implies `specializesFromLibrary('Items::Item::checkedConstraints')`.
pub fn check_constraint_usage_checked_constraint_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    owned_in(
        db,
        project,
        x,
        M::ConstraintUsage,
        &[M::ItemDefinition, M::ItemUsage],
        "Items::Item::checkedConstraints",
    )
}

/// SysML 8.3.20.4 checkConstraintUsageRequirementConstraintSpecialization: a constraint owned
/// through a RequirementConstraintMembership specializes `Requirements::RequirementCheck::
/// assumptions` if its kind is `assumption`, else `Requirements::RequirementCheck::constraints`.
pub fn check_constraint_usage_requirement_constraint_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    if !is(db, project, x, M::ConstraintUsage) {
        return true;
    }
    let Some(r) = d::owning_membership(db, project, x)
        .filter(|r| is(db, project, *r, M::RequirementConstraintMembership))
    else {
        return true;
    };
    let name = if d::kind(db, project, r) == Some("assumption") {
        "Requirements::RequirementCheck::assumptions"
    } else {
        "Requirements::RequirementCheck::constraints"
    };
    d::specializes_from_library(db, project, x, name)
}

/// SysML 8.3.20.4 checkConstraintUsageSpecialization:
/// `specializesFromLibrary('Constraints::constraintChecks')`.
pub fn check_constraint_usage_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(
        db,
        project,
        x,
        M::ConstraintUsage,
        "Constraints::constraintChecks",
    )
}

// ---- Requirements (SysML 8.3.21) ----

/// SysML 8.3.21.3 checkConcernDefinitionSpecialization:
/// `specializesFromLibrary('Requirements::ConcernCheck')`.
pub fn check_concern_definition_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(
        db,
        project,
        x,
        M::ConcernDefinition,
        "Requirements::ConcernCheck",
    )
}

/// SysML 8.3.21.4 checkConcernUsageFramedConcernSpecialization: a concern owned through a
/// FramedConcernMembership specializes `Requirements::RequirementCheck::concerns`.
pub fn check_concern_usage_framed_concern_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    through_from_library(
        db,
        project,
        x,
        M::ConcernUsage,
        M::FramedConcernMembership,
        "Requirements::RequirementCheck::concerns",
    )
}

/// SysML 8.3.21.4 checkConcernUsageSpecialization:
/// `specializesFromLibrary('Requirements::concernChecks')`.
pub fn check_concern_usage_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(
        db,
        project,
        x,
        M::ConcernUsage,
        "Requirements::concernChecks",
    )
}

/// SysML 8.3.21.8 checkRequirementDefinitionSpecialization:
/// `specializesFromLibrary('Requirements::RequirementCheck')`.
pub fn check_requirement_definition_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(
        db,
        project,
        x,
        M::RequirementDefinition,
        "Requirements::RequirementCheck",
    )
}

/// SysML 8.3.21.9 checkRequirementUsageObjectiveRedefinition: an objective (owned through an
/// ObjectiveMembership) redefines the `objectiveRequirement` of each case definition or usage
/// that is a general of an owned specialization of its owning type.
pub fn check_requirement_usage_objective_redefinition(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    if !is(db, project, x, M::RequirementUsage)
        || !owned_through(db, project, x, M::ObjectiveMembership)
    {
        return true;
    }
    let Some(t) = d::owning_type(db, project, x) else {
        return true;
    };
    d::owned_specialization(db, project, t)
        .into_iter()
        .filter_map(|r| d::target(db, project, r).first().copied())
        .map(|s| d::feature_target(db, project, s))
        .filter(|s| is(db, project, *s, M::CaseDefinition) || is(db, project, *s, M::CaseUsage))
        .all(|s| {
            d::objective_requirement(db, project, s).is_none_or(|o| d::redefines(db, project, x, o))
        })
}

/// SysML 8.3.21.9 checkRequirementUsageRequirementVerificationSpecialization: a requirement
/// owned through a RequirementVerificationMembership specializes
/// `VerificationCases::VerificationCase::obj::requirementVerifications`.
pub fn check_requirement_usage_requirement_verification_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    through_from_library(
        db,
        project,
        x,
        M::RequirementUsage,
        M::RequirementVerificationMembership,
        "VerificationCases::VerificationCase::obj::requirementVerifications",
    )
}

/// SysML 8.3.21.9 checkRequirementUsageSpecialization:
/// `specializesFromLibrary('Requirements::requirementChecks')`.
pub fn check_requirement_usage_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(
        db,
        project,
        x,
        M::RequirementUsage,
        "Requirements::requirementChecks",
    )
}

/// SysML 8.3.21.9 checkRequirementUsageSubrequirementSpecialization: `isComposite and
/// owningType` a RequirementDefinition or RequirementUsage implies
/// `specializesFromLibrary('Requirements::RequirementCheck::subrequirements')`.
pub fn check_requirement_usage_subrequirement_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    composite_in(
        db,
        project,
        x,
        M::RequirementUsage,
        &[M::RequirementDefinition, M::RequirementUsage],
        "Requirements::RequirementCheck::subrequirements",
    )
}

/// SysML 8.3.21.10 checkSatisfyRequirementUsageBindingConnector: exactly one owned binding
/// connector relates the `subjectParameter` and another feature. The binding of the subject's
/// FeatureValue, which KerML's checkFeatureValueBindingConnector makes the subject own, counts as
/// the satisfy requirement usage's: it "effectively also meets" the constraint (8.4.17.3; ADR
/// 0028).
pub fn check_satisfy_requirement_usage_binding_connector(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    if !is(db, project, x, M::SatisfyRequirementUsage) {
        return true;
    }
    let Some(s) = d::subject_parameter(db, project, x) else {
        return false;
    };
    let mut members = d::owned_member(db, project, x);
    members.extend(d::owned_member(db, project, s));
    members
        .into_iter()
        .filter(|c| is(db, project, *c, M::BindingConnector))
        .filter(|c| {
            let related: Vec<Global> = d::related_feature(db, project, *c)
                .into_iter()
                .map(|f| d::feature_target(db, project, f))
                .collect();
            related.contains(&s) && related.iter().any(|r| *r != s)
        })
        .count()
        == 1
}

/// SysML 8.3.21.10 checkSatisfyRequirementUsageSpecialization:
/// `Requirements::notSatisfiedRequirementChecks` if `isNegated`, else
/// `Requirements::satisfiedRequirementChecks`.
pub fn check_satisfy_requirement_usage_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    negated_or_not(
        db,
        project,
        x,
        M::SatisfyRequirementUsage,
        "Requirements::notSatisfiedRequirementChecks",
        "Requirements::satisfiedRequirementChecks",
    )
}

// ---- Cases (SysML 8.3.22) ----

/// SysML 8.3.22.2 checkCaseDefinitionSpecialization: `specializesFromLibrary('Cases::Case')`.
pub fn check_case_definition_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(db, project, x, M::CaseDefinition, "Cases::Case")
}

/// SysML 8.3.22.3 checkCaseUsageSpecialization: `specializesFromLibrary('Cases::cases')`.
pub fn check_case_usage_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(db, project, x, M::CaseUsage, "Cases::cases")
}

/// SysML 8.3.22.3 checkCaseUsageSubcaseSpecialization: `isComposite and owningType` a
/// CaseDefinition or CaseUsage implies `specializesFromLibrary('Cases::Case::subcases')`.
pub fn check_case_usage_subcase_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    composite_in(
        db,
        project,
        x,
        M::CaseUsage,
        &[M::CaseDefinition, M::CaseUsage],
        "Cases::Case::subcases",
    )
}

// ---- Analysis cases (SysML 8.3.23) ----

/// SysML 8.3.23.2 checkAnalysisCaseDefinitionSpecialization:
/// `specializesFromLibrary('AnalysisCases::AnalysisCase')`.
pub fn check_analysis_case_definition_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(
        db,
        project,
        x,
        M::AnalysisCaseDefinition,
        "AnalysisCases::AnalysisCase",
    )
}

/// SysML 8.3.23.3 checkAnalysisCaseUsageSpecialization:
/// `specializesFromLibrary('AnalysisCases::analysisCases')`.
pub fn check_analysis_case_usage_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(
        db,
        project,
        x,
        M::AnalysisCaseUsage,
        "AnalysisCases::analysisCases",
    )
}

/// SysML 8.3.23.3 checkAnalysisCaseUsageSubAnalysisCaseSpecialization: `isComposite and
/// owningType` an AnalysisCaseDefinition or AnalysisCaseUsage implies
/// `specializesFromLibrary('AnalysisCases::AnalysisCase::subAnalysisCases')`.
pub fn check_analysis_case_usage_sub_analysis_case_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    composite_in(
        db,
        project,
        x,
        M::AnalysisCaseUsage,
        &[M::AnalysisCaseDefinition, M::AnalysisCaseUsage],
        "AnalysisCases::AnalysisCase::subAnalysisCases",
    )
}

// ---- Verification cases (SysML 8.3.24) ----

/// SysML 8.3.24.3 checkVerificationCaseSpecialization:
/// `specializesFromLibrary('VerificationCases::VerificationCase')`.
pub fn check_verification_case_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(
        db,
        project,
        x,
        M::VerificationCaseDefinition,
        "VerificationCases::VerificationCase",
    )
}

/// SysML 8.3.24.4 checkVerificationCaseUsageSpecialization:
/// `specializesFromLibrary('VerificationCases::verificationCases')`.
pub fn check_verification_case_usage_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(
        db,
        project,
        x,
        M::VerificationCaseUsage,
        "VerificationCases::verificationCases",
    )
}

/// SysML 8.3.24.4 checkVerificationCaseUsageSubVerificationCaseSpecialization: `isComposite
/// and owningType` a VerificationCaseDefinition or VerificationCaseUsage implies
/// `specializesFromLibrary('VerificationCases::VerificationCase::subVerificationCases')`.
pub fn check_verification_case_usage_sub_verification_case_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    composite_in(
        db,
        project,
        x,
        M::VerificationCaseUsage,
        &[M::VerificationCaseDefinition, M::VerificationCaseUsage],
        "VerificationCases::VerificationCase::subVerificationCases",
    )
}

// ---- Use cases (SysML 8.3.25) ----

/// SysML 8.3.25.2 checkIncludeUseCaseSpecialization: `owningType` a UseCaseDefinition or
/// UseCaseUsage implies `specializesFromLibrary('UseCases::UseCase::includedUseCases')` (its
/// parentheses read so).
pub fn check_include_use_case_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    owned_in(
        db,
        project,
        x,
        M::IncludeUseCaseUsage,
        &[M::UseCaseDefinition, M::UseCaseUsage],
        "UseCases::UseCase::includedUseCases",
    )
}

/// SysML 8.3.25.3 checkUseCaseDefinitionSpecialization:
/// `specializesFromLibrary('UseCases::UseCase')`.
pub fn check_use_case_definition_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(db, project, x, M::UseCaseDefinition, "UseCases::UseCase")
}

/// SysML 8.3.25.4 checkUseCaseUsageSpecialization: `specializesFromLibrary('UseCases::useCases')`.
pub fn check_use_case_usage_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(db, project, x, M::UseCaseUsage, "UseCases::useCases")
}

/// SysML 8.3.25.4 checkUseCaseUsageSubUseCaseSpecialization: `isComposite and owningType` a
/// UseCaseDefinition or UseCaseUsage implies
/// `specializesFromLibrary('UseCases::UseCase::subUseCases')`.
pub fn check_use_case_usage_sub_use_case_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    composite_in(
        db,
        project,
        x,
        M::UseCaseUsage,
        &[M::UseCaseDefinition, M::UseCaseUsage],
        "UseCases::UseCase::subUseCases",
    )
}

// ---- Views and viewpoints (SysML 8.3.26) ----

/// SysML 8.3.26.5 checkRenderingDefinitionSpecialization:
/// `specializesFromLibrary('Views::Rendering')`.
pub fn check_rendering_definition_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(db, project, x, M::RenderingDefinition, "Views::Rendering")
}

/// SysML 8.3.26.6 checkRenderingUsageRedefinition: a rendering owned through a
/// ViewRenderingMembership `redefinesFromLibrary('Views::View::viewRendering')`.
pub fn check_rendering_usage_redefinition(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::RenderingUsage)
        || !owned_through(db, project, x, M::ViewRenderingMembership)
        || d::redefines_from_library(db, project, x, "Views::View::viewRendering")
}

/// SysML 8.3.26.6 checkRenderingUsageSpecialization: `specializesFromLibrary('Views::renderings')`.
pub fn check_rendering_usage_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(db, project, x, M::RenderingUsage, "Views::renderings")
}

/// SysML 8.3.26.6 checkRenderingUsageSubrenderingSpecialization: `owningType` a
/// RenderingDefinition or RenderingUsage implies
/// `specializesFromLibrary('Views::Rendering::subrenderings')`.
pub fn check_rendering_usage_subrendering_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    owned_in(
        db,
        project,
        x,
        M::RenderingUsage,
        &[M::RenderingDefinition, M::RenderingUsage],
        "Views::Rendering::subrenderings",
    )
}

/// SysML 8.3.26.7 checkViewDefinitionSpecialization: `specializesFromLibrary('Views::View')`.
pub fn check_view_definition_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(db, project, x, M::ViewDefinition, "Views::View")
}

/// SysML 8.3.26.11 checkViewUsageSpecialization: `specializesFromLibrary('Views::views')`.
pub fn check_view_usage_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(db, project, x, M::ViewUsage, "Views::views")
}

/// SysML 8.3.26.11 checkViewUsageSubviewSpecialization: `owningType` a ViewDefinition or
/// ViewUsage implies `specializesFromLibrary('Views::View::subviews')`.
pub fn check_view_usage_subview_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    owned_in(
        db,
        project,
        x,
        M::ViewUsage,
        &[M::ViewDefinition, M::ViewUsage],
        "Views::View::subviews",
    )
}

/// SysML 8.3.26.8 checkViewpointDefinitionSpecialization: `specializesFromLibrary(
/// 'Views::Viewpoint')`, which the library declares as `Views::ViewpointCheck`, as 8.4.22.3 names
/// it (ADR 0028).
pub fn check_viewpoint_definition_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(
        db,
        project,
        x,
        M::ViewpointDefinition,
        "Views::ViewpointCheck",
    )
}

/// SysML 8.3.26.9 checkViewpointUsageSpecialization: `specializesFromLibrary(
/// 'Views::viewpoints')`, which the library declares as `Views::viewpointChecks`, as 8.4.22.4
/// names it (ADR 0028).
pub fn check_viewpoint_usage_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(db, project, x, M::ViewpointUsage, "Views::viewpointChecks")
}

/// SysML 8.3.26.9 checkViewpointUsageViewpointSatisfactionSpecialization: `isComposite and
/// owningType` a ViewDefinition or ViewUsage implies
/// `specializesFromLibrary('Views::View::viewpointSatisfactions')`.
pub fn check_viewpoint_usage_viewpoint_satisfaction_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    composite_in(
        db,
        project,
        x,
        M::ViewpointUsage,
        &[M::ViewDefinition, M::ViewUsage],
        "Views::View::viewpointSatisfactions",
    )
}

// ---- Metadata (SysML 8.3.27) ----

/// SysML 8.3.27.2 checkMetadataDefinitionSpecialization:
/// `specializesFromLibrary('Metadata::MetadataItem')`.
pub fn check_metadata_definition_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(
        db,
        project,
        x,
        M::MetadataDefinition,
        "Metadata::MetadataItem",
    )
}

/// SysML 8.3.27.3 checkMetadataUsageSpecialization:
/// `specializesFromLibrary('Metadata::metadataItems')`.
pub fn check_metadata_usage_specialization(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    from_library(db, project, x, M::MetadataUsage, "Metadata::metadataItems")
}
