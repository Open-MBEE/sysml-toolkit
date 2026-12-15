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
    // The parameters of a behavior, and of a step that is not an
    // expression, are its directed features too, the inherited ones
    // included: a function's end with its result.
    let function = named(&mut r, "Derived::Twice");
    assert_eq!(
        read(&mut r, function, "parameter"),
        ids(&mut r, &["Derived::Twice::v", "Derived::Twice::result"])
    );
    let drive = named(&mut r, "Derived::Drive");
    let parameters = read(&mut r, drive, "parameter");
    assert_eq!(
        parameters,
        ids(
            &mut r,
            &["Derived::Drive::speed", "Derived::Drive::distance"]
        )
    );
    assert_eq!(parameters, read(&mut r, drive, "directedFeature"));
    // A step with no directed feature has no parameter.
    let accelerate = named(&mut r, "Derived::Drive::accelerate");
    assert_eq!(read(&mut r, accelerate, "parameter"), serde_json::json!([]));
    // Neither is declared on a type that is no behavior or step.
    let wheel = named(&mut r, "Derived::Wheel");
    assert_eq!(
        r.property(wheel, "parameter"),
        Err(PropertyError::NotDeclared)
    );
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
    // An action's occurrence definitions are its action definitions, the
    // library's base one where none is written; none is an individual.
    let accelerate = named(&mut r, "Derived::Drive::accelerate");
    assert_eq!(
        read(&mut r, accelerate, "occurrenceDefinition"),
        ids(&mut r, &["Actions::Action"])
    );
    assert_eq!(
        read(&mut r, accelerate, "individualDefinition"),
        serde_json::Value::Null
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

#[test]
fn the_ends_of_an_association_answer_with_its_end_features() {
    let mut r = model_of(
        "ends.sysml",
        "package Ends {
            part def Wheel;
            port def Fuel;
            connection def Mount { end part hub : Wheel; end part rim : Wheel; part spare : Wheel; }
            connection def Tight :> Mount { end part bolt : Wheel; }
            interface def Socket { end port supply : Fuel; end port demand : ~Fuel; }
            part def Car { part a : Wheel; part b : Wheel; connection mount : Mount connect a to b; }
        }",
        ClosurePolicy::Closure {
            include_implied: true,
        },
    );
    // Each end property redefines the one before, down to the end
    // features: all of them are the same list on a definition.
    let mount = named(&mut r, "Ends::Mount");
    let ends = ids(&mut r, &["Ends::Mount::hub", "Ends::Mount::rim"]);
    for property in ["endFeature", "associationEnd", "connectionEnd"] {
        assert_eq!(read(&mut r, mount, property), ends, "{property}");
    }
    assert_eq!(
        r.property(mount, "interfaceEnd"),
        Err(PropertyError::NotDeclared)
    );
    let socket = named(&mut r, "Ends::Socket");
    let ends = ids(&mut r, &["Ends::Socket::supply", "Ends::Socket::demand"]);
    for property in [
        "endFeature",
        "associationEnd",
        "connectionEnd",
        "interfaceEnd",
    ] {
        assert_eq!(read(&mut r, socket, property), ends, "{property}");
    }
    // The ends a specialization inherits are among them, as they are
    // among its end features.
    let tight = named(&mut r, "Ends::Tight");
    let ends = read(&mut r, tight, "endFeature");
    assert_eq!(read(&mut r, tight, "connectionEnd"), ends);
    assert!(
        own_names_in(&mut r, &ends, "Ends::").contains(&"Ends::Tight::bolt".to_string()),
        "{ends}"
    );
    // A usage is a connector, not an association: its ends are connector
    // ends, and the association's names are not declared on it.
    let usage = named(&mut r, "Ends::Car::mount");
    assert_eq!(
        read(&mut r, usage, "endFeature"),
        read(&mut r, usage, "connectorEnd")
    );
    assert_eq!(
        r.property(usage, "connectionEnd"),
        Err(PropertyError::NotDeclared)
    );
    // Not answered below the closure level with the implied heritage.
    r.set_closure_policy(ClosurePolicy::Passthrough);
    assert_eq!(
        r.property(mount, "connectionEnd"),
        Err(PropertyError::Approximate)
    );
}

