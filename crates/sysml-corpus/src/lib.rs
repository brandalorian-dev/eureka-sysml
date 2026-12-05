// SPDX-License-Identifier: Apache-2.0
//! Test corpus harness (PROJECT_PLAN §8: "Conformance corpus as the acceptance gate").
//!
//! [`Corpus::load`] reads every model in the local, never-committed `docs/specs/` that
//! `specs.lock.json` lists:
//! - the 10 standard libraries (3 KerML, 7 SysML), as project interchange files (`.kpar`,
//!   KerML 10.3), with their `.project.json` and `.meta.json`;
//! - the example models (`informative/*.sysml`, such as SimpleVehicleModel).
//!
//! Each [`Source`] has a stable id, its [`Language`] and its text. Every library file and example
//! model is a valid model; the spec [`Snippet`]s carry an [`Expectation`]. Parser, semantics and
//! interchange tests iterate [`Corpus::sources`] and report failures by id.
//!
//! The archives are read by `sysml_interchange::kpar` (KerML 10.3), whose types this crate
//! re-exports. The OMG archives deviate from KerML 10.3 in a few places. Those are corrected by
//! the [`ERRATA`] table and recorded in ADR 0006.
//!
//! The corpus loads on every target. WebAssembly has no file system, so on wasm32 [`read_spec`]
//! serves copies of the spec files that `build.rs` embeds at build time.

use serde_json::Value;
use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;

mod files;
pub use files::{
    is_corpus_file, is_kerml_library_xmi, is_sysml_library_xmi, KERML_LIBRARY_XMI, LIBRARY_XMI,
};
use sysml_interchange::kpar::is_library_archive;
pub use sysml_interchange::kpar::{
    Checksum, Checksums, Erratum, Language, Library, Meta, Project, Source, Usage, ERRATA,
    MAX_ENTRY_BYTES,
};

/// The path of the XMI serialization of a KerML library source, by its id
/// (`Kernel Semantic Library/Base.kerml` gives `…/Kernel Libraries/Kernel Semantic Library/Base.kermlx`):
/// the abstract syntax the OMG pilot implementation built from it, used as a test oracle.
pub fn kerml_library_xmi(source_id: &str) -> String {
    format!("{KERML_LIBRARY_XMI}{source_id}x")
}

/// The path of the XMI serialization of a SysML library source, by its id: the project name
/// `SysML Systems Library` is the folder `Systems Library`, and `SysML <name> Library` the folder
/// `Domain Libraries/<name>` (`SysML Quantities and Units Library/ISQ.sysml` gives
/// `…/Domain Libraries/Quantities and Units/ISQ.sysmlx`). `None` for any other project.
pub fn sysml_library_xmi(source_id: &str) -> Option<String> {
    let (project, path) = source_id.split_once('/')?;
    let name = project.strip_prefix("SysML ")?.strip_suffix(" Library")?;
    Some(if name == "Systems" {
        format!("{LIBRARY_XMI}Systems Library/{path}x")
    } else {
        format!("{LIBRARY_XMI}Domain Libraries/{name}/{path}x")
    })
}

/// The local spec folder: `EUREKA_SPECS_DIR` if set, otherwise `docs/specs/` in this repository.
pub fn specs_dir() -> PathBuf {
    std::env::var_os("EUREKA_SPECS_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/specs")))
}

/// The contents of the repository's `specs.lock.json`, compiled in so that it is available on
/// every target. [`Corpus::load`] checks every corpus file against it, so `EUREKA_SPECS_DIR` must
/// point at a folder holding the files this lock pins. Editing the file takes effect at the next
/// build.
pub const LOCK: &str = include_str!(concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../specs.lock.json"
));

#[cfg(target_arch = "wasm32")]
mod embedded {
    include!(concat!(env!("OUT_DIR"), "/embedded_specs.rs"));
}

/// Read a spec file by its path in `specs.lock.json`, for example
/// `KerML/normative/KerML-Model-Interchange.json`.
///
/// Natively this reads from [`specs_dir`]. On wasm32, which has no file system, it serves the
/// copy embedded at build time; `build.rs` embeds the corpus files and the few others the tests
/// read.
pub fn read_spec(path: &str) -> Result<Vec<u8>, CorpusError> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let full = specs_dir().join(path);
        std::fs::read(&full).map_err(|e| CorpusError(format!("{}: {e}", full.display())))
    }
    #[cfg(target_arch = "wasm32")]
    {
        embedded::FILES
            .iter()
            .find(|(p, _)| *p == path)
            .map(|(_, bytes)| bytes.to_vec())
            .ok_or_else(|| {
                CorpusError(format!(
                    "{path} is not embedded for wasm32; add it to EXTRA in crates/sysml-corpus/build.rs"
                ))
            })
    }
}

