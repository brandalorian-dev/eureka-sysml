// SPDX-License-Identifier: Apache-2.0
//! The SysML semantics that no `check…` constraint of `SysML.xmi` names (step 1b.3): the default
//! multiplicity `[1..1]` of SysML 7.6.3 and 7.13.2, `mayTimeVary` (SysML 8.3.6.4) as the
//! `isVariable` of a usage, and the constancy of an end usage that may time vary (SysML 8.4.2.2); ADR 0028.

mod common;

use common::{sysml_model_with_library, Model};
use sysml_model::{Attr, Metaclass};
use sysml_semantics::derived as d;
#[cfg(target_arch = "wasm32")]
use wasm_bindgen_test::wasm_bindgen_test as test;

/// Whether the usage at `path` has the default multiplicity, and its multiplicity in the view
/// then subsets `Base::exactlyOne`.
fn has_default(m: &Model, path: &str) -> bool {
    let x = m.get(path);
    let default = sysml_semantics::default_multiplicity(&m.db, m.file, x.index);
    if default {
        let mult = d::multiplicity(&m.db, m.project, x).expect("a multiplicity");
        let v = sysml_semantics::view(&m.db, m.project, m.file);
        assert!(
            v.is_implied(mult.ix()),
            "{path}: the multiplicity is implied"
        );
        assert_eq!(v.metaclass(mult.ix()), Metaclass::Multiplicity);
        assert!(
            d::specializes_from_library(&m.db, m.project, mult, "Base::exactlyOne"),
            "{path}: the multiplicity subsets Base::exactlyOne"
        );
    }
    default
}

#[test]
fn an_owned_attribute_item_part_or_port_usage_has_the_default_multiplicity() {
    // SysML 7.6.3: "an attribute usage, an item usage (including a part usage …), or a port
    // usage", "owned by a definition or another usage"
    let m = sysml_model_with_library(
        "part def P { attribute a; item i; part p; port q; } part u { attribute b; }",
    );
    for path in ["P::a", "P::i", "P::p", "P::q", "u::b"] {
        assert!(has_default(&m, path), "{path}");
    }
}

#[test]
fn other_usages_have_no_default_multiplicity() {
    let m = sysml_model_with_library(
        "attribute x; part def P {
            attribute b :> x; attribute c :>> x; attribute e [0..*];
            ref r; occurrence o; action act; connection k;
         }
         variation part def V { variant part v1; }
         attribute top;",
    );
    // with an owned subsetting or redefinition, or a declared multiplicity
    for path in ["P::b", "P::c", "P::e"] {
        assert!(!has_default(&m, path), "{path}");
    }
    // not an attribute, item (other than a connection) or port usage
    for path in ["P::r", "P::o", "P::act", "P::k"] {
        assert!(!has_default(&m, path), "{path}");
    }
    // owned by a package, or as a variant (not through a FeatureMembership)
    for path in ["top", "V::v1"] {
        assert!(!has_default(&m, path), "{path}");
    }
}

#[test]
fn an_end_of_a_connection_or_flow_has_the_default_multiplicity() {
    // SysML 7.13.2: "If a multiplicity is not explicitly declared for an end feature, then a
    // default of 1..1 is implicitly declared for it (regardless of the usual conditions …)"; and
    // so for a succession (7.13.5), a binding, and a flow definition or usage (ADR 0028)
    let m = sysml_model_with_library(
        "part x; part y;
         connection def C { end part a; end part b :> x; end part c [0..1]; }
         flow def F { end part s; end part t; }
         flow def M :> Flows::Message { end occurrence u :>> source; }
         part def P {
            part p; part q;
            connection k connect p to q;
            bind p = q;
            first p then q;
            connect [0..*] p to q;
         }",
    );
    // with an owned subsetting or redefinition too, as the pilot gives `Flows::Message::source`
    // (`:>> Transfer::source`) its empty multiplicity, but not with a declared multiplicity
    for path in ["C::a", "C::b", "F::s", "F::t", "M::u"] {
        assert!(has_default(&m, path), "{path}");
    }
    assert!(!has_default(&m, "C::c"));
    let ends = |path: &str| d::owned_end_feature(&m.db, m.project, m.get(path));
    for path in [
        "P::k",
        "P::BindingConnectorAsUsage#1",
        "P::SuccessionAsUsage#1",
    ] {
        assert_eq!(ends(path).len(), 2, "{path}");
        for e in ends(path) {
            assert!(
                sysml_semantics::default_multiplicity(&m.db, m.file, e.index),
                "an end of {path}"
            );
        }
    }
    // a multiplicity written on a connector end is its cross multiplicity, owned by its cross
    // feature (KerML 8.2.5.5.1), so the end still has the default
    assert_eq!(ends("P::ConnectionUsage#2").len(), 2);
    for e in ends("P::ConnectionUsage#2") {
        assert!(sysml_semantics::default_multiplicity(
            &m.db, m.file, e.index
        ));
    }
}

#[test]
fn a_default_multiplicity_is_featured_as_its_usage() {
    // KerML checkMultiplicityTypeFeaturing: the implied multiplicity has the featuring types of
    // the usage it is owned by
    let m = sysml_model_with_library("attribute def D { attribute a; }");
    let a = m.get("D::a");
    let mult = d::multiplicity(&m.db, m.project, a).unwrap();
    assert_eq!(
        d::featuring_type(&m.db, m.project, mult),
        d::featuring_type(&m.db, m.project, a)
    );
}

