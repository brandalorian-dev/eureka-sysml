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

### 3. After `then`, a target or a member

In an action body, `then` starts two things: a SourceSuccessionMember before an occurrence usage member (8.2.2.9.3), `then action a;`, and a TargetSuccession, `then a;` (8.2.2.17.8), whose ConnectorEndMember is a name, a chain or a cross multiplicity. The grammar does not say which `then b;` is, and as a SourceSuccessionMember followed by the usage `b;` it would be invalid anyway, since `b;` is not an occurrence usage.

**Reading:** in an action or state body, `then` begins a target when the token after it is neither a visibility, a prefix keyword, prefix metadata, `variant` nor the keyword of a usage; otherwise it is a SourceSuccessionMember. In a state body, the target makes an EntryTransitionMember (a TargetSuccession ending with `;`) right after an entry action or another entry transition (8.2.2.18.1), and a TargetTransitionUsage elsewhere (8.2.2.18.3).

### 4. `if` and `first` in an action body

`if` starts an IfNode (8.2.2.17.7) or a GuardedTargetSuccession, `if x then a;` (8.2.2.17.8). `first` starts an InitialNodeMember, `first start;` (8.2.2.17.1), a SuccessionAsUsage, `first a then b;` (8.2.2.13.3), or a GuardedSuccession, `first a if g then b;` (8.2.2.17.8).

**Reading:** what follows the expression or the first end decides. After `if x`, a `then` makes a GuardedTargetSuccession, and anything else an IfNode. After `first a`, `then` makes a succession, `if` a guarded succession, and `;` or `{` the initial node. A cross multiplicity or `name ::>` before the end is only in a ConnectorEnd, so it makes a succession. Likewise, after `transition`, the UsageDeclaration and `first` are there when a `first` comes before the trigger, guard, effect or `then`.

### 5. A send node's declaration has the `action` keyword

SendNode (8.2.2.17.4) is printed `OccurrenceUsagePrefix ActionUsageDeclaration? 'send' …`, where ActionUsageDeclaration is `UsageDeclaration ValuePart?`, with no `action`. Every other action node, and SendNodeDeclaration in the same clause, has ActionNodeUsageDeclaration, `'action' UsageDeclaration?`. Without the keyword, `x send y;` would be a send node named `x`, and `x` would be ambiguous with a usage without a keyword.

**Reading:** `ActionNodeUsageDeclaration? 'send'`, as for the other action nodes: `action s send x;` and `send x;`.

### 6. The target of an assignment is what comes before the first `.`

AssignmentNodeDeclaration (8.2.2.17.5) is `'assign' AssignmentTargetMember FeatureChainMember ':=' …`, where the target is `( NonFeatureChainPrimaryExpression '.' )?`. A chain `a.b.c` could be the referent alone, or the target `a` and the referent `b.c`. Clause 7.17.9 says: in `assign sim.vehicle.position := …`, "the target of the assignment below is `sim`", and "the referent feature chain is `vehicle.position`".

**Reading:** a qualified name with no `.` after it is the referent, and the target is implicit (7.17.9). Otherwise the primary expression before the first `.` is the target, and the chain after it is the referent.

### 7. A state body has action nodes

StateBodyItem (8.2.2.18.1) has BehaviorUsageMembers but no ActionNodeMember, so `action stop terminate;` would not be in a state body. The specification's own example of a terminate action in a state does exactly that (7.18.3, `state def OnOff6 { … action stop terminate; }`).

**Reading:** state bodies have the action nodes that action bodies have. Other bodies (part and other definition bodies) do not, and an action node there is reported. In a state body, `if` and `accept` also begin a TargetTransitionUsage (8.2.2.18.3); as in reading 4, what follows the guard or the AcceptParameterPart decides: an effect or `then` (or a guard, after `accept`) makes the transition, anything else the IfNode or AcceptNode.

### 8. `satisfy` without `assert`, and `not satisfy`

SatisfyRequirementUsage (8.2.2.21.2) is printed `OccurrenceUsagePrefix 'assert' ( isNegated ?= 'not' ) 'satisfy' …`: `assert` and `not` both required. Clause 7.21.4 writes `satisfy requirement braking : BrakingRequirement by vehicle1 { … }`, `satisfy vehicleMaximumMass by vehicle1;` and `not satisfy vehicleMaximumMass by vehicle2;`, and so do SimpleVehicleModel and the Systems Library (`Views.sysml`).

