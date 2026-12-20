//! The terrain a spec says, made by the linked game's library.

use std::fmt;
use std::hash::Hasher;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use glam::{Vec2, Vec3};
use gz_win::{VoxelBox, VoxelCollider, VoxelField, VoxelHit, VoxelLib, VoxelLibError};
use parking_lot::Mutex;

use crate::model::{Edit, Picture, Spec};
use crate::ops::op_of;
use crate::picture::{Heights, read_picture};

/// Every so many edits the field made so far is kept: an edit in the middle of the list works out
/// a part of it again.
const KEEP_EVERY: usize = 32;
/// The makings whose fields stay: an undo finds its terrain ready.
const KEEP_MAKINGS: usize = 24;
/// The triangles a world keeps for rays, bytes.
const COLLIDER_BYTES: u64 = 48 << 20;

/// Why there is no terrain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Missing {
    /// No game is linked, or the one that is has no `xrVoxel.dll`.
    NoLibrary,
    Library(VoxelLibError),
    /// The text's fault.
    Text(String),
}

impl fmt::Display for Missing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoLibrary => {
                f.write_str("the linked game makes no voxel terrain: Dead Air: Refined 1.7.0 or later does")
            }
            Self::Library(e) => e.fmt(f),
            Self::Text(e) => f.write_str(e),
        }
    }
}

const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const PRIME: u64 = 0x0100_0000_01b3;

/// FNV-1a: one number for one text, on every machine.
struct Fnv(u64);

impl Hasher for Fnv {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for b in bytes {
            self.0 = (self.0 ^ u64::from(*b)).wrapping_mul(PRIME);
        }
    }
}

/// A terrain as it is: its matter, and the queries of it.
pub struct World {
    pub field: VoxelField,
    /// What it was made from, as one number: the text and its pictures.
    pub stamp: u64,
    /// The names of the materials and the game's, by index.
    pub materials: Vec<crate::model::Material>,
    /// The edits that could not be done, by their place in the list, with a sentence each.
    pub refused: Vec<(usize, String)>,
    pub bounds: VoxelBox,
    /// The pictures its edits read, by the edit's place in the list, each as a number of its
    /// values.
    pictures: Vec<(usize, u64)>,
    collider: VoxelCollider,
}

impl fmt::Debug for World {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("World")
            .field("stamp", &self.stamp)
            .field("bounds", &self.bounds)
            .finish_non_exhaustive()
    }
}

impl World {
    fn new(
        field: VoxelField,
        stamp: u64,
        materials: Vec<crate::model::Material>,
        refused: Vec<(usize, String)>,
        pictures: Vec<(usize, u64)>,
    ) -> Result<Self, String> {
        let collider = VoxelCollider::new(&field, COLLIDER_BYTES)?;
        Ok(Self { bounds: field.bounds(), field, stamp, materials, refused, pictures, collider })
    }

    /// The nearest face a ray meets from its outer side.
    #[must_use]
    pub fn ray(&self, start: Vec3, dir: Vec3, range: f32) -> Option<VoxelHit> {
        self.collider.ray(start.to_array(), dir.to_array(), range, true)
    }

    /// Every triangle of the ground whose box meets a box.
    #[must_use]
    pub fn triangles(&self, lo: Vec3, hi: Vec3) -> Vec<VoxelHit> {
        self.collider.triangles(lo.to_array(), hi.to_array())
    }

    /// The ground seen from above; `None` outside of the terrain.
    #[must_use]
    pub fn height(&self, x: f32, z: f32) -> Option<f32> {
        let b = &self.bounds;
        let inside = (b.lo[0]..=b.hi[0]).contains(&x) && (b.lo[2]..=b.hi[2]).contains(&z);
        inside.then(|| self.field.height_at(x, z))
    }

    /// The terrain with more edits done, for a picture of a stroke before it is one; `spec` and
    /// `middle` are what this was made of.
    pub fn with(&self, spec: &Spec, middle: Vec3, edits: &[Edit]) -> Result<VoxelField, String> {
        let ops = edits.iter().map(|e| op_of(spec, middle, e, None)).collect::<Result<Vec<_>, _>>()?;
        Ok(self.field.edit(&ops)?.0)
    }

