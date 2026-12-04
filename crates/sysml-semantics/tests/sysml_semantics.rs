// SPDX-License-Identifier: Apache-2.0
//! The SysML semantics that no `check…` constraint of `SysML.xmi` names (step 1b.3): the default
//! multiplicity `[1..1]` of SysML 7.6.3 and 7.13.2, `mayTimeVary` (SysML 8.3.6.4) as the
//! `isVariable` of a usage, the constancy of an end usage that may time vary (SysML 8.4.2.2), the
//! direction of a flow feature (8.2.2.16), the sources and targets of the succession shorthands and
//! of transitions written without a source (7.17.4, 7.17.5, 7.18.3), where a transition's names
//! resolve, the name of its payload parameter (8.3.6.3), and the invocation of a feature that
//! owns no parameters (KerML 8.4.4.9.5); ADR 0028. Since step 1b.4: the parameters that redefine
//! those of a definition "as inherited" (SysML 8.4.13, 8.4.14), the trigger, guard and effect of a
//! transition, and the features named by what they reference (SysML `namingFeature()`); ADR 0029.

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

/// The features a connector at `path` relates, by their qualified names or paths.
fn related(m: &Model, path: &str) -> Vec<String> {
    d::related_feature(&m.db, m.project, m.get(path))
        .into_iter()
        .map(|f| {
            let f = d::feature_target(&m.db, m.project, f);
            d::qualified_name(&m.db, m.project, f)
                .as_deref()
                .map(str::to_owned)
                .unwrap_or_else(|| d::path(&m.db, m.project, f).to_string())
        })
        .collect()
}

#[test]
fn a_succession_shorthand_relates_the_occurrences_lexically_around_it() {
    // SysML 7.17.4: "then action a2" leads from the occurrence lexically previous to the usage it
    // precedes; "then a3" after a fork leads from it, skipping the successions between
    let m = sysml_model_with_library(
        "action def A {
            action a1;
            then action a2;
            fork f;
                then a3;
                then a4;
            action a3; action a4;
        }",
    );
    assert_eq!(related(&m, "A::SuccessionAsUsage#1"), ["A::a1", "A::a2"]);
    assert_eq!(related(&m, "A::SuccessionAsUsage#2"), ["A::f", "A::a3"]);
    assert_eq!(related(&m, "A::SuccessionAsUsage#3"), ["A::f", "A::a4"]);
}

#[test]
fn a_transition_without_a_source_leaves_the_state_or_entry_action_before_it() {
    // SysML 7.18.3: "the source is taken to be the closest lexically previous state usage", which
    // "can also be used when the transition source is the entry action"
    let m = sysml_model_with_library(
        "state def S {
            entry action initial;
            then s1;
            state s1;
            accept x then s2;
            state s2;
        }",
    );
    assert_eq!(
        related(&m, "S::SuccessionAsUsage#1"),
        ["S::initial", "S::s1"]
    );
    let t = m.get("S::TransitionUsage#1");
    assert_eq!(
        d::transition_source(&m.db, m.project, t),
        Some(m.get("S::s1"))
    );
    assert_eq!(
        related(&m, "S::TransitionUsage#1::Succession#1"),
        ["S::s1", "S::s2"]
    );
}

#[test]
fn a_transition_names_the_features_of_the_state_it_is_in() {
    // the source and target of a transition resolve in its owning namespace, not among the
    // `start` and `done` the transition inherits from Actions::Action (ADR 0028): here those of
    // the state, StateAction's `start` and `done`, which are states
    let m = sysml_model_with_library("state s { transition t first start accept x then done; }");
    let t = m.get("s::t");
    let source = d::transition_source(&m.db, m.project, t).expect("a source");
    assert_eq!(
        d::qualified_name(&m.db, m.project, source).as_deref(),
        Some("States::StateAction::start")
    );
    assert_eq!(
        related(&m, "s::t::Succession#1")[1],
        "States::StateAction::done"
    );
}

#[test]
fn a_transition_whose_written_source_does_not_resolve_has_no_source() {
    // the lexical source is for a transition that writes none (ADR 0028), not one whose source
    // does not resolve
    let m = sysml_model_with_library(
        "state def S { state s1; state s2; transition t first nosuch then s2; }",
    );
    let t = m.get("S::t");
    assert_eq!(d::transition_source(&m.db, m.project, t), None);
}

#[test]
fn an_alias_in_the_body_of_a_transition_is_not_its_source() {
    // only the FeatureChainMember before the succession is a source (SysML 8.2.2.18.3); the
    // members of the ActionBody resolve in the transition (ADR 0028)
    let m = sysml_model_with_library(
        "state def S {
            state s1;
            accept x then s2 { alias y for s2; }
            state s2;
        }",
    );
    let t = m.get("S::TransitionUsage#1");
    assert_eq!(
        d::transition_source(&m.db, m.project, t),
        Some(m.get("S::s1"))
    );
}

