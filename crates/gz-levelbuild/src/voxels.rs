//! The voxel terrain of a level of the module's own (`docs/assets/SCENE.md`; the game's
//! `VOXEL_TERRAIN.md`) as the build takes it: `level.voxels`, the ground the game starts with;
//! `build.ground`, the same ground for the light - fine near the static objects, coarse far from
//! them; and the AI map's nodes for every cell the ground may change in.

use std::sync::Arc;

use glam::{Vec2, Vec3};
use gz_fmt_level::{AiMapNode, AiParams, BuildGround, LevelGraph, NodeCover, export_changing_graph};
use gz_scene::math::Aabb;
use gz_scene::objects::voxels;
use gz_scene::{ObjClass, SceneState};
use gz_voxel::World;
use rayon::prelude::*;

use crate::fingerprint::GroundStamps;
use crate::prj::{Lookup, static_boxes};
use crate::{BuildError, Result, Stop};

/// The engine's word for "I load a level's `level.voxels`".
pub const VOXEL_TERRAIN: &str = gz_game::version::words::VOXEL_TERRAIN;
/// The first version of the game that does.
pub const FIRST_GAME: &str = "1.7.0";
/// The file of the ground in the level folder, and the light's.
pub const FILE: &str = "level.voxels";
pub const GROUND_FILE: &str = "build.ground";

/// The metres from a static object within which the ground is as fine as each level of detail, the
/// finest first; what is farther is of the level after the last.
const FINE: [f32; 3] = [8.0, 48.0, 160.0];
/// How far from a static object an edit of the ground still makes its light stale: metres at the
/// least, and the times the ground is high - a hill shades what is that far from it while the sun
/// stands 14 degrees and more over the horizon.
const LIGHT_REACH: f32 = 64.0;
const LIGHT_HEIGHTS: f32 = 4.0;
/// A node this near the ground stands on it: the game's own measure.
const ON_GROUND: f32 = 0.35;

/// Whether the scene has a voxel terrain the game would load.
#[must_use]
pub fn has(scene: &SceneState) -> bool {
    voxels::of(scene).is_some()
}

/// What the build reads of the ground, as numbers: all zero for a scene without one, or whose
/// ground is not made yet.
#[must_use]
pub fn stamps(scene: &SceneState, lib: &gz_objlib::library::Library) -> GroundStamps {
    let (Some((o, spec)), Some(world)) = (voxels::of(scene), lib.ground()) else {
        return GroundStamps::default();
    };
    let boxes = static_boxes(scene, &|n| lib.load(n).ok());
    let reach = Vec2::splat(light_reach(&world));
    let near: Vec<[Vec2; 2]> = boxes
        .iter()
        .map(|b| [Vec2::new(b.min.x, b.min.z) - reach, Vec2::new(b.max.x, b.max.z) + reach])
        .collect();
    let light = if near.is_empty() { 0 } else { world.stamp_near(spec, o.position(), &near) };
    GroundStamps { whole: world.stamp, light, objects: places_stamp(&boxes) }
}

/// The metres round a static object whose ground its light reads.
fn light_reach(world: &World) -> f32 {
    let b = world.bounds;
    LIGHT_REACH.max((b.hi[1] - b.lo[1]) * LIGHT_HEIGHTS)
}

/// Where the static objects stand, as a number: seen from above, in whatever order.
fn places_stamp(boxes: &[Aabb]) -> u64 {
    let mut all: Vec<[u32; 4]> =
        boxes.iter().map(|b| [b.min.x, b.min.z, b.max.x, b.max.z].map(f32::to_bits)).collect();
    all.sort_unstable();
    let mut h = crate::fingerprint::Stable::new();
    all.iter().flatten().for_each(|v| h.word(u64::from(*v)));
    h.finish()
}

