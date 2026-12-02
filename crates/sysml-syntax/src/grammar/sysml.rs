// SPDX-License-Identifier: Apache-2.0
//! The SysML textual notation (SysML 8.2.2): the members of SysML bodies, on the names, bodies,
//! expressions and framework of the KerML grammar, which SysML shares (SysML 8.2.2.1).
//!
//! A member is decided by the keyword after its prefixes ([`deciding`]): `part def` starts a part
//! definition, `part` a part usage, `def` alone an extended definition, a name or a
//! specialization a usage without a keyword. The prefixes are then parsed in the grammar's order;
//! any left over are reported. Readings of the grammar are in ADR 0026.

use super::core::{at_typed_by, feature_specialization_part};
use super::expressions::{expression, non_feature_chain_primary};
use super::kernel::{
    connector_end, feature_value, first_ahead, flow_end, keyword, metadata_feature,
    payload_feature, payload_parameter, prefix_metadata_list,
};
use super::names::{body, identification, owned, owned_list, qualified_name_or_chain};
use super::root::{
    alias_member, comment, dependency, documentation, import, recover, textual_representation,
};
use super::{at_qualified_name, is_name, kernel, Context, VISIBILITY};
use crate::kinds::SyntaxKind as K;
use crate::parser::{Marker, Parser};

/// The prefix keywords of SysML definitions and usages, which can come before the keyword that
/// decides what a member is: RefPrefix and BasicUsagePrefix (SysML 8.2.2.6.2), EndUsagePrefix,
/// BasicDefinitionPrefix (8.2.2.6.1), and the occurrence prefixes (8.2.2.9).
pub(super) const PREFIX: &[K] = &[
    K::InKw,
    K::OutKw,
    K::InoutKw,
    K::DerivedKw,
    K::AbstractKw,
    K::VariationKw,
    K::ConstantKw,
    K::RefKw,
    K::EndKw,
    K::IndividualKw,
    K::SnapshotKw,
    K::TimesliceKw,
];

/// The keywords of the definitions with a `def` after them, and their node kinds and clauses.
fn definition_kind(keyword: K) -> Option<(K, &'static str)> {
    Some(match keyword {
        K::AttributeKw => (K::AttributeDefinition, "SysML 8.2.2.7"),
        K::EnumKw => (K::EnumerationDefinition, "SysML 8.2.2.8"),
        K::OccurrenceKw => (K::OccurrenceDefinition, "SysML 8.2.2.9.1"),
        K::ItemKw => (K::ItemDefinition, "SysML 8.2.2.10"),
        K::PartKw => (K::PartDefinition, "SysML 8.2.2.11"),
        K::PortKw => (K::PortDefinition, "SysML 8.2.2.12"),
        K::ConnectionKw => (K::ConnectionDefinition, "SysML 8.2.2.13.1"),
        K::InterfaceKw => (K::InterfaceDefinition, "SysML 8.2.2.14.1"),
        K::AllocationKw => (K::AllocationDefinition, "SysML 8.2.2.15"),
        K::FlowKw => (K::FlowDefinition, "SysML 8.2.2.16"),
        K::ActionKw => (K::ActionDefinition, "SysML 8.2.2.17.1"),
        K::StateKw => (K::StateDefinition, "SysML 8.2.2.18.1"),
        K::CalcKw => (K::CalculationDefinition, "SysML 8.2.2.19"),
        K::ConstraintKw => (K::ConstraintDefinition, "SysML 8.2.2.20"),
        K::RequirementKw => (K::RequirementDefinition, "SysML 8.2.2.21.1"),
        K::ConcernKw => (K::ConcernDefinition, "SysML 8.2.2.21.3"),
        K::CaseKw => (K::CaseDefinition, "SysML 8.2.2.22"),
        K::AnalysisKw => (K::AnalysisCaseDefinition, "SysML 8.2.2.23"),
        K::VerificationKw => (K::VerificationCaseDefinition, "SysML 8.2.2.24"),
        K::ViewKw => (K::ViewDefinition, "SysML 8.2.2.26.1"),
        K::ViewpointKw => (K::ViewpointDefinition, "SysML 8.2.2.26.3"),
        K::RenderingKw => (K::RenderingDefinition, "SysML 8.2.2.26.4"),
        K::MetadataKw => (K::MetadataDefinition, "SysML 8.2.2.27"),
        _ => return None,
    })
}

/// The keywords of the usages, and their node kinds and clauses. Some usages have two: the one
/// before a declaration, and the one before their ends with no declaration (`connection` and
/// `connect`). `succession flow` is told from `succession` by [`usage`].
fn usage_kind(keyword: K) -> Option<(K, &'static str)> {
    Some(match keyword {
        K::AttributeKw => (K::AttributeUsage, "SysML 8.2.2.7"),
        K::EnumKw => (K::EnumerationUsage, "SysML 8.2.2.8"),
        K::OccurrenceKw => (K::OccurrenceUsage, "SysML 8.2.2.9.2"),
        K::EventKw => (K::EventOccurrenceUsage, "SysML 8.2.2.9.2"),
        K::ItemKw => (K::ItemUsage, "SysML 8.2.2.10"),
        K::PartKw => (K::PartUsage, "SysML 8.2.2.11"),
        K::PortKw => (K::PortUsage, "SysML 8.2.2.12"),
        K::ConnectionKw | K::ConnectKw => (K::ConnectionUsage, "SysML 8.2.2.13.1"),
        K::BindingKw | K::BindKw => (K::BindingConnectorAsUsage, "SysML 8.2.2.13.2"),
        K::SuccessionKw | K::FirstKw => (K::SuccessionAsUsage, "SysML 8.2.2.13.3"),
        K::InterfaceKw => (K::InterfaceUsage, "SysML 8.2.2.14.2"),
        K::AllocationKw | K::AllocateKw => (K::AllocationUsage, "SysML 8.2.2.15"),
        K::FlowKw | K::MessageKw => (K::FlowUsage, "SysML 8.2.2.16"),
        K::ActionKw => (K::ActionUsage, "SysML 8.2.2.17.2"),
        K::PerformKw => (K::PerformActionUsage, "SysML 8.2.2.17.2"),
        K::MergeKw => (K::MergeNode, "SysML 8.2.2.17.3"),
        K::DecideKw => (K::DecisionNode, "SysML 8.2.2.17.3"),
        K::JoinKw => (K::JoinNode, "SysML 8.2.2.17.3"),
        K::ForkKw => (K::ForkNode, "SysML 8.2.2.17.3"),
        K::AcceptKw => (K::AcceptActionUsage, "SysML 8.2.2.17.4"),
        K::SendKw => (K::SendActionUsage, "SysML 8.2.2.17.4"),
        K::AssignKw => (K::AssignmentActionUsage, "SysML 8.2.2.17.5"),
        K::TerminateKw => (K::TerminateActionUsage, "SysML 8.2.2.17.6"),
        K::IfKw => (K::IfActionUsage, "SysML 8.2.2.17.7"),
        K::WhileKw | K::LoopKw => (K::WhileLoopActionUsage, "SysML 8.2.2.17.7"),
        K::ForKw => (K::ForLoopActionUsage, "SysML 8.2.2.17.7"),
        K::StateKw => (K::StateUsage, "SysML 8.2.2.18.2"),
        K::ExhibitKw => (K::ExhibitStateUsage, "SysML 8.2.2.18.2"),
        K::TransitionKw => (K::TransitionUsage, "SysML 8.2.2.18.3"),
        K::CalcKw => (K::CalculationUsage, "SysML 8.2.2.19"),
        K::ConstraintKw => (K::ConstraintUsage, "SysML 8.2.2.20"),
        K::AssertKw => (K::AssertConstraintUsage, "SysML 8.2.2.20"),
        K::RequirementKw => (K::RequirementUsage, "SysML 8.2.2.21.2"),
        K::SatisfyKw => (K::SatisfyRequirementUsage, "SysML 8.2.2.21.2"),
        K::ConcernKw => (K::ConcernUsage, "SysML 8.2.2.21.3"),
        K::CaseKw => (K::CaseUsage, "SysML 8.2.2.22"),
        K::AnalysisKw => (K::AnalysisCaseUsage, "SysML 8.2.2.23"),
        K::VerificationKw => (K::VerificationCaseUsage, "SysML 8.2.2.24"),
        K::UseKw => (K::UseCaseUsage, "SysML 8.2.2.25"),
        K::IncludeKw => (K::IncludeUseCaseUsage, "SysML 8.2.2.25"),
        K::ViewKw => (K::ViewUsage, "SysML 8.2.2.26.2"),
        K::ViewpointKw => (K::ViewpointUsage, "SysML 8.2.2.26.3"),
        K::RenderingKw => (K::RenderingUsage, "SysML 8.2.2.26.4"),
        _ => return None,
    })
}

/// The keyword kinds that occurrence usages have: OccurrenceUsagePrefix applies to them
/// (SysML 8.2.2.9.2).
fn is_occurrence_usage(kind: K) -> bool {
    matches!(
        kind,
        K::OccurrenceUsage
            | K::EventOccurrenceUsage
            | K::ItemUsage
            | K::PartUsage
            | K::PortUsage
            | K::ConnectionUsage
            | K::InterfaceUsage
            | K::AllocationUsage
            | K::FlowUsage
            | K::SuccessionFlowUsage
            | K::StateUsage
            | K::ExhibitStateUsage
            | K::CalculationUsage
            | K::ConstraintUsage
            | K::AssertConstraintUsage
            | K::RequirementUsage
            | K::SatisfyRequirementUsage
            | K::ConcernUsage
            | K::CaseUsage
            | K::AnalysisCaseUsage
            | K::VerificationCaseUsage
            | K::UseCaseUsage
            | K::IncludeUseCaseUsage
            | K::ViewUsage
            | K::ViewpointUsage
            | K::RenderingUsage
    ) || is_action_usage(kind)
}

