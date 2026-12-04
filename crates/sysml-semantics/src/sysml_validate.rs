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
    // ---- Actions (SysML 8.3.17) ----
    (
        M::AcceptActionUsage,
        "validateAcceptActionUsageParameters",
        "SysML 8.3.17.2",
        validate_accept_action_usage_parameters,
    ),
    (
        M::AssignmentActionUsage,
        "validateAssignmentActionUsage",
        "SysML 8.3.17.5",
        validate_assignment_action_usage,
    ),
    (
        M::AssignmentActionUsage,
        "validateAssignmentActionUsageReferent",
        "SysML 8.3.17.5",
        validate_assignment_action_usage_referent,
    ),
    (
        M::ControlNode,
        "validateControlNodeIncomingSuccessions",
        "SysML 8.3.17.6",
        validate_control_node_incoming_successions,
    ),
    (
        M::ControlNode,
        "validateControlNodeIsComposite",
        "SysML 8.3.17.6",
        validate_control_node_is_composite,
    ),
    (
        M::ControlNode,
        "validateControlNodeOutgoingSuccessions",
        "SysML 8.3.17.6",
        validate_control_node_outgoing_successions,
    ),
    (
        M::ControlNode,
        "validateControlNodeOwningType",
        "SysML 8.3.17.6",
        validate_control_node_owning_type,
    ),
    (
        M::DecisionNode,
        "validateDecisionNodeIncomingSuccessions",
        "SysML 8.3.17.7",
        validate_decision_node_incoming_successions,
    ),
    (
        M::DecisionNode,
        "validateDecisionNodeOutgoingSuccessions",
        "SysML 8.3.17.7",
        validate_decision_node_outgoing_successions,
    ),
    (
        M::ForkNode,
        "validateForkNodeIncomingSuccessions",
        "SysML 8.3.17.8",
        validate_fork_node_incoming_successions,
    ),
    (
        M::ForLoopActionUsage,
        "validateForLoopActionUsageLoopVariable",
        "SysML 8.3.17.9",
        validate_for_loop_action_usage_loop_variable,
    ),
    (
        M::ForLoopActionUsage,
        "validateForLoopActionUsageParameters",
        "SysML 8.3.17.9",
        validate_for_loop_action_usage_parameters,
    ),
    (
        M::IfActionUsage,
        "validateIfActionUsageParameters",
        "SysML 8.3.17.10",
        validate_if_action_usage_parameters,
    ),
    (
        M::JoinNode,
        "validateJoinNodeOutgoingSuccessions",
        "SysML 8.3.17.11",
        validate_join_node_outgoing_successions,
    ),
    (
        M::MergeNode,
        "validateMergeNodeIncomingSuccessions",
        "SysML 8.3.17.13",
        validate_merge_node_incoming_successions,
    ),
    (
        M::MergeNode,
        "validateMergeNodeOutgoingSuccessions",
        "SysML 8.3.17.13",
        validate_merge_node_outgoing_successions,
    ),
    (
        M::PerformActionUsage,
        "validatePerformActionUsageReference",
        "SysML 8.3.17.14",
        validate_perform_action_usage_reference,
    ),
    (
        M::SendActionUsage,
        "validateSendActionParameters",
        "SysML 8.3.17.15",
        validate_send_action_parameters,
    ),
    (
        M::TriggerInvocationExpression,
        "validateTriggerInvocationExpressionAfterArgument",
        "SysML 8.3.17.17",
        validate_trigger_invocation_expression_after_argument,
    ),
    (
        M::TriggerInvocationExpression,
        "validateTriggerInvocationExpressionAtArgument",
        "SysML 8.3.17.17",
        validate_trigger_invocation_expression_at_argument,
    ),
    (
        M::TriggerInvocationExpression,
        "validateTriggerInvocationExpressionWhenArgument",
        "SysML 8.3.17.17",
        validate_trigger_invocation_expression_when_argument,
    ),
    (
        M::WhileLoopActionUsage,
        "validateWhileLoopActionUsage",
        "SysML 8.3.17.19",
        validate_while_loop_action_usage,
    ),
    // ---- States (SysML 8.3.18) ----
    (
        M::ExhibitStateUsage,
        "validateExhibitStateUsageReference",
        "SysML 8.3.18.2",
        validate_exhibit_state_usage_reference,
    ),
    (
        M::StateDefinition,
        "validateStateDefinitionParallelSubactions",
        "SysML 8.3.18.5",
        validate_state_definition_parallel_subactions,
    ),
    (
        M::StateDefinition,
        "validateStateDefinitionStateSubactionKind",
        "SysML 8.3.18.5",
        validate_state_definition_state_subaction_kind,
    ),
    (
        M::StateSubactionMembership,
        "validateStateSubactionMembershipOwningType",
        "SysML 8.3.18.4",
        validate_state_subaction_membership_owning_type,
    ),
    (
        M::StateUsage,
        "validateStateUsageParallelSubactions",
        "SysML 8.3.18.6",
        validate_state_usage_parallel_subactions,
    ),
    (
        M::StateUsage,
        "validateStateUsageStateSubactionKind",
        "SysML 8.3.18.6",
        validate_state_usage_state_subaction_kind,
    ),
    (
        M::TransitionFeatureMembership,
        "validateTransitionFeatureMembershipEffectAction",
        "SysML 8.3.18.8",
        validate_transition_feature_membership_effect_action,
    ),
    (
        M::TransitionFeatureMembership,
        "validateTransitionFeatureMembershipGuardExpression",
        "SysML 8.3.18.8",
        validate_transition_feature_membership_guard_expression,
    ),
    (
        M::TransitionFeatureMembership,
        "validateTransitionFeatureMembershipOwningType",
        "SysML 8.3.18.8",
        validate_transition_feature_membership_owning_type,
    ),
    (
        M::TransitionFeatureMembership,
        "validateTransitionFeatureMembershipTriggerAction",
        "SysML 8.3.18.8",
        validate_transition_feature_membership_trigger_action,
    ),
    (
        M::TransitionUsage,
        "validateTransitionUsageParameters",
        "SysML 8.3.18.9",
        validate_transition_usage_parameters,
    ),
    (
        M::TransitionUsage,
        "validateTransitionUsageSuccession",
        "SysML 8.3.18.9",
        validate_transition_usage_succession,
    ),
    (
        M::TransitionUsage,
        "validateTransitionUsageTriggerActions",
        "SysML 8.3.18.9",
        validate_transition_usage_trigger_actions,
    ),
    // ---- Constraints (SysML 8.3.20) ----
    (
        M::AssertConstraintUsage,
        "validateAssertConstraintUsageReference",
        "SysML 8.3.20.2",
        validate_assert_constraint_usage_reference,
    ),
    // ---- Requirements (SysML 8.3.21) ----
    (
        M::ActorMembership,
        "validateActorMembershipOwningType",
        "SysML 8.3.21.2",
        validate_actor_membership_owning_type,
    ),
    (
        M::FramedConcernMembership,
        "validateFramedConcernMembershipConstraintKind",
        "SysML 8.3.21.5",
        validate_framed_concern_membership_constraint_kind,
    ),
    (
        M::RequirementConstraintMembership,
        "validateRequirementConstraintMembershipIsComposite",
        "SysML 8.3.21.7",
        validate_requirement_constraint_membership_is_composite,
    ),
    (
        M::RequirementConstraintMembership,
        "validateRequirementConstraintMembershipOwningType",
        "SysML 8.3.21.7",
        validate_requirement_constraint_membership_owning_type,
    ),
    (
        M::RequirementDefinition,
        "validateRequirementDefinitionOnlyOneSubject",
        "SysML 8.3.21.8",
        validate_requirement_definition_only_one_subject,
    ),
    (
        M::RequirementDefinition,
        "validateRequirementDefinitionSubjectParameterPosition",
        "SysML 8.3.21.8",
        validate_requirement_definition_subject_parameter_position,
    ),
    (
        M::RequirementUsage,
        "validateRequirementUsageOnlyOneSubject",
        "SysML 8.3.21.9",
        validate_requirement_usage_only_one_subject,
    ),
    (
        M::RequirementUsage,
        "validateRequirementUsageSubjectParameterPosition",
        "SysML 8.3.21.9",
        validate_requirement_usage_subject_parameter_position,
    ),
    (
        M::SatisfyRequirementUsage,
        "validateSatisfyRequirementUsageReference",
        "SysML 8.3.21.10",
        validate_satisfy_requirement_usage_reference,
    ),
    (
        M::SubjectMembership,
        "validateSubjectMembershipOwningType",
        "SysML 8.3.21.11",
        validate_subject_membership_owning_type,
    ),
    (
        M::StakeholderMembership,
        "validateStakeholderMembershipOwningType",
        "SysML 8.3.21.12",
        validate_stakeholder_membership_owning_type,
    ),
    // ---- Cases (SysML 8.3.22) ----
    (
        M::CaseDefinition,
        "validateCaseDefinitionOnlyOneObjective",
        "SysML 8.3.22.2",
        validate_case_definition_only_one_objective,
    ),
    (
        M::CaseDefinition,
        "validateCaseDefinitionOnlyOneSubject",
        "SysML 8.3.22.2",
        validate_case_definition_only_one_subject,
    ),
    (
        M::CaseDefinition,
        "validateCaseDefinitionSubjectParameterPosition",
        "SysML 8.3.22.2",
        validate_case_definition_subject_parameter_position,
    ),
    (
        M::CaseUsage,
        "validateCaseUsageOnlyOneObjective",
        "SysML 8.3.22.3",
        validate_case_usage_only_one_objective,
    ),
    (
        M::CaseUsage,
        "validateCaseUsageOnlyOneSubject",
        "SysML 8.3.22.3",
        validate_case_usage_only_one_subject,
    ),
    (
        M::CaseUsage,
        "validateCaseUsageSubjectParameterPosition",
        "SysML 8.3.22.3",
        validate_case_usage_subject_parameter_position,
    ),
    (
        M::ObjectiveMembership,
        "validateObjectiveMembershipIsComposite",
        "SysML 8.3.22.4",
        validate_objective_membership_is_composite,
    ),
    (
        M::ObjectiveMembership,
        "validateObjectiveMembershipOwningType",
        "SysML 8.3.22.4",
        validate_objective_membership_owning_type,
    ),
    // ---- Verification cases (SysML 8.3.24) ----
    (
        M::RequirementVerificationMembership,
        "validateRequirementVerificationMembershipKind",
        "SysML 8.3.24.2",
        validate_requirement_verification_membership_kind,
    ),
    (
        M::RequirementVerificationMembership,
        "validateRequirementVerificationMembershipOwningType",
        "SysML 8.3.24.2",
        validate_requirement_verification_membership_owning_type,
    ),
    // ---- Use cases (SysML 8.3.25) ----
    (
        M::IncludeUseCaseUsage,
        "validateIncludeUseCaseUsageReference",
        "SysML 8.3.25.2",
        validate_include_use_case_usage_reference,
    ),
    // ---- Views and viewpoints (SysML 8.3.26) ----
    (
        M::Expose,
        "validateExposeIsImportAll",
        "SysML 8.3.26.2",
        validate_expose_is_import_all,
    ),
    (
        M::Expose,
        "validateExposeOwningNamespace",
        "SysML 8.3.26.2",
        validate_expose_owning_namespace,
    ),
    (
        M::Expose,
        "validateExposeVisibility",
        "SysML 8.3.26.2",
        validate_expose_visibility,
    ),
    (
        M::ViewDefinition,
        "validateViewDefinitionOnlyOneViewRendering",
        "SysML 8.3.26.7",
        validate_view_definition_only_one_view_rendering,
    ),
    (
        M::ViewRenderingMembership,
        "validateViewRenderingMembershipOwningType",
        "SysML 8.3.26.10",
        validate_view_rendering_membership_owning_type,
    ),
    (
        M::ViewUsage,
        "validateViewUsageOnlyOneViewRendering",
        "SysML 8.3.26.11",
        validate_view_usage_only_one_view_rendering,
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

// ---- Actions (SysML 8.3.17) ----

/// `inputParameters()->size()` compared with `n` by `ok`, for an element of a metaclass.
fn input_count(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
    m: M,
    ok: impl Fn(usize) -> bool,
) -> bool {
    !is(db, project, x, m) || ok(d::input_parameters(db, project, x).len())
}

/// `input->size() >= n`: the inputs of an action node, inherited ones included, which the
/// notation leaves to the action definition when it does not write them: the receiver of an
/// accept (`via`, SysML 8.2.2.17.4), the sender and receiver of a send. `inputParameters()`
/// counts only the owned ones, which `accept s;` and `send p;` would violate (ADR 0028).
fn inputs_at_least(db: &dyn salsa::Database, project: Project, x: Global, m: M, n: usize) -> bool {
    !is(db, project, x, m) || d::input(db, project, x).len() >= n
}

/// SysML 8.3.17.2 validateAcceptActionUsageParameters: `inputParameters()->size() >= 2`, with
/// the inherited inputs (`inputs_at_least`).
pub fn validate_accept_action_usage_parameters(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    inputs_at_least(db, project, x, M::AcceptActionUsage, 2)
}

/// SysML 8.3.17.5 validateAssignmentActionUsage: `referent <> null implies
/// referent.featureTarget.mayTimeVary`, read as `isVariable`, which a usage's `mayTimeVary`
/// redefines, so that a referent that is not a usage is read too (ADR 0028).
pub fn validate_assignment_action_usage(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::AssignmentActionUsage)
        || d::referent_of_assignment(db, project, x)
            .is_none_or(|r| d::is_variable(db, project, d::feature_target(db, project, r)))
}

