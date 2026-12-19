// SPDX-License-Identifier: Apache-2.0
//! The canonical printer: a model as text (KerML 10.2, textual interchange), without the source it
//! may have been lowered from (step 1b.5, ADR 0030).
//!
//! [`print`] writes the notation of KerML 8.2, or of SysML 8.2.2 (in `text/sysml.rs`), for each
//! element of a lowered fragment, in the order of its owned relationships, so that the text lowers
//! back to the same elements in the same order. Each construct has one canonical form: the
//! symbolic keywords (`:>`, `:`, `:>>`), one member per line indented by four spaces, every
//! operator expression in parentheses, and comments as `/* … */` with one ` * ` line per line of
//! their body. Comments and documentation are elements of the model, so they are kept; the layout
//! and the `//` notes of a source are not, and printing with the source keeps them (step
//! 1b.5, its fourth PR): [`print_with_source`] copies the text of every member the model has not
//! changed from its source (in `text/source.rs`). [`format`] lays out a source in the printer's
//! layout, changing its white space only (in `text/format.rs`).

use sysml_model::{Attr, ElementIx, Endpoint, Graph, Metaclass as M, Value};
use sysml_syntax::Language;

mod format;
mod source;
mod sysml;

pub use format::format;
pub use source::Source;

/// The model of a fragment, from its root namespace, as text in `language`.
pub fn print(graph: &Graph, root: ElementIx, language: Language) -> String {
    let p = Printer {
        g: graph,
        language,
        original: None,
    };
    let mut out = String::new();
    for line in p.members(root, 0, Ctx::Namespace) {
        out.push_str(&line);
        out.push('\n');
    }
    out
}

/// The model of a fragment, from its root namespace, as text in `language`, with the `source` an
/// earlier version of it was lowered from: the text of every member the model has not changed is
/// copied from the source, with its layout and notes, and what changed is printed (step 1b.5,
/// ADR 0030). The model and the source share the ids of the elements they share. Lines end with
/// the source's first line terminator.
pub fn print_with_source(
    graph: &Graph,
    root: ElementIx,
    language: Language,
    source: Source<'_>,
) -> String {
    let original = source::Original::new(graph, source, language);
    if let Some(text) = original.whole(root) {
        return text.to_owned();
    }
    let newline = match source.text.find(['\n', '\r']) {
        Some(i) if source.text[i..].starts_with("\r\n") => "\r\n",
        _ => "\n",
    };
    let p = Printer {
        g: graph,
        language,
        original: Some(&original),
    };
    // a leading byte-order mark is trivia of the text, not of its first member (ADR 0013)
    let mut out = String::new();
    if source.text.starts_with('\u{feff}') {
        out.push('\u{feff}');
    }
    for line in p.members(root, 0, Ctx::Namespace) {
        // a line of a comment, or copied, keeps the `\r` of its `\r\n`: not twice
        let line = match newline {
            "\r\n" => line.strip_suffix('\r').unwrap_or(&line),
            _ => &line,
        };
        out.push_str(line);
        out.push_str(newline);
    }
    out
}

/// Which members a body holds, which decides how they are written.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ctx {
    /// A namespace or package body, or the root (KerML 8.2.3.4.1).
    Namespace,
    /// A type body (KerML 8.2.4.1.1).
    Type,
    /// A function or expression body, with `return` features and a result expression (8.2.5.7.1).
    Function,
    /// A metadata body, whose features redefine (KerML 8.2.5.12, SysML 8.2.2.27).
    Metadata,
    /// An enumeration body, whose usages are enumerated values (SysML 8.2.2.8).
    Enumeration,
}

/// The lines of a member: the first carries the declaration, the others are already indented.
type Lines = Vec<String>;

struct Printer<'g> {
    g: &'g Graph,
    language: Language,
    /// The source to copy unchanged members from, when printing with it.
    original: Option<&'g source::Original<'g>>,
}

/// Indent nested lines by one level, each line of a multi-line member too (a comment's), so that
/// they follow their nesting.
fn indent(lines: Lines) -> Lines {
    lines
        .iter()
        .flat_map(|l| l.split('\n'))
        .map(|l| {
            if l.is_empty() || l == "\r" {
                l.to_owned()
            } else {
                format!("    {l}")
            }
        })
        .collect()
}

/// A declaration with its body: `head;` without members, else `head {`, the members, `}`.
fn block(head: String, members: Vec<Lines>) -> Lines {
    if members.is_empty() {
        return vec![format!("{head};")];
    }
    let mut out = vec![format!("{head} {{")];
    for m in members {
        out.extend(indent(m));
    }
    out.push("}".to_owned());
    out
}

/// A body inside a line, as a block: `{`, the members indented on lines of their own, `}`; the
/// line goes on after the `}`.
fn braced(members: Vec<Lines>) -> String {
    let mut out = vec!["{".to_owned()];
    out.extend(indent(members.into_iter().flatten().collect()));
    out.push("}".to_owned());
    out.join("\n")
}

/// Join words with single spaces, leaving out empty ones.
fn words(parts: &[&str]) -> String {
    parts
        .iter()
        .filter(|w| !w.is_empty())
        .copied()
        .collect::<Vec<_>>()
        .join(" ")
}

