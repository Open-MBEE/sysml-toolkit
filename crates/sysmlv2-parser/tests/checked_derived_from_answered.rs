//! Checked reads that follow from what the checked reader already answers
//! on the same element: the lists derived from an expression's owned
//! relationships, the result an expression or a function of any kind
//! inherits or owns, an expression's parameters, and the properties that
//! select from, or redefine, a certified type or member list.

#![cfg(feature = "json")]

use sysmlv2_parser::{
    json::{
        ClosurePolicy, Derived, DerivedValue, ElementRef, PropertyError, Reference, ResolvedModel,
    },
    model::Model,
};

const SOURCE: &str = "package Derived {
    private import ScalarValues::*;
    individual part def TheCar;
    part def Wheel;
    part theCar : TheCar;
    part plain : Wheel;
    part both : Wheel, TheCar;
    action def Drive { in speed : Real; out distance : Real; action accelerate; }
    metadata def Tag { attribute label : String; }
    part tagged { @Tag; }
    port def Fuel { out attribute level : Real; }
    part def Tank { port outlet : Fuel; }
    part def Engine { port inlet : ~Fuel; }
    part def Car {
        part tank : Tank;
        part engine : Engine;
        flow feed from tank.outlet.level to engine.inlet.level;
        allocate engine to tank;
        message notice of Wheel;
    }
    allocation def Assign;
    part def Holder { part a : Wheel; part b : Wheel; allocation named : Assign allocate a to b; }
    allocation def Outer { allocation inner : Assign; part other : Wheel; }
    concern def Safety;
    concern safe : Safety;
    requirement def Plain;
    concern odd : Plain;
    rendering def Table;
    rendering table : Table;
    view def Sheet { view nested : Sheet; part other : Wheel; }
    view sheet : Sheet;
    calc def Twice { in v : Integer; return : Integer; v * 2 }
    calc def Named { in x : Real; return r : Real = 2 * x; }
    calc def Heir :> Twice;
    calc twice : Twice;
    constraint def Small { in x : Real; x < 1.0 }
    constraint small : Small;
    part def Machine {
        part sub { attribute w : Integer; }
        ref part car : TheCar;
        attribute n : Integer = 3;
        attribute invoked : Integer = Twice(n);
        attribute referenced : Integer = n;
        attribute chained : Integer = sub.w;
        attribute summed : Integer = n + 1;
        attribute classified = car istype TheCar;
        attribute rational = 2.5;
        attribute truth = true;
        attribute text = \"text\";
        attribute nothing = null;
    }
}";

fn model() -> ResolvedModel {
    model_of(
        "derived.sysml",
        SOURCE,
        ClosurePolicy::Closure {
            include_implied: true,
        },
    )
}

/// A fresh model of `source` over the standard library, nothing read yet.
fn model_of(name: &str, source: &str, policy: ClosurePolicy) -> ResolvedModel {
    let mut model = Model::new();
    model
        .load_library_dir(&sysmlv2_testkit::library_dir())
        .unwrap();
    let unit = model.add_source(name, source);
    assert!(unit.diagnostics.is_empty(), "{:?}", unit.diagnostics);
    let mut r = ResolvedModel::build(&model);
    r.set_closure_policy(policy);
    r
}

fn named(r: &mut ResolvedModel, path: &str) -> ElementRef {
    r.resolve_qualified(path)
        .unwrap_or_else(|| panic!("no {path}"))
}

fn value_of(r: &mut ResolvedModel, path: &str) -> ElementRef {
    let feature = named(r, path);
    r.members_via(feature, "FeatureValue")[0]
}

fn is_a(r: &ResolvedModel, e: ElementRef, general: &str) -> bool {
    sysmlv2_parser::json::metaclass_conforms(r.element_type(e), general)
}

fn id(r: &ResolvedModel, e: ElementRef) -> serde_json::Value {
    serde_json::json!({"@id": r.element_id(e).to_string()})
}

fn ids(r: &mut ResolvedModel, paths: &[&str]) -> serde_json::Value {
    serde_json::Value::Array(
        paths
            .iter()
            .map(|path| {
                let e = named(r, path);
                id(r, e)
            })
            .collect(),
    )
}

