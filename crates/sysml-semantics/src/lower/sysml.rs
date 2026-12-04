// SPDX-License-Identifier: Apache-2.0
//! The lowering of SysML trees (step 1b.2): the mapping each production of SysML 8.2.2 states in
//! its abstract syntax synthesis notation (SysML 8.2.2.1.1, Table 28), onto the SysML metaclasses
//! of SysML 8.3. KerML elements a SysML file shares (packages, annotations, imports, expressions)
//! are lowered as in KerML; ADR 0027 records the readings.

use super::{child, has, tokens, Context, Lowerer};
use sysml_model::{Attr, ElementIx, Endpoint, Metaclass as M, Value};
use sysml_syntax::{SyntaxKind as K, SyntaxNode};

/// The metaclass of a SysML definition or usage node (SysML 8.2.2.7–8.2.2.27).
pub(super) fn metaclass(kind: K) -> Option<M> {
    Some(match kind {
        K::AttributeDefinition => M::AttributeDefinition,
        K::AttributeUsage => M::AttributeUsage,
        K::EnumerationDefinition => M::EnumerationDefinition,
        K::EnumerationUsage => M::EnumerationUsage,
        K::OccurrenceDefinition => M::OccurrenceDefinition,
        K::OccurrenceUsage => M::OccurrenceUsage,
        K::EventOccurrenceUsage => M::EventOccurrenceUsage,
        K::ItemDefinition => M::ItemDefinition,
        K::ItemUsage => M::ItemUsage,
        K::PartDefinition => M::PartDefinition,
        K::PartUsage => M::PartUsage,
        K::PortDefinition => M::PortDefinition,
        K::PortUsage => M::PortUsage,
        K::ConnectionDefinition => M::ConnectionDefinition,
        K::ConnectionUsage => M::ConnectionUsage,
        K::BindingConnectorAsUsage => M::BindingConnectorAsUsage,
        K::SuccessionAsUsage => M::SuccessionAsUsage,
        K::InterfaceDefinition => M::InterfaceDefinition,
        K::InterfaceUsage => M::InterfaceUsage,
        K::AllocationDefinition => M::AllocationDefinition,
        K::AllocationUsage => M::AllocationUsage,
        K::FlowDefinition => M::FlowDefinition,
        K::FlowUsage => M::FlowUsage,
        K::SuccessionFlowUsage => M::SuccessionFlowUsage,
        K::ActionDefinition => M::ActionDefinition,
        K::ActionUsage => M::ActionUsage,
        K::PerformActionUsage => M::PerformActionUsage,
        K::MergeNode => M::MergeNode,
        K::DecisionNode => M::DecisionNode,
        K::JoinNode => M::JoinNode,
        K::ForkNode => M::ForkNode,
        K::AcceptActionUsage => M::AcceptActionUsage,
        K::SendActionUsage => M::SendActionUsage,
        K::AssignmentActionUsage => M::AssignmentActionUsage,
        K::TerminateActionUsage => M::TerminateActionUsage,
        K::IfActionUsage => M::IfActionUsage,
        K::WhileLoopActionUsage => M::WhileLoopActionUsage,
        K::ForLoopActionUsage => M::ForLoopActionUsage,
        K::StateDefinition => M::StateDefinition,
        K::StateUsage => M::StateUsage,
        K::ExhibitStateUsage => M::ExhibitStateUsage,
        K::TransitionUsage => M::TransitionUsage,
        K::CalculationDefinition => M::CalculationDefinition,
        K::CalculationUsage => M::CalculationUsage,
        K::ConstraintDefinition => M::ConstraintDefinition,
        K::ConstraintUsage => M::ConstraintUsage,
        K::AssertConstraintUsage => M::AssertConstraintUsage,
        K::RequirementDefinition => M::RequirementDefinition,
        K::RequirementUsage => M::RequirementUsage,
        K::SatisfyRequirementUsage => M::SatisfyRequirementUsage,
        K::ConcernDefinition => M::ConcernDefinition,
        K::ConcernUsage => M::ConcernUsage,
        K::CaseDefinition => M::CaseDefinition,
        K::CaseUsage => M::CaseUsage,
        K::AnalysisCaseDefinition => M::AnalysisCaseDefinition,
        K::AnalysisCaseUsage => M::AnalysisCaseUsage,
        K::VerificationCaseDefinition => M::VerificationCaseDefinition,
        K::VerificationCaseUsage => M::VerificationCaseUsage,
        K::UseCaseDefinition => M::UseCaseDefinition,
        K::UseCaseUsage => M::UseCaseUsage,
        K::IncludeUseCaseUsage => M::IncludeUseCaseUsage,
        K::ViewDefinition => M::ViewDefinition,
        K::ViewUsage => M::ViewUsage,
        K::ViewpointDefinition => M::ViewpointDefinition,
        K::ViewpointUsage => M::ViewpointUsage,
        K::RenderingDefinition => M::RenderingDefinition,
        K::RenderingUsage => M::RenderingUsage,
        K::ReferenceUsage => M::ReferenceUsage,
        K::MetadataDefinition => M::MetadataDefinition,
        K::MetadataUsage => M::MetadataUsage,
        K::Definition => M::Definition,
        K::Usage => M::Usage,
        _ => return None,
    })
}