    /// The shape of the ground near some rectangles of x and z, as a number: it stays while only
    /// edits that reach none of them, or that change no more than a material, come, go or change.
    /// `spec` and `middle` are what this was made of.
    #[must_use]
    pub fn stamp_near(&self, spec: &Spec, middle: Vec3, places: &[[Vec2; 2]]) -> u64 {
        let mut h = Fnv(OFFSET);
        spec.feed_grid(middle, &mut h);
        for (i, e) in spec.edits.iter().enumerate().filter(|(_, e)| e.shapes()) {
            let near = e
                .reach()
                .is_none_or(|[lo, hi]| places.iter().any(|p| lo.cmple(p[1]).all() && hi.cmpge(p[0]).all()));
            if near {
                e.feed(&mut h);
                let picture = self.pictures.iter().find(|p| p.0 == i).map_or(0, |p| p.1);
                h.write_u64(picture);
            }
        }
        h.finish()
    }

    /// The chunks that cover the terrain, from those of the level of detail `coarsest` down: one
    /// that `finer` says is too coarse - its level and its rectangle of x and z - gives way to the
    /// four below it. In a fixed order, each a level and the chunk's place.
    #[must_use]
    pub fn cover(&self, coarsest: u32, finer: impl Fn(u32, Vec2, Vec2) -> bool) -> Vec<(u32, i32, i32)> {
        let desc = self.field.desc();
        let origin = Vec2::new(desc.origin[0], desc.origin[2]);
        let over = |n: u32| n.div_ceil(crate::CHUNK << coarsest) as i32;
        let (across, along) = (over(desc.size[0]), over(desc.size[1]));
        let mut open: Vec<(u32, i32, i32)> =
            (0..along).flat_map(|z| (0..across).map(move |x| (coarsest, x, z))).collect();
        let mut out = Vec::new();
        while let Some((level, x, z)) = open.pop() {
            let side = desc.voxel * (crate::CHUNK << level) as f32;
            let lo = origin + Vec2::new(x as f32, z as f32) * side;
            if level > 0 && finer(level, lo, lo + Vec2::splat(side)) {
                open.extend([(0, 0), (1, 0), (0, 1), (1, 1)].map(|(i, j)| (level - 1, x * 2 + i, z * 2 + j)));
            } else {
                out.push((level, x, z));
            }
        }
        out.sort_unstable();
        out
    }

    /// The faces of a chunk of one level of detail in the world, corners in the order the front is
    /// seen: the chunk (`x`, `z`) covers [`crate::CHUNK`] voxels of twice the side per level.
    #[must_use]
    pub fn faces(&self, level: u32, x: i32, z: i32) -> Vec<[Vec3; 3]> {
        let Some(m) = self.field.mesh(level, x, z, false) else { return Vec::new() };
        let desc = self.field.desc();
        let cell = desc.voxel * (1u32 << level) as f32;
        let side = cell * crate::CHUNK as f32;
        let corner = Vec3::from(desc.origin) + Vec3::new(x as f32 * side, 0.0, z as f32 * side);
        let unit = cell / crate::UNIT as f32;
        let at = |i: &u16| {
            let p = m.vertices.get(usize::from(*i)).map_or([0; 3], |v| v.p);
            corner + Vec3::new(f32::from(p[0]), f32::from(p[1]) + 32768.0, f32::from(p[2])) * unit
        };
        m.indices.as_chunks::<3>().0.iter().map(|t| [at(&t[0]), at(&t[1]), at(&t[2])]).collect()
    }

    /// The level's file: the ground the game starts with.
    pub fn file(&self) -> Result<Vec<u8>, String> {
        self.field.as_base()?.save()
    }
}

struct Kept {
    stamp: u64,
    field: VoxelField,
    /// The last making that went through it.
    used: u64,
}

struct KeptPicture {
    path: PathBuf,
    pixels: Option<[u32; 2]>,
    seen: (SystemTime, u64),
    /// Of the values.
    stamp: u64,
    heights: Arc<Heights>,
    used: u64,
}

#[derive(Default)]
struct Cache {
    made: u64,
    fields: Vec<Kept>,
    pictures: Vec<KeptPicture>,
    last: Option<Arc<World>>,
}

/// The library of a game and what it made lately. Shared by the scene, its jobs and its pictures.
pub struct Voxels {
    lib: Arc<VoxelLib>,
    cache: Mutex<Cache>,
}

impl fmt::Debug for Voxels {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Voxels").field("lib", &self.lib).finish_non_exhaustive()
    }
}

