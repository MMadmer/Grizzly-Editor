//! The ground of the scene's voxel terrain in a scene pass: the chunks the camera needs, meshed by
//! the library's own threads and taken in a few megabytes a pass, and what they are coloured by -
//! the materials' textures and the maps of the surface, of which only what an edit changed is made
//! again. A stroke of a brush is drawn from a field of its own before it is an edit.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};

use glam::{Mat4, Vec3};
use gz_objlib::library::Library;
use gz_render::{
    Aabb, Assets, EditorMaterial, Instance, InstanceFlags, MaterialDesc, MeshData, MeshHandle, MeshVertex,
    SubMesh, TextureData, VOXEL_PATCH, VoxelLook, VoxelPatch, VoxelSurface,
};
use gz_scene::{ObjClass, ObjId, SceneState};
use gz_task::Executors;
use gz_voxel::{Material, UNIT, VoxelBox, VoxelDesc, VoxelField, VoxelMesh, VoxelStream};
use parking_lot::Mutex;
use rayon::prelude::*;
use rustc_hash::FxHashMap;
use tokio::sync::watch;

use crate::draw::Built;

/// What a pass takes in: a mesh of it costs the pass about a millisecond a megabyte.
const UPLOAD: u64 = 3 << 20;
/// The passes a mesh nothing draws any more stays for: pictures built before this one may still
/// be on their way to the device.
const KEEP: u64 = 4;
/// How long the chunks of a picture's own camera stay after it.
const PICTURE_IDLE: Duration = Duration::from_secs(5);
/// The columns of a side of the pieces the maps are made in.
const PIECE: u32 = 256;

/// What a pass hands over.
pub(crate) struct Pass<'a> {
    pub state: &'a SceneState,
    pub lib: &'a Library,
    pub assets: &'a Arc<Assets>,
    pub exec: &'a Executors,
    pub eye: Vec3,
    /// A picture from a camera of its own: it takes nothing of the view's chunks away.
    pub own_camera: bool,
    /// Every chunk and texture is waited for: a picture somebody asked for.
    pub whole: bool,
    /// What the ground is coloured by is this pass's to change ([`VoxelGround::turn`]).
    pub dresses: bool,
    /// Asks for another pass: called once, when the textures have been read.
    pub again: Arc<dyn Fn() + Send + Sync>,
}

/// The ground a stroke makes while it is drawn.
struct Preview {
    /// The stamp of the ground it lies over: another ground is what came of it, or of something
    /// else meanwhile.
    over: u64,
    field: VoxelField,
}

/// The chunks, the maps and the stroke on its way: an `Editor` service. No lock is held over work
/// of the rayon pool: a pass that waited for one its own stack holds would stall the pool.
#[derive(Default)]
pub struct VoxelGround {
    view: Mutex<Chunks>,
    picture: Mutex<Chunks>,
    look: Arc<Mutex<Look>>,
    preview: Mutex<Option<Preview>>,
    /// The last stroke whose button came up: its sender goes when its edit is in the ground.
    landing: Mutex<Option<watch::Receiver<()>>>,
    turn: tokio::sync::Mutex<()>,
}

impl VoxelGround {
    #[must_use]
    pub fn of(editor: &gz_editor::Editor) -> Arc<Self> {
        editor.services.get_or_init(Self::default)
    }

