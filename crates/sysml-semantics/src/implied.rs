// SPDX-License-Identifier: Apache-2.0
//! The implied specializations and redefinitions that name resolution needs (KerML 8.4.2, with
//! the constraints of Tables 8–11 in 8.4.3.1 and 8.4.4.1), as queries (ADR 0019, ADR 0020).
//!
//! A type's general types are its owned specializations' and these implied ones, so inheritance
//! (KerML 8.3.3.1.10) sees `Base::things`, `Performances::Performance` and the other library
//! types the semantic constraints require, and the positional redefinitions of ends, parameters
//! and results. They are computed, not added to the fragments: the overlay of each file
//! (`materialize.rs`, ADR 0022) materializes them from these queries.

use sysml_model::{Attr, ElementIx, Graph, Metaclass as M};

use crate::resolve::{
    generals, global_namespace, member_element, owned_generals, owned_memberships, resolve_end,
    structure, Global, Project, SourceFile,
};

/// An implied relationship of a type: its kind and its general (or redefined) type.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Implied {
    /// Subclassification, FeatureTyping, Subsetting, Specialization or Redefinition.
    pub kind: M,
    /// The target or, for a chain, its last feature, which is what the type inherits from
    /// (KerML 8.3.3.3.4 `featureTarget`).
    pub general: Global,
    /// For a target that is a feature chain `chain.general`, which the overlay builds: its first
    /// feature (`checkFeatureChainExpressionResultSpecialization`).
    pub chain: Option<Global>,
}

fn ix(i: u32) -> ElementIx {
    ElementIx::from_index(i as usize)
}

fn at(file: SourceFile, e: ElementIx) -> Global {
    Global {
        file,
        index: e.index() as u32,
    }
}

/// A library element by its qualified name (KerML 8.4.2 `specializesFromLibrary`, which resolves
/// it globally): the first segment in the global namespace, then each further one among the owned
/// memberships of the element before, which is where the library declares every element the
/// constraints name. Every root namespace with the first segment's name is tried, in order, so a
/// user package of the same name, such as `Links`, does not hide the library's (ADR 0020).
/// `None` when the library is not part of the project.
#[salsa::tracked(cycle_initial = no_library, cycle_fn = settle_global)]
pub fn library(db: &dyn salsa::Database, project: Project, name: &'static str) -> Option<Global> {
    let segments: Vec<&str> = name.split("::").collect();
    qualified(db, project, &segments)
}

fn qualified(db: &dyn salsa::Database, project: Project, segments: &[&str]) -> Option<Global> {
    let (first, rest) = segments.split_first()?;
    global_namespace(db, project)
        .iter()
        .filter(|e| e.named(first))
        .find_map(|root| {
            let mut entry = root.clone();
            for s in rest {
                let ns = member_element(db, project, &entry)?;
                entry = owned_memberships(db, project, ns.file, ns.index)
                    .iter()
                    .find(|e| e.named(s))?
                    .clone();
            }
            member_element(db, project, &entry)
        })
}

/// A feature of the libraries named by a qualified name whose later segments may name inherited
/// members, as `Actions::TransitionAction::guard` (inherited from
/// `TransitionPerformances::TransitionPerformance`) and `Actions::AssignmentAction::target::
/// startingAt` do (KerML 8.2.3.5.1: the visible members of a type include its inherited ones).
#[salsa::tracked(cycle_initial = no_library, cycle_fn = settle_global)]
pub fn library_inherited(
    db: &dyn salsa::Database,
    project: Project,
    name: &'static str,
) -> Option<Global> {
    let segments: Vec<&str> = name.split("::").collect();
    let (first, rest) = segments.split_first()?;
    global_namespace(db, project)
        .iter()
        .filter(|e| e.named(first))
        .find_map(|root| {
            let mut entry = root.clone();
            for s in rest {
                let ns = member_element(db, project, &entry)?;
                let owned = owned_memberships(db, project, ns.file, ns.index);
                entry = match owned.iter().find(|e| e.named(s)) {
                    Some(e) => e.clone(),
                    None => {
                        crate::resolve::inherited_memberships(db, project, ns.file, ns.index, false)
                            .iter()
                            .filter(|e| !e.hidden)
                            .find(|e| e.named(s))?
                            .clone()
                    }
                };
            }
            member_element(db, project, &entry)
        })
}

