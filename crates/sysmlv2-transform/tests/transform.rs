//! Transformation engine: splice minimality (bytes outside the edit
//! are untouched — notes and formatting survive), inverse-edit identity,
//! semantic-identity rejection, and every EditBuilder operation. The
//! corpus gate drives engine renames A→B→A over the non-library corpus
//! and requires byte identity.

use std::path::PathBuf;
use sysmlv2_transform::{Session, TransformError};

const DEMO: &str = "package Defs {
    // the wheel family
    part def Wheel;
    part def SpareWheel :> Wheel; // note kept
}
package Rig {
    private import Defs::Wheel;
    part def Vehicle {
        part front : Wheel;
        part spare : Defs::SpareWheel;
        attribute count = 2;
    }
    part v : Vehicle;
}
";

fn session(src: &str) -> Session {
    Session::from_sources(vec![("t.sysml".into(), src.into())]).expect("parses")
}

fn text(s: &Session) -> String {
    s.units().next().unwrap().2.to_string()
}

#[test]
fn rename_is_splice_minimal_and_note_preserving() {
    let mut s = session(DEMO);
    let e = s.resolved().resolve_qualified("Defs::Wheel").unwrap();
    let mut edit = s.edit();
    edit.rename(e, "RoadWheel");
    edit.commit().expect("commit");

    // Byte-exact expectation: only the four `Wheel` spellings changed —
    // both notes, all blank structure, every other byte identical.
    assert_eq!(
        text(&s),
        "package Defs {
    // the wheel family
    part def RoadWheel;
    part def SpareWheel :> RoadWheel; // note kept
}
package Rig {
    private import Defs::RoadWheel;
    part def Vehicle {
        part front : RoadWheel;
        part spare : Defs::SpareWheel;
        attribute count = 2;
    }
    part v : Vehicle;
}
"
    );
    // The renamed model still resolves cleanly and can be queried.
    assert_eq!(s.resolved().unresolved_count(), 0);
    assert!(s.resolved().resolve_qualified("Defs::RoadWheel").is_some());
}

#[test]
fn inverse_rename_is_byte_identical() {
    let mut s = session(DEMO);
    let e = s.resolved().resolve_qualified("Defs::Wheel").unwrap();
    let mut edit = s.edit();
    edit.rename(e, "Zz9Tmp");
    edit.commit().expect("forward");
    let e = s.resolved().resolve_qualified("Defs::Zz9Tmp").unwrap();
    let mut edit = s.edit();
    edit.rename(e, "Wheel");
    edit.commit().expect("back");
    assert_eq!(text(&s), DEMO);
}

#[test]
fn rename_to_restricted_name_quotes() {
    let mut s = session(DEMO);
    let e = s.resolved().resolve_qualified("Defs::Wheel").unwrap();
    let mut edit = s.edit();
    edit.rename(e, "in");
    edit.commit().expect("commit");
    assert!(text(&s).contains("part def 'in';"), "{}", text(&s));
    assert!(text(&s).contains("part front : 'in';"), "{}", text(&s));
    // And back, from the quoted spelling.
    let e = s.resolved().resolve_qualified("Defs::'in'").unwrap();
    let mut edit = s.edit();
    edit.rename(e, "Wheel");
    edit.commit().expect("back");
    assert_eq!(text(&s), DEMO);
}

#[test]
fn rename_leaves_alias_spellings_alone() {
    let src = "package P {
    part def Wheel;
    alias W for Wheel;
    part a : Wheel;
    part b : W;
}
";
    let mut s = session(src);
    let e = s.resolved().resolve_qualified("P::Wheel").unwrap();
    let mut edit = s.edit();
    edit.rename(e, "RoadWheel");
    edit.commit().expect("commit");
    let out = text(&s);
    // The alias declaration retargets (it spells `Wheel`), the
    // alias-written use does not.
    assert!(out.contains("alias W for RoadWheel;"), "{out}");
    assert!(out.contains("part b : W;"), "{out}");
    assert!(out.contains("part a : RoadWheel;"), "{out}");
}

#[test]
fn rename_rejects_shadow_capture() {
    let src = "package P {
    part def T;
    package Q {
        part def U;
        part x : T;
    }
}
";
    let mut s = session(src);
    let e = s.resolved().resolve_qualified("P::Q::U").unwrap();
    let mut edit = s.edit();
    edit.rename(e, "T");
    let err = edit.commit().expect_err("must reject capture");
    assert!(
        matches!(err, TransformError::SemanticIdentity { .. }),
        "{err}"
    );
    // Rolled back: source and model unchanged.
    assert_eq!(text(&s), src);
    assert!(s.resolved().resolve_qualified("P::Q::U").is_some());
}

#[test]
fn set_feature_value_replaces_and_adds() {
    let src = "package P {
    part def V {
        attribute mass = 10; // keep me
        attribute empty;
    }
}
";
    let mut s = session(src);
    let mass = s.resolved().resolve_qualified("P::V::mass").unwrap();
    let empty = s.resolved().resolve_qualified("P::V::empty").unwrap();
    let mut edit = s.edit();
    edit.set_feature_value(mass, "20 + 1");
    edit.set_feature_value(empty, "3");
    edit.commit().expect("commit");
    let out = text(&s);
    assert!(out.contains("attribute mass = 20 + 1; // keep me"), "{out}");
    assert!(out.contains("attribute empty = 3;"), "{out}");
    let mass = s.resolved().resolve_qualified("P::V::mass").unwrap();
    assert_eq!(s.resolved().evaluate(mass).unwrap().to_string(), "21");

    // A malformed expression is rejected at plan time.
    let mut edit = s.edit();
    edit.set_feature_value(mass, "1 +");
    assert!(matches!(
        edit.commit(),
        Err(TransformError::InvalidExpression { .. })
    ));
}

#[test]
fn set_feature_value_adds_to_typed_declaration() {
    // The typing reference is the last token before the `;`, exactly
    // where the ` = expr` splice inserts — its span must not stretch
    // over the inserted text in the identity check.
    let src = "package P {
    attribute def A;
    part def V {
        attribute watts : A;
        attribute rated : A = 5;
        attribute empty;
    }
}
";
    let mut s = session(src);
    let watts = s.resolved().resolve_qualified("P::V::watts").unwrap();
    let rated = s.resolved().resolve_qualified("P::V::rated").unwrap();
    let empty = s.resolved().resolve_qualified("P::V::empty").unwrap();
    let mut edit = s.edit();
    edit.set_feature_value(watts, "60"); // add to a typed value-less feature
    edit.set_feature_value(rated, "7"); // replace on a typed feature
    edit.set_feature_value(empty, "3"); // add to an untyped feature
    edit.commit().expect("commit");
    let out = text(&s);
    assert!(out.contains("attribute watts : A = 60;"), "{out}");
    assert!(out.contains("attribute rated : A = 7;"), "{out}");
    assert!(out.contains("attribute empty = 3;"), "{out}");
    // The typing survived: watts still resolves and stays typed by A.
    let watts = s.resolved().resolve_qualified("P::V::watts").unwrap();
    let a = s.resolved().resolve_qualified("P::A").unwrap();
    assert!(s.resolved().typings(watts).contains(&a));
    assert_eq!(s.resolved().evaluate(watts).unwrap().to_string(), "60");
}

#[test]
fn check_dry_runs_the_full_pipeline_without_committing() {
    let src = "package P {
    part def T;
    part def Q {
        part def U;
        part u : U;
    }
}
";
    let mut s = session(src);

    // A batch that would commit: check reports the exact splices and
    // findings, but the session is untouched.
    let q = s.resolved().resolve_qualified("P::Q").unwrap();
    let mut edit = s.edit();
    edit.insert_member(q, "part t2 : T;");
    let report = edit.check().expect("would commit");
    assert!(!report.splices.is_empty());
    assert_eq!(text(&s), src);
    assert!(s.resolved().resolve_qualified("P::Q::t2").is_none());

    // Element handles minted before the check stay valid (no rebuild).
    assert!(s.resolved().member_extent(q).is_some());

    // The same batch really commits afterwards, producing what check
    // predicted.
    let mut edit = s.edit();
    edit.insert_member(q, "part t2 : T;");
    let committed = edit.commit().expect("commit");
    assert_eq!(committed.splices.len(), report.splices.len());
    assert_eq!(committed.splices[0].text, report.splices[0].text);
    assert!(s.resolved().resolve_qualified("P::Q::t2").is_some());

    // A batch that would refuse: check returns the exact refusal —
    // renaming U to T would capture `u : U`'s reference — session
    // untouched.
    let u = s.resolved().resolve_qualified("P::Q::U").unwrap();
    let before = text(&s);
    let mut edit = s.edit();
    edit.rename(u, "T");
    let err = edit.check().expect_err("would refuse");
    assert!(
        matches!(err, TransformError::SemanticIdentity { .. }),
        "{err}"
    );
    assert_eq!(text(&s), before);
    assert!(s.resolved().resolve_qualified("P::Q::U").is_some());
}

#[test]
fn set_feature_type_adds_after_a_redefined_chain() {
    // `:>> chassis.mass` names its target as a chain, which no written
    // specialization span covers: the type goes after the chain's last
    // link, not after a chain inside the value.
    let src = "package P {
    attribute def Mass;
    part def Chassis { attribute mass : Mass; attribute twin : Mass; }
    part def Crawler { part chassis : Chassis; }
    part med : Crawler {
        attribute :>> chassis.mass = chassis.twin;
        attribute :>> chassis.twin;
    }
}
";
    let mut s = session(src);
    let med = s.resolved().resolve_qualified("P::med").unwrap();
    let rows = s.resolved().owned_members(med);
    let mut edit = s.edit();
    edit.set_feature_type(rows[0], "Mass");
    edit.set_feature_type(rows[1], "Mass");
    edit.commit().expect("commit");
    let out = text(&s);
    assert!(
        out.contains("attribute :>> chassis.mass : Mass = chassis.twin;"),
        "{out}"
    );
    assert!(out.contains("attribute :>> chassis.twin : Mass;"), "{out}");
}

#[test]
fn set_feature_type_replaces_and_adds_in_place() {
    let src = "package P {
    attribute def A;
    attribute def B;
    part def V {
        attribute x : A = 3; // keep me
        attribute y : A {
            doc /* keep this body */
        }
        attribute bare;
        attribute empty = 5;
    }
    part def W :> V {
        attribute :>> empty = 7;
    }
}
";
    let mut s = session(src);
    let r = s.resolved();
    let x = r.resolve_qualified("P::V::x").unwrap();
    let y = r.resolve_qualified("P::V::y").unwrap();
    let bare = r.resolve_qualified("P::V::bare").unwrap();
    let empty = r.resolve_qualified("P::V::empty").unwrap();
    let redef = r.resolve_qualified("P::W::empty").unwrap();
    let mut edit = s.edit();
    edit.set_feature_type(x, "B"); // change in place
    edit.set_feature_type(y, "B"); // body preserved
    edit.set_feature_type(bare, "A"); // add where none exists
    edit.set_feature_type(empty, "B"); // add before an existing value
    edit.set_feature_type(redef, "A"); // unnamed redefining feature
    edit.commit().expect("commit");
    let out = text(&s);
    assert!(out.contains("attribute x : B = 3; // keep me"), "{out}");
    assert!(
        out.contains("attribute y : B {\n            doc /* keep this body */\n        }"),
        "{out}"
    );
    assert!(out.contains("attribute bare : A;"), "{out}");
    assert!(out.contains("attribute empty : B = 5;"), "{out}");
    assert!(out.contains("attribute :>> empty : A = 7;"), "{out}");
    // Declaration order untouched; typings resolve to the new targets.
    let a = s.resolved().resolve_qualified("P::A").unwrap();
    let b = s.resolved().resolve_qualified("P::B").unwrap();
    let x = s.resolved().resolve_qualified("P::V::x").unwrap();
    let bare = s.resolved().resolve_qualified("P::V::bare").unwrap();
    assert!(s.resolved().typings(x).contains(&b));
    assert!(s.resolved().typings(bare).contains(&a));

    // A dangling spelling commits with a finding, like inserted text.
    let empty = s.resolved().resolve_qualified("P::V::empty").unwrap();
    let mut edit = s.edit();
    edit.set_feature_type(empty, "Nowhere");
    let report = edit.commit().expect("commit");
    assert!(
        report.findings.iter().any(|f| f.contains("unresolved")),
        "{:?}",
        report.findings
    );

    // A malformed spelling is rejected at plan time.
    let x = s.resolved().resolve_qualified("P::V::x").unwrap();
    let mut edit = s.edit();
    edit.set_feature_type(x, "not a type;");
    assert!(matches!(
        edit.commit(),
        Err(TransformError::InvalidType { .. })
    ));
}

#[test]
fn insert_member_braced_semicolon_and_top_level() {
    let src = "package P {
    part def V {
        part a;
    }
    part def W;
}
";
    let mut s = session(src);
    let v = s.resolved().resolve_qualified("P::V").unwrap();
    let w = s.resolved().resolve_qualified("P::W").unwrap();
    let mut edit = s.edit();
    edit.insert_member(v, "part b;");
    edit.insert_member(w, "part c;");
    edit.insert_top_level("t.sysml", "package Q {\n    part def X;\n}");
    edit.commit().expect("commit");
    assert_eq!(
        text(&s),
        "package P {
    part def V {
        part a;
        part b;
    }
    part def W {
        part c;
    }
}
package Q {
    part def X;
}
"
    );
    assert!(s.resolved().resolve_qualified("P::V::b").is_some());
    assert!(s.resolved().resolve_qualified("P::W::c").is_some());
    assert!(s.resolved().resolve_qualified("Q::X").is_some());

    // Invalid member text is rejected at plan time.
    let v = s.resolved().resolve_qualified("P::V").unwrap();
    let mut edit = s.edit();
    edit.insert_member(v, "part ;;;");
    assert!(matches!(
        edit.commit(),
        Err(TransformError::InvalidMember { .. })
    ));
}

#[test]
fn remove_cleans_the_line_and_guards_references() {
    let mut s = session(DEMO);
    // `front : Wheel` is referenced by nothing — removable.
    let front = s
        .resolved()
        .resolve_qualified("Rig::Vehicle::front")
        .unwrap();
    let mut edit = s.edit();
    edit.remove(front);
    edit.commit().expect("commit");
    let out = text(&s);
    assert!(!out.contains("front"), "{out}");
    assert!(
        out.contains("        part spare : Defs::SpareWheel;"),
        "{out}"
    );
    // No stray blank line where the member was.
    assert!(!out.contains("{\n\n"), "{out}");

    // `Wheel` is referenced from outside — removal must fail, listing
    // the stranded sites, and roll back.
    let before = text(&s);
    let wheel = s.resolved().resolve_qualified("Defs::Wheel").unwrap();
    let mut edit = s.edit();
    edit.remove(wheel);
    match edit.commit() {
        Err(TransformError::RemovalBreaksReferences { sites, .. }) => {
            assert!(!sites.is_empty());
        }
        other => panic!("expected RemovalBreaksReferences, got {other:?}"),
    }
    assert_eq!(text(&s), before);
}

#[test]
fn remove_subtree_with_internal_references_is_fine() {
    let src = "package P {
    part def V {
        part a;
        part b :> a;
    }
    part def W;
}
";
    let mut s = session(src);
    // `a` is referenced only from inside V — removing all of V is legal.
    let v = s.resolved().resolve_qualified("P::V").unwrap();
    let mut edit = s.edit();
    edit.remove(v);
    edit.commit().expect("commit");
    assert_eq!(text(&s), "package P {\n    part def W;\n}\n");
}

