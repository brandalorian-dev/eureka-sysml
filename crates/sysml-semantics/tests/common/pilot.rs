// SPDX-License-Identifier: Apache-2.0
//! The elements of the OMG pilot implementation's XMI that the lowering does not build, shared by
//! the oracle tests that walk it (`tests/oracle.rs`, and `sysml-libraries`' `tests/sysml_identity.rs`,
//! which includes this file by path).

use crate::xmi;

/// The metaclass of a node, as its `xsi:type` names it.
pub fn xsi_type(n: &xmi::Node) -> &str {
    n.attr("xsi:type")
        .unwrap_or_default()
        .trim_start_matches("sysml:")
}

/// The single owned related element of a relationship, if it has one.
fn related_element(rel: &xmi::Node) -> Option<&xmi::Node> {
    let mut els = rel.children("ownedRelatedElement");
    let e = els.next()?;
    els.next().is_none().then_some(e)
}

/// Owned relationships of the oracle that the lowering does not build, and why (ADR 0027): the
/// pilot adds them, but they are implied elements, which no production of SysML 8.2.2 synthesizes
/// and step 1b.3 adds with the semantics. They are left out of the oracle's lines with their
/// subtrees, so that any other difference still fails. `owner` owns `rel`.
pub fn implied_by_pilot(owner: &xmi::Node, rel: &xmi::Node) -> Option<&'static str> {
    let e = related_element(rel)?;
    let empty = |n: &xmi::Node| n.children.iter().all(|c| c.tag != "ownedRelationship");
    match (xsi_type(rel), xsi_type(e)) {
        // The empty multiplicity of an individual definition is written by its production
        // (EmptyMultiplicityMember, SysML 8.2.2.9.1), so it is compared; the implied default is a
        // usage's or a connector end's.
        ("OwningMembership", "Multiplicity")
            if empty(e) && !xsi_type(owner).ends_with("Definition") =>
        {
            Some(
                "the pilot gives a feature the default multiplicity [1..1] that SysML 7.6.3 \
             describes (an attribute, item, part or port usage owned by a type, with no owned \
             subsetting or redefinition) and a connector end has, as an empty Multiplicity whose \
             subsetting of Base::exactlyOne is implied: an implied element, of step 1b.3",
            )
        }
        // An empty reference usage at the end of a transition usage.
        ("FeatureMembership", "ReferenceUsage")
            if xsi_type(owner) == "TransitionUsage"
                && empty(e)
                && e.attr("declaredName").is_none() =>
        {
            Some(
                "the pilot gives a transition usage a last FeatureMembership of an empty \
                 ReferenceUsage, which no production of SysML 8.2.2.18.3 synthesizes and no \
                 constraint of 8.3.18.9 implies",
            )
        }
        ("ObjectiveMembership", "RequirementUsage")
            if e.attr("declaredName").is_none()
                && e.children("ownedRelationship")
                    .all(|r| xsi_type(r) == "SubjectMembership") =>
        {
            Some(
                "the pilot gives a case without an objective an empty one, which \
                 checkRequirementUsageObjectiveRedefinition (SysML 8.3.21.9) implies to redefine \
                 the objective of the case it specializes: an implied element, of step 1b.3; \
                 objectiveRequirement is [0..1], so a case need not have one",
            )
        }
        _ => None,
    }
}