fn read(r: &mut ResolvedModel, e: ElementRef, property: &str) -> serde_json::Value {
    let what = r.element_type(e).to_string();
    r.property(e, property)
        .unwrap_or_else(|err| panic!("{what}.{property}: {err}"))
}

/// The compatibility reader's value as the checked reader writes it.
fn derived(r: &mut ResolvedModel, e: ElementRef, property: &str) -> serde_json::Value {
    let Derived::Value(value) = r.derived(e, property) else {
        panic!("{property} is not derived");
    };
    match value {
        DerivedValue::Null => serde_json::Value::Null,
        DerivedValue::Element(e) => id(r, e),
        DerivedValue::Elements(es) => es.iter().map(|&e| id(r, e)).collect(),
        DerivedValue::Reference(Reference::Element(e)) => id(r, e),
        DerivedValue::References(refs) => refs
            .iter()
            .map(|reference| match reference {
                Reference::Element(e) => id(r, *e),
                other => panic!("{property}: {other:?} leaves the model"),
            })
            .collect(),
        other => panic!("{property}: {other:?}"),
    }
}

/// The elements of the model a list of references names, by qualified name.
fn own_names(r: &mut ResolvedModel, value: &serde_json::Value) -> Vec<String> {
    value
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|v| {
            let e = r.element_by_id(v["@id"].as_str().unwrap())?;
            r.element_qualified_name(e)
        })
        .filter(|name| name.starts_with("Derived::"))
        .collect()
}

const OWNED_LISTS: [&str; 5] = [
    "ownedElement",
    "ownedMembership",
    "ownedMember",
    "ownedFeatureMembership",
    "ownedFeature",
];

#[test]
fn an_expressions_owned_lists_follow_its_owned_relationships() {
    let mut r = model();
    for (feature, kind) in [
        ("invoked", "InvocationExpression"),
        ("referenced", "FeatureReferenceExpression"),
        ("chained", "FeatureChainExpression"),
        ("summed", "OperatorExpression"),
        ("classified", "OperatorExpression"),
    ] {
        let e = value_of(&mut r, &format!("Derived::Machine::{feature}"));
        assert_eq!(r.element_type(e), kind, "{feature}");
        let relationships = read(&mut r, e, "ownedRelationship");
        let relationships: Vec<ElementRef> = relationships
            .as_array()
            .unwrap()
            .iter()
            .map(|v| r.element_by_id(v["@id"].as_str().unwrap()).unwrap())
            .collect();
        // Each list as KerML derives it from the owned relationships, the
        // generated result's membership among them.
        let mut elements = Vec::new();
        let mut memberships = Vec::new();
        let mut members = Vec::new();
        let mut feature_memberships = Vec::new();
        let mut features = Vec::new();
        for &relationship in &relationships {
            let owned = read(&mut r, relationship, "ownedRelatedElement");
            let owned = owned.as_array().unwrap().clone();
            elements.extend(owned.iter().cloned());
            if is_a(&r, relationship, "Membership") {
                memberships.push(id(&r, relationship));
            }
            if is_a(&r, relationship, "OwningMembership") {
                members.extend(owned.iter().cloned());
            }
            if is_a(&r, relationship, "FeatureMembership") {
                feature_memberships.push(id(&r, relationship));
                features.extend(owned.iter().cloned());
            }
        }
        assert!(
            relationships
                .iter()
                .any(|&m| r.element_type(m) == "ReturnParameterMembership"),
            "{feature}: the generated result is an owned relationship"
        );
        for (property, expected) in OWNED_LISTS.into_iter().zip([
            elements,
            memberships,
            members,
            feature_memberships,
            features,
        ]) {
            let checked = read(&mut r, e, property);
            assert_eq!(
                checked,
                serde_json::Value::Array(expected),
                "{feature}.{property}"
            );
            assert_eq!(
                checked,
                derived(&mut r, e, property),
                "{feature}.{property}: the compatibility read"
            );
        }
        // The result is among the owned features, and a parameter.
        let result = read(&mut r, e, "result");
        for property in ["ownedFeature", "ownedElement", "parameter"] {
            assert!(
                read(&mut r, e, property)
                    .as_array()
                    .unwrap()
                    .contains(&result),
                "{feature}.{property} holds the result"
            );
        }
        assert_eq!(
            read(&mut r, e, "parameter"),
            read(&mut r, e, "directedFeature"),
            "{feature}: the parameters are the directed features"
        );
    }
    // The type argument of a classification is an owned feature.
    let classified = value_of(&mut r, "Derived::Machine::classified");
    assert_eq!(
        read(&mut r, classified, "ownedFeature")
            .as_array()
            .unwrap()
            .len(),
        3
    );
}

