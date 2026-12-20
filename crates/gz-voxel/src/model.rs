//! What a voxel terrain's text says, and the checks of its values.

use std::hash::{Hash, Hasher};
use std::sync::Arc;

use glam::{Vec2, Vec3, Vec3Swizzles};
use gz_win::{VOXEL_CHUNK, VOXEL_HEIGHT, VOXEL_MATERIALS, VOXEL_PATH, VoxelDesc, VoxelMaterial};

/// The steps of the grid, metres.
pub const VOXELS: [f32; 3] = [0.25, 0.5, 1.0];
/// The longest side, columns.
pub const MAX_COLUMNS: u32 = 8192;

/// What matter is made of.
#[derive(Clone, Debug, PartialEq)]
pub struct Material {
    pub name: String,
    /// The texture, without its extension.
    pub texture: String,
    /// The game material: steps, hits, physics.
    pub material: String,
    /// Metres one repeat of the texture covers.
    pub tile: f32,
    /// The material below the surface.
    pub under: Option<String>,
    /// The material a slope shows.
    pub steep: Option<String>,
    /// Grass may grow on it.
    pub grass: bool,
    /// The running game's digging leaves it.
    pub fixed: bool,
}

impl Default for Material {
    fn default() -> Self {
        Self {
            name: String::new(),
            texture: String::new(),
            material: "materials\\earth".into(),
            tile: 4.0,
            under: None,
            steep: None,
            grass: false,
            fixed: false,
        }
    }
}

/// What an edit does. Those up to [`Op::Heightmap`] work on the ground as it is seen from above,
/// the rest on matter in space.
#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    /// The ground by `amount` metres, below 0 down.
    Raise {
        amount: f32,
    },
    /// The ground to a height of the world.
    Flatten {
        height: f32,
        strength: f32,
    },
    Smooth {
        strength: f32,
    },
    /// Hills of some `scale` metres, up to `amount` high.
    Noise {
        amount: f32,
        scale: f32,
        seed: u32,
    },
    /// The ground to the heights of the path's points: a road.
    Ramp {
        strength: f32,
    },
    /// The ground's material; with `file`, where the picture is white.
    Paint {
        strength: f32,
        seed: u32,
        file: Option<Picture>,
    },
    /// The heights of a picture: black at `low`, white at `high`; left out, the values of the
    /// picture are metres.
    Heightmap {
        file: Picture,
        range: Option<[f32; 2]>,
        strength: f32,
    },
    Dig,
    Fill,
    /// The material of the matter that is there.
    Coat,
    /// Rounds what is there.
    Soften {
        strength: f32,
    },
    /// An edit of the file that does not read: kept as it is written, and left out of the ground.
    Unread {
        /// Its value as the file spells it.
        text: String,
        /// What is wrong with it, a sentence after the edit's name.
        why: String,
    },
}

/// A picture of the project an edit reads.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Picture {
    /// Its path in the project.
    pub file: String,
    /// What a raw file does not say itself: its width and height.
    pub pixels: Option<[u32; 2]>,
}