/// Whether a node is a member that the SysML lowering owns: a definition or usage, or one of the
/// SysML members that are not elements (a source succession, an initial node, an expose).
pub(super) fn is_member(kind: K) -> bool {
    metaclass(kind).is_some()
        || matches!(kind, K::SourceSuccession | K::InitialNodeMember | K::Expose)
}

/// Whether a metaclass is a Definition (SysML 8.3.6.2).
fn is_definition(m: M) -> bool {
    m.specializes(M::Definition)
}

/// The members of the body of an element of this metaclass, which decides their memberships.
fn body_context(m: M) -> Context {
    if m == M::EnumerationDefinition {
        Context::Enumeration
    } else if m.specializes(M::Function)
        || m.specializes(M::Expression)
        || m.specializes(M::CaseDefinition)
        || m.specializes(M::CaseUsage)
    {
        // CalculationBody (SysML 8.2.2.19) and CaseBody (SysML 8.2.2.22) end in a result
        // expression; constraints and requirements are predicates and boolean expressions.
        Context::Function
    } else {
        Context::Type
    }
}

/// Whether elements of this metaclass have a subjectParameter of multiplicity 1: requirements
/// (and so concerns and viewpoints) and cases (SysML 8.3.21, 8.3.22).
fn has_subject_parameter(m: M) -> bool {
    [
        M::RequirementDefinition,
        M::RequirementUsage,
        M::CaseDefinition,
        M::CaseUsage,
    ]
    .into_iter()
    .any(|g| m.specializes(g))
}

/// Whether a requirement or case writes its subject: a SubjectMember in its body, or the
/// SatisfactionSubjectMember after `by` of a satisfy (SysML 8.2.2.21.1, 8.2.2.21.2).
fn writes_subject(n: &SyntaxNode) -> bool {
    has(n, K::ByKw)
        || child(n, K::Body).is_some_and(|b| {
            b.children().any(|c| {
                tokens(&c)
                    .map(|t| t.kind())
                    .find(|k| !matches!(k, K::PublicKw | K::PrivateKw | K::ProtectedKw))
                    == Some(K::SubjectKw)
            })
        })
}

/// Whether a usage of this metaclass may be composite: "the concept of composition only applies to
/// occurrences" (SysML 7.6.1, Note), so an attribute, reference, binding or succession usage never
/// is (8.3.7.3 validateAttributeUsageIsReference, 8.3.6.3 validateReferenceUsageIsReference); and
/// an event occurrence usage, which covers perform, exhibit and include (8.4.13.11), must be
/// referential (8.3.9.2, validateEventOccurrenceUsageIsReference).
fn may_be_composite(m: M) -> bool {
    m.specializes(M::OccurrenceUsage) && !m.specializes(M::EventOccurrenceUsage)
}