/// SysML 8.3.17.5 validateAssignmentActionUsageReferent: `ownedMembership->exists(not
/// oclIsKindOf(OwningMembership) and memberElement.oclIsKindOf(Feature))`.
pub fn validate_assignment_action_usage_referent(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::AssignmentActionUsage)
        || d::owned_membership(db, project, x).into_iter().any(|m| {
            !is(db, project, m, M::OwningMembership)
                && d::membership_member_element(db, project, m)
                    .is_some_and(|e| is(db, project, e, M::Feature))
        })
}

/// The multiplicity of the end at a position (from 1) of a connector: the one written for it,
/// which is the multiplicity of its owned cross feature (KerML 8.2.5.5.1), else its own. SysML
/// 8.4.13.4 writes `first a1[0..1] then m[1..1]` to satisfy the constraints of control nodes, so
/// they read the written multiplicity (ADR 0028).
fn end_multiplicity(
    db: &dyn salsa::Database,
    project: Project,
    c: Global,
    i: usize,
) -> Option<Global> {
    let end = *d::end_feature(db, project, c).get(i - 1)?;
    d::owned_cross_feature(db, project, end)
        .and_then(|x| d::multiplicity(db, project, x))
        .or_else(|| d::multiplicity(db, project, end))
}

/// The successions among `ss` whose end multiplicities can be written: all but those of
/// transition usages. The guarded and default target successions of a decision (SysML 8.2.2.17.8,
/// `if c then a1; else a2;`) and the transitions into a merge have no place for one, so the
/// validations of 0..1 ends do not read them (ADR 0028).
fn written_successions(db: &dyn salsa::Database, project: Project, ss: Vec<Global>) -> Vec<Global> {
    ss.into_iter()
        .filter(|s| {
            !d::owning_namespace(db, project, *s)
                .is_some_and(|o| is(db, project, o, M::TransitionUsage))
        })
        .collect()
}