impl Voxels {
    /// The library of the game at `root`. Blocking.
    pub fn of_game(root: &Path) -> Result<Arc<Self>, Missing> {
        let dll = root.join("xrVoxel.dll");
        if !dll.is_file() {
            return Err(Missing::NoLibrary);
        }
        let lib = VoxelLib::load(&dll).map_err(Missing::Library)?;
        Ok(Arc::new(Self { lib, cache: Mutex::new(Cache::default()) }))
    }

    #[must_use]
    pub fn lib(&self) -> &Arc<VoxelLib> {
        &self.lib
    }

    /// A picture beside the scene's files. Read once while its file stays as it is.
    fn picture(&self, dir: Option<&Path>, p: &Picture) -> Result<(u64, Arc<Heights>), String> {
        let of = |e: String| format!("{} {e}", p.file);
        let dir = dir.ok_or_else(|| {
            of("is not read: the scene has no file yet, and its pictures lie in its folder".into())
        })?;
        let path = dir.join(&p.file);
        let meta = std::fs::metadata(&path).map_err(|e| of(format!(": {}", gz_base::io_reason(&e))))?;
        let seen = (meta.modified().unwrap_or(SystemTime::UNIX_EPOCH), meta.len());
        {
            let mut c = self.cache.lock();
            let made = c.made;
            if let Some(k) =
                c.pictures.iter_mut().find(|k| k.path == path && k.pixels == p.pixels && k.seen == seen)
            {
                k.used = made;
                return Ok((k.stamp, k.heights.clone()));
            }
        }
        let heights = Arc::new(read_picture(&path, p.pixels).map_err(of)?);
        let stamp =
            heights.values.iter().fold(OFFSET, |h, v| (h ^ u64::from(v.to_bits())).wrapping_mul(PRIME));
        let mut c = self.cache.lock();
        let used = c.made;
        c.pictures.retain(|k| k.path != path);
        c.pictures.push(KeptPicture { path, pixels: p.pixels, seen, stamp, heights: heights.clone(), used });
        drop(c);
        Ok((stamp, heights))
    }

