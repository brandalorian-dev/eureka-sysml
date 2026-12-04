// SPDX-License-Identifier: Apache-2.0
//! The parts of action nodes, successions and transitions (SysML 8.2.2.17–8.2.2.18) that their
//! declarations own: the parameters of accept, send, assignment, terminate, if and loop nodes,
//! the source end of a target succession, and the members of a transition usage; and the
//! subject of a satisfy requirement usage (8.2.2.21.2). The
//! declaration lowering hands them each child token and node, in order, so that the owned
//! relationships keep the order of the text.

use super::{has, is_expression, Context, Lowerer};
use sysml_model::{Attr, ElementIx, Metaclass as M, Value};
use sysml_syntax::{SyntaxKind as K, SyntaxNode, SyntaxToken};

/// What the declaration of an action node has met so far.
pub(super) struct Parts {
    /// The last keyword met among those that place the next part.
    after: Option<K>,
    /// The parameters of a send or an assignment so far.
    params: usize,
    /// Whether a target succession has its source end.
    source_end: bool,
    /// The transition features so far: 1 a trigger, 2 a guard, 3 an effect.
    stage: u8,
}

/// The keywords that place the next part of an action node.
fn placing(k: K) -> bool {
    matches!(k, K::ViaKw | K::ToKw | K::ColonEq | K::InKw | K::ForKw)
}

/// The action usages that can be the effect of a transition (EffectBehaviorUsage, 8.2.2.18.3).
fn is_effect(k: K) -> bool {
    matches!(
        k,
        K::ActionUsage
            | K::PerformActionUsage
            | K::AcceptActionUsage
            | K::SendActionUsage
            | K::AssignmentActionUsage
    )
}