/// The action usages that are ActionBehaviorMembers or ActionNodeMembers (SysML 8.2.2.17).
fn is_action_usage(kind: K) -> bool {
    kind == K::ActionUsage || kind == K::PerformActionUsage || is_action_node(kind)
}

/// The ActionNodes (SysML 8.2.2.17.2), which only action bodies have, and state bodies as the
/// specification's examples write them (ADR 0026).
fn is_action_node(kind: K) -> bool {
    matches!(
        kind,
        K::MergeNode
            | K::DecisionNode
            | K::JoinNode
            | K::ForkNode
            | K::AcceptActionUsage
            | K::SendActionUsage
            | K::AssignmentActionUsage
            | K::TerminateActionUsage
            | K::IfActionUsage
            | K::WhileLoopActionUsage
            | K::ForLoopActionUsage
    )
}

/// Whether a UsageDeclaration (SysML 8.2.2.6.2) can start with `kind`: an Identification or a
/// FeatureSpecializationPart (8.2.2.6.5).
fn at_usage_declaration(p: &Parser, n: usize) -> bool {
    let kind = p.peek(n);
    is_name(kind)
        || at_typed_by(p, n)
        || matches!(
            kind,
            K::Lt
                | K::ColonGt
                | K::SubsetsKw
                | K::ColonColonGt
                | K::ReferencesKw
                | K::FatArrow
                | K::CrossesKw
                | K::ColonGtGt
                | K::RedefinesKw
                | K::LBracket
                | K::OrderedKw
                | K::NonuniqueKw
        )
}

/// What a member is, from the token that decides it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Production {
    Package,
    Dependency,
    Comment,
    Documentation,
    TextualRepresentation,
    Alias,
    Import,
    Filter,
    /// A definition: a keyword and `def`, or `def` alone.
    Definition,
    /// `@` or `metadata`.
    MetadataUsage,
    /// A usage with a keyword.
    Usage,
    /// A usage that starts with its declaration: a name, a specialization, a multiplicity.
    Declaration,
}

/// The position of the token that decides the member at the current token, past its visibility,
/// `variant`, its prefix keywords and its prefix metadata, and whether there were prefixes.
fn deciding(p: &Parser) -> (usize, bool) {
    let mut n = usize::from(p.at_any(VISIBILITY));
    if p.peek(n) == K::VariantKw {
        n += 1;
    }
    let mut prefixed = false;
    loop {
        let k = p.peek(n);
        if PREFIX.contains(&k) {
            n += 1;
        } else if k == K::Hash {
            n += 1;
            if p.peek(n) == K::Dollar {
                n += 2;
            }
            if is_name(p.peek(n)) {
                n += 1;
            }
            while matches!(p.peek(n), K::ColonColon | K::Dot) && is_name(p.peek(n + 1)) {
                n += 2;
            }
        } else {
            return (n, prefixed);
        }
        prefixed = true;
    }
}

/// The production that the deciding token, the `n`-th ahead, starts.
fn production(p: &Parser, n: usize, prefixed: bool) -> Option<Production> {
    use Production as P;
    let (k, next) = (p.peek(n), p.peek(n + 1));
    Some(match k {
        K::PackageKw | K::StandardKw | K::LibraryKw => P::Package,
        K::DependencyKw => P::Dependency,
        K::CommentKw | K::LocaleKw | K::RegularComment => P::Comment,
        K::DocKw => P::Documentation,
        K::RepKw | K::LanguageKw => P::TextualRepresentation,
        K::AliasKw => P::Alias,
        K::ImportKw => P::Import,
        K::FilterKw => P::Filter,
        K::DefKw => P::Definition,
        _ if definition_kind(k).is_some() && next == K::DefKw => P::Definition,
        // `use case def` (8.2.2.25).
        K::UseKw if next == K::CaseKw && p.peek(n + 2) == K::DefKw => P::Definition,
        // `not satisfy` (8.2.2.21.2, ADR 0026).
        K::NotKw if next == K::SatisfyKw => P::Usage,
        K::MetadataKw | K::At => P::MetadataUsage,
        _ if usage_kind(k).is_some() => P::Usage,
        _ if at_usage_declaration(p, n) => P::Declaration,
        // `ref;` or `in x { }`: prefixes and the completion of a usage without a declaration.
        K::Semicolon | K::LBrace | K::Eq | K::ColonEq | K::DefaultKw if prefixed => P::Declaration,
        _ => return None,
    })
}

/// Whether a member can start at the current token: where recovery stops. A usage that starts
/// with its declaration is not a stop, since its tokens are as likely to be the rest of a broken
/// member.
pub(super) fn at_member_start(p: &Parser) -> bool {
    let k = p.current();
    VISIBILITY.contains(&k)
        || PREFIX.contains(&k)
        || matches!(
            k,
            K::Hash
                | K::ThenKw
                | K::VariantKw
                | K::EntryKw
                | K::DoKw
                | K::ExitKw
                | K::ElseKw
                | K::TransitionKw
                | K::ReturnKw
                | K::SubjectKw
                | K::ActorKw
                | K::StakeholderKw
                | K::AssumeKw
                | K::RequireKw
                | K::FrameKw
                | K::VerifyKw
                | K::ObjectiveKw
                | K::RenderKw
                | K::ExposeKw
        )
        || !matches!(
            production(p, 0, false),
            None | Some(Production::Declaration)
        )
}

