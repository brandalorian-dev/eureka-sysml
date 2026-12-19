# CLAUDE.md: working on Eureka SysML

The project plan is `docs/proj-mgmt/PROJECT_PLAN.md`. Read §4 (architecture) and §6 (phases) before starting a feature.

## Hard rules

- **Never commit anything under `docs/specs/`.** It holds the OMG specifications, which are fetched locally and listed in `specs.lock.json`. CI fails if any file there is tracked.
- **Never commit generated code.** Code generated from the spec files is produced at build time (for example, `crates/sysml-model/build.rs`).
- **Spec behavior must cite its clause** in a comment, for example `// KerML 8.4.4.3` or `// API PIM 7.1.2`. If the spec is ambiguous, write down the interpretation in an ADR (`docs/adr/`).
- **Test first, from the spec.** Write failing tests from the spec rules (library corpus, implied-relationship tables, API Annex A cases) before implementing.
- **No reuse of OMG pilot implementation code.** The pilots may be used only as behavioral references.
- Commits are signed off (`git commit -s`). Keep changes small: one issue per branch and PR.

## Spec lookup

Run `python scripts/fetch_specs.py fetch`, then `python scripts/extract_spec_text.py` and `python scripts/extract_spec_snippets.py`. After that, the specs are available locally:

| Need | Look in |
|---|---|
| One clause of a spec | `docs/specs/text/<kerml\|sysml-part1\|sysml-part2\|api>/<clause>-<title>.md`. `INDEX.md` in each folder lists every clause. |
| Metamodel (JSON schema) | `docs/specs/normative/SysML.json` (a superset of `KerML/normative/KerML.json`) |
| Standard libraries | `docs/specs/KerML/normative/*.kpar` (KerML) and `docs/specs/normative/*.kpar` (SysML), which are ZIP files of `.kerml`/`.sysml` sources |
| API | `docs/specs/api/omg/normative/OpenAPI.json`, `Schema.json` |
| Example model | `docs/specs/informative/ptc-25-04-31.sysml` (SimpleVehicleModel) |
| Spec examples (snippets) | `docs/specs/snippets/<kerml\|sysml>/<clause>-<n>.<ext>` and `index.json`, from `extract_spec_snippets.py` (ADR 0016) |
| Library element UUIDs (test oracle) | `docs/specs/SysML-v2-Release/2025-02/sysml.library.xmi/` (`elementId` attributes; ADR 0009). Root namespace ids are not normative. |

Commonly needed clauses:
- KerML 8.2: textual grammar
- KerML 8.4.2–8.4.4: semantic constraints and implied relationships
- KerML 10: interchange (`.kpar`, JSON)
- KerML 9.1: library UUIDs
- SysML 8.2.2: textual notation
- SysML 8.2.3: graphical notation
- SysML 9.2.20: standard views
- API 7.1.2: versioning rules
- API Annex A: conformance tests

## Environment

Development happens in WSL2 (Ubuntu 24.04); CI runs on `ubuntu-24.04`, pinned for its poppler 24.02, which the snippet extraction checks (ADR 0016).
- Keep the repo on the Linux filesystem (`~/code/eureka-sysml`), not under `/mnt/c`. Builds there are much faster, and file modes and case sensitivity behave correctly.
- The git config must use Linux values: `core.filemode=true`, `core.symlinks=true`, `core.ignorecase=false`, `core.autocrlf=false`. `.gitattributes` enforces LF line endings, so never write CRLF.
- `python` is Python 3 (via `python-is-python3`); `python3` also works.
- Rust comes from `rustup`, and `rust-toolchain.toml` pins stable with rustfmt, clippy and `wasm32-unknown-unknown`.
- `pdftotext` and `pdftohtml` (`poppler-utils`) are needed for `extract_spec_text.py` and `extract_spec_snippets.py`.
- Installed: `cargo-deny` (run `cargo deny check` before a PR), `gh` (run `gh auth login` once before PR work), Node and pnpm (for `apps/web`), and Docker.
- `wasm-bindgen-cli` 0.2.130 (`wasm-bindgen-test-runner`) runs WASM tests under Node. It must match the `wasm-bindgen` crate's version exactly, and it does not accept `cargo test -q`: `CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=wasm-bindgen-test-runner cargo test --target wasm32-unknown-unknown`.
- Not installed yet: `wasm-pack` (`cargo install --locked wasm-pack`, needed in Phase 1a step 1a.1) and PostgreSQL. For the `sysml-store` integration tests, run PostgreSQL in Docker rather than installing it in WSL, to match the CI service container.
- There is no `rustfmt.toml`, so rustfmt's default width of 100 applies.

