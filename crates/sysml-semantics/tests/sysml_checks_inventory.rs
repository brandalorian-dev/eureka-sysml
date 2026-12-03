// SPDX-License-Identifier: Apache-2.0
//! The inventory of the SysML semantic constraints (step 1b.3, SysML 8.4.1):
//! `crates/sysml-semantics/sysml_checks.json` lists every `check…` constraint of `SysML.xmi`, each
//! `done` or `open`, with the table of its implied relationship.
//!
//! - A `done` entry names its function in `sysml_semantics::sysml_checks`, which `CHECKS` there
//!   lists for the constraint's metaclass, and has a golden test in `tests/sysml_checks.rs` of the
//!   same name.
//! - An `open` entry names the PR of step 1b.3 it waits for.
//! - The table is the one the constraint's name gives (SysML 8.4.1: a specialization constraint
//!   has "Specialization" in its name, and so on).

use std::collections::{BTreeMap, BTreeSet};
use sysml_model::SYSML_CONSTRAINTS;
use sysml_semantics::sysml_checks::CHECKS;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

const INVENTORY: &str = include_str!("../sysml_checks.json");
const FUNCTIONS: &str = include_str!("../src/sysml_checks.rs");
const TESTS: &str = include_str!("sysml_checks.rs");

/// The table of a constraint, by the words of its name (SysML 8.4.1).
fn table(name: &str) -> &'static str {
    if name.ends_with("TypeFeaturing") {
        "TypeFeaturing"
    } else if name.ends_with("BindingConnector") {
        "BindingConnector"
    } else if name.ends_with("Redefinition") {
        "Redefinition"
    } else {
        assert!(name.contains("Specialization"), "{name}");
        "Specialization"
    }
}

#[test]
fn the_inventory_lists_every_check_with_its_status() {
    let inventory: serde_json::Value = serde_json::from_str(INVENTORY).unwrap();
    assert_eq!(inventory["version"], 1);
    let listed = inventory["checks"].as_object().unwrap();
    let constraints: Vec<_> = SYSML_CONSTRAINTS
        .iter()
        .filter(|c| c.name.starts_with("check"))
        .collect();
    assert_eq!(
        constraints.len(),
        128,
        "SysML 8.3 has 128 check constraints"
    );
    let expected: BTreeSet<String> = constraints
        .iter()
        .map(|c| format!("{}::{}", c.metaclass, c.name))
        .collect();
    let keys: BTreeSet<String> = listed.keys().cloned().collect();
    let mut problems = Vec::new();
    for k in expected.difference(&keys) {
        problems.push(format!("{k}: in SysML.xmi, not in sysml_checks.json"));
    }
    for k in keys.difference(&expected) {
        problems.push(format!("{k}: in sysml_checks.json, not in SysML.xmi"));
    }
    let mut sizes: BTreeMap<&str, usize> = BTreeMap::new();
    for c in &constraints {
        let key = format!("{}::{}", c.metaclass, c.name);
        let Some(entry) = listed.get(&key) else {
            continue;
        };
        let t = table(c.name);
        *sizes.entry(t).or_default() += 1;
        if entry["table"] != t {
            problems.push(format!("{key}: table {} is not {t}", entry["table"]));
        }
        let text = |field: &str| entry[field].as_str().filter(|s| !s.is_empty());
        match entry["status"].as_str().unwrap_or_default() {
            "done" => {
                let f = text("function").unwrap_or_default();
                if f.is_empty() || !FUNCTIONS.contains(&format!("pub fn {f}(")) {
                    problems.push(format!("{key}: no function `{f}` in sysml_checks.rs"));
                }
                if !TESTS.contains(&format!("fn {f}(")) {
                    problems.push(format!("{key}: no test `{f}` in tests/sysml_checks.rs"));
                }
                if !CHECKS
                    .iter()
                    .any(|(m, n, _)| m.name() == c.metaclass && *n == c.name)
                {
                    problems.push(format!("{key}: not in CHECKS"));
                }
            }
            "open" if text("waits").is_some_and(|w| w.starts_with("step 1b.3, ")) => {}
            s => problems.push(format!("{key}: status `{s}` without what it needs")),
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    // SysML 8.4.1: 116 specialization, 7 redefinition, 4 binding-connector constraints and 1
    // type-featuring constraint
    assert_eq!(
        sizes,
        BTreeMap::from([
            ("BindingConnector", 4),
            ("Redefinition", 7),
            ("Specialization", 116),
            ("TypeFeaturing", 1),
        ])
    );
}

#[test]
fn checks_lists_each_done_constraint_once() {
    let inventory: serde_json::Value = serde_json::from_str(INVENTORY).unwrap();
    let done = inventory["checks"]
        .as_object()
        .unwrap()
        .values()
        .filter(|e| e["status"] == "done")
        .count();
    let names: BTreeSet<(&str, &str)> = CHECKS.iter().map(|(m, n, _)| (m.name(), *n)).collect();
    assert_eq!(names.len(), CHECKS.len(), "a constraint listed twice");
    assert_eq!(CHECKS.len(), done);
}