/// What a spec snippet is expected to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Expectation {
    /// A valid model: it parses, resolves and validates without errors. Every standard library
    /// file and example model is valid, and so is every spec snippet not marked otherwise.
    Valid,
    /// Part of a model, or a schematic with placeholders such as `...`: not a complete root
    /// namespace, so not required to parse (spec snippets only, ADR 0016).
    Fragment,
    /// Not a valid model: the parser must report an error. For spec snippets that are mistakes in
    /// the specification, or extraction artifacts (ADR 0016).
    Invalid,
}

/// What a valid spec snippet that names what it does not declare gives when resolved against the
/// libraries of its language, the KerML ones for a KerML snippet and all for a SysML one
/// (`snippet_open_names.json`, ADR 0016). A spec example is often
/// complete syntax but part of a larger model, which the specification leaves unwritten.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpenSnippet {
    /// Every occurrence of a name that does not resolve, as written (segments joined by `::`,
    /// `$::` first if global), sorted, repeats kept.
    pub open: Vec<String>,
    /// The codes of its validation diagnostics, sorted, repeats kept.
    pub diagnostics: Vec<String>,
}

/// The snippets of `snippet_open_names.json`, by id.
pub fn snippet_open_names() -> Result<BTreeMap<String, OpenSnippet>, CorpusError> {
    let bad = |what: String| CorpusError(format!("snippet_open_names.json: {what}"));
    let table: Value = serde_json::from_str(include_str!("../snippet_open_names.json"))
        .map_err(|e| bad(e.to_string()))?;
    let table = table
        .as_object()
        .ok_or_else(|| bad("not an object".to_owned()))?;
    let strings = |id: &str, entry: &Value, field: &str| {
        entry[field]
            .as_array()
            .ok_or_else(|| bad(format!("{id}: no `{field}` list")))?
            .iter()
            .map(|n| n.as_str().map(str::to_owned))
            .collect::<Option<Vec<_>>>()
            .ok_or_else(|| {
                bad(format!(
                    "{id}: `{field}` holds something that is not a string"
                ))
            })
    };
    let mut out = BTreeMap::new();
    for (id, entry) in table {
        if id.starts_with('$') {
            continue;
        }
        let snippet = OpenSnippet {
            open: strings(id, entry, "open")?,
            diagnostics: strings(id, entry, "diagnostics")?,
        };
        out.insert(id.clone(), snippet);
    }
    Ok(out)
}

/// A textual example from a specification (step 1a.5, ADR 0016), extracted from the PDF by
/// `scripts/extract_spec_snippets.py` into `docs/specs/snippets/`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snippet {
    /// The source. Its id is `<spec>/<clause>/<n>`, for example `kerml/7.2.5.4/1`, and its path
    /// is under `docs/specs/snippets/`.
    pub source: Source,
    /// What it is expected to do.
    pub expect: Expectation,
    /// `kerml` or `sysml` (SysML v2.0 Part 1).
    pub spec: String,
    /// The clause the example is in, for example `7.2.5.4`.
    pub clause: String,
    /// The page of the PDF it starts on.
    pub page: u32,
    /// Why the snippet is not valid, if it is not (`crates/sysml-corpus/snippets.json`).
    pub reason: Option<String>,
}

/// The expectations of the spec snippets that are not valid models, by id, with the reason:
/// `crates/sysml-corpus/snippets.json`, compiled in.
pub fn snippet_expectations() -> Result<BTreeMap<String, (Expectation, String)>, CorpusError> {
    let table: Value = serde_json::from_str(include_str!("../snippets.json"))
        .map_err(|e| CorpusError(format!("snippets.json: {e}")))?;
    let table = table
        .as_object()
        .ok_or_else(|| CorpusError("snippets.json: not an object".to_owned()))?;
    let mut out = BTreeMap::new();
    for (id, entry) in table {
        if id.starts_with('$') {
            continue;
        }
        let expect = match entry[0].as_str() {
            Some("fragment") => Expectation::Fragment,
            Some("invalid") => Expectation::Invalid,
            other => {
                return Err(CorpusError(format!(
                    "snippets.json: {id}: unknown {other:?}"
                )))
            }
        };
        let reason = entry[1].as_str().unwrap_or_default().to_owned();
        out.insert(id.clone(), (expect, reason));
    }
    Ok(out)
}