/// A member of a SysML body: PackageBodyElement (SysML 8.2.2.5.1), DefinitionBodyItem (8.2.2.6.1),
/// an enumeration body element (8.2.2.8), a metadata body element (8.2.2.27) or the annotation of
/// a relationship body (8.2.2.2). Consumes a token unless it is at the `}` that closes the body.
pub(super) fn member(p: &mut Parser, context: Context) {
    use Production as P;
    let after_entry = p.after_entry();
    p.set_after_entry(false);
    // A `then` with no member after it, after its MemberPrefix: below.
    let target = |p: &Parser, n: usize| {
        p.peek(n) == K::ThenKw && behavior_body(context) && at_target(p, n + 1)
    };
    let skip = usize::from(p.at_any(VISIBILITY));
    // SourceSuccessionMember (8.2.2.9.3): `then` before an occurrence usage member.
    let then = p.at(K::ThenKw) && !target(p, skip);
    if then {
        let s = p.start();
        if !definition_body(context) {
            p.error(
                "syntax::misplaced-member",
                "only a definition or usage body can have `then`",
                Some("SysML 8.2.2.9.3"),
            );
        }
        p.bump();
        s.complete(p, K::SourceSuccession);
        if p.at(K::RBrace) || p.at_eof() {
            p.error(
                "syntax::expected-member",
                "expected an occurrence usage after `then`",
                Some("SysML 8.2.2.9.3"),
            );
            return;
        }
    }
    let m = p.start();
    // MemberPrefix (8.2.2.5.1).
    let visible = p.at_any(VISIBILITY);
    if visible {
        if context == Context::Relationship {
            p.error(
                "syntax::misplaced-visibility",
                "an element in a relationship body has no visibility",
                Some("SysML 8.2.2.2"),
            );
        }
        p.bump();
    }
    // ActionTargetSuccessionMember and EntryTransitionMember, `MemberPrefix` and a `then` with no
    // member after it: in an action body, a TargetSuccession (8.2.2.17.8); in a state body, an
    // EntryTransitionMember after the entry action (8.2.2.18.1), or else a TargetTransitionUsage
    // (8.2.2.18.3).
    if target(p, 0) {
        p.bump();
        if context == Context::State && !after_entry {
            transition_succession_after_then(p);
            body(p, Context::Action, "SysML 8.2.2.18.3");
            m.complete(p, K::TransitionUsage);
        } else {
            connector_end(p, "SysML 8.2.2.17.8");
            if context == Context::State {
                p.expect(K::Semicolon, "syntax::expected-token", "SysML 8.2.2.18.1");
                p.set_after_entry(true);
            } else {
                body(p, Context::Type, "SysML 8.2.2.17.8");
            }
            m.complete(p, K::SuccessionAsUsage);
        }
        return;
    }
    // ReturnParameterMember (8.2.2.19): `MemberPrefix? 'return' UsageElement`, in a calculation
    // body, and in a case body, since a case is a calculation (ADR 0026).
    let returned = p.at(K::ReturnKw);
    if returned {
        if !matches!(context, Context::Calculation | Context::Case) {
            p.error(
                "syntax::misplaced-member",
                "only a calculation or case body has a return parameter",
                Some("SysML 8.2.2.19"),
            );
        }
        p.bump();
    }
    // VariantUsageMember (8.2.2.6.1): `MemberPrefix 'variant' VariantUsageElement`.
    let variant = p.at(K::VariantKw);
    if variant {
        if !definition_body(context) {
            p.error(
                "syntax::misplaced-member",
                "only a definition or usage body can have a variant",
                Some("SysML 8.2.2.6.1"),
            );
        }
        p.bump();
    }
    let (n, prefixed) = deciding(p);
    let k = p.peek(n);
    let production = production(p, n, prefixed);
    if returned && !matches!(production, Some(P::Usage | P::Declaration)) {
        p.error(
            "syntax::expected-member",
            "expected a usage after `return`",
            Some("SysML 8.2.2.19"),
        );
        recover(p, m);
        return;
    }
    if then {
        if production.is_none() {
            p.error(
                "syntax::expected-member",
                "expected an occurrence usage after `then`",
                Some("SysML 8.2.2.9.3"),
            );
            recover(p, m);
            return;
        }
        if !follows_then(p, n, production, context) {
            p.error(
                "syntax::misplaced-member",
                "only an occurrence usage can follow `then`",
                Some("SysML 8.2.2.9.3"),
            );
        }
    }
    // The members of action and state bodies that start with a keyword other than a usage's,
    // after their MemberPrefix.
    if !variant && !prefixed && !returned {
        match (context, p.current()) {
            // SubjectMember (8.2.2.21.1, 8.2.2.22): `MemberPrefix 'subject'
            // UsageExtensionKeyword* Usage`, a reference usage.
            (Context::Requirement | Context::Case, K::SubjectKw) => {
                keyword_usage(p, m, K::ReferenceUsage, "SysML 8.2.2.21.1");
                return;
            }
            // ActorMember and StakeholderMember (8.2.2.21.1): `MemberPrefix ( 'actor' |
            // 'stakeholder' ) UsageExtensionKeyword* Usage`, part usages.
            (Context::Requirement | Context::Case, K::ActorKw)
            | (Context::Requirement, K::StakeholderKw) => {
                keyword_usage(p, m, K::PartUsage, "SysML 8.2.2.21.1");
                return;
            }
            // RequirementConstraintMember (8.2.2.21.1): `MemberPrefix? ( 'assume' | 'require' )
            // ( OwnedReferenceSubsetting FeatureSpecializationPart? RequirementBody | (
            // UsageExtensionKeyword* 'constraint' | UsageExtensionKeyword+ )
            // ConstraintUsageDeclaration CalculationBody )`.
            (Context::Requirement, K::AssumeKw | K::RequireKw) => {
                let clause = "SysML 8.2.2.21.1";
                p.bump();
                if referenced_or_declared(p, K::ConstraintKw, true, clause) {
                    body(p, Context::Calculation, clause);
                } else {
                    body(p, Context::Requirement, clause);
                }
                m.complete(p, K::ConstraintUsage);
                return;
            }
            // FramedConcernMember (8.2.2.21.1): `MemberPrefix? 'frame'` and a concern, referenced
            // or declared, with the body of a concern (ADR 0026).
            (Context::Requirement, K::FrameKw) => {
                let clause = "SysML 8.2.2.21.1";
                p.bump();
                referenced_or_declared(p, K::ConcernKw, true, clause);
                body(p, Context::Requirement, clause);
                m.complete(p, K::ConcernUsage);
                return;
            }
            // RequirementVerificationMember (8.2.2.24): `MemberPrefix 'verify'` and a requirement,
            // referenced or declared, and its RequirementBody.
            (Context::Requirement, K::VerifyKw) => {
                let clause = "SysML 8.2.2.24";
                p.bump();
                referenced_or_declared(p, K::RequirementKw, true, clause);
                body(p, Context::Requirement, clause);
                m.complete(p, K::RequirementUsage);
                return;
            }
            // ObjectiveMember (8.2.2.22): `MemberPrefix 'objective' UsageExtensionKeyword*
            // ConstraintUsageDeclaration RequirementBody`.
            (Context::Case, K::ObjectiveKw) => {
                let clause = "SysML 8.2.2.22";
                p.bump();
                prefix_metadata_list(p);
                usage_declaration(p);
                feature_value(p);
                body(p, Context::Requirement, clause);
                m.complete(p, K::RequirementUsage);
                return;
            }
            // ViewRenderingMember (8.2.2.26.1): `MemberPrefix 'render'` and a rendering, referenced
            // with a UsageBody, or declared as a Usage.
            (Context::ViewDefinition | Context::View, K::RenderKw) => {
                let clause = "SysML 8.2.2.26.1";
                p.bump();
                referenced_or_declared(p, K::RenderingKw, true, clause);
                body(p, Context::Type, clause);
                m.complete(p, K::RenderingUsage);
                return;
            }
            // Expose (8.2.2.26.2): `'expose' ( MembershipExpose | NamespaceExpose )
            // RelationshipBody`, which have the forms of the imports.
            (Context::View, K::ExposeKw) => {
                let clause = "SysML 8.2.2.26.2";
                if visible {
                    p.error(
                        "syntax::misplaced-visibility",
                        "an expose has no visibility",
                        Some(clause),
                    );
                }
                p.bump();
                if p.at(K::AllKw) {
                    // MembershipExpose and NamespaceExpose have no ImportPrefix.
                    p.error(
                        "syntax::misplaced-prefix",
                        "an expose has no `all`",
                        Some(clause),
                    );
                }
                super::root::import_part(p, clause);
                body(p, Context::Relationship, "SysML 8.2.2.26.2");
                m.complete(p, K::Expose);
                return;
            }
            // The members above in a body that does not have them.
            (_, keyword) if body_keyword(keyword).is_some() => {
                let (message, clause) = body_keyword(keyword).unwrap_or_default();
                p.error("syntax::misplaced-member", message, Some(clause));
                recover(p, m);
                return;
            }
            (Context::State, K::EntryKw | K::DoKw | K::ExitKw) => {
                state_subaction(p, m);
                return;
            }
            // Relationship, enumeration and metadata bodies report them below.
            (_, K::FirstKw) if !restricted_body(context) => {
                first_member(p, m, context);
                return;
            }
            (_, K::IfKw) if behavior_body(context) => {
                if_member(p, m, context, after_entry);
                return;
            }
            (_, K::ElseKw) if action_body(context) => {
                // DefaultTargetSuccession (8.2.2.17.8): `'else' TransitionSuccessionMember`.
                p.bump();
                transition_succession_after_then(p);
                body(p, Context::Type, "SysML 8.2.2.17.8");
                m.complete(p, K::TransitionUsage);
                return;
            }
            (Context::State, K::AcceptKw) => {
                state_accept(p, m);
                return;
            }
            (_, K::TransitionKw) if !restricted_body(context) => {
                if context != Context::State {
                    p.error(
                        "syntax::misplaced-member",
                        "only a state body has transitions",
                        Some("SysML 8.2.2.18.1"),
                    );
                }
                transition_usage(p, m);
                return;
            }
            _ => {}
        }
    }
    match (context, production) {
        // The body of a relationship has only annotations (8.2.2.2).
        (
            Context::Relationship,
            Some(P::Comment | P::Documentation | P::TextualRepresentation | P::MetadataUsage),
        ) => {}
        (Context::Relationship, _) => {
            p.error(
                "syntax::misplaced-member",
                "a relationship body has only comments, documentation, textual representations \
                 and metadata",
                Some("SysML 8.2.2.2"),
            );
            recover(p, m);
            return;
        }
        // An enumeration body has annotations and enumerated values (8.2.2.8).
        (
            Context::Enumeration,
            Some(P::Comment | P::Documentation | P::TextualRepresentation | P::MetadataUsage),
        ) => {}
        (Context::Enumeration, Some(P::Declaration)) | (Context::Enumeration, Some(P::Usage))
            if k == K::EnumKw || production == Some(P::Declaration) =>
        {
            enumerated_value(p, m);
            return;
        }
        (Context::Enumeration, _) => {
            p.error(
                "syntax::misplaced-member",
                "an enumeration body has only enumerated values and annotations",
                Some("SysML 8.2.2.8"),
            );
            recover(p, m);
            return;
        }
        // A feature of a metadata body redefines one of the metadata's (8.2.2.27).
        (Context::Metadata, Some(P::Declaration)) => {
            metadata_body_usage(p, m);
            return;
        }
        (Context::Metadata, Some(P::Usage)) => {
            p.error(
                "syntax::misplaced-member",
                "a metadata body has only definitions and the features it redefines",
                Some("SysML 8.2.2.27"),
            );
        }
        _ => {}
    }
    if variant && !matches!(production, Some(P::Usage | P::Declaration)) {
        p.error(
            "syntax::misplaced-member",
            "a variant is a usage",
            Some("SysML 8.2.2.6.1"),
        );
    }
    match production {
        Some(P::Package) => kernel::package(p, m),
        Some(P::Dependency) => dependency(p, m),
        Some(P::Comment) => comment(p, m),
        Some(P::Documentation) => documentation(p, m),
        Some(P::TextualRepresentation) => textual_representation(p, m),
        Some(P::Alias) => alias_member(p, m),
        Some(P::Import) => import(p, m, visible),
        // A root namespace has package members (8.2.2.5.1), filters included.
        Some(P::Filter) if context == Context::Namespace => {
            kernel::element_filter(p, m, Context::Package)
        }
        Some(P::Filter) => kernel::element_filter(p, m, context),
        Some(P::Definition) => definition(p, m),
        Some(P::MetadataUsage) => metadata_feature(p, m),
        Some(P::Declaration) if variant && !prefixed && !p.at(K::Lt) => variant_reference(p, m),
        Some(P::Usage | P::Declaration) => usage(p, m, context),
        None => {
            p.error(
                "syntax::expected-member",
                "expected a package member",
                Some("SysML 8.2.2.5.1"),
            );
            recover(p, m);
        }
    }
}

/// The bodies of definitions and usages, which have the members of DefinitionBodyItem
/// (8.2.2.6.1): `then`, variants.
fn definition_body(context: Context) -> bool {
    matches!(
        context,
        Context::Type
            | Context::Interface
            | Context::Action
            | Context::State
            | Context::Calculation
            | Context::Requirement
            | Context::Case
            | Context::ViewDefinition
            | Context::View
    )
}

/// The bodies that have the members of an action body, ActionBodyItem (8.2.2.17.1): action,
/// calculation (8.2.2.19) and case (8.2.2.22) bodies.
fn action_body(context: Context) -> bool {
    matches!(
        context,
        Context::Action | Context::Calculation | Context::Case
    )
}

/// The bodies that have only some members, and report the others: relationship (8.2.2.2),
/// enumeration (8.2.2.8) and metadata (8.2.2.27) bodies.
fn restricted_body(context: Context) -> bool {
    matches!(
        context,
        Context::Relationship | Context::Enumeration | Context::Metadata
    )
}

/// The bodies of actions and states (8.2.2.17.1, 8.2.2.18.1).
fn behavior_body(context: Context) -> bool {
    action_body(context) || context == Context::State
}

