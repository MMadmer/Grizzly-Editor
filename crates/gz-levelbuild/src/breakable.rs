//! The breakable and climable objects the game files add to `level.spawn`
//! (an export over the faces of the static scene objects).
//!
//! The faces of the static scene objects whose game material is breakable (climable) are
//! gathered in world space; the parts are their connected sets; each part is boxed (RAPID), laid
//! into its box's frame and - when every face of it has a neighbour - cut into fragments that
//! become the bones of a rigid skeleton (`meshes\brkbl#N.ogf` beside the level, a
//! `breakable_object` naming it) or a box shape (`climable_object`).
//!
//! Where this differs from the X-Ray SDK's tool: its welding lost its vertex
//! lookup, so no two faces share a corner, every
//! face is a part of its own without a neighbour and is refused - the X-Ray SDK writes no breakable or climable
//! object, only a message per face. That is a bug there, not a rule: [`VcPacked`] welds properly
//! (a 24 x 16 x 24 grid over the tool's box, a corner joins an earlier one within
//! `EPS_L` found through its cell), so connected faces make parts and the parts export.
//!
//! What the X-Ray SDK does, kept because the files follow it:
//! - The fragments' sizes come from the engine's global generator, seeded from
//!   the CPU clock at start and advanced by everything before; here a generator of its own
//!   starts at 1 (the engine's default seed).
//! - The surfaces of a mesh are walked in file order (the X-Ray SDK walks a map keyed by surface
//!   pointers), which numbers the parts.
//! - A failing part leaves the `brkbl#N.ogf` files of the parts before it on the disk in the X-Ray SDK;
//!   here a failing build writes none.

use glam::{Vec2, Vec3};
use gz_base::{Finding, Findings, SmolStr};
use gz_entities::{Entity, PropContext, PropValue, Settings, Shape};
use gz_fmt_level::i_floor;
use gz_fmt_object::xmath::{Aabb, Mat4};
use gz_fmt_ogf::{BreakableBone, BreakableFace, BreakablePart, Obb, export_breakable, rapid_box};
use gz_scene::{ObjClass, ObjData, SceneState};

use crate::libs::{Engine, mtl_flags};
use crate::prj::Lookup;
use crate::validate::lmapped;
use crate::{BuildError, Result};

/// What the two exports add to the level.
#[derive(Clone, Debug, Default)]
pub struct Exported {
    /// The spawn packets, in the order they open their chunks of `level.spawn`.
    pub spawns: Vec<Vec<u8>>,
    /// `meshes\brkbl#N.ogf` and their bytes, relative to the level folder.
    pub meshes: Vec<(String, Vec<u8>)>,
    pub log: Vec<Finding>,
}

/// The surface a face comes from.
#[derive(Clone, Debug)]
struct Surf {
    shader: SmolStr,
    texture: SmolStr,
    game_mtl: SmolStr,
    two_sided: bool,
}

/// A face of a breakable part's surface.
#[derive(Clone, Debug)]
struct Face {
    vert_id: [usize; 3],
    marked: bool,
    adjs: Vec<usize>,
    o: [Vec3; 3],
    n: [Vec3; 3],
    uv: [Vec2; 3],
    bone_id: i32,
    surf: usize,
}

impl Face {
    /// The area of a face.
    fn area(&self) -> f32 {
        let v0 = sub(self.o[1], self.o[0]);
        let v1 = sub(self.o[2], self.o[0]);
        let sqm0 = v0.x * v0.x + v0.y * v0.y + v0.z * v0.z;
        let sqm1 = v1.x * v1.x + v1.y * v1.y + v1.z * v1.z;
        let d = v0.x * v1.x + v0.y * v1.y + v0.z * v1.z;
        0.5 * (sqm0 * sqm1 - d * d).sqrt()
    }
}

fn sub(a: Vec3, b: Vec3) -> Vec3 {
    Vec3::new(a.x - b.x, a.y - b.y, a.z - b.z)
}

/// A bone of a breakable part.
#[derive(Clone, Debug)]
struct Bone {
    name: String,
    parent: String,
    mtl: SmolStr,
    offset: Vec3,
    f_cnt: u32,
    area: f32,
}

/// A breakable part.
#[derive(Clone, Debug)]
struct Part {
    faces: Vec<usize>,
    bones: Vec<Bone>,
    bbox: Aabb,
    obb: Obb,
    ref_offset: Vec3,
    ref_rotate: Vec3,
    valid: bool,
}

/// The generator with the remainder semantics of `randI(min, max)`.
struct Random(i32);

impl Random {
    fn rand_i(&mut self) -> i32 {
        self.0 = self.0.wrapping_mul(214_013).wrapping_add(2_531_011);
        (self.0 >> 16) & 0x7fff
    }

    /// `randI(min, max)`: `min + randI() % (max - min)`, the remainder taking the dividend's
    /// sign; `None` where the X-Ray SDK divides by zero.
    fn range(&mut self, min: i32, max: i32) -> Option<i32> {
        let span = max.wrapping_sub(min);
        if span == 0 {
            return None;
        }
        Some(min.wrapping_add(self.rand_i() % span))
    }
}

/// Sets the matrix from its rows and the position.
fn obb_matrix(rotate: &[Vec3; 3], c: Vec3) -> Mat4 {
    let [i, j, k] = rotate;
    Mat4([[i.x, i.y, i.z, 0.0], [j.x, j.y, j.z, 0.0], [k.x, k.y, k.z, 0.0], [c.x, c.y, c.z, 1.0]])
}