settle!(settle_global, Option<Global>, (Project, &'static str));
settle!(settle_globals, Vec<Global>, (Project, SourceFile, u32));
settle!(settle_result, Option<Global>, (Project, SourceFile, u32));
settle!(settle_operator, Option<Global>, (Project, String));
settle!(settle_implied, Vec<Implied>, (Project, SourceFile, u32));

fn no_library(
    _db: &dyn salsa::Database,
    _id: salsa::Id,
    _project: Project,
    _name: &'static str,
) -> Option<Global> {
    None
}

/// The specializations of the SysML usage `x` that the specialization constraints of SysML 8.3
/// require (SysML 8.4.1 Table 32), most specific first, as candidates for `implied_generals`.
fn sysml_usage_generals(
    db: &dyn salsa::Database,
    project: Project,
    file: SourceFile,
    x: ElementIx,
    push: &dyn Fn(M, Option<Global>),
) {
    let l = structure(db, file);
    let g = l.graph();
    let m = g.metaclass(x);
    if !m.specializes(M::Usage) {
        return;
    }
    let lib = |n: &'static str| *library(db, project, n);
    let subset = M::Subsetting;
    let composite = g.flag(x, Attr::IsComposite);
    let membership = g.owning_relationship(x).map(|r| g.metaclass(r));
    // `owningType.oclIsKindOf(a) or owningType.oclIsKindOf(b)`
    let owner = owning_type(g, x).map(|t| g.metaclass(t));
    let owned_by = |kinds: &[M]| owner.is_some_and(|o| kinds.iter().any(|k| o.specializes(*k)));
    // SysML 8.3.6.4 checkUsageVariationUsageSpecialization and
    // checkUsageVariationDefinitionSpecialization: a variant specializes its variation.
    if membership == Some(M::VariantMembership) {
        if let Some(v) = g
            .owning_relationship(x)
            .and_then(|r| g.owning_related_element(r))
        {
            let vm = g.metaclass(v);
            if vm.specializes(M::Usage) || vm.specializes(M::Definition) {
                let v = at(file, v);
                push(feature_specialization(db, v), Some(v));
            }
        }
    }
    let through = |k: M| membership.is_some_and(|r| r.specializes(k));
    let negated = g.flag(x, Attr::IsNegated);
    // SysML 8.3.23.3 checkAnalysisCaseUsageSubAnalysisCaseSpecialization,
    // checkAnalysisCaseUsageSpecialization; 8.3.24.4
    // checkVerificationCaseUsageSubVerificationCaseSpecialization,
    // checkVerificationCaseUsageSpecialization; 8.3.25.2 checkIncludeUseCaseSpecialization; 8.3.25.4
    // checkUseCaseUsageSubUseCaseSpecialization, checkUseCaseUsageSpecialization; 8.3.22.3
    // checkCaseUsageSubcaseSpecialization, checkCaseUsageSpecialization; 8.3.19.3
    // checkCalculationUsageSubcalculationSpecialization (not only a composite one, as its OCL
    // says), checkCalculationUsageSpecialization
    if m.specializes(M::AnalysisCaseUsage) {
        if composite && owned_by(&[M::AnalysisCaseDefinition, M::AnalysisCaseUsage]) {
            push(subset, lib("AnalysisCases::AnalysisCase::subAnalysisCases"));
        }
        push(subset, lib("AnalysisCases::analysisCases"));
    }
    if m.specializes(M::VerificationCaseUsage) {
        if composite && owned_by(&[M::VerificationCaseDefinition, M::VerificationCaseUsage]) {
            push(
                subset,
                lib("VerificationCases::VerificationCase::subVerificationCases"),
            );
        }
        push(subset, lib("VerificationCases::verificationCases"));
    }
    if m.specializes(M::IncludeUseCaseUsage) && owned_by(&[M::UseCaseDefinition, M::UseCaseUsage]) {
        push(subset, lib("UseCases::UseCase::includedUseCases"));
    }
    if m.specializes(M::UseCaseUsage) {
        if composite && owned_by(&[M::UseCaseDefinition, M::UseCaseUsage]) {
            push(subset, lib("UseCases::UseCase::subUseCases"));
        }
        push(subset, lib("UseCases::useCases"));
    }
    if m.specializes(M::CaseUsage) {
        if composite && owned_by(&[M::CaseDefinition, M::CaseUsage]) {
            push(subset, lib("Cases::Case::subcases"));
        }
        push(subset, lib("Cases::cases"));
    }
    if m.specializes(M::CalculationUsage) {
        if owned_by(&[M::CalculationDefinition, M::CalculationUsage]) {
            push(subset, lib("Calculations::Calculation::subcalculations"));
        }
        push(subset, lib("Calculations::calculations"));
    }
    // SysML 8.3.26.9 checkViewpointUsageViewpointSatisfactionSpecialization,
    // checkViewpointUsageSpecialization (`Views::viewpoints`, read as the library's
    // `viewpointChecks`, as 8.4.22.4 names it; ADR 0028)
    if m.specializes(M::ViewpointUsage) {
        if composite && owned_by(&[M::ViewDefinition, M::ViewUsage]) {
            push(subset, lib("Views::View::viewpointSatisfactions"));
        }
        push(subset, lib("Views::viewpointChecks"));
    }
    // SysML 8.3.21.4 checkConcernUsageFramedConcernSpecialization, checkConcernUsageSpecialization
    if m.specializes(M::ConcernUsage) {
        if through(M::FramedConcernMembership) {
            push(subset, lib("Requirements::RequirementCheck::concerns"));
        }
        push(subset, lib("Requirements::concernChecks"));
    }
    // SysML 8.3.21.10 checkSatisfyRequirementUsageSpecialization
    if m.specializes(M::SatisfyRequirementUsage) {
        if negated {
            push(subset, lib("Requirements::notSatisfiedRequirementChecks"));
        } else {
            push(subset, lib("Requirements::satisfiedRequirementChecks"));
        }
    }
    // SysML 8.3.21.9 checkRequirementUsageRequirementVerificationSpecialization,
    // checkRequirementUsageSubrequirementSpecialization, checkRequirementUsageSpecialization
    if m.specializes(M::RequirementUsage) {
        if through(M::RequirementVerificationMembership) {
            push(
                subset,
                lib("VerificationCases::VerificationCase::obj::requirementVerifications"),
            );
        }
        if composite && owned_by(&[M::RequirementDefinition, M::RequirementUsage]) {
            push(
                subset,
                lib("Requirements::RequirementCheck::subrequirements"),
            );
        }
        push(subset, lib("Requirements::requirementChecks"));
    }
    // SysML 8.3.20.2 checkAssertConstraintUsageSpecialization
    if m.specializes(M::AssertConstraintUsage) {
        if negated {
            push(subset, lib("Constraints::negatedConstraintChecks"));
        } else {
            push(subset, lib("Constraints::assertedConstraintChecks"));
        }
    }
    // SysML 8.3.20.4 checkConstraintUsageRequirementConstraintSpecialization,
    // checkConstraintUsageCheckedConstraintSpecialization (not only a composite one, as its OCL
    // says), checkConstraintUsageSpecialization
    if m.specializes(M::ConstraintUsage) {
        if through(M::RequirementConstraintMembership) {
            let kind = g.owning_relationship(x).and_then(|r| membership_kind(g, r));
            if kind == Some("assumption") {
                push(subset, lib("Requirements::RequirementCheck::assumptions"));
            } else {
                push(subset, lib("Requirements::RequirementCheck::constraints"));
            }
        }
        if owned_by(&[M::ItemDefinition, M::ItemUsage]) {
            push(subset, lib("Items::Item::checkedConstraints"));
        }
        push(subset, lib("Constraints::constraintChecks"));
    }
    // SysML 8.3.26.11 checkViewUsageSubviewSpecialization, checkViewUsageSpecialization; 8.3.26.6
    // checkRenderingUsageSubrenderingSpecialization, checkRenderingUsageSpecialization (neither
    // only a composite one, as their OCL says)
    if m.specializes(M::ViewUsage) {
        if owned_by(&[M::ViewDefinition, M::ViewUsage]) {
            push(subset, lib("Views::View::subviews"));
        }
        push(subset, lib("Views::views"));
    }
    if m.specializes(M::RenderingUsage) {
        if owned_by(&[M::RenderingDefinition, M::RenderingUsage]) {
            push(subset, lib("Views::Rendering::subrenderings"));
        }
        push(subset, lib("Views::renderings"));
    }
    // SysML 8.3.27.3 checkMetadataUsageSpecialization
    if m.specializes(M::MetadataUsage) {
        push(subset, lib("Metadata::metadataItems"));
    }
    if m.specializes(M::ActionUsage) {
        action_usage_generals(db, project, file, x, push);
    }
    // SysML 8.3.16.4 checkSuccessionFlowUsageSpecialization, 8.3.16.3
    // checkFlowUsageFlowSpecialization (`ownedEndFeatures` read as the FlowEnds, as for KerML's
    // flows; ADR 0028), checkFlowUsageSpecialization
    if m.specializes(M::SuccessionFlowUsage) {
        push(subset, lib("Flows::successionFlows"));
    }
    if m.specializes(M::FlowUsage) {
        if owned_features(g, x)
            .any(|f| g.flag(f, Attr::IsEnd) && g.metaclass(f).specializes(M::FlowEnd))
        {
            push(subset, lib("Flows::flows"));
        }
        push(subset, lib("Flows::messages"));
    }
    // SysML 8.3.15.3 checkAllocationUsageSpecialization, 8.3.14.3
    // checkInterfaceUsageBinarySpecialization, checkInterfaceUsageSpecialization, 8.3.13.4
    // checkConnectionUsageBinarySpecialization, checkConnectionUsageSpecialization: binary is
    // `ownedEndFeature->size() = 2`.
    let owned_binary = || {
        owned_features(g, x)
            .filter(|f| g.flag(*f, Attr::IsEnd))
            .count()
            == 2
    };
    if m.specializes(M::AllocationUsage) {
        push(subset, lib("Allocations::allocations"));
    }
    if m.specializes(M::InterfaceUsage) {
        if owned_binary() {
            push(subset, lib("Interfaces::binaryInterfaces"));
        }
        push(subset, lib("Interfaces::interfaces"));
    }
    if m.specializes(M::ConnectionUsage) {
        if owned_binary() {
            push(subset, lib("Connections::binaryConnections"));
        }
        push(subset, lib("Connections::connections"));
    }
    // SysML 8.3.12.6 checkPortUsageSubportSpecialization, checkPortUsageOwnedPortSpecialization,
    // checkPortUsageSpecialization
    if m.specializes(M::PortUsage) {
        if composite && owned_by(&[M::PortDefinition, M::PortUsage]) {
            push(subset, lib("Ports::Port::subports"));
        }
        if owned_by(&[M::PartDefinition, M::PartUsage]) {
            push(subset, lib("Parts::Part::ownedPorts"));
        }
        push(subset, lib("Ports::ports"));
    }
    // SysML 8.3.11.3 checkPartUsageActorSpecialization, checkPartUsageStakeholderSpecialization,
    // checkPartUsageSubpartSpecialization, checkPartUsageSpecialization
    if m.specializes(M::PartUsage) {
        if membership == Some(M::ActorMembership) {
            if owned_by(&[M::RequirementDefinition, M::RequirementUsage]) {
                push(subset, lib("Requirements::RequirementCheck::actors"));
            } else {
                push(subset, lib("Cases::Case::actors"));
            }
        }
        if membership == Some(M::StakeholderMembership) {
            push(subset, lib("Requirements::RequirementCheck::stakeholders"));
        }
        if composite && owned_by(&[M::ItemDefinition, M::ItemUsage]) {
            push(subset, lib("Items::Item::subparts"));
        }
        push(subset, lib("Parts::parts"));
    }
    // SysML 8.3.10.3 checkItemUsageSubitemSpecialization (`Items::Item::subitems`, as Table 32
    // and the library name it; ADR 0028), checkItemUsageSpecialization
    if m.specializes(M::ItemUsage) {
        if composite && owned_by(&[M::ItemDefinition, M::ItemUsage]) {
            push(subset, lib("Items::Item::subitems"));
        }
        push(subset, lib("Items::items"));
    }
    // SysML 8.3.9.2 checkEventOccurrenceUsageSpecialization
    if m.specializes(M::EventOccurrenceUsage)
        && owned_by(&[M::OccurrenceDefinition, M::OccurrenceUsage])
    {
        push(
            subset,
            lib("Occurrences::Occurrence::timeEnclosedOccurrences"),
        );
    }
    // SysML 8.3.9.4 checkOccurrenceUsageSnapshotSpecialization,
    // checkOccurrenceUsageTimeSliceSpecialization, checkOccurrenceUsageSuboccurrenceSpecialization,
    // checkOccurrenceUsageSpecialization
    if m.specializes(M::OccurrenceUsage) {
        match g.values(x, Attr::PortionKind).next() {
            Some(sysml_model::Value::Enumeration("snapshot")) => {
                push(subset, lib("Occurrences::Occurrence::snapshots"));
            }
            Some(sysml_model::Value::Enumeration("timeslice")) => {
                push(subset, lib("Occurrences::Occurrence::timeSlices"));
            }
            _ => {}
        }
        if composite
            && owning_type(g, x).is_some_and(|t| {
                owner_of_kind(db, project, at(file, t), M::Class)
                    || g.metaclass(t).specializes(M::OccurrenceUsage)
            })
        {
            push(subset, lib("Occurrences::Occurrence::suboccurrences"));
        }
        push(subset, lib("Occurrences::occurrences"));
    }
    // SysML 8.3.7.3 checkAttributeUsageSpecialization
    if m.specializes(M::AttributeUsage) {
        push(subset, lib("Base::dataValues"));
    }
}

/// The specializations of the action usage `x` that the specialization constraints of SysML
/// 8.3.17 and 8.3.18 require (SysML 8.4.1 Table 32), most specific first.
fn action_usage_generals(
    db: &dyn salsa::Database,
    project: Project,
    file: SourceFile,
    x: ElementIx,
    push: &dyn Fn(M, Option<Global>),
) {
    let l = structure(db, file);
    let g = l.graph();
    let m = g.metaclass(x);
    let here = at(file, x);
    let lib = |n: &'static str| *library(db, project, n);
    let subset = M::Subsetting;
    let composite = g.flag(x, Attr::IsComposite);
    let owner = owning_type(g, x).map(|t| g.metaclass(t));
    let owned_by = |kinds: &[M]| owner.is_some_and(|o| kinds.iter().any(|k| o.specializes(*k)));
    let part_owned = owned_by(&[M::PartDefinition, M::PartUsage]);
    let subaction = is_subaction_usage(db, here);
    // SysML 8.3.18.9 checkTransitionUsageStateSpecialization, checkTransitionUsageActionSpecialization,
    // checkTransitionUsageSpecialization
    if m.specializes(M::TransitionUsage) {
        let source = transition_source(db, project, here).map(|s| metaclass(db, s));
        let from_state = source.is_some_and(|s| s.specializes(M::StateUsage));
        if composite && owned_by(&[M::StateDefinition, M::StateUsage]) && from_state {
            push(subset, lib("States::StateAction::stateTransitions"));
        }
        if composite
            && owned_by(&[M::ActionDefinition, M::ActionUsage])
            && source.is_some()
            && !from_state
        {
            push(subset, lib("Actions::Action::decisionTransitions"));
        }
        push(subset, lib("Actions::transitionActions"));
    }
    // SysML 8.3.17.2 checkAcceptActionUsageTriggerActionSpecialization,
    // checkAcceptActionUsageSubactionSpecialization, checkAcceptActionUsageSpecialization; and
    // 8.3.18.9 checkTransitionUsageTransitionFeatureSpecialization for a trigger action
    if m.specializes(M::AcceptActionUsage) {
        if is_trigger_action(db, here) {
            push(subset, lib("Actions::TransitionAction::accepter"));
        } else {
            if subaction {
                push(subset, lib("Actions::Action::acceptSubactions"));
            }
            push(subset, lib("Actions::acceptActions"));
        }
    }
    // SysML 8.3.17.15 checkSendActionUsageSubactionSpecialization (whose OCL names
    // `Actions::Action::acceptSubactions`; read as `sendSubactions`, as 8.4.13.5 and Table 32 name
    // it; ADR 0028), checkSendActionUsageSpecialization
    if m.specializes(M::SendActionUsage) {
        if subaction {
            push(subset, lib("Actions::Action::sendSubactions"));
        }
        push(subset, lib("Actions::sendActions"));
    }
    // 8.3.17.5 checkAssignmentActionUsageSubactionSpecialization, checkAssignmentActionUsageSpecialization
    if m.specializes(M::AssignmentActionUsage) {
        if subaction {
            push(subset, lib("Actions::Action::assignments"));
        }
        push(subset, lib("Actions::assignmentActions"));
    }
    // 8.3.17.16 checkTerminateActionUsageSubactionSpecialization, checkTerminateActionUsageSpecialization
    if m.specializes(M::TerminateActionUsage) {
        if subaction {
            push(subset, lib("Actions::Action::terminateSubactions"));
        }
        push(subset, lib("Actions::terminateActions"));
    }
    // 8.3.17.10 checkIfActionUsageSubactionSpecialization, checkIfActionUsageSpecialization (an elseAction is
    // an ActionUsage as the third input parameter, deriveIfActionUsageElseAction)
    if m.specializes(M::IfActionUsage) {
        if subaction {
            push(subset, lib("Actions::Action::ifSubactions"));
        }
        let else_action = input_parameters(g, x)
            .get(2)
            .is_some_and(|p| g.metaclass(*p).specializes(M::ActionUsage));
        if else_action {
            push(subset, lib("Actions::ifThenElseActions"));
        } else {
            push(subset, lib("Actions::ifThenActions"));
        }
    }
    // 8.3.17.19 checkWhileLoopActionUsageSubactionSpecialization, checkWhileLoopActionUsageSpecialization,
    // 8.3.17.9 checkForLoopActionUsageSubactionSpecialization, checkForLoopActionUsageSpecialization
    if m.specializes(M::WhileLoopActionUsage) {
        if subaction {
            push(subset, lib("Actions::Action::whileLoops"));
        }
        push(subset, lib("Actions::whileLoopActions"));
    }
    if m.specializes(M::ForLoopActionUsage) {
        if subaction {
            push(subset, lib("Actions::Action::forLoops"));
        }
        push(subset, lib("Actions::forLoopActions"));
    }
    // 8.3.17.13 checkMergeNodeSpecialization, 8.3.17.7 checkDecisionNodeSpecialization, 8.3.17.11 checkJoinNodeSpecialization
    // (whose OCL names `Actions::Action::join`; read as `joins`, as 8.4.13.4 and Table 32 name it),
    // 8.3.17.8 checkForkNodeSpecialization, 8.3.17.6 checkControlNodeSpecialization (whose OCL names
    // `Action::Action::controls`; read as `Actions::Action::controls`; ADR 0028)
    if m.specializes(M::MergeNode) {
        push(subset, lib("Actions::Action::merges"));
    }
    if m.specializes(M::DecisionNode) {
        push(subset, lib("Actions::Action::decisions"));
    }
    if m.specializes(M::JoinNode) {
        push(subset, lib("Actions::Action::joins"));
    }
    if m.specializes(M::ForkNode) {
        push(subset, lib("Actions::Action::forks"));
    }
    if m.specializes(M::ControlNode) {
        push(subset, lib("Actions::Action::controls"));
    }
    // SysML 8.3.18.2 checkExhibitStateUsageSpecialization, 8.3.17.14 checkPerformActionUsageSpecialization
    if m.specializes(M::ExhibitStateUsage) && part_owned {
        push(subset, lib("Parts::Part::exhibitedStates"));
    }
    if m.specializes(M::PerformActionUsage) && part_owned {
        push(subset, lib("Parts::Part::performedActions"));
    }
    // SysML 8.3.18.6 checkStateUsageExclusiveStateSpecialization,
    // checkStateUsageSubstateSpecialization, checkStateUsageOwnedStateSpecialization,
    // checkStateUsageSpecialization
    if m.specializes(M::StateUsage) {
        if is_substate_usage(db, here, false) {
            push(subset, lib("States::StateAction::exclusiveStates"));
        }
        if is_substate_usage(db, here, true) {
            push(subset, lib("States::StateAction::substates"));
        }
        if composite && part_owned {
            push(subset, lib("Parts::Part::ownedStates"));
        }
        push(subset, lib("States::stateActions"));
    }
    // SysML 8.3.17.4 checkActionUsageOwnedActionSpecialization,
    // checkActionUsageSubactionSpecialization, checkActionUsageSpecialization
    if composite && part_owned {
        push(subset, lib("Parts::Part::ownedActions"));
    }
    if subaction {
        push(subset, lib("Actions::Action::subactions"));
    }
    push(subset, lib("Actions::actions"));
}

/// Every direct or indirect general type of a type (KerML 8.3.3.1.10 `allSupertypes`, without
/// the type itself unless specializations are circular): a fixpoint from the empty set.
#[salsa::tracked(returns(ref), cycle_initial = no_globals, cycle_fn = settle_globals)]
pub fn supertypes(
    db: &dyn salsa::Database,
    project: Project,
    file: SourceFile,
    ty: u32,
) -> Vec<Global> {
    let mut out: Vec<Global> = Vec::new();
    for general in generals(db, project, Global { file, index: ty })
        .iter()
        .copied()
    {
        if !out.contains(&general) {
            out.push(general);
        }
        for s in supertypes(db, project, general.file, general.index) {
            if !out.contains(s) {
                out.push(*s);
            }
        }
    }
    out
}

fn no_globals(
    _db: &dyn salsa::Database,
    _id: salsa::Id,
    _project: Project,
    _file: SourceFile,
    _ty: u32,
) -> Vec<Global> {
    Vec::new()
}

/// `owningType.oclIsKindOf(kind)`, or the owning type is a Feature one of whose `type`s is
/// (KerML 8.3.3.3.4, as in checkFeatureSubobjectSpecialization).
fn owner_of_kind(db: &dyn salsa::Database, project: Project, t: Global, kind: M) -> bool {
    let m = metaclass(db, t);
    m.specializes(kind)
        || (m.specializes(M::Feature)
            && feature_types(db, project, t)
                .iter()
                .any(|x| metaclass(db, *x).specializes(kind)))
}

/// A feature's `type`s (KerML 8.3.3.3.4): the types of its typings, and those of the features it
/// subsets, redefines or chains, directly or indirectly.
pub(crate) fn feature_types(db: &dyn salsa::Database, project: Project, f: Global) -> Vec<Global> {
    feature_types_except(db, project, f, None)
}

/// `type` (KerML 8.3.3.3.4 deriveFeatureType): the feature's types without those that another of
/// them specializes, as the derived property gives them.
pub(crate) fn feature_type(db: &dyn salsa::Database, project: Project, f: Global) -> Vec<Global> {
    let types = feature_types(db, project, f);
    types
        .iter()
        .copied()
        .filter(|t| {
            !types
                .iter()
                .any(|o| o != t && supertypes(db, project, o.file, o.index).contains(t))
        })
        .collect()
}

/// [`feature_types`], without following one feature: an end's owned cross feature, whose own
/// types are the end's (`checkFeatureOwnedCrossFeatureSpecialization`).
fn feature_types_except(
    db: &dyn salsa::Database,
    project: Project,
    f: Global,
    skip: Option<Global>,
) -> Vec<Global> {
    let mut types = Vec::new();
    let mut seen: Vec<Global> = std::iter::once(f).chain(skip).collect();
    let mut stack = vec![f];
    while let Some(x) = stack.pop() {
        for general in generals(db, project, x).iter().copied() {
            let m = metaclass(db, general);
            if m.specializes(M::Feature) {
                if !seen.contains(&general) {
                    seen.push(general);
                    stack.push(general);
                }
            } else if m.specializes(M::Type) && !types.contains(&general) {
                types.push(general);
            }
        }
    }
    types
}

/// `owningType` (KerML 8.3.3.3.4): the type that owns a feature through a FeatureMembership.
pub(crate) fn owning_type(g: &Graph, f: ElementIx) -> Option<ElementIx> {
    let r = g.owning_relationship(f)?;
    if !g.metaclass(r).specializes(M::FeatureMembership) {
        return None;
    }
    g.owning_related_element(r)
        .filter(|t| g.metaclass(*t).specializes(M::Type))
}

/// `ownedFeature` (KerML 8.3.3.1.10): the features a type owns through FeatureMemberships.
fn owned_features(g: &Graph, t: ElementIx) -> impl Iterator<Item = ElementIx> + '_ {
    g.owned_relationships(t)
        .iter()
        .filter(|r| g.metaclass(**r).specializes(M::FeatureMembership))
        .filter_map(|r| g.owned_related_elements(*r).first().copied())
}

/// Whether a namespace of the fragment owns a binding connector written there that has the
/// feature `s` as the target of one of its ends (`featureTarget` of a related feature, as the
/// check `checkSatisfyRequirementUsageBindingConnector` reads them).
fn binds_written(
    db: &dyn salsa::Database,
    project: Project,
    file: SourceFile,
    ns: ElementIx,
    s: ElementIx,
) -> bool {
    let l = structure(db, file);
    let g = l.graph();
    let subject = at(file, s);
    g.owned_relationships(ns)
        .iter()
        .filter(|r| g.metaclass(**r).specializes(M::OwningMembership))
        .filter_map(|r| g.owned_related_elements(*r).first().copied())
        .filter(|c| g.metaclass(*c).specializes(M::BindingConnector))
        .flat_map(|c| {
            owned_features(g, c)
                .filter(|e| g.flag(*e, Attr::IsEnd))
                .collect::<Vec<_>>()
        })
        .flat_map(|e| g.owned_relationships(e).to_vec())
        .filter(|r| g.metaclass(*r).specializes(M::ReferenceSubsetting))
        .filter_map(|r| end_of(db, project, at(file, r), sysml_model::Slot::Target))
        .any(|t| chain_target(db, project, t) == subject)
}

/// The element at an end of a relationship of the fragment: written there, or the member element
/// of the membership its name resolves to (KerML 8.2.3.5).
fn end_of(
    db: &dyn salsa::Database,
    project: Project,
    rel: Global,
    slot: sysml_model::Slot,
) -> Option<Global> {
    resolve_end(db, project, rel, slot, 0)
        .as_ref()
        .and_then(|e| member_element(db, project, e))
}

/// The kind of an implied specialization of a feature by a type: a FeatureTyping by a
/// Classifier, a Subsetting of a Feature, else a Specialization (KerML 8.3.3.1, 8.3.3.3).
pub(crate) fn feature_specialization(db: &dyn salsa::Database, t: Global) -> M {
    let m = metaclass(db, t);
    if m.specializes(M::Classifier) {
        M::FeatureTyping
    } else if m.specializes(M::Feature) {
        M::Subsetting
    } else {
        M::Specialization
    }
}

/// The kind of an implied specialization of a type by another, for either kind of type.
pub(crate) fn specialization_kind(db: &dyn salsa::Database, special: Global, general: Global) -> M {
    let (s, t) = (metaclass(db, special), metaclass(db, general));
    if s.specializes(M::Feature) {
        feature_specialization(db, general)
    } else if s.specializes(M::Classifier) && t.specializes(M::Classifier) {
        M::Subclassification
    } else {
        M::Specialization
    }
}

/// Whether a type owns a written Specialization of itself (KerML 8.3.3.1.10
/// `ownedSpecialization`, which the fragment holds only as written).
fn has_owned_specialization(g: &Graph, t: ElementIx) -> bool {
    g.owned_relationships(t).iter().any(|r| {
        g.metaclass(*r).specializes(M::Specialization)
            && match g.source(*r).first() {
                None => true,
                Some(sysml_model::Endpoint::Element(e)) => *e == t,
                Some(sysml_model::Endpoint::Name(_)) => false,
            }
    })
}

/// The member element of the first owned membership of a namespace that is not of a kind
/// (KerML 8.3.4.8.5 `referent`, with ParameterMembership).
fn first_member_not(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
    not: M,
) -> Option<Global> {
    let l = structure(db, x.file);
    let g = l.graph();
    let r = g.owned_relationships(x.ix()).iter().find(|r| {
        let m = g.metaclass(**r);
        m.specializes(M::Membership) && !m.specializes(not)
    })?;
    // An OwningMembership's member element is the element it owns (KerML 8.3.2.4.6).
    if g.metaclass(*r).specializes(M::OwningMembership) {
        return g.owned_related_elements(*r).first().map(|e| at(x.file, *e));
    }
    end_of(db, project, at(x.file, *r), sysml_model::Slot::Target)
}

/// The instantiated type of an InvocationExpression that is neither a Function nor a Feature
/// typed by one (KerML 8.3.4.8.8, the condition of
/// checkInvocationExpressionBehaviorResultSpecialization and
/// checkInvocationExpressionBehaviorBindingConnector, 8.4.4.1 Table 11 Note 3). An instantiated
/// type that is the invocation itself is none. The implied relationships and the checks both use
/// it, so the two cannot read the condition differently.
pub(crate) fn invokes_non_function(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> Option<Global> {
    if !crate::resolve::in_fragment(db, x.file, x.index)
        || !metaclass(db, x).specializes(M::InvocationExpression)
    {
        return None;
    }
    let t = instantiated_type(db, project, x).filter(|t| *t != x)?;
    let function = |y: &Global| metaclass(db, *y).specializes(M::Function);
    let invokes_function = function(&t)
        || (metaclass(db, t).specializes(M::Feature)
            && feature_type(db, project, t).iter().any(function));
    (!invokes_function).then_some(t)
}

/// `featureTarget` (KerML 8.3.3.3.4) of a feature in the fragments: its last chaining feature,
/// for a feature chain; the feature itself otherwise.
pub(crate) fn chain_target(db: &dyn salsa::Database, project: Project, f: Global) -> Global {
    if !crate::resolve::in_fragment(db, f.file, f.index) {
        return f;
    }
    let l = structure(db, f.file);
    let g = l.graph();
    g.owned_relationships(f.ix())
        .iter()
        .rev()
        .find(|r| g.metaclass(**r) == M::FeatureChaining)
        .and_then(|r| end_of(db, project, at(f.file, *r), sysml_model::Slot::Target))
        .unwrap_or(f)
}

/// The general whose parameters a feature's parameters redefine by position
/// (`checkFeatureParameterRedefinition`): a Behavior or a Step; for a Feature typed by one
/// Behavior, as an invoked feature such as `incomingTransferSort(a, b)` is, that Behavior
/// (validateInvocationExpressionInstantiatedType; ADR 0023). Shared with the check.
pub(crate) fn parameter_general(
    db: &dyn salsa::Database,
    project: Project,
    s: Global,
) -> Option<Global> {
    if !crate::resolve::in_fragment(db, s.file, s.index) {
        return None;
    }
    if is_behavior_or_step(db, s) {
        return Some(s);
    }
    if !metaclass(db, s).specializes(M::Feature) {
        return None;
    }
    match feature_type(db, project, s)[..] {
        [t] if metaclass(db, t).specializes(M::Behavior) => Some(t),
        _ => None,
    }
}

/// The parameters other than the result that a Behavior or Step stands for by position
/// (`checkFeatureParameterRedefinition`): those it owns. One that owns none stands for those of
/// its definition: the first of its types, then of its other generals, that has parameters, depth
/// first, whose parameters are those it owns, then those it inherits (KerML 8.3.3.1.10
/// `directedFeature`, owned features first). So a step that subsets
/// `Actions::Action::assignments : AssignmentAction` redefines `AssignmentAction::target` and
/// `replacementValues`, as SysML 8.4.13 parses an assignment, and the trigger of a transition, which
/// redefines `TransitionAction::accepter : AcceptMessageAction`, redefines `payload` and the
/// `receiver` AcceptMessageAction inherits (8.4.14; ADR 0029).
pub(crate) fn positional_parameters(
    db: &dyn salsa::Database,
    project: Project,
    s: Global,
) -> Vec<Global> {
    fn walk(
        db: &dyn salsa::Database,
        project: Project,
        s: Global,
        seen: &mut Vec<Global>,
    ) -> Vec<Global> {
        if seen.contains(&s) || !crate::resolve::in_fragment(db, s.file, s.index) {
            return Vec::new();
        }
        seen.push(s);
        let l = structure(db, s.file);
        let owned: Vec<Global> = owned_parameters(l.graph(), s.ix())
            .into_iter()
            .map(|p| at(s.file, p))
            .collect();
        if !owned.is_empty() {
            if seen.len() == 1 {
                return owned;
            }
            let inherited = inherited_parameters(db, project, s);
            return owned.into_iter().chain(inherited).collect();
        }
        let types = if metaclass(db, s).specializes(M::Feature) {
            feature_type(db, project, s)
        } else {
            Vec::new()
        };
        let generals: Vec<Global> = types
            .into_iter()
            .chain(
                generals(db, project, s)
                    .iter()
                    .map(|g| chain_target(db, project, *g)),
            )
            .collect();
        generals
            .into_iter()
            .map(|g| walk(db, project, g, seen))
            .find(|p| !p.is_empty())
            .unwrap_or_default()
    }
    walk(db, project, s, &mut Vec::new())
}

/// The parameters other than the result that `s` inherits, in the order of its inherited
/// memberships, not hidden by a redefinition (KerML 8.3.3.1.10 `directedFeature`).
fn inherited_parameters(db: &dyn salsa::Database, project: Project, s: Global) -> Vec<Global> {
    crate::resolve::inherited_memberships(db, project, s.file, s.index, false)
        .iter()
        .filter(|e| !e.hidden)
        .filter_map(|e| e.owned_element)
        .filter(|f| {
            let l = structure(db, f.file);
            let g = l.graph();
            g.metaclass(f.ix()).specializes(M::Feature)
                && g.values(f.ix(), Attr::Direction).next().is_some()
                && !is_result(g, f.ix())
        })
        .collect()
}

/// Whether `s` owns a parameter other than its result.
fn owns_parameters(db: &dyn salsa::Database, s: Global) -> bool {
    if !crate::resolve::in_fragment(db, s.file, s.index) {
        return true;
    }
    let l = structure(db, s.file);
    let g = l.graph();
    owned_parameters(g, s.ix())
        .iter()
        .any(|p| !is_result(g, *p))
}

/// The input parameters `s` inherits, in the order of its inherited memberships: the members of
/// the memberships it inherits, not hidden by a redefinition, that are features with the
/// direction `in` or `inout` (KerML 8.3.3.1.10 `input`, of a type that owns none).
fn inherited_inputs(db: &dyn salsa::Database, project: Project, s: Global) -> Vec<Global> {
    crate::resolve::inherited_memberships(db, project, s.file, s.index, false)
        .iter()
        .filter(|e| !e.hidden)
        .filter_map(|e| e.owned_element)
        .filter(|f| {
            let l = structure(db, f.file);
            let g = l.graph();
            g.metaclass(f.ix()).specializes(M::Feature)
                && matches!(
                    g.values(f.ix(), Attr::Direction).next(),
                    Some(sysml_model::Value::Enumeration("in" | "inout"))
                )
        })
        .collect()
}

/// The first argument of an invocation (KerML 8.3.4.8.8 `argument->first()`): the value of the
/// FeatureValue of its first owned parameter, which redefines the first input of the
/// instantiated type (`checkFeatureParameterRedefinition`).
fn first_argument(g: &Graph, file: SourceFile, x: ElementIx) -> Option<Global> {
    let p = *owned_parameters(g, x).first()?;
    g.owned_relationships(p)
        .iter()
        .find(|r| g.metaclass(**r).specializes(M::FeatureValue))
        .and_then(|r| g.owned_related_elements(*r).first())
        .map(|e| at(file, *e))
}

/// The specializations of a feature that its typing implies, for an implied feature typed by
/// `types` (KerML 8.3.3.3.4 checkFeatureObjectSpecialization, checkFeatureOccurrenceSpecialization,
/// checkFeatureDataValueSpecialization, checkFeatureSpecialization), without those KerML 8.4.2
/// leaves out: one that a type or another of them already implies.
pub(crate) fn typed_feature_generals(
    db: &dyn salsa::Database,
    project: Project,
    types: &[Global],
) -> Vec<Global> {
    let typed = |k: M| types.iter().any(|t| metaclass(db, *t).specializes(k));
    let mut candidates = Vec::new();
    for (k, n) in [
        (M::Structure, "Objects::objects"),
        (M::Class, "Occurrences::occurrences"),
        (M::DataType, "Base::dataValues"),
    ] {
        if typed(k) {
            candidates.extend(*library(db, project, n));
        }
    }
    candidates.extend(*library(db, project, "Base::things"));
    let all: Vec<Global> = types.iter().chain(&candidates).copied().collect();
    let mut kept: Vec<Global> = Vec::new();
    for c in candidates {
        let redundant = all
            .iter()
            .any(|o| *o != c && supertypes(db, project, o.file, o.index).contains(&c));
        if !redundant && !kept.contains(&c) {
            kept.push(c);
        }
    }
    kept
}

/// `ownedCrossFeature()` (KerML 8.3.3.3.4): for an end feature with an owning type, its first
/// owned member that is a Feature, not a Multiplicity or a MetadataFeature, and not owned through
/// a FeatureMembership or a FeatureValue.
pub(crate) fn owned_cross_feature(g: &Graph, f: ElementIx) -> Option<ElementIx> {
    if !g.flag(f, Attr::IsEnd) || owning_type(g, f).is_none() {
        return None;
    }
    g.owned_relationships(f)
        .iter()
        .filter(|r| {
            // Not the value of a FeatureValue (the OCL's `oclIsKindOf(FeatureValue)`; ADR 0020).
            let m = g.metaclass(**r);
            m.specializes(M::OwningMembership)
                && !m.specializes(M::FeatureMembership)
                && !m.specializes(M::FeatureValue)
        })
        .filter_map(|r| g.owned_related_elements(*r).first().copied())
        .find(|e| {
            let m = g.metaclass(*e);
            m.specializes(M::Feature)
                && !m.specializes(M::Multiplicity)
                && !m.specializes(M::MetadataFeature)
        })
}

/// The end feature whose owned cross feature a feature is (KerML 8.3.3.3.4
/// `isOwnedCrossFeature()`).
fn crossed_end(g: &Graph, f: ElementIx) -> Option<ElementIx> {
    let e = g.owner(f)?;
    (g.metaclass(e).specializes(M::Feature) && owned_cross_feature(g, e) == Some(f)).then_some(e)
}

/// `crossFeature` (KerML 8.3.3.3.4 deriveFeatureCrossFeature) of a feature: the second chaining
/// feature of the feature its first owned CrossSubsetting crosses; for an end that has an owned
/// cross feature and no CrossSubsetting, that feature, which its implied CrossSubsetting crosses
/// (`checkFeatureCrossingSpecialization`).
fn cross_feature(db: &dyn salsa::Database, project: Project, f: Global) -> Option<Global> {
    let l = structure(db, f.file);
    let g = l.graph();
    let Some(r) = g
        .owned_relationships(f.ix())
        .iter()
        .find(|r| g.metaclass(**r) == M::CrossSubsetting)
    else {
        return owned_cross_feature(g, f.ix()).map(|c| at(f.file, c));
    };
    let crossed = end_of(db, project, at(f.file, *r), sysml_model::Slot::Target)?;
    let lc = structure(db, crossed.file);
    let gc = lc.graph();
    let chaining = *gc
        .owned_relationships(crossed.ix())
        .iter()
        .filter(|r| gc.metaclass(**r) == M::FeatureChaining)
        .nth(1)?;
    end_of(
        db,
        project,
        at(crossed.file, chaining),
        sysml_model::Slot::Target,
    )
}

/// The first input parameter of a FeatureChainExpression and its first owned feature, the
/// `sourceTargetFeature()` that the grammar writes (KerML 8.3.4.8.4; ADR 0018).
fn source_target(g: &Graph, t: ElementIx) -> Option<(ElementIx, ElementIx)> {
    let p = owned_features(g, t).find(|f| {
        matches!(
            g.values(*f, Attr::Direction).next(),
            Some(sysml_model::Value::Enumeration("in"))
        )
    })?;
    Some((p, owned_features(g, p).next()?))
}

/// The public features of a type, owned then inherited, in order (KerML 8.3.3.1.10 `feature`,
/// with `owningMembership.visibility = public`).
fn public_features(db: &dyn salsa::Database, project: Project, t: Global) -> Vec<Global> {
    let owned = crate::resolve::owned_memberships(db, project, t.file, t.index);
    let inherited = crate::resolve::inherited_memberships(db, project, t.file, t.index, false);
    owned
        .iter()
        .chain(inherited.iter())
        // Not one that an owned feature redefines, which resolution keeps as hidden (ADR 0020).
        .filter(|e| e.visibility == crate::Visibility::Public && !e.hidden)
        .filter(|e| metaclass(db, e.membership).specializes(M::FeatureMembership))
        .filter_map(|e| member_element(db, project, e))
        .collect()
}

fn is_result(g: &Graph, f: ElementIx) -> bool {
    g.owning_relationship(f)
        .is_some_and(|r| g.metaclass(r).specializes(M::ReturnParameterMembership))
}

/// The owned parameters of a type that are not its result, in order (KerML 8.3.3.3.4
/// `checkFeatureParameterRedefinition`): owned features with a direction.
fn owned_parameters(g: &Graph, t: ElementIx) -> Vec<ElementIx> {
    owned_features(g, t)
        .filter(|f| g.values(*f, Attr::Direction).next().is_some() && !is_result(g, *f))
        .collect()
}

/// The end features of a type (KerML 8.3.3.1.10 `endFeature`): its owned ends or, with none, those
/// of its first owned general that has ends. Implied generals are not consulted, which keeps this
/// out of a cycle with them; every library type the constraints name owns its ends (ADR 0020).
#[salsa::tracked(returns(ref), cycle_initial = no_globals, cycle_fn = settle_globals)]
pub fn end_features(
    db: &dyn salsa::Database,
    project: Project,
    file: SourceFile,
    ty: u32,
) -> Vec<Global> {
    // An implied element (ADR 0022) has no names, memberships or generals of its own here.
    if !crate::resolve::in_fragment(db, file, ty) {
        return Default::default();
    }
    let l = structure(db, file);
    let g = &l.graph();
    let owned: Vec<Global> = owned_features(g, ix(ty))
        .filter(|f| g.flag(*f, Attr::IsEnd))
        .map(|f| at(file, f))
        .collect();
    if !owned.is_empty() {
        return owned;
    }
    for general in owned_generals(db, project, Global { file, index: ty }).iter() {
        if *general == (Global { file, index: ty }) {
            continue;
        }
        let ends = end_features(db, project, general.file, general.index);
        if !ends.is_empty() {
            return ends.clone();
        }
    }
    Vec::new()
}

/// The ends of a flow definition as `derived::flow_definition_end` gives them (SysML 8.3.16.2
/// `flowEnd`, which redefines `associationEnd`, KerML's `endFeature`): its owned end features,
/// then those of each owned general that no owned end redefines, explicitly or by position
/// (KerML 8.3.3.3.4 checkFeatureEndRedefinition), keeping the usages. As in `end_features`,
/// implied generals are not consulted, which keeps this out of a cycle with them (ADR 0028).
#[salsa::tracked(returns(ref), cycle_initial = no_globals, cycle_fn = settle_globals)]
pub fn flow_ends(
    db: &dyn salsa::Database,
    project: Project,
    file: SourceFile,
    ty: u32,
) -> Vec<Global> {
    // An implied element (ADR 0022) has no names, memberships or generals of its own here.
    if !crate::resolve::in_fragment(db, file, ty) {
        return Default::default();
    }
    let here = Global { file, index: ty };
    let l = structure(db, file);
    let g = &l.graph();
    let owned: Vec<ElementIx> = owned_features(g, ix(ty))
        .filter(|f| g.flag(*f, Attr::IsEnd))
        .collect();
    let redefined: Vec<Global> = owned
        .iter()
        .flat_map(|f| g.owned_relationships(*f).to_vec())
        .filter(|r| g.metaclass(*r) == M::Redefinition)
        .filter_map(|r| {
            resolve_end(db, project, at(file, r), sysml_model::Slot::Target, 0)
                .as_ref()
                .and_then(|e| member_element(db, project, e))
        })
        .collect();
    let mut out: Vec<Global> = owned.iter().map(|f| at(file, *f)).collect();
    for general in owned_generals(db, project, here).iter() {
        if *general == here {
            continue;
        }
        let ends = flow_ends(db, project, general.file, general.index);
        for e in ends.iter().skip(owned.len()) {
            if !redefined.contains(e) && !out.contains(e) {
                out.push(*e);
            }
        }
    }
    out.retain(|e| metaclass(db, *e).specializes(M::Usage));
    out
}

/// The result parameter of a function or expression (KerML 8.3.4.7.3, 8.3.4.7.4 `result`): its own, or the
/// first one its generals have. A fixpoint from none.
#[salsa::tracked(cycle_initial = no_result, cycle_fn = settle_result)]
pub fn result_parameter(
    db: &dyn salsa::Database,
    project: Project,
    file: SourceFile,
    ty: u32,
) -> Option<Global> {
    // An implied element (ADR 0022) has no names, memberships or generals of its own here.
    if !crate::resolve::in_fragment(db, file, ty) {
        return Default::default();
    }
    let l = structure(db, file);
    let g = &l.graph();
    if let Some(r) = owned_features(g, ix(ty)).find(|f| is_result(g, *f)) {
        return Some(at(file, r));
    }
    let here = Global { file, index: ty };
    generals(db, project, here)
        .iter()
        .filter(|s| **s != here && is_function_or_expression(db, **s))
        .find_map(|s| *result_parameter(db, project, s.file, s.index))
}

fn no_result(
    _db: &dyn salsa::Database,
    _id: salsa::Id,
    _project: Project,
    _file: SourceFile,
    _ty: u32,
) -> Option<Global> {
    None
}

fn metaclass(db: &dyn salsa::Database, x: Global) -> M {
    structure(db, x.file).graph().metaclass(x.ix())
}

fn is_function_or_expression(db: &dyn salsa::Database, x: Global) -> bool {
    let m = metaclass(db, x);
    m.specializes(M::Function) || m.specializes(M::Expression)
}

fn is_behavior_or_step(db: &dyn salsa::Database, x: Global) -> bool {
    let m = metaclass(db, x);
    m.specializes(M::Behavior) || m.specializes(M::Step)
}

/// The targets of a feature's owned FeatureTypings (`ownedTyping.type`).
fn owned_types(db: &dyn salsa::Database, project: Project, f: Global) -> Vec<Global> {
    let l = structure(db, f.file);
    let g = &l.graph();
    g.owned_relationships(f.ix())
        .iter()
        .filter(|r| g.metaclass(**r) == M::FeatureTyping)
        .filter_map(|r| {
            resolve_end(db, project, at(f.file, *r), sysml_model::Slot::Target, 0)
                .as_ref()
                .and_then(|e| member_element(db, project, e))
        })
        .collect()
}

/// `instantiatedType` (KerML 8.3.4.8.7, 8.3.4.8.17): the member element of the first owned
/// membership that is not a FeatureMembership or, for an OperatorExpression, its operator in
/// BaseFunctions, DataFunctions or ControlFunctions.
pub(crate) fn instantiated_type(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> Option<Global> {
    // An implied element (ADR 0022) is no InstantiationExpression.
    if !crate::resolve::in_fragment(db, x.file, x.index) {
        return None;
    }
    let l = structure(db, x.file);
    let g = &l.graph();
    if g.metaclass(x.ix()).specializes(M::OperatorExpression) {
        let op = g.string(x.ix(), Attr::Operator)?;
        return *operator_function(db, project, op.to_owned());
    }
    // SysML 8.3.17.17 `TriggerInvocationExpression::instantiatedType()`: `Triggers::TriggerWhen`,
    // `TriggerAt` or `TriggerAfter`, by its kind.
    if g.metaclass(x.ix())
        .specializes(M::TriggerInvocationExpression)
    {
        return match enumeration(g, x.ix(), Attr::Kind) {
            Some("when") => *library(db, project, "Triggers::TriggerWhen"),
            Some("at") => *library(db, project, "Triggers::TriggerAt"),
            Some("after") => *library(db, project, "Triggers::TriggerAfter"),
            _ => None,
        };
    }
    // The member element, written or, for an owned feature chain such as
    // `changeSignal.signalCondition()`, owned (KerML 8.2.5.8.3 InstantiatedTypeMember).
    let e = first_member_not(db, project, x, M::FeatureMembership)?;
    metaclass(db, e).specializes(M::Type).then_some(e)
}

/// The library function of an operator (KerML 8.3.4.8.17).
#[salsa::tracked(cycle_initial = no_operator, cycle_fn = settle_operator)]
fn operator_function(db: &dyn salsa::Database, project: Project, op: String) -> Option<Global> {
    ["BaseFunctions", "DataFunctions", "ControlFunctions"]
        .iter()
        .find_map(|p| qualified(db, project, &[p, &op]))
}

fn no_operator(
    _db: &dyn salsa::Database,
    _id: salsa::Id,
    _project: Project,
    _op: String,
) -> Option<Global> {
    None
}

/// The implied relationships of a type that name resolution needs, specializations first.
///
/// Specializations come from the specialization constraints (KerML 8.3.3, 8.3.4). Of those, the
/// rules of KerML 8.4.2 keep only the ones not already implied: none whose general is the type
/// itself, a general of an owned specialization, or a strict supertype of an owned general or of
/// another implied one; and one per general. Redefinitions come from the redefinition
/// constraints, which those rules do not filter: ends (`checkFeatureEndRedefinition`), parameters
/// (`checkFeatureParameterRedefinition`), results (`checkFeatureResultRedefinition`), flow end
/// features (`checkFeatureFlowFeatureRedefinition`) and payloads
/// (`checkPayloadFeatureRedefinition`), each unless the feature already redefines its target.
/// Implied relationships of the library build on the library's own: a fixpoint from none.
#[salsa::tracked(returns(ref), cycle_initial = no_implied, cycle_fn = settle_implied)]
pub fn implied_generals(
    db: &dyn salsa::Database,
    project: Project,
    file: SourceFile,
    ty: u32,
) -> Vec<Implied> {
    // An implied element (ADR 0022) has no names, memberships or generals of its own here.
    if !crate::resolve::in_fragment(db, file, ty) {
        return Default::default();
    }
    let here = Global { file, index: ty };
    let l = structure(db, file);
    let g = &l.graph();
    let x = ix(ty);
    let m = g.metaclass(x);
    if !m.specializes(M::Type) {
        return Vec::new();
    }
    let lib = |n: &'static str| *library(db, project, n);
    let owned = owned_generals(db, project, here).clone();

    // ---- specialization constraints, most specific first ----
    let candidates: std::cell::RefCell<Vec<(M, Option<Global>)>> = Default::default();
    let push = |kind: M, general: Option<Global>| candidates.borrow_mut().push((kind, general));
    // A conjugated type has no specializations of its own (KerML 8.3.3.1.8,
    // validateSpecificationSpecificNotConjugated): it has the generals of its original type, as
    // the conjugated port definition of SysML 8.4.8.1 does (ADR 0028).
    let conjugated = g
        .owned_relationships(x)
        .iter()
        .any(|r| g.metaclass(*r).specializes(M::Conjugation));
    if m.specializes(M::Classifier) && !conjugated {
        let sub = M::Subclassification;
        let binary = || end_features(db, project, file, ty).len() == 2;
        // SysML 8.4.1 Table 31: 8.3.9.3 checkOccurrenceDefinitionIndividualSpecialization,
        // 8.3.12.5 checkPortDefinitionSpecialization, 8.3.11.2 checkPartDefinitionSpecialization,
        // 8.3.10.2 checkItemDefinitionSpecialization
        if m.specializes(M::OccurrenceDefinition) && g.flag(x, Attr::IsIndividual) {
            push(sub, lib("Occurrences::Life"));
        }
        // SysML 8.3.16.2 checkFlowDefinitionBinarySpecialization (`flowEnd`, which redefines
        // `associationEnd`: the end features, owned or inherited), checkFlowDefinitionSpecialization
        if m.specializes(M::FlowDefinition) {
            if flow_ends(db, project, file, ty).len() == 2 {
                push(sub, lib("Flows::Message"));
            }
            push(sub, lib("Flows::MessageAction"));
        }
        // SysML 8.3.23.2 checkAnalysisCaseDefinitionSpecialization, 8.3.24.3
        // checkVerificationCaseSpecialization, 8.3.25.3 checkUseCaseDefinitionSpecialization,
        // 8.3.22.2 checkCaseDefinitionSpecialization, 8.3.19.2
        // checkCalculationDefinitionSpecialization
        let kinds = [
            (M::AnalysisCaseDefinition, "AnalysisCases::AnalysisCase"),
            (
                M::VerificationCaseDefinition,
                "VerificationCases::VerificationCase",
            ),
            (M::UseCaseDefinition, "UseCases::UseCase"),
            (M::CaseDefinition, "Cases::Case"),
            (M::CalculationDefinition, "Calculations::Calculation"),
            // SysML 8.3.26.8 checkViewpointDefinitionSpecialization (`Views::Viewpoint`, read as
            // the library's `ViewpointCheck`, as 8.4.22.3 names it; ADR 0028), 8.3.21.3
            // checkConcernDefinitionSpecialization, 8.3.21.8
            // checkRequirementDefinitionSpecialization, 8.3.20.3
            // checkConstraintDefinitionSpecialization
            (M::ViewpointDefinition, "Views::ViewpointCheck"),
            (M::ConcernDefinition, "Requirements::ConcernCheck"),
            (M::RequirementDefinition, "Requirements::RequirementCheck"),
            (M::ConstraintDefinition, "Constraints::ConstraintCheck"),
            // SysML 8.3.26.7 checkViewDefinitionSpecialization, 8.3.26.5
            // checkRenderingDefinitionSpecialization, 8.3.27.2
            // checkMetadataDefinitionSpecialization
            (M::ViewDefinition, "Views::View"),
            (M::RenderingDefinition, "Views::Rendering"),
            (M::MetadataDefinition, "Metadata::MetadataItem"),
        ];
        for (k, n) in kinds {
            if m.specializes(k) {
                push(sub, lib(n));
            }
        }
        // SysML 8.3.18.5 checkStateDefinitionSpecialization, 8.3.17.3
        // checkActionDefinitionSpecialization
        if m.specializes(M::StateDefinition) {
            push(sub, lib("States::StateAction"));
        }
        if m.specializes(M::ActionDefinition) {
            push(sub, lib("Actions::Action"));
        }
        // SysML 8.3.15.2 checkAllocationDefinitionSpecialization, 8.3.14.2
        // checkInterfaceDefinitionBinarySpecialization, checkInterfaceDefinitionSpecialization,
        // 8.3.13.3 checkConnectionDefinitionBinarySpecialization (`Connections::BinaryConnection`,
        // which the OCL names `BinaryConnections`; ADR 0028), checkConnectionDefinitionSpecializations:
        // binary is `ownedEndFeature->size() = 2`.
        let owned_binary = || {
            owned_features(g, x)
                .filter(|f| g.flag(*f, Attr::IsEnd))
                .count()
                == 2
        };
        if m.specializes(M::AllocationDefinition) {
            push(sub, lib("Allocations::Allocation"));
        }
        if m.specializes(M::InterfaceDefinition) {
            if owned_binary() {
                push(sub, lib("Interfaces::BinaryInterface"));
            }
            push(sub, lib("Interfaces::Interface"));
        }
        if m.specializes(M::ConnectionDefinition) {
            if owned_binary() {
                push(sub, lib("Connections::BinaryConnection"));
            }
            push(sub, lib("Connections::Connection"));
        }
        if m.specializes(M::PortDefinition) {
            push(sub, lib("Ports::Port"));
        }
        if m.specializes(M::PartDefinition) {
            push(sub, lib("Parts::Part"));
        }
        if m.specializes(M::ItemDefinition) {
            push(sub, lib("Items::Item"));
        }
        // KerML 8.3.4.12.2 checkMetaclassSpecialization
        if m.specializes(M::Metaclass) {
            push(sub, lib("Metaobjects::Metaobject"));
        }
        // KerML 8.3.4.7.6 checkPredicateSpecialization, 8.3.4.7.4 checkFunctionSpecialization,
        // 8.3.4.6.2 checkBehaviorSpecialization
        if m.specializes(M::Predicate) {
            push(sub, lib("Performances::BooleanEvaluation"));
        }
        if m.specializes(M::Function) {
            push(sub, lib("Performances::Evaluation"));
        }
        if m.specializes(M::Behavior) {
            push(sub, lib("Performances::Performance"));
        }
        // KerML 8.3.4.4.3 checkAssociationStructure(Binary)Specialization
        if m.specializes(M::AssociationStructure) {
            if binary() {
                push(sub, lib("Objects::BinaryLinkObject"));
            }
            push(sub, lib("Objects::LinkObject"));
        }
        // KerML 8.3.4.4.2 checkAssociation(Binary)Specialization
        if m.specializes(M::Association) {
            if binary() {
                push(sub, lib("Links::BinaryLink"));
            }
            push(sub, lib("Links::Link"));
        }
        // KerML 8.3.4.3.2 checkStructureSpecialization, 8.3.4.2.2 checkClassSpecialization,
        // 8.3.4.1.2 checkDataTypeSpecialization
        if m.specializes(M::Structure) {
            push(sub, lib("Objects::Object"));
        }
        if m.specializes(M::Class) {
            push(sub, lib("Occurrences::Occurrence"));
        }
        if m.specializes(M::DataType) {
            push(sub, lib("Base::DataValue"));
        }
        // KerML 8.3.3.1.10 checkTypeSpecialization: implied for Classifiers only (Table 8 Note 1)
        push(sub, lib("Base::Anything"));
    }
    if m.specializes(M::Feature) {
        let subset = M::Subsetting;
        let owner = owning_type(g, x).map(|t| at(file, t));
        let owner_is = |kind: M| owner.is_some_and(|t| owner_of_kind(db, project, t, kind));
        let types = owned_types(db, project, here);
        // `ownedTyping.type`: the written typings and the implied ones so far, as an owned cross
        // feature's or a result's (KerML 8.3.3.3.4 `ownedTyping`, implied ones included).
        let typed = |kind: M| {
            let implied: Vec<Global> = candidates
                .borrow()
                .iter()
                .filter(|c| c.0 == M::FeatureTyping)
                .filter_map(|c| c.1)
                .collect();
            types
                .iter()
                .chain(&implied)
                .any(|t| metaclass(db, *t).specializes(kind))
        };
        let composite = g.flag(x, Attr::IsComposite);
        sysml_usage_generals(db, project, file, x, &push);
        // KerML 8.3.4.8.9–8.3.4.8.14 checkLiteral*Specialization, 8.3.4.8.16
        // checkNullExpression…, 8.3.4.8.15 checkMetadataAccessExpression…, 8.3.4.8.3
        // checkConstructorExpression…, 8.3.4.7.5 checkInvariantSpecialization, 8.3.4.7.2
        // checkBooleanExpression…, 8.3.4.8.8 checkInvocationExpressionSpecialization, 8.3.4.7.3
        // checkExpressionSpecialization
        let literal = [
            (M::LiteralBoolean, "Performances::literalBooleanEvaluations"),
            (M::LiteralInteger, "Performances::literalIntegerEvaluations"),
            (
                M::LiteralInfinity,
                "Performances::literalIntegerEvaluations",
            ),
            (
                M::LiteralRational,
                "Performances::literalRationalEvaluations",
            ),
            (M::LiteralString, "Performances::literalStringEvaluations"),
        ];
        for (k, n) in literal {
            if m.specializes(k) {
                push(subset, lib(n));
            }
        }
        if m.specializes(M::LiteralExpression) {
            push(subset, lib("Performances::literalEvaluations"));
        }
        if m.specializes(M::NullExpression) {
            push(subset, lib("Performances::nullEvaluations"));
        }
        if m.specializes(M::MetadataAccessExpression) {
            push(subset, lib("Performances::metadataAccessEvaluations"));
        }
        if m.specializes(M::ConstructorExpression) {
            push(subset, lib("Performances::constructorEvaluations"));
        }
        if m.specializes(M::Invariant) {
            if g.flag(x, Attr::IsNegated) {
                push(subset, lib("Performances::falseEvaluations"));
            } else {
                push(subset, lib("Performances::trueEvaluations"));
            }
        }
        if m.specializes(M::BooleanExpression) {
            push(subset, lib("Performances::booleanEvaluations"));
        }
        if m.specializes(M::InvocationExpression) {
            if let Some(t) = instantiated_type(db, project, here).filter(|t| *t != here) {
                push(feature_specialization(db, t), Some(t));
            }
        }
        if m.specializes(M::Expression) {
            push(subset, lib("Performances::evaluations"));
        }
        // KerML 8.3.4.8.3 checkConstructorExpressionResultSpecialization: the result of a
        // ConstructorExpression, which the grammar writes (8.2.5.8.3), specializes the
        // instantiated type; so the features of `new T(a = 1)` redefine those of T (ADR 0021).
        if is_result(g, x) {
            if let Some(c) =
                owning_type(g, x).filter(|c| g.metaclass(*c).specializes(M::ConstructorExpression))
            {
                if let Some(t) = instantiated_type(db, project, at(file, c)) {
                    push(feature_specialization(db, t), Some(t));
                }
            }
            if let Some(t) = owning_type(g, x) {
                let tg = at(file, t);
                let tm = g.metaclass(t);
                // KerML 8.3.4.8.5 checkFeatureReferenceExpressionResultSpecialization: the result
                // subsets the referent.
                if tm.specializes(M::FeatureReferenceExpression) {
                    let referent = first_member_not(db, project, tg, M::ParameterMembership)
                        .filter(|r| metaclass(db, *r).specializes(M::Feature));
                    push(subset, referent);
                }
                // KerML 8.3.4.8.8 checkInvocationExpressionBehaviorResultSpecialization: the
                // result of an invocation of a type that is not a Function, nor a Feature typed by
                // one, specializes it.
                if let Some(i) = invokes_non_function(db, project, tg) {
                    push(feature_specialization(db, i), Some(i));
                }
                // KerML 8.3.4.8.18 checkSelectExpressionResultSpecialization, 8.3.4.8.6
                // checkIndexExpressionResultSpecialization: the result subsets the first
                // argument's result, for an index unless that result is a `Collections::Array`.
                let index = tm.specializes(M::IndexExpression);
                if tm.specializes(M::SelectExpression) || index {
                    if let Some(r) = first_argument(g, file, t)
                        .and_then(|a| *result_parameter(db, project, a.file, a.index))
                    {
                        let array = index
                            && lib("Collections::Array").is_some_and(|a| {
                                r == a || supertypes(db, project, r.file, r.index).contains(&a)
                            });
                        if !array {
                            push(subset, Some(r));
                        }
                    }
                }
            }
        }
        // KerML 8.3.3.3.4 checkFeatureValuationSpecialization: a feature without a direction or a
        // written specialization subsets the result of the value of each of its FeatureValues.
        if g.values(x, Attr::Direction).next().is_none() && !has_owned_specialization(g, x) {
            for r in g.owned_relationships(x) {
                if g.metaclass(*r).specializes(M::FeatureValue) {
                    if let Some(v) = g.owned_related_elements(*r).first() {
                        push(
                            subset,
                            *result_parameter(db, project, file, v.index() as u32),
                        );
                    }
                }
            }
        }
        // KerML 8.3.3.3.4 checkFeatureOwnedCrossFeatureSpecialization: an owned cross feature
        // specializes the types of its end.
        if let Some(e) = crossed_end(g, x) {
            for t in feature_types_except(db, project, at(file, e), Some(here)) {
                push(feature_specialization(db, t), Some(t));
            }
        }
        // KerML 8.3.4.9.6 checkSuccessionFlowSpecialization, 8.3.4.9.2 checkFlowWithEnds…,
        // checkFlowSpecialization
        if m.specializes(M::SuccessionFlow) {
            push(subset, lib("Transfers::flowTransfersBefore"));
        }
        if m.specializes(M::Flow) {
            // `ownedEndFeatures` read as the flow's FlowEnds, those of `from … to …` (KerML
            // 8.4.4.10.2), not the plain end features of the library's own flows (ADR 0020).
            if owned_features(g, x)
                .any(|f| g.flag(f, Attr::IsEnd) && g.metaclass(f).specializes(M::FlowEnd))
            {
                push(subset, lib("Transfers::flowTransfers"));
            }
            push(subset, lib("Transfers::transfers"));
        }
        // KerML 8.3.4.6.3 checkStep*Specialization
        if m.specializes(M::Step) {
            if composite && (owner_is(M::Structure)) {
                push(subset, lib("Objects::Object::ownedPerformances"));
            }
            if owner.is_some_and(|t| is_behavior_or_step(db, t)) {
                if composite {
                    push(subset, lib("Performances::Performance::subperformances"));
                }
                push(
                    subset,
                    lib("Performances::Performance::enclosedPerformances"),
                );
            }
            push(subset, lib("Performances::performances"));
        }
        // KerML 8.3.4.5.4 checkSuccession…, 8.3.4.5.2 checkBindingConnector…, 8.3.4.5.3
        // checkConnector*Specialization
        if m.specializes(M::Succession) {
            push(subset, lib("Occurrences::happensBeforeLinks"));
        }
        if m.specializes(M::BindingConnector) {
            push(subset, lib("Links::selfLinks"));
        }
        if m.specializes(M::Connector) {
            // `connectorEnd` is the connector's `endFeature`, owned or inherited.
            let binary = end_features(db, project, file, ty).len() == 2;
            let object = typed(M::AssociationStructure);
            if binary && object {
                push(subset, lib("Objects::binaryLinkObjects"));
            }
            if object {
                push(subset, lib("Objects::linkObjects"));
            }
            if binary {
                push(subset, lib("Links::binaryLinks"));
            }
            push(subset, lib("Links::links"));
        }
        // KerML 8.3.4.12.3 checkMetadataFeatureSpecialization, 8.3.3.1.9
        // checkMultiplicitySpecialization
        if m.specializes(M::MetadataFeature) {
            push(subset, lib("Metaobjects::metaobjects"));
        }
        if m.specializes(M::Multiplicity) {
            // SysML 8.3.9.3 checkOccurrenceDefinitionMultiplicitySpecialization: the multiplicity
            // of an individual definition subsets `Base::zeroOrOne` (as its OCL and 8.4.5.1 name
            // it; ADR 0028).
            let individual = g.owner(x).is_some_and(|o| {
                g.metaclass(o).specializes(M::OccurrenceDefinition) && g.flag(o, Attr::IsIndividual)
            });
            if individual {
                push(subset, lib("Base::zeroOrOne"));
            }
            push(subset, lib("Base::naturals"));
        }
        // KerML 8.3.3.3.4: checkFeatureEndSpecialization, checkFeaturePortion…,
        // checkFeatureSubobject… (Table 9 names Objects::Object::subobjects; ADR 0020),
        // checkFeatureSuboccurrence…, checkFeatureObject…, checkFeatureOccurrence…,
        // checkFeatureDataValue…, checkFeatureSpecialization
        if g.flag(x, Attr::IsEnd)
            && owner.is_some_and(|t| {
                let k = metaclass(db, t);
                k.specializes(M::Association) || k.specializes(M::Connector)
            })
        {
            push(subset, lib("Links::Link::participant"));
        }
        if g.flag(x, Attr::IsPortion) && typed(M::Class) && owner_is(M::Class) {
            push(subset, lib("Occurrences::Occurrence::portions"));
        }
        if composite && typed(M::Structure) && owner_is(M::Structure) {
            push(subset, lib("Objects::Object::subobjects"));
        }
        if composite && typed(M::Class) && owner_is(M::Class) {
            push(subset, lib("Occurrences::Occurrence::suboccurrences"));
        }
        if typed(M::Structure) {
            push(subset, lib("Objects::objects"));
        }
        if typed(M::Class) {
            push(subset, lib("Occurrences::occurrences"));
        }
        if typed(M::DataType) {
            push(subset, lib("Base::dataValues"));
        }
        push(subset, lib("Base::things"));
    }

    // Specializations that a constraint requires to be owned, not only implied by the type's
    // supertypes, which the rules of KerML 8.4.2 therefore do not filter (ADR 0020).
    let mut direct: Vec<Implied> = Vec::new();
    if m.specializes(M::Feature) {
        // KerML 8.3.3.3.4 checkFeatureCrossingSpecialization: an end with an owned cross feature
        // and no CrossSubsetting crosses it, through a chain the overlay builds (Table 9 Note 2).
        // Not for the only end of its owning type, which validateCrossSubsettingCrossingFeature
        // forbids a CrossSubsetting (ADR 0023).
        if let Some(c) = owned_cross_feature(g, x) {
            if !other_ends(db, project, at(file, c)).is_empty()
                && !g
                    .owned_relationships(x)
                    .iter()
                    .any(|r| g.metaclass(*r) == M::CrossSubsetting)
            {
                direct.push(Implied {
                    kind: M::CrossSubsetting,
                    general: at(file, c),
                    chain: None,
                });
            }
        }
        // KerML 8.3.3.3.4 checkFeatureOwnedCrossFeatureRedefinitionSpecialization: an owned cross
        // feature subsets the cross features of the features its end redefines.
        if let Some(e) = crossed_end(g, x) {
            let eg = at(file, e);
            let written: Vec<Global> = g
                .owned_relationships(e)
                .iter()
                .filter(|r| g.metaclass(**r) == M::Redefinition)
                .filter_map(|r| end_of(db, project, at(file, *r), sysml_model::Slot::Target))
                .collect();
            let implied = implied_redefinitions(db, project, file, e.index() as u32);
            let subsetted: Vec<Global> = g
                .owned_relationships(x)
                .iter()
                .filter(|r| g.metaclass(**r) == M::Subsetting)
                .filter_map(|r| end_of(db, project, at(file, *r), sysml_model::Slot::Target))
                .collect();
            for r in written.into_iter().chain(implied.iter().map(|i| i.general)) {
                if r == eg {
                    continue;
                }
                if let Some(c) = cross_feature(db, project, r).filter(|c| *c != here) {
                    if !subsetted.contains(&c) && !direct.iter().any(|d| d.general == c) {
                        direct.push(Implied {
                            kind: M::Subsetting,
                            general: c,
                            chain: None,
                        });
                    }
                }
            }
        }
    }

    // KerML 8.3.4.8.4 checkFeatureChainExpressionResultSpecialization: the result subsets the
    // chain of the first input parameter and its sourceTargetFeature (`subsetsChain`), which the
    // overlay builds. The chain is a new element, so no supertype implies it (KerML 8.4.2).
    if is_result(g, x) {
        if let Some(t) = owning_type(g, x).filter(|t| g.metaclass(*t) == M::FeatureChainExpression)
        {
            if let Some((p, stf)) = source_target(g, t) {
                direct.push(Implied {
                    kind: M::Subsetting,
                    general: at(file, stf),
                    chain: Some(at(file, p)),
                });
            }
        }
    }

    // The end of a succession written without the feature it references: the source of its
    // transition usage (SysML 8.3.18.9 checkTransitionUsageSuccessionSourceSpecialization, "a
    // ReferenceSubsetting", Table 32), or the occurrence usage a succession shorthand gives
    // (7.17.4; ADR 0028).
    if let Some(f) = implied_end_reference(db, project, here) {
        direct.push(Implied {
            kind: M::ReferenceSubsetting,
            general: f,
            chain: None,
        });
    }
    // SysML 8.3.18.9 checkTransitionUsagePayloadSpecialization: the payload parameter (the second
    // input parameter) of a transition usage with a triggerAction subsets the chain of the
    // triggerAction and its payloadParameter (`subsetsChain`).
    if let Some(t) = owning_type(g, x).filter(|t| g.metaclass(*t).specializes(M::TransitionUsage)) {
        if input_parameters(g, t).get(1) == Some(&x) {
            if let Some(a) = transition_trigger(g, t) {
                if let Some(p) = input_parameters(g, a).first() {
                    direct.push(Implied {
                        kind: M::Subsetting,
                        general: at(file, *p),
                        chain: Some(at(file, a)),
                    });
                }
            }
        }
    }
    // SysML 8.3.17.7 checkDecisionNodeOutgoingSuccessionSpecialization (whose OCL names
    // `ControlPerformances::MergePerformance::outgoingHBLink`; read as DecisionPerformance's, as
    // 8.4.13.4 and Table 32 name it; ADR 0028), 8.3.17.13
    // checkMergeNodeIncomingSuccessionSpecialization: a succession from a decision node subsets
    // its outgoingHBLink, one to a merge node its incomingHBLink (`subsetsChain(node, link)`).
    if m.specializes(M::Succession) {
        let ends = succession_ends(db, project, here);
        let node = |f: &Option<Global>, kind: M| {
            f.map(|f| chain_target(db, project, f))
                .filter(|n| metaclass(db, *n).specializes(kind))
        };
        let mut link = |n: Option<Global>, name: &'static str| {
            if let (Some(n), Some(l)) = (n, lib(name)) {
                direct.push(Implied {
                    kind: M::Subsetting,
                    general: l,
                    chain: Some(n),
                });
            }
        };
        if let Some(source) = ends.first() {
            link(
                node(source, M::DecisionNode),
                "ControlPerformances::DecisionPerformance::outgoingHBLink",
            );
        }
        for target in ends.iter().skip(1) {
            link(
                node(target, M::MergeNode),
                "ControlPerformances::MergePerformance::incomingHBLink",
            );
        }
    }

    let redefinitions = implied_redefinitions(db, project, file, ty).clone();
    // KerML 8.4.2: drop the specializations already implied, by an owned specialization, another
    // implied specialization, or an implied redefinition (which itself is never dropped).
    let mut kept: Vec<Implied> = Vec::new();
    let candidates = candidates.into_inner();
    let generals_so_far: Vec<Global> = candidates.iter().filter_map(|c| c.1).collect();
    for (kind, general) in candidates {
        let Some(general) = general else { continue };
        if general == here || owned.contains(&general) || kept.iter().any(|k| k.general == general)
        {
            continue;
        }
        let redundant = owned
            .iter()
            .chain(&generals_so_far)
            .chain(redefinitions.iter().map(|r| &r.general))
            .any(|o| {
                *o != general
                    && *o != here
                    && supertypes(db, project, o.file, o.index).contains(&general)
            });
        if !redundant {
            kept.push(Implied {
                kind,
                general,
                chain: None,
            });
        }
    }

    kept.extend(direct);
    kept.extend(redefinitions);
    kept
}

/// The implied redefinitions of a feature, from the redefinition constraints (KerML 8.3.3.3.4):
/// ends (`checkFeatureEndRedefinition`), parameters (`checkFeatureParameterRedefinition`),
/// results (`checkFeatureResultRedefinition`), flow end features
/// (`checkFeatureFlowFeatureRedefinition`) and payloads (`checkPayloadFeatureRedefinition`), each
/// unless the feature already redefines its target. Apart from [`implied_generals`], so that
/// following redefinitions does not compute the implied specializations. A fixpoint from none.
#[salsa::tracked(returns(ref), cycle_initial = no_implied, cycle_fn = settle_implied)]
pub fn implied_redefinitions(
    db: &dyn salsa::Database,
    project: Project,
    file: SourceFile,
    ty: u32,
) -> Vec<Implied> {
    // An implied element (ADR 0022) has no names, memberships or generals of its own here.
    if !crate::resolve::in_fragment(db, file, ty) {
        return Default::default();
    }
    let here = Global { file, index: ty };
    let l = structure(db, file);
    let g = l.graph();
    let x = ix(ty);
    let m = g.metaclass(x);
    let lib = |n: &'static str| *library(db, project, n);
    let mut redefinitions: Vec<Implied> = Vec::new();
    if m.specializes(M::Feature) {
        // A redefinition is implied unless the feature already redefines its target itself (the
        // OCL's `redefines`), whatever its other generals are.
        let redefined: Vec<Global> = g
            .owned_relationships(x)
            .iter()
            .filter(|r| g.metaclass(**r) == M::Redefinition)
            .filter_map(|r| {
                resolve_end(db, project, at(file, *r), sysml_model::Slot::Target, 0)
                    .as_ref()
                    .and_then(|e| member_element(db, project, e))
            })
            .collect();
        let mut redefine = |target: Option<Global>| {
            if let Some(t) = target {
                if t != here
                    && !redefined.contains(&t)
                    && !redefinitions.iter().any(|k| k.general == t)
                {
                    redefinitions.push(Implied {
                        kind: M::Redefinition,
                        general: t,
                        chain: None,
                    });
                }
            }
        };
        if let Some(t) = owning_type(g, x) {
            let tg = at(file, t);
            // A general that is a feature chain stands for its featureTarget, as in
            // `step :> monitor.startObservation { in observer; }` (KerML 8.3.3.3.4 `supertypes`;
            // ADR 0023).
            let supers: Vec<Global> = generals(db, project, tg)
                .iter()
                .map(|s| chain_target(db, project, *s))
                .collect();
            // SysML 8.3.18.9 checkTransitionUsageTransitionFeatureSpecialization: the
            // triggerAction, guardExpression and effectAction of a transition usage specialize
            // the accepter, guard and effect of `Actions::TransitionAction`, by redefining them,
            // as 8.4.14 parses a transition (ADR 0029). (The OCL's guardExpression selects the
            // trigger memberships; read with the guard ones, as the text says; ADR 0028.)
            if g.metaclass(t).specializes(M::TransitionUsage) {
                match transition_feature_kind(g, x) {
                    Some("trigger") if m.specializes(M::AcceptActionUsage) => {
                        redefine(lib("Actions::TransitionAction::accepter"));
                    }
                    Some("guard") if m.specializes(M::Expression) => {
                        redefine(*library_inherited(
                            db,
                            project,
                            "Actions::TransitionAction::guard",
                        ));
                    }
                    Some("effect") if m.specializes(M::ActionUsage) => {
                        redefine(lib("Actions::TransitionAction::effect"));
                    }
                    _ => {}
                }
            }
            // KerML 8.3.3.3.4 checkFeatureEndRedefinition
            if g.flag(x, Attr::IsEnd) {
                let ends: Vec<ElementIx> = owned_features(g, t)
                    .filter(|f| g.flag(*f, Attr::IsEnd))
                    .collect();
                if let Some(i) = ends.iter().position(|f| *f == x) {
                    for s in supers.iter().filter(|s| **s != tg) {
                        redefine(end_features(db, project, s.file, s.index).get(i).copied());
                    }
                }
            }
            // KerML 8.3.3.3.4 checkFeatureParameterRedefinition
            let invocation = g.metaclass(t).specializes(M::InvocationExpression);
            let explicit_redefinition = g
                .owned_relationships(x)
                .iter()
                .any(|r| g.metaclass(*r) == M::Redefinition);
            if g.values(x, Attr::Direction).next().is_some()
                && !is_result(g, x)
                && (g.metaclass(t).specializes(M::Behavior) || g.metaclass(t).specializes(M::Step))
                && !(invocation && explicit_redefinition)
            {
                if let Some(i) = owned_parameters(g, t).iter().position(|f| *f == x) {
                    // KerML 8.4.4.9.5: an invocation of a feature "is effectively treated as an
                    // invocation of that Function", so where the instantiated type owns no
                    // parameters, the arguments redefine the inputs it inherits (ADR 0028). An
                    // owned feature chain, as in `a.f(x)`, stands for its featureTarget, as the
                    // generals do.
                    let instantiated = invocation
                        .then(|| instantiated_type(db, project, tg))
                        .flatten()
                        .map(|s| chain_target(db, project, s))
                        .filter(|s| !owns_parameters(db, *s));
                    for s in supers.iter().copied().filter(|s| *s != tg) {
                        if Some(s) == instantiated {
                            redefine(inherited_inputs(db, project, s).get(i).copied());
                            continue;
                        }
                        let Some(s) = parameter_general(db, project, s) else {
                            continue;
                        };
                        // SysML 8.4.13, 8.4.14: a general that owns no parameters, such as the
                        // step `Actions::Action::assignments` an assignment subsets, stands for
                        // those of its definition, `AssignmentAction` (ADR 0029).
                        redefine(positional_parameters(db, project, s).get(i).copied());
                    }
                }
            }
            // KerML 8.3.3.3.4 checkFeatureResultRedefinition
            if is_result(g, x) && is_function_or_expression(db, tg) {
                for s in supers
                    .iter()
                    .filter(|s| **s != tg && is_function_or_expression(db, **s))
                {
                    redefine(*result_parameter(db, project, s.file, s.index));
                }
                // KerML 8.4.4.9.5: the result of an invocation of a feature that is no
                // Expression, such as a parameter redefining one, redefines the result the
                // feature inherits, as an invocation of its Function would (ADR 0028).
                if invocation {
                    if let Some(s) = instantiated_type(db, project, tg)
                        .map(|s| chain_target(db, project, s))
                        .filter(|s| *s != tg && !is_function_or_expression(db, *s))
                        .filter(|s| metaclass(db, *s).specializes(M::Feature))
                    {
                        redefine(*result_parameter(db, project, s.file, s.index));
                    }
                }
            }
            // KerML 8.3.3.3.4 checkFeatureFlowFeatureRedefinition (the OCL's second target,
            // `source::targetInput`, reads `target::targetInput`; the position is among the flow's
            // FlowEnds, after any payload feature; ADR 0020)
            if g.metaclass(t) == M::FlowEnd && owned_features(g, t).next() == Some(x) {
                if let Some(flow) = owning_type(g, t) {
                    match owned_features(g, flow)
                        .filter(|f| g.metaclass(*f) == M::FlowEnd)
                        .position(|f| f == t)
                    {
                        Some(0) => redefine(lib("Transfers::Transfer::source::sourceOutput")),
                        Some(1) => redefine(lib("Transfers::Transfer::target::targetInput")),
                        _ => {}
                    }
                }
            }
        }
        let written_redefinition = g
            .owned_relationships(x)
            .iter()
            .any(|r| g.metaclass(*r) == M::Redefinition);
        if let Some(p) = owning_type(g, x) {
            // KerML 8.3.4.8.4 checkFeatureChainExpressionTargetRedefinition and
            // checkFeatureChainExpressionSourceTargetRedefinition: the sourceTargetFeature
            // redefines `ControlFunctions::'.'::source::target` and the target feature (8.4.4.1
            // Table 11 Note 5).
            if let Some(t) =
                owning_type(g, p).filter(|t| g.metaclass(*t) == M::FeatureChainExpression)
            {
                if source_target(g, t) == Some((p, x)) {
                    redefine(qualified(
                        db,
                        project,
                        &["ControlFunctions", ".", "source", "target"],
                    ));
                    redefine(
                        first_member_not(db, project, at(file, t), M::ParameterMembership)
                            .filter(|r| metaclass(db, *r).specializes(M::Feature)),
                    );
                }
            }
            // KerML 8.3.4.8.3 checkConstructorExpressionResultFeatureRedefinition: a feature of
            // the result of `new T(…)` without a written redefinition redefines the public feature
            // of T at its position (8.4.4.1 Table 11 Note 6).
            // Any written redefinition counts, resolved or not: a named argument whose name does
            // not resolve is an error, not a positional argument.
            if is_result(g, p) && !written_redefinition {
                if let Some(c) =
                    owning_type(g, p).filter(|c| g.metaclass(*c) == M::ConstructorExpression)
                {
                    if let Some(i) = owned_features(g, p).position(|f| f == x) {
                        if let Some(t) = instantiated_type(db, project, at(file, c)) {
                            redefine(public_features(db, project, t).get(i).copied());
                        }
                    }
                }
            }
        }
        // KerML 8.3.4.9.5 checkPayloadFeatureRedefinition
        if m == M::PayloadFeature {
            redefine(lib("Transfers::Transfer::payload"));
        }
        // SysML 8.3.17.4 checkActionUsageStateActionRedefinition: an action usage owned through a
        // StateSubactionMembership redefines the entryAction, doAction or exitAction of
        // `States::StateAction`, by its kind.
        if m.specializes(M::ActionUsage) {
            match state_subaction_kind(g, x) {
                Some("entry") => redefine(lib("States::StateAction::entryAction")),
                Some("do") => redefine(lib("States::StateAction::doAction")),
                Some("exit") => redefine(lib("States::StateAction::exitAction")),
                _ => {}
            }
        }
        let through = |k: M| {
            g.owning_relationship(x)
                .is_some_and(|r| g.metaclass(r).specializes(k))
        };
        // SysML 8.3.21.9 checkRequirementUsageObjectiveRedefinition: the objective of a case
        // redefines the objectiveRequirement of each case definition or usage its owning type
        // specializes (`ownedSpecialization.general`, implied ones included).
        if m.specializes(M::RequirementUsage) && through(M::ObjectiveMembership) {
            if let Some(t) = owning_type(g, x) {
                let tg = at(file, t);
                for s in generals(db, project, tg)
                    .iter()
                    .map(|s| chain_target(db, project, *s))
                    .filter(|s| *s != tg)
                {
                    let k = metaclass(db, s);
                    if k.specializes(M::CaseDefinition) || k.specializes(M::CaseUsage) {
                        redefine(objective_requirement(db, project, s));
                    }
                }
            }
        }
        // SysML 8.3.26.6 checkRenderingUsageRedefinition
        if m.specializes(M::RenderingUsage) && through(M::ViewRenderingMembership) {
            redefine(lib("Views::View::viewRendering"));
        }
        if let Some(o) = owning_type(g, x) {
            let om = g.metaclass(o);
            let first = |t: ElementIx| owned_features(g, t).next();
            // SysML 8.3.17.9 checkForLoopActionUsageVarRedefinition: the loopVariable (the first
            // owned feature, a ReferenceUsage) redefines `Actions::ForLoopAction::var`.
            if om.specializes(M::ForLoopActionUsage)
                && first(o) == Some(x)
                && m == M::ReferenceUsage
            {
                redefine(lib("Actions::ForLoopAction::var"));
            }
            // SysML 8.3.17.5 checkAssignmentActionUsageStartingAtRedefinition: the first owned
            // feature of the target parameter (the first input parameter) redefines
            // `AssignmentAction::target::startingAt`; checkAssignmentActionUsageAccessedFeature
            // Redefinition (whose OCL names `AssigmentAction`; ADR 0028) and
            // checkAssignmentActionUsageReferentRedefinition: the first owned feature of that one
            // redefines its `accessedFeature` and the referent.
            let target_of = |a: ElementIx| {
                g.metaclass(a)
                    .specializes(M::AssignmentActionUsage)
                    .then(|| input_parameters(g, a).first().copied())
                    .flatten()
            };
            if owning_type(g, o).and_then(target_of) == Some(o) && first(o) == Some(x) {
                redefine(*library_inherited(
                    db,
                    project,
                    "Actions::AssignmentAction::target::startingAt",
                ));
            }
            let assignment = owning_type(g, o).and_then(|p| owning_type(g, p).map(|a| (p, a)));
            if let Some((p, a)) = assignment {
                if target_of(a) == Some(p) && first(p) == Some(o) && first(o) == Some(x) {
                    redefine(*library_inherited(
                        db,
                        project,
                        "Actions::AssignmentAction::target::startingAt::accessedFeature",
                    ));
                    redefine(assignment_referent(db, project, at(file, a)));
                }
            }
        }
    }
    redefinitions
}

fn no_implied(
    _db: &dyn salsa::Database,
    _id: salsa::Id,
    _project: Project,
    _file: SourceFile,
    _ty: u32,
) -> Vec<Implied> {
    Vec::new()
}

// ---- type featurings (KerML 8.4.2, type-featuring constraints) ----

/// A featuring type that a type-featuring constraint implies: a type of the model, or one the
/// overlay constructs (ADR 0022).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Featuring {
    /// A type of the model or the libraries.
    Type(Global),
    /// The feature redefining `Occurrences::Occurrence::snapshots` that the overlay constructs
    /// for this variable feature (KerML 8.4.4.3).
    Snapshots(Global),
    /// The Cartesian-product feature that the overlay constructs for this owned cross feature of
    /// an end of more than two (KerML 8.4.4.5.1).
    Product(Global),
    /// The `defaultFeaturingType` of this connector, if it has one, which the overlay computes from
    /// the derived properties (KerML 8.4.4.1 Table 11 Note 2; ADR 0022).
    Default(Global),
}

settle!(
    settle_featurings,
    Vec<Featuring>,
    (Project, SourceFile, u32)
);

fn no_featurings(
    _db: &dyn salsa::Database,
    _id: salsa::Id,
    _project: Project,
    _file: SourceFile,
    _x: u32,
) -> Vec<Featuring> {
    Vec::new()
}

/// The featuring types of a feature's written TypeFeaturings, whose `featureOfType` is the
/// feature (KerML 8.3.3.3.11).
fn written_featurings(db: &dyn salsa::Database, project: Project, f: Global) -> Vec<Global> {
    let l = structure(db, f.file);
    let g = l.graph();
    g.owned_relationships(f.ix())
        .iter()
        .filter(|r| g.metaclass(**r) == M::TypeFeaturing)
        .filter(|r| match g.source(**r).first() {
            None => true,
            Some(sysml_model::Endpoint::Element(e)) => *e == f.ix(),
            Some(sysml_model::Endpoint::Name(_)) => false,
        })
        .filter_map(|r| end_of(db, project, at(f.file, *r), sysml_model::Slot::Target))
        .collect()
}

/// `featuringType` (KerML 8.3.3.3.4 deriveFeatureFeaturingType) as the fragments and the
/// type-featuring constraints give it: the written featurings, the implied ones, and those of
/// the first chaining feature. The view reads the same from the overlay. A fixpoint from none.
#[salsa::tracked(returns(ref), cycle_initial = no_featurings, cycle_fn = settle_featurings)]
pub fn featuring_types(
    db: &dyn salsa::Database,
    project: Project,
    file: SourceFile,
    x: u32,
) -> Vec<Featuring> {
    if !crate::resolve::in_fragment(db, file, x) {
        return Vec::new();
    }
    let here = Global { file, index: x };
    let l = structure(db, file);
    let g = l.graph();
    if !g.metaclass(ix(x)).specializes(M::Feature) {
        return Vec::new();
    }
    let mut out: Vec<Featuring> = written_featurings(db, project, here)
        .into_iter()
        .map(Featuring::Type)
        .collect();
    out.extend(implied_featurings(db, project, file, x).iter().copied());
    let first = g
        .owned_relationships(ix(x))
        .iter()
        .find(|r| g.metaclass(**r) == M::FeatureChaining)
        .and_then(|r| end_of(db, project, at(file, *r), sysml_model::Slot::Target));
    if let Some(c) = first.filter(|c| *c != here) {
        out.extend(
            featuring_types(db, project, c.file, c.index)
                .iter()
                .copied(),
        );
    }
    let mut seen = std::collections::HashSet::new();
    out.retain(|f| seen.insert(*f));
    out
}

/// The featuring types the type-featuring constraints imply for a feature, beyond its written
/// ones, in the order of KerML's tables. A fixpoint from none.
///
/// - KerML 8.3.3.3.4 checkFeatureFeatureMembershipTypeFeaturing (8.4.3.1 Table 9 Note 1): a
///   feature owned through a FeatureMembership is featured by its owning type or, if it is
///   variable, by `Occurrences::Occurrence::snapshots` for `Occurrence` itself, else by a
///   constructed snapshots feature of its owning type (8.4.4.3).
/// - checkFeatureOwnedCrossFeatureTypeFeaturing (Table 9 Note 3): an owned cross feature is
///   featured by the types of the other end, or by a constructed Cartesian product of the other
///   ends' types (8.4.4.5.1).
/// - KerML 8.3.3.1.9 checkMultiplicityTypeFeaturing: a multiplicity has the featuring types of
///   the Feature that is its owning namespace (the OCL's `owningType`, which a multiplicity never
///   has; the text of 8.4.4.12.1 says owning namespace; ADR 0020).
/// - KerML 8.3.4.11.2 checkMultiplicityRangeExpressionTypeFeaturing: a bound has those of its
///   MultiplicityRange.
/// - KerML 8.3.4.7.3 checkExpressionTypeFeaturing: the value of a FeatureValue has those of the
///   feature with the value.
///
/// A copied featuring that is written already is not implied again. The connector constraint
/// needs `defaultFeaturingType`, so the overlay computes it (ADR 0022).
#[salsa::tracked(returns(ref), cycle_initial = no_featurings, cycle_fn = settle_featurings)]
pub fn implied_featurings(
    db: &dyn salsa::Database,
    project: Project,
    file: SourceFile,
    x: u32,
) -> Vec<Featuring> {
    if !crate::resolve::in_fragment(db, file, x) {
        return Vec::new();
    }
    let here = Global { file, index: x };
    let l = structure(db, file);
    let g = l.graph();
    let f = ix(x);
    let m = g.metaclass(f);
    if !m.specializes(M::Feature) {
        return Vec::new();
    }
    let written = written_featurings(db, project, here);
    let mut out: Vec<Featuring> = Vec::new();
    let copy = |from: Global, out: &mut Vec<Featuring>| {
        for t in featuring_types(db, project, from.file, from.index) {
            if !matches!(t, Featuring::Type(w) if written.contains(w)) && !out.contains(t) {
                out.push(*t);
            }
        }
    };
    // checkFeatureFeatureMembershipTypeFeaturing
    if let Some(t) = owning_type(g, f) {
        let tg = at(file, t);
        let variable = is_variable(db, project, here);
        let occurrence = *library(db, project, "Occurrences::Occurrence");
        let snapshots = *library(db, project, "Occurrences::Occurrence::snapshots");
        // `featuringType->exists(isFeaturingType)` (KerML 8.3.3.3.4) over the featuring types
        // that are not this constraint's: the written ones and the first chaining feature's.
        let first = g
            .owned_relationships(f)
            .iter()
            .find(|r| g.metaclass(**r) == M::FeatureChaining)
            .and_then(|r| end_of(db, project, at(file, *r), sysml_model::Slot::Target))
            .filter(|c| *c != here);
        let mut others: Vec<Global> = written.clone();
        if let Some(c) = first {
            others.extend(
                featuring_types(db, project, c.file, c.index)
                    .iter()
                    .filter_map(|t| match t {
                        Featuring::Type(t) => Some(*t),
                        _ => None,
                    }),
            );
        }
        let satisfied = others.iter().any(|w| {
            if !variable {
                *w == tg
            } else if occurrence == Some(tg) {
                Some(*w) == snapshots
            } else {
                in_fragment_global(db, *w)
                    && metaclass(db, *w).specializes(M::Feature)
                    && featuring_types(db, project, w.file, w.index).contains(&Featuring::Type(tg))
                    && snapshots.is_some_and(|s| {
                        *w == s || crate::resolve::redefined_features(db, project, *w).contains(&s)
                    })
            }
        });
        // A constructed featuring type of the chain also counts.
        let satisfied = satisfied
            || (variable
                && first.is_some_and(|c| {
                    featuring_types(db, project, c.file, c.index)
                        .iter()
                        .any(|t| matches!(t, Featuring::Snapshots(_)))
                }));
        if !satisfied {
            if !variable {
                out.push(Featuring::Type(tg));
            } else if occurrence == Some(tg) {
                out.extend(snapshots.map(Featuring::Type));
            } else {
                out.push(Featuring::Snapshots(here));
            }
        }
    }
    // checkFeatureOwnedCrossFeatureTypeFeaturing
    if crossed_end(g, f).is_some() {
        if let [other] = other_ends(db, project, here)[..] {
            for ty in feature_type(db, project, other) {
                if !written.contains(&ty) {
                    out.push(Featuring::Type(ty));
                }
            }
        } else if product_types(db, project, here).is_some() {
            out.push(Featuring::Product(here));
        }
    }
    let owner = g.owner(f);
    let via = g.owning_relationship(f).map(|r| g.metaclass(r));
    // checkMultiplicityTypeFeaturing
    if m.specializes(M::Multiplicity) {
        if let Some(o) = owner.filter(|o| g.metaclass(*o).specializes(M::Feature)) {
            copy(at(file, o), &mut out);
        }
    }
    // SysML 8.3.6.4 checkUsageVariationUsageTypeFeaturing: a variant of a variation usage has the
    // featuring types of that usage.
    if m.specializes(M::Usage) && via == Some(M::VariantMembership) {
        if let Some(o) = owner.filter(|o| g.metaclass(*o).specializes(M::Usage)) {
            copy(at(file, o), &mut out);
        }
    }
    // checkMultiplicityRangeExpressionTypeFeaturing
    if m.specializes(M::Expression) {
        if let Some(o) = owner.filter(|o| g.metaclass(*o).specializes(M::MultiplicityRange)) {
            if via.is_some_and(|v| !v.specializes(M::FeatureMembership)) {
                copy(at(file, o), &mut out);
            }
        }
    }
    // checkExpressionTypeFeaturing
    if m.specializes(M::Expression) && via.is_some_and(|v| v.specializes(M::FeatureValue)) {
        if let Some(o) = owner {
            copy(at(file, o), &mut out);
        }
    }
    // KerML 8.3.4.5.3 checkConnectorTypeFeaturing: a connector without an owning type or a
    // written featuring is featured by its defaultFeaturingType, if it has one (8.4.4.1 Table 11
    // Note 2), which the overlay computes.
    if m.specializes(M::Connector) && owning_type(g, f).is_none() && written.is_empty() {
        out.push(Featuring::Default(here));
    }
    out
}

/// Whether the usage `x` of a fragment has the default multiplicity `[1..1]` (SysML 7.6.3): "a
/// tighter default of [1..1] is implicitly declared for the usage if … the usage is an attribute
/// usage, an item usage (including a part usage, except if it is a connection usage), or a port
/// usage; … owned by a definition or another usage (not a package); … does not have any explicit
/// owned subsettings or owned redefinitions", and it declares no multiplicity. Owned means through
/// a FeatureMembership, so a variant has none (ADR 0028).
///
/// An end usage of a connection definition or usage has the default "regardless of the usual
/// conditions" (SysML 7.13.2), and so has one of a succession ("as for regular connection usages",
/// 7.13.5), a binding, or a flow definition or usage, as the pilot gives them (ADR 0028).
pub fn default_multiplicity(db: &dyn salsa::Database, file: SourceFile, x: u32) -> bool {
    if !crate::resolve::in_fragment(db, file, x) {
        return false;
    }
    let l = structure(db, file);
    let g = l.graph();
    let e = ix(x);
    let m = g.metaclass(e);
    if !m.specializes(M::Usage) {
        return false;
    }
    let Some(owner_ix) = owning_type(g, e) else {
        return false;
    };
    let owner = g.metaclass(owner_ix);
    // The succession of a transition usage (TransitionSuccession : Succession, SysML 8.2.2.18.3)
    // has its ends as a succession as usage does (7.13.5), as the pilot gives them (ADR 0028).
    let transition_succession = owner.specializes(M::Succession)
        && g.owning_relationship(owner_ix)
            .and_then(|r| g.owning_related_element(r))
            .is_some_and(|t| g.metaclass(t).specializes(M::TransitionUsage));
    let owns = |which: &dyn Fn(M) -> bool| {
        g.owned_relationships(e).iter().any(|r| {
            let rm = g.metaclass(*r);
            which(rm)
                || (rm.specializes(M::OwningMembership)
                    && g.owned_related_elements(*r)
                        .iter()
                        .any(|c| g.metaclass(*c).specializes(M::Multiplicity)))
        })
    };
    let connecting = [
        M::ConnectionDefinition,
        M::FlowDefinition,
        M::ConnectorAsUsage,
    ];
    if g.flag(e, Attr::IsEnd)
        && (transition_succession || connecting.iter().any(|k| owner.specializes(*k)))
    {
        return !owns(&|_| false);
    }
    let kind = m.specializes(M::AttributeUsage)
        || (m.specializes(M::ItemUsage) && !m.specializes(M::ConnectionUsage))
        || m.specializes(M::PortUsage);
    kind && (owner.specializes(M::Definition) || owner.specializes(M::Usage))
        && !owns(&|rm| rm.specializes(M::Subsetting))
}

/// SysML 8.3.6.4 deriveUsageMayTimeVary: `owningType <> null and
/// owningType.specializesFromLibrary('Occurrences::Occurrence') and not (isPortion or
/// specializesFromLibrary('Links::SelfLink') or specializesFromLibrary('Occurrences::HappensLink')
/// or isComposite and specializesFromLibrary('Actions::Action'))`, read on the queries of
/// resolution, not on the view, since it decides the implied featurings of the usage (SysML
/// 8.4.2.2; ADR 0028). False for anything but a usage of a fragment.
pub(crate) fn may_time_vary(db: &dyn salsa::Database, project: Project, u: Global) -> bool {
    if !in_fragment_global(db, u) {
        return false;
    }
    let l = structure(db, u.file);
    let g = l.graph();
    let x = u.ix();
    if !g.metaclass(x).specializes(M::Usage) {
        return false;
    }
    let from_library = |t: Global, name: &'static str| {
        library(db, project, name)
            .is_some_and(|lib| t == lib || supertypes(db, project, t.file, t.index).contains(&lib))
    };
    owning_type(g, x).is_some_and(|t| from_library(at(u.file, t), "Occurrences::Occurrence"))
        && !(g.flag(x, Attr::IsPortion)
            || from_library(u, "Links::SelfLink")
            || from_library(u, "Occurrences::HappensLink")
            || (g.flag(x, Attr::IsComposite) && from_library(u, "Actions::Action")))
}

