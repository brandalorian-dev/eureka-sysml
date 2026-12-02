// SPDX-License-Identifier: Apache-2.0
//! The Root layer (KerML 8.2.3), and the namespace members, which every body shares.

use super::expressions::{at_expression, expression, qualified_name_len};
use super::names::{body, identification, qualified_name};
use super::{at_qualified_name, core, is_name, kernel, sysml, Context, PREFIX, VISIBILITY};
use crate::kinds::SyntaxKind as K;
use crate::parser::{Marker, Parser};

/// RootNamespace (KerML 8.2.3.4.1): `NamespaceBodyElement*`.
pub(crate) fn root_namespace(p: &mut Parser) {
    let root = p.start();
    while !p.at_eof() {
        if p.at(K::RBrace) {
            // A `}` with no `{`: report it, and go on with the next member.
            p.error(
                "syntax::unexpected-token",
                "unexpected `}`",
                Some("KerML 8.2.3.4.1"),
            );
            let m = p.start();
            p.bump();
            m.complete(p, K::Error);
        } else {
            member(p, Context::Namespace);
        }
    }
    root.complete(p, K::RootNamespace);
}

/// The members of a body, up to its `}`. A function body (FunctionBodyPart, KerML 8.2.5.7.1)
/// can end with a result expression.
pub(super) fn members(p: &mut Parser, context: Context) {
    let mut result = false;
    while !p.at_eof() && !p.at(K::RBrace) {
        if result {
            let clause = match context {
                Context::Calculation => "SysML 8.2.2.19",
                Context::Case => "SysML 8.2.2.22",
                _ => "KerML 8.2.5.7.1",
            };
            p.error(
                "syntax::misplaced-member",
                "the result expression must be the last element of the body",
                Some(clause),
            );
            result = false;
        }
        if context.has_result() && at_result_expression(p) {
            // ResultExpressionMember: `MemberPrefix OwnedExpression`.
            let before = p.position();
            let m = p.start();
            if p.at_any(VISIBILITY) {
                p.bump();
            }
            expression(p);
            if p.position() == before {
                // Nothing was an expression after all (the error is reported): recover as a
                // member, which consumes, so that the loop makes progress.
                m.abandon(p);
                member(p, context);
                continue;
            }
            m.complete(p, K::ResultExpressionMember);
            result = true;
        } else {
            member(p, context);
        }
    }
}

/// Whether the `n`-th token ahead, after a feature's name, makes it a feature declaration rather
/// than the start of an expression (KerML 8.2.4.3.1, 8.2.5.10). The typing keyword is the
/// language's: `typed by` in KerML, `defined by` in SysML (SysML 8.2.2.1.2).
fn continues_feature(p: &Parser, n: usize) -> bool {
    core::at_typed_by(p, n)
        || matches!(
            p.peek(n),
            K::ColonGt
                | K::SubsetsKw
                | K::ColonColonGt
                | K::ReferencesKw
                | K::FatArrow
                | K::CrossesKw
                | K::ColonGtGt
                | K::RedefinesKw
                | K::Tilde
                | K::ConjugatesKw
                | K::OrderedKw
                | K::NonuniqueKw
                | K::LBracket
                | K::ChainsKw
                | K::InverseKw
                | K::FeaturedKw
                | K::DisjointKw
                | K::UnionsKw
                | K::IntersectsKw
                | K::DifferencesKw
                | K::Eq
                | K::ColonEq
                | K::DefaultKw
                | K::Semicolon
                | K::LBrace
        )
}

/// Whether a feature declaration goes on at the `n`-th token ahead, after the start of a feature
/// (a name, `~ T`): what follows can only continue a declaration. For `[`, it is what follows the
/// matching `]` that decides, since `x[1]` is also a bracket expression (8.2.5.8.2): `x[1];` and
/// `x[1] : T` are features, `x[1]` at the end of the body and `x[1] + 2` are expressions.
fn feature_follows(p: &Parser, n: usize) -> bool {
    if p.peek(n) != K::LBracket {
        return continues_feature(p, n);
    }
    let mut depth = 0u32;
    let mut i = n;
    loop {
        match p.peek(i) {
            K::LBracket => depth += 1,
            K::RBracket => {
                depth -= 1;
                if depth == 0 {
                    let after = p.peek(i + 1);
                    return continues_feature(p, i + 1) && after != K::LBracket;
                }
            }
            // Unclosed: a broken multiplicity, best recovered as a feature.
            K::Eof | K::Semicolon | K::LBrace | K::RBrace => return true,
            _ => {}
        }
        i += 1;
    }
}

