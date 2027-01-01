//! The wallmarks: the static marks of a level - each a piece of
//! the geometry under it, clipped to a rectangle laid on the surface, with its shader and
//! texture - and the layer's chunk (an X-Ray format), read and written.
//!
//! A mark (`gz-scene-layers` lays it) goes into the slot of its shader and texture, replacing a
//! mark there whose centre is within 2 cm ([`Wallmarks::insert`]).

use std::sync::Arc;

use glam::Vec3;
use gz_base::SmolStr;
use gz_chunk::{Reader, Writer};

use crate::SceneError;
use crate::math::Aabb;
use crate::xr;

/// `WM_VERSION`.
pub const WM_VERSION: u16 = 4;
/// The most vertices a wallmark may have.
pub const MAX_VERTICES: usize = 8192;
/// What a new tool's marks are drawn with.
pub const DEFAULT_SHADER: &str = "effects\\wallmarkmult";

/// The tool's flags.
pub mod flags {
    /// The flag that draws the wallmarks.
    pub const DRAW: u32 = 1 << 0;
    /// A mark is laid by the world's axes, not the camera's.
    pub const AXIS_ALIGN: u32 = 1 << 1;
}

/// The selected flag of a mark.
pub const SELECTED: u8 = 1 << 0;

const WM_CHUNK_VERSION: u32 = 1;
const WM_CHUNK_FLAGS: u32 = 2;
const WM_CHUNK_PARAMS: u32 = 3;
const WM_CHUNK_ITEMS: u32 = 4;
const WM_CHUNK_ITEMS2: u32 = 5;
const LIT: usize = 24;

/// Position, colour, texture coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LitVert {
    pub p: Vec3,
    pub color: u32,
    pub uv: [f32; 2],
}

/// One mark.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub flags: u8,
    pub bbox: Aabb,
    pub center: Vec3,
    pub radius: f32,
    /// The width, height and rotation it was made with.
    pub w: f32,
    pub h: f32,
    pub r: f32,
    /// Triangles.
    pub verts: Arc<[LitVert]>,
}

impl Mark {
    #[must_use]
    pub fn selected(&self) -> bool {
        self.flags & SELECTED != 0
    }
}

/// `wm_slot`: the marks of one shader and texture.
#[derive(Clone, Debug, PartialEq)]
pub struct Slot {
    pub shader: SmolStr,
    pub texture: SmolStr,
    pub items: Vec<Mark>,
}

/// The tool: its settings and its marks.
#[derive(Clone, Debug, PartialEq)]
pub struct Wallmarks {
    pub flags: u32,
    pub width: f32,
    pub height: f32,
    pub rotate: f32,
    pub shader: SmolStr,
    pub texture: SmolStr,
    pub slots: Vec<Slot>,
}

impl Default for Wallmarks {
    /// The constructor's settings.
    fn default() -> Self {
        Self {
            flags: flags::DRAW,
            width: 1.0,
            height: 1.0,
            rotate: 0.0,
            shader: SmolStr::new_static(DEFAULT_SHADER),
            texture: SmolStr::default(),
            slots: Vec::new(),
        }
    }
}

fn read_vec3(r: &mut Reader<'_>) -> Result<Vec3, SceneError> {
    Ok(r.r_vec3()?)
}