/// Whether every succession among `ss` has, at end `i`, a multiplicity with these bounds.
fn ends_bounded(
    db: &dyn salsa::Database,
    project: Project,
    ss: Vec<Global>,
    i: usize,
    lower: u64,
    upper: u64,
) -> bool {
    ss.into_iter().all(|s| {
        d::multiplicity_has_bounds(
            db,
            project,
            end_multiplicity(db, project, s, i),
            d::Natural::Value(lower),
            d::Natural::Value(upper),
        )
    })
}

/// SysML 8.3.17.6 validateControlNodeIncomingSuccessions: `targetConnector->selectByKind(
/// Succession)->collect(connectorEnd->at(2).multiplicity)->forAll(targetMult |
/// multiplicityHasBounds(targetMult, 1, 1))`.
pub fn validate_control_node_incoming_successions(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::ControlNode)
        || ends_bounded(db, project, d::target_successions(db, project, x), 2, 1, 1)
}

/// SysML 8.3.17.6 validateControlNodeIsComposite: `isComposite`.
pub fn validate_control_node_is_composite(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::ControlNode) || flag(db, project, x, Attr::IsComposite)
}

/// SysML 8.3.17.6 validateControlNodeOutgoingSuccessions: `sourceConnector->selectByKind(
/// Succession)->collect(connectorEnd->at(1).multiplicity)->forAll(sourceMult |
/// multiplicityHasBounds(sourceMult, 1, 1))`.
pub fn validate_control_node_outgoing_successions(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::ControlNode)
        || ends_bounded(db, project, d::source_successions(db, project, x), 1, 1, 1)
}