/// The spec snippets, in the order of the specifications (ADR 0016). They are not in
/// `specs.lock.json`: `python scripts/extract_spec_snippets.py` extracts them from the pinned PDFs
/// into `docs/specs/snippets/`, and on wasm32 `build.rs` embeds them.
pub fn snippets() -> Result<Vec<Snippet>, CorpusError> {
    let index = read_spec("snippets/index.json").map_err(|e| {
        CorpusError(format!(
            "{e}. Run `python scripts/extract_spec_snippets.py` to extract the spec snippets."
        ))
    })?;
    snippets_from(&index, read_spec)
}

/// The snippets of an `index.json` (version 1), reading each file with `read`. Anything the
/// index does not state exactly (its version, a field, the language) is an error rather than a
/// guess, so that a newer extraction cannot be misread.
fn snippets_from(
    index: &[u8],
    read: impl Fn(&str) -> Result<Vec<u8>, CorpusError>,
) -> Result<Vec<Snippet>, CorpusError> {
    let bad = |what: String| CorpusError(format!("snippets/index.json: {what}"));
    let index: Value = serde_json::from_slice(index).map_err(|e| bad(e.to_string()))?;
    if index["version"].as_u64() != Some(1) {
        return Err(bad(format!(
            "version {} is not 1: re-extract with `python scripts/extract_spec_snippets.py`",
            index["version"]
        )));
    }
    let entries = index["snippets"]
        .as_array()
        .ok_or_else(|| bad("no `snippets` list".to_owned()))?;
    let expectations = snippet_expectations()?;
    let mut out = Vec::new();
    for (n, entry) in entries.iter().enumerate() {
        let field = |name: &str| {
            entry[name]
                .as_str()
                .map(str::to_owned)
                .ok_or_else(|| bad(format!("entry {n} has no string `{name}`")))
        };
        let id = field("id")?;
        let path = format!("snippets/{}", field("path")?);
        let language = match field("language")?.as_str() {
            "kerml" => Language::KerML,
            "sysml" => Language::SysML,
            other => return Err(bad(format!("{id}: unknown language `{other}`"))),
        };
        let page = entry["page"]
            .as_u64()
            .and_then(|p| u32::try_from(p).ok())
            .ok_or_else(|| bad(format!("{id}: no numeric `page`")))?;
        let text =
            String::from_utf8(read(&path)?).map_err(|e| CorpusError(format!("{path}: {e}")))?;
        let (expect, reason) = match expectations.get(&id) {
            Some((expect, reason)) => (*expect, Some(reason.clone())),
            None => (Expectation::Valid, None),
        };
        out.push(Snippet {
            source: Source {
                id,
                path,
                language,
                text,
            },
            expect,
            spec: field("spec")?,
            clause: field("clause")?,
            page,
            reason,
        });
    }
    Ok(out)
}

/// The whole corpus.
#[derive(Clone, Debug)]
pub struct Corpus {
    /// The standard libraries, in `specs.lock.json` order.
    pub libraries: Vec<Library>,
    /// The example models, in `specs.lock.json` order.
    pub models: Vec<Source>,
}

impl Corpus {
    /// Load the corpus, as pinned by the repository's `specs.lock.json`, through [`read_spec`].
    pub fn load() -> Result<Corpus, CorpusError> {
        Corpus::from_lock(LOCK, read_spec)
    }

    /// Load the files that the lock file `lock` lists, reading each one with `read` (given its
    /// path in the lock). Every file must match its SHA-256 in the lock.
    pub fn from_lock(
        lock: &str,
        read: impl Fn(&str) -> Result<Vec<u8>, CorpusError>,
    ) -> Result<Corpus, CorpusError> {
        let lock: Value =
            serde_json::from_str(lock).map_err(|e| CorpusError(format!("specs.lock.json: {e}")))?;
        let entries = lock["files"]
            .as_array()
            .ok_or_else(|| CorpusError("specs.lock.json has no files".into()))?;
        let mut corpus = Corpus {
            libraries: Vec::new(),
            models: Vec::new(),
        };
        for (i, e) in entries.iter().enumerate() {
            let field = |name: &str| e.get(name).and_then(Value::as_str);
            let path = field("path")
                .ok_or_else(|| CorpusError(format!("specs.lock.json: entry {i} has no path")))?;
            let lock_err = |msg: &str| CorpusError(format!("specs.lock.json: {path}: {msg}"));
            if is_library_archive(path) {
                let url = field("url")
                    .ok_or_else(|| lock_err("a library needs a url (its usage IRI)"))?;
                let bytes = read_locked(&read, path, field("sha256"))?;
                corpus
                    .libraries
                    .push(Library::from_archive(&bytes, path, url).map_err(|e| CorpusError(e.0))?);
            } else if let Some(language) = Language::of_path(path) {
                let bytes = read_locked(&read, path, field("sha256"))?;
                let text = String::from_utf8(bytes).map_err(|_| lock_err("not valid UTF-8"))?;
                corpus.models.push(Source {
                    id: path.to_owned(),
                    path: path.to_owned(),
                    language,
                    text,
                });
            }
        }
        Ok(corpus)
    }