/// Why the scene's voxel terrain cannot be built, each a sentence; `states`: the linked game says
/// [`VOXEL_TERRAIN`].
#[must_use]
pub fn refusals(scene: &SceneState, lib: &gz_objlib::library::Library, states: bool) -> Vec<String> {
    let Some((o, spec)) = voxels::of(scene) else { return Vec::new() };
    if !states {
        return vec![format!(
            "The voxel terrain '{}' needs a game that loads one: the linked game does not (it does not state the ability {VOXEL_TERRAIN}, which Dead Air: Refined {FIRST_GAME} has). Update the game, or take the terrain out of the scene.",
            o.name
        )];
    }
    if let Some(why) = lib.ground_missing() {
        return vec![format!("The voxel terrain '{}' makes no ground: {why}.", o.name)];
    }
    let Some(world) = lib.ground() else {
        return vec![format!("The voxel terrain '{}' has no ground yet: build again.", o.name)];
    };
    world
        .refused
        .iter()
        .map(|(i, why)| {
            let called =
                spec.edits.get(*i).map_or_else(|| format!("edit {}", i + 1), |e| voxels::called(*i, e));
            format!("The voxel terrain '{}': {called} is left out of the ground: {why}.", o.name)
        })
        .collect()
}

/// The files of the terrain: the game's and the light's.
pub fn files(
    scene: &SceneState,
    lib: Lookup<'_>,
    world: &World,
    stop: Stop<'_>,
) -> Result<Vec<(String, Vec<u8>)>> {
    let ground = light_ground(world, &static_boxes(scene, lib), stop)?;
    let file =
        world.file().map_err(|e| BuildError::new(format!("The voxel terrain could not be written: {e}")))?;
    Ok(vec![(FILE.to_owned(), file), (GROUND_FILE.to_owned(), ground.write())])
}

/// The ground as the light meets it: near the static objects `near` as the game draws it there,
/// coarser away from them.
pub fn light_ground(world: &World, near: &[Aabb], stop: Stop<'_>) -> Result<BuildGround> {
    let desc = world.field.desc();
    let coarsest = FINE.len() as u32;
    let distance = |lo: Vec2, hi: Vec2| {
        near.iter()
            .map(|b| {
                let gap = (Vec2::new(b.min.x, b.min.z) - hi).max(lo - Vec2::new(b.max.x, b.max.z));
                gap.max(Vec2::ZERO).length()
            })
            .fold(f32::MAX, f32::min)
    };
    let chunks = world.cover(coarsest, |level, lo, hi| distance(lo, hi) < FINE[level as usize - 1]);
    let faces: Vec<Vec<[Vec3; 3]>> = chunks
        .par_iter()
        .map(|&(level, x, z)| if stop() { Vec::new() } else { world.faces(level, x, z) })
        .collect();
    if stop() {
        return Err(BuildError::stopped());
    }
    // a coarse triangle stands for the ground of its cells
    let slack = desc.voxel * (1u32 << coarsest) as f32 * 0.75;
    Ok(BuildGround::of(faces.into_iter().flatten(), slack))
}

/// The level graph over the terrain: the AI map's nodes with their covers and a spare for every cell of the ground
/// none of them stands on.
pub fn level_graph(
    scene: &SceneState,
    world: &World,
    nodes: &[AiMapNode],
    covers: &[NodeCover],
    params: &AiParams,
    guid: [u8; 16],
) -> Result<LevelGraph> {
    let (o, spec) = voxels::of(scene).ok_or_else(|| BuildError::new("The scene has no voxel terrain."))?;
    let (lo, hi) = spec.room(o.position());
    let ground = gz_fmt_level::ChangingGround {
        room: gz_fmt_level::Aabb { min: lo, max: hi },
        height: &|x, z| world.field.height_at(x, z),
        on_ground: &|p| {
            (lo.x..=hi.x).contains(&p.x)
                && (lo.z..=hi.z).contains(&p.z)
                && world.field.floors(p.x, p.z, 0.0).iter().any(|y| (y - p.y).abs() < ON_GROUND)
        },
    };
    export_changing_graph(nodes, covers, params, guid, &ground).map_err(|e| BuildError::new(e.to_string()))
}

/// The terrain of the scene as the library holds it.
#[must_use]
pub fn world(scene: &SceneState, lib: &gz_objlib::library::Library) -> Option<Arc<World>> {
    has(scene).then(|| lib.ground()).flatten()
}