#[test]
fn an_expressions_owned_lists_answer_at_every_closure_level() {
    let mut r = model();
    let e = value_of(&mut r, "Derived::Machine::summed");
    let full: Vec<_> = OWNED_LISTS
        .iter()
        .map(|property| read(&mut r, e, property))
        .collect();
    for policy in [
        ClosurePolicy::Passthrough,
        ClosurePolicy::Closure {
            include_implied: false,
        },
    ] {
        r.set_closure_policy(policy);
        let relationships = read(&mut r, e, "ownedRelationship");
        assert_eq!(relationships.as_array().unwrap().len(), 5, "{policy:?}");
        for (property, expected) in OWNED_LISTS.iter().zip(&full) {
            assert_eq!(
                &read(&mut r, e, property),
                expected,
                "{policy:?} {property}"
            );
        }
        // The first read of a fresh model at this policy answers the same.
        let mut cold = model_of("derived.sysml", SOURCE, policy);
        let e = value_of(&mut cold, "Derived::Machine::summed");
        assert_eq!(
            read(&mut cold, e, "ownedElement").as_array().unwrap().len(),
            full[0].as_array().unwrap().len(),
            "{policy:?}, cold"
        );
    }
}

#[test]
fn a_first_read_answers_what_a_later_one_does() {
    // `derived_exact` does not prepare the model as `property` does.
    for feature in ["summed", "n"] {
        let mut r = model();
        let e = value_of(&mut r, &format!("Derived::Machine::{feature}"));
        for list in ["feature", "output", "directedFeature"] {
            let mut cold = model();
            let e = value_of(&mut cold, &format!("Derived::Machine::{feature}"));
            let first = cold.derived_exact(e, list);
            assert!(first.is_ok(), "{feature}.{list}: {first:?}");
            assert_eq!(cold.derived_exact(e, list), first, "{feature}.{list}");
            let DerivedValue::References(values) = first.unwrap() else {
                panic!("{feature}.{list}");
            };
            let ids: Vec<_> = values
                .iter()
                .map(|reference| id(&cold, reference.element().unwrap()))
                .collect();
            assert_eq!(
                read(&mut cold, e, list),
                serde_json::Value::Array(ids),
                "{feature}.{list}"
            );
        }
        let first = r.derived_exact(e, "parameter");
        let DerivedValue::References(parameters) = first.clone().unwrap() else {
            panic!("{feature}: {first:?}");
        };
        assert_eq!(r.derived_exact(e, "parameter"), first, "{feature}");
        let checked = read(&mut r, e, "parameter");
        let ids: Vec<_> = parameters
            .iter()
            .map(|reference| id(&r, reference.element().unwrap()))
            .collect();
        assert_eq!(checked, serde_json::Value::Array(ids), "{feature}");
        let result = read(&mut r, e, "result");
        assert!(checked.as_array().unwrap().contains(&result), "{feature}");
    }
}

#[test]
fn a_library_operator_without_a_generated_result_stays_qualified() {
    let mut r = model();
    let user: std::collections::HashSet<ElementRef> = r.user_elements().collect();
    let operator = r
        .elements()
        .find(|e| !user.contains(e) && r.element_type(*e) == "OperatorExpression")
        .expect("the library has operator expressions");
    assert_eq!(
        r.property(operator, "result"),
        Err(PropertyError::Approximate)
    );
}