#[test]
fn refused_remove_rolls_back_to_the_previous_commit() {
    // Two-commit sequence: a successful insert, then a remove that
    // passes planning (nothing references the removed member) but
    // trips commit-time semantic identity — the filtered import's
    // visibility hinges on the removed metadata member, so an
    // untouched typing site stops resolving. The refusal must leave
    // the session exactly at the post-insert state, and the session
    // must stay usable for further edits.
    let src = "package Lib {
    metadata def Marked;
    part def E1 {
        metadata m : Marked;
    }
    part def E2;
}
package P {
    private import Lib::*[@Marked];
    part def Holder;
    part e : E1;
}
";
    let mut s = session(src);

    // Commit 1: insert a member (grows Holder's `;` into a body).
    let holder = s.resolved().resolve_qualified("P::Holder").unwrap();
    let mut edit = s.edit();
    edit.insert_member(holder, "attribute X : Real;");
    edit.commit().expect("insert commits");
    let after_insert = text(&s);
    assert!(
        after_insert.contains("attribute X : Real;"),
        "{after_insert}"
    );

    // Commit 2 (refused): removing the metadata member hides E1 from
    // the filtered import — `part e : E1` no longer resolves.
    let meta = s.resolved().resolve_qualified("Lib::E1::m").unwrap();
    let mut edit = s.edit();
    edit.remove(meta);
    match edit.commit() {
        Err(TransformError::SemanticIdentity { broken }) => {
            assert!(!broken.is_empty());
        }
        other => panic!("expected SemanticIdentity refusal, got {other:?}"),
    }

    // The refusal rolls back to the post-insert state — the earlier
    // commit survives byte for byte.
    assert_eq!(text(&s), after_insert);

    // And the session still takes edits.
    let e2 = s.resolved().resolve_qualified("Lib::E2").unwrap();
    let mut edit = s.edit();
    edit.remove(e2);
    edit.commit().expect("post-refusal commit");
    let out = text(&s);
    assert!(!out.contains("part def E2"), "{out}");
    assert!(out.contains("attribute X : Real;"), "{out}");
}

#[test]
fn retarget_respells_one_site() {
    let mut s = session(DEMO);
    let front = s
        .resolved()
        .resolve_qualified("Rig::Vehicle::front")
        .unwrap();
    let spare_def = s.resolved().resolve_qualified("Defs::SpareWheel").unwrap();
    let wheel = s.resolved().resolve_qualified("Defs::Wheel").unwrap();
    let site = s
        .resolved()
        .references_to(wheel)
        .into_iter()
        .find(|site| site.kind == "type")
        .expect("front's typing site");
    let mut edit = s.edit();
    edit.retarget(site, spare_def);
    edit.commit().expect("commit");
    let out = text(&s);
    assert!(out.contains("part front : Defs::SpareWheel;"), "{out}");
    let front_ty = s.resolved().typings(front);
    assert_eq!(front_ty, vec![spare_def]);
}

/// A target whose name is a reserved word is spelled quoted and still
/// verified as the element the reference reaches.
#[test]
fn retarget_reaches_a_target_with_a_quoted_leaf() {
    let mut s = session(
        "package Q {
    part def A;
    part def 'typed';
    part def 'part';
    part def 'a::b';
    part def 'a\\'::b';
    part x : A;
}
",
    );
    let x = s.resolved().resolve_qualified("Q::x").unwrap();
    for (name, written) in [
        ("Q::typed", "Q::'typed'"),
        ("Q::part", "Q::'part'"),
        ("Q::'a::b'", "Q::'a::b'"),
        ("Q::'a\\'::b'", "Q::'a\\'::b'"),
    ] {
        let target = s.resolved().resolve_qualified(name).unwrap();
        let current = s.resolved().typings(x)[0];
        let site = s
            .resolved()
            .references_to(current)
            .into_iter()
            .find(|site| site.kind == "type")
            .expect("x's typing site");
        let mut edit = s.edit();
        edit.retarget(site, target);
        edit.commit().expect("commit");
        let out = text(&s);
        assert!(out.contains(&format!("part x : {written};")), "{out}");
        assert_eq!(s.resolved().typings(x), vec![target]);
    }
}

#[test]
fn id_map_tracks_renamed_paths() {
    let mut s = session(DEMO);
    let e = s.resolved().resolve_qualified("Rig::Vehicle").unwrap();
    let old_id = s.resolved().element_id(e);
    let mut edit = s.edit();
    edit.rename(e, "Car");
    let report = edit.commit().expect("commit");
    let renamed = s.resolved().resolve_qualified("Rig::Car").unwrap();
    let new_id = s.resolved().element_id(renamed);
    assert_ne!(old_id, new_id);
    assert!(
        report.id_map.contains(&(old_id, new_id)),
        "{:?}",
        report.id_map
    );
    // Untouched elements keep their ids and stay out of the map.
    let wheel = s.resolved().resolve_qualified("Defs::Wheel").unwrap();
    let wheel_id = s.resolved().element_id(wheel);
    assert!(report.id_map.iter().all(|&(old, _)| old != wheel_id));
}

#[test]
fn batch_edits_compose() {
    let mut s = session(DEMO);
    let wheel = s.resolved().resolve_qualified("Defs::Wheel").unwrap();
    let count = s
        .resolved()
        .resolve_qualified("Rig::Vehicle::count")
        .unwrap();
    let vehicle = s.resolved().resolve_qualified("Rig::Vehicle").unwrap();
    let mut edit = s.edit();
    edit.rename(wheel, "RoadWheel");
    edit.set_feature_value(count, "4");
    edit.insert_member(vehicle, "part rear : RoadWheel;");
    edit.commit().expect("commit");
    let out = text(&s);
    assert!(out.contains("part front : RoadWheel;"), "{out}");
    assert!(out.contains("attribute count = 4;"), "{out}");
    assert!(out.contains("part rear : RoadWheel;"), "{out}");
    assert_eq!(s.resolved().unresolved_count(), 0);
}

/// One batch may rename an element AND things inside it — the
/// verification expectations for the inner renames' rewritten
/// references must follow the ancestor's rename instead of refusing
/// on the shifted qualified name.
#[test]
fn batch_renames_element_and_its_parameters() {
    let src = "package P {
    calc def old_calc {
        in mu_x;
        in r_y;
        return z = mu_x * 2 + (r_y + mu_x);
    }
}
";
    let mut s = session(src);
    let def = s.resolved().resolve_qualified("P::old_calc").unwrap();
    let mu = s.resolved().resolve_qualified("P::old_calc::mu_x").unwrap();
    let r = s.resolved().resolve_qualified("P::old_calc::r_y").unwrap();
    let mut edit = s.edit();
    edit.rename(def, "NewCalc");
    edit.rename(mu, "muX");
    edit.rename(r, "rY");
    edit.commit().expect("legal batch must commit");
    let out = text(&s);
    assert!(out.contains("calc def NewCalc {"), "{out}");
    assert!(out.contains("in muX;"), "{out}");
    assert!(out.contains("return z = muX * 2 + (rY + muX);"), "{out}");
    assert_eq!(s.resolved().unresolved_count(), 0);
    assert!(s.resolved().resolve_qualified("P::NewCalc::muX").is_some());
}

/// Deeper chains map recursively: every ancestor level renamed in the
/// same batch, referenced through a fully qualified spelling.
#[test]
fn batch_renames_nested_chain() {
    let src = "package old_pkg {
    part def old_def {
        part def old_leaf;
    }
}
package Q {
    part y : old_pkg::old_def::old_leaf;
}
";
    let mut s = session(src);
    let p = s.resolved().resolve_qualified("old_pkg").unwrap();
    let d = s.resolved().resolve_qualified("old_pkg::old_def").unwrap();
    let l = s
        .resolved()
        .resolve_qualified("old_pkg::old_def::old_leaf")
        .unwrap();
    let mut edit = s.edit();
    edit.rename(p, "NewPkg");
    edit.rename(d, "NewDef");
    edit.rename(l, "NewLeaf");
    edit.commit().expect("legal batch must commit");
    let out = text(&s);
    assert!(out.contains("part y : NewPkg::NewDef::NewLeaf;"), "{out}");
    assert_eq!(s.resolved().unresolved_count(), 0);
}

/// A batch may chain names (A→B while B→C): the expectation for A's
/// rewritten references spells the final segment `B`, which must NOT
/// be re-mapped through B's own rename.
#[test]
fn batch_chain_renames_do_not_cross_map() {
    let src = "package P {
    part def A;
    part def B;
    part a : A;
    part b : B;
}
";
    let mut s = session(src);
    let a = s.resolved().resolve_qualified("P::A").unwrap();
    let b = s.resolved().resolve_qualified("P::B").unwrap();
    let mut edit = s.edit();
    edit.rename(a, "B");
    edit.rename(b, "C");
    edit.commit().expect("legal batch must commit");
    let out = text(&s);
    assert!(out.contains("part def B;"), "{out}");
    assert!(out.contains("part def C;"), "{out}");
    assert!(out.contains("part a : B;"), "{out}");
    assert!(out.contains("part b : C;"), "{out}");
    assert_eq!(s.resolved().unresolved_count(), 0);
}

/// The same batch shape over the external-validation submodule: a
/// calculation definition renamed to the definition convention AND its
/// parameters to the usage convention, in one commit (skips when the
/// submodule is not initialized).
#[test]
fn external_model_batch_renames_calc_def_and_parameters() {
    let Some(files) = sysmlv2_testkit::apollo_files() else {
        eprintln!("skipping: apollo-11-sysml-v2 submodule not initialized");
        return;
    };
    let sources: Vec<(String, String)> = files
        .iter()
        .map(|f| {
            (
                f.file_name().unwrap().to_string_lossy().into_owned(),
                std::fs::read_to_string(f).unwrap(),
            )
        })
        .collect();
    let mut s = Session::from_sources(sources).expect("parses");
    let qn = |s: &mut Session, q: &str| s.resolved().resolve_qualified(q);
    let def = qn(&mut s, "CalculationsPackage::calculateTliDeltaV").unwrap();
    let mu = qn(&mut s, "CalculationsPackage::calculateTliDeltaV::mu_Earth").unwrap();
    let rl = qn(&mut s, "CalculationsPackage::calculateTliDeltaV::r_leo").unwrap();
    let ra = qn(
        &mut s,
        "CalculationsPackage::calculateTliDeltaV::r_apoapsis",
    )
    .unwrap();
    let mut edit = s.edit();
    edit.rename(def, "CalculateTliDeltaV");
    edit.rename(mu, "muEarth");
    edit.rename(rl, "rLeo");
    edit.rename(ra, "rApoapsis");
    edit.commit().expect("legal batch must commit");
    let calc_unit = s
        .units()
        .find(|(_, name, _)| name.ends_with("CalculationsPackage.sysml"))
        .map(|(_, _, text)| text.to_string())
        .unwrap();
    assert!(
        calc_unit.contains("calc def CalculateTliDeltaV {"),
        "{calc_unit}"
    );
    assert!(
        calc_unit.contains(
            "return deltaV :> ISQ::speed = (muEarth * (2/rLeo - 2/(rLeo + rApoapsis)))^(1/2) - (muEarth / rLeo)^(1/2);"
        ),
        "{calc_unit}"
    );
}