/// The number of tokens of the qualified name or feature chain at the `n`-th token, or 0.
fn chain_len(p: &Parser, n: usize) -> usize {
    let mut len = qualified_name_len(p, n);
    while len > 0 && p.peek(n + len) == K::Dot && qualified_name_len(p, n + len + 1) > 0 {
        len += 1 + qualified_name_len(p, n + len + 1);
    }
    len
}

/// Whether the current token, in a function body, starts its result expression
/// (ResultExpressionMember, `MemberPrefix OwnedExpression`, KerML 8.2.5.7.1) rather than a member.
/// Both can start with a name, `~` or `all`: `x : T;`, `~ T;` and `all : T;` are features
/// (FeatureDeclaration, 8.2.4.3.1), `x > 0`, `~ x` and `all T` expressions. A start followed by
/// what can only continue a declaration is a feature.
fn at_result_expression(p: &Parser) -> bool {
    let n = usize::from(p.at_any(VISIBILITY));
    match p.peek(n) {
        k if is_name(k) => !feature_follows(p, n + 1),
        K::AllKw if at_qualified_name(p, n + 1) => {
            !feature_follows(p, n + 1 + qualified_name_len(p, n + 1))
        }
        K::AllKw => !core::at_feature_declaration(p.peek(n + 1)),
        K::Tilde => match chain_len(p, n + 1) {
            0 => true,
            len => !feature_follows(p, n + 1 + len),
        },
        // `@` starts a metadata feature (8.2.5.12) here, not a classification.
        K::At => false,
        // In SysML, `if` also starts an IfNode (SysML 8.2.2.17.7): a conditional expression has a
        // `?` before any `{` or `;` (ADR 0026).
        K::IfKw if p.sysml() => conditional_ahead(p, n + 1),
        // `not satisfy` is a SatisfyRequirementUsage (SysML 8.2.2.21.2, ADR 0026).
        K::NotKw if p.sysml() && p.peek(n + 1) == K::SatisfyKw => false,
        _ => at_expression(p, n),
    }
}

/// Whether a `?` comes, outside brackets, before a `{`, `;` or `}` from the `n`-th token ahead:
/// `if c ? a else b` is a conditional expression, `if c { … }` an IfNode.
///
/// A `{` that is the body argument of an operation in the condition (`xs->exists { … }`, `xs.?{
/// … }`, `xs.{ … }`, KerML 8.2.5.8.2) is skipped with its contents, not taken for the IfNode's.
fn conditional_ahead(p: &Parser, n: usize) -> bool {
    // Brackets and parentheses, and separately the braces of skipped body arguments, which alone
    // may hold a `;`.
    let (mut depth, mut braces) = (0u32, 0u32);
    let mut i = n;
    loop {
        match p.peek(i) {
            K::Question if depth == 0 && braces == 0 => return true,
            K::LParen | K::LBracket => depth += 1,
            K::RParen | K::RBracket => depth = depth.saturating_sub(1),
            K::LBrace if braces > 0 || body_argument(p, n, i) => braces += 1,
            K::RBrace if braces > 0 => braces -= 1,
            K::Eof => return false,
            K::Semicolon if braces == 0 => return false,
            K::LBrace | K::RBrace if depth == 0 => return false,
            _ => {}
        }
        i += 1;
    }
}

/// Whether the `{` at the `i`-th token ahead, after the `n`-th, is a BodyArgument: it follows
/// `.?`, `.`, or `->` and a qualified name (KerML 8.2.5.8.2).
fn body_argument(p: &Parser, n: usize, i: usize) -> bool {
    if i == n {
        return false;
    }
    match p.peek(i - 1) {
        K::DotQuestion | K::Dot => true,
        k if is_name(k) => {
            let mut j = i - 1;
            while j >= n + 2 && p.peek(j - 1) == K::ColonColon && is_name(p.peek(j - 2)) {
                j -= 2;
            }
            j > n && p.peek(j - 1) == K::Arrow
        }
        _ => false,
    }
}