#[test]
fn a_kernel_metadata_feature_has_its_metaclass() {
    let mut r = model_of(
        "kernel.kerml",
        "package K { metaclass M; class C; metadata tag : M about C; }",
        ClosurePolicy::Closure {
            include_implied: true,
        },
    );
    let tag = named(&mut r, "K::tag");
    assert_eq!(r.element_type(tag), "MetadataFeature");
    let metaclass = named(&mut r, "K::M");
    assert_eq!(read(&mut r, tag, "metaclass"), id(&r, metaclass));
    // The first metaclass among the types, the library's base after it.
    let types = read(&mut r, tag, "type");
    assert_eq!(types[0], id(&r, metaclass));
    assert!(types.as_array().unwrap().len() > 1);
}

#[test]
fn literal_and_null_expressions_have_the_result_they_inherit() {
    let mut r = model();
    for (feature, kind, function) in [
        ("n", "LiteralInteger", "LiteralIntegerEvaluation"),
        ("rational", "LiteralRational", "LiteralRationalEvaluation"),
        ("truth", "LiteralBoolean", "LiteralBooleanEvaluation"),
        ("text", "LiteralString", "LiteralStringEvaluation"),
        ("nothing", "NullExpression", "NullEvaluation"),
    ] {
        let e = value_of(&mut r, &format!("Derived::Machine::{feature}"));
        assert_eq!(r.element_type(e), kind);
        let result = named(&mut r, &format!("Performances::{function}::result"));
        assert_eq!(read(&mut r, e, "result"), id(&r, result), "{kind}.result");
        assert_eq!(
            read(&mut r, e, "parameter"),
            serde_json::json!([id(&r, result)]),
            "{kind}.parameter"
        );
        assert_eq!(
            read(&mut r, e, "directedFeature"),
            read(&mut r, e, "parameter")
        );
        assert_eq!(read(&mut r, e, "result"), derived(&mut r, e, "result"));
        // No inheritance is read below the full closure.
        r.set_closure_policy(ClosurePolicy::Passthrough);
        for property in ["result", "parameter"] {
            assert_eq!(
                r.property(e, property),
                Err(PropertyError::Approximate),
                "{kind}.{property} at passthrough"
            );
        }
        r.set_closure_policy(ClosurePolicy::Closure {
            include_implied: true,
        });
    }
}

#[test]
fn a_function_of_any_kind_has_its_first_returned_parameter() {
    let mut r = model();
    for (function, result) in [
        ("Derived::Twice", "Derived::Twice::result"),
        ("Derived::Named", "Derived::Named::r"),
        ("Derived::Heir", "Derived::Twice::result"),
        ("Derived::Small", "Performances::BooleanEvaluation::result"),
        (
            "Derived::Safety",
            "Requirements::RequirementConstraintCheck::result",
        ),
    ] {
        let f = named(&mut r, function);
        let expected = named(&mut r, result);
        assert_eq!(read(&mut r, f, "result"), id(&r, expected), "{function}");
        assert_eq!(
            r.function_result_report(f).result,
            Ok(Some(expected)),
            "{function}"
        );
        assert_eq!(read(&mut r, f, "result"), derived(&mut r, f, "result"));
    }
    // A usage of a calculation owns no result and has its definition's.
    let twice = named(&mut r, "Derived::twice");
    let result = named(&mut r, "Derived::Twice::result");
    assert_eq!(read(&mut r, twice, "result"), id(&r, result));
    assert_eq!(
        read(&mut r, twice, "parameter"),
        ids(&mut r, &["Derived::Twice::v", "Derived::Twice::result"])
    );
    // A constraint usage written without a result has the one it inherits,
    // and its parameters are its directed features.
    let small = named(&mut r, "Derived::small");
    let result = named(&mut r, "Performances::BooleanEvaluation::result");
    assert_eq!(read(&mut r, small, "result"), id(&r, result));
    let parameters = read(&mut r, small, "parameter");
    assert_eq!(own_names(&mut r, &parameters), ["Derived::Small::x"]);
    assert!(parameters.as_array().unwrap().contains(&id(&r, result)));
    assert_eq!(parameters, read(&mut r, small, "directedFeature"));
    // The parameters of behaviors and of the steps that are not expressions
    // stay qualified.
    for path in [
        "Derived::Twice",
        "Derived::Drive",
        "Derived::Drive::accelerate",
    ] {
        let e = named(&mut r, path);
        assert_eq!(
            r.property(e, "parameter"),
            Err(PropertyError::Approximate),
            "{path}"
        );
    }
    r.set_closure_policy(ClosurePolicy::Passthrough);
    let f = named(&mut r, "Derived::Twice");
    assert_eq!(r.property(f, "result"), Err(PropertyError::Approximate));
}

