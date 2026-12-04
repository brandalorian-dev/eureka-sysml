// SPDX-License-Identifier: Apache-2.0
//! The library snapshot (ADR 0024): loaded, the libraries are what their text gives.

use sysml_model::FileId;
use sysml_semantics::{
    derived, identity, overlay, resolved_names, view, Database, Global, Project, SourceFile,
};
use sysml_syntax::Language;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

/// The KerML libraries loaded from their text, in the snapshot's order.
fn from_text(db: &Database) -> (Project, Vec<SourceFile>) {
    from_text_of(db, &[sysml_corpus::Language::KerML])
}

/// The libraries of the languages loaded from their text, in the snapshot's order: the KerML
/// libraries, then the SysML ones, each in the snapshot's order of its files.
fn from_text_of(db: &Database, languages: &[sysml_corpus::Language]) -> (Project, Vec<SourceFile>) {
    let corpus = sysml_corpus::Corpus::load().unwrap();
    let order: Vec<String> = sysml_libraries::decode(sysml_libraries::SNAPSHOT)
        .unwrap()
        .files
        .into_iter()
        .map(|f| f.path)
        .collect();
    let mut sources: Vec<_> = corpus
        .sources()
        .filter(|s| languages.contains(&s.language) && order.contains(&s.id))
        .collect();
    sources.sort_by_key(|s| order.iter().position(|p| *p == s.id));
    let files: Vec<SourceFile> = sources
        .into_iter()
        .enumerate()
        .map(|(i, s)| {
            let language = match s.language {
                sysml_corpus::Language::KerML => Language::KerML,
                sysml_corpus::Language::SysML => Language::SysML,
            };
            SourceFile::new(db, FileId(i as u32), s.id.clone(), language, s.text.clone())
        })
        .collect();
    (Project::new(db, files.clone()), files)
}

/// All the libraries loaded from their text, in the snapshot's order.
fn all_from_text(db: &Database) -> (Project, Vec<SourceFile>) {
    from_text_of(
        db,
        &[sysml_corpus::Language::KerML, sysml_corpus::Language::SysML],
    )
}

#[test]
fn the_snapshot_holds_the_kerml_and_sysml_libraries_from_the_pinned_archives() {
    let snapshot = sysml_libraries::decode(sysml_libraries::SNAPSHOT).unwrap();
    let h = &snapshot.header;
    assert_eq!(h.format, sysml_libraries::FORMAT);
    assert_eq!(
        h.releases,
        [
            "https://www.omg.org/spec/KerML/20250201",
            "https://www.omg.org/spec/SysML/20250201"
        ]
    );
    let archives: Vec<&str> = h.archives.iter().map(|a| a.0.as_str()).collect();
    assert_eq!(
        archives,
        [
            "KerML/normative/Data-Type-Library.kpar",
            "KerML/normative/Function-Library.kpar",
            "KerML/normative/Semantic-Library.kpar",
            "normative/Analysis-Domain-Library.kpar",
            "normative/Cause-and-Effect-Domain-Library.kpar",
            "normative/Geometry-Domain-Library.kpar",
            "normative/Metadata-Domain-Library.kpar",
            "normative/Quantities-and-Units-Domain-Library.kpar",
            "normative/Requirement-Derivation-Domain-Library.kpar",
            "normative/Systems-Library.kpar",
        ]
    );
    assert!(h.archives.iter().all(|a| a.1.len() == 64));
    assert_eq!(h.crate_version, env!("CARGO_PKG_VERSION"));
    // the 36 KerML files first, each image resolved among them alone, then the 58 SysML files,
    // resolved among all (ADR 0024)
    assert_eq!(snapshot.files.len(), 36 + 58);
    let (kerml, sysml) = snapshot.files.split_at(36);
    assert!(kerml
        .iter()
        .all(|f| f.language == "kerml" && f.image.scope == 36));
    assert!(sysml
        .iter()
        .all(|f| f.language == "sysml" && f.image.scope == 94));
    // the key of what the code made of them
    assert_eq!(
        h.files,
        sysml_libraries::fingerprint(&postcard::to_stdvec(&snapshot.files).unwrap())
    );
}

