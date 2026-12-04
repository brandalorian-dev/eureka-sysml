// SPDX-License-Identifier: Apache-2.0
//! The `library-load` budget (PROJECT_PLAN §7; step 1a.11, ADR 0024): the standard libraries
//! loaded from the pre-resolved snapshot, until every name of theirs is resolved and every overlay
//! built; and, for comparison, from their text.
//!
//! `cargo bench -p sysml-bench --bench libraries` measures; `cargo test --workspace --bench '*'`
//! runs each once. CI gates the snapshot load by instruction count (ADR 0025,
//! `examples/library_load_probe.rs`).

use divan::Bencher;
use sysml_model::FileId;
use sysml_semantics::{overlay, resolved_names, Database, Project, SourceFile};
use sysml_syntax::Language;

fn main() {
    divan::main();
}

/// Every name resolved and every overlay built: what loading delivers.
fn ready(db: &Database, project: Project, files: &[SourceFile]) -> usize {
    let names: usize = files
        .iter()
        .map(|f| resolved_names(db, project, *f).len())
        .sum();
    names
        + files
            .iter()
            .map(|f| overlay(db, project, *f).len())
            .sum::<usize>()
}

/// The budget: from the snapshot, decoded, loaded into a new database, and ready.
#[divan::bench(sample_count = 20)]
fn library_load(bencher: Bencher) {
    bencher.bench_local(|| {
        let mut db = Database::default();
        let libraries = sysml_libraries::load_builtin(&mut db, FileId(0));
        let n = ready(&db, libraries.project, &libraries.files);
        (db, n)
    });
}

/// The same libraries from their text, which the snapshot spares.
#[divan::bench(sample_count = 10)]
fn library_load_from_text(bencher: Bencher) {
    // the KerML libraries, then the SysML ones (the Systems Library and the domain libraries)
    let corpus = sysml_corpus::Corpus::load().unwrap();
    let mut sources: Vec<(String, Language, String)> = corpus
        .sources()
        .filter_map(|s| {
            match s.language {
                sysml_corpus::Language::KerML => Some(Language::KerML),
                sysml_corpus::Language::SysML if s.id.starts_with("SysML ") => {
                    Some(Language::SysML)
                }
                _ => None,
            }
            .map(|l| (s.id.clone(), l, s.text.clone()))
        })
        .collect();
    sources.sort_by_key(|s| s.1 == Language::SysML);
    bencher.bench_local(|| {
        let db = Database::default();
        let files: Vec<SourceFile> = sources
            .iter()
            .enumerate()
            .map(|(i, (p, l, t))| SourceFile::new(&db, FileId(i as u32), p.clone(), *l, t.clone()))
            .collect();
        let project = Project::new(&db, files.clone());
        let n = ready(&db, project, &files);
        (db, n)
    });
}