#[test]
fn properties_selected_from_a_certified_list_answer_with_it() {
    let mut r = model();
    // The individual definition is the occurrence definition that is one.
    let the_car = named(&mut r, "Derived::theCar");
    let definition = named(&mut r, "Derived::TheCar");
    assert_eq!(
        read(&mut r, the_car, "occurrenceDefinition"),
        serde_json::json!([id(&r, definition)])
    );
    assert_eq!(
        read(&mut r, the_car, "individualDefinition"),
        id(&r, definition)
    );
    let plain = named(&mut r, "Derived::plain");
    assert_eq!(
        read(&mut r, plain, "individualDefinition"),
        serde_json::Value::Null
    );
    // The first individual one, wherever it stands among the definitions.
    let both = named(&mut r, "Derived::both");
    assert_eq!(
        read(&mut r, both, "occurrenceDefinition")
            .as_array()
            .unwrap()
            .len(),
        2
    );
    assert_eq!(
        read(&mut r, both, "individualDefinition"),
        id(&r, definition)
    );
    // A port's occurrence definitions are its port definitions.
    let outlet = named(&mut r, "Derived::Tank::outlet");
    assert!(r.property(outlet, "occurrenceDefinition").is_ok());
    assert_eq!(
        read(&mut r, outlet, "individualDefinition"),
        serde_json::Value::Null
    );
    // Refused with the occurrence definitions it selects from.
    let accelerate = named(&mut r, "Derived::Drive::accelerate");
    assert!(r.property(accelerate, "occurrenceDefinition").is_err());
    assert_eq!(
        r.property(accelerate, "individualDefinition"),
        Err(PropertyError::Approximate)
    );

    // The steps of a behavior are its features that are steps, the
    // inherited ones included.
    let drive = named(&mut r, "Derived::Drive");
    let features = read(&mut r, drive, "feature");
    let steps = read(&mut r, drive, "step");
    let expected: Vec<_> = features
        .as_array()
        .unwrap()
        .iter()
        .filter(|v| {
            let e = r.element_by_id(v["@id"].as_str().unwrap()).unwrap();
            is_a(&r, e, "Step")
        })
        .cloned()
        .collect();
    assert!(expected.len() > 1 && expected.len() < features.as_array().unwrap().len());
    assert_eq!(steps, serde_json::Value::Array(expected));
    assert_eq!(own_names(&mut r, &steps), ["Derived::Drive::accelerate"]);

    // The flow ends are the connector ends that are flow ends.
    let feed = named(&mut r, "Derived::Car::feed");
    let ends = read(&mut r, feed, "connectorEnd");
    assert_eq!(ends.as_array().unwrap().len(), 2);
    assert_eq!(read(&mut r, feed, "flowEnd"), ends);

    // A message written without ends owns no flow end: its connector ends
    // are the ones it inherits, none of them a flow end.
    let notice = named(&mut r, "Derived::Car::notice");
    let inherited = read(&mut r, notice, "connectorEnd");
    assert_eq!(inherited.as_array().unwrap().len(), 2);
    assert_eq!(read(&mut r, notice, "flowEnd"), serde_json::json!([]));

    // The views and allocations of a definition are its usages of that kind.
    let sheet = named(&mut r, "Derived::Sheet");
    let views = read(&mut r, sheet, "view");
    assert_eq!(own_names(&mut r, &views), ["Derived::Sheet::nested"]);
    let usages = read(&mut r, sheet, "usage");
    for view in views.as_array().unwrap() {
        assert!(usages.as_array().unwrap().contains(view));
        let e = r.element_by_id(view["@id"].as_str().unwrap()).unwrap();
        assert!(is_a(&r, e, "ViewUsage"));
    }
    let outer = named(&mut r, "Derived::Outer");
    let allocations = read(&mut r, outer, "allocation");
    assert_eq!(own_names(&mut r, &allocations), ["Derived::Outer::inner"]);
    let usages = read(&mut r, outer, "usage");
    assert_eq!(
        own_names(&mut r, &usages),
        ["Derived::Outer::inner", "Derived::Outer::other"]
    );
    let assign = named(&mut r, "Derived::Assign");
    let none = read(&mut r, assign, "allocation");
    assert!(own_names(&mut r, &none).is_empty());

    // Nothing is read below the full closure.
    r.set_closure_policy(ClosurePolicy::Passthrough);
    for (e, property) in [
        (the_car, "individualDefinition"),
        (drive, "step"),
        (feed, "flowEnd"),
        (sheet, "view"),
        (outer, "allocation"),
    ] {
        assert_eq!(
            r.property(e, property),
            Err(PropertyError::Approximate),
            "{property} at passthrough"
        );
    }
}