fn own_names_in(r: &mut ResolvedModel, value: &serde_json::Value, prefix: &str) -> Vec<String> {
    value
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|v| {
            let e = r.element_by_id(v["@id"].as_str().unwrap())?;
            r.element_qualified_name(e)
        })
        .filter(|name| name.starts_with(prefix))
        .collect()
}

const BEHAVIORAL: &str = "package Kinds {
    private import ScalarValues::*;
    part def Wheel;
    action def Drive { in speed : Real; action accelerate; state cruising; calc effort : Twice; }
    action drive : Drive;
    action bare;
    state def Mode { state idle; action warm; }
    state mode : Mode;
    calc def Twice { in v : Integer; return : Integer; v * 2 }
    calc def Other { return : Integer; 1 }
    calc def Outer { calc inner : Twice; action helper; return : Integer; 1 }
    calc twice : Twice;
    constraint def Small { in x : Real; x < 1.0 }
    constraint small : Small;
    case def Trial { subject s : Wheel; }
    case trial : Trial;
    analysis def Study { subject s : Wheel; }
    analysis study : Study;
    verification def Check { subject s : Wheel; }
    verification check : Check;
    use case def Use { subject s : Wheel; }
    use case served : Use;
    flow def Pipe;
    part def Car {
        part a : Wheel;
        part b : Wheel;
        flow feed : Pipe from a to b;
    }
    enum def Color { enum red; }
    action wrong : Wheel;
    calc two : Twice, Other;
    verification loose : Trial;
    verification mixed : Trial, Check;
}";

#[test]
fn a_behavioral_usage_has_the_definitions_of_its_own_kind() {
    let mut r = model_of(
        "kinds.sysml",
        BEHAVIORAL,
        ClosurePolicy::Closure {
            include_implied: true,
        },
    );
    // Each kind's own definition property redefines the complete type
    // collection: `type`, `definition`, `behavior` and the occurrence
    // definitions read as it, every one of them the same list.
    for (usage, own, definition) in [
        ("Kinds::drive", "actionDefinition", "Kinds::Drive"),
        ("Kinds::bare", "actionDefinition", "Actions::Action"),
        ("Kinds::mode", "stateDefinition", "Kinds::Mode"),
    ] {
        let e = named(&mut r, usage);
        let expected = ids(&mut r, &[definition]);
        for property in [
            "type",
            "definition",
            "behavior",
            "occurrenceDefinition",
            "actionDefinition",
            own,
        ] {
            assert_eq!(read(&mut r, e, property), expected, "{usage}.{property}");
        }
        // The compatibility reader has the written typings only, so it
        // agrees where one is written, as it does for a part.
        if definition.starts_with("Kinds::") {
            assert_eq!(expected, derived(&mut r, e, "type"), "{usage}");
        }
    }
    let wheel = named(&mut r, "Kinds::Car::a");
    assert_eq!(read(&mut r, wheel, "type"), derived(&mut r, wheel, "type"));
    let bare = named(&mut r, "Kinds::bare");
    assert_eq!(derived(&mut r, bare, "type"), serde_json::json!([]));
    // A calculation, a constraint and a case have at most one, so their
    // own property is single-valued where `type` stays a list.
    for (usage, own, definition) in [
        ("Kinds::twice", "calculationDefinition", "Kinds::Twice"),
        ("Kinds::twice", "function", "Kinds::Twice"),
        ("Kinds::small", "constraintDefinition", "Kinds::Small"),
        ("Kinds::small", "predicate", "Kinds::Small"),
        ("Kinds::trial", "caseDefinition", "Kinds::Trial"),
        ("Kinds::trial", "calculationDefinition", "Kinds::Trial"),
        ("Kinds::study", "analysisCaseDefinition", "Kinds::Study"),
        ("Kinds::study", "caseDefinition", "Kinds::Study"),
        ("Kinds::check", "verificationCaseDefinition", "Kinds::Check"),
        ("Kinds::check", "caseDefinition", "Kinds::Check"),
        ("Kinds::served", "useCaseDefinition", "Kinds::Use"),
    ] {
        let e = named(&mut r, usage);
        let definition = named(&mut r, definition);
        assert_eq!(read(&mut r, e, own), id(&r, definition), "{usage}.{own}");
        // A constraint is no action, so it has no action definition.
        let listed: &[&str] = if usage == "Kinds::small" {
            &["type", "definition", "behavior", "occurrenceDefinition"]
        } else {
            &["type", "definition", "behavior", "actionDefinition"]
        };
        for property in listed {
            assert_eq!(
                read(&mut r, e, property),
                serde_json::json!([id(&r, definition)]),
                "{usage}.{property}"
            );
        }
    }
    // A flow's definitions are its interactions, the library's base flow
    // among them where it is connected.
    let feed = named(&mut r, "Kinds::Car::feed");
    let definitions = read(&mut r, feed, "flowDefinition");
    assert_eq!(definitions, ids(&mut r, &["Kinds::Pipe", "Flows::Flow"]));
    for property in ["type", "definition", "behavior", "interaction"] {
        assert_eq!(read(&mut r, feed, property), definitions, "{property}");
    }

    // A type that is not of the kind the property declares refuses: an
    // action typed by a part definition has no action definition.
    let wrong = named(&mut r, "Kinds::wrong");
    for property in ["actionDefinition", "type", "definition"] {
        assert!(
            matches!(
                r.property(wrong, property),
                Err(PropertyError::InvalidValue(_))
            ),
            "{property}: {:?}",
            r.property(wrong, property)
        );
    }
    // Two definitions where the property holds at most one refuse too.
    let two = named(&mut r, "Kinds::two");
    assert!(matches!(
        r.property(two, "calculationDefinition"),
        Err(PropertyError::InvalidValue(_))
    ));
    // A verification case's definitions subset its case definitions, so
    // where those are refused (a plain case definition beside the base
    // verification case, or two definitions) they are refused with them.
    for path in ["Kinds::loose", "Kinds::mixed"] {
        let e = named(&mut r, path);
        for property in ["caseDefinition", "verificationCaseDefinition"] {
            assert!(
                matches!(r.property(e, property), Err(PropertyError::InvalidValue(_))),
                "{path}.{property}: {:?}",
                r.property(e, property)
            );
        }
    }
    // An enumerated value's typing by its enumeration is not certified.
    let red = named(&mut r, "Kinds::Color::red");
    for property in ["enumerationDefinition", "type", "definition"] {
        assert!(r.property(red, property).is_err(), "{property}");
    }
    // Not answered below the closure level with the implied heritage.
    r.set_closure_policy(ClosurePolicy::Passthrough);
    let drive = named(&mut r, "Kinds::drive");
    assert_eq!(
        r.property(drive, "actionDefinition"),
        Err(PropertyError::Approximate)
    );
}