#[test]
fn open_from_disk() {
    let dir = std::env::temp_dir().join(format!("sysmlv2-transform-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("m.sysml");
    std::fs::write(&path, "package P { part def V; part v : V; }").unwrap();
    let mut s = Session::open(&[PathBuf::from(&path)]).expect("opens");
    let v = s.resolved().resolve_qualified("P::V").unwrap();
    let mut edit = s.edit();
    edit.rename(v, "W");
    edit.commit().expect("commit");
    assert!(s.units().next().unwrap().2.contains("part v : W;"));
    std::fs::remove_dir_all(&dir).ok();
}

/// Corpus gate: engine-driven inverse rename (A→B→A) over every
/// non-library corpus file must be byte-identical. The engine may
/// legitimately *refuse* a rename (semantic identity — e.g. shadow
/// capture); refusals roll back and are skipped, everything else must
/// round-trip exactly.
#[test]
fn corpus_inverse_rename_gate() {
    let files = sysmlv2_testkit::user_files();
    assert!(files.len() > 100, "expected the corpus checkout");
    let mut successes = 0usize;
    let mut refusals = 0usize;
    for path in files {
        let original = std::fs::read_to_string(&path).unwrap();
        let name = path.display().to_string();
        let Ok(mut s) = Session::from_sources(vec![(name.clone(), original.clone())]) else {
            continue; // files that don't parse are out of scope
        };

        // Most-referenced element with a declaration: the hardest case.
        let sites = s.resolved().reference_sites().to_vec();
        let mut counts: std::collections::HashMap<_, usize> = std::collections::HashMap::new();
        for site in &sites {
            *counts.entry(site.target).or_default() += 1;
        }
        let mut ranked: Vec<_> = counts.into_iter().collect();
        ranked.sort_by_key(|&(e, n)| (std::cmp::Reverse(n), e));
        let candidate = ranked.iter().map(|&(e, _)| e).find(|&e| {
            s.resolved().declaration_site(e).is_some() && s.resolved().element_name(e).is_some()
        });
        let Some(e) = candidate else { continue };
        let old_name = s.resolved().element_name(e).unwrap().to_string();
        let old_qn = s.resolved().element_qualified_name(e);
        let Some(old_qn) = old_qn else { continue };
        let new_qn = match old_qn.rfind("::") {
            Some(i) => format!("{}Zz9InverseGate", &old_qn[..i + 2]),
            None => "Zz9InverseGate".to_string(),
        };

        let mut edit = s.edit();
        edit.rename(e, "Zz9InverseGate");
        match edit.commit() {
            Ok(_) => {}
            Err(TransformError::SemanticIdentity { .. }) => {
                assert_eq!(text(&s), original, "refusal must roll back [{name}]");
                refusals += 1;
                continue;
            }
            Err(other) => panic!("forward rename failed [{name}]: {other}"),
        }
        let renamed = s.resolved().resolve_qualified(&new_qn).unwrap_or_else(|| {
            panic!(
                "renamed element resolves [{name}]: {old_qn} -> {new_qn} ({})",
                s.resolved().element_type(e)
            )
        });
        let mut edit = s.edit();
        edit.rename(renamed, &old_name);
        edit.commit()
            .unwrap_or_else(|e| panic!("inverse rename failed [{name}]: {e}"));
        assert_eq!(
            text(&s),
            original,
            "inverse rename must be byte-identical [{name}]"
        );
        successes += 1;
    }
    eprintln!("corpus inverse-rename: {successes} round-tripped, {refusals} refused");
    assert!(
        successes >= 80,
        "gate went vacuous: only {successes} inverse renames succeeded"
    );
}

// ---------------------------------------------------------------------------
// check_sources: the CLI `check` pipeline as a library call
// ---------------------------------------------------------------------------

#[test]
fn check_sources_reports_parse_errors_with_positions() {
    let findings = sysmlv2_transform::check_sources(
        &[(
            "bad.sysml".into(),
            "package Bad {\n  part p : ;\n}\n".into(),
        )],
        None,
    )
    .expect("check runs");
    assert!(!findings.is_empty(), "expected parse findings");
    let f = &findings[0];
    assert_eq!(f.severity, sysmlv2_transform::Severity::Error);
    assert_eq!(f.stage, sysmlv2_transform::CheckStage::Parse);
    assert_eq!(f.unit, "bad.sysml");
    assert_eq!(f.line, 2, "position should point at the broken typing");
    assert!(f.col > 0);
}

#[test]
fn check_sources_stages_context_referential_and_semantic_findings() {
    let lib = sysmlv2_testkit::library_dir();
    let findings = sysmlv2_transform::check_sources(
        &[(
            "staged.sysml".into(),
            "package Staged {\n  import ScalarValues::*;\n  part p : Missing;\n  attribute def V;\n  individual def I :> V;\n}\n".into(),
        )],
        Some(&lib),
    )
    .expect("check runs");
    let stage_of = |needle: &str| {
        findings
            .iter()
            .find(|f| f.message.contains(needle))
            .unwrap_or_else(|| panic!("no finding containing {needle:?}: {findings:?}"))
            .stage
    };
    assert_eq!(
        stage_of("explicit visibility"),
        sysmlv2_transform::CheckStage::Context
    );
    assert_eq!(
        stage_of("unresolved reference"),
        sysmlv2_transform::CheckStage::Referential
    );
    assert_eq!(
        stage_of("cannot specialize a data type"),
        sysmlv2_transform::CheckStage::Semantic
    );
    assert!(
        findings
            .iter()
            .all(|f| f.stage != sysmlv2_transform::CheckStage::Parse),
        "nothing failed to parse: {findings:?}"
    );
}

#[test]
fn check_sources_is_quiet_on_clean_sources_without_library() {
    let findings = sysmlv2_transform::check_sources(
        &[(
            "ok.sysml".into(),
            "package Ok { part def A; part a : A; }\n".into(),
        )],
        None,
    )
    .expect("check runs");
    assert!(findings.is_empty(), "unexpected findings: {findings:?}");
}

#[test]
fn check_sources_reports_unresolved_references_with_library() {
    let lib = sysmlv2_testkit::library_dir();
    let findings = sysmlv2_transform::check_sources(
        &[(
            "dangling.sysml".into(),
            "package Dangling {\n  part p : DoesNotExist;\n}\n".into(),
        )],
        Some(&lib),
    )
    .expect("check runs");
    let unresolved: Vec<_> = findings
        .iter()
        .filter(|f| f.message.contains("unresolved reference"))
        .collect();
    assert_eq!(unresolved.len(), 1, "findings: {findings:?}");
    let f = unresolved[0];
    assert_eq!(f.severity, sysmlv2_transform::Severity::Warning);
    assert_eq!((f.line, f.unit.as_str()), (2, "dangling.sysml"));
}

#[test]
fn check_sources_accepts_library_typed_sources() {
    let lib = sysmlv2_testkit::library_dir();
    let findings = sysmlv2_transform::check_sources(
        &[(
            "typed.sysml".into(),
            "package Typed {\n  attribute mass : ScalarValues::Real;\n}\n".into(),
        )],
        Some(&lib),
    )
    .expect("check runs");
    assert!(findings.is_empty(), "unexpected findings: {findings:?}");
}

#[test]
fn check_sources_parses_kerml_units_by_name() {
    let findings = sysmlv2_transform::check_sources(
        &[("k.kerml".into(), "package K { classifier A; }\n".into())],
        None,
    )
    .expect("check runs");
    assert!(findings.is_empty(), "unexpected findings: {findings:?}");
}

#[test]
fn commit_reports_replayable_splices() {
    let mut s = session(DEMO);
    let e = s.resolved().resolve_qualified("Defs::Wheel").unwrap();
    let mut edit = s.edit();
    edit.rename(e, "RoadWheel");
    let report = edit.commit().expect("commit");

    // Four spellings of `Wheel` move (declaration, `:>` bound, import,
    // typing); `SpareWheel` spellings are different tokens and stay.
    assert_eq!(report.splices.len(), 4, "splices: {:?}", report.splices);
    assert!(report.splices.iter().all(|sp| sp.unit == "t.sysml"));
    assert!(report.splices.iter().all(|sp| sp.text == "RoadWheel"));

    // The report's contract: splices are in pre-commit coordinates,
    // ordered and non-overlapping — replaying them over the previous
    // source must reproduce the session's post-commit text exactly.
    let mut replayed = String::new();
    let mut cursor = 0usize;
    for sp in &report.splices {
        replayed.push_str(&DEMO[cursor..sp.start as usize]);
        replayed.push_str(&sp.text);
        cursor = sp.end as usize;
    }
    replayed.push_str(&DEMO[cursor..]);
    assert_eq!(replayed, text(&s));
}

#[test]
fn commit_reports_splices_across_ops_and_units() {
    let mut s = Session::from_sources(vec![
        ("a.sysml".into(), "package A {\n    part def X;\n}\n".into()),
        (
            "b.sysml".into(),
            "package B {\n    private import A::X;\n    part x : X;\n}\n".into(),
        ),
    ])
    .expect("parses");
    let x = s.resolved().resolve_qualified("A::X").unwrap();
    let b = s.resolved().resolve_qualified("B").unwrap();
    let mut edit = s.edit();
    edit.rename(x, "Y");
    edit.insert_member(b, "part y : Y;");
    let report = edit.commit().expect("commit");

    let units: std::collections::BTreeSet<&str> =
        report.splices.iter().map(|sp| sp.unit.as_str()).collect();
    assert_eq!(
        units.into_iter().collect::<Vec<_>>(),
        vec!["a.sysml", "b.sysml"]
    );
    // Replay per unit against the pre-commit sources.
    let pre = [
        ("a.sysml", "package A {\n    part def X;\n}\n"),
        (
            "b.sysml",
            "package B {\n    private import A::X;\n    part x : X;\n}\n",
        ),
    ];
    for (idx, (name, old)) in pre.iter().enumerate() {
        let mut replayed = String::new();
        let mut cursor = 0usize;
        for sp in report.splices.iter().filter(|sp| sp.unit == *name) {
            replayed.push_str(&old[cursor..sp.start as usize]);
            replayed.push_str(&sp.text);
            cursor = sp.end as usize;
        }
        replayed.push_str(&old[cursor..]);
        let now = s.units().nth(idx).unwrap().2.to_string();
        assert_eq!(replayed, now, "unit {name}");
    }
}

#[test]
fn move_member_reorders_within_owner() {
    let mut s = session(DEMO);
    let spare = s
        .resolved()
        .resolve_qualified("Rig::Vehicle::spare")
        .unwrap();
    let vehicle = s.resolved().resolve_qualified("Rig::Vehicle").unwrap();
    let mut edit = s.edit();
    edit.move_member(spare, vehicle, Some(0));
    let report = edit.commit().expect("commit");

    // `spare` now precedes `front`; everything else is untouched.
    let t = text(&s);
    let spare_at = t.find("part spare : Defs::SpareWheel;").unwrap();
    let front_at = t.find("part front : Wheel;").unwrap();
    assert!(spare_at < front_at, "order not swapped:\n{t}");
    // Named members chain past their membership's ordinal (IDS.md,
    // id scheme 2), so reordering named siblings moves **no**
    // ids at all — selections in UIs survive the reorder unmapped.
    // (Positional members would still remap; `Vehicle`'s parts are
    // all named.)
    assert!(report.id_map.is_empty(), "{:?}", report.id_map);
    // Splices replay (the report contract holds for moves too).
    let mut replayed = String::new();
    let mut cursor = 0usize;
    for sp in &report.splices {
        replayed.push_str(&DEMO[cursor..sp.start as usize]);
        replayed.push_str(&sp.text);
        cursor = sp.end as usize;
    }
    replayed.push_str(&DEMO[cursor..]);
    assert_eq!(replayed, t);
}

#[test]
fn move_member_reparents_and_remaps_ids() {
    let mut s = Session::from_sources(vec![(
        "t.sysml".into(),
        "package A {\n    part def Unused;\n}\npackage B {\n    part def Keep;\n}\n".into(),
    )])
    .expect("parses");
    let unused = s.resolved().resolve_qualified("A::Unused").unwrap();
    let b = s.resolved().resolve_qualified("B").unwrap();
    let mut edit = s.edit();
    edit.move_member(unused, b, None);
    let report = edit.commit().expect("commit");

    let t = text(&s);
    assert_eq!(
        t,
        "package A {\n}\npackage B {\n    part def Keep;\n    part def Unused;\n}\n"
    );
    // The ownership path changed: the moved element's id moved with it.
    assert!(!report.id_map.is_empty());
    assert!(s.resolved().resolve_qualified("B::Unused").is_some());
    assert!(s.resolved().resolve_qualified("A::Unused").is_none());
}

#[test]
fn move_member_rejects_breaking_outside_references() {
    let mut s = session(DEMO);
    let wheel = s.resolved().resolve_qualified("Defs::Wheel").unwrap();
    let vehicle = s.resolved().resolve_qualified("Rig::Vehicle").unwrap();
    let mut edit = s.edit();
    edit.move_member(wheel, vehicle, None);
    // `import Defs::Wheel` (and `SpareWheel :> Wheel`) would strand.
    let err = edit.commit().expect_err("must roll back");
    assert!(
        matches!(err, TransformError::SemanticIdentity { .. }),
        "{err}"
    );
    assert_eq!(text(&s), DEMO, "rolled back byte-identically");
}

#[test]
fn move_member_verifies_references_inside_moved_text() {
    const SRC: &str = "package A {\n    part def T;\n    part box;\n    part p : T;\n}\npackage B {\n    part def X;\n}\n";
    // Moving `p` inside `box` keeps `T` visible (outer scope): commits.
    let mut s = Session::from_sources(vec![("t.sysml".into(), SRC.into())]).expect("parses");
    let p = s.resolved().resolve_qualified("A::p").unwrap();
    let bx = s.resolved().resolve_qualified("A::box").unwrap();
    let mut edit = s.edit();
    edit.move_member(p, bx, None);
    edit.commit().expect("in-scope move commits");
    assert!(text(&s).contains("part box {\n        part p : T;\n    }"));

    // Moving `p` into `B` strands its `: T` typing: rolls back.
    let mut s = Session::from_sources(vec![("t.sysml".into(), SRC.into())]).expect("parses");
    let p = s.resolved().resolve_qualified("A::p").unwrap();
    let b = s.resolved().resolve_qualified("B").unwrap();
    let mut edit = s.edit();
    edit.move_member(p, b, None);
    let err = edit.commit().expect_err("must roll back");
    assert!(
        matches!(err, TransformError::SemanticIdentity { .. }),
        "{err}"
    );
    assert_eq!(text(&s), SRC);
}

#[test]
fn move_member_rejects_own_subtree() {
    let mut s = session(DEMO);
    let vehicle = s.resolved().resolve_qualified("Rig::Vehicle").unwrap();
    let front = s
        .resolved()
        .resolve_qualified("Rig::Vehicle::front")
        .unwrap();
    let mut edit = s.edit();
    edit.move_member(vehicle, front, None);
    let err = edit.commit().expect_err("must reject");
    assert!(
        matches!(err, TransformError::MoveIntoOwnSubtree(_)),
        "{err}"
    );
    assert_eq!(text(&s), DEMO);
}

#[test]
fn insert_member_matches_tab_indentation() {
    // A tab-indented unit nests inserted members with tabs, not the
    // canonical four spaces — mixed indentation reads as damage.
    let src = "package P {\n\tpart def V {\n\t\tpart a;\n\t}\n\tpart def W;\n}\n";
    let mut s = session(src);
    let v = s.resolved().resolve_qualified("P::V").unwrap();
    let w = s.resolved().resolve_qualified("P::W").unwrap();
    let mut edit = s.edit();
    edit.insert_member(v, "part b;");
    edit.insert_member(w, "part c;");
    edit.commit().expect("commit");
    assert_eq!(
        text(&s),
        "package P {\n\tpart def V {\n\t\tpart a;\n\t\tpart b;\n\t}\n\tpart def W {\n\t\tpart c;\n\t}\n}\n"
    );
}

#[test]
fn add_unit_creates_an_empty_unit_for_later_batches() {
    let mut s = session(DEMO);
    // Collision and empty names refuse without touching the session.
    let existing = s.units().next().map(|(_, n, _)| n.to_string()).unwrap();
    let mut refused = s.edit();
    refused.add_unit(&existing);
    assert!(matches!(
        refused.commit(),
        Err(TransformError::UnitExists(_))
    ));
    let mut refused = s.edit();
    refused.add_unit("");
    assert!(matches!(
        refused.commit(),
        Err(TransformError::InvalidName(_))
    ));
    assert_eq!(text(&s), DEMO);

    // Born empty; a following batch inserts into it (ops plan against
    // the pre-commit state, so same-batch insertion is out of scope).
    let mut edit = s.edit();
    edit.add_unit("side.sysml");
    let report = edit.commit().expect("add unit commits");
    assert!(
        report.splices.iter().any(|sp| sp.unit == "side.sysml"
            && sp.start == 0
            && sp.end == 0
            && sp.text.is_empty())
    );
    assert_eq!(
        s.units()
            .find(|(_, n, _)| *n == "side.sysml")
            .map(|(_, _, t)| t.to_string()),
        Some(String::new())
    );
    let mut edit = s.edit();
    edit.insert_top_level("side.sysml", "package Side {\n}");
    edit.commit().expect("insert into born unit commits");
    assert_eq!(
        s.units()
            .find(|(_, n, _)| *n == "side.sysml")
            .map(|(_, _, t)| t.to_string()),
        Some("package Side {\n}\n".to_string())
    );
    // A duplicate creation now refuses against the committed state.
    let mut refused = s.edit();
    refused.add_unit("side.sysml");
    assert!(matches!(
        refused.commit(),
        Err(TransformError::UnitExists(_))
    ));
}

#[test]
fn insert_member_reindents_continuation_lines() {
    // A multi-line member arrives in top-level form (its own internal
    // unit — tabs here); every line lands at the destination depth in
    // the unit's indent style: internal tab levels become the file's
    // four spaces, and the closing brace sits at member depth instead
    // of column zero.
    let src = "package P {\n    part def V {\n        part a;\n    }\n}\n";
    let mut s = session(src);
    let v = s.resolved().resolve_qualified("P::V").unwrap();
    let mut edit = s.edit();
    edit.insert_member(
        v,
        "part def B {\n\tdoc /* two\n\tlines */\n\tpart inner {\n\t\tpart deep;\n\t}\n}",
    );
    edit.commit().expect("commit");
    assert_eq!(
        text(&s),
        "package P {\n    part def V {\n        part a;\n        part def B {\n            doc /* two\n            lines */\n            part inner {\n                part deep;\n            }\n        }\n    }\n}\n",
        "{}",
        text(&s)
    );
}

// ---------------------------------------------------------------- replace

/// The identity-preserving update: where remove+insert refuses a member
/// that outside references target, replace_member swaps the declaration
/// and judges validity on the post-edit model.
#[test]
fn replace_member_survives_outside_references() {
    let mut s = session(DEMO);
    let e = s.resolved().resolve_qualified("Defs::Wheel").unwrap();
    // remove+insert refuses: Rig::Vehicle::front references Wheel.
    let mut refused = s.edit();
    refused.remove(e);
    assert!(matches!(
        refused.commit(),
        Err(TransformError::RemovalBreaksReferences { .. })
    ));
    // replace_member with the same name: references untouched, body grows.
    // The replacement arrives in top-level form (tab-nested); it is
    // re-spelled at the member's own depth in the unit's indent style.
    let e = s.resolved().resolve_qualified("Defs::Wheel").unwrap();
    let mut edit = s.edit();
    edit.replace_member(e, "part def Wheel {\n\tattribute radius = 5;\n}");
    let report = edit.commit().expect("replace commits");
    assert!(
        text(&s).contains("part def Wheel {\n        attribute radius = 5;\n    }"),
        "{}",
        text(&s)
    );
    assert!(text(&s).contains("part front : Wheel;"), "{}", text(&s));
    // Splice minimality: the note above the family survives.
    assert!(text(&s).contains("// the wheel family"));
    drop(report);
}

/// A declared-name change respells outside references (rename machinery)
/// and records the correspondence; alias spellings stay as written.
#[test]
fn replace_member_renames_respell_references() {
    let mut s = session(DEMO);
    let e = s.resolved().resolve_qualified("Defs::Wheel").unwrap();
    let mut edit = s.edit();
    edit.replace_member(e, "part def RoadWheel;");
    edit.commit().expect("replace commits");
    let t = text(&s);
    assert!(t.contains("part def RoadWheel;"), "{t}");
    assert!(t.contains("part front : RoadWheel;"), "{t}");
    assert!(t.contains("private import Defs::RoadWheel;"), "{t}");
    assert!(t.contains(":> RoadWheel;"), "{t}");
    assert!(!t.contains("part def Wheel"), "{t}");
    // And the replaced element resolves under its new qualified name.
    assert!(s.resolved().resolve_qualified("Defs::RoadWheel").is_some());
}

/// Replacement text must be exactly one parseable member.
#[test]
fn replace_member_shape_refusals() {
    let mut s = session(DEMO);
    let e = s.resolved().resolve_qualified("Defs::Wheel").unwrap();
    let mut two = s.edit();
    two.replace_member(e, "part def A;\npart def B;");
    assert!(matches!(
        two.commit(),
        Err(TransformError::InvalidMember { .. })
    ));
    let e = s.resolved().resolve_qualified("Defs::Wheel").unwrap();
    let mut broken = s.edit();
    broken.replace_member(e, "part def {");
    assert!(matches!(
        broken.commit(),
        Err(TransformError::InvalidMember { .. })
    ));
    // Refusals roll back: the model is untouched.
    assert!(text(&s).contains("part def Wheel;"));
}

/// Renaming onto a sibling that would capture references refuses at
/// post-state verification, not silently.
#[test]
fn replace_member_refuses_reference_capture() {
    let mut s = session(DEMO);
    let e = s.resolved().resolve_qualified("Defs::Wheel").unwrap();
    let mut edit = s.edit();
    // front/spare would now resolve through the renamed element, but
    // `:> Wheel` inside SpareWheel names a vanished element.
    edit.replace_member(e, "part def SpareWheel;");
    assert!(edit.commit().is_err());
    assert!(text(&s).contains("part def Wheel;"), "rolled back");
}

/// A batch removing both a member and the annotation that references it
/// commits in one edit: the annotation's reference site leaves with its
/// own removal and must not veto the member's.
#[test]
fn remove_batch_tolerates_sibling_consumed_references() {
    let src = "package P {
    part def Wheel;
    metadata def Note { attribute body; }
    metadata n : Note about Wheel { body = \"x\"; }
}
";
    let mut s = session(src);
    let member = s.resolved().resolve_qualified("P::Wheel").unwrap();
    let record = s.resolved().resolve_qualified("P::n").unwrap();
    let mut edit = s.edit();
    // Record first, then member — the materializer's order.
    edit.remove(record);
    edit.remove(member);
    edit.commit().expect("one batch commits");
    let t = text(&s);
    assert!(!t.contains("Wheel"), "{t}");
    assert!(!t.contains("about"), "{t}");
    // Reverse order still refuses: the member's removal is planned
    // before the record's span is consumed.
    let mut s2 = session(src);
    let member = s2.resolved().resolve_qualified("P::Wheel").unwrap();
    let record = s2.resolved().resolve_qualified("P::n").unwrap();
    let mut edit = s2.edit();
    edit.remove(member);
    edit.remove(record);
    assert!(edit.commit().is_err(), "member-first still refuses");
}

/// An explicit replacement of an annotation record owns its `about`
/// spelling. A later replacement that renames the annotated member must
/// not add an overlapping automatic reference-respelling splice.
#[test]
fn replace_batch_tolerates_sibling_consumed_references() {
    let src = "package P {
    part def Alpha;
    metadata def Note { attribute body; }
    metadata n : Note about Alpha { body = \"old\"; }
}
";
    let mut s = session(src);
    let member = s.resolved().resolve_qualified("P::Alpha").unwrap();
    let record = s.resolved().resolve_qualified("P::n").unwrap();
    let mut edit = s.edit();
    // Record first, then member — the materializer's order.
    edit.replace_member(record, "metadata n : Note about Beta { body = \"new\"; }");
    edit.replace_member(member, "part def Beta;");
    edit.commit().expect("one batch commits");
    let t = text(&s);
    assert!(t.contains("part def Beta;"), "{t}");
    assert!(t.contains("about Beta"), "{t}");
    assert!(t.contains("body = \"new\""), "{t}");
}

#[test]
fn removing_inline_succession_preserves_its_action_and_references() {
    for prefix in [
        "then",
        "then [1]",
        "private then",
        "then private",
        "then // retained\n",
    ] {
        let src =
            format!("part p {{ perform action a; {prefix} perform action b; first b then a; }}");
        let mut s = session(&src);
        let owner = s.resolved().resolve_qualified("p").unwrap();
        let edge = s
            .resolved()
            .owned_members(owner)
            .into_iter()
            .find(|&m| s.resolved().element_type(m) == "SuccessionAsUsage")
            .unwrap();
        let mut edit = s.edit();
        edit.remove(edge);
        edit.commit()
            .expect("only the implicit relationship is removed");
        let out = text(&s);
        assert!(
            out.contains("perform action a;")
                && out.contains("perform action b;")
                && out.contains("first b then a;"),
            "{out}"
        );
        assert_eq!(out.matches("then").count(), 1, "{out}");
        assert!(!out.contains("[1]"), "{out}");
        if prefix.contains("private") {
            assert!(out.contains("private"), "{out}");
        }
        if prefix.contains("retained") {
            assert!(out.contains("// retained"), "{out}");
        }
        let owner = s.resolved().resolve_qualified("p").unwrap();
        assert_eq!(
            s.resolved()
                .owned_members(owner)
                .into_iter()
                .filter(|&m| s.resolved().element_type(m) == "SuccessionAsUsage")
                .count(),
            1
        );
    }
}

/// Remove `owner`'s entry action and answer the text after the commit,
/// failing when a `check` of it reports anything.
fn remove_entry(src: &str, owner: &str) -> String {
    let mut s = session(src);
    let owner = s.resolved().resolve_qualified(owner).unwrap();
    let entry = s
        .resolved()
        .owned_members(owner)
        .into_iter()
        .find(|&m| s.resolved().owning_membership_kind(m) == Some("entry"))
        .unwrap();
    let mut edit = s.edit();
    edit.remove(entry);
    edit.commit().expect("the entry and its transitions go");
    let out = text(&s);
    let findings = sysmlv2_transform::check_sources_syntax(&[("t.sysml".into(), out.clone())]);
    assert!(findings.is_empty(), "{out}\n{findings:?}");
    out
}

#[test]
fn removing_an_entry_action_removes_its_transitions() {
    // Anonymous, named, and guarded entry transitions all start from the
    // entry action by position; none of them may outlive it.
    assert_eq!(
        remove_entry(
            "package E {\n    state def S {\n        entry;\n        then idle;\n        state idle;\n    }\n}\n",
            "E::S"
        ),
        "package E {\n    state def S {\n        state idle;\n    }\n}\n"
    );
    assert_eq!(
        remove_entry(
            "package E {\n    state def S {\n        entry action warm;\n        then idle;\n        state idle;\n    }\n}\n",
            "E::S"
        ),
        "package E {\n    state def S {\n        state idle;\n    }\n}\n"
    );
    assert_eq!(
        remove_entry(
            "package E {\n    state def S {\n        attribute ready;\n        entry;\n        if ready then idle;\n        private then other;\n        state idle;\n        state other;\n    }\n}\n",
            "E::S"
        ),
        "package E {\n    state def S {\n        attribute ready;\n        state idle;\n        state other;\n    }\n}\n"
    );
    // On one line, the entry and its transitions leave no blank line.
    assert_eq!(
        remove_entry(
            "package E {\n    state def S {\n        entry; then idle;\n        state idle;\n    }\n}\n",
            "E::S"
        ),
        "package E {\n    state def S {\n        state idle;\n    }\n}\n"
    );
    // Mid-line, the spaces around the removed text stay, as for any
    // member removed from a one-line body.
    assert_eq!(
        remove_entry(
            "package E { state def S { entry; then idle; state idle; } }",
            "E::S"
        )
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" "),
        "package E { state def S { state idle; } }"
    );
    // Behind a state, a `then` left over would pass `check` as a
    // transition from that state, quietly changing the model.
    assert_eq!(
        remove_entry(
            "package E {\n    state def S {\n        state a;\n        entry;\n        then idle;\n        state idle;\n    }\n}\n",
            "E::S"
        ),
        "package E {\n    state def S {\n        state a;\n        state idle;\n    }\n}\n"
    );
    // On a state usage too.
    assert_eq!(
        remove_entry(
            "package E {\n    state s {\n        entry action warm { action step; }\n        then idle;\n        state idle;\n    }\n}\n",
            "E::s"
        ),
        "package E {\n    state s {\n        state idle;\n    }\n}\n"
    );
}

#[test]
fn removing_an_entry_action_keeps_what_does_not_start_from_it() {
    // A comment, documentation or note between the entry and its
    // transitions stays; the transitions after it still go.
    assert_eq!(
        remove_entry(
            "package E {\n    state def S {\n        entry;\n        // why idle\n        /* first */\n        doc /* entered */\n        then idle;\n        state idle;\n    }\n}\n",
            "E::S"
        ),
        "package E {\n    state def S {\n        // why idle\n        /* first */\n        doc /* entered */\n        state idle;\n    }\n}\n"
    );
    // A `then` leading a declaration: the declaration stays, and so do
    // the members after it, which start from it.
    assert_eq!(
        remove_entry(
            "package E {\n    state def S {\n        entry;\n        then state idle;\n        then done;\n        state done;\n    }\n}\n",
            "E::S"
        ),
        "package E {\n    state def S {\n        state idle;\n        then done;\n        state done;\n    }\n}\n"
    );
    // A transition that names its source ends the run.
    assert_eq!(
        remove_entry(
            "package E {\n    state def S {\n        entry;\n        then idle;\n        transition first idle then done;\n        state idle;\n        state done;\n    }\n}\n",
            "E::S"
        ),
        "package E {\n    state def S {\n        transition first idle then done;\n        state idle;\n        state done;\n    }\n}\n"
    );
    // A `do` no `then` follows takes nothing; the members around it stay.
    let src = "package E {\n    state def S {\n        entry;\n        then idle;\n        do;\n        exit;\n        state idle;\n    }\n}\n";
    let mut s = session(src);
    let owner = s.resolved().resolve_qualified("E::S").unwrap();
    let action = s
        .resolved()
        .owned_members(owner)
        .into_iter()
        .find(|&m| s.resolved().owning_membership_kind(m) == Some("do"))
        .unwrap();
    let mut edit = s.edit();
    edit.remove(action);
    edit.commit().expect("commit");
    assert_eq!(
        text(&s),
        "package E {\n    state def S {\n        entry;\n        then idle;\n        exit;\n        state idle;\n    }\n}\n"
    );
}

#[test]
fn removing_an_entry_action_and_its_transitions_in_one_batch() {
    // A selection holding the entry and its transitions (a diagram's
    // entry row and its edges) removes them in one batch, in either
    // order.
    let src = "package E {\n    state def S {\n        attribute ready;\n        entry;\n        then idle;\n        if ready then idle;\n        then state other;\n        state idle;\n    }\n}\n";
    let expected = "package E {\n    state def S {\n        attribute ready;\n        state other;\n        state idle;\n    }\n}\n";
    for entry_first in [true, false] {
        let mut s = session(src);
        let owner = s.resolved().resolve_qualified("E::S").unwrap();
        let members = s.resolved().owned_members(owner);
        let entry = members
            .iter()
            .copied()
            .find(|&m| s.resolved().owning_membership_kind(m) == Some("entry"))
            .unwrap();
        let transitions: Vec<_> = members
            .iter()
            .copied()
            .filter(|&m| {
                matches!(
                    s.resolved().element_type(m),
                    "SuccessionAsUsage" | "TransitionUsage"
                )
            })
            .collect();
        assert_eq!(transitions.len(), 3);
        let mut edit = s.edit();
        if entry_first {
            edit.remove(entry);
        }
        for &t in &transitions {
            edit.remove(t);
        }
        if !entry_first {
            edit.remove(entry);
        }
        edit.commit()
            .unwrap_or_else(|e| panic!("entry first: {entry_first}: {e:?}"));
        assert_eq!(text(&s), expected, "entry first: {entry_first}");
    }
}

#[test]
fn an_entry_transition_reading_into_the_entry_does_not_hold_it_back() {
    // The guard reads a feature of the entry action; both go together,
    // so the reference strands nothing.
    assert_eq!(
        remove_entry(
            "package E {\n    state def S {\n        entry action warm { attribute ok; }\n        if warm.ok then idle;\n        state idle;\n    }\n}\n",
            "E::S"
        ),
        "package E {\n    state def S {\n        state idle;\n    }\n}\n"
    );
    // A reference from outside the removed text still refuses.
    let src = "package E {\n    state def S {\n        entry action warm { attribute ok; }\n        then idle;\n        state idle;\n        attribute seen = warm.ok;\n    }\n}\n";
    let mut s = session(src);
    let owner = s.resolved().resolve_qualified("E::S").unwrap();
    let entry = s
        .resolved()
        .owned_members(owner)
        .into_iter()
        .find(|&m| s.resolved().owning_membership_kind(m) == Some("entry"))
        .unwrap();
    let mut edit = s.edit();
    edit.remove(entry);
    assert!(
        matches!(
            edit.commit(),
            Err(TransformError::RemovalBreaksReferences { .. })
        ),
        "{}",
        text(&s)
    );
    assert_eq!(text(&s), src);
}

/// Remove `qualified` and answer the text after the commit, failing
/// when a `check` of it reports anything.
fn remove_checked(src: &str, qualified: &str) -> String {
    let mut s = session(src);
    let e = s.resolved().resolve_qualified(qualified).unwrap();
    let mut edit = s.edit();
    edit.remove(e);
    edit.commit()
        .unwrap_or_else(|err| panic!("remove {qualified}: {err:?}"));
    let out = text(&s);
    let findings = sysmlv2_transform::check_sources_syntax(&[("t.sysml".into(), out.clone())]);
    assert!(findings.is_empty(), "{out}\n{findings:?}");
    out
}

/// The members of `owner` in `s` that are written `then …;`, `if … then
/// …;` or `else …;`, in declaration order.
fn successions_of(s: &mut Session, owner: &str) -> Vec<sysmlv2_transform::ElementRef> {
    let owner = s.resolved().resolve_qualified(owner).unwrap();
    let members = s.resolved().owned_members(owner);
    members
        .into_iter()
        .filter(|&m| {
            matches!(
                s.resolved().element_type(m),
                "SuccessionAsUsage" | "TransitionUsage"
            )
        })
        .collect()
}

#[test]
fn removing_a_member_removes_the_then_members_that_follow_it() {
    // First in its body, a `then` left over follows nothing.
    assert_eq!(
        remove_checked(
            "package E {\n    state def S {\n        state a;\n        then b;\n        state b;\n    }\n}\n",
            "E::S::a"
        ),
        "package E {\n    state def S {\n        state b;\n    }\n}\n"
    );
    // Behind another member, it would pass `check` as a transition from
    // that member, quietly changing the model. Every member of the run
    // starts from `a`, so the whole run goes.
    assert_eq!(
        remove_checked(
            "package E {\n    state def S {\n        state z;\n        state a;\n        then b;\n        then c;\n        state b;\n        state c;\n    }\n}\n",
            "E::S::a"
        ),
        "package E {\n    state def S {\n        state z;\n        state b;\n        state c;\n    }\n}\n"
    );
    assert_eq!(
        remove_checked(
            "package E {\n    action def A {\n        action z;\n        action a;\n        then b;\n        action b;\n    }\n}\n",
            "E::A::a"
        ),
        "package E {\n    action def A {\n        action z;\n        action b;\n    }\n}\n"
    );
    // A multiplicity on the `then` still names no source.
    assert_eq!(
        remove_checked(
            "package E {\n    action def A {\n        action z;\n        action a;\n        then [1] b;\n        action b;\n    }\n}\n",
            "E::A::a"
        ),
        "package E {\n    action def A {\n        action z;\n        action b;\n    }\n}\n"
    );
    // A decision's guarded and default successions start from it.
    assert_eq!(
        remove_checked(
            "package E {\n    action def A {\n        attribute ok;\n        action z;\n        decide d;\n        if ok then b;\n        else c;\n        action b;\n        action c;\n    }\n}\n",
            "E::A::d"
        ),
        "package E {\n    action def A {\n        attribute ok;\n        action z;\n        action b;\n        action c;\n    }\n}\n"
    );
    // So do a state's target transitions, keyword or not.
    assert_eq!(
        remove_checked(
            "package E {\n    state def S {\n        attribute ok;\n        state z;\n        state a;\n        if ok then b;\n        accept go then b;\n        transition accept stop then b;\n        state b;\n    }\n}\n",
            "E::S::a"
        ),
        "package E {\n    state def S {\n        attribute ok;\n        state z;\n        state b;\n    }\n}\n"
    );
    // A note, comment or documentation between stays.
    assert_eq!(
        remove_checked(
            "package E {\n    action def A {\n        action z;\n        action a;\n        // why b\n        /* next */\n        then b;\n        action b;\n    }\n}\n",
            "E::A::a"
        ),
        "package E {\n    action def A {\n        action z;\n        // why b\n        /* next */\n        action b;\n    }\n}\n"
    );
    // On one line, the spaces around the removed text stay, as for any
    // member removed from a one-line body.
    assert_eq!(
        remove_checked(
            "package E { state def S { state z; state a; then b; state b; } }",
            "E::S::a"
        )
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" "),
        "package E { state def S { state z; state b; } }"
    );
}

