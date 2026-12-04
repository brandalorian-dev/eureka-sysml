# ADR 0027: Readings of the SysML lowering

- Status: Accepted
- Date: 2026-12-02
- Context: step 1b.2, the lowering of SysML syntax trees to the SysML metaclasses (SysML 8.2.2, 8.3)

## Context

Each production of the SysML grammar states what it synthesizes in the abstract syntax (SysML 8.2.2.1.1, Table 28), as the KerML productions do (ADR 0018). Step 1b.2 implements these mappings in `sysml-semantics` (`lower::sysml`). Its main test is the abstract syntax the OMG pilot implementation built from the 58 SysML library files: their XMI serialization (`.sysmlx`, the oracle of ADR 0009), compared element by element as for KerML (`tests/oracle.rs`). Production tests (`tests/lower_sysml_*.rs`) cover what the libraries do not use.

The SysML metaclasses' stored attributes come from `SysML.xmi`, read with `KerML.xmi` by `sysml-model`'s build script (ADR 0017): SysML adds `isIndividual`, `isParallel`, `isVariation`, `kind` and `portionKind`.

The lowering takes the language of the file: the same syntax lowers differently in SysML (prefix metadata is a MetadataUsage, a cross feature or a connector end a ReferenceUsage).

Some productions cannot be applied as written, and in places the pilot builds what no production says. This ADR records how each case is read. Step 1b.2 is done in four parts by clause group, as step 1b.1 was; each part adds to this record. The second part (8.2.2.13–16: connections, interfaces, allocations, flows and messages) adds the message events to decision 2, and leaves the direction of a flow feature (8.2.2.16, Note 1) to step 1b.3 (see below). The third part (8.2.2.17–18: actions and states) adds the parameters of action nodes to decision 2, and decisions 12 to 14. The fourth part (8.2.2.19–26: calculations, constraints, requirements, cases, views) adds the subject of a satisfy requirement usage to decision 3.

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
2. **Parameter directions.** The usage of a SubjectMembership, ActorMembership or StakeholderMembership, the event of a MessageEventMember (8.2.2.16), and the parameters of action nodes and transitions (8.2.2.17.4–7, 8.2.2.18.3: payload, node, empty, expression and action body parameters) are parameters, with direction `in`, and the usage of a ReturnParameterMembership has `out` (KerML 8.3.4.6.4, validateParameterMembershipParameterDirection), unless a direction is written.

   No standard library file writes a message with events, so the oracle does not check the message events; SimpleVehicleModel's messages are checked only to lower without errors. The direction `in` agrees with the parameters they correspond to in the library, `Message::sourceEvent` and `targetEvent`, which the pilot serializes with direction `in` (`Flows.sysml`).
3. **The subject of a requirement or a case.** A requirement and a case (and so a concern, a viewpoint, and an analysis, verification or use case) have exactly one `subjectParameter` (8.3.21.8–9, 8.3.22.2–3: multiplicity 1), which must be the first input (validate…SubjectParameterPosition). A satisfy requirement usage writes its subject after `by` (SatisfactionSubjectMember, 8.2.2.21.2); its RequirementBody may also write a `subject` member, and then the lowering builds both, as written. Two subject parameters break `subjectParameter : Usage [1]` (8.3.21.9), which validation reports, in step 1b.3. When the text writes no subject, the lowering adds an empty one: a SubjectMembership owning a ReferenceUsage with direction `in`, as the first owned relationship, as the pilot builds it.
4. **An expose is protected and imports all.** An Expose always has protected visibility and `isImportAll` (8.3.26.2, validateExposeVisibility and validateExposeIsImportAll), which its production does not write (8.2.2.26.2).
5. **An owned annotation annotates its owner.** `annotatedElement` is stored and required, and `owningAnnotatedElement` subsets it (KerML 8.3.2.3.3). So an OwnedAnnotation in a relationship body (8.2.2.2), metadata (`@M;`) included, and a PrefixMetadataAnnotation of a dependency (8.2.2.27), have their owner as their annotatedElement. This applies to KerML as well (KerML 8.2.3.1, 8.2.5.12); the KerML libraries do not use either.
15. **A variation is abstract.** "A variation is always abstract, so the abstract keyword is not used on a variation" (SysML 7.6.7), and validateDefinitionVariationIsAbstract and validateUsageVariationIsAbstract require it (8.3.6.2, 8.3.6.4). An enumeration definition is a variation (8.3.8.2 redefines `isVariation` with the default true). The lowering sets `isAbstract` on each, which the pilot does not store (added in step 1b.3, ADR 0028).

