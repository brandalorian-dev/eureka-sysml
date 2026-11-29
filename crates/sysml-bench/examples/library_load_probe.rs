// SPDX-License-Identifier: Apache-2.0
//! The workload of the `library-load` gate (ADR 0025): the standard libraries loaded once from the
//! pre-resolved snapshot, until ready, as `benches/libraries.rs` measures it. CI runs it under
//! Cachegrind (`scripts/check_instruction_budget.py`) and compares its instruction count with the
//! baseline in `crates/sysml-bench/baselines.json`.

use sysml_model::FileId;
use sysml_semantics::{overlay, resolved_names, Database};

fn main() {
    let mut db = Database::default();
    let libraries = sysml_libraries::load_builtin(&mut db, FileId(0));
    let mut n = 0;
    for f in &libraries.files {
        n += resolved_names(&db, libraries.project, *f).len();
    }
    for f in &libraries.files {
        n += overlay(&db, libraries.project, *f).len();
    }
    println!("{n}");
}