/// The keyword (or other token) that decides what the member at the current token is, after its
/// visibility, its prefix keywords and its prefix metadata (`#` and a qualified name or chain).
fn deciding_token(p: &Parser) -> (K, bool) {
    let mut n = usize::from(p.at_any(VISIBILITY));
    let mut prefixed = false;
    loop {
        let k = p.peek(n);
        if PREFIX.contains(&k) {
            n += 1;
        } else if k == K::Hash {
            n += 1;
            if p.peek(n) == K::Dollar {
                n += 2;
            }
            if is_name(p.peek(n)) {
                n += 1;
            }
            while matches!(p.peek(n), K::ColonColon | K::Dot) && is_name(p.peek(n + 1)) {
                n += 2;
            }
        } else {
            return (k, prefixed);
        }
        prefixed = true;
    }
}

/// The production a member is, from the token that decides it ([`deciding_token`]).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Production {
    Namespace,
    Package,
    Dependency,
    Comment,
    Documentation,
    TextualRepresentation,
    Alias,
    Import,
    Type,
    /// A classifier, or a Kernel definition of the same shape (`class`, `function` …).
    Definition,
    MetadataFeature,
    Filter,
    Specialization,
    Conjugation,
    Disjoining,
    FeatureInverting,
    TypeFeaturing,
    Multiplicity,
    /// A feature that starts with `feature` or a prefix.
    Feature,
    /// A feature that starts with its declaration: a name, `:`, `[`, `ordered` …
    FeatureDeclaration,
}

/// The production that `deciding` starts, if any. Both [`member`] and [`at_member_start`] use it,
/// so that recovery stops at every member the parser can parse.
fn production(deciding: K, prefixed: bool) -> Option<Production> {
    use Production as P;
    Some(match deciding {
        K::NamespaceKw => P::Namespace,
        K::PackageKw | K::StandardKw | K::LibraryKw => P::Package,
        K::DependencyKw => P::Dependency,
        K::CommentKw | K::LocaleKw | K::RegularComment => P::Comment,
        K::DocKw => P::Documentation,
        K::RepKw | K::LanguageKw => P::TextualRepresentation,
        K::AliasKw => P::Alias,
        K::ImportKw => P::Import,
        K::TypeKw => P::Type,
        k if kernel::definition(k).is_some() => P::Definition,
        K::MetadataKw | K::At => P::MetadataFeature,
        K::FilterKw => P::Filter,
        K::SpecializationKw
        | K::SubtypeKw
        | K::SubclassifierKw
        | K::TypingKw
        | K::SubsetKw
        | K::RedefinitionKw => P::Specialization,
        K::ConjugationKw | K::ConjugateKw => P::Conjugation,
        K::DisjoiningKw | K::DisjointKw => P::Disjoining,
        K::InvertingKw | K::InverseKw => P::FeatureInverting,
        K::FeaturingKw => P::TypeFeaturing,
        K::MultiplicityKw => P::Multiplicity,
        K::FeatureKw => P::Feature,
        k if kernel::KERNEL_FEATURES.contains(&k) => P::Feature,
        k if core::at_feature_declaration(k) => P::FeatureDeclaration,
        // `#M;` or `in;`: prefixes with no keyword are a feature (8.2.4.3.1).
        K::Semicolon | K::LBrace | K::Eq | K::ColonEq | K::DefaultKw if prefixed => P::Feature,
        _ => return None,
    })
}