    /// One pass at a time changes what the ground is coloured by. A picture somebody asked for
    /// (`whole`) waits for its turn, the view draws on with what there is.
    pub(crate) async fn turn(&self, whole: bool) -> Option<tokio::sync::MutexGuard<'_, ()>> {
        if whole { Some(self.turn.lock().await) } else { self.turn.try_lock().ok() }
    }

    /// What a stroke over the ground with the stamp `over` has made so far; `None`: there is none.
    pub fn preview(&self, stroke: Option<(u64, VoxelField)>) {
        *self.preview.lock() = stroke.map(|(over, field)| Preview { over, field });
    }

    /// A stroke ends: the next one waits until the sender answered is dropped.
    pub(crate) fn landing(&self) -> watch::Sender<()> {
        let (tx, rx) = watch::channel(());
        *self.landing.lock() = Some(rx);
        tx
    }

    /// The last stroke that ended, while its edit may not be in the ground yet.
    pub(crate) fn before(&self) -> Option<watch::Receiver<()>> {
        self.landing.lock().clone().filter(|rx| rx.has_changed().is_ok())
    }

    /// Adds the ground to the frame. `true` while chunks are on their way: the view draws on.
    pub(crate) fn draw(&self, x: &Pass<'_>, built: &mut Built) -> bool {
        let there = gz_scene::objects::voxels::of(x.state);
        let Some(((object, _), world)) = there.zip(x.lib.ground()) else {
            self.clear(x.assets);
            return false;
        };
        if !(object.flags.visible && x.state.tools.part(ObjClass::Voxel).visible) {
            return false;
        }
        let field = {
            let mut p = self.preview.lock();
            if p.as_ref().is_some_and(|p| p.over != world.stamp) {
                *p = None;
            }
            p.as_ref().map_or_else(|| world.field.clone(), |p| p.field.clone())
        };
        let mut waiting = !x.dresses || wear(&self.look, x, &field, &world.materials);
        let selected = x.state.is_selected(object.id);
        let chunks = if x.own_camera { &self.picture } else { &self.view };
        waiting |= chunks.lock().draw(x, &field, object.id, selected, built);
        if !x.own_camera
            && let Some(mut p) = self.picture.try_lock()
            && p.used.is_some_and(|t| t.elapsed() > PICTURE_IDLE)
        {
            p.clear(x.assets);
        }
        waiting
    }

    fn clear(&self, assets: &Assets) {
        *self.preview.lock() = None;
        self.view.lock().clear(assets);
        self.picture.lock().clear(assets);
        let mut look = self.look.lock();
        if look.worn.take().is_some() {
            // taking away fails at nothing
            let _ = assets.set_voxels(None, &[]);
        }
    }
}

// ---------------------------------------------------------------- the chunks

struct Chunk {
    name: String,
    mesh: MeshHandle,
    corner: Vec3,
    bounds: Aabb,
    level: usize,
}

/// The chunks one camera needs.
#[derive(Default)]
struct Chunks {
    stream: Option<(VoxelStream, VoxelField)>,
    meshes: FxHashMap<u32, Chunk>,
    /// The names of meshes nothing draws any more, with the pass that drew them last.
    gone: VecDeque<(u64, String)>,
    /// Names free for another mesh: the renderer keeps a slot per name for good.
    spare: Vec<String>,
    named: u32,
    pass: u64,
    used: Option<Instant>,
}

impl Chunks {
    fn clear(&mut self, assets: &Assets) {
        if self.used.is_none() {
            return;
        }
        let names: Vec<String> =
            self.meshes.drain().map(|(_, c)| c.name).chain(self.gone.drain(..).map(|(_, n)| n)).collect();
        assets.swap_meshes(Vec::new(), &names);
        self.spare.extend(names);
        self.stream = None;
        self.used = None;
    }

    fn name(&mut self, picture: bool) -> String {
        self.spare.pop().unwrap_or_else(|| {
            self.named += 1;
            format!("@voxels\\{}{}", if picture { 'p' } else { 'v' }, self.named)
        })
    }

