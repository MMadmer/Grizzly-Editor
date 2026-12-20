//! The keys of a voxel terrain (`voxels.lua`, the list `voxels`; the contract is
//! `docs/assets/SCENE.md`, made from this table). The words of an edit are the game's own
//! (its `VOXEL_TERRAIN.md`, "Edits as text"): a line means one ground in the editor, in a
//! module's `overlay.voxels` and in a script.

use std::sync::Arc;

use glam::Vec2;
use gz_luadata::{Table, Value};
use gz_voxel::{Edit, Material, Op, Picture, Place, Spec, VOXELS};

use gz_base::{Problem, RelPath};
use gz_luadata::Seg;

use super::fields::{Field, Ty};
use super::values::*;
use crate::class::ObjClass;
use crate::math::Vec3;
use crate::model::{ObjData, Object, SceneState};

/// The spec of a voxel terrain.
#[must_use]
pub fn spec(o: &Object) -> Option<&Spec> {
    match &o.data {
        ObjData::Voxel(d) => Some(d),
        _ => None,
    }
}

fn spec_mut(o: &mut Object) -> Option<&mut Spec> {
    match &mut o.data {
        ObjData::Voxel(d) => Some(d),
        _ => None,
    }
}

fn is_voxel(o: &Object) -> bool {
    spec(o).is_some()
}

fn metres(v: &Value) -> Result<f32, Bad> {
    as_f32(v).and_then(|n| if n.is_finite() { Ok(n) } else { Err("takes a finite number".into()) })
}

/// `count` numbers and nothing else.
fn numbers(v: &Value, what: &str) -> Result<Vec<f32>, Bad> {
    let t = v.as_table().filter(|t| t.fields.is_empty()).ok_or_else(|| format!("takes {what}"))?;
    t.arr.iter().map(|n| metres(n).map_err(|_| format!("takes {what}"))).collect()
}

/// A place: `{ x, z }` of an edit of the ground (a height in the middle is taken and not read),
/// `{ x, y, z }` of one that works in space.
fn point(v: &Value, heights: bool) -> Result<Vec3, Bad> {
    let what = if heights { "{ x, y, z } in metres" } else { "{ x, z } in metres" };
    match numbers(v, what)?[..] {
        [x, y, z] => Ok(Vec3::new(x, if heights { y } else { 0.0 }, z)),
        [x, z] if !heights => Ok(Vec3::new(x, 0.0, z)),
        _ => Err(format!("takes {what}")),
    }
}

fn point_value(p: Vec3, heights: bool) -> Value {
    if heights { vec3(p) } else { list([num(p.x), num(p.z)]) }
}

/// The keys an `op` takes beside the place's.
fn keys_of(op: &str) -> &'static [&'static str] {
    match op {
        "raise" => &["amount", "material"],
        "flatten" => &["height", "strength", "material"],
        "smooth" | "soften" => &["strength"],
        "noise" => &["amount", "scale", "seed", "material"],
        "ramp" => &["strength", "material"],
        "paint" => &["material", "strength", "seed", "file", "pixels"],
        "heightmap" => &["file", "low", "high", "pixels", "strength", "material"],
        "fill" | "coat" => &["material"],
        _ => &[],
    }
}

const PLACE_KEYS: [&str; 6] = ["at", "radius", "size", "heading", "path", "falloff"];