## Commands

```sh
python scripts/fetch_specs.py fetch|verify|status   # spec files (lock maintainers: `lock`)
python scripts/check_schema_assumptions.py           # validate codegen assumptions
python scripts/extract_spec_text.py                  # per-clause spec text
python scripts/extract_spec_snippets.py              # spec examples into docs/specs/snippets (ADR 0016)
cargo fmt --all && cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo build --workspace --target wasm32-unknown-unknown
cargo test --workspace --bench '*'                   # run each benchmark once (as CI does)
cargo bench -p sysml-bench                           # measure the benchmarks
python scripts/check_instruction_budget.py crates/sysml-bench/baselines.json library-load \
  target/release/examples/library_load_probe        # the CI gate on instruction counts (ADR 0025; needs valgrind)
python scripts/check_uuid_oracle.py                  # the UUID oracle still follows KerML 9.1
python -m unittest discover -s scripts/tests         # tests of the Python scripts
CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=wasm-bindgen-test-runner \
  cargo test --workspace --target wasm32-unknown-unknown --no-fail-fast   # every test as WebAssembly (ADR 0010)
python scripts/check_wasm_parity.py NATIVE_LOG WASM_LOG   # same tests pass on both (CI does this)
wasm-pack build crates/sysml-wasm --target web --out-dir ../../target/wasm-pkg/sysml-wasm && node scripts/smoke_wasm_pkg.mjs
python scripts/sbom.py                               # CycloneDX SBOMs into target/sbom (needs cargo-cyclonedx)
cargo deny check                                     # licenses, advisories, sources (as in CI)
```

`build.rs` reads the specs from `docs/specs/`. Set `EUREKA_SPECS_DIR` to use a copy somewhere else.

## Architecture in one paragraph

