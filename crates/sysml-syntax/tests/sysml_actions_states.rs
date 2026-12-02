// SPDX-License-Identifier: Apache-2.0
//! The SysML grammar of actions and states, SysML 8.2.2.17–8.2.2.18 (step 1b.1): one test per
//! production, from its EBNF, against a tree snapshot (see `grammar.rs` for the format;
//! `UPDATE_EXPECT=1` rewrites them for review).

mod common;

use common::{check_sysml, codes_in};
use expect_test::expect;
use sysml_syntax::{parse, Language};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

fn codes(text: &str) -> Vec<&'static str> {
    codes_in(Language::SysML, text)
}

/// The code of each diagnostic and the text it points at.
fn at(text: &str) -> Vec<(&'static str, String)> {
    parse(Language::SysML, text)
        .diagnostics()
        .iter()
        .map(|d| (d.code, text[d.range].to_string()))
        .collect()
}

// SysML 8.2.2.17.1 and 8.2.2.17.2: action definitions and usages.

#[test]
fn action_definitions_and_usages() {
    // ActionDefinition: `OccurrenceDefinitionPrefix 'action' 'def' DefinitionDeclaration
    // ActionBody`; ActionUsage: `OccurrenceUsagePrefix 'action' ActionUsageDeclaration
    // ActionBody`, where the declaration is `UsageDeclaration ValuePart?`.
    check_sysml(
        "individual action def A { in x : X; action b : B[1] = c; }",
        expect![[r#"
            ActionDefinition
              "individual"
              "action"
              "def"
              Identification "A"
              Body
                "{"
                ReferenceUsage
                  "in"
                  Identification "x"
                  ":"
                  OwnedFeatureTyping
                    QualifiedName "X"
                  Body ";"
                ActionUsage
                  "action"
                  Identification "b"
                  ":"
                  OwnedFeatureTyping
                    QualifiedName "B"
                  MultiplicityBounds
                    "["
                    LiteralInteger "1"
                    "]"
                  FeatureValue
                    "="
                    FeatureReferenceExpression
                      QualifiedName "c"
                  Body ";"
                "}"
        "#]],
    );
}

#[test]
fn perform_action_usages() {
    // PerformActionUsage: `OccurrenceUsagePrefix 'perform' ( OwnedReferenceSubsetting
    // FeatureSpecializationPart? | 'action' UsageDeclaration ) ValuePart? ActionBody`.
    check_sysml(
        "perform action p : P; perform a.b redefines c { }",
        expect![[r#"
            PerformActionUsage
              "perform"
              "action"
              Identification "p"
              ":"
              OwnedFeatureTyping
                QualifiedName "P"
              Body ";"
            PerformActionUsage
              "perform"
              OwnedReferenceSubsetting
                FeatureChain
                  QualifiedName "a"
                  "."
                  QualifiedName "b"
              "redefines"
              OwnedRedefinition
                QualifiedName "c"
              Body "{" "}"
        "#]],
    );
}

// SysML 8.2.2.17.3: control nodes.

#[test]
fn control_nodes() {
    // MergeNode, DecisionNode, JoinNode, ForkNode: `ControlNodePrefix keyword UsageDeclaration
    // ActionBody`, where ControlNodePrefix has no `end` or `ref`.
    check_sysml(
        "action def A { merge m; decide; join j; individual fork f { } }",
        expect![[r#"
            ActionDefinition
              "action"
              "def"
              Identification "A"
              Body
                "{"
                MergeNode
                  "merge"
                  Identification "m"
                  Body ";"
                DecisionNode
                  "decide"
                  Body ";"
                JoinNode
                  "join"
                  Identification "j"
                  Body ";"
                ForkNode
                  "individual"
                  "fork"
                  Identification "f"
                  Body "{" "}"
                "}"
        "#]],
    );
    assert_eq!(
        codes("action def A { ref merge m; }"),
        ["syntax::misplaced-prefix"]
    );
}

#[test]
fn only_action_and_state_bodies_have_action_nodes() {
    // ActionNodeMember is an ActionBodyItem (8.2.2.17.1); state bodies have them as the
    // specification's examples write them (ADR 0026).
    for text in [
        "part p { accept S; }",
        "part def P { merge m; }",
        "accept S;",
        "part p { action a send x; }",
    ] {
        assert_eq!(codes(text), ["syntax::misplaced-member"], "{text}");
    }
    assert!(codes("state def S { action stop terminate; }").is_empty());
    // In a state body, `if` and `accept` are action nodes unless a guard, an effect or `then`
    // makes them a transition (ADR 0026).
    check_sysml(
        "state def S { if x { } accept T; accept U do send v then s; if g do send v then s; }",
        expect![[r#"
            StateDefinition
              "state"
              "def"
              Identification "S"
              Body
                "{"
                IfActionUsage
                  "if"
                  FeatureReferenceExpression
                    QualifiedName "x"
                  ActionUsage
                    Body "{" "}"
                AcceptActionUsage
                  "accept"
                  PayloadFeature
                    OwnedFeatureTyping
                      QualifiedName "T"
                  Body ";"
                TransitionUsage
                  AcceptActionUsage
                    "accept"
                    PayloadFeature
                      OwnedFeatureTyping
                        QualifiedName "U"
                  SendActionUsage
                    "do"
                    "send"
                    ReferenceUsage
                      FeatureValue
                        FeatureReferenceExpression
                          QualifiedName "v"
                  "then"
                  Succession
                    ConnectorEnd
                      OwnedReferenceSubsetting
                        QualifiedName "s"
                  Body ";"
                TransitionUsage
                  "if"
                  FeatureReferenceExpression
                    QualifiedName "g"
                  SendActionUsage
                    "do"
                    "send"
                    ReferenceUsage
                      FeatureValue
                        FeatureReferenceExpression
                          QualifiedName "v"
                  "then"
                  Succession
                    ConnectorEnd
                      OwnedReferenceSubsetting
                        QualifiedName "s"
                  Body ";"
                "}"
        "#]],
    );
}

// SysML 8.2.2.17.4: send and accept action usages.

#[test]
fn accept_action_usages() {
    // AcceptNode: `OccurrenceUsagePrefix ActionNodeUsageDeclaration? 'accept'
    // AcceptParameterPart ActionBody`, where AcceptParameterPart is `PayloadParameterMember (
    // 'via' NodeParameterMember )?`, and a PayloadParameter is a PayloadFeature or
    // `Identification PayloadFeatureSpecializationPart? TriggerValuePart`.
    check_sysml(
        "action def A { accept s : Signal via commPort; accept S; action a accept : C = f(); }",
        expect![[r#"
            ActionDefinition
              "action"
              "def"
              Identification "A"
              Body
                "{"
                AcceptActionUsage
                  "accept"
                  PayloadFeature
                    Identification "s"
                    ":"
                    OwnedFeatureTyping
                      QualifiedName "Signal"
                  "via"
                  ReferenceUsage
                    FeatureValue
                      FeatureReferenceExpression
                        QualifiedName "commPort"
                  Body ";"
                AcceptActionUsage
                  "accept"
                  PayloadFeature
                    OwnedFeatureTyping
                      QualifiedName "S"
                  Body ";"
                AcceptActionUsage
                  "action"
                  Identification "a"
                  "accept"
                  PayloadFeature
                    ":"
                    OwnedFeatureTyping
                      QualifiedName "C"
                    FeatureValue
                      "="
                      InvocationExpression
                        QualifiedName "f"
                        ArgumentList "(" ")"
                  Body ";"
                "}"
        "#]],
    );
}

#[test]
fn accept_triggers() {
    // TriggerExpression: `( 'at' | 'after' ) ArgumentMember | 'when'
    // ArgumentExpressionMember`.
    check_sysml(
        "action def A { accept at t; accept after 30 [s]; accept w when x > y; }",
        expect![[r#"
            ActionDefinition
              "action"
              "def"
              Identification "A"
              Body
                "{"
                AcceptActionUsage
                  "accept"
                  PayloadFeature
                    FeatureValue
                      TriggerInvocationExpression
                        "at"
                        FeatureReferenceExpression
                          QualifiedName "t"
                  Body ";"
                AcceptActionUsage
                  "accept"
                  PayloadFeature
                    FeatureValue
                      TriggerInvocationExpression
                        "after"
                        BracketExpression
                          LiteralInteger "30"
                          "["
                          FeatureReferenceExpression
                            QualifiedName "s"
                          "]"
                  Body ";"
                AcceptActionUsage
                  "accept"
                  PayloadFeature
                    Identification "w"
                    FeatureValue
                      TriggerInvocationExpression
                        "when"
                        BinaryExpression
                          FeatureReferenceExpression
                            QualifiedName "x"
                          ">"
                          FeatureReferenceExpression
                            QualifiedName "y"
                  Body ";"
                "}"
        "#]],
    );
}

#[test]
fn send_action_usages() {
    // SendNode: `OccurrenceUsagePrefix ActionNodeUsageDeclaration? 'send' ( NodeParameterMember
    // SenderReceiverPart? | SenderReceiverPart )? ActionBody` (ADR 0026), where
    // SenderReceiverPart is `'via' NodeParameterMember ( 'to' NodeParameterMember )? | 'to'
    // NodeParameterMember`.
    check_sysml(
        "action def A { send x via p to q; send new S() to c; send via p; action s send x { } }",
        expect![[r#"
            ActionDefinition
              "action"
              "def"
              Identification "A"
              Body
                "{"
                SendActionUsage
                  "send"
                  ReferenceUsage
                    FeatureValue
                      FeatureReferenceExpression
                        QualifiedName "x"
                  "via"
                  ReferenceUsage
                    FeatureValue
                      FeatureReferenceExpression
                        QualifiedName "p"
                  "to"
                  ReferenceUsage
                    FeatureValue
                      FeatureReferenceExpression
                        QualifiedName "q"
                  Body ";"
                SendActionUsage
                  "send"
                  ReferenceUsage
                    FeatureValue
                      ConstructorExpression
                        "new"
                        QualifiedName "S"
                        ArgumentList "(" ")"
                  "to"
                  ReferenceUsage
                    FeatureValue
                      FeatureReferenceExpression
                        QualifiedName "c"
                  Body ";"
                SendActionUsage
                  "send"
                  "via"
                  ReferenceUsage
                    FeatureValue
                      FeatureReferenceExpression
                        QualifiedName "p"
                  Body ";"
                SendActionUsage
                  "action"
                  Identification "s"
                  "send"
                  ReferenceUsage
                    FeatureValue
                      FeatureReferenceExpression
                        QualifiedName "x"
                  Body "{" "}"
                "}"
        "#]],
    );
}

// SysML 8.2.2.17.5 and 8.2.2.17.6: assignment and terminate action usages.

#[test]
fn assignment_action_usages() {
    // AssignmentNode: `OccurrenceUsagePrefix ActionNodeUsageDeclaration? 'assign'
    // AssignmentTargetMember FeatureChainMember ':=' NodeParameterMember ActionBody`. A
    // qualified name alone is the referent; otherwise what comes before the first `.` is the
    // target (7.17.9, ADR 0026).
    check_sysml(
        "action def A { assign count := count + 1; assign sim.vehicle.position := p; \
         assign a::b := 2; }",
        expect![[r#"
            ActionDefinition
              "action"
              "def"
              Identification "A"
              Body
                "{"
                AssignmentActionUsage
                  "assign"
                  QualifiedName "count"
                  ":="
                  ReferenceUsage
                    FeatureValue
                      BinaryExpression
                        FeatureReferenceExpression
                          QualifiedName "count"
                        "+"
                        LiteralInteger "1"
                  Body ";"
                AssignmentActionUsage
                  "assign"
                  ReferenceUsage
                    FeatureValue
                      FeatureReferenceExpression
                        QualifiedName "sim"
                    "."
                  FeatureChain
                    QualifiedName "vehicle"
                    "."
                    QualifiedName "position"
                  ":="
                  ReferenceUsage
                    FeatureValue
                      FeatureReferenceExpression
                        QualifiedName "p"
                  Body ";"
                AssignmentActionUsage
                  "assign"
                  QualifiedName "a" "::" "b"
                  ":="
                  ReferenceUsage
                    FeatureValue
                      LiteralInteger "2"
                  Body ";"
                "}"
        "#]],
    );
    // A NonFeatureChainPrimaryExpression target that is not a name (8.2.2.17.5).
    assert!(codes("action def A { assign f(x).y := 1; assign v#(1).y := 2; }").is_empty());
    assert_eq!(
        codes("action def A { assign x = 1; }"),
        ["syntax::expected-body", "syntax::expected-token"]
    );
}

#[test]
fn terminate_action_usages() {
    // TerminateNode: `OccurrenceUsagePrefix ActionNodeUsageDeclaration? 'terminate'
    // NodeParameterMember? ActionBody`.
    check_sysml(
        "action def A { terminate; terminate x; action stop terminate { } }",
        expect![[r#"
            ActionDefinition
              "action"
              "def"
              Identification "A"
              Body
                "{"
                TerminateActionUsage
                  "terminate"
                  Body ";"
                TerminateActionUsage
                  "terminate"
                  ReferenceUsage
                    FeatureValue
                      FeatureReferenceExpression
                        QualifiedName "x"
                  Body ";"
                TerminateActionUsage
                  "action"
                  Identification "stop"
                  "terminate"
                  Body "{" "}"
                "}"
        "#]],
    );
}

// SysML 8.2.2.17.7: structured control action usages.

#[test]
fn if_action_usages() {
    // IfNode: `ActionNodePrefix 'if' ExpressionParameterMember ActionBodyParameterMember (
    // 'else' ( ActionBodyParameterMember | IfNodeParameterMember ) )?`, where an
    // ActionBodyParameter is `( 'action' UsageDeclaration? )? '{' ActionBodyItem* '}'`.
    check_sysml(
        "action def A { if x > 0 { action a; } else if y action b { } else { } \
         action test if c { } }",
        expect![[r#"
            ActionDefinition
              "action"
              "def"
              Identification "A"
              Body
                "{"
                IfActionUsage
                  "if"
                  BinaryExpression
                    FeatureReferenceExpression
                      QualifiedName "x"
                    ">"
                    LiteralInteger "0"
                  ActionUsage
                    Body
                      "{"
                      ActionUsage
                        "action"
                        Identification "a"
                        Body ";"
                      "}"
                  "else"
                  IfActionUsage
                    "if"
                    FeatureReferenceExpression
                      QualifiedName "y"
                    ActionUsage
                      "action"
                      Identification "b"
                      Body "{" "}"
                    "else"
                    ActionUsage
                      Body "{" "}"
                IfActionUsage
                  "action"
                  Identification "test"
                  "if"
                  FeatureReferenceExpression
                    QualifiedName "c"
                  ActionUsage
                    Body "{" "}"
                "}"
        "#]],
    );
    // An ActionBodyParameter has braces.
    assert_eq!(codes("action def A { if x; }"), ["syntax::expected-token"]);
}

#[test]
fn loop_action_usages() {
    // WhileLoopNode: `ActionNodePrefix ( 'while' ExpressionParameterMember | 'loop' )
    // ActionBodyParameterMember ( 'until' ExpressionParameterMember ';' )?`; ForLoopNode:
    // `ActionNodePrefix 'for' ForVariableDeclarationMember 'in' NodeParameterMember
    // ActionBodyParameterMember`.
    check_sysml(
        "action def A { while i < n { assign i := i + 1; } loop { } until done; \
         for x : T in seq { } }",
        expect![[r#"
            ActionDefinition
              "action"
              "def"
              Identification "A"
              Body
                "{"
                WhileLoopActionUsage
                  "while"
                  BinaryExpression
                    FeatureReferenceExpression
                      QualifiedName "i"
                    "<"
                    FeatureReferenceExpression
                      QualifiedName "n"
                  ActionUsage
                    Body
                      "{"
                      AssignmentActionUsage
                        "assign"
                        QualifiedName "i"
                        ":="
                        ReferenceUsage
                          FeatureValue
                            BinaryExpression
                              FeatureReferenceExpression
                                QualifiedName "i"
                              "+"
                              LiteralInteger "1"
                        Body ";"
                      "}"
                WhileLoopActionUsage
                  "loop"
                  ActionUsage
                    Body "{" "}"
                  "until"
                  FeatureReferenceExpression
                    QualifiedName "done"
                  ";"
                ForLoopActionUsage
                  "for"
                  ReferenceUsage
                    Identification "x"
                    ":"
                    OwnedFeatureTyping
                      QualifiedName "T"
                  "in"
                  ReferenceUsage
                    FeatureValue
                      FeatureReferenceExpression
                        QualifiedName "seq"
                  ActionUsage
                    Body "{" "}"
                "}"
        "#]],
    );
}

#[test]
fn a_library_loop() {
    // ForLoopAction (Systems Library, Actions.sysml): a SourceSuccessionMember before a member
    // with a visibility, and the action nodes of a while loop body.
    assert!(codes(
        "action def ForLoopAction { private action initialization assign index := 1; \
         then private action whileLoop while index <= size(seq) { assign var := seq#(index); \
         then perform body; then assign index := index + 1; } }"
    )
    .is_empty());
}

// SysML 8.2.2.17.1 and 8.2.2.17.8: the initial node and action successions.

#[test]
fn the_initial_node_and_successions() {
    // InitialNodeMember: `MemberPrefix 'first' [QualifiedName] RelationshipBody`; a
    // SuccessionAsUsage `first a then b`; a GuardedSuccession, `( 'succession' UsageDeclaration
    // )? 'first' FeatureChainMember GuardExpressionMember 'then' TransitionSuccessionMember
    // UsageBody`.
    check_sysml(
        "action def A { first start; first a then b; first a.c if g then b; \
         succession s first a if g then b; }",
        expect![[r#"
            ActionDefinition
              "action"
              "def"
              Identification "A"
              Body
                "{"
                InitialNodeMember
                  "first"
                  QualifiedName "start"
                  Body ";"
                SuccessionAsUsage
                  "first"
                  ConnectorEnd
                    OwnedReferenceSubsetting
                      QualifiedName "a"
                  "then"
                  ConnectorEnd
                    OwnedReferenceSubsetting
                      QualifiedName "b"
                  Body ";"
                TransitionUsage
                  "first"
                  FeatureChain
                    QualifiedName "a"
                    "."
                    QualifiedName "c"
                  "if"
                  FeatureReferenceExpression
                    QualifiedName "g"
                  "then"
                  Succession
                    ConnectorEnd
                      OwnedReferenceSubsetting
                        QualifiedName "b"
                  Body ";"
                TransitionUsage
                  "succession"
                  Identification "s"
                  "first"
                  QualifiedName "a"
                  "if"
                  FeatureReferenceExpression
                    QualifiedName "g"
                  "then"
                  Succession
                    ConnectorEnd
                      OwnedReferenceSubsetting
                        QualifiedName "b"
                  Body ";"
                "}"
        "#]],
    );
    // Only an action body has an initial node or a guarded succession (8.2.2.17.1).
    assert_eq!(
        codes("part def P { first a; }"),
        ["syntax::misplaced-member"]
    );
    assert_eq!(
        codes("part def P { first a if g then b; }"),
        ["syntax::misplaced-member"]
    );
    assert!(codes("part def P { first a then b; }").is_empty());
    // Also with `succession` (8.2.2.17.8).
    assert_eq!(
        codes("part def P { succession first a if g then b; }"),
        ["syntax::misplaced-member"]
    );
    // The initial node is a qualified name, not a feature chain (8.2.2.17.1).
    assert_eq!(
        codes("action def A { first a.b; }"),
        ["syntax::expected-token"]
    );
    // Relationship and enumeration bodies report `first` as they do other members (recovery
    // stops at the `then`, which reports more).
    for text in [
        "action def A { first start { first a then b; } }",
        "enum def E { first a then b; }",
    ] {
        assert_eq!(
            codes(text).first(),
            Some(&"syntax::misplaced-member"),
            "{text}"
        );
    }
}

#[test]
fn a_target_succession_has_a_member_prefix() {
    // ActionTargetSuccessionMember and EntryTransitionMember are `MemberPrefix …` (8.2.2.17.1,
    // 8.2.2.18.1).
    assert!(codes("action def A { action a; private then b; }").is_empty());
    assert!(codes("state def S { entry; private then off; state off; }").is_empty());
}

#[test]
fn misplaced_successions_and_transitions_are_reported_at_their_keyword() {
    assert_eq!(
        at("package P { first x; }"),
        [("syntax::misplaced-member", "first".to_string())]
    );
    assert_eq!(
        at("part def P { succession s first a if g then b; }"),
        [("syntax::misplaced-member", "succession".to_string())]
    );
    assert_eq!(
        at("part def P { abstract transition a then b; }"),
        [
            ("syntax::misplaced-member", "transition".to_string()),
            ("syntax::misplaced-prefix", "transition".to_string())
        ]
    );
    // A transition without a prefix, wherever it is, is not said to have one.
    assert!(!codes("part p { @M { transition t first a then b; } }")
        .contains(&"syntax::misplaced-prefix"));
}

#[test]
fn target_successions() {
    // ActionTargetSuccession: a TargetSuccession, `'then' ConnectorEndMember`; a
    // GuardedTargetSuccession, `GuardExpressionMember 'then' TransitionSuccessionMember`; a
    // DefaultTargetSuccession, `'else' TransitionSuccessionMember`. A `then` before a member is
    // a SourceSuccessionMember (ADR 0026).
    check_sysml(
        "action def A { action a; then b; then action c; decide; if x then d; else e; }",
        expect![[r#"
            ActionDefinition
              "action"
              "def"
              Identification "A"
              Body
                "{"
                ActionUsage
                  "action"
                  Identification "a"
                  Body ";"
                SuccessionAsUsage
                  "then"
                  ConnectorEnd
                    OwnedReferenceSubsetting
                      QualifiedName "b"
                  Body ";"
                SourceSuccession "then"
                ActionUsage
                  "action"
                  Identification "c"
                  Body ";"
                DecisionNode
                  "decide"
                  Body ";"
                TransitionUsage
                  "if"
                  FeatureReferenceExpression
                    QualifiedName "x"
                  "then"
                  Succession
                    ConnectorEnd
                      OwnedReferenceSubsetting
                        QualifiedName "d"
                  Body ";"
                TransitionUsage
                  "else"
                  Succession
                    ConnectorEnd
                      OwnedReferenceSubsetting
                        QualifiedName "e"
                  Body ";"
                "}"
        "#]],
    );
}

// SysML 8.2.2.18.1 and 8.2.2.18.2: state definitions and usages.

#[test]
fn state_definitions() {
    // StateDefinition: `OccurrenceDefinitionPrefix 'state' 'def' DefinitionDeclaration
    // StateDefBody`, where StateDefBody is `';' | 'parallel'? '{' StateBodyItem* '}'`.
    check_sysml(
        "state def S parallel { state a; state b; } state def T;",
        expect![[r#"
            StateDefinition
              "state"
              "def"
              Identification "S"
              "parallel"
              Body
                "{"
                StateUsage
                  "state"
                  Identification "a"
                  Body ";"
                StateUsage
                  "state"
                  Identification "b"
                  Body ";"
                "}"
            StateDefinition
              "state"
              "def"
              Identification "T"
              Body ";"
        "#]],
    );
    assert_eq!(codes("state def S parallel;"), ["syntax::expected-token"]);
}

#[test]
fn state_usages() {
    // StateUsage: `OccurrenceUsagePrefix 'state' ActionUsageDeclaration StateUsageBody`;
    // ExhibitStateUsage: `OccurrenceUsagePrefix 'exhibit' ( OwnedReferenceSubsetting
    // FeatureSpecializationPart? | 'state' UsageDeclaration ) ValuePart? StateUsageBody`.
    check_sysml(
        "state s : S { } exhibit state e parallel { } exhibit s2 redefines s;",
        expect![[r#"
            StateUsage
              "state"
              Identification "s"
              ":"
              OwnedFeatureTyping
                QualifiedName "S"
              Body "{" "}"
            ExhibitStateUsage
              "exhibit"
              "state"
              Identification "e"
              "parallel"
              Body "{" "}"
            ExhibitStateUsage
              "exhibit"
              OwnedReferenceSubsetting
                QualifiedName "s2"
              "redefines"
              OwnedRedefinition
                QualifiedName "s"
              Body ";"
        "#]],
    );
}

#[test]
fn entry_do_and_exit_actions() {
    // EntryActionMember, DoActionMember and ExitActionMember: `MemberPrefix ( 'entry' | 'do' |
    // 'exit' ) StateActionUsage`, where a StateActionUsage is `EmptyActionUsage ';'` or a
    // perform, accept, send or assignment declaration and its ActionBody.
    check_sysml(
        "state s { entry action initial; do providePower; exit; do accept S via p; \
         exit send x to y; entry assign a := 1; }",
        expect![[r#"
            StateUsage
              "state"
              Identification "s"
              Body
                "{"
                PerformActionUsage
                  "entry"
                  "action"
                  Identification "initial"
                  Body ";"
                PerformActionUsage
                  "do"
                  OwnedReferenceSubsetting
                    QualifiedName "providePower"
                  Body ";"
                ActionUsage
                  "exit"
                  Body ";"
                AcceptActionUsage
                  "do"
                  "accept"
                  PayloadFeature
                    OwnedFeatureTyping
                      QualifiedName "S"
                  "via"
                  ReferenceUsage
                    FeatureValue
                      FeatureReferenceExpression
                        QualifiedName "p"
                  Body ";"
                SendActionUsage
                  "exit"
                  "send"
                  ReferenceUsage
                    FeatureValue
                      FeatureReferenceExpression
                        QualifiedName "x"
                  "to"
                  ReferenceUsage
                    FeatureValue
                      FeatureReferenceExpression
                        QualifiedName "y"
                  Body ";"
                AssignmentActionUsage
                  "entry"
                  "assign"
                  QualifiedName "a"
                  ":="
                  ReferenceUsage
                    FeatureValue
                      LiteralInteger "1"
                  Body ";"
                "}"
        "#]],
    );
}

#[test]
fn an_entry_action_ending_a_nested_state_does_not_reach_the_outer_body() {
    // The `then off;` after a nested state whose last member is an entry action is a
    // TargetTransitionUsage of the outer body, not an EntryTransitionMember (8.2.2.18.1).
    check_sysml(
        "state def S { state s { entry a; } then off { } }",
        expect![[r#"
            StateDefinition
              "state"
              "def"
              Identification "S"
              Body
                "{"
                StateUsage
                  "state"
                  Identification "s"
                  Body
                    "{"
                    PerformActionUsage
                      "entry"
                      OwnedReferenceSubsetting
                        QualifiedName "a"
                      Body ";"
                    "}"
                TransitionUsage
                  "then"
                  Succession
                    ConnectorEnd
                      OwnedReferenceSubsetting
                        QualifiedName "off"
                  Body "{" "}"
                "}"
        "#]],
    );
}

#[test]
fn entry_transitions() {
    // EntryTransitionMember (8.2.2.18.1): after the entry action, `( GuardedTargetSuccession |
    // 'then' TargetSuccession ) ';'`, any number of them.
    check_sysml(
        "state def S { entry; then off; entry action init; if c then a; if not c then b; }",
        expect![[r#"
            StateDefinition
              "state"
              "def"
              Identification "S"
              Body
                "{"
                ActionUsage
                  "entry"
                  Body ";"
                SuccessionAsUsage
                  "then"
                  ConnectorEnd
                    OwnedReferenceSubsetting
                      QualifiedName "off"
                  ";"
                PerformActionUsage
                  "entry"
                  "action"
                  Identification "init"
                  Body ";"
                TransitionUsage
                  "if"
                  FeatureReferenceExpression
                    QualifiedName "c"
                  "then"
                  Succession
                    ConnectorEnd
                      OwnedReferenceSubsetting
                        QualifiedName "a"
                  ";"
                TransitionUsage
                  "if"
                  UnaryExpression
                    "not"
                    FeatureReferenceExpression
                      QualifiedName "c"
                  "then"
                  Succession
                    ConnectorEnd
                      OwnedReferenceSubsetting
                        QualifiedName "b"
                  ";"
                "}"
        "#]],
    );
}

// SysML 8.2.2.18.3: transition usages.

#[test]
fn target_transition_usages() {
    // TargetTransitionUsage: after a member of a state body, `( 'transition' ( TriggerActionMember
    // )? ( GuardExpressionMember )? ( EffectBehaviorMember )? | TriggerActionMember … |
    // GuardExpressionMember … )? 'then' TransitionSuccessionMember ActionBody`.
    check_sysml(
        "state def S { state off; accept TurnOn via p then on; \
         accept after 5 [min] if e do send new T() via p then off; state on; if c then off; \
         then off; transition accept X then on; }",
        expect![[r#"
            StateDefinition
              "state"
              "def"
              Identification "S"
              Body
                "{"
                StateUsage
                  "state"
                  Identification "off"
                  Body ";"
                TransitionUsage
                  AcceptActionUsage
                    "accept"
                    PayloadFeature
                      OwnedFeatureTyping
                        QualifiedName "TurnOn"
                    "via"
                    ReferenceUsage
                      FeatureValue
                        FeatureReferenceExpression
                          QualifiedName "p"
                  "then"
                  Succession
                    ConnectorEnd
                      OwnedReferenceSubsetting
                        QualifiedName "on"
                  Body ";"
                TransitionUsage
                  AcceptActionUsage
                    "accept"
                    PayloadFeature
                      FeatureValue
                        TriggerInvocationExpression
                          "after"
                          BracketExpression
                            LiteralInteger "5"
                            "["
                            FeatureReferenceExpression
                              QualifiedName "min"
                            "]"
                  "if"
                  FeatureReferenceExpression
                    QualifiedName "e"
                  SendActionUsage
                    "do"
                    "send"
                    ReferenceUsage
                      FeatureValue
                        ConstructorExpression
                          "new"
                          QualifiedName "T"
                          ArgumentList "(" ")"
                    "via"
                    ReferenceUsage
                      FeatureValue
                        FeatureReferenceExpression
                          QualifiedName "p"
                  "then"
                  Succession
                    ConnectorEnd
                      OwnedReferenceSubsetting
                        QualifiedName "off"
                  Body ";"
                StateUsage
                  "state"
                  Identification "on"
                  Body ";"
                TransitionUsage
                  "if"
                  FeatureReferenceExpression
                    QualifiedName "c"
                  "then"
                  Succession
                    ConnectorEnd
                      OwnedReferenceSubsetting
                        QualifiedName "off"
                  Body ";"
                TransitionUsage
                  "then"
                  Succession
                    ConnectorEnd
                      OwnedReferenceSubsetting
                        QualifiedName "off"
                  Body ";"
                TransitionUsage
                  "transition"
                  AcceptActionUsage
                    "accept"
                    PayloadFeature
                      OwnedFeatureTyping
                        QualifiedName "X"
                  "then"
                  Succession
                    ConnectorEnd
                      OwnedReferenceSubsetting
                        QualifiedName "on"
                  Body ";"
                "}"
        "#]],
    );
}

#[test]
fn transition_usages() {
    // TransitionUsage: `'transition' ( UsageDeclaration 'first' )? FeatureChainMember (
    // TriggerActionMember )? ( GuardExpressionMember )? ( EffectBehaviorMember )? 'then'
    // TransitionSuccessionMember ActionBody`, where an EffectBehaviorUsage is empty or a
    // declaration with an optional `'{' ActionBodyItem* '}'`.
    check_sysml(
        "state def S { transition initial then off; \
         transition t first off accept s : S via p if g do send new X() to c then on; \
         transition first init if g then off; transition first a do action e { } then b { } }",
        expect![[r#"
            StateDefinition
              "state"
              "def"
              Identification "S"
              Body
                "{"
                TransitionUsage
                  "transition"
                  QualifiedName "initial"
                  "then"
                  Succession
                    ConnectorEnd
                      OwnedReferenceSubsetting
                        QualifiedName "off"
                  Body ";"
                TransitionUsage
                  "transition"
                  Identification "t"
                  "first"
                  QualifiedName "off"
                  AcceptActionUsage
                    "accept"
                    PayloadFeature
                      Identification "s"
                      ":"
                      OwnedFeatureTyping
                        QualifiedName "S"
                    "via"
                    ReferenceUsage
                      FeatureValue
                        FeatureReferenceExpression
                          QualifiedName "p"
                  "if"
                  FeatureReferenceExpression
                    QualifiedName "g"
                  SendActionUsage
                    "do"
                    "send"
                    ReferenceUsage
                      FeatureValue
                        ConstructorExpression
                          "new"
                          QualifiedName "X"
                          ArgumentList "(" ")"
                    "to"
                    ReferenceUsage
                      FeatureValue
                        FeatureReferenceExpression
                          QualifiedName "c"
                  "then"
                  Succession
                    ConnectorEnd
                      OwnedReferenceSubsetting
                        QualifiedName "on"
                  Body ";"
                TransitionUsage
                  "transition"
                  "first"
                  QualifiedName "init"
                  "if"
                  FeatureReferenceExpression
                    QualifiedName "g"
                  "then"
                  Succession
                    ConnectorEnd
                      OwnedReferenceSubsetting
                        QualifiedName "off"
                  Body ";"
                TransitionUsage
                  "transition"
                  "first"
                  QualifiedName "a"
                  PerformActionUsage
                    "do"
                    "action"
                    Identification "e"
                    Body "{" "}"
                  "then"
                  Succession
                    ConnectorEnd
                      OwnedReferenceSubsetting
                        QualifiedName "b"
                  Body "{" "}"
                "}"
        "#]],
    );
}

#[test]
fn only_a_state_body_has_transitions() {
    assert_eq!(
        codes("part def P { transition a then b; }"),
        ["syntax::misplaced-member"]
    );
    assert_eq!(
        codes("state def S { abstract transition a then b; }"),
        ["syntax::misplaced-prefix"]
    );
    assert_eq!(
        codes("part def P { abstract transition a then b; }"),
        ["syntax::misplaced-member", "syntax::misplaced-prefix"]
    );
    assert_eq!(
        codes("enum def E { transition a then b; }").first(),
        Some(&"syntax::misplaced-member")
    );
    assert_eq!(
        codes("state def S { transition a accept X; }"),
        ["syntax::expected-token"]
    );
}

// The corpus.

#[test]
fn the_corpus_actions_and_states_parse() {
    // Until every SysML source of the corpus parses (the end of step 1b.1), the files that use
    // later clauses still have diagnostics; none of them is on a line with an action or state
    // keyword, other than lines that also have a keyword of those later clauses (an `if`
    // expression in an `assert constraint`).
    const WORDS: &[&str] = &[
        "action",
        "perform",
        "merge",
        "decide",
        "join",
        "fork",
        "accept",
        "send",
        "assign",
        "terminate",
        "if",
        "else",
        "while",
        "loop",
        "until",
        "for",
        "first",
        "then",
        "state",
        "exhibit",
        "transition",
        "entry",
        "do",
        "exit",
        "parallel",
        "via",
        "at",
        "after",
        "when",
    ];
    const LATER: &[&str] = &[
        "calc",
        "constraint",
        "assert",
        "return",
        "requirement",
        "satisfy",
        "concern",
        "case",
        "analysis",
        "verification",
        "use",
        "include",
        "view",
        "viewpoint",
        "rendering",
        "render",
        "expose",
        "objective",
        "subject",
        "actor",
        "stakeholder",
    ];
    let has = |line: &str, words: &[&str]| {
        line.split(|c: char| !c.is_alphanumeric())
            .any(|w| words.contains(&w))
    };
    let corpus = sysml_corpus::Corpus::load().unwrap();
    let mut lines = 0;
    for s in corpus.sources().filter(|s| s.id.ends_with(".sysml")) {
        let p = sysml_syntax::parse(Language::SysML, &s.text);
        assert_eq!(p.syntax().text().to_string(), s.text, "{}", s.id);
        let starts: Vec<usize> = std::iter::once(0)
            .chain(s.text.match_indices('\n').map(|(i, _)| i + 1))
            .collect();
        lines += s
            .text
            .lines()
            .filter(|l| has(l, WORDS) && !has(l, LATER))
            .count();
        for d in p.diagnostics() {
            let line = starts.partition_point(|&i| i <= usize::from(d.range.start()));
            let text = s.text.lines().nth(line - 1).unwrap_or("");
            assert!(
                !has(text, WORDS) || has(text, LATER),
                "{}:{line}: {} {}",
                s.id,
                d.code,
                d.message
            );
        }
    }
    assert_eq!(lines, 1304, "the lines with the words");
}
