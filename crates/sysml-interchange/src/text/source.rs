// SPDX-License-Identifier: Apache-2.0
//! Printing with the source (step 1b.5, ADR 0030): the text of every member the model has not
//! changed is copied from the source it was lowered from, with its layout and its notes, and only
//! what changed is printed.
//!
//! An element is the same element when it has the same id (PROJECT_PLAN §4.3), and it is
//! unchanged when it has the same metaclass, the same value for every stored attribute (elements
//! by id, names by their segments) and, at any depth, the same owned relationships and owned
//! related elements, each unchanged. A changed member that was in the source keeps the notes
//! around it: those on the lines before it, and one after it on its last line.

use std::collections::HashMap;

use sysml_model::{ElementIx, Endpoint, Graph, Property};
use sysml_syntax::{
    lex, parse, Language, SyntaxElement, SyntaxKind as K, SyntaxNode, SyntaxToken, TextRange,
    TextSize,
};

use super::Lines;

/// A source text and the model lowered from it, with the spans of its elements.
#[derive(Clone, Copy)]
pub struct Source<'a> {
    /// The text.
    pub text: &'a str,
    /// The model lowered from it.
    pub graph: &'a Graph,
}

/// What printing with a source reads: the source, its tree, and which elements of the model
/// printed are unchanged in it.
pub(super) struct Original<'a> {
    text: &'a str,
    graph: &'a Graph,
    language: Language,
    tree: SyntaxNode,
    /// For each element of the model printed, its element in the source if it is unchanged.
    unchanged: Vec<Option<ElementIx>>,
}

impl<'a> Original<'a> {
    pub(super) fn new(graph: &Graph, source: Source<'a>, language: Language) -> Original<'a> {
        let mut c = Compare {
            a: graph,
            b: source.graph,
            memo: HashMap::new(),
        };
        let unchanged = graph
            .elements()
            .map(|x| {
                let o = source.graph.by_id(graph.id(x))?;
                c.unchanged(x, o).then_some(o)
            })
            .collect();
        Original {
            text: source.text,
            graph: source.graph,
            language,
            tree: parse(language, source.text).syntax(),
            unchanged,
        }
    }

    /// The source's element for `x`, if `x` is unchanged.
    pub(super) fn unchanged(&self, x: ElementIx) -> Option<ElementIx> {
        self.unchanged[x.index()]
    }

    /// The whole source text, if the model printed from `root` is the source's, unchanged.
    pub(super) fn whole(&self, root: ElementIx) -> Option<&'a str> {
        self.unchanged(root).map(|_| self.text)
    }

    /// The source's element with the id of `x`, if any.
    fn same(&self, g: &Graph, x: ElementIx) -> Option<ElementIx> {
        self.graph.by_id(g.id(x))
    }

    /// The bytes of the source's membership `o` and of the elements it owns.
    fn range(&self, o: ElementIx) -> Option<(usize, usize)> {
        let spans = std::iter::once(o)
            .chain(self.graph.owned_related_elements(o).iter().copied())
            .filter_map(|x| self.graph.span(x));
        spans.fold(None, |r, s| {
            let (start, end) = (s.start as usize, s.end as usize);
            Some(r.map_or((start, end), |(a, b): (usize, usize)| {
                (a.min(start), b.max(end))
            }))
        })
    }

    /// The source text of the unchanged members `first` to `last` (one member, or a `then` and
    /// the member after it), with the notes around them, as lines.
    pub(super) fn reuse(&self, first: ElementIx, last: ElementIx) -> Option<Lines> {
        let (start, _) = self.range(self.unchanged(first)?)?;
        let (_, end) = self.range(self.unchanged(last)?)?;
        let from = self.leading(start);
        let to = self.trailing(end);
        Some(self.lines(from, start, to))
    }

    /// Whether a line printed ends in a note (KerML 8.2.2.1), which only a line copied from the
    /// source can.
    pub(super) fn ends_in_note(&self, line: &str) -> bool {
        line.contains("//")
            && lex(self.language, line)
                .tokens
                .iter()
                .any(|t| t.kind == K::SingleLineNote)
    }