    fn draw(
        &mut self,
        x: &Pass<'_>,
        field: &VoxelField,
        id: ObjId,
        selected: bool,
        built: &mut Built,
    ) -> bool {
        self.used = Some(Instant::now());
        self.pass += 1;
        let desc = field.desc();
        if self.stream.as_ref().is_some_and(|(_, was)| was.desc() != desc || !was.of_one_library(field)) {
            self.stream = None;
        }
        match &mut self.stream {
            Some((stream, was)) if was != field => {
                let changed = was.diff(field);
                if !changed.is_empty() {
                    stream.set(field, Some(&changed));
                }
                *was = field.clone();
            }
            Some(_) => {}
            None => {
                let last = self.pass;
                self.gone.extend(self.meshes.drain().map(|(_, c)| (last, c.name)));
                let Ok(made) = VoxelStream::new(field, 0, 1.0) else { return false };
                self.stream = Some((made, field.clone()));
            }
        }
        let Some((stream, _)) = &mut self.stream else { return false };
        let frame = stream.update(x.eye.to_array(), if x.whole { u64::MAX } else { UPLOAD }, x.whole);
        let (start, end, over) = stream.morph();

        for n in &frame.freed {
            if let Some(c) = self.meshes.remove(n) {
                self.gone.push_back((self.pass, c.name));
            }
        }
        let mut add = Vec::with_capacity(frame.uploads.len());
        let mut placed = Vec::with_capacity(frame.uploads.len());
        for m in &frame.uploads {
            let corner = corner_of(m, &desc);
            let Some(data) = mesh_of(m, &desc) else { continue };
            let name = self.name(x.own_camera);
            let bounds = Aabb::new(Vec3::from(m.bounds.lo) - corner, Vec3::from(m.bounds.hi) - corner);
            placed.push((m.id, name.clone(), corner, bounds, m.level as usize));
            add.push((name, data));
        }
        let mut gone = Vec::new();
        while self.gone.front().is_some_and(|(pass, _)| pass + KEEP <= self.pass) {
            gone.extend(self.gone.pop_front().map(|(_, n)| n));
        }
        let handles = x.assets.swap_meshes(add, &gone);
        self.spare.extend(gone);
        for ((n, name, corner, bounds, level), mesh) in placed.into_iter().zip(handles) {
            self.meshes.insert(n, Chunk { name, mesh, corner, bounds, level });
        }

        for c in frame.draws.iter().filter_map(|n| self.meshes.get(n)) {
            let mut i = Instance::new(c.mesh, Mat4::from_translation(c.corner)).with_id(id.0);
            if selected {
                i = i.with_flags(InstanceFlags::SELECTED);
            }
            i.bounds = Some(c.bounds);
            let (from, to) = (start.get(c.level).copied(), end.get(c.level).copied());
            let (from, to) = (from.unwrap_or(f32::MAX), to.unwrap_or(f32::MAX));
            i.morph = [from, 1.0 / (to - from).max(0.01), over * over];
            built.list.instances.push(i);
            built.owners.push(id);
        }
        frame.pending > 0
    }
}

/// Metres of one part of a chunk's vertices.
fn unit_of(m: &VoxelMesh, desc: &VoxelDesc) -> f32 {
    desc.voxel * (1u32 << m.level) as f32 / UNIT as f32
}

/// The place in the world a chunk's vertices are counted from.
fn corner_of(m: &VoxelMesh, desc: &VoxelDesc) -> Vec3 {
    let side = gz_voxel::CHUNK as f32 * desc.voxel * (1u32 << m.level) as f32;
    let half = 32768.0 * unit_of(m, desc);
    Vec3::from(desc.origin) + Vec3::new(m.x as f32 * side, half, m.z as f32 * side)
}

/// A chunk as the renderer's mesh, in metres from its corner: `voxel.wgsl` says what each
/// attribute carries.
fn mesh_of(m: &VoxelMesh, desc: &VoxelDesc) -> Option<MeshData> {
    let unit = unit_of(m, desc);
    let vertices = m
        .vertices
        .iter()
        .map(|v| {
            let (p, q) = (v.p.map(|c| f32::from(c) * unit), v.morph_p.map(|c| f32::from(c) * unit));
            let code = v.morph_n.map(|c| (i16::from(c).max(-127) + 127) as u16);
            MeshVertex {
                position: p,
                normal: octahedral(v.n).to_array(),
                uv: [q[0], q[1]],
                uv2: [q[2], f32::from(v.sky) / 255.0],
                color: [v.material[0], v.material[1], v.material[2], v.corner as u8],
                bones: [code[0], code[1], u16::from(v.morph_sky), 0],
                weights: [0; 4],
            }
        })
        .collect();
    let indices: Vec<u32> = m.indices.iter().map(|i| u32::from(*i)).collect();
    let part =
        SubMesh { indices: 0..indices.len() as u32, material: MaterialDesc::new(EditorMaterial::Voxel) };
    MeshData::new(vertices, indices, vec![part]).ok()
}

fn octahedral(e: [i8; 2]) -> Vec3 {
    let [x, z] = e.map(|c| (f32::from(c) / 127.0).max(-1.0));
    let y = 1.0 - x.abs() - z.abs();
    if y >= 0.0 {
        return Vec3::new(x, y, z).normalize_or(Vec3::Y);
    }
    Vec3::new((1.0 - z.abs()).copysign(x), y, (1.0 - x.abs()).copysign(z)).normalize_or(Vec3::Y)
}

// ---------------------------------------------------------------- the look

#[derive(Clone, Debug, PartialEq)]
struct Wanted {
    names: Vec<String>,
    epoch: u64,
}

/// What the renderer colours the ground by now.
struct Worn {
    field: VoxelField,
    looks: Vec<VoxelLook>,
    /// Whose textures; `None` while the plain ones stand in.
    textures: Option<Wanted>,
}