/// Whether the `n`-th token ahead, after a `then`, starts the target of a succession rather than
/// a member: it is neither a MemberPrefix, a prefix, prefix metadata nor the keyword of a usage
/// (SysML 8.2.2.17.8). `then a;` is a succession to `a`, `then action a;` a member after a
/// SourceSuccessionMember (ADR 0026).
fn at_target(p: &Parser, n: usize) -> bool {
    let k = p.peek(n);
    !(VISIBILITY.contains(&k)
        || PREFIX.contains(&k)
        || matches!(k, K::Hash | K::At | K::VariantKw | K::RBrace | K::Eof)
        || usage_kind(k).is_some()
        || (k == K::NotKw && p.peek(n + 1) == K::SatisfyKw))
}

/// Whether the member whose deciding token is the `n`-th ahead is an OccurrenceUsageElement, which
/// a SourceSuccessionMember precedes (SysML 8.2.2.9.3): an occurrence usage by its keyword
/// (`succession flow` a SuccessionFlowUsage, 8.2.2.16), or an IndividualUsage or PortionUsage
/// (8.2.2.9.2) by its prefix. In an interface body, a DefaultInterfaceEnd too (8.2.2.14.1).
fn follows_then(p: &Parser, n: usize, production: Option<Production>, context: Context) -> bool {
    match production {
        Some(Production::Usage) => {
            (p.peek(n) == K::SuccessionKw && p.peek(n + 1) == K::FlowKw)
                // `not satisfy` (8.2.2.21.2, ADR 0026).
                || (p.peek(n) == K::NotKw && p.peek(n + 1) == K::SatisfyKw)
                || usage_kind(p.peek(n)).is_some_and(|(k, _)| is_occurrence_usage(k))
        }
        Some(Production::Declaration) => (0..n).any(|i| match p.peek(i) {
            K::IndividualKw | K::SnapshotKw | K::TimesliceKw => true,
            K::EndKw => context == Context::Interface,
            _ => false,
        }),
        _ => false,
    }
}

/// Report what is left of the prefixes, which the element does not allow here or in this order.
fn misplaced(p: &mut Parser, clause: &'static str) {
    super::root::misplaced_prefixes(p, clause);
}

/// A definition (SysML 8.2.2.6.1, 8.2.2.7–8.2.2.12, 8.2.2.27):
///
/// ```text
/// DefinitionPrefix keyword 'def' Definition
/// OccurrenceDefinitionPrefix ( 'occurrence' | 'item' | 'part' ) 'def' Definition
/// BasicDefinitionPrefix? 'individual' DefinitionExtensionKeyword* 'def' Definition
/// DefinitionExtensionKeyword* 'enum' 'def' DefinitionDeclaration EnumerationBody
/// 'abstract'? DefinitionExtensionKeyword* 'metadata' 'def' Definition
/// BasicDefinitionPrefix? DefinitionExtensionKeyword+ 'def' Definition
/// ```
///
/// where DefinitionPrefix is `( 'abstract' | 'variation' )? PrefixMetadataMember*`, and
/// OccurrenceDefinitionPrefix also allows `'individual'` before the prefix metadata.
fn definition(p: &mut Parser, m: Marker) {
    let basic = p.at(K::AbstractKw) || p.at(K::VariationKw);
    let variation = p.at(K::VariationKw);
    if basic {
        p.bump();
    }
    let individual = p.eat(K::IndividualKw);
    let extended = prefix_metadata_list(p);
    misplaced(p, "SysML 8.2.2.6.1");
    let (kind, clause) = match definition_kind(p.current()) {
        // UseCaseDefinition (8.2.2.25): `'use' 'case' 'def'`.
        None if p.at(K::UseKw) && p.nth_at(1, K::CaseKw) && p.nth_at(2, K::DefKw) => {
            p.bump();
            p.bump();
            (K::UseCaseDefinition, "SysML 8.2.2.25")
        }
        Some(found) if p.nth_at(1, K::DefKw) => {
            p.bump();
            found
        }
        _ if individual => (K::OccurrenceDefinition, "SysML 8.2.2.9.1"),
        _ => {
            if !extended {
                p.error(
                    "syntax::expected-token",
                    "expected a definition keyword before `def`",
                    Some("SysML 8.2.2.27"),
                );
            }
            (K::Definition, "SysML 8.2.2.27")
        }
    };
    // The prefixes each definition allows.
    // OccurrenceDefinitionPrefix (8.2.2.9.1) and the definitions that have it.
    let allowed_individual = matches!(
        kind,
        K::OccurrenceDefinition
            | K::ItemDefinition
            | K::PartDefinition
            | K::ConnectionDefinition
            | K::InterfaceDefinition
            | K::AllocationDefinition
            | K::FlowDefinition
            | K::ActionDefinition
            | K::StateDefinition
            | K::CalculationDefinition
            | K::ConstraintDefinition
            | K::RequirementDefinition
            | K::ConcernDefinition
            | K::CaseDefinition
            | K::AnalysisCaseDefinition
            | K::VerificationCaseDefinition
            | K::UseCaseDefinition
            | K::ViewDefinition
            | K::ViewpointDefinition
            | K::RenderingDefinition
    );
    if individual && !allowed_individual {
        p.error(
            "syntax::misplaced-prefix",
            "only an occurrence definition can be `individual`",
            Some(clause),
        );
    }
    if basic && kind == K::EnumerationDefinition {
        p.error(
            "syntax::misplaced-prefix",
            "an enumeration definition cannot be `abstract` or `variation`",
            Some(clause),
        );
    }
    if variation && kind == K::MetadataDefinition {
        p.error(
            "syntax::misplaced-prefix",
            "a metadata definition cannot be `variation`",
            Some(clause),
        );
    }
    p.expect(K::DefKw, "syntax::expected-token", clause);
    // DefinitionDeclaration (8.2.2.6.1): `Identification SubclassificationPart?`.
    identification(p);
    if p.at(K::ColonGt) || p.at(K::SpecializesKw) {
        // SubclassificationPart (8.2.2.6.5).
        p.bump();
        owned_list(p, K::OwnedSubclassification, false, "SysML 8.2.2.6.5");
    }
    match kind {
        K::EnumerationDefinition => body(p, Context::Enumeration, clause),
        // InterfaceBody (8.2.2.14.1).
        K::InterfaceDefinition => body(p, Context::Interface, clause),
        // ActionBody (8.2.2.17.1).
        K::ActionDefinition => body(p, Context::Action, clause),
        // StateDefBody (8.2.2.18.1).
        K::StateDefinition => state_body(p, clause),
        _ => body(p, body_context(kind), clause),
    }
    m.complete(p, kind);
}

/// The kind of a usage without a keyword, from its prefixes.
#[derive(Default)]
struct Prefixes {
    /// `end`.
    end: bool,
    /// `ref`.
    reference: bool,
    /// `individual`.
    individual: bool,
    /// `snapshot` or `timeslice`.
    portion: bool,
    /// Prefix metadata.
    extended: bool,
}