/// A member of a body: NamespaceBodyElement (KerML 8.2.3.4.1), TypeBodyElement (8.2.4.1.1),
/// a PackageBody element (8.2.5.13) or RelationshipOwnedElement (8.2.3.1). Consumes a token
/// unless it is at the `}` that closes the body.
fn member(p: &mut Parser, context: Context) {
    use Production as P;
    if p.sysml() {
        sysml::member(p, context);
        return;
    }
    let m = p.start();
    // MemberPrefix (8.2.3.4.1).
    let visible = p.at_any(VISIBILITY);
    if visible {
        if context == Context::Relationship {
            p.error(
                "syntax::misplaced-visibility",
                "an element in a relationship body has no visibility",
                Some("KerML 8.2.3.1"),
            );
        }
        p.bump();
    }
    let (deciding, prefixed) = deciding_token(p);
    match production(deciding, prefixed) {
        Some(P::Namespace) => namespace(p, m),
        Some(P::Package) => kernel::package(p, m),
        Some(P::Dependency) => dependency(p, m),
        Some(P::Comment) => comment(p, m),
        Some(P::Documentation) => documentation(p, m),
        Some(P::TextualRepresentation) => textual_representation(p, m),
        Some(P::Alias | P::Import) if context == Context::Relationship => {
            p.error(
                "syntax::misplaced-member",
                format!(
                    "a relationship body cannot have {}",
                    if deciding == K::AliasKw {
                        "an alias"
                    } else {
                        "an import"
                    }
                ),
                Some("KerML 8.2.3.1"),
            );
            recover(p, m);
        }
        Some(P::Alias) => alias_member(p, m),
        Some(P::Import) => import(p, m, visible),
        Some(P::Type) => core::type_(p, m),
        Some(P::Definition) => core::classifier(p, m, deciding),
        Some(P::MetadataFeature) => kernel::metadata_feature(p, m),
        Some(P::Filter) => kernel::element_filter(p, m, context),
        Some(P::Specialization) => core::specialization(p, m),
        Some(P::Conjugation) => core::conjugation(p, m),
        Some(P::Disjoining) => core::disjoining(p, m),
        Some(P::FeatureInverting) => core::feature_inverting(p, m),
        Some(P::TypeFeaturing) => core::type_featuring(p, m),
        Some(P::Multiplicity) => kernel::multiplicity(p, m),
        // MetadataBodyFeature (8.2.5.12): a feature of a metadata body redefines.
        Some(P::Feature | P::FeatureDeclaration)
            if context == Context::Metadata
                && (deciding == K::FeatureKw || core::at_feature_declaration(deciding)) =>
        {
            kernel::metadata_body_feature(p, m)
        }
        Some(P::Feature)
            if context == Context::Metadata && kernel::KERNEL_FEATURES.contains(&deciding) =>
        {
            // MetadataBodyElement (8.2.5.12) has no kernel features: report, and parse it anyway.
            p.error(
                "syntax::misplaced-member",
                "a metadata body cannot have steps, expressions, connectors or flows",
                Some("KerML 8.2.5.12"),
            );
            core::feature(p, m, context)
        }
        Some(P::Feature | P::FeatureDeclaration) => core::feature(p, m, context),
        None => {
            p.error(
                "syntax::expected-member",
                "expected a namespace member",
                Some("KerML 8.2.3.4.1"),
            );
            recover(p, m);
        }
    }
}

/// Whether a member can start at the current token: where recovery stops. A member that starts
/// with its feature declaration (a name, `:`, `[` …) is not a stop, since those tokens are as
/// likely to be the rest of a broken member.
pub(super) fn at_member_start(p: &Parser) -> bool {
    if p.sysml() {
        return sysml::at_member_start(p);
    }
    let k = p.current();
    VISIBILITY.contains(&k)
        || PREFIX.contains(&k)
        || k == K::Hash
        || !matches!(
            production(k, false),
            None | Some(Production::FeatureDeclaration)
        )
}

/// After an error at a member: put the member's tokens in an `Error` node, up to the start of the
/// next member, a `;` (included), or the `}` that closes the body (never included, also when it
/// is the first token: the body owns it). Braces are skipped in pairs.
pub(super) fn recover(p: &mut Parser, m: Marker) {
    let mut depth = 0u32;
    let mut first = true;
    while !p.at_eof() {
        if depth == 0 && (p.at(K::RBrace) || (!first && at_member_start(p))) {
            break;
        }
        first = false;
        match p.current() {
            K::LBrace => depth += 1,
            K::RBrace => depth = depth.saturating_sub(1),
            K::Semicolon if depth == 0 => {
                p.bump();
                break;
            }
            _ => {}
        }
        p.bump();
    }
    m.complete(p, K::Error);
}

