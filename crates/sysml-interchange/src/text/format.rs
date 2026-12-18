// SPDX-License-Identifier: Apache-2.0
//! The formatter: a source laid out on its lossless syntax tree (step 1b.5, ADR 0030).
//!
//! [`format`] changes white space only. Every token of the source is kept, in order, so the text
//! parses to the same tree and lowers to the same model; white space carries no meaning but to end
//! a single-line note (KerML 8.2.2.1, Note 3). The layout is the printer's: one member per line,
//! four spaces per level of nesting, one space between tokens but where punctuation joins them,
//! `{}` for an empty body. What the source chose and the model does not hold is kept: a blank line
//! between two members (several become one), and a note on the line of the token before it or on
//! a line of its own. Lines are not wrapped. A comment or multiline note that spans lines moves
//! with its first line, so its later lines keep their indentation relative to it; the body of a
//! comment does not depend on it (KerML 8.2.3.3.2, Note 1). Lines end with the source's first line
//! terminator, `\n` if it has none (KerML 8.2.2.1, Note 1); the terminators inside a comment are
//! part of its body, and stay. The output is a fixpoint: formatting it again changes nothing.

use sysml_syntax::{lex, parse, Language, SyntaxKind as K, SyntaxNode, SyntaxToken};

/// `text`, a source in `language`, laid out. A text that does not parse is laid out too: only
/// its white space changes, so its diagnostics stay the same.
pub fn format(text: &str, language: Language) -> String {
    let root = parse(language, text).syntax();
    let tokens: Vec<SyntaxToken> = root
        .descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .collect();
    let newline = match text.find(['\n', '\r']) {
        Some(i) if text[i..].starts_with("\r\n") => "\r\n",
        Some(i) if text[i..].starts_with('\r') => "\r",
        _ => "\n",
    };
    let mut f = Formatter {
        language,
        newline,
        out: String::with_capacity(text.len()),
        depth: 0,
        column: 0,
    };
    let mut prev: Option<&SyntaxToken> = None;
    let mut gap = String::new();
    for (i, t) in tokens.iter().enumerate() {
        match t.kind() {
            K::Whitespace => {
                gap.push_str(t.text());
                continue;
            }
            K::ByteOrderMark => {
                f.out.push_str(t.text());
                continue;
            }
            _ => {}
        }
        let next = tokens[i + 1..]
            .iter()
            .find(|n| !n.kind().is_trivia() || is_note(n.kind()));
        f.separate(prev, t, &gap, next);
        f.token(t);
        prev = Some(t);
        gap.clear();
    }
    if prev.is_some() {
        f.out.push_str(newline);
    }
    f.out
}

struct Formatter {
    language: Language,
    /// The line terminator.
    newline: &'static str,
    out: String,
    /// The braces open before the current token.
    depth: usize,
    /// The column of the end of the output, in characters.
    column: usize,
}

impl Formatter {
    /// The white space before `t`, from the token before it and the white space between them in
    /// the source.
    fn separate(
        &mut self,
        prev: Option<&SyntaxToken>,
        t: &SyntaxToken,
        gap: &str,
        next: Option<&SyntaxToken>,
    ) {
        if t.kind() == K::RBrace {
            self.depth = self.depth.saturating_sub(1);
        }
        let Some(prev) = prev else {
            return;
        };
        let breaks = line_breaks(gap);
        let after_open = prev.kind() == K::LBrace;
        if after_open && t.kind() == K::RBrace {
            return;
        }
        // a single-line note ends at its line terminator (KerML 8.2.2.1, Note 3)
        let forced = prev.kind() == K::SingleLineNote;
        if is_note(t.kind()) {
            if breaks == 0 && !forced {
                // a note after a token on its line stays there
                self.space();
            } else {
                // a note on a line of its own goes with what follows it
                let between = next.is_none_or(|n| n.kind() == K::RBrace || block(n).is_some());
                let blank = breaks >= 2 && !after_open && between;
                self.line(blank, if between { 0 } else { 1 });
            }
            return;
        }
        // the body that `t` starts a member of, or closes, and whether it is written on one line
        let body = if t.kind() == K::RBrace {
            Some(is_inline(t))
        } else if after_open {
            Some(is_inline(prev))
        } else {
            block(t).map(|b| b.kind() == K::Body && is_inline_body(&b))
        };
        let after_then = prev
            .parent()
            .is_some_and(|p| p.kind() == K::SourceSuccession);
        match body {
            // `then` and the member after it are a SourceSuccessionMember (SysML 8.2.2.17.8)
            Some(_) if after_then && !forced => self.space(),
            Some(true) if !forced => self.space(),
            Some(_) => {
                let blank = breaks >= 2 && !after_open && t.kind() != K::RBrace;
                self.line(blank, 0);
            }
            // a break inside a member, after a note, indents what follows one more level
            None if forced || breaks > 0 && is_note(prev.kind()) => self.line(false, 1),
            None if self.spaced(prev, t) => self.space(),
            None => {}
        }
    }