#[test]
fn a_behavioral_definition_lists_its_usages_of_each_kind() {
    let mut r = model_of(
        "kinds.sysml",
        BEHAVIORAL,
        ClosurePolicy::Closure {
            include_implied: true,
        },
    );
    // The actions of an action definition are its features that are
    // action usages, states and calculations among them, in feature order
    // with the inherited ones after its own.
    let drive = named(&mut r, "Kinds::Drive");
    let actions = read(&mut r, drive, "action");
    assert_eq!(
        own_names_in(&mut r, &actions, "Kinds::"),
        [
            "Kinds::Drive::accelerate",
            "Kinds::Drive::cruising",
            "Kinds::Drive::effort"
        ]
    );
    let features = read(&mut r, drive, "feature");
    let features = features.as_array().unwrap();
    let mut expected = Vec::new();
    for feature in features {
        let e = r.element_by_id(feature["@id"].as_str().unwrap()).unwrap();
        if is_a(&r, e, "ActionUsage") {
            expected.push(feature.clone());
        }
    }
    assert_eq!(actions, serde_json::Value::Array(expected));
    assert!(actions.as_array().unwrap().len() > 3, "inherited ones too");
    // The states of a state definition are its actions that are states.
    let mode = named(&mut r, "Kinds::Mode");
    let states = read(&mut r, mode, "state");
    assert_eq!(
        own_names_in(&mut r, &states, "Kinds::"),
        ["Kinds::Mode::idle"]
    );
    let actions = read(&mut r, mode, "action");
    assert_eq!(
        own_names_in(&mut r, &actions, "Kinds::"),
        ["Kinds::Mode::idle", "Kinds::Mode::warm"]
    );
    // The calculations of a calculation definition likewise.
    let outer = named(&mut r, "Kinds::Outer");
    let calculations = read(&mut r, outer, "calculation");
    assert_eq!(
        own_names_in(&mut r, &calculations, "Kinds::"),
        ["Kinds::Outer::inner"]
    );
    // Not declared on a definition of another kind.
    assert_eq!(r.property(drive, "state"), Err(PropertyError::NotDeclared));
}

