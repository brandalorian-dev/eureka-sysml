// SPDX-License-Identifier: Apache-2.0
//! The SysML grammar, SysML 8.2.2.1–8.2.2.12 and the metadata of 8.2.2.27 (step 1b.1): one test
//! per production, from its EBNF, against a tree snapshot (see `grammar.rs` for the format;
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

// SysML 8.2.2.1.2: the lexical structure is KerML's, with SysML's reserved words.

#[test]
fn kerml_only_keywords_are_names_in_sysml() {
    // `feature`, `class` and `typed` are reserved in KerML, not in SysML (8.2.2.1.2).
    check_sysml(
        "feature : class;",
        expect![[r#"
        ReferenceUsage
          Identification "feature"
          ":"
          OwnedFeatureTyping
            QualifiedName "class"
          Body ";"
    "#]],
    );
}

// SysML 8.2.2.3: dependencies.

#[test]
fn dependency() {
    check_sysml(
        "#M dependency d from A, B to C; dependency A to B::C { doc /* d */ }",
        expect![[r##"
            Dependency
              PrefixMetadata
                "#"
                QualifiedName "M"
              "dependency"
              Identification "d"
              "from"
              QualifiedName "A"
              ","
              QualifiedName "B"
              "to"
              QualifiedName "C"
              Body ";"
            Dependency
              "dependency"
              QualifiedName "A"
              "to"
              QualifiedName "B" "::" "C"
              Body
                "{"
                Documentation "doc" "/* d */"
                "}"
        "##]],
    );
}

// SysML 8.2.2.4: annotations.

#[test]
fn comments_documentation_and_textual_representations() {
    check_sysml(
        "comment c about A, B locale \"en\" /* c */ /* plain */ doc d /* d */ \
         rep r language \"ocl\" /* x */ language \"alf\" /* y */",
        expect![[r#"
            Comment
              "comment"
              Identification "c"
              "about"
              Annotation
                QualifiedName "A"
              ","
              Annotation
                QualifiedName "B"
              "locale"
              "\"en\""
              "/* c */"
            Comment "/* plain */"
            Documentation
              "doc"
              Identification "d"
              "/* d */"
            TextualRepresentation
              "rep"
              Identification "r"
              "language"
              "\"ocl\""
              "/* x */"
            TextualRepresentation "language" "\"alf\"" "/* y */"
        "#]],
    );
}

// SysML 8.2.2.5: namespaces and packages.

#[test]
fn packages_and_their_members() {
    check_sysml(
        "package P { private import Q::*; public import R::x::**; alias a for P::b; \
         filter @M; protected part b; } standard library #L package S;",
        expect![[r##"
            Package
              "package"
              Identification "P"
              Body
                "{"
                Import
                  "private"
                  "import"
                  QualifiedName "Q"
                  "::"
                  "*"
                  Body ";"
                Import
                  "public"
                  "import"
                  QualifiedName "R" "::" "x"
                  "::"
                  "**"
                  Body ";"
                AliasMember
                  "alias"
                  Identification "a"
                  "for"
                  QualifiedName "P" "::" "b"
                  Body ";"
                ElementFilterMember
                  "filter"
                  ClassificationExpression
                    "@"
                    QualifiedName "M"
                  ";"
                PartUsage
                  "protected"
                  "part"
                  Identification "b"
                  Body ";"
                "}"
            LibraryPackage
              "standard"
              "library"
              PrefixMetadata
                "#"
                QualifiedName "L"
              "package"
              Identification "S"
              Body ";"
        "##]],
    );
}

#[test]
fn an_import_with_filter_conditions() {
    check_sysml(
        "public import Q::*[@M][true];",
        expect![[r#"
        Import
          "public"
          "import"
          QualifiedName "Q"
          "::"
          "*"
          FilterPackageMember
            "["
            ClassificationExpression
              "@"
              QualifiedName "M"
            "]"
          FilterPackageMember
            "["
            LiteralBoolean "true"
            "]"
          Body ";"
    "#]],
    );
}

// SysML 8.2.2.6.1: definitions.

#[test]
fn definition_prefixes_and_subclassification() {
    check_sysml(
        "abstract attribute def A :> B, C; variation #M part def V specializes W { }",
        expect![[r##"
            AttributeDefinition
              "abstract"
              "attribute"
              "def"
              Identification "A"
              ":>"
              OwnedSubclassification
                QualifiedName "B"
              ","
              OwnedSubclassification
                QualifiedName "C"
              Body ";"
            PartDefinition
              "variation"
              PrefixMetadata
                "#"
                QualifiedName "M"
              "part"
              "def"
              Identification "V"
              "specializes"
              OwnedSubclassification
                QualifiedName "W"
              Body "{" "}"
        "##]],
    );
}

#[test]
fn an_extended_definition_has_only_its_extension_keyword() {
    check_sysml(
        "#M def D; abstract #M #N def E { }",
        expect![[r##"
        Definition
          PrefixMetadata
            "#"
            QualifiedName "M"
          "def"
          Identification "D"
          Body ";"
        Definition
          "abstract"
          PrefixMetadata
            "#"
            QualifiedName "M"
          PrefixMetadata
            "#"
            QualifiedName "N"
          "def"
          Identification "E"
          Body "{" "}"
    "##]],
    );
}

#[test]
fn a_definition_body_has_definitions_usages_variants_aliases_and_imports() {
    check_sysml(
        "part def P { private import Q::*; alias a for b; attribute def A; ref x; \
         variant part v; then part w; }",
        expect![[r#"
            PartDefinition
              "part"
              "def"
              Identification "P"
              Body
                "{"
                Import
                  "private"
                  "import"
                  QualifiedName "Q"
                  "::"
                  "*"
                  Body ";"
                AliasMember
                  "alias"
                  Identification "a"
                  "for"
                  QualifiedName "b"
                  Body ";"
                AttributeDefinition
                  "attribute"
                  "def"
                  Identification "A"
                  Body ";"
                ReferenceUsage
                  "ref"
                  Identification "x"
                  Body ";"
                PartUsage
                  "variant"
                  "part"
                  Identification "v"
                  Body ";"
                SourceSuccession "then"
                PartUsage
                  "part"
                  Identification "w"
                  Body ";"
                "}"
        "#]],
    );
}

// SysML 8.2.2.6.2: usages.

#[test]
fn usage_prefixes() {
    check_sysml(
        "in derived abstract constant ref attribute a; out variation part p; inout x;",
        expect![[r#"
            AttributeUsage
              "in"
              "derived"
              "abstract"
              "constant"
              "ref"
              "attribute"
              Identification "a"
              Body ";"
            PartUsage
              "out"
              "variation"
              "part"
              Identification "p"
              Body ";"
            ReferenceUsage
              "inout"
              Identification "x"
              Body ";"
        "#]],
    );
}

#[test]
fn a_usage_completion_has_a_value_and_a_body() {
    check_sysml(
        "attribute a = 1; attribute b := 2; attribute c default 3; attribute d default := 4 { }",
        expect![[r#"
            AttributeUsage
              "attribute"
              Identification "a"
              FeatureValue
                "="
                LiteralInteger "1"
              Body ";"
            AttributeUsage
              "attribute"
              Identification "b"
              FeatureValue
                ":="
                LiteralInteger "2"
              Body ";"
            AttributeUsage
              "attribute"
              Identification "c"
              FeatureValue
                "default"
                LiteralInteger "3"
              Body ";"
            AttributeUsage
              "attribute"
              Identification "d"
              FeatureValue
                "default"
                ":="
                LiteralInteger "4"
              Body "{" "}"
        "#]],
    );
}

#[test]
fn an_end_usage_and_its_cross_feature() {
    // EndUsagePrefix (8.2.2.6.2): `'end' OwnedCrossFeatureMember?`; the cross feature is a
    // BasicUsagePrefix and a UsageDeclaration before the usage keyword.
    check_sysml(
        "end part p : P; end c : C [1] part q; end x : T; end occurrence o; end #M ::> s;",
        expect![[r##"
            PartUsage
              "end"
              "part"
              Identification "p"
              ":"
              OwnedFeatureTyping
                QualifiedName "P"
              Body ";"
            PartUsage
              "end"
              CrossFeature
                Identification "c"
                ":"
                OwnedFeatureTyping
                  QualifiedName "C"
                MultiplicityBounds
                  "["
                  LiteralInteger "1"
                  "]"
              "part"
              Identification "q"
              Body ";"
            ReferenceUsage
              "end"
              Identification "x"
              ":"
              OwnedFeatureTyping
                QualifiedName "T"
              Body ";"
            OccurrenceUsage
              "end"
              "occurrence"
              Identification "o"
              Body ";"
            Usage
              "end"
              PrefixMetadata
                "#"
                QualifiedName "M"
              "::>"
              OwnedReferenceSubsetting
                QualifiedName "s"
              Body ";"
        "##]],
    );
}

// SysML 8.2.2.6.3: reference usages.

#[test]
fn an_end_reference_usage_with_a_cross_feature() {
    // ReferenceUsage (8.2.2.6.3): `( EndUsagePrefix | RefPrefix ) 'ref' Usage`.
    check_sysml(
        "end x ref y : T;",
        expect![[r#"
        ReferenceUsage
          "end"
          CrossFeature
            Identification "x"
          "ref"
          Identification "y"
          ":"
          OwnedFeatureTyping
            QualifiedName "T"
          Body ";"
    "#]],
    );
    assert!(codes("part def C { end x ref y : T; end ref z; }").is_empty());
}

#[test]
fn a_body_expression_member_is_defined_by_its_type() {
    // In SysML, `defined by` continues a feature declaration in a body expression as `:` does
    // (8.2.2.1.2), so the result expression is the last `x`.
    check_sysml(
        "attribute a = { x defined by Real; x };",
        expect![[r#"
        AttributeUsage
          "attribute"
          Identification "a"
          FeatureValue
            "="
            BodyExpression
              Body
                "{"
                ReferenceUsage
                  Identification "x"
                  "defined"
                  "by"
                  OwnedFeatureTyping
                    QualifiedName "Real"
                  Body ";"
                ResultExpressionMember
                  FeatureReferenceExpression
                    QualifiedName "x"
                "}"
          Body ";"
    "#]],
    );
}

#[test]
fn reference_usages() {
    // ReferenceUsage, DefaultReferenceUsage (no keyword), and a VariantReference after `variant`.
    check_sysml(
        "ref r : R; x : T; in y; part def V { variant a::b :> c; }",
        expect![[r#"
            ReferenceUsage
              "ref"
              Identification "r"
              ":"
              OwnedFeatureTyping
                QualifiedName "R"
              Body ";"
            ReferenceUsage
              Identification "x"
              ":"
              OwnedFeatureTyping
                QualifiedName "T"
              Body ";"
            ReferenceUsage
              "in"
              Identification "y"
              Body ";"
            PartDefinition
              "part"
              "def"
              Identification "V"
              Body
                "{"
                ReferenceUsage
                  "variant"
                  OwnedReferenceSubsetting
                    QualifiedName "a" "::" "b"
                  ":>"
                  OwnedSubsetting
                    QualifiedName "c"
                  Body ";"
                "}"
        "#]],
    );
}

// SysML 8.2.2.6.5: specialization.

#[test]
fn feature_specializations() {
    check_sysml(
        "part p : A, B defined by C :> s, t.u ::> r => c :>> q, w redefines z subsets y;",
        expect![[r#"
            PartUsage
              "part"
              Identification "p"
              ":"
              OwnedFeatureTyping
                QualifiedName "A"
              ","
              OwnedFeatureTyping
                QualifiedName "B"
              "defined"
              "by"
              OwnedFeatureTyping
                QualifiedName "C"
              ":>"
              OwnedSubsetting
                QualifiedName "s"
              ","
              OwnedSubsetting
                FeatureChain
                  QualifiedName "t"
                  "."
                  QualifiedName "u"
              "::>"
              OwnedReferenceSubsetting
                QualifiedName "r"
              "=>"
              OwnedCrossSubsetting
                QualifiedName "c"
              ":>>"
              OwnedRedefinition
                QualifiedName "q"
              ","
              OwnedRedefinition
                QualifiedName "w"
              "redefines"
              OwnedRedefinition
                QualifiedName "z"
              "subsets"
              OwnedSubsetting
                QualifiedName "y"
              Body ";"
        "#]],
    );
}

#[test]
fn a_conjugated_port_typing() {
    check_sysml(
        "port p : ~P; port q defined by ~A::P;",
        expect![[r#"
        PortUsage
          "port"
          Identification "p"
          ":"
          ConjugatedPortTyping
            "~"
            QualifiedName "P"
          Body ";"
        PortUsage
          "port"
          Identification "q"
          "defined"
          "by"
          ConjugatedPortTyping
            "~"
            QualifiedName "A" "::" "P"
          Body ";"
    "#]],
    );
}

// SysML 8.2.2.6.6: multiplicity.

#[test]
fn multiplicity_parts() {
    check_sysml(
        "part a [1]; part b [0..*] ordered; part c nonunique ordered : C; part d : D [n..m];",
        expect![[r#"
            PartUsage
              "part"
              Identification "a"
              MultiplicityBounds
                "["
                LiteralInteger "1"
                "]"
              Body ";"
            PartUsage
              "part"
              Identification "b"
              MultiplicityBounds
                "["
                LiteralInteger "0"
                ".."
                LiteralInfinity "*"
                "]"
              "ordered"
              Body ";"
            PartUsage
              "part"
              Identification "c"
              "nonunique"
              "ordered"
              ":"
              OwnedFeatureTyping
                QualifiedName "C"
              Body ";"
            PartUsage
              "part"
              Identification "d"
              ":"
              OwnedFeatureTyping
                QualifiedName "D"
              MultiplicityBounds
                "["
                FeatureReferenceExpression
                  QualifiedName "n"
                ".."
                FeatureReferenceExpression
                  QualifiedName "m"
                "]"
              Body ";"
        "#]],
    );
}

#[test]
fn a_usage_has_at_most_one_multiplicity_part() {
    assert_eq!(
        codes("part a [1] : A [2];"),
        ["syntax::duplicate-multiplicity"]
    );
}

// SysML 8.2.2.7: attributes.

#[test]
fn attributes() {
    check_sysml(
        "attribute def A; attribute a : A;",
        expect![[r#"
        AttributeDefinition
          "attribute"
          "def"
          Identification "A"
          Body ";"
        AttributeUsage
          "attribute"
          Identification "a"
          ":"
          OwnedFeatureTyping
            QualifiedName "A"
          Body ";"
    "#]],
    );
}

// SysML 8.2.2.8: enumerations.

#[test]
fn enumerations() {
    check_sysml(
        "enum def E :> F { doc /* e */ enum a; b; private c = 1; } enum e : E;",
        expect![[r#"
            EnumerationDefinition
              "enum"
              "def"
              Identification "E"
              ":>"
              OwnedSubclassification
                QualifiedName "F"
              Body
                "{"
                Documentation "doc" "/* e */"
                EnumerationUsage
                  "enum"
                  Identification "a"
                  Body ";"
                EnumerationUsage
                  Identification "b"
                  Body ";"
                EnumerationUsage
                  "private"
                  Identification "c"
                  FeatureValue
                    "="
                    LiteralInteger "1"
                  Body ";"
                "}"
            EnumerationUsage
              "enum"
              Identification "e"
              ":"
              OwnedFeatureTyping
                QualifiedName "E"
              Body ";"
        "#]],
    );
}

#[test]
fn an_enumeration_body_has_only_values_and_annotations() {
    assert_eq!(
        codes("enum def E { part p; }"),
        ["syntax::misplaced-member"]
    );
    assert_eq!(codes("abstract enum def E;"), ["syntax::misplaced-prefix"]);
}

// SysML 8.2.2.9: occurrences.

#[test]
fn occurrence_definitions() {
    check_sysml(
        "occurrence def O; individual occurrence def I; abstract individual def J;",
        expect![[r#"
            OccurrenceDefinition
              "occurrence"
              "def"
              Identification "O"
              Body ";"
            OccurrenceDefinition
              "individual"
              "occurrence"
              "def"
              Identification "I"
              Body ";"
            OccurrenceDefinition
              "abstract"
              "individual"
              "def"
              Identification "J"
              Body ";"
        "#]],
    );
}

#[test]
fn occurrence_usages() {
    // OccurrenceUsage, IndividualUsage and PortionUsage (8.2.2.9.2).
    check_sysml(
        "individual snapshot occurrence o; individual i : I; timeslice t; snapshot part s;",
        expect![[r#"
            OccurrenceUsage
              "individual"
              "snapshot"
              "occurrence"
              Identification "o"
              Body ";"
            OccurrenceUsage
              "individual"
              Identification "i"
              ":"
              OwnedFeatureTyping
                QualifiedName "I"
              Body ";"
            OccurrenceUsage
              "timeslice"
              Identification "t"
              Body ";"
            PartUsage
              "snapshot"
              "part"
              Identification "s"
              Body ";"
        "#]],
    );
}

#[test]
fn event_occurrence_usages() {
    check_sysml(
        "event e.f [1]; event occurrence o : O; event occurrence;",
        expect![[r#"
            EventOccurrenceUsage
              "event"
              OwnedReferenceSubsetting
                FeatureChain
                  QualifiedName "e"
                  "."
                  QualifiedName "f"
              MultiplicityBounds
                "["
                LiteralInteger "1"
                "]"
              Body ";"
            EventOccurrenceUsage
              "event"
              "occurrence"
              Identification "o"
              ":"
              OwnedFeatureTyping
                QualifiedName "O"
              Body ";"
            EventOccurrenceUsage
              "event"
              "occurrence"
              Body ";"
        "#]],
    );
}

#[test]
fn only_occurrences_are_individual_or_portions() {
    assert_eq!(
        codes("individual attribute a;"),
        ["syntax::misplaced-prefix"]
    );
    assert_eq!(
        codes("individual port def P;"),
        ["syntax::misplaced-prefix"]
    );
}

#[test]
fn a_source_succession_comes_before_an_occurrence_usage() {
    check_sysml(
        "part def P { part a; then part b; }",
        expect![[r#"
        PartDefinition
          "part"
          "def"
          Identification "P"
          Body
            "{"
            PartUsage
              "part"
              Identification "a"
              Body ";"
            SourceSuccession "then"
            PartUsage
              "part"
              Identification "b"
              Body ";"
            "}"
    "#]],
    );
    assert_eq!(codes("then part b;"), ["syntax::misplaced-member"]);
    // Only an OccurrenceUsageElement follows `then`: an occurrence usage, or an IndividualUsage
    // or PortionUsage by its prefix.
    assert!(codes("part def P { then individual a; then snapshot b; }").is_empty());
    for text in [
        "part p { then attribute a; }",
        "part def P { then doc /* x */ }",
        "part def P { then x : T; }",
    ] {
        assert_eq!(codes(text), ["syntax::misplaced-member"], "{text}");
    }
    // A `then` with no member after it says what it expects, at `}` and before anything else.
    for text in ["part def P { then }", "part def P { then; }"] {
        assert_eq!(codes(text), ["syntax::expected-member"], "{text}");
        let parsed = parse(Language::SysML, text);
        assert_eq!(
            parsed.diagnostics()[0].message,
            "expected an occurrence usage after `then`",
            "{text}"
        );
    }
}

// SysML 8.2.2.10–8.2.2.12: items, parts and ports.

#[test]
fn items_parts_and_ports() {
    check_sysml(
        "item def I; item i : I; part def P; part p : P; port def Q { in item x; } port q : Q;",
        expect![[r#"
            ItemDefinition
              "item"
              "def"
              Identification "I"
              Body ";"
            ItemUsage
              "item"
              Identification "i"
              ":"
              OwnedFeatureTyping
                QualifiedName "I"
              Body ";"
            PartDefinition
              "part"
              "def"
              Identification "P"
              Body ";"
            PartUsage
              "part"
              Identification "p"
              ":"
              OwnedFeatureTyping
                QualifiedName "P"
              Body ";"
            PortDefinition
              "port"
              "def"
              Identification "Q"
              Body
                "{"
                ItemUsage
                  "in"
                  "item"
                  Identification "x"
                  Body ";"
                "}"
            PortUsage
              "port"
              Identification "q"
              ":"
              OwnedFeatureTyping
                QualifiedName "Q"
              Body ";"
        "#]],
    );
}

// SysML 8.2.2.27: metadata.

#[test]
fn metadata_definitions_and_usages() {
    check_sysml(
        "abstract metadata def M; @M; #K metadata m : M about A, B { ref :>> x = 1; y :> z; }",
        expect![[r##"
            MetadataDefinition
              "abstract"
              "metadata"
              "def"
              Identification "M"
              Body ";"
            MetadataUsage
              "@"
              OwnedFeatureTyping
                QualifiedName "M"
              Body ";"
            MetadataUsage
              PrefixMetadata
                "#"
                QualifiedName "K"
              "metadata"
              Identification "m"
              ":"
              OwnedFeatureTyping
                QualifiedName "M"
              "about"
              Annotation
                QualifiedName "A"
              ","
              Annotation
                QualifiedName "B"
              Body
                "{"
                ReferenceUsage
                  "ref"
                  ":>>"
                  OwnedRedefinition
                    QualifiedName "x"
                  FeatureValue
                    "="
                    LiteralInteger "1"
                  Body ";"
                ReferenceUsage
                  OwnedRedefinition
                    QualifiedName "y"
                  ":>"
                  OwnedSubsetting
                    QualifiedName "z"
                  Body ";"
                "}"
        "##]],
    );
}

#[test]
fn a_metadata_usage_is_defined_by_its_definition() {
    // MetadataUsageDeclaration (8.2.2.27) prints `typed by`, which SysML does not reserve;
    // DEFINED_BY is read instead (ADR 0026).
    check_sysml(
        "metadata m defined by M;",
        expect![[r#"
        MetadataUsage
          "metadata"
          Identification "m"
          "defined"
          "by"
          OwnedFeatureTyping
            QualifiedName "M"
          Body ";"
    "#]],
    );
}

#[test]
fn an_extended_usage_has_only_its_extension_keyword() {
    check_sysml(
        "#M x : T; #M #N;",
        expect![[r##"
        Usage
          PrefixMetadata
            "#"
            QualifiedName "M"
          Identification "x"
          ":"
          OwnedFeatureTyping
            QualifiedName "T"
          Body ";"
        Usage
          PrefixMetadata
            "#"
            QualifiedName "M"
          PrefixMetadata
            "#"
            QualifiedName "N"
          Body ";"
    "##]],
    );
}

// Recovery.

#[test]
fn a_relationship_body_has_only_annotations() {
    assert_eq!(
        codes("dependency A to B { part p; }"),
        ["syntax::misplaced-member"]
    );
}

#[test]
fn an_unknown_member_is_recovered_at_the_next() {
    check_sysml(
        "package P { + ; part p; }",
        expect![[r#"
        Package
          "package"
          Identification "P"
          Body
            "{"
            Error "+" ";"
            PartUsage
              "part"
              Identification "p"
              Body ";"
            "}"
        syntax::expected-member at 12..13 "+": expected a package member
    "#]],
    );
}

#[test]
fn misplaced_prefixes_are_reported() {
    assert_eq!(codes("ref in part p;"), ["syntax::misplaced-prefix"]);
    // EndUsagePrefix is `end` and a cross feature (8.2.2.6.2): prefixes with no declaration after
    // them are not one.
    assert_eq!(
        codes("part def P { end abstract part q; }"),
        ["syntax::misplaced-prefix"]
    );
    assert_eq!(
        codes("variation metadata def M;"),
        ["syntax::misplaced-prefix"]
    );
}

// The corpus.

/// The SysML library files whose text uses only the clauses parsed so far in step 1b.1:
/// 8.2.2.1–8.2.2.18 and the metadata of 8.2.2.27. The rest join as their clauses do; by the end
/// of the step, every SysML source of the corpus.
const LIBRARY_FILES: &[&str] = &[
    "SysML Analysis Library/AnalysisTooling.sysml",
    "SysML Cause and Effect Library/CauseAndEffect.sysml",
    "SysML Metadata Library/ImageMetadata.sysml",
    "SysML Metadata Library/ModelingMetadata.sysml",
    "SysML Metadata Library/ParametersOfInterestMetadata.sysml",
    "SysML Quantities and Units Library/ISQ.sysml",
    "SysML Quantities and Units Library/ISQAcoustics.sysml",
    "SysML Quantities and Units Library/ISQAtomicNuclear.sysml",
    "SysML Quantities and Units Library/ISQBase.sysml",
    "SysML Quantities and Units Library/ISQCharacteristicNumbers.sysml",
    "SysML Quantities and Units Library/ISQChemistryMolecular.sysml",
    "SysML Quantities and Units Library/ISQCondensedMatter.sysml",
    "SysML Quantities and Units Library/ISQElectromagnetism.sysml",
    "SysML Quantities and Units Library/ISQInformation.sysml",
    "SysML Quantities and Units Library/ISQLight.sysml",
    "SysML Quantities and Units Library/ISQMechanics.sysml",
    "SysML Quantities and Units Library/ISQSpaceTime.sysml",
    "SysML Quantities and Units Library/ISQThermodynamics.sysml",
    "SysML Quantities and Units Library/SI.sysml",
    "SysML Quantities and Units Library/SIPrefixes.sysml",
    "SysML Quantities and Units Library/USCustomaryUnits.sysml",
    "SysML Requirement Derivation Library/RequirementDerivation.sysml",
    "SysML Systems Library/Actions.sysml",
    "SysML Systems Library/Allocations.sysml",
    "SysML Systems Library/Attributes.sysml",
    "SysML Systems Library/Connections.sysml",
    "SysML Systems Library/Flows.sysml",
    "SysML Systems Library/Metadata.sysml",
    "SysML Systems Library/Parts.sysml",
    "SysML Systems Library/Ports.sysml",
    "SysML Systems Library/SysML.sysml",
];

#[test]
fn the_library_files_of_these_clauses_parse_without_diagnostics() {
    // 31 of the 58 SysML library files, which round-trip byte for byte
    let corpus = sysml_corpus::Corpus::load().unwrap();
    for id in LIBRARY_FILES {
        let s = corpus
            .sources()
            .find(|s| s.id == *id)
            .unwrap_or_else(|| panic!("no {id} in the corpus"));
        let p = sysml_syntax::parse(Language::SysML, &s.text);
        assert_eq!(p.syntax().text().to_string(), s.text, "{id}");
        if let Some(d) = p.diagnostics().first() {
            let line = s.text[..usize::from(d.range.start())].matches('\n').count() + 1;
            panic!("{id}:{line}: {} {}", d.code, d.message);
        }
    }
    assert_eq!(LIBRARY_FILES.len(), 31);
}

#[test]
fn sysml_token_soup_never_sticks_and_stays_lossless() {
    // As for KerML (`grammar.rs`): whatever the input, the SysML members make progress on their
    // own, with no `syntax::parser-stuck`, and the tree keeps every byte.
    let words: Vec<&str> = sysml_syntax::SYSML_RESERVED
        .iter()
        .copied()
        .chain([
            "{", "}", "(", ")", "[", "]", ";", ",", "~", "@", "#", "*", "**", "->", "$", ".", "..",
            ":", "::", ":>", ":>>", "::>", "=>", "<", ">", "=", ":=", "a", "B", "'c d'", "1",
            "\"s\"", "/* c */", "def", "def", "part", "end", "variant", "then",
        ])
        .collect();
    let mut seed: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut next = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for _ in 0..3000 {
        let len = (next() % 40) as usize;
        let text: Vec<&str> = (0..len)
            .map(|_| words[(next() % words.len() as u64) as usize])
            .collect();
        let text = text.join(" ");
        let p = sysml_syntax::parse(Language::SysML, &text);
        assert_eq!(p.syntax().text().to_string(), text);
        assert!(
            p.diagnostics()
                .iter()
                .all(|d| d.code != "syntax::parser-stuck"),
            "{text}"
        );
    }
}
