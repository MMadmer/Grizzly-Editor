//! The voxel terrain of a scene: which one counts, its ground in a library, what reads it.
//!
//! The ground is made by the library of the linked game (`gz-voxel`), so the editor looks at what
//! the game will. A [`Library`] holds it like any model of the scene: made before whoever asks
//! reads it, made again when the text, a picture or the linked game changed.

use std::path::PathBuf;
use std::sync::Arc;

use gz_editor::Editor;
use gz_game::GameLink;
use gz_voxel::{Edit, Missing, Spec, Voxels, World};
use parking_lot::Mutex;

use crate::class::ObjClass;
use crate::library::Library;
use crate::math::{Aabb, Vec3};
use crate::model::{ObjData, Object, SceneState};

/// The library reference the ground's box is asked under ([`Library::box_of`]).
pub const REFERENCE: &str = "@voxels";
/// The size and the palette a terrain placed by hand starts with.
pub const START_MATERIALS: [[&str; 5]; 3] = [
    ["grass", "grnd\\grnd_dry_gr", "materials\\grass", "dirt", "rock"],
    ["dirt", "grnd\\grnd_land_01", "materials\\earth", "", "rock"],
    ["rock", "grnd\\grnd_rocks_02", "materials\\concrete", "", ""],
];

/// A new terrain: flat grass over dirt, rock where it is steep.
#[must_use]
pub fn start() -> Spec {
    let some = |s: &str| (!s.is_empty()).then(|| s.to_owned());
    Spec {
        materials: START_MATERIALS
            .iter()
            .map(|[name, texture, material, under, steep]| gz_voxel::Material {
                name: (*name).to_owned(),
                texture: (*texture).to_owned(),
                material: (*material).to_owned(),
                under: some(under),
                steep: some(steep),
                grass: *name == "grass",
                ..gz_voxel::Material::default()
            })
            .collect(),
        ..Spec::default()
    }
}

/// The voxel terrain of a scene: its first one, on a level of the module's own.
#[must_use]
pub fn of(state: &SceneState) -> Option<(&Arc<Object>, &Spec)> {
    if state.meta.base.is_set() {
        return None;
    }
    let o = state.of_class(ObjClass::Voxel).next()?;
    match &o.data {
        ObjData::Voxel(d) => Some((o, d)),
        _ => None,
    }
}

/// Why a scene takes no (more) voxel terrain.
#[must_use]
pub fn refused(state: &SceneState) -> Option<&'static str> {
    if state.meta.base.is_set() {
        Some(
            "a level of the game takes no voxel terrain: its ground is the game's, and a `terrain` changes it in places",
        )
    } else if state.count(ObjClass::Voxel) > 0 {
        Some("the scene has a voxel terrain already: a level has one")
    } else {
        None
    }
}

/// The ground's box while the library has it, else the box it may fill.
#[must_use]
pub fn world_box(o: &Object, spec: &Spec, local_ref: &dyn Fn(&str) -> Option<Aabb>) -> Aabb {
    local_ref(REFERENCE).unwrap_or_else(|| {
        let (lo, hi) = spec.room(o.position());
        Aabb::new(lo, hi)
    })
}

/// The ground of a world as a box of the scene's.
#[must_use]
pub fn bounds(w: &World) -> Aabb {
    Aabb::new(Vec3::from(w.bounds.lo), Vec3::from(w.bounds.hi))
}

/// The triangle of a hit, corners in the order its front is seen.
#[must_use]
pub fn tri_of(h: &gz_voxel::VoxelHit) -> [Vec3; 3] {
    h.corners.map(Vec3::from)
}

type Made = (PathBuf, Result<Arc<Voxels>, Missing>);

/// The library of the linked game's, loaded once per game: a service of the editor.
#[derive(Default)]
pub struct Maker {
    of: Mutex<Option<Made>>,
}

impl Maker {
    #[must_use]
    pub fn of(editor: &Editor) -> Arc<Self> {
        editor.services.get_or_init(Self::default)
    }

    /// The library of the game at `root` ([`game_root`]). Blocking the first time. One that was not
    /// there is looked for again: the game may have been updated meanwhile.
    pub fn voxels(&self, root: Option<PathBuf>) -> Result<Arc<Voxels>, Missing> {
        let root = root.ok_or(Missing::NoLibrary)?;
        let mut of = self.of.lock();
        if let Some((r, Ok(v))) = of.as_ref()
            && *r == root
        {
            return Ok(v.clone());
        }
        let made = Voxels::of_game(&root);
        *of = Some((root, made.clone()));
        made
    }
}

/// The folder of the linked game.
#[must_use]
pub fn game_root(editor: &Editor) -> Option<PathBuf> {
    GameLink::of(editor).ok().map(|g| g.root()).filter(|r| !r.is_empty()).map(PathBuf::from)
}

/// The folder the pictures of the scene's edits lie in: the scene's own.
#[must_use]
pub fn folder(state: &SceneState) -> Option<PathBuf> {
    state.meta.file.as_deref().map(crate::format::folder_of)
}

