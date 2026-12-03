// SPDX-License-Identifier: Apache-2.0
//! The lowering of SysML 8.2.2.13–8.2.2.16 (step 1b.2): connections, interfaces, allocations,
//! flows and messages; one test per production, from its abstract syntax synthesis notation,
//! against a snapshot of the elements (`UPDATE_EXPECT=1 cargo test -p sysml-semantics` rewrites
//! them, for review). ADR 0027 records the readings.

mod dump;

use expect_test::{expect, Expect};
use sysml_syntax::Language;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

fn check(text: &str, expect: Expect) {
    dump::check(Language::SysML, text, expect);
}

// SysML 8.2.2.13: connections.

#[test]
fn connection_usages_have_reference_usage_ends() {
    // ConnectionUsage (8.2.2.13.1): `connection UsageDeclaration ( 'connect' ConnectorPart )?` or
    // `connect ConnectorPart`; ConnectorEndMember : EndFeatureMembership, ConnectorEnd :
    // ReferenceUsage = OwnedReferenceSubsetting. A connection usage is a part usage, so composite
    // in a type (ADR 0027, 1); its ends are not (KerML 8.3.3.3.4).
    check(
        "part def A { connection def C; connection c : C connect a to b; connect (a, b, c); }",
        expect![[r#"
            OwningMembership
              · PartDefinition declaredName="A"
                OwningMembership
                  · ConnectionDefinition declaredName="C"
                FeatureMembership
                  · ConnectionUsage declaredName="c" isComposite=true
                    FeatureTyping typedFeature->owner type->C
                    EndFeatureMembership
                      · ReferenceUsage isEnd=true
                        ReferenceSubsetting referencedFeature->a
                    EndFeatureMembership
                      · ReferenceUsage isEnd=true
                        ReferenceSubsetting referencedFeature->b
                FeatureMembership
                  · ConnectionUsage isComposite=true
                    EndFeatureMembership
                      · ReferenceUsage isEnd=true
                        ReferenceSubsetting referencedFeature->a
                    EndFeatureMembership
                      · ReferenceUsage isEnd=true
                        ReferenceSubsetting referencedFeature->b
                    EndFeatureMembership
                      · ReferenceUsage isEnd=true
                        ReferenceSubsetting referencedFeature->c
        "#]],
    );
}

#[test]
fn a_connector_end_has_a_name_and_a_cross_multiplicity() {
    // ConnectorEnd (8.2.2.13.1): `OwnedCrossMultiplicityMember? ( NAME REFERENCES )?
    // OwnedReferenceSubsetting`; OwnedCrossMultiplicity : Feature = OwnedMultiplicity. A feature
    // chain is the owned referencedFeature of the subsetting (KerML 8.2.4.3.3).
    check(
        "part def A { connect [1] x ::> a.b to [*] y references c; }",
        expect![[r#"
            OwningMembership
              · PartDefinition declaredName="A"
                FeatureMembership
                  · ConnectionUsage isComposite=true
                    EndFeatureMembership
                      · ReferenceUsage declaredName="x" isEnd=true
                        OwningMembership
                          · Feature
                            OwningMembership
                              · MultiplicityRange
                                OwningMembership
                                  · LiteralInteger value=1
                        ReferenceSubsetting referencedFeature-><Feature>
                          · Feature
                            FeatureChaining chainingFeature->a
                            FeatureChaining chainingFeature->b
                    EndFeatureMembership
                      · ReferenceUsage declaredName="y" isEnd=true
                        OwningMembership
                          · Feature
                            OwningMembership
                              · MultiplicityRange
                                OwningMembership
                                  · LiteralInfinity
                        ReferenceSubsetting referencedFeature->c
        "#]],
    );
}

#[test]
fn binding_connectors_and_successions_as_usages() {
    // BindingConnectorAsUsage (8.2.2.13.2) and SuccessionAsUsage (8.2.2.13.3), with and without
    // their declarations; neither is an occurrence usage, so neither is composite (ADR 0027, 1).
    check(
        "part def A { binding b bind x = y; bind x = y; succession s first a then b; first a then b; }",
        expect![[r#"
            OwningMembership
              · PartDefinition declaredName="A"
                FeatureMembership
                  · BindingConnectorAsUsage declaredName="b"
                    EndFeatureMembership
                      · ReferenceUsage isEnd=true
                        ReferenceSubsetting referencedFeature->x
                    EndFeatureMembership
                      · ReferenceUsage isEnd=true
                        ReferenceSubsetting referencedFeature->y
                FeatureMembership
                  · BindingConnectorAsUsage
                    EndFeatureMembership
                      · ReferenceUsage isEnd=true
                        ReferenceSubsetting referencedFeature->x
                    EndFeatureMembership
                      · ReferenceUsage isEnd=true
                        ReferenceSubsetting referencedFeature->y
                FeatureMembership
                  · SuccessionAsUsage declaredName="s"
                    EndFeatureMembership
                      · ReferenceUsage isEnd=true
                        ReferenceSubsetting referencedFeature->a
                    EndFeatureMembership
                      · ReferenceUsage isEnd=true
                        ReferenceSubsetting referencedFeature->b
                FeatureMembership
                  · SuccessionAsUsage
                    EndFeatureMembership
                      · ReferenceUsage isEnd=true
                        ReferenceSubsetting referencedFeature->a
                    EndFeatureMembership
                      · ReferenceUsage isEnd=true
                        ReferenceSubsetting referencedFeature->b
        "#]],
    );
}

// SysML 8.2.2.14: interfaces.

#[test]
fn interface_definition_ends_are_port_usages() {
    // DefaultInterfaceEnd : PortUsage = `end` Usage (8.2.2.14.1). A port usage outside a port
    // definition or usage is referential (8.3.12.6, validatePortUsageIsReference).
    check(
        "interface def I { end port p; end q : Q; port r; ref x; }",
        expect![[r#"
            OwningMembership
              · InterfaceDefinition declaredName="I"
                FeatureMembership
                  · PortUsage declaredName="p" isEnd=true
                FeatureMembership
                  · PortUsage declaredName="q" isEnd=true
                    FeatureTyping typedFeature->owner type->Q
                FeatureMembership
                  · PortUsage declaredName="r"
                FeatureMembership
                  · ReferenceUsage declaredName="x"
        "#]],
    );
}

#[test]
fn interface_usages_have_port_usage_ends() {
    // InterfaceUsageDeclaration (8.2.2.14.2): `UsageDeclaration ValuePart? ( 'connect'
    // InterfacePart )?` or `InterfacePart`; InterfaceEnd : PortUsage.
    check(
        "part def A { interface i : I connect a to b; interface p ::> a to q ::> b; interface (a, b); }",
        expect![[r#"
            OwningMembership
              · PartDefinition declaredName="A"
                FeatureMembership
                  · InterfaceUsage declaredName="i" isComposite=true
                    FeatureTyping typedFeature->owner type->I
                    EndFeatureMembership
                      · PortUsage isEnd=true
                        ReferenceSubsetting referencedFeature->a
                    EndFeatureMembership
                      · PortUsage isEnd=true
                        ReferenceSubsetting referencedFeature->b
                FeatureMembership
                  · InterfaceUsage isComposite=true
                    EndFeatureMembership
                      · PortUsage declaredName="p" isEnd=true
                        ReferenceSubsetting referencedFeature->a
                    EndFeatureMembership
                      · PortUsage declaredName="q" isEnd=true
                        ReferenceSubsetting referencedFeature->b
                FeatureMembership
                  · InterfaceUsage isComposite=true
                    EndFeatureMembership
                      · PortUsage isEnd=true
                        ReferenceSubsetting referencedFeature->a
                    EndFeatureMembership
                      · PortUsage isEnd=true
                        ReferenceSubsetting referencedFeature->b
        "#]],
    );
}

// SysML 8.2.2.15: allocations.

#[test]
fn allocation_definitions_and_usages() {
    // AllocationUsageDeclaration (8.2.2.15): `allocation UsageDeclaration ( 'allocate'
    // ConnectorPart )?` or `allocate ConnectorPart`.
    check(
        "part def A { allocation def L; allocation l : L allocate a to b; allocate (x, y); }",
        expect![[r#"
            OwningMembership
              · PartDefinition declaredName="A"
                OwningMembership
                  · AllocationDefinition declaredName="L"
                FeatureMembership
                  · AllocationUsage declaredName="l" isComposite=true
                    FeatureTyping typedFeature->owner type->L
                    EndFeatureMembership
                      · ReferenceUsage isEnd=true
                        ReferenceSubsetting referencedFeature->a
                    EndFeatureMembership
                      · ReferenceUsage isEnd=true
                        ReferenceSubsetting referencedFeature->b
                FeatureMembership
                  · AllocationUsage isComposite=true
                    EndFeatureMembership
                      · ReferenceUsage isEnd=true
                        ReferenceSubsetting referencedFeature->x
                    EndFeatureMembership
                      · ReferenceUsage isEnd=true
                        ReferenceSubsetting referencedFeature->y
        "#]],
    );
}

// SysML 8.2.2.16: flows and messages.

#[test]
fn flow_usages_have_payloads_and_flow_ends() {
    // FlowDeclaration (8.2.2.16): `UsageDeclaration ValuePart? ( 'of' FlowPayloadFeatureMember )?
    // ( 'from' FlowEndMember 'to' FlowEndMember )?` or `FlowEndMember 'to' FlowEndMember`.
    // FlowEnd: the written name but its last segment is the FlowEndSubsetting, a feature chain
    // for more than one, and absent for a single name; the last is the FlowFeature :
    // ReferenceUsage that redefines it.
    check(
        "part def A { flow def F; flow f : F of p : P from a.x to b.y; flow of Q from a.b.x to c.y; flow a to b; }",
        expect![[r#"
            OwningMembership
              · PartDefinition declaredName="A"
                OwningMembership
                  · FlowDefinition declaredName="F"
                FeatureMembership
                  · FlowUsage declaredName="f" isComposite=true
                    FeatureTyping typedFeature->owner type->F
                    FeatureMembership
                      · PayloadFeature declaredName="p"
                        FeatureTyping typedFeature->owner type->P
                    EndFeatureMembership
                      · FlowEnd isEnd=true
                        ReferenceSubsetting referencedFeature->a
                        FeatureMembership
                          · ReferenceUsage
                            Redefinition redefiningFeature->owner redefinedFeature->x
                    EndFeatureMembership
                      · FlowEnd isEnd=true
                        ReferenceSubsetting referencedFeature->b
                        FeatureMembership
                          · ReferenceUsage
                            Redefinition redefiningFeature->owner redefinedFeature->y
                FeatureMembership
                  · FlowUsage isComposite=true
                    FeatureMembership
                      · PayloadFeature
                        FeatureTyping typedFeature->owner type->Q
                    EndFeatureMembership
                      · FlowEnd isEnd=true
                        ReferenceSubsetting referencedFeature-><Feature>
                          · Feature
                            FeatureChaining chainingFeature->a
                            FeatureChaining chainingFeature->b
                        FeatureMembership
                          · ReferenceUsage
                            Redefinition redefiningFeature->owner redefinedFeature->x
                    EndFeatureMembership
                      · FlowEnd isEnd=true
                        ReferenceSubsetting referencedFeature->c
                        FeatureMembership
                          · ReferenceUsage
                            Redefinition redefiningFeature->owner redefinedFeature->y
                FeatureMembership
                  · FlowUsage isComposite=true
                    EndFeatureMembership
                      · FlowEnd isEnd=true
                        FeatureMembership
                          · ReferenceUsage
                            Redefinition redefiningFeature->owner redefinedFeature->a
                    EndFeatureMembership
                      · FlowEnd isEnd=true
                        FeatureMembership
                          · ReferenceUsage
                            Redefinition redefiningFeature->owner redefinedFeature->b
        "#]],
    );
}

#[test]
fn succession_flow_usages() {
    // SuccessionFlowUsage (8.2.2.16): `succession flow FlowDeclaration`.
    check(
        "part def A { succession flow a.x to b.y; succession flow s of [1] P from a.x to b; }",
        expect![[r#"
            OwningMembership
              · PartDefinition declaredName="A"
                FeatureMembership
                  · SuccessionFlowUsage isComposite=true
                    EndFeatureMembership
                      · FlowEnd isEnd=true
                        ReferenceSubsetting referencedFeature->a
                        FeatureMembership
                          · ReferenceUsage
                            Redefinition redefiningFeature->owner redefinedFeature->x
                    EndFeatureMembership
                      · FlowEnd isEnd=true
                        ReferenceSubsetting referencedFeature->b
                        FeatureMembership
                          · ReferenceUsage
                            Redefinition redefiningFeature->owner redefinedFeature->y
                FeatureMembership
                  · SuccessionFlowUsage declaredName="s" isComposite=true
                    FeatureMembership
                      · PayloadFeature
                        OwningMembership
                          · MultiplicityRange
                            OwningMembership
                              · LiteralInteger value=1
                        FeatureTyping typedFeature->owner type->P
                    EndFeatureMembership
                      · FlowEnd isEnd=true
                        ReferenceSubsetting referencedFeature->a
                        FeatureMembership
                          · ReferenceUsage
                            Redefinition redefiningFeature->owner redefinedFeature->x
                    EndFeatureMembership
                      · FlowEnd isEnd=true
                        FeatureMembership
                          · ReferenceUsage
                            Redefinition redefiningFeature->owner redefinedFeature->b
        "#]],
    );
}

#[test]
fn messages_are_abstract_flows_between_events() {
    // Message : FlowUsage = … { isAbstract = true } (8.2.2.16). MessageEventMember :
    // ParameterMembership, MessageEvent : EventOccurrenceUsage = OwnedReferenceSubsetting: an
    // input parameter (ADR 0027, 2), referential (8.3.9.2).
    check(
        "part def A { message m of P from a to b; message x.e to y; message n; }",
        expect![[r#"
            OwningMembership
              · PartDefinition declaredName="A"
                FeatureMembership
                  · FlowUsage declaredName="m" isAbstract=true isComposite=true
                    FeatureMembership
                      · PayloadFeature
                        FeatureTyping typedFeature->owner type->P
                    ParameterMembership
                      · EventOccurrenceUsage direction=in
                        ReferenceSubsetting referencedFeature->a
                    ParameterMembership
                      · EventOccurrenceUsage direction=in
                        ReferenceSubsetting referencedFeature->b
                FeatureMembership
                  · FlowUsage isAbstract=true isComposite=true
                    ParameterMembership
                      · EventOccurrenceUsage direction=in
                        ReferenceSubsetting referencedFeature-><Feature>
                          · Feature
                            FeatureChaining chainingFeature->x
                            FeatureChaining chainingFeature->e
                    ParameterMembership
                      · EventOccurrenceUsage direction=in
                        ReferenceSubsetting referencedFeature->y
                FeatureMembership
                  · FlowUsage declaredName="n" isAbstract=true isComposite=true
        "#]],
    );
}
