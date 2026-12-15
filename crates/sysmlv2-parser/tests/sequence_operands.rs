//! Comma lists lower as right-nested pairs, the shape of KerML's
//! `SequenceOperatorExpression`: `("a", "b", "c")` is
//! `','("a", ','("b", "c"))`. Every `,` expression owns exactly two
//! operands, so with the standard library loaded `argument`, which pairs
//! operands with the two inputs of the library's `,` function, still holds
//! every value when read recursively. Lifting turns the pairs back into one
//! flat sequence, and still accepts the flat shape older payloads carry,
//! one `,` expression owning every item.

#![cfg(feature = "json")]

use serde_json::Value;
use std::collections::HashMap;
use sysmlv2_parser::{
    eval::Value as EvalValue,
    full::model_to_full_json,
    json::{ResolvedModel, model_to_compact_json},
    model::Model,
};

const LISTS: &str = r#"package P {
    attribute s3 = ("a", "b", "c");
    attribute s4 = ("a", "b", "c", "d");
    attribute n4 = (1, 2, 3, 4);
    attribute mixed = (1, "b", true, 4.5);
}"#;

fn model(text: &str, with_library: bool) -> Model {
    let mut model = Model::new();
    if with_library {
        model
            .load_library_dir(&sysmlv2_testkit::library_dir())
            .unwrap();
    }
    let unit = model.add_source("lists.sysml", text);
    assert!(unit.diagnostics.is_empty(), "{:?}", unit.diagnostics);
    model
}

fn by_id(elements: &Value) -> HashMap<&str, &Value> {
    elements
        .as_array()
        .unwrap()
        .iter()
        .map(|e| (e["@id"].as_str().unwrap(), e))
        .collect()
}

fn is_comma(e: &Value) -> bool {
    e["@type"] == "OperatorExpression" && e["operator"] == ","
}

/// The value expression of the attribute named `name`.
fn value_expr<'a>(by: &HashMap<&str, &'a Value>, name: &str) -> &'a Value {
    let attribute = by
        .values()
        .find(|e| e["declaredName"] == name)
        .unwrap_or_else(|| panic!("no attribute {name}"));
    let value = by
        .values()
        .find(|e| {
            e["@type"] == "FeatureValue" && e["owningRelatedElement"]["@id"] == attribute["@id"]
        })
        .unwrap_or_else(|| panic!("no value for {name}"));
    by[value["ownedRelatedElement"][0]["@id"].as_str().unwrap()]
}

/// The operands a `,` expression owns, through its ParameterMemberships.
fn owned_operands(by: &HashMap<&str, &Value>, e: &Value) -> usize {
    e["ownedRelationship"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| by[r["@id"].as_str().unwrap()]["@type"] == "ParameterMembership")
        .count()
}

/// The values a list holds, read through `argument` and descending into
/// nested `,` expressions. Checks on the way that every `,` owns exactly
/// two operands and has two arguments.
fn values(by: &HashMap<&str, &Value>, e: &Value) -> Vec<Value> {
    if !is_comma(e) {
        return vec![e["value"].clone()];
    }
    assert_eq!(owned_operands(by, e), 2, "{e:#}");
    let arguments = e["argument"].as_array().unwrap();
    assert_eq!(arguments.len(), 2, "{e:#}");
    arguments
        .iter()
        .flat_map(|a| values(by, by[a["@id"].as_str().unwrap()]))
        .collect()
}

#[test]
fn every_value_is_an_argument_of_a_nested_pair() {
    let expected: [(&str, Value); 4] = [
        ("s3", serde_json::json!(["a", "b", "c"])),
        ("s4", serde_json::json!(["a", "b", "c", "d"])),
        ("n4", serde_json::json!([1, 2, 3, 4])),
        ("mixed", serde_json::json!([1, "b", true, 4.5])),
    ];
    for with_library in [true, false] {
        let full = model_to_full_json(&model(LISTS, with_library));
        let by = by_id(&full);
        for (name, want) in &expected {
            let got = values(&by, value_expr(&by, name));
            assert_eq!(
                Value::Array(got),
                *want,
                "{name}, with library: {with_library}"
            );
        }
    }
}