/// The pictures the edits name, by their paths in the scene's folder, each once.
#[must_use]
pub fn pictures(state: &SceneState) -> Vec<String> {
    let mut out: Vec<String> = state
        .of_class(ObjClass::Voxel)
        .filter_map(|o| match &o.data {
            ObjData::Voxel(d) => Some(d),
            _ => None,
        })
        .flat_map(|d| d.edits.iter())
        .filter(|e| !matches!(e.op, gz_voxel::Op::Unread { .. }) && e.check().is_ok())
        .filter_map(|e| e.op.picture().map(|p| p.file.clone()))
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

/// Makes `lib` hold the ground `state` says, its pictures read from the scene's folder. Answers
/// whether the ground changed. Blocking: on the IO pool.
pub fn settle(maker: &Maker, game: Option<PathBuf>, state: &SceneState, lib: &Library) -> bool {
    let Some((o, spec)) = of(state) else { return lib.set_ground(None) };
    let made = maker.voxels(game).and_then(|v| v.make(spec, o.position(), folder(state).as_deref()));
    lib.set_ground(Some(made))
}

/// The edits of the text that are not in the ground, each with a sentence: what does not read,
/// what names a material or a picture that is not there.
#[must_use]
pub fn left_out(spec: &Spec) -> Vec<(usize, String)> {
    spec.edits.iter().enumerate().filter_map(|(i, e)| spec.check_edit(e).err().map(|why| (i, why))).collect()
}

/// An edit as an author names it: `edit 3 (raise)`.
#[must_use]
pub fn called(i: usize, e: &Edit) -> String {
    match &e.op {
        gz_voxel::Op::Unread { .. } => format!("edit {}", i + 1),
        op => format!("edit {} ({})", i + 1, op.name()),
    }
}

/// A change of the voxel terrain's text ([`crate::SceneCmd::Voxels`]).
#[derive(Clone, Debug)]
pub enum Change {
    /// Edits put before the edit `at`, or after the last.
    Add {
        at: Option<usize>,
        edits: Vec<Edit>,
    },
    /// The edit `index` in other words.
    Set {
        index: usize,
        edit: Box<Edit>,
    },
    Remove(Vec<usize>),
    /// The edit `from` becomes the edit `to`: the order is the order they are done in.
    Move {
        from: usize,
        to: usize,
    },
    /// The window: the ground inside stays, the edits are metres of the world.
    Area {
        middle: Vec3,
        spec: Box<Spec>,
    },
    /// The materials, as a whole.
    Materials(Vec<gz_voxel::Material>),
    /// A height map: the window that holds it and its edit, both or neither.
    HeightMap {
        area: Option<(Vec3, Box<Spec>)>,
        edit: Box<Change>,
    },
}

/// Does a change to the terrain `o` is; a sentence when it cannot be done.
pub fn change(o: &mut Object, change: Change) -> Result<(), String> {
    let ObjData::Voxel(d) = &mut o.data else { return Err("is no voxel terrain".into()) };
    let have = d.edits.len();
    let there = |i: usize| {
        if i < have { Ok(i) } else { Err(format!("there is no edit {}: the terrain has {have}", i + 1)) }
    };
    match change {
        Change::HeightMap { area, edit } => {
            if let Some((middle, spec)) = area {
                self::change(o, Change::Area { middle, spec })?;
            }
            self::change(o, *edit)?;
        }
        Change::Add { at, edits } => {
            for e in &edits {
                d.check_edit(e).map_err(|why| format!("the edit {why}"))?;
            }
            let at = at.unwrap_or(have).min(have);
            d.edits.splice(at..at, edits.into_iter().map(Arc::new));
        }
        Change::Set { index, edit } => {
            d.check_edit(&edit).map_err(|why| format!("the edit {why}"))?;
            d.edits[there(index)?] = Arc::new(*edit);
        }
        Change::Remove(mut list) => {
            list.sort_unstable();
            list.dedup();
            for i in list.into_iter().rev() {
                d.edits.remove(there(i)?);
            }
        }
        Change::Move { from, to } => {
            let e = d.edits.remove(there(from)?);
            d.edits.insert(to.min(d.edits.len()), e);
        }
        Change::Area { middle, spec } => {
            let of = &*spec;
            let next =
                Spec { size: of.size, voxel: of.voxel, depth: of.depth, height: of.height, ..(**d).clone() };
            next.check()?;
            **d = next;
            o.xform.position = middle;
        }
        Change::Materials(materials) => {
            let next = Spec { materials, ..(**d).clone() };
            next.check()?;
            let lost = next.edits.iter().filter_map(|e| e.material.as_deref());
            if let Some(m) = lost.into_iter().find(|m| d.material(m).is_some() && next.material(m).is_none())
            {
                let n = next.edits.iter().filter(|e| e.material.as_deref() == Some(m)).count();
                return Err(format!(
                    "'{m}' is the material of {n} edit{}: give them another one first",
                    if n == 1 { "" } else { "s" }
                ));
            }
            **d = next;
        }
    }
    Ok(())
}