    /// `lines`, the changed members `first` to `last` printed, with the notes and blank lines the
    /// source had around them: before `first`, and after `last` on its last line.
    pub(super) fn around(
        &self,
        g: &Graph,
        first: ElementIx,
        last: ElementIx,
        mut lines: Lines,
    ) -> Lines {
        let range = |r| self.same(g, r).and_then(|o| self.range(o));
        let (Some((start, _)), Some((_, end))) = (range(first), range(last)) else {
            return lines;
        };
        let from = self.leading(start);
        if from < start {
            let mut before = self.lines(from, start, start);
            // the start of the member's line: its indentation, and the notes before it there
            let line = before.pop().unwrap_or_default();
            if let Some(first) = lines.first_mut().filter(|_| !line.trim().is_empty()) {
                *first = format!("{} {first}", line.trim());
            }
            before.append(&mut lines);
            lines = before;
        }
        let to = self.trailing(end);
        if to > end {
            if let Some(last) = lines.last_mut() {
                last.push(' ');
                last.push_str(self.text[end..to].trim_start());
            }
        }
        lines
    }

    /// The notes after the last member of the source's body of `e`, before its `}` (or the end of
    /// the text for the root), as lines.
    pub(super) fn dangling(&self, g: &Graph, e: ElementIx, root: bool) -> Option<Lines> {
        let o = self.same(g, e)?;
        let (end, last) = if root {
            (self.text.len(), self.tree.last_token()?)
        } else {
            let close = self
                .body(o)?
                .last_token()
                .filter(|t| t.kind() == K::RBrace)?;
            (usize::from(close.text_range().start()), close.prev_token()?)
        };
        if !last.kind().is_trivia() {
            return None;
        }
        let mut first = last;
        while let Some(p) = first.prev_token().filter(|p| p.kind().is_trivia()) {
            first = p;
        }
        let from = if first.prev_token().is_none() {
            self.bom()
        } else {
            self.after_line(&first, end)?
        };
        let region = &self.text[from..end];
        let start = from + (region.len() - region.trim_start().len());
        let mut lines = self.lines(from, start.min(end), end);
        while lines.last().is_some_and(|l| l.trim().is_empty()) {
            lines.pop();
        }
        while lines.first().is_some_and(|l| l.trim().is_empty()) {
            lines.remove(0);
        }
        (!lines.is_empty()).then_some(lines)
    }

    /// The notes on the line of the `{` of the source's body of `e`, which go with neither its
    /// head nor a member, as a line.
    pub(super) fn opening(&self, g: &Graph, e: ElementIx) -> Option<Lines> {
        let open = self
            .body(self.same(g, e)?)?
            .first_token()
            .filter(|t| t.kind() == K::LBrace)?;
        let mut notes = Vec::new();
        let mut t = open.next_token();
        while let Some(tok) = t {
            match tok.kind() {
                K::Whitespace if tok.text().contains(['\n', '\r']) => break,
                K::Whitespace => {}
                K::SingleLineNote | K::MultilineNote => notes.push(tok.text().to_owned()),
                _ => break,
            }
            t = tok.next_token();
        }
        (!notes.is_empty()).then(|| vec![notes.join(" ")])
    }

    /// The body of the source's element `o`: the Body child of the outermost node of its span.
    fn body(&self, o: ElementIx) -> Option<SyntaxNode> {
        let s = self.graph.span(o)?;
        let range = TextRange::new(s.start.into(), s.end.into());
        let mut node = match self.tree.covering_element(range) {
            SyntaxElement::Node(n) => n,
            SyntaxElement::Token(t) => t.parent()?,
        };
        while let Some(p) = node.parent().filter(|p| p.text_range() == range) {
            node = p;
        }
        node.children().find(|c| c.kind() == K::Body)
    }

    /// The length of a leading byte-order mark, which is the text's, not its first member's
    /// (ADR 0013).
    fn bom(&self) -> usize {
        if self.text.starts_with('\u{feff}') {
            '\u{feff}'.len_utf8()
        } else {
            0
        }
    }

    fn token_at(&self, offset: usize) -> Option<SyntaxToken> {
        self.tree
            .token_at_offset(TextSize::from(offset as u32))
            .right_biased()
    }

    /// Where the text that goes with a member starting at `start` begins: the notes and blank
    /// lines before it, after the line of the token before it, or the start of the text.
    fn leading(&self, start: usize) -> usize {
        let Some(t) = self.token_at(start) else {
            return start;
        };
        let mut first = t;
        let mut prev = first.prev_token();
        while let Some(p) = prev.clone().filter(|p| p.kind().is_trivia()) {
            first = p;
            prev = first.prev_token();
        }
        if prev.is_none() {
            return self.bom().min(start);
        }
        if usize::from(first.text_range().start()) >= start {
            return start;
        }
        self.after_line(&first, start).unwrap_or(start)
    }