/// `getHPB(y, x, z)`.
fn get_xyz(m: &Mat4) -> Vec3 {
    let (i, j, k) = (m.row(0), m.row(1), m.row(2));
    let cy = (j.y * j.y + i.y * i.y).sqrt();
    let (h, p, b) = if cy > 16.0 * f32::EPSILON {
        (-k.x.atan2(k.z), -(-k.y).atan2(cy), -i.y.atan2(j.y))
    } else {
        (-(-i.z).atan2(i.x), -(-k.y).atan2(cy), 0.0)
    };
    Vec3::new(p, h, b)
}

/// Normalizes a vector: no guard.
fn normalize(v: Vec3) -> Vec3 {
    let mag = (1.0 / (v.x * v.x + v.y * v.y + v.z * v.z)).sqrt();
    Vec3::new(v.x * mag, v.y * mag, v.z * mag)
}

/// Normalizes a vector safely.
fn normalize_safe(v: Vec3) -> Vec3 {
    let m = v.x * v.x + v.y * v.y + v.z * v.z;
    if m > f32::MIN_POSITIVE {
        let m = (1.0 / m).sqrt();
        Vec3::new(v.x * m, v.y * m, v.z * m)
    } else {
        v
    }
}

fn f2(v: f32) -> String {
    format!("{:.2}", f64::from(v))
}

/// The part extractor.
struct Extractor {
    surfaces: Vec<Surf>,
    faces: Vec<Face>,
    verts: usize,
    adjs: Vec<Vec<usize>>,
    parts: Vec<Part>,
    face_min: u32,
    packer: Option<VcPacked>,
}

/// The vertex welding: corners welded within `eps`, looked up
/// through a grid of 24 x 16 x 24 cells over a box; a new corner is entered into its cell and
/// the cells its `+VMeps` corner reaches.
struct VcPacked {
    verts: Vec<Vec3>,
    cells: Vec<Vec<u32>>,
    min: Vec3,
    scale: Vec3,
    veps: Vec3,
    eps: f32,
    clp: [u32; 3],
}

/// The engine's `EPS_L`.
const ENGINE_EPS_L: f32 = 0.001;

impl VcPacked {
    fn new(bb: &Aabb, eps: f32) -> Self {
        let clp = [23u32, 15, 23];
        let scale = bb.max - bb.min;
        let mut veps = Vec3::new(
            scale.x / clp[0] as f32 / 2.0,
            scale.y / clp[1] as f32 / 2.0,
            scale.z / clp[2] as f32 / 2.0,
        );
        for a in 0..3 {
            if veps[a] >= ENGINE_EPS_L {
                veps[a] = ENGINE_EPS_L;
            }
        }
        let n = ((clp[0] + 1) * (clp[1] + 1) * (clp[2] + 1)) as usize;
        Self { verts: Vec::new(), cells: vec![Vec::new(); n], min: bb.min, scale, veps, eps, clp }
    }

    /// The cell index on one axis: the floor, the `u32` it is stored in clamped to the grid (a
    /// negative one wraps and ends at the last cell, as in the X-Ray SDK).
    fn axis(&self, v: f32, a: usize) -> u32 {
        let f = (v - self.min[a]) / self.scale[a] * self.clp[a] as f32;
        let i = if f.is_finite() { i_floor(f) } else { 0 };
        (i as u32).min(self.clp[a])
    }

    fn cell(&self, x: u32, y: u32, z: u32) -> usize {
        ((x * (self.clp[1] + 1) + y) * (self.clp[2] + 1) + z) as usize
    }

    fn similar(a: Vec3, b: Vec3, e: f32) -> bool {
        (a.x - b.x).abs() < e && (a.y - b.y).abs() < e && (a.z - b.z).abs() < e
    }

    fn add_vert(&mut self, v: Vec3) -> u32 {
        let (ix, iy, iz) = (self.axis(v.x, 0), self.axis(v.y, 1), self.axis(v.z, 2));
        let c = self.cell(ix, iy, iz);
        if let Some(cell) = self.cells.get(c)
            && let Some(p) = cell
                .iter()
                .copied()
                .find(|i| self.verts.get(*i as usize).is_some_and(|w| Self::similar(*w, v, self.eps)))
        {
            return p;
        }
        let p = self.verts.len() as u32;
        self.verts.push(v);
        let e = v + self.veps;
        let (ex, ey, ez) = (self.axis(e.x, 0), self.axis(e.y, 1), self.axis(e.z, 2));
        let mut put = |x: u32, y: u32, z: u32| {
            let i = ((x * (self.clp[1] + 1) + y) * (self.clp[2] + 1) + z) as usize;
            if let Some(cell) = self.cells.get_mut(i) {
                cell.push(p);
            }
        };
        put(ix, iy, iz);
        if ex != ix {
            put(ex, iy, iz);
        }
        if ey != iy {
            put(ix, ey, iz);
        }
        if ez != iz {
            put(ix, iy, ez);
        }
        if ex != ix && ey != iy {
            put(ex, ey, iz);
        }
        if ex != ix && ez != iz {
            put(ex, iy, ez);
        }
        if ey != iy && ez != iz {
            put(ix, ey, ez);
        }
        if ex != ix && ey != iy && ez != iz {
            put(ex, ey, ez);
        }
        p
    }
}

impl Extractor {
    fn new(face_min: u32) -> Self {
        Self {
            surfaces: Vec::new(),
            faces: Vec::new(),
            verts: 0,
            adjs: Vec::new(),
            parts: Vec::new(),
            face_min,
            packer: None,
        }
    }

    /// The welding grid over the tool's box.
    fn init(&mut self, bb: &Aabb, eps: f32) {
        self.packer = Some(VcPacked::new(bb, eps));
    }

