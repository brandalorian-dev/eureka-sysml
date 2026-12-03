# ADR 0027: Readings of the SysML lowering

- Status: Accepted
- Date: 2026-12-02
- Context: step 1b.2, the lowering of SysML syntax trees to the SysML metaclasses (SysML 8.2.2, 8.3)

## Context

Each production of the SysML grammar states what it synthesizes in the abstract syntax (SysML 8.2.2.1.1, Table 28), as the KerML productions do (ADR 0018). Step 1b.2 implements these mappings in `sysml-semantics` (`lower::sysml`). Its main test is the abstract syntax the OMG pilot implementation built from the 58 SysML library files: their XMI serialization (`.sysmlx`, the oracle of ADR 0009), compared element by element as for KerML (`tests/oracle.rs`). Production tests (`tests/lower_sysml_*.rs`) cover what the libraries do not use.

The SysML metaclasses' stored attributes come from `SysML.xmi`, read with `KerML.xmi` by `sysml-model`'s build script (ADR 0017): SysML adds `isIndividual`, `isParallel`, `isVariation`, `kind` and `portionKind`.

The lowering takes the language of the file: the same syntax lowers differently in SysML (prefix metadata is a MetadataUsage, a cross feature or a connector end a ReferenceUsage).

Some productions cannot be applied as written, and in places the pilot builds what no production says. This ADR records how each case is read. Step 1b.2 is done in four parts by clause group, as step 1b.1 was; each part adds to this record. The second part (8.2.2.13–16: connections, interfaces, allocations, flows and messages) adds the message events to decision 2, and leaves the direction of a flow feature (8.2.2.16, Note 1) to step 1b.3 (see below). Library files that need a later part are listed, with that part, in the oracle test (`PENDING`).

## Decisions

### Values the constraints fix

As in KerML (ADR 0018), the lowering sets the stored values that a validation constraint requires.

1. **`isComposite`.** BasicUsagePrefix writes `isReference ?= 'ref'` (8.2.2.6.2), but `isReference` is derived: `isReference = not isComposite` (8.3.6.4, deriveUsageIsReference). So a usage is composite unless it is written `ref`, or the spec makes it referential:
   - "the concept of composition only applies to occurrences" (SysML 7.6.1, Note): an attribute, enumeration, reference, binding or succession usage, or an extended usage, is not an occurrence usage, and is referential (as 8.3.7.3 validateAttributeUsageIsReference and 8.3.6.3 validateReferenceUsageIsReference require for two of them);
   - an event occurrence usage, which covers perform, exhibit and include (8.4.13.11), must be referential (8.3.9.2, validateEventOccurrenceUsageIsReference);
   - a usage that is directed, an end, or has no featuring type (8.3.6.4, validateUsageIsReferential). A usage has an owning type only through a FeatureMembership (KerML 8.3.3.3.4), so a usage in a package, or a variant, is referential. An end also may not be composite (KerML 8.3.3.3.4, validateFeatureEndNotDerivedAbstractCompositeOrPortion);
   - no feature of an attribute definition or usage (8.3.7.2 validateAttributeDefinitionFeatures, 8.3.7.3 validateAttributeUsageFeatures);
   - a port usage is composite only in a port definition or usage, and nothing else there is (8.3.12.5 validatePortDefinitionOwnedUsagesNotComposite, 8.3.12.6 validatePortUsageIsReference and validatePortUsageNestedUsagesNotComposite).

   A definition is never composite.
2. **Parameter directions.** The usage of a SubjectMembership, ActorMembership or StakeholderMembership, and the event of a MessageEventMember (8.2.2.16), is a parameter, with direction `in`, and the usage of a ReturnParameterMembership has `out` (KerML 8.3.4.6.4, validateParameterMembershipParameterDirection), unless a direction is written.

   No standard library file writes a message with events, so the oracle does not check the message events; SimpleVehicleModel's messages are checked only to lower without errors. The direction `in` agrees with the parameters they correspond to in the library, `Message::sourceEvent` and `targetEvent`, which the pilot serializes with direction `in` (`Flows.sysml`).
3. **The subject of a requirement or a case.** A requirement and a case (and so a concern, a viewpoint, and an analysis, verification or use case) have exactly one `subjectParameter` (8.3.21.8–9, 8.3.22.2–3: multiplicity 1), which must be the first input (validate…SubjectParameterPosition). When the text writes no `subject` member, the lowering adds an empty one: a SubjectMembership owning a ReferenceUsage with direction `in`, as the first owned relationship, as the pilot builds it.
4. **An expose is protected and imports all.** An Expose always has protected visibility and `isImportAll` (8.3.26.2, validateExposeVisibility and validateExposeIsImportAll), which its production does not write (8.2.2.26.2).
5. **An owned annotation annotates its owner.** `annotatedElement` is stored and required, and `owningAnnotatedElement` subsets it (KerML 8.3.2.3.3). So an OwnedAnnotation in a relationship body (8.2.2.2), metadata (`@M;`) included, and a PrefixMetadataAnnotation of a dependency (8.2.2.27), have their owner as their annotatedElement. This applies to KerML as well (KerML 8.2.3.1, 8.2.5.12); the KerML libraries do not use either.