impl Op {
    /// Every `op` of the file.
    pub const NAMES: &'static [&'static str] = &[
        "raise",
        "flatten",
        "smooth",
        "noise",
        "ramp",
        "paint",
        "heightmap",
        "dig",
        "fill",
        "coat",
        "soften",
    ];

    /// The `op` of the file.
    #[must_use]
    pub fn name(&self) -> &'static str {
        match self {
            Self::Raise { .. } => "raise",
            Self::Flatten { .. } => "flatten",
            Self::Smooth { .. } => "smooth",
            Self::Noise { .. } => "noise",
            Self::Ramp { .. } => "ramp",
            Self::Paint { .. } => "paint",
            Self::Heightmap { .. } => "heightmap",
            Self::Dig => "dig",
            Self::Fill => "fill",
            Self::Coat => "coat",
            Self::Soften { .. } => "soften",
            Self::Unread { .. } => "unread",
        }
    }

    /// Whether it works in space, on a body, and not on the ground seen from above.
    #[must_use]
    pub fn is_body(&self) -> bool {
        matches!(self, Self::Dig | Self::Fill | Self::Coat | Self::Soften { .. })
    }

    /// Whether its points have a height.
    #[must_use]
    pub fn has_heights(&self) -> bool {
        self.is_body() || matches!(self, Self::Ramp { .. })
    }

    /// The picture it reads.
    #[must_use]
    pub fn picture(&self) -> Option<&Picture> {
        match self {
            Self::Heightmap { file, .. } => Some(file),
            Self::Paint { file, .. } => file.as_ref(),
            _ => None,
        }
    }

    fn strength(&self) -> Option<f32> {
        match self {
            Self::Flatten { strength, .. }
            | Self::Smooth { strength }
            | Self::Ramp { strength }
            | Self::Paint { strength, .. }
            | Self::Heightmap { strength, .. }
            | Self::Soften { strength } => Some(*strength),
            _ => None,
        }
    }
}

/// Where an edit works; places are of the world, in metres. An edit of the ground reads no height
/// of them but a ramp's.
#[derive(Clone, Debug, PartialEq)]
pub enum Place {
    /// All of the terrain.
    Everywhere,
    Round {
        at: Vec3,
        radius: f32,
    },
    /// A rectangle, or a box: its middle, its whole size, its heading in degrees.
    Rect {
        at: Vec3,
        size: Vec3,
        heading: f32,
    },
    /// A line, `radius` to each side of it.
    Path {
        points: Arc<[Vec3]>,
        radius: f32,
    },
}

/// One edit.
#[derive(Clone, Debug, PartialEq)]
pub struct Edit {
    pub op: Op,
    pub place: Place,
    /// Metres outside the place over which it fades; of a body, how round it meets the ground.
    pub falloff: f32,
    /// The material of what it made, by its name.
    pub material: Option<String>,
}

impl Edit {
    #[must_use]
    pub fn new(op: Op, place: Place) -> Self {
        Self { op, place, falloff: 0.0, material: None }
    }

    /// What is wrong with its values, in a sentence that follows the edit's name.
    pub fn check(&self) -> Result<(), String> {
        if let Op::Unread { why, .. } = &self.op {
            return Err(why.clone());
        }
        let op = self.op.name();
        let fail = |why: &str| Err(format!("({op}) {why}"));
        if !self.numbers().iter().all(|v| v.is_finite() && v.abs() <= 1.0e6) {
            return fail("takes finite numbers");
        }
        if self.falloff < 0.0 {
            return fail("falloff is below 0");
        }
        if let Some(s) = self.op.strength()
            && !(0.0..=1.0).contains(&s)
        {
            return fail("strength is 0 to 1");
        }
        if let Op::Noise { scale, .. } = self.op
            && scale <= 0.0
        {
            return fail("scale is above 0 metres");
        }
        if matches!(self.op, Op::Paint { .. } | Op::Coat) && self.material.is_none() {
            return fail("takes material");
        }
        if let Some(p) = self.op.picture() {
            if p.file.trim().is_empty() {
                return fail("takes file");
            }
            if p.file.contains(':') || p.file.split(['/', '\\']).any(|s| s.is_empty() || s == "..") {
                return fail("takes a file of the scene's folder, named by its path in it");
            }
            if matches!(self.place, Place::Round { .. } | Place::Path { .. }) {
                return fail("lays its picture over at and size, or over all of the terrain");
            }
        }
        match &self.place {
            Place::Everywhere if self.op.has_heights() => fail(if self.op.is_body() {
                "takes at with radius or size, or a path with radius"
            } else {
                "takes a path of { x, y, z }"
            }),
            Place::Round { .. } | Place::Rect { .. } if matches!(self.op, Op::Ramp { .. }) => {
                fail("takes a path of { x, y, z }")
            }
            Place::Round { radius, .. } | Place::Path { radius, .. } if *radius < 0.0 => {
                fail("radius is below 0")
            }
            Place::Rect { size, .. } if size.min_element() < 0.0 => fail("size is below 0"),
            Place::Path { points, .. } if points.is_empty() || points.len() > VOXEL_PATH => {
                fail(&format!("path takes 1 to {VOXEL_PATH} points"))
            }
            _ => Ok(()),
        }
    }

