//! A session over interchange JSON keeps the ids the document carried and
//! says which derived id each one stands for (`Session::explicit_ids`),
//! under the unit names the host gave the lifted text.

use std::collections::{BTreeMap, BTreeSet};

use sysmlv2_transform::Session;
use uuid::Uuid;

const MODEL: &str = "package Plant {\n    part def Valve { attribute diameter; port inlet; }\n    part def Pump;\n    part line { part valve : Valve; part pump : Pump; connect valve.inlet to pump; }\n}\n";

fn ids(compact: &serde_json::Value) -> Vec<Uuid> {
    compact
        .as_array()
        .expect("an element array")
        .iter()
        .map(|e| {
            e["@id"]
                .as_str()
                .and_then(|s| Uuid::parse_str(s).ok())
                .expect("an element id")
        })
        .collect()
}

/// The document as another tool would store it: every element under an
/// id of its own (references rewritten alike), nothing else changed.
fn under_foreign_ids(compact: &serde_json::Value) -> (serde_json::Value, BTreeMap<Uuid, Uuid>) {
    let given: BTreeMap<Uuid, Uuid> = ids(compact)
        .into_iter()
        .map(|id| (id, Uuid::new_v5(&Uuid::NAMESPACE_OID, id.as_bytes())))
        .collect();
    let mut text = compact.to_string();
    for (derived, foreign) in &given {
        text = text.replace(&derived.to_string(), &foreign.to_string());
    }
    (serde_json::from_str(&text).expect("still JSON"), given)
}

#[test]
fn explicit_ids_relate_the_documents_ids_to_the_derived_ones() {
    let original =
        Session::from_sources(vec![("Plant.sysml".into(), MODEL.into())]).expect("parses");
    let (document, given) = under_foreign_ids(&original.to_compact_json());

    let lifted = Session::from_interchange_json_named(&document, None, &["Plant.sysml".into()])
        .expect("lifts");
    // the document's ids are kept
    assert_eq!(
        ids(&lifted.to_compact_json())
            .into_iter()
            .collect::<BTreeSet<_>>(),
        given.values().copied().collect::<BTreeSet<_>>()
    );
    // and each is related to the id the derivation gives its element:
    // under the original unit name, the original ids
    let pairs: BTreeMap<Uuid, Uuid> = lifted.explicit_ids().into_iter().collect();
    assert_eq!(pairs, given);
    assert!(
        lifted.explicit_ids().windows(2).all(|w| w[0] < w[1]),
        "sorted"
    );
}

#[test]
fn an_implicit_conjugate_with_only_its_effective_name_keeps_foreign_ids() {
    // The full graph can expose a conjugate's effective name without a declaration.
    // Two scopes with the same leaf name keep the ownership paths significant.
    for source in [
        "package P { port def Signal; part def Node { in port input : Signal; out port output : Signal; } part def Pair { part a : Node; part b : Node; connection link connect a.output to b.input; } }",
        "package P { package A { port def Signal; } package B { port def Signal; } }",
    ] {
        let file = "ports.sysml".to_owned();
        let authored = Session::from_sources(vec![(file.clone(), source.into())]).unwrap();
        let (mut document, expected) = under_foreign_ids(&authored.to_compact_json());
        let rows = document.as_array_mut().unwrap();
        for row in rows
            .iter_mut()
            .filter(|row| row["@type"] == "ConjugatedPortDefinition")
        {
            assert_eq!(row["declaredName"], "~Signal");
            row["name"] = row["declaredName"].take();
        }
        rows.reverse();
        let unchanged = document.clone();
        let loaded = Session::from_interchange_json_named(&document, None, &[file]).unwrap();
        assert_eq!(document, unchanged);
        assert!(loaded.warnings().is_empty(), "{:?}", loaded.warnings());
        assert_eq!(
            loaded
                .explicit_ids()
                .into_iter()
                .collect::<BTreeMap<_, _>>(),
            expected
        );
    }
}