### Productions

6. **A named argument is an input parameter.** NamedArgumentMember is written `: FeatureMembership` (KerML 8.2.5.8.3), but its feature is an input parameter bound to the argument by a FeatureValue (KerML 8.4.4.9.5), as with ArgumentMember (ADR 0018, Expressions 1). It is a ParameterMembership of a feature with direction `in`, as the pilot builds it. This applies to KerML too; the KerML libraries have no named arguments.
7. **A metadata usage is a DefinitionMember.** A MetadataUsage is an AnnotatingElement (8.2.2.4.1), so in a body it is a DefinitionElement (8.2.2.5.2), owned through an OwningMembership, as in a package. It is none of the usage elements that a FeatureMembership owns (8.2.2.6.4).
8. **The empty multiplicity of an individual definition.** OccurrenceDefinitionPrefix (8.2.2.9.1) writes its EmptyMultiplicityMember right after `individual`, and IndividualDefinition (`individual def`) after its body. The lowering puts them in those places.
9. **A source succession has one end.** SourceSuccession (8.2.2.9.3) synthesizes only its SourceEndMember: a ReferenceUsage, with `isEnd` set (KerML 8.3.3.3.3, validateEndFeatureMembershipIsEnd). Which occurrence it starts from ("the nearest occurrence lexically previous to the then", SysML 7.17.4) and the usage it leads to are found by step 1b.3, with the semantics. (Superseded in step 1b.3: the lowering also builds its second end, as the pilot does, and both are implied to reference those features; ADR 0028, decision 24.)
10. **A conjugated port typing.** ConjugatedPortTyping (8.2.2.12) stores the name as written as its `conjugatedPortDefinition`. Note 2 has it resolve to the conjugate of the port definition named: name resolution (`resolve::resolve_end`) resolves the name, then takes the ConjugatedPortDefinition that the port definition owns (Note 1). A name of anything else has no resolution.
11. **An initial node is a membership.** InitialNodeMember (8.2.2.17.1) is written `: FeatureMembership` with `memberFeature = [QualifiedName]`, but a FeatureMembership's member feature is its `ownedMemberFeature` (KerML 8.3.3.1.6), which a name does not give. The lowering builds a Membership, whose `memberElement` is stored, naming the feature.

12. **Every transition usage has its transitionLinkSource parameter.** TransitionUsage and TargetTransitionUsage (8.2.2.18.3) write an EmptyParameterMember for it, but GuardedSuccession, GuardedTargetSuccession and DefaultTargetSuccession (8.2.2.17.8), which an EntryTransitionMember also uses (8.2.2.18.1), do not. Every TransitionUsage must have an input parameter (8.3.18.9, validateTransitionUsageParameters), and 8.4.13.3 shows a GuardedSuccession with `in feature redefines Actions::TransitionAction::transitionLinkSource`. The lowering gives each one this EmptyParameterMember: right after the source it writes (FeatureChainMember), or first when it writes none, as TargetTransitionUsage does.
13. **The payload parameter of a transition declares no name.** The pilot gives it the name of the trigger's payload (`Actions.sysml`: `aState.aTransition.apayload`). 8.4.14.3 defines its effective name to be that name instead, "rather than the name of the `StateTransitionAction::payload` feature it redefines", and TransitionUsage writes it as an EmptyParameterMember. The effective name is derived, with the subsetting that checkTransitionUsagePayloadSpecialization implies, in step 1b.3.
14. **Send parameters keep their positions.** SendNode (8.2.2.17.4) writes the payload, `via` the sender and `to` the receiver; the EmptyParameterMembers of SendNode and SenderReceiverPart stand for those left out before one that is written, so the receiver of `send x to y` is the third parameter. The parse has no node for an empty parameter: the lowering places each parameter by the keyword before it.
16. **The kind of a framed concern.** FramedConcernMember (8.2.2.21.1) writes no `kind`, but `FramedConcernMembership::kind` (multiplicity 1) "must be requirement" (8.3.21.5, `validateFramedConcernMembershipConstraintKind`), as RequirementVerificationMember writes it (8.2.2.24). The lowering stores `requirement` (added in step 1b.3; ADR 0028). No library file frames a concern, so the oracle does not compare it.