/// `isVariable` (KerML 8.3.3.3.4): stored, except that a usage's is its `mayTimeVary`, which
/// redefines it (SysML 8.3.6.4, 8.4.2.2). An element of a fragment is read on its structure, so
/// that the implied featurings, which the overlay builds, can ask.
pub(crate) fn is_variable(db: &dyn salsa::Database, project: Project, f: Global) -> bool {
    if !in_fragment_global(db, f) {
        return crate::view(db, project, f.file).flag(f.ix(), Attr::IsVariable);
    }
    let l = structure(db, f.file);
    let g = l.graph();
    if g.metaclass(f.ix()).specializes(M::Usage) {
        may_time_vary(db, project, f)
    } else {
        g.flag(f.ix(), Attr::IsVariable)
    }
}

/// `isConstant` (KerML 8.3.3.3.4): stored, or for an end usage that may time vary, which "must
/// also have isConstant = true … even though the keyword constant is not explicitly notated"
/// (SysML 8.4.2.2; ADR 0028).
pub(crate) fn is_constant(db: &dyn salsa::Database, project: Project, f: Global) -> bool {
    let v = crate::view(db, project, f.file);
    v.flag(f.ix(), Attr::IsConstant)
        || (v.flag(f.ix(), Attr::IsEnd)
            && v.metaclass(f.ix()).specializes(M::Usage)
            && may_time_vary(db, project, f))
}