    /// The terrain `spec` says round `middle`, its pictures read from the scene's folder `dir`
    /// (none for a scene without a file). What
    /// an earlier making shares with this one is not worked out again; an edit that cannot be done
    /// is left out and named ([`World::refused`]). Blocking.
    pub fn make(&self, spec: &Spec, middle: Vec3, dir: Option<&Path>) -> Result<Arc<World>, Missing> {
        spec.check().map_err(Missing::Text)?;
        let mut h = Fnv(OFFSET);
        spec.feed_ground(middle, &mut h);
        // the stamp of the terrain after so many edits
        let mut stamps = vec![h.finish()];
        let mut pictures = Vec::with_capacity(spec.edits.len());
        for e in &spec.edits {
            e.feed(&mut h);
            let picture = e.op.picture().map(|p| self.picture(dir, p));
            match &picture {
                Some(Ok((stamp, _))) => h.write_u64(*stamp),
                Some(Err(e)) => h.write(e.as_bytes()),
                None => {}
            }
            pictures.push(picture);
            stamps.push(h.finish());
        }
        let stamp = h.finish();
        let read = pictures
            .iter()
            .enumerate()
            .filter_map(|(i, p)| Some((i, p.as_ref()?.as_ref().ok()?.0)))
            .collect::<Vec<_>>();

        let (found, made) = {
            let mut c = self.cache.lock();
            if let Some(w) = c.last.as_ref().filter(|w| w.stamp == stamp && w.refused.is_empty()) {
                return Ok(w.clone());
            }
            c.made += 1;
            let made = c.made;
            let mut found: Option<(usize, VoxelField)> = None;
            for k in &mut c.fields {
                if let Some(i) = stamps.iter().rposition(|s| *s == k.stamp) {
                    k.used = made;
                    if found.as_ref().is_none_or(|(at, _)| *at < i) {
                        found = Some((i, k.field.clone()));
                    }
                }
            }
            (found, made)
        };
        // an edit refused in the part that is kept is refused again, for its sentence
        let op = |i: usize| {
            let e = &spec.edits[i];
            match &pictures[i] {
                Some(Err(why)) => Err(format!("({}) {why}", e.op.name())),
                Some(Ok((_, p))) => op_of(spec, middle, e, Some(p)),
                None => op_of(spec, middle, e, None),
            }
        };
        let (from, mut field) = match found {
            Some(x) => x,
            None => {
                let desc = spec.desc(middle);
                let ground = middle.y - desc.origin[1];
                let f =
                    VoxelField::create(&self.lib, &desc, &spec.palette(), ground).map_err(Missing::Text)?;
                (0, f)
            }
        };
        let mut refused: Vec<(usize, String)> =
            (0..from).filter_map(|i| op(i).err().map(|e| (i, e))).collect();
        let mut keep = Vec::new();
        let mut at = from;
        while at < spec.edits.len() {
            // up to the next place to keep, the last edit alone: the one an author is at
            let last = spec.edits.len() - 1;
            let to = if at < last { ((at / KEEP_EVERY + 1) * KEEP_EVERY).min(last) } else { last + 1 };
            let mut ops = Vec::with_capacity(to - at);
            for i in at..to {
                match op(i) {
                    Ok(o) => ops.push((i, o)),
                    Err(e) => refused.push((i, e)),
                }
            }
            let list: Vec<_> = ops.iter().map(|(_, o)| o.clone()).collect();
            match field.edit(&list) {
                Ok((f, _)) => field = f,
                // one of them is no edit for the library: each by itself, to know which
                Err(_) => {
                    for (i, o) in ops {
                        match field.edit(&[o]) {
                            Ok((f, _)) => field = f,
                            Err(e) => refused.push((i, format!("({}) {e}", spec.edits[i].op.name()))),
                        }
                    }
                }
            }
            at = to;
            keep.push((stamps[at], field.clone()));
        }
        if spec.edits.is_empty() && from == 0 {
            keep.push((stamps[0], field.clone()));
        }
        let world =
            Arc::new(World::new(field, stamp, spec.materials.clone(), refused, read).map_err(Missing::Text)?);
        let mut c = self.cache.lock();
        for (stamp, field) in keep {
            if !c.fields.iter().any(|k| k.stamp == stamp) {
                c.fields.push(Kept { stamp, field, used: made });
            }
        }
        let oldest = c.made.saturating_sub(KEEP_MAKINGS as u64);
        c.fields.retain(|k| k.used >= oldest);
        c.pictures.retain(|k| k.used >= oldest);
        c.last = Some(world.clone());
        Ok(world)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::model::{Material, Op, Place};
    use glam::Vec2;

    /// The library of the game the corpus tests read.
    fn voxels() -> Option<Arc<Voxels>> {
        let root = gz_corpus::game_root()?;
        match Voxels::of_game(&root) {
            Ok(v) => Some(v),
            Err(Missing::NoLibrary) => {
                gz_corpus::skipped("the game has no voxel terrain library");
                None
            }
            Err(e) => panic!("{e}"),
        }
    }

    fn spec() -> Spec {
        let m = |name: &str| Material {
            name: name.into(),
            texture: "terrain/terrain_dirt".into(),
            ..Material::default()
        };
        Spec {
            size: Vec2::splat(96.0),
            materials: vec![m("grass"), m("rock")],
            edits: vec![
                Arc::new(Edit::new(
                    Op::Flatten { height: 14.0, strength: 1.0 },
                    Place::Round { at: Vec3::ZERO, radius: 10.0 },
                )),
                Arc::new(Edit {
                    material: Some("rock".into()),
                    ..Edit::new(
                        Op::Raise { amount: 2.0 },
                        Place::Round { at: Vec3::new(20.0, 0.0, 0.0), radius: 4.0 },
                    )
                }),
            ],
            ..Spec::default()
        }
    }

    #[test]
    fn a_game_without_the_library_is_a_sentence() {
        let Err(why) = Voxels::of_game(Path::new(env!("CARGO_MANIFEST_DIR"))) else {
            panic!("no game is there")
        };
        assert!(matches!(why, Missing::NoLibrary), "{why}");
        assert!(why.to_string().contains("voxel terrain"), "{why}");
    }

    #[test]
    fn the_text_is_the_ground() {
        let Some(v) = voxels() else { return };
        let (mut s, middle) = (spec(), Vec3::new(0.0, 10.0, 0.0));
        let w = v.make(&s, middle, Some(Path::new("."))).unwrap();
        assert_eq!(w.height(30.0, 30.0), Some(10.0));
        assert_eq!(w.height(0.0, 0.0), Some(14.0));
        assert_eq!(w.height(20.0, 0.0), Some(12.0));
        assert_eq!(w.height(90.0, 0.0), None);
        let hit = w.ray(Vec3::new(20.0, 50.0, 0.0), Vec3::NEG_Y, 100.0).unwrap();
        assert!((hit.range - 38.0).abs() < 0.01, "{hit:?}");
        assert_eq!(hit.material, 1);
        assert!(!w.triangles(Vec3::splat(-1.0), Vec3::new(1.0, 20.0, 1.0)).is_empty());

        // the same text is the same world, a new edit another one; the one before comes back
        assert!(Arc::ptr_eq(&w, &v.make(&s, middle, Some(Path::new("."))).unwrap()));
        s.edits.push(Arc::new(Edit::new(
            Op::Dig,
            Place::Path {
                points: vec![Vec3::new(0.0, 11.5, -14.0), Vec3::new(0.0, 11.5, 14.0)].into(),
                radius: 1.5,
            },
        )));
        let dug = v.make(&s, middle, Some(Path::new("."))).unwrap();
        assert_ne!(dug.field.hash(), w.field.hash());
        assert!(dug.field.density_at([0.0, 11.5, 0.0]) > 0.0);
        assert_eq!(dug.height(0.0, 0.0), Some(14.0));
        let changed = w.field.diff(&dug.field);
        assert!(!changed.is_empty() && changed.lo[0] > -24.0 && changed.hi[0] < 24.0, "{changed:?}");
        s.edits.pop();
        assert_eq!(v.make(&s, middle, Some(Path::new("."))).unwrap().field.hash(), w.field.hash());

        // the file is the game's
        let bytes = dug.file().unwrap();
        let back = VoxelField::load(v.lib(), &bytes).unwrap();
        assert_eq!(back.stats().edited_tiles, 0);
        assert_eq!(back.height_at(20.0, 0.0), 12.0);
        assert_eq!(back.materials()[1].name, "rock");
    }

    #[test]
    fn a_wrong_edit_is_left_out_and_named() {
        let Some(v) = voxels() else { return };
        let mut s = spec();
        s.edits.insert(
            1,
            Arc::new(Edit::new(
                Op::Heightmap {
                    file: Picture { file: "no/such.png".into(), pixels: None },
                    range: Some([0.0, 10.0]),
                    strength: 1.0,
                },
                Place::Everywhere,
            )),
        );
        for _ in 0..2 {
            let w = v.make(&s, Vec3::ZERO, Some(Path::new("."))).unwrap();
            assert_eq!(w.refused.len(), 1);
            assert_eq!(w.refused[0].0, 1);
            assert!(w.refused[0].1.starts_with("(heightmap) no/such.png"), "{}", w.refused[0].1);
            assert_eq!(w.height(0.0, 0.0), Some(14.0));
        }
    }

    #[test]
    fn a_height_map_is_laid_over_the_terrain() {
        let Some(v) = voxels() else { return };
        let dir = tempfile::tempdir().unwrap();
        // a ramp from the west to the east, twice as high in the north
        let side = 129u32;
        let raw: Vec<u8> = (0..side * side)
            .flat_map(|i| {
                let (x, row) = (i % side, i / side);
                let share = x as f32 / (side - 1) as f32 * if row < side / 2 { 1.0 } else { 0.5 };
                ((share * 65535.0) as u16).to_le_bytes()
            })
            .collect();
        std::fs::write(dir.path().join("hills.r16"), raw).unwrap();
        let s = Spec {
            size: Vec2::splat(64.0),
            edits: vec![Arc::new(Edit::new(
                Op::Heightmap {
                    file: Picture { file: "hills.r16".into(), pixels: None },
                    range: Some([0.0, 20.0]),
                    strength: 1.0,
                },
                Place::Everywhere,
            ))],
            ..spec()
        };
        let w = v.make(&s, Vec3::ZERO, Some(dir.path())).unwrap();
        assert!(w.refused.is_empty(), "{:?}", w.refused);
        for (x, z, y) in [(0.0, 20.0, 10.0), (16.0, 20.0, 15.0), (16.0, -20.0, 7.5), (-31.0, 20.0, 0.3)] {
            let h = w.height(x, z).unwrap();
            assert!((h - y).abs() < 0.2, "{x} {z}: {h} and not {y}");
        }
    }
}