#[test]
fn kernel_behaviors_flows_and_associations_answer_the_same_properties() {
    let mut r = model_of(
        "kernel.kerml",
        "package K {
            interaction Talk;
            class C { feature a; feature b; flow plain from a to b; flow spoken : Talk from a to b; step s; }
            behavior B { in x; step t; }
            assoc Pair { end feature p; end feature q; }
        }",
        ClosurePolicy::Closure {
            include_implied: true,
        },
    );
    // A flow's interactions redefine its types, its behaviors and its
    // associations: the base transfer, after any written one.
    let plain = named(&mut r, "K::C::plain");
    let spoken = named(&mut r, "K::C::spoken");
    let base = ids(&mut r, &["Transfers::FlowTransfer"]);
    let both = ids(&mut r, &["K::Talk", "Transfers::FlowTransfer"]);
    for property in ["interaction", "type", "behavior", "association"] {
        assert_eq!(read(&mut r, plain, property), base, "{property}");
        assert_eq!(read(&mut r, spoken, property), both, "{property}");
    }
    // A behavior's parameters and an association's ends.
    let behavior = named(&mut r, "K::B");
    assert_eq!(
        read(&mut r, behavior, "parameter"),
        ids(&mut r, &["K::B::x"])
    );
    let step = named(&mut r, "K::C::s");
    assert_eq!(read(&mut r, step, "parameter"), serde_json::json!([]));
    let pair = named(&mut r, "K::Pair");
    let ends = ids(&mut r, &["K::Pair::p", "K::Pair::q"]);
    assert_eq!(read(&mut r, pair, "associationEnd"), ends);
    assert_eq!(read(&mut r, pair, "endFeature"), ends);
}

const CASES: &str = "package Roles {
    private import ScalarValues::*;
    part def Wheel;
    part def Person;
    port def Fuel;
    concern def Worry { stakeholder who : Person; }
    requirement def Safe {
        subject car : Wheel;
        actor driver : Person;
        actor passenger : Person;
        stakeholder owner : Person;
        frame concern worry : Worry;
        require constraint { true }
    }
    requirement safe : Safe;
    requirement def Bare { subject car : Wheel; }
    case def Trial { subject s : Wheel; actor tester : Person; objective goal; }
    case trial : Trial;
    case def Later :> Trial { objective better; }
    analysis def Study { subject s : Wheel; return r : Real; 1.5 }
    analysis study : Study;
    analysis def Empty { subject s : Wheel; }
    calc def Twice { in v : Integer; return : Integer; v * 2 }
    connection def Mount { end part hub : Wheel; end part rim : Wheel; end part spare : Wheel; }
    interface def Socket { end port supply : Fuel; end port demand : ~Fuel; }
}";

