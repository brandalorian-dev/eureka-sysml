// SPDX-License-Identifier: Apache-2.0
//! The lowering of SysML 8.2.2.17–8.2.2.18 (step 1b.2): actions and states; one test per
//! production, from its abstract syntax synthesis notation, against a snapshot of the elements
//! (`UPDATE_EXPECT=1 cargo test -p sysml-semantics` rewrites them, for review). ADR 0027 records
//! the readings.

mod dump;

use expect_test::{expect, Expect};
use sysml_syntax::Language;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

fn check(text: &str, expect: Expect) {
    dump::check(Language::SysML, text, expect);
}

// SysML 8.2.2.17.1–8.2.2.17.3: action definitions and usages, perform, control nodes.

#[test]
fn action_definitions_usages_and_performs() {
    // ActionUsage, PerformActionUsage (8.2.2.17.2): `perform` with an OwnedReferenceSubsetting or
    // `perform action UsageDeclaration`. A perform action usage is an event occurrence usage, so
    // referential (8.3.9.2, ADR 0027, 1).
    check(
        "action def A { in x; action a; perform p; perform action q :> r; }",
        expect![[r#"
            OwningMembership
              · ActionDefinition declaredName="A"
                FeatureMembership
                  · ReferenceUsage declaredName="x" direction=in
                FeatureMembership
                  · ActionUsage declaredName="a" isComposite=true
                FeatureMembership
                  · PerformActionUsage
                    ReferenceSubsetting referencedFeature->p
                FeatureMembership
                  · PerformActionUsage declaredName="q"
                    Subsetting subsettingFeature->owner subsettedFeature->r
        "#]],
    );
}

#[test]
fn control_nodes() {
    // MergeNode, DecisionNode, JoinNode, ForkNode (8.2.2.17.3), with ControlNodePrefix.
    check(
        "action def A { merge m; decide d; join j; fork f; individual merge im; }",
        expect![[r#"
            OwningMembership
              · ActionDefinition declaredName="A"
                FeatureMembership
                  · MergeNode declaredName="m" isComposite=true
                FeatureMembership
                  · DecisionNode declaredName="d" isComposite=true
                FeatureMembership
                  · JoinNode declaredName="j" isComposite=true
                FeatureMembership
                  · ForkNode declaredName="f" isComposite=true
                FeatureMembership
                  · MergeNode declaredName="im" isComposite=true isIndividual=true
        "#]],
    );
}

// SysML 8.2.2.17.4: send and accept action usages.

#[test]
fn accept_nodes_have_a_payload_and_a_receiver_parameter() {
    // AcceptParameterPart: PayloadParameterMember : ParameterMembership, PayloadParameter :
    // ReferenceUsage; `via` NodeParameterMember : ParameterMembership, NodeParameter :
    // ReferenceUsage = FeatureBinding. Parameters have direction `in` (ADR 0027, 2).
    check(
        "action def A { accept s : S via r; action x accept p; }",
        expect![[r#"
            OwningMembership
              · ActionDefinition declaredName="A"
                FeatureMembership
                  · AcceptActionUsage isComposite=true
                    ParameterMembership
                      · ReferenceUsage declaredName="s" direction=in
                        FeatureTyping typedFeature->owner type->S
                    ParameterMembership
                      · ReferenceUsage direction=in
                        FeatureValue
                          · FeatureReferenceExpression
                            Membership memberElement->r
                            ReturnParameterMembership
                              · Feature direction=out
                FeatureMembership
                  · AcceptActionUsage declaredName="x" isComposite=true
                    ParameterMembership
                      · ReferenceUsage direction=in
                        FeatureTyping typedFeature->owner type->p
        "#]],
    );
}

#[test]
fn accept_triggers_are_trigger_invocation_expressions() {
    // TriggerValuePart: TriggerFeatureValue of a TriggerExpression : TriggerInvocationExpression,
    // `kind = ( 'at' | 'after' ) ArgumentMember` or `kind = 'when' ArgumentExpressionMember`,
    // whose ArgumentExpressionValue is an OwnedExpressionReference (KerML 8.2.5.8.1); the
    // expression has its result (ADR 0018, 2).
    check(
        "action def A { accept t at 5; accept when b; accept after 2 [s]; }",
        expect![[r#"
            OwningMembership
              · ActionDefinition declaredName="A"
                FeatureMembership
                  · AcceptActionUsage isComposite=true
                    ParameterMembership
                      · ReferenceUsage declaredName="t" direction=in
                        FeatureValue
                          · TriggerInvocationExpression kind=at
                            ParameterMembership
                              · Feature direction=in
                                FeatureValue
                                  · LiteralInteger value=5
                            ReturnParameterMembership
                              · Feature direction=out
                FeatureMembership
                  · AcceptActionUsage isComposite=true
                    ParameterMembership
                      · ReferenceUsage direction=in
                        FeatureValue
                          · TriggerInvocationExpression kind=when
                            ParameterMembership
                              · Feature direction=in
                                FeatureValue
                                  · FeatureReferenceExpression
                                    FeatureMembership
                                      · FeatureReferenceExpression
                                        Membership memberElement->b
                                        ReturnParameterMembership
                                          · Feature direction=out
                                    ReturnParameterMembership
                                      · Feature direction=out
                            ReturnParameterMembership
                              · Feature direction=out
                FeatureMembership
                  · AcceptActionUsage isComposite=true
                    ParameterMembership
                      · ReferenceUsage direction=in
                        FeatureValue
                          · TriggerInvocationExpression kind=after
                            ParameterMembership
                              · Feature direction=in
                                FeatureValue
                                  · OperatorExpression operator="["
                                    ParameterMembership
                                      · Feature direction=in
                                        FeatureValue
                                          · LiteralInteger value=2
                                    ParameterMembership
                                      · Feature direction=in
                                        FeatureValue
                                          · FeatureReferenceExpression
                                            Membership memberElement->s
                                            ReturnParameterMembership
                                              · Feature direction=out
                                    ReturnParameterMembership
                                      · Feature direction=out
                            ReturnParameterMembership
                              · Feature direction=out
        "#]],
    );
}

#[test]
fn send_nodes_fill_left_out_parameters_with_empty_ones() {
    // SendNode: the payload, `via` the sender, `to` the receiver, NodeParameterMembers; an
    // EmptyParameterMember stands for each one left out before another (SenderReceiverPart).
    check(
        "action def A { send s via a to b; send s to b; send s; send via a; }",
        expect![[r#"
            OwningMembership
              · ActionDefinition declaredName="A"
                FeatureMembership
                  · SendActionUsage isComposite=true
                    ParameterMembership
                      · ReferenceUsage direction=in
                        FeatureValue
                          · FeatureReferenceExpression
                            Membership memberElement->s
                            ReturnParameterMembership
                              · Feature direction=out
                    ParameterMembership
                      · ReferenceUsage direction=in
                        FeatureValue
                          · FeatureReferenceExpression
                            Membership memberElement->a
                            ReturnParameterMembership
                              · Feature direction=out
                    ParameterMembership
                      · ReferenceUsage direction=in
                        FeatureValue
                          · FeatureReferenceExpression
                            Membership memberElement->b
                            ReturnParameterMembership
                              · Feature direction=out
                FeatureMembership
                  · SendActionUsage isComposite=true
                    ParameterMembership
                      · ReferenceUsage direction=in
                        FeatureValue
                          · FeatureReferenceExpression
                            Membership memberElement->s
                            ReturnParameterMembership
                              · Feature direction=out
                    ParameterMembership
                      · ReferenceUsage direction=in
                    ParameterMembership
                      · ReferenceUsage direction=in
                        FeatureValue
                          · FeatureReferenceExpression
                            Membership memberElement->b
                            ReturnParameterMembership
                              · Feature direction=out
                FeatureMembership
                  · SendActionUsage isComposite=true
                    ParameterMembership
                      · ReferenceUsage direction=in
                        FeatureValue
                          · FeatureReferenceExpression
                            Membership memberElement->s
                            ReturnParameterMembership
                              · Feature direction=out
                FeatureMembership
                  · SendActionUsage isComposite=true
                    ParameterMembership
                      · ReferenceUsage direction=in
                    ParameterMembership
                      · ReferenceUsage direction=in
                        FeatureValue
                          · FeatureReferenceExpression
                            Membership memberElement->a
                            ReturnParameterMembership
                              · Feature direction=out
        "#]],
    );
}

// SysML 8.2.2.17.5–8.2.2.17.6: assignment and terminate action usages.

#[test]
fn assignment_nodes() {
    // AssignmentNodeDeclaration: AssignmentTargetMember, FeatureChainMember `:=`
    // NodeParameterMember. AssignmentTargetParameter : ReferenceUsage has the
    // AssignmentTargetBinding of the target before the first `.`; FeatureChainMember is a
    // Membership of a name, or an OwnedFeatureChainMember.
    check(
        "action def A { assign x := 1; assign a.b.x := 2; action q assign y::z := w; }",
        expect![[r#"
            OwningMembership
              · ActionDefinition declaredName="A"
                FeatureMembership
                  · AssignmentActionUsage isComposite=true
                    ParameterMembership
                      · ReferenceUsage direction=in
                        FeatureMembership
                          · ReferenceUsage
                            FeatureMembership
                              · ReferenceUsage
                    Membership memberElement->x
                    ParameterMembership
                      · ReferenceUsage direction=in
                        FeatureValue
                          · LiteralInteger value=1
                FeatureMembership
                  · AssignmentActionUsage isComposite=true
                    ParameterMembership
                      · ReferenceUsage direction=in
                        FeatureValue
                          · FeatureReferenceExpression
                            Membership memberElement->a
                            ReturnParameterMembership
                              · Feature direction=out
                        FeatureMembership
                          · ReferenceUsage
                            FeatureMembership
                              · ReferenceUsage
                    OwningMembership
                      · Feature
                        FeatureChaining chainingFeature->b
                        FeatureChaining chainingFeature->x
                    ParameterMembership
                      · ReferenceUsage direction=in
                        FeatureValue
                          · LiteralInteger value=2
                FeatureMembership
                  · AssignmentActionUsage declaredName="q" isComposite=true
                    ParameterMembership
                      · ReferenceUsage direction=in
                        FeatureMembership
                          · ReferenceUsage
                            FeatureMembership
                              · ReferenceUsage
                    Membership memberElement->y::z
                    ParameterMembership
                      · ReferenceUsage direction=in
                        FeatureValue
                          · FeatureReferenceExpression
                            Membership memberElement->w
                            ReturnParameterMembership
                              · Feature direction=out
        "#]],
    );
}

#[test]
fn terminate_nodes() {
    // TerminateNode: `'terminate' NodeParameterMember?`
    check(
        "action def A { terminate; terminate x; action t terminate; }",
        expect![[r#"
            OwningMembership
              · ActionDefinition declaredName="A"
                FeatureMembership
                  · TerminateActionUsage isComposite=true
                FeatureMembership
                  · TerminateActionUsage isComposite=true
                    ParameterMembership
                      · ReferenceUsage direction=in
                        FeatureValue
                          · FeatureReferenceExpression
                            Membership memberElement->x
                            ReturnParameterMembership
                              · Feature direction=out
                FeatureMembership
                  · TerminateActionUsage declaredName="t" isComposite=true
        "#]],
    );
}

// SysML 8.2.2.17.7: structured control action usages.

#[test]
fn if_nodes() {
    // IfNode: ExpressionParameterMember : ParameterMembership of the expression itself,
    // ActionBodyParameterMember : ParameterMembership of an ActionUsage, and `else` another or
    // an IfNodeParameterMember. Each parameter has direction `in` (ADR 0027, 2).
    check(
        "action def A { if c { action a; } else { action b; } if d action x { } else if e { } }",
        expect![[r#"
            OwningMembership
              · ActionDefinition declaredName="A"
                FeatureMembership
                  · IfActionUsage isComposite=true
                    ParameterMembership
                      · FeatureReferenceExpression direction=in
                        Membership memberElement->c
                        ReturnParameterMembership
                          · Feature direction=out
                    ParameterMembership
                      · ActionUsage direction=in
                        FeatureMembership
                          · ActionUsage declaredName="a" isComposite=true
                    ParameterMembership
                      · ActionUsage direction=in
                        FeatureMembership
                          · ActionUsage declaredName="b" isComposite=true
                FeatureMembership
                  · IfActionUsage isComposite=true
                    ParameterMembership
                      · FeatureReferenceExpression direction=in
                        Membership memberElement->d
                        ReturnParameterMembership
                          · Feature direction=out
                    ParameterMembership
                      · ActionUsage declaredName="x" direction=in
                    ParameterMembership
                      · IfActionUsage direction=in
                        ParameterMembership
                          · FeatureReferenceExpression direction=in
                            Membership memberElement->e
                            ReturnParameterMembership
                              · Feature direction=out
                        ParameterMembership
                          · ActionUsage direction=in
        "#]],
    );
}

#[test]
fn loop_nodes() {
    // WhileLoopNode: `'while' ExpressionParameterMember | 'loop' EmptyParameterMember`, the
    // ActionBodyParameterMember, `'until' ExpressionParameterMember`. ForLoopNode: `'for'
    // ForVariableDeclarationMember : FeatureMembership` of a ReferenceUsage, `'in'
    // NodeParameterMember` (the `in` is not a direction), ActionBodyParameterMember.
    check(
        "action def A { while c { } until d; loop { } for i : T in s { } }",
        expect![[r#"
            OwningMembership
              · ActionDefinition declaredName="A"
                FeatureMembership
                  · WhileLoopActionUsage isComposite=true
                    ParameterMembership
                      · FeatureReferenceExpression direction=in
                        Membership memberElement->c
                        ReturnParameterMembership
                          · Feature direction=out
                    ParameterMembership
                      · ActionUsage direction=in
                    ParameterMembership
                      · FeatureReferenceExpression direction=in
                        Membership memberElement->d
                        ReturnParameterMembership
                          · Feature direction=out
                FeatureMembership
                  · WhileLoopActionUsage isComposite=true
                    ParameterMembership
                      · ReferenceUsage direction=in
                    ParameterMembership
                      · ActionUsage direction=in
                FeatureMembership
                  · ForLoopActionUsage isComposite=true
                    FeatureMembership
                      · ReferenceUsage declaredName="i"
                        FeatureTyping typedFeature->owner type->T
                    ParameterMembership
                      · ReferenceUsage direction=in
                        FeatureValue
                          · FeatureReferenceExpression
                            Membership memberElement->s
                            ReturnParameterMembership
                              · Feature direction=out
                    ParameterMembership
                      · ActionUsage direction=in
        "#]],
    );
}

// SysML 8.2.2.17.8: action successions.

#[test]
fn target_successions_have_an_empty_source_end() {
    // TargetSuccession : SuccessionAsUsage = SourceEndMember 'then' ConnectorEndMember.
    check(
        "action def A { action a; then b; }",
        expect![[r#"
        OwningMembership
          · ActionDefinition declaredName="A"
            FeatureMembership
              · ActionUsage declaredName="a" isComposite=true
            FeatureMembership
              · SuccessionAsUsage
                EndFeatureMembership
                  · ReferenceUsage isEnd=true
                EndFeatureMembership
                  · ReferenceUsage isEnd=true
                    ReferenceSubsetting referencedFeature->b
    "#]],
    );
}

#[test]
fn guarded_and_default_target_successions_are_transition_usages() {
    // GuardedTargetSuccession : TransitionUsage = GuardExpressionMember 'then'
    // TransitionSuccessionMember; DefaultTargetSuccession `'else' TransitionSuccessionMember`.
    // GuardExpressionMember : TransitionFeatureMembership (kind guard);
    // TransitionSuccessionMember : OwningMembership, TransitionSuccession : Succession =
    // EmptyEndMember ConnectorEndMember. With no source written, the transitionLinkSource
    // parameter is first (ADR 0027).
    check(
        "action def A { decide; if g then c; else d; }",
        expect![[r#"
            OwningMembership
              · ActionDefinition declaredName="A"
                FeatureMembership
                  · DecisionNode isComposite=true
                FeatureMembership
                  · TransitionUsage isComposite=true
                    ParameterMembership
                      · ReferenceUsage direction=in
                    TransitionFeatureMembership kind=guard
                      · FeatureReferenceExpression
                        Membership memberElement->g
                        ReturnParameterMembership
                          · Feature direction=out
                    OwningMembership
                      · Succession
                        EndFeatureMembership
                          · ReferenceUsage isEnd=true
                        EndFeatureMembership
                          · ReferenceUsage isEnd=true
                            ReferenceSubsetting referencedFeature->c
                FeatureMembership
                  · TransitionUsage isComposite=true
                    ParameterMembership
                      · ReferenceUsage direction=in
                    OwningMembership
                      · Succession
                        EndFeatureMembership
                          · ReferenceUsage isEnd=true
                        EndFeatureMembership
                          · ReferenceUsage isEnd=true
                            ReferenceSubsetting referencedFeature->d
        "#]],
    );
}

#[test]
fn guarded_successions_are_transition_usages() {
    // GuardedSuccession : TransitionUsage = `( 'succession' UsageDeclaration )? 'first'
    // FeatureChainMember GuardExpressionMember 'then' TransitionSuccessionMember`; the
    // transitionLinkSource parameter follows the source (8.4.13.3; ADR 0027).
    check(
        "action def A { first a if g then e; succession s first a.b if g then e; }",
        expect![[r#"
            OwningMembership
              · ActionDefinition declaredName="A"
                FeatureMembership
                  · TransitionUsage isComposite=true
                    Membership memberElement->a
                    ParameterMembership
                      · ReferenceUsage direction=in
                    TransitionFeatureMembership kind=guard
                      · FeatureReferenceExpression
                        Membership memberElement->g
                        ReturnParameterMembership
                          · Feature direction=out
                    OwningMembership
                      · Succession
                        EndFeatureMembership
                          · ReferenceUsage isEnd=true
                        EndFeatureMembership
                          · ReferenceUsage isEnd=true
                            ReferenceSubsetting referencedFeature->e
                FeatureMembership
                  · TransitionUsage declaredName="s" isComposite=true
                    OwningMembership
                      · Feature
                        FeatureChaining chainingFeature->a
                        FeatureChaining chainingFeature->b
                    ParameterMembership
                      · ReferenceUsage direction=in
                    TransitionFeatureMembership kind=guard
                      · FeatureReferenceExpression
                        Membership memberElement->g
                        ReturnParameterMembership
                          · Feature direction=out
                    OwningMembership
                      · Succession
                        EndFeatureMembership
                          · ReferenceUsage isEnd=true
                        EndFeatureMembership
                          · ReferenceUsage isEnd=true
                            ReferenceSubsetting referencedFeature->e
        "#]],
    );
}

// SysML 8.2.2.18.1–8.2.2.18.2: states.

#[test]
fn state_definitions_and_their_subactions() {
    // StateDefBody `isParallel ?= 'parallel'`; EntryActionMember, DoActionMember,
    // ExitActionMember : StateSubactionMembership with kind; StateActionUsage is an
    // EmptyActionUsage, or a perform, accept, send or assignment without its keyword's `action`.
    check(
        "state def S parallel { entry action e; do p; exit; } \
         state def T { entry send x to y; do accept z; exit assign a := 1; }",
        expect![[r#"
            OwningMembership
              · StateDefinition declaredName="S" isParallel=true
                StateSubactionMembership kind=entry
                  · PerformActionUsage declaredName="e"
                StateSubactionMembership kind=do
                  · PerformActionUsage
                    ReferenceSubsetting referencedFeature->p
                StateSubactionMembership kind=exit
                  · ActionUsage isComposite=true
            OwningMembership
              · StateDefinition declaredName="T"
                StateSubactionMembership kind=entry
                  · SendActionUsage isComposite=true
                    ParameterMembership
                      · ReferenceUsage direction=in
                        FeatureValue
                          · FeatureReferenceExpression
                            Membership memberElement->x
                            ReturnParameterMembership
                              · Feature direction=out
                    ParameterMembership
                      · ReferenceUsage direction=in
                    ParameterMembership
                      · ReferenceUsage direction=in
                        FeatureValue
                          · FeatureReferenceExpression
                            Membership memberElement->y
                            ReturnParameterMembership
                              · Feature direction=out
                StateSubactionMembership kind=do
                  · AcceptActionUsage isComposite=true
                    ParameterMembership
                      · ReferenceUsage direction=in
                        FeatureTyping typedFeature->owner type->z
                StateSubactionMembership kind=exit
                  · AssignmentActionUsage isComposite=true
                    ParameterMembership
                      · ReferenceUsage direction=in
                        FeatureMembership
                          · ReferenceUsage
                            FeatureMembership
                              · ReferenceUsage
                    Membership memberElement->a
                    ParameterMembership
                      · ReferenceUsage direction=in
                        FeatureValue
                          · LiteralInteger value=1
        "#]],
    );
}

#[test]
fn entry_transitions() {
    // EntryTransitionMember : FeatureMembership: a GuardedTargetSuccession, or `'then'
    // TargetSuccession`, after an EntryActionMember.
    check(
        "state def S { entry; if g then s1; then s2; state s1; state s2; }",
        expect![[r#"
            OwningMembership
              · StateDefinition declaredName="S"
                StateSubactionMembership kind=entry
                  · ActionUsage isComposite=true
                FeatureMembership
                  · TransitionUsage isComposite=true
                    ParameterMembership
                      · ReferenceUsage direction=in
                    TransitionFeatureMembership kind=guard
                      · FeatureReferenceExpression
                        Membership memberElement->g
                        ReturnParameterMembership
                          · Feature direction=out
                    OwningMembership
                      · Succession
                        EndFeatureMembership
                          · ReferenceUsage isEnd=true
                        EndFeatureMembership
                          · ReferenceUsage isEnd=true
                            ReferenceSubsetting referencedFeature->s1
                FeatureMembership
                  · SuccessionAsUsage
                    EndFeatureMembership
                      · ReferenceUsage isEnd=true
                    EndFeatureMembership
                      · ReferenceUsage isEnd=true
                        ReferenceSubsetting referencedFeature->s2
                FeatureMembership
                  · StateUsage declaredName="s1" isComposite=true
                FeatureMembership
                  · StateUsage declaredName="s2" isComposite=true
        "#]],
    );
}

#[test]
fn state_usages_and_exhibits() {
    // StateUsage with StateUsageBody; ExhibitStateUsage: `exhibit` with an
    // OwnedReferenceSubsetting or `exhibit state UsageDeclaration` (an event occurrence usage).
    check(
        "part def P { state s parallel { } exhibit e; exhibit state f : S; }",
        expect![[r#"
            OwningMembership
              · PartDefinition declaredName="P"
                FeatureMembership
                  · StateUsage declaredName="s" isComposite=true isParallel=true
                FeatureMembership
                  · ExhibitStateUsage
                    ReferenceSubsetting referencedFeature->e
                FeatureMembership
                  · ExhibitStateUsage declaredName="f"
                    FeatureTyping typedFeature->owner type->S
        "#]],
    );
}

// SysML 8.2.2.18.3: transition usages.

#[test]
fn transition_usages() {
    // TransitionUsage: `'transition' ( UsageDeclaration 'first' )? FeatureChainMember
    // EmptyParameterMember ( EmptyParameterMember TriggerActionMember )? GuardExpressionMember?
    // EffectBehaviorMember? 'then' TransitionSuccessionMember`. TriggerActionMember and
    // EffectBehaviorMember : TransitionFeatureMembership (kinds trigger and effect). The payload
    // parameter declares no name: its effective name is the trigger's payload's (8.4.14.3). An
    // accept after `do` is an effect, with no payload parameter.
    check(
        "state def S { transition t first s1 accept x : T via r if g do action e { } then s2; \
         transition first s1 then s2; transition first s1 do accept y then s2; }",
        expect![[r#"
            OwningMembership
              · StateDefinition declaredName="S"
                FeatureMembership
                  · TransitionUsage declaredName="t" isComposite=true
                    Membership memberElement->s1
                    ParameterMembership
                      · ReferenceUsage direction=in
                    ParameterMembership
                      · ReferenceUsage direction=in
                    TransitionFeatureMembership kind=trigger
                      · AcceptActionUsage isComposite=true
                        ParameterMembership
                          · ReferenceUsage declaredName="x" direction=in
                            FeatureTyping typedFeature->owner type->T
                        ParameterMembership
                          · ReferenceUsage direction=in
                            FeatureValue
                              · FeatureReferenceExpression
                                Membership memberElement->r
                                ReturnParameterMembership
                                  · Feature direction=out
                    TransitionFeatureMembership kind=guard
                      · FeatureReferenceExpression
                        Membership memberElement->g
                        ReturnParameterMembership
                          · Feature direction=out
                    TransitionFeatureMembership kind=effect
                      · PerformActionUsage declaredName="e"
                    OwningMembership
                      · Succession
                        EndFeatureMembership
                          · ReferenceUsage isEnd=true
                        EndFeatureMembership
                          · ReferenceUsage isEnd=true
                            ReferenceSubsetting referencedFeature->s2
                FeatureMembership
                  · TransitionUsage isComposite=true
                    Membership memberElement->s1
                    ParameterMembership
                      · ReferenceUsage direction=in
                    OwningMembership
                      · Succession
                        EndFeatureMembership
                          · ReferenceUsage isEnd=true
                        EndFeatureMembership
                          · ReferenceUsage isEnd=true
                            ReferenceSubsetting referencedFeature->s2
                FeatureMembership
                  · TransitionUsage isComposite=true
                    Membership memberElement->s1
                    ParameterMembership
                      · ReferenceUsage direction=in
                    TransitionFeatureMembership kind=effect
                      · AcceptActionUsage isComposite=true
                        ParameterMembership
                          · ReferenceUsage direction=in
                            FeatureTyping typedFeature->owner type->y
                    OwningMembership
                      · Succession
                        EndFeatureMembership
                          · ReferenceUsage isEnd=true
                        EndFeatureMembership
                          · ReferenceUsage isEnd=true
                            ReferenceSubsetting referencedFeature->s2
        "#]],
    );
}

#[test]
fn target_transition_usages() {
    // TargetTransitionUsage: EmptyParameterMember first, then `'transition'` with what follows
    // optional, or a TriggerActionMember (after its EmptyParameterMember), or a
    // GuardExpressionMember, each with what follows, or nothing; then `'then'
    // TransitionSuccessionMember`.
    check(
        "state def S { state s1; accept x then s2; if g then s3; transition do send y then s4; \
         then s5; }",
        expect![[r#"
            OwningMembership
              · StateDefinition declaredName="S"
                FeatureMembership
                  · StateUsage declaredName="s1" isComposite=true
                FeatureMembership
                  · TransitionUsage isComposite=true
                    ParameterMembership
                      · ReferenceUsage direction=in
                    ParameterMembership
                      · ReferenceUsage direction=in
                    TransitionFeatureMembership kind=trigger
                      · AcceptActionUsage isComposite=true
                        ParameterMembership
                          · ReferenceUsage direction=in
                            FeatureTyping typedFeature->owner type->x
                    OwningMembership
                      · Succession
                        EndFeatureMembership
                          · ReferenceUsage isEnd=true
                        EndFeatureMembership
                          · ReferenceUsage isEnd=true
                            ReferenceSubsetting referencedFeature->s2
                FeatureMembership
                  · TransitionUsage isComposite=true
                    ParameterMembership
                      · ReferenceUsage direction=in
                    TransitionFeatureMembership kind=guard
                      · FeatureReferenceExpression
                        Membership memberElement->g
                        ReturnParameterMembership
                          · Feature direction=out
                    OwningMembership
                      · Succession
                        EndFeatureMembership
                          · ReferenceUsage isEnd=true
                        EndFeatureMembership
                          · ReferenceUsage isEnd=true
                            ReferenceSubsetting referencedFeature->s3
                FeatureMembership
                  · TransitionUsage isComposite=true
                    ParameterMembership
                      · ReferenceUsage direction=in
                    TransitionFeatureMembership kind=effect
                      · SendActionUsage isComposite=true
                        ParameterMembership
                          · ReferenceUsage direction=in
                            FeatureValue
                              · FeatureReferenceExpression
                                Membership memberElement->y
                                ReturnParameterMembership
                                  · Feature direction=out
                    OwningMembership
                      · Succession
                        EndFeatureMembership
                          · ReferenceUsage isEnd=true
                        EndFeatureMembership
                          · ReferenceUsage isEnd=true
                            ReferenceSubsetting referencedFeature->s4
                FeatureMembership
                  · TransitionUsage isComposite=true
                    ParameterMembership
                      · ReferenceUsage direction=in
                    OwningMembership
                      · Succession
                        EndFeatureMembership
                          · ReferenceUsage isEnd=true
                        EndFeatureMembership
                          · ReferenceUsage isEnd=true
                            ReferenceSubsetting referencedFeature->s5
        "#]],
    );
}