    /// The rectangle of x and z the edit may change, as its corners; `None`: all of the terrain.
    #[must_use]
    pub fn reach(&self) -> Option<[Vec2; 2]> {
        let (lo, hi, by) = match &self.place {
            Place::Everywhere => return None,
            Place::Round { at, radius } => (at.xz(), at.xz(), *radius),
            Place::Rect { at, size, .. } => (at.xz(), at.xz(), size.xz().length() * 0.5),
            Place::Path { points, radius } => {
                let first = points.first()?.xz();
                let (lo, hi) =
                    points.iter().fold((first, first), |(lo, hi), p| (lo.min(p.xz()), hi.max(p.xz())));
                (lo, hi, *radius)
            }
        };
        let by = Vec2::splat(by + self.falloff + 1.0);
        Some([lo - by, hi + by])
    }

    /// Whether the edit changes where the ground is, and not its material alone.
    #[must_use]
    pub fn shapes(&self) -> bool {
        !matches!(self.op, Op::Paint { .. } | Op::Coat | Op::Unread { .. })
    }

    fn numbers(&self) -> Vec<f32> {
        let mut out = vec![self.falloff];
        match &self.op {
            Op::Raise { amount } => out.push(*amount),
            Op::Flatten { height, .. } => out.push(*height),
            Op::Noise { amount, scale, .. } => out.extend([*amount, *scale]),
            Op::Heightmap { range: Some(r), .. } => out.extend(r),
            _ => {}
        }
        out.extend(self.op.strength());
        match &self.place {
            Place::Everywhere => {}
            Place::Round { at, radius } => out.extend([at.x, at.y, at.z, *radius]),
            Place::Rect { at, size, heading } => {
                out.extend([at.x, at.y, at.z, size.x, size.y, size.z, *heading]);
            }
            Place::Path { points, radius } => {
                out.push(*radius);
                out.extend(points.iter().flat_map(|p| p.to_array()));
            }
        }
        out
    }

    /// The same edit `by` metres away; heights of the world move along.
    #[must_use]
    pub fn moved(&self, by: Vec3) -> Self {
        // to a millimetre: a sum of floats is written as the number an author would write
        let mm = |v: f32| (v * 1000.0).round() / 1000.0;
        let mut e = self.clone();
        match &mut e.place {
            Place::Everywhere => {}
            Place::Round { at, .. } | Place::Rect { at, .. } => *at = (*at + by).map(mm),
            Place::Path { points, .. } => *points = points.iter().map(|p| (*p + by).map(mm)).collect(),
        }
        match &mut e.op {
            Op::Flatten { height, .. } => *height = mm(*height + by.y),
            Op::Heightmap { range: Some([low, high]), .. } => {
                *low = mm(*low + by.y);
                *high = mm(*high + by.y);
            }
            _ => {}
        }
        e
    }

    /// Feeds everything it says to a hasher.
    pub(crate) fn feed(&self, h: &mut impl Hasher) {
        self.op.name().hash(h);
        for v in self.numbers() {
            v.to_bits().hash(h);
        }
        std::mem::discriminant(&self.place).hash(h);
        self.material.hash(h);
        match &self.op {
            Op::Noise { seed, .. } | Op::Paint { seed, .. } => seed.hash(h),
            Op::Heightmap { range, .. } => range.is_some().hash(h),
            Op::Unread { text, .. } => text.hash(h),
            _ => {}
        }
        if let Some(p) = self.op.picture() {
            p.file.hash(h);
            p.pixels.hash(h);
        }
    }
}

