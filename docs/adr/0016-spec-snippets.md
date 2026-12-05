# ADR 0016: Spec snippets in the corpus

- Status: Accepted
- Date: 2026-11-20
- Context: step 1a.5, moved from Phase 0 (PROJECT_PLAN §6)

## Context

The KerML and SysML specifications illustrate the language with hundreds of textual examples. They are test cases written by the authors of the language: a conforming parser must accept the valid ones. PROJECT_PLAN §6 moved them out of Phase 0 because the per-clause text (`scripts/extract_spec_text.py`, `pdftotext -layout`) does not separate code from prose. In that text, code, keywords in sentences, bullet lists and table cells all look alike.

The specifications may not be committed (ADR 0004), so neither may the snippets. They must be derived from the pinned PDFs on every machine, in the same way every time.

## Decision

`scripts/extract_spec_snippets.py` extracts the snippets into `docs/specs/snippets/` (git-ignored): one file per snippet and an `index.json`. CI runs it after fetching the specs. It needs `pdftohtml` from poppler 24.02, the release on Ubuntu 24.04. The script refuses any other release, because another one may group the text runs differently, and that would change the snippets and their ids. For the same reason the CI runners are pinned to `ubuntu-24.04` rather than `ubuntu-latest`. Moving to a new poppler release is a reviewed change: update `POPPLER`, re-extract, and check the per-clause counts. The rules are these.

1. **Fonts.** `pdftohtml -xml` gives every run of text with its position and font. Both specifications set code in Courier New, prose in Times New Roman and headings in Arial.
2. **Code lines.** A line whose runs are all Courier is a code line. A sentence with a keyword in Courier also has Times runs, so it is prose.
3. **Blocks.** Consecutive code lines form a block. A prose line ends it, but the page header and footer (the top 7% and bottom 8% of a page) do not, so a block that continues on the next page stays whole.
4. **Clause.** A block belongs to the last numbered Arial heading of at least 14 points before it. The heading is read from its leftmost run. A top-level heading such as `8 Semantics` ends the clause before it.
5. **Scope.** The scope is KerML clauses 7 (language description) and 8.4 (semantics, whose examples show the implied relationships), and SysML Part 1 clause 7. The other clauses hold EBNF (8.2), OCL (8.3), JSON (KerML 10) and library listings, which are not models. Within the scope, a block is kept only if it has `;`, `{`, `}` or the end of a comment, and does not start like an EBNF production. That removes keyword tables and productions quoted in the text.
6. **Wrapped words.** A line at the start or end of a block that is one bare identifier, in one run, is the last word of a wrapped sentence, set in Courier. It is dropped.
7. **Layout.** The text keeps its indentation and its blank lines:
   - The indentation comes from the runs' positions, in characters of the median Courier width.
   - Two runs are separate words when a gap of more than 0.3 characters lies between them in the PDF, even if the column rounds down to the end of the text. Runs that touch, as at a font change inside `Performances::Evaluation`, are one word.
   - A blank line is a gap of more than 1.6 times the smallest line spacing.

**Ids** are `<spec>/<clause>/<n>`, for example `kerml/7.2.5.4/1`, numbering the snippets of each clause from 1. They are stable while the PDFs and these rules are. `sysml-corpus` tests the count per clause, so any change shows up as a test failure.

**Expectations.** Every snippet is `Expectation::Valid` unless `crates/sysml-corpus/snippets.json` says otherwise. That table holds only ids and a reason, never spec text. There are two other expectations:
- `Fragment`: part of a model, or a schematic with placeholders such as `...`, `{ body }` or `expr`. A fragment is not a complete root namespace, so it is not required to parse.
- `Invalid`: not valid KerML. The parser must report an error. This covers the spec's own mistakes, such as `readonly`, `import C;` (ADR 0014), `redefine step` or a missing `{`, and one extraction artifact.

A KerML snippet marked valid must parse with zero diagnostics. A snippet marked invalid must have at least one, so a stale entry fails the test once the parser starts to accept it. The table is the place to record a judgment, and each entry is reviewed against the PDF.

**Open names** (amended in step 1a.12). A valid snippet is complete syntax, but often part of a larger model that the specification leaves unwritten: `type C specializes Anything disjoint from A, B;` declares neither `A` nor `B`, and `Anything` is visible only through an import. So "valid" cannot mean that every name resolves. `crates/sysml-corpus/snippet_open_names.json` records, for each valid snippet that names what it does not declare, what it gives when it is one file of a project with the libraries of its language (the KerML libraries for a KerML snippet; since step 1b.4, all the libraries for a SysML one): every occurrence of a name that does not resolve, as written, and the code of every validation diagnostic. It holds ids, identifiers and constraint names only, like the reasons of `snippets.json`.
- Every other valid snippet must resolve with zero diagnostics (`crates/sysml-libraries/tests/snippets.rs`; Phase 1a exit criterion X1.2 for KerML, step 1b.4 for SysML).
- A recorded snippet must give exactly what is recorded. An occurrence the engine stops or starts resolving, or a diagnostic it gains or loses, fails the test, so the record cannot go stale, and a change in what the engine does with these snippets is always reviewed.
- The record does not prove that the recorded diagnostics are right. In step 1a.12 every diagnostic of a valid snippet was in one with open names, and none was in a snippet whose names all resolve.
- The record is generated from the engine and reviewed. The cases where a name is declared in its snippet but still open were checked against KerML 8.2.3.5.2. They are names reached through an open type (a feature chain through a feature whose type is open), and the cross features of 8.4.4.5.1, whose `crosses` chains start at a member of the end feature itself. A `crosses` clause is a Specialization, whose names resolve in the namespace that owns the end feature, so that member is not visible there.
- In step 1a.12: 191 valid KerML snippets, of which 43 resolve with zero diagnostics and 148 leave names open: 507 occurrences of 428 distinct names, with 118 diagnostics. The SysML snippets get the same treatment in Phase 1b.

## Alternatives

- **`pdftotext` and the parser as the filter**, keeping whatever parses. This was rejected: it cannot tell a parser bug from prose, and a snippet that should parse but does not would silently disappear.
- **Hand-copied examples**, as in the step 1a.3 tests. These were not extended: hand copies do not scale to 900 snippets, and they would put spec text in the repository.

## Consequences

- 221 KerML snippets: 191 valid, all parsing with zero diagnostics; 20 fragments; 10 invalid. There are also 702 SysML snippets, collected only; they must parse by step 1b.1, when their expectations are added.
- The `rust`, `wasm` and `msrv` CI jobs install poppler-utils and run the extraction, which takes about a second. On wasm32, `sysml-corpus/build.rs` embeds the snippets.
- On a new machine, `python scripts/extract_spec_snippets.py` must run once after `fetch_specs.py fetch`. Until it has, `sysml_corpus::snippets()` returns an error that names the command.
- Rule 5's scope can grow, for example to SysML clause 8.4, by adding the clause to `DOCS`. The per-clause counts then change in a reviewed commit.