    /// Each corner welded onto an earlier one it is `similar` to.
    fn append_face(&mut self, surf: usize, v: [Vec3; 3], n: [Vec3; 3], uv: [Vec2; 3]) {
        let mut vert_id = [0usize; 3];
        for (k, id) in vert_id.iter_mut().enumerate() {
            *id = match self.packer.as_mut() {
                Some(p) => p.add_vert(v[k]) as usize,
                None => self.verts,
            };
            self.verts = self.verts.max(*id + 1);
        }
        self.faces.push(Face { vert_id, marked: false, adjs: Vec::new(), o: v, n, uv, bone_id: -1, surf });
    }

    /// `Process`: the faces around every vertex, the connected parts, each prepared.
    fn process(&mut self, rng: &mut Random, log: &mut Vec<Finding>) -> Result<()> {
        self.adjs = vec![Vec::new(); self.verts];
        for (fi, f) in self.faces.iter().enumerate() {
            for &v in &f.vert_id {
                if let Some(a) = self.adjs.get_mut(v) {
                    a.push(fi);
                }
            }
        }
        for start in 0..self.faces.len() {
            if self.faces[start].marked {
                continue;
            }
            // the recursion, depth first in the X-Ray SDK's order
            let mut part = Vec::new();
            let mut stack: Vec<(usize, usize, usize)> = Vec::new();
            self.faces[start].marked = true;
            part.push(start);
            stack.push((start, 0, 0));
            while let Some((f, k, i)) = stack.last_mut() {
                if *k >= 3 {
                    stack.pop();
                    continue;
                }
                let v = self.faces[*f].vert_id[*k];
                let list = self.adjs.get(v).map_or(&[][..], Vec::as_slice);
                if *i >= list.len() {
                    *k += 1;
                    *i = 0;
                    continue;
                }
                let next = list[*i];
                *i += 1;
                if self.faces[next].marked {
                    continue;
                }
                self.faces[next].marked = true;
                part.push(next);
                stack.push((next, 0, 0));
            }
            self.parts.push(Part {
                faces: part,
                bones: Vec::new(),
                bbox: Aabb::INVALID,
                obb: Obb::INVALID,
                ref_offset: Vec3::ZERO,
                ref_rotate: Vec3::ZERO,
                valid: true,
            });
        }
        for p in 0..self.parts.len() {
            self.prepare(p, rng, log)?;
        }
        Ok(())
    }

    /// Uses a face.
    fn use_face(&mut self, f: usize, cnt: &mut u32, bone: u32, area: &mut f32) {
        let face = &mut self.faces[f];
        face.marked = true;
        face.bone_id = bone as i32;
        *area += face.area();
        *cnt += 1;
    }

    /// Recurses over a fragment, its recursion as a stack.
    fn recurse_fragment(&mut self, start: usize, cnt: &mut u32, bone: u32, max: u32, area: &mut f32) {
        let mut stack: Vec<(Vec<usize>, usize)> = vec![(self.fill_nearest(start, cnt, bone, max, area), 0)];
        while let Some((list, i)) = stack.last_mut() {
            if *i >= list.len() || *cnt >= max {
                stack.pop();
                continue;
            }
            let a = list[*i];
            *i += 1;
            if self.faces[a].bone_id != bone as i32 {
                continue;
            }
            let next = self.fill_nearest(a, cnt, bone, max, area);
            stack.push((next, 0));
        }
    }

    /// The first half of `recurse_fragment`: the face itself, then its free neighbours.
    fn fill_nearest(&mut self, f: usize, cnt: &mut u32, bone: u32, max: u32, area: &mut f32) -> Vec<usize> {
        if !self.faces[f].marked {
            self.use_face(f, cnt, bone, area);
        }
        let mut out = Vec::new();
        let adjs = self.faces[f].adjs.clone();
        for n in adjs {
            if *cnt >= max {
                break;
            }
            if self.faces[n].marked {
                continue;
            }
            self.use_face(n, cnt, bone, area);
            out.push(n);
        }
        out
    }

    /// Prepares a part.
    fn prepare(&mut self, p: usize, rng: &mut Random, log: &mut Vec<Finding>) -> Result<()> {
        let faces = self.parts[p].faces.clone();
        let mut pts = Vec::with_capacity(faces.len() * 3);
        for &f in &faces {
            self.faces[f].marked = false;
            pts.extend_from_slice(&self.faces[f].o);
        }
        let obb = rapid_box(&pts);
        // the neighbours: faces sharing two vertices
        for &a in &faces {
            for k in 0..3 {
                let v = self.faces[a].vert_id[k];
                let list = self.adjs.get(v).cloned().unwrap_or_default();
                for b in list {
                    if a == b {
                        continue;
                    }
                    let (va, vb) = (self.faces[a].vert_id, self.faces[b].vert_id);
                    let shared = va.iter().map(|x| vb.iter().filter(|y| *y == x).count()).sum::<usize>();
                    if shared >= 2 {
                        if !self.faces[a].adjs.contains(&b) {
                            self.faces[a].adjs.push(b);
                        }
                        if !self.faces[b].adjs.contains(&a) {
                            self.faces[b].adjs.push(a);
                        }
                    }
                }
            }
        }
        let m = obb_matrix(&obb.rotate, obb.translate);
        let ref_offset = obb.translate;
        let ref_rotate = get_xyz(&m);
        let inv = Mat4::invert_43(&m);
        let mut bbox = Aabb::INVALID;
        let mut valid = true;
        for &f in &faces {
            let face = &mut self.faces[f];
            if face.adjs.is_empty() {
                let o = face.o[0];
                log.warn(format!("A face at [{},{},{}] touches no other face.", f2(o.x), f2(o.y), f2(o.z)));
                valid = false;
            }
            for k in 0..3 {
                face.n[k] = inv.transform_dir(face.n[k]);
                face.o[k] = inv.transform_tiny(face.o[k]);
                bbox.modify(face.o[k]);
            }
        }
        let part = &mut self.parts[p];
        part.obb = obb;
        part.ref_offset = ref_offset;
        part.ref_rotate = ref_rotate;
        part.bbox = bbox;
        part.valid = valid;
        if valid {
            let bones = self.fragments(&faces, rng)?;
            self.parts[p].bones = bones;
        }
        Ok(())
    }