### Implied elements, left to step 1b.3

The pilot builds some elements that no production synthesizes: the semantics imply them. The lowering does not build them; step 1b.3 adds them to the overlay of implied elements (ADR 0022), as step 1a.9 did for KerML. The oracle test leaves them out of the pilot's lines (`implied_by_pilot`), each with its reason:

| The pilot | Why it is implied |
|---|---|
| An empty Multiplicity on an attribute, item, part or port usage that a type owns and that has no owned subsetting or redefinition (90 in the libraries), and on every connector end without a written multiplicity | SysML 7.6.3: "a tighter default of [1..1] is implicitly declared for the usage"; the Multiplicity's Subsetting of `Base::exactlyOne` is implied, so the XMI shows it empty. A connector end has the same default. |
| The redefinitions of `startingAt` and `accessedFeature` (an unnamed ReferenceUsage owning another) in the target parameter of an assignment | checkAssignmentActionUsageStartingAtRedefinition and checkAssignmentActionUsageAccessedFeatureRedefinition (8.3.17.5) require them; the referent is written as a Membership (FeatureChainMember, 8.2.2.17.5). |
| A second end of a source succession, at the usage it leads to | SourceSuccession synthesizes only its SourceEndMember (8.2.2.9.3, decision 9); the usage it leads to is found with the semantics (7.17.4). |
| An empty objective (an ObjectiveMembership of a RequirementUsage with only its subject) in a case without one | `objectiveRequirement` is [0..1], so a case need not have one; checkRequirementUsageObjectiveRedefinition (8.3.21.9) implies it, to redefine the objective of the case it specializes. |

Also left to step 1b.3: `isNegated` (8.2.2.20, 8.2.2.21.2) chooses what an assertion specializes, `Constraints::negatedConstraintChecks` or `assertedConstraintChecks` (8.3.20.2, checkAssertConstraintUsageSpecialization); the lowering only stores it. 8.2.2.16, Note 1, the direction of a flow feature is that of the feature it redefines, relative to its flow end (`owningType.directionOf(…)`), which needs resolution (done in step 1b.3: ADR 0028, decision 15). And 8.2.2.6.2, Note 1, an end usage that may time vary must have `isConstant`. `mayTimeVary` depends on what the owning type specializes in the libraries (8.3.6.4), so it is not known when lowering. The pilot does not set it either (`Flows.sysml`, `end occurrence source`).

### Differences from the pilot

| The pilot | The lowering | Why |
|---|---|---|
| Some features of attribute definitions and usages are composite: `assert constraint` usages (`Quantities.sysml`, `MeasurementReferences.sysml`), a calculation (`Time.sysml`), `item :>> elements` (`SpatialItems.sysml`) | Not composite | 8.3.7.2 validateAttributeDefinitionFeatures and 8.3.7.3 validateAttributeUsageFeatures: "All features of an AttributeDefinition must be non-composite", and of an AttributeUsage. Composite ones would make the standard libraries invalid. |
| The succession of a transition usage is a SuccessionAsUsage | A Succession | TransitionSuccession : Succession (8.2.2.18.3), and 8.4.14.3: "a Succession whose targetFeature is the target of the TransitionUsage". |
| The payload parameter of a transition usage declares the payload's name | No declared name | Decision 13. |
| A transition usage ends with a FeatureMembership of an empty ReferenceUsage | Not built | No production of 8.2.2.18.3 synthesizes it, and no constraint of 8.3.18.9 implies it. |
| A variation, and an enumeration definition, is not abstract | Abstract | Decision 15. |

The oracle test leaves out of the pilot's lines `isComposite` for those features of attribute definitions and usages, the transition succession's metaclass, the payload parameter's name, and the last empty ReferenceUsage of a transition, and adds `isAbstract` to a variation.

## Consequences

- All 58 SysML library files lower to the pilot's abstract syntax, element by element, apart from the implied elements and the differences above.
- The number of elements of each metaclass that the SysML libraries and SimpleVehicleModel lower to is a reviewed snapshot (`tests/lower_sysml_counts.rs`), so a change to the lowering shows up as a change of counts.
- Every SysML source of the corpus, and every valid SysML snippet, lowers without errors (`tests/lower_sysml_corpus.rs`).
- The readings are tested by the production tests and by the oracle test.