/// What the file says beside the place.
#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    /// Metres along x and z; the grid takes whole chunks of it.
    pub size: Vec2,
    /// The step of the grid, metres.
    pub voxel: f32,
    /// Metres the terrain may reach below the height of its position, and above it.
    pub depth: f32,
    pub height: f32,
    /// The first is what the flat ground starts of.
    pub materials: Vec<Material>,
    pub edits: Vec<Arc<Edit>>,
}

impl Default for Spec {
    fn default() -> Self {
        Self {
            size: Vec2::splat(256.0),
            voxel: 0.5,
            depth: 32.0,
            height: 64.0,
            materials: Vec::new(),
            edits: Vec::new(),
        }
    }
}

impl Spec {
    /// The metres of a chunk: what the sides are multiples of.
    #[must_use]
    pub fn chunk(&self) -> f32 {
        self.voxel * VOXEL_CHUNK as f32
    }

    /// The voxels below the flat ground and above it: whole sixteens, one of each at the least.
    #[must_use]
    pub fn layers(&self) -> [u32; 2] {
        [self.depth, self.height].map(|m| (m / self.voxel / 16.0).ceil().max(1.0) as u32 * 16)
    }

    /// The grid round `middle`: whole chunks over the size, the flat ground's height whole
    /// sixteens of voxels over the lowest one.
    #[must_use]
    pub fn desc(&self, middle: Vec3) -> VoxelDesc {
        let side = |m: f32| {
            let chunks = (m / self.chunk()).ceil().max(1.0) as u32;
            chunks.min(MAX_COLUMNS / VOXEL_CHUNK) * VOXEL_CHUNK
        };
        let size = [side(self.size.x), side(self.size.y)];
        let [below, above] = self.layers();
        let on = |v: f32| (v / self.voxel).round() * self.voxel;
        VoxelDesc {
            origin: [
                on(middle.x - size[0] as f32 * self.voxel * 0.5),
                on(middle.y - below as f32 * self.voxel),
                on(middle.z - size[1] as f32 * self.voxel * 0.5),
            ],
            voxel: self.voxel,
            size,
            height: (below + above).min(VOXEL_HEIGHT),
        }
    }

    /// The box the terrain may fill.
    #[must_use]
    pub fn room(&self, middle: Vec3) -> (Vec3, Vec3) {
        let d = self.desc(middle);
        let lo = Vec3::from(d.origin);
        (lo, lo + Vec3::new(d.size[0] as f32, d.height as f32, d.size[1] as f32) * d.voxel)
    }

    /// What is wrong with its values, in a sentence.
    pub fn check(&self) -> Result<(), String> {
        if !VOXELS.contains(&self.voxel) {
            return Err("voxel is 0.25, 0.5 or 1 metre".into());
        }
        let most = MAX_COLUMNS as f32 * self.voxel;
        if !(self.size.x > 0.0 && self.size.y > 0.0 && self.size.max_element() <= most) {
            return Err(format!(
                "size is above 0 and up to {most} metres a side at a voxel of {} m",
                self.voxel
            ));
        }
        let room = VOXEL_HEIGHT as f32 * self.voxel;
        let finite = self.depth.is_finite() && self.height.is_finite();
        let holds = finite && self.depth.max(self.height) <= room && {
            let [below, above] = self.layers();
            below + above <= VOXEL_HEIGHT
        };
        if !(self.depth >= 0.0 && self.height >= 0.0 && holds) {
            return Err(format!(
                "depth and height are 0 or more and {room} metres together at most at a voxel of {} m, each taken up to whole {} metres",
                self.voxel,
                self.voxel * 16.0
            ));
        }
        if self.materials.is_empty() {
            return Err("it has no material: the first one is what its ground is made of".into());
        }
        if self.materials.len() > VOXEL_MATERIALS {
            return Err(format!("it has {} materials: {VOXEL_MATERIALS} at most", self.materials.len()));
        }
        for (i, m) in self.materials.iter().enumerate() {
            let called = if m.name.is_empty() { format!("{}", i + 1) } else { format!("'{}'", m.name) };
            if m.name.trim().is_empty() {
                return Err(format!("material {called} has no name"));
            }
            if self.materials[..i].iter().any(|o| o.name == m.name) {
                return Err(format!("material {called} is there twice"));
            }
            if !(m.tile.is_finite() && (0.05..=1000.0).contains(&m.tile)) {
                return Err(format!("material {called}: tile is 0.05 to 1000 metres"));
            }
            for (key, other) in [("under", &m.under), ("steep", &m.steep)] {
                if let Some(other) = other
                    && self.material(other).is_none()
                {
                    return Err(format!("material {called}: {key} names '{other}', which it has not"));
                }
            }
        }
        Ok(())
    }