    /// The bone half of `prepare`: fragments grown from free faces, single faces attached.
    fn fragments(&mut self, faces: &[usize], rng: &mut Random) -> Result<Vec<Bone>> {
        let n = faces.len();
        let calc = i_floor(n as f32 / self.face_min as f32);
        let cnt_max = if calc < 62 { if calc <= 0 { 1 } else { calc } } else { 62 };
        let mut face_max = i_floor(n as f32 / cnt_max as f32 + 0.5);
        face_max = (face_max as f32 * 4.0) as i32;
        let mut bones: Vec<Bone> = Vec::new();
        let mut bone_idx: i32 = 0;
        let mut total: u32 = 0;
        let mut parent = String::new();
        loop {
            let mut found = None;
            for &f in faces {
                if !self.faces[f].marked {
                    found = Some(f);
                    let free = self.faces[f].adjs.iter().filter(|a| !self.faces[**a].marked).count();
                    if free == 0 || free >= 2 {
                        break;
                    }
                }
            }
            let Some(f) = found else { break };
            let mut area = 0.0f32;
            let mut accum = 0u32;
            let max_count = rng
                .range(self.face_min as i32, face_max.wrapping_add(1))
                .ok_or_else(|| BuildError::new("Breakable object: a fragment of no faces was asked for."))?
                as u32;
            self.recurse_fragment(f, &mut accum, bone_idx as u32, max_count, &mut area);
            if accum == 1 {
                self.faces[f].bone_id = -1;
            } else {
                let mtl =
                    self.surfaces.get(self.faces[f].surf).map(|s| s.game_mtl.clone()).unwrap_or_default();
                bones.push(Bone {
                    name: bone_idx.to_string(),
                    parent: parent.clone(),
                    mtl,
                    offset: Vec3::ZERO,
                    f_cnt: accum,
                    area,
                });
                parent = "0".to_owned();
                bone_idx += 1;
                total += accum;
            }
            if bone_idx >= cnt_max {
                break;
            }
        }

        // the faces no fragment took go to a neighbour's fragment; the first pass sends every
        // one of them to fragment 0 (`face_accum_total_saved` starts equal)
        let mut saved = total;
        while (total as usize) < n {
            if saved != total {
                saved = total;
            } else {
                let before = total;
                for &f in faces {
                    if self.faces[f].bone_id == -1 {
                        self.faces[f].marked = true;
                        self.faces[f].bone_id = 0;
                        total += 1;
                    }
                }
                // the X-Ray SDK would loop for ever here; the counts never let it
                if before == total {
                    break;
                }
            }
            for &f in faces {
                if self.faces[f].bone_id != -1 {
                    continue;
                }
                let mut parent_face = None;
                if self.faces[f].adjs.is_empty() {
                    self.faces[f].marked = true;
                    self.faces[f].bone_id = 0;
                    total += 1;
                } else {
                    parent_face = self.faces[f].adjs.iter().copied().find(|a| self.faces[*a].bone_id != -1);
                }
                if let Some(pf) = parent_face {
                    self.faces[f].marked = true;
                    self.faces[f].bone_id = self.faces[pf].bone_id;
                    total += 1;
                }
            }
        }

        // the fragments' centres; the first one's goes to zero, and the others keep theirs
        // (`offs` is a reference to the first bone's offset, zeroed by the first pass)
        for &f in faces {
            let face = &self.faces[f];
            let b = usize::try_from(face.bone_id)
                .ok()
                .and_then(|b| bones.get_mut(b))
                .ok_or_else(|| BuildError::new("Breakable object: a face belongs to no fragment."))?;
            for k in 0..3 {
                b.offset =
                    Vec3::new(b.offset.x + face.o[k].x, b.offset.y + face.o[k].y, b.offset.z + face.o[k].z);
            }
        }
        for b in &mut bones {
            let s = (b.f_cnt * 3) as f32;
            b.offset = Vec3::new(b.offset.x / s, b.offset.y / s, b.offset.z / s);
        }
        for i in 0..bones.len() {
            let offs = bones[0].offset;
            bones[i].offset = sub(bones[i].offset, offs);
        }
        Ok(bones)
    }

    /// The part as the export reads it.
    fn ogf_part(&self, p: &Part) -> BreakablePart {
        let faces = p
            .faces
            .iter()
            .map(|&f| {
                let face = &self.faces[f];
                let s = self.surfaces.get(face.surf);
                BreakableFace {
                    o: face.o,
                    n: face.n,
                    uv: face.uv,
                    bone: face.bone_id as u16,
                    shader: s.map(|s| s.shader.clone()).unwrap_or_default(),
                    texture: s.map(|s| s.texture.clone()).unwrap_or_default(),
                    two_sided: s.is_some_and(|s| s.two_sided),
                }
            })
            .collect();
        let bones = p
            .bones
            .iter()
            .map(|b| BreakableBone {
                name: b.name.as_str().into(),
                parent: b.parent.as_str().into(),
                material: b.mtl.clone(),
                offset: b.offset,
                area: b.area,
            })
            .collect();
        BreakablePart { faces, bones }
    }
}

