# ADR 0030: Text serialization and formatting

- Status: Accepted
- Date: 2026-12-05
- Context: step 1b.5, the serializer and formatter (KerML 8.2, SysML 8.2.2, KerML 10.2)

## Context

The model is the source of truth, and text is a view of it (PROJECT_PLAN §4.3): a user opens a package as SysML text, which the serializer produces "with formatting and comments preserved as stored trivia", edits it, and the edit is re-parsed and diffed into element deltas. Diagrams and forms change the model without any text. So the model must be writable as text with no source at all, and with the source where there is one, without losing what the source had. Step 1b.5 asks for model → text serialization that reuses stored trivia where the model is unchanged, a deterministic formatter with an idempotent output, and tests that text → model → text is stable for the whole corpus, that formatting is idempotent, and that comments and documentation are never lost.

KerML 10.2 makes the textual notation an interchange format: a model interchanged as text is the text of its root namespaces. It does not say which of the equivalent notations a tool writes (`:>` or `subsets`, `(a)` or `a`).

The lowering (ADR 0018) walks a syntax tree in source order, and makes each element's owned relationships in the order they are written. Comments, documentation and textual representations are elements; the white space and the `//` notes of a source are trivia, kept in the lossless syntax tree (ADR 0011) and nowhere in the model.

## Decision