    /// One space.
    fn space(&mut self) {
        self.out.push(' ');
        self.column += 1;
    }

    /// A line break, a blank line before it if `blank`, and the indentation of the current depth
    /// and `extra` levels.
    fn line(&mut self, blank: bool, extra: usize) {
        if blank {
            self.out.push_str(self.newline);
        }
        self.out.push_str(self.newline);
        let width = 4 * (self.depth + extra);
        self.out.extend(std::iter::repeat_n(' ', width));
        self.column = width;
    }

    /// Writes `t`; a comment or multiline note keeps its later lines where they were relative to
    /// its first.
    fn token(&mut self, t: &SyntaxToken) {
        let text = t.text();
        if matches!(t.kind(), K::RegularComment | K::MultilineNote) && text.contains(['\n', '\r']) {
            let shift = self.column as isize - column_of(t) as isize;
            let (first, lines) = split_lines(text);
            self.out.push_str(first);
            for (terminator, rest) in lines {
                self.out.push_str(terminator);
                let content = rest.trim_start_matches([' ', '\t', '\u{c}']);
                if content.is_empty() {
                    continue;
                }
                let indent = (rest.len() - content.len()) as isize + shift;
                self.out
                    .extend(std::iter::repeat_n(' ', indent.max(0) as usize));
                self.out.push_str(content);
            }
            let start = self.out.rfind(['\n', '\r']).map_or(0, |i| i + 1);
            self.column = self.out[start..].chars().count();
        } else {
            self.out.push_str(text);
            self.column += text.chars().count();
        }
        if t.kind() == K::LBrace {
            self.depth += 1;
        }
    }

    /// Whether a space separates `b` from `a`, two tokens of one line.
    fn spaced(&self, a: &SyntaxToken, b: &SyntaxToken) -> bool {
        let (ka, kb) = (a.kind(), b.kind());
        let parent = |t: &SyntaxToken| t.parent().map(|p| p.kind());
        let joined = match kb {
            K::Semicolon
            | K::Comma
            | K::RParen
            | K::RBracket
            | K::Dot
            | K::ColonColon
            | K::DotQuestion
            | K::Arrow => true,
            // `..` is spaced as the range operator, and joined in a multiplicity (KerML 8.2.4.3.1)
            K::DotDot => parent(b) != Some(K::BinaryExpression),
            // an invocation's arguments follow its name (KerML 8.2.5.8.3)
            K::LParen => parent(b) == Some(K::ArgumentList),
            // `2[kg]`, `P::*[@M]` (KerML 8.2.5.8.1, 8.2.3.4.2)
            K::LBracket => matches!(
                parent(b),
                Some(K::BracketExpression | K::FilterPackageMember)
            ),
            // `a#(i)` (KerML 8.2.5.8.1)
            K::Hash => parent(b) == Some(K::IndexExpression),
            K::Gt => in_short_name(b),
            _ => false,
        } || match ka {
            K::LParen | K::LBracket | K::Dot | K::ColonColon | K::DotQuestion | K::Arrow => true,
            K::DotDot => parent(a) != Some(K::BinaryExpression),
            K::Lt => in_short_name(a),
            K::Hash if parent(a) == Some(K::IndexExpression) => true,
            // a prefix operator or metadata: `-x`, `~P`, `#M`, `@M`, `$::A`; the classification
            // `@ T` is spaced as an operator
            K::Minus | K::Plus | K::Tilde | K::Hash | K::At | K::Dollar => {
                parent(a) != Some(K::ClassificationExpression)
                    && a.parent()
                        .is_some_and(|p| first_token(&p).as_ref() == Some(a))
            }
            _ => false,
        };
        !joined || !self.separate_tokens(a, b)
    }