fn in_fragment_global(db: &dyn salsa::Database, x: Global) -> bool {
    crate::resolve::in_fragment(db, x.file, x.index)
}

// ---- actions and states (SysML 8.3.17, 8.3.18) ----
//
// Read on the structure of the fragment and the queries of resolution, as the implied
// relationships need them; the checks call the same functions, so the two cannot read a condition
// differently.

/// The `kind` of a StateSubactionMembership or TransitionFeatureMembership, stored.
fn membership_kind(g: &Graph, r: ElementIx) -> Option<&'static str> {
    enumeration(g, r, Attr::Kind)
}

/// The value of the enumeration attribute `a` of `x`, if it has one.
fn enumeration(g: &Graph, x: ElementIx, a: Attr) -> Option<&'static str> {
    match g.values(x, a).next() {
        Some(sysml_model::Value::Enumeration(k)) => Some(k),
        _ => None,
    }
}

/// SysML 8.3.22.2 `objectiveRequirement` of a case definition or usage:
/// `featureMembership->selectByKind(ObjectiveMembership).ownedObjectiveRequirement->first()`,
/// on the fragments. `featureMembership` lists the owned memberships, then the inherited ones
/// general by general, each general's own first, so the first is found depth first through the
/// generals in order: the same requirement as `derived::objective_requirement`, which the check
/// `checkRequirementUsageObjectiveRedefinition` reads on the view (ADR 0028).
pub(crate) fn objective_requirement(
    db: &dyn salsa::Database,
    project: Project,
    t: Global,
) -> Option<Global> {
    fn first(
        db: &dyn salsa::Database,
        project: Project,
        c: Global,
        seen: &mut Vec<Global>,
    ) -> Option<Global> {
        if seen.contains(&c) || !in_fragment_global(db, c) {
            return None;
        }
        seen.push(c);
        let l = structure(db, c.file);
        let g = l.graph();
        let owned = g
            .owned_relationships(c.ix())
            .iter()
            .filter(|r| g.metaclass(**r).specializes(M::ObjectiveMembership))
            .find_map(|r| g.owned_related_elements(*r).first());
        if let Some(o) = owned {
            return Some(at(c.file, *o));
        }
        generals(db, project, c)
            .iter()
            .map(|s| chain_target(db, project, *s))
            .collect::<Vec<_>>()
            .into_iter()
            .find_map(|s| first(db, project, s, seen))
    }
    first(db, project, t, &mut Vec::new())
}