#[test]
fn the_derived_side_is_what_a_session_over_the_lifted_text_gives() {
    let original =
        Session::from_sources(vec![("Plant.sysml".into(), MODEL.into())]).expect("parses");
    let (document, _) = under_foreign_ids(&original.to_compact_json());

    // a unit name of the host's choosing, not the original one
    let lifted = Session::from_interchange_json_named(&document, None, &["plant-v2.sysml".into()])
        .expect("lifts");
    let names: Vec<_> = lifted.units().map(|(_, name, _)| name.to_owned()).collect();
    assert_eq!(names, vec!["plant-v2.sysml"]);

    let units: Vec<(String, String)> = lifted
        .units()
        .map(|(_, name, text)| (name.to_owned(), text.to_owned()))
        .collect();
    let over_text = Session::from_sources(units).expect("the lifted text parses");
    let derived: BTreeSet<Uuid> = lifted.explicit_ids().into_iter().map(|(d, _)| d).collect();
    let text_ids: BTreeSet<Uuid> = ids(&over_text.to_compact_json()).into_iter().collect();
    // every element of the document is related, and to an element of the text
    assert_eq!(derived.len(), ids(&document).len());
    assert!(
        derived.is_subset(&text_ids),
        "{:?}",
        derived.difference(&text_ids).collect::<Vec<_>>()
    );
}

#[test]
fn a_session_over_text_or_over_its_own_export_has_no_explicit_ids() {
    let original =
        Session::from_sources(vec![("Plant.sysml".into(), MODEL.into())]).expect("parses");
    assert!(original.explicit_ids().is_empty());

    let own = Session::from_interchange_json_named(
        &original.to_compact_json(),
        None,
        &["Plant.sysml".into()],
    )
    .expect("lifts");
    assert!(own.explicit_ids().is_empty());
    assert!(!own.has_explicit_ids());
}

/// An element as a host tells one from another: its id, metaclass and
/// name, and the id of what owns it (so two unnamed elements of one
/// metaclass under different owners cannot trade ids unnoticed).
type Row = (Uuid, String, String, Option<Uuid>);

fn ref_id(value: &serde_json::Value) -> Option<Uuid> {
    value["@id"].as_str().and_then(|s| Uuid::parse_str(s).ok())
}

fn rows(compact: &serde_json::Value, id_of: impl Fn(Uuid) -> Uuid) -> BTreeSet<Row> {
    let elements = compact.as_array().expect("an element array");
    let rows: BTreeSet<Row> = ids(compact)
        .into_iter()
        .zip(elements)
        .map(|(id, e)| {
            (
                id_of(id),
                e["@type"].as_str().unwrap_or_default().to_owned(),
                e["declaredName"].as_str().unwrap_or_default().to_owned(),
                ref_id(&e["owningRelationship"])
                    .or_else(|| ref_id(&e["owningRelatedElement"]))
                    .map(&id_of),
            )
        })
        .collect();
    assert_eq!(rows.len(), elements.len(), "no two elements share an id");
    rows
}

/// What a host does with the relation, and what it relies on.
///
/// - Every element the lifting session exports, its id read back through
///   the pairs (an id without a pair is its own derived id), is the text
///   session's element of that id, with the same metaclass and name, one
///   to one.
/// - The elements of the document that are still in the session export
///   the ids the document gave them: `kept` is exactly the document's
///   ids the session exports, and each has a pair.
fn assert_translates_to_the_text(lifted: &Session, kept: &BTreeSet<Uuid>, when: &str) {
    let pairs = lifted.explicit_ids();
    let derived_of: BTreeMap<Uuid, Uuid> = pairs.iter().map(|(d, g)| (*g, *d)).collect();
    assert_eq!(
        derived_of.len(),
        pairs.len(),
        "{when}: no given id stands for two derived ones"
    );
    assert_eq!(
        &derived_of.keys().copied().collect::<BTreeSet<_>>(),
        kept,
        "{when}: the pairs' given ids are the document's surviving ids"
    );
    let exported = lifted.to_compact_json();
    let exported_ids: BTreeSet<Uuid> = ids(&exported).into_iter().collect();
    assert!(
        kept.is_subset(&exported_ids),
        "{when}: every surviving element exports its given id: {:?}",
        kept.difference(&exported_ids).collect::<Vec<_>>()
    );
    let units: Vec<(String, String)> = lifted
        .units()
        .map(|(_, name, text)| (name.to_owned(), text.to_owned()))
        .collect();
    let over_text = Session::from_sources(units).expect("the session's units parse");
    assert_eq!(
        rows(&exported, |id| derived_of.get(&id).copied().unwrap_or(id)),
        rows(&over_text.to_compact_json(), |id| id),
        "{when}: translated, the session's elements are the text session's"
    );
}