/// A usage (SysML 8.2.2.6.2–8.2.2.12, 8.2.2.27): its prefixes, its keyword if any, and
/// `Usage = UsageDeclaration UsageCompletion`:
///
/// ```text
/// UsagePrefix 'attribute' Usage            UsagePrefix 'enum' Usage
/// OccurrenceUsagePrefix keyword Usage      ( EndUsagePrefix | RefPrefix ) 'ref' Usage
/// RefPrefix Usage                          UnextendedUsagePrefix UsageExtensionKeyword+ Usage
/// BasicUsagePrefix 'individual' UsageExtensionKeyword* Usage
/// BasicUsagePrefix 'individual'? PortionKind UsageExtensionKeyword* Usage
/// OccurrenceUsagePrefix 'event' ( OwnedReferenceSubsetting FeatureSpecializationPart?
///                               | 'occurrence' UsageDeclaration? ) UsageCompletion
/// ```
///
/// and the connections, interfaces, allocations and flows of 8.2.2.13–8.2.2.16, whose
/// declarations are in [`connector_usage`]. An `end` is allowed before an occurrence usage and a
/// usage without a keyword too, as the standard libraries write them (ADR 0026). In an interface
/// body, `end` and a usage without a keyword is a port usage, DefaultInterfaceEnd (8.2.2.14.1).
fn usage(p: &mut Parser, m: Marker, context: Context) {
    let start = p.position();
    let mut prefixes = Prefixes {
        end: p.at(K::EndKw),
        ..Prefixes::default()
    };
    if prefixes.end {
        // EndUsagePrefix (8.2.2.6.2): `'end' OwnedCrossFeatureMember?`.
        p.bump();
        end_cross_feature(p);
        // `( EndUsagePrefix | RefPrefix ) 'ref' Usage` (8.2.2.6.3): `end x ref y`.
        prefixes.reference = p.eat(K::RefKw);
    } else {
        prefixes.reference = basic_usage_prefix(p);
    }
    // The occurrence prefixes (8.2.2.9.2): `'individual'? PortionKind?`.
    prefixes.individual = p.eat(K::IndividualKw);
    if p.at(K::SnapshotKw) || p.at(K::TimesliceKw) {
        p.bump();
        prefixes.portion = true;
    }
    prefixes.extended = prefix_metadata_list(p);
    misplaced(p, "SysML 8.2.2.6.2");
    let prefixed = p.position() != start;
    // SatisfyRequirementUsage (8.2.2.21.2): `'assert'? 'not'? 'satisfy'`, as 7.21.4 writes it
    // (ADR 0026).
    if p.at(K::NotKw) && p.nth_at(1, K::SatisfyKw) {
        p.bump();
    }
    let token = p.current();
    let keyword = usage_kind(token);
    // The places a usage cannot be, reported at its keyword.
    match keyword {
        Some((K::TransitionUsage, clause)) => {
            if prefixed {
                p.error(
                    "syntax::misplaced-prefix",
                    "a transition has no prefixes",
                    Some(clause),
                );
            }
            if context != Context::State {
                p.error(
                    "syntax::misplaced-member",
                    "only a state body has transitions",
                    Some("SysML 8.2.2.18.1"),
                );
            }
        }
        Some((kind, _)) if is_action_node(kind) && !behavior_body(context) => {
            p.error(
                "syntax::misplaced-member",
                "only an action or state body has action nodes",
                Some("SysML 8.2.2.17.1"),
            );
        }
        // A GuardedSuccession (8.2.2.17.8): an `if` before the `then`.
        Some((K::SuccessionAsUsage, _))
            if !action_body(context)
                && !p.nth_at(1, K::FlowKw)
                && first_ahead(p, &[K::IfKw, K::ThenKw]) == Some(K::IfKw) =>
        {
            p.error(
                "syntax::misplaced-member",
                "only an action body has a guarded succession",
                Some("SysML 8.2.2.17.1"),
            );
        }
        _ => {}
    }
    let (kind, clause) = match keyword {
        // SuccessionFlowUsage (8.2.2.16): `'succession' 'flow'`.
        Some(_) if token == K::SuccessionKw && p.nth_at(1, K::FlowKw) => {
            p.bump();
            p.bump();
            (K::SuccessionFlowUsage, "SysML 8.2.2.16")
        }
        Some(found) => {
            p.bump();
            found
        }
        None if prefixes.reference => (K::ReferenceUsage, "SysML 8.2.2.6.3"),
        // IndividualUsage and PortionUsage (8.2.2.9.2).
        None if prefixes.individual || prefixes.portion => (K::OccurrenceUsage, "SysML 8.2.2.9.2"),
        // InterfaceBodyItem (8.2.2.14.1) has no ExtendedUsage.
        None if prefixes.extended && context == Context::Interface => {
            p.error(
                "syntax::misplaced-member",
                "an interface body has no usage with only an extension keyword",
                Some("SysML 8.2.2.14.1"),
            );
            (K::Usage, "SysML 8.2.2.14.1")
        }
        None if prefixes.extended => (K::Usage, "SysML 8.2.2.27"),
        // DefaultInterfaceEnd (8.2.2.14.1): `'end' Usage`.
        None if context == Context::Interface && prefixes.end => (K::PortUsage, "SysML 8.2.2.14.1"),
        None if context == Context::Interface => {
            // InterfaceBodyItem (8.2.2.14.1) has no DefaultReferenceUsage.
            p.error(
                "syntax::misplaced-member",
                "a usage without a keyword in an interface body is an `end`",
                Some("SysML 8.2.2.14.1"),
            );
            (K::ReferenceUsage, "SysML 8.2.2.14.1")
        }
        None => (K::ReferenceUsage, "SysML 8.2.2.6.3"),
    };
    if keyword.is_some() && (prefixes.individual || prefixes.portion) && !is_occurrence_usage(kind)
    {
        p.error(
            "syntax::misplaced-prefix",
            "only an occurrence usage can be `individual`, `snapshot` or `timeslice`",
            Some(clause),
        );
    }
    let kind = match kind {
        K::EventOccurrenceUsage => {
            if p.eat(K::OccurrenceKw) {
                usage_declaration(p);
            } else {
                owned(p, K::OwnedReferenceSubsetting, true, clause);
                feature_specialization_part(p);
            }
            feature_value(p);
            body(p, Context::Type, clause);
            kind
        }
        K::ConnectionUsage
        | K::BindingConnectorAsUsage
        | K::SuccessionAsUsage
        | K::InterfaceUsage
        | K::AllocationUsage
        | K::FlowUsage
        | K::SuccessionFlowUsage => {
            let kind = connector_usage(p, token, kind, clause);
            // InterfaceBody (8.2.2.14.1).
            let context = if kind == K::InterfaceUsage {
                Context::Interface
            } else {
                Context::Type
            };
            body(p, context, clause);
            kind
        }
        // ActionUsage (8.2.2.17.2): `'action' ActionUsageDeclaration ActionBody`, or an ActionNode
        // after its ActionNodeUsageDeclaration, `'action' UsageDeclaration?` (8.2.2.17.2).
        K::ActionUsage => {
            usage_declaration(p);
            match usage_kind(p.current()) {
                Some((node, node_clause)) if is_action_node(node) && !is_control_node(node) => {
                    if !behavior_body(context) {
                        p.error(
                            "syntax::misplaced-member",
                            "only an action or state body has action nodes",
                            Some("SysML 8.2.2.17.1"),
                        );
                    }
                    let token = p.current();
                    p.bump();
                    action_node(p, token, node_clause)
                }
                _ => {
                    feature_value(p);
                    body(p, Context::Action, clause);
                    kind
                }
            }
        }
        // PerformActionUsage (8.2.2.17.2) and ExhibitStateUsage (8.2.2.18.2): `(
        // OwnedReferenceSubsetting FeatureSpecializationPart? | keyword UsageDeclaration )
        // ValuePart?` and their bodies.
        K::PerformActionUsage | K::ExhibitStateUsage => {
            let keyword = if kind == K::PerformActionUsage {
                K::ActionKw
            } else {
                K::StateKw
            };
            if p.eat(keyword) {
                usage_declaration(p);
            } else {
                owned(p, K::OwnedReferenceSubsetting, true, clause);
                feature_specialization_part(p);
            }
            feature_value(p);
            if kind == K::PerformActionUsage {
                body(p, Context::Action, clause);
            } else {
                state_body(p, clause);
            }
            kind
        }
        // AssertConstraintUsage (8.2.2.20): `'assert' 'not'? ( OwnedReferenceSubsetting
        // FeatureSpecializationPart? | 'constraint' ConstraintUsageDeclaration ) CalculationBody`;
        // or with `satisfy`, a SatisfyRequirementUsage (8.2.2.21.2).
        K::AssertConstraintUsage => {
            p.eat(K::NotKw);
            if p.eat(K::SatisfyKw) {
                satisfy_rest(p, clause);
                K::SatisfyRequirementUsage
            } else {
                referenced_or_declared(p, K::ConstraintKw, false, clause);
                body(p, Context::Calculation, clause);
                kind
            }
        }
        K::SatisfyRequirementUsage => {
            satisfy_rest(p, clause);
            kind
        }
        // UseCaseUsage (8.2.2.25): `'use' 'case' ConstraintUsageDeclaration CaseBody`.
        K::UseCaseUsage => {
            p.expect(K::CaseKw, "syntax::expected-token", clause);
            usage_declaration(p);
            feature_value(p);
            body(p, Context::Case, clause);
            kind
        }
        // IncludeUseCaseUsage (8.2.2.25): `'include' ( OwnedReferenceSubsetting
        // FeatureSpecializationPart? | 'use' 'case' UsageDeclaration ) ValuePart? CaseBody`.
        K::IncludeUseCaseUsage => {
            if p.at(K::UseKw) {
                p.bump();
                p.expect(K::CaseKw, "syntax::expected-token", clause);
                usage_declaration(p);
            } else {
                owned(p, K::OwnedReferenceSubsetting, true, clause);
                feature_specialization_part(p);
            }
            feature_value(p);
            body(p, Context::Case, clause);
            kind
        }
        // StateUsage (8.2.2.18.2): `'state' ActionUsageDeclaration StateUsageBody`.
        K::StateUsage => {
            usage_declaration(p);
            feature_value(p);
            state_body(p, clause);
            kind
        }
        // ControlNodes (8.2.2.17.3): `keyword UsageDeclaration ActionBody`.
        _ if is_control_node(kind) => {
            if prefixes.end || prefixes.reference {
                p.error(
                    "syntax::misplaced-prefix",
                    "a control node cannot be `end` or `ref`",
                    Some(clause),
                );
            }
            usage_declaration(p);
            body(p, Context::Action, clause);
            kind
        }
        _ if is_action_node(kind) => action_node(p, token, clause),
        K::TransitionUsage => {
            transition_rest(p);
            kind
        }
        // The other usages: `keyword UsageDeclaration ValuePart?` and their bodies, which
        // [`body_context`] gives (ViewUsage's declaration is optional, as every
        // UsageDeclaration's is here).
        _ => {
            usage_declaration(p);
            feature_value(p);
            body(p, body_context(kind), clause);
            kind
        }
    };
    m.complete(p, kind);
}

/// The rest of a SatisfyRequirementUsage (SysML 8.2.2.21.2), after `satisfy`: `(
/// OwnedReferenceSubsetting FeatureSpecializationPart? | 'requirement' UsageDeclaration )
/// ValuePart? ( 'by' SatisfactionSubjectMember )? RequirementBody`, where the satisfaction
/// subject is a reference usage whose value is a feature reference to a FeatureChainMember.
fn satisfy_rest(p: &mut Parser, clause: &'static str) {
    if p.eat(K::RequirementKw) {
        usage_declaration(p);
    } else {
        owned(p, K::OwnedReferenceSubsetting, true, clause);
        feature_specialization_part(p);
    }
    feature_value(p);
    if p.eat(K::ByKw) {
        let subject = p.start();
        let value = p.start();
        let reference = p.start();
        qualified_name_or_chain(p, clause);
        reference.complete(p, K::FeatureReferenceExpression);
        value.complete(p, K::FeatureValue);
        subject.complete(p, K::ReferenceUsage);
    }
    body(p, Context::Requirement, clause);
}

/// The keywords of the members that only some bodies have, and where they belong.
fn body_keyword(keyword: K) -> Option<(&'static str, &'static str)> {
    Some(match keyword {
        K::SubjectKw => (
            "only a requirement or case body has a subject",
            "SysML 8.2.2.21.1",
        ),
        K::ActorKw => (
            "only a requirement or case body has actors",
            "SysML 8.2.2.21.1",
        ),
        K::StakeholderKw => (
            "only a requirement body has stakeholders",
            "SysML 8.2.2.21.1",
        ),
        K::AssumeKw | K::RequireKw | K::FrameKw => (
            "only a requirement body has assumed and required constraints and framed concerns",
            "SysML 8.2.2.21.1",
        ),
        K::VerifyKw => (
            "only a requirement body verifies requirements",
            "SysML 8.2.2.24",
        ),
        K::ObjectiveKw => ("only a case body has an objective", "SysML 8.2.2.22"),
        K::RenderKw => ("only a view body has renderings", "SysML 8.2.2.26.1"),
        K::ExposeKw => ("only a view usage body exposes", "SysML 8.2.2.26.2"),
        _ => return None,
    })
}

