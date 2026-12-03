// SPDX-License-Identifier: Apache-2.0
//! The number of elements of each metaclass that the SysML libraries and SimpleVehicleModel
//! lower to (step 1b.2, PHASE_1_EXECUTION_PLAN), as reviewed snapshots
//! (`UPDATE_EXPECT=1 cargo test -p sysml-semantics --test lower_sysml_counts`).

use expect_test::{expect, Expect};
use std::collections::BTreeMap;
use sysml_model::FileId;
use sysml_syntax::{parse, Language};
use uuid::Uuid;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

/// The metaclass counts of the SysML sources that `keep` selects, one line each.
fn counts(keep: impl Fn(&str) -> bool) -> String {
    let corpus = sysml_corpus::Corpus::load().unwrap();
    let mut counts: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut files = 0;
    for s in corpus
        .sources()
        .filter(|s| s.language == sysml_corpus::Language::SysML && keep(&s.id))
    {
        let p = parse(Language::SysML, &s.text);
        let mut n = 0u128;
        let l = sysml_semantics::lower(FileId(0), Language::SysML, &p.syntax(), &mut || {
            n += 1;
            Uuid::from_u128(n)
        });
        assert!(l.diagnostics.is_empty(), "{}", s.id);
        for i in 0..l.graph.len() {
            let ix = sysml_model::ElementIx::from_index(i);
            *counts.entry(l.graph.metaclass(ix).name()).or_default() += 1;
        }
        files += 1;
    }
    let total: usize = counts.values().sum();
    let mut out = format!("{files} files, {total} elements\n");
    for (m, n) in counts {
        out.push_str(&format!("{n:6} {m}\n"));
    }
    out
}

fn check(keep: impl Fn(&str) -> bool, expect: Expect) {
    expect.assert_eq(&counts(keep));
}