/// The static objects a scene without one has in the place of their box: the middle of its terrain.
#[must_use]
pub fn middle(scene: &SceneState) -> Option<Vec3> {
    scene.of_class(ObjClass::Voxel).next().map(|o| o.position())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::Step;
    use gz_scene::{ObjData, Object};
    use gz_voxel::{Edit, Op, Place, Spec, Voxels};

    const MIDDLE: Vec3 = Vec3::new(0.0, 10.0, 0.0);

    /// The linked game's library, where the tests are told of a game.
    fn voxels() -> Option<Arc<Voxels>> {
        let root = std::env::var_os("GRIZZLY_TEST_GAME")?;
        Voxels::of_game(std::path::Path::new(&root)).ok()
    }

    fn spec(side: f32) -> Spec {
        let mut s = Spec { size: Vec2::splat(side), ..Spec::default() };
        s.materials = gz_scene::objects::voxels::start().materials;
        s.edits = vec![Arc::new(Edit::new(
            Op::Raise { amount: 6.0 },
            Place::Round { at: Vec3::new(40.0, 0.0, 40.0), radius: 10.0 },
        ))];
        s
    }

    fn raised(x: f32, z: f32) -> Arc<Edit> {
        let place = Place::Round { at: Vec3::new(x, 0.0, z), radius: 5.0 };
        Arc::new(Edit::new(Op::Raise { amount: 1.0 }, place))
    }

    #[test]
    fn the_light_meets_a_fine_ground_near_the_objects_and_a_coarse_one_far_from_them() {
        let Some(v) = voxels() else { return };
        let world = v.make(&spec(768.0), MIDDLE, None).unwrap();
        let house = Aabb::new(Vec3::new(-5.0, 9.0, -5.0), Vec3::new(5.0, 16.0, 5.0));
        let near = light_ground(&world, &[house], crate::NEVER).unwrap();
        let far = light_ground(&world, &[], crate::NEVER).unwrap();
        assert!(far.tris.len() * 2 < near.tris.len(), "{} {}", far.tris.len(), near.tris.len());
        // both cover all of it, each triangle as near the ground as it says
        for g in [&near, &far] {
            let area: f32 = g.faces().map(|f| ((f[1] - f[0]).cross(f[2] - f[0]) * 0.5).y.abs()).sum();
            assert!((area - 768.0 * 768.0).abs() < 768.0, "{area}");
            for f in g.faces() {
                let p = (f[0] + f[1] + f[2]) / 3.0;
                assert!((world.field.height_at(p.x, p.z) - p.y).abs() <= g.slack, "{p}");
                assert!((f[1] - f[0]).cross(f[2] - f[0]).y > 0.0, "a face of the ground looks up");
            }
        }
    }

    #[test]
    fn an_edit_far_from_the_objects_leaves_their_light_as_it_is() {
        let Some(v) = voxels() else { return };
        let near = [[Vec2::splat(-70.0), Vec2::splat(70.0)]];
        let stamp = |s: &Spec| v.make(s, MIDDLE, None).unwrap().stamp_near(s, MIDDLE, &near);
        let mut s = spec(512.0);
        let first = stamp(&s);
        s.edits.push(raised(200.0, 200.0));
        assert_eq!(stamp(&s), first, "far from them");
        let mut painted = Edit::new(
            Op::Paint { strength: 1.0, seed: 0, file: None },
            Place::Round { at: Vec3::ZERO, radius: 9.0 },
        );
        painted.material = Some(s.materials[0].name.clone());
        s.edits.push(Arc::new(painted));
        assert_eq!(stamp(&s), first, "a material throws no shadow");
        s.edits.push(raised(60.0, 0.0));
        assert_ne!(stamp(&s), first, "beside them");
    }

    #[test]
    fn a_high_ground_is_met_from_farther_and_a_moved_object_makes_it_again() {
        let Some(v) = voxels() else { return };
        let flat = v.make(&spec(512.0), MIDDLE, None).unwrap();
        let mut s = spec(512.0);
        let hill = Op::Raise { amount: 50.0 };
        s.edits.push(Arc::new(Edit::new(hill, Place::Round { at: Vec3::ZERO, radius: 20.0 })));
        let high = v.make(&s, MIDDLE, None).unwrap();
        assert!(light_reach(&high) >= light_reach(&flat) + 100.0, "{}", light_reach(&high));
        let at = |x: f32| Aabb::new(Vec3::new(x, 9.0, 0.0), Vec3::new(x + 5.0, 16.0, 5.0));
        assert_eq!(places_stamp(&[at(0.0), at(9.0)]), places_stamp(&[at(9.0), at(0.0)]));
        assert_ne!(places_stamp(&[at(0.0)]), places_stamp(&[at(1.0)]));
        let ground = |objects| GroundStamps { whole: 7, light: 3, objects };
        assert_ne!(ground(1).read_by(Step::Voxels), ground(2).read_by(Step::Voxels));
        assert_eq!(ground(1).read_by(Step::AiMap), ground(2).read_by(Step::AiMap));
        assert_eq!(GroundStamps::default().read_by(Step::Voxels), 0);
    }

    #[test]
    fn the_head_of_the_games_file_reads_back() {
        let Some(v) = voxels() else { return };
        let s = spec(128.0);
        let world = v.make(&s, MIDDLE, None).unwrap();
        let head = gz_fmt_level::VoxelHeader::read(&world.file().unwrap()).unwrap();
        let desc = world.field.desc();
        assert_eq!((head.size, head.height), (desc.size, desc.height));
        assert_eq!((head.origin.to_array(), head.voxel), (desc.origin, desc.voxel));
        let names = |m: &str, t: &str, g: &str| [m, t, g].map(str::to_owned);
        let read: Vec<_> = head.materials.iter().map(|m| names(&m.name, &m.texture, &m.material)).collect();
        let said: Vec<_> = world.materials.iter().map(|m| names(&m.name, &m.texture, &m.material)).collect();
        assert_eq!(read[..said.len()], said[..]);
        assert!((head.materials[0].tile - world.materials[0].tile).abs() < 1e-6);
    }

    #[test]
    fn a_game_that_loads_no_terrain_refuses_the_build_by_name() {
        let mut scene = SceneState::default();
        let lib = gz_objlib::library::Library::new(vec![]);
        assert!(
            refusals(&scene, &lib, false).is_empty(),
            "a scene without a terrain asks nothing of the game"
        );
        scene.insert(Object::new(ObjClass::Voxel, "ground", ObjData::Voxel(Box::new(spec(64.0)))));
        let said = refusals(&scene, &lib, false);
        assert!(
            said.len() == 1 && said[0].contains("'ground'") && said[0].contains(VOXEL_TERRAIN),
            "{said:?}"
        );
    }

    #[test]
    fn every_cell_of_the_terrain_has_a_node() {
        let Some(v) = voxels() else { return };
        let s = spec(128.0);
        let world = v.make(&s, MIDDLE, None).unwrap();
        let mut scene = SceneState::default();
        let mut o = Object::new(ObjClass::Voxel, "ground", ObjData::Voxel(Box::new(s)));
        o.xform.position = MIDDLE;
        scene.insert(o);
        let params = AiParams::default();
        let step = params.patch_size;
        let nodes: Vec<AiMapNode> = (0..4)
            .map(|x| {
                let mut n = AiMapNode::new(Vec3::new(x as f32 * step, 10.0, 0.0), Vec3::Y);
                n.links = [(x > 0).then(|| x - 1), None, (x < 3).then(|| x + 1), None];
                n
            })
            .collect();
        let lg = level_graph(&scene, &world, &nodes, &[], &params, [3; 16]).unwrap();
        let side = (64.0 / step).floor() as usize * 2 + 1;
        assert_eq!(lg.nodes.len(), side * side);
        let nav = crate::nav::LevelNav::new(&lg);
        assert_eq!((0..nav.count()).filter(|i| !nav.spare(*i)).count(), 4);
        for id in 0..nav.count() {
            let p = nav.vertex_position(id);
            assert!((world.field.height_at(p.x, p.z) - p.y).abs() < 0.05, "{p}");
        }
    }
}