/// SysML 8.3.17.6 validateControlNodeOwningType: `owningType <> null and
/// (owningType.oclIsKindOf(ActionDefinition) or owningType.oclIsKindOf(ActionUsage))`.
pub fn validate_control_node_owning_type(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::ControlNode)
        || d::owning_type(db, project, x).is_some_and(|t| {
            is(db, project, t, M::ActionDefinition) || is(db, project, t, M::ActionUsage)
        })
}

/// SysML 8.3.17.7 validateDecisionNodeIncomingSuccessions: `targetConnector->selectByKind(
/// Succession)->size() <= 1`.
pub fn validate_decision_node_incoming_successions(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::DecisionNode) || d::target_successions(db, project, x).len() <= 1
}

/// SysML 8.3.17.7 validateDecisionNodeOutgoingSuccessions: `sourceConnector->selectAsKind(
/// Succession)->collect(connectorEnd->at(2))->forAll(targetMult | multiplicityHasBounds(targetMult,
/// 0, 1))`, the end read as its multiplicity, as validateControlNodeIncomingSuccessions writes it,
/// and the successions of transitions exempt (ADR 0028).
pub fn validate_decision_node_outgoing_successions(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::DecisionNode)
        || ends_bounded(
            db,
            project,
            written_successions(db, project, d::source_successions(db, project, x)),
            2,
            0,
            1,
        )
}

/// SysML 8.3.17.8 validateForkNodeIncomingSuccessions: `targetConnector->selectByKind(
/// Succession)->size() <= 1`.
pub fn validate_fork_node_incoming_successions(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::ForkNode) || d::target_successions(db, project, x).len() <= 1
}

/// SysML 8.3.17.9 validateForLoopActionUsageLoopVariable: `ownedFeature->notEmpty() and
/// ownedFeature->at(1).oclIsKindOf(ReferenceUsage)`.
pub fn validate_for_loop_action_usage_loop_variable(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::ForLoopActionUsage) || d::loop_variable(db, project, x).is_some()
}

/// SysML 8.3.17.9 validateForLoopActionUsageParameters: `inputParameters()->size() = 2`.
pub fn validate_for_loop_action_usage_parameters(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    input_count(db, project, x, M::ForLoopActionUsage, |n| n == 2)
}

/// SysML 8.3.17.10 validateIfActionUsageParameters: `inputParameters()->size() >= 2`.
pub fn validate_if_action_usage_parameters(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    input_count(db, project, x, M::IfActionUsage, |n| n >= 2)
}

/// SysML 8.3.17.11 validateJoinNodeOutgoingSuccessions: `sourceConnector->selectByKind(
/// Succession)->size() <= 1`.
pub fn validate_join_node_outgoing_successions(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::JoinNode) || d::source_successions(db, project, x).len() <= 1
}

/// SysML 8.3.17.13 validateMergeNodeIncomingSuccessions: `targetConnector->selectByKind(
/// Succession)->collect(connectorEnd->at(1))->forAll(sourceMult | multiplicityHasBounds(
/// sourceMult, 0, 1))`, the end read as its multiplicity, and the successions of transitions
/// exempt (ADR 0028).
pub fn validate_merge_node_incoming_successions(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::MergeNode)
        || ends_bounded(
            db,
            project,
            written_successions(db, project, d::target_successions(db, project, x)),
            1,
            0,
            1,
        )
}

/// SysML 8.3.17.13 validateMergeNodeOutgoingSuccessions: `sourceConnector->selectAsKind(
/// Succession)->size() <= 1`.
pub fn validate_merge_node_outgoing_successions(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::MergeNode) || d::source_successions(db, project, x).len() <= 1
}

/// SysML 8.3.17.14 validatePerformActionUsageReference: `referencedFeatureTarget() <> null
/// implies referencedFeatureTarget().oclIsKindOf(ActionUsage)`.
pub fn validate_perform_action_usage_reference(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::PerformActionUsage)
        || d::referenced_feature_target(db, project, x)
            .is_none_or(|t| is(db, project, t, M::ActionUsage))
}

/// SysML 8.3.17.15 validateSendActionParameters: `inputParameters()->size() >= 3`, with the
/// inherited inputs (`inputs_at_least`).
pub fn validate_send_action_parameters(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    inputs_at_least(db, project, x, M::SendActionUsage, 3)
}

/// The first argument of a TriggerInvocationExpression of a kind, or `None` when it is of another
/// kind; `Some(None)` when it has none.
fn trigger_argument(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
    kind: &str,
) -> Option<Option<Global>> {
    (is(db, project, x, M::TriggerInvocationExpression) && d::kind(db, project, x) == Some(kind))
        .then(|| d::argument(db, project, x).first().copied())
}

/// SysML 8.3.17.17 validateTriggerInvocationExpressionAfterArgument: `kind = TriggerKind::after
/// implies argument->notEmpty() and argument->at(1).result.specializesFromLibrary(
/// 'Quantities::ScalarQuantityValue') and …feature->select(ownedRedefinition.redefinedFeature->
/// closure(…)->includes(mRef))->exists(specializesFromLibrary('ISQBase::DurationUnit'))`, with
/// `mRef` the feature `Quantities::TensorQuantityValue::mRef`.
pub fn validate_trigger_invocation_expression_after_argument(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    let Some(argument) = trigger_argument(db, project, x, "after") else {
        return true;
    };
    let Some(result) = argument.and_then(|a| d::result(db, project, a)) else {
        return false;
    };
    let m_ref = d::library(db, project, "Quantities::TensorQuantityValue::mRef");
    d::specializes_from_library(db, project, result, "Quantities::ScalarQuantityValue")
        && d::feature(db, project, result).into_iter().any(|f| {
            m_ref.is_some_and(|m| d::all_redefined_features(db, project, f).contains(&m))
                && d::specializes_from_library(db, project, f, "ISQBase::DurationUnit")
        })
}