impl Wallmarks {
    /// Version 3 (no mark sizes, the multiply shader) or 4; a slot without marks is
    /// not kept, a mark of more than [`MAX_VERTICES`] vertices is dropped.
    pub fn read(bytes: &[u8]) -> Result<Self, SceneError> {
        let unsupported = || SceneError::load("Static Wallmark: Unsupported version.");
        let r = Reader::new(bytes);
        let version = r.open_chunk(WM_CHUNK_VERSION)?.ok_or_else(unsupported)?.reader().r_u16()?;
        if version != 3 && version != WM_VERSION {
            return Err(unsupported());
        }
        let mut out = Self { flags: r.need_chunk(WM_CHUNK_FLAGS)?.reader().r_u32()?, ..Self::default() };
        let params = r.need_chunk(WM_CHUNK_PARAMS)?;
        let mut p = params.reader();
        out.width = p.r_f32()?;
        out.height = p.r_f32()?;
        out.rotate = p.r_f32()?;
        out.shader = SmolStr::new(p.r_stringz()?);
        if version == 3 {
            out.shader = SmolStr::new_static(DEFAULT_SHADER);
        }
        out.texture = SmolStr::new(p.r_stringz()?);
        let (items, sized) = match r.open_chunk(WM_CHUNK_ITEMS)? {
            Some(c) => (Some(c), false),
            None => (r.open_chunk(WM_CHUNK_ITEMS2)?, true),
        };
        if let Some(items) = items {
            let items = items.reader();
            let mut id = 0u32;
            while let Some(c) = items.open_chunk(id)? {
                id += 1;
                let mut q = c.reader();
                let count = q.r_u32()?;
                if count == 0 {
                    continue;
                }
                let shader = SmolStr::new(q.r_stringz()?);
                let texture = SmolStr::new(q.r_stringz()?);
                let mut slot = Slot { shader, texture, items: Vec::new() };
                for _ in 0..count {
                    let flags = q.r_u8()?;
                    let min = read_vec3(&mut q)?;
                    let max = read_vec3(&mut q)?;
                    let center = read_vec3(&mut q)?;
                    let radius = q.r_f32()?;
                    let (w, h, rr) =
                        if sized { (q.r_f32()?, q.r_f32()?, q.r_f32()?) } else { (1.0, 1.0, 1.0) };
                    let n = q.r_u32()? as usize;
                    if n.saturating_mul(LIT) > q.elapsed() {
                        return Err(SceneError::load(
                            "Static Wallmark: a mark runs past the end of its chunk.",
                        ));
                    }
                    let mut verts = Vec::with_capacity(n);
                    for _ in 0..n {
                        let p = read_vec3(&mut q)?;
                        let color = q.r_u32()?;
                        let uv = [q.r_f32()?, q.r_f32()?];
                        verts.push(LitVert { p, color, uv });
                    }
                    // "Invalid wallmark (Contain more than 8192 vertices). Removed."
                    if n > MAX_VERTICES {
                        continue;
                    }
                    slot.items.push(Mark {
                        flags,
                        bbox: Aabb::new(min, max),
                        center,
                        radius,
                        w,
                        h,
                        r: rr,
                        verts: verts.into(),
                    });
                }
                out.slots.push(slot);
            }
        }
        Ok(out)
    }

    /// Saves the marks to a stream.
    #[must_use]
    pub fn write(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.chunk(WM_CHUNK_VERSION, |w| w.w_u16(WM_VERSION));
        w.chunk(WM_CHUNK_FLAGS, |w| w.w_u32(self.flags));
        w.chunk(WM_CHUNK_PARAMS, |w| {
            w.w_f32(self.width);
            w.w_f32(self.height);
            w.w_f32(self.rotate);
            w.w_stringz(&self.shader);
            w.w_stringz(&self.texture);
        });
        w.chunk(WM_CHUNK_ITEMS2, |w| {
            for (i, slot) in self.slots.iter().enumerate() {
                w.chunk(i as u32, |w| {
                    w.w_u32(slot.items.len() as u32);
                    if slot.items.is_empty() {
                        return;
                    }
                    w.w_stringz(&slot.shader);
                    w.w_stringz(&slot.texture);
                    for m in &slot.items {
                        w.w_u8(m.flags);
                        w.w_vec3(m.bbox.min);
                        w.w_vec3(m.bbox.max);
                        w.w_vec3(m.center);
                        w.w_f32(m.radius);
                        w.w_f32(m.w);
                        w.w_f32(m.h);
                        w.w_f32(m.r);
                        w.w_u32(m.verts.len() as u32);
                        for v in m.verts.iter() {
                            w.w_vec3(v.p);
                            w.w_u32(v.color);
                            w.w_f32(v.uv[0]);
                            w.w_f32(v.uv[1]);
                        }
                    }
                });
            }
        });
        w.into_bytes()
    }

    /// The number of marks.
    #[must_use]
    pub fn count(&self) -> usize {
        self.slots.iter().map(|s| s.items.len()).sum()
    }

    #[must_use]
    pub fn selected_count(&self) -> usize {
        self.slots.iter().flat_map(|s| &s.items).filter(|m| m.selected()).count()
    }

    #[must_use]
    pub fn draws(&self) -> bool {
        self.flags & flags::DRAW != 0
    }

    /// Selects or deselects every mark.
    pub fn select_all(&mut self, on: bool) {
        for m in self.slots.iter_mut().flat_map(|s| &mut s.items) {
            if on {
                m.flags |= SELECTED;
            } else {
                m.flags &= !SELECTED;
            }
        }
    }