    /// What is wrong with an edit on this terrain, in a sentence.
    pub fn check_edit(&self, e: &Edit) -> Result<(), String> {
        e.check()?;
        match &e.material {
            Some(m) if self.material(m).is_none() => {
                Err(format!("({}) material names '{m}', which the terrain has not", e.op.name()))
            }
            _ => Ok(()),
        }
    }

    #[must_use]
    pub fn material(&self, name: &str) -> Option<u32> {
        self.materials.iter().position(|m| m.name == name).map(|i| i as u32)
    }

    /// Gives a material another name, everywhere the terrain says it.
    pub fn rename_material(&mut self, i: usize, name: &str) {
        let Some(old) = self.materials.get(i).map(|m| m.name.clone()).filter(|o| o != name) else { return };
        let says = |v: &Option<String>| v.as_deref() == Some(old.as_str());
        for m in &mut self.materials {
            for other in [&mut m.under, &mut m.steep] {
                if says(other) {
                    *other = Some(name.to_owned());
                }
            }
        }
        self.materials[i].name = name.to_owned();
        for e in self.edits.iter_mut().filter(|e| says(&e.material)) {
            Arc::make_mut(e).material = Some(name.to_owned());
        }
    }

    /// The palette as the library takes it.
    #[must_use]
    pub fn palette(&self) -> Vec<VoxelMaterial> {
        self.materials
            .iter()
            .enumerate()
            .map(|(i, m)| {
                let of = |name: &Option<String>| {
                    name.as_deref().and_then(|n| self.material(n)).unwrap_or(i as u32)
                };
                VoxelMaterial {
                    name: m.name.clone(),
                    texture: m.texture.replace('/', "\\"),
                    game_material: m.material.clone(),
                    tile: m.tile,
                    under: of(&m.under),
                    steep: of(&m.steep),
                    grass: m.grass,
                    fixed: m.fixed,
                }
            })
            .collect()
    }

    /// Feeds the grid and the materials to a hasher.
    pub(crate) fn feed_grid(&self, middle: Vec3, h: &mut impl Hasher) {
        let d = self.desc(middle);
        for v in d.origin.iter().chain([&d.voxel]) {
            v.to_bits().hash(h);
        }
        (d.size, d.height).hash(h);
    }

    pub(crate) fn feed_ground(&self, middle: Vec3, h: &mut impl Hasher) {
        self.feed_grid(middle, h);
        for m in &self.materials {
            (&m.name, &m.texture, &m.material, m.tile.to_bits(), &m.under, &m.steep, m.grass, m.fixed)
                .hash(h);
        }
    }
}