/// The faces of every mesh of every static scene object: the faces of the surfaces whose
/// game material has `mask`, in world space. `Err` with the messages when a material is
/// unknown or (for breakables) an engine shader is missing or bakes into a light map; the
/// objects after a failing one are still gathered, as the X-Ray SDK breaks the mesh loop only.
fn gather(
    scene: &SceneState,
    lib: Lookup<'_>,
    engine: &Engine,
    mask: u32,
    ignore_shader: bool,
    ex: &mut Extractor,
    log: &mut Vec<Finding>,
) -> bool {
    let mut ok = true;
    for o in scene.of_class(ObjClass::SceneObject) {
        let ObjData::SceneObject(d) = &o.data else { continue };
        let Some(lo) = lib(&d.reference) else { continue };
        let f = lo.object.flags;
        let statik = !f.intersects(
            gz_fmt_object::ObjectFlags::SOUND_OCCLUDER
                | gz_fmt_object::ObjectFlags::DYNAMIC
                | gz_fmt_object::ObjectFlags::HOM
                | gz_fmt_object::ObjectFlags::MULTIPLE_USAGE,
        );
        if !statik {
            continue;
        }
        let xf = o.world();
        'meshes: for mesh in &lo.object.meshes {
            let normals = mesh.vertex_normals();
            for sf in &mesh.surf_faces {
                let Some(s) = lo.object.surfaces.get(sf.surface as usize) else { continue };
                let Some(id) = engine.material_id(&s.game_mtl) else {
                    log.error(format!(
                        "Object '{}', surface '{}' has an invalid game material.",
                        lo.name, s.name
                    ));
                    ok = false;
                    break 'meshes;
                };
                let Some(flags) = engine.material_flags(id) else {
                    log.error(format!(
                        "Object '{}', surface '{}' has an undefined game material.",
                        lo.name, s.name
                    ));
                    ok = false;
                    break 'meshes;
                };
                if flags & mask == 0 {
                    continue;
                }
                if !ignore_shader {
                    if !engine.has_shader(&s.shader) {
                        log.error(format!(
                            "The engine shader '{}' of object '{}', surface '{}', does not exist. The export stopped.",
                            s.shader, lo.name, s.name
                        ));
                        ok = false;
                        break 'meshes;
                    }
                    if lmapped(engine, &s.shader) == Some(true) {
                        log.error(format!(
                            "Object '{}', surface '{}' uses the static engine shader '{}'. The export stopped.",
                            lo.name, s.name, s.shader
                        ));
                        ok = false;
                        break 'meshes;
                    }
                }
                let surf = ex.surfaces.len();
                ex.surfaces.push(Surf {
                    shader: s.shader.clone(),
                    texture: s.texture.clone(),
                    game_mtl: s.game_mtl.clone(),
                    two_sided: s.two_sided(),
                });
                for &fi in sf.faces.iter() {
                    let Some(face) = mesh.faces.get(fi as usize) else { continue };
                    let mut v = [Vec3::ZERO; 3];
                    let mut n = [Vec3::ZERO; 3];
                    let mut uv = [Vec2::ZERO; 3];
                    for k in 0..3 {
                        let p = mesh.points.get(face.v[k].point as usize).copied().unwrap_or(Vec3::ZERO);
                        v[k] = xf.transform_tiny(p);
                        let vn = normals.get(fi as usize * 3 + k).copied().unwrap_or(Vec3::Y);
                        n[k] = normalize(xf.transform_dir(vn));
                        uv[k] = mesh.corner_uv(face.v[k]).unwrap_or(Vec2::ZERO);
                    }
                    ex.append_face(surf, v, n, uv);
                }
            }
        }
    }
    ok
}

/// The box of every scene object that has one.
fn tool_box(scene: &SceneState, lib: Lookup<'_>) -> Option<Aabb> {
    let local = |r: &str| lib(r).map(|o| o.bounds);
    let mut bb: Option<Aabb> = None;
    for o in scene.of_class(ObjClass::SceneObject) {
        let Some(b) = gz_scene::objects::world_box(scene, o, &local) else { continue };
        let (lo, hi) = (Vec3::new(b.min.x, b.min.y, b.min.z), Vec3::new(b.max.x, b.max.y, b.max.z));
        match &mut bb {
            Some(a) => {
                a.modify(lo);
                a.modify(hi);
            }
            None => bb = Some(Aabb { min: lo, max: hi }),
        }
    }
    bb
}

/// An entity of `section`, named and placed.
fn entity(
    section: &str,
    settings: Option<&(dyn Settings + Sync)>,
    name: &str,
    pos: Vec3,
    rot: Vec3,
) -> Result<Entity> {
    let settings = settings.ok_or_else(|| {
        BuildError::new(format!("Can't create '{section}': the game's configs are not loaded."))
    })?;
    let mut e = Entity::create(section, settings)
        .map_err(|err| BuildError::new(format!("Can't create '{section}': {err}")))?;
    let _ = e.set_name(name);
    let _ = e.set_position(pos);
    let _ = e.set_angle(rot);
    Ok(e)
}

/// False when the export failed (the build fails then).
fn breakables(
    scene: &SceneState,
    lib: Lookup<'_>,
    engine: &Engine,
    settings: Option<&(dyn Settings + Sync)>,
    rng: &mut Random,
    out: &mut Exported,
) -> Result<bool> {
    // a level of terrain alone has no static object to take parts from
    let Some(bb) = tool_box(scene, lib) else { return Ok(true) };
    let mut ex = Extractor::new(2);
    ex.init(&bb, ENGINE_EPS_L);
    let mut ok = gather(scene, lib, engine, mtl_flags::BREAKABLE, false, &mut ex, &mut out.log);
    ex.process(rng, &mut out.log)?;
    if !ok {
        return Ok(false);
    }
    for (i, p) in ex.parts.iter().enumerate() {
        if !p.valid {
            out.log.warn(format!("The breakable part #{i} is invalid and is left out."));
            continue;
        }
        let sn = format!("meshes\\brkbl#{i}.ogf");
        match export_breakable(&ex.ogf_part(p)) {
            Ok(e) => {
                out.log.extend(e.warnings.into_iter().map(Finding::warning));
                out.meshes.push((sn.clone(), e.bytes));
            }
            Err(err) => {
                out.log.error(err.to_string());
                out.log.error("A breakable object is invalid.");
                ok = false;
                break;
            }
        }
        let mut e = entity("breakable_object", settings, &sn, p.ref_offset, p.ref_rotate)?;
        let ctx = PropContext::default();
        // `set_visual`: the name without its extension, lower case
        let visual =
            e.properties(&ctx).into_iter().find(|pr| pr.path.ends_with("\\Model\\Visual")).ok_or_else(
                || BuildError::new(format!("Can't set the visual of '{sn}': the entity has none.")),
            )?;
        e.set(&visual.path, &PropValue::Text(sn.clone()), &ctx)
            .map_err(|err| BuildError::new(format!("Can't set the visual of '{sn}': {err}")))?;
        out.spawns.push(e.to_spawn_packet());
    }
    Ok(ok)
}