#[test]
fn members_selected_by_their_membership_kind_answer_with_the_feature_memberships() {
    let mut r = model_of(
        "roles.sysml",
        CASES,
        ClosurePolicy::Closure {
            include_implied: true,
        },
    );
    // A requirement's actors, stakeholders and framed concerns are the
    // members its feature memberships of each kind own, in order, and a
    // usage has its definition's.
    for path in ["Roles::Safe", "Roles::safe"] {
        let e = named(&mut r, path);
        assert_eq!(
            read(&mut r, e, "actorParameter"),
            ids(&mut r, &["Roles::Safe::driver", "Roles::Safe::passenger"]),
            "{path}"
        );
        assert_eq!(
            read(&mut r, e, "stakeholderParameter"),
            ids(&mut r, &["Roles::Safe::owner"]),
            "{path}"
        );
    }
    let safe = named(&mut r, "Roles::Safe");
    assert_eq!(
        read(&mut r, safe, "framedConcern"),
        ids(&mut r, &["Roles::Safe::worry"])
    );
    // The framed concerns subset the required constraints, which are the
    // receiver's own, while the rule selects from every feature
    // membership: a concern the receiver inherits is refused, not listed
    // beside required constraints that leave it out.
    let usage = named(&mut r, "Roles::safe");
    assert_eq!(
        read(&mut r, usage, "requiredConstraint"),
        serde_json::json!([])
    );
    assert_eq!(
        r.property(usage, "framedConcern"),
        Err(PropertyError::Approximate)
    );
    for property in ["actorParameter", "stakeholderParameter", "framedConcern"] {
        assert_eq!(
            read(&mut r, safe, property),
            derived(&mut r, safe, property),
            "{property}"
        );
    }
    // None where none is declared.
    let bare = named(&mut r, "Roles::Bare");
    for property in ["actorParameter", "stakeholderParameter", "framedConcern"] {
        assert_eq!(read(&mut r, bare, property), serde_json::json!([]));
    }
    // A case's actors, and its objective: the first, so its own before
    // the one it inherits.
    for path in ["Roles::Trial", "Roles::trial"] {
        let e = named(&mut r, path);
        assert_eq!(
            read(&mut r, e, "actorParameter"),
            ids(&mut r, &["Roles::Trial::tester"]),
            "{path}"
        );
        let goal = named(&mut r, "Roles::Trial::goal");
        assert_eq!(read(&mut r, e, "objectiveRequirement"), id(&r, goal));
    }
    let later = named(&mut r, "Roles::Later");
    let better = named(&mut r, "Roles::Later::better");
    assert_eq!(read(&mut r, later, "objectiveRequirement"), id(&r, better));
    // An analysis case's result expression, inherited by a usage; null
    // where the case has none.
    let study = named(&mut r, "Roles::Study");
    let expression = read(&mut r, study, "resultExpression");
    let e = r
        .element_by_id(expression["@id"].as_str().unwrap())
        .unwrap();
    assert_eq!(r.element_type(e), "LiteralRational");
    assert_eq!(expression, derived(&mut r, study, "resultExpression"));
    // It subsets the owned features, so the one a usage inherits is
    // refused for the same reason.
    let usage = named(&mut r, "Roles::study");
    assert_eq!(
        r.property(usage, "resultExpression"),
        Err(PropertyError::Approximate)
    );
    let empty = named(&mut r, "Roles::Empty");
    assert_eq!(
        read(&mut r, empty, "resultExpression"),
        serde_json::Value::Null
    );
    // A function's expressions are its features that are expressions.
    let twice = named(&mut r, "Roles::Twice");
    let expressions = read(&mut r, twice, "expression");
    let features = read(&mut r, twice, "feature");
    let mut expected = Vec::new();
    for feature in features.as_array().unwrap() {
        let e = r.element_by_id(feature["@id"].as_str().unwrap()).unwrap();
        if is_a(&r, e, "Expression") {
            expected.push(feature.clone());
        }
    }
    assert!(!expected.is_empty());
    assert_eq!(expressions, serde_json::Value::Array(expected));
    // Not answered below the closure level with the implied heritage.
    r.set_closure_policy(ClosurePolicy::Passthrough);
    assert_eq!(
        r.property(safe, "actorParameter"),
        Err(PropertyError::Approximate)
    );
}

#[test]
fn an_associations_types_are_the_types_of_its_ends() {
    let mut r = model_of(
        "roles.sysml",
        CASES,
        ClosurePolicy::Closure {
            include_implied: true,
        },
    );
    // Every end's types in end order, repeats kept; the source is the
    // first and the targets the rest, each once.
    let mount = named(&mut r, "Roles::Mount");
    let wheel = named(&mut r, "Roles::Wheel");
    let wheel = id(&r, wheel);
    assert_eq!(
        read(&mut r, mount, "relatedType"),
        serde_json::json!([wheel, wheel, wheel])
    );
    assert_eq!(read(&mut r, mount, "sourceType"), wheel);
    assert_eq!(
        read(&mut r, mount, "targetType"),
        serde_json::json!([wheel])
    );
    for property in ["relatedType", "sourceType", "targetType"] {
        assert_eq!(
            read(&mut r, mount, property),
            derived(&mut r, mount, property),
            "{property}"
        );
    }
    // A conjugated end has the conjugated port definition.
    let socket = named(&mut r, "Roles::Socket");
    let related = read(&mut r, socket, "relatedType");
    let related = related.as_array().unwrap();
    assert_eq!(related.len(), 2);
    let fuel = named(&mut r, "Roles::Fuel");
    assert_eq!(related[0], id(&r, fuel));
    let conjugate = r
        .element_by_id(related[1]["@id"].as_str().unwrap())
        .unwrap();
    assert_eq!(r.element_type(conjugate), "ConjugatedPortDefinition");
    assert_eq!(read(&mut r, socket, "sourceType"), related[0]);
    assert_eq!(
        read(&mut r, socket, "targetType"),
        serde_json::json!([related[1]])
    );
}