#[test]
fn may_time_vary_follows_its_derivation() {
    // SysML 8.3.6.4 deriveUsageMayTimeVary
    let m = sysml_model_with_library(
        "part def P {
            attribute a; ref action ra; action ca : Actions::Action; timeslice part t;
            part x; part y; bind x = y; first x then y;
         }
         attribute def D { attribute b; }
         attribute top;",
    );
    let varies = |path: &str| d::may_time_vary(&m.db, m.project, m.get(path));
    // an owning type that specializes Occurrences::Occurrence
    assert!(varies("P::a"));
    assert!(varies("P::ra"));
    assert!(!varies("D::b"));
    assert!(!varies("top"));
    // not a portion, nor a composite action (typed here: the implied subsetting of
    // Actions::actions comes with the actions, in the third part of step 1b.3)
    assert!(!varies("P::t"));
    assert!(!varies("P::ca"));
    // nor a binding (Links::SelfLink) or succession (Occurrences::HappensLink)
    let bind = m.get("P::BindingConnectorAsUsage#1");
    let succession = m.get("P::SuccessionAsUsage#1");
    assert!(!d::may_time_vary(&m.db, m.project, bind));
    assert!(!d::may_time_vary(&m.db, m.project, succession));
    // and mayTimeVary redefines isVariable (SysML 8.4.2.2)
    for path in ["P::a", "P::ca", "D::b"] {
        let x = m.get(path);
        assert_eq!(
            d::is_variable(&m.db, m.project, x),
            d::may_time_vary(&m.db, m.project, x),
            "{path}"
        );
    }
}

#[test]
fn a_variable_usage_is_featured_by_snapshots() {
    // KerML checkFeatureFeatureMembershipTypeFeaturing for a usage that may time vary: it is
    // featured by the snapshots of its owning type (SysML 8.4.2.2), not by the type itself
    let m =
        sysml_model_with_library("part def P { attribute a; } attribute def D { attribute b; }");
    let (p, a) = (m.get("P"), m.get("P::a"));
    let featuring = d::featuring_type(&m.db, m.project, a).clone();
    assert_eq!(featuring.len(), 1);
    assert_ne!(featuring[0], p);
    let snapshots = d::library(&m.db, m.project, "Occurrences::Occurrence::snapshots").unwrap();
    assert!(d::redefines(&m.db, m.project, featuring[0], snapshots));
    // and one that may not is featured by its owning type
    assert_eq!(
        *d::featuring_type(&m.db, m.project, m.get("D::b")),
        vec![m.get("D")]
    );
}

#[test]
fn an_end_usage_that_may_time_vary_is_constant() {
    // SysML 8.4.2.2: "If a Usage has isEnd = true and mayTimeVary = true then it must also have
    // isConstant = true … even though the keyword constant is not explicitly notated"
    let m = sysml_model_with_library("connection def C { end part a; end part b; }");
    let a = m.get("C::a");
    let v = sysml_semantics::view(&m.db, m.project, m.file);
    assert!(!v.flag(a.ix(), Attr::IsConstant));
    assert!(d::may_time_vary(&m.db, m.project, a));
    assert!(d::is_constant(&m.db, m.project, a));
}

#[test]
fn a_connection_of_usages_that_may_time_vary_is_featured_within_them() {
    // KerML checkConnectorTypeFeaturing: the connection and the usages it connects are featured
    // by snapshots features, each redefining Occurrences::Occurrence::snapshots, which are
    // compatible (KerML 8.3.3.3.4 Feature::isCompatibleWith: they redefine a common feature)
    let m = sysml_model_with_library(
        "item def S { item be [2]; connection k : Occurrences::MatesWith connect [1] be to [1] be; }",
    );
    let k = m.get("S::k");
    let featuring = d::featuring_type(&m.db, m.project, k).clone();
    let snapshots = d::library(&m.db, m.project, "Occurrences::Occurrence::snapshots").unwrap();
    assert!(d::all_redefined_features(&m.db, m.project, featuring[0]).contains(&snapshots));
    assert!(d::is_featured_within(
        &m.db,
        m.project,
        m.get("S::be"),
        Some(featuring[0])
    ));
    assert!(sysml_semantics::checks::check_connector_type_featuring(
        &m.db, m.project, k
    ));
}

#[test]
fn a_flow_feature_has_the_direction_of_the_feature_it_redefines() {
    // SysML 8.2.2.16, Note 1 (and KerML 8.2.5.9.2): "its direction must be set to the direction of
    // its redefinedFeature, relative to its owning FlowEnd", so that it passes
    // validateRedefinitionDirectionConformance; through a conjugated port the direction reverses
    let m = sysml_model_with_library(
        "port def P { out item x; }
         part a { port p : P; } part b { port q : ~P; }
         flow f from a.p.x to b.q.x;",
    );
    let f = m.get("f");
    let ends = d::owned_end_feature(&m.db, m.project, f);
    let feature = |i: usize| d::owned_feature(&m.db, m.project, ends[i])[0];
    assert_eq!(
        d::feature_direction(&m.db, m.project, feature(0)),
        Some(d::Direction::Out)
    );
    assert_eq!(
        d::feature_direction(&m.db, m.project, feature(1)),
        Some(d::Direction::In)
    );
    let violations = sysml_semantics::validate::violations(&m.db, m.project, m.file);
    assert!(
        !violations
            .iter()
            .any(|v| v.constraint == "validateRedefinitionDirectionConformance"),
        "{violations:?}"
    );
}