/// The box's thinnest axis must be the one the normal leans on most; that axis
/// (and the next) turn to face it.
fn orient_to_norm(n: &mut Vec3, rotate: &mut [Vec3; 3], hs: Vec3) -> bool {
    let (mut max_proj, mut min_size) = (0usize, 0usize);
    for k in 1..3 {
        if n[k].abs() > n[max_proj].abs() {
            max_proj = k;
        }
        if hs[k] < hs[min_size] {
            min_size = k;
        }
    }
    if min_size != max_proj {
        return false;
    }
    if n[max_proj] < 0.0 {
        *n = -*n;
        rotate[max_proj] = -rotate[max_proj];
        rotate[(max_proj + 1) % 3] = -rotate[(max_proj + 1) % 3];
    }
    true
}

/// Exports the climable objects.
fn climables(
    scene: &SceneState,
    lib: Lookup<'_>,
    engine: &Engine,
    settings: Option<&(dyn Settings + Sync)>,
    rng: &mut Random,
    out: &mut Exported,
) -> Result<bool> {
    // a level of terrain alone has no static object to take parts from
    let Some(bb) = tool_box(scene, lib) else { return Ok(true) };
    let mut ex = Extractor::new(i32::MAX as u32);
    ex.init(&bb, ENGINE_EPS_L);
    let ok = gather(scene, lib, engine, mtl_flags::CLIMABLE, true, &mut ex, &mut out.log);
    ex.process(rng, &mut out.log)?;
    if !ok {
        return Ok(false);
    }
    for i in 0..ex.parts.len() {
        if !ex.parts[i].valid {
            out.log.warn(format!("The climable part #{i} is invalid and is left out."));
            continue;
        }
        let sn = format!("clmbl#{i}");
        let mut normal = Vec3::ZERO;
        let mut material = SmolStr::default();
        for &f in &ex.parts[i].faces {
            let face = &ex.faces[f];
            for k in 0..3 {
                normal = Vec3::new(normal.x + face.n[k].x, normal.y + face.n[k].y, normal.z + face.n[k].z);
            }
            material = ex.surfaces.get(face.surf).map(|s| s.game_mtl.clone()).unwrap_or_default();
        }
        let mut normal = normalize_safe(normal);
        let p = &mut ex.parts[i];
        let b = p.bbox;
        let half = Vec3::new((b.max.x - b.min.x) * 0.5, (b.max.y - b.min.y) * 0.5, (b.max.z - b.min.z) * 0.5);
        let shape = Shape::Box {
            i: Vec3::new(half.x, 0.0, 0.0),
            j: Vec3::new(0.0, half.y, 0.0),
            k: Vec3::new(0.0, 0.0, half.z),
            c: Vec3::ZERO,
        };
        if !orient_to_norm(&mut normal, &mut p.obb.rotate, p.obb.halfsize) {
            let o = p.ref_offset;
            out.log.warn(format!(
                "A climable object at [{}, {}, {}] is invalid and is left out.",
                f2(o.x),
                f2(o.y),
                f2(o.z)
            ));
            continue;
        }
        let m = obb_matrix(&p.obb.rotate, p.obb.translate);
        p.ref_rotate = get_xyz(&m);
        let mut e = entity("climable_object", settings, &sn, p.ref_offset, p.ref_rotate)?;
        e.set_shapes(&[shape]).map_err(|err| BuildError::new(format!("Can't shape '{sn}': {err}")))?;
        // `set_additional_info`: the material of the faces
        e.set_climable_material(&material)
            .map_err(|err| BuildError::new(format!("Can't set the material of '{sn}': {err}")))?;
        out.spawns.push(e.to_spawn_packet());
    }
    Ok(ok)
}