/// SysML 8.3.17.17 validateTriggerInvocationExpressionAtArgument: `kind = TriggerKind::at implies
/// argument->notEmpty() and argument->at(1).result.specializesFromLibrary('Time::TimeInstantValue')`.
pub fn validate_trigger_invocation_expression_at_argument(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    let Some(argument) = trigger_argument(db, project, x, "at") else {
        return true;
    };
    argument
        .and_then(|a| d::result(db, project, a))
        .is_some_and(|r| d::specializes_from_library(db, project, r, "Time::TimeInstantValue"))
}

/// SysML 8.3.17.17 validateTriggerInvocationExpressionWhenArgument: `kind = TriggerKind::when
/// implies argument->notEmpty() and argument->at(1).oclIsKindOf(FeatureReferenceExpression) and
/// … referent.oclIsKindOf(Expression) and referent.oclAsType(Expression).result
/// .specializesFromLibrary('ScalarValues::Boolean')`.
pub fn validate_trigger_invocation_expression_when_argument(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    let Some(argument) = trigger_argument(db, project, x, "when") else {
        return true;
    };
    argument
        .filter(|a| is(db, project, *a, M::FeatureReferenceExpression))
        .and_then(|a| d::referent(db, project, a))
        .filter(|r| is(db, project, *r, M::Expression))
        .and_then(|r| d::result(db, project, r))
        .is_some_and(|r| d::specializes_from_library(db, project, r, "ScalarValues::Boolean"))
}

/// SysML 8.3.17.19 validateWhileLoopActionUsage: `inputParameters()->size() >= 2`.
pub fn validate_while_loop_action_usage(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    input_count(db, project, x, M::WhileLoopActionUsage, |n| n >= 2)
}

// ---- States (SysML 8.3.18) ----

/// SysML 8.3.18.2 validateExhibitStateUsageReference: `referencedFeatureTarget() <> null implies
/// referencedFeatureTarget().oclIsKindOf(StateUsage)`.
pub fn validate_exhibit_state_usage_reference(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::ExhibitStateUsage)
        || d::referenced_feature_target(db, project, x)
            .is_none_or(|t| is(db, project, t, M::StateUsage))
}

/// `isParallel implies action.incomingTransition->isEmpty() and
/// action.outgoingTransition->isEmpty()` over the owned action usages, for an element of a
/// metaclass.
fn parallel_subactions(db: &dyn salsa::Database, project: Project, x: Global, m: M) -> bool {
    !is(db, project, x, m)
        || !flag(db, project, x, Attr::IsParallel)
        || d::owned_feature(db, project, x)
            .into_iter()
            .filter(|a| {
                is(db, project, *a, M::ActionUsage) && !is(db, project, *a, M::TransitionUsage)
            })
            .all(|a| {
                d::incoming_transition(db, project, a).is_empty()
                    && d::outgoing_transition(db, project, a).is_empty()
            })
}

/// `ownedMembership->selectByKind(StateSubactionMembership)->isUnique(kind)`.
fn unique_subaction_kinds(db: &dyn salsa::Database, project: Project, x: Global, m: M) -> bool {
    if !is(db, project, x, m) {
        return true;
    }
    let kinds: Vec<Option<&str>> = d::owned_membership(db, project, x)
        .into_iter()
        .filter(|r| is(db, project, *r, M::StateSubactionMembership))
        .map(|r| d::kind(db, project, r))
        .collect();
    kinds
        .iter()
        .enumerate()
        .all(|(i, k)| !kinds[..i].contains(k))
}

/// SysML 8.3.18.5 validateStateDefinitionParallelSubactions: `isParallel implies
/// ownedAction.incomingTransition->isEmpty() and ownedAction.outgoingTransition->isEmpty()`.
/// `ownedAction` is read without the transition usages, which are action usages themselves
/// (ADR 0028).
pub fn validate_state_definition_parallel_subactions(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    parallel_subactions(db, project, x, M::StateDefinition)
}

/// SysML 8.3.18.5 validateStateDefinitionStateSubactionKind: `ownedMembership->
/// selectByKind(StateSubactionMembership)->isUnique(kind)`.
pub fn validate_state_definition_state_subaction_kind(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    unique_subaction_kinds(db, project, x, M::StateDefinition)
}

/// SysML 8.3.18.4 validateStateSubactionMembershipOwningType:
/// `owningType.oclIsKindOf(StateDefinition) or owningType.oclIsKindOf(StateUsage)`.
pub fn validate_state_subaction_membership_owning_type(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::StateSubactionMembership)
        || d::membership_owning_type(db, project, x).is_some_and(|t| {
            is(db, project, t, M::StateDefinition) || is(db, project, t, M::StateUsage)
        })
}

/// SysML 8.3.18.6 validateStateUsageParallelSubactions: `isParallel implies
/// nestedAction.incomingTransition->isEmpty() and nestedAction.outgoingTransition->isEmpty()`.
pub fn validate_state_usage_parallel_subactions(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    parallel_subactions(db, project, x, M::StateUsage)
}

/// SysML 8.3.18.6 validateStateUsageStateSubactionKind: `ownedMembership->
/// selectByKind(StateSubactionMembership)->isUnique(kind)`.
pub fn validate_state_usage_state_subaction_kind(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    unique_subaction_kinds(db, project, x, M::StateUsage)
}

