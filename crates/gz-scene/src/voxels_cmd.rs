//! `scene.voxels`: the voxel terrain of the scene. Its text is the thing itself - an agent edits
//! `voxels.lua` -; the command is what the window's Sculpt mode and the import of a height map
//! run, and what says how the ground came out.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use glam::{Vec2, Vec3};
use gz_base::{Origin, SmolStr};
use gz_editor::{CmdError, Editor, JsonSchema, Registry, Reply, Spec, Value, json};
use gz_voxel::{Edit, Material, Op, Picture, Place, VOXELS};
use serde::Deserialize;

use crate::apply::{SceneCmd, SceneReply};
use crate::class::ObjClass;
use crate::format::voxels as text;
use crate::model::{ObjData, Object, SceneState};
use crate::objects::voxels::{self, Change};
use crate::service::{self, SceneService};

/// How many edits an answer lists when nobody says.
const EDITS: usize = 50;

pub fn register(reg: &mut Registry) {
    reg.cmd(
        Spec::write(
            "scene.voxels",
            "The voxel terrain: its ground and edits, adding and changing edits, its area and materials, the import of a height map.",
        )
        .example("action=import file=D:/maps/valley.png low=-10 high=60 cell=1"),
        |ed, p: VoxelsParams, o| async move { run(ed, p, o).await },
    );
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
enum Action {
    /// What the terrain is and how its ground came out.
    #[default]
    Info,
    /// New edits (`edits`), after the last one or before `index`.
    Add,
    /// The edit `index` becomes `edits`' one.
    Set,
    /// Takes the edits `indices` (or `index`) out.
    Remove,
    /// The edit `index` becomes the edit `to`.
    Move,
    /// The window over the ground: `position`, `size`, `voxel`, `depth`, `height`.
    Area,
    /// The material `name`: the keys given are set; a new name makes one, `remove` takes it out.
    Material,
    /// Brings a height map into the scene's folder and lays it on the ground.
    Import,
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VoxelsParams {
    /// What to do: info (the default), add, set, remove, move, area, material, import.
    #[serde(default)]
    action: Action,
    /// The edits as `voxels.lua` writes them: `[{"op": "raise", "at": [10, 4], "radius": 6,
    /// "falloff": 4, "amount": 2}]` (action=add; one for set). `asset.reference kind=scene` lists
    /// the ops.
    #[serde(default)]
    edits: Vec<Value>,
    /// The number of an edit, from 1. For import: the edit the height map takes the place of; left
    /// out, one over all of the terrain takes the place of the one there is, if there is one.
    #[serde(default)]
    index: Option<usize>,
    /// The numbers of several edits, from 1 (action=remove).
    #[serde(default)]
    indices: Vec<usize>,
    /// The number the edit gets, from 1 (action=move).
    #[serde(default)]
    to: Option<usize>,
    /// The first edit an answer lists, from 1 (action=info).
    #[serde(default)]
    from: Option<usize>,
    /// How many edits an answer lists (action=info; default 50).
    #[serde(default)]
    limit: Option<usize>,
    /// action=area: the middle of the terrain and the height of its flat ground. action=import:
    /// the middle of the height map; left out, it lies over all of the terrain.
    #[serde(default)]
    position: Option<[f32; 3]>,
    /// Metres along x and z: of the terrain (action=area), of the height map where `position`
    /// says (action=import).
    #[serde(default)]
    size: Option<[f32; 2]>,
    /// The side of a voxel: 0.25, 0.5 or 1 metre (action=area).
    #[serde(default)]
    voxel: Option<f32>,
    /// How deep below the flat ground matter goes, metres (action=area).
    #[serde(default)]
    depth: Option<f32>,
    /// How high above the flat ground matter may stand, metres (action=area).
    #[serde(default)]
    height: Option<f32>,
    /// The material's name (action=material).
    #[serde(default)]
    name: Option<String>,
    /// The material's keys to set: texture, material (the game's), tile, under, steep, grass,
    /// fixed, name (action=material).
    #[serde(default)]
    set: Option<serde_json::Map<String, Value>>,
    /// Takes the material out (action=material).
    #[serde(default)]
    remove: bool,
    /// The height map: a 16-bit PNG, a TIFF, or a raw file (.raw, .r16, .r32), by its path on this
    /// computer or in the scene's folder (action=import).
    #[serde(default)]
    file: Option<String>,
    /// The height of black, metres of the world (action=import).
    #[serde(default)]
    low: Option<f32>,
    /// The height of white, metres of the world (action=import).
    #[serde(default)]
    high: Option<f32>,
    /// What a raw file does not say itself: its width and height in pixels (action=import).
    #[serde(default)]
    pixels: Option<[u32; 2]>,
    /// Metres from one pixel to the next: the terrain takes the size of the whole picture
    /// (action=import; a scene without a terrain gets one, 1 metre when left out).
    #[serde(default)]
    cell: Option<f32>,
    /// Metres outside the height map over which it fades into the ground (action=import with
    /// `position`).
    #[serde(default)]
    falloff: Option<f32>,
    /// The material the height map gives the ground (action=import; left out, what is there
    /// stays).
    #[serde(default)]
    material: Option<String>,
}

fn terrain(s: &SceneState) -> Result<&Arc<Object>, CmdError> {
    if s.meta.base.is_set() {
        return Err(CmdError::invalid(voxels::refused(s).unwrap_or_default()));
    }
    s.of_class(ObjClass::Voxel).next().ok_or_else(|| {
        CmdError::not_found("the scene has no voxel terrain: `scene.place kind=voxels` makes one")
    })
}

fn spec_of(o: &Object) -> &gz_voxel::Spec {
    match &o.data {
        ObjData::Voxel(d) => d,
        _ => unreachable!("a voxel terrain holds a spec"),
    }
}

fn number(i: Option<usize>, key: &str) -> Result<usize, CmdError> {
    i.and_then(|i| i.checked_sub(1)).ok_or_else(|| CmdError::invalid(format!("{key} is a number from 1")))
}

async fn run(ed: Arc<Editor>, p: VoxelsParams, o: Origin) -> Reply {
    let svc = service::need_scene(&ed).await?;
    let snap = svc.store.snapshot();
    let change = match p.action {
        Action::Info => return info(&ed, &svc, &p).await,
        Action::Import => return import(&ed, &svc, p, o).await,
        Action::Add => {
            if p.edits.is_empty() {
                return Err(CmdError::invalid("missing 'edits': the edits to add"));
            }
            let at = p.index.map(|i| number(Some(i), "index")).transpose()?;
            Change::Add { at, edits: read_edits(&p.edits)? }
        }
        Action::Set => {
            let mut edits = read_edits(&p.edits)?;
            if edits.len() != 1 {
                return Err(CmdError::invalid("action=set takes one edit in 'edits'"));
            }
            Change::Set { index: number(p.index, "index")?, edit: Box::new(edits.remove(0)) }
        }
        Action::Remove => {
            let list = p.indices.iter().copied().chain(p.index);
            let list = list.map(|i| number(Some(i), "index")).collect::<Result<Vec<_>, _>>()?;
            if list.is_empty() {
                return Err(CmdError::invalid("missing 'index' or 'indices': which edits"));
            }
            Change::Remove(list)
        }
        Action::Move => Change::Move { from: number(p.index, "index")?, to: number(p.to, "to")? },
        Action::Area => {
            let o = terrain(&snap)?;
            let mut spec = spec_of(o).clone();
            spec.size = p.size.map_or(spec.size, Vec2::from_array);
            spec.voxel = p.voxel.unwrap_or(spec.voxel);
            spec.depth = p.depth.unwrap_or(spec.depth);
            spec.height = p.height.unwrap_or(spec.height);
            let middle = p.position.map_or(o.position(), Vec3::from_array);
            if !middle.is_finite() {
                return Err(CmdError::invalid("position is no place"));
            }
            Change::Area { middle, spec: Box::new(spec) }
        }
        Action::Material => Change::Materials(materials(spec_of(terrain(&snap)?), &p)?),
    };
    send(&svc, change, None, o).await?;
    info(&ed, &svc, &p).await
}

/// One change of the terrain, one undo step.
pub async fn send(
    svc: &SceneService,
    change: Change,
    merge: Option<SmolStr>,
    origin: Origin,
) -> Result<(), CmdError> {
    match svc.store.send(SceneCmd::Voxels { change: Box::new(change), merge }, origin).await? {
        SceneReply::None => Ok(()),
        _ => Err(CmdError::internal("the change of the terrain gave an answer")),
    }
}

fn read_edits(list: &[Value]) -> Result<Vec<Edit>, CmdError> {
    list.iter()
        .enumerate()
        .map(|(i, v)| {
            text::edit_of(&gz_luadata::from_json(v))
                .map_err(|e| CmdError::invalid(format!("edit {} of the request {e}", i + 1)))
        })
        .collect()
}

/// The terrain's materials with the one the request names set, added or taken out.
fn materials(spec: &gz_voxel::Spec, p: &VoxelsParams) -> Result<Vec<Material>, CmdError> {
    let name = p.name.as_deref().map(str::trim).filter(|n| !n.is_empty());
    let name = name.ok_or_else(|| CmdError::invalid("missing 'name': the material"))?;
    let mut out = spec.materials.clone();
    let at = out.iter().position(|m| m.name == name);
    if p.remove {
        let at = at.ok_or_else(|| CmdError::not_found(format!("the terrain has no material '{name}'")))?;
        out.remove(at);
        for m in &mut out {
            for other in [&mut m.under, &mut m.steep] {
                if other.as_deref() == Some(name) {
                    *other = None;
                }
            }
        }
        return Ok(out);
    }
    let was =
        at.map_or_else(|| Material { name: name.to_owned(), ..Material::default() }, |i| out[i].clone());
    let gz_luadata::Value::Table(mut t) = text::material_value(&was) else {
        return Err(CmdError::internal("a material is no table"));
    };
    for (k, v) in p.set.iter().flatten() {
        t.put(k, gz_luadata::from_json(v));
    }
    let m = text::material_of(&gz_luadata::Value::Table(t))
        .map_err(|e| CmdError::invalid(format!("material '{name}': {e}")))?;
    match at {
        Some(_) if m.name != name => {
            return Err(CmdError::invalid(
                "a material is renamed in Details or in voxels.lua, where the edits that name it follow",
            ));
        }
        Some(i) => out[i] = m,
        None => out.push(m),
    }
    Ok(out)
}

/// The terrain as it is and the ground its edits made.
async fn info(ed: &Arc<Editor>, svc: &Arc<SceneService>, p: &VoxelsParams) -> Reply {
    let snap = svc.store.snapshot();
    let o = terrain(&snap)?.clone();
    svc.prefetch_library(ed, &snap).await;
    let spec = spec_of(&o);
    let from = p.from.map_or(Ok(0), |f| number(Some(f), "from"))?;
    let edits: Vec<Value> = spec
        .edits
        .iter()
        .enumerate()
        .skip(from)
        .take(p.limit.unwrap_or(EDITS))
        .map(|(i, e)| json!({ "index": i + 1, "edit": gz_luadata::to_json(&text::edit_value(e)) }))
        .collect();
    let mut out = json!({
        "name": o.name.as_str(),
        "position": o.position().to_array(),
        "size": spec.size.to_array(),
        "voxel": spec.voxel,
        "depth": spec.depth,
        "height": spec.height,
        "materials": spec.materials.iter().map(|m| gz_luadata::to_json(&text::material_value(m))).collect::<Vec<_>>(),
        "total": spec.edits.len(),
        "edits": edits,
    });
    let m = out.as_object_mut().ok_or_else(|| CmdError::internal("no object"))?;
    if let Some(w) = svc.library.ground() {
        let s = w.field.stats();
        m.insert(
            "ground".into(),
            json!({
                "box": gz_objlib::facts::box_json(&gz_objlib::library::ground_box(&w)),
                "columns": w.field.desc().size,
                "blocks": s.bricks,
                "bytes": s.bytes,
            }),
        );
        let left: Vec<Value> =
            w.refused.iter().map(|(i, why)| json!({ "index": i + 1, "why": why })).collect();
        if !left.is_empty() {
            m.insert("left_out".into(), json!(left));
        }
    } else if let Some(why) = svc.library.ground_missing() {
        m.insert("missing".into(), json!(why.to_string()));
    }
    Ok(out)
}

/// A whole metre count a terrain's side may be, not below `v`.
fn side(v: f32, voxel: f32) -> f32 {
    let chunk = gz_voxel::CHUNK as f32 * voxel;
    (v / chunk).ceil().max(1.0) * chunk
}

/// A copy of `src` in the scene's folder, under its own name or one that is free; a file that
/// holds the same already is taken as it is. Answers the name there.
fn bring_in(src: &Path, folder: &Path) -> Result<String, String> {
    let of = |p: &Path, e: &std::io::Error| format!("{}: {}", p.display(), gz_base::io_reason(e));
    if let Ok(rel) = src.strip_prefix(folder) {
        return Ok(rel.to_string_lossy().replace('\\', "/"));
    }
    let bytes = std::fs::read(src).map_err(|e| of(src, &e))?;
    let stem = src.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let ext = src.extension().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    std::fs::create_dir_all(folder).map_err(|e| of(folder, &e))?;
    for n in 1.. {
        let name = if n == 1 { format!("{stem}.{ext}") } else { format!("{stem}-{n}.{ext}") };
        let to = folder.join(&name);
        match std::fs::read(&to) {
            Ok(there) if there == bytes => return Ok(name),
            Ok(_) => {}
            Err(_) => {
                gz_editor::fsx::write_atomic(&to, &bytes).map_err(|e| format!("{}: {e}", to.display()))?;
                return Ok(name);
            }
        }
    }
    unreachable!("a free name is found")
}

/// Has the terrain hold the heights `lowest` to `highest` with some metres to spare: its window
/// grown, moved when it cannot grow enough; a sentence when no window of its voxels holds them.
fn hold_heights(
    spec: &mut gz_voxel::Spec,
    middle: &mut Vec3,
    [lowest, highest]: [f32; 2],
) -> Result<(), String> {
    const SPARE: f32 = 8.0;
    // what the grid makes of metres
    let grain = spec.voxel * 16.0;
    let up = |m: f32| (m / grain).ceil().max(1.0) * grain;
    let room = gz_voxel::HEIGHT as f32 * spec.voxel;
    spec.depth = spec.depth.max((middle.y - lowest).ceil() + SPARE);
    spec.height = spec.height.max((highest - middle.y).ceil() + SPARE);
    if up(spec.depth) + up(spec.height) <= room {
        return Ok(());
    }
    // no more than the heights need, then a window of its own for them
    spec.depth = (middle.y - lowest).ceil().max(0.0) + SPARE;
    spec.height = (room - up(spec.depth)).min(spec.height);
    if spec.height < grain || highest + 1.0 > middle.y + spec.height {
        middle.y = lowest;
        spec.depth = SPARE;
        spec.height = (highest - lowest).ceil() + SPARE;
        if up(spec.depth) + up(spec.height) > room {
            return Err(format!(
                "the heights go over {:.0} metres: a terrain of {} m voxels holds {:.0}, of 1 m voxels {:.0}",
                highest - lowest,
                spec.voxel,
                room - up(SPARE) - SPARE,
                gz_voxel::HEIGHT as f32 - 16.0 - SPARE
            ));
        }
    }
    Ok(())
}

async fn import(ed: &Arc<Editor>, svc: &Arc<SceneService>, p: VoxelsParams, o: Origin) -> Reply {
    let snap = svc.store.snapshot();
    let there = match terrain(&snap) {
        Ok(o) => Some(o.clone()),
        Err(e) if snap.meta.base.is_set() => return Err(e),
        Err(_) => None,
    };
    let Some(scene) = snap.meta.file.clone() else {
        return Err(CmdError::new(
            "unsaved",
            "the scene has no file yet, and its height maps lie in its folder: save it first (scene.save path=<file>)",
        ));
    };
    let folder = crate::format::folder_of(&scene);
    let named = p.file.as_deref().map(str::trim).filter(|f| !f.is_empty());
    let named = named.ok_or_else(|| CmdError::invalid("missing 'file': the height map"))?;
    let given = PathBuf::from(named);
    let src = if given.is_absolute() { given } else { folder.join(given) };
    crate::edit::writable(ed, &folder.join("heights"))?;
    if p.position.is_none() && p.size.is_some() {
        return Err(CmdError::invalid(
            "size goes with position: without them the height map lies over all of the terrain",
        ));
    }

    let pixels = p.pixels;
    let called = src.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let (size, values, metres, src) = ed
        .exec
        .io(move || {
            let h = gz_voxel::read_picture(&src, pixels)?;
            Ok::<_, String>((h.size, h.range(), h.metres, src))
        })
        .await
        .map_err(|e| CmdError::invalid(format!("{called} {e}")))?;
    let range = match (p.low, p.high) {
        (Some(a), Some(b)) if a.is_finite() && b.is_finite() => Some([a, b]),
        (None, None) => None,
        _ => return Err(CmdError::invalid("low and high go together: the heights of black and white")),
    };
    let reach = match range {
        Some([a, b]) => [a + (b - a) * values[0], a + (b - a) * values[1]],
        None if !metres => {
            return Err(CmdError::invalid(
                "the picture says no heights: low and high are the metres of black and of white",
            ));
        }
        None => values,
    };
    let (lowest, highest) = (reach[0].min(reach[1]), reach[0].max(reach[1]));

    // the terrain: one as large as the picture where there is none or `cell` asks for it, its room
    // grown to the heights
    let mut spec = there.as_ref().map_or_else(voxels::start, |o| spec_of(o).clone());
    let mut middle = match (&there, p.position) {
        (Some(o), _) => o.position(),
        (None, Some([x, _, z])) => Vec3::new(x, lowest, z),
        (None, None) => Vec3::new(0.0, lowest, 0.0),
    };
    let whole = p.position.is_none();
    if let Some(cell) = p.cell.or(there.is_none().then_some(1.0)) {
        if !(cell.is_finite() && cell > 0.0) {
            return Err(CmdError::invalid("cell is above 0 metres"));
        }
        if !whole {
            return Err(CmdError::invalid("cell sizes the terrain to the picture: it takes no position"));
        }
        let covers = size.map(|s| (s - 1) as f32 * cell);
        // the finest voxel the picture fills and the terrain can hold
        let most = covers[0].max(covers[1]);
        if there.is_none() {
            let fits = |v: &f32| most <= gz_voxel::MAX_COLUMNS as f32 * v && *v >= cell.min(1.0);
            spec.voxel = VOXELS.iter().copied().filter(fits).fold(1.0_f32, f32::min);
        }
        spec.size = Vec2::new(side(covers[0], spec.voxel), side(covers[1], spec.voxel));
    }
    if there.is_none() {
        // the flat ground - what is dug down to - a little below the lowest place
        spec.depth = spec.depth.min(gz_voxel::HEIGHT as f32 * spec.voxel * 0.25);
    }
    hold_heights(&mut spec, &mut middle, [lowest, highest]).map_err(CmdError::invalid)?;
    spec.check().map_err(CmdError::invalid)?;

    let place = match p.position {
        None => Place::Everywhere,
        Some([x, _, z]) => {
            let [w, l] = p.size.unwrap_or([spec.size.x, spec.size.y]);
            Place::Rect { at: Vec3::new(x, 0.0, z), size: Vec3::new(w, 0.0, l), heading: 0.0 }
        }
    };
    let index = p.index.map(|i| number(Some(i), "index")).transpose()?;
    // a map of the whole ground is what the other edits are laid on, and there is one
    let index = index.or_else(|| {
        let edits = &spec_of(there.as_ref().filter(|_| whole)?).edits;
        edits.iter().position(|e| {
            matches!((&e.op, &e.place), (Op::Heightmap { strength, .. }, Place::Everywhere) if *strength >= 1.0)
        })
    });
    let laid = |file: String| {
        let edit = Edit {
            falloff: p.falloff.unwrap_or(0.0),
            material: p.material.clone(),
            ..Edit::new(
                Op::Heightmap { file: Picture { file, pixels: p.pixels }, range, strength: 1.0 },
                place.clone(),
            )
        };
        match index {
            Some(index) => Change::Set { index, edit: Box::new(edit) },
            None => Change::Add { at: whole.then_some(0), edits: vec![edit] },
        }
    };
    let grown = there.as_ref().is_some_and(|was| {
        let now = spec_of(was);
        (now.size, now.voxel, now.depth, now.height, was.position())
            != (spec.size, spec.voxel, spec.depth, spec.height, middle)
    });
    let area = grown.then(|| (middle, Box::new(spec.clone())));
    let mut obj = there.as_deref().cloned().unwrap_or_else(|| {
        let name = snap.gen_name(Some("ground"));
        let mut o = Object::new(ObjClass::Voxel, &name, ObjData::Voxel(Box::new(spec.clone())));
        o.xform.position = middle;
        o
    });
    let change_to = |file: String| Change::HeightMap { area: area.clone(), edit: Box::new(laid(file)) };
    // what the terrain would not take is said before the picture is in the project
    voxels::change(&mut obj.clone(), change_to(called)).map_err(CmdError::invalid)?;
    let to = folder.clone();
    let name = ed.exec.io(move || bring_in(&src, &to)).await.map_err(CmdError::invalid)?;
    if there.is_some() {
        send(svc, change_to(name.clone()), None, o).await?;
    } else {
        voxels::change(&mut obj, change_to(name.clone())).map_err(CmdError::invalid)?;
        svc.store.send(SceneCmd::Place(Box::new(obj)), o).await?;
    }
    let mut out = info(ed, svc, &VoxelsParams { limit: Some(5), ..VoxelsParams::default() }).await?;
    if let Some(m) = out.as_object_mut() {
        m.insert("file".into(), json!(name));
        m.insert("pixels".into(), json!(size));
        m.insert("heights".into(), json!([lowest, highest]));
    }
    Ok(out)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_window_holds_the_heights_or_says_why_not() {
        let spec = |voxel, depth, height| gz_voxel::Spec {
            voxel,
            depth,
            height,
            materials: vec![gz_voxel::Material { name: "grass".into(), ..gz_voxel::Material::default() }],
            ..gz_voxel::Spec::default()
        };
        // what a window has to spare stays, and whatever comes out is one the terrain takes
        for (voxel, depth, height, y, range) in [
            (0.5, 32.0, 64.0, 0.0, [-10.0, 40.0]),
            (0.5, 32.0, 64.0, 0.0, [0.0, 230.0]),
            (0.5, 100.0, 100.0, 0.0, [-60.0, 120.0]),
            (0.25, 32.0, 64.0, 0.0, [0.0, 100.0]),
            (1.0, 32.0, 64.0, 1000.0, [0.0, 400.0]),
            (0.5, 32.0, 64.0, -500.0, [0.0, 10.0]),
        ] {
            let (mut s, mut middle) = (spec(voxel, depth, height), Vec3::new(3.0, y, 4.0));
            hold_heights(&mut s, &mut middle, range).unwrap_or_else(|e| panic!("{range:?}: {e}"));
            s.check().unwrap_or_else(|e| panic!("{range:?}: {e}"));
            let (lo, hi) = s.room(middle);
            assert!(lo.y < range[0] && hi.y > range[1], "{range:?}: {lo} {hi}");
            assert_eq!((middle.x, middle.z), (3.0, 4.0));
        }
        let (mut s, mut middle) = (spec(0.5, 32.0, 64.0), Vec3::ZERO);
        let why = hold_heights(&mut s, &mut middle, [0.0, 300.0]).unwrap_err();
        assert!(why.contains("300 metres") && why.contains("0.5 m voxels holds 240"), "{why}");
    }
}