/// The kind of the StateSubactionMembership that owns `x`, if one does.
fn state_subaction_kind(g: &Graph, x: ElementIx) -> Option<&'static str> {
    let r = g.owning_relationship(x)?;
    g.metaclass(r)
        .specializes(M::StateSubactionMembership)
        .then(|| membership_kind(g, r))
        .flatten()
}

/// The kind of the TransitionFeatureMembership that owns `x`, if one does.
fn transition_feature_kind(g: &Graph, x: ElementIx) -> Option<&'static str> {
    let r = g.owning_relationship(x)?;
    g.metaclass(r)
        .specializes(M::TransitionFeatureMembership)
        .then(|| membership_kind(g, r))
        .flatten()
}

/// SysML 8.3.17.4 `ActionUsage::isSubactionUsage()`: `isComposite and owningType <> null and
/// (owningType.oclIsKindOf(ActionDefinition) or owningType.oclIsKindOf(ActionUsage)) and
/// (owningFeatureMembership.oclIsKindOf(StateSubactionMembership) implies
/// owningFeatureMembership.oclAsType(StateSubactionMembership).kind = StateSubactionKind::do)`.
pub(crate) fn is_subaction_usage(db: &dyn salsa::Database, u: Global) -> bool {
    if !in_fragment_global(db, u) {
        return false;
    }
    let l = structure(db, u.file);
    let g = l.graph();
    let x = u.ix();
    g.flag(x, Attr::IsComposite)
        && owning_type(g, x).is_some_and(|t| {
            let m = g.metaclass(t);
            m.specializes(M::ActionDefinition) || m.specializes(M::ActionUsage)
        })
        && state_subaction_kind(g, x).is_none_or(|k| k == "do")
}