/// An edit as the file writes it: `op`, where, what. A key at its default is not written.
#[must_use]
pub fn edit_value(e: &Edit) -> Value {
    if let Op::Unread { text, .. } = &e.op {
        return gz_luadata::parse(&format!("return {text}")).unwrap_or(Value::Nil);
    }
    let mut t = Table::new();
    let heights = e.op.has_heights();
    t.put("op", text(e.op.name()));
    match &e.place {
        Place::Everywhere => {}
        Place::Round { at, radius } => {
            t.put("at", point_value(*at, heights));
            t.put("radius", num(*radius));
        }
        Place::Rect { at, size, heading } => {
            t.put("at", point_value(*at, heights));
            t.put("size", point_value(*size, heights));
            if *heading != 0.0 {
                t.put("heading", num(*heading));
            }
        }
        Place::Path { points, radius } => {
            t.put("path", list(points.iter().map(|p| point_value(*p, heights))));
            t.put("radius", num(*radius));
        }
    }
    if e.falloff != 0.0 {
        t.put("falloff", num(e.falloff));
    }
    let picture = |t: &mut Table, p: &Picture| {
        t.put("file", text(&p.file));
        if let Some([w, h]) = p.pixels {
            t.put("pixels", list([int(w), int(h)]));
        }
    };
    let strength = |t: &mut Table, s: f32| {
        if s != 1.0 {
            t.put("strength", num(s));
        }
    };
    let seed_of = |t: &mut Table, s: u32| {
        if s != 0 {
            t.put("seed", int(s));
        }
    };
    match &e.op {
        Op::Raise { amount } => t.put("amount", num(*amount)),
        Op::Flatten { height, strength: s } => {
            t.put("height", num(*height));
            strength(&mut t, *s);
        }
        Op::Smooth { strength: s } | Op::Ramp { strength: s } | Op::Soften { strength: s } => {
            strength(&mut t, *s);
        }
        Op::Noise { amount, scale, seed } => {
            t.put("amount", num(*amount));
            if *scale != 8.0 {
                t.put("scale", num(*scale));
            }
            seed_of(&mut t, *seed);
        }
        Op::Paint { strength: s, seed, file } => {
            if let Some(p) = file {
                picture(&mut t, p);
            }
            strength(&mut t, *s);
            seed_of(&mut t, *seed);
        }
        Op::Heightmap { file, range, strength: s } => {
            picture(&mut t, file);
            if let Some([low, high]) = range {
                t.put("low", num(*low));
                t.put("high", num(*high));
            }
            strength(&mut t, *s);
        }
        Op::Dig | Op::Fill | Op::Coat | Op::Unread { .. } => {}
    }
    if let Some(m) = &e.material {
        t.put("material", text(m));
    }
    Value::Table(t)
}

