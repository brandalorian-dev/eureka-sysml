# ADR 0026: Readings of the SysML grammar

- Status: Accepted
- Date: 2026-12-01
- Context: step 1b.1, the SysML grammar (SysML 8.2.2)

## Context

The SysML textual grammar (SysML 8.2.2) is normative, and so are the standard libraries written in it. In a few places the grammar as printed does not accept text that the libraries contain, or names a keyword that SysML does not reserve. CLAUDE.md asks for an ADR whenever the spec is ambiguous. Each reading below says what the parser accepts, and why. Later parts of step 1b.1 add to this record.

The KerML readings of ADR 0014 apply to SysML too, since SysML repeats those productions: `standard` is optional in a library package, and an import needs a visibility.

## Decisions

### 1. `end` before an occurrence usage, and before a usage without a keyword

SysML 8.2.2.6.2 defines `EndUsagePrefix = 'end' OwnedCrossFeatureMember?` and uses it only through `UnextendedUsagePrefix`, in UsagePrefix (attribute, enumeration, binding and succession usages, and extended usages) and in ReferenceUsage, `( EndUsagePrefix | RefPrefix ) 'ref' Usage`. OccurrenceUsagePrefix (8.2.2.9.2) is `BasicUsagePrefix …`, and DefaultReferenceUsage is `RefPrefix Usage`, so neither allows `end`.

The standard libraries write `end` in exactly those places:
- `end occurrence source: Occurrence :>> Transfer::source;` (Systems Library, `Flows.sysml`, a flow definition)
- `end port source: Port :>> BinaryConnection::source;` (Systems Library, `Interfaces.sysml`, an interface definition)
- `end theCauses [*] occurrence theCause :> causes :>> source { … }` (Cause and Effect Library, `CausationConnections.sysml`), with a cross feature
- `end source: Anything;`, a usage without a keyword, in connection definitions

The ends of connection, flow and interface definitions are their participants (8.3, 8.4), and nothing in the abstract syntax limits `isEnd` to the usages that UsagePrefix covers.

**Reading:** `end`, with its optional OwnedCrossFeatureMember, may also stand for the BasicUsagePrefix of an occurrence usage (`occurrence`, `event`, `item`, `part`, `port`, and in later clauses the other occurrence usages) and of a DefaultReferenceUsage. `end x : T;` parses as a ReferenceUsage with `end`, except in an interface body, where DefaultInterfaceEnd (8.2.2.14.1) makes it a PortUsage.

### 2. A metadata usage is `defined by` its definition

MetadataUsageDeclaration (8.2.2.27) is printed `( Identification ( ':' | 'typed' 'by' ) )? ownedRelationship += OwnedFeatureTyping`, the KerML form (KerML 8.2.5.12). But `typed` is not a SysML reserved word (8.2.2.1.2): in SysML text it is a name, so `metadata m typed by M;` would read `typed` as the usage's name and then fail at `by`. Every other typing in SysML uses DEFINED_BY, `':' | 'defined' 'by'` (8.2.2.1.2).

**Reading:** `( Identification DEFINED_BY )?`. `metadata m defined by M;` and `metadata m : M;` parse; `typed by` does not.

## Also confirmed, without an ambiguity

- **The KerML keywords that SysML does not reserve are names.** `feature`, `class`, `typed` and the like are lexed as names in SysML text (8.2.2.1.2), so `feature : class;` is a usage named `feature`.
- **`variant` with a qualified name is a VariantReference** (8.2.2.6.3): `variant a::b;` refers to an existing usage. A variant that declares a new usage has a keyword or prefix: `variant part v;`, `variant ref r;`.
- **A binding or succession usage needs its ends** (8.2.2.13.2, 8.2.2.13.3). Unlike KerML's `binding` and `succession` (KerML 8.2.5.5.2, 8.2.5.5.3), `binding b;` and `succession s;` are not SysML: `bind` or `first` and both ends are required.
- **An interface body has no usage without a keyword or `end`.** InterfaceBodyItem (8.2.2.14.1) allows ReferenceUsage, which has `ref`, but not DefaultReferenceUsage or ExtendedUsage; `x : T;` and `#m x : T;` there are reported. `end x : P ref y;` is a ReferenceUsage with a cross feature, which an interface body allows. `end x : T;` is a DefaultInterfaceEnd, a port usage, in the body of an interface usage as of an interface definition, since both have an InterfaceBody.

## Consequences

- `crates/sysml-syntax` implements both readings in `grammar/sysml.rs`, citing this ADR. The tests `an_end_usage_and_its_cross_feature` and `a_metadata_usage_is_defined_by_its_definition` pin them; `binding_connectors`, `successions` and `an_interface_body_has_no_usage_without_a_keyword_or_end` (`tests/sysml_connections.rs`) pin the confirmations.
- If the OMG corrects either production, the corresponding test changes and this ADR is amended.