#[test]
fn removing_a_member_keeps_what_does_not_follow_it() {
    // `a`'s own leading `then` goes with it, and so does its run; the
    // `then` leading the next declaration goes, and the declaration and
    // the members after it, which follow it, stay.
    assert_eq!(
        remove_checked(
            "package E {\n    action def A {\n        action z;\n        then action a;\n        then b;\n        then action c;\n        then d;\n        action b;\n        action d;\n    }\n}\n",
            "E::A::a"
        ),
        "package E {\n    action def A {\n        action z;\n        action c;\n        then d;\n        action b;\n        action d;\n    }\n}\n"
    );
    // A run after `first start;` is the initial node's.
    assert_eq!(
        remove_checked(
            "package E {\n    action def A {\n        action a;\n        first start;\n        then b;\n        action b;\n    }\n}\n",
            "E::A::a"
        ),
        "package E {\n    action def A {\n        first start;\n        then b;\n        action b;\n    }\n}\n"
    );
    // A succession that names its source ends the run.
    assert_eq!(
        remove_checked(
            "package E {\n    action def A {\n        action a;\n        then b;\n        first b then c;\n        action b;\n        action c;\n    }\n}\n",
            "E::A::a"
        ),
        "package E {\n    action def A {\n        first b then c;\n        action b;\n        action c;\n    }\n}\n"
    );
    // A member of a run opens none: the members after it start from the
    // member before them all, which stays.
    let src = "package E {\n    state def S {\n        attribute ok;\n        state a;\n        if ok then b;\n        then c;\n        state b;\n        state c;\n    }\n}\n";
    for (index, expected) in [
        (
            0,
            "package E {\n    state def S {\n        attribute ok;\n        state a;\n        then c;\n        state b;\n        state c;\n    }\n}\n",
        ),
        (
            1,
            "package E {\n    state def S {\n        attribute ok;\n        state a;\n        if ok then b;\n        state b;\n        state c;\n    }\n}\n",
        ),
    ] {
        let mut s = session(src);
        let succession = successions_of(&mut s, "E::S")[index];
        let mut edit = s.edit();
        edit.remove(succession);
        edit.commit().expect("commit");
        assert_eq!(text(&s), expected);
    }
    // Nor does the succession a leading `then` writes: removing it
    // leaves the declaration and its run.
    let mut s = session(
        "package E {\n    action def A {\n        action a;\n        then action b;\n        then c;\n        action c;\n    }\n}\n",
    );
    let succession = successions_of(&mut s, "E::A")[0];
    let mut edit = s.edit();
    edit.remove(succession);
    edit.commit().expect("commit");
    assert_eq!(
        text(&s),
        "package E {\n    action def A {\n        action a;\n        action b;\n        then c;\n        action c;\n    }\n}\n"
    );
    // A `then` that follows another member still holds back what it
    // targets.
    let src = "package E {\n    action def A {\n        action a;\n        then b;\n        action b;\n        then a;\n    }\n}\n";
    let mut s = session(src);
    let a = s.resolved().resolve_qualified("E::A::a").unwrap();
    let mut edit = s.edit();
    edit.remove(a);
    assert!(matches!(
        edit.commit(),
        Err(TransformError::RemovalBreaksReferences { .. })
    ));
    assert_eq!(text(&s), src);
}