/// SysML 8.3.18.6 `StateUsage::isSubstateUsage(isParallel)`: `isComposite and owningType <> null
/// and (owningType.oclIsKindOf(StateDefinition) and owningType.oclAsType(StateDefinition)
/// .isParallel = isParallel or owningType.oclIsKindOf(StateUsage) and
/// owningType.oclAsType(StateUsage).isParallel = isParallel) and not
/// owningFeatureMembership.oclIsKindOf(StateSubactionMembership)`.
pub(crate) fn is_substate_usage(db: &dyn salsa::Database, u: Global, parallel: bool) -> bool {
    if !in_fragment_global(db, u) {
        return false;
    }
    let l = structure(db, u.file);
    let g = l.graph();
    let x = u.ix();
    g.flag(x, Attr::IsComposite)
        && owning_type(g, x).is_some_and(|t| {
            let m = g.metaclass(t);
            (m.specializes(M::StateDefinition) || m.specializes(M::StateUsage))
                && g.flag(t, Attr::IsParallel) == parallel
        })
        && state_subaction_kind(g, x).is_none()
}

/// SysML 8.3.17.2 `AcceptActionUsage::isTriggerAction()`: `owningType <> null and
/// owningType.oclIsKindOf(TransitionUsage) and
/// owningType.oclAsType(TransitionUsage).triggerAction->includes(self)`: owned through a
/// TransitionFeatureMembership of kind trigger (deriveTransitionUsageTriggerAction).
pub(crate) fn is_trigger_action(db: &dyn salsa::Database, u: Global) -> bool {
    if !in_fragment_global(db, u) {
        return false;
    }
    let l = structure(db, u.file);
    let g = l.graph();
    let x = u.ix();
    g.metaclass(x).specializes(M::AcceptActionUsage)
        && owning_type(g, x).is_some_and(|t| g.metaclass(t).specializes(M::TransitionUsage))
        && transition_feature_kind(g, x) == Some("trigger")
}

