// SPDX-License-Identifier: Apache-2.0
//! The element ids of the SysML libraries (SysML 9.1, KerML 9.1; `sysml_semantics::identity`),
//! loaded from the snapshot, against the element ids of the OMG pilot implementation's XMI
//! (ADR 0009), as `sysml-semantics`' `tests/derived_oracle.rs` checks those of the KerML
//! libraries. SysML 9.1 makes the id of a top-level standard library package a v5 UUID of its URL
//! under `https://www.omg.org/spec/SysML/`, and that of each element in it a v5 UUID of the
//! package's id and the element's `path()`; so if our ids are right, so are our paths.
//!
//! Elements are matched by their position in the ownership walk of their file, on both sides
//! (`sysml-semantics`' `tests/oracle.rs` shows the trees are equal, once the implied elements the
//! pilot builds in the tree are left out). Root namespaces are outside SysML 9.1.

#[path = "../../sysml-semantics/tests/common/pilot.rs"]
mod pilot;
#[path = "../../sysml-model/xmi.rs"]
#[allow(dead_code)]
mod xmi;

use sysml_model::{ElementIx, FileId, Graph};
use sysml_semantics::{derived, identity, lowered, Database, Global};
use sysml_syntax::Language;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

fn walk(g: &Graph, x: ElementIx, out: &mut Vec<ElementIx>) {
    out.push(x);
    for r in g.owned_relationships(x) {
        walk(g, *r, out);
    }
    for e in g.owned_related_elements(x) {
        walk(g, *e, out);
    }
}

/// The walk of the pilot's XMI, without the implied elements of the pilot that the lowering does
/// not build (`tests/oracle.rs`); their counterparts, if any, are among the overlay's.
fn walk_xmi<'a>(n: &'a xmi::Node, out: &mut Vec<&'a xmi::Node>) {
    out.push(n);
    for c in n.children("ownedRelationship") {
        if pilot::implied_by_pilot(n, c).is_none() {
            walk_xmi(c, out);
        }
    }
    for c in n.children("ownedRelatedElement") {
        walk_xmi(c, out);
    }
}

#[test]
fn every_sysml_library_element_has_the_pilots_element_id() {
    let mut db = Database::default();
    let libraries = sysml_libraries::load_builtin(&mut db, FileId(0));
    let project = libraries.project;
    let (mut files, mut same, mut different) = (0, 0, Vec::new());
    for f in &libraries.files {
        if *f.language(&db) != Language::SysML {
            continue;
        }
        files += 1;
        let path = f.path(&db).clone();
        let xmi_path = sysml_corpus::sysml_library_xmi(&path).unwrap();
        let bytes = sysml_corpus::read_spec(&xmi_path).unwrap();
        let document = xmi::parse(std::str::from_utf8(&bytes).unwrap());
        let mut theirs = Vec::new();
        walk_xmi(&document, &mut theirs);
        let l = lowered(&db, *f);
        let g = &l.graph;
        let mut ours = Vec::new();
        walk(g, l.root, &mut ours);
        assert_eq!(ours.len(), theirs.len(), "{path}");
        for (i, x) in ours.iter().enumerate() {
            let element = Global {
                file: *f,
                index: x.index() as u32,
            };
            // The root namespaces and their memberships of the packages have no SysML 9.1 id;
            // the exact count below catches any other element that loses its id.
            let Some(expected) = identity::element_id(&db, project, element) else {
                continue;
            };
            let id = theirs[i].attr("elementId").unwrap_or_default();
            if id == expected.to_string() {
                same += 1;
            } else {
                different.push(format!(
                    "{path}: {} `{}`: pilot {id}, ours {expected}",
                    g.metaclass(*x).name(),
                    derived::path(&db, project, element)
                ));
            }
        }
    }
    assert_eq!(files, 58);
    // the 83,664 lowered elements of the 58 files, without the root namespaces and their
    // memberships of the packages
    assert!(
        different.is_empty() && same == 83_548,
        "{same} ids as the pilot's; {} different:\n{}",
        different.len(),
        different
            .iter()
            .take(40)
            .cloned()
            .collect::<Vec<_>>()
            .join("\n")
    );
}
