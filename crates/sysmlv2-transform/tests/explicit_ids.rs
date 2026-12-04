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