/// A TransitionFeatureMembership of a kind, and its transitionFeature (the owned member
/// feature).
fn transition_feature(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
    kind: &str,
) -> Option<Option<Global>> {
    (is(db, project, x, M::TransitionFeatureMembership) && d::kind(db, project, x) == Some(kind))
        .then(|| d::membership_member_element(db, project, x))
}

/// SysML 8.3.18.8 validateTransitionFeatureMembershipEffectAction: `kind =
/// TransitionFeatureKind::effect implies transitionFeature.oclIsKindOf(ActionUsage)`.
pub fn validate_transition_feature_membership_effect_action(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    transition_feature(db, project, x, "effect")
        .is_none_or(|f| f.is_some_and(|f| is(db, project, f, M::ActionUsage)))
}

/// SysML 8.3.18.8 validateTransitionFeatureMembershipGuardExpression: `kind =
/// TransitionFeatureKind::guard implies transitionFeature.oclIsKindOf(Expression) and …
/// guard.result.specializesFromLibrary('ScalarValues::Boolean') and guard.result.multiplicity <>
/// null and guard.result.multiplicity.hasBounds(1,1)`. `hasBounds` is read through the
/// multiplicity's supertypes, as multiplicityHasBounds does, so a result of the default
/// multiplicity has it (ADR 0028).
pub fn validate_transition_feature_membership_guard_expression(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    let Some(f) = transition_feature(db, project, x, "guard") else {
        return true;
    };
    let Some(result) = f
        .filter(|g| is(db, project, *g, M::Expression))
        .and_then(|g| d::result(db, project, g))
    else {
        return false;
    };
    let one = d::Natural::Value(1);
    d::specializes_from_library(db, project, result, "ScalarValues::Boolean")
        && d::multiplicities(db, project, result)
            .into_iter()
            .any(|m| d::multiplicity_has_bounds(db, project, Some(m), one, one))
}

/// SysML 8.3.18.8 validateTransitionFeatureMembershipOwningType:
/// `owningType.oclIsKindOf(TransitionUsage)`.
pub fn validate_transition_feature_membership_owning_type(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::TransitionFeatureMembership)
        || d::membership_owning_type(db, project, x)
            .is_some_and(|t| is(db, project, t, M::TransitionUsage))
}

/// SysML 8.3.18.8 validateTransitionFeatureMembershipTriggerAction: `kind =
/// TransitionFeatureKind::trigger implies transitionFeature.oclIsKindOf(AcceptActionUsage)`.
pub fn validate_transition_feature_membership_trigger_action(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    transition_feature(db, project, x, "trigger")
        .is_none_or(|f| f.is_some_and(|f| is(db, project, f, M::AcceptActionUsage)))
}

/// SysML 8.3.18.9 validateTransitionUsageParameters: `if triggerAction->isEmpty() then
/// inputParameters()->size() >= 1 else inputParameters()->size() >= 2 endif`.
pub fn validate_transition_usage_parameters(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    if !is(db, project, x, M::TransitionUsage) {
        return true;
    }
    let needed = if d::trigger_action(db, project, x).is_empty() {
        1
    } else {
        2
    };
    d::input_parameters(db, project, x).len() >= needed
}

/// SysML 8.3.18.9 validateTransitionUsageSuccession: `let successions = ownedMember->
/// selectByKind(Succession) in successions->notEmpty() and successions->at(1).targetFeature
/// .featureTarget->forAll(oclIsKindOf(ActionUsage))`.
pub fn validate_transition_usage_succession(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::TransitionUsage)
        || d::succession(db, project, x).is_some_and(|s| {
            d::target_feature(db, project, s).into_iter().all(|f| {
                is(
                    db,
                    project,
                    d::feature_target(db, project, f),
                    M::ActionUsage,
                )
            })
        })
}

/// SysML 8.3.18.9 validateTransitionUsageTriggerActions: `source <> null and not
/// source.oclIsKindOf(StateUsage) implies triggerAction->isEmpty()`.
pub fn validate_transition_usage_trigger_actions(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::TransitionUsage)
        || !d::transition_source(db, project, x).is_some_and(|s| !is(db, project, s, M::StateUsage))
        || d::trigger_action(db, project, x).is_empty()
}

/// `owningType` of the membership `x`, of metaclass `m`, is of one of `kinds`; true for any
/// other element.
fn membership_owned_by(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
    m: M,
    kinds: &[M],
) -> bool {
    !is(db, project, x, m)
        || d::membership_owning_type(db, project, x)
            .is_some_and(|t| kinds.iter().any(|k| is(db, project, t, *k)))
}

/// `ownedMemberElement.isComposite` of the membership `x`, of metaclass `m`.
fn member_composite(db: &dyn salsa::Database, project: Project, x: Global, m: M) -> bool {
    !is(db, project, x, m)
        || d::membership_member_element(db, project, x)
            .is_some_and(|e| flag(db, project, e, Attr::IsComposite))
}

/// `kind = RequirementConstraintKind::requirement` of the membership `x`, of metaclass `m`.
fn requirement_kind(db: &dyn salsa::Database, project: Project, x: Global, m: M) -> bool {
    !is(db, project, x, m) || d::kind(db, project, x) == Some("requirement")
}

/// `referencedFeatureTarget() <> null implies referencedFeatureTarget().oclIsKindOf(k)`, for
/// an element of metaclass `m`.
fn references_a(db: &dyn salsa::Database, project: Project, x: Global, m: M, k: M) -> bool {
    !is(db, project, x, m)
        || d::referenced_feature_target(db, project, x).is_none_or(|t| is(db, project, t, k))
}