#[derive(Default)]
struct Look {
    worn: Option<Worn>,
    textures: Option<(Wanted, Arc<TextureData>)>,
    reading: Option<Wanted>,
}

/// Has the renderer colour the ground `field` is. `true` when another pass has to follow.
fn wear(look: &Arc<Mutex<Look>>, x: &Pass<'_>, field: &VoxelField, materials: &[Material]) -> bool {
    let looks: Vec<VoxelLook> = materials
        .iter()
        .enumerate()
        .map(|(i, m)| VoxelLook {
            tile: m.tile,
            steep: m
                .steep
                .as_ref()
                .and_then(|s| materials.iter().position(|o| o.name == *s))
                .map_or(i as u32, |s| s as u32),
        })
        .collect();
    let want =
        Wanted { names: materials.iter().map(|m| m.texture.clone()).collect(), epoch: x.assets.epoch() };

    let mut l = look.lock();
    let have = l.textures.as_ref().filter(|(w, _)| *w == want).map(|(_, t)| t.clone());
    let read_now = have.is_none() && x.whole;
    if have.is_none() && !x.whole && l.reading.as_ref() != Some(&want) {
        l.reading = Some(want.clone());
        read_later(look, x, want.clone());
    }
    let dressed = have.is_some() || read_now;
    let fits = l.worn.as_ref().is_some_and(|w| {
        w.field == *field && w.looks == looks && w.textures.as_ref() == dressed.then_some(&want)
    });
    if fits {
        return false;
    }
    let was = l.worn.as_ref().map(|w| w.field.clone());
    drop(l);

    let textures = match have {
        Some(t) => t,
        None if read_now => Arc::new(x.assets.palette(&want.names)),
        None => Arc::new(plain(looks.len())),
    };
    let desc = field.desc();
    let same = was.as_ref().filter(|w| w.desc() == desc && w.of_one_library(field));
    let changed = same.map(|w| if w == field { VoxelBox::default() } else { w.diff(field) });
    let patches = patches(field, &desc, changed.as_ref());
    let surface = VoxelSurface {
        corner: [desc.origin[0], desc.origin[2]],
        voxel: desc.voxel,
        columns: desc.size,
        looks: looks.clone(),
        textures: textures.clone(),
    };
    let set = x.assets.set_voxels(Some(&surface), &patches);

    let mut l = look.lock();
    if read_now {
        l.textures = Some((want.clone(), textures));
    }
    if set.is_ok() {
        l.worn = Some(Worn { field: field.clone(), looks, textures: dressed.then_some(want) });
    }
    false
}

fn read_later(look: &Arc<Mutex<Look>>, x: &Pass<'_>, want: Wanted) {
    let (look, assets, again) = (look.clone(), x.assets.clone(), x.again.clone());
    let exec = x.exec.clone();
    x.exec.spawn(async move {
        let names = want.names.clone();
        let textures = exec.io(move || assets.palette(&names)).await;
        {
            let mut l = look.lock();
            if l.reading.as_ref() != Some(&want) {
                return;
            }
            l.reading = None;
            l.textures = Some((want, Arc::new(textures)));
        }
        again();
    });
}

/// What stands in while the textures are read: a grey of its own for every material.
fn plain(count: usize) -> TextureData {
    let levels = (0..count).map(|i| {
        let v = 96 + (i * 37 % 80) as u8;
        vec![v, v, v, 255]
    });
    TextureData {
        width: 1,
        height: 1,
        format: gz_render::TexelFormat::Rgba8,
        layers: count as u32,
        levels: levels.collect(),
    }
}

