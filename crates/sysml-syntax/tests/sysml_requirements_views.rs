// SPDX-License-Identifier: Apache-2.0
//! The SysML grammar of calculations, constraints, requirements, cases, views and renderings,
//! SysML 8.2.2.19–8.2.2.26 (step 1b.1): one test per production, from its EBNF, against a tree
//! snapshot (see `grammar.rs` for the format; `UPDATE_EXPECT=1` rewrites them for review).

mod common;

use common::{check_sysml, codes_in};
use expect_test::expect;
use sysml_syntax::Language;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

fn codes(text: &str) -> Vec<&'static str> {
    codes_in(Language::SysML, text)
}

// SysML 8.2.2.19: calculations.

#[test]
fn calculations() {
    // CalculationDefinition: `OccurrenceDefinitionPrefix 'calc' 'def' DefinitionDeclaration
    // CalculationBody`; CalculationUsage: `OccurrenceUsagePrefix 'calc' ActionUsageDeclaration
    // CalculationBody`, where CalculationBody is `';' | '{' CalculationBodyItem* (
    // ResultExpressionMember )? '}'` and a ReturnParameterMember is `MemberPrefix? 'return'
    // UsageElement`.
    check_sysml(
        "calc def C { in x : Real; return r : Real = x * 2; x + 1 } calc c : C;",
        expect![[r#"
            CalculationDefinition
              "calc"
              "def"
              Identification "C"
              Body
                "{"
                ReferenceUsage
                  "in"
                  Identification "x"
                  ":"
                  OwnedFeatureTyping
                    QualifiedName "Real"
                  Body ";"
                ReferenceUsage
                  "return"
                  Identification "r"
                  ":"
                  OwnedFeatureTyping
                    QualifiedName "Real"
                  FeatureValue
                    "="
                    BinaryExpression
                      FeatureReferenceExpression
                        QualifiedName "x"
                      "*"
                      LiteralInteger "2"
                  Body ";"
                ResultExpressionMember
                  BinaryExpression
                    FeatureReferenceExpression
                      QualifiedName "x"
                    "+"
                    LiteralInteger "1"
                "}"
            CalculationUsage
              "calc"
              Identification "c"
              ":"
              OwnedFeatureTyping
                QualifiedName "C"
              Body ";"
        "#]],
    );
}

#[test]
fn a_return_parameter_is_any_usage() {
    assert!(codes(
        "calc def C { return : Real; } calc def D { return attribute a; } \
         calc def E { protected return ref r[0..*]; }"
    )
    .is_empty());
    // Only a calculation or case body has one (8.2.2.19), and it is a usage.
    assert_eq!(
        codes("part def P { return x; }"),
        ["syntax::misplaced-member"]
    );
    assert_eq!(codes("calc def C { return; }"), ["syntax::expected-member"]);
}

#[test]
fn if_in_a_calculation_body() {
    // A result expression may be a conditional expression; an IfNode has a body (ADR 0026).
    check_sysml(
        "calc def C { if x { } if x ? 1 else 2 }",
        expect![[r#"
        CalculationDefinition
          "calc"
          "def"
          Identification "C"
          Body
            "{"
            IfActionUsage
              "if"
              FeatureReferenceExpression
                QualifiedName "x"
              ActionUsage
                Body "{" "}"
            ResultExpressionMember
              ConditionalExpression
                "if"
                FeatureReferenceExpression
                  QualifiedName "x"
                "?"
                LiteralInteger "1"
                "else"
                LiteralInteger "2"
            "}"
    "#]],
    );
}

#[test]
fn a_body_argument_in_the_condition_of_a_result_expression() {
    // The body argument of an operation in the condition is not an IfNode's body (ADR 0026).
    for text in [
        "calc def F { in xs : Real[*]; if xs->exists {in x : Real; x > 0} ? 1 else 0 }",
        "calc def F { in xs : Real[*]; if xs.?{in x; x > 0}->notEmpty() ? 1 else 0 }",
        "calc def F { in xs : Real[*]; if xs->S::forAll {in x; x > 0} ? 1 else 0 }",
    ] {
        assert!(codes(text).is_empty(), "{text}");
    }
    assert!(codes("calc def F { if xs->exists {in x; x > 0} { } }").is_empty());
}

#[test]
fn a_result_expression_cites_the_sysml_clause() {
    let p = sysml_syntax::parse(Language::SysML, "constraint def C { in x : Real; x > 0; }");
    let d = &p.diagnostics()[0];
    assert_eq!(
        (d.code, d.clause),
        ("syntax::misplaced-member", Some("SysML 8.2.2.19"))
    );
}

// SysML 8.2.2.20: constraints.

#[test]
fn constraints() {
    // ConstraintDefinition and ConstraintUsage: `'constraint' 'def' DefinitionDeclaration
    // CalculationBody` and `'constraint' ConstraintUsageDeclaration CalculationBody`;
    // AssertConstraintUsage: `OccurrenceUsagePrefix 'assert' 'not'? ( OwnedReferenceSubsetting
    // FeatureSpecializationPart? | 'constraint' ConstraintUsageDeclaration ) CalculationBody`.
    check_sysml(
        "constraint def M { attribute m; m > 0 } constraint c : M; \
         assert constraint { a > 0 } assert not c;",
        expect![[r#"
            ConstraintDefinition
              "constraint"
              "def"
              Identification "M"
              Body
                "{"
                AttributeUsage
                  "attribute"
                  Identification "m"
                  Body ";"
                ResultExpressionMember
                  BinaryExpression
                    FeatureReferenceExpression
                      QualifiedName "m"
                    ">"
                    LiteralInteger "0"
                "}"
            ConstraintUsage
              "constraint"
              Identification "c"
              ":"
              OwnedFeatureTyping
                QualifiedName "M"
              Body ";"
            AssertConstraintUsage
              "assert"
              "constraint"
              Body
                "{"
                ResultExpressionMember
                  BinaryExpression
                    FeatureReferenceExpression
                      QualifiedName "a"
                    ">"
                    LiteralInteger "0"
                "}"
            AssertConstraintUsage
              "assert"
              "not"
              OwnedReferenceSubsetting
                QualifiedName "c"
              Body ";"
        "#]],
    );
}

// SysML 8.2.2.21: requirements and concerns.

#[test]
fn requirement_definitions() {
    // RequirementDefinition: `'requirement' 'def' DefinitionDeclaration RequirementBody`, whose
    // items are DefinitionBodyItems, a SubjectMember, RequirementConstraintMembers (`assume` and
    // `require`), FramedConcernMembers, RequirementVerificationMembers, ActorMembers and
    // StakeholderMembers.
    check_sysml(
        "requirement def <'1.1'> R { subject v : Vehicle; assume constraint { m > 0 } \
         require c { } frame concern f : F; verify r; actor a; stakeholder s : S; }",
        expect![[r#"
            RequirementDefinition
              "requirement"
              "def"
              Identification
                ShortName "<" "'1.1'" ">"
                "R"
              Body
                "{"
                ReferenceUsage
                  "subject"
                  Identification "v"
                  ":"
                  OwnedFeatureTyping
                    QualifiedName "Vehicle"
                  Body ";"
                ConstraintUsage
                  "assume"
                  "constraint"
                  Body
                    "{"
                    ResultExpressionMember
                      BinaryExpression
                        FeatureReferenceExpression
                          QualifiedName "m"
                        ">"
                        LiteralInteger "0"
                    "}"
                ConstraintUsage
                  "require"
                  OwnedReferenceSubsetting
                    QualifiedName "c"
                  Body "{" "}"
                ConcernUsage
                  "frame"
                  "concern"
                  Identification "f"
                  ":"
                  OwnedFeatureTyping
                    QualifiedName "F"
                  Body ";"
                RequirementUsage
                  "verify"
                  OwnedReferenceSubsetting
                    QualifiedName "r"
                  Body ";"
                PartUsage
                  "actor"
                  Identification "a"
                  Body ";"
                PartUsage
                  "stakeholder"
                  Identification "s"
                  ":"
                  OwnedFeatureTyping
                    QualifiedName "S"
                  Body ";"
                "}"
        "#]],
    );
    // Prefix metadata may stand for the keyword of an owned constraint (8.2.2.21.1).
    assert!(codes("requirement def R { require #m c; }").is_empty());
}

#[test]
fn requirement_members_are_in_requirement_bodies() {
    for text in [
        "part def P { subject s; }",
        "part def P { require c; }",
        "case def C { stakeholder s; }",
        "requirement def R { objective o; }",
    ] {
        assert_eq!(codes(text), ["syntax::misplaced-member"], "{text}");
    }
}

#[test]
fn satisfy_requirement_usages() {
    // SatisfyRequirementUsage: `'assert'? 'not'? 'satisfy' ( OwnedReferenceSubsetting
    // FeatureSpecializationPart? | 'requirement' UsageDeclaration ) ValuePart? ( 'by'
    // SatisfactionSubjectMember )? RequirementBody`, as 7.21.4 writes it (ADR 0026).
    check_sysml(
        "satisfy requirement b : B by v1 { } satisfy x by v.e; not satisfy x by v2; \
         assert not satisfy y;",
        expect![[r#"
            SatisfyRequirementUsage
              "satisfy"
              "requirement"
              Identification "b"
              ":"
              OwnedFeatureTyping
                QualifiedName "B"
              "by"
              ReferenceUsage
                FeatureValue
                  FeatureReferenceExpression
                    QualifiedName "v1"
              Body "{" "}"
            SatisfyRequirementUsage
              "satisfy"
              OwnedReferenceSubsetting
                QualifiedName "x"
              "by"
              ReferenceUsage
                FeatureValue
                  FeatureReferenceExpression
                    FeatureChain
                      QualifiedName "v"
                      "."
                      QualifiedName "e"
              Body ";"
            SatisfyRequirementUsage
              "not"
              "satisfy"
              OwnedReferenceSubsetting
                QualifiedName "x"
              "by"
              ReferenceUsage
                FeatureValue
                  FeatureReferenceExpression
                    QualifiedName "v2"
              Body ";"
            SatisfyRequirementUsage
              "assert"
              "not"
              "satisfy"
              OwnedReferenceSubsetting
                QualifiedName "y"
              Body ";"
        "#]],
    );
}

#[test]
fn not_satisfy_follows_then() {
    // A SatisfyRequirementUsage is an occurrence usage, which a SourceSuccessionMember precedes.
    assert!(codes("action a { then not satisfy R by v; }").is_empty());
    assert!(codes("part p { then not satisfy R by v; }").is_empty());
}

#[test]
fn an_assert_has_no_extension_keyword() {
    // AssertConstraintUsage (8.2.2.20) has no `UsageExtensionKeyword+` form.
    assert!(!codes("part p { assert #m c; }").is_empty());
}

#[test]
fn concerns_and_viewpoints() {
    // ConcernDefinition, ConcernUsage, ViewpointDefinition and ViewpointUsage: definitions and
    // usages with a RequirementBody (8.2.2.21.3, 8.2.2.26.3). A framed concern has a concern's
    // body (ADR 0026).
    check_sysml(
        "concern def C { stakeholder s; } viewpoint def V { frame concern vs : VS { stakeholder t; } } \
         viewpoint v : V;",
        expect![[r#"
            ConcernDefinition
              "concern"
              "def"
              Identification "C"
              Body
                "{"
                PartUsage
                  "stakeholder"
                  Identification "s"
                  Body ";"
                "}"
            ViewpointDefinition
              "viewpoint"
              "def"
              Identification "V"
              Body
                "{"
                ConcernUsage
                  "frame"
                  "concern"
                  Identification "vs"
                  ":"
                  OwnedFeatureTyping
                    QualifiedName "VS"
                  Body
                    "{"
                    PartUsage
                      "stakeholder"
                      Identification "t"
                      Body ";"
                    "}"
                "}"
            ViewpointUsage
              "viewpoint"
              Identification "v"
              ":"
              OwnedFeatureTyping
                QualifiedName "V"
              Body ";"
        "#]],
    );
}

// SysML 8.2.2.22–8.2.2.25: cases.

#[test]
fn cases() {
    // CaseDefinition and CaseUsage, with a CaseBody: `'{' CaseBodyItem* (
    // ResultExpressionMember )? '}'`, whose items are ActionBodyItems, a SubjectMember,
    // ActorMembers and an ObjectiveMember, `'objective' UsageExtensionKeyword*
    // ConstraintUsageDeclaration RequirementBody`. A case body has return parameters too (ADR
    // 0026).
    check_sysml(
        "case def C { subject s; actor a; objective o { require r; } return : Real; s.m } case c : C;",
        expect![[r#"
            CaseDefinition
              "case"
              "def"
              Identification "C"
              Body
                "{"
                ReferenceUsage
                  "subject"
                  Identification "s"
                  Body ";"
                PartUsage
                  "actor"
                  Identification "a"
                  Body ";"
                RequirementUsage
                  "objective"
                  Identification "o"
                  Body
                    "{"
                    ConstraintUsage
                      "require"
                      OwnedReferenceSubsetting
                        QualifiedName "r"
                      Body ";"
                    "}"
                ReferenceUsage
                  "return"
                  ":"
                  OwnedFeatureTyping
                    QualifiedName "Real"
                  Body ";"
                ResultExpressionMember
                  FeatureChainExpression
                    FeatureReferenceExpression
                      QualifiedName "s"
                    "."
                    QualifiedName "m"
                "}"
            CaseUsage
              "case"
              Identification "c"
              ":"
              OwnedFeatureTyping
                QualifiedName "C"
              Body ";"
        "#]],
    );
}

#[test]
fn analysis_and_verification_cases() {
    // AnalysisCaseDefinition, VerificationCaseDefinition and their usages (8.2.2.23,
    // 8.2.2.24); a verified requirement in the objective's RequirementBody.
    check_sysml(
        "analysis def A { subject v; objective : Max; } verification def V { objective { verify r; } } \
         analysis a; verification v : V;",
        expect![[r#"
            AnalysisCaseDefinition
              "analysis"
              "def"
              Identification "A"
              Body
                "{"
                ReferenceUsage
                  "subject"
                  Identification "v"
                  Body ";"
                RequirementUsage
                  "objective"
                  ":"
                  OwnedFeatureTyping
                    QualifiedName "Max"
                  Body ";"
                "}"
            VerificationCaseDefinition
              "verification"
              "def"
              Identification "V"
              Body
                "{"
                RequirementUsage
                  "objective"
                  Body
                    "{"
                    RequirementUsage
                      "verify"
                      OwnedReferenceSubsetting
                        QualifiedName "r"
                      Body ";"
                    "}"
                "}"
            AnalysisCaseUsage
              "analysis"
              Identification "a"
              Body ";"
            VerificationCaseUsage
              "verification"
              Identification "v"
              ":"
              OwnedFeatureTyping
                QualifiedName "V"
              Body ";"
        "#]],
    );
}

#[test]
fn use_cases() {
    // UseCaseDefinition, `'use' 'case' 'def'`, UseCaseUsage, `'use' 'case'`, and
    // IncludeUseCaseUsage: `'include' ( OwnedReferenceSubsetting FeatureSpecializationPart? | 'use'
    // 'case' UsageDeclaration ) ValuePart? CaseBody` (8.2.2.25).
    check_sysml(
        "use case def U { actor d; include use case g :> get [1..5]; include h; } use case u : U;",
        expect![[r#"
            UseCaseDefinition
              "use"
              "case"
              "def"
              Identification "U"
              Body
                "{"
                PartUsage
                  "actor"
                  Identification "d"
                  Body ";"
                IncludeUseCaseUsage
                  "include"
                  "use"
                  "case"
                  Identification "g"
                  ":>"
                  OwnedSubsetting
                    QualifiedName "get"
                  MultiplicityBounds
                    "["
                    LiteralInteger "1"
                    ".."
                    LiteralInteger "5"
                    "]"
                  Body ";"
                IncludeUseCaseUsage
                  "include"
                  OwnedReferenceSubsetting
                    QualifiedName "h"
                  Body ";"
                "}"
            UseCaseUsage
              "use"
              "case"
              Identification "u"
              ":"
              OwnedFeatureTyping
                QualifiedName "U"
              Body ";"
        "#]],
    );
    assert_eq!(codes("use u;"), ["syntax::expected-token"]);
}

// SysML 8.2.2.26: views, viewpoints and renderings.

#[test]
fn views() {
    // ViewDefinition, `'view' 'def' DefinitionDeclaration ViewDefinitionBody`, whose items are
    // DefinitionBodyItems, ElementFilterMembers and ViewRenderingMembers; ViewUsage, `'view'
    // UsageDeclaration? ValuePart? ViewBody`, whose items add Expose, `'expose' (
    // MembershipExpose | NamespaceExpose ) RelationshipBody`.
    check_sysml(
        "view def V { filter @Safety; render asTreeDiagram; } \
         view v : V { expose P::**; expose P::*[@S]; render rendering r; }",
        expect![[r#"
            ViewDefinition
              "view"
              "def"
              Identification "V"
              Body
                "{"
                ElementFilterMember
                  "filter"
                  ClassificationExpression
                    "@"
                    QualifiedName "Safety"
                  ";"
                RenderingUsage
                  "render"
                  OwnedReferenceSubsetting
                    QualifiedName "asTreeDiagram"
                  Body ";"
                "}"
            ViewUsage
              "view"
              Identification "v"
              ":"
              OwnedFeatureTyping
                QualifiedName "V"
              Body
                "{"
                Expose
                  "expose"
                  QualifiedName "P"
                  "::"
                  "**"
                  Body ";"
                Expose
                  "expose"
                  QualifiedName "P"
                  "::"
                  "*"
                  FilterPackageMember
                    "["
                    ClassificationExpression
                      "@"
                      QualifiedName "S"
                    "]"
                  Body ";"
                RenderingUsage
                  "render"
                  "rendering"
                  Identification "r"
                  Body ";"
                "}"
        "#]],
    );
    // Only a view usage exposes (8.2.2.26.2), with no visibility and no `all`.
    assert_eq!(
        codes("view def V { expose P::*; }"),
        ["syntax::misplaced-member"]
    );
    assert_eq!(
        codes("view v { public expose P::*; }"),
        ["syntax::misplaced-visibility"]
    );
    assert_eq!(
        codes("view v { expose all P::*; }"),
        ["syntax::misplaced-prefix"]
    );
    // An element filter is in a package or a view (8.2.2.26.1).
    assert_eq!(
        codes("part def P { filter true; }"),
        ["syntax::misplaced-member"]
    );
}

#[test]
fn renderings() {
    // RenderingDefinition: `OccurrenceDefinitionPrefix 'rendering' 'def' Definition`;
    // RenderingUsage: `OccurrenceUsagePrefix 'rendering' Usage` (8.2.2.26.4).
    check_sysml(
        "rendering def R; rendering r : R { }",
        expect![[r#"
        RenderingDefinition
          "rendering"
          "def"
          Identification "R"
          Body ";"
        RenderingUsage
          "rendering"
          Identification "r"
          ":"
          OwnedFeatureTyping
            QualifiedName "R"
          Body "{" "}"
    "#]],
    );
}

// SysML 8.2.2.27: metadata about elements.

#[test]
fn a_metadata_usage_about_elements() {
    // MetadataUsage: `… MetadataUsageDeclaration ( 'about' Annotation ( ',' Annotation )* )?
    // MetadataBody`.
    assert!(codes("@Risk about a::b, c { text = \"x\"; }").is_empty());
}