/// The ids of an element's ownership subtree in the document: the
/// membership that owns it, the element, and everything they own.
fn owned_subtree(document: &serde_json::Value, element: Uuid) -> BTreeSet<Uuid> {
    let by_id: BTreeMap<Uuid, &serde_json::Value> = ids(document)
        .into_iter()
        .zip(document.as_array().expect("an element array"))
        .collect();
    let top = ref_id(&by_id[&element]["owningRelationship"]).expect("an owned element");
    let mut subtree = BTreeSet::new();
    let mut stack = vec![top];
    while let Some(id) = stack.pop() {
        if !subtree.insert(id) {
            continue;
        }
        for edge in ["ownedRelationship", "ownedRelatedElement"] {
            let owned = by_id[&id][edge].as_array().into_iter().flatten();
            stack.extend(owned.filter_map(ref_id));
        }
    }
    subtree
}

fn given_id(document: &serde_json::Value, name: &str) -> Uuid {
    let found: Vec<Uuid> = ids(document)
        .into_iter()
        .zip(document.as_array().expect("an element array"))
        .filter(|(_, e)| e["declaredName"] == name)
        .map(|(id, _)| id)
        .collect();
    assert_eq!(found.len(), 1, "one element named {name}");
    found[0]
}

#[test]
fn the_translated_ids_are_exactly_the_text_sessions_and_stay_so_through_edits() {
    let original =
        Session::from_sources(vec![("Plant.sysml".into(), MODEL.into())]).expect("parses");
    let (document, _) = under_foreign_ids(&original.to_compact_json());
    let document_ids: BTreeSet<Uuid> = ids(&document).into_iter().collect();
    let mut lifted =
        Session::from_interchange_json_named(&document, None, &["plant-v2.sysml".into()])
            .expect("lifts");
    assert!(lifted.warnings().is_empty(), "{:?}", lifted.warnings());
    assert_translates_to_the_text(&lifted, &document_ids, "as lifted");

    // a member created at the top: it has no pair and needs none
    let plant = lifted.resolved().resolve_qualified("Plant").expect("Plant");
    let mut edit = lifted.edit();
    edit.insert_member(plant, "part spare { attribute rating; }");
    edit.commit().expect("commits");
    assert_translates_to_the_text(&lifted, &document_ids, "after an insert at the top");

    // a member created inside an element that kept a given id
    let line = lifted
        .resolved()
        .resolve_qualified("Plant::line")
        .expect("Plant::line");
    let mut edit = lifted.edit();
    edit.insert_member(line, "part gauge;");
    edit.commit().expect("commits");
    assert_translates_to_the_text(
        &lifted,
        &document_ids,
        "after an insert inside a given element",
    );

    // removing a created element leaves the document's elements alone
    let spare = lifted
        .resolved()
        .resolve_qualified("Plant::spare")
        .expect("Plant::spare");
    let mut edit = lifted.edit();
    edit.remove(spare);
    edit.commit().expect("commits");
    assert_translates_to_the_text(&lifted, &document_ids, "after removing a created element");

    // an element of the document removed: its ids leave the session and
    // their pairs retire, its later sibling keeps the id it was given
    let diameter = lifted
        .resolved()
        .resolve_qualified("Plant::Valve::diameter")
        .expect("Plant::Valve::diameter");
    let mut edit = lifted.edit();
    edit.remove(diameter);
    edit.commit().expect("commits");
    // what must survive is read off the document, not off the export:
    // everything but the removed element's ownership subtree
    let removed = owned_subtree(&document, given_id(&document, "diameter"));
    assert!(removed.len() >= 2, "the attribute and its membership");
    let kept: BTreeSet<Uuid> = document_ids.difference(&removed).copied().collect();
    let exported: BTreeSet<Uuid> = ids(&lifted.to_compact_json()).into_iter().collect();
    assert!(removed.is_disjoint(&exported), "the removed ids are gone");
    assert_translates_to_the_text(&lifted, &kept, "after removing an element of the document");
}