#[test]
fn the_payload_parameter_of_a_transition_has_the_name_of_its_trigger_payload() {
    // SysML 8.3.6.3 `ReferenceUsage::namingFeature()`: so a guard can name the payload
    let m = sysml_model_with_library(
        "state def S { state s1; transition t first s1 accept sig : ScalarValues::Integer if sig > 0 then s1; }",
    );
    let payload = m.get("S::t::ReferenceUsage#2");
    assert_eq!(
        d::effective_name(&m.db, m.project, payload).as_deref(),
        Some("sig")
    );
    let open: Vec<_> = sysml_semantics::resolved_names(&m.db, m.project, m.file)
        .iter()
        .filter(|n| n.target.is_none())
        .collect();
    assert!(open.is_empty(), "{open:?}");
}

#[test]
fn a_trigger_invocation_instantiates_its_trigger_function() {
    // SysML 8.3.17.17 `instantiatedType()`: Triggers::TriggerWhen, TriggerAt or TriggerAfter
    let m = sysml_model_with_library(
        "action def A { ref t; action w accept when true; action a2 accept at t; action af accept after t; }",
    );
    for (path, function) in [
        ("A::w", "Triggers::TriggerWhen"),
        ("A::a2", "Triggers::TriggerAt"),
        ("A::af", "Triggers::TriggerAfter"),
    ] {
        let x = m.get(&format!(
            "{path}::ReferenceUsage#1::TriggerInvocationExpression#1"
        ));
        let t = d::instantiated_type(&m.db, m.project, x).expect("a type");
        assert_eq!(
            d::qualified_name(&m.db, m.project, t).as_deref(),
            Some(function)
        );
    }
}

#[test]
fn the_ends_of_a_transition_succession_have_the_default_multiplicity() {
    // a transition's succession (a Succession, SysML 8.2.2.18.3) has its ends as a succession as
    // usage does (7.13.5), as the pilot gives them (ADR 0028)
    let m = sysml_model_with_library("state def S { state s1; transition t first s1 then s1; }");
    let ends = d::owned_end_feature(&m.db, m.project, m.get("S::t::Succession#1"));
    assert_eq!(ends.len(), 2);
    for e in ends {
        assert!(sysml_semantics::default_multiplicity(
            &m.db, m.file, e.index
        ));
    }
}

/// The validation constraints that the elements of the model violate.
fn violated_constraints(m: &Model) -> Vec<&'static str> {
    sysml_semantics::validate::violations(&m.db, m.project, m.file)
        .iter()
        .map(|v| v.constraint)
        .collect()
}

#[test]
fn an_invocation_of_a_calculation_usage_redefines_the_parameters_it_inherits() {
    // KerML 8.4.4.9.5: an invocation of a feature typed by a Function "is effectively treated as
    // an invocation of that Function": `f(1, 2)` redefines F::a and F::b, which f inherits, and
    // its result F::r (ADR 0028), as StateSpaceRepresentation's `getOutput(input, stateSpace)`
    let m = sysml_model_with_library(
        "calc def F { in a; in b; return r; } part def P { calc f : F; attribute v = f(1, 2); }",
    );
    let found = violated_constraints(&m);
    assert!(
        !found.contains(&"validateInvocationExpressionParameterRedefinition"),
        "{found:?}"
    );
    assert!(
        !found.contains(&"validateExpressionResultParameterMembership"),
        "{found:?}"
    );
}

#[test]
fn an_invocation_of_a_parameter_redefining_an_expression_redefines_its_inputs() {
    // inside the body of `->minimize`, `fn` names the invocation's parameter that redefines
    // ControlFunctions::minimize::fn, which owns no parameters: `fn(x)` redefines the inherited
    // `argument` and `result`, as in TradeStudies (KerML 8.4.4.9.5; ADR 0028)
    let m = sysml_model_with_library(
        "private import ControlFunctions::*; calc def E { in a; return : ScalarValues::Real; } \
         requirement def R { in ref alternatives[1..*]; in calc eval : E; \
         out attribute best : ScalarValues::Real; } \
         requirement def S :> R { out attribute :>> best = alternatives->minimize { in x; fn(x) }; }",
    );
    let found = violated_constraints(&m);
    assert!(
        !found.contains(&"validateInvocationExpressionParameterRedefinition"),
        "{found:?}"
    );
    assert!(
        !found.contains(&"validateExpressionResultParameterMembership"),
        "{found:?}"
    );
}