const FLOWS_AND_VIEWS: &str = "package Reads {
    part def Person;
    port def Fuel { out attribute level; }
    part def Tank { port outlet : Fuel; }
    part def Engine { port inlet : ~Fuel; }
    part def Car {
        part tank : Tank;
        part engine : Engine;
        flow feed from tank.outlet.level to engine.inlet.level;
        message notice of Person;
    }
    rendering def Table;
    rendering table : Table;
    view def Sheet { render table; }
    view sheet : Sheet;
    view def Blank;
    view def Later :> Sheet;
    concern def Worry { stakeholder who : Person; stakeholder also : Person; }
    concern def Doubt { stakeholder asker : Person; }
    viewpoint def Angle {
        frame concern worry : Worry;
        frame concern doubt : Doubt;
        frame concern another : Worry;
    }
    viewpoint angle : Angle;
    viewpoint def Idle;
}";

/// A flow's `sourceOutputFeature` and `targetInputFeature`, a view's
/// `viewRendering` and a viewpoint's `viewpointStakeholder` are read from
/// lists the checked reader already certifies, and agree with the
/// compatibility reader.
#[test]
fn flow_end_features_a_views_rendering_and_a_viewpoints_stakeholders_answer() {
    let mut r = model_of(
        "reads.sysml",
        FLOWS_AND_VIEWS,
        ClosurePolicy::Closure {
            include_implied: true,
        },
    );
    // The first owned feature of the flow's first and of its second end.
    let feed = named(&mut r, "Reads::Car::feed");
    for property in ["sourceOutputFeature", "targetInputFeature"] {
        let value = read(&mut r, feed, property);
        assert!(value.is_object(), "{property}: {value}");
        assert_eq!(value, derived(&mut r, feed, property), "{property}");
    }
    assert_ne!(
        read(&mut r, feed, "sourceOutputFeature"),
        read(&mut r, feed, "targetInputFeature")
    );
    // A message has no ends, so neither.
    let notice = named(&mut r, "Reads::Car::notice");
    for property in ["sourceOutputFeature", "targetInputFeature"] {
        assert_eq!(read(&mut r, notice, property), serde_json::Value::Null);
    }

    // The rendering a view's first rendering membership references, on the
    // definition, on a usage and a definition that inherit it, and none
    // where none is declared.
    let table = named(&mut r, "Reads::table");
    let table = id(&r, table);
    for path in ["Reads::Sheet", "Reads::sheet", "Reads::Later"] {
        let view = named(&mut r, path);
        assert_eq!(read(&mut r, view, "viewRendering"), table, "{path}");
        assert_eq!(
            read(&mut r, view, "viewRendering"),
            derived(&mut r, view, "viewRendering"),
            "{path}"
        );
    }
    let blank = named(&mut r, "Reads::Blank");
    assert_eq!(
        read(&mut r, blank, "viewRendering"),
        serde_json::Value::Null
    );

    // The stakeholders of every framed concern, in order.
    let angle = named(&mut r, "Reads::Angle");
    assert_eq!(
        read(&mut r, angle, "viewpointStakeholder"),
        ids(
            &mut r,
            &[
                "Reads::Worry::who",
                "Reads::Worry::also",
                "Reads::Doubt::asker"
            ]
        )
    );
    let idle = named(&mut r, "Reads::Idle");
    assert_eq!(
        read(&mut r, idle, "viewpointStakeholder"),
        serde_json::json!([])
    );
    // A viewpoint that only inherits its framed concerns has them refused,
    // and its stakeholders with them.
    let usage = named(&mut r, "Reads::angle");
    assert_eq!(
        r.property(usage, "framedConcern"),
        Err(PropertyError::Approximate)
    );
    assert_eq!(
        r.property(usage, "viewpointStakeholder"),
        Err(PropertyError::Approximate)
    );
}
