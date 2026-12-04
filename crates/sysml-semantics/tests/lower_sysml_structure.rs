// SPDX-License-Identifier: Apache-2.0
//! The lowering of SysML 8.2.2.1–8.2.2.12 and the metadata of 8.2.2.27 (step 1b.2): one test per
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

// SysML 8.2.2.2–8.2.2.5: elements, dependencies, annotations, packages.

#[test]
fn package_members_are_owning_memberships() {
    // PackageMember : OwningMembership (8.2.2.5.1), for definitions and usages alike; a usage in
    // a package has no owning type, so it is referential (8.3.6.4, validateUsageIsReferential).
    check(
        "package P { part def A; private part a : A; item i; }",
        expect![[r#"
            OwningMembership
              · Package declaredName="P"
                OwningMembership
                  · PartDefinition declaredName="A"
                OwningMembership visibility=private
                  · PartUsage declaredName="a"
                    FeatureTyping typedFeature->owner type->A
                OwningMembership
                  · ItemUsage declaredName="i"
        "#]],
    );
}

#[test]
fn prefix_metadata_is_a_metadata_usage() {
    // PrefixMetadataMember, PrefixMetadataAnnotation, PrefixMetadataUsage : MetadataUsage
    // (8.2.2.27); the annotation of a dependency annotates it (KerML 8.3.2.3.3).
    check(
        "#M package P; #M dependency A to B;",
        expect![[r#"
            OwningMembership
              · Package declaredName="P"
                OwningMembership
                  · MetadataUsage
                    FeatureTyping typedFeature->owner type->M
            OwningMembership
              · Dependency client->A supplier->B
                Annotation annotatedElement->owner
                  · MetadataUsage
                    FeatureTyping typedFeature->owner type->M
        "#]],
    );
}

#[test]
fn an_owned_annotation_annotates_its_owner() {
    // RelationshipBody (8.2.2.2): OwnedAnnotations, whose owningAnnotatedElement is the
    // annotatedElement (KerML 8.3.2.3.3).
    check(
        "alias A for B { doc /* d */ }",
        expect![[r#"
        Membership memberName="A" memberElement->B
          Annotation annotatedElement->owner
            · Documentation body="d "
    "#]],
    );
}

// SysML 8.2.2.6: definitions and usages.

#[test]
fn definition_prefixes_and_subclassification() {
    // BasicDefinitionPrefix, SubclassificationPart (8.2.2.6.1, 8.2.2.6.5).
    check(
        "abstract attribute def A :> B, C; variation part def V specializes W;",
        expect![[r#"
            OwningMembership
              · AttributeDefinition declaredName="A" isAbstract=true
                Subclassification subclassifier->owner superclassifier->B
                Subclassification subclassifier->owner superclassifier->C
            OwningMembership
              · PartDefinition declaredName="V" isAbstract=true isVariation=true
                Subclassification subclassifier->owner superclassifier->W
        "#]],
    );
}

#[test]
fn extended_definitions_and_usages() {
    // ExtendedDefinition : Definition, ExtendedUsage : Usage (8.2.2.27), with their
    // DefinitionExtensionKeyword and UsageExtensionKeyword (8.2.2.6.1, 8.2.2.6.2). A Usage is not
    // an occurrence usage, so it is referential (7.6.1, Note).
    check(
        "#M def D; part def P { #M u; }",
        expect![[r#"
            OwningMembership
              · Definition declaredName="D"
                OwningMembership
                  · MetadataUsage
                    FeatureTyping typedFeature->owner type->M
            OwningMembership
              · PartDefinition declaredName="P"
                FeatureMembership
                  · Usage declaredName="u"
                    OwningMembership
                      · MetadataUsage
                        FeatureTyping typedFeature->owner type->M
        "#]],
    );
}

#[test]
fn a_definition_body_has_its_memberships() {
    // DefinitionBodyItem (8.2.2.6.1): DefinitionMember : OwningMembership, NonOccurrenceUsageMember
    // and OccurrenceUsageMember : FeatureMembership, VariantUsageMember : VariantMembership,
    // AliasMember, Import, and annotations through an OwningMembership.
    check(
        "part def P { attribute def A; ref x; part p; variant part v; alias a for p; \
         private import Q::*; doc /* d */ }",
        expect![[r#"
            OwningMembership
              · PartDefinition declaredName="P"
                OwningMembership
                  · AttributeDefinition declaredName="A"
                FeatureMembership
                  · ReferenceUsage declaredName="x"
                FeatureMembership
                  · PartUsage declaredName="p" isComposite=true
                VariantMembership
                  · PartUsage declaredName="v"
                Membership memberName="a" memberElement->p
                NamespaceImport visibility=private importedNamespace->Q
                OwningMembership
                  · Documentation body="d "
        "#]],
    );
}

#[test]
fn usage_prefixes() {
    // RefPrefix, BasicUsagePrefix (8.2.2.6.2): direction, derived, abstract or variation,
    // constant, ref. A directed usage is referential (8.3.6.4, validateUsageIsReferential).
    check(
        "part def P { in derived abstract constant ref attribute a; out variation part p; \
         inout x; abstract part q; }",
        expect![[r#"
            OwningMembership
              · PartDefinition declaredName="P"
                FeatureMembership
                  · AttributeUsage declaredName="a" direction=in isAbstract=true isConstant=true isDerived=true
                FeatureMembership
                  · PartUsage declaredName="p" direction=out isAbstract=true isVariation=true
                FeatureMembership
                  · ReferenceUsage declaredName="x" direction=inout
                FeatureMembership
                  · PartUsage declaredName="q" isAbstract=true isComposite=true
        "#]],
    );
}

#[test]
fn an_end_usage_and_its_cross_feature() {
    // EndUsagePrefix (8.2.2.6.2): `isEnd ?= 'end' ( ownedRelationship += OwnedCrossFeatureMember )?`,
    // OwnedCrossFeature : ReferenceUsage. An end is not composite (KerML 8.3.3.3.4,
    // validateFeatureEndNotDerivedAbstractCompositeOrPortion).
    check(
        "connection def C { end part p : P; end c : T [1] part q; end x ref y; }",
        expect![[r#"
            OwningMembership
              · ConnectionDefinition declaredName="C"
                FeatureMembership
                  · PartUsage declaredName="p" isEnd=true
                    FeatureTyping typedFeature->owner type->P
                FeatureMembership
                  · PartUsage declaredName="q" isEnd=true
                    OwningMembership
                      · ReferenceUsage declaredName="c"
                        FeatureTyping typedFeature->owner type->T
                        OwningMembership
                          · MultiplicityRange
                            OwningMembership
                              · LiteralInteger value=1
                FeatureMembership
                  · ReferenceUsage declaredName="y" isEnd=true
                    OwningMembership
                      · ReferenceUsage declaredName="x"
        "#]],
    );
}

#[test]
fn reference_usages_and_feature_values() {
    // DefaultReferenceUsage, ReferenceUsage (8.2.2.6.3), ValuePart and FeatureValue (8.2.2.6.2).
    check(
        "part def P { x : T = 1; ref y := 2; attribute z default 3; attribute w default := 4; }",
        expect![[r#"
            OwningMembership
              · PartDefinition declaredName="P"
                FeatureMembership
                  · ReferenceUsage declaredName="x"
                    FeatureTyping typedFeature->owner type->T
                    FeatureValue
                      · LiteralInteger value=1
                FeatureMembership
                  · ReferenceUsage declaredName="y"
                    FeatureValue isInitial=true
                      · LiteralInteger value=2
                FeatureMembership
                  · AttributeUsage declaredName="z"
                    FeatureValue isDefault=true
                      · LiteralInteger value=3
                FeatureMembership
                  · AttributeUsage declaredName="w"
                    FeatureValue isDefault=true isInitial=true
                      · LiteralInteger value=4
        "#]],
    );
}

#[test]
fn a_variant_reference() {
    // VariantReference : ReferenceUsage = OwnedReferenceSubsetting FeatureSpecialization*
    // UsageBody (8.2.2.6.3); a variant has no owning type, so it is referential.
    check(
        "part def V { variation part p { variant a::b :> c; } }",
        expect![[r#"
            OwningMembership
              · PartDefinition declaredName="V"
                FeatureMembership
                  · PartUsage declaredName="p" isAbstract=true isComposite=true isVariation=true
                    VariantMembership
                      · ReferenceUsage
                        ReferenceSubsetting referencedFeature->a::b
                        Subsetting subsettingFeature->owner subsettedFeature->c
        "#]],
    );
}

#[test]
fn feature_specializations() {
    // FeatureSpecialization (8.2.2.6.5): typings, subsettings, references, crosses,
    // redefinitions, and owned feature chains.
    check(
        "part p : A defined by B :> s, t.u ::> r => c :>> q redefines z;",
        expect![[r#"
            OwningMembership
              · PartUsage declaredName="p"
                FeatureTyping typedFeature->owner type->A
                FeatureTyping typedFeature->owner type->B
                Subsetting subsettingFeature->owner subsettedFeature->s
                Subsetting subsettingFeature->owner subsettedFeature-><Feature>
                  · Feature
                    FeatureChaining chainingFeature->t
                    FeatureChaining chainingFeature->u
                ReferenceSubsetting referencedFeature->r
                CrossSubsetting crossedFeature->c
                Redefinition redefiningFeature->owner redefinedFeature->q
                Redefinition redefiningFeature->owner redefinedFeature->z
        "#]],
    );
}

#[test]
fn multiplicity_parts() {
    // MultiplicityPart, OwnedMultiplicity, MultiplicityRange (8.2.2.6.6).
    check(
        "part def P { part a [1]; part b [0..*] ordered nonunique; part c [n..m] : C; }",
        expect![[r#"
            OwningMembership
              · PartDefinition declaredName="P"
                FeatureMembership
                  · PartUsage declaredName="a" isComposite=true
                    OwningMembership
                      · MultiplicityRange
                        OwningMembership
                          · LiteralInteger value=1
                FeatureMembership
                  · PartUsage declaredName="b" isComposite=true isOrdered=true isUnique=false
                    OwningMembership
                      · MultiplicityRange
                        OwningMembership
                          · LiteralInteger value=0
                        OwningMembership
                          · LiteralInfinity
                FeatureMembership
                  · PartUsage declaredName="c" isComposite=true
                    OwningMembership
                      · MultiplicityRange
                        OwningMembership
                          · FeatureReferenceExpression
                            Membership memberElement->n
                            ReturnParameterMembership
                              · Feature direction=out
                        OwningMembership
                          · FeatureReferenceExpression
                            Membership memberElement->m
                            ReturnParameterMembership
                              · Feature direction=out
                    FeatureTyping typedFeature->owner type->C
        "#]],
    );
}

// SysML 8.2.2.7–8.2.2.8: attributes and enumerations.

#[test]
fn attributes_are_referential() {
    // AttributeDefinition, AttributeUsage (8.2.2.7); an attribute is referential (8.3.7.3,
    // validateAttributeUsageIsReference), and so is every feature of an attribute definition or
    // usage (8.3.7.2 validateAttributeDefinitionFeatures, 8.3.7.3 validateAttributeUsageFeatures).
    check(
        "attribute def A { attribute a : Real { item j; } item i; }",
        expect![[r#"
            OwningMembership
              · AttributeDefinition declaredName="A"
                FeatureMembership
                  · AttributeUsage declaredName="a"
                    FeatureTyping typedFeature->owner type->Real
                    FeatureMembership
                      · ItemUsage declaredName="j"
                FeatureMembership
                  · ItemUsage declaredName="i"
        "#]],
    );
}

#[test]
fn enumerations() {
    // EnumerationDefinition, EnumerationBody, EnumerationUsageMember : VariantMembership,
    // EnumeratedValue, EnumerationUsage (8.2.2.8).
    check(
        "enum def E { doc /* d */ a; enum b = 1; } part def P { enum e : E; }",
        expect![[r#"
            OwningMembership
              · EnumerationDefinition declaredName="E" isAbstract=true
                OwningMembership
                  · Documentation body="d "
                VariantMembership
                  · EnumerationUsage declaredName="a"
                VariantMembership
                  · EnumerationUsage declaredName="b"
                    FeatureValue
                      · LiteralInteger value=1
            OwningMembership
              · PartDefinition declaredName="P"
                FeatureMembership
                  · EnumerationUsage declaredName="e"
                    FeatureTyping typedFeature->owner type->E
        "#]],
    );
}

// SysML 8.2.2.9: occurrences.

#[test]
fn occurrence_definitions_and_individuals() {
    // OccurrenceDefinitionPrefix: `isIndividual ?= 'individual' ownedRelationship +=
    // EmptyMultiplicityMember`; IndividualDefinition has its EmptyMultiplicityMember after its
    // body (8.2.2.9.1).
    check(
        "occurrence def O; individual occurrence def I :> O; individual #M def J { }",
        expect![[r#"
            OwningMembership
              · OccurrenceDefinition declaredName="O"
            OwningMembership
              · OccurrenceDefinition declaredName="I" isIndividual=true
                OwningMembership
                  · Multiplicity
                Subclassification subclassifier->owner superclassifier->O
            OwningMembership
              · OccurrenceDefinition declaredName="J" isIndividual=true
                OwningMembership
                  · MetadataUsage
                    FeatureTyping typedFeature->owner type->M
                OwningMembership
                  · Multiplicity
        "#]],
    );
}

#[test]
fn occurrence_usages() {
    // OccurrenceUsage, IndividualUsage, PortionUsage (`portionKind = PortionKind { isPortion =
    // true }`), EventOccurrenceUsage (8.2.2.9.2); an event occurrence is referential (8.3.9.2).
    check(
        "occurrence def O { individual occurrence i; snapshot s; timeslice part t; \
         event occurrence e; event i :> x; }",
        expect![[r#"
            OwningMembership
              · OccurrenceDefinition declaredName="O"
                FeatureMembership
                  · OccurrenceUsage declaredName="i" isComposite=true isIndividual=true
                FeatureMembership
                  · OccurrenceUsage declaredName="s" isComposite=true isPortion=true portionKind=snapshot
                FeatureMembership
                  · PartUsage declaredName="t" isComposite=true isPortion=true portionKind=timeslice
                FeatureMembership
                  · EventOccurrenceUsage declaredName="e"
                FeatureMembership
                  · EventOccurrenceUsage
                    ReferenceSubsetting referencedFeature->i
                    Subsetting subsettingFeature->owner subsettedFeature->x
        "#]],
    );
}

#[test]
fn a_source_succession() {
    // SourceSuccessionMember : FeatureMembership, SourceSuccession : SuccessionAsUsage,
    // SourceEndMember : EndFeatureMembership, SourceEnd : ReferenceUsage (8.2.2.9.3), and the end
    // for the usage it leads to (ADR 0028).
    check(
        "occurrence def O { occurrence a; then occurrence b; }",
        expect![[r#"
            OwningMembership
              · OccurrenceDefinition declaredName="O"
                FeatureMembership
                  · OccurrenceUsage declaredName="a" isComposite=true
                FeatureMembership
                  · SuccessionAsUsage
                    EndFeatureMembership
                      · ReferenceUsage isEnd=true
                    EndFeatureMembership
                      · ReferenceUsage isEnd=true
                FeatureMembership
                  · OccurrenceUsage declaredName="b" isComposite=true
        "#]],
    );
}

// SysML 8.2.2.10–8.2.2.12: items, parts, ports.

#[test]
fn items_and_parts() {
    // ItemDefinition, ItemUsage (8.2.2.10), PartDefinition, PartUsage (8.2.2.11).
    check(
        "item def I; part def P { item i : I; ref part q; }",
        expect![[r#"
            OwningMembership
              · ItemDefinition declaredName="I"
            OwningMembership
              · PartDefinition declaredName="P"
                FeatureMembership
                  · ItemUsage declaredName="i" isComposite=true
                    FeatureTyping typedFeature->owner type->I
                FeatureMembership
                  · PartUsage declaredName="q"
        "#]],
    );
}

#[test]
fn a_port_definition_owns_its_conjugate() {
    // PortDefinition (8.2.2.12, Note 1): a ConjugatedPortDefinitionMember after its body, whose
    // PortConjugation has the PortDefinition as its originalPortDefinition. A port in a port
    // definition or usage is composite, and elsewhere referential (8.3.12.6,
    // validatePortUsageIsReference); no other usage there is (8.3.12.5
    // validatePortDefinitionOwnedUsagesNotComposite, 8.3.12.6
    // validatePortUsageNestedUsagesNotComposite).
    check(
        "port def P { port sub { port s; item i; } item j; } part def Q { port p : P; }",
        expect![[r#"
            OwningMembership
              · PortDefinition declaredName="P"
                FeatureMembership
                  · PortUsage declaredName="sub" isComposite=true
                    FeatureMembership
                      · PortUsage declaredName="s" isComposite=true
                    FeatureMembership
                      · ItemUsage declaredName="i"
                FeatureMembership
                  · ItemUsage declaredName="j"
                OwningMembership
                  · ConjugatedPortDefinition
                    PortConjugation conjugatedType->owner originalPortDefinition-><PortDefinition>
            OwningMembership
              · PartDefinition declaredName="Q"
                FeatureMembership
                  · PortUsage declaredName="p"
                    FeatureTyping typedFeature->owner type->P
        "#]],
    );
}

#[test]
fn a_conjugated_port_typing() {
    // ConjugatedPortTyping (8.2.2.12): `'~' originalPortDefinition = ~[QualifiedName]`.
    check(
        "part def Q { port p : ~P; }",
        expect![[r#"
        OwningMembership
          · PartDefinition declaredName="Q"
            FeatureMembership
              · PortUsage declaredName="p"
                ConjugatedPortTyping typedFeature->owner conjugatedPortDefinition->P
    "#]],
    );
}

// SysML 8.2.2.27: metadata.

#[test]
fn metadata_definitions_and_usages() {
    // MetadataDefinition, MetadataUsage with its Annotations after `about`, MetadataBody and
    // MetadataBodyUsage : ReferenceUsage (8.2.2.27).
    check(
        "abstract metadata def M { attribute a; } \
         part def P { @M about x; metadata m : M about y, z { :>> a = 1; } }",
        expect![[r#"
            OwningMembership
              · MetadataDefinition declaredName="M" isAbstract=true
                FeatureMembership
                  · AttributeUsage declaredName="a"
            OwningMembership
              · PartDefinition declaredName="P"
                OwningMembership
                  · MetadataUsage
                    FeatureTyping typedFeature->owner type->M
                    Annotation annotatedElement->x
                OwningMembership
                  · MetadataUsage declaredName="m"
                    FeatureTyping typedFeature->owner type->M
                    Annotation annotatedElement->y
                    Annotation annotatedElement->z
                    FeatureMembership
                      · ReferenceUsage
                        Redefinition redefiningFeature->owner redefinedFeature->a
                        FeatureValue
                          · LiteralInteger value=1
        "#]],
    );
}

#[test]
fn metadata_in_a_relationship_body_annotates_the_relationship() {
    // RelationshipBody holds only OwnedAnnotations (8.2.2.2): metadata in it is an Annotation
    // whose annotatedElement is its owningAnnotatedElement, the relationship (KerML 8.3.2.3.3).
    check(
        "part def A; alias B for A { @M; } dependency A to B { @M; }",
        expect![[r#"
            OwningMembership
              · PartDefinition declaredName="A"
            Membership memberName="B" memberElement->A
              Annotation annotatedElement->owner
                · MetadataUsage
                  FeatureTyping typedFeature->owner type->M
            OwningMembership
              · Dependency client->A supplier->B
                Annotation annotatedElement->owner
                  · MetadataUsage
                    FeatureTyping typedFeature->owner type->M
        "#]],
    );
}

// Members of later clauses that the parts of this step build on.

#[test]
fn an_initial_node_member_is_a_membership() {
    // InitialNodeMember (8.2.2.17.1) names its feature: a Membership with that memberElement, as
    // a FeatureMembership's memberFeature is the feature it owns (KerML 8.3.3.1.6; ADR 0027).
    check(
        "action def A { first start; action start; }",
        expect![[r#"
        OwningMembership
          · ActionDefinition declaredName="A"
            Membership memberElement->start
            FeatureMembership
              · ActionUsage declaredName="start" isComposite=true
    "#]],
    );
}

#[test]
fn an_expose_is_a_protected_import_of_all() {
    // Expose (8.2.2.26.2), MembershipExpose and NamespaceExpose: always protected and isImportAll
    // (8.3.26.2, validateExposeVisibility, validateExposeIsImportAll).
    check(
        "view v { expose P::a; expose P::*; expose P::**; expose P[@M]; }",
        expect![[r#"
            OwningMembership
              · ViewUsage declaredName="v"
                MembershipExpose isImportAll=true visibility=protected importedMembership->P::a
                NamespaceExpose isImportAll=true visibility=protected target->P
                MembershipExpose isImportAll=true isRecursive=true visibility=protected importedMembership->P
                NamespaceExpose isImportAll=true visibility=protected target-><Package>
                  · Package
                    MembershipImport importedMembership->P
                    ElementFilterMembership
                      · OperatorExpression operator="@"
                        ParameterMembership
                          · Feature direction=in
                            FeatureTyping typedFeature->owner type->M
                        ReturnParameterMembership
                          · Feature direction=out
        "#]],
    );
}