    /// Inverts the selection.
    pub fn invert_selection(&mut self) {
        for m in self.slots.iter_mut().flat_map(|s| &mut s.items) {
            m.flags ^= SELECTED;
        }
    }

    /// Sets the selection of marks by slot and index.
    pub fn select(&mut self, which: &[(usize, usize)], mode: crate::apply::SelectMode) -> usize {
        use crate::apply::SelectMode;
        if mode == SelectMode::Set {
            self.select_all(false);
        }
        let mut n = 0;
        for &(s, i) in which {
            let Some(m) = self.slots.get_mut(s).and_then(|s| s.items.get_mut(i)) else { continue };
            m.flags = match mode {
                SelectMode::Set | SelectMode::Add => m.flags | SELECTED,
                SelectMode::Remove => m.flags & !SELECTED,
                SelectMode::Toggle => m.flags ^ SELECTED,
            };
            n += 1;
        }
        n
    }

    /// Removes the selected marks: each replaced by its slot's last one.
    pub fn remove_selected(&mut self) -> usize {
        let mut n = 0;
        for slot in &mut self.slots {
            let mut i = 0;
            while i < slot.items.len() {
                if slot.items[i].selected() {
                    slot.items.swap_remove(i);
                    n += 1;
                } else {
                    i += 1;
                }
            }
        }
        n
    }

    /// The nearest mark whose box the ray enters from outside.
    #[must_use]
    pub fn pick(&self, start: Vec3, dir: Vec3, dist: f32) -> Option<(usize, usize, f32)> {
        let mut best = None;
        let mut reach = dist;
        for (si, slot) in self.slots.iter().enumerate() {
            for (mi, m) in slot.items.iter().enumerate() {
                if let Some((pt, false)) = xr::box_pick2(m.bbox.min, m.bbox.max, start, dir) {
                    let range = (pt - start).length();
                    if range < reach {
                        reach = range;
                        best = Some((si, mi, range));
                    }
                }
            }
        }
        best
    }

    /// The frustum test: the marks whose box meets every plane (`n . p + w >= 0` inside).
    #[must_use]
    pub fn in_frustum(&self, planes: &[glam::Vec4]) -> Vec<(usize, usize)> {
        let mut out = Vec::new();
        for (si, slot) in self.slots.iter().enumerate() {
            for (mi, m) in slot.items.iter().enumerate() {
                if crate::objtools::geom::box_in_frustum(planes, &m.bbox) {
                    out.push((si, mi));
                }
            }
        }
        out
    }

    /// The box of the marks, of the selected ones only with `selected`.
    #[must_use]
    pub fn bbox(&self, selected: bool) -> Option<Aabb> {
        let mut b = Aabb::INVALID;
        for m in self.slots.iter().flat_map(|s| &s.items).filter(|m| !selected || m.selected()) {
            b.merge(&m.bbox);
        }
        b.is_valid().then_some(b)
    }

    /// The registration of a new mark: into its slot (a mark there whose centre is within 2 cm
    /// is replaced), or into a new slot. Answers where it went and whether it replaced one.
    pub fn insert(&mut self, shader: &str, texture: &str, mark: Mark) -> (usize, usize, bool) {
        let si = match self.slots.iter().position(|s| s.shader == shader && s.texture == texture) {
            Some(si) => {
                if let Some(slot) = self.slots.get_mut(si)
                    && let Some(mi) = slot.items.iter().position(|m| xr::similar(m.center, mark.center, 0.02))
                {
                    slot.items[mi] = mark;
                    return (si, mi, true);
                }
                si
            }
            None => {
                self.slots.push(Slot {
                    shader: SmolStr::new(shader),
                    texture: SmolStr::new(texture),
                    items: Vec::new(),
                });
                self.slots.len() - 1
            }
        };
        let Some(slot) = self.slots.get_mut(si) else { return (0, 0, false) };
        slot.items.push(mark);
        (si, slot.items.len() - 1, false)
    }

    /// The one selected mark (moving two is refused).
    #[must_use]
    pub fn single_selected(&self) -> Option<(usize, usize)> {
        let mut found = None;
        for (si, slot) in self.slots.iter().enumerate() {
            for (mi, m) in slot.items.iter().enumerate() {
                if m.selected() {
                    if found.is_some() {
                        return None;
                    }
                    found = Some((si, mi));
                }
            }
        }
        found
    }
}