#[test]
fn a_redefined_definition_answers_with_the_definition_it_redefines() {
    let mut r = model();
    for (usage, definition, property, redefined) in [
        (
            "Derived::safe",
            "Derived::Safety",
            "concernDefinition",
            "requirementDefinition",
        ),
        (
            "Derived::table",
            "Derived::Table",
            "renderingDefinition",
            "partDefinition",
        ),
        (
            "Derived::sheet",
            "Derived::Sheet",
            "viewDefinition",
            "partDefinition",
        ),
    ] {
        let usage = named(&mut r, usage);
        let definition = named(&mut r, definition);
        assert_eq!(
            read(&mut r, usage, property),
            id(&r, definition),
            "{property}"
        );
        // The redefined name reads the same declaration, in its own shape.
        let through = read(&mut r, usage, redefined);
        let through = through.as_array().map_or(&through, |values| &values[0]);
        assert_eq!(through, &id(&r, definition), "{redefined}");
        assert_eq!(
            read(&mut r, usage, "definition"),
            serde_json::json!([id(&r, definition)])
        );
    }
    // A definition of another kind is not the redefining declaration's
    // value: a concern typed by a plain requirement definition.
    let odd = named(&mut r, "Derived::odd");
    let plain = named(&mut r, "Derived::Plain");
    assert!(
        read(&mut r, odd, "definition")
            .as_array()
            .unwrap()
            .contains(&id(&r, plain))
    );
    for property in ["concernDefinition", "requirementDefinition"] {
        assert!(
            matches!(
                r.property(odd, property),
                Err(PropertyError::InvalidValue(_))
            ),
            "{property}"
        );
    }
    // An allocation usage's definitions are all of its types, a declared
    // one or the library's.
    let assign = named(&mut r, "Derived::Assign");
    let allocation = named(&mut r, "Derived::Holder::named");
    for property in ["allocationDefinition", "connectionDefinition", "definition"] {
        assert_eq!(
            read(&mut r, allocation, property),
            serde_json::json!([id(&r, assign)]),
            "{property}"
        );
    }
    let car = named(&mut r, "Derived::Car");
    let implicit = r
        .members_via(car, "FeatureMembership")
        .into_iter()
        .find(|&e| r.element_type(e) == "AllocationUsage")
        .unwrap();
    let library = named(&mut r, "Allocations::Allocation");
    assert_eq!(
        read(&mut r, implicit, "allocationDefinition"),
        serde_json::json!([id(&r, library)])
    );
    // A metadata usage's definition is its metaclass.
    let tagged = named(&mut r, "Derived::tagged");
    let annotation = r
        .user_elements()
        .find(|&e| r.element_type(e) == "MetadataUsage")
        .unwrap();
    assert_eq!(r.owner(annotation), Some(tagged));
    let tag = named(&mut r, "Derived::Tag");
    for property in ["metadataDefinition", "metaclass", "itemDefinition"] {
        let value = read(&mut r, annotation, property);
        let value = value.as_array().map_or(&value, |values| &values[0]);
        assert_eq!(value, &id(&r, tag), "{property}");
    }
    assert_eq!(
        read(&mut r, annotation, "definition"),
        serde_json::json!([id(&r, tag)])
    );
}
