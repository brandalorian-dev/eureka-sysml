// SPDX-License-Identifier: Apache-2.0
//! The SysML grammar of connections, interfaces, allocations and flows, SysML 8.2.2.13–8.2.2.16
//! (step 1b.1): one test per production, from its EBNF, against a tree snapshot (see `grammar.rs`
//! for the format; `UPDATE_EXPECT=1` rewrites them for review).

mod common;

use common::{check_sysml, codes_in};
use expect_test::expect;
use sysml_syntax::Language;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

fn codes(text: &str) -> Vec<&'static str> {
    codes_in(Language::SysML, text)
}

// SysML 8.2.2.13.1: connection definitions and usages.

#[test]
fn a_connection_definition_and_its_ends() {
    // ConnectionDefinition: `OccurrenceDefinitionPrefix 'connection' 'def' Definition`, whose
    // ends are end usages (ADR 0026).
    check_sysml(
        "individual connection def C { end part hub : Hub; end [1..*] item device; }",
        expect![[r#"
            ConnectionDefinition
              "individual"
              "connection"
              "def"
              Identification "C"
              Body
                "{"
                PartUsage
                  "end"
                  "part"
                  Identification "hub"
                  ":"
                  OwnedFeatureTyping
                    QualifiedName "Hub"
                  Body ";"
                ItemUsage
                  "end"
                  CrossFeature
                    MultiplicityBounds
                      "["
                      LiteralInteger "1"
                      ".."
                      LiteralInfinity "*"
                      "]"
                  "item"
                  Identification "device"
                  Body ";"
                "}"
        "#]],
    );
}

#[test]
fn a_connection_usage_with_a_declaration() {
    // `'connection' UsageDeclaration ValuePart? ( 'connect' ConnectorPart )? UsageBody`.
    check_sysml(
        "connection c : C connect [1] hub ::> a.b to [1] device references d;",
        expect![[r#"
            ConnectionUsage
              "connection"
              Identification "c"
              ":"
              OwnedFeatureTyping
                QualifiedName "C"
              "connect"
              ConnectorEnd
                MultiplicityBounds
                  "["
                  LiteralInteger "1"
                  "]"
                "hub"
                "::>"
                OwnedReferenceSubsetting
                  FeatureChain
                    QualifiedName "a"
                    "."
                    QualifiedName "b"
              "to"
              ConnectorEnd
                MultiplicityBounds
                  "["
                  LiteralInteger "1"
                  "]"
                "device"
                "references"
                OwnedReferenceSubsetting
                  QualifiedName "d"
              Body ";"
        "#]],
    );
    assert!(codes("connection c : C { end part hub ::> s[1]; }").is_empty());
}

#[test]
fn a_connect_with_its_ends_alone() {
    // `'connect' ConnectorPart`: a BinaryConnectorPart or an NaryConnectorPart.
    check_sysml(
        "connect a to b; connect (a, b.c, [2] d);",
        expect![[r#"
        ConnectionUsage
          "connect"
          ConnectorEnd
            OwnedReferenceSubsetting
              QualifiedName "a"
          "to"
          ConnectorEnd
            OwnedReferenceSubsetting
              QualifiedName "b"
          Body ";"
        ConnectionUsage
          "connect"
          "("
          ConnectorEnd
            OwnedReferenceSubsetting
              QualifiedName "a"
          ","
          ConnectorEnd
            OwnedReferenceSubsetting
              FeatureChain
                QualifiedName "b"
                "."
                QualifiedName "c"
          ","
          ConnectorEnd
            MultiplicityBounds
              "["
              LiteralInteger "2"
              "]"
            OwnedReferenceSubsetting
              QualifiedName "d"
          ")"
          Body ";"
    "#]],
    );
}

#[test]
fn a_connector_part_needs_its_ends() {
    assert_eq!(codes("connect a;"), ["syntax::expected-token"]);
    assert_eq!(codes("connect (a);"), ["syntax::expected-token"]);
    assert_eq!(codes("connect a b;"), ["syntax::expected-token"]);
}

// SysML 8.2.2.13.2 and 8.2.2.13.3: binding connectors and successions as usages.

#[test]
fn binding_connectors() {
    // BindingConnectorAsUsage: `UsagePrefix ( 'binding' UsageDeclaration )? 'bind'
    // ConnectorEndMember '=' ConnectorEndMember UsageBody`.
    check_sysml(
        "binding b bind x.y = z; binding [1] bind [0..*] e = [0..*] f; bind u = v { }",
        expect![[r#"
            BindingConnectorAsUsage
              "binding"
              Identification "b"
              "bind"
              ConnectorEnd
                OwnedReferenceSubsetting
                  FeatureChain
                    QualifiedName "x"
                    "."
                    QualifiedName "y"
              "="
              ConnectorEnd
                OwnedReferenceSubsetting
                  QualifiedName "z"
              Body ";"
            BindingConnectorAsUsage
              "binding"
              MultiplicityBounds
                "["
                LiteralInteger "1"
                "]"
              "bind"
              ConnectorEnd
                MultiplicityBounds
                  "["
                  LiteralInteger "0"
                  ".."
                  LiteralInfinity "*"
                  "]"
                OwnedReferenceSubsetting
                  QualifiedName "e"
              "="
              ConnectorEnd
                MultiplicityBounds
                  "["
                  LiteralInteger "0"
                  ".."
                  LiteralInfinity "*"
                  "]"
                OwnedReferenceSubsetting
                  QualifiedName "f"
              Body ";"
            BindingConnectorAsUsage
              "bind"
              ConnectorEnd
                OwnedReferenceSubsetting
                  QualifiedName "u"
              "="
              ConnectorEnd
                OwnedReferenceSubsetting
                  QualifiedName "v"
              Body "{" "}"
        "#]],
    );
    // `bind` is required after a binding's declaration, and `=` between its ends.
    assert_eq!(codes("binding b;"), ["syntax::expected-token"]);
    assert_eq!(codes("bind x y;"), ["syntax::expected-token"]);
}

#[test]
fn successions() {
    // SuccessionAsUsage: `UsagePrefix ( 'succession' UsageDeclaration )? 'first'
    // ConnectorEndMember 'then' ConnectorEndMember UsageBody`. The `then` is the succession's,
    // not a SourceSuccessionMember.
    check_sysml(
        "succession s first [0..1] a then [0..1] b; first a.done then c { }",
        expect![[r#"
            SuccessionAsUsage
              "succession"
              Identification "s"
              "first"
              ConnectorEnd
                MultiplicityBounds
                  "["
                  LiteralInteger "0"
                  ".."
                  LiteralInteger "1"
                  "]"
                OwnedReferenceSubsetting
                  QualifiedName "a"
              "then"
              ConnectorEnd
                MultiplicityBounds
                  "["
                  LiteralInteger "0"
                  ".."
                  LiteralInteger "1"
                  "]"
                OwnedReferenceSubsetting
                  QualifiedName "b"
              Body ";"
            SuccessionAsUsage
              "first"
              ConnectorEnd
                OwnedReferenceSubsetting
                  FeatureChain
                    QualifiedName "a"
                    "."
                    QualifiedName "done"
              "then"
              ConnectorEnd
                OwnedReferenceSubsetting
                  QualifiedName "c"
              Body "{" "}"
        "#]],
    );
    assert_eq!(codes("succession s;"), ["syntax::expected-token"]);
    // Outside an action body, `first a;` is an initial node there is no place for (8.2.2.17.1).
    assert_eq!(codes("first a;"), ["syntax::misplaced-member"]);
}

#[test]
fn only_occurrence_usages_are_individual_and_follow_then() {
    // Bindings and successions have UsagePrefix (8.2.2.13.2, 8.2.2.13.3), not
    // OccurrenceUsagePrefix; connections, interfaces, allocations and flows have it.
    assert!(
        codes("part def P { individual connection c; then interface i; then flow f; }").is_empty()
    );
    // `succession flow` is a SuccessionFlowUsage, an occurrence usage (8.2.2.16).
    assert!(codes("part def P { part a; then succession flow f from a.x to b.y; }").is_empty());
    // In an interface body, a DefaultInterfaceEnd is an InterfaceOccurrenceUsageMember, which a
    // SourceSuccessionMember may precede (8.2.2.14.1).
    assert!(codes("interface def I { end x : P; then end y : P; }").is_empty());
    assert_eq!(
        codes("individual bind a = b;"),
        ["syntax::misplaced-prefix"]
    );
    assert_eq!(
        codes("part def P { part a; then first a then b; }"),
        ["syntax::misplaced-member"]
    );
}

// SysML 8.2.2.14: interfaces.

#[test]
fn an_interface_definition_and_its_ends() {
    // InterfaceDefinition: `OccurrenceDefinitionPrefix 'interface' 'def' DefinitionDeclaration
    // InterfaceBody`. In an InterfaceBody, `end` and a usage without a keyword is a port usage,
    // DefaultInterfaceEnd (8.2.2.14.1); `end port` is one with its keyword.
    check_sysml(
        "interface def I { end p1 : P; end p2 : ~P; end port q; ref port r :>> s; flow p1.x to p2.x; }",
        expect![[r#"
            InterfaceDefinition
              "interface"
              "def"
              Identification "I"
              Body
                "{"
                PortUsage
                  "end"
                  Identification "p1"
                  ":"
                  OwnedFeatureTyping
                    QualifiedName "P"
                  Body ";"
                PortUsage
                  "end"
                  Identification "p2"
                  ":"
                  ConjugatedPortTyping
                    "~"
                    QualifiedName "P"
                  Body ";"
                PortUsage
                  "end"
                  "port"
                  Identification "q"
                  Body ";"
                PortUsage
                  "ref"
                  "port"
                  Identification "r"
                  ":>>"
                  OwnedRedefinition
                    QualifiedName "s"
                  Body ";"
                FlowUsage
                  "flow"
                  FlowEnd
                    FeatureChain
                      QualifiedName "p1"
                      "."
                      QualifiedName "x"
                  "to"
                  FlowEnd
                    FeatureChain
                      QualifiedName "p2"
                      "."
                      QualifiedName "x"
                  Body ";"
                "}"
        "#]],
    );
}

#[test]
fn an_interface_body_has_no_usage_without_a_keyword_or_end() {
    // InterfaceNonOccurrenceUsageElement (8.2.2.14.1) has ReferenceUsage, with `ref`, but not
    // DefaultReferenceUsage.
    assert_eq!(
        codes("interface def I { x : T; }"),
        ["syntax::misplaced-member"]
    );
    assert_eq!(
        codes("interface i { x : T; }"),
        ["syntax::misplaced-member"]
    );
    assert!(codes("interface def I { ref x : T; attribute a; }").is_empty());
    // Nor an ExtendedUsage.
    assert_eq!(
        codes("interface def I { #m x : P; }"),
        ["syntax::misplaced-member"]
    );
    // `end` with a cross feature and `ref` is a ReferenceUsage, which an interface body has
    // (8.2.2.6.3): the cross feature reading holds there too.
    check_sysml(
        "interface def I { end x : P ref y; }",
        expect![[r#"
        InterfaceDefinition
          "interface"
          "def"
          Identification "I"
          Body
            "{"
            ReferenceUsage
              "end"
              CrossFeature
                Identification "x"
                ":"
                OwnedFeatureTyping
                  QualifiedName "P"
              "ref"
              Identification "y"
              Body ";"
            "}"
    "#]],
    );
    // Outside an interface body, `end x` stays a reference usage (ADR 0026).
    assert!(codes("connection def C { end x : T; y : T; }").is_empty());
}

#[test]
fn interface_usages() {
    // InterfaceUsage: `OccurrenceUsagePrefix 'interface' InterfaceUsageDeclaration
    // InterfaceBody`, where the declaration is `UsageDeclaration ValuePart? ( 'connect'
    // InterfacePart )?` or an InterfacePart alone.
    check_sysml(
        "interface i : I [5] connect [1] a.p to [1] q ::> b.p { end x; } \
         interface a.p to b.p; interface (a, b, c);",
        expect![[r#"
            InterfaceUsage
              "interface"
              Identification "i"
              ":"
              OwnedFeatureTyping
                QualifiedName "I"
              MultiplicityBounds
                "["
                LiteralInteger "5"
                "]"
              "connect"
              ConnectorEnd
                MultiplicityBounds
                  "["
                  LiteralInteger "1"
                  "]"
                OwnedReferenceSubsetting
                  FeatureChain
                    QualifiedName "a"
                    "."
                    QualifiedName "p"
              "to"
              ConnectorEnd
                MultiplicityBounds
                  "["
                  LiteralInteger "1"
                  "]"
                "q"
                "::>"
                OwnedReferenceSubsetting
                  FeatureChain
                    QualifiedName "b"
                    "."
                    QualifiedName "p"
              Body
                "{"
                PortUsage
                  "end"
                  Identification "x"
                  Body ";"
                "}"
            InterfaceUsage
              "interface"
              ConnectorEnd
                OwnedReferenceSubsetting
                  FeatureChain
                    QualifiedName "a"
                    "."
                    QualifiedName "p"
              "to"
              ConnectorEnd
                OwnedReferenceSubsetting
                  FeatureChain
                    QualifiedName "b"
                    "."
                    QualifiedName "p"
              Body ";"
            InterfaceUsage
              "interface"
              "("
              ConnectorEnd
                OwnedReferenceSubsetting
                  QualifiedName "a"
              ","
              ConnectorEnd
                OwnedReferenceSubsetting
                  QualifiedName "b"
              ","
              ConnectorEnd
                OwnedReferenceSubsetting
                  QualifiedName "c"
              ")"
              Body ";"
        "#]],
    );
}

// SysML 8.2.2.15: allocations.

#[test]
fn allocations() {
    // AllocationDefinition, and AllocationUsage: `'allocation' UsageDeclaration ( 'allocate'
    // ConnectorPart )?` or `'allocate' ConnectorPart`.
    check_sysml(
        "allocation def A { end #logical l; } \
         allocation a : A allocate x ::> s to y ::> d { allocate s.c to d.c; }",
        expect![[r##"
            AllocationDefinition
              "allocation"
              "def"
              Identification "A"
              Body
                "{"
                Usage
                  "end"
                  PrefixMetadata
                    "#"
                    QualifiedName "logical"
                  Identification "l"
                  Body ";"
                "}"
            AllocationUsage
              "allocation"
              Identification "a"
              ":"
              OwnedFeatureTyping
                QualifiedName "A"
              "allocate"
              ConnectorEnd
                "x"
                "::>"
                OwnedReferenceSubsetting
                  QualifiedName "s"
              "to"
              ConnectorEnd
                "y"
                "::>"
                OwnedReferenceSubsetting
                  QualifiedName "d"
              Body
                "{"
                AllocationUsage
                  "allocate"
                  ConnectorEnd
                    OwnedReferenceSubsetting
                      FeatureChain
                        QualifiedName "s"
                        "."
                        QualifiedName "c"
                  "to"
                  ConnectorEnd
                    OwnedReferenceSubsetting
                      FeatureChain
                        QualifiedName "d"
                        "."
                        QualifiedName "c"
                  Body ";"
                "}"
        "##]],
    );
    // An allocation usage has no ValuePart (8.2.2.15).
    assert_eq!(codes("allocation a = b;"), ["syntax::expected-body"]);
}

// SysML 8.2.2.16: flows.

#[test]
fn a_flow_definition() {
    // FlowDefinition: `OccurrenceDefinitionPrefix 'flow' 'def' Definition`.
    check_sysml(
        "flow def F { ref item :>> payload : Fuel; end tank : T; }",
        expect![[r#"
            FlowDefinition
              "flow"
              "def"
              Identification "F"
              Body
                "{"
                ItemUsage
                  "ref"
                  "item"
                  ":>>"
                  OwnedRedefinition
                    QualifiedName "payload"
                  ":"
                  OwnedFeatureTyping
                    QualifiedName "Fuel"
                  Body ";"
                ReferenceUsage
                  "end"
                  Identification "tank"
                  ":"
                  OwnedFeatureTyping
                    QualifiedName "T"
                  Body ";"
                "}"
        "#]],
    );
}

#[test]
fn flow_usages() {
    // FlowUsage: `OccurrenceUsagePrefix 'flow' FlowDeclaration DefinitionBody`, where the
    // declaration is `UsageDeclaration ValuePart? ( 'of' FlowPayloadFeatureMember )? ( 'from'
    // FlowEndMember 'to' FlowEndMember )?` or two FlowEndMembers alone.
    check_sysml(
        "flow f : F of p : Fuel from a.b.fuelOut to c.fuelIn; flow of Fuel from a.fuelOut to b.fuelIn; \
         flow a.fuelOut to b.fuelIn;",
        expect![[r#"
            FlowUsage
              "flow"
              Identification "f"
              ":"
              OwnedFeatureTyping
                QualifiedName "F"
              "of"
              PayloadFeature
                Identification "p"
                ":"
                OwnedFeatureTyping
                  QualifiedName "Fuel"
              "from"
              FlowEnd
                FeatureChain
                  QualifiedName "a"
                  "."
                  QualifiedName "b"
                  "."
                  QualifiedName "fuelOut"
              "to"
              FlowEnd
                FeatureChain
                  QualifiedName "c"
                  "."
                  QualifiedName "fuelIn"
              Body ";"
            FlowUsage
              "flow"
              "of"
              PayloadFeature
                OwnedFeatureTyping
                  QualifiedName "Fuel"
              "from"
              FlowEnd
                FeatureChain
                  QualifiedName "a"
                  "."
                  QualifiedName "fuelOut"
              "to"
              FlowEnd
                FeatureChain
                  QualifiedName "b"
                  "."
                  QualifiedName "fuelIn"
              Body ";"
            FlowUsage
              "flow"
              FlowEnd
                FeatureChain
                  QualifiedName "a"
                  "."
                  QualifiedName "fuelOut"
              "to"
              FlowEnd
                FeatureChain
                  QualifiedName "b"
                  "."
                  QualifiedName "fuelIn"
              Body ";"
        "#]],
    );
}

#[test]
fn a_succession_flow_usage() {
    // SuccessionFlowUsage: `OccurrenceUsagePrefix 'succession' 'flow' FlowDeclaration
    // DefinitionBody`.
    check_sysml(
        "succession flow s of P[1] from a.x to b.y { }",
        expect![[r#"
        SuccessionFlowUsage
          "succession"
          "flow"
          Identification "s"
          "of"
          PayloadFeature
            OwnedFeatureTyping
              QualifiedName "P"
            MultiplicityBounds
              "["
              LiteralInteger "1"
              "]"
          "from"
          FlowEnd
            FeatureChain
              QualifiedName "a"
              "."
              QualifiedName "x"
          "to"
          FlowEnd
            FeatureChain
              QualifiedName "b"
              "."
              QualifiedName "y"
          Body "{" "}"
    "#]],
    );
}

#[test]
fn messages() {
    // Message: `OccurrenceUsagePrefix 'message' MessageDeclaration DefinitionBody`, whose ends are
    // MessageEvents: event occurrence usages that are their OwnedReferenceSubsetting.
    check_sysml(
        "message of s : Signal from a.sent to b.received; message m of Signal; message a.e to b.f;",
        expect![[r#"
            FlowUsage
              "message"
              "of"
              PayloadFeature
                Identification "s"
                ":"
                OwnedFeatureTyping
                  QualifiedName "Signal"
              "from"
              EventOccurrenceUsage
                OwnedReferenceSubsetting
                  FeatureChain
                    QualifiedName "a"
                    "."
                    QualifiedName "sent"
              "to"
              EventOccurrenceUsage
                OwnedReferenceSubsetting
                  FeatureChain
                    QualifiedName "b"
                    "."
                    QualifiedName "received"
              Body ";"
            FlowUsage
              "message"
              Identification "m"
              "of"
              PayloadFeature
                OwnedFeatureTyping
                  QualifiedName "Signal"
              Body ";"
            FlowUsage
              "message"
              EventOccurrenceUsage
                OwnedReferenceSubsetting
                  FeatureChain
                    QualifiedName "a"
                    "."
                    QualifiedName "e"
              "to"
              EventOccurrenceUsage
                OwnedReferenceSubsetting
                  FeatureChain
                    QualifiedName "b"
                    "."
                    QualifiedName "f"
              Body ";"
        "#]],
    );
    assert!(
        codes("abstract message messages : Message[0..*] nonunique :> transfers { }").is_empty()
    );
    // PayloadFeatureSpecializationPart's `MultiplicityPart FeatureSpecialization+`: a name, a
    // multiplicity and a typing, against a type and a multiplicity (8.2.2.16).
    check_sysml(
        "flow of x [1] ordered : T; flow of T [1];",
        expect![[r#"
            FlowUsage
              "flow"
              "of"
              PayloadFeature
                Identification "x"
                MultiplicityBounds
                  "["
                  LiteralInteger "1"
                  "]"
                "ordered"
                ":"
                OwnedFeatureTyping
                  QualifiedName "T"
              Body ";"
            FlowUsage
              "flow"
              "of"
              PayloadFeature
                OwnedFeatureTyping
                  QualifiedName "T"
                MultiplicityBounds
                  "["
                  LiteralInteger "1"
                  "]"
              Body ";"
        "#]],
    );
}

#[test]
fn a_flow_needs_its_second_end() {
    assert_eq!(codes("flow from a.x;"), ["syntax::expected-token"]);
    assert_eq!(codes("message from a.e;"), ["syntax::expected-token"]);
}

// The corpus.

#[test]
fn the_corpus_connections_interfaces_allocations_and_flows_parse() {
    // Until every SysML source of the corpus parses (the end of step 1b.1), the files that use
    // later clauses still have diagnostics; none of them is on a line with a connection,
    // interface, allocation or flow, or an end. The library files that use only the clauses so
    // far parse without diagnostics (`sysml_structure.rs`).
    const WORDS: &[&str] = &[
        "connection",
        "connect",
        "binding",
        "bind",
        "succession",
        "first",
        "interface",
        "allocation",
        "allocate",
        "flow",
        "message",
        "end",
    ];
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
            .filter(|l| {
                l.split(|c: char| !c.is_alphanumeric())
                    .any(|w| WORDS.contains(&w))
            })
            .count();
        for d in p.diagnostics() {
            let line = starts.partition_point(|&i| i <= usize::from(d.range.start()));
            let text = s.text.lines().nth(line - 1).unwrap_or("");
            assert!(
                !text
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|w| WORDS.contains(&w)),
                "{}:{line}: {} {}",
                s.id,
                d.code,
                d.message
            );
        }
    }
    assert_eq!(lines, 361, "the lines with the words");
}