#[test]
fn a_pair_and_explicit_nesting_keep_their_shape() {
    // `("a", "b")` is one `,` with two operands, and explicitly nested
    // pairs emit exactly what they did: each written pair is already one
    // `,` with two operands.
    let text = r#"package P {
        attribute pair = ("a", "b");
        attribute nested = ("a", ("b", ("c", "d")));
        attribute flat = ("a", "b", "c", "d");
    }"#;
    let full = model_to_full_json(&model(text, true));
    let by = by_id(&full);
    let pair = value_expr(&by, "pair");
    assert!(is_comma(pair));
    assert_eq!(owned_operands(&by, pair), 2);
    assert_eq!(values(&by, pair), ["a", "b"]);
    let nested = value_expr(&by, "nested");
    assert_eq!(values(&by, nested), ["a", "b", "c", "d"]);
    // The explicit nesting and the flat list are the same graph: the same
    // element types, operators and values in the same order.
    fn shape(by: &HashMap<&str, &Value>, e: &Value) -> Value {
        if !is_comma(e) {
            return e["value"].clone();
        }
        Value::Array(
            e["argument"]
                .as_array()
                .unwrap()
                .iter()
                .map(|a| shape(by, by[a["@id"].as_str().unwrap()]))
                .collect(),
        )
    }
    assert_eq!(
        shape(&by, nested),
        serde_json::json!(["a", ["b", ["c", "d"]]])
    );
    assert_eq!(shape(&by, value_expr(&by, "flat")), shape(&by, nested));
}

/// Rewrites the outermost nested pair of each list in a compact payload,
/// `levels` times, into the flat shape older kernels emitted: the outer
/// `,` takes over the inner one's operand memberships, and the inner
/// expression with its parameter wrapper is dropped. Older kernels emitted
/// one `,` for each written list, so `(a, b, c)` takes two levels to
/// become `','(a, b, c)` and `(a, b, (c, d))` takes one to become
/// `','(a, b, ','(c, d))`.
fn flatten_to_legacy(compact: &Value, levels: usize) -> Value {
    let mut elements: Vec<Value> = compact.as_array().unwrap().clone();
    for _ in 0..levels {
        let index: HashMap<String, usize> = elements
            .iter()
            .enumerate()
            .map(|(i, e)| (e["@id"].as_str().unwrap().to_string(), i))
            .collect();
        let get = |id: &Value| index[id["@id"].as_str().unwrap()];
        // Each `,` whose last operand holds another `,`, with the elements
        // between them.
        let pairs: Vec<[usize; 5]> = elements
            .iter()
            .enumerate()
            .filter_map(|(outer, e)| {
                if !is_comma(e) {
                    return None;
                }
                let membership = get(e["ownedRelationship"].as_array()?.last()?);
                let parameter = get(&elements[membership]["ownedRelatedElement"][0]);
                let value = get(&elements[parameter]["ownedRelationship"][0]);
                let inner = get(&elements[value]["ownedRelatedElement"][0]);
                is_comma(&elements[inner]).then_some([outer, membership, parameter, value, inner])
            })
            .collect();
        let Some(&[outer, membership, parameter, value, inner]) = pairs
            .iter()
            .find(|[outer, ..]| !pairs.iter().any(|p| p[4] == *outer))
        else {
            break;
        };
        let inner_memberships = elements[inner]["ownedRelationship"].clone();
        for m in inner_memberships.as_array().unwrap() {
            let m = get(m);
            elements[m]["owningRelatedElement"] =
                serde_json::json!({"@id": elements[outer]["@id"]});
        }
        let relationships = elements[outer]["ownedRelationship"].as_array_mut().unwrap();
        relationships.pop();
        relationships.extend(inner_memberships.as_array().unwrap().iter().cloned());
        let mut dropped = [membership, parameter, value, inner];
        dropped.sort_unstable();
        for i in dropped.into_iter().rev() {
            elements.remove(i);
        }
    }
    Value::Array(elements)
}