/// `OwnedReferenceSubsetting FeatureSpecializationPart?`, or `keyword UsageDeclaration
/// ValuePart?`: the two forms of an AssertConstraintUsage (8.2.2.20), and of the usages that
/// requirement, case and view bodies own. With `extension`, the keyword may also be replaced by
/// prefix metadata (`UsageExtensionKeyword* keyword | UsageExtensionKeyword+`, 8.2.2.21.1,
/// 8.2.2.24, 8.2.2.26.1), which an AssertConstraintUsage does not have. Returns whether it was a
/// declaration.
fn referenced_or_declared(
    p: &mut Parser,
    keyword: K,
    extension: bool,
    clause: &'static str,
) -> bool {
    let extended = extension && prefix_metadata_list(p);
    if p.eat(keyword) || extended {
        usage_declaration(p);
        feature_value(p);
        true
    } else {
        owned(p, K::OwnedReferenceSubsetting, true, clause);
        feature_specialization_part(p);
        false
    }
}

/// A usage after its own keyword, which its membership gives (SysML 8.2.2.21.1): `keyword
/// UsageExtensionKeyword* Usage`, a subject, actor or stakeholder.
fn keyword_usage(p: &mut Parser, m: Marker, kind: K, clause: &'static str) {
    p.bump();
    prefix_metadata_list(p);
    usage_declaration(p);
    feature_value(p);
    body(p, Context::Type, clause);
    m.complete(p, kind);
}

/// The body of a definition or usage of `kind`, other than an enumeration's, an interface's and a
/// state's: CalculationBody (8.2.2.19), RequirementBody (8.2.2.21.1), CaseBody (8.2.2.22),
/// ViewDefinitionBody and ViewBody (8.2.2.26), or a definition or usage body.
fn body_context(kind: K) -> Context {
    match kind {
        K::CalculationDefinition
        | K::CalculationUsage
        | K::ConstraintDefinition
        | K::ConstraintUsage
        | K::AssertConstraintUsage => Context::Calculation,
        K::RequirementDefinition
        | K::RequirementUsage
        | K::SatisfyRequirementUsage
        | K::ConcernDefinition
        | K::ConcernUsage
        | K::ViewpointDefinition
        | K::ViewpointUsage => Context::Requirement,
        K::CaseDefinition
        | K::CaseUsage
        | K::AnalysisCaseDefinition
        | K::AnalysisCaseUsage
        | K::VerificationCaseDefinition
        | K::VerificationCaseUsage
        | K::UseCaseDefinition
        | K::UseCaseUsage
        | K::IncludeUseCaseUsage => Context::Case,
        K::ViewDefinition => Context::ViewDefinition,
        K::ViewUsage => Context::View,
        _ => Context::Type,
    }
}

/// The control nodes (SysML 8.2.2.17.3).
fn is_control_node(kind: K) -> bool {
    matches!(
        kind,
        K::MergeNode | K::DecisionNode | K::JoinNode | K::ForkNode
    )
}

/// An ActionNode after its `keyword` (SysML 8.2.2.17.4–8.2.2.17.7), up to its end: an accept,
/// send, assignment or terminate node and its ActionBody, or an `if`, `while`, `loop` or `for`,
/// which end with their ActionBodyParameter. Returns the node's kind.
fn action_node(p: &mut Parser, keyword: K, clause: &'static str) -> K {
    match keyword {
        K::AcceptKw => {
            accept_parameter_part(p);
            body(p, Context::Action, clause);
            K::AcceptActionUsage
        }
        K::SendKw => {
            send_part(p);
            body(p, Context::Action, clause);
            K::SendActionUsage
        }
        K::AssignKw => {
            assignment_part(p);
            body(p, Context::Action, clause);
            K::AssignmentActionUsage
        }
        // TerminateNode (8.2.2.17.6): `'terminate' NodeParameterMember? ActionBody`.
        K::TerminateKw => {
            if !(p.at(K::Semicolon) || p.at(K::LBrace)) {
                node_parameter(p);
            }
            body(p, Context::Action, clause);
            K::TerminateActionUsage
        }
        K::IfKw => {
            if_part(p);
            K::IfActionUsage
        }
        // WhileLoopNode (8.2.2.17.7): `( 'while' ExpressionParameterMember | 'loop' )
        // ActionBodyParameterMember ( 'until' ExpressionParameterMember ';' )?`.
        K::WhileKw | K::LoopKw => {
            if keyword == K::WhileKw {
                expression(p);
            }
            action_body_parameter(p);
            if p.eat(K::UntilKw) {
                expression(p);
                p.expect(K::Semicolon, "syntax::expected-token", clause);
            }
            K::WhileLoopActionUsage
        }
        // ForLoopNode (8.2.2.17.7): `'for' ForVariableDeclarationMember 'in' NodeParameterMember
        // ActionBodyParameterMember`.
        _ => {
            let variable = p.start();
            usage_declaration(p);
            variable.complete(p, K::ReferenceUsage);
            p.expect(K::InKw, "syntax::expected-token", clause);
            node_parameter(p);
            action_body_parameter(p);
            K::ForLoopActionUsage
        }
    }
}

/// AcceptParameterPart (SysML 8.2.2.17.4): `PayloadParameterMember ( 'via' NodeParameterMember
/// )?`.
fn accept_parameter_part(p: &mut Parser) {
    payload_parameter(p);
    if p.eat(K::ViaKw) {
        node_parameter(p);
    }
}

/// The parameters of a SendNode (SysML 8.2.2.17.4), after `send`, which has an
/// ActionNodeUsageDeclaration before it as the other action nodes do (ADR 0026): `( NodeParameterMember
/// SenderReceiverPart? | SenderReceiverPart )?`, where SenderReceiverPart is `'via'
/// NodeParameterMember ( 'to' NodeParameterMember )? | 'to' NodeParameterMember`.
fn send_part(p: &mut Parser) {
    if !matches!(
        p.current(),
        K::ViaKw | K::ToKw | K::Semicolon | K::LBrace | K::ThenKw | K::RBrace
    ) {
        node_parameter(p);
    }
    if p.eat(K::ViaKw) {
        node_parameter(p);
        if p.eat(K::ToKw) {
            node_parameter(p);
        }
    } else if p.eat(K::ToKw) {
        node_parameter(p);
    }
}

/// The parameters of an AssignmentNode (SysML 8.2.2.17.5), after `assign`:
/// `AssignmentTargetMember FeatureChainMember ':=' NodeParameterMember`, where the target is
/// `( NonFeatureChainPrimaryExpression '.' )?`. A qualified name with no `.` after it is the
/// referent; otherwise what comes before the first `.` is the target, as in `assign
/// sim.vehicle.position := …`, whose target is `sim` (7.17.9, ADR 0026).
fn assignment_part(p: &mut Parser) {
    let clause = "SysML 8.2.2.17.5";
    // A name that no postfix operation or `.` follows is the referent.
    let bare = at_qualified_name(p, 0)
        && !matches!(
            p.peek(super::expressions::qualified_name_len(p, 0)),
            K::Dot | K::LParen | K::Hash | K::LBracket | K::DotQuestion | K::Arrow
        );
    if bare {
        qualified_name_or_chain(p, clause);
    } else {
        let target = p.start();
        let value = p.start();
        non_feature_chain_primary(p);
        value.complete(p, K::FeatureValue);
        p.expect(K::Dot, "syntax::expected-token", clause);
        target.complete(p, K::ReferenceUsage);
        qualified_name_or_chain(p, clause);
    }
    if p.expect(K::ColonEq, "syntax::expected-token", clause) {
        node_parameter(p);
    }
}

/// NodeParameterMember (SysML 8.2.2.17.4): a reference usage whose FeatureBinding is an
/// expression.
fn node_parameter(p: &mut Parser) {
    let m = p.start();
    let value = p.start();
    expression(p);
    value.complete(p, K::FeatureValue);
    m.complete(p, K::ReferenceUsage);
}

/// IfNode (SysML 8.2.2.17.7), after `if`: `ExpressionParameterMember ActionBodyParameterMember (
/// 'else' ( ActionBodyParameterMember | IfNodeParameterMember ) )?`.
fn if_part(p: &mut Parser) {
    expression(p);
    action_body_parameter(p);
    if p.eat(K::ElseKw) {
        if p.at(K::IfKw) {
            let m = p.start();
            p.bump();
            if_part(p);
            m.complete(p, K::IfActionUsage);
        } else {
            action_body_parameter(p);
        }
    }
}

/// ActionBodyParameter (SysML 8.2.2.17.7): `( 'action' UsageDeclaration? )? '{' ActionBodyItem*
/// '}'`.
fn action_body_parameter(p: &mut Parser) {
    let m = p.start();
    if p.eat(K::ActionKw) {
        usage_declaration(p);
    }
    if p.at(K::LBrace) {
        body(p, Context::Action, "SysML 8.2.2.17.7");
    } else {
        p.error(
            "syntax::expected-token",
            "expected `{`",
            Some("SysML 8.2.2.17.7"),
        );
    }
    m.complete(p, K::ActionUsage);
}

