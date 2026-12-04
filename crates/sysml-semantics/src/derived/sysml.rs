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

// ---- actions and states (SysML 8.3.17, 8.3.18) ----

/// The element a relationship owns (`ownedRelatedElement->first()`).
fn owned_related(db: &dyn salsa::Database, project: Project, r: Global) -> Option<Global> {
    view(db, project, r.file)
        .owned_related_elements(r.ix())
        .first()
        .map(|e| super::at(r.file, *e))
}

/// The stored `kind` of a StateSubactionMembership, TransitionFeatureMembership or
/// TriggerInvocationExpression.
pub fn kind(db: &dyn salsa::Database, project: Project, x: Global) -> Option<&'static str> {
    match view(db, project, x.file).values(x.ix(), Attr::Kind).next() {
        Some(Value::Enumeration(k)) => Some(k),
        _ => None,
    }
}

/// SysML 8.3.17.4 `isSubactionUsage()`; see `implied::is_subaction_usage`.
pub fn is_subaction_usage(db: &dyn salsa::Database, _project: Project, u: Global) -> bool {
    crate::implied::is_subaction_usage(db, u)
}

/// SysML 8.3.18.6 `isSubstateUsage(isParallel)`; see `implied::is_substate_usage`.
pub fn is_substate_usage(
    db: &dyn salsa::Database,
    _project: Project,
    u: Global,
    parallel: bool,
) -> bool {
    crate::implied::is_substate_usage(db, u, parallel)
}

/// SysML 8.3.17.2 `isTriggerAction()`; see `implied::is_trigger_action`.
pub fn is_trigger_action(db: &dyn salsa::Database, _project: Project, u: Global) -> bool {
    crate::implied::is_trigger_action(db, u)
}

/// SysML 8.3.17.4 `inputParameters()`: `input->select(f | f.owner = self)`.
pub fn input_parameters(db: &dyn salsa::Database, project: Project, u: Global) -> Vec<Global> {
    super::input(db, project, u)
        .into_iter()
        .filter(|f| super::owner(db, project, *f) == Some(u))
        .collect()
}

/// SysML 8.3.17.4 `inputParameter(i)`: the i-th (from 1) owned input parameter, if any.
pub fn input_parameter(
    db: &dyn salsa::Database,
    project: Project,
    u: Global,
    i: usize,
) -> Option<Global> {
    input_parameters(db, project, u)
        .get(i.checked_sub(1)?)
        .copied()
}

/// SysML 8.3.17.4 `argument(i)`: the value of the FeatureValue of the i-th owned input parameter.
pub fn action_argument(
    db: &dyn salsa::Database,
    project: Project,
    u: Global,
    i: usize,
) -> Option<Global> {
    let p = input_parameter(db, project, u, i)?;
    super::owned_membership(db, project, p)
        .into_iter()
        .find(|m| is(db, project, *m, M::FeatureValue))
        .and_then(|m| owned_related(db, project, m))
}

/// `parameter` of a Behavior or Step (KerML 8.3.4.6.2, 8.3.4.6.3): its directed features.
pub fn parameter(db: &dyn salsa::Database, project: Project, u: Global) -> Vec<Global> {
    super::directed_feature(db, project, u)
}

/// SysML 8.3.17.2 deriveAcceptActionUsagePayloadParameter: `parameter->first()`.
pub fn payload_parameter(db: &dyn salsa::Database, project: Project, u: Global) -> Option<Global> {
    parameter(db, project, u).first().copied()
}

/// SysML 8.3.17.2 deriveAcceptActionUsagePayloadArgument: `argument(1)`.
pub fn payload_argument(db: &dyn salsa::Database, project: Project, u: Global) -> Option<Global> {
    action_argument(db, project, u, 1)
}

/// SysML 8.3.17.5 deriveAssignmentActionUsageReferent; see `implied::assignment_referent`.
pub fn referent_of_assignment(
    db: &dyn salsa::Database,
    project: Project,
    a: Global,
) -> Option<Global> {
    crate::implied::assignment_referent(db, project, a)
}

/// SysML 8.3.17.9 deriveForLoopActionUsageLoopVariable: the first owned feature, if it is a
/// ReferenceUsage.
pub fn loop_variable(db: &dyn salsa::Database, project: Project, f: Global) -> Option<Global> {
    owned_feature(db, project, f)
        .first()
        .copied()
        .filter(|v| is(db, project, *v, M::ReferenceUsage))
}

/// SysML 8.3.17.10 deriveIfActionUsageElseAction: the third input parameter, if an ActionUsage.
pub fn else_action(db: &dyn salsa::Database, project: Project, u: Global) -> Option<Global> {
    input_parameter(db, project, u, 3).filter(|p| is(db, project, *p, M::ActionUsage))
}