    /// The offset after the first line terminator in the trivia from `first` up to `end`.
    fn after_line(&self, first: &SyntaxToken, end: usize) -> Option<usize> {
        let mut t = Some(first.clone());
        while let Some(tok) = t {
            let at = usize::from(tok.text_range().start());
            if at >= end {
                return None;
            }
            if tok.kind() == K::Whitespace {
                if let Some(i) = tok.text().find(['\n', '\r']) {
                    let n = if tok.text()[i..].starts_with("\r\n") {
                        2
                    } else {
                        1
                    };
                    return Some(at + i + n);
                }
            }
            t = tok.next_token();
        }
        None
    }

    /// Where the text that goes with a member ending at `end` ends: after the notes on its last
    /// line.
    fn trailing(&self, end: usize) -> usize {
        let mut to = end;
        let mut t = self.token_at(end);
        while let Some(tok) = t {
            match tok.kind() {
                K::Whitespace if tok.text().contains(['\n', '\r']) => break,
                K::Whitespace => {}
                K::SingleLineNote | K::MultilineNote => to = usize::from(tok.text_range().end()),
                _ => break,
            }
            t = tok.next_token();
        }
        to
    }

    /// The source text from `from` to `to` as lines, without the indentation of the line of
    /// `start`, so that the printer indents them where they go; their later lines keep their
    /// indentation relative to it.
    fn lines(&self, from: usize, start: usize, to: usize) -> Lines {
        let line_start = self.text[..start].rfind('\n').map_or(0, |i| i + 1);
        let width = self.text[line_start..start]
            .chars()
            .take_while(|c| matches!(c, ' ' | '\t'))
            .count();
        self.text[from..to]
            .split('\n')
            .enumerate()
            .map(|(i, l)| {
                // a `\r` before the `\n` stays: in a comment, it is in the body
                if i == 0 && from == start {
                    return l.to_owned();
                }
                // a line of white space is empty
                if l.trim_end_matches('\r')
                    .trim_start_matches([' ', '\t'])
                    .is_empty()
                {
                    return if l.ends_with('\r') { "\r" } else { "" }.to_owned();
                }
                let strip = l
                    .chars()
                    .take(width)
                    .take_while(|c| matches!(c, ' ' | '\t'))
                    .count();
                l[strip..].to_owned()
            })
            .collect()
    }
}

/// Whether elements of two models are the same, unchanged, at any depth.
struct Compare<'g> {
    a: &'g Graph,
    b: &'g Graph,
    memo: HashMap<(ElementIx, ElementIx), bool>,
}

impl Compare<'_> {
    fn unchanged(&mut self, x: ElementIx, o: ElementIx) -> bool {
        if let Some(r) = self.memo.get(&(x, o)) {
            return *r;
        }
        let r = self.shallow(x, o) && {
            let (a, b) = (self.a, self.b);
            let children = |g: &Graph, e: ElementIx| -> Vec<ElementIx> {
                g.owned_relationships(e)
                    .iter()
                    .chain(g.owned_related_elements(e))
                    .copied()
                    .collect()
            };
            let (ca, cb) = (children(a, x), children(b, o));
            ca.len() == cb.len() && ca.iter().zip(&cb).all(|(p, q)| self.unchanged(*p, *q))
        };
        self.memo.insert((x, o), r);
        r
    }

    /// The same id, metaclass and stored values; elements by id, names by their segments.
    fn shallow(&self, x: ElementIx, o: ElementIx) -> bool {
        let (a, b) = (self.a, self.b);
        let m = a.metaclass(x);
        if a.id(x) != b.id(o) || m != b.metaclass(o) {
            return false;
        }
        let end = |g: &Graph, e: &Endpoint| match e {
            Endpoint::Element(x) => (Some(g.id(*x)), None),
            Endpoint::Name(n) => {
                let q = g.name(*n);
                (None, Some((q.global, q.segments.clone())))
            }
        };
        m.stored_attributes()
            .iter()
            .all(|attr| match (a.get(x, attr.name), b.get(o, attr.name)) {
                (Some(Property::References(p)), Some(Property::References(q))) => {
                    p.len() == q.len() && p.iter().zip(q).all(|(e, f)| end(a, e) == end(b, f))
                }
                (Some(Property::Owner(p)), Some(Property::Owner(q))) => {
                    p.map(|p| a.id(p)) == q.map(|q| b.id(q))
                }
                (Some(Property::Owned(p)), Some(Property::Owned(q))) => {
                    p.len() == q.len() && p.iter().zip(q).all(|(e, f)| a.id(*e) == b.id(*f))
                }
                (p, q) => p == q,
            })
    }
}