/// `what` moved into `to` at `index`, committed and checked.
fn move_checked(src: &str, what: &str, to: &str, index: Option<usize>) -> String {
    let mut s = session(src);
    let e = s.resolved().resolve_qualified(what).unwrap();
    let to = s.resolved().resolve_qualified(to).unwrap();
    let mut edit = s.edit();
    edit.move_member(e, to, index);
    edit.commit()
        .unwrap_or_else(|err| panic!("move {what} into {to:?}: {err:?}"));
    let out = text(&s);
    let findings = sysmlv2_transform::check_sources_syntax(&[("t.sysml".into(), out.clone())]);
    assert!(findings.is_empty(), "{out}\n{findings:?}");
    out
}

#[test]
fn moving_a_member_moves_the_then_members_that_follow_it() {
    // Behind another member, a run left behind would quietly start
    // from that member. Reordered to the front, `a` keeps its run.
    assert_eq!(
        move_checked(
            "package E {\n    action def A {\n        action z;\n        action a;\n        then b;\n        then c;\n        action b;\n        action c;\n    }\n}\n",
            "E::A::a",
            "E::A",
            Some(0)
        ),
        "package E {\n    action def A {\n        action a;\n        then b;\n        then c;\n        action z;\n        action b;\n        action c;\n    }\n}\n"
    );
    // First in its body, a `then` left over would follow nothing.
    // Reordered behind `z`, the run follows `a` there.
    assert_eq!(
        move_checked(
            "package E {\n    state def S {\n        state a;\n        then b;\n        state z;\n        state b;\n    }\n}\n",
            "E::S::a",
            "E::S",
            Some(1)
        ),
        "package E {\n    state def S {\n        state z;\n        state a;\n        then b;\n        state b;\n    }\n}\n"
    );
    // A decision's guarded and default successions start from it.
    assert_eq!(
        move_checked(
            "package E {\n    action def A {\n        attribute ok;\n        action z;\n        decide d;\n        if ok then b;\n        else c;\n        action b;\n        action c;\n    }\n}\n",
            "E::A::d",
            "E::A",
            None
        ),
        "package E {\n    action def A {\n        attribute ok;\n        action z;\n        action b;\n        action c;\n        decide d;\n        if ok then b;\n        else c;\n    }\n}\n"
    );
    // A note between moves with the run; the `then` leading the next
    // declaration starts from `a` and goes, and the declaration stays.
    assert_eq!(
        move_checked(
            "package E {\n    action def A {\n        action z;\n        action a;\n        // why b\n        then b;\n        then action c;\n        action b;\n    }\n}\n",
            "E::A::a",
            "E::A",
            Some(0)
        ),
        "package E {\n    action def A {\n        action a;\n        // why b\n        then b;\n        action z;\n        action c;\n        action b;\n    }\n}\n"
    );
    // A member of a run moves alone: the members after it start from
    // the member before them all.
    assert_eq!(
        move_checked(
            "package E {\n    action def A {\n        action a;\n        then b;\n        then c;\n        action b;\n        action c;\n    }\n}\n",
            "E::A::b",
            "E::A",
            Some(0)
        ),
        "package E {\n    action def A {\n        action b;\n        action a;\n        then b;\n        then c;\n        action c;\n    }\n}\n"
    );
    // On one line, as for a one-line body's other members.
    assert_eq!(
        move_checked(
            "package E { state def S { state z; state a; then b; state b; } }",
            "E::S::a",
            "E::S",
            Some(0)
        )
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" "),
        "package E { state def S { state a; then b; state z; state b; } }"
    );
}

#[test]
fn a_leading_then_keeps_its_slot_in_a_reorder() {
    // `then action b;` writes a succession and `b` in one text. Moving
    // `b`, that succession is still a slot of the reorder, as it was
    // before runs moved with their member, so a host's slot one past
    // `c` lands before `d`, not after it.
    let src = "package E {\n    action def A {\n        action a;\n        then action b;\n        action c;\n        action d;\n    }\n}\n";
    let mut s = session(src);
    let b = s.resolved().resolve_qualified("E::A::b").unwrap();
    let owner = s.resolved().resolve_qualified("E::A").unwrap();
    let mut edit = s.edit();
    edit.move_member(b, owner, Some(3));
    edit.commit().expect("commit");
    assert_eq!(
        text(&s),
        "package E {\n    action def A {\n        action a;\n        action c;\n        then action b;\n        action d;\n    }\n}\n"
    );
    // A run of `then` members after the moved member is no slot: the
    // same reorder of `a` past `z` counts `z` and `b`, not `then b;`.
    assert_eq!(
        move_checked(
            "package E {\n    action def A {\n        action a;\n        then b;\n        action z;\n        action b;\n    }\n}\n",
            "E::A::a",
            "E::A",
            Some(1)
        ),
        "package E {\n    action def A {\n        action z;\n        action a;\n        then b;\n        action b;\n    }\n}\n"
    );
}

#[test]
fn moving_a_member_into_another_owner_takes_its_run_along() {
    // The run's targets must still resolve from the new owner: where
    // `b` is a member of `B`, `a` keeps its transition there.
    assert_eq!(
        move_checked(
            "package E {\n    action def A {\n        action z;\n        action a;\n        then b;\n    }\n    action def B {\n        action q;\n        action b;\n    }\n}\n",
            "E::A::a",
            "E::B",
            None
        ),
        "package E {\n    action def A {\n        action z;\n    }\n    action def B {\n        action q;\n        action b;\n        action a;\n        then b;\n    }\n}\n"
    );
    // A `then` that names its target in full resolves from anywhere.
    assert_eq!(
        move_checked(
            "package E {\n    action def A {\n        action z;\n        action a;\n        then E::A::b;\n        action b;\n    }\n    action def B {\n        action q;\n    }\n}\n",
            "E::A::a",
            "E::B",
            None
        ),
        "package E {\n    action def A {\n        action z;\n        action b;\n    }\n    action def B {\n        action q;\n        action a;\n        then E::A::b;\n    }\n}\n"
    );

    // Moved alone, the run's `b` no longer resolves from `B`: the
    // commit rolls back rather than leaving `then b;` behind in `A`,
    // first in its body with nothing to follow.
    let src = "package E {\n    action def A {\n        action a;\n        then b;\n        action b;\n    }\n    action def B {\n        action q;\n    }\n}\n";
    let mut s = session(src);
    let a = s.resolved().resolve_qualified("E::A::a").unwrap();
    let dst = s.resolved().resolve_qualified("E::B").unwrap();
    let mut edit = s.edit();
    edit.move_member(a, dst, None);
    assert!(edit.commit().is_err());
    assert_eq!(text(&s), src);
}

/// `text` inserted into `owner` at `index`, committed and checked.
fn insert_checked(src: &str, owner: &str, member: &str, index: usize) -> String {
    let mut s = session(src);
    let owner = s.resolved().resolve_qualified(owner).unwrap();
    let mut edit = s.edit();
    edit.insert_member_at(owner, member, Some(index));
    edit.commit()
        .unwrap_or_else(|err| panic!("insert at {index}: {err:?}"));
    let out = text(&s);
    let findings = sysmlv2_transform::check_sources_syntax(&[("t.sysml".into(), out.clone())]);
    assert!(findings.is_empty(), "{out}\n{findings:?}");
    out
}

#[test]
fn a_slot_inside_a_then_run_is_held_past_it() {
    // Right after the opener (a host's Duplicate writes the copy at
    // `index + 1`): the copy would take `a`'s transition. It lands
    // after the run.
    assert_eq!(
        insert_checked(
            "package E {\n    state def S {\n        state a;\n        then b;\n        state b;\n    }\n}\n",
            "E::S",
            "state aCopy;",
            1
        ),
        "package E {\n    state def S {\n        state a;\n        then b;\n        state aCopy;\n        state b;\n    }\n}\n"
    );
    // Between two members of a run.
    assert_eq!(
        insert_checked(
            "package E {\n    action def A {\n        action a;\n        then b;\n        then c;\n        action b;\n        action c;\n    }\n}\n",
            "E::A",
            "action x;",
            2
        ),
        "package E {\n    action def A {\n        action a;\n        then b;\n        then c;\n        action x;\n        action b;\n        action c;\n    }\n}\n"
    );
    // Before the declaration a `then` leads: its `then` starts from the
    // opener, so the slot is past the declaration.
    assert_eq!(
        insert_checked(
            "package E {\n    action def A {\n        action a;\n        then b;\n        then action c;\n        action d;\n        action b;\n    }\n}\n",
            "E::A",
            "action x;",
            2
        ),
        "package E {\n    action def A {\n        action a;\n        then b;\n        then action c;\n        action x;\n        action d;\n        action b;\n    }\n}\n"
    );
    // A decision's guarded and default successions.
    assert_eq!(
        insert_checked(
            "package E {\n    action def A {\n        attribute ok;\n        decide d;\n        if ok then b;\n        else c;\n        action b;\n        action c;\n    }\n}\n",
            "E::A",
            "action x;",
            2
        ),
        "package E {\n    action def A {\n        attribute ok;\n        decide d;\n        if ok then b;\n        else c;\n        action x;\n        action b;\n        action c;\n    }\n}\n"
    );
    // A slot elsewhere is where it was asked: before the opener, and
    // after the run.
    assert_eq!(
        insert_checked(
            "package E {\n    state def S {\n        state z;\n        state a;\n        then b;\n        state b;\n    }\n}\n",
            "E::S",
            "state x;",
            1
        ),
        "package E {\n    state def S {\n        state z;\n        state x;\n        state a;\n        then b;\n        state b;\n    }\n}\n"
    );
    assert_eq!(
        insert_checked(
            "package E {\n    state def S {\n        state a;\n        then b;\n        state b;\n    }\n}\n",
            "E::S",
            "state x;",
            2
        ),
        "package E {\n    state def S {\n        state a;\n        then b;\n        state x;\n        state b;\n    }\n}\n"
    );
    // A move to such a slot is held the same way.
    assert_eq!(
        move_checked(
            "package E {\n    action def A {\n        action z;\n        action a;\n        then b;\n        action b;\n    }\n}\n",
            "E::A::z",
            "E::A",
            Some(1)
        ),
        "package E {\n    action def A {\n        action a;\n        then b;\n        action z;\n        action b;\n    }\n}\n"
    );
}