/// The maps of the surface inside a box, or all of them.
fn patches(field: &VoxelField, desc: &VoxelDesc, inside: Option<&VoxelBox>) -> Vec<VoxelPatch> {
    let [w, d] = desc.size;
    // a column's slope and its mips read the columns beside it
    let range = |lo: f32, hi: f32, origin: f32, size: u32| {
        let at = |v: f32, by: f32| ((v - origin) / desc.voxel + by).clamp(0.0, size as f32) as u32;
        let (a, b) = (at(lo, -2.0), at(hi, 3.0));
        (a / VOXEL_PATCH * VOXEL_PATCH, b.div_ceil(VOXEL_PATCH) * VOXEL_PATCH)
    };
    let ((x0, x1), (z0, z1)) = match inside {
        Some(b) if b.is_empty() => return Vec::new(),
        Some(b) => (range(b.lo[0], b.hi[0], desc.origin[0], w), range(b.lo[2], b.hi[2], desc.origin[2], d)),
        None => ((0, w.div_ceil(VOXEL_PATCH) * VOXEL_PATCH), (0, d.div_ceil(VOXEL_PATCH) * VOXEL_PATCH)),
    };
    let pieces: Vec<[u32; 4]> = (z0..z1)
        .step_by(PIECE as usize)
        .flat_map(|z| (x0..x1).step_by(PIECE as usize).map(move |x| [x, z]))
        .map(|[x, z]| [x, z, PIECE.min(x1 - x), PIECE.min(z1 - z)])
        .collect();
    pieces.into_par_iter().map(|p| patch(field, desc, p)).collect()
}

fn patch(field: &VoxelField, desc: &VoxelDesc, [x, z, w, d]: [u32; 4]) -> VoxelPatch {
    let [columns, rows] = desc.size;
    // what there is of the patch and of one column more on every side; past the border, the border
    let (x0, z0) = (x.saturating_sub(1), z.saturating_sub(1));
    let (x1, z1) = ((x + w + 1).min(columns), (z + d + 1).min(rows));
    let (heights, ids) = field.read_top(x0, z0, x1 - x0, z1 - z0);
    let stride = (x1 - x0) as usize;
    let padded = ((w + 2) * (d + 2)) as usize;
    let (mut h, mut m) = (Vec::with_capacity(padded), Vec::with_capacity(padded));
    let inside = |i: u32, at: u32, from: u32, to: u32| (at + i).saturating_sub(1).clamp(from, to - 1) - from;
    for j in 0..d + 2 {
        let row = inside(j, z, z0, z1) as usize * stride;
        for i in 0..w + 2 {
            let at = row + inside(i, x, x0, x1) as usize;
            h.push(heights.get(at).copied().unwrap_or(0));
            m.push(ids.get(at).copied().unwrap_or(0));
        }
    }
    VoxelPatch::new([x, z], [w, d], &h, &m, desc.voxel / UNIT as f32, desc.voxel)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use gz_voxel::{Spec, Voxels};

    /// The linked game's library, where the tests are told of a game.
    fn voxels() -> Option<Arc<Voxels>> {
        let root = std::env::var_os("GRIZZLY_TEST_GAME")?;
        Voxels::of_game(std::path::Path::new(&root)).ok()
    }

    #[test]
    fn a_direction_comes_back_from_its_two_bytes() {
        assert_eq!(octahedral([0, 0]), Vec3::Y);
        assert!(octahedral([127, 0]).distance(Vec3::X) < 1e-4);
        assert!(octahedral([0, -127]).distance(Vec3::NEG_Z) < 1e-4);
        assert!(octahedral([127, 127]).distance(Vec3::NEG_Y) < 1e-4);
    }

    #[test]
    fn the_chunks_stand_where_the_ground_is_and_the_maps_hold_its_slopes() {
        let Some(voxels) = voxels() else { return };
        let mut spec = Spec { size: glam::Vec2::splat(128.0), ..Spec::default() };
        spec.materials = gz_scene::objects::voxels::start().materials;
        let world = voxels.make(&spec, Vec3::new(10.0, 5.0, -20.0), None).unwrap();
        let desc = world.field.desc();
        let m = world.field.mesh(0, 0, 0, true).unwrap();
        let (corner, data) = (corner_of(&m, &desc), mesh_of(&m, &desc).unwrap());
        for v in data.vertices.iter() {
            let at = corner + Vec3::from(v.position);
            assert!((at.y - world.field.height_at(at.x, at.z)).abs() < 0.05, "{at}");
            assert!(Vec3::from(v.normal).y > 0.99);
        }
        let all = patches(&world.field, &desc, None);
        let columns: u32 = all.iter().map(|p| p.w * p.d).sum();
        assert_eq!(columns, desc.size[0] * desc.size[1]);
        let one = VoxelBox { lo: [10.0, 0.0, -20.0], hi: [11.0, 9.0, -19.0] };
        assert!(patches(&world.field, &desc, Some(&one)).iter().map(|p| p.w * p.d).sum::<u32>() <= 128 * 128);
        assert!(patches(&world.field, &desc, Some(&VoxelBox::default())).is_empty());
    }
}
