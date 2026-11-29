// SPDX-License-Identifier: Apache-2.0
//! The budget table in this crate matches PROJECT_PLAN §7 row for row, so the plan and the
//! harness cannot drift apart.

use sysml_bench::{Phase, BUDGETS};
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

/// The rows of the §7 table: (operation, budget).
fn plan_rows() -> Vec<(String, String)> {
    // A repository file, compiled in so that the test also runs on wasm32 (no file system).
    let plan = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../docs/proj-mgmt/PROJECT_PLAN.md"
    ));
    let section = plan
        .split("\n## ")
        .find(|s| s.starts_with("7. Performance budgets"))
        .expect("PROJECT_PLAN.md has no §7 Performance budgets");
    section
        .lines()
        .filter(|l| l.starts_with('|'))
        .skip(2) // header and separator
        .map(|l| {
            let cells: Vec<&str> = l.trim_matches('|').split('|').map(str::trim).collect();
            assert_eq!(cells.len(), 2, "unexpected §7 row: {l}");
            (cells[0].to_owned(), cells[1].to_owned())
        })
        .collect()
}

#[test]
fn budgets_match_the_plan() {
    let ours: Vec<(String, String)> = BUDGETS
        .iter()
        .map(|b| (b.operation.to_owned(), b.budget.to_owned()))
        .collect();
    assert_eq!(
        ours,
        plan_rows(),
        "update BUDGETS in crates/sysml-bench/src/lib.rs to match PROJECT_PLAN §7"
    );
}

#[test]
fn budget_ids_are_unique() {
    let mut ids: Vec<&str> = BUDGETS.iter().map(|b| b.id).collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), BUDGETS.len());
}

/// The benchmark files, by name.
const BENCHES: &[(&str, &str)] = &[("libraries", include_str!("../benches/libraries.rs"))];

#[test]
fn no_budget_is_measurable_in_phase_0() {
    // Every §7 budget needs a later component (parser, store, web client).
    assert!(BUDGETS.iter().all(|b| b.measurable_from > Phase::P0));
}

#[test]
fn each_benchmark_of_a_budget_exists() {
    // `file::function`, a `divan` bench in `benches/file.rs`
    for b in BUDGETS {
        let Some(bench) = b.benchmark else { continue };
        let (file, function) = bench.split_once("::").unwrap();
        let source = BENCHES
            .iter()
            .find(|(f, _)| *f == file)
            .unwrap_or_else(|| panic!("{}: no benches/{file}.rs in BENCHES", b.id))
            .1;
        // the attribute is the last line before the function that is not a doc comment
        let lines: Vec<&str> = source.lines().map(str::trim).collect();
        let at = lines
            .iter()
            .position(|l| l.starts_with(&format!("fn {function}(")))
            .unwrap_or_else(|| panic!("{}: no `fn {function}` in benches/{file}.rs", b.id));
        let attribute = lines[..at].iter().rev().find(|l| !l.starts_with("///"));
        assert!(
            attribute.is_some_and(|l| l.starts_with("#[divan::bench")),
            "{}: `{function}` in benches/{file}.rs is not a `divan` bench",
            b.id
        );
    }
}

#[test]
fn library_load_is_the_first_budget_measured() {
    // step 1a.11: the other budgets get their benchmarks with the components they need
    let measured: Vec<&str> = BUDGETS
        .iter()
        .filter(|b| b.benchmark.is_some())
        .map(|b| b.id)
        .collect();
    assert_eq!(measured, ["library-load"]);
}
