// SPDX-License-Identifier: Apache-2.0
//! The SysML half of the canonical printer (SysML 8.2.2, step 1b.5, ADR 0030): definitions and
//! usages, the memberships their bodies have, and the declarations of connections, flows, action
//! nodes and transitions. Packages, annotations, imports and expressions are written as in KerML.
//!
//! The text is chosen so that the lowering (`sysml_semantics::lower`, ADR 0027) gives the same
//! elements back: the parts the lowering adds without text (a requirement's empty subject, the
//! conjugate of a port definition, the empty multiplicity of an individual definition, the empty
//! parameters of action nodes and transitions) are left out, and a keyword is written where the
//! lowering would otherwise imply a value the model does not have (`ref` where a usage would be
//! composite).

use super::{block, indent, words, Ctx, Lines, Printer};
use sysml_model::{Attr, ElementIx, Metaclass as M, Value};

/// The keyword of a definition before `def` (SysML 8.2.2.7–8.2.2.27).
fn definition_keyword(m: M) -> &'static str {
    match m {
        M::AttributeDefinition => "attribute",
        M::EnumerationDefinition => "enum",
        M::OccurrenceDefinition => "occurrence",
        M::ItemDefinition => "item",
        M::PartDefinition => "part",
        M::PortDefinition => "port",
        M::ConnectionDefinition => "connection",
        M::InterfaceDefinition => "interface",
        M::AllocationDefinition => "allocation",
        M::FlowDefinition => "flow",
        M::ActionDefinition => "action",
        M::StateDefinition => "state",
        M::CalculationDefinition => "calc",
        M::ConstraintDefinition => "constraint",
        M::RequirementDefinition => "requirement",
        M::ConcernDefinition => "concern",
        M::CaseDefinition => "case",
        M::AnalysisCaseDefinition => "analysis",
        M::VerificationCaseDefinition => "verification",
        M::UseCaseDefinition => "use case",
        M::ViewDefinition => "view",
        M::ViewpointDefinition => "viewpoint",
        M::RenderingDefinition => "rendering",
        M::MetadataDefinition => "metadata",
        // Definition (SysML 8.2.2.6.1): only its prefix metadata, the extension keywords
        _ => "",
    }
}

/// The keyword of a usage that is declared with one (SysML 8.2.2.7–8.2.2.27).
fn usage_keyword(m: M) -> &'static str {
    match m {
        M::AttributeUsage => "attribute",
        M::EnumerationUsage => "enum",
        M::OccurrenceUsage => "occurrence",
        M::ItemUsage => "item",
        M::PartUsage => "part",
        M::PortUsage => "port",
        M::ConnectionUsage => "connection",
        M::BindingConnectorAsUsage => "binding",
        M::SuccessionAsUsage => "succession",
        M::InterfaceUsage => "interface",
        M::AllocationUsage => "allocation",
        M::FlowUsage => "flow",
        M::SuccessionFlowUsage => "succession flow",
        M::ActionUsage => "action",
        M::MergeNode => "merge",
        M::DecisionNode => "decide",
        M::JoinNode => "join",
        M::ForkNode => "fork",
        M::StateUsage => "state",
        M::CalculationUsage => "calc",
        M::ConstraintUsage => "constraint",
        M::RequirementUsage => "requirement",
        M::ConcernUsage => "concern",
        M::CaseUsage => "case",
        M::AnalysisCaseUsage => "analysis",
        M::VerificationCaseUsage => "verification",
        M::UseCaseUsage => "use case",
        M::ViewUsage => "view",
        M::ViewpointUsage => "viewpoint",
        M::RenderingUsage => "rendering",
        // ReferenceUsage and Usage, which have no keyword (SysML 8.2.2.6.3, 8.2.2.27)
        _ => "",
    }
}

/// Whether elements of this metaclass have a subject parameter, which the lowering builds empty
/// and first when the text writes none: requirements (concerns and viewpoints too) and cases
/// (SysML 8.3.21, 8.3.22; ADR 0027).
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

/// Whether a usage of this metaclass may be composite: an occurrence usage other than an event
/// occurrence usage (SysML 7.6.1, 8.3.9.2), as the lowering reads it.
fn may_be_composite(m: M) -> bool {
    m.specializes(M::OccurrenceUsage) && !m.specializes(M::EventOccurrenceUsage)
}

/// The body context of a definition or usage of this metaclass: an enumeration's, or a
/// calculation's, constraint's, requirement's or case's, which ends in a result expression
/// (SysML 8.2.2.8, 8.2.2.19–8.2.2.22).
fn body_ctx(m: M) -> Ctx {
    if m == M::EnumerationDefinition {
        Ctx::Enumeration
    } else if m.specializes(M::Function)
        || m.specializes(M::Expression)
        || m.specializes(M::CaseDefinition)
        || m.specializes(M::CaseUsage)
    {
        Ctx::Function
    } else {
        Ctx::Type
    }
}

/// Whether a metaclass has a state body, which may be `parallel` (SysML 8.2.2.18).
fn has_state_body(m: M) -> bool {
    m.specializes(M::StateDefinition) || m.specializes(M::StateUsage)
}