#[test]
fn an_invocation_through_a_feature_chain_redefines_the_parameters_its_target_inherits() {
    // `h.f(1, 2)` invokes the target of the owned chain `h.f`, as `f(1, 2)` does (KerML 8.4.4.9.5,
    // 8.2.5.8.3 InstantiatedTypeMember; ADR 0028)
    let m = sysml_model_with_library(
        "calc def F { in a; in b; return r; } part def H { calc f : F; } \
         part def P { part h : H; attribute v = h.f(1, 2); }",
    );
    let found = violated_constraints(&m);
    assert!(
        !found.contains(&"validateInvocationExpressionParameterRedefinition"),
        "{found:?}"
    );
    assert!(
        !found.contains(&"validateExpressionResultParameterMembership"),
        "{found:?}"
    );
}

/// The effective name of the element at `path`.
fn name(m: &Model, path: &str) -> Option<String> {
    d::effective_name(&m.db, m.project, m.get(path)).map(|n| n.to_string())
}

/// Whether the feature at `path` redefines the library feature `library`.
fn redefines(m: &Model, path: &str, library: &str) -> bool {
    d::redefines_from_library(&m.db, m.project, m.get(path), library)
}

#[test]
fn the_parameters_of_an_assignment_redefine_those_of_assignment_action() {
    // SysML 8.4.13 parses `assign tgt := val` as subsetting `Actions::assignmentActions`, with
    // parameters that redefine AssignmentAction::target and replacementValues: those of the
    // definition of the step, which owns none of its own (ADR 0029)
    let m = sysml_model_with_library(
        "action def A { attribute i : ScalarValues::Integer; action a assign i := 1; }",
    );
    let target = "A::a::ReferenceUsage#1";
    let values = "A::a::ReferenceUsage#2";
    assert!(redefines(&m, target, "Actions::AssignmentAction::target"));
    assert!(redefines(
        &m,
        values,
        "Actions::AssignmentAction::replacementValues"
    ));
    assert_eq!(name(&m, target).as_deref(), Some("target"));
    assert_eq!(name(&m, values).as_deref(), Some("replacementValues"));
}

#[test]
fn a_transition_redefines_the_parameters_and_features_of_its_transition_action() {
    // SysML 8.4.14: the transitionLinkSource and payload parameters redefine those of
    // StateTransitionAction, as inherited; the trigger redefines TransitionAction::accepter, and
    // its parameters those of AcceptMessageAction, `receiver` the one it inherits (ADR 0029)
    let m = sysml_model_with_library(
        "part def Q; state def S { part q : Q; state s1; state s2; \
         transition t first s1 accept x : ScalarValues::Integer via q then s2; }",
    );
    let source = "S::t::ReferenceUsage#1";
    assert!(redefines(
        &m,
        source,
        "States::StateTransitionAction::transitionLinkSource"
    ));
    assert_eq!(name(&m, source).as_deref(), Some("transitionLinkSource"));
    assert!(redefines(
        &m,
        "S::t::ReferenceUsage#2",
        "States::StateTransitionAction::payload"
    ));
    let trigger = "S::t::AcceptActionUsage#1";
    assert!(redefines(
        &m,
        trigger,
        "Actions::TransitionAction::accepter"
    ));
    assert_eq!(name(&m, trigger).as_deref(), Some("accepter"));
    assert_eq!(
        name(&m, &format!("{trigger}::ReferenceUsage#2")).as_deref(),
        Some("receiver")
    );
    // the payload parameter, `in` by its production, redefines the `out` payload of
    // StateTransitionAction: taken as conformant
    let found = violated_constraints(&m);
    assert!(found.is_empty(), "{found:?}");
}

#[test]
fn a_feature_is_named_by_what_it_references() {
    // SysML namingFeature(): a required constraint by its referenced constraint (8.3.20.3), a
    // perform action by its performed action (8.3.17.14), a variant by its referenced feature
    // (8.3.6.4); and the reference does not resolve to the feature it names (ADR 0029)
    let m = sysml_model_with_library(
        "requirement def R { constraint c; } requirement def S :> R { require c; } \
         action def A { action b; action c { perform b; } } \
         part def P { part a; variation part v { variant a; } }",
    );
    let required = "S::ConstraintUsage#1";
    assert_eq!(name(&m, required).as_deref(), Some("c"));
    let referenced = |path: &str| {
        d::referenced_feature_target(&m.db, m.project, m.get(path)).map(|x| m.label(x))
    };
    assert_eq!(referenced(required), Some(m.label(m.get("R::c"))));
    let perform = "A::c::PerformActionUsage#1";
    assert_eq!(name(&m, perform).as_deref(), Some("b"));
    assert_eq!(referenced(perform), Some(m.label(m.get("A::b"))));
    let variant = "P::v::ReferenceUsage#1";
    assert_eq!(name(&m, variant).as_deref(), Some("a"));
    assert_eq!(referenced(variant), Some(m.label(m.get("P::a"))));
}