#[test]
fn moving_the_target_of_a_then_away_is_refused() {
    // `then b;` stays in `A` and would no longer resolve: the commit
    // rolls back rather than leaving it stranded.
    let src = "package E {\n    action def A {\n        action z;\n        action a;\n        then b;\n        action b;\n    }\n    action def B {\n        action q;\n    }\n}\n";
    let mut s = session(src);
    let b = s.resolved().resolve_qualified("E::A::b").unwrap();
    let dst = s.resolved().resolve_qualified("E::B").unwrap();
    let mut edit = s.edit();
    edit.move_member(b, dst, None);
    match edit.commit() {
        Err(TransformError::SemanticIdentity { broken }) => {
            assert!(broken.iter().any(|m| m.contains("`b`")), "{broken:?}");
        }
        other => panic!("expected SemanticIdentity, got {other:?}"),
    }
    assert_eq!(text(&s), src);
}

#[test]
fn removing_two_members_of_a_flow_in_one_batch() {
    // Removing `a` takes the `then` of `then action c;`; removing `c` in
    // the same batch takes the whole declaration, in either order.
    let src = "package E {\n    action def A {\n        action a;\n        then action c;\n        then d;\n        action d;\n    }\n}\n";
    let expected = "package E {\n    action def A {\n        action d;\n    }\n}\n";
    for a_first in [true, false] {
        let mut s = session(src);
        let a = s.resolved().resolve_qualified("E::A::a").unwrap();
        let c = s.resolved().resolve_qualified("E::A::c").unwrap();
        let mut edit = s.edit();
        if a_first {
            edit.remove(a).remove(c);
        } else {
            edit.remove(c).remove(a);
        }
        edit.commit()
            .unwrap_or_else(|e| panic!("a first: {a_first}: {e:?}"));
        assert_eq!(text(&s), expected, "a first: {a_first}");
    }
    // The leading `then`'s own succession, removed beside `a`, has
    // nothing left to do.
    for a_first in [true, false] {
        let mut s = session(src);
        let a = s.resolved().resolve_qualified("E::A::a").unwrap();
        let succession = successions_of(&mut s, "E::A")[0];
        let mut edit = s.edit();
        if a_first {
            edit.remove(a).remove(succession);
        } else {
            edit.remove(succession).remove(a);
        }
        edit.commit()
            .unwrap_or_else(|e| panic!("a first: {a_first}: {e:?}"));
        assert_eq!(
            text(&s),
            "package E {\n    action def A {\n        action c;\n        then d;\n        action d;\n    }\n}\n",
            "a first: {a_first}"
        );
    }
}

#[test]
fn check_sources_names_the_private_member_behind_an_unresolved_reference() {
    let lib = sysmlv2_testkit::library_dir();
    let findings = sysmlv2_transform::check_sources(
        &[(
            "blocked.sysml".into(),
            "package P {\n  constraint def MaxTime { private port maxTime; }\n  part def Req { constraint c : MaxTime; attribute limit; bind c.maxTime = limit; }\n}\n".into(),
        )],
        Some(&lib),
    )
    .expect("check runs");
    let f = findings
        .iter()
        .find(|f| f.message.starts_with("unresolved reference"))
        .unwrap_or_else(|| panic!("{findings:?}"));
    assert_eq!(
        f.message,
        "unresolved reference `maxTime` — `P::MaxTime::maxTime` exists but is private"
    );
    assert_eq!(f.stage, sysmlv2_transform::CheckStage::Referential);
}

// ---------------------------------------------------------------------------
// split: one file per nested package, references preserved
// ---------------------------------------------------------------------------

const SPLIT_SRC: &str = "package Lib { part def Thing; }
package R {
    private import Lib::*;
    package A {
        part def X;
        part t : Thing;
        part b : B::Y;
    }
    package B {
        part def Y :> A::X;
    }
    part r : A::X;
}
package Q {
    part q : R::A::X;
    private import R::B::*;
    part y : Y;
}
";

fn split_session(src: &str) -> sysmlv2_transform::Session {
    sysmlv2_transform::Session::from_sources(vec![("models/r.sysml".into(), src.into())]).unwrap()
}

#[test]
fn split_plan_names_one_unit_per_nested_package() {
    let mut s = split_session(SPLIT_SRC);
    let root = s.resolved().resolve_qualified("R").unwrap();
    let plan = s
        .split_plan(root, &sysmlv2_transform::SplitOptions::default())
        .unwrap();
    assert_eq!(plan.root_unit, "models/r.sysml");
    assert_eq!(plan.directory, "models/r");
    let units: Vec<(&str, &str, Option<&str>)> = plan
        .entries
        .iter()
        .map(|e| (e.qualified.as_str(), e.unit.as_str(), e.new_name.as_deref()))
        .collect();
    assert_eq!(
        units,
        [
            ("R::A", "models/r/A.sysml", None),
            ("R::B", "models/r/B.sysml", None)
        ]
    );
    assert!(plan.entries.iter().all(|e| e.bytes > 0));
    // Not a package, or a package with nothing nested: refused with a reason.
    let lib = s.resolved().resolve_qualified("Lib").unwrap();
    let err = s
        .split_plan(lib, &sysmlv2_transform::SplitOptions::default())
        .unwrap_err();
    assert!(err.to_string().contains("owns no nested package"), "{err}");
}

#[test]
fn split_hoists_packages_and_keeps_every_reference_resolving() {
    let mut s = split_session(SPLIT_SRC);
    let before = s.resolved().unresolved_count();
    let root = s.resolved().resolve_qualified("R").unwrap();
    let plan = s
        .split_plan(root, &sysmlv2_transform::SplitOptions::default())
        .unwrap();
    let mut edit = s.edit();
    edit.split(&plan);
    let report = edit.commit().unwrap_or_else(|e| panic!("{e}"));
    // The root's `private import Lib::*` fed only the moved text: noted.
    assert!(
        report.findings.iter().all(|f| f.contains("import")),
        "{:?}",
        report.findings
    );
    let unit = |name: &str| {
        s.units()
            .find(|(_, n, _)| *n == name)
            .map(|(_, _, t)| t.to_string())
            .unwrap_or_else(|| panic!("no unit {name}"))
    };
    let r = unit("models/r.sysml");
    // The root keeps its own members and re-exports the moved packages.
    assert!(!r.contains("package A"), "{r}");
    assert!(r.contains("    part r : A::X;\n"), "{r}");
    assert!(r.contains("    public import A;\n"), "{r}");
    assert!(r.contains("    public import B;\n"), "{r}");
    // Moved text is dedented and outward references are spelled in full;
    // references inside the moved package stay as written.
    let a = unit("models/r/A.sysml");
    assert_eq!(
        a,
        "package A {\n    part def X;\n    part t : Lib::Thing;\n    part b : R::B::Y;\n}\n"
    );
    let b = unit("models/r/B.sysml");
    assert_eq!(b, "package B {\n    part def Y :> R::A::X;\n}\n");
    assert_eq!(s.resolved().unresolved_count(), before);
    // Qualified references through the root, from inside and outside,
    // still denote the same elements.
    let q = s.resolved().resolve_qualified("Q::q").unwrap();
    let x = s.resolved().resolve_qualified("A::X").unwrap();
    assert_eq!(s.resolved().typings(q), vec![x]);
    assert_eq!(s.resolved().resolve_qualified("R::A::X"), Some(x));
    assert_eq!(
        s.resolved().resolve_qualified("R::B::Y"),
        s.resolved().resolve_qualified("B::Y")
    );
}

#[test]
fn split_renames_a_colliding_package_and_aliases_it() {
    // `Lib` already exists at the root: the nested one is renamed and
    // the root keeps an alias, so `R::Lib::K` still resolves.
    let src = "package Lib { part def Thing; }
package R {
    package Lib { part def K; }
    part k : Lib::K;
}
package Q { part k : R::Lib::K; }
";
    let mut s = split_session(src);
    let root = s.resolved().resolve_qualified("R").unwrap();
    let plan = s
        .split_plan(
            root,
            &sysmlv2_transform::SplitOptions {
                naming: sysmlv2_transform::SplitNaming::Slug,
                directory: Some("out".into()),
                uri_units: false,
            },
        )
        .unwrap();
    assert_eq!(plan.entries.len(), 1);
    assert_eq!(plan.entries[0].new_name.as_deref(), Some("R Lib"));
    assert_eq!(plan.entries[0].unit, "out/R-Lib.sysml");
    let mut edit = s.edit();
    edit.split(&plan);
    edit.commit().unwrap_or_else(|e| panic!("{e}"));
    let r = s
        .units()
        .find(|(_, n, _)| *n == "models/r.sysml")
        .map(|(_, _, t)| t.to_string())
        .unwrap();
    assert!(r.contains("    public alias Lib for 'R Lib';\n"), "{r}");
    let moved = s
        .units()
        .find(|(_, n, _)| *n == "out/R-Lib.sysml")
        .map(|(_, _, t)| t.to_string())
        .unwrap();
    assert_eq!(moved, "package 'R Lib' { part def K; }\n");
    assert_eq!(s.resolved().unresolved_count(), 0);
    let k = s.resolved().resolve_qualified("'R Lib'::K").unwrap();
    assert_eq!(s.resolved().resolve_qualified("R::Lib::K"), Some(k));
}

#[test]
fn split_respells_a_renamed_package_naming_itself_and_keeps_its_own_imports() {
    // `Lib::K` written inside the nested `Lib` names the package itself:
    // under the new name it must follow. `Thing` resolves through the
    // package's own import, which moves with it: left as written.
    let src = "package Lib { part def Thing; }
package R {
    package Lib {
        private import $::Lib::*;
        part def K;
        part k : Lib::K;
        part k2 : R::Lib::K;
        part k3 : $::R::Lib::K;
        part t : Thing;
    }
}
";
    let mut s = split_session(src);
    let root = s.resolved().resolve_qualified("R").unwrap();
    let plan = s
        .split_plan(root, &sysmlv2_transform::SplitOptions::default())
        .unwrap();
    let mut edit = s.edit();
    edit.split(&plan);
    edit.commit().unwrap_or_else(|e| panic!("{e}"));
    let moved = s
        .units()
        .find(|(_, n, _)| *n == "models/r/R Lib.sysml")
        .map(|(_, _, t)| t.to_string())
        .unwrap();
    assert_eq!(
        moved,
        "package 'R Lib' {\n    private import $::Lib::*;\n    part def K;\n    part k : 'R Lib'::K;\n    part k2 : R::Lib::K;\n    part k3 : $::R::Lib::K;\n    part t : Thing;\n}\n"
    );
    assert_eq!(s.resolved().unresolved_count(), 0);
}

#[test]
fn split_prefixes_a_respelled_reference_the_moved_text_would_shadow() {
    // `A::X` and `Thing` respell to `R::A::X` and `Lib::Thing`, whose
    // first segments the moved package's own members `R` and `Lib` would
    // capture: both spellings start from the global root instead.
    let src = "package Lib { part def Thing; }
package R {
    private import Lib::*;
    package A { part def X; }
    package B {
        part def R;
        part def Lib;
        part def Y :> A::X;
        part t : Thing;
    }
}
";
    let mut s = split_session(src);
    let root = s.resolved().resolve_qualified("R").unwrap();
    let plan = s
        .split_plan(root, &sysmlv2_transform::SplitOptions::default())
        .unwrap();
    let mut edit = s.edit();
    edit.split(&plan);
    edit.commit().unwrap_or_else(|e| panic!("{e}"));
    let moved = s
        .units()
        .find(|(_, n, _)| *n == "models/r/B.sysml")
        .map(|(_, _, t)| t.to_string())
        .unwrap();
    assert_eq!(
        moved,
        "package B {\n    part def R;\n    part def Lib;\n    part def Y :> $::R::A::X;\n    part t : $::Lib::Thing;\n}\n"
    );
    assert_eq!(s.resolved().unresolved_count(), 0);
}

#[test]
fn split_plan_reads_the_extension_from_the_file_segment_only() {
    let src = "package R { package A { part def X; } }\n";
    let mut s =
        sysmlv2_transform::Session::from_sources(vec![("models.v2/r".into(), src.into())]).unwrap();
    let root = s.resolved().resolve_qualified("R").unwrap();
    let plan = s
        .split_plan(root, &sysmlv2_transform::SplitOptions::default())
        .unwrap();
    assert_eq!(plan.directory, "models.v2/r");
    assert_eq!(plan.entries[0].unit, "models.v2/r/A.sysml");
    let mut s = sysmlv2_transform::Session::from_sources(vec![(
        "k.kerml".into(),
        "package R { package 'A/B' { classifier X; } }\n".into(),
    )])
    .unwrap();
    let root = s.resolved().resolve_qualified("R").unwrap();
    let plan = s
        .split_plan(root, &sysmlv2_transform::SplitOptions::default())
        .unwrap();
    // A path separator in a name never nests the file; the dialect's
    // extension carries over.
    assert_eq!(plan.entries[0].unit, "k/A-B.kerml");
}

#[test]
fn split_keeps_global_rooted_references_global() {
    // Inside B a member named `R` shadows the root package, so the
    // reference into A is written from the global root; the hoist must
    // not strip that prefix, which would make it denote the local `R`.
    let src = "package R {
    package A { part def X; }
    package B {
        part def R { part def X; }
        part x : $::R::A::X;
        part y : R::X;
    }
}
";
    let mut s = split_session(src);
    let root = s.resolved().resolve_qualified("R").unwrap();
    let plan = s
        .split_plan(root, &sysmlv2_transform::SplitOptions::default())
        .unwrap();
    let mut edit = s.edit();
    edit.split(&plan);
    edit.commit().unwrap_or_else(|e| panic!("{e}"));
    let b = s
        .units()
        .find(|(_, n, _)| *n == "models/r/B.sysml")
        .map(|(_, _, t)| t.to_string())
        .unwrap();
    assert!(b.contains("    part x : $::R::A::X;\n"), "{b}");
    assert!(b.contains("    part y : R::X;\n"), "{b}");
    let x = s.resolved().resolve_qualified("B::x").unwrap();
    let ax = s.resolved().resolve_qualified("A::X").unwrap();
    assert_eq!(s.resolved().typings(x), vec![ax]);
}

#[test]
fn split_dry_run_reports_the_new_units_as_splices_and_leaves_the_session() {
    let mut s = split_session(SPLIT_SRC);
    let root = s.resolved().resolve_qualified("R").unwrap();
    let plan = s
        .split_plan(root, &sysmlv2_transform::SplitOptions::default())
        .unwrap();
    let mut edit = s.edit();
    edit.split(&plan);
    let report = edit.check().unwrap_or_else(|e| panic!("{e}"));
    let new_a: String = report
        .splices
        .iter()
        .filter(|sp| sp.unit == "models/r/A.sysml")
        .map(|sp| sp.text.as_str())
        .collect();
    assert!(new_a.starts_with("package A {"), "{new_a}");
    assert_eq!(s.units().count(), 1, "a dry run adds no unit");
}

// ---------------------------------------------------------------------------
// lenient sources: drop the members that do not parse, keep the rest
// ---------------------------------------------------------------------------

fn lenient(src: &str) -> sysmlv2_transform::LenientSources {
    sysmlv2_transform::lenient_sources(&[("p.sysml".into(), src.into())])
}

/// Every record slices the original text it names; the repaired text
/// builds a session.
fn assert_lenient_records(src: &str, r: &sysmlv2_transform::LenientSources) {
    for d in &r.dropped {
        assert_eq!(&src[d.start as usize..d.end as usize], d.text, "{d:?}");
    }
    assert!(r.unrepaired.is_empty(), "{:?}", r.unrepaired);
    // The records account for every line break the repair took or added.
    let removed: usize = r.dropped.iter().map(|d| d.lines_removed as usize).sum();
    let added: usize = r
        .dropped
        .iter()
        .map(|d| d.inserted.matches('\n').count())
        .sum();
    let repaired = &r.sources[0].1;
    assert_eq!(
        src.matches('\n').count() - removed + added,
        repaired.matches('\n').count(),
        "{:?}",
        r.dropped
    );
    sysmlv2_transform::Session::from_sources(r.sources.clone()).expect("repaired text parses");
}