#[test]
fn the_sysml_libraries() {
    check(
        |id| id.starts_with("SysML "),
        expect![[r#"
        58 files, 83646 elements
             1 AcceptActionUsage
            24 ActionDefinition
            49 ActionUsage
             1 AllocationDefinition
             1 AllocationUsage
             2 AnalysisCaseDefinition
             3 AnalysisCaseUsage
             2 Annotation
            37 AssertConstraintUsage
             3 AssignmentActionUsage
          1011 AttributeDefinition
          3492 AttributeUsage
            57 BindingConnectorAsUsage
            84 CalculationDefinition
            21 CalculationUsage
             1 CaseDefinition
             3 CaseUsage
           798 Comment
             1 ConcernDefinition
             3 ConcernUsage
             1 ConjugatedPortDefinition
             6 ConnectionDefinition
            32 ConnectionUsage
             3 ConstraintDefinition
            12 ConstraintUsage
             6 ConstructorExpression
          1241 Documentation
           181 EndFeatureMembership
            10 EnumerationDefinition
            33 EnumerationUsage
             3 EventOccurrenceUsage
            15 Expression
         11315 Feature
           814 FeatureChainExpression
           136 FeatureChaining
          6154 FeatureMembership
          2828 FeatureReferenceExpression
          3739 FeatureTyping
          7281 FeatureValue
             4 FlowDefinition
             3 FlowUsage
            99 IndexExpression
             2 InterfaceDefinition
             2 InterfaceUsage
           100 InvocationExpression
            46 ItemDefinition
           357 ItemUsage
            58 LibraryPackage
           225 LiteralBoolean
           583 LiteralInfinity
          3548 LiteralInteger
           121 LiteralRational
            61 LiteralString
          3956 Membership
           301 MembershipImport
             7 MetadataAccessExpression
           113 MetadataDefinition
          2436 MultiplicityRange
            58 Namespace
            76 NamespaceImport
             4 NullExpression
             4 ObjectiveMembership
            21 OccurrenceUsage
          1927 OperatorExpression
         10299 OwningMembership
             1 Package
          4510 ParameterMembership
             2 PartDefinition
             9 PartUsage
             4 PerformActionUsage
             1 PortConjugation
             1 PortDefinition
             8 PortUsage
          3835 Redefinition
           179 ReferenceSubsetting
          2763 ReferenceUsage
             4 RenderingDefinition
            10 RenderingUsage
             2 RequirementConstraintMembership
             9 RequirementDefinition
            16 RequirementUsage
            54 ResultExpressionMembership
          5867 ReturnParameterMembership
             1 SatisfyRequirementUsage
             1 StateDefinition
             3 StateSubactionMembership
             8 StateUsage
          1317 Subclassification
            54 SubjectMembership
          1100 Subsetting
             1 Succession
             7 SuccessionAsUsage
             1 TransitionFeatureMembership
             1 TransitionUsage
             1 UseCaseDefinition
             6 UseCaseUsage
            33 VariantMembership
             1 VerificationCaseDefinition
             3 VerificationCaseUsage
             9 ViewDefinition
             4 ViewUsage
             1 ViewpointDefinition
             3 ViewpointUsage
             1 WhileLoopActionUsage
    "#]],
    );
}

#[test]
fn simple_vehicle_model() {
    check(
        |id| id == "informative/ptc-25-04-31.sysml",
        expect![[r#"
        1 files, 7442 elements
            13 AcceptActionUsage
             8 ActionDefinition
            37 ActionUsage
             9 ActorMembership
             1 AllocationDefinition
             7 AllocationUsage
             2 AnalysisCaseUsage
             4 Annotation
             4 AssertConstraintUsage
             9 AttributeDefinition
           123 AttributeUsage
             7 BindingConnectorAsUsage
             9 CalculationDefinition
             2 CalculationUsage
             9 Comment
             1 ConcernDefinition
             1 ConcernUsage
            27 ConjugatedPortDefinition
             9 ConjugatedPortTyping
            10 ConnectionUsage
            11 ConstraintUsage
             5 ConstructorExpression
             2 Dependency
            11 Documentation
             6 ElementFilterMembership
           165 EndFeatureMembership
             4 EnumerationDefinition
            10 EnumerationUsage
            23 EventOccurrenceUsage
             8 ExhibitStateUsage
           966 Feature
            48 FeatureChainExpression
           314 FeatureChaining
           746 FeatureMembership
           217 FeatureReferenceExpression
           287 FeatureTyping
           497 FeatureValue
            16 FlowEnd
            14 FlowUsage
             3 ForkNode
             1 FramedConcernMembership
             2 IncludeUseCaseUsage
             4 InterfaceDefinition
            12 InterfaceUsage
            12 InvocationExpression
             9 ItemDefinition
            19 ItemUsage
             3 JoinNode
             3 LiteralBoolean
             8 LiteralInfinity
           141 LiteralInteger
            24 LiteralRational
             3 LiteralString
           280 Membership
             1 MembershipExpose
            17 MembershipImport
             3 MetadataAccessExpression
             5 MetadataDefinition
            19 MetadataUsage
             8 Multiplicity
            79 MultiplicityRange
             1 Namespace
            39 NamespaceImport
             4 NullExpression
             4 ObjectiveMembership
             8 OccurrenceDefinition
            24 OccurrenceUsage
           144 OperatorExpression
           540 OwningMembership
            57 Package
           417 ParameterMembership
            42 PartDefinition
           117 PartUsage
             9 PayloadFeature
            51 PerformActionUsage
            27 PortConjugation
            27 PortDefinition
           116 PortUsage
           170 Redefinition
           190 ReferenceSubsetting
           343 ReferenceUsage
             1 RenderingUsage
             8 RequirementConstraintMembership
             5 RequirementDefinition
            18 RequirementUsage
             1 RequirementVerificationMembership
            13 ResultExpressionMembership
           442 ReturnParameterMembership
             3 SatisfyRequirementUsage
             7 SendActionUsage
             1 StakeholderMembership
             3 StateDefinition
             8 StateSubactionMembership
            17 StateUsage
            27 Subclassification
            45 SubjectMembership
            96 Subsetting
            15 Succession
            31 SuccessionAsUsage
            15 TransitionFeatureMembership
            15 TransitionUsage
             2 TriggerInvocationExpression
             4 Usage
             3 UseCaseDefinition
             4 UseCaseUsage
            16 VariantMembership
             3 VerificationCaseDefinition
             1 VerificationCaseUsage
             6 ViewDefinition
             1 ViewRenderingMembership
             1 ViewUsage
             2 ViewpointDefinition
    "#]],
    );
}