#[test]
fn the_relation_holds_across_units_and_in_any_element_order() {
    let original = Session::from_sources(vec![
        (
            "Parts.sysml".into(),
            "package Parts { part def Valve; }\n".into(),
        ),
        (
            "Plant.sysml".into(),
            "package Plant { import Parts::*; part valve : Valve; }\n".into(),
        ),
    ])
    .expect("parses");
    let (document, _) = under_foreign_ids(&original.to_compact_json());
    let document_ids: BTreeSet<Uuid> = ids(&document).into_iter().collect();
    let names = ["one.sysml".to_owned(), "two.sysml".to_owned()];
    let package_of = |session: &Session| -> Vec<(String, bool)> {
        session
            .units()
            .map(|(_, name, text)| (name.to_owned(), text.contains("package Parts")))
            .collect()
    };

    let lifted = Session::from_interchange_json_named(&document, None, &names).expect("lifts");
    assert!(lifted.warnings().is_empty(), "{:?}", lifted.warnings());
    assert_eq!(
        package_of(&lifted),
        [
            ("one.sysml".to_owned(), true),
            ("two.sysml".to_owned(), false)
        ]
    );
    assert_translates_to_the_text(&lifted, &document_ids, "two units");

    // The document's elements listed backwards. Its roots pair with the
    // names by document order, so the names land the other way round;
    // within each document pairing is by ownership path, and every
    // element still keeps its given id and translates.
    let mut backwards = document.as_array().expect("an array").clone();
    backwards.reverse();
    let reversed =
        Session::from_interchange_json_named(&serde_json::Value::Array(backwards), None, &names)
            .expect("lifts");
    assert!(reversed.warnings().is_empty(), "{:?}", reversed.warnings());
    assert_eq!(
        package_of(&reversed),
        [
            ("one.sysml".to_owned(), false),
            ("two.sysml".to_owned(), true)
        ]
    );
    assert_translates_to_the_text(&reversed, &document_ids, "two units, elements reversed");
}

#[test]
fn a_toolkit_document_under_another_unit_name_translates_too() {
    let original =
        Session::from_sources(vec![("Plant.sysml".into(), MODEL.into())]).expect("parses");
    let document = original.to_compact_json();
    let document_ids: BTreeSet<Uuid> = ids(&document).into_iter().collect();
    let lifted = Session::from_interchange_json_named(&document, None, &["other.sysml".into()])
        .expect("lifts");
    // the unit name prefixes every derived id, so every id is explicit
    assert_translates_to_the_text(&lifted, &document_ids, "the toolkit's ids, another name");
}

#[test]
fn a_unit_name_says_which_notation_the_document_is_written_in() {
    let kerml = Session::from_sources(vec![(
        "a.kerml".into(),
        "package P { feature f; }\n".into(),
    )])
    .expect("parses");
    let (kerml, _) = under_foreign_ids(&kerml.to_compact_json());
    let kerml_ids: BTreeSet<Uuid> = ids(&kerml).into_iter().collect();
    let sysml = Session::from_sources(vec![(
        "a.sysml".into(),
        "package P { part def A; part a : A; }\n".into(),
    )])
    .expect("parses");
    let (sysml, _) = under_foreign_ids(&sysml.to_compact_json());
    let sysml_ids: BTreeSet<Uuid> = ids(&sysml).into_iter().collect();
    let lift = |document: &serde_json::Value, name: &str| {
        Session::from_interchange_json_named(document, None, &[name.to_owned()])
    };

    // a name ending `.kerml`, in any case, is KerML: the relation holds there too
    for name in ["host.kerml", "host.KERML"] {
        let lifted = lift(&kerml, name).expect("lifts as KerML");
        assert!(
            lifted
                .units()
                .next()
                .expect("a unit")
                .2
                .contains("feature f;")
        );
        assert_translates_to_the_text(&lifted, &kerml_ids, name);
    }
    // every other name is SysML, with or without an extension
    for name in ["host.sysml", "host.txt", "host"] {
        let lifted = lift(&sysml, name).expect("lifts as SysML");
        assert_translates_to_the_text(&lifted, &sysml_ids, name);
    }
    // a document that cannot be written in the notation its name says is
    // refused: a KerML document needs a `.kerml` name ...
    for name in ["host.sysml", "host.txt", "host"] {
        assert!(lift(&kerml, name).is_err(), "KerML under {name}");
    }
    // ... and a SysML one must not have it
    assert!(lift(&sysml, "host.kerml").is_err());
}