/// `featureMembership->selectByKind(k)->size() <= 1`, for an element of metaclass `m`.
fn at_most_one(db: &dyn salsa::Database, project: Project, x: Global, m: M, k: M) -> bool {
    !is(db, project, x, m) || d::feature_memberships_of(db, project, x, k).len() <= 1
}

/// `input->notEmpty() and input->first() = subjectParameter`, for an element of metaclass `m`.
fn subject_first(db: &dyn salsa::Database, project: Project, x: Global, m: M) -> bool {
    !is(db, project, x, m)
        || d::input(db, project, x)
            .first()
            .is_some_and(|i| Some(*i) == d::subject_parameter(db, project, x))
}

// ---- Constraints (SysML 8.3.20) ----

/// SysML 8.3.20.2 validateAssertConstraintUsageReference: `referencedFeatureTarget() <> null
/// implies referencedFeatureTarget().oclIsKindOf(ConstraintUsage)` (the OCL's
/// `referencedFeaureTarget` read as `referencedFeatureTarget`).
pub fn validate_assert_constraint_usage_reference(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    references_a(db, project, x, M::AssertConstraintUsage, M::ConstraintUsage)
}

// ---- Requirements (SysML 8.3.21) ----

/// SysML 8.3.21.2 validateActorMembershipOwningType: the `owningType` is a RequirementUsage,
/// RequirementDefinition, CaseDefinition or CaseUsage.
pub fn validate_actor_membership_owning_type(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    membership_owned_by(
        db,
        project,
        x,
        M::ActorMembership,
        &[
            M::RequirementUsage,
            M::RequirementDefinition,
            M::CaseDefinition,
            M::CaseUsage,
        ],
    )
}

/// SysML 8.3.21.5 validateFramedConcernMembershipConstraintKind: `kind =
/// RequirementConstraintKind::requirement`.
pub fn validate_framed_concern_membership_constraint_kind(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    requirement_kind(db, project, x, M::FramedConcernMembership)
}

/// SysML 8.3.21.7 validateRequirementConstraintMembershipIsComposite:
/// `ownedConstraint.isComposite`.
pub fn validate_requirement_constraint_membership_is_composite(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    member_composite(db, project, x, M::RequirementConstraintMembership)
}

/// SysML 8.3.21.7 validateRequirementConstraintMembershipOwningType: the `owningType` is a
/// RequirementDefinition or RequirementUsage.
pub fn validate_requirement_constraint_membership_owning_type(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    membership_owned_by(
        db,
        project,
        x,
        M::RequirementConstraintMembership,
        &[M::RequirementDefinition, M::RequirementUsage],
    )
}

/// SysML 8.3.21.8 validateRequirementDefinitionOnlyOneSubject:
/// `featureMembership->selectByKind(SubjectMembership)->size() <= 1`.
pub fn validate_requirement_definition_only_one_subject(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    at_most_one(
        db,
        project,
        x,
        M::RequirementDefinition,
        M::SubjectMembership,
    )
}

/// SysML 8.3.21.8 validateRequirementDefinitionSubjectParameterPosition: `input->notEmpty() and
/// input->first() = subjectParameter`.
pub fn validate_requirement_definition_subject_parameter_position(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    subject_first(db, project, x, M::RequirementDefinition)
}

/// SysML 8.3.21.9 validateRequirementUsageOnlyOneSubject:
/// `featureMembership->selectByKind(SubjectMembership)->size() <= 1`.
pub fn validate_requirement_usage_only_one_subject(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    at_most_one(db, project, x, M::RequirementUsage, M::SubjectMembership)
}

/// SysML 8.3.21.9 validateRequirementUsageSubjectParameterPosition: `input->notEmpty() and
/// input->first() = subjectParameter`.
pub fn validate_requirement_usage_subject_parameter_position(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    subject_first(db, project, x, M::RequirementUsage)
}

/// SysML 8.3.21.10 validateSatisfyRequirementUsageReference: `referencedFeatureTarget() <> null
/// implies referencedFeatureTarget().oclIsKindOf(RequirementUsage)`.
pub fn validate_satisfy_requirement_usage_reference(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    references_a(
        db,
        project,
        x,
        M::SatisfyRequirementUsage,
        M::RequirementUsage,
    )
}

/// SysML 8.3.21.11 validateSubjectMembershipOwningType: the `owningType` is a
/// RequirementDefinition, RequirementUsage, CaseDefinition or CaseUsage. The OCL tests
/// `oclIsType`, which no subtype satisfies, and names a `RequiremenCaseRequirementDefinition`; it
/// is read with `oclIsKindOf` and RequirementUsage, as the ActorMembership constraint names them
/// (ADR 0028).
pub fn validate_subject_membership_owning_type(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    membership_owned_by(
        db,
        project,
        x,
        M::SubjectMembership,
        &[
            M::RequirementDefinition,
            M::RequirementUsage,
            M::CaseDefinition,
            M::CaseUsage,
        ],
    )
}

/// SysML 8.3.21.12 validateStakeholderMembershipOwningType: the `owningType` is a
/// RequirementUsage or RequirementDefinition.
pub fn validate_stakeholder_membership_owning_type(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    membership_owned_by(
        db,
        project,
        x,
        M::StakeholderMembership,
        &[M::RequirementUsage, M::RequirementDefinition],
    )
}

// ---- Cases (SysML 8.3.22) ----

/// SysML 8.3.22.2 validateCaseDefinitionOnlyOneObjective:
/// `featureMembership->selectByKind(ObjectiveMembership)->size() <= 1`.
pub fn validate_case_definition_only_one_objective(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    at_most_one(db, project, x, M::CaseDefinition, M::ObjectiveMembership)
}