A Rust core in `crates/` compiles natively (for the server) and to WASM (for the browser):
- `sysml-syntax`: lossless, error-tolerant lexer and parser (ADR 0011; a leading byte-order mark is trivia, ADR 0013) and the `Diagnostic` type (ADR 0012). Since step 1a.4: the whole KerML grammar (8.2.3–8.2.5), with expressions as a Pratt parser over Table 6 (ADRs 0014, 0015). Since step 1b.1, the SysML grammar (8.2.2) in `grammar/sysml.rs`: SysML members on KerML's names, bodies and expressions, chosen by `Parser::sysml()`, with node kinds named after the SysML metaclasses (readings in ADR 0026; tests in `tests/sysml_*.rs`). Every SysML source of the corpus, the SysML snippets as `snippets.json` expects them, and the synthetic models parse (`tests/sysml_corpus.rs`). Grammar tests use inline `expect-test` snapshots: `UPDATE_EXPECT=1 cargo test -p sysml-syntax`, then review the diff. Long fuzz run: `cargo test -p sysml-syntax --test fuzz -- --ignored` (`FUZZ_SECONDS`, `FUZZ_SEED`)
- `sysml-model`: generated metaclasses, and the arena element graph (ADR 0017): dense `ElementIx`, a UUID map, the stored core, and typed views of the stored attributes (76 of KerML, 21 of SysML) generated from `KerML.xmi` and `SysML.xmi`, with the rules and constraints of both
- `sysml-api-types`: API records (Project, Commit, DataVersion, Query, …) generated from the API `Schema.json`; spec corrections in ADR 0005
- `sysml-synth` (test infrastructure): deterministic synthetic SysML models at any size (`Config::with_target_elements`), for benchmarks and scale tests. `Stats::elements` is the lowering's exact count (`sysml-libraries`' `tests/synthetic.rs`, which also resolves the 1k model with zero diagnostics; the 1M model, whole, on demand: `cargo test --release -p sysml-libraries --test synthetic -- --ignored`)
- `sysml-wasm`: the `wasm-bindgen` interface the browser worker calls; a skeleton since step 1a.1 (ADR 0010)
- `sysml-bench` (test infrastructure): the PROJECT_PLAN §7 budgets as data (`BUDGETS`, kept equal to the plan by a test) and the `divan` benchmarks; ADR 0007
- `sysml-interchange`: model interchange (KerML 10). Since step 1a.11, reading project interchange files (`kpar`, KerML 10.3) with the archive errata of ADR 0006; tests in `tests/kpar.rs`. The `sysml-libraries` build reads the archives through it, so no test infrastructure is in a shipped crate's build (ADR 0008). Since step 1b.5, the canonical printer `text::print` (KerML 10.2, ADR 0030): a lowered fragment as text, without its source, KerML and SysML (the SysML half in `text/sysml.rs`); `tests/text.rs` checks that text → model → text is stable for the whole corpus and the synthetic models (`PRINT=<source id>` shows a printed file; add `-- --nocapture` when the test passes). Since step 1b.5 too, the formatter `text::format` (`text/format.rs`): white space only, in the printer's layout, idempotent; `tests/format.rs` checks it for the whole corpus, the snippets and the synthetic models (`FORMAT=<source id>` shows a formatted file); and `text::print_with_source` (`text/source.rs`), which copies the text of the members a model has not changed from the source it was lowered from, checked by `tests/source.rs` (`SOURCE=<source id>`)
- `sysml-corpus` (test infrastructure): the standard libraries and example models from `docs/specs/`, checked against `specs.lock.json`, with the archive types re-exported from `sysml-interchange`. Corpus tests use `sysml_corpus::Corpus::load()` and iterate `sources()`; library archive errata in ADR 0006. The spec snippets come from `sysml_corpus::snippets()`, each with its `expect`ation from `crates/sysml-corpus/snippets.json` (ADR 0016); the names a valid snippet leaves open (declared elsewhere in the spec), KerML and SysML, are in `snippet_open_names.json`, checked by `sysml-libraries`' `tests/snippets.rs`
- `sysml-semantics`: since step 1a.6, the lowering from syntax trees to the graph (`lower`, ADR 0018), tested element by element against the pilot's library XMI (`tests/oracle.rs`). Since step 1b.2, the SysML lowering too (`lower/sysml.rs`, with the parts of action nodes and transitions in `lower/actions.rs`; ADR 0027): `lower` takes the file's language; tested against the pilot's `.sysmlx`, all 58 files (the SysML half of `tests/oracle.rs`), by production (`tests/lower_sysml_*.rs`, sharing `tests/dump`), and by per-metaclass counts of the libraries and SimpleVehicleModel (`tests/lower_sysml_counts.rs`). Since step 1a.7, name resolution on `salsa` queries (`resolve.rs`, ADR 0019), with the implied specializations and redefinitions it needs (`implied.rs`, ADR 0020), tested name by name against the pilot (`tests/resolve_oracle.rs`). Since step 1a.8, the derived properties and operations of KerML 8.3 in `derived/` by layer (`root.rs`, `types.rs` for Core, `kernel.rs`, and model-level evaluation in `evaluate.rs`; ADR 0021), one function and one test (`tests/derived.rs`, `tests/derived_core.rs`, `tests/derived_kernel.rs`, `tests/derived_evaluate.rs`) per rule or operation; `derived.json` is the inventory with their status, kept equal to `KerML.xmi` by `tests/derived_inventory.rs`, and `path()` is checked through the library element ids (`tests/derived_oracle.rs`). Queries read `structure` (span-free), not `lowered`, so a layout edit stops early. Since step 1a.9, each file's implied relationships, and the implied elements they own, are an overlay on its fragment (`materialize.rs`, ADR 0022): the derived properties read the two as one `view`, and resolution reads the fragment (it reaches the view only to evaluate filter conditions, a fixpoint cycle). The semantic constraints are in `checks.rs`, one `check_…` function and one golden test (`tests/checks.rs`) per `check…` constraint; `checks.json` is the inventory with their status, kept equal to `KerML.xmi` by `tests/checks_inventory.rs`. Since step 1a.10, the validation constraints are in `validate.rs`, one `validate_…` function and one test (`tests/validate.rs`) per `validate…` constraint, whose violations are the file's diagnostics (`validate::diagnostics`, ADR 0012); `validations.json` is their inventory (`tests/validations_inventory.rs`), and ADR 0023 records the readings. Since step 1a.11, `identity::element_id` gives the KerML 9.1 `elementId` of every element of a top-level standard library package, implied ones included, checked against the pilot's ids by `tests/derived_oracle.rs`. Since step 1b.3, the SysML constraints (`SYSML_CONSTRAINTS`, generated from `SysML.xmi`): the implied relationships of SysML 8.4 join those of KerML in `implied.rs` and the overlay (with the default multiplicity of SysML 7.6.3, and `mayTimeVary` as a usage's `isVariable`), one `check_…` function per `check…` constraint in `sysml_checks.rs` and one `validate_…` function per `validate…` constraint in `sysml_validate.rs`, which `checks::violations` and `validate::violations` report with the KerML ones; the derived properties they read are in `derived/sysml.rs`. The inventories are `sysml_checks.json` and `sysml_validations.json` (`tests/sysml_checks_inventory.rs`, `tests/sysml_validations_inventory.rs`), the tests `tests/sysml_checks.rs`, `tests/sysml_validate.rs` and `tests/sysml_semantics.rs`, and ADR 0028 records the readings
- `sysml-libraries`: since step 1a.11, the standard libraries pre-resolved into a snapshot at build time (ADR 0024). `build.rs` loads the KerML libraries from the pinned archives and writes, per file, its text and image (`sysml_semantics::image`: the lowered fragment, every name end resolved, the overlay) in postcard, behind a header of format, release, archive checksums, crate version and the files' fingerprint; `load` puts them into a database, where `lowered`, `resolve_end` and `overlay` answer from the images. `tests/snapshot.rs` checks that loaded libraries are what their text gives. Since step 1b.4 the SysML libraries are in the snapshot too, in a second layer: the KerML images are resolved among the KerML libraries alone (`Libraries::kerml` for a KerML project), the SysML ones among all (ADR 0024, amended). `tests/sysml_libraries.rs` checks that the SysML libraries and SimpleVehicleModel have zero diagnostics (slow in a debug build), and `tests/sysml_identity.rs` that their element ids are the pilot's (SysML 9.1; readings in ADR 0029)
- `sysml-versioning`: API PIM commit, diff and merge rules
- `sysml-store`: PostgreSQL
- `sysml-server`: axum, the REST PSM, and `/x/…` extensions

The TypeScript UI (`apps/web`, from Phase 3) talks to the server and to the WASM worker. PostgreSQL stores element versions as JSONB in the KerML 10.4 JSON format. Element IDs are API DataIdentity IDs.

## Conventions

- Rust edition 2021, `unsafe` forbidden, clippy warnings are errors in CI.
- Licenses: our code is Apache-2.0, and dependency licenses must pass `deny.toml`. Each new file starts with `SPDX-License-Identifier: Apache-2.0`.
- Python scripts use only the standard library unless there is a strong reason.
- **Every test also runs as WebAssembly (ADR 0010).** Each test module and test file starts with `#[cfg(target_arch = "wasm32")] use wasm_bindgen_test::wasm_bindgen_test as test;`, or CI's parity check fails. Tests read spec files with `sysml_corpus::read_spec(path)` and repository files with `include_str!`, never `std::fs`, because wasm32 has no file system. A spec file a test needs on WASM is embedded by `crates/sysml-corpus/build.rs`: the corpus files, the KerML library XMI (`is_kerml_library_xmi`), the extracted snippets, and any other file listed in `EXTRA`.
