# ADR 0028: Readings of the SysML semantics

- Status: Accepted
- Date: 2026-12-03
- Context: step 1b.3, the SysML semantic and validation constraints (SysML 8.3, 8.4)

## Context

SysML gives its semantics as constraints on the abstract syntax, as KerML does (SysML 8.4.1). The specialization, redefinition, type-featuring and binding-connector constraints (`check…`, 128 in `SysML.xmi`) require relationships to the Systems Model Library or within the model; a tool may add them as implied relationships (SysML 8.4.1, Tables 31–33). The validation constraints (`validate…`, 92) restrict models further. Step 1b.3 implements both, on the machinery of steps 1a.9 and 1a.10:

- The implied specializations of SysML join the KerML ones in `implied_generals` (ADR 0020), and are filtered by the same rules (SysML 8.4.1 repeats those of KerML 8.4.2). Implied type featurings join `implied_featurings`, and implied elements the overlay (ADR 0022).
- `sysml-model` generates `SYSML_CONSTRAINTS` from `SysML.xmi`. `sysml_checks.rs` and `sysml_validate.rs` hold one function per constraint, and `checks::violations` and `validate::violations` report them with the KerML ones; each validation violation is a diagnostic (ADR 0012).
- `sysml_checks.json` and `sysml_validations.json` are the inventories, kept equal to `SysML.xmi` by their tests, as `checks.json` and `validations.json` are for KerML.
- The derived properties the constraints read are in `derived/sysml.rs`.

Step 1b.3 is done in four parts by clause group, as steps 1b.1 and 1b.2 were. The first part covers 8.4.2–8.4.8: definitions and usages, attributes, enumerations, occurrences, items, parts and ports (23 checks, 25 validations; the 26th of these clauses waits for the second part, decision 10). This ADR records how the OCL and the text are read where they are unclear, contradict each other, or leave something open; each part adds to it.

## Decisions

### Constraints whose OCL is read otherwise

1. **`checkItemUsageSubitemSpecialization` names `Items::Item::subitem`.** The library has no such feature; it declares `subitems` (`Items.sysml`), as Table 32 names it. The constraint is read with `subitems`.
2. **The multiplicity of an individual definition.** `checkOccurrenceDefinitionMultiplicitySpecialization` and 8.4.5.1 require `Base::zeroOrOne`; Table 32 lists `Base::exactlyOne`. The OCL and the clause text agree, and "the optional multiplicity thus provides for the ability to model counterfactual situations" (8.4.5.1) needs zero, so the implied subsetting is of `zeroOrOne`. The multiplicity is the empty one the grammar gives an individual definition (ADR 0027, decision 8).
3. **A variation does not specialize a variation.** `validateDefinitionVariationSpecialization` and `validateUsageVariationSpecialization` test `ownedSpecialization.specific`, but the specific of an owned specialization is the element itself, so as written they would reject every variation with a supertype. 8.4.2.3 states the rule: "it is not valid for a variation to specialize another variation". They are read with `general`.

### Implied relationships

4. **A conjugated type has no implied specializations.** KerML `validateSpecificationSpecificNotConjugated` forbids a conjugated type to own a specialization, and implied relationships are owned. The conjugated port definition of every port definition (SysML 8.4.8.1) gets none, and "still satisfies the checkPortDefinitionSpecialization constraint because its original PortDefinition does". This applies to KerML conjugated types too; the KerML libraries have none.
5. **Variants.** A variant is owned through a VariantMembership, which is not a FeatureMembership (8.4.2.3), so it has no owning type. `checkUsageVariationDefinitionSpecialization` implies a FeatureTyping by its variation definition, and `checkUsageVariationUsageSpecialization` a Subsetting of its variation usage; `checkUsageVariationUsageTypeFeaturing` gives it the featuring types of the variation usage, copied as KerML's type featurings are (ADR 0020).
6. **`mayTimeVary` is a usage's `isVariable`.** `Usage::mayTimeVary` redefines `Feature::isVariable` and is derived (8.3.6.4, 8.4.2.2), so for a usage every KerML rule that reads `isVariable` reads `mayTimeVary`: a usage that may time vary is featured by the snapshots of its owning type (KerML `checkFeatureFeatureMembershipTypeFeaturing`). Since that decides implied featurings, it is computed from the queries of resolution (`implied::may_time_vary`, on `supertypes`), not from the view, whose overlay those featurings build.
7. **An end that may time vary is constant.** 8.4.2.2: such a usage "must also have isConstant = true … even though the keyword constant is not explicitly notated". `isConstant` is read as stored or so implied (`derived::is_constant`); the lowering does not store it, since `mayTimeVary` depends on the libraries (ADR 0027).
8. **The default multiplicity.** SysML 7.6.3 declares a default of `[1..1]` for an attribute, item (not connection) or port usage owned by a definition or usage, without owned subsettings or redefinitions; the usage also declares no multiplicity. The overlay adds it as the pilot builds it: an OwningMembership of an empty Multiplicity, which subsets `Base::exactlyOne` and has the usage's featuring types (KerML `checkMultiplicityTypeFeaturing`). "Owned by" is read as owned through a FeatureMembership, so a variant, which the pilot does not give one either, has none. On the libraries this gives the pilot's empty multiplicities of such usages (ADR 0027), except `MeasurementReferences::Rotation::angle`, which the pilot gives one although it redefines `angularMeasure`. The default of a connector end comes with the connections, in the second part.

### Validations of implied relationships

9. **Uniqueness conformance of the libraries' implied subsettings.** `checkPortUsageOwnedPortSpecialization` requires `Interfaces::Interface::participant`, a `nonunique` port usage of an interface definition, to subset `Parts::Part::ownedPorts`, which is unique, and KerML `validateSubsettingUniquenessConformance` then rejects that subsetting. The standard libraries are taken as conformant, so the validation skips the implied subsettings of a library element (`isLibraryElement`). A model's own nonunique usage is still checked against the unique library feature its implied subsetting names, as the OCL requires: `part def P { port q[*] nonunique; }` is rejected, since `q` subsets `Parts::Part::ownedPorts`.

### Constraints that wait for a later part

10. **`validateEventOccurrenceUsageReference` waits for the flows.** An event occurrence usage often references an end of a message, as SimpleVehicleModel's `event sendSensedSpeed.source;` does. `source` is an occurrence usage (`Flows::messages::source`) only once a flow usage specializes `Flows::messages` (`checkFlowUsageSpecialization`, 8.4.12). Before that, `source` resolves to the KerML feature `Transfers::transfers::source`, and the validation would reject the spec's own example. It is done in the second part, with a test on that pattern.

## Consequences

- The first part's 23 checks and 25 validations are done, each with its test (`tests/sysml_checks.rs`, `tests/sysml_validate.rs`); the default multiplicity, `mayTimeVary` and the constancy of ends have theirs in `tests/sysml_semantics.rs`.
- The implied specializations resolve the names of the SysML libraries that need them, such as `subitems` and `subparts`. The remaining diagnostics of the SysML libraries come from the constraints of the later parts.
- A usage of an occurrence that may time vary is featured by a constructed snapshots feature, which adds implied elements to every such usage.