fn lift_and_print(compact: &Value) -> String {
    let lifted = sysmlv2_parser::lift::from_compact_json(compact).unwrap();
    assert!(lifted.errors.is_empty(), "{:#?}", lifted.errors);
    sysmlv2_parser::print::print_source(&lifted.unit)
}

#[test]
fn nested_and_legacy_flat_payloads_lift_to_one_flat_sequence() {
    let text = r#"package P { attribute x = ("a", "b", "c"); }"#;
    let compact = model_to_compact_json(&model(text, false));
    let legacy = flatten_to_legacy(&compact, 1);
    // The rewrite did produce the old shape: one `,` with three operands.
    let by = by_id(&legacy);
    let commas: Vec<_> = by.values().filter(|e| is_comma(e)).collect();
    assert_eq!(commas.len(), 1);
    assert_eq!(owned_operands(&by, commas[0]), 3);
    for payload in [&compact, &legacy] {
        let printed = lift_and_print(payload);
        assert!(
            printed.contains(r#"attribute x = ("a", "b", "c");"#),
            "{printed}"
        );
        // The lifted flat sequence emits the nested shape again.
        assert_eq!(model_to_compact_json(&model(&printed, false)), compact);
    }
}

#[test]
fn a_legacy_list_with_a_nested_tail_lifts_as_before() {
    // Older kernels emitted `(a, b, (c, d))` as one `,` of three operands
    // whose last is a pair. Lifting that payload keeps the written
    // nesting, as it did.
    let text = r#"package P { attribute x = ("a", "b", ("c", "d")); }"#;
    let legacy = flatten_to_legacy(&model_to_compact_json(&model(text, false)), 1);
    let by = by_id(&legacy);
    let outer = by
        .values()
        .find(|e| is_comma(e) && owned_operands(&by, e) == 3)
        .expect("a three-operand `,`");
    assert_eq!(by.values().filter(|e| is_comma(e)).count(), 2, "{outer:#}");
    let printed = lift_and_print(&legacy);
    assert!(
        printed.contains(r#"attribute x = ("a", "b", ("c", "d"));"#),
        "{printed}"
    );
}

#[test]
fn evaluation_returns_the_whole_list() {
    for with_library in [false, true] {
        let mut r = ResolvedModel::build(&model(LISTS, with_library));
        let s4 = r.resolve_qualified("P::s4").unwrap();
        assert_eq!(
            r.evaluate(s4),
            Ok(EvalValue::Sequence(
                ["a", "b", "c", "d"]
                    .map(|s| EvalValue::String(s.to_string()))
                    .to_vec()
            )),
            "with library: {with_library}"
        );
        let n4 = r.resolve_qualified("P::n4").unwrap();
        assert_eq!(
            r.evaluate(n4),
            Ok(EvalValue::Sequence(
                (1..=4).map(EvalValue::Integer).collect()
            ))
        );
    }
}

#[test]
fn a_long_list_lifts_and_emits_again() {
    // A list nests one pair per value, far deeper than any written
    // expression; the pairs that continue a list add no depth to the
    // lifted expression, which is one flat sequence.
    let values: Vec<String> = (0..3000).map(|i| i.to_string()).collect();
    let text = format!("package P {{ attribute x = ({}); }}", values.join(", "));
    let compact = model_to_compact_json(&model(&text, false));
    let printed = lift_and_print(&compact);
    assert!(printed.contains(&values.join(", ")));
    assert_eq!(model_to_compact_json(&model(&printed, false)), compact);
}

/// The value expression of `P::x`.
fn list_value(r: &mut ResolvedModel) -> sysmlv2_parser::json::ElementRef {
    let x = r.resolve_qualified("P::x").unwrap();
    let fv = r
        .owned_relationships(x)
        .into_iter()
        .find(|&rel| r.element_type(rel) == "FeatureValue")
        .unwrap();
    match r.derived(fv, "value") {
        sysmlv2_parser::json::Derived::Value(v) => v.element().unwrap(),
        other => panic!("{other:?}"),
    }
}

/// The legacy derived `isModelLevelEvaluable`.
fn evaluable(r: &mut ResolvedModel, e: sysmlv2_parser::json::ElementRef) -> bool {
    use sysmlv2_parser::json::{Derived, DerivedValue};
    match r.derived(e, "isModelLevelEvaluable") {
        Derived::Value(DerivedValue::Bool(b)) => b,
        other => panic!("{other:?}"),
    }
}

fn list_text(n: usize) -> String {
    let values: Vec<String> = (0..n).map(|i| i.to_string()).collect();
    format!("package P {{ attribute x = ({}); }}", values.join(", "))
}

#[test]
fn a_long_list_is_as_evaluable_as_a_short_one() {
    // The pairs that continue a list are one pair per value: evaluability
    // walks them without recursing once per value, so a long list answers
    // what a short one does instead of reaching a depth bound.
    let mut short = ResolvedModel::build(&model(&list_text(3), true));
    let e = list_value(&mut short);
    assert!(evaluable(&mut short, e));
    let checked = short.model_level_evaluability(e).classification;
    for n in [30, 300, 5000] {
        // Read the derived property first, which makes the implied
        // relationships, and the checked reader then; and the checked
        // reader alone.
        let mut r = ResolvedModel::build(&model(&list_text(n), true));
        let e = list_value(&mut r);
        assert!(evaluable(&mut r, e), "{n} values");
        assert_eq!(
            r.model_level_evaluability(e).classification,
            checked,
            "{n} values"
        );
        let mut r = ResolvedModel::build(&model(&list_text(n), true));
        let e = list_value(&mut r);
        assert_eq!(
            r.model_level_evaluability(e).classification,
            checked,
            "{n} values, checked alone"
        );
    }
}

#[test]
fn every_pair_of_a_long_list_has_a_path() {
    // `Element::path()` walks up the ownership chain, which a list deepens
    // by one pair per value.
    let mut r = ResolvedModel::build(&model(&list_text(200), false));
    let pairs: Vec<_> = r
        .elements_of_metaclass("OperatorExpression")
        .into_iter()
        .filter(|&e| !r.is_library_element(e))
        .collect();
    assert_eq!(pairs.len(), 199);
    let mut previous: Option<String> = None;
    for pair in pairs {
        let path = match r
            .invoke_operation(pair, "Root-Elements-Element-path_", &[])
            .unwrap()
            .value
        {
            sysmlv2_parser::json::DerivedValue::Str(path) => path,
            other => panic!("{other:?}"),
        };
        assert!(path.starts_with("P::x/"), "{path}");
        if let Some(previous) = &previous {
            assert!(path.starts_with(&format!("{previous}/")), "{path}");
        }
        previous = Some(path);
    }
}

#[test]
fn a_long_list_with_the_library_reads_and_round_trips() {
    // A list's ownership chain grows four rows per value; with the library
    // loaded, the full form reads every row's derived properties up that
    // chain (`isLibraryElement` walks to the owning library package).
    const N: usize = 2000;
    let text = list_text(N);
    let full = model_to_full_json(&model(&text, true));
    let by = by_id(&full);
    // Walk the list's pairs without recursion: every `,` owns two operands
    // and has two arguments, the first a value and the second the next pair
    // until the last pair's two values.
    let mut pair = value_expr(&by, "x");
    let mut got = Vec::new();
    let mut pairs = 0;
    loop {
        assert!(is_comma(pair));
        pairs += 1;
        assert_eq!(owned_operands(&by, pair), 2);
        assert_eq!(pair["isLibraryElement"], false);
        assert_eq!(pair["isModelLevelEvaluable"], true, "pair {pairs}");
        let arguments = pair["argument"].as_array().unwrap();
        assert_eq!(arguments.len(), 2);
        let [first, second] = [0, 1].map(|i| by[arguments[i]["@id"].as_str().unwrap()]);
        got.push(first["value"].clone());
        if is_comma(second) {
            pair = second;
        } else {
            got.push(second["value"].clone());
            break;
        }
    }
    assert_eq!(pairs, N - 1);
    assert_eq!(
        got,
        (0..N).map(|i| serde_json::json!(i)).collect::<Vec<_>>()
    );
    // It lifts back to the one flat list it was written as.
    let compact = model_to_compact_json(&model(&text, true));
    let printed = lift_and_print(&compact);
    assert!(printed.contains(&format!(
        "({})",
        (0..N).map(|i| i.to_string()).collect::<Vec<_>>().join(", ")
    )));
}

#[test]
fn the_checked_reader_answers_a_list_by_its_values() {
    // The checked reader takes a `,` expression's operands from its own
    // parameters, in order, without certifying the binding to the
    // library function's inputs: for a single pair as for the pairs of a
    // longer list, and with or without the implied relationships made.
    use sysmlv2_parser::json::ModelLevelEvaluability;
    for n in [2, 3, 30] {
        let mut r = ResolvedModel::build(&model(&list_text(n), true));
        let e = list_value(&mut r);
        assert_eq!(
            r.model_level_evaluability(e).classification,
            ModelLevelEvaluability::Evaluable,
            "{n} values"
        );
        assert!(evaluable(&mut r, e), "{n} values");
        assert_eq!(
            r.model_level_evaluability(e).classification,
            ModelLevelEvaluability::Evaluable,
            "{n} values, after the implied relationships"
        );
    }
    // A value that is not evaluable decides its list, wherever it sits:
    // either value of a single pair, the first value of the outer pair
    // (which continues), the first value of a nested pair, and the last
    // value. `y` is featured by `D`, so a reference to it is decisively
    // not evaluable, not a refusal.
    for text in [
        "package P { part def D { attribute y; attribute x = (y, 2); } }",
        "package P { part def D { attribute y; attribute x = (1, y); } }",
        "package P { part def D { attribute y; attribute x = (y, 2, 3); } }",
        "package P { part def D { attribute y; attribute x = (1, y, 3); } }",
        "package P { part def D { attribute y; attribute x = (1, y, 3, 4); } }",
        "package P { part def D { attribute y; attribute x = (1, 2, 3, y); } }",
    ] {
        let value = |r: &mut ResolvedModel| {
            let x = r.resolve_qualified("P::D::x").unwrap();
            let fv = r
                .owned_relationships(x)
                .into_iter()
                .find(|&rel| r.element_type(rel) == "FeatureValue")
                .unwrap();
            match r.derived(fv, "value") {
                sysmlv2_parser::json::Derived::Value(v) => v.element().unwrap(),
                other => panic!("{other:?}"),
            }
        };
        let mut r = ResolvedModel::build(&model(text, true));
        let e = value(&mut r);
        assert_eq!(
            r.model_level_evaluability(e).classification,
            ModelLevelEvaluability::NotEvaluable,
            "{text}"
        );
        assert!(!evaluable(&mut r, e), "{text}");
    }
}

#[test]
fn one_text_under_two_unit_names_walks_to_the_same_path_keys() {
    // Every element has the path of its counterpart, so the two payloads
    // walked into one table give each pair one key; no two elements of a
    // payload share one; and a key spells as the text chain, whose
    // segments `ids_derive.rs` checks against the ids.
    use sysmlv2_parser::ids::{PathKeys, segment_path_keys, segment_paths};
    let compact = |name: &str| {
        let mut m = Model::new();
        assert!(m.add_source(name, LISTS).diagnostics.is_empty());
        model_to_compact_json(&m)
    };
    let (a, b) = (compact("a.sysml"), compact("b.sysml"));
    let none = |_: &str| None;
    let mut keys = PathKeys::new();
    let a_keys = segment_path_keys(&a, &none, &mut keys).unwrap();
    let b_keys = segment_path_keys(&b, &none, &mut keys).unwrap();
    assert_eq!(a_keys, b_keys);
    let texts = segment_paths(&a, &none).unwrap();
    assert_eq!(texts.len(), a_keys.len());
    let mut seen = std::collections::HashSet::new();
    for (key, text) in a_keys.iter().zip(&texts) {
        let (root, key) = key.unwrap();
        let (text_root, text) = text.as_ref().unwrap();
        assert_eq!(root, *text_root);
        assert_eq!(&keys.spell(key), text);
        assert!(seen.insert((root, key)), "two elements at {text}");
    }
}