/// The features a transition usage owns through TransitionFeatureMemberships of `k`
/// (deriveTransitionUsageTriggerAction, …GuardExpression, …EffectAction).
fn transition_features(
    db: &dyn salsa::Database,
    project: Project,
    t: Global,
    k: &str,
) -> Vec<Global> {
    super::owned_feature_membership(db, project, t)
        .into_iter()
        .filter(|m| {
            is(db, project, *m, M::TransitionFeatureMembership) && kind(db, project, *m) == Some(k)
        })
        .filter_map(|m| owned_related(db, project, m))
        .collect()
}

/// SysML 8.3.18.9 deriveTransitionUsageTriggerAction: the trigger features that are
/// AcceptActionUsages.
pub fn trigger_action(db: &dyn salsa::Database, project: Project, t: Global) -> Vec<Global> {
    transition_features(db, project, t, "trigger")
        .into_iter()
        .filter(|f| is(db, project, *f, M::AcceptActionUsage))
        .collect()
}

/// SysML 8.3.18.9 deriveTransitionUsageGuardExpression: the guard features that are Expressions.
/// The OCL selects the trigger memberships; read with the guard ones, as the description says
/// (ADR 0028).
pub fn guard_expression(db: &dyn salsa::Database, project: Project, t: Global) -> Vec<Global> {
    transition_features(db, project, t, "guard")
        .into_iter()
        .filter(|f| is(db, project, *f, M::Expression))
        .collect()
}

/// SysML 8.3.18.9 deriveTransitionUsageEffectAction: the effect features that are ActionUsages.
/// (The OCL, labelled deriveTransitionUsageEffectAction, repeats triggerAction's; read as its
/// description says; ADR 0028.)
pub fn effect_action(db: &dyn salsa::Database, project: Project, t: Global) -> Vec<Global> {
    transition_features(db, project, t, "effect")
        .into_iter()
        .filter(|f| is(db, project, *f, M::ActionUsage))
        .collect()
}

/// SysML 8.3.18.9 deriveTransitionUsageSuccession: `ownedMember->selectByKind(Succession)->at(1)`.
pub fn succession(db: &dyn salsa::Database, project: Project, t: Global) -> Option<Global> {
    owned_member(db, project, t)
        .into_iter()
        .find(|m| is(db, project, *m, M::Succession))
}

/// SysML 8.3.18.9 deriveTransitionUsageSource; see `implied::transition_source`.
pub fn transition_source(db: &dyn salsa::Database, project: Project, t: Global) -> Option<Global> {
    crate::implied::transition_source(db, project, t)
}

/// SysML 8.3.18.9 deriveTransitionUsageTarget: the featureTarget of the first targetFeature of
/// the succession, if it is an ActionUsage.
pub fn transition_target(db: &dyn salsa::Database, project: Project, t: Global) -> Option<Global> {
    let s = succession(db, project, t)?;
    let f = *super::target_feature(db, project, s).first()?;
    Some(super::feature_target(db, project, f)).filter(|a| is(db, project, *a, M::ActionUsage))
}

/// SysML 8.3.18.9 `triggerPayloadParameter()`: the payloadParameter of the first triggerAction.
pub fn trigger_payload_parameter(
    db: &dyn salsa::Database,
    project: Project,
    t: Global,
) -> Option<Global> {
    let a = *trigger_action(db, project, t).first()?;
    payload_parameter(db, project, a)
}

/// The transition usages of the namespace an action usage is in: the owned features of its
/// owning type that are TransitionUsages (not those nested in its other actions). The
/// opposite ends `incomingTransition` and `outgoingTransition` (SysML 8.3.18.9) have no
/// derivation; a transition between two actions is written beside them (ADR 0028).
fn sibling_transitions(db: &dyn salsa::Database, project: Project, a: Global) -> Vec<Global> {
    let Some(t) = super::owning_type(db, project, a) else {
        return Vec::new();
    };
    owned_feature(db, project, t)
        .into_iter()
        .filter(|f| is(db, project, *f, M::TransitionUsage))
        .collect()
}

/// SysML 8.3.18.9 `incomingTransition`, the opposite of TransitionUsage::target: the transitions
/// beside the action whose target it is.
pub fn incoming_transition(db: &dyn salsa::Database, project: Project, a: Global) -> Vec<Global> {
    sibling_transitions(db, project, a)
        .into_iter()
        .filter(|t| transition_target(db, project, *t) == Some(a))
        .collect()
}

/// SysML 8.3.18.9 `outgoingTransition`, the opposite of TransitionUsage::source: the transitions
/// beside the action whose source it is.
pub fn outgoing_transition(db: &dyn salsa::Database, project: Project, a: Global) -> Vec<Global> {
    sibling_transitions(db, project, a)
        .into_iter()
        .filter(|t| transition_source(db, project, *t) == Some(a))
        .collect()
}