/// The export past the objects: the breakable objects, then the climable
/// ones. `Ok(false)` with the log when the export fails.
pub fn export(
    scene: &SceneState,
    lib: Lookup<'_>,
    engine: &Engine,
    settings: Option<&(dyn Settings + Sync)>,
) -> Result<(bool, Exported)> {
    let mut out = Exported::default();
    let mut rng = Random(1);
    if !breakables(scene, lib, engine, settings, &mut rng, &mut out)? {
        return Ok((false, out));
    }
    if !climables(scene, lib, engine, settings, &mut rng, &mut out)? {
        return Ok((false, out));
    }
    Ok((true, out))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn handed(r: &[Vec3; 3]) -> f32 {
        r[0].cross(r[1]).dot(r[2])
    }

    /// A box of 12 triangles around `c` of half size `h`, its corners shared as `weld` says.
    fn box_faces(ex: &mut Extractor, c: Vec3, h: f32, weld: bool) {
        let corner = |i: usize| {
            Vec3::new(
                c.x + if i & 1 != 0 { h } else { -h },
                c.y + if i & 2 != 0 { h } else { -h },
                c.z + if i & 4 != 0 { h } else { -h },
            )
        };
        let quads = [[0, 1, 3, 2], [4, 6, 7, 5], [0, 4, 5, 1], [2, 3, 7, 6], [0, 2, 6, 4], [1, 5, 7, 3]];
        let base = ex.verts;
        if weld {
            ex.verts += 8;
        }
        for q in quads {
            for t in [[q[0], q[1], q[2]], [q[0], q[2], q[3]]] {
                let v = t.map(corner);
                if weld {
                    ex.faces.push(Face {
                        vert_id: t.map(|i| base + i),
                        marked: false,
                        adjs: Vec::new(),
                        o: v,
                        n: [Vec3::Y; 3],
                        uv: [Vec2::ZERO; 3],
                        bone_id: -1,
                        surf: 0,
                    });
                } else {
                    ex.append_face(0, v, [Vec3::Y; 3], [Vec2::ZERO; 3]);
                }
            }
        }
    }

    fn surf() -> Surf {
        Surf {
            shader: "models\\model".into(),
            texture: "glass\\a".into(),
            game_mtl: "materials\\glass".into(),
            two_sided: false,
        }
    }

    #[test]
    fn two_boxes_without_welding_give_a_part_per_face_none_valid() {
        // what the X-Ray SDK does with any scene: no corner is shared
        let mut ex = Extractor::new(2);
        ex.surfaces.push(surf());
        box_faces(&mut ex, Vec3::ZERO, 1.0, false);
        box_faces(&mut ex, Vec3::new(2.0, 0.0, 0.0), 1.0, false);
        let mut log = Vec::new();
        ex.process(&mut Random(1), &mut log).unwrap();
        assert_eq!(ex.parts.len(), 24);
        assert!(ex.parts.iter().all(|p| !p.valid && p.faces.len() == 1));
        assert_eq!(log.len(), 24);
        assert_eq!(log[0], Finding::warning("A face at [-1.00,-1.00,-1.00] touches no other face."));
    }

    #[test]
    fn welded_corners_make_two_boxes_two_parts() {
        // the SDK's welding: the corners the faces of a box share are found through the grid
        let mut ex = Extractor::new(2);
        // the boxes stand apart: two touching ones would share four corners and be one part
        ex.init(&Aabb { min: Vec3::new(-1.0, -1.0, -1.0), max: Vec3::new(4.0, 1.0, 1.0) }, ENGINE_EPS_L);
        ex.surfaces.push(surf());
        box_faces(&mut ex, Vec3::ZERO, 1.0, false);
        box_faces(&mut ex, Vec3::new(3.0, 0.0, 0.0), 1.0, false);
        assert_eq!(ex.verts, 16);
        let mut log = Vec::new();
        ex.process(&mut Random(1), &mut log).unwrap();
        assert!(log.is_empty(), "{log:?}");
        assert_eq!(ex.parts.len(), 2);
        assert!(ex.parts.iter().all(|p| p.valid && p.faces.len() == 12));
    }

    #[test]
    fn a_corner_near_a_cell_edge_is_found_from_the_next_cell() {
        let mut v = VcPacked::new(&Aabb { min: Vec3::ZERO, max: Vec3::splat(23.0) }, ENGINE_EPS_L);
        let a = v.add_vert(Vec3::new(0.9999, 0.5, 0.5));
        let b = v.add_vert(Vec3::new(1.0003, 0.5, 0.5));
        let c = v.add_vert(Vec3::new(1.5, 0.5, 0.5));
        assert_eq!(a, b);
        assert_ne!(a, c);
    }

    #[test]
    fn two_connected_boxes_give_two_parts_with_fragments() {
        // the machinery past `add_vert`, on corners shared within each box: two parts
        let mut ex = Extractor::new(2);
        ex.surfaces.push(surf());
        box_faces(&mut ex, Vec3::ZERO, 1.0, true);
        box_faces(&mut ex, Vec3::new(2.0, 0.0, 0.0), 1.0, true);
        let mut log = Vec::new();
        ex.process(&mut Random(1), &mut log).unwrap();
        assert!(log.is_empty(), "{log:?}");
        assert_eq!(ex.parts.len(), 2);
        for p in &ex.parts {
            assert!(p.valid);
            assert_eq!(p.faces.len(), 12);
            // every face belongs to a fragment, the first fragment sits at zero
            assert!(p.faces.iter().all(|f| ex.faces[*f].bone_id >= 0));
            assert!(!p.bones.is_empty() && p.bones[0].offset == Vec3::ZERO);
            assert_eq!(p.bones[0].parent, "");
            assert!(p.bones.iter().skip(1).all(|b| b.parent == "0"));
            // the part's frame is the box's, a right-handed one, its box around the origin
            assert!((handed(&p.obb.rotate) - 1.0).abs() < 1e-4);
            assert!(p.bbox.min.abs_diff_eq(-p.bbox.max, 1e-4));
        }
        assert!(ex.parts[1].ref_offset.abs_diff_eq(Vec3::new(2.0, 0.0, 0.0), 1e-4));
        // the part exports as a rigid skeleton
        let e = export_breakable(&ex.ogf_part(&ex.parts[0])).unwrap();
        let v = gz_fmt_ogf::Visual::read(&e.bytes).unwrap();
        assert_eq!(v.kind(), gz_fmt_ogf::MT::SKELETON_RIGID);
        assert_eq!(v.bones.len(), ex.parts[0].bones.len());
    }

    #[test]
    fn a_scene_of_two_climable_boxes_gives_two_parts() {
        use std::path::PathBuf;
        use std::sync::Arc;

        use gz_fmt_object::{Face as MFace, FaceVert, Mesh, Object as EditObject, SurfFaces, Surface};
        use gz_fmt_xr::{GameMaterial, GameMaterials};
        use gz_objlib::library::LibraryObject;
        use gz_scene::Object;
        use gz_scene::objects::SceneObjectData;

        let corners: Vec<Vec3> = (0..8)
            .map(|i| {
                Vec3::new(
                    if i & 1 != 0 { 1.0 } else { -1.0 },
                    if i & 2 != 0 { 1.0 } else { -1.0 },
                    if i & 4 != 0 { 1.0 } else { -1.0 },
                )
            })
            .collect();
        let quads = [[0u32, 1, 3, 2], [4, 6, 7, 5], [0, 4, 5, 1], [2, 3, 7, 6], [0, 2, 6, 4], [1, 5, 7, 3]];
        let fv = |p: u32| FaceVert { point: p, vmref: 0 };
        let faces: Vec<MFace> = quads
            .iter()
            .flat_map(|q| {
                [MFace { v: [fv(q[0]), fv(q[1]), fv(q[2])] }, MFace { v: [fv(q[0]), fv(q[2]), fv(q[3])] }]
            })
            .collect();
        let mesh = Mesh {
            name: "box".into(),
            points: Arc::from(corners),
            faces: Arc::from(faces),
            smooth_groups: Arc::from(vec![0u32; 12]),
            surf_faces: vec![SurfFaces { surface: 0, faces: Arc::from((0..12).collect::<Vec<u32>>()) }],
            ..Mesh::default()
        };
        let object = EditObject {
            surfaces: vec![Surface {
                name: "s".into(),
                texture: "wood\\a".into(),
                shader: "models\\model".into(),
                game_mtl: "materials\\ladder".into(),
                fvf: 0x112,
                ..Surface::default()
            }],
            meshes: vec![mesh],
            ..EditObject::default()
        };
        let lo = Arc::new(LibraryObject::from_object("props\\ladder", PathBuf::new(), object));
        let look = move |_: &str| Some(lo.clone());
        let ladder = GameMaterial {
            id: 7,
            name: "materials\\ladder".into(),
            desc: "".into(),
            flags: mtl_flags::CLIMABLE,
            friction: 1.0,
            damping: 1.0,
            spring: 1.0,
            bounce_start_velocity: 0.0,
            bouncing: 0.0,
            shoot_factor: 0.0,
            bounce_damage_factor: 0.0,
            vis_transparency_factor: 0.0,
            snd_occlusion_factor: 0.0,
            shoot_factor_mp: 0.0,
            flotation_factor: None,
            injurious_speed: None,
            density_factor: None,
        };
        let engine = Engine {
            materials: Some(GameMaterials { materials: vec![ladder], ..GameMaterials::default() }),
            ..Engine::default()
        };
        let mut scene = SceneState::default();
        // apart: ladders at 0 and 2 would touch at x = 1 and weld into one part
        for (i, x) in [0.0f32, 3.0].into_iter().enumerate() {
            let mut o = Object::new(
                ObjClass::SceneObject,
                &format!("ladder_{i}"),
                ObjData::SceneObject(SceneObjectData::library("props\\ladder")),
            );
            o.xform.position = Vec3::new(x, 0.0, 0.0);
            scene.insert(o);
        }
        // nothing is breakable; the two climable boxes share no face: two parts, both valid
        let bb = tool_box(&scene, &look).unwrap();
        let mut ex = Extractor::new(i32::MAX as u32);
        ex.init(&bb, ENGINE_EPS_L);
        let mut log = Vec::new();
        assert!(gather(&scene, &look, &engine, mtl_flags::CLIMABLE, true, &mut ex, &mut log));
        ex.process(&mut Random(1), &mut log).unwrap();
        assert_eq!(ex.parts.len(), 2);
        assert!(ex.parts.iter().all(|p| p.valid && p.faces.len() == 12));
        // the export reaches the climable objects, which need the game's configs
        let made = export(&scene, &look, &engine, None);
        assert!(
            made.is_err_and(|e| e.0 == "Can't create 'climable_object': the game's configs are not loaded.")
        );
        // a surface whose material the library lacks fails the export
        let empty = Engine { materials: Some(GameMaterials::default()), ..Engine::default() };
        let (ok, out) = export(&scene, &look, &empty, None).unwrap();
        assert!(!ok);
        assert_eq!(
            out.log[0],
            Finding::error("Object 'props\\ladder', surface 's' has an invalid game material.")
        );
    }

    #[test]
    fn the_random_range_keeps_the_remainder_semantics() {
        let mut r = Random(1);
        // the first draw of a generator started at 1 is 41
        assert_eq!(r.range(0, 1000), Some(41));
        // a negative span: the remainder keeps the dividend's sign
        let mut r = Random(1);
        assert_eq!(r.range(i32::MAX, 8), Some(i32::MAX.wrapping_add(41)));
        assert_eq!(r.range(3, 3), None);
    }

    #[test]
    fn the_climable_axis_turns_to_its_normal() {
        let mut n = Vec3::new(0.0, -1.0, 0.0);
        let mut r = [Vec3::X, Vec3::Y, Vec3::Z];
        assert!(orient_to_norm(&mut n, &mut r, Vec3::new(1.0, 0.1, 1.0)));
        assert_eq!(n, Vec3::Y);
        assert_eq!(r, [Vec3::X, -Vec3::Y, -Vec3::Z]);
        let mut up = Vec3::Y;
        assert!(!orient_to_norm(&mut up, &mut r, Vec3::new(0.1, 1.0, 1.0)));
    }

    #[test]
    fn the_angles_are_the_engines() {
        // a quarter turn about y (heading) comes back as y
        let m = Mat4::hpb(0.5, 0.0, 0.0);
        let xyz = get_xyz(&m);
        assert!((xyz.y - 0.5).abs() < 1e-6 && xyz.x.abs() < 1e-6 && xyz.z.abs() < 1e-6, "{xyz:?}");
    }
}