impl Printer<'_> {
    // ---- what the lowering builds without text ----

    /// Whether `r` is a membership of an empty reference usage: the parameter of an
    /// EmptyParameterMember (SysML 8.2.2.17.4), or an implied subject.
    fn is_empty_usage(&self, r: ElementIx) -> bool {
        self.related(r).is_some_and(|x| {
            self.m(x) == M::ReferenceUsage
                && self.rels(x).is_empty()
                && !self.set(x, Attr::DeclaredName)
                && !self.set(x, Attr::DeclaredShortName)
        }) && !self.set(r, Attr::Visibility)
    }

    fn is_empty_parameter(&self, r: ElementIx) -> bool {
        self.m(r) == M::ParameterMembership && self.is_empty_usage(r)
    }

    /// An OwningMembership of an empty Multiplicity, the EmptyMultiplicityMember of an individual
    /// definition (SysML 8.2.2.9.1).
    fn is_empty_multiplicity(&self, r: ElementIx) -> bool {
        self.m(r) == M::OwningMembership
            && !self.set(r, Attr::Visibility)
            && self.related(r).is_some_and(|x| {
                self.m(x) == M::Multiplicity
                    && self.rels(x).is_empty()
                    && !self.set(x, Attr::DeclaredName)
                    && !self.set(x, Attr::DeclaredShortName)
            })
    }

    /// Whether the first owned relationship of `e` is the empty subject the lowering builds for a
    /// requirement or case that writes none (ADR 0027).
    fn implied_subject(&self, e: ElementIx) -> bool {
        has_subject_parameter(self.m(e))
            && self
                .rels(e)
                .first()
                .is_some_and(|r| self.m(*r) == M::SubjectMembership && self.is_empty_usage(*r))
    }

    /// Whether `e` has the empty multiplicity of `individual` before its declaration, where
    /// OccurrenceDefinitionPrefix puts it (SysML 8.2.2.9.1).
    fn leading_multiplicity(&self, e: ElementIx) -> bool {
        self.flag(e, Attr::IsIndividual)
            && self
                .rels(e)
                .get(usize::from(self.implied_subject(e)))
                .is_some_and(|r| self.is_empty_multiplicity(*r))
    }

    /// The first owned relationship of `e` that the text writes: after an implied subject and the
    /// empty multiplicity that `individual` gives a definition.
    fn start(&self, e: ElementIx) -> usize {
        usize::from(self.implied_subject(e)) + usize::from(self.leading_multiplicity(e))
    }

    /// The owned relationships the lowering adds after a declaration and its body: the conjugate
    /// of a port definition (SysML 8.2.2.12, Note 1) and the empty multiplicity of an
    /// IndividualDefinition (8.2.2.9.1).
    fn is_implied_member(&self, r: ElementIx) -> bool {
        (self.m(r) == M::OwningMembership
            && self
                .related(r)
                .is_some_and(|x| self.m(x) == M::ConjugatedPortDefinition))
            || self.is_empty_multiplicity(r)
    }

    /// A SourceSuccessionMember (SysML 8.2.2.9.3): a FeatureMembership of a SuccessionAsUsage
    /// with two empty ends and nothing else, written `then` before the member it leads to.
    pub(super) fn is_source_succession(&self, r: ElementIx) -> bool {
        self.m(r) == M::FeatureMembership
            && !self.set(r, Attr::Visibility)
            && self.related(r).is_some_and(|s| {
                self.m(s) == M::SuccessionAsUsage
                    && !self.set(s, Attr::DeclaredName)
                    && !self.set(s, Attr::DeclaredShortName)
                    && matches!(self.rels(s), [a, b] if self.is_empty_end(*a) && self.is_empty_end(*b))
            })
    }

    /// An EndFeatureMembership of an empty end, SourceEndMember or EmptyEndMember (SysML
    /// 8.2.2.9.3, 8.2.2.18.3).
    fn is_empty_end(&self, r: ElementIx) -> bool {
        self.m(r) == M::EndFeatureMembership && self.is_empty_usage(r)
    }

    /// The metaclass of the element whose body holds `r`.
    fn holder(&self, r: ElementIx) -> Option<M> {
        self.g.owning_related_element(r).map(|o| self.m(o))
    }

    /// Whether `r` is in an action body, which has initial nodes, target successions and guarded
    /// successions, and not a state body (SysML 8.2.2.17.1, 8.2.2.18.1).
    fn in_action_body(&self, r: ElementIx) -> bool {
        self.holder(r).is_some_and(|m| {
            (m.specializes(M::ActionDefinition) || m.specializes(M::ActionUsage))
                && !has_state_body(m)
        })
    }

    // ---- members ----

    /// A member of a SysML body that is not written as in KerML: the memberships of SysML
    /// 8.2.2.6–8.2.2.26 that have a keyword of their own, the initial node and expose, and the
    /// owned relationships the lowering adds itself, which are not written. `None` for the
    /// others.
    pub(super) fn sysml_member(&self, r: ElementIx, ctx: Ctx) -> Option<Lines> {
        let vis = self.visibility(r);
        let m = self.m(r);
        if self.is_implied_member(r) {
            return Some(Vec::new());
        }
        let word = match m {
            M::VariantMembership if ctx == Ctx::Enumeration => "",
            M::VariantMembership => "variant",
            M::SubjectMembership => "subject",
            M::ActorMembership => "actor",
            M::StakeholderMembership => "stakeholder",
            M::RequirementConstraintMembership => {
                if self.enumeration(r, Attr::Kind) == Some("assumption") {
                    "assume"
                } else {
                    "require"
                }
            }
            M::FramedConcernMembership => "frame",
            M::RequirementVerificationMembership => "verify",
            M::ObjectiveMembership => "objective",
            M::ViewRenderingMembership => "render",
            M::StateSubactionMembership => self.enumeration(r, Attr::Kind).unwrap_or("do"),
            M::MembershipExpose | M::NamespaceExpose => return Some(self.expose(r)),
            // InitialNodeMember (SysML 8.2.2.17.1): `first` and the name of the initial node
            M::Membership
                if !self.set(r, Attr::MemberName)
                    && !self.set(r, Attr::MemberShortName)
                    && self.in_action_body(r) =>
            {
                let head = words(&[vis, "first", &self.target(r)]);
                return Some(block(head, self.relationship_body(r)));
            }
            _ => return None,
        };
        let e = self.related(r)?;
        Some(self.sysml_element(e, words(&[vis, word]), ctx, m))
    }

    /// Expose (SysML 8.2.2.26.2): MembershipExpose and NamespaceExpose, written as imports with
    /// `expose`, without the visibility and `all` that every expose has (8.3.26.2).
    fn expose(&self, r: ElementIx) -> Lines {
        let head = words(&["expose", &self.imported(r)]);
        block(head, self.relationship_body(r))
    }

    /// Whether a comment or documentation, whose lines are kept (KerML 8.2.3.3.2), is among the
    /// elements that `r` owns, at any depth.
    fn has_comment(&self, r: ElementIx) -> bool {
        self.g.owned_related_elements(r).iter().any(|x| {
            matches!(self.m(*x), M::Comment | M::Documentation)
                || self.rels(*x).iter().any(|r| self.has_comment(*r))
        })
    }

    // ---- definitions and usages ----

    /// A SysML definition or usage, after `lead`, owned through a membership of `membership`.
    pub(super) fn sysml_element(
        &self,
        e: ElementIx,
        lead: String,
        ctx: Ctx,
        membership: M,
    ) -> Lines {
        let m = self.m(e);
        if m.specializes(M::Definition) {
            self.definition(e, lead)
        } else if m == M::TransitionUsage {
            self.transition(e, lead)
        } else if membership == M::StateSubactionMembership {
            let (head, from) = self.behavior(e);
            block(words(&[&lead, &head]), self.member_list(e, from, Ctx::Type))
        } else {
            self.usage(e, lead, ctx, membership)
        }
    }

    /// A definition (SysML 8.2.2.6.1): `abstract` or `variation`, `individual`, its prefix
    /// metadata, its keyword and `def`, its declaration and its body.
    fn definition(&self, e: ElementIx, lead: String) -> Lines {
        let m = self.m(e);
        let i = self.start(e);
        // an enumeration definition is always a variation, and so abstract (SysML 8.3.8.2)
        let basic = if m == M::EnumerationDefinition {
            ""
        } else if self.flag(e, Attr::IsVariation) {
            "variation"
        } else if self.flag(e, Attr::IsAbstract) {
            "abstract"
        } else {
            ""
        };
        let individual = self.flag(e, Attr::IsIndividual);
        let (metadata, n) = self.prefix_metadata_from(e, i);
        // IndividualDefinition, `individual def` (SysML 8.2.2.9.1), has its empty multiplicity
        // after its body; `individual occurrence def` before its declaration.
        let keyword = if m == M::OccurrenceDefinition && individual && !self.leading_multiplicity(e)
        {
            ""
        } else {
            definition_keyword(m)
        };
        let (declaration, from) = self.declaration(e, n);
        let head = words(&[
            &lead,
            basic,
            if individual { "individual" } else { "" },
            &metadata,
            keyword,
            "def",
            &self.identification(e),
            &declaration,
        ]);
        self.body(e, head, from, body_ctx(m))
    }

    /// The body of a definition or usage after its head: a state body may be `parallel`
    /// (SysML 8.2.2.18.1), which needs braces.
    fn body(&self, e: ElementIx, head: String, from: usize, ctx: Ctx) -> Lines {
        let members = self.member_list(e, from, ctx);
        if has_state_body(self.m(e)) && self.flag(e, Attr::IsParallel) {
            let head = format!("{head} parallel");
            if members.is_empty() {
                return vec![format!("{head} {{}}")];
            }
            return block(head, members);
        }
        block(head, members)
    }

    /// Whether a usage would be composite as the lowering builds it, unless written `ref`: an
    /// occurrence usage that is a feature of a type, not directed, not an end, and in a type that
    /// lets it be composite (SysML 7.6.1, 8.3.6.4, 8.3.7, 8.3.12; ADR 0027).
    fn implied_composite(&self, e: ElementIx, membership: M) -> bool {
        let m = self.m(e);
        if !(may_be_composite(m)
            && membership.specializes(M::FeatureMembership)
            && !self.set(e, Attr::Direction)
            && !self.flag(e, Attr::IsEnd))
        {
            return false;
        }
        let Some(owner) = self.g.owner(e).map(|o| self.m(o)) else {
            return false;
        };
        let in_port = owner.specializes(M::PortDefinition) || owner.specializes(M::PortUsage);
        !(owner.specializes(M::AttributeDefinition) || owner.specializes(M::AttributeUsage))
            && in_port == (m == M::PortUsage)
    }

    /// The reference form of a usage, `OwnedReferenceSubsetting FeatureSpecializationPart?`
    /// (SysML 8.2.2.17.2, 8.2.2.18.2, 8.2.2.20, 8.2.2.21, 8.2.2.25), when the usage is unnamed and
    /// its declaration starts at `i` with a reference subsetting: the text and the index after it.
    fn referenced(&self, e: ElementIx, i: usize) -> Option<(String, usize)> {
        let r = *self.rels(e).get(i)?;
        if self.m(r) != M::ReferenceSubsetting || !self.identification(e).is_empty() {
            return None;
        }
        let (declaration, from) = self.declaration(e, i + 1);
        Some((words(&[&self.target(r), &declaration]), from))
    }

    /// The usage's reference form after `reference`, or its declaration from `i` on after
    /// `declared`.
    fn referenced_or_declared(
        &self,
        e: ElementIx,
        i: usize,
        reference: &str,
        declared: &str,
    ) -> (String, usize) {
        if let Some((text, from)) = self.referenced(e, i) {
            return (words(&[reference, &text]), from);
        }
        let (declaration, from) = self.declaration(e, i);
        (
            words(&[declared, &self.identification(e), &declaration]),
            from,
        )
    }

    /// A usage (SysML 8.2.2.6.2–8.2.2.27): its prefixes, its keyword and declaration, and its
    /// body; the connections, flows and action nodes with the parts their declarations own.
    fn usage(&self, e: ElementIx, lead: String, ctx: Ctx, membership: M) -> Lines {
        let m = self.m(e);
        let mut i = self.start(e);
        // the subject, actor, stakeholder and objective members have no prefixes or keyword
        // (SysML 8.2.2.21.1, 8.2.2.22)
        let bare = matches!(
            membership,
            M::SubjectMembership
                | M::ActorMembership
                | M::StakeholderMembership
                | M::ObjectiveMembership
        );
        let mut prefix: Vec<String> = Vec::new();
        let mut cross = false;
        let mut reference = false;
        if self.flag(e, Attr::IsEnd) {
            prefix.push("end".into());
            if let Some(c) = self.cross_feature(e).filter(|_| i == 0) {
                prefix.push(c);
                cross = true;
                i += 1;
            }
        } else if !bare {
            // the direction a parameter has from its membership is not written (KerML
            // 8.3.4.6.4, 8.3.4.7.8)
            let implied = match membership {
                M::ReturnParameterMembership => Some("out"),
                _ if membership.specializes(M::ParameterMembership) => Some("in"),
                _ => None,
            };
            let direction = self.enumeration(e, Attr::Direction);
            if direction != implied {
                prefix.extend(direction.map(String::from));
            }
            if self.flag(e, Attr::IsDerived) {
                prefix.push("derived".into());
            }
            let message = m == M::FlowUsage && self.is_message(e);
            if self.flag(e, Attr::IsVariation) {
                prefix.push("variation".into());
            } else if self.flag(e, Attr::IsAbstract) && !message {
                prefix.push("abstract".into());
            }
            if self.flag(e, Attr::IsConstant) {
                prefix.push("constant".into());
            }
        }
        let (metadata, n) = self.prefix_metadata_from(e, i);
        i = n;
        if !bare
            && self.implied_composite(e, membership)
            && !self.flag(e, Attr::IsComposite)
            && !cross
        {
            prefix.push("ref".into());
        }
        if self.flag(e, Attr::IsIndividual) {
            prefix.push("individual".into());
        }
        if let Some(kind) = self.enumeration(e, Attr::PortionKind) {
            prefix.push(kind.into());
        }
        let (middle, from): (String, usize) = if bare {
            let (declaration, from) = self.declaration(e, i);
            (words(&[&self.identification(e), &declaration]), from)
        } else {
            match m {
                M::ReferenceUsage => {
                    if membership == M::VariantMembership {
                        if let Some(r) = self.referenced(e, i) {
                            return self.body(e, words(&[&lead, &r.0]), r.1, Ctx::Type);
                        }
                    }
                    let (declaration, from) = self.declaration(e, i);
                    let declared = words(&[&self.identification(e), &declaration]);
                    // `ref` is the keyword of a ReferenceUsage where nothing else tells it from
                    // another usage (SysML 8.2.2.6.3): after a cross feature or prefix metadata,
                    // as a variant, in an interface body, or with nothing else written
                    let needs = cross
                        || !metadata.is_empty()
                        || membership == M::VariantMembership
                        || self.g.owner(e).is_some_and(|o| {
                            let om = self.m(o);
                            om.specializes(M::InterfaceDefinition)
                                || om.specializes(M::InterfaceUsage)
                        })
                        || (prefix.is_empty() && declared.is_empty());
                    reference = needs;
                    (declared, from)
                }
                M::EventOccurrenceUsage => {
                    self.referenced_or_declared(e, i, "event", "event occurrence")
                }
                M::PerformActionUsage => {
                    self.referenced_or_declared(e, i, "perform", "perform action")
                }
                M::ExhibitStateUsage => {
                    self.referenced_or_declared(e, i, "exhibit", "exhibit state")
                }
                M::IncludeUseCaseUsage => {
                    self.referenced_or_declared(e, i, "include", "include use case")
                }
                M::AssertConstraintUsage => {
                    let not = if self.flag(e, Attr::IsNegated) {
                        "not"
                    } else {
                        ""
                    };
                    let (rest, from) = self.referenced_or_declared(e, i, "", "constraint");
                    (words(&["assert", not, &rest]), from)
                }
                M::SatisfyRequirementUsage => self.satisfy(e, i),
                M::ConstraintUsage | M::ConcernUsage | M::RequirementUsage | M::RenderingUsage
                    if matches!(
                        membership,
                        M::RequirementConstraintMembership
                            | M::FramedConcernMembership
                            | M::RequirementVerificationMembership
                            | M::ViewRenderingMembership
                    ) =>
                {
                    // the declared form needs its keyword unless prefix metadata stands for it
                    // (SysML 8.2.2.21.1, 8.2.2.24, 8.2.2.26.1)
                    let keyword = if metadata.is_empty() {
                        usage_keyword(m)
                    } else {
                        ""
                    };
                    if metadata.is_empty() {
                        self.referenced_or_declared(e, i, "", keyword)
                    } else {
                        let (declaration, from) = self.declaration(e, i);
                        (words(&[&self.identification(e), &declaration]), from)
                    }
                }
                M::EnumerationUsage if ctx == Ctx::Enumeration => {
                    let (declaration, from) = self.declaration(e, i);
                    (
                        words(&["enum", &self.identification(e), &declaration]),
                        from,
                    )
                }
                M::ConnectionUsage
                | M::InterfaceUsage
                | M::AllocationUsage
                | M::BindingConnectorAsUsage
                | M::SuccessionAsUsage => self.connector(e, i),
                M::FlowUsage | M::SuccessionFlowUsage => self.flow(e, i),
                M::AcceptActionUsage
                | M::SendActionUsage
                | M::AssignmentActionUsage
                | M::TerminateActionUsage => {
                    let (head, from) = self.node(e, i);
                    let head = words(&[&lead, &words_of(&prefix), &metadata, &head]);
                    return block(head, self.member_list(e, from, Ctx::Type));
                }
                M::IfActionUsage | M::WhileLoopActionUsage | M::ForLoopActionUsage => {
                    let head = words(&[&lead, &words_of(&prefix), &metadata]);
                    return self.structured(e, i, head);
                }
                _ => {
                    let (declaration, from) = self.declaration(e, i);
                    (
                        words(&[usage_keyword(m), &self.identification(e), &declaration]),
                        from,
                    )
                }
            }
        };
        if reference {
            // BasicUsagePrefix ends with `ref`, before prefix metadata (SysML 8.2.2.6.2)
            prefix.push("ref".into());
        }
        let head = words(&[&lead, &words_of(&prefix), &metadata, &middle]);
        self.body(e, head, from, body_ctx(m))
    }

    /// SatisfyRequirementUsage (SysML 8.2.2.21.2): `not`, `satisfy`, the requirement referenced
    /// or declared, and `by` the subject it binds.
    fn satisfy(&self, e: ElementIx, i: usize) -> (String, usize) {
        let not = if self.flag(e, Attr::IsNegated) {
            "not"
        } else {
            ""
        };
        let (rest, mut from) = self.referenced_or_declared(e, i, "", "requirement");
        let mut by = String::new();
        if let Some(r) = self.rels(e).get(from) {
            if self.m(*r) == M::SubjectMembership {
                let value = self.related(*r).and_then(|s| self.argument(s));
                if let Some(v) = value {
                    by = format!("by {}", self.expr(v));
                    from += 1;
                }
            }
        }
        (words(&[not, "satisfy", &rest, &by]), from)
    }

    /// Whether a flow usage is a message (SysML 8.2.2.16): abstract with no flow ends, or with
    /// message events.
    fn is_message(&self, e: ElementIx) -> bool {
        let rels = self.rels(e);
        rels.iter().any(|r| {
            self.m(*r) == M::ParameterMembership
                && self
                    .related(*r)
                    .is_some_and(|x| self.m(x) == M::EventOccurrenceUsage)
        }) || (self.flag(e, Attr::IsAbstract) && !rels.iter().any(|r| self.is_flow_end(*r)))
    }

    /// The connector ends of `e` from its `from`-th owned relationship, and the index after them.
    fn connector_ends(&self, e: ElementIx, from: usize) -> (Vec<String>, usize) {
        let ends: Vec<String> = self.rels(e)[from.min(self.rels(e).len())..]
            .iter()
            .take_while(|r| self.is_connector_end(**r))
            .map(|r| self.connector_end(*r))
            .collect();
        let n = ends.len();
        (ends, from + n)
    }

    /// The connection, interface, allocation, binding and succession usages (SysML 8.2.2.13–
    /// 8.2.2.15): the keyword and declaration, then the ends after `connect`, `allocate`, `bind`
    /// or `first`; or, with no declaration, the short form, the ends after `connect`,
    /// `interface`, `allocate`, `bind` or `first`. A succession whose source end is empty is a
    /// target succession, `then` its target (8.2.2.17.8).
    fn connector(&self, e: ElementIx, i: usize) -> (String, usize) {
        let m = self.m(e);
        let rels = self.rels(e);
        let (declaration, from) = self.declaration(e, i);
        let declared = words(&[&self.identification(e), &declaration]);
        if m == M::SuccessionAsUsage && declared.is_empty() {
            if let (Some(a), Some(b)) = (rels.get(from), rels.get(from + 1)) {
                if self.is_empty_end(*a) && self.is_connector_end(*b) {
                    return (format!("then {}", self.connector_end(*b)), from + 2);
                }
            }
        }
        let (ends, from) = self.connector_ends(e, from);
        let keyword = usage_keyword(m);
        if ends.is_empty() {
            return (words(&[keyword, &declared]), from);
        }
        let pair = |separator: &str| match ends.as_slice() {
            [a, b] => format!("{a} {separator} {b}"),
            _ => format!("({})", ends.join(", ")),
        };
        // the keyword before the ends, and the word between two of them
        let (connective, separator) = match m {
            M::BindingConnectorAsUsage => ("bind", "="),
            M::SuccessionAsUsage => ("first", "then"),
            M::AllocationUsage => ("allocate", "to"),
            _ => ("connect", "to"),
        };
        let part = format!("{connective} {}", pair(separator));
        let text = if !declared.is_empty() {
            words(&[keyword, &declared, &part])
        } else if m == M::InterfaceUsage {
            // InterfacePart alone after `interface` (SysML 8.2.2.14.2)
            format!("interface {}", pair("to"))
        } else {
            part
        };
        (text, from)
    }

    /// FlowUsage, SuccessionFlowUsage and Message (SysML 8.2.2.16): the keyword and declaration,
    /// `of` the payload, and `from` and `to` its ends; or, with no declaration or payload, the
    /// ends alone after the keyword.
    fn flow(&self, e: ElementIx, i: usize) -> (String, usize) {
        let m = self.m(e);
        let rels = self.rels(e);
        let message = m == M::FlowUsage && self.is_message(e);
        let keyword = if message { "message" } else { usage_keyword(m) };
        let (declaration, mut from) = self.declaration(e, i);
        let declared = words(&[&self.identification(e), &declaration]);
        let mut payload = String::new();
        if let Some(r) = rels.get(from) {
            if self.m(*r) == M::FeatureMembership
                && self
                    .related(*r)
                    .is_some_and(|x| self.m(x) == M::PayloadFeature)
            {
                payload = format!("of {}", self.payload(self.related(*r).unwrap()));
                from += 1;
            }
        }
        // FlowEndMembers, or a message's MessageEventMembers
        let ends: Vec<String> = rels[from.min(rels.len())..]
            .iter()
            .take_while(|r| {
                if message {
                    self.m(**r) == M::ParameterMembership
                        && self
                            .related(**r)
                            .is_some_and(|x| self.m(x) == M::EventOccurrenceUsage)
                } else {
                    self.is_flow_end(**r)
                }
            })
            .take(2)
            .map(|r| {
                if message {
                    self.related(*r)
                        .and_then(|x| self.rels(x).first().copied())
                        .map(|s| self.target(s))
                        .unwrap_or_default()
                } else {
                    self.flow_end(*r)
                }
            })
            .collect();
        let ends_text = match ends.as_slice() {
            [a, b] => {
                from += 2;
                Some(format!("{a} to {b}"))
            }
            _ => None,
        };
        let text = match ends_text {
            Some(ends) if declared.is_empty() && payload.is_empty() => words(&[keyword, &ends]),
            Some(ends) => words(&[keyword, &declared, &payload, "from", &ends]),
            None => words(&[keyword, &declared, &payload]),
        };
        (text, from)
    }

    // ---- action nodes (SysML 8.2.2.17) ----

    /// ActionNodeUsageDeclaration (SysML 8.2.2.17.2): `action` and the node's own declaration,
    /// from its `i`-th owned relationship, if it has one; and the index after it.
    fn node_declaration(&self, e: ElementIx, i: usize) -> (String, usize) {
        let (declaration, from) = self.declaration(e, i);
        let declared = words(&[&self.identification(e), &declaration]);
        if declared.is_empty() {
            (String::new(), from)
        } else {
            (format!("action {declared}"), from)
        }
    }

    /// The value of a NodeParameterMember (SysML 8.2.2.17.4), if it is not empty.
    fn node_parameter(&self, r: ElementIx) -> Option<String> {
        if self.m(r) != M::ParameterMembership {
            return None;
        }
        let p = self.related(r)?;
        self.argument(p).map(|x| self.expr(x))
    }

    /// The accept, send, assignment and terminate nodes (SysML 8.2.2.17.4–8.2.2.17.6): their
    /// declaration and parameters, and the index of their first body member.
    fn node(&self, e: ElementIx, i: usize) -> (String, usize) {
        let (declared, from) = self.node_declaration(e, i);
        let (part, from) = self.node_part(e, from);
        (words(&[&declared, &part]), from)
    }

    /// The keyword and parameters of an accept, send, assignment or terminate node, from its
    /// `from`-th owned relationship.
    fn node_part(&self, e: ElementIx, mut from: usize) -> (String, usize) {
        let rels = self.rels(e);
        let params: Vec<ElementIx> = rels[from.min(rels.len())..]
            .iter()
            .take_while(|r| self.m(**r) == M::ParameterMembership)
            .copied()
            .collect();
        match self.m(e) {
            M::AcceptActionUsage => {
                // AcceptParameterPart: the payload, `via` a node parameter
                let payload = params
                    .first()
                    .and_then(|r| self.related(*r))
                    .map(|p| self.accept_payload(p))
                    .unwrap_or_default();
                let via = params
                    .get(1)
                    .and_then(|r| self.node_parameter(*r))
                    .map(|v| format!("via {v}"))
                    .unwrap_or_default();
                from += params.len().min(2);
                (words(&["accept", &payload, &via]), from)
            }
            M::SendActionUsage => {
                let mut parts = vec!["send".to_owned()];
                for (k, r) in params.iter().take(3).enumerate() {
                    if let Some(v) = self.node_parameter(*r) {
                        let keyword = ["", "via", "to"][k];
                        parts.push(words(&[keyword, &v]));
                    }
                }
                from += params.len().min(3);
                (parts.join(" "), from)
            }
            M::AssignmentActionUsage => {
                // AssignmentTargetMember, FeatureChainMember, `:=` NodeParameterMember
                let target = rels
                    .get(from)
                    .filter(|r| self.m(**r) == M::ParameterMembership)
                    .and_then(|r| self.related(*r))
                    .and_then(|p| self.argument(p))
                    .map(|x| format!("{}.", self.paren(x)))
                    .unwrap_or_default();
                let chain = rels
                    .get(from + 1)
                    .map(|r| match self.m(*r) {
                        M::OwningMembership => {
                            self.related(*r).map(|c| self.chain(c)).unwrap_or_default()
                        }
                        _ => self.target(*r),
                    })
                    .unwrap_or_default();
                let value = rels
                    .get(from + 2)
                    .and_then(|r| self.node_parameter(*r))
                    .unwrap_or_default();
                from = (from + 3).min(rels.len());
                (format!("assign {target}{chain} := {value}"), from)
            }
            _ => {
                let value = params
                    .first()
                    .and_then(|r| self.node_parameter(*r))
                    .unwrap_or_default();
                from += params.len().min(1);
                (words(&["terminate", &value]), from)
            }
        }
    }

    /// PayloadParameter (SysML 8.2.2.17.4): a payload feature, or a trigger, `name? ( 'at' |
    /// 'after' | 'when' ) expression`.
    fn accept_payload(&self, p: ElementIx) -> String {
        let trigger = self
            .rels(p)
            .iter()
            .find(|r| self.m(**r) == M::FeatureValue)
            .and_then(|r| self.related(*r))
            .filter(|x| self.m(*x) == M::TriggerInvocationExpression);
        match trigger {
            Some(x) => words(&[&self.identification(p), &self.expr(x)]),
            None => self.payload(p),
        }
    }

    /// The if, while and for nodes (SysML 8.2.2.17.7), which end with their action body
    /// parameters.
    fn structured(&self, e: ElementIx, i: usize, prefix: String) -> Lines {
        let rels = self.rels(e);
        let (declared, from) = self.node_declaration(e, i);
        let head = words(&[&prefix, &declared]);
        let mut segments: Vec<(String, Lines)> = Vec::new();
        let mut until = String::new();
        match self.m(e) {
            M::IfActionUsage => self.if_segments(e, from, &head, &mut segments),
            M::WhileLoopActionUsage => {
                let first = rels.get(from).copied();
                let (keyword, rest) = match first {
                    Some(r) if self.is_empty_parameter(r) => ("loop".to_owned(), from + 1),
                    Some(r) => (
                        format!(
                            "while {}",
                            self.related(r).map(|x| self.expr(x)).unwrap_or_default()
                        ),
                        from + 1,
                    ),
                    None => ("loop".to_owned(), from),
                };
                if let Some(r) = rels.get(rest) {
                    let (text, members) = self.action_body_parameter(*r);
                    segments.push((words(&[&head, &keyword, &text]), members));
                }
                // `until` ExpressionParameterMember (SysML 8.2.2.18.2)
                let condition = rels.get(rest + 1).filter(|r| {
                    self.m(**r) == M::ParameterMembership
                        && self
                            .related(**r)
                            .is_some_and(|x| self.m(x).specializes(M::Expression))
                });
                if let Some(x) = condition.and_then(|r| self.related(*r)) {
                    until = format!(" until {};", self.expr(x));
                }
            }
            _ => {
                // `for` ForVariableDeclarationMember `in` NodeParameterMember
                // ActionBodyParameterMember
                let variable = rels
                    .get(from)
                    .and_then(|r| self.related(*r))
                    .map(|v| {
                        let (declaration, _) = self.declaration(v, 0);
                        words(&[&self.identification(v), &declaration])
                    })
                    .unwrap_or_default();
                let collection = rels
                    .get(from + 1)
                    .and_then(|r| self.node_parameter(*r))
                    .unwrap_or_default();
                if let Some(r) = rels.get(from + 2) {
                    let (text, members) = self.action_body_parameter(*r);
                    let keyword = format!("for {variable} in {collection}");
                    segments.push((words(&[&head, &keyword, &text]), members));
                }
            }
        }
        let mut out = Vec::new();
        let mut open = String::new();
        for (k, (text, members)) in segments.into_iter().enumerate() {
            let line = if k == 0 {
                format!("{text} {{")
            } else {
                format!("{open} {text} {{")
            };
            if members.is_empty() {
                open = format!("{line}}}");
            } else {
                out.push(line);
                out.extend(indent(members));
                open = "}".to_owned();
            }
        }
        out.push(format!("{open}{until}"));
        out
    }

    /// The segments of an IfNode from its `from`-th owned relationship: the condition and body,
    /// then `else` and a body or another if node.
    fn if_segments(
        &self,
        e: ElementIx,
        from: usize,
        head: &str,
        segments: &mut Vec<(String, Lines)>,
    ) {
        let rels = self.rels(e);
        let condition = rels
            .get(from)
            .and_then(|r| self.related(*r))
            .map(|x| self.expr(x))
            .unwrap_or_default();
        if let Some(r) = rels.get(from + 1) {
            let (text, members) = self.action_body_parameter(*r);
            segments.push((words(&[head, "if", &condition, &text]), members));
        }
        if let Some(r) = rels.get(from + 2) {
            match self.related(*r) {
                Some(x) if self.m(x) == M::IfActionUsage => {
                    self.if_segments(x, self.start(x), "else", segments)
                }
                Some(_) => {
                    let (text, members) = self.action_body_parameter(*r);
                    segments.push((words(&["else", &text]), members));
                }
                None => {}
            }
        }
    }

    /// ActionBodyParameter (SysML 8.2.2.17.7): `action` and its declaration, if any, and its
    /// members.
    fn action_body_parameter(&self, r: ElementIx) -> (String, Lines) {
        let Some(a) = self.related(r) else {
            return (String::new(), Vec::new());
        };
        let (declared, from) = self.node_declaration(a, self.start(a));
        (declared, self.members(a, from, Ctx::Type))
    }

    // ---- states and transitions (SysML 8.2.2.18) ----

    /// The declaration of a state's entry, do or exit action, or of a transition's effect
    /// (SysML 8.2.2.18.1, 8.2.2.18.3): nothing for an empty action usage, a perform referenced
    /// or declared, or an accept, send or assignment node; and the index of its first body
    /// member.
    fn behavior(&self, e: ElementIx) -> (String, usize) {
        let i = self.start(e);
        match self.m(e) {
            M::PerformActionUsage => self.referenced_or_declared(e, i, "", "action"),
            M::AcceptActionUsage | M::SendActionUsage | M::AssignmentActionUsage => self.node(e, i),
            _ => (String::new(), i),
        }
    }

    /// TransitionUsage (SysML 8.2.2.18.3), and the guarded and default target successions of an
    /// action body (8.2.2.17.8), which are transition usages too.
    fn transition(&self, e: ElementIx, lead: String) -> Lines {
        let rels = self.rels(e);
        let action_body = self
            .g
            .owning_relationship(e)
            .is_some_and(|r| self.in_action_body(r));
        let mut i = 1;
        let mut declared = String::new();
        let mut source = String::new();
        // a TargetTransitionUsage has its empty parameter first; a transition with a source after
        // the source (ADR 0027)
        if !rels.first().is_some_and(|r| self.is_empty_parameter(*r)) {
            let (declaration, j) = self.declaration(e, 0);
            declared = words(&[&self.identification(e), &declaration]);
            if let Some(r) = rels.get(j) {
                source = match self.m(*r) {
                    M::OwningMembership => {
                        self.related(*r).map(|c| self.chain(c)).unwrap_or_default()
                    }
                    _ => self.target(*r),
                };
            }
            i = j + 1;
        }
        let mut trigger = String::new();
        let mut guard = String::new();
        let mut effect = String::new();
        let mut target = String::new();
        while let Some(r) = rels.get(i) {
            match self.m(*r) {
                _ if self.is_empty_parameter(*r) => {}
                M::TransitionFeatureMembership => match self.enumeration(*r, Attr::Kind) {
                    Some("trigger") => {
                        if let Some(a) = self.related(*r) {
                            trigger = self.node_part(a, self.start(a)).0;
                        }
                    }
                    Some("guard") => {
                        guard = format!(
                            "if {}",
                            self.related(*r).map(|x| self.expr(x)).unwrap_or_default()
                        );
                    }
                    _ => {
                        if let Some(a) = self.related(*r) {
                            let (text, from) = self.behavior(a);
                            // the body of the effect is inside the transition's declaration; a
                            // comment keeps its lines (KerML 8.2.3.3.2)
                            let members = self.members(a, from, Ctx::Type);
                            let commented =
                                self.rels(a).iter().skip(from).any(|r| self.has_comment(*r));
                            let separator = if commented { "\n" } else { " " };
                            let body = if members.is_empty() {
                                String::new()
                            } else {
                                format!("{{ {} }}", members.join(separator))
                            };
                            effect = words(&["do", &text, &body]);
                        }
                    }
                },
                M::OwningMembership
                    if self.related(*r).is_some_and(|s| self.m(s) == M::Succession) =>
                {
                    let s = self.related(*r).unwrap();
                    let end = self
                        .rels(s)
                        .iter()
                        .find(|x| self.is_connector_end(**x))
                        .map(|x| self.connector_end(*x))
                        .unwrap_or_default();
                    target = format!("then {end}");
                    i += 1;
                    break;
                }
                _ => break,
            }
            i += 1;
        }
        let head = if action_body {
            if !source.is_empty() {
                let declaration = if declared.is_empty() {
                    String::new()
                } else {
                    format!("succession {declared}")
                };
                words(&[&lead, &declaration, "first", &source, &guard, &target])
            } else if guard.is_empty() {
                words(&[&lead, &target.replacen("then", "else", 1)])
            } else {
                words(&[&lead, &guard, &target])
            }
        } else {
            let first = if declared.is_empty() {
                String::new()
            } else {
                format!("{declared} first")
            };
            words(&[
                &lead,
                "transition",
                &first,
                &source,
                &trigger,
                &guard,
                &effect,
                &target,
            ])
        };
        block(head, self.member_list(e, i, Ctx::Type))
    }

    /// TriggerInvocationExpression (SysML 8.2.2.17.4): `at`, `after` or `when` and its argument.
    pub(super) fn trigger(&self, x: ElementIx) -> String {
        let kind = match self.g.values(x, Attr::Kind).next() {
            Some(Value::Enumeration(k)) => *k,
            _ => "when",
        };
        let argument = self
            .arguments(x)
            .first()
            .map(|p| {
                if kind == "when" {
                    self.expression_operand(*p)
                } else {
                    self.operand(*p)
                }
            })
            .unwrap_or_default();
        format!("{kind} {argument}")
    }
}

/// Join prefixes with single spaces.
fn words_of(parts: &[String]) -> String {
    let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
    words(&parts)
}