/// An edit of the file. What does not read is a sentence that follows the edit's name.
pub fn edit_of(v: &Value) -> Result<Edit, Bad> {
    let t = v.as_table().ok_or("is no table: { op = \"raise\", ... }")?;
    let known = || Op::NAMES.join(", ");
    let op = t.get("op").and_then(Value::as_str).ok_or_else(|| format!("takes an op: {}", known()))?;
    let Some(op) = Op::NAMES.iter().copied().find(|n| n.eq_ignore_ascii_case(op)) else {
        return Err(format!("has the unknown op '{op}': {}", known()));
    };
    if let Some((k, _)) = t
        .fields
        .iter()
        .find(|(k, _)| k != "op" && !PLACE_KEYS.contains(&k.as_str()) && !keys_of(op).contains(&k.as_str()))
    {
        let mut keys = keys_of(op).to_vec();
        keys.extend(PLACE_KEYS);
        return Err(format!("({op}) takes no key '{k}': it takes {}", keys.join(", ")));
    }
    if !t.arr.is_empty() {
        return Err(format!("({op}) holds values without keys"));
    }
    let number = |k: &str, other: Option<f32>| -> Result<f32, Bad> {
        match (t.get(k), other) {
            (Some(x), _) => metres(x).map_err(|e| format!("({op}) {k} {e}")),
            (None, Some(d)) => Ok(d),
            (None, None) => Err(format!("({op}) takes {k}")),
        }
    };
    let word = |k: &str| -> Result<Option<String>, Bad> {
        t.get(k).map(|x| as_text(x).map(|s| s.to_string()).map_err(|e| format!("({op}) {k} {e}"))).transpose()
    };
    let seed = || -> Result<u32, Bad> {
        t.get("seed").map_or(Ok(0), |x| as_u32(x).map_err(|e| format!("({op}) seed {e}")))
    };
    let picture = || -> Result<Option<Picture>, Bad> {
        let Some(file) = word("file")? else {
            return if t.get("pixels").is_some() {
                Err(format!("({op}) pixels says the size of a file it does not name"))
            } else {
                Ok(None)
            };
        };
        let pixels = match t.get("pixels") {
            None => None,
            Some(p) => match p.as_table().map(|t| t.arr.iter().map(as_u32).collect::<Result<Vec<_>, _>>()) {
                Some(Ok(v)) if v.len() == 2 => Some([v[0], v[1]]),
                _ => return Err(format!("({op}) pixels takes {{ width, height }}")),
            },
        };
        Ok(Some(Picture { file: file.replace('\\', "/"), pixels }))
    };
    let strength = number("strength", Some(1.0))?;
    let op_value = match op {
        "raise" => Op::Raise { amount: number("amount", None)? },
        "flatten" => Op::Flatten { height: number("height", None)?, strength },
        "smooth" => Op::Smooth { strength },
        "noise" => {
            Op::Noise { amount: number("amount", None)?, scale: number("scale", Some(8.0))?, seed: seed()? }
        }
        "ramp" => Op::Ramp { strength },
        "paint" => Op::Paint { strength, seed: seed()?, file: picture()? },
        "heightmap" => Op::Heightmap {
            file: picture()?.ok_or("(heightmap) takes file")?,
            range: match (t.get("low"), t.get("high")) {
                (None, None) => None,
                _ => Some([number("low", None)?, number("high", None)?]),
            },
            strength,
        },
        "dig" => Op::Dig,
        "fill" => Op::Fill,
        "coat" => Op::Coat,
        _ => Op::Soften { strength },
    };
    let heights = op_value.has_heights();
    let of = |k: &str, e: Bad| format!("({op}) {k} {e}");
    let place = match (t.get("path"), t.get("at"), t.get("size")) {
        (Some(_), at, size) if at.is_some() || size.is_some() => {
            return Err(format!("({op}) takes a path, or a place: not both"));
        }
        (Some(p), _, _) => {
            let p = p.as_table().ok_or_else(|| of("path", "takes a list of points".into()))?;
            Place::Path {
                points: p
                    .arr
                    .iter()
                    .enumerate()
                    .map(|(i, v)| point(v, heights).map_err(|e| of(&format!("path: point {}", i + 1), e)))
                    .collect::<Result<_, _>>()?,
                radius: number("radius", None)?,
            }
        }
        (None, Some(at), size) => {
            let at = point(at, heights).map_err(|e| of("at", e))?;
            match (size, t.get("radius")) {
                (Some(_), Some(_)) => return Err(format!("({op}) takes radius, or size: not both")),
                (Some(size), None) => Place::Rect {
                    at,
                    size: point(size, heights).map_err(|e| of("size", e))?,
                    heading: number("heading", Some(0.0))?,
                },
                (None, Some(_)) => Place::Round { at, radius: number("radius", None)? },
                (None, None) => return Err(format!("({op}) takes radius, or size")),
            }
        }
        (None, None, None) if t.get("radius").is_none() => Place::Everywhere,
        _ => return Err(format!("({op}) takes at")),
    };
    if t.get("heading").is_some() && !matches!(place, Place::Rect { .. }) {
        return Err(format!("({op}) heading turns a size"));
    }
    let e = Edit { op: op_value, place, falloff: number("falloff", Some(0.0))?, material: word("material")? };
    e.check()?;
    Ok(e)
}

/// The edits of the file: one that does not read is kept as it is written, in its place, and is
/// left out of the ground (`asset.check` names it at its line).
fn edits_of(v: &Value) -> Result<Vec<Arc<Edit>>, Bad> {
    let t = v.as_table().filter(|t| t.fields.is_empty()).ok_or("takes a list of edits")?;
    let one = |x: &Value| {
        edit_of(x).unwrap_or_else(|why| {
            Edit::new(Op::Unread { text: gz_luadata::write_value(x, 0), why }, Place::Everywhere)
        })
    };
    Ok(t.arr.iter().map(|x| Arc::new(one(x))).collect())
}