/// The member element of a membership of the fragment: the element an OwningMembership owns,
/// else the one its name resolves to (KerML 8.3.2.4.5, 8.3.2.4.6).
fn membership_member(
    db: &dyn salsa::Database,
    project: Project,
    file: SourceFile,
    r: ElementIx,
) -> Option<Global> {
    let l = structure(db, file);
    let g = l.graph();
    if g.metaclass(r).specializes(M::OwningMembership) {
        return g.owned_related_elements(r).first().map(|e| at(file, *e));
    }
    end_of(db, project, at(file, r), sysml_model::Slot::Target)
}

/// SysML 8.3.18.9 `TransitionUsage::sourceFeature()`: the first member owned through a Membership
/// that is not a FeatureMembership that is a Feature whose featureTarget is an ActionUsage. Only
/// the membership of the written source is a candidate, not an alias in the transition's body
/// (`crate::resolve::transition_source_membership`, ADR 0028).
pub(crate) fn transition_source_feature(
    db: &dyn salsa::Database,
    project: Project,
    t: Global,
) -> Option<Global> {
    if !in_fragment_global(db, t) {
        return None;
    }
    let l = structure(db, t.file);
    let r = crate::resolve::transition_source_membership(l.graph(), t.ix())?;
    membership_member(db, project, t.file, r).filter(|f| {
        metaclass(db, *f).specializes(M::Feature)
            && metaclass(db, chain_target(db, project, *f)).specializes(M::ActionUsage)
    })
}

/// SysML 8.3.18.9 deriveTransitionUsageSource: `sourceFeature().featureTarget`. A transition that
/// writes no source (TargetTransitionUsage, GuardedTargetSuccession, DefaultTargetSuccession) has
/// the one its notation gives: "the closest lexically previous state usage", or the entry action
/// (7.18.3), in a state; the nearest lexically previous occurrence usage other than a transition
/// (7.17.5), in an action (ADR 0028).
pub(crate) fn transition_source(
    db: &dyn salsa::Database,
    project: Project,
    t: Global,
) -> Option<Global> {
    if !in_fragment_global(db, t) || !metaclass(db, t).specializes(M::TransitionUsage) {
        return None;
    }
    let l = structure(db, t.file);
    let g = l.graph();
    // A written source, even one that does not resolve to an action: no lexical fallback then.
    if crate::resolve::transition_source_membership(g, t.ix()).is_some() {
        return transition_source_feature(db, project, t).map(|f| chain_target(db, project, f));
    }
    let in_state = owning_type(g, t.ix()).is_some_and(|o| {
        let m = g.metaclass(o);
        m.specializes(M::StateDefinition) || m.specializes(M::StateUsage)
    });
    previous_occurrence(db, project, t, in_state)
}

/// The occurrence usage lexically previous to the member `x` of its namespace (SysML 7.17.4): the
/// member element of the nearest earlier membership that is an occurrence usage, skipping other
/// usages and conditional successions (transition usages). With `states`, the nearest state usage
/// or entry action instead (7.18.3).
pub(crate) fn previous_occurrence(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
    states: bool,
) -> Option<Global> {
    neighbor_occurrence(db, project, x, states, true)
}