/// `if` in an action or state body, after its MemberPrefix: an IfNode (8.2.2.17.7), or when
/// `then` follows the expression, a GuardedTargetSuccession (8.2.2.17.8), `GuardExpressionMember
/// 'then' TransitionSuccessionMember UsageBody` (ADR 0026). In a state body, the guard of a
/// TargetTransitionUsage (8.2.2.18.3), whose effect may come before `then`; or, right after the
/// entry action, an EntryTransitionMember ending with `;` (8.2.2.18.1).
fn if_member(p: &mut Parser, m: Marker, context: Context, after_entry: bool) {
    p.bump();
    expression(p);
    let state = context == Context::State;
    if p.at(K::ThenKw) || (state && p.at(K::DoKw)) {
        if state && after_entry && p.at(K::ThenKw) {
            transition_succession(p);
            p.expect(K::Semicolon, "syntax::expected-token", "SysML 8.2.2.18.1");
            m.complete(p, K::TransitionUsage);
            p.set_after_entry(true);
            return;
        }
        if state {
            effect_and_target(p);
            body(p, Context::Action, "SysML 8.2.2.18.3");
        } else {
            transition_succession(p);
            body(p, Context::Type, "SysML 8.2.2.17.8");
        }
        m.complete(p, K::TransitionUsage);
        return;
    }
    action_body_parameter(p);
    if p.eat(K::ElseKw) {
        if p.at(K::IfKw) {
            let nested = p.start();
            p.bump();
            if_part(p);
            nested.complete(p, K::IfActionUsage);
        } else {
            action_body_parameter(p);
        }
    }
    m.complete(p, K::IfActionUsage);
}

/// `accept` in a state body, after its MemberPrefix: the trigger of a TargetTransitionUsage
/// (8.2.2.18.3) when a guard, an effect or `then` follows the AcceptParameterPart, or else an
/// AcceptNode (8.2.2.17.4, ADR 0026).
fn state_accept(p: &mut Parser, m: Marker) {
    let trigger = p.start();
    p.bump();
    accept_parameter_part(p);
    if matches!(p.current(), K::IfKw | K::DoKw | K::ThenKw) {
        trigger.complete(p, K::AcceptActionUsage);
        guard_effect_and_target(p);
        body(p, Context::Action, "SysML 8.2.2.18.3");
        m.complete(p, K::TransitionUsage);
    } else {
        trigger.abandon(p);
        body(p, Context::Action, "SysML 8.2.2.17.4");
        m.complete(p, K::AcceptActionUsage);
    }
}

/// `first`, after its MemberPrefix: an InitialNodeMember, `'first' [QualifiedName]
/// RelationshipBody` (8.2.2.17.1); a SuccessionAsUsage, `'first' ConnectorEndMember 'then'
/// ConnectorEndMember UsageBody` (8.2.2.13.3); or a GuardedSuccession, `'first'
/// FeatureChainMember GuardExpressionMember 'then' TransitionSuccessionMember UsageBody`
/// (8.2.2.17.8). What follows the first end decides (ADR 0026). Only an action body has the
/// initial node and guarded successions.
fn first_member(p: &mut Parser, m: Marker, context: Context) {
    // Reported at `first`: the member is a succession only if a `then` comes before any `if`.
    if !action_body(context) && first_ahead(p, &[K::IfKw, K::ThenKw]) != Some(K::ThenKw) {
        p.error(
            "syntax::misplaced-member",
            "only an action body has an initial node or a guarded succession",
            Some("SysML 8.2.2.17.1"),
        );
    }
    p.bump();
    let kind = first_part(p, true);
    if kind == K::InitialNodeMember {
        body(p, Context::Relationship, "SysML 8.2.2.17.1");
    } else {
        body(p, Context::Type, "SysML 8.2.2.13.3");
    }
    m.complete(p, kind);
}

/// After `first`, up to the body: the first end and what follows it. Returns SuccessionAsUsage,
/// TransitionUsage for a guarded succession, or InitialNodeMember if `initial` and neither `then`
/// nor `if` follows.
fn first_part(p: &mut Parser, initial: bool) -> K {
    let clause = "SysML 8.2.2.13.3";
    // A cross multiplicity or a name before `::>` or `references` is only in a ConnectorEnd.
    let end_only = p.at(K::LBracket)
        || (is_name(p.current()) && matches!(p.nth(1), K::ColonColonGt | K::ReferencesKw));
    if end_only || !at_qualified_name(p, 0) {
        connector_end(p, clause);
        if keyword(p, K::ThenKw, clause) {
            connector_end(p, clause);
        }
        return K::SuccessionAsUsage;
    }
    let chain = p.peek(super::expressions::qualified_name_len(p, 0)) == K::Dot;
    let end = p.start();
    let subsetting = p.start();
    qualified_name_or_chain(p, clause);
    match p.current() {
        K::IfKw => {
            subsetting.abandon(p);
            end.abandon(p);
            p.bump();
            expression(p);
            transition_succession(p);
            K::TransitionUsage
        }
        K::Semicolon | K::LBrace if initial => {
            subsetting.abandon(p);
            end.abandon(p);
            if chain {
                // InitialNodeMember (8.2.2.17.1): `'first' memberFeature = [QualifiedName]`.
                p.error(
                    "syntax::expected-token",
                    "the initial node is a qualified name, not a feature chain",
                    Some("SysML 8.2.2.17.1"),
                );
            }
            K::InitialNodeMember
        }
        _ => {
            subsetting.complete(p, K::OwnedReferenceSubsetting);
            end.complete(p, K::ConnectorEnd);
            if keyword(p, K::ThenKw, clause) {
                connector_end(p, clause);
            }
            K::SuccessionAsUsage
        }
    }
}

/// `'then' TransitionSuccessionMember` (SysML 8.2.2.18.3): `then`, and the succession to the
/// target, whose ConnectorEndMember is the target.
fn transition_succession(p: &mut Parser) {
    if keyword(p, K::ThenKw, "SysML 8.2.2.18.3") {
        transition_succession_after_then(p);
    }
}

/// TransitionSuccession (SysML 8.2.2.18.3): `EmptyEndMember ConnectorEndMember`, a Succession
/// whose source end is empty.
fn transition_succession_after_then(p: &mut Parser) {
    let m = p.start();
    connector_end(p, "SysML 8.2.2.18.3");
    m.complete(p, K::Succession);
}

/// StateDefBody and StateUsageBody (SysML 8.2.2.18.1, 8.2.2.18.2): `';' | 'parallel'? '{'
/// StateBodyItem* '}'`.
fn state_body(p: &mut Parser, clause: &'static str) {
    if p.eat(K::ParallelKw) && !p.at(K::LBrace) {
        p.error("syntax::expected-token", "expected `{`", Some(clause));
    }
    body(p, Context::State, clause);
}

/// An EntryActionMember, DoActionMember or ExitActionMember (SysML 8.2.2.18.1), after its
/// MemberPrefix: `entry`, `do` or `exit` and a StateActionUsage, `EmptyActionUsage ';'` or a
/// perform, accept, send or assignment action declaration and its ActionBody.
fn state_subaction(p: &mut Parser, m: Marker) {
    let entry = p.at(K::EntryKw);
    p.bump();
    let kind = if p.at(K::Semicolon) {
        body(p, Context::Action, "SysML 8.2.2.18.1");
        K::ActionUsage
    } else {
        let kind = behavior_declaration(p);
        body(p, Context::Action, "SysML 8.2.2.18.1");
        kind
    };
    m.complete(p, kind);
    p.set_after_entry(entry);
}

/// The declaration of a state's subaction or a transition's effect (SysML 8.2.2.18.1,
/// 8.2.2.18.3): PerformActionUsageDeclaration, `( OwnedReferenceSubsetting
/// FeatureSpecializationPart? | 'action' UsageDeclaration ) ValuePart?`, or an AcceptNode,
/// SendNode or AssignmentNode declaration, `ActionNodeUsageDeclaration? keyword …`. Returns the
/// action's kind.
fn behavior_declaration(p: &mut Parser) -> K {
    let declared = p.eat(K::ActionKw);
    if declared {
        usage_declaration(p);
    }
    let node = match p.current() {
        K::AcceptKw => Some(K::AcceptActionUsage),
        K::SendKw => Some(K::SendActionUsage),
        K::AssignKw => Some(K::AssignmentActionUsage),
        _ => None,
    };
    match node {
        Some(kind) => {
            let keyword = p.current();
            p.bump();
            match keyword {
                K::AcceptKw => accept_parameter_part(p),
                K::SendKw => send_part(p),
                _ => assignment_part(p),
            }
            kind
        }
        None => {
            if !declared {
                owned(p, K::OwnedReferenceSubsetting, true, "SysML 8.2.2.17.2");
                feature_specialization_part(p);
            }
            feature_value(p);
            K::PerformActionUsage
        }
    }
}

/// TransitionUsage (SysML 8.2.2.18.3), after its MemberPrefix: `'transition' ( UsageDeclaration
/// 'first' )? FeatureChainMember` and the rest of a transition; or, in a state body, the
/// `'transition'` form of a TargetTransitionUsage, which has no source.
fn transition_usage(p: &mut Parser, m: Marker) {
    p.bump();
    transition_rest(p);
    m.complete(p, K::TransitionUsage);
}

/// After `transition`: the source, unless a trigger, guard, effect or `then` comes first, and the
/// rest. The declaration is there when a `first` comes before them (ADR 0026).
fn transition_rest(p: &mut Parser) {
    let clause = "SysML 8.2.2.18.3";
    if !matches!(p.current(), K::AcceptKw | K::IfKw | K::DoKw | K::ThenKw) {
        let ahead = first_ahead(p, &[K::FirstKw, K::AcceptKw, K::IfKw, K::DoKw, K::ThenKw]);
        if ahead == Some(K::FirstKw) {
            usage_declaration(p);
            p.bump();
        }
        qualified_name_or_chain(p, clause);
    }
    transition_tail(p);
    body(p, Context::Action, clause);
}

/// The trigger, guard, effect and target of a transition (SysML 8.2.2.18.3): `(
/// TriggerActionMember )? ( GuardExpressionMember )? ( EffectBehaviorMember )? 'then'
/// TransitionSuccessionMember`.
fn transition_tail(p: &mut Parser) {
    if p.at(K::AcceptKw) {
        // TriggerActionMember: `'accept' TriggerAction`, an AcceptActionUsage.
        let trigger = p.start();
        p.bump();
        accept_parameter_part(p);
        trigger.complete(p, K::AcceptActionUsage);
    }
    guard_effect_and_target(p);
}