/// SysML 8.3.22.2 validateCaseDefinitionOnlyOneSubject:
/// `featureMembership->selectByKind(SubjectMembership)->size() <= 1`.
pub fn validate_case_definition_only_one_subject(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    at_most_one(db, project, x, M::CaseDefinition, M::SubjectMembership)
}

/// SysML 8.3.22.2 validateCaseDefinitionSubjectParameterPosition: `input->notEmpty() and
/// input->first() = subjectParameter`.
pub fn validate_case_definition_subject_parameter_position(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    subject_first(db, project, x, M::CaseDefinition)
}

/// SysML 8.3.22.3 validateCaseUsageOnlyOneObjective:
/// `featureMembership->selectByKind(ObjectiveMembership)->size() <= 1`.
pub fn validate_case_usage_only_one_objective(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    at_most_one(db, project, x, M::CaseUsage, M::ObjectiveMembership)
}

/// SysML 8.3.22.3 validateCaseUsageOnlyOneSubject:
/// `featureMembership->selectByKind(SubjectMembership)->size() <= 1`.
pub fn validate_case_usage_only_one_subject(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    at_most_one(db, project, x, M::CaseUsage, M::SubjectMembership)
}

/// SysML 8.3.22.3 validateCaseUsageSubjectParameterPosition: `input->notEmpty() and
/// input->first() = subjectParameter`.
pub fn validate_case_usage_subject_parameter_position(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    subject_first(db, project, x, M::CaseUsage)
}

/// SysML 8.3.22.4 validateObjectiveMembershipIsComposite: `ownedObjectiveRequirement.isComposite`.
pub fn validate_objective_membership_is_composite(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    member_composite(db, project, x, M::ObjectiveMembership)
}

/// SysML 8.3.22.4 validateObjectiveMembershipOwningType: the `owningType` is a CaseDefinition
/// or CaseUsage. The OCL tests `oclIsType`, which would reject the objective of every analysis,
/// verification or use case, `VerificationCases::VerificationCase::obj` among them; it is read
/// with `oclIsKindOf` (ADR 0028).
pub fn validate_objective_membership_owning_type(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    membership_owned_by(
        db,
        project,
        x,
        M::ObjectiveMembership,
        &[M::CaseDefinition, M::CaseUsage],
    )
}

// ---- Verification cases (SysML 8.3.24) ----

/// SysML 8.3.24.2 validateRequirementVerificationMembershipKind: `kind =
/// RequirementConstraintKind::requirement`.
pub fn validate_requirement_verification_membership_kind(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    requirement_kind(db, project, x, M::RequirementVerificationMembership)
}

/// SysML 8.3.24.2 validateRequirementVerificationMembershipOwningType: the `owningType` is a
/// RequirementUsage owned through an ObjectiveMembership.
pub fn validate_requirement_verification_membership_owning_type(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::RequirementVerificationMembership)
        || d::membership_owning_type(db, project, x).is_some_and(|t| {
            is(db, project, t, M::RequirementUsage)
                && d::owning_membership(db, project, t)
                    .is_some_and(|r| is(db, project, r, M::ObjectiveMembership))
        })
}

// ---- Use cases (SysML 8.3.25) ----

/// SysML 8.3.25.2 validateIncludeUseCaseUsageReference: `referencedFeatureTarget() <> null
/// implies referencedFeatureTarget().oclIsKindOf(UseCaseUsage)`.
pub fn validate_include_use_case_usage_reference(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    references_a(db, project, x, M::IncludeUseCaseUsage, M::UseCaseUsage)
}

// ---- Views and viewpoints (SysML 8.3.26) ----

/// SysML 8.3.26.2 validateExposeIsImportAll: `isImportAll`.
pub fn validate_expose_is_import_all(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::Expose) || flag(db, project, x, Attr::IsImportAll)
}

/// SysML 8.3.26.2 validateExposeOwningNamespace: `importOwningNamespace.oclIsType(ViewUsage)`.
pub fn validate_expose_owning_namespace(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    !is(db, project, x, M::Expose)
        || crate::view(db, project, x.file)
            .owning_related_element(x.ix())
            .is_some_and(|ns| {
                let ns = Global {
                    file: x.file,
                    index: ns.index() as u32,
                };
                metaclass(db, project, ns) == M::ViewUsage
            })
}

/// SysML 8.3.26.2 validateExposeVisibility: `visibility = VisibilityKind::protected`.
pub fn validate_expose_visibility(db: &dyn salsa::Database, project: Project, x: Global) -> bool {
    !is(db, project, x, M::Expose)
        || crate::view(db, project, x.file).visibility(x.ix()) == crate::Visibility::Protected
}

/// SysML 8.3.26.7 validateViewDefinitionOnlyOneViewRendering:
/// `featureMembership->selectByKind(ViewRenderingMembership)->size() <= 1`.
pub fn validate_view_definition_only_one_view_rendering(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    at_most_one(
        db,
        project,
        x,
        M::ViewDefinition,
        M::ViewRenderingMembership,
    )
}

/// SysML 8.3.26.10 validateViewRenderingMembershipOwningType: the `owningType` is a
/// ViewDefinition or ViewUsage.
pub fn validate_view_rendering_membership_owning_type(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    membership_owned_by(
        db,
        project,
        x,
        M::ViewRenderingMembership,
        &[M::ViewDefinition, M::ViewUsage],
    )
}

/// SysML 8.3.26.11 validateViewUsageOnlyOneViewRendering:
/// `featureMembership->selectByKind(ViewRenderingMembership)->size() <= 1`.
pub fn validate_view_usage_only_one_view_rendering(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> bool {
    at_most_one(db, project, x, M::ViewUsage, M::ViewRenderingMembership)
}