pub fn material_value(m: &Material) -> Value {
    let d = Material::default();
    let mut t = Table::new();
    t.put("name", text(&m.name));
    t.put("texture", text(&m.texture));
    if m.material != d.material {
        t.put("material", text(&m.material));
    }
    if m.tile != d.tile {
        t.put("tile", num(m.tile));
    }
    for (k, v) in [("under", &m.under), ("steep", &m.steep)] {
        if let Some(v) = v {
            t.put(k, text(v));
        }
    }
    for (k, v) in [("grass", m.grass), ("fixed", m.fixed)] {
        if v {
            t.put(k, true);
        }
    }
    Value::Table(t)
}

const MATERIAL_KEYS: &str = "name, texture, material, tile, under, steep, grass, fixed";

pub fn material_of(v: &Value) -> Result<Material, Bad> {
    let t = v.as_table().ok_or_else(|| format!("is no table: {{ {MATERIAL_KEYS} }}"))?;
    let mut m = Material::default();
    for (k, x) in &t.fields {
        let word = || as_text(x).map(|s| s.to_string()).map_err(|e| format!("{k} {e}"));
        let flag = || as_bool(x).map_err(|e| format!("{k} {e}"));
        match k.as_str() {
            "name" => m.name = word()?,
            "texture" => m.texture = word()?,
            "material" => m.material = word()?,
            "tile" => m.tile = metres(x).map_err(|e| format!("{k} {e}"))?,
            "under" => m.under = Some(word()?),
            "steep" => m.steep = Some(word()?),
            "grass" => m.grass = flag()?,
            "fixed" => m.fixed = flag()?,
            other => return Err(format!("takes no key '{other}': {MATERIAL_KEYS}")),
        }
    }
    Ok(m)
}

fn materials_of(v: &Value) -> Result<Vec<Material>, Bad> {
    let t = v.as_table().filter(|t| t.fields.is_empty()).ok_or("takes a list of materials")?;
    t.arr
        .iter()
        .enumerate()
        .map(|(i, x)| material_of(x).map_err(|e| format!("item {}: {e}", i + 1)))
        .collect()
}

macro_rules! key {
    ($key:literal, $label:literal, $unit:literal, $ty:expr, $default:literal, $help:literal,
     |$s:ident| $get:expr, |$sm:ident, $v:ident| $set:expr) => {
        Field {
            key: $key,
            label: $label,
            group: "Voxel Terrain",
            unit: $unit,
            ty: $ty,
            default: $default,
            help: $help,
            applies: is_voxel,
            get: |o| match spec(o) {
                Some($s) => $get,
                None => Value::Nil,
            },
            set: |o, $v| {
                if let Some($sm) = spec_mut(o) {
                    $set
                }
                Ok(())
            },
        }
    };
}

pub static VOXEL: &[Field<Object>] = &[
    key!(
        "size",
        "Size",
        "m",
        Ty::Table("`{ x, z }` in metres"),
        "{ 256, 256 }",
        "How far it reaches along x and z, in metres; pos is its middle. The build takes whole chunks of 32 voxels.",
        |s| list([num(s.size.x), num(s.size.y)]),
        |s, v| {
            let [x, z] = numbers(v, "{ x, z } in metres")?[..] else {
                return Err("takes { x, z } in metres".into());
            };
            if !(x > 0.0 && z > 0.0) {
                return Err("takes two lengths above 0 metres".into());
            }
            s.size = Vec2::new(x, z);
        }
    ),
    key!(
        "voxel",
        "Voxel",
        "m",
        Ty::Number { min: 0.25, max: 1.0, dec: 2 },
        "0.5",
        "The step of the grid: 0.25, 0.5 or 1 metre. Half of it is four times the matter of the level.",
        |s| num(s.voxel),
        |s, v| {
            let n = as_f32(v)?;
            if !VOXELS.contains(&n) {
                return Err("takes 0.25, 0.5 or 1 metre".into());
            }
            s.voxel = n;
        }
    ),
    key!(
        "depth",
        "Depth",
        "m",
        Ty::Number { min: 0.0, max: 512.0, dec: 1 },
        "32",
        "How far below the height of pos the terrain reaches: how deep it can be dug.",
        |s| num(s.depth),
        |s, v| s.depth = metres(v)?
    ),
    key!(
        "height",
        "Height",
        "m",
        Ty::Number { min: 0.0, max: 512.0, dec: 1 },
        "64",
        "How far above the height of pos the terrain reaches: how high its hills can be. Depth and height are 512 voxels together at most.",
        |s| num(s.height),
        |s, v| s.height = metres(v)?
    ),
    key!(
        "materials",
        "Materials",
        "",
        Ty::Table(
            "a list, 32 at most: `{ name, texture, material = \"materials\\\\earth\", tile = 4, under, steep, grass, fixed }`"
        ),
        "none",
        "What the matter is made of; the flat ground starts of the first one. `texture` is a texture of the game or the module, `material` the game material (steps, hits), `tile` the metres one repeat covers, `under` the name of the material below the surface, `steep` the one a slope shows, `grass` lets grass grow on it, `fixed` keeps the running game's digging out of it.",
        |s| list(s.materials.iter().map(material_value)),
        |s, v| s.materials = materials_of(v)?
    ),
    key!(
        "edits",
        "Edits",
        "",
        Ty::Table("a list, in order: see below"),
        "none",
        "How the ground is made, one edit after the other, over flat ground at the height of pos. Places are metres of the world.",
        |s| list(s.edits.iter().map(|e| edit_value(e))),
        |s, v| s.edits = edits_of(v)?
    ),
];