/// The successions beside a feature: those its owning type owns, and the successions of the
/// transitions it owns. The opposite ends `sourceConnector` and `targetConnector` (KerML 8.3.4.5)
/// have no derivation; a succession of a control node is written beside it (ADR 0028).
fn sibling_successions(db: &dyn salsa::Database, project: Project, x: Global) -> Vec<Global> {
    let Some(t) = super::owning_type(db, project, x) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for m in owned_member(db, project, t) {
        if is(db, project, m, M::Succession) {
            out.push(m);
        } else if is(db, project, m, M::TransitionUsage) {
            out.extend(succession(db, project, m));
        }
    }
    out
}

/// KerML 8.3.4.5 `sourceConnector` (the opposite of Connector::sourceFeature) among successions:
/// the successions beside the feature whose source's featureTarget it is.
pub fn source_successions(db: &dyn salsa::Database, project: Project, x: Global) -> Vec<Global> {
    sibling_successions(db, project, x)
        .into_iter()
        .filter(|s| {
            super::source_feature(db, project, *s)
                .is_some_and(|f| super::feature_target(db, project, f) == x)
        })
        .collect()
}

/// KerML 8.3.4.5 `targetConnector` (the opposite of Connector::targetFeature) among successions.
pub fn target_successions(db: &dyn salsa::Database, project: Project, x: Global) -> Vec<Global> {
    sibling_successions(db, project, x)
        .into_iter()
        .filter(|s| {
            super::target_feature(db, project, *s)
                .into_iter()
                .any(|f| super::feature_target(db, project, f) == x)
        })
        .collect()
}

/// SysML 8.3.17.6 `ControlNode::multiplicityHasBounds(mult, lower, upper)`: the multiplicity is a
/// MultiplicityRange with these bounds, or one of its supertypes is.
pub fn multiplicity_has_bounds(
    db: &dyn salsa::Database,
    project: Project,
    mult: Option<Global>,
    lower: super::Natural,
    upper: super::Natural,
) -> bool {
    let Some(m) = mult else {
        return false;
    };
    let bounded = |r: Global| {
        is(db, project, r, M::MultiplicityRange) && super::has_bounds(db, project, r, lower, upper)
    };
    bounded(m)
        || super::all_supertypes(db, project, m)
            .iter()
            .any(|s| bounded(*s))
}

/// `memberElement` of a membership (KerML 8.3.2.4.5): written, or its owned member element.
pub fn membership_member_element(
    db: &dyn salsa::Database,
    project: Project,
    m: Global,
) -> Option<Global> {
    super::membership_element(db, project, m)
}

/// `owningType` of a FeatureMembership (KerML 8.3.3.1.6, which subsets
/// `membershipOwningNamespace`): the type that owns the membership.
pub fn membership_owning_type(
    db: &dyn salsa::Database,
    project: Project,
    m: Global,
) -> Option<Global> {
    view(db, project, m.file)
        .owning_related_element(m.ix())
        .map(|t| super::at(m.file, t))
        .filter(|t| is(db, project, *t, M::Type))
}

/// The owned member features of the memberships among `featureMembership` (owned and inherited)
/// that are of metaclass `kind`.
fn feature_members_through(
    db: &dyn salsa::Database,
    project: Project,
    t: Global,
    kind: M,
) -> Vec<Global> {
    super::feature_membership(db, project, t)
        .into_iter()
        .filter(|r| is(db, project, *r, kind))
        .filter_map(|r| super::membership_element(db, project, r))
        .collect()
}

/// The memberships among `featureMembership` (owned and inherited) of metaclass `kind`.
pub fn feature_memberships_of(
    db: &dyn salsa::Database,
    project: Project,
    t: Global,
    kind: M,
) -> Vec<Global> {
    super::feature_membership(db, project, t)
        .into_iter()
        .filter(|r| is(db, project, *r, kind))
        .collect()
}

/// SysML 8.3.21.8, 8.3.21.9, 8.3.22.2, 8.3.22.3 `subjectParameter`:
/// `featureMembership->selectByKind(SubjectMembership).ownedSubjectParameter->first()`.
pub fn subject_parameter(db: &dyn salsa::Database, project: Project, t: Global) -> Option<Global> {
    feature_members_through(db, project, t, M::SubjectMembership)
        .first()
        .copied()
}

/// SysML 8.3.22.2, 8.3.22.3 `objectiveRequirement`:
/// `featureMembership->selectByKind(ObjectiveMembership).ownedObjectiveRequirement->first()`.
pub fn objective_requirement(
    db: &dyn salsa::Database,
    project: Project,
    t: Global,
) -> Option<Global> {
    feature_members_through(db, project, t, M::ObjectiveMembership)
        .first()
        .copied()
}
