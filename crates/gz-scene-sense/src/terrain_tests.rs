//! The audit over a terrain: a floor of 100 x 100 m and a yard of 10 x 10 m on it.

use std::sync::Arc;

use glam::{Vec2, Vec3};
use gz_fmt_object::Object as EditObject;
use gz_objlib::library::{Library, LibraryObject};
use gz_scene::class::ObjClass;
use gz_scene::model::{ObjData, Object, SceneState};
use gz_scene::objects::SceneObjectData;
use gz_scene::objects::terrain::{Terrains, references};
use gz_scene::pick::ScenePick;
use gz_terrain::{Base, Look, Looks, Spec, Terrain};

use crate::Scene;
use crate::audit::{AuditParams, audit};

/// A flat ground of 100 x 100 m at y = 0, made in memory.
fn ground_model() -> EditObject {
    let t = Terrain {
        centre: Vec3::ZERO,
        heading: 0.0,
        spec: Spec { size: Vec2::splat(100.0), cell: 4.0, base: Base::Height(0.0), ..Spec::default() },
    };
    let look = Look { texture: "ground\\grass".into(), ..Look::default() };
    t.mesh(&t.heights(None).expect("heights"), Looks::Table(&look))
}

fn scene(cut: bool) -> SceneState {
    let mut s = SceneState::default();
    s.insert(Object::new(
        ObjClass::SceneObject,
        "Floor",
        ObjData::SceneObject(SceneObjectData::library("ground\\flat")),
    ));
    let mut t = Object::new(
        ObjClass::Terrain,
        "Yard",
        ObjData::Terrain(Box::new(Spec {
            size: Vec2::splat(10.0),
            cell: 1.0,
            base: Base::Ground,
            edge: 0.0,
            edits: vec![gz_terrain::Edit::Flatten { at: Vec2::ZERO, radius: 2.0, falloff: 1.0, height: 2.0 }],
            cut,
            ..Spec::default()
        })),
    );
    t.xform.position = Vec3::new(0.0, 0.0, 0.0);
    s.insert(t);
    s
}

fn library(state: &SceneState) -> Arc<Library> {
    let lib = Arc::new(Library::new(Vec::new()));
    lib.add_provider(Arc::new(|k: &str| {
        (k == "ground\\flat").then(|| Arc::new(LibraryObject::provided(k, ground_model())))
    }));
    lib.add_scene_provider(Terrains::provider_over(Arc::new(state.clone()), Arc::downgrade(&lib)));
    assert!(lib.provided("ground\\flat").is_some());
    lib.prefetch(&references(state, &lib));
    lib
}

/// The audit's check of a terrain's border, on the scene below and on one that stands 3 m
/// above the ground it lies on.
#[test]
fn the_audit_finds_a_terrain_whose_border_stands_off_the_ground() {
    let run = |state: &SceneState| {
        let lib = library(state);
        let pick = ScenePick::build(state, &lib);
        let sc = Scene { state, lib: &lib, pick: &pick };
        let p = AuditParams { checks: Some(vec!["terrain_border".to_owned()]), ..AuditParams::default() };
        audit(&sc, &p, None).map(|a| a.findings).unwrap_or_default()
    };
    // its border lies on the ground: nothing to say
    assert!(run(&scene(false)).is_empty());
    // flat at 3 m over ground at 0: the border is a step
    let mut high = scene(false);
    let id = high.find_any("Yard").map(|o| o.id).expect("the terrain");
    let mut o = (**high.get(id).expect("the terrain")).clone();
    if let ObjData::Terrain(d) = &mut o.data {
        d.base = Base::Height(3.0);
        d.edits.clear();
    }
    high.remove(id);
    high.insert(o);
    let found = run(&high);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].code, "S211");
    assert!(found[0].text.starts_with("Yard's border stands 3.00 m off the ground"), "{}", found[0].text);
}

/// A terrain whose values make no model is named by the audit with the reason.
#[test]
fn the_audit_says_why_a_terrain_has_no_model() {
    let mut state = scene(false);
    let id = state.find_any("Yard").map(|o| o.id).expect("the terrain");
    let mut o = (**state.get(id).expect("the terrain")).clone();
    if let ObjData::Terrain(d) = &mut o.data {
        // one row where the grid has eleven
        d.rows = vec![vec![0.0; 3]];
    }
    state.remove(id);
    state.insert(o);
    let lib = library(&state);
    let pick = ScenePick::build(&state, &lib);
    let sc = Scene { state: &state, lib: &lib, pick: &pick };
    let found = audit(&sc, &AuditParams::default(), None).map(|a| a.findings).unwrap_or_default();
    let unmade: Vec<_> = found.iter().filter(|f| f.code == "S212").collect();
    assert_eq!(unmade.len(), 1, "{found:?}");
    assert!(
        unmade[0].text.starts_with("Yard has no model: rows holds 1 rows of 3 heights"),
        "{}",
        unmade[0].text
    );
}

/// A terrain is the module's own to the audit as it is to the build: read when nothing is
/// named, never told it will not ship; and one that wears the ground's look where no ground
/// is has no texture to wear.
#[test]
fn the_audit_reads_a_terrain_as_the_module_s_own_and_names_one_over_no_ground() {
    // on a level of the game (a base scene that has the floor): the terrain is not marked
    let state = scene(false);
    let lib = library(&state);
    let pick = ScenePick::build(&state, &lib);
    let sc = Scene { state: &state, lib: &lib, pick: &pick };
    let base: rustc_hash::FxHashSet<String> = ["floor".to_owned()].into_iter().collect();
    let found = audit(&sc, &AuditParams::default(), Some(&base)).map(|a| a.findings).unwrap_or_default();
    assert!(found.iter().all(|f| f.code != "S210" && f.code != "S213"), "{found:?}");
    // the same terrain with no ground under it
    let mut bare = scene(false);
    let floor = bare.find_any("Floor").map(|o| o.id).expect("the floor");
    bare.remove(floor);
    let lib = library(&bare);
    let pick = ScenePick::build(&bare, &lib);
    let sc = Scene { state: &bare, lib: &lib, pick: &pick };
    let found = audit(&sc, &AuditParams::default(), None).map(|a| a.findings).unwrap_or_default();
    let named: Vec<_> = found.iter().filter(|f| f.code == "S213").collect();
    assert_eq!(named.len(), 1, "{found:?}");
    assert!(named[0].text.starts_with("Yard takes the look of the ground"), "{}", named[0].text);
}

/// A thing that stands on a terrain is sound to the audit: it does not float, and it is not
/// "in" the terrain it stands on.
#[test]
fn a_thing_on_a_terrain_neither_floats_nor_stands_in_it() {
    let mut state = scene(true);
    let mut thing = Object::new(
        ObjClass::SceneObject,
        "thing",
        ObjData::SceneObject(SceneObjectData::library("ground\\flat")),
    );
    // a square of one metre lying on the yard's flat middle, 2 m up
    thing.xform.position = Vec3::new(0.0, 2.0, 0.0);
    thing.xform.scale = Vec3::splat(0.01);
    thing.marks.authored = true;
    state.insert(thing);
    let lib = library(&state);
    let pick = ScenePick::build(&state, &lib);
    let sc = Scene { state: &state, lib: &lib, pick: &pick };
    let p = AuditParams { objects: Some(vec!["thing".to_owned()]), ..AuditParams::default() };
    let found = audit(&sc, &p, None).map(|a| a.findings).unwrap_or_default();
    assert!(found.is_empty(), "{found:?}");
}
