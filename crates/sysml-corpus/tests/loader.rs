// SPDX-License-Identifier: Apache-2.0
//! Loading the corpus from edited copies of `specs.lock.json`. The archive rules themselves are
//! tested with the reader, in `sysml-interchange` (`tests/kpar.rs`).

use serde_json::{json, Value};
use sysml_corpus::{read_spec, Corpus};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

fn lock() -> Value {
    serde_json::from_str(sysml_corpus::LOCK).unwrap()
}

fn lock_entry(path: &str) -> Value {
    lock()["files"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["path"] == path)
        .unwrap()
        .clone()
}

fn load_with(files: Vec<Value>) -> Result<Corpus, String> {
    Corpus::from_lock(
        &json!({"version": 1, "files": files}).to_string(),
        read_spec,
    )
    .map_err(|e| e.to_string())
}

#[test]
fn edited_lock_loads() {
    let corpus = load_with(vec![lock_entry("informative/ptc-25-04-31.sysml")]).unwrap();
    assert_eq!(corpus.models.len(), 1);
}

#[test]
fn lock_entry_without_a_path_is_an_error() {
    let err = load_with(vec![json!({"url": "https://example.org/x.kpar"})]).unwrap_err();
    assert!(err.contains("path"), "{err}");
}

#[test]
fn library_without_a_url_is_an_error() {
    let mut e = lock_entry("normative/Systems-Library.kpar");
    e.as_object_mut().unwrap().remove("url");
    let err = load_with(vec![e]).unwrap_err();
    assert!(
        err.contains("Systems-Library.kpar") && err.contains("url"),
        "{err}"
    );
}

#[test]
fn files_must_match_the_lock_checksum() {
    // A modified file, or EUREKA_SPECS_DIR pointing at a different release, fails clearly.
    let mut e = lock_entry("informative/ptc-25-04-31.sysml");
    e["sha256"] = json!("0".repeat(64));
    let err = load_with(vec![e]).unwrap_err();
    assert!(
        err.contains("ptc-25-04-31.sysml") && err.contains("specs.lock.json"),
        "{err}"
    );
}
