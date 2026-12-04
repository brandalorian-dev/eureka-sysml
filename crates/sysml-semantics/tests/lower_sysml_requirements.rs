// SPDX-License-Identifier: Apache-2.0
//! The lowering of SysML 8.2.2.19–8.2.2.26 (step 1b.2): calculations, constraints,
//! requirements and concerns, cases, analysis, verification and use cases, views, viewpoints and
//! renderings; one test per production, from its abstract syntax synthesis notation, against a
//! snapshot of the elements (`UPDATE_EXPECT=1 cargo test -p sysml-semantics` rewrites them, for
//! review). ADR 0027 records the readings.

mod dump;

use expect_test::{expect, Expect};
use sysml_syntax::Language;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

fn check(text: &str, expect: Expect) {
    dump::check(Language::SysML, text, expect);
}

// SysML 8.2.2.19–8.2.2.20: calculations and constraints.

#[test]
fn calculations() {
    // CalculationBody: CalculationBodyItems, with ReturnParameterMember : ReturnParameterMembership
    // (its usage has direction `out`, ADR 0027, 2), and a ResultExpressionMember.
    check(
        "calc def C { in x; return r : R; x + 1 } part def P { calc c : C { 2 } }",
        expect![[r#"
            OwningMembership
              · CalculationDefinition declaredName="C"
                FeatureMembership
                  · ReferenceUsage declaredName="x" direction=in
                ReturnParameterMembership
                  · ReferenceUsage declaredName="r" direction=out
                    FeatureTyping typedFeature->owner type->R
                ResultExpressionMembership
                  · OperatorExpression operator="+"
                    ParameterMembership
                      · Feature direction=in
                        FeatureValue
                          · FeatureReferenceExpression
                            Membership memberElement->x
                            ReturnParameterMembership
                              · Feature direction=out
                    ParameterMembership
                      · Feature direction=in
                        FeatureValue
                          · LiteralInteger value=1
                    ReturnParameterMembership
                      · Feature direction=out
            OwningMembership
              · PartDefinition declaredName="P"
                FeatureMembership
                  · CalculationUsage declaredName="c" isComposite=true
                    FeatureTyping typedFeature->owner type->C
                    ResultExpressionMembership
                      · LiteralInteger value=2
        "#]],
    );
}

#[test]
fn constraints_and_assertions() {
    // ConstraintUsage; AssertConstraintUsage: `'assert' ( isNegated ?= 'not' )?` with an
    // OwnedReferenceSubsetting or `'constraint' ConstraintUsageDeclaration`.
    check(
        "constraint def K { x > 0 } part def P { constraint k : K; assert constraint a { true } \
         assert not k; }",
        expect![[r#"
            OwningMembership
              · ConstraintDefinition declaredName="K"
                ResultExpressionMembership
                  · OperatorExpression operator=">"
                    ParameterMembership
                      · Feature direction=in
                        FeatureValue
                          · FeatureReferenceExpression
                            Membership memberElement->x
                            ReturnParameterMembership
                              · Feature direction=out
                    ParameterMembership
                      · Feature direction=in
                        FeatureValue
                          · LiteralInteger value=0
                    ReturnParameterMembership
                      · Feature direction=out
            OwningMembership
              · PartDefinition declaredName="P"
                FeatureMembership
                  · ConstraintUsage declaredName="k" isComposite=true
                    FeatureTyping typedFeature->owner type->K
                FeatureMembership
                  · AssertConstraintUsage declaredName="a" isComposite=true
                    ResultExpressionMembership
                      · LiteralBoolean value=true
                FeatureMembership
                  · AssertConstraintUsage isComposite=true isNegated=true
                    ReferenceSubsetting referencedFeature->k
        "#]],
    );
}

// SysML 8.2.2.21: requirements and concerns.

#[test]
fn requirement_definition_members() {
    // SubjectMember : SubjectMembership, ActorMember : ActorMembership, StakeholderMember :
    // StakeholderMembership (parameters, direction `in`); RequirementConstraintMember :
    // RequirementConstraintMembership with kind assumption or requirement; FramedConcernMember :
    // FramedConcernMembership. A concern usage has its subject (ADR 0027, 3).
    check(
        "requirement def R { subject s : S; actor a; stakeholder h; assume constraint { true } \
         require c; frame f; frame concern k : C; }",
        expect![[r#"
            OwningMembership
              · RequirementDefinition declaredName="R"
                SubjectMembership
                  · ReferenceUsage declaredName="s" direction=in
                    FeatureTyping typedFeature->owner type->S
                ActorMembership
                  · PartUsage declaredName="a" direction=in
                StakeholderMembership
                  · PartUsage declaredName="h" direction=in
                RequirementConstraintMembership kind=assumption
                  · ConstraintUsage isComposite=true
                    ResultExpressionMembership
                      · LiteralBoolean value=true
                RequirementConstraintMembership kind=requirement
                  · ConstraintUsage isComposite=true
                    ReferenceSubsetting referencedFeature->c
                FramedConcernMembership kind=requirement
                  · ConcernUsage isComposite=true
                    SubjectMembership
                      · ReferenceUsage direction=in
                    ReferenceSubsetting referencedFeature->f
                FramedConcernMembership kind=requirement
                  · ConcernUsage declaredName="k" isComposite=true
                    SubjectMembership
                      · ReferenceUsage direction=in
                    FeatureTyping typedFeature->owner type->C
        "#]],
    );
}

#[test]
fn requirement_usages_have_a_subject() {
    // RequirementUsage; with no `subject` member, an empty subject parameter first (ADR 0027, 3).
    check(
        "part def P { requirement r : R; concern c; }",
        expect![[r#"
        OwningMembership
          · PartDefinition declaredName="P"
            FeatureMembership
              · RequirementUsage declaredName="r" isComposite=true
                SubjectMembership
                  · ReferenceUsage direction=in
                FeatureTyping typedFeature->owner type->R
            FeatureMembership
              · ConcernUsage declaredName="c" isComposite=true
                SubjectMembership
                  · ReferenceUsage direction=in
    "#]],
    );
}

#[test]
fn satisfy_requirement_usages() {
    // SatisfyRequirementUsage: `'assert'? ( isNegated ?= 'not' )? 'satisfy'`, an
    // OwnedReferenceSubsetting or `'requirement' UsageDeclaration`, and `'by'
    // SatisfactionSubjectMember`: a SubjectMembership of a SatisfactionParameter :
    // ReferenceUsage whose FeatureValue is a SatisfactionReferenceExpression. Without `by`, the
    // subject is empty (ADR 0027, 3).
    check(
        "part def P { satisfy r by p; assert not satisfy requirement q : R by a.b; satisfy r; }",
        expect![[r#"
            OwningMembership
              · PartDefinition declaredName="P"
                FeatureMembership
                  · SatisfyRequirementUsage isComposite=true
                    ReferenceSubsetting referencedFeature->r
                    SubjectMembership
                      · ReferenceUsage direction=in
                        FeatureValue
                          · FeatureReferenceExpression
                            Membership memberElement->p
                            ReturnParameterMembership
                              · Feature direction=out
                FeatureMembership
                  · SatisfyRequirementUsage declaredName="q" isComposite=true isNegated=true
                    FeatureTyping typedFeature->owner type->R
                    SubjectMembership
                      · ReferenceUsage direction=in
                        FeatureValue
                          · FeatureReferenceExpression
                            OwningMembership
                              · Feature
                                FeatureChaining chainingFeature->a
                                FeatureChaining chainingFeature->b
                            ReturnParameterMembership
                              · Feature direction=out
                FeatureMembership
                  · SatisfyRequirementUsage isComposite=true
                    SubjectMembership
                      · ReferenceUsage direction=in
                    ReferenceSubsetting referencedFeature->r
        "#]],
    );
}

// SysML 8.2.2.22–8.2.2.25: cases.

#[test]
fn case_definitions_and_objectives() {
    // CaseBody: SubjectMember, ActorMember, ObjectiveMember : ObjectiveMembership of an
    // ObjectiveRequirementUsage : RequirementUsage, ReturnParameterMember, ResultExpressionMember.
    check(
        "case def C { subject s; objective o { require k; } actor a; return r; } \
         analysis def A { subject s; objective; x }",
        expect![[r#"
            OwningMembership
              · CaseDefinition declaredName="C"
                SubjectMembership
                  · ReferenceUsage declaredName="s" direction=in
                ObjectiveMembership
                  · RequirementUsage declaredName="o" isComposite=true
                    SubjectMembership
                      · ReferenceUsage direction=in
                    RequirementConstraintMembership kind=requirement
                      · ConstraintUsage isComposite=true
                        ReferenceSubsetting referencedFeature->k
                ActorMembership
                  · PartUsage declaredName="a" direction=in
                ReturnParameterMembership
                  · ReferenceUsage declaredName="r" direction=out
            OwningMembership
              · AnalysisCaseDefinition declaredName="A"
                SubjectMembership
                  · ReferenceUsage declaredName="s" direction=in
                ObjectiveMembership
                  · RequirementUsage isComposite=true
                    SubjectMembership
                      · ReferenceUsage direction=in
                ResultExpressionMembership
                  · FeatureReferenceExpression
                    Membership memberElement->x
                    ReturnParameterMembership
                      · Feature direction=out
        "#]],
    );
}

#[test]
fn verification_cases_verify_requirements() {
    // RequirementVerificationMember : RequirementVerificationMembership, `kind = 'requirement'`,
    // of a RequirementVerificationUsage : RequirementUsage.
    check(
        "verification def V { objective { verify r; verify requirement q : Q; } }",
        expect![[r#"
            OwningMembership
              · VerificationCaseDefinition declaredName="V"
                SubjectMembership
                  · ReferenceUsage direction=in
                ObjectiveMembership
                  · RequirementUsage isComposite=true
                    SubjectMembership
                      · ReferenceUsage direction=in
                    RequirementVerificationMembership kind=requirement
                      · RequirementUsage isComposite=true
                        SubjectMembership
                          · ReferenceUsage direction=in
                        ReferenceSubsetting referencedFeature->r
                    RequirementVerificationMembership kind=requirement
                      · RequirementUsage declaredName="q" isComposite=true
                        SubjectMembership
                          · ReferenceUsage direction=in
                        FeatureTyping typedFeature->owner type->Q
        "#]],
    );
}

#[test]
fn case_usages() {
    // CaseUsage, AnalysisCaseUsage, VerificationCaseUsage, UseCaseUsage: each has its subject
    // (ADR 0027, 3).
    check(
        "part def P { case c : C; analysis a : A; verification v : V; use case u : U; }",
        expect![[r#"
            OwningMembership
              · PartDefinition declaredName="P"
                FeatureMembership
                  · CaseUsage declaredName="c" isComposite=true
                    SubjectMembership
                      · ReferenceUsage direction=in
                    FeatureTyping typedFeature->owner type->C
                FeatureMembership
                  · AnalysisCaseUsage declaredName="a" isComposite=true
                    SubjectMembership
                      · ReferenceUsage direction=in
                    FeatureTyping typedFeature->owner type->A
                FeatureMembership
                  · VerificationCaseUsage declaredName="v" isComposite=true
                    SubjectMembership
                      · ReferenceUsage direction=in
                    FeatureTyping typedFeature->owner type->V
                FeatureMembership
                  · UseCaseUsage declaredName="u" isComposite=true
                    SubjectMembership
                      · ReferenceUsage direction=in
                    FeatureTyping typedFeature->owner type->U
        "#]],
    );
}

#[test]
fn use_cases_include_use_cases() {
    // IncludeUseCaseUsage: `'include'` with an OwnedReferenceSubsetting or `'use' 'case'
    // UsageDeclaration`; an event occurrence usage, so referential (8.3.9.2).
    check(
        "use case def U { include u2; include use case u3 : U; }",
        expect![[r#"
            OwningMembership
              · UseCaseDefinition declaredName="U"
                SubjectMembership
                  · ReferenceUsage direction=in
                FeatureMembership
                  · IncludeUseCaseUsage
                    SubjectMembership
                      · ReferenceUsage direction=in
                    ReferenceSubsetting referencedFeature->u2
                FeatureMembership
                  · IncludeUseCaseUsage declaredName="u3"
                    SubjectMembership
                      · ReferenceUsage direction=in
                    FeatureTyping typedFeature->owner type->U
        "#]],
    );
}

// SysML 8.2.2.26: views, viewpoints and renderings.

#[test]
fn view_definitions_filter_and_render() {
    // ViewDefinitionBody: ElementFilterMember : ElementFilterMembership, ViewRenderingMember :
    // ViewRenderingMembership of a ViewRenderingUsage : RenderingUsage.
    check(
        "view def V { filter @M; render asTree; render rendering r : R; } rendering def RD;",
        expect![[r#"
            OwningMembership
              · ViewDefinition declaredName="V"
                ElementFilterMembership
                  · OperatorExpression operator="@"
                    ParameterMembership
                      · Feature direction=in
                        FeatureTyping typedFeature->owner type->M
                    ReturnParameterMembership
                      · Feature direction=out
                ViewRenderingMembership
                  · RenderingUsage isComposite=true
                    ReferenceSubsetting referencedFeature->asTree
                ViewRenderingMembership
                  · RenderingUsage declaredName="r" isComposite=true
                    FeatureTyping typedFeature->owner type->R
            OwningMembership
              · RenderingDefinition declaredName="RD"
        "#]],
    );
}

#[test]
fn view_usages_expose_and_render() {
    // ViewBody: Expose (ADR 0027, 4) and ViewRenderingMember.
    check(
        "part def P { view v : V { expose a::*; render rd; } rendering r : RD; }",
        expect![[r#"
            OwningMembership
              · PartDefinition declaredName="P"
                FeatureMembership
                  · ViewUsage declaredName="v" isComposite=true
                    FeatureTyping typedFeature->owner type->V
                    NamespaceExpose isImportAll=true visibility=protected target->a
                    ViewRenderingMembership
                      · RenderingUsage isComposite=true
                        ReferenceSubsetting referencedFeature->rd
                FeatureMembership
                  · RenderingUsage declaredName="r" isComposite=true
                    FeatureTyping typedFeature->owner type->RD
        "#]],
    );
}

#[test]
fn viewpoints_frame_concerns() {
    // ViewpointDefinition and ViewpointUsage have RequirementBodies, and a subject (ADR 0027, 3).
    check(
        "viewpoint def VP { frame c; } part def P { viewpoint vp : VP; }",
        expect![[r#"
            OwningMembership
              · ViewpointDefinition declaredName="VP"
                SubjectMembership
                  · ReferenceUsage direction=in
                FramedConcernMembership kind=requirement
                  · ConcernUsage isComposite=true
                    SubjectMembership
                      · ReferenceUsage direction=in
                    ReferenceSubsetting referencedFeature->c
            OwningMembership
              · PartDefinition declaredName="P"
                FeatureMembership
                  · ViewpointUsage declaredName="vp" isComposite=true
                    SubjectMembership
                      · ReferenceUsage direction=in
                    FeatureTyping typedFeature->owner type->VP
        "#]],
    );
}