impl Lowerer<'_> {
    /// The parts of the declaration of `e`, written `n`. Every transition usage has an input
    /// parameter for its transitionLinkSource (ADR 0027): right after the source it writes, or
    /// else first (TargetTransitionUsage's EmptyParameterMember, 8.2.2.18.3).
    pub(super) fn parts(&mut self, e: ElementIx, n: &SyntaxNode) -> Parts {
        if self.sysml
            && self.g.metaclass(e) == M::TransitionUsage
            && !n
                .children()
                .any(|c| matches!(c.kind(), K::QualifiedName | K::FeatureChain))
        {
            self.empty_parameter(e, n);
        }
        Parts {
            after: None,
            params: 0,
            source_end: false,
            stage: 0,
        }
    }

    /// A token of the declaration of `e`; true if it is a part, and not a prefix of `e`.
    pub(super) fn action_token(
        &mut self,
        e: ElementIx,
        n: &SyntaxNode,
        t: &SyntaxToken,
        st: &mut Parts,
    ) -> bool {
        let m = self.g.metaclass(e);
        let k = t.kind();
        let mut part = false;
        match k {
            // The `in` of ForLoopNode (8.2.2.17.7), not a direction.
            K::InKw if m == M::ForLoopActionUsage && st.after == Some(K::ForKw) => part = true,
            // `'loop' ownedRelationship += EmptyParameterMember` (WhileLoopNode, 8.2.2.17.7)
            K::LoopKw if m == M::WhileLoopActionUsage => {
                self.empty_parameter(e, n);
                part = true;
            }
            _ => {}
        }
        if placing(k) {
            st.after = Some(k);
        }
        part
    }

    /// A child node of the declaration of `e`, written `n`; true if this lowered it.
    pub(super) fn action_part(
        &mut self,
        e: ElementIx,
        n: &SyntaxNode,
        c: &SyntaxNode,
        st: &mut Parts,
    ) -> bool {
        let m = self.g.metaclass(e);
        let k = c.kind();
        match m {
            // AcceptParameterPart (8.2.2.17.4): `PayloadParameterMember ( 'via'
            // NodeParameterMember )?`; PayloadParameterMember : ParameterMembership,
            // PayloadParameter : ReferenceUsage.
            M::AcceptActionUsage => match k {
                K::PayloadFeature => {
                    let p = self.parameter_of(e, c, M::ReferenceUsage);
                    self.declaration(p, c, Context::Type);
                    true
                }
                K::ReferenceUsage => {
                    self.node_parameter(e, c);
                    true
                }
                _ => false,
            },
            // SendNode (8.2.2.17.4): the payload, `via` the sender, `to` the receiver, each a
            // NodeParameterMember, with an EmptyParameterMember for one left out before another.
            M::SendActionUsage if k == K::ReferenceUsage => {
                let slot = match st.after {
                    Some(K::ViaKw) => 1,
                    Some(K::ToKw) => 2,
                    _ => 0,
                };
                while st.params < slot {
                    self.empty_parameter(e, c);
                    st.params += 1;
                }
                self.node_parameter(e, c);
                st.params = slot + 1;
                true
            }
            // AssignmentNodeDeclaration (8.2.2.17.5): AssignmentTargetMember, FeatureChainMember
            // `:=` NodeParameterMember. AssignmentTargetParameter : ReferenceUsage has the
            // AssignmentTargetBinding of the target written before the first `.`, if any.
            M::AssignmentActionUsage => match k {
                K::ReferenceUsage => {
                    let p = self.node_parameter(e, c);
                    if st.params == 0 {
                        self.assignment_target_features(p, c);
                    }
                    st.params += 1;
                    true
                }
                K::QualifiedName | K::FeatureChain => {
                    if st.params == 0 {
                        let p = self.parameter_of(e, c, M::ReferenceUsage);
                        self.assignment_target_features(p, c);
                        st.params = 1;
                    }
                    self.feature_chain_member(e, c);
                    true
                }
                _ => false,
            },
            // TerminateNode (8.2.2.17.6): `'terminate' NodeParameterMember?`
            M::TerminateActionUsage if k == K::ReferenceUsage => {
                self.node_parameter(e, c);
                true
            }
            // IfNode, WhileLoopNode, ForLoopNode (8.2.2.17.7).
            M::IfActionUsage | M::WhileLoopActionUsage | M::ForLoopActionUsage => {
                if is_expression(k) {
                    self.expression_parameter(e, c);
                } else if matches!(k, K::ActionUsage | K::IfActionUsage) {
                    // ActionBodyParameterMember, IfNodeParameterMember : ParameterMembership
                    let mc = if k == K::IfActionUsage {
                        M::IfActionUsage
                    } else {
                        M::ActionUsage
                    };
                    let a = self.parameter_of(e, c, mc);
                    self.sysml_element(a, c, M::ParameterMembership);
                } else if m == M::ForLoopActionUsage && k == K::ReferenceUsage {
                    if st.after == Some(K::InKw) {
                        self.node_parameter(e, c);
                    } else {
                        // ForVariableDeclarationMember : FeatureMembership,
                        // ForVariableDeclaration : ReferenceUsage = UsageDeclaration
                        let r = self.rel(e, M::FeatureMembership, c);
                        let v = self.related(r, M::ReferenceUsage, c);
                        self.declaration(v, c, Context::Type);
                    }
                } else {
                    return false;
                }
                true
            }
            M::TransitionUsage => self.transition_part(e, c, st),
            // `'by' SatisfactionSubjectMember` (SysML 8.2.2.21.2): SubjectMembership,
            // SatisfactionParameter : ReferenceUsage = SatisfactionFeatureValue, the subject
            // parameter, with direction `in` (ADR 0027, 2).
            M::SatisfyRequirementUsage if k == K::ReferenceUsage => {
                let r = self.rel(e, M::SubjectMembership, c);
                let p = self.related(r, M::ReferenceUsage, c);
                self.g.set(p, Attr::Direction, Value::Enumeration("in"));
                self.declaration(p, c, Context::Type);
                true
            }
            // TargetSuccession : SuccessionAsUsage = SourceEndMember 'then' ConnectorEndMember
            // (8.2.2.17.8), also of an EntryTransitionMember (8.2.2.18.1); a succession with
            // `first` writes both ends (8.2.2.13.3).
            M::SuccessionAsUsage
                if k == K::ConnectorEnd && !st.source_end && !has(n, K::FirstKw) =>
            {
                st.source_end = true;
                self.empty_end(e, c);
                false
            }
            _ => false,
        }
    }

    /// The members of a transition usage (8.2.2.17.8, 8.2.2.18.3).
    fn transition_part(&mut self, e: ElementIx, c: &SyntaxNode, st: &mut Parts) -> bool {
        let k = c.kind();
        match k {
            // FeatureChainMember: the source, then the EmptyParameterMember of the
            // transitionLinkSource (8.4.13.3, 8.4.14.3).
            K::QualifiedName | K::FeatureChain => {
                self.feature_chain_member(e, c);
                self.empty_parameter(e, c);
            }
            // TriggerActionMember : TransitionFeatureMembership, after an EmptyParameterMember
            // for the payload (8.2.2.18.3). An effect's node holds its `do`.
            K::AcceptActionUsage if st.stage == 0 && !has(c, K::DoKw) => {
                self.empty_parameter(e, c);
                self.transition_feature(e, c, "trigger");
                st.stage = 1;
            }
            // EffectBehaviorMember : TransitionFeatureMembership (8.2.2.18.3)
            _ if is_effect(k) => {
                self.transition_feature(e, c, "effect");
                st.stage = 3;
            }
            // GuardExpressionMember : TransitionFeatureMembership (8.2.2.17.8, 8.2.2.18.3)
            _ if is_expression(k) => {
                self.transition_feature(e, c, "guard");
                st.stage = 2;
            }
            // TransitionSuccessionMember : OwningMembership, TransitionSuccession : Succession =
            // EmptyEndMember ConnectorEndMember (8.2.2.18.3).
            K::Succession => {
                let r = self.rel(e, M::OwningMembership, c);
                let s = self.related(r, M::Succession, c);
                self.empty_end(s, c);
                self.declaration(s, c, Context::Type);
            }
            _ => return false,
        }
        true
    }

    /// A TransitionFeatureMembership of `kind` owning the transition feature written `c`.
    fn transition_feature(&mut self, e: ElementIx, c: &SyntaxNode, kind: &'static str) {
        let r = self.rel(e, M::TransitionFeatureMembership, c);
        self.g.set(r, Attr::Kind, Value::Enumeration(kind));
        if kind == "guard" {
            self.expression(r, c);
        } else {
            let m = super::sysml::metaclass(c.kind()).expect("an action usage");
            let a = self.related(r, m, c);
            self.sysml_element(a, c, M::TransitionFeatureMembership);
        }
    }

    /// NodeParameterMember : ParameterMembership, NodeParameter : ReferenceUsage =
    /// FeatureBinding (8.2.2.17.4): an input parameter whose FeatureValue is the expression.
    fn node_parameter(&mut self, e: ElementIx, c: &SyntaxNode) -> ElementIx {
        let p = self.parameter_of(e, c, M::ReferenceUsage);
        self.declaration(p, c, Context::Type);
        p
    }

    /// The features of an assignment's target parameter that the constraints of SysML 8.3.17.5
    /// require it to own: a feature, implied to redefine `AssignmentAction::target::startingAt`,
    /// owning one implied to redefine its `accessedFeature` and the referent
    /// (checkAssignmentActionUsageStartingAtRedefinition, …AccessedFeatureRedefinition,
    /// …ReferentRedefinition). No production writes them; they are built empty, as the pilot
    /// builds them, so that they have the implied relationships of written features (ADR 0028).
    fn assignment_target_features(&mut self, p: ElementIx, n: &SyntaxNode) {
        let r = self.rel(p, M::FeatureMembership, n);
        let starting_at = self.related(r, M::ReferenceUsage, n);
        let r = self.rel(starting_at, M::FeatureMembership, n);
        self.related(r, M::ReferenceUsage, n);
    }

    /// EmptyParameterMember : ParameterMembership, EmptyUsage : ReferenceUsage = {}
    /// (8.2.2.17.4).
    fn empty_parameter(&mut self, e: ElementIx, n: &SyntaxNode) {
        self.parameter_of(e, n, M::ReferenceUsage);
    }

    /// ExpressionParameterMember : ParameterMembership = OwnedExpression (8.2.2.17.7): the
    /// expression is the parameter, with direction `in` (KerML 8.3.4.6.4; ADR 0027, 2).
    fn expression_parameter(&mut self, e: ElementIx, c: &SyntaxNode) {
        let r = self.rel(e, M::ParameterMembership, c);
        if let Some(x) = self.expression(r, c) {
            self.g.set(x, Attr::Direction, Value::Enumeration("in"));
        }
    }

    /// SourceEndMember (8.2.2.9.3) and EmptyEndMember (8.2.2.18.3): an EndFeatureMembership of
    /// an empty ReferenceUsage, an end (KerML 8.3.3.3.3, validateEndFeatureMembershipIsEnd).
    pub(super) fn empty_end(&mut self, s: ElementIx, n: &SyntaxNode) {
        let end = self.rel(s, M::EndFeatureMembership, n);
        let f = self.related(end, M::ReferenceUsage, n);
        self.set_bool(f, Attr::IsEnd, true);
    }
}