/// The guard, effect and target of a transition: `( GuardExpressionMember )? (
/// EffectBehaviorMember )? 'then' TransitionSuccessionMember`.
fn guard_effect_and_target(p: &mut Parser) {
    if p.eat(K::IfKw) {
        expression(p);
    }
    effect_and_target(p);
}

/// `( EffectBehaviorMember )? 'then' TransitionSuccessionMember`.
fn effect_and_target(p: &mut Parser) {
    if p.at(K::DoKw) {
        effect(p);
    }
    transition_succession(p);
}

/// EffectBehaviorMember (SysML 8.2.2.18.3): `'do'` and an EffectBehaviorUsage, which is empty, or
/// a perform, accept, send or assignment action declaration with an optional `'{'
/// ActionBodyItem* '}'`.
fn effect(p: &mut Parser) {
    let m = p.start();
    p.bump();
    let kind = if p.at(K::ThenKw) {
        K::ActionUsage
    } else {
        let kind = behavior_declaration(p);
        if p.at(K::LBrace) {
            body(p, Context::Action, "SysML 8.2.2.18.3");
        }
        kind
    };
    m.complete(p, kind);
}

/// The declaration of a connection, binding, succession, interface, allocation, flow or message
/// usage (SysML 8.2.2.13–8.2.2.16), after its `keyword`, up to its body:
///
/// ```text
/// 'connection' UsageDeclaration ValuePart? ( 'connect' ConnectorPart )? | 'connect' ConnectorPart
/// ( 'binding' UsageDeclaration )? 'bind' ConnectorEndMember '=' ConnectorEndMember
/// ( 'succession' UsageDeclaration )? 'first' ConnectorEndMember 'then' ConnectorEndMember
/// 'interface' ( UsageDeclaration ValuePart? ( 'connect' InterfacePart )? | InterfacePart )
/// 'allocation' UsageDeclaration ( 'allocate' ConnectorPart )? | 'allocate' ConnectorPart
/// 'message' MessageDeclaration
/// 'flow' FlowDeclaration           'succession' 'flow' FlowDeclaration
/// ```
fn connector_usage(p: &mut Parser, keyword_token: K, kind: K, clause: &'static str) -> K {
    match keyword_token {
        K::ConnectionKw => {
            usage_declaration(p);
            feature_value(p);
            if p.eat(K::ConnectKw) {
                connector_part(p, clause);
            }
        }
        K::ConnectKw | K::AllocateKw => connector_part(p, clause),
        K::AllocationKw => {
            usage_declaration(p);
            if p.eat(K::AllocateKw) {
                connector_part(p, clause);
            }
        }
        K::BindingKw => {
            usage_declaration(p);
            if keyword(p, K::BindKw, clause) {
                ends(p, K::Eq, clause);
            }
        }
        K::BindKw => ends(p, K::Eq, clause),
        // A GuardedSuccession (8.2.2.17.8) when `if` follows the first end.
        K::SuccessionKw if kind == K::SuccessionAsUsage => {
            usage_declaration(p);
            if keyword(p, K::FirstKw, clause) {
                return first_part(p, false);
            }
        }
        K::FirstKw => return first_part(p, false),
        K::InterfaceKw => {
            // InterfaceUsageDeclaration (8.2.2.14.2): the InterfacePart alone if its `to` or `(`
            // comes before anything else that ends a declaration.
            let decided = first_ahead(
                p,
                &[
                    K::ToKw,
                    K::LParen,
                    K::ConnectKw,
                    K::Eq,
                    K::ColonEq,
                    K::DefaultKw,
                ],
            );
            if matches!(decided, Some(K::ToKw | K::LParen)) {
                connector_part(p, clause);
            } else {
                usage_declaration(p);
                feature_value(p);
                if p.eat(K::ConnectKw) {
                    connector_part(p, clause);
                }
            }
        }
        K::MessageKw => flow_declaration(p, true, clause),
        // `flow`, and `succession flow`.
        _ => flow_declaration(p, false, clause),
    }
    kind
}

/// ConnectorPart (SysML 8.2.2.13.1), and InterfacePart (8.2.2.14.2) whose ends are interface ends:
/// `ConnectorEndMember 'to' ConnectorEndMember` or `'(' ConnectorEndMember ( ','
/// ConnectorEndMember )+ ')'`.
fn connector_part(p: &mut Parser, clause: &'static str) {
    if p.eat(K::LParen) {
        connector_end(p, clause);
        if p.expect(K::Comma, "syntax::expected-token", clause) {
            connector_end(p, clause);
            while p.eat(K::Comma) {
                connector_end(p, clause);
            }
        }
        p.expect(K::RParen, "syntax::expected-token", clause);
    } else {
        ends(p, K::ToKw, clause);
    }
}

/// Two connector ends and the keyword or symbol between them.
fn ends(p: &mut Parser, separator: K, clause: &'static str) {
    connector_end(p, clause);
    if keyword(p, separator, clause) {
        connector_end(p, clause);
    }
}

/// FlowDeclaration and MessageDeclaration (SysML 8.2.2.16):
///
/// ```text
///   UsageDeclaration ValuePart? ( 'of' FlowPayloadFeatureMember )?
///   ( 'from' end 'to' end )?
/// | end 'to' end
/// ```
///
/// where the ends are FlowEndMembers, or for a message MessageEventMembers.
fn flow_declaration(p: &mut Parser, message: bool, clause: &'static str) {
    let end = |p: &mut Parser| {
        if message {
            message_event(p, clause);
        } else {
            flow_end(p, clause);
        }
    };
    let decided = first_ahead(
        p,
        &[K::FromKw, K::OfKw, K::ToKw, K::Eq, K::ColonEq, K::DefaultKw],
    );
    if decided != Some(K::ToKw) {
        usage_declaration(p);
        feature_value(p);
        if p.eat(K::OfKw) {
            payload_feature(p);
        }
        if !p.eat(K::FromKw) {
            return;
        }
    }
    end(p);
    if keyword(p, K::ToKw, clause) {
        end(p);
    }
}

/// MessageEvent (SysML 8.2.2.16): an event occurrence usage that is its OwnedReferenceSubsetting.
fn message_event(p: &mut Parser, clause: &'static str) {
    let m = p.start();
    owned(p, K::OwnedReferenceSubsetting, true, clause);
    m.complete(p, K::EventOccurrenceUsage);
}

/// BasicUsagePrefix (SysML 8.2.2.6.2): `RefPrefix 'ref'?`, where RefPrefix is `FeatureDirection?
/// 'derived'? ( 'abstract' | 'variation' )? 'constant'?`. Returns whether there was a `ref`.
fn basic_usage_prefix(p: &mut Parser) -> bool {
    if p.at(K::InKw) || p.at(K::OutKw) || p.at(K::InoutKw) {
        p.bump();
    }
    p.eat(K::DerivedKw);
    if p.at(K::AbstractKw) || p.at(K::VariationKw) {
        p.bump();
    }
    p.eat(K::ConstantKw);
    p.eat(K::RefKw)
}

/// OwnedCrossFeatureMember (SysML 8.2.2.6.2), after `end`: an OwnedCrossFeature, `BasicUsagePrefix
/// UsageDeclaration`, if a usage keyword, prefix metadata or `ref` follows it. Otherwise what was
/// read is the end usage's own declaration, and is left to it. Prefixes with no declaration after
/// them are no cross feature, and are left to be reported as misplaced.
fn end_cross_feature(p: &mut Parser) {
    let mut n = 0;
    while matches!(
        p.peek(n),
        K::InKw
            | K::OutKw
            | K::InoutKw
            | K::DerivedKw
            | K::AbstractKw
            | K::VariationKw
            | K::ConstantKw
            | K::RefKw
    ) {
        n += 1;
    }
    if !at_usage_declaration(p, n) {
        return;
    }
    let cross = p.start();
    basic_usage_prefix(p);
    usage_declaration(p);
    if usage_kind(p.current()).is_some() || p.at(K::Hash) || p.at(K::RefKw) {
        cross.complete(p, K::CrossFeature);
    } else {
        cross.abandon(p);
    }
}

/// UsageDeclaration (SysML 8.2.2.6.2): `Identification FeatureSpecializationPart?`.
fn usage_declaration(p: &mut Parser) {
    identification(p);
    feature_specialization_part(p);
}

/// VariantReference (SysML 8.2.2.6.3): `OwnedReferenceSubsetting FeatureSpecialization*
/// UsageBody`, after `variant`: a variant that is an existing usage.
fn variant_reference(p: &mut Parser, m: Marker) {
    owned(p, K::OwnedReferenceSubsetting, true, "SysML 8.2.2.6.3");
    feature_specialization_part(p);
    body(p, Context::Type, "SysML 8.2.2.6.3");
    m.complete(p, K::ReferenceUsage);
}

/// EnumerationUsageMember (SysML 8.2.2.8): `MemberPrefix EnumeratedValue`, where EnumeratedValue
/// is `'enum'? Usage`.
fn enumerated_value(p: &mut Parser, m: Marker) {
    misplaced(p, "SysML 8.2.2.8");
    p.eat(K::EnumKw);
    usage_declaration(p);
    feature_value(p);
    body(p, Context::Type, "SysML 8.2.2.8");
    m.complete(p, K::EnumerationUsage);
}

/// MetadataBodyUsage (SysML 8.2.2.27): `'ref'? ( ':>>' | 'redefines' )? OwnedRedefinition
/// FeatureSpecializationPart? ValuePart? MetadataBody`.
fn metadata_body_usage(p: &mut Parser, m: Marker) {
    p.eat(K::RefKw);
    misplaced(p, "SysML 8.2.2.27");
    if p.at(K::ColonGtGt) || p.at(K::RedefinesKw) {
        p.bump();
    }
    owned(p, K::OwnedRedefinition, true, "SysML 8.2.2.27");
    feature_specialization_part(p);
    feature_value(p);
    body(p, Context::Metadata, "SysML 8.2.2.27");
    m.complete(p, K::ReferenceUsage);
}