    /// Whether `a` and `b`, written with nothing between them, are still the two tokens they are.
    fn separate_tokens(&self, a: &SyntaxToken, b: &SyntaxToken) -> bool {
        let text = format!("{}{}", a.text(), b.text());
        let lexed = lex(self.language, &text);
        let kinds: Vec<K> = lexed.tokens.iter().map(|t| t.kind).collect();
        kinds == [a.kind(), b.kind()]
    }
}

fn is_note(k: K) -> bool {
    matches!(k, K::SingleLineNote | K::MultilineNote)
}

/// The line terminators in white space: `\r\n`, `\n` or `\r` (KerML 8.2.2.1).
fn line_breaks(gap: &str) -> usize {
    gap.replace("\r\n", "\n")
        .chars()
        .filter(|c| matches!(c, '\n' | '\r'))
        .count()
}

/// A token's text by lines: its first line, then each later line as its line terminator and its
/// text.
fn split_lines(text: &str) -> (&str, Vec<(&str, &str)>) {
    let end = text.find(['\n', '\r']).unwrap_or(text.len());
    let (first, mut rest) = text.split_at(end);
    let mut lines = Vec::new();
    while !rest.is_empty() {
        let terminator = if rest.starts_with("\r\n") { 2 } else { 1 };
        let (t, tail) = rest.split_at(terminator);
        let end = tail.find(['\n', '\r']).unwrap_or(tail.len());
        let (line, tail) = tail.split_at(end);
        lines.push((t, line));
        rest = tail;
    }
    (first, lines)
}

/// The column of the start of `t` in its source, in characters; a byte-order mark takes none, as
/// in the output (ADR 0013).
fn column_of(t: &SyntaxToken) -> usize {
    let mut column = 0;
    let mut token = t.prev_token();
    while let Some(p) = token {
        if p.kind() == K::ByteOrderMark {
            break;
        }
        let text = p.text();
        match text.rfind(['\n', '\r']) {
            Some(i) => return column + text[i + 1..].chars().count(),
            None => column += text.chars().count(),
        }
        token = p.prev_token();
    }
    column
}

/// The first token of `node` that is not trivia.
fn first_token(node: &SyntaxNode) -> Option<SyntaxToken> {
    node.descendants_with_tokens()
        .filter_map(|e| e.into_token())
        .find(|t| !t.kind().is_trivia())
}

/// Whether `t` is `<` or `>` of a short name (KerML 8.2.3.1).
fn in_short_name(t: &SyntaxToken) -> bool {
    t.parent().is_some_and(|p| p.kind() == K::ShortName)
}

/// Whether the `{` or `}` `t` is of the body of a body expression, which is written on one line
/// unless it holds a comment or a note (KerML 8.2.5.8.2).
fn is_inline(t: &SyntaxToken) -> bool {
    t.parent().is_some_and(|b| is_inline_body(&b))
}

fn is_inline_body(body: &SyntaxNode) -> bool {
    // a comment or note keeps its lines, so a body with one is a block (KerML 8.2.3.3.2); so is a
    // body with a member that has a body of its own, unless that is a body expression's too
    body.parent().is_some_and(|p| p.kind() == K::BodyExpression)
        && body
            .descendants_with_tokens()
            .filter_map(|e| e.into_token())
            .all(|t| match t.kind() {
                K::RegularComment | K::SingleLineNote | K::MultilineNote => false,
                K::LBrace => t
                    .parent()
                    .and_then(|b| b.parent())
                    .is_some_and(|p| p.kind() == K::BodyExpression),
                _ => true,
            })
}

/// The node whose member `t` starts: the root namespace, if `t` is the first token of a child of
/// it, or a node with a `{`, if `t` is the first token of a child of it after its `{` (KerML
/// 8.2.3.4.1).
fn block(t: &SyntaxToken) -> Option<SyntaxNode> {
    let mut node = t.parent();
    let mut child: sysml_syntax::SyntaxElement = t.clone().into();
    while let Some(parent) = node {
        if parent.kind() == K::RootNamespace {
            return Some(parent);
        }
        // the `{` of a body comes before its members, so the search stops early
        let opened = parent
            .children_with_tokens()
            .find(|c| c.kind() == K::LBrace)
            .is_some_and(|b| b.text_range().start() < child.text_range().start());
        if opened && child.kind() != K::RBrace {
            return Some(parent);
        }
        if first_token(&parent).as_ref() != Some(t) {
            return None;
        }
        child = parent.clone().into();
        node = parent.parent();
    }
    None
}