Three parts, in `sysml-interchange`, delivered in four PRs (the owner's choice, 2026-12-05): the printer for KerML, then for SysML, then the formatter, then trivia reuse.

1. **The printer** (`text::print`) writes a model as text, without a source. It writes each element's owned relationships in their order, so that the text lowers to the same elements in the same order, and it has one canonical form for each construct:
   - the symbolic keywords (`:>`, `:`, `::>`, `=>`, `:>>`, `~`), and `specializes` only where KerML has no symbol;
   - one member per line, four spaces per level of nesting, `;` after a member without a body and `{ … }` around a body; an empty package body is `{}`;
   - a name quoted (`'…'`, with the escapes of KerML Table 4) only when it is not a basic name or is a keyword of the language;
   - every operator expression in parentheses, except a literal or a name: a parenthesized expression lowers to the expression itself (KerML 8.2.5.8.2), so the parentheses cost nothing and no precedence can go wrong;
   - a comment as `/*`, a line break, and each line of its body after ` * `, every line indented with the comment, which the body rules of KerML 8.2.3.3.2 (Note 1) read back as the same body; `*/` follows the last line, or a line of its own after a body that ends with a line break.
2. **The formatter** (third PR) lays out a source on its lossless syntax tree: it changes white space only, keeps every comment and note, and its output is a fixpoint.
3. **Trivia reuse** (fourth PR): printing a model with its source (`text::print_with_source`) copies the source text of every member the model has not changed, with its layout and notes, and prints only what changed.

**What stable means.** Text → model → text is stable when the printed text parses without diagnostics, lowers to a model equivalent to the original, and prints to the same text again. Two models are equivalent when they have the same elements in the same order, each with the same metaclass and the same value for every stored attribute: values with their metamodel defaults, names by their segments, elements by position. Spans and ids are not compared. The values are compared by attribute, not in the order they were set, since the order of the keywords that set them is not part of the model.

**Readings.** Where two texts lower to the same model, the printer writes one of them; where the model holds less than the text, it writes what the model holds:
- Defaults are not written: a membership's `public`, a parameter's `in` where its membership implies it, the `out` of a ReturnParameterMembership's parameter (KerML 8.3.4.7.8), which the lowering sets. An Import always has its visibility, which the grammar requires (KerML 8.2.3.4.2; ADR 0014): `public` where none is stored.
- Leading metadata that is only a typing is written as prefix metadata, `#T`, before the element's keyword; `#T` and a body member `@T;` lower to the same elements.
- A sequence is written flat, `(a, b, c)`: `(a, (b, c))` lowers to the same model (KerML 8.2.5.8.2).
- The body of a relationship holds two lists, its owned related elements and its Annotations of annotating elements (KerML 8.2.3.1), whose interleaving the model does not record; they are written in the order the elements were made, which for a lowered model is the source order.
- An owned multiplicity is written in the declaration (`[1..*]`); a body member `multiplicity [1..*];` with no name lowers the same.

**SysML readings** (second PR). The SysML lowering (ADR 0027) builds some elements without text, and implies some values from the keywords it does not see, so the printer leaves those out and writes a keyword where the model differs from what the lowering would imply:
- *What the lowering builds is not written*: a requirement's or case's empty subject, first, when the text writes none; the ConjugatedPortDefinition of every port definition (SysML 8.2.2.12, Note 1); the empty multiplicity of an `individual` definition; the empty parameters of action nodes and transitions, and the empty ends of successions (8.2.2.9.3, 8.2.2.17.4, 8.2.2.18.3). Where such an element is, it tells the form: `individual def` has its empty multiplicity after its body and `individual occurrence def` before its declaration (8.2.2.9.1); a succession with two empty ends and nothing else is a SourceSuccessionMember, written `then` before the member after it, and one whose source end alone is empty is a target succession, `then` its target (8.2.2.17.8).
- *`ref` is written where a usage would otherwise be composite*: an occurrence usage that is an undirected, non-end feature of a type that lets it be composite is composite unless written `ref` (SysML 7.6.1, 8.3.6.4; ADR 0027), so `ref` is written exactly when such a usage is not. The keyword `ref` of a ReferenceUsage, which has no other, is written only where nothing else tells the usage from another: after a cross feature or prefix metadata (`#M x` is a Usage), as a variant (`variant x` references `x`), in an interface body (a usage there without a keyword is an `end`), or with nothing else written.
- *Implied flags are not written*: the `abstract` of a variation, the `variation` and `abstract` of an enumeration definition (8.3.8.2), and the `abstract` of a message, which a flow usage is when it is abstract and has no flow ends, or has message events (8.2.2.16).
- *The reference form is preferred*: an unnamed perform, exhibit, include, event, assert, satisfy, or assumed, required, framed, verified or rendered usage whose declaration starts with a reference subsetting is written `perform a` rather than `perform action ::> a`, to which it lowers the same (8.2.2.17.2–8.2.2.26).
- *The short forms are used with no declaration*: `connect a to b`, `bind a = b`, `first a then b`, `interface a to b`, `allocate a to b`, `flow a.x to b.y`, `message e to f`; with one, the keyword, the declaration and the ends after `connect`, `bind`, `first` or `allocate` (8.2.2.13–8.2.2.16).
- *Transitions take their body's form*: in a state body every transition usage is written with `transition`, which no other member there starts with (a `then` right after the entry action is the entry succession, 8.2.2.18.1); in an action body, where `transition` is not allowed, a transition usage is a guarded succession, `first a if g then b`, or a guarded or default target succession, `if g then b` or `else b` (8.2.2.17.8). A transition's `first` is written only after a declaration.

**Formatter readings** (third PR). `text::format` changes white space only: every token stays, in order, so the text parses to the same tree, with the same diagnostics, and a valid text lowers to the same model. White space has no meaning except that a line terminator ends a single-line note (KerML 8.2.2.1, Note 3). The formatter uses the printer's layout, so the printed text is already formatted, and it reads that layout from the tree:
- *Members*: a member is a child of the root namespace, or a child of a node after that node's `{`, and it starts a line. A `{` is followed by a line break, and a `}` starts a line; an empty body is `{}`. Two exceptions stay on one line. The body of a body expression (`xs->select { in y; y }`, KerML 8.2.5.8.2) is written on one line. Two kinds of body are blocks instead: one that holds a comment or a note, whose lines must be kept, and one with a member that has a body of its own, unless that inner body is a body expression's too. The `then` of a SourceSuccessionMember is followed by its member (SysML 8.2.2.17.8).
- *Tokens on one line* are separated by one space. Punctuation joins them: no space before `;` `,` `)` `]` `.` `::` `.?` `->`, and none after `(` `[` `.` `::` `.?` `->`. The other joins: `<s>` of a short name; an invocation's `f(`; the `[` of a bracket expression or a filter (`2[kg]`, `P::*[@M]`); `a#(i)`; a prefix operator or metadata (`-x`, `~P`, `#M`, `@M`). `..` is joined in a multiplicity (`[0..*]`) and spaced as the range operator (`1 .. n`). A classification `@ T` is spaced like the printer's operator. Where joining two tokens would lex them as other tokens, a space stays.
- *What the source chose and the model does not hold is kept*:
  - Blank lines: one blank line between two members stays where the source has one or more, and none is kept after a `{` or before a `}`.
  - Notes: a note on the line of the token before it stays on that line. A note on a line of its own is indented like the member after it.
  - Line breaks inside a member: a break that a note makes indents the rest of the member one more level.
  - Multi-line comments and multiline notes move with their first line, so their later lines keep their indentation relative to it. A comment's body does not change, since its rules drop each line's leading white space (KerML 8.2.3.3.2, Note 1). The white space inside a line of a comment is part of its body and stays, even at the end of the line.
  - Line terminators: the lines the formatter breaks end with the source's first line terminator (KerML 8.2.2.1, Note 1 asks for one throughout a text). The terminators inside a comment are part of its body, which the lowering keeps, so they stay, and a source that mixes them inside its comments still mixes them.
- *Lines are not wrapped*: a long member stays on one line, as the printer writes it.
- *Text that does not parse* is laid out with the same rules. Only its white space changes, so its diagnostics stay the same.

The printer was changed in the same PR to agree with the formatter. A body expression with a comment or with a member that has a body, and the body of a transition's effect, are now written as blocks, `{`, the members on their own lines, `}`, inside their line.

**Printing with the source** (fourth PR). `text::print_with_source` takes the model, its root, and the source an earlier version of the model was lowered from, with the model lowered from it (`Source { text, graph }`). The source's model carries the spans.
- *Identity.* An element of the model is the source's element with the same id, the identity the editing model keeps across edits (PROJECT_PLAN §4.3). It is *unchanged* when four things hold:
  - it has the same metaclass;
  - every stored attribute has the same value, with elements compared by id and names by their segments;
  - its owned relationships and owned related elements are the same, in order;
  - each of those is unchanged too, at any depth.
- *What is copied.* An unchanged model is printed as its source, byte for byte. Otherwise the reuse is decided member by member, in every body the printer writes. An unchanged member's text is copied, from its first token to its last: the span of its membership and of the element that membership owns. With it go:
  - the blank lines and notes on the lines before it, after the line of the token before it;
  - the notes after it on its last line.

  A `then` and the member after it are copied together when both are unchanged (SysML 8.2.2.17.8).
- *What is printed.* A changed member is printed in the canonical form, and the members inside it are again copied where unchanged. It keeps the notes and blank lines the source had around it, a note before it on its own line included (for a `then` and its member, those before the `then`). Two more kinds of note are kept when their body is reprinted:
  - a note on the line of the body's `{`, which goes with neither the head nor a member, becomes the first line of the body;
  - the notes after a body's last member, before its `}` or at the end of the text, stay at its end.
- *Indentation.* Copied text loses the indentation of its first line, and the printer indents it where it goes, so its later lines keep their indentation relative to it. A line with nothing but white space becomes empty, with `\r\n` too.
- *Byte-order mark.* A leading byte-order mark is the text's, not its first member's (ADR 0013): the printed text starts with it when the source does, and no member's copied text holds it.
- *Line terminators.* The printed lines end with the source's first line terminator. A copied line keeps the `\r` of its `\r\n`, which in a comment is part of its body.
- *Note 1: notes inside a changed head are lost.* A note between the tokens of a changed member's declaration, such as `part p // note` followed by `: P;` on the next line, is lost, as are the notes of a member the edit deletes. The head is printed from the model, which does not hold notes.
- *Note 2: copied text keeps its meaning only if its context does.* Copied text lowers to the same elements only where its context is the same. The lowering implies some values from the owner, such as a usage's `isComposite` or a parameter's direction. An edit that changes the owner in a way that changes what its members' text implies (a `part def` made an `attribute def`) gives a text that lowers to another model.

## Consequences

- `sysml-interchange` depends on `sysml-model` and `sysml-syntax`; its tests lower text through `sysml-semantics` and read the corpus through `sysml-corpus`.
- `tests/text.rs` checks the round trip for the 36 KerML library files and the 191 valid KerML snippets (first PR), and for the 58 SysML library files, SimpleVehicleModel, the 319 valid SysML snippets, the 1k synthetic model and the 50k working set (second PR), with cases for the constructs the corpus does not write. `tests/text.rs` also checks that the printed text is already formatted. `tests/format.rs` (third PR) checks formatting for the 95 corpus files, every snippet (the invalid ones too) and the synthetic models. For each, it checks that the formatted text has the same tree and diagnostics, that a valid text lowers to the same model, that formatting it again changes nothing, and that no line ends with white space outside a comment or note. It also has cases for the layouts the printer does not write. `tests/source.rs` (fourth PR) prints the 95 corpus files, the 510 valid snippets and the synthetic models with their sources. Each unchanged model must print as its source. After each of two edits made on the model, renaming the middle named element and adding a package at the end, the text must parse without diagnostics, lower to the edited model (compared through the canonical printer), and keep every note of the source. Cases check the exact text an edit gives.
- The printer writes what the model holds, so a model with an element the textual notation cannot express (an element made by the API in a shape no production gives, or an implied one) has no text that lowers back to it: such an element is written in the form of the nearest construct, and the round trip does not hold for it. The printer is for the fragments the lowering makes, and for edits of them. Two cases of this:
  - *A required part that is missing.* A metadata body feature that redefines nothing, a named metadata feature with no typing, or a connector with one end has no text (KerML 8.2.5.5.1, 8.2.5.12). The printer still writes the keyword of the missing part (`:>>`, `:`, `( … )`), so that the text fails to parse, which is reported, rather than lowering to another model, which would not be.
  - *Characters with no escape.* KerML Table 4 escapes `\b`, `\t`, `\n`, `\f` and the quotes; a string or a name with any other control character, such as a carriage return, is written as it is, and the lexer rejects it. Such a value cannot be interchanged as text.