#[test]
fn lenient_sources_drop_only_the_members_that_carry_parse_errors() {
    let src = "package P {\n    part def A;\n    part def B {\n        part x : ;\n        part ok : A;\n    }\n    part a : A;\n}\n";
    let r = lenient(src);
    assert_eq!(r.sources.len(), 1);
    assert_eq!(
        r.sources[0].1,
        "package P {\n    part def A;\n    part def B {\n        part ok : A;\n    }\n    part a : A;\n}\n"
    );
    assert_eq!(r.dropped.len(), 1, "{:?}", r.dropped);
    let d = &r.dropped[0];
    assert_eq!(
        (d.unit.as_str(), d.line, d.col, d.end_line, d.end_col),
        ("p.sysml", 4, 9, 4, 19)
    );
    assert_eq!(d.text, "part x : ;");
    assert!(d.inserted.is_empty());
    // The whole line went, one line break with it.
    assert_eq!((d.lines_removed, d.whole_lines), (1, true));
    assert!(d.message.contains("expected"), "{}", d.message);
    assert_lenient_records(src, &r);
    // Clean sources come back untouched with nothing dropped.
    let clean = "package Q { part def C; }\n";
    let r2 = lenient(clean);
    assert_eq!(r2.sources[0].1, clean);
    assert!(r2.dropped.is_empty() && r2.unrepaired.is_empty());
}

#[test]
fn lenient_sources_drop_stray_closers_outside_any_member() {
    let src = "package P { part def A; }\n}}}\npackage Q { part def B; }\n";
    let r = lenient(src);
    assert_lenient_records(src, &r);
    assert_eq!(
        r.sources[0].1,
        "package P { part def A; }\npackage Q { part def B; }\n"
    );
    // Three closers on one line: the parser reports two per round, so
    // the first two go together and the last goes with the line break.
    let texts: Vec<&str> = r.dropped.iter().map(|d| d.text.as_str()).collect();
    assert_eq!(texts, ["}}", "}"]);
    assert_eq!((r.dropped[0].line, r.dropped[0].col), (2, 1));
    assert_eq!(
        (r.dropped[0].lines_removed, r.dropped[0].whole_lines),
        (0, false)
    );
    assert_eq!(
        (r.dropped[1].lines_removed, r.dropped[1].whole_lines),
        (1, true)
    );
}

#[test]
fn lenient_sources_recover_a_failed_member_the_parser_skipped() {
    // A stray statement at package level has no member node: its text is
    // recovered from the tokens, and the package keeps its other members.
    let src = "package P {\n    part def A;\n    foo bar;\n    part def C;\n}\n";
    let r = lenient(src);
    assert_lenient_records(src, &r);
    assert_eq!(
        r.sources[0].1,
        "package P {\n    part def A;\n    part def C;\n}\n"
    );
    let texts: Vec<&str> = r.dropped.iter().map(|d| d.text.as_str()).collect();
    assert_eq!(texts, ["foo bar;"]);
    // Inside a state's sub-action body as well.
    let src = "state def S { do action a { part q : ; part r; } }\n";
    let r = lenient(src);
    assert_lenient_records(src, &r);
    assert_eq!(r.sources[0].1, "state def S { do action a {  part r; } }\n");
    assert_eq!(r.dropped[0].text, "part q : ;");
}

#[test]
fn lenient_sources_keep_records_exact_when_cuts_enclose_earlier_ones() {
    // `x` fails inside `B`, and `B` itself then fails on `foo bar`: the
    // whole of `B` goes in a later round, and every record still slices
    // the original text.
    let src = "package P {\n    part def B {\n        part x : ;\n        foo bar\n    }\n    part y : ;\n}\n";
    let r = lenient(src);
    assert_lenient_records(src, &r);
    assert!(
        r.dropped.iter().any(|d| d.text == "part y : ;"),
        "{:?}",
        r.dropped
    );
    assert!(
        r.sources[0].1.starts_with("package P {\n"),
        "{}",
        r.sources[0].1
    );
    assert!(!r.sources[0].1.contains("foo bar"), "{}", r.sources[0].1);
}

#[test]
fn lenient_sources_cut_only_the_member_when_it_shares_a_line() {
    let src = "package P { part def A; part x : ; part def C; }\n";
    let r = lenient(src);
    assert_lenient_records(src, &r);
    assert_eq!(r.sources[0].1, "package P { part def A;  part def C; }\n");
    assert_eq!((r.dropped[0].line, r.dropped[0].col), (1, 25));
    assert_eq!(
        (r.dropped[0].lines_removed, r.dropped[0].whole_lines),
        (0, false)
    );
    // A member missing its `;` is the one that goes: the parser kept it
    // and reported a zero-width error at its end, so its neighbour stays.
    let src = "package P {\n    part x : Foo\n    part y;\n    part def C;\n}\n";
    let r = lenient(src);
    assert_lenient_records(src, &r);
    assert_eq!(
        r.sources[0].1,
        "package P {\n    part y;\n    part def C;\n}\n"
    );
    assert_eq!(r.dropped[0].text, "part x : Foo");
    assert_eq!(
        (r.dropped[0].lines_removed, r.dropped[0].whole_lines),
        (1, true)
    );
    // Two broken members on one line leave no blank line behind.
    let src = "package P {\n    part x : ; part y : ;\n    part def C;\n}\n";
    let r = lenient(src);
    assert_lenient_records(src, &r);
    assert_eq!(r.sources[0].1, "package P {\n    part def C;\n}\n");
}

#[test]
fn lenient_sources_close_bodies_left_open_at_the_end() {
    let src = "package P {\n    part def A;\n";
    let r = lenient(src);
    assert_lenient_records(src, &r);
    assert_eq!(r.sources[0].1, "package P {\n    part def A;\n}\n");
    assert_eq!(r.dropped.len(), 1);
    let d = &r.dropped[0];
    assert_eq!(
        (d.start, d.end, d.text.as_str(), d.inserted.as_str()),
        (src.len() as u32, src.len() as u32, "", "}\n")
    );
    assert_eq!((d.line, d.col), (3, 1));
    assert!(d.message.contains("end of input"), "{}", d.message);
    // Without a trailing line break the closer starts a new line, and a
    // nested body left open gets both closers.
    let src = "package P {\n    part def A {\n        part x;";
    let r = lenient(src);
    assert_lenient_records(src, &r);
    assert_eq!(
        r.sources[0].1,
        "package P {\n    part def A {\n        part x;\n}\n}\n"
    );
}

#[test]
fn lenient_sources_handle_kerml_crlf_and_many_errors() {
    let src = "package P {\n    class A;\n    feature x : ;\n    class C;\n}\n";
    let r = sysmlv2_transform::lenient_sources(&[("p.kerml".into(), src.into())]);
    assert!(r.unrepaired.is_empty(), "{:?}", r.unrepaired);
    assert_eq!(
        r.sources[0].1,
        "package P {\n    class A;\n    class C;\n}\n"
    );
    assert_eq!(r.dropped[0].text, "feature x : ;");
    assert_eq!((r.dropped[0].line, r.dropped[0].col), (3, 5));
    let src = "package P {\r\n    part def A;\r\n    part x : ;\r\n}\r\n";
    let r = lenient(src);
    assert_lenient_records(src, &r);
    assert_eq!(r.sources[0].1, "package P {\r\n    part def A;\r\n}\r\n");
    // Many broken members repair in a handful of rounds, all recorded.
    let mut src = String::from("package P {\n");
    for i in 0..100 {
        src.push_str("    part x");
        src.push_str(&i.to_string());
        src.push_str(" : ;\n");
    }
    src.push_str("    part def Z;\n}\n");
    let r = lenient(&src);
    assert_lenient_records(&src, &r);
    assert_eq!(r.dropped.len(), 100);
    assert_eq!(r.sources[0].1, "package P {\n    part def Z;\n}\n");
}

#[test]
fn lenient_sources_keep_unit_order_and_name_units_that_stay_broken() {
    let r = sysmlv2_transform::lenient_sources(&[
        ("a.sysml".into(), "package A { part x : ; }\n".into()),
        ("b.sysml".into(), "package B { part def Y; }\n".into()),
        ("c.sysml".into(), "package C {\n    part x : ;\n".into()),
    ]);
    let names: Vec<&str> = r.sources.iter().map(|(n, _)| n.as_str()).collect();
    assert_eq!(names, ["a.sysml", "b.sysml", "c.sysml"]);
    assert_eq!(r.sources[1].1, "package B { part def Y; }\n");
    assert_eq!(r.sources[2].1, "package C {\n}\n");
    assert!(
        r.dropped
            .iter()
            .all(|d| d.unit == "a.sysml" || d.unit == "c.sysml")
    );
    assert!(r.unrepaired.is_empty(), "{:?}", r.unrepaired);
    // A unit that is nothing but a broken statement repairs to nothing.
    let r = sysmlv2_transform::lenient_sources(&[("d.sysml".into(), "package".into())]);
    assert_eq!(r.sources[0].1, "");
    assert_eq!(r.dropped[0].text, "package");
    assert!(r.unrepaired.is_empty(), "{r:?}");
}

#[test]
fn lenient_sources_drop_a_stray_opener_alone() {
    // A diagnostic sitting on a brace names that brace: it goes alone,
    // and the package after it stays.
    let src = "package P { part def A; }\n{\npackage Q { part def B; }\n";
    let r = lenient(src);
    assert_lenient_records(src, &r);
    assert_eq!(
        r.sources[0].1,
        "package P { part def A; }\npackage Q { part def B; }\n"
    );
    let texts: Vec<&str> = r.dropped.iter().map(|d| d.text.as_str()).collect();
    assert_eq!(texts, ["{"]);
}

#[test]
fn lenient_sources_keep_healthy_siblings_of_a_member_missing_its_terminator() {
    // The parser keeps a member that lacks its `;` and reports a
    // zero-width error at its end; the repair must charge that member,
    // never the sibling after it, or the cut cascades through the unit.
    let src = "package P {\n    action def Act {\n        while c {\n            action a;\n        } until ;\n        action b;\n    }\n}\n";
    let r = lenient(src);
    assert_lenient_records(src, &r);
    assert!(r.sources[0].1.contains("action b;"), "{}", r.sources[0].1);
    assert!(
        r.sources[0].1.contains("action def Act {"),
        "{}",
        r.sources[0].1
    );
    assert!(r.dropped.len() <= 2, "{:?}", r.dropped);
    let src =
        "package P {\n    attribute f = {in a; a + 1} foo;\n    part def C;\n    part def D;\n}\n";
    let r = lenient(src);
    assert_lenient_records(src, &r);
    assert_eq!(
        r.sources[0].1,
        "package P {\n    part def C;\n    part def D;\n}\n"
    );
    let src = "package P { part def A; } part x : A   \n\n";
    let r = lenient(src);
    assert_lenient_records(src, &r);
    assert!(
        r.sources[0].1.starts_with("package P { part def A; }"),
        "{}",
        r.sources[0].1
    );
    assert_eq!(r.dropped[0].text, "part x : A");
    // A failed member whose header holds an expression body goes as one
    // record, from its first token through the body it opens.
    let src =
        "package P {\n    part x : A = {1} foo {\n        part a;\n    }\n    part def C;\n}\n";
    let r = lenient(src);
    assert_lenient_records(src, &r);
    assert_eq!(r.sources[0].1, "package P {\n    part def C;\n}\n");
    assert_eq!(r.dropped.len(), 1, "{:?}", r.dropped);
}

#[test]
fn lenient_sources_repair_a_unit_left_open_by_an_unterminated_literal() {
    // The literal swallows the rest of the unit; the failed member goes
    // from its start to the end, and the package gets its closer back.
    let src =
        "package P {\n    part def A;\n    attribute b = \"unterminated;\n    part def C;\n}\n";
    let r = lenient(src);
    assert_lenient_records(src, &r);
    assert_eq!(r.sources[0].1, "package P {\n    part def A;\n}\n");
    assert!(
        r.dropped[0]
            .text
            .starts_with("attribute b = \"unterminated;"),
        "{:?}",
        r.dropped
    );
    assert_eq!(r.dropped[1].inserted, "}\n");
    let src = "package P {\n    part def A;\n    /* open\n}\n";
    let r = lenient(src);
    assert_lenient_records(src, &r);
    assert_eq!(r.sources[0].1, "package P {\n    part def A;\n}\n");
    // Stray closers cut one round at a time still converge.
    let src = "package P { part def A; }\n}}\npackage Q { part def B; }\n";
    let r = lenient(src);
    assert_lenient_records(src, &r);
    assert_eq!(
        r.sources[0].1,
        "package P { part def A; }\npackage Q { part def B; }\n"
    );
}

#[test]
fn lenient_sources_drop_a_stray_opener_inside_a_body() {
    // The stray `{` is closed by the package's own `}`, which leaves the
    // package open at the end: the brace goes alone, the members stay,
    // and the closer the first round would have appended is not needed.
    let src = "package P {\n    part def A;\n    {\n    part def C;\n}\n";
    let r = lenient(src);
    assert_lenient_records(src, &r);
    assert_eq!(
        r.sources[0].1,
        "package P {\n    part def A;\n    part def C;\n}\n"
    );
    let texts: Vec<&str> = r
        .dropped
        .iter()
        .filter(|d| !d.text.is_empty())
        .map(|d| d.text.as_str())
        .collect();
    assert_eq!(texts, ["{"]);
}

/// A fully qualified reference spelled through a renamed ancestor
/// (`'A B'::X`) is respelled at the ancestor segment and verified
/// through the batch's correspondence map, with an unrelated rename in
/// flight alongside.
#[test]
fn batch_respells_ancestor_qualified_references() {
    let src = "package 'A B' {
    part def X;
}
package Q {
    part def other_def;
    part x : 'A B'::X;
    part o : other_def;
}
";
    let mut s = session(src);
    let ab = s.resolved().resolve_qualified("'A B'").unwrap();
    let other = s.resolved().resolve_qualified("Q::other_def").unwrap();
    let mut edit = s.edit();
    edit.rename(ab, "AB");
    edit.rename(other, "OtherDef");
    let report = edit.commit().expect("legal batch must commit");
    assert!(report.findings.is_empty(), "{:?}", report.findings);
    let out = text(&s);
    assert!(out.contains("package AB {"), "{out}");
    assert!(out.contains("part x : AB::X;"), "{out}");
    assert!(out.contains("part o : OtherDef;"), "{out}");
    assert_eq!(s.resolved().unresolved_count(), 0);
    assert!(s.resolved().resolve_qualified("AB::X").is_some());
}

/// A rename whose new name a sibling already carries would make every
/// qualified reference to either ambiguous. By default the batch
/// refuses up front, naming the clash; under the skip policy the
/// colliding rename is dropped and reported while the rest commits.
#[test]
fn colliding_rename_refuses_or_is_skipped_with_a_finding() {
    let src = "package P {
    part def Foo;
    part def foo;
    part def bar;
    part a : P::Foo;
    part b : P::foo;
}
";
    let mut s = session(src);
    let foo = s.resolved().resolve_qualified("P::foo").unwrap();
    let bar = s.resolved().resolve_qualified("P::bar").unwrap();

    let mut edit = s.edit();
    edit.rename(foo, "Foo");
    edit.rename(bar, "Bar");
    let err = edit.commit().expect_err("sibling clash refuses");
    match err {
        TransformError::NameTaken { name, existing } => {
            assert_eq!(name, "Foo");
            assert_eq!(existing, "P::Foo");
        }
        other => panic!("{other}"),
    }
    assert_eq!(text(&s), src);

    let mut edit = s.edit();
    edit.skip_colliding_renames();
    edit.rename(foo, "Foo");
    edit.rename(bar, "Bar");
    let report = edit.commit().expect("the rest of the batch commits");
    assert_eq!(report.findings.len(), 1, "{:?}", report.findings);
    assert!(
        report.findings[0].contains("rename of `P::foo` to `Foo` skipped")
            && report.findings[0].contains("`P::Foo` is already named `Foo`"),
        "{}",
        report.findings[0]
    );
    let out = text(&s);
    assert!(out.contains("part def foo;"), "{out}");
    assert!(out.contains("part def Bar;"), "{out}");
    assert!(out.contains("part b : P::foo;"), "{out}");
    assert_eq!(s.resolved().unresolved_count(), 0);
}