/// Prefix keywords or prefix metadata that the element at hand does not allow, or not in this
/// order: one error, and the tokens in an `Error` node.
pub(super) fn misplaced_prefixes(p: &mut Parser, clause: &'static str) {
    let prefixes = if p.sysml() { sysml::PREFIX } else { PREFIX };
    if !(p.at_any(prefixes) || p.at(K::Hash) || p.at_any(VISIBILITY)) {
        return;
    }
    let text = p.current().text().unwrap_or("");
    p.error(
        "syntax::misplaced-prefix",
        format!("`{text}` is not allowed here"),
        Some(clause),
    );
    let m = p.start();
    while p.at_any(prefixes) || p.at(K::Hash) || p.at_any(VISIBILITY) {
        if p.at(K::Hash) {
            kernel::prefix_metadata(p);
        } else {
            p.bump();
        }
    }
    m.complete(p, K::Error);
}

/// Namespace (KerML 8.2.3.4.1):
/// `PrefixMetadataMember* 'namespace' Identification NamespaceBody`.
fn namespace(p: &mut Parser, m: Marker) {
    kernel::prefix_metadata_list(p);
    misplaced_prefixes(p, "KerML 8.2.3.4.1");
    p.bump(); // `namespace`
    identification(p);
    body(p, Context::Namespace, "KerML 8.2.3.4.1");
    m.complete(p, K::Namespace);
}

/// Dependency (KerML 8.2.3.2): `PrefixMetadataAnnotation* 'dependency' ( Identification? 'from' )?
/// client ( ',' client )* 'to' supplier ( ',' supplier )* RelationshipBody`.
pub(super) fn dependency(p: &mut Parser, m: Marker) {
    kernel::prefix_metadata_list(p);
    misplaced_prefixes(p, "KerML 8.2.3.2");
    p.bump(); // `dependency`
              // `from` decides: `dependency A to B` has no identification, `dependency d from A to B` has.
    if p.at(K::Lt) || p.at(K::FromKw) || (is_name(p.current()) && p.nth_at(1, K::FromKw)) {
        identification(p);
        p.expect(K::FromKw, "syntax::expected-token", "KerML 8.2.3.2");
    }
    qualified_names(p, "KerML 8.2.3.2");
    p.expect(K::ToKw, "syntax::expected-token", "KerML 8.2.3.2");
    qualified_names(p, "KerML 8.2.3.2");
    body(p, Context::Relationship, "KerML 8.2.3.2");
    m.complete(p, K::Dependency);
}

/// `[QualifiedName] ( ',' [QualifiedName] )*`.
fn qualified_names(p: &mut Parser, clause: &'static str) {
    qualified_name(p, clause);
    while p.eat(K::Comma) {
        qualified_name(p, clause);
    }
}

/// `( 'locale' locale = STRING_VALUE )? body = REGULAR_COMMENT`, the end of a comment,
/// documentation or textual representation (KerML 8.2.3.3.2, 8.2.3.3.3).
fn comment_body(p: &mut Parser, locale: bool, clause: &'static str) {
    if locale && p.eat(K::LocaleKw) {
        p.expect(K::StringValue, "syntax::expected-token", clause);
    }
    p.expect(K::RegularComment, "syntax::expected-comment", clause);
}

/// Comment (KerML 8.2.3.3.2): `( 'comment' Identification ( 'about' Annotation
/// ( ',' Annotation )* )? )? ( 'locale' STRING_VALUE )? REGULAR_COMMENT`.
pub(super) fn comment(p: &mut Parser, m: Marker) {
    misplaced_prefixes(p, "KerML 8.2.3.3.2");
    if p.eat(K::CommentKw) {
        identification(p);
        if p.eat(K::AboutKw) {
            annotation(p);
            while p.eat(K::Comma) {
                annotation(p);
            }
        }
    }
    comment_body(p, true, "KerML 8.2.3.3.2");
    m.complete(p, K::Comment);
}