impl Lowerer<'_> {
    /// A SysML element in the body of the relationship `owner`. RelationshipBody holds only
    /// OwnedAnnotations (SysML 8.2.2.2), so metadata is an Annotation whose annotatedElement is
    /// its owningAnnotatedElement, the relationship (KerML 8.3.2.3.3; ADR 0027, 5).
    pub(super) fn sysml_relationship_owned_element(&mut self, owner: ElementIx, n: &SyntaxNode) {
        let Some(m) = metaclass(n.kind()) else {
            return;
        };
        let rel = if m == M::MetadataUsage {
            let a = self.rel(owner, M::Annotation, n);
            self.g.add_target(a, Endpoint::Element(owner));
            a
        } else {
            owner
        };
        let e = self.related(rel, m, n);
        self.sysml_element(e, n, M::Annotation);
    }

    /// A SysML member of `owner`'s body: its membership, and the element it owns.
    pub(super) fn sysml_member(&mut self, owner: ElementIx, n: &SyntaxNode, ctx: Context) {
        let kind = n.kind();
        match kind {
            K::SourceSuccession => self.source_succession(owner, n),
            K::InitialNodeMember => {
                // InitialNodeMember : FeatureMembership = MemberPrefix 'first'
                // memberFeature = [QualifiedName] RelationshipBody (SysML 8.2.2.17.1). A
                // FeatureMembership's memberFeature is its owned member feature (KerML 8.3.3.1.6),
                // which a name cannot give: a Membership, whose memberElement is stored (ADR 0027).
                let r = self.rel(owner, M::Membership, n);
                self.visibility(r, n);
                if let Some(end) = self.reference_in(r, n) {
                    self.g.add_target(r, end);
                }
                self.relationship_body(r, n);
            }
            K::Expose => self.import_like(owner, n, true),
            _ => {
                let Some(m) = metaclass(kind) else {
                    return;
                };
                let (membership, member_kind) = membership(n, m, ctx);
                let r = self.rel(owner, membership, n);
                self.visibility(r, n);
                if let Some(k) = member_kind {
                    self.g.set(r, Attr::Kind, Value::Enumeration(k));
                }
                let e = self.related(r, m, n);
                self.sysml_element(e, n, membership);
            }
        }
    }

    /// A definition or usage: its declaration and body, then the values its production sets
    /// without parsing.
    pub(super) fn sysml_element(&mut self, e: ElementIx, n: &SyntaxNode, membership: M) {
        let m = self.g.metaclass(e);
        if has_subject_parameter(m) && !writes_subject(n) {
            // A requirement or case has exactly one subjectParameter, its first input (SysML
            // 8.3.21.8–9 and 8.3.22.2–3, `subjectParameter : Usage [1]`, and
            // validate…SubjectParameterPosition): when the text writes none, an empty one, as the
            // pilot builds it, first (ADR 0027).
            let r = self.rel(e, M::SubjectMembership, n);
            let subject = self.related(r, M::ReferenceUsage, n);
            self.g
                .set(subject, Attr::Direction, Value::Enumeration("in"));
        }
        self.declaration(e, n, body_context(m));
        if membership.specializes(M::ParameterMembership)
            && self.g.values(e, Attr::Direction).next().is_none()
        {
            // The parameter of a ParameterMembership has direction `in`, and of a
            // ReturnParameterMembership `out` (KerML 8.3.4.6.4, 8.3.4.7.8,
            // validateParameterMembershipParameterDirection): a subject, actor or stakeholder
            // (SysML 8.3.21), or a `return` usage.
            let d = if membership == M::ReturnParameterMembership {
                "out"
            } else {
                "in"
            };
            self.g.set(e, Attr::Direction, Value::Enumeration(d));
        }
        // `isReference ?= 'ref'` (BasicUsagePrefix, SysML 8.2.2.6.2), and isReference = not
        // isComposite (SysML 8.3.6.4, deriveUsageIsReference): a usage in a type is composite
        // unless it is written `ref` or must be referential. A usage that is directed, an end, or
        // has no featuring type must be referential (SysML 8.3.6.4, validateUsageIsReferential):
        // a usage has an owning type only through a FeatureMembership, so a usage in a package or
        // a variant has none (KerML 8.3.3.3.4, owningType).
        let directed = self.g.values(e, Attr::Direction).next().is_some();
        if may_be_composite(m)
            && membership.specializes(M::FeatureMembership)
            && !directed
            && !has(n, K::RefKw)
            && !has(n, K::EndKw)
            && self.owner_allows_composite(e, m)
        {
            self.set_bool(e, Attr::IsComposite, true);
        }
        if has(n, K::MessageKw) {
            // Message : FlowUsage = … { isAbstract = true } (SysML 8.2.2.16).
            self.set_bool(e, Attr::IsAbstract, true);
        }
        if self.g.flag(e, Attr::IsVariation) {
            // "A variation is always abstract, so the abstract keyword is not used on a
            // variation" (SysML 7.6.7; 8.3.6.2 and 8.3.6.4 validate…VariationIsAbstract), and an
            // enumeration definition is a variation (8.3.8.2, `isVariation` redefined true;
            // ADR 0027, decision 15).
            self.set_bool(e, Attr::IsAbstract, true);
        }
        if m == M::PortDefinition {
            self.conjugated_port_definition(e, n);
        }
        if n.kind() == K::OccurrenceDefinition
            && has(n, K::IndividualKw)
            && !has(n, K::OccurrenceKw)
        {
            // IndividualDefinition (SysML 8.2.2.9.1): `… 'def' Definition ownedRelationship +=
            // EmptyMultiplicityMember`, after its body.
            self.empty_multiplicity(e, n);
        }
    }

    /// EmptyMultiplicityMember : OwningMembership = ownedRelatedElement += EmptyMultiplicity, an
    /// empty Multiplicity (SysML 8.2.2.9.1).
    pub(super) fn empty_multiplicity(&mut self, e: ElementIx, n: &SyntaxNode) {
        let r = self.rel(e, M::OwningMembership, n);
        self.related(r, M::Multiplicity, n);
    }

    /// Whether the owning type of a usage of metaclass `m` lets it be composite: no feature of an
    /// attribute definition or usage is (SysML 8.3.7.2 validateAttributeDefinitionFeatures, 8.3.7.3
    /// validateAttributeUsageFeatures); only a port usage of a port definition or usage is
    /// (8.3.12.5 validatePortDefinitionOwnedUsagesNotComposite, 8.3.12.6
    /// validatePortUsageNestedUsagesNotComposite); and a port usage is only there (8.3.12.6,
    /// validatePortUsageIsReference).
    fn owner_allows_composite(&self, e: ElementIx, m: M) -> bool {
        let Some(owner) = self.g.owner(e).map(|o| self.g.metaclass(o)) else {
            return false;
        };
        let in_port = owner.specializes(M::PortDefinition) || owner.specializes(M::PortUsage);
        !(owner.specializes(M::AttributeDefinition) || owner.specializes(M::AttributeUsage))
            && in_port == (m == M::PortUsage)
    }

    /// ConjugatedPortDefinitionMember (SysML 8.2.2.12, Note 1): every PortDefinition owns a
    /// ConjugatedPortDefinition, whose PortConjugation has the PortDefinition as its
    /// originalPortDefinition.
    fn conjugated_port_definition(&mut self, port: ElementIx, n: &SyntaxNode) {
        let r = self.rel(port, M::OwningMembership, n);
        let conjugated = self.related(r, M::ConjugatedPortDefinition, n);
        let c = self.rel(conjugated, M::PortConjugation, n);
        self.g.add_source(c, Endpoint::Element(conjugated));
        self.g.add_target(c, Endpoint::Element(port));
    }

    /// SourceSuccessionMember : FeatureMembership = 'then' ownedRelatedElement += SourceSuccession
    /// (SysML 8.2.2.9.3): a SuccessionAsUsage whose SourceEndMember owns an empty ReferenceUsage,
    /// and a second empty end for the usage it leads to, as the pilot builds it: a succession
    /// relates two features (7.17.4), and the end is then implied to reference that usage like
    /// any other end (ADR 0028).
    fn source_succession(&mut self, owner: ElementIx, n: &SyntaxNode) {
        let r = self.rel(owner, M::FeatureMembership, n);
        let s = self.related(r, M::SuccessionAsUsage, n);
        // SourceEnd's OwnedMultiplicity is never written: the member is `then` alone.
        self.empty_end(s, n);
        self.empty_end(s, n);
    }
}