/// The occurrence usage lexically next to the member `x` of its namespace: the usage that a
/// source succession leads to (SysML 8.2.2.9.3, 7.17.4).
pub(crate) fn next_occurrence(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> Option<Global> {
    neighbor_occurrence(db, project, x, false, false)
}

fn neighbor_occurrence(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
    states: bool,
    before: bool,
) -> Option<Global> {
    if !in_fragment_global(db, x) {
        return None;
    }
    let l = structure(db, x.file);
    let g = l.graph();
    let r = g.owning_relationship(x.ix())?;
    let ns = g.owning_related_element(r)?;
    let rels = g.owned_relationships(ns);
    let i = rels.iter().position(|o| *o == r)?;
    let candidates: Vec<ElementIx> = if before {
        rels[..i].iter().rev().copied().collect()
    } else {
        rels[i + 1..].to_vec()
    };
    candidates
        .into_iter()
        .filter(|o| g.metaclass(*o).specializes(M::Membership))
        .filter_map(|o| membership_member(db, project, x.file, o).map(|e| (o, e)))
        .find(|(o, e)| {
            let m = metaclass(db, *e);
            if states {
                m.specializes(M::StateUsage)
                    || (g.metaclass(*o).specializes(M::StateSubactionMembership)
                        && membership_kind(g, *o) == Some("entry"))
            } else {
                m.specializes(M::OccurrenceUsage) && !m.specializes(M::TransitionUsage)
            }
        })
        .map(|(_, e)| e)
}

/// The feature an end of a connector references (KerML 8.3.4.5.3 `relatedFeature`): the target
/// of its written ReferenceSubsetting, else of the one implied for it (`implied_end_reference`).
fn end_reference(db: &dyn salsa::Database, project: Project, end: Global) -> Option<Global> {
    let l = structure(db, end.file);
    let g = l.graph();
    g.owned_relationships(end.ix())
        .iter()
        .find(|r| g.metaclass(**r) == M::ReferenceSubsetting)
        .map(|r| end_of(db, project, at(end.file, *r), sysml_model::Slot::Target))
        .unwrap_or_else(|| implied_end_reference(db, project, end))
}

/// The feature that an end of a succession written without one is implied to reference (ADR
/// 0028): for the succession of a transition usage, the source of the transition
/// (checkTransitionUsageSuccessionSourceSpecialization, SysML 8.3.18.9); for a succession of the
/// succession shorthands (SourceSuccession, TargetSuccession), the occurrence usage lexically
/// previous to it for its first end and, for its second, the one it leads to (SysML 7.17.4).
pub(crate) fn implied_end_reference(
    db: &dyn salsa::Database,
    project: Project,
    end: Global,
) -> Option<Global> {
    if !in_fragment_global(db, end) {
        return None;
    }
    let l = structure(db, end.file);
    let g = l.graph();
    let e = end.ix();
    if !g.flag(e, Attr::IsEnd)
        || g.owned_relationships(e).iter().any(|r| {
            let m = g.metaclass(*r);
            m == M::ReferenceSubsetting || m == M::FeatureChaining
        })
    {
        return None;
    }
    let s = owning_type(g, e).filter(|s| g.metaclass(*s).specializes(M::Succession))?;
    let position = owned_features(g, s)
        .filter(|f| g.flag(*f, Attr::IsEnd))
        .position(|f| f == e)?;
    let owner = g
        .owning_relationship(s)
        .and_then(|r| g.owning_related_element(r));
    if let Some(t) = owner.filter(|t| g.metaclass(*t).specializes(M::TransitionUsage)) {
        return (position == 0)
            .then(|| transition_source(db, project, at(end.file, t)))
            .flatten();
    }
    if !g.metaclass(s).specializes(M::SuccessionAsUsage) {
        return None;
    }
    match position {
        0 => previous_occurrence(db, project, at(end.file, s), false),
        1 => next_occurrence(db, project, at(end.file, s)),
        _ => None,
    }
}

/// The features a succession of the fragment relates (KerML 8.3.4.5.3 `relatedFeature`), as
/// `end_reference` gives them, by end.
fn succession_ends(db: &dyn salsa::Database, project: Project, s: Global) -> Vec<Option<Global>> {
    let l = structure(db, s.file);
    let g = l.graph();
    owned_features(g, s.ix())
        .filter(|f| g.flag(*f, Attr::IsEnd))
        .map(|f| end_reference(db, project, at(s.file, f)))
        .collect()
}

/// `parameter` of a Behavior or Step (KerML 8.3.4.6.2, 8.3.4.6.3 `directedFeature`): its features
/// with a direction, the owned ones first, then the inherited ones, read on the queries of
/// resolution.
fn parameters(db: &dyn salsa::Database, project: Project, t: Global) -> Vec<Global> {
    if !in_fragment_global(db, t) {
        return Vec::new();
    }
    let directed = |x: &Global| {
        in_fragment_global(db, *x)
            && structure(db, x.file)
                .graph()
                .values(x.ix(), Attr::Direction)
                .next()
                .is_some()
    };
    let owned = owned_memberships(db, project, t.file, t.index);
    let inherited = crate::resolve::inherited_memberships(db, project, t.file, t.index, false);
    owned
        .iter()
        .chain(inherited.iter().filter(|e| !e.hidden))
        .filter(|e| metaclass(db, e.membership).specializes(M::FeatureMembership))
        .filter_map(|e| member_element(db, project, e))
        .filter(directed)
        .collect()
}

/// The receiver parameter of an accept action usage or a TriggerInvocationExpression (SysML 8.4.1
/// Table 33, checkAcceptActionUsageReceiverBindingConnector): the parameter named `receiver`, the
/// name `Transfers::AcceptPerformance` and the `Triggers` functions give it. The OCL's
/// `parameter->at(2)` depends on which inherited parameters the owned ones redefine, which the
/// parameters of an action node do not by position (ADR 0020), so it is read by role (ADR 0028).
pub(crate) fn receiver_parameter(
    db: &dyn salsa::Database,
    project: Project,
    x: Global,
) -> Option<Global> {
    parameters(db, project, x).into_iter().find(|p| {
        crate::resolve::effective_names(db, project, p.file, p.index)
            .0
            .as_deref()
            == Some("receiver")
    })
}

/// SysML 8.3.17.5 deriveAssignmentActionUsageReferent: the first member that is a Feature owned
/// through a membership that is not a FeatureMembership.
pub(crate) fn assignment_referent(
    db: &dyn salsa::Database,
    project: Project,
    a: Global,
) -> Option<Global> {
    if !in_fragment_global(db, a) {
        return None;
    }
    let l = structure(db, a.file);
    let g = l.graph();
    g.owned_relationships(a.ix())
        .iter()
        .filter(|r| {
            let m = g.metaclass(**r);
            m.specializes(M::Membership) && !m.specializes(M::FeatureMembership)
        })
        .filter_map(|r| membership_member(db, project, a.file, *r))
        .find(|f| metaclass(db, *f).specializes(M::Feature))
}

/// SysML 8.3.18.9 deriveTransitionUsageTriggerAction, first: the AcceptActionUsage a transition
/// usage owns through a TransitionFeatureMembership of kind trigger.
pub(crate) fn transition_trigger(g: &Graph, t: ElementIx) -> Option<ElementIx> {
    owned_features(g, t).find(|f| {
        g.metaclass(*f).specializes(M::AcceptActionUsage)
            && transition_feature_kind(g, *f) == Some("trigger")
    })
}

/// SysML 8.3.17.4 `ActionUsage::inputParameters()`: `input->select(f | f.owner = self)`: the
/// owned features with direction in or inout, in order, read on the structure: a parameter of an
/// action node is written with its direction (8.2.2.17; ADR 0027).
pub(crate) fn input_parameters(g: &Graph, x: ElementIx) -> Vec<ElementIx> {
    owned_features(g, x)
        .filter(|f| {
            matches!(
                g.values(*f, Attr::Direction).next(),
                Some(sysml_model::Value::Enumeration("in" | "inout"))
            )
        })
        .collect()
}

/// `endFeature` (KerML 8.3.3.1.10) as the derived property gives it: the owned end features,
/// then the inherited ones that an owned feature does not redefine.
pub(crate) fn all_end_features(
    db: &dyn salsa::Database,
    project: Project,
    t: Global,
) -> Vec<Global> {
    let owned = crate::resolve::owned_memberships(db, project, t.file, t.index);
    let inherited = crate::resolve::inherited_memberships(db, project, t.file, t.index, false);
    owned
        .iter()
        .chain(inherited.iter().filter(|e| !e.hidden))
        .filter(|e| metaclass(db, e.membership).specializes(M::FeatureMembership))
        .filter_map(|e| member_element(db, project, e))
        .filter(|x| {
            in_fragment_global(db, *x) && structure(db, x.file).graph().flag(x.ix(), Attr::IsEnd)
        })
        .collect()
}

/// The types of the other ends of an owned cross feature's end, if a Cartesian product of them
/// can be built: more than one other end, each typed. The product's factors are all their types,
/// in order (KerML 8.3.3.3.4 checkFeatureOwnedCrossFeatureTypeFeaturing `otherEnds.type`).
pub(crate) fn product_types(
    db: &dyn salsa::Database,
    project: Project,
    cross: Global,
) -> Option<Vec<Global>> {
    let others = other_ends(db, project, cross);
    if others.len() < 2 {
        return None;
    }
    let mut types = Vec::new();
    for o in others {
        let t = feature_type(db, project, o);
        if t.is_empty() {
            return None;
        }
        types.extend(t);
    }
    Some(types)
}

/// The other ends of the end that owns a cross feature, in order (KerML 8.3.3.3.4
/// checkFeatureOwnedCrossFeatureTypeFeaturing `otherEnds`).
pub(crate) fn other_ends(db: &dyn salsa::Database, project: Project, cross: Global) -> Vec<Global> {
    let l = structure(db, cross.file);
    let g = l.graph();
    let Some(e) = crossed_end(g, cross.ix()) else {
        return Vec::new();
    };
    let eg = at(cross.file, e);
    let Some(t) = owning_type(g, e) else {
        return Vec::new();
    };
    all_end_features(db, project, at(cross.file, t))
        .into_iter()
        .filter(|o| *o != eg)
        .collect()
}

/// The cross features of the features that the end owning a cross feature redefines (KerML
/// 8.3.3.3.4 `owner.ownedRedefinition.redefinedFeature->select(crossFeature() <> null)
/// .crossFeature()`).
pub(crate) fn redefined_cross_features(
    db: &dyn salsa::Database,
    project: Project,
    cross: Global,
) -> Vec<Global> {
    let l = structure(db, cross.file);
    let g = l.graph();
    let Some(e) = crossed_end(g, cross.ix()) else {
        return Vec::new();
    };
    let eg = at(cross.file, e);
    let written: Vec<Global> = g
        .owned_relationships(e)
        .iter()
        .filter(|r| g.metaclass(**r) == M::Redefinition)
        .filter_map(|r| end_of(db, project, at(cross.file, *r), sysml_model::Slot::Target))
        .collect();
    let implied = implied_redefinitions(db, project, cross.file, e.index() as u32);
    written
        .into_iter()
        .chain(implied.iter().map(|i| i.general))
        .filter(|r| *r != eg)
        .filter_map(|r| cross_feature(db, project, r))
        .filter(|c| *c != cross)
        .collect()
}

// ---- binding connectors (KerML 8.4.2, binding-connector constraints) ----

/// An end of an implied binding connector: a feature, or the chain of two features.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BindingEnd {
    /// The feature itself.
    Feature(Global),
    /// The feature chain `first.second` (KerML 8.3.3.3.4 `chainingFeature`).
    Chain(Global, Global),
}

/// How an implied binding connector is featured.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BindingFeaturing {
    /// Owned through a FeatureMembership, featured by its owner (an `ownedFeature`).
    Owner,
    /// Owned through an OwningMembership and featured by the featuring types of its owner
    /// (checkFeatureValueBindingConnector, a FeatureValue that is not initial).
    Copy,
    /// Owned through an OwningMembership and featured by the chain `Base::things::that.
    /// Occurrences::Occurrence::startShot` (an initial FeatureValue).
    StartShot,
}

/// A binding connector that a constraint implies, owned by the constrained element.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Binding {
    /// Its two ends, in order.
    pub ends: [BindingEnd; 2],
    /// How it is featured.
    pub featuring: BindingFeaturing,
}

settle!(settle_bindings, Vec<Binding>, (Project, SourceFile, u32));

fn no_bindings(
    _db: &dyn salsa::Database,
    _id: salsa::Id,
    _project: Project,
    _file: SourceFile,
    _x: u32,
) -> Vec<Binding> {
    Vec::new()
}

/// The binding connectors the binding-connector constraints imply for an element, in the order
/// of KerML's Table 11 (8.4.4.1). Each binds its first end to its second; the owner is the
/// constrained element (Table 11 Note 1). A fixpoint from none.
///
/// - KerML 8.3.4.8.8 checkInvocationExpressionBehaviorBindingConnector (Note 3): an invocation of a
///   type that is not a Function, nor a Feature typed by one, binds itself to its result.
/// - KerML 8.3.4.8.5 checkFeatureReferenceExpressionBindingConnector: the referent to the result.
/// - KerML 8.3.4.7.4 checkFunctionResultBindingConnector and 8.3.4.7.3
///   checkExpressionResultBindingConnector: the result to the result of each result expression.
/// - KerML 8.3.4.10.2 checkFeatureValueBindingConnector: a feature to the chain of the value of
///   each of its FeatureValues that is not a default and the value's result, featured as the
///   feature is or, for an initial value, by `that.startShot`.
#[salsa::tracked(returns(ref), cycle_initial = no_bindings, cycle_fn = settle_bindings)]
pub fn implied_bindings(
    db: &dyn salsa::Database,
    project: Project,
    file: SourceFile,
    x: u32,
) -> Vec<Binding> {
    if !crate::resolve::in_fragment(db, file, x) {
        return Vec::new();
    }
    let here = Global { file, index: x };
    let l = structure(db, file);
    let g = l.graph();
    let f = ix(x);
    let m = g.metaclass(f);
    let mut out = Vec::new();
    let owned = |a: BindingEnd, b: BindingEnd| Binding {
        ends: [a, b],
        featuring: BindingFeaturing::Owner,
    };
    let result = || *result_parameter(db, project, file, x);
    // checkInvocationExpressionBehaviorBindingConnector
    if invokes_non_function(db, project, here).is_some() {
        if let Some(r) = result() {
            out.push(owned(BindingEnd::Feature(here), BindingEnd::Feature(r)));
        }
    }
    // checkFeatureReferenceExpressionBindingConnector
    if m.specializes(M::FeatureReferenceExpression) {
        let referent = first_member_not(db, project, here, M::ParameterMembership)
            .filter(|r| metaclass(db, *r).specializes(M::Feature));
        if let (Some(t), Some(r)) = (referent, result()) {
            out.push(owned(BindingEnd::Feature(t), BindingEnd::Feature(r)));
        }
    }
    // checkFunctionResultBindingConnector, checkExpressionResultBindingConnector
    if m.specializes(M::Function) || m.specializes(M::Expression) {
        if let Some(r) = result() {
            for rel in g.owned_relationships(f) {
                if !g.metaclass(*rel).specializes(M::ResultExpressionMembership) {
                    continue;
                }
                let Some(e) = g.owned_related_elements(*rel).first() else {
                    continue;
                };
                if let Some(er) = *result_parameter(db, project, file, e.index() as u32) {
                    out.push(owned(BindingEnd::Feature(r), BindingEnd::Feature(er)));
                }
            }
        }
    }
    // SysML 8.3.18.9 checkTransitionUsageSuccessionBindingConnector and
    // checkTransitionUsageSourceBindingConnector: a transition usage owns (as members, featured as
    // the transition is; 8.4.14.3) a binding of its succession to
    // `TransitionPerformances::TransitionPerformance::transitionLink`, and one of its source to its
    // transitionLinkSource parameter (the first input parameter).
    if m.specializes(M::TransitionUsage) {
        let member = |a: Global, b: Global| Binding {
            ends: [BindingEnd::Feature(a), BindingEnd::Feature(b)],
            featuring: BindingFeaturing::Copy,
        };
        let succession = g
            .owned_relationships(f)
            .iter()
            .filter(|r| g.metaclass(**r).specializes(M::Membership))
            .filter_map(|r| g.owned_related_elements(*r).first())
            .find(|e| g.metaclass(**e).specializes(M::Succession));
        let link = *library(
            db,
            project,
            "TransitionPerformances::TransitionPerformance::transitionLink",
        );
        if let (Some(s), Some(l)) = (succession, link) {
            out.push(member(at(file, *s), l));
        }
        let source = transition_source(db, project, here);
        if let (Some(s), Some(p)) = (source, input_parameters(g, f).first()) {
            out.push(member(s, at(file, *p)));
        }
    }
    // SysML 8.3.17.2 checkAcceptActionUsageReceiverBindingConnector: an accept action usage whose
    // payloadArgument is a TriggerInvocationExpression owns a binding of its second parameter (its
    // receiver) to the invocation's second parameter, through the invocation when it is inherited.
    if m.specializes(M::AcceptActionUsage) {
        let invocation = input_parameters(g, f)
            .first()
            .and_then(|p| {
                g.owned_relationships(*p)
                    .iter()
                    .find(|r| g.metaclass(**r).specializes(M::FeatureValue))
            })
            .and_then(|r| g.owned_related_elements(*r).first().copied())
            .filter(|v| g.metaclass(*v).specializes(M::TriggerInvocationExpression));
        if let Some(i) = invocation {
            let ig = at(file, i);
            let receiver = receiver_parameter(db, project, here);
            let other = receiver_parameter(db, project, ig);
            if let (Some(r), Some(o)) = (receiver, other) {
                let end = if o.file == file && g.owner(o.ix()) == Some(i) {
                    BindingEnd::Feature(o)
                } else {
                    BindingEnd::Chain(ig, o)
                };
                out.push(owned(BindingEnd::Feature(r), end));
            }
        }
    }
    // SysML 8.3.21.10 checkSatisfyRequirementUsageBindingConnector: a satisfy requirement usage
    // written without `by` binds its subject parameter to `Base::things::that` (8.4.17.3). With
    // `by`, the binding of the subject's FeatureValue (checkFeatureValueBindingConnector, below)
    // binds it to the satisfying feature; a `bind` of the subject written in the usage or its
    // subject meets the constraint itself (ADR 0028).
    if m.specializes(M::SatisfyRequirementUsage) {
        let subject = g
            .owned_relationships(f)
            .iter()
            .filter(|r| g.metaclass(**r).specializes(M::SubjectMembership))
            .find_map(|r| g.owned_related_elements(*r).first().copied());
        if let Some(s) = subject {
            let valued = g
                .owned_relationships(s)
                .iter()
                .any(|r| g.metaclass(*r).specializes(M::FeatureValue))
                || binds_written(db, project, file, f, s)
                || binds_written(db, project, file, s, s);
            if let (false, Some(that)) = (valued, *library(db, project, "Base::things::that")) {
                out.push(owned(
                    BindingEnd::Feature(at(file, s)),
                    BindingEnd::Feature(that),
                ));
            }
        }
    }
    // checkFeatureValueBindingConnector
    if m.specializes(M::Feature) {
        for rel in g.owned_relationships(f) {
            if !g.metaclass(*rel).specializes(M::FeatureValue) || g.flag(*rel, Attr::IsDefault) {
                continue;
            }
            let Some(v) = g.owned_related_elements(*rel).first() else {
                continue;
            };
            let vg = at(file, *v);
            let Some(vr) = *result_parameter(db, project, file, vg.index) else {
                continue;
            };
            out.push(Binding {
                ends: [BindingEnd::Feature(here), BindingEnd::Chain(vg, vr)],
                featuring: if g.flag(*rel, Attr::IsInitial) {
                    BindingFeaturing::StartShot
                } else {
                    BindingFeaturing::Copy
                },
            });
        }
    }
    out
}