/// What is wrong with the voxel terrains of a scene as it was read, at its place in `voxels.lua`.
/// A terrain with a mistake is kept as it is written; what cannot be done is left out of the
/// ground alone.
pub(super) fn problems(state: &SceneState, docs: &[super::Doc], dir: &RelPath) -> Vec<Problem> {
    let Some((file, list)) = super::file_of(ObjClass::Voxel) else { return Vec::new() };
    let Some(doc) = docs.iter().find(|d| d.file == file) else { return Vec::new() };
    let rel = dir.join(file).unwrap_or_else(|_| dir.clone());
    let mut out = Vec::new();
    for (i, o) in state.of_class(ObjClass::Voxel).enumerate() {
        let Some(d) = spec(o) else { continue };
        let at = |more: &[Seg], p: Problem| {
            let mut path = vec![Seg::key(list), Seg::item("name", o.name.as_str())];
            path.extend_from_slice(more);
            let s = doc.doc.nearest_span(&path);
            p.in_file(rel.clone()).at(s.line, s.column, s.end_line, s.end_column)
        };
        if state.meta.base.is_set() {
            let why = crate::objects::voxels::refused(state).unwrap_or_default();
            out.push(at(&[], Problem::error("S234", format!("{}: {why}", o.name))));
            continue;
        }
        if i > 0 {
            let text = format!("{} is one voxel terrain too many: a level has one, its first", o.name);
            out.push(at(&[], Problem::error("S233", text)));
            continue;
        }
        if let Err(why) = d.check() {
            out.push(at(&[], Problem::error("S230", format!("{} makes no ground: {why}", o.name))));
        }
        for (j, why) in crate::objects::voxels::left_out(d) {
            let text = format!("edit {} {why}: it is left out of the ground", j + 1);
            out.push(at(&[Seg::key("edits"), Seg::Index(j)], Problem::error("S231", text)));
        }
    }
    out
}

