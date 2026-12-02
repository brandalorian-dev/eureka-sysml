// SPDX-License-Identifier: Apache-2.0
//! The grammar: one function per production of KerML 8.2.3–8.2.5 and SysML 8.2.2, named after it.
//!
//! - [`names`]: identifications, qualified names, feature chains and bodies
//! - [`root`]: the Root layer (KerML 8.2.3) and the namespace members
//! - [`core`]: the Core layer (KerML 8.2.4)
//! - [`kernel`]: the Kernel layer (KerML 8.2.5) apart from expressions
//! - [`expressions`]: the expressions (KerML 8.2.5.8)
//! - [`sysml`]: the members of SysML bodies (SysML 8.2.2), on the four above
//!
//! The tree has a node for each element and each owned relationship of the abstract syntax; a
//! membership's visibility and an element's prefix keywords are tokens of the element's node.

mod core;
mod expressions;
mod kernel;
mod names;
mod root;
mod sysml;

pub(crate) use root::root_namespace;

use crate::kinds::SyntaxKind;
use crate::parser::Parser;

/// BASIC_NAME or UNRESTRICTED_NAME: NAME (KerML 8.2.2.3).
fn is_name(kind: SyntaxKind) -> bool {
    matches!(kind, SyntaxKind::BasicName | SyntaxKind::UnrestrictedName)
}

/// Whether a qualified name can start at the `n`-th token.
fn at_qualified_name(p: &Parser, n: usize) -> bool {
    is_name(p.peek(n)) || p.peek(n) == SyntaxKind::Dollar
}

/// The visibility indicators (KerML 8.2.3.4.1).
const VISIBILITY: &[SyntaxKind] = &[
    SyntaxKind::PublicKw,
    SyntaxKind::PrivateKw,
    SyntaxKind::ProtectedKw,
];

/// The keywords that can come before the keyword that decides what a member is: the
/// `member` of a type feature member (KerML 8.2.4.1.6), the `return` of a return feature member
/// (8.2.5.7.1), the type prefix (8.2.4.1.1) and the feature prefixes (8.2.4.3.1). Prefix metadata (`#`) can also come before it.
const PREFIX: &[SyntaxKind] = &[
    SyntaxKind::MemberKw,
    SyntaxKind::ReturnKw,
    SyntaxKind::AbstractKw,
    SyntaxKind::InKw,
    SyntaxKind::OutKw,
    SyntaxKind::InoutKw,
    SyntaxKind::DerivedKw,
    SyntaxKind::CompositeKw,
    SyntaxKind::PortionKw,
    SyntaxKind::VarKw,
    SyntaxKind::ConstKw,
    SyntaxKind::EndKw,
];

/// Where a member is: what its body allows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Context {
    /// A root namespace or a namespace body (KerML 8.2.3.4.1).
    Namespace,
    /// A package body, which also allows element filters (KerML 8.2.5.13).
    Package,
    /// A type body, which also allows `member` (KerML 8.2.4.1.1, 8.2.4.1.6).
    Type,
    /// A relationship body: owned related elements and annotations, without visibility, aliases
    /// or imports (KerML 8.2.3.1).
    Relationship,
    /// A function body (KerML 8.2.5.7.1) or a body expression (8.2.5.8.3): a type body that also
    /// allows `return` features and ends with an optional result expression.
    Function,
    /// A metadata body (KerML 8.2.5.12, SysML 8.2.2.27), whose features redefine.
    Metadata,
    /// An enumeration body (SysML 8.2.2.8): annotations and enumerated values.
    Enumeration,
    /// An interface body (SysML 8.2.2.14.1): a definition body whose usages without a keyword
    /// are ends, `end x : P;` a port usage.
    Interface,
    /// An action body (SysML 8.2.2.17.1): a definition body that also has action nodes, an
    /// initial node, and successions to targets and guarded ones.
    Action,
    /// A state body (SysML 8.2.2.18.1): a definition body that also has entry, do and exit
    /// actions, and transitions.
    State,
    /// A calculation body (SysML 8.2.2.19): an action body that also has `return` members and
    /// ends with an optional result expression; also a constraint's.
    Calculation,
    /// A requirement body (SysML 8.2.2.21.1): a definition body that also has a subject,
    /// assumed and required constraints, framed concerns, verified requirements, actors and
    /// stakeholders; also a concern's and a viewpoint's.
    Requirement,
    /// A case body (SysML 8.2.2.22): an action body that also has a subject, actors and an
    /// objective, and ends with an optional result expression.
    Case,
    /// A view definition body (SysML 8.2.2.26.1): a definition body that also has element
    /// filters and renderings.
    ViewDefinition,
    /// A view usage body (SysML 8.2.2.26.2): a view definition body that also has exposes.
    View,
}

impl Context {
    /// The bodies that end with an optional result expression: a function body (KerML
    /// 8.2.5.7.1), a calculation body (SysML 8.2.2.19) and a case body (8.2.2.22).
    fn has_result(self) -> bool {
        matches!(
            self,
            Context::Function | Context::Calculation | Context::Case
        )
    }
}