#[test]
fn loaded_from_the_snapshot_the_libraries_are_what_their_text_gives() {
    // every name resolves to the same element, every overlay is the same, and every element,
    // implied ones included, has the same path() and KerML 9.1 or SysML 9.1 id
    let text_db = Database::default();
    let (text_project, text_files) = all_from_text(&text_db);
    let mut db = Database::default();
    let libraries = sysml_libraries::load_builtin(&mut db, FileId(0));
    assert_eq!(libraries.files.len(), text_files.len());
    let position = |files: &[SourceFile], g: Global| {
        (files.iter().position(|f| *f == g.file).unwrap(), g.index)
    };
    let (mut names, mut lowered, mut elements) = ([0, 0], [0, 0], [0, 0]);
    for (i, (f, t)) in libraries.files.iter().zip(&text_files).enumerate() {
        assert_eq!(f.path(&db), t.path(&text_db));
        let ours = resolved_names(&db, libraries.project, *f);
        let theirs = resolved_names(&text_db, text_project, *t);
        assert_eq!(ours.len(), theirs.len(), "{}", f.path(&db));
        for (a, b) in ours.iter().zip(theirs.iter()) {
            assert_eq!(
                (a.relationship, a.slot, a.position),
                (b.relationship, b.slot, b.position)
            );
            assert_eq!(
                a.target.map(|g| position(&libraries.files, g)),
                b.target.map(|g| position(&text_files, g)),
                "a name of {}",
                f.path(&db)
            );
        }
        // the same overlay, byte for byte once each reference is a file position
        let ours = overlay(&db, libraries.project, *f)
            .to_image(&|g| (position(&libraries.files, g).0 as u32, g.index));
        let theirs = overlay(&text_db, text_project, *t)
            .to_image(&|g| (position(&text_files, g).0 as u32, g.index));
        assert_eq!(
            postcard::to_stdvec(&ours).unwrap(),
            postcard::to_stdvec(&theirs).unwrap(),
            "the overlay of {}",
            f.path(&db)
        );
        let n = view(&db, libraries.project, *f).len();
        assert_eq!(n, view(&text_db, text_project, *t).len());
        for index in 0..n as u32 {
            let (x, y) = (Global { file: *f, index }, Global { file: *t, index });
            assert_eq!(
                derived::path(&db, libraries.project, x),
                derived::path(&text_db, text_project, y),
                "element {index} of file {i}"
            );
            assert_eq!(
                identity::element_id(&db, libraries.project, x),
                identity::element_id(&text_db, text_project, y)
            );
        }
        let sysml = usize::from(*f.language(&db) == Language::SysML);
        names[sysml] += resolved_names(&db, libraries.project, *f).len();
        lowered[sysml] += sysml_semantics::lowered(&db, *f).graph.len();
        elements[sysml] += n;
    }
    let implied = [elements[0] - lowered[0], elements[1] - lowered[1]];
    // the names, and the lowered and implied elements, of the KerML libraries (two implied more
    // since an invocation of a feature redefines the result it inherits, ADR 0028), then of the
    // SysML libraries
    assert_eq!(
        (names, lowered, implied),
        ([4_003, 14_581], [24_931, 83_664], [52_329, 237_577])
    );
}

#[test]
fn the_snapshot_is_what_the_text_gives_byte_for_byte() {
    // images built here from text encode as those the build script wrote: the snapshot is
    // deterministic, and holds nothing but what the text gives; the KerML images resolved among
    // the KerML libraries alone, the SysML ones among all
    let db = Database::default();
    let (project, files) = all_from_text(&db);
    let snapshot = sysml_libraries::decode(sysml_libraries::SNAPSHOT).unwrap();
    let kerml = snapshot
        .files
        .iter()
        .filter(|f| f.language == "kerml")
        .count();
    let mut ours = sysml_semantics::image::build(&db, Project::new(&db, files[..kerml].to_vec()));
    ours.extend(
        sysml_semantics::image::build(&db, project)
            .into_iter()
            .skip(kerml),
    );
    assert_eq!(ours.len(), snapshot.files.len());
    for (a, b) in ours.iter().zip(&snapshot.files) {
        assert_eq!(
            postcard::to_stdvec(a).unwrap(),
            postcard::to_stdvec(&b.image).unwrap(),
            "{}",
            b.path
        );
    }
}

#[test]
fn a_user_model_resolves_against_the_loaded_libraries() {
    let text = "classifier C specializes Base::Anything { feature f : ScalarValues::Integer; }";
    let resolve = |db: &mut Database, libraries: Vec<SourceFile>| {
        let user = SourceFile::new(
            &*db,
            FileId(100),
            "user.kerml".into(),
            Language::KerML,
            text.into(),
        );
        let mut files = libraries.clone();
        files.push(user);
        let project = Project::new(&*db, files);
        resolved_names(&*db, project, user)
            .iter()
            .map(|n| {
                n.target
                    .map(|g| derived::path(&*db, project, g).to_string())
            })
            .collect::<Vec<_>>()
    };
    let mut text_db = Database::default();
    let (_, text_files) = from_text(&text_db);
    let mut db = Database::default();
    let libraries = sysml_libraries::load_builtin(&mut db, FileId(0));
    let ours = resolve(&mut db, libraries.files);
    assert_eq!(ours, resolve(&mut text_db, text_files));
    assert_eq!(
        ours,
        [
            Some("Base::Anything".to_owned()),
            Some("ScalarValues::Integer".to_owned())
        ]
    );
}