**Reading:** `'assert'? 'not'? 'satisfy'`. A `not` before `satisfy` at the start of a member of a calculation or case body is the satisfy requirement usage's, not a result expression.

### 9. A case body has return parameters

CaseBodyItem (8.2.2.22) is `ActionBodyItem | SubjectMember | ActorMember | ObjectiveMember`, without CalculationBodyItem's ReturnParameterMember. A case is a calculation (the Systems Library's `Case` specializes `Calculation`), and the libraries and SimpleVehicleModel declare return parameters in cases: `return verdict : VerdictKind :>> result;` (`VerificationCases.sysml`), `return part selectedVehicle :> vehicle_b;` in an analysis case.

**Reading:** a case body, of every kind of case, has the ReturnParameterMembers of a calculation body.

### 10. A framed concern has the body of a concern

FramedConcernUsage (8.2.2.21.1) ends with CalculationBody in both forms. A ConcernUsage (8.2.2.21.3) otherwise has a RequirementBody, which has the stakeholders and subject that a concern is about; a CalculationBody would not allow `frame concern vs : VehicleSafety { stakeholder se : SafetyEngineer; }`.

**Reading:** a framed concern, referenced or declared, has a RequirementBody.

### 11. `if` at the end of a calculation or case body

A calculation or case body ends with an optional ResultExpressionMember (8.2.2.19, 8.2.2.22), which can be a conditional expression, `if c ? a else b`; the same body has IfNodes, `if c { … }` (8.2.2.17.7).

**Reading:** an `if` starts a result expression when a `?` comes, outside brackets, before any `{`, `;` or `}`; otherwise it starts an IfNode, or a guarded succession as reading 4 says. The body argument of an operation in the condition, a `{` after `->` and a name, after `.?` or after `.` (KerML 8.2.5.8.2), is skipped with its contents.

## Also confirmed, without an ambiguity

- **The KerML keywords that SysML does not reserve are names.** `feature`, `class`, `typed` and the like are lexed as names in SysML text (8.2.2.1.2), so `feature : class;` is a usage named `feature`.
- **`variant` with a qualified name is a VariantReference** (8.2.2.6.3): `variant a::b;` refers to an existing usage. A variant that declares a new usage has a keyword or prefix: `variant part v;`, `variant ref r;`.
- **A binding or succession usage needs its ends** (8.2.2.13.2, 8.2.2.13.3). Unlike KerML's `binding` and `succession` (KerML 8.2.5.5.2, 8.2.5.5.3), `binding b;` and `succession s;` are not SysML: `bind` or `first` and both ends are required.
- **A transition's trigger comes before its guard.** TransitionUsage (8.2.2.18.3) is `… ( accept … )? ( if … )? ( do … )? 'then' …`, and an effect has no `;` before `then`. Two examples in 7.18.3 write `if isEnabled accept …` and `do action powerUp : PowerUp; then on;`; they are reported, and the fourth part of step 1b.1, which checks the SysML snippets, records them as invalid in `crates/sysml-corpus/snippets.json`.
- **An interface body has no usage without a keyword or `end`.** InterfaceBodyItem (8.2.2.14.1) allows ReferenceUsage, which has `ref`, but not DefaultReferenceUsage or ExtendedUsage; `x : T;` and `#m x : T;` there are reported. `end x : P ref y;` is a ReferenceUsage with a cross feature, which an interface body allows. `end x : T;` is a DefaultInterfaceEnd, a port usage, in the body of an interface usage as of an interface definition, since both have an InterfaceBody.

## Consequences

- `crates/sysml-syntax` implements these readings in `grammar/sysml.rs`, citing this ADR. The tests `an_end_usage_and_its_cross_feature` and `a_metadata_usage_is_defined_by_its_definition` pin them; `binding_connectors`, `successions` and `an_interface_body_has_no_usage_without_a_keyword_or_end` (`tests/sysml_connections.rs`) pin the confirmations; `tests/sysml_actions_states.rs` pins readings 3–7, and `tests/sysml_requirements_views.rs` readings 8–11.
- If the OMG corrects either production, the corresponding test changes and this ADR is amended.