/// Two renames in one batch claiming the same name in one owner clash
/// with each other: the second is the one dropped. A batch that is
/// nothing but dropped renames leaves the session untouched.
#[test]
fn renames_claiming_one_name_clash_within_the_batch() {
    let src = "package P {
    part def foo_a;
    part def foo_b;
}
";
    let mut s = session(src);
    let a = s.resolved().resolve_qualified("P::foo_a").unwrap();
    let b = s.resolved().resolve_qualified("P::foo_b").unwrap();
    let mut edit = s.edit();
    edit.skip_colliding_renames();
    edit.rename(a, "Foo");
    edit.rename(b, "Foo");
    let report = edit.commit().expect("commits");
    assert_eq!(report.findings.len(), 1, "{:?}", report.findings);
    assert!(
        report.findings[0].contains("rename of `P::foo_b` to `Foo` skipped")
            && report.findings[0].contains("already renames its sibling `P::foo_a` to `Foo`"),
        "{}",
        report.findings[0]
    );
    let out = text(&s);
    assert!(
        out.contains("part def Foo;") && out.contains("part def foo_b;"),
        "{out}"
    );

    // Swapping two sibling names is not a clash: both old names leave.
    let foo = s.resolved().resolve_qualified("P::Foo").unwrap();
    let b = s.resolved().resolve_qualified("P::foo_b").unwrap();
    let mut edit = s.edit();
    edit.rename(foo, "foo_b");
    edit.rename(b, "Foo");
    edit.commit().expect("a swap commits");

    // Only a dropped rename: nothing planned, nothing changed.
    let before = text(&s);
    let b = s.resolved().resolve_qualified("P::Foo").unwrap();
    let mut edit = s.edit();
    edit.skip_colliding_renames();
    edit.rename(b, "foo_b");
    let report = edit.commit().expect("an all-dropped batch reports");
    assert_eq!(report.findings.len(), 1);
    assert!(report.splices.is_empty());
    assert_eq!(text(&s), before);
}

#[test]
fn split_plan_spells_uri_units_as_the_editor_does() {
    // Uri-named units: kept names percent-encode everything outside the
    // unreserved set (after the path-separator repair), slugs stay
    // plain; the directory comes from the uri stem.
    let src = "package R {\n    package 'a/b%c é~' { part def K; }\n    package Plain { part def P; }\n}\n";
    let mut s = sysmlv2_transform::Session::from_sources(vec![(
        "file:///w/models/r.sysml".into(),
        src.into(),
    )])
    .unwrap();
    let root = s.resolved().resolve_qualified("R").unwrap();
    let plan = s
        .split_plan(
            root,
            &sysmlv2_transform::SplitOptions {
                uri_units: true,
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(plan.directory, "file:///w/models/r");
    let units: Vec<&str> = plan.entries.iter().map(|e| e.unit.as_str()).collect();
    assert_eq!(
        units,
        [
            "file:///w/models/r/a-b%25c%20%C3%A9~.sysml",
            "file:///w/models/r/Plain.sysml"
        ]
    );
    let plan = s
        .split_plan(
            root,
            &sysmlv2_transform::SplitOptions {
                naming: sysmlv2_transform::SplitNaming::Slug,
                uri_units: true,
                ..Default::default()
            },
        )
        .unwrap();
    assert_eq!(
        plan.entries[0].unit,
        "file:///w/models/r/a-b-c-%C3%A9.sysml"
    );
}

#[test]
fn set_redefined_feature_and_remove_feature_value() {
    // A retarget respells the first written target in place — a name or a
    // chain — and removing a value takes its operator (and `default`)
    // with it; both in one batch with a value change.
    let src = "package P {
    attribute def Mass;
    part def Chassis { attribute mass : Mass; attribute twin : Mass default 1; }
    part def Crawler { part chassis : Chassis; attribute total : Mass; }
    part med : Crawler {
        attribute :>> chassis.mass = 2;
        attribute :>> total default = 3;
        attribute :>> chassis.twin := 4;
        attribute x : Mass = 5 { doc /* = 5 */ }
    }
}
";
    let mut s = session(src);
    let med = s.resolved().resolve_qualified("P::med").unwrap();
    let rows = s.resolved().owned_members(med);
    let mut edit = s.edit();
    edit.set_redefined_feature(rows[0], "chassis.twin");
    edit.set_feature_value(rows[0], "6");
    edit.set_redefined_feature(rows[1], "chassis.mass");
    edit.remove_feature_value(rows[1]);
    edit.remove_feature_value(rows[2]);
    edit.remove_feature_value(rows[3]);
    edit.commit().expect("commit");
    let out = text(&s);
    assert!(out.contains("attribute :>> chassis.twin = 6;"), "{out}");
    assert!(out.contains("attribute :>> chassis.mass;"), "{out}");
    assert!(out.contains("attribute :>> chassis.twin;"), "{out}");
    assert!(
        out.contains("attribute x : Mass { doc /* = 5 */ }"),
        "{out}"
    );
    // a target that is no name or chain (or more than one member's worth of text), and a row that redefines
    // nothing, are refused
    let med = s.resolved().resolve_qualified("P::med").unwrap();
    let rows = s.resolved().owned_members(med);
    for bad in [
        "a b",
        "a; attribute b",
        "",
        "a.b {",
        "a = 3",
        "a : Mass",
        "a :>> b",
        "a :> b",
        "a [1]",
        "a, b",
    ] {
        let mut edit = s.edit();
        edit.set_redefined_feature(rows[0], bad);
        assert!(edit.commit().is_err(), "{bad}");
    }
    let mut edit = s.edit();
    edit.set_redefined_feature(rows[3], "total");
    assert!(edit.commit().is_err());
    let mut edit = s.edit();
    edit.remove_feature_value(rows[3]);
    assert!(edit.commit().is_err());
}

#[test]
fn set_redefined_feature_takes_the_redefinition_not_another_chain() {
    // A subsetting chain written ahead of the redefinition is not the
    // target; a row with a subsetting chain and no redefinition has none.
    let src = "package P {
    attribute def Mass;
    part def Chassis { attribute mass : Mass; attribute twin : Mass; }
    part def Crawler { part chassis : Chassis; attribute total : Mass; }
    part med : Crawler {
        attribute a :> chassis.twin :>> total;
        attribute b :> chassis.twin;
        attribute :>> chassis . mass = // note
            3;
        attribute d : Mass default := 4;
        attribute e : Mass := (5) { doc /* kept */ }
    }
}
";
    let mut s = session(src);
    let med = s.resolved().resolve_qualified("P::med").unwrap();
    let rows = s.resolved().owned_members(med);
    let mut edit = s.edit();
    edit.set_redefined_feature(rows[0], "chassis.mass");
    edit.set_redefined_feature(rows[2], "chassis.twin");
    edit.remove_feature_value(rows[2]);
    edit.remove_feature_value(rows[3]);
    edit.remove_feature_value(rows[4]);
    edit.commit().expect("commit");
    let out = text(&s);
    assert!(
        out.contains("attribute a :> chassis.twin :>> chassis.mass;"),
        "{out}"
    );
    assert!(out.contains("attribute :>> chassis.twin;"), "{out}");
    assert!(out.contains("attribute d : Mass;"), "{out}");
    assert!(
        out.contains("attribute e : Mass { doc /* kept */ }"),
        "{out}"
    );
    let med = s.resolved().resolve_qualified("P::med").unwrap();
    let rows = s.resolved().owned_members(med);
    let mut edit = s.edit();
    edit.set_redefined_feature(rows[1], "total");
    assert!(edit.commit().is_err());
}

#[test]
fn set_feature_value_goes_ahead_of_a_body() {
    let src = "package P {
    part def V {
        attribute x [1] {
            doc /* keep this body */
        }
        attribute y { doc /* d */ }
    }
}
";
    let mut s = session(src);
    let x = s.resolved().resolve_qualified("P::V::x").unwrap();
    let y = s.resolved().resolve_qualified("P::V::y").unwrap();
    let mut edit = s.edit();
    edit.set_feature_value(x, "3");
    edit.set_feature_value(y, "4");
    edit.commit().expect("commit");
    let out = text(&s);
    assert!(
        out.contains("attribute x [1] = 3 {\n            doc /* keep this body */\n        }"),
        "{out}"
    );
    assert!(out.contains("attribute y = 4 { doc /* d */ }"), "{out}");

    // a note between the declaration and its body, or its `;`, keeps the value out of the note
    let src = "package P {
    part def V {
        attribute x // x
        { doc /* d */ }
        attribute y // y
        ;
    }
}
";
    let mut s = session(src);
    let x = s.resolved().resolve_qualified("P::V::x").unwrap();
    let y = s.resolved().resolve_qualified("P::V::y").unwrap();
    let mut edit = s.edit();
    edit.set_feature_value(x, "3");
    edit.set_feature_value(y, "4");
    edit.commit().expect("commit");
    let out = text(&s);
    assert!(
        out.contains("attribute x = 3 // x\n        { doc /* d */ }"),
        "{out}"
    );
    assert!(out.contains("attribute y = 4 // y\n        ;"), "{out}");
}

/// The comment and documentation members of `owner`, in written order.
fn annotations(s: &mut Session, owner: &str) -> Vec<sysmlv2_transform::ElementRef> {
    let owner = s.resolved().resolve_qualified(owner).unwrap();
    let members = s.resolved().owned_members(owner);
    members
        .into_iter()
        .filter(|&m| matches!(s.resolved().element_type(m), "Comment" | "Documentation"))
        .collect()
}

#[test]
fn set_comment_body_rewrites_only_the_body_token() {
    // The keyword, the name, the `about` list, the locale and a note
    // ahead of the body stay as written; one line goes inline, several
    // as a guttered block under the line the body opens on.
    let src = "package P {
    part def A {
        doc /* old doc */
        attribute x;
    }
    comment c about A, A::x locale \"en\" // why
        /* old
         * comment */
    /* bare */
    part q { doc
        /*
         * two
         * lines
         */
    }
}
";
    let mut s = session(src);
    let a = annotations(&mut s, "P::A");
    let p = annotations(&mut s, "P");
    let q = annotations(&mut s, "P::q");
    assert_eq!((a.len(), p.len(), q.len()), (1, 2, 1));
    let mut edit = s.edit();
    edit.set_comment_body(
        a[0],
        "Check the bulb rating\nagainst the battery.\n\n  indented",
    );
    edit.set_comment_body(p[0], "  one line  ");
    edit.set_comment_body(p[1], "");
    edit.set_comment_body(q[0], "*starred*");
    edit.commit().expect("commit");
    assert_eq!(
        text(&s),
        "package P {
    part def A {
        doc /*
         * Check the bulb rating
         * against the battery.
         *
         *   indented
         */
        attribute x;
    }
    comment c about A, A::x locale \"en\" // why
        /* one line */
    /* */
    part q { doc
        /*
         * *starred*
         */
    }
}
"
    );
    assert_eq!(s.resolved().unresolved_count(), 0);
    // what a reader sees reads back as what was set
    let shown: Vec<String> = annotations(&mut s, "P::A")
        .into_iter()
        .chain(annotations(&mut s, "P"))
        .chain(annotations(&mut s, "P::q"))
        .map(|e| {
            let (_, extent) = s.resolved().member_extent(e).unwrap();
            let src = text(&s);
            let token = &src[extent.start as usize..extent.end as usize];
            let body = &token[token.rfind("/*").unwrap() + 2..token.len() - 2];
            sysmlv2_model::json::doc_display_text(body)
        })
        .collect();
    assert_eq!(
        shown,
        [
            "Check the bulb rating\nagainst the battery.\n\n  indented",
            "one line",
            "",
            "*starred*"
        ]
    );
}

#[test]
fn set_comment_body_refuses_what_it_cannot_write() {
    let src = "package P {
    part def A { doc /* d */ attribute x; }
}
";
    let mut s = session(src);
    let doc = annotations(&mut s, "P::A")[0];
    let x = s.resolved().resolve_qualified("P::A::x").unwrap();
    let mut edit = s.edit();
    edit.set_comment_body(doc, "a */ b");
    assert!(matches!(
        edit.commit(),
        Err(TransformError::InvalidCommentBody { .. })
    ));
    let mut edit = s.edit();
    edit.set_comment_body(x, "not a comment");
    assert!(matches!(
        edit.commit(),
        Err(TransformError::NoCommentBody(_))
    ));
    assert_eq!(text(&s), src);
}

/// Text an edit is given is parsed in the notation of the unit it goes to:
/// KerML members into a `.kerml` unit, SysML members into any other.
#[test]
fn edits_take_kerml_text_in_a_kerml_unit() {
    const SRC: &str = "package K {
    classifier A {
        feature a;
        feature b;
    }
    classifier S :> A {
        feature :>> a;
    }
    class Old;
    feature g : A;
}
";
    let kerml = || Session::from_sources(vec![("k.kerml".into(), SRC.into())]).expect("parses");
    let at = |s: &mut Session, name: &str| {
        s.resolved()
            .resolve_qualified(name)
            .unwrap_or_else(|| panic!("{name} resolves"))
    };

    let mut s = kerml();
    let k = at(&mut s, "K");
    let mut edit = s.edit();
    edit.insert_member(k, "class B;");
    edit.insert_member(k, "feature f;");
    edit.insert_member(k, "classifier C :> A;");
    edit.insert_top_level("k.kerml", "class Top;");
    edit.commit()
        .expect("KerML members insert into a KerML unit");
    for name in ["K::B", "K::f", "K::C", "Top"] {
        at(&mut s, name);
    }

    let old = at(&mut s, "K::Old");
    let mut edit = s.edit();
    edit.replace_member(old, "struct New;");
    edit.commit()
        .expect("a KerML member replaces a KerML member");
    at(&mut s, "K::New");

    let g = at(&mut s, "K::g");
    let mut edit = s.edit();
    edit.set_feature_type(g, "B");
    edit.commit().expect("a type is set on a KerML feature");
    assert!(text(&s).contains("feature g : B;"), "{}", text(&s));

    let redefining = at(&mut s, "K::S::a");
    let mut edit = s.edit();
    edit.set_redefined_feature(redefining, "b");
    edit.commit()
        .expect("a redefinition is set in a KerML unit");
    assert!(text(&s).contains("feature :>> b;"), "{}", text(&s));

    // Each unit refuses the other notation's members.
    let mut s = kerml();
    let k = at(&mut s, "K");
    let mut edit = s.edit();
    edit.insert_member(k, "part def P;");
    assert!(matches!(
        edit.commit(),
        Err(TransformError::InvalidMember { .. })
    ));
    let mut s = session("package P { part def A; }\n");
    let p = at(&mut s, "P");
    let mut edit = s.edit();
    edit.insert_member(p, "classifier C :> A;");
    assert!(matches!(
        edit.commit(),
        Err(TransformError::InvalidMember { .. })
    ));
}