/// The membership of a SysML member, and the `kind` it sets, from the keyword that starts it
/// after its visibility (SysML 8.2.2.6.1, 8.2.2.18.1, 8.2.2.19, 8.2.2.21, 8.2.2.22, 8.2.2.24,
/// 8.2.2.26.1).
fn membership(n: &SyntaxNode, m: M, ctx: Context) -> (M, Option<&'static str>) {
    let first = tokens(n)
        .map(|t| t.kind())
        .find(|k| !matches!(k, K::PublicKw | K::PrivateKw | K::ProtectedKw));
    match first {
        // VariantUsageMember : VariantMembership (SysML 8.2.2.6.1)
        Some(K::VariantKw) => return (M::VariantMembership, None),
        // ReturnParameterMember : ReturnParameterMembership (SysML 8.2.2.19)
        Some(K::ReturnKw) => return (M::ReturnParameterMembership, None),
        // SubjectMember : SubjectMembership (SysML 8.2.2.21.1)
        Some(K::SubjectKw) => return (M::SubjectMembership, None),
        // ActorMember, StakeholderMember (SysML 8.2.2.21.1)
        Some(K::ActorKw) => return (M::ActorMembership, None),
        Some(K::StakeholderKw) => return (M::StakeholderMembership, None),
        // RequirementConstraintMember with RequirementKind (SysML 8.2.2.21.1)
        Some(K::AssumeKw) => return (M::RequirementConstraintMembership, Some("assumption")),
        Some(K::RequireKw) => return (M::RequirementConstraintMembership, Some("requirement")),
        // FramedConcernMember (SysML 8.2.2.21.1), whose `kind` (multiplicity 1) "must be
        // requirement" (8.3.21.5), though the production does not write it
        Some(K::FrameKw) => return (M::FramedConcernMembership, Some("requirement")),
        // RequirementVerificationMember: `'verify' { kind = 'requirement' }` (SysML 8.2.2.24)
        Some(K::VerifyKw) => return (M::RequirementVerificationMembership, Some("requirement")),
        // ObjectiveMember (SysML 8.2.2.22)
        Some(K::ObjectiveKw) => return (M::ObjectiveMembership, None),
        // ViewRenderingMember (SysML 8.2.2.26.1)
        Some(K::RenderKw) => return (M::ViewRenderingMembership, None),
        // EntryActionMember, DoActionMember, ExitActionMember : StateSubactionMembership
        // (SysML 8.2.2.18.1)
        Some(K::EntryKw) => return (M::StateSubactionMembership, Some("entry")),
        Some(K::DoKw) => return (M::StateSubactionMembership, Some("do")),
        Some(K::ExitKw) => return (M::StateSubactionMembership, Some("exit")),
        _ => {}
    }
    if ctx == Context::Enumeration && m == M::EnumerationUsage {
        // EnumerationUsageMember : VariantMembership (SysML 8.2.2.8)
        return (M::VariantMembership, None);
    }
    if ctx == Context::Namespace || is_definition(m) || m == M::MetadataUsage {
        // PackageMember, DefinitionMember : OwningMembership (SysML 8.2.2.5.1, 8.2.2.6.1); a
        // MetadataUsage is an AnnotatingElement, so a DefinitionElement (8.2.2.5.2).
        (M::OwningMembership, None)
    } else {
        // NonOccurrenceUsageMember, OccurrenceUsageMember : FeatureMembership (SysML 8.2.2.6.1)
        (M::FeatureMembership, None)
    }
}