/// A string as a STRING_VALUE (KerML 8.2.2.5), with the escapes of Table 4.
fn string(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\u{8}' => out.push_str("\\b"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\u{c}' => out.push_str("\\f"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A comment body as a REGULAR_COMMENT (KerML 8.2.2.2): `/*`, a line break, and each line of the
/// body after ` * `, which the body rules of 8.2.3.3.2 (Note 1) read back as the same body. The
/// `*/` follows the last line directly, or is on a line of its own after a body that ends with a
/// line break.
fn comment(body: &str) -> String {
    let mut out = String::from("/*\n");
    for line in body.split_inclusive('\n') {
        out.push_str(" * ");
        out.push_str(line);
    }
    if body.ends_with('\n') {
        out.push_str(" */");
    } else {
        out.push_str("*/");
    }
    out
}

impl<'g> Printer<'g> {
    // ---- the graph ----

    fn m(&self, e: ElementIx) -> M {
        self.g.metaclass(e)
    }

    fn rels(&self, e: ElementIx) -> &'g [ElementIx] {
        self.g.owned_relationships(e)
    }

    /// The first owned related element of a relationship.
    fn related(&self, r: ElementIx) -> Option<ElementIx> {
        self.g.owned_related_elements(r).first().copied()
    }

    fn flag(&self, e: ElementIx, a: Attr) -> bool {
        self.g.flag(e, a)
    }

    /// Whether a value is set (not the metamodel default).
    fn set(&self, e: ElementIx, a: Attr) -> bool {
        self.g.values(e, a).next().is_some()
    }

    fn enumeration(&self, e: ElementIx, a: Attr) -> Option<&'static str> {
        match self.g.values(e, a).next() {
            Some(Value::Enumeration(v)) => Some(v),
            _ => None,
        }
    }

    // ---- names (KerML 8.2.2.3, 8.2.3.4.1) ----

    /// A name as a NAME: as it is if it is a basic name and no keyword, else unrestricted, in
    /// single quotes with the escapes of Table 4.
    fn name(&self, s: &str) -> String {
        let basic = s
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
        if basic && self.language.keyword(s).is_none() {
            return s.to_owned();
        }
        let mut out = String::from("'");
        for c in s.chars() {
            match c {
                '\'' => out.push_str("\\'"),
                '\\' => out.push_str("\\\\"),
                '\u{8}' => out.push_str("\\b"),
                '\t' => out.push_str("\\t"),
                '\n' => out.push_str("\\n"),
                '\u{c}' => out.push_str("\\f"),
                c => out.push(c),
            }
        }
        out.push('\'');
        out
    }

    /// Identification (KerML 8.2.3.1): `<short> name`.
    fn identification(&self, e: ElementIx) -> String {
        self.names(
            self.g.string(e, Attr::DeclaredShortName),
            self.g.string(e, Attr::DeclaredName),
        )
    }

    fn names(&self, short: Option<&str>, name: Option<&str>) -> String {
        let short = short.map(|s| format!("<{}>", self.name(s)));
        let name = name.map(|n| self.name(n));
        words(&[
            short.as_deref().unwrap_or(""),
            name.as_deref().unwrap_or(""),
        ])
    }

    /// An end of a relationship: a qualified name as written, or an owned feature chain.
    fn end(&self, e: &Endpoint) -> String {
        match e {
            Endpoint::Name(n) => {
                let q = self.g.name(*n);
                let segments: Vec<String> = q.segments.iter().map(|s| self.name(s)).collect();
                format!(
                    "{}{}",
                    if q.global { "$::" } else { "" },
                    segments.join("::")
                )
            }
            Endpoint::Element(x) => self.chain(*x),
        }
    }

    /// A feature chain (KerML 8.2.4.3.5): the targets of its FeatureChainings, joined by `.`.
    fn chain(&self, x: ElementIx) -> String {
        self.rels(x)
            .iter()
            .filter(|r| self.m(**r) == M::FeatureChaining)
            .filter_map(|r| self.g.target(*r).first())
            .map(|t| self.end(t))
            .collect::<Vec<_>>()
            .join(".")
    }

    /// The target of a relationship, as written.
    fn target(&self, r: ElementIx) -> String {
        self.g
            .target(r)
            .first()
            .map(|t| self.end(t))
            .unwrap_or_default()
    }

    /// The elements an end of `r` names that `r` owns: owned chains, not members of a body.
    fn is_end_of(&self, r: ElementIx, x: ElementIx) -> bool {
        self.g
            .source(r)
            .iter()
            .chain(self.g.target(r))
            .any(|e| *e == Endpoint::Element(x))
    }

    /// Whether a comment or documentation, whose lines are kept (KerML 8.2.3.3.2), is among the
    /// elements that `r` owns, at any depth.
    fn has_comment(&self, r: ElementIx) -> bool {
        self.g.owned_related_elements(r).iter().any(|x| {
            matches!(self.m(*x), M::Comment | M::Documentation)
                || self.rels(*x).iter().any(|r| self.has_comment(*r))
        })
    }

    // ---- members ----

    /// The members of `e` from its `from`-th owned relationship on.
    fn members(&self, e: ElementIx, from: usize, ctx: Ctx) -> Lines {
        self.member_list(e, from, ctx)
            .into_iter()
            .flatten()
            .collect()
    }

    /// The members of `e` from its `from`-th owned relationship on, each as its lines. A SysML
    /// SourceSuccessionMember is written `then` before the member right after it (SysML
    /// 8.2.2.9.3); one with no member written right after it is written as itself, so it is not
    /// lost.
    fn member_list(&self, e: ElementIx, from: usize, ctx: Ctx) -> Vec<Lines> {
        let rels = self.rels(e);
        let mut out = Vec::new();
        if let Some(o) = self.original {
            out.extend(o.opening(self.g, e));
        }
        let mut i = from;
        while let Some(r) = rels.get(i) {
            i += 1;
            if self.language == Language::SysML && self.is_source_succession(*r) {
                let next = rels
                    .get(i)
                    .filter(|n| !self.is_source_succession(**n))
                    .map(|n| (*n, self.member(*n, ctx)))
                    .filter(|(_, lines)| !lines.is_empty());
                if let Some((n, mut lines)) = next {
                    lines[0] = format!("then {}", lines[0]);
                    out.push(self.with_source(*r, n, lines));
                    i += 1;
                    continue;
                }
            }
            let lines = self.member(*r, ctx);
            if !lines.is_empty() {
                out.push(self.with_source(*r, *r, lines));
            }
        }
        if let Some(o) = self.original {
            out.extend(o.dangling(self.g, e, self.g.owner(e).is_none()));
        }
        out
    }

    /// The members `first` to `last` printed as `lines`: when printing with the source, its text
    /// if they are unchanged, else `lines` with the notes the source had around them.
    fn with_source(&self, first: ElementIx, last: ElementIx, lines: Lines) -> Lines {
        let Some(o) = self.original else {
            return lines;
        };
        o.reuse(first, last)
            .unwrap_or_else(|| o.around(self.g, first, last, lines))
    }

    /// MemberPrefix (KerML 8.2.3.4.1): the visibility of a membership, if it is set.
    fn visibility(&self, r: ElementIx) -> &'static str {
        self.enumeration(r, Attr::Visibility).unwrap_or("")
    }

    /// One member, by its membership (KerML 8.2.3.4.1, 8.2.4.1.6, 8.2.5.7.1, 8.2.5.12).
    fn member(&self, r: ElementIx, ctx: Ctx) -> Lines {
        if self.language == Language::SysML {
            if let Some(lines) = self.sysml_member(r, ctx) {
                return lines;
            }
        }
        let vis = self.visibility(r);
        match self.m(r) {
            M::Membership => {
                // AliasMember (8.2.3.4.1)
                let names = self.names(
                    self.g.string(r, Attr::MemberShortName),
                    self.g.string(r, Attr::MemberName),
                );
                let head = words(&[vis, "alias", &names, "for", &self.target(r)]);
                block(head, self.relationship_body(r))
            }
            M::NamespaceImport | M::MembershipImport => self.import(r),
            M::ElementFilterMembership => {
                let x = self.related(r).map(|x| self.expr(x)).unwrap_or_default();
                vec![format!("{};", words(&[vis, "filter", &x]))]
            }
            M::ResultExpressionMembership => {
                let x = self.related(r).map(|x| self.expr(x)).unwrap_or_default();
                vec![words(&[vis, &x])]
            }
            m => {
                let Some(e) = self.related(r) else {
                    return Vec::new();
                };
                let lead = match m {
                    M::ReturnParameterMembership => "return",
                    M::OwningMembership
                        if self.language == Language::KerML
                            && matches!(ctx, Ctx::Type | Ctx::Function)
                            && self.is_feature(e) =>
                    {
                        "member"
                    }
                    _ => "",
                };
                self.element(e, words(&[vis, lead]), ctx, m)
            }
        }
    }

    /// Whether an element is one of the features a type body owns through a FeatureMembership.
    fn is_feature(&self, e: ElementIx) -> bool {
        let m = self.m(e);
        m.specializes(M::Feature)
            && !m.specializes(M::MetadataFeature)
            && !m.specializes(M::Multiplicity)
    }

    /// Import (KerML 8.2.3.4.2): its visibility, which the grammar requires, `all`, and what it
    /// imports, with the filter conditions of its FilterPackage.
    fn import(&self, r: ElementIx) -> Lines {
        let vis = match self.visibility(r) {
            "" => "public",
            v => v,
        };
        let all = if self.flag(r, Attr::IsImportAll) {
            "all"
        } else {
            ""
        };
        let head = words(&[vis, "import", all, &self.imported(r)]);
        block(head, self.relationship_body(r))
    }

    /// What an import or expose brings in: ImportDeclaration and FilterPackage (KerML 8.2.3.4.2,
    /// 8.2.5.12; SysML 8.2.2.26.2).
    fn imported(&self, r: ElementIx) -> String {
        let (declaration, filters) = match self.g.target(r).first() {
            Some(Endpoint::Element(package)) if self.m(*package) == M::Package => {
                match self.rels(*package).split_first() {
                    Some((declaration, rest)) => {
                        let filters: Vec<String> = rest
                            .iter()
                            .filter_map(|f| self.related(*f))
                            .map(|x| format!("[{}]", self.expr(x)))
                            .collect();
                        (*declaration, filters.join(""))
                    }
                    None => (r, String::new()),
                }
            }
            _ => (r, String::new()),
        };
        let mut what = self.target(declaration);
        // a NamespaceImport, or a NamespaceExpose (SysML 8.2.2.26.2)
        if self.m(declaration).specializes(M::NamespaceImport) {
            what.push_str("::*");
        }
        if self.flag(declaration, Attr::IsRecursive) {
            what.push_str("::**");
        }
        format!("{what}{filters}")
    }

    /// RelationshipBody (KerML 8.2.3.1): the owned related elements that are not ends, and the
    /// annotating elements of the owned Annotations, in the order they were made.
    fn relationship_body(&self, r: ElementIx) -> Vec<Lines> {
        // only a Dependency has prefix metadata in its head (KerML 8.2.3.2); in the body of
        // any other relationship, metadata stays a member of it
        let prefixed = self.m(r) == M::Dependency;
        let mut parts: Vec<(ElementIx, Lines)> = Vec::new();
        for x in self.g.owned_related_elements(r) {
            if !self.is_end_of(r, *x) {
                parts.push((
                    *x,
                    self.element(*x, String::new(), Ctx::Namespace, M::Membership),
                ));
            }
        }
        for a in self.rels(r) {
            if self.m(*a) == M::Annotation && !(prefixed && self.prefix_annotation(r, *a).is_some())
            {
                if let Some(x) = self.related(*a) {
                    parts.push((
                        x,
                        self.element(x, String::new(), Ctx::Namespace, M::Membership),
                    ));
                }
            }
        }
        parts.sort_by_key(|(x, _)| x.index());
        parts.into_iter().map(|(_, l)| l).collect()
    }

    /// The type of a PrefixMetadataAnnotation of the relationship `r` (KerML 8.2.5.12), if `a` is
    /// one: an Annotation of `r` itself that owns a MetadataFeature that is only a typing.
    fn prefix_annotation(&self, r: ElementIx, a: ElementIx) -> Option<String> {
        if self.m(a) != M::Annotation || self.g.target(a) != [Endpoint::Element(r)] {
            return None;
        }
        let x = self.related(a)?;
        if !self.m(x).specializes(M::MetadataFeature)
            || self.set(x, Attr::DeclaredName)
            || self.set(x, Attr::DeclaredShortName)
        {
            return None;
        }
        match self.rels(x) {
            [t] if self.m(*t) == M::FeatureTyping => Some(self.target(*t)),
            _ => None,
        }
    }

    // ---- elements ----

    /// An element, after `lead` (its visibility, `member` or `return`), owned through a
    /// membership of metaclass `membership` in a body of `ctx`.
    fn element(&self, e: ElementIx, lead: String, ctx: Ctx, membership: M) -> Lines {
        let m = self.m(e);
        match m {
            M::Comment | M::Documentation | M::TextualRepresentation => {
                vec![words(&[&lead, &self.annotating(e)])]
            }
            M::Namespace | M::Package | M::LibraryPackage => self.package(e, lead),
            M::Dependency => self.dependency(e, lead),
            M::Specialization
            | M::Subclassification
            | M::FeatureTyping
            | M::Subsetting
            | M::Redefinition
            | M::Conjugation
            | M::Disjoining
            | M::FeatureInverting
            | M::TypeFeaturing => self.standalone(e, lead),
            M::MetadataFeature | M::MetadataUsage => self.metadata(e, lead),
            M::Multiplicity | M::MultiplicityRange => self.multiplicity(e, lead),
            // MetadataBodyFeature (KerML 8.2.5.12), MetadataBodyUsage (SysML 8.2.2.27)
            M::Feature | M::ReferenceUsage
                if ctx == Ctx::Metadata && membership == M::FeatureMembership =>
            {
                self.metadata_body_feature(e, lead)
            }
            _ if self.language == Language::SysML
                && (m.specializes(M::Definition) || m.specializes(M::Usage)) =>
            {
                self.sysml_element(e, lead, ctx, membership)
            }
            _ if m.specializes(M::Feature) => self.feature(e, lead, membership),
            _ => self.classifier(e, lead),
        }
    }

    /// Comment and Documentation (KerML 8.2.3.3.2), TextualRepresentation (8.2.3.3.3).
    fn annotating(&self, e: ElementIx) -> String {
        let id = self.identification(e);
        let body = comment(self.g.string(e, Attr::Body).unwrap_or(""));
        let about: Vec<String> = self
            .rels(e)
            .iter()
            .filter(|r| self.m(**r) == M::Annotation)
            .map(|r| self.target(*r))
            .collect();
        let locale = self
            .g
            .string(e, Attr::Locale)
            .map(|l| format!("locale {}", string(l)))
            .unwrap_or_default();
        match self.m(e) {
            M::Documentation => words(&["doc", &id, &locale, &body]),
            M::TextualRepresentation => {
                let language = string(self.g.string(e, Attr::Language).unwrap_or(""));
                let rep = if id.is_empty() {
                    String::new()
                } else {
                    format!("rep {id}")
                };
                words(&[&rep, "language", &language, &body])
            }
            _ => {
                let about = if about.is_empty() {
                    String::new()
                } else {
                    format!("about {}", about.join(", "))
                };
                let comment = if id.is_empty() && about.is_empty() {
                    String::new()
                } else {
                    words(&["comment", &id, &about])
                };
                words(&[&comment, &locale, &body])
            }
        }
    }

    /// The prefix metadata of an element: its leading OwningMemberships of a MetadataFeature that
    /// is only a typing (`#T`, KerML 8.2.5.12). Returns the text and how many relationships.
    fn prefix_metadata(&self, e: ElementIx) -> (String, usize) {
        self.prefix_metadata_from(e, 0)
    }

    /// The prefix metadata from the `from`-th owned relationship on, and the index after it.
    fn prefix_metadata_from(&self, e: ElementIx, from: usize) -> (String, usize) {
        let mut out = Vec::new();
        for r in &self.rels(e)[from.min(self.rels(e).len())..] {
            match self.prefix(*r) {
                Some(t) => out.push(format!("#{t}")),
                None => break,
            }
        }
        let n = from + out.len();
        (out.join(" "), n)
    }

    /// The type of a prefix metadata membership, if `r` is one.
    fn prefix(&self, r: ElementIx) -> Option<String> {
        if self.m(r) != M::OwningMembership || self.set(r, Attr::Visibility) {
            return None;
        }
        let x = self.related(r)?;
        if !self.m(x).specializes(M::MetadataFeature)
            || self.set(x, Attr::DeclaredName)
            || self.set(x, Attr::DeclaredShortName)
        {
            return None;
        }
        match self.rels(x) {
            [t] if self.m(*t) == M::FeatureTyping => Some(self.target(*t)),
            _ => None,
        }
    }

    /// Namespace (8.2.3.4.1), Package and LibraryPackage (8.2.5.13).
    fn package(&self, e: ElementIx, lead: String) -> Lines {
        let (prefix, n) = self.prefix_metadata(e);
        let id = self.identification(e);
        let head = match self.m(e) {
            M::Namespace => words(&[&lead, &prefix, "namespace", &id]),
            M::Package => words(&[&lead, &prefix, "package", &id]),
            _ => {
                let standard = if self.flag(e, Attr::IsStandard) {
                    "standard"
                } else {
                    ""
                };
                words(&[&lead, standard, "library", &prefix, "package", &id])
            }
        };
        let members = self.member_list(e, n, Ctx::Namespace);
        if members.is_empty() {
            vec![format!("{head} {{}}")]
        } else {
            block(head, members)
        }
    }

    /// Dependency (KerML 8.2.3.2).
    fn dependency(&self, e: ElementIx, lead: String) -> Lines {
        let prefix: Vec<String> = self
            .rels(e)
            .iter()
            .filter_map(|a| self.prefix_annotation(e, *a))
            .map(|t| format!("#{t}"))
            .collect();
        let id = self.identification(e);
        let from = if id.is_empty() {
            String::new()
        } else {
            format!("{id} from")
        };
        let ends = |list: &[Endpoint]| {
            list.iter()
                .map(|x| self.end(x))
                .collect::<Vec<_>>()
                .join(", ")
        };
        let head = words(&[
            &lead,
            &prefix.join(" "),
            "dependency",
            &from,
            &ends(self.g.source(e)),
            "to",
            &ends(self.g.target(e)),
        ]);
        block(head, self.relationship_body(e))
    }

    /// The relationships written as members (KerML 8.2.4.1.2–8.2.4.1.4, 8.2.4.2.2, 8.2.4.3.2–
    /// 8.2.4.3.7): their identification, then their ends.
    fn standalone(&self, e: ElementIx, lead: String) -> Lines {
        let id = self.identification(e);
        let source = self
            .g
            .source(e)
            .first()
            .map(|x| self.end(x))
            .unwrap_or_default();
        let target = self.target(e);
        let named = |keyword: &str| {
            if id.is_empty() {
                String::new()
            } else {
                format!("{keyword} {id}")
            }
        };
        let head = match self.m(e) {
            M::Specialization => {
                words(&[&named("specialization"), "subtype", &source, ":>", &target])
            }
            M::Subclassification => words(&[
                &named("specialization"),
                "subclassifier",
                &source,
                ":>",
                &target,
            ]),
            M::FeatureTyping => words(&[&named("specialization"), "typing", &source, ":", &target]),
            M::Subsetting => words(&[&named("specialization"), "subset", &source, ":>", &target]),
            M::Redefinition => words(&[
                &named("specialization"),
                "redefinition",
                &source,
                ":>>",
                &target,
            ]),
            M::Conjugation => words(&[&named("conjugation"), "conjugate", &source, "~", &target]),
            M::Disjoining => words(&[&named("disjoining"), "disjoint", &source, "from", &target]),
            M::FeatureInverting => words(&[&named("inverting"), "inverse", &source, "of", &target]),
            _ => {
                let of = if id.is_empty() {
                    String::new()
                } else {
                    format!("{id} of")
                };
                words(&["featuring", &of, &source, "by", &target])
            }
        };
        block(words(&[&lead, &head]), self.relationship_body(e))
    }

    /// Multiplicity (KerML 8.2.5.11): MultiplicitySubset or MultiplicityRange as a member.
    fn multiplicity(&self, e: ElementIx, lead: String) -> Lines {
        let id = self.identification(e);
        let (spec, from) = if self.m(e) == M::MultiplicityRange {
            let n = self
                .rels(e)
                .iter()
                .take_while(|r| self.m(**r) == M::OwningMembership && self.is_bound(**r))
                .count();
            (self.bounds(e), n)
        } else {
            match self.rels(e).first() {
                Some(r) if self.m(*r) == M::Subsetting => (format!(":> {}", self.target(*r)), 1),
                _ => (String::new(), 0),
            }
        };
        let head = words(&[&lead, "multiplicity", &id, &spec]);
        block(head, self.member_list(e, from, Ctx::Type))
    }

    /// Whether an owned relationship of a range is one of its bounds.
    fn is_bound(&self, r: ElementIx) -> bool {
        self.related(r)
            .is_some_and(|x| self.m(x).specializes(M::Expression))
    }

    /// MultiplicityBounds (KerML 8.2.5.11): `[upper]` or `[lower..upper]`.
    fn bounds(&self, range: ElementIx) -> String {
        let bounds: Vec<String> = self
            .rels(range)
            .iter()
            .filter(|r| self.is_bound(**r))
            .filter_map(|r| self.related(*r))
            .map(|x| self.expr(x))
            .collect();
        format!("[{}]", bounds.join(".."))
    }

    /// The classifier-like types (KerML 8.2.4.1.1, 8.2.4.2.1, 8.2.5.1–8.2.5.12).
    fn classifier(&self, e: ElementIx, lead: String) -> Lines {
        let m = self.m(e);
        let keyword = match m {
            M::Type => "type",
            M::Classifier => "classifier",
            M::DataType => "datatype",
            M::Class => "class",
            M::Structure => "struct",
            M::Association => "assoc",
            M::AssociationStructure => "assoc struct",
            M::Behavior => "behavior",
            M::Function => "function",
            M::Predicate => "predicate",
            M::Interaction => "interaction",
            M::Metaclass => "metaclass",
            _ => "classifier",
        };
        let abstract_ = if self.flag(e, Attr::IsAbstract) {
            "abstract"
        } else {
            ""
        };
        let (prefix, n) = self.prefix_metadata(e);
        let all = if self.flag(e, Attr::IsSufficient) {
            "all"
        } else {
            ""
        };
        let (declaration, from) = self.declaration(e, n);
        let head = words(&[
            &lead,
            abstract_,
            &prefix,
            keyword,
            all,
            &self.identification(e),
            &declaration,
        ]);
        let ctx = if matches!(m, M::Function | M::Predicate) {
            Ctx::Function
        } else {
            Ctx::Type
        };
        block(head, self.member_list(e, from, ctx))
    }

    /// The owned relationships of a declaration from the `from`-th on, as text, and the index of
    /// the first that is a member of its body: specializations, conjugation, multiplicity,
    /// `ordered` and `nonunique`, the relationship parts, chains and the value (KerML 8.2.4.1.1,
    /// 8.2.4.3.1, 8.2.5.10).
    fn declaration(&self, e: ElementIx, from: usize) -> (String, usize) {
        let rels = self.rels(e);
        let mut parts: Vec<String> = Vec::new();
        let mut i = from;
        let mut multiplicity = false;
        let mut flags_written = false;
        let feature = self.m(e).specializes(M::Feature);
        // where an owned multiplicity may still come: in a type or classifier before its
        // specializations (KerML 8.2.4.1.1, 8.2.4.2.1), in a feature before its relationship
        // parts and value (8.2.4.3.1)
        let mut multiplicity_allowed = true;
        let flags = || {
            let ordered = if self.flag(e, Attr::IsOrdered) {
                "ordered"
            } else {
                ""
            };
            let nonunique = if self.flag(e, Attr::IsUnique) {
                ""
            } else {
                "nonunique"
            };
            words(&[ordered, nonunique])
        };
        while i < rels.len() {
            let r = rels[i];
            let rm = self.m(r);
            // the consecutive relationships of one kind, as one list
            let run = |m: M| {
                rels[i..]
                    .iter()
                    .take_while(|x| self.m(**x) == m)
                    .copied()
                    .collect::<Vec<_>>()
            };
            let list = |run: &[ElementIx]| {
                run.iter()
                    .map(|x| {
                        if self.m(*x) == M::ConjugatedPortTyping {
                            format!("~{}", self.target(*x))
                        } else {
                            self.target(*x)
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(", ")
            };
            let keyword = match rm {
                M::Specialization => Some(":>"),
                M::Subclassification => Some(":>"),
                M::FeatureTyping => Some(":"),
                // ConjugatedPortTyping (SysML 8.2.2.12): `~` and the port definition
                M::ConjugatedPortTyping => Some(":"),
                M::Subsetting => Some(":>"),
                M::ReferenceSubsetting => Some("::>"),
                M::CrossSubsetting => Some("=>"),
                M::Redefinition => Some(":>>"),
                M::Conjugation => Some("~"),
                M::Disjoining => Some("disjoint from"),
                M::Unioning => Some("unions"),
                M::Intersecting => Some("intersects"),
                M::Differencing => Some("differences"),
                M::FeatureInverting => Some("inverse of"),
                M::TypeFeaturing => Some("featured by"),
                _ => None,
            };
            let relationship_part = matches!(
                rm,
                M::Disjoining
                    | M::Unioning
                    | M::Intersecting
                    | M::Differencing
                    | M::FeatureInverting
                    | M::TypeFeaturing
                    | M::FeatureChaining
            );
            if feature && relationship_part && !flags_written {
                parts.push(flags());
                flags_written = true;
            }
            if relationship_part || (!feature && keyword.is_some()) {
                multiplicity_allowed = false;
            }
            if let Some(k) = keyword {
                let run = run(rm);
                // Only `ReferenceSubsetting`, `CrossSubsetting`, `Conjugation` and
                // `FeatureInverting` take one target each.
                let single = matches!(
                    rm,
                    M::ReferenceSubsetting
                        | M::CrossSubsetting
                        | M::Conjugation
                        | M::FeatureInverting
                );
                let take = if single { 1 } else { run.len() };
                parts.push(format!("{k} {}", list(&run[..take])));
                i += take;
                continue;
            }
            match rm {
                M::FeatureChaining => {
                    let run = run(M::FeatureChaining);
                    let chain: Vec<String> = run.iter().map(|x| self.target(*x)).collect();
                    parts.push(format!("chains {}", chain.join(".")));
                    i += run.len();
                }
                M::OwningMembership
                    if multiplicity_allowed && !multiplicity && self.is_owned_multiplicity(r) =>
                {
                    let range = self.related(r).unwrap();
                    parts.push(self.bounds(range));
                    multiplicity = true;
                    if feature && !flags_written {
                        parts.push(flags());
                        flags_written = true;
                    }
                    i += 1;
                }
                M::FeatureValue => {
                    if feature && !flags_written {
                        parts.push(flags());
                        flags_written = true;
                    }
                    parts.push(self.value(r));
                    i += 1;
                    // the value is the last part of a declaration (KerML 8.2.4.3.1)
                    break;
                }
                _ => break,
            }
        }
        if feature && !flags_written {
            parts.push(flags());
        }
        let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
        (words(&parts), i)
    }

    /// Whether an owned relationship is an OwnedMultiplicity (KerML 8.2.5.11): an OwningMembership
    /// of an unnamed MultiplicityRange with only its bounds.
    fn is_owned_multiplicity(&self, r: ElementIx) -> bool {
        if self.set(r, Attr::Visibility) {
            return false;
        }
        self.related(r).is_some_and(|x| {
            self.m(x) == M::MultiplicityRange
                && !self.set(x, Attr::DeclaredName)
                && !self.set(x, Attr::DeclaredShortName)
                && self.rels(x).iter().all(|b| self.is_bound(*b))
        })
    }

    /// FeatureValue (KerML 8.2.5.10).
    fn value(&self, r: ElementIx) -> String {
        let op = match (self.flag(r, Attr::IsDefault), self.flag(r, Attr::IsInitial)) {
            (true, true) => "default :=",
            (true, false) => "default =",
            (false, true) => ":=",
            (false, false) => "=",
        };
        let x = self.related(r).map(|x| self.expr(x)).unwrap_or_default();
        format!("{op} {x}")
    }

    /// The features (KerML 8.2.4.3.1, 8.2.5.5–8.2.5.9).
    fn feature(&self, e: ElementIx, lead: String, membership: M) -> Lines {
        let m = self.m(e);
        let mut prefix: Vec<String> = Vec::new();
        let mut start = 0;
        if self.flag(e, Attr::IsEnd) {
            if self.flag(e, Attr::IsConstant) {
                prefix.push("const".into());
            }
            prefix.push("end".into());
            // OwnedCrossFeatureMember (KerML 8.2.4.3.1): a feature declared between `end` and
            // `feature`, with its own prefix and declaration.
            if let Some(cross) = self.cross_feature(e) {
                prefix.push(cross);
                start = 1;
            }
        } else {
            let direction = self.enumeration(e, Attr::Direction);
            // The parameter of a ReturnParameterMembership is `out` (KerML 8.3.4.7.8), which the
            // lowering sets.
            let implied_out =
                membership == M::ReturnParameterMembership && direction == Some("out");
            if let Some(d) = direction.filter(|_| !implied_out) {
                prefix.push(d.into());
            }
            prefix.push(self.basic_prefix(e));
        }
        let (metadata, n) = self.prefix_metadata_from(e, start);
        let keyword = match m {
            M::Step => "step",
            M::Expression => "expr",
            M::BooleanExpression => "bool",
            M::Invariant => {
                if self.flag(e, Attr::IsNegated) {
                    "inv false"
                } else {
                    "inv"
                }
            }
            M::Connector => "connector",
            M::BindingConnector => "binding",
            M::Succession => "succession",
            M::Flow => "flow",
            M::SuccessionFlow => "succession flow",
            _ => "feature",
        };
        let all = if self.flag(e, Attr::IsSufficient) {
            "all"
        } else {
            ""
        };
        let (declaration, mut from) = self.declaration(e, n);
        let declaration = words(&[all, &self.identification(e), &declaration]);
        let ends: Vec<ElementIx> =
            if matches!(m, M::Connector | M::BindingConnector | M::Succession) {
                self.rels(e)[from..]
                    .iter()
                    .take_while(|r| self.is_connector_end(**r))
                    .copied()
                    .collect()
            } else {
                Vec::new()
            };
        from += ends.len();
        let connection = match m {
            M::Connector | M::BindingConnector | M::Succession if !ends.is_empty() => {
                let ends: Vec<String> = ends.iter().map(|r| self.connector_end(*r)).collect();
                match (m, ends.as_slice()) {
                    (M::BindingConnector, [a, b]) => format!("of {a} = {b}"),
                    (M::Succession, [a, b]) => format!("first {a} then {b}"),
                    (M::Connector, [a, b]) => format!("from {a} to {b}"),
                    _ => format!("({})", ends.join(", ")),
                }
            }
            _ => String::new(),
        };
        let mut flow = String::new();
        if matches!(m, M::Flow | M::SuccessionFlow) {
            // `of` PayloadFeatureMember, then `from` and `to` its FlowEnds (KerML 8.2.5.9.2)
            if let Some(r) = self.rels(e).get(from) {
                if self.m(*r) == M::FeatureMembership
                    && self
                        .related(*r)
                        .is_some_and(|x| self.m(x) == M::PayloadFeature)
                {
                    flow = format!("of {}", self.payload(self.related(*r).unwrap()));
                    from += 1;
                }
            }
            let flow_ends: Vec<ElementIx> = self.rels(e)[from..]
                .iter()
                .take_while(|r| self.is_flow_end(**r))
                .copied()
                .collect();
            if let [a, b] = flow_ends.as_slice() {
                flow = words(&[&flow, "from", &self.flow_end(*a), "to", &self.flow_end(*b)]);
                from += 2;
            }
        }
        let prefix: Vec<&str> = prefix.iter().map(String::as_str).collect();
        let head = words(&[
            &lead,
            &words(&prefix),
            &metadata,
            keyword,
            &declaration,
            &connection,
            &flow,
        ]);
        let ctx = if matches!(m, M::Expression | M::BooleanExpression | M::Invariant) {
            Ctx::Function
        } else {
            Ctx::Type
        };
        block(head, self.member_list(e, from, ctx))
    }

    /// BasicFeaturePrefix (KerML 8.2.4.3.1) after the direction: `derived`, `abstract`,
    /// `composite` or `portion`, `var` or `const`.
    fn basic_prefix(&self, e: ElementIx) -> String {
        let mut out = Vec::new();
        if self.flag(e, Attr::IsDerived) {
            out.push("derived");
        }
        if self.flag(e, Attr::IsAbstract) {
            out.push("abstract");
        }
        if self.flag(e, Attr::IsComposite) {
            out.push("composite");
        } else if self.flag(e, Attr::IsPortion) {
            out.push("portion");
        }
        if self.flag(e, Attr::IsConstant) {
            out.push("const");
        } else if self.flag(e, Attr::IsVariable) {
            out.push("var");
        }
        out.join(" ")
    }

    /// The OwnedCrossFeature of an end feature, as written: its direction and basic prefix, and
    /// its declaration (KerML 8.2.4.3.1). It is the end's first owned relationship, an
    /// OwningMembership of a plain feature.
    fn cross_feature(&self, e: ElementIx) -> Option<String> {
        let r = *self.rels(e).first()?;
        let x = self.related(r)?;
        let plain = matches!(self.m(x), M::Feature | M::ReferenceUsage);
        if self.m(r) != M::OwningMembership
            || self.set(r, Attr::Visibility)
            || !plain
            || self.prefix(r).is_some()
        {
            return None;
        }
        // a cross feature is only a declaration: no body member after it
        let (declaration, end) = self.declaration(x, 0);
        if end < self.rels(x).len() {
            return None;
        }
        let direction = self.enumeration(x, Attr::Direction).unwrap_or("");
        Some(words(&[
            direction,
            &self.basic_prefix(x),
            &self.identification(x),
            &declaration,
        ]))
    }

    /// Whether `r` is a ConnectorEndMember (KerML 8.2.5.5.1): an EndFeatureMembership of an end
    /// with nothing but a name, a cross multiplicity and its reference subsetting.
    fn is_connector_end(&self, r: ElementIx) -> bool {
        if self.m(r) != M::EndFeatureMembership || self.set(r, Attr::Visibility) {
            return false;
        }
        let Some(end) = self.related(r) else {
            return false;
        };
        let rels = self.rels(end);
        let cross = rels
            .first()
            .is_some_and(|x| self.m(*x) == M::OwningMembership);
        let rest = &rels[usize::from(cross)..];
        matches!(rest, [x] if self.m(*x) == M::ReferenceSubsetting)
            && !self.set(end, Attr::DeclaredShortName)
    }

    /// Whether `r` is a FlowEndMember (KerML 8.2.5.9.2): an EndFeatureMembership of a FlowEnd
    /// with at most its reference subsetting and its flow feature.
    fn is_flow_end(&self, r: ElementIx) -> bool {
        if self.m(r) != M::EndFeatureMembership || self.set(r, Attr::Visibility) {
            return false;
        }
        self.related(r).is_some_and(|end| {
            self.m(end) == M::FlowEnd
                && !self.set(end, Attr::DeclaredName)
                && self
                    .rels(end)
                    .iter()
                    .all(|x| matches!(self.m(*x), M::ReferenceSubsetting | M::FeatureMembership))
        })
    }

    /// ConnectorEnd (KerML 8.2.5.5.1): its cross multiplicity, its name before `references`, and
    /// what it references.
    fn connector_end(&self, r: ElementIx) -> String {
        let Some(end) = self.related(r) else {
            return String::new();
        };
        let mut parts = Vec::new();
        for x in self.rels(end) {
            match self.m(*x) {
                M::OwningMembership => {
                    // OwnedCrossMultiplicityMember: a Feature with an OwnedMultiplicity
                    if let Some(range) = self
                        .related(*x)
                        .and_then(|cross| self.rels(cross).first().copied())
                        .and_then(|m| self.related(m))
                    {
                        parts.push(self.bounds(range));
                    }
                }
                M::ReferenceSubsetting => {
                    if let Some(n) = self.g.string(end, Attr::DeclaredName) {
                        parts.push(format!("{} ::>", self.name(n)));
                    }
                    parts.push(self.target(*x));
                }
                _ => {}
            }
        }
        parts.join(" ")
    }

    /// FlowEnd (KerML 8.2.5.9.2): what its reference subsetting names, then `.` and the feature
    /// its flow feature redefines.
    fn flow_end(&self, r: ElementIx) -> String {
        let Some(end) = self.related(r) else {
            return String::new();
        };
        let mut out = Vec::new();
        for x in self.rels(end) {
            match self.m(*x) {
                M::ReferenceSubsetting => out.push(self.target(*x)),
                M::FeatureMembership => {
                    if let Some(f) = self.related(*x) {
                        if let Some(redef) = self.rels(f).first() {
                            out.push(self.target(*redef));
                        }
                    }
                }
                _ => {}
            }
        }
        out.join(".")
    }

    /// PayloadFeature (KerML 8.2.5.9.2): `T`, `T [m]` or `[m] T` for a payload that is only typed,
    /// else its declaration, which an empty identification may start (`: T`).
    fn payload(&self, p: ElementIx) -> String {
        let rels = self.rels(p);
        let named = self.set(p, Attr::DeclaredName) || self.set(p, Attr::DeclaredShortName);
        let typing = |r: &ElementIx| self.m(*r) == M::FeatureTyping;
        let range = |r: &ElementIx| self.is_owned_multiplicity(*r);
        if !named {
            match rels {
                [t] if typing(t) => return self.target(*t),
                [t, m] if typing(t) && range(m) => {
                    return format!(
                        "{} {}",
                        self.target(*t),
                        self.bounds(self.related(*m).unwrap())
                    )
                }
                [m, t] if typing(t) && range(m) => {
                    return format!(
                        "{} {}",
                        self.bounds(self.related(*m).unwrap()),
                        self.target(*t)
                    )
                }
                _ => {}
            }
        }
        let (declaration, _) = self.declaration(p, 0);
        words(&[&self.identification(p), &declaration])
    }

    /// MetadataFeature (KerML 8.2.5.12): `@` its typing, or `metadata` its name and typing, its
    /// `about` annotations, and its body.
    fn metadata(&self, e: ElementIx, lead: String) -> Lines {
        let (prefix, n) = self.prefix_metadata(e);
        let rels = self.rels(e);
        let id = self.identification(e);
        let mut i = n;
        let typing = match rels.get(i) {
            Some(t) if self.m(*t) == M::FeatureTyping => {
                i += 1;
                self.target(*t)
            }
            _ => String::new(),
        };
        let about: Vec<String> = rels[i..]
            .iter()
            .take_while(|r| self.m(**r) == M::Annotation)
            .map(|r| self.target(*r))
            .collect();
        i += about.len();
        let about = if about.is_empty() {
            String::new()
        } else {
            format!("about {}", about.join(", "))
        };
        let head = if id.is_empty() {
            words(&[&lead, &prefix, &format!("@{typing}"), &about])
        } else {
            words(&[&lead, &prefix, "metadata", &id, ":", &typing, &about])
        };
        block(head, self.member_list(e, i, Ctx::Metadata))
    }

    /// MetadataBodyFeature (KerML 8.2.5.12): `:>>` what it redefines, its other specializations,
    /// its value and its body.
    fn metadata_body_feature(&self, e: ElementIx, lead: String) -> Lines {
        let rels = self.rels(e);
        let (redefined, from) = match rels.first() {
            Some(r) if self.m(*r) == M::Redefinition => (self.target(*r), 1),
            _ => (String::new(), 0),
        };
        let (declaration, from) = self.declaration(e, from);
        let head = words(&[&lead, ":>>", &redefined, &declaration]);
        block(head, self.member_list(e, from, Ctx::Metadata))
    }

    // ---- expressions (KerML 8.2.5.8) ----

    /// The arguments of an expression: the values of its input parameters, in order.
    fn arguments(&self, e: ElementIx) -> Vec<ElementIx> {
        self.rels(e)
            .iter()
            .filter(|r| self.m(**r) == M::ParameterMembership)
            .filter_map(|r| self.related(*r))
            .collect()
    }

    /// The value of a parameter: the expression of its FeatureValue.
    fn argument(&self, p: ElementIx) -> Option<ElementIx> {
        self.rels(p)
            .iter()
            .find(|r| self.m(**r) == M::FeatureValue)
            .and_then(|r| self.related(*r))
    }

    /// The text of the value of a parameter, in parentheses unless it is atomic.
    fn operand(&self, p: ElementIx) -> String {
        self.argument(p).map(|x| self.paren(x)).unwrap_or_default()
    }

    /// An ArgumentExpressionMember's operand: the expression its reference owns
    /// (KerML 8.2.5.8.1).
    fn expression_operand(&self, p: ElementIx) -> String {
        let Some(reference) = self.argument(p) else {
            return String::new();
        };
        match self.wrapped(reference) {
            Some(x) => self.paren(x),
            None => self.paren(reference),
        }
    }

    /// The expression an ArgumentExpressionMember's FeatureReferenceExpression owns, if
    /// `reference` is one: a FeatureMembership of an expression other than a plain Expression,
    /// which is a body (BodyExpression, 8.2.5.8.3).
    fn wrapped(&self, reference: ElementIx) -> Option<ElementIx> {
        if self.m(reference) != M::FeatureReferenceExpression {
            return None;
        }
        let r = *self.rels(reference).first()?;
        let x = self.related(r)?;
        (self.m(r) == M::FeatureMembership && self.m(x) != M::Expression).then_some(x)
    }

    /// An expression in parentheses, unless it is a literal or a name.
    fn paren(&self, x: ElementIx) -> String {
        let text = self.expr(x);
        let atomic = matches!(
            self.m(x),
            M::LiteralBoolean
                | M::LiteralString
                | M::LiteralInteger
                | M::LiteralRational
                | M::LiteralInfinity
                | M::NullExpression
        ) || (self.m(x) == M::FeatureReferenceExpression
            && self
                .rels(x)
                .first()
                .is_some_and(|r| self.m(*r) == M::Membership));
        if atomic {
            text
        } else {
            format!("({text})")
        }
    }

    /// The type a TypeReferenceMember or TypeResultMember names (KerML 8.2.5.8.1).
    fn type_reference(&self, p: ElementIx) -> String {
        self.rels(p)
            .iter()
            .find(|r| self.m(**r) == M::FeatureTyping)
            .map(|r| self.target(*r))
            .unwrap_or_default()
    }

    /// The items of a sequence `a, b, c`: the first argument, and the rest flattened from the
    /// second when it is itself a sequence (KerML 8.2.5.8.2).
    fn items(&self, e: ElementIx) -> Vec<String> {
        let args = self.arguments(e);
        let mut out: Vec<String> = args.first().map(|a| self.operand(*a)).into_iter().collect();
        if let Some(second) = args.get(1) {
            out.extend(self.rest(*second));
        }
        out
    }

    /// The items a sequence argument stands for.
    fn rest(&self, p: ElementIx) -> Vec<String> {
        match self.argument(p) {
            Some(x)
                if self.m(x) == M::OperatorExpression
                    && self.g.string(x, Attr::Operator) == Some(",") =>
            {
                self.items(x)
            }
            Some(_) => vec![self.operand(p)],
            None => Vec::new(),
        }
    }

    /// An expression as text.
    fn expr(&self, x: ElementIx) -> String {
        let m = self.m(x);
        let op = self.g.string(x, Attr::Operator).unwrap_or("");
        match m {
            M::LiteralBoolean => {
                if self.flag(x, Attr::Value) {
                    "true".into()
                } else {
                    "false".into()
                }
            }
            M::LiteralString => string(self.g.string(x, Attr::Value).unwrap_or("")),
            M::LiteralInteger => match self.g.values(x, Attr::Value).next() {
                Some(Value::Integer(v)) => v.to_string(),
                _ => "0".into(),
            },
            M::LiteralRational => match self.g.values(x, Attr::Value).next() {
                Some(Value::Real(v)) => {
                    let text = v.to_string();
                    if text.contains(['.', 'e', 'E']) {
                        text
                    } else {
                        format!("{text}.0")
                    }
                }
                _ => "0.0".into(),
            },
            M::LiteralInfinity => "*".into(),
            M::NullExpression => "null".into(),
            M::FeatureReferenceExpression => self.reference(x),
            M::MetadataAccessExpression => {
                let name = self
                    .rels(x)
                    .first()
                    .map(|r| self.target(*r))
                    .unwrap_or_default();
                format!("{name}.metadata")
            }
            M::FeatureChainExpression => {
                let args = self.arguments(x);
                let source = args.first().map(|a| self.operand(*a)).unwrap_or_default();
                let target = self
                    .rels(x)
                    .iter()
                    .find_map(|r| match self.m(*r) {
                        M::Membership => Some(self.target(*r)),
                        M::OwningMembership => self.related(*r).map(|c| self.chain(c)),
                        _ => None,
                    })
                    .unwrap_or_default();
                format!("{source}.{target}")
            }
            M::CollectExpression | M::SelectExpression => {
                let args = self.arguments(x);
                let source = args.first().map(|a| self.operand(*a)).unwrap_or_default();
                let body = args
                    .get(1)
                    .and_then(|a| self.argument(*a))
                    .map(|b| self.expr(b))
                    .unwrap_or_default();
                let dot = if m == M::CollectExpression { "." } else { ".?" };
                format!("{source}{dot}{body}")
            }
            M::IndexExpression => {
                let items = self.items(x);
                let (first, rest) = items.split_first().map_or(("", &[][..]), |(f, r)| (f, r));
                format!("{first}#({})", rest.join(", "))
            }
            M::InvocationExpression => self.invocation(x),
            M::TriggerInvocationExpression => self.trigger(x),
            M::ConstructorExpression => {
                let name = self
                    .rels(x)
                    .first()
                    .map(|r| match self.m(*r) {
                        M::OwningMembership => {
                            self.related(*r).map(|c| self.chain(c)).unwrap_or_default()
                        }
                        _ => self.target(*r),
                    })
                    .unwrap_or_default();
                let result = self
                    .rels(x)
                    .iter()
                    .find(|r| self.m(**r) == M::ReturnParameterMembership)
                    .and_then(|r| self.related(*r));
                let args = result.map(|f| self.argument_list(f, 0)).unwrap_or_default();
                format!("new {name}({args})")
            }
            M::OperatorExpression => self.operator(x, op),
            _ => String::new(),
        }
    }

    /// FeatureReferenceExpression (KerML 8.2.5.8.3): a name, an owned chain, or a body.
    fn reference(&self, x: ElementIx) -> String {
        let Some(r) = self.rels(x).first() else {
            return String::new();
        };
        match self.m(*r) {
            M::Membership => self.target(*r),
            M::OwningMembership => self.related(*r).map(|c| self.chain(c)).unwrap_or_default(),
            M::FeatureMembership => {
                let Some(body) = self.related(*r) else {
                    return "{}".into();
                };
                if self.m(body) != M::Expression {
                    return self.paren(body);
                }
                let members = self.member_list(body, 0, Ctx::Function);
                if members.is_empty() {
                    "{ }".into()
                } else if self.rels(body).iter().any(|r| self.has_comment(*r))
                    || members.iter().any(|m| {
                        m.len() > 1
                            || m.iter().any(|l| {
                                l.contains('\n') || self.original.is_some_and(|o| o.ends_in_note(l))
                            })
                    })
                {
                    // a comment keeps its lines, which its body rules need (KerML 8.2.3.3.2),
                    // a member with a body has lines of its own, and a note copied from the
                    // source ends its line (8.2.2.1), so the body is a block
                    braced(members)
                } else {
                    let members: Vec<String> = members.into_iter().flatten().collect();
                    format!("{{ {} }}", members.join(" "))
                }
            }
            _ => String::new(),
        }
    }

    /// ArgumentList (KerML 8.2.5.8.3): the input parameters of `e` from the `from`-th on,
    /// positional or named.
    fn argument_list(&self, e: ElementIx, from: usize) -> String {
        self.rels(e)
            .iter()
            .filter(|r| self.m(**r) == M::ParameterMembership)
            .skip(from)
            .filter_map(|r| self.related(*r))
            .map(|p| {
                let named = self
                    .rels(p)
                    .iter()
                    .find(|r| self.m(**r) == M::Redefinition)
                    .map(|r| self.target(*r));
                match named {
                    Some(n) => format!("{n} = {}", self.expr_of(p)),
                    None => self.expr_of(p),
                }
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    /// The text of a parameter's value, without parentheses of its own.
    fn expr_of(&self, p: ElementIx) -> String {
        self.argument(p).map(|x| self.expr(x)).unwrap_or_default()
    }

    /// InvocationExpression (KerML 8.2.5.8.3) and FunctionOperationExpression (8.2.5.8.2).
    fn invocation(&self, x: ElementIx) -> String {
        let rels = self.rels(x);
        let Some(first) = rels.first() else {
            return String::new();
        };
        let name_of = |r: ElementIx| match self.m(r) {
            M::OwningMembership => self.related(r).map(|c| self.chain(c)).unwrap_or_default(),
            _ => self.target(r),
        };
        if self.m(*first) != M::ParameterMembership {
            return format!("{}({})", name_of(*first), self.argument_list(x, 0));
        }
        // `primary -> name` and a body, a function reference or an argument list
        let source = self
            .related(*first)
            .map(|p| self.operand(p))
            .unwrap_or_default();
        let name = rels.get(1).map(|r| name_of(*r)).unwrap_or_default();
        let after: Vec<ElementIx> = rels[2.min(rels.len())..]
            .iter()
            .filter(|r| self.m(**r) == M::ParameterMembership)
            .filter_map(|r| self.related(*r))
            .collect();
        if let [p] = after.as_slice() {
            let body = self
                .argument(*p)
                .filter(|v| self.m(*v) == M::FeatureReferenceExpression)
                .and_then(|v| {
                    let r = *self.rels(v).first()?;
                    let inner = self.related(r)?;
                    (self.m(r) == M::FeatureMembership && self.m(inner) == M::Expression)
                        .then_some((v, inner))
                });
            if let Some((v, inner)) = body {
                // FunctionReferenceArgumentMember: an Expression that is only typed by the
                // function named; else a BodyArgumentMember (KerML 8.2.5.8.2)
                return match self.rels(inner) {
                    [t] if self.m(*t) == M::FeatureTyping => {
                        format!("{source}->{name} {}", self.target(*t))
                    }
                    _ => format!("{source}->{name} {}", self.expr(v)),
                };
            }
        }
        format!("{source}->{name}({})", self.argument_list(x, 1))
    }

    /// OperatorExpression (KerML 8.2.5.8.1).
    fn operator(&self, x: ElementIx, op: &str) -> String {
        let args = self.arguments(x);
        match op {
            "if" => {
                let c = args.first().map(|a| self.operand(*a)).unwrap_or_default();
                let a = args
                    .get(1)
                    .map(|a| self.expression_operand(*a))
                    .unwrap_or_default();
                let b = args
                    .get(2)
                    .map(|a| self.expression_operand(*a))
                    .unwrap_or_default();
                format!("if {c} ? {a} else {b}")
            }
            "," => format!("({})", self.items(x).join(", ")),
            "[" => {
                let items = self.items(x);
                let (first, rest) = items.split_first().map_or(("", &[][..]), |(f, r)| (f, r));
                format!("{first}[{}]", rest.join(", "))
            }
            "all" => format!(
                "all {}",
                args.first()
                    .map(|p| self.type_reference(*p))
                    .unwrap_or_default()
            ),
            "istype" | "hastype" | "@" | "as" | "@@" | "meta" => {
                // ClassificationExpression: the operand, if any, then the type, which a cast
                // has as its result.
                let cast = matches!(op, "as" | "meta");
                let (operand, typed) = match args.as_slice() {
                    [o, t] => (Some(*o), Some(*t)),
                    [one] if !cast => (None, Some(*one)),
                    [one] => (Some(*one), None),
                    _ => (None, None),
                };
                let ty = if cast {
                    self.rels(x)
                        .iter()
                        .find(|r| self.m(**r) == M::ReturnParameterMembership)
                        .and_then(|r| self.related(*r))
                        .map(|f| self.type_reference(f))
                        .unwrap_or_default()
                } else {
                    typed.map(|t| self.type_reference(t)).unwrap_or_default()
                };
                let operand = operand
                    .map(|o| match self.argument(o) {
                        Some(v) if self.m(v) == M::MetadataAccessExpression => self
                            .rels(v)
                            .first()
                            .map(|r| self.target(*r))
                            .unwrap_or_default(),
                        _ => self.operand(o),
                    })
                    .unwrap_or_default();
                words(&[&operand, op, &ty])
            }
            _ => match args.as_slice() {
                [a] => {
                    let space = if op.chars().all(char::is_alphabetic) {
                        " "
                    } else {
                        ""
                    };
                    format!("{op}{space}{}", self.operand(*a))
                }
                [a, b] => {
                    let conditional = matches!(op, "??" | "or" | "and" | "implies");
                    let b = if conditional {
                        self.expression_operand(*b)
                    } else {
                        self.operand(*b)
                    };
                    format!("{} {op} {b}", self.operand(*a))
                }
                _ => String::new(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    #[test]
    fn an_import_of_an_empty_filter_package_is_printed_without_a_panic() {
        // a graph no text gives: a NamespaceImport whose FilterPackage owns nothing
        let mut g = Graph::new();
        let mut n = 0u128;
        let mut id = || {
            n += 1;
            uuid::Uuid::from_u128(n)
        };
        let root = g.add(M::Namespace, id()).unwrap();
        let import = g.add(M::NamespaceImport, id()).unwrap();
        g.add_owned_relationship(root, import);
        let package = g.add(M::Package, id()).unwrap();
        g.add_owned_related_element(import, package);
        g.add_target(import, Endpoint::Element(package));
        assert_eq!(print(&g, root, Language::KerML), "public import ::*;\n");
    }
}