#[test]
fn a_snapshot_of_another_header_or_none_is_not_loaded() {
    let mut snapshot = sysml_libraries::decode(sysml_libraries::SNAPSHOT).unwrap();
    snapshot.header.crate_version = "0.0.0-other".to_owned();
    let bytes = postcard::to_stdvec(&snapshot).unwrap();
    let mut db = Database::default();
    assert!(matches!(
        sysml_libraries::load(&mut db, &bytes, FileId(0)),
        Err(sysml_libraries::Error::Header { .. })
    ));
    // the same crate version, but files that other code made; the message names what differs
    let mut snapshot = sysml_libraries::decode(sysml_libraries::SNAPSHOT).unwrap();
    snapshot.header.files = "0000000000000000".to_owned();
    let bytes = postcard::to_stdvec(&snapshot).unwrap();
    let e = sysml_libraries::load(&mut db, &bytes, FileId(0))
        .err()
        .unwrap();
    assert!(matches!(e, sysml_libraries::Error::Header { .. }));
    let message = e.to_string();
    assert!(
        message.contains("its files is 0000000000000000, not "),
        "{message}"
    );
    assert!(!message.contains("its crate"), "{message}");
    assert!(matches!(
        sysml_libraries::load(&mut db, &sysml_libraries::SNAPSHOT[..100], FileId(0)),
        Err(sysml_libraries::Error::Decode(_))
    ));
}

#[test]
fn a_snapshot_that_refers_to_what_it_does_not_have_is_not_loaded() {
    // a reference to a file, or to an element, beyond the snapshot's is an error, not a panic
    let bad = |f: &dyn Fn(&mut sysml_semantics::image::EntryImage)| {
        let mut snapshot = sysml_libraries::decode(sysml_libraries::SNAPSHOT).unwrap();
        let entry = snapshot
            .files
            .iter_mut()
            .flat_map(|f| f.image.ends.iter_mut())
            .find_map(|e| e.3.as_mut())
            .unwrap();
        f(entry);
        let bytes = postcard::to_stdvec(&snapshot).unwrap();
        let mut db = Database::default();
        sysml_libraries::load(&mut db, &bytes, FileId(0)).err()
    };
    assert!(matches!(
        bad(&|e| e.membership.0 = 36),
        Some(sysml_libraries::Error::Invalid(_))
    ));
    assert!(matches!(
        bad(&|e| e.membership.1 = u32::MAX),
        Some(sysml_libraries::Error::Invalid(_))
    ));
    // a KerML image refers to no SysML file: they are beyond its scope
    assert!(matches!(
        bad(&|e| e.membership.0 = 40),
        Some(sysml_libraries::Error::Invalid(_))
    ));
}

#[test]
fn a_snapshot_whose_scopes_do_not_fit_its_files_is_not_loaded() {
    // a scope beyond the snapshot's files, or one without the image's own file
    let invalid = |scope: u32| {
        let mut snapshot = sysml_libraries::decode(sysml_libraries::SNAPSHOT).unwrap();
        snapshot.files[40].image.scope = scope;
        let bytes = postcard::to_stdvec(&snapshot).unwrap();
        let mut db = Database::default();
        matches!(
            sysml_libraries::load(&mut db, &bytes, FileId(0)),
            Err(sysml_libraries::Error::Invalid(_))
        )
    };
    assert!(invalid(95));
    assert!(invalid(40));
    assert!(!invalid(94));
}

#[test]
fn loaded_after_other_files_the_libraries_have_their_own_spans() {
    // the build numbers the files from 0; loaded from `first`, their spans are in their files
    let mut db = Database::default();
    let libraries = sysml_libraries::load_builtin(&mut db, FileId(50));
    let mut spans = 0;
    for (i, f) in libraries.files.iter().enumerate() {
        assert_eq!(*f.file_id(&db), FileId(50 + i as u32));
        let g = &sysml_semantics::lowered(&db, *f).graph;
        for e in g.elements() {
            if let Some(span) = g.span(e) {
                assert_eq!(span.file, FileId(50 + i as u32), "{}", f.path(&db));
                spans += 1;
            }
        }
    }
    assert!(spans > 0);
}

#[test]
fn an_edited_library_file_is_read_from_its_text() {
    // the image stands for the text it was made from only (ADR 0024)
    use salsa::Setter;
    let mut db = Database::default();
    let libraries = sysml_libraries::load_builtin(&mut db, FileId(0));
    let file = libraries.files[0];
    let before = sysml_semantics::lowered(&db, file).graph.len();
    assert!(before > 1);
    file.set_text(&mut db)
        .to("standard library package Edited { classifier C; }".to_owned());
    let l = sysml_semantics::lowered(&db, file);
    assert_ne!(l.graph.len(), before);
    assert!(derived::library(&db, libraries.project, "Edited::C").is_some());
}