/// Annotation (KerML 8.2.3.3.1): `annotatedElement = [QualifiedName]`.
pub(super) fn annotation(p: &mut Parser) {
    if !at_qualified_name(p, 0) {
        qualified_name(p, "KerML 8.2.3.3.1"); // reports the error
        return;
    }
    let m = p.start();
    qualified_name(p, "KerML 8.2.3.3.1");
    m.complete(p, K::Annotation);
}

/// Documentation (KerML 8.2.3.3.2):
/// `'doc' Identification ( 'locale' STRING_VALUE )? REGULAR_COMMENT`.
pub(super) fn documentation(p: &mut Parser, m: Marker) {
    misplaced_prefixes(p, "KerML 8.2.3.3.2");
    p.bump(); // `doc`
    identification(p);
    comment_body(p, true, "KerML 8.2.3.3.2");
    m.complete(p, K::Documentation);
}

/// TextualRepresentation (KerML 8.2.3.3.3):
/// `( 'rep' Identification )? 'language' STRING_VALUE REGULAR_COMMENT`.
pub(super) fn textual_representation(p: &mut Parser, m: Marker) {
    misplaced_prefixes(p, "KerML 8.2.3.3.3");
    if p.eat(K::RepKw) {
        identification(p);
    }
    p.expect(K::LanguageKw, "syntax::expected-token", "KerML 8.2.3.3.3");
    p.expect(K::StringValue, "syntax::expected-token", "KerML 8.2.3.3.3");
    comment_body(p, false, "KerML 8.2.3.3.3");
    m.complete(p, K::TextualRepresentation);
}

/// AliasMember (KerML 8.2.3.4.1): `MemberPrefix 'alias' ( '<' NAME '>' )? NAME?
/// 'for' [QualifiedName] RelationshipBody`.
pub(super) fn alias_member(p: &mut Parser, m: Marker) {
    misplaced_prefixes(p, "KerML 8.2.3.4.1");
    p.bump(); // `alias`
    identification(p);
    p.expect(K::ForKw, "syntax::expected-token", "KerML 8.2.3.4.1");
    qualified_name(p, "KerML 8.2.3.4.1");
    body(p, Context::Relationship, "KerML 8.2.3.4.1");
    m.complete(p, K::AliasMember);
}

/// Import (KerML 8.2.3.4.2): `VisibilityIndicator 'import' 'all'? ImportDeclaration
/// RelationshipBody`, where ImportDeclaration is a MembershipImport `[QualifiedName] ( '::' '**' )?`
/// or a NamespaceImport `[QualifiedName] '::' '*' ( '::' '**' )?`, either optionally followed by
/// filter conditions (FilterPackage, `[ … ]`).
///
/// The visibility is required by the grammar, although an example in KerML 7.2.5 omits it
/// (ADR 0014): without one the import is reported, and still parsed.
pub(super) fn import(p: &mut Parser, m: Marker, visible: bool) {
    misplaced_prefixes(p, "KerML 8.2.3.4.2");
    if !visible {
        p.error(
            "syntax::import-without-visibility",
            "an import needs a visibility: `public`, `private` or `protected`",
            Some("KerML 8.2.3.4.2"),
        );
    }
    p.bump(); // `import`
    import_part(p, "KerML 8.2.3.4.2");
    body(p, Context::Relationship, "KerML 8.2.3.4.2");
    m.complete(p, K::Import);
}

/// What an import imports (KerML 8.2.3.4.2), after `import`, or what an expose exposes (SysML
/// 8.2.2.26.2): `'all'?` and a MembershipImport or NamespaceImport, `QualifiedName ( '::' '*' )?
/// ( '::' '**' )?`, or a FilterPackage, with `[ OwnedExpression ]`s after it.
pub(super) fn import_part(p: &mut Parser, clause: &'static str) {
    p.eat(K::AllKw);
    qualified_name(p, clause);
    if p.at(K::ColonColon) && p.nth_at(1, K::Star) {
        p.bump();
        p.bump();
    }
    if p.at(K::ColonColon) && p.nth_at(1, K::StarStar) {
        p.bump();
        p.bump();
    }
    // FilterPackage (8.2.3.4.2): the declaration followed by `[ OwnedExpression ]`s.
    while p.at(K::LBracket) {
        kernel::filter_package_member(p);
    }
}