    /// Every source: the library files, then the example models.
    pub fn sources(&self) -> impl Iterator<Item = &Source> {
        self.libraries
            .iter()
            .flat_map(|l| &l.sources)
            .chain(&self.models)
    }

    /// The library with this project name.
    pub fn library(&self, name: &str) -> Option<&Library> {
        self.libraries.iter().find(|l| l.project.name == name)
    }

    /// The library that the project named `using` refers to by the usage IRI `resource`. An
    /// [`ERRATA`] correction applies only to the library it was recorded for.
    pub fn resolve_usage(&self, using: &str, resource: &str) -> Option<&Library> {
        let iri = ERRATA
            .iter()
            .find_map(|e| match *e {
                Erratum::UsageResource {
                    library,
                    listed,
                    actual,
                } if library == using && listed == resource => Some(actual),
                _ => None,
            })
            .unwrap_or(resource);
        self.libraries.iter().find(|l| l.url == iri)
    }
}

/// A corpus file is missing or malformed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CorpusError(pub String);

impl fmt::Display for CorpusError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}. Run `python scripts/fetch_specs.py verify`.", self.0)
    }
}

impl std::error::Error for CorpusError {}

/// Read a corpus file and check it against its SHA-256 in `specs.lock.json`.
fn read_locked(
    read: &impl Fn(&str) -> Result<Vec<u8>, CorpusError>,
    path: &str,
    sha256: Option<&str>,
) -> Result<Vec<u8>, CorpusError> {
    let expected =
        sha256.ok_or_else(|| CorpusError(format!("specs.lock.json: {path}: no sha256")))?;
    let bytes = read(path)?;
    if !sysml_interchange::kpar::sha256_hex(&bytes).eq_ignore_ascii_case(expected) {
        return Err(CorpusError(format!(
            "{path} does not match its sha256 in specs.lock.json (modified, or EUREKA_SPECS_DIR holds another release)"
        )));
    }
    Ok(bytes)
}

#[cfg(test)]
mod snippet_index_tests {
    use super::*;
    #[cfg(target_arch = "wasm32")]
    use wasm_bindgen_test::wasm_bindgen_test as test;

    fn read(_: &str) -> Result<Vec<u8>, CorpusError> {
        Ok(b"class C;\n".to_vec())
    }

    fn index(entry: &str) -> String {
        format!(r#"{{"version": 1, "snippets": [{entry}]}}"#)
    }

    const GOOD: &str = r#"{"id": "kerml/7.2/1", "spec": "kerml", "clause": "7.2", "page": 3,
        "language": "kerml", "path": "kerml/7.2-1.kerml"}"#;

    #[test]
    fn a_well_formed_index() {
        let s = snippets_from(index(GOOD).as_bytes(), read).unwrap();
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].source.id, "kerml/7.2/1");
        assert_eq!(s[0].source.language, Language::KerML);
        assert_eq!(s[0].page, 3);
    }

    #[test]
    fn a_malformed_index_is_an_error() {
        let bad = [
            // An index this loader does not know.
            r#"{"version": 2, "snippets": []}"#.to_owned(),
            // A language that is neither `kerml` nor `sysml`.
            index(&GOOD.replace(r#""language": "kerml""#, r#""language": "kerml-expr""#)),
            // A missing or non-numeric page, and a missing id.
            index(&GOOD.replace(r#""page": 3"#, r#""page": "3""#)),
            index(&GOOD.replace(r#""id": "kerml/7.2/1", "#, "")),
        ];
        for text in bad {
            assert!(snippets_from(text.as_bytes(), read).is_err(), "{text}");
        }
    }
}