### Productions

6. **A named argument is an input parameter.** NamedArgumentMember is written `: FeatureMembership` (KerML 8.2.5.8.3), but its feature is an input parameter bound to the argument by a FeatureValue (KerML 8.4.4.9.5), as with ArgumentMember (ADR 0018, Expressions 1). It is a ParameterMembership of a feature with direction `in`, as the pilot builds it. This applies to KerML too; the KerML libraries have no named arguments.
7. **A metadata usage is a DefinitionMember.** A MetadataUsage is an AnnotatingElement (8.2.2.4.1), so in a body it is a DefinitionElement (8.2.2.5.2), owned through an OwningMembership, as in a package. It is none of the usage elements that a FeatureMembership owns (8.2.2.6.4).
8. **The empty multiplicity of an individual definition.** OccurrenceDefinitionPrefix (8.2.2.9.1) writes its EmptyMultiplicityMember right after `individual`, and IndividualDefinition (`individual def`) after its body. The lowering puts them in those places.
9. **A source succession has one end.** SourceSuccession (8.2.2.9.3) synthesizes only its SourceEndMember: a ReferenceUsage, with `isEnd` set (KerML 8.3.3.3.3, validateEndFeatureMembershipIsEnd). Which occurrence it starts from ("the nearest occurrence lexically previous to the then", SysML 7.17.4) and the usage it leads to are found by step 1b.3, with the semantics.
10. **A conjugated port typing.** ConjugatedPortTyping (8.2.2.12) stores the name as written as its `conjugatedPortDefinition`. Note 2 has it resolve to the conjugate of the port definition named: name resolution (`resolve::resolve_end`) resolves the name, then takes the ConjugatedPortDefinition that the port definition owns (Note 1). A name of anything else has no resolution.
11. **An initial node is a membership.** InitialNodeMember (8.2.2.17.1) is written `: FeatureMembership` with `memberFeature = [QualifiedName]`, but a FeatureMembership's member feature is its `ownedMemberFeature` (KerML 8.3.3.1.6), which a name does not give. The lowering builds a Membership, whose `memberElement` is stored, naming the feature.

### Implied elements, left to step 1b.3

The pilot builds some elements that no production synthesizes: the semantics imply them. The lowering does not build them; step 1b.3 adds them to the overlay of implied elements (ADR 0022), as step 1a.9 did for KerML. The oracle test leaves them out of the pilot's lines (`implied_by_pilot`), each with its reason:

| The pilot | Why it is implied |
|---|---|
| An empty Multiplicity on an attribute, item, part or port usage that a type owns and that has no owned subsetting or redefinition (90 in the libraries), and on every connector end without a written multiplicity | SysML 7.6.3: "a tighter default of [1..1] is implicitly declared for the usage"; the Multiplicity's Subsetting of `Base::exactlyOne` is implied, so the XMI shows it empty. A connector end has the same default. |
| An empty objective (an ObjectiveMembership of a RequirementUsage with only its subject) in a case without one | `objectiveRequirement` is [0..1], so a case need not have one; checkRequirementUsageObjectiveRedefinition (8.3.21.9) implies it, to redefine the objective of the case it specializes. |

Also left to step 1b.3: 8.2.2.16, Note 1, the direction of a flow feature is that of the feature it redefines, relative to its flow end (`owningType.directionOf(…)`), which needs resolution. And 8.2.2.6.2, Note 1, an end usage that may time vary must have `isConstant`. `mayTimeVary` depends on what the owning type specializes in the libraries (8.3.6.4), so it is not known when lowering. The pilot does not set it either (`Flows.sysml`, `end occurrence source`).

### Differences from the pilot

| The pilot | The lowering | Why |
|---|---|---|
| Some features of attribute definitions and usages are composite: `assert constraint` usages (`Quantities.sysml`, `MeasurementReferences.sysml`), a calculation (`Time.sysml`), `item :>> elements` (`SpatialItems.sysml`) | Not composite | 8.3.7.2 validateAttributeDefinitionFeatures and 8.3.7.3 validateAttributeUsageFeatures: "All features of an AttributeDefinition must be non-composite", and of an AttributeUsage. Composite ones would make the standard libraries invalid. |

The oracle test leaves `isComposite` out of the pilot's lines for those features.

## Consequences

- 56 of the 58 SysML library files lower to the pilot's abstract syntax, element by element, apart from the implied elements and the difference above. The other two (`Actions.sysml` and `Views.sysml`) wait on later parts of the step.
- Every SysML source of the corpus, and every valid SysML snippet, lowers without errors (`tests/lower_sysml_corpus.rs`).
- The readings are tested by the production tests and by the oracle test.