/// The section of the scene's reference on the edits.
pub const REFERENCE: &str = "## The edits of a voxel terrain\n\n\
Each edit is one table on its line, `op` first; a stroke of the Sculpt brush is one edit with a `path`. Where it \
works: `at` with `radius`, `at` with `size` (and `heading` in degrees), a `path` of points with `radius` to each side, \
or nothing of these for all of the terrain (the ops of the ground alone). `falloff` is the metres outside the place \
over which the edit fades out; of `dig`, `fill`, `coat` and `soften` it is how round the body meets the ground.\n\n\
| op | takes | does |\n| --- | --- | --- |\n\
| `raise` | `amount`, `material` | The ground by `amount` metres, below 0 down. |\n\
| `flatten` | `height`, `strength` (1), `material` | The ground to a height of the world. |\n\
| `smooth` | `strength` (1) | Evens the ground out. |\n\
| `noise` | `amount`, `scale` (8), `seed` (0), `material` | Hills of some `scale` metres, up to `amount` high. |\n\
| `ramp` | a `path` of `{ x, y, z }`, `strength` (1), `material` | The ground to the heights of the path's points: a road. |\n\
| `paint` | `material`, `strength` (1), `seed` (0), `file` | The ground's material; with `file`, where the picture is white. |\n\
| `heightmap` | `file`, `low` and `high`, `strength` (1), `material` | The heights of a picture: black at `low`, white at `high`, metres of the world; without them the values of a float TIFF or an `.r32` are metres. |\n\
| `dig` | a place with heights | Takes matter out: a pit, a cave, a tunnel. |\n\
| `fill` | a place with heights, `material` | Puts matter in: a rock, an overhang, a bridge. |\n\
| `coat` | a place with heights, `material` | The material of the matter that is there. |\n\
| `soften` | a place with heights, `strength` (1) | Rounds the matter that is there. |\n\n\
A place of the first seven is `{ x, z }` (`size` too); of `ramp` and of the last four it is `{ x, y, z }`. A picture lies in the scene's folder, beside this file: `file` is its path there. It is \
a 16-bit PNG, a TIFF, or a raw file (`.raw`, `.r16`, `.r32`; square, else `pixels = { width, height }` says its size), its \
top row the north (+z); it lies over all of the terrain, or over `at` and `size`, and what stands at its border goes on \
over the `falloff` round them. It is a source: it stays in the project, \
goes with the scene when that is copied or saved under another name, and does not ship. An edit that does not read is kept as it is written, left out of the ground and named by \
`asset.check` (`S231`).\n\n\
```lua\n\
return {\n\
\x20 voxels = {\n\
\x20   {\n\
\x20     name = \"ground\", pos = { 0, 0, 0 }, size = { 512, 512 },\n\
\x20     materials = {\n\
\x20       { name = \"grass\", texture = \"grnd\\\\grnd_dry_gr\", material = \"materials\\\\grass\", under = \"dirt\", steep = \"rock\", grass = true },\n\
\x20       { name = \"dirt\", texture = \"grnd\\\\grnd_land_01\", steep = \"rock\" },\n\
\x20       { name = \"rock\", texture = \"grnd\\\\grnd_rocks_02\", material = \"materials\\\\concrete\" },\n\
\x20     },\n\
\x20     edits = {\n\
\x20       { op = \"heightmap\", file = \"valley.png\", low = -10, high = 40 },\n\
\x20       { op = \"ramp\", path = { { -80, 4, 0 }, { 0, 6, 10 }, { 90, 5, 0 } }, radius = 4, falloff = 6, material = \"dirt\" },\n\
\x20       { op = \"flatten\", at = { 40, 60 }, radius = 20, falloff = 12, height = 8 },\n\
\x20       { op = \"dig\", path = { { 60, 4, 20 }, { 60, 3, 60 } }, radius = 2.5 },\n\
\x20     },\n\
\x20   },\n\
\x20 },\n\
}\n\
```\n";

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn parse(s: &str) -> Value {
        gz_luadata::parse(&format!("return {s}")).unwrap()
    }

    #[test]
    fn every_edit_reads_back_as_it_was_written() {
        for line in [
            r#"{ op = "raise", at = { 10, -4.5 }, radius = 6, falloff = 4, amount = 2 }"#,
            r#"{ op = "raise", path = { { 0, 0 }, { 4, 1 }, { 9, 3 } }, radius = 3, falloff = 2, amount = -0.5, material = "dirt" }"#,
            r#"{ op = "flatten", at = { 0, 0 }, size = { 20, 12 }, heading = 30, falloff = 4, height = 12.5, strength = 0.5 }"#,
            r#"{ op = "smooth" }"#,
            r#"{ op = "noise", falloff = 8, amount = 3, scale = 40, seed = 7 }"#,
            r#"{ op = "ramp", path = { { 0, 1, 0 }, { 40, 4, 0 } }, radius = 4, falloff = 3, material = "dirt" }"#,
            r#"{ op = "paint", file = "terrain/mask.png", material = "rock" }"#,
            r#"{ op = "paint", at = { 1, 2 }, radius = 4, strength = 0.25, seed = 3, material = "rock" }"#,
            r#"{ op = "heightmap", file = "terrain/a.r16", pixels = { 512, 256 }, low = -10, high = 40 }"#,
            r#"{ op = "heightmap", at = { 5, 5 }, size = { 64, 64 }, file = "terrain/a.r32" }"#,
            r#"{ op = "dig", path = { { 0, 2, 0 }, { 8, 1, 0 } }, radius = 1.5 }"#,
            r#"{ op = "fill", at = { 0, 5, 0 }, size = { 4, 2, 6 }, material = "rock" }"#,
            r#"{ op = "coat", at = { 0, 5, 0 }, radius = 2, material = "rock" }"#,
            r#"{ op = "soften", at = { 0, 5, 0 }, radius = 2, strength = 0.5 }"#,
        ] {
            let e = edit_of(&parse(line)).unwrap_or_else(|e| panic!("{line}: {e}"));
            // an edit of over a hundred columns is written on lines of its own
            let text = gz_luadata::write_value(&edit_value(&e), 0);
            let text = text.split_whitespace().collect::<Vec<_>>().join(" ").replace(", }", " }");
            assert_eq!(text, line);
        }
    }

    #[test]
    fn a_bad_edit_is_a_sentence_and_stays_in_its_place() {
        for (line, why) in [
            (r#"{ op = "melt" }"#, "has the unknown op 'melt'"),
            (r#"{ at = { 0, 0 } }"#, "takes an op"),
            (r#"{ op = "raise", at = { 0, 0 }, radius = 1 }"#, "(raise) takes amount"),
            (r#"{ op = "raise", at = { 0, 0 }, amount = 1 }"#, "(raise) takes radius, or size"),
            (r#"{ op = "raise", radius = 2, amount = 1 }"#, "(raise) takes at"),
            (
                r#"{ op = "raise", at = { 0, 0 }, radius = 1, amount = 1, deep = 2 }"#,
                "(raise) takes no key 'deep'",
            ),
            (r#"{ op = "dig", at = { 0, 0 }, radius = 1 }"#, "(dig) at takes { x, y, z }"),
            (r#"{ op = "dig" }"#, "(dig) takes at with radius or size"),
            (r#"{ op = "ramp", at = { 0, 0, 0 }, radius = 1 }"#, "(ramp) takes a path"),
            (r#"{ op = "heightmap", low = 0, high = 1 }"#, "(heightmap) takes file"),
            (r#"{ op = "heightmap", file = "a.png", low = 0 }"#, "(heightmap) takes high"),
            (r#"{ op = "paint" }"#, "(paint) takes material"),
            (r#"{ op = "smooth", strength = 2 }"#, "(smooth) strength is 0 to 1"),
        ] {
            let e = edit_of(&parse(line)).unwrap_err();
            assert!(e.starts_with(why), "{line}: {e}");
        }
        let v = parse(
            r#"{ { op = "smooth" }, { op = "melt", at = { 1, 2 } }, { op = "smooth", strength = 0.5 } }"#,
        );
        let edits = edits_of(&v).unwrap();
        assert_eq!(edits.len(), 3);
        assert!(matches!(&edits[1].op, Op::Unread { why, .. } if why.contains("'melt'")));
        assert!(gz_luadata::data_eq(&list(edits.iter().map(|e| edit_value(e))), &v));
    }

    #[test]
    fn the_example_of_the_reference_reads() {
        let text = REFERENCE.split("```lua\n").nth(1).unwrap().split("```").next().unwrap();
        let v = gz_luadata::parse(text).unwrap();
        let item = &v.get("voxels").unwrap().arr()[0];
        let mut o = crate::format::default_object(crate::class::ObjClass::Voxel);
        for (k, v) in item.fields() {
            let f = super::super::fields::object_field(o.class, k).unwrap();
            (f.set)(&mut o, v).unwrap_or_else(|e| panic!("{k} {e}"));
        }
        let s = spec(&o).unwrap();
        s.check().unwrap();
        assert!(s.edits.iter().all(|e| s.check_edit(e).is_ok()), "{:?}", s.edits);
        assert_eq!(s.edits.len(), 4);
    }
}