/// A line through fewer points: no point of the one left out lies further than `off` metres from
/// the one answered. What a brush's hundred spots become before they are a line of a file.
#[must_use]
pub fn simplify(points: &[Vec3], off: f32) -> Vec<Vec3> {
    let Some(last) = points.len().checked_sub(1) else { return Vec::new() };
    let mut keep = vec![false; points.len()];
    keep[0] = true;
    keep[last] = true;
    let mut legs = vec![(0usize, last)];
    while let Some((a, b)) = legs.pop() {
        let (p, d) = (points[a], points[b] - points[a]);
        let len2 = d.length_squared();
        let far = (a + 1..b)
            .map(|i| {
                let t = if len2 > 0.0 { ((points[i] - p).dot(d) / len2).clamp(0.0, 1.0) } else { 0.0 };
                (i, (points[i] - p - d * t).length())
            })
            .max_by(|x, y| x.1.total_cmp(&y.1));
        if let Some((i, dist)) = far
            && dist > off
        {
            keep[i] = true;
            legs.extend([(a, i), (i, b)]);
        }
    }
    let mut out: Vec<Vec3> = Vec::new();
    for (p, _) in points.iter().zip(&keep).filter(|(_, k)| **k) {
        if out.last() != Some(p) {
            out.push(*p);
        }
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn spec() -> Spec {
        Spec {
            materials: vec![
                Material {
                    name: "grass".into(),
                    under: Some("soil".into()),
                    grass: true,
                    ..Material::default()
                },
                Material { name: "soil".into(), ..Material::default() },
            ],
            ..Spec::default()
        }
    }

    #[test]
    fn the_grid_takes_whole_chunks_and_stands_on_whole_voxels() {
        let s = Spec { size: Vec2::new(250.0, 33.0), depth: 10.0, height: 20.0, ..spec() };
        let d = s.desc(Vec3::new(0.1, 5.2, 0.0));
        assert_eq!(d.size, [512, 96]);
        assert_eq!(d.height, 32 + 48);
        assert_eq!(d.origin, [-128.0, -11.0, -24.0]);
        assert!(s.check().is_ok());
        assert!(Spec { voxel: 0.3, ..spec() }.check().unwrap_err().contains("0.25, 0.5 or 1"));
        assert!(Spec { height: 300.0, ..spec() }.check().unwrap_err().contains("256 metres together"));
        // 250 + 6 metres are 32 x 8 and 1 x 8 of them
        assert!(Spec { depth: 6.0, height: 250.0, ..spec() }.check().unwrap_err().contains("whole 8 metres"));
        assert!(Spec { depth: 8.0, height: 248.0, ..spec() }.check().is_ok());
        assert!(Spec { materials: Vec::new(), ..spec() }.check().is_err());
        let mut bad = spec();
        bad.materials[0].under = Some("clay".into());
        assert_eq!(bad.check().unwrap_err(), "material 'grass': under names 'clay', which it has not");
    }

    #[test]
    fn an_edit_out_of_place_is_a_sentence() {
        let s = spec();
        let round = Place::Round { at: Vec3::ZERO, radius: 3.0 };
        let e = Edit::new(Op::Dig, Place::Everywhere);
        assert_eq!(e.check().unwrap_err(), "(dig) takes at with radius or size, or a path with radius");
        let e = Edit::new(Op::Ramp { strength: 1.0 }, round.clone());
        assert_eq!(e.check().unwrap_err(), "(ramp) takes a path of { x, y, z }");
        let mut e = Edit::new(Op::Coat, round.clone());
        assert_eq!(e.check().unwrap_err(), "(coat) takes material");
        e.material = Some("clay".into());
        assert!(e.check().is_ok());
        assert_eq!(s.check_edit(&e).unwrap_err(), "(coat) material names 'clay', which the terrain has not");
        let e = Edit::new(Op::Raise { amount: f32::NAN }, round);
        assert_eq!(e.check().unwrap_err(), "(raise) takes finite numbers");
    }

    #[test]
    fn a_line_keeps_its_corners() {
        let mut p: Vec<Vec3> = (0..50).map(|i| Vec3::new(i as f32 * 0.2, 0.0, 0.0)).collect();
        p.extend((1..50).map(|i| Vec3::new(9.8, 0.0, i as f32 * 0.2)));
        let s = simplify(&p, 0.05);
        assert_eq!(s, [p[0], p[49], p[98]]);
        assert_eq!(simplify(&[Vec3::ONE, Vec3::ONE], 0.1), [Vec3::ONE]);
        assert!(simplify(&[], 0.1).is_empty());
    }
}