#[test]
fn a_snapshot_whose_overlay_does_not_fit_its_fragment_is_not_loaded() {
    // the overlay of one file put on another's fragment, and a name end of no relationship
    let invalid = |edit: &dyn Fn(&mut sysml_libraries::Snapshot)| {
        let mut snapshot = sysml_libraries::decode(sysml_libraries::SNAPSHOT).unwrap();
        edit(&mut snapshot);
        let bytes = postcard::to_stdvec(&snapshot).unwrap();
        let mut db = Database::default();
        matches!(
            sysml_libraries::load(&mut db, &bytes, FileId(0)),
            Err(sysml_libraries::Error::Invalid(_))
        )
    };
    assert!(invalid(&|s| {
        let (a, b) = s.files.split_at_mut(1);
        std::mem::swap(&mut a[0].image.overlay, &mut b[0].image.overlay);
    }));
    assert!(invalid(&|s| s.files[0].image.ends[0].0 = u32::MAX));
}

#[test]
fn an_end_crossing_a_library_feature_chain_is_checked_as_from_text() {
    // The target of `crosses separateSpace.justOutsideOfOccurrences` (Occurrences::JustOutsideOf)
    // is an owned feature chain, not a name: resolved from the structure, as from text, so the
    // owned cross feature of an end that redefines it subsets justOutsideOfOccurrences (KerML
    // checkFeatureOwnedCrossFeatureRedefinitionSpecialization)
    let text = "connection def T :> Occurrences::JustOutsideOf {
            end touchesToo [0..*] ref a :>> separateSpaceToo;
            end touches [0..*] ref b :>> separateSpace;
        }";
    let violations = |db: &mut Database, libraries: Vec<SourceFile>| {
        let user = SourceFile::new(
            &*db,
            FileId(100),
            "user.sysml".into(),
            Language::SysML,
            text.into(),
        );
        let mut files = libraries.clone();
        files.push(user);
        let project = Project::new(&*db, files);
        let mut found: Vec<String> = sysml_semantics::checks::violations(&*db, project, user)
            .iter()
            .map(|v| v.constraint)
            .chain(
                sysml_semantics::validate::violations(&*db, project, user)
                    .iter()
                    .map(|v| v.constraint),
            )
            .map(str::to_owned)
            .collect();
        found.sort();
        found
    };
    let mut text_db = Database::default();
    let (_, text_files) = from_text(&text_db);
    let mut db = Database::default();
    let libraries = sysml_libraries::load_builtin(&mut db, FileId(0));
    let ours = violations(&mut db, libraries.kerml);
    assert_eq!(ours, violations(&mut text_db, text_files));
    assert!(!ours.iter().any(|c| c.contains("CrossFeature")), "{ours:?}");
}

/// What every name of `files` resolves to, as (file position, index), in `project`.
fn resolutions(db: &Database, project: Project, files: &[SourceFile]) -> Vec<Option<(usize, u32)>> {
    files
        .iter()
        .flat_map(|f| resolved_names(db, project, *f).iter())
        .map(|n| {
            n.target.map(|g| {
                (
                    files
                        .iter()
                        .position(|f| *f == g.file)
                        .unwrap_or(usize::MAX),
                    g.index,
                )
            })
        })
        .collect()
}

#[test]
fn once_a_library_file_is_edited_the_others_are_resolved_again() {
    // their images refer into the edited file by index (ADR 0024)
    use salsa::Setter;
    let edited = "standard library package Base { classifier Anything; }".to_owned();
    let mut text_db = Database::default();
    let (text_project, text_files) = from_text(&text_db);
    let base = text_files
        .iter()
        .position(|f| f.path(&text_db).ends_with("/Base.kerml"))
        .unwrap();
    text_files[base].set_text(&mut text_db).to(edited.clone());
    let mut db = Database::default();
    let libraries = sysml_libraries::load_builtin(&mut db, FileId(0));
    libraries.kerml[base].set_text(&mut db).to(edited);
    let kerml = Project::new(&db, libraries.kerml.clone());
    assert_eq!(
        resolutions(&db, kerml, &libraries.kerml),
        resolutions(&text_db, text_project, &text_files)
    );
}

#[test]
fn in_a_project_without_all_the_libraries_they_are_resolved_from_text() {
    // the KerML images resolved names among all the KerML libraries (ADR 0024)
    let text_db = Database::default();
    let (_, text_files) = from_text(&text_db);
    let mut db = Database::default();
    let libraries = sysml_libraries::load_builtin(&mut db, FileId(0));
    let ours = Project::new(&db, libraries.kerml[1..].to_vec());
    let theirs = Project::new(&text_db, text_files[1..].to_vec());
    assert_eq!(
        resolutions(&db, ours, &libraries.kerml[1..]),
        resolutions(&text_db, theirs, &text_files[1..])
    );
}
