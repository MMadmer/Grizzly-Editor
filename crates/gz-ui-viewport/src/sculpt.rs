//! Sculpt mode: the brush over the voxel terrain. A stroke is one edit of the terrain's text - the
//! line the pointer drew, with the brush's radius - and one undo step; while it is drawn, its
//! ground is a picture over the scene's (`VoxelGround::preview`) and the scene is not touched.
//!
//! The brush is the view's, like the Paint modes' one: the panel and `viewport.view` set it.
//! Everything that reads the ground runs on the pools; the pane draws what came back.

use std::hash::{Hash, Hasher};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use egui::{Color32, Painter, Pos2, Rect, Stroke as Line, pos2};
use glam::{Mat4, Vec3};
use gz_editor::{Editor, SmolStr};
use gz_render::{Aabb, Ray};
use gz_scene::objects::voxels::{self, Change};
use gz_scene::{ObjData, Object, SceneService};
use gz_voxel::{Edit, Op, Place, Spec, World};
use parking_lot::Mutex;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use tokio::sync::watch;

use crate::camera::Buttons;
use crate::draw_voxels::VoxelGround;
use crate::service::Viewport;

/// What the brush does: the first six work on the ground seen from above, the rest in space.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SculptTool {
    /// The ground higher by the amount; with Shift lower.
    #[default]
    Raise,
    /// The ground to the height where the stroke began.
    Flatten,
    Smooth,
    /// Hills of some size.
    Noise,
    /// A straight slope from where the stroke began to where it ends.
    Ramp,
    /// The ground's material.
    Paint,
    /// Matter out of a ball; with Shift in.
    Dig,
    /// Matter into a ball; with Shift out.
    Fill,
    /// The material of the matter in a ball.
    Coat,
    /// Rounds what is there.
    Soften,
}

impl SculptTool {
    pub const ALL: [Self; 10] = [
        Self::Raise,
        Self::Flatten,
        Self::Smooth,
        Self::Noise,
        Self::Ramp,
        Self::Paint,
        Self::Dig,
        Self::Fill,
        Self::Coat,
        Self::Soften,
    ];

    #[must_use]
    pub fn word(self) -> &'static str {
        match self {
            Self::Raise => "raise",
            Self::Flatten => "flatten",
            Self::Smooth => "smooth",
            Self::Noise => "noise",
            Self::Ramp => "ramp",
            Self::Paint => "paint",
            Self::Dig => "dig",
            Self::Fill => "fill",
            Self::Coat => "coat",
            Self::Soften => "soften",
        }
    }

    /// Whether it works in space, round the pointer, and not on the ground from above.
    #[must_use]
    pub fn is_body(self) -> bool {
        matches!(self, Self::Dig | Self::Fill | Self::Coat | Self::Soften)
    }

    /// Whether it does nothing without a material.
    #[must_use]
    pub fn needs_material(self) -> bool {
        matches!(self, Self::Paint | Self::Coat)
    }

    /// What it is with the keys of the press: Shift turns it round, as an eraser of the Paint mode
    /// does, and Ctrl smooths. The flag is a raise that goes down.
    #[must_use]
    pub fn with_keys(self, ctrl: bool, shift: bool) -> (Self, bool) {
        match self {
            _ if ctrl && self.is_body() => (Self::Soften, false),
            _ if ctrl => (Self::Smooth, false),
            Self::Raise => (self, shift),
            Self::Dig if shift => (Self::Fill, false),
            Self::Fill if shift => (Self::Dig, false),
            _ => (self, false),
        }
    }
}

/// The smallest and the largest radius of the brush, metres.
pub const RADIUS: [f32; 2] = [0.25, 500.0];

/// The brush of Sculpt mode.
#[derive(Clone, Debug, PartialEq)]
pub struct SculptBrush {
    pub tool: SculptTool,
    /// Metres, to where it does nothing any more.
    pub radius: f32,
    /// The share of the radius over which it fades, 0..1.
    pub falloff: f32,
    /// How much of the way it goes, 0..1 (flatten, smooth, ramp, paint, soften).
    pub strength: f32,
    /// Metres (raise, noise).
    pub amount: f32,
    /// The size of the noise's hills, metres.
    pub scale: f32,
    /// What the changed ground is made of; `None` leaves what is there.
    pub material: Option<SmolStr>,
}

impl Default for SculptBrush {
    fn default() -> Self {
        Self {
            tool: SculptTool::default(),
            radius: 8.0,
            falloff: 0.5,
            strength: 1.0,
            amount: 1.0,
            scale: 12.0,
            material: None,
        }
    }
}

impl SculptBrush {
    /// Every value where a brush may have it.
    #[must_use]
    pub fn settled(mut self) -> Self {
        let or = |v: f32, d: f32| if v.is_finite() { v } else { d };
        let d = Self::default();
        self.radius = or(self.radius, d.radius).clamp(RADIUS[0], RADIUS[1]);
        self.falloff = or(self.falloff, d.falloff).clamp(0.0, 1.0);
        self.strength = or(self.strength, d.strength).clamp(0.0, 1.0);
        self.amount = or(self.amount, d.amount).clamp(-256.0, 256.0);
        self.scale = or(self.scale, d.scale).clamp(0.5, 1000.0);
        self
    }
}

/// A length as a file says it: whole centimetres.
fn cm(v: f32) -> f32 {
    (v * 100.0).round() / 100.0
}

fn cm3(v: Vec3) -> Vec3 {
    Vec3::new(cm(v.x), cm(v.y), cm(v.z))
}

/// The edit a stroke over `points` of the ground is; `None` while it is none yet (a ramp of one
/// point).
#[must_use]
pub fn edit_of(b: &SculptBrush, tool: SculptTool, lower: bool, points: &[Vec3], voxel: f32) -> Option<Edit> {
    let first = *points.first()?;
    let op = match tool {
        SculptTool::Raise => Op::Raise { amount: cm(if lower { -b.amount } else { b.amount }) },
        SculptTool::Flatten => Op::Flatten { height: cm(first.y), strength: cm(b.strength) },
        SculptTool::Smooth => Op::Smooth { strength: cm(b.strength) },
        SculptTool::Noise => Op::Noise { amount: cm(b.amount), scale: cm(b.scale), seed: 0 },
        SculptTool::Ramp => Op::Ramp { strength: cm(b.strength) },
        SculptTool::Paint => Op::Paint { strength: cm(b.strength), seed: 0, file: None },
        SculptTool::Dig => Op::Dig,
        SculptTool::Fill => Op::Fill,
        SculptTool::Coat => Op::Coat,
        SculptTool::Soften => Op::Soften { strength: cm(b.strength) },
    };
    // the ring is where the brush ends: what fades lies inside it. Of a body the falloff is how
    // round it meets the ground, outside of nothing
    let (radius, falloff) = if tool.is_body() {
        (
            cm(b.radius),
            if matches!(tool, SculptTool::Dig | SculptTool::Fill) {
                cm(b.radius * b.falloff * 0.5)
            } else {
                0.0
            },
        )
    } else {
        let core = cm(b.radius * (1.0 - b.falloff));
        (core, cm(b.radius - core))
    };
    let path = |points: Vec<Vec3>| Place::Path { points: points.into(), radius };
    let place = if tool == SculptTool::Ramp {
        let last = *points.last()?;
        if (last - first).with_y(0.0).length() < voxel {
            return None;
        }
        path(vec![cm3(first), cm3(last)])
    } else {
        // the ground from above reads no height of a point
        let flat = |v: &Vec3| if tool.is_body() { *v } else { v.with_y(0.0) };
        let line: Vec<Vec3> = points.iter().map(flat).collect();
        let mut line: Vec<Vec3> = gz_voxel::simplify(&line, voxel * 0.25).into_iter().map(cm3).collect();
        line.dedup();
        match line[..] {
            [at] => Place::Round { at, radius },
            _ => path(line),
        }
    };
    let keeps = matches!(tool, SculptTool::Smooth | SculptTool::Soften);
    let material = b.material.as_ref().filter(|_| !keeps).map(ToString::to_string);
    Some(Edit { falloff, material, ..Edit::new(op, place) })
}

// ---------------------------------------------------------------- the stroke

#[derive(Default)]
struct Inner {
    /// Where the pointer went since the last look.
    rays: Vec<Ray>,
    /// Where it met the ground the stroke began on.
    points: Vec<Vec3>,
    ground: Option<(Arc<Object>, Arc<World>)>,
    running: bool,
    ended: bool,
    /// Nothing of it is kept, whatever its task is at.
    dropped: bool,
    /// Its picture lies over the scene's ground.
    shown: bool,
    /// The stroke before it, while that one's edit may not be in the ground.
    before: Option<watch::Receiver<()>>,
    /// Goes with the edit of this one: the next stroke waits for it.
    landing: Option<watch::Sender<()>>,
}

/// A stroke of the brush, from the press to the release.
pub(crate) struct Stroke {
    inner: Arc<Mutex<Inner>>,
    brush: SculptBrush,
    tool: SculptTool,
    lower: bool,
    last: Pos2,
}

impl Stroke {
    pub(crate) fn tool(&self) -> SculptTool {
        self.tool
    }

    pub(crate) fn lowers(&self) -> bool {
        self.lower
    }
}

fn svc(editor: &Arc<Editor>) -> Option<Arc<SceneService>> {
    SceneService::of(editor).ok().filter(|s| s.store.snapshot().valid)
}

/// A press of the brush; `None` where there is nothing it could do.
pub(crate) fn press(
    editor: &Arc<Editor>,
    vp: &Arc<Viewport>,
    ray: Ray,
    b: &Buttons,
    at: Pos2,
) -> Option<Stroke> {
    let s = svc(editor)?;
    let snap = s.store.snapshot();
    if voxels::of(&snap).is_none() {
        let why = if snap.meta.base.is_set() {
            voxels::refused(&snap).unwrap_or_default()
        } else {
            "the scene has no voxel terrain yet: the Sculpt panel adds one"
        };
        editor.log.info(format!("Nothing to sculpt: {why}."));
        return None;
    }
    let brush = vp.read(|v| v.sculpt.clone());
    let (tool, lower) = brush.tool.with_keys(b.ctrl, b.shift);
    if tool.needs_material() && brush.material.is_none() {
        editor.log.info("Pick the material to paint with in the Sculpt panel first.");
        return None;
    }
    let inner = Inner { rays: vec![ray], before: VoxelGround::of(editor).before(), ..Inner::default() };
    let stroke = Stroke { inner: Arc::new(Mutex::new(inner)), brush, tool, lower, last: at };
    go(editor, vp, &stroke);
    Some(stroke)
}

/// The pointer further on its way.
pub(crate) fn step(editor: &Arc<Editor>, vp: &Arc<Viewport>, stroke: &mut Stroke, ray: Ray, at: Pos2) {
    if (at - stroke.last).length() < 2.0 {
        return;
    }
    stroke.last = at;
    stroke.inner.lock().rays.push(ray);
    go(editor, vp, stroke);
}

/// The button up: the stroke becomes an edit of the terrain.
pub(crate) fn end(editor: &Arc<Editor>, vp: &Arc<Viewport>, stroke: &Stroke) {
    {
        let mut i = stroke.inner.lock();
        i.ended = true;
        i.landing = Some(VoxelGround::of(editor).landing());
    }
    go(editor, vp, stroke);
}

/// The stroke is given up before its button came up: the ground is as it was.
pub(crate) fn cancel(editor: &Arc<Editor>, vp: &Arc<Viewport>, stroke: &Stroke) {
    let shown = {
        let mut i = stroke.inner.lock();
        i.dropped = true;
        i.shown
    };
    if shown {
        VoxelGround::of(editor).preview(None);
        vp.touch();
        editor.exec.wake().ping();
    }
}

/// Takes what came in since the last look, until nothing does: one task at a time, so the picture
/// is as late as one look and no place of the pointer is lost.
fn go(editor: &Arc<Editor>, vp: &Arc<Viewport>, stroke: &Stroke) {
    {
        let mut i = stroke.inner.lock();
        if i.running {
            return;
        }
        i.running = true;
    }
    let (ed, vp, inner) = (editor.clone(), vp.clone(), stroke.inner.clone());
    let (brush, tool, lower) = (stroke.brush.clone(), stroke.tool, stroke.lower);
    let origin = editor.ui_origin();
    crate::gesture::spawn(editor, async move {
        loop {
            let (rays, ended) = {
                let mut i = inner.lock();
                if i.dropped {
                    return;
                }
                if i.rays.is_empty() && !i.ended {
                    i.running = false;
                    return;
                }
                (std::mem::take(&mut i.rays), i.ended)
            };
            let Some(s) = svc(&ed) else { return };
            if inner.lock().ground.is_none() {
                // the ground as the scene has it once the last stroke is in it
                let before = inner.lock().before.take();
                if let Some(mut b) = before {
                    while b.changed().await.is_ok() {}
                }
                let snap = s.store.snapshot();
                s.prefetch_library(&ed, &snap).await;
                let found = voxels::of(&snap).map(|(o, _)| o.clone()).zip(s.library.ground());
                let Some(found) = found else {
                    let why = s.library.ground_missing().map(|m| m.to_string()).unwrap_or_default();
                    ed.log.error(format!("The terrain cannot be sculpted: {why}"));
                    return;
                };
                inner.lock().ground = Some(found);
            }
            let far = vp.read(|v| v.nav.far);
            let (held, brush2) = (inner.clone(), brush.clone());
            let made = ed
                .exec
                .cpu(move || {
                    let mut i = held.lock();
                    let (o, world) = i.ground.clone()?;
                    let ObjData::Voxel(spec) = &o.data else { return None };
                    let hits = rays.iter().filter_map(|r| meet(&world, r, far));
                    i.points.extend(hits);
                    let edit = edit_of(&brush2, tool, lower, &i.points, spec.voxel)?;
                    drop(i);
                    let field = world.with(spec, o.position(), std::slice::from_ref(&edit));
                    Some((world.stamp, field, edit))
                })
                .await;
            let ground = VoxelGround::of(&ed);
            match made {
                Some((stamp, Ok(field), edit)) => {
                    {
                        let mut i = inner.lock();
                        if i.dropped {
                            return;
                        }
                        ground.preview(Some((stamp, field)));
                        i.shown = true;
                    }
                    vp.touch();
                    ed.exec.wake().ping();
                    if ended {
                        let add = Change::Add { at: None, edits: vec![edit] };
                        if let Err(e) = gz_scene::voxels_cmd::send(&s, add, None, origin).await {
                            ground.preview(None);
                            ed.log.error(format!("The stroke was not kept: {}", e.message));
                        }
                        let snap = s.store.snapshot();
                        s.prefetch_library(&ed, &snap).await;
                    }
                }
                Some((_, Err(why), _)) => {
                    ground.preview(None);
                    ed.log.error(format!("The terrain takes no such stroke: {why}"));
                }
                None if ended && tool == SculptTool::Ramp => {
                    ground.preview(None);
                    ed.log.info("A ramp goes from where the button went down to where it goes up.");
                }
                None if ended => ed.log.info("The brush met no terrain."),
                None => {}
            }
            vp.touch();
            ed.exec.wake().ping();
            if ended {
                inner.lock().landing = None;
                return;
            }
        }
    });
}

/// Where a ray meets the ground.
fn meet(world: &World, ray: &Ray, far: f32) -> Option<Vec3> {
    world.ray(ray.origin, ray.dir, far).map(|h| ray.origin + ray.dir.normalize_or_zero() * h.range)
}

// ---------------------------------------------------------------- what the pane draws

/// Lines over the picture, in metres of the world.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Shape {
    /// Where it works in full.
    pub core: Vec<Vec<Vec3>>,
    /// Where it ends.
    pub rim: Vec<Vec<Vec3>>,
}

const RING: usize = 64;

/// Lifts the lines off the ground a little, so a steep place does not cut them.
const LIFT: f32 = 0.05;

fn drape(world: &World, p: Vec3) -> Vec3 {
    world.height(p.x, p.z).map_or(p, |y| Vec3::new(p.x, y + LIFT, p.z))
}

/// A ring on the ground.
fn ring(world: &World, at: Vec3, radius: f32) -> Vec<Vec3> {
    around(at, radius, Vec3::X, Vec3::Z).map(|p| drape(world, p)).collect()
}

fn around(at: Vec3, radius: f32, u: Vec3, w: Vec3) -> impl Iterator<Item = Vec3> {
    (0..=RING).map(move |k| {
        let (s, c) = (k as f32 / RING as f32 * std::f32::consts::TAU).sin_cos();
        at + (u * c + w * s) * radius
    })
}

/// A ball by its three great circles.
fn ball(at: Vec3, radius: f32) -> Vec<Vec<Vec3>> {
    [(Vec3::X, Vec3::Z), (Vec3::X, Vec3::Y), (Vec3::Y, Vec3::Z)]
        .map(|(u, w)| around(at, radius, u, w).collect())
        .to_vec()
}

/// The brush over a point of the ground.
fn brush_shape(world: &World, at: Vec3, b: &SculptBrush, tool: SculptTool) -> Shape {
    if tool.is_body() {
        return Shape { core: ball(at, b.radius), rim: Vec::new() };
    }
    let core = b.radius * (1.0 - b.falloff);
    let inner = (core > 0.0 && core < b.radius).then(|| ring(world, at, core));
    Shape { core: inner.into_iter().collect(), rim: vec![ring(world, at, b.radius)] }
}

/// A line in steps no longer than `step`.
fn finely(points: &[Vec3], step: f32, mut put: impl FnMut(Vec3)) {
    for w in points.windows(2) {
        let n = ((w[1] - w[0]).length() / step).ceil().clamp(1.0, 512.0) as usize;
        (0..n).for_each(|k| put(w[0].lerp(w[1], k as f32 / n as f32)));
    }
    if let Some(p) = points.last() {
        put(*p);
    }
}

/// Where an edit of the list works.
fn edit_shape(world: &World, spec: &Spec, e: &Edit) -> Shape {
    let body = e.op.is_body();
    let step = spec.voxel * 2.0;
    let on = |p: Vec3| if body { p } else { drape(world, p) };
    let mut out = Shape::default();
    match &e.place {
        Place::Everywhere => {}
        Place::Round { at, radius } if body => out.core = ball(*at, *radius),
        Place::Round { at, radius } => {
            out.core.push(ring(world, *at, *radius));
            if e.falloff > 0.0 {
                out.rim.push(ring(world, *at, radius + e.falloff));
            }
        }
        Place::Rect { at, size, heading } => {
            let (s, c) = heading.to_radians().sin_cos();
            let corner = |x: f32, y: f32, z: f32, by: f32| {
                let (x, z) = ((size.x * 0.5 + by) * x, (size.z * 0.5 + by) * z);
                *at + Vec3::new(x * c + z * s, size.y * 0.5 * y, z * c - x * s)
            };
            let loop_at = |y: f32, by: f32| {
                let pts = [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0)]
                    .map(|(x, z)| corner(x, y, z, by));
                let mut line = Vec::new();
                finely(&pts, if body { f32::MAX } else { step }, |p| line.push(on(p)));
                line
            };
            if body {
                out.core = vec![loop_at(-1.0, 0.0), loop_at(1.0, 0.0)];
                for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                    out.core.push(vec![corner(x, -1.0, z, 0.0), corner(x, 1.0, z, 0.0)]);
                }
            } else {
                out.core.push(loop_at(0.0, 0.0));
                if e.falloff > 0.0 {
                    out.rim.push(loop_at(0.0, e.falloff));
                }
            }
        }
        Place::Path { points, radius } => {
            let mut line = Vec::new();
            finely(points, step, |p| line.push(if e.op.has_heights() { p } else { on(p) }));
            out.core.push(line);
            for p in [points.first(), points.last()].into_iter().flatten() {
                if body {
                    out.rim.push(around(*p, *radius, Vec3::X, Vec3::Z).collect());
                } else {
                    out.rim.push(ring(world, *p, radius + e.falloff));
                }
            }
            for side in [-1.0_f32, 1.0] {
                let wide = (radius + if body { 0.0 } else { e.falloff }) * side;
                let mut rail = Vec::new();
                for w in points.windows(2) {
                    let d = (w[1] - w[0]).with_y(0.0).normalize_or_zero();
                    let off = Vec3::new(d.z, 0.0, -d.x) * wide;
                    finely(&[w[0] + off, w[1] + off], step, |p| rail.push(on(p)));
                }
                if rail.len() > 1 {
                    out.rim.push(rail);
                }
            }
        }
    }
    out
}

/// The box of where an edit works, to frame it: all of the terrain for one without a place.
#[must_use]
pub fn edit_box(world: &World, e: &Edit) -> Aabb {
    let of = |points: &[Vec3], wide: f32| {
        let mut b = Aabb::EMPTY;
        for p in points {
            let p = if e.op.has_heights() { *p } else { world.height(p.x, p.z).map_or(*p, |y| p.with_y(y)) };
            b = b.union(&Aabb::new(p - Vec3::splat(wide), p + Vec3::splat(wide)));
        }
        b
    };
    let around = e.falloff + 1.0;
    match &e.place {
        Place::Everywhere => Aabb::new(Vec3::from_array(world.bounds.lo), Vec3::from_array(world.bounds.hi)),
        Place::Round { at, radius } => of(&[*at], radius + around),
        Place::Rect { at, size, .. } => of(&[*at], size.max_element() * 0.5 + around),
        Place::Path { points, radius } => of(points, radius + around),
    }
}

/// What the pane shows of the brush and of the picked edit: each worked out on the pool when what
/// it was made of changed, one at a time.
#[derive(Default)]
pub(crate) struct Marks {
    cursor: Mark,
    edit: Mark,
}

#[derive(Default)]
struct Mark {
    asked: u64,
    busy: Arc<AtomicBool>,
    shape: Arc<Mutex<Shape>>,
}

impl Mark {
    fn want(&mut self, editor: &Arc<Editor>, key: u64, make: impl FnOnce() -> Shape + Send + 'static) {
        if self.asked == key || self.busy.swap(true, Ordering::AcqRel) {
            return;
        }
        self.asked = key;
        let (ed, busy, shape) = (editor.clone(), self.busy.clone(), self.shape.clone());
        editor.exec.spawn(async move {
            let made = ed.exec.cpu(make).await;
            *shape.lock() = made;
            busy.store(false, Ordering::Release);
            ed.exec.wake().ping();
        });
    }

    fn forget(&mut self) {
        if self.asked != 0 {
            self.asked = 0;
            *self.shape.lock() = Shape::default();
        }
    }
}

fn key_of(f: impl FnOnce(&mut rustc_hash::FxHasher)) -> u64 {
    let mut h = rustc_hash::FxHasher::default();
    f(&mut h);
    h.finish() | 1
}

/// What the marks are drawn with.
pub(crate) struct Canvas<'a> {
    pub painter: &'a Painter,
    pub rect: Rect,
    pub size: [u32; 2],
    pub ppp: f32,
    pub view: Mat4,
}

impl Canvas<'_> {
    fn lines(&self, lines: &[Vec<Vec3>], line: Line) {
        for l in lines {
            let mut run: Vec<Pos2> = Vec::with_capacity(l.len());
            for p in l {
                match gz_render::project(&self.view, self.size, *p) {
                    Some(q) => {
                        run.push(pos2(self.rect.min.x + q.x / self.ppp, self.rect.min.y + q.y / self.ppp));
                    }
                    // behind the camera: the line goes on where it comes back
                    None => {
                        let run = std::mem::take(&mut run);
                        if run.len() > 1 {
                            self.painter.add(egui::Shape::line(run, line));
                        }
                    }
                }
            }
            if run.len() > 1 {
                self.painter.add(egui::Shape::line(run, line));
            }
        }
    }
}

impl Marks {
    /// The brush under the pointer, in the colour of what it does.
    pub(crate) fn brush(
        &mut self,
        editor: &Arc<Editor>,
        vp: &Viewport,
        canvas: &Canvas<'_>,
        at: Option<(Ray, SculptTool)>,
        color: Color32,
    ) {
        let there = at.zip(svc(editor).and_then(|s| s.library.ground()));
        let Some(((ray, tool), world)) = there else {
            self.cursor.forget();
            return;
        };
        let (b, far) = vp.read(|v| (v.sculpt.clone(), v.nav.far));
        let key = key_of(|h| {
            world.stamp.hash(h);
            tool.word().hash(h);
            for v in ray.origin.to_array().into_iter().chain(ray.dir.to_array()).chain([b.radius, b.falloff])
            {
                v.to_bits().hash(h);
            }
        });
        self.cursor.want(editor, key, move || {
            meet(&world, &ray, far).map(|p| brush_shape(&world, p, &b, tool)).unwrap_or_default()
        });
        let shape = self.cursor.shape.lock();
        canvas.lines(&shape.rim, Line::new(2.0, color));
        canvas.lines(&shape.core, Line::new(if shape.rim.is_empty() { 2.0 } else { 1.0 }, color));
    }

    /// The edit picked in the panel.
    pub(crate) fn edit(&mut self, editor: &Arc<Editor>, vp: &Viewport, canvas: &Canvas<'_>, color: Color32) {
        let picked = vp.read(|v| v.sculpt_edit);
        let found = picked.zip(svc(editor)).and_then(|(i, s)| {
            let snap = s.store.snapshot();
            let (o, spec) = voxels::of(&snap)?;
            Some((s.library.ground()?, o.clone(), spec.edits.get(i)?.clone()))
        });
        let Some((world, o, e)) = found else {
            self.edit.forget();
            return;
        };
        let key = key_of(|h| {
            world.stamp.hash(h);
            (Arc::as_ptr(&e) as usize).hash(h);
        });
        self.edit.want(editor, key, move || match &o.data {
            ObjData::Voxel(spec) => edit_shape(&world, spec, &e),
            _ => Shape::default(),
        });
        let shape = self.edit.shape.lock();
        canvas.lines(&shape.core, Line::new(2.0, color));
        canvas.lines(&shape.rim, Line::new(1.0, color));
    }

    pub(crate) fn forget(&mut self) {
        self.cursor.forget();
        self.edit.forget();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn brush(tool: SculptTool) -> SculptBrush {
        SculptBrush { tool, ..SculptBrush::default() }
    }

    #[test]
    fn a_click_is_a_round_edit_and_a_stroke_a_line_of_few_points() {
        let b = brush(SculptTool::Raise);
        let one = edit_of(&b, b.tool, false, &[Vec3::new(1.2345, 7.0, 2.0)], 0.5).unwrap();
        assert_eq!(one.place, Place::Round { at: Vec3::new(1.23, 0.0, 2.0), radius: 4.0 });
        assert_eq!((one.falloff, one.op), (4.0, Op::Raise { amount: 1.0 }));
        // a hundred spots of a straight stroke are its two ends
        let many: Vec<Vec3> = (0..100).map(|k| Vec3::new(k as f32 * 0.3, 5.0, 0.0)).collect();
        let line = edit_of(&b, b.tool, true, &many, 0.5).unwrap();
        assert_eq!(line.op, Op::Raise { amount: -1.0 });
        let Place::Path { points, .. } = &line.place else { panic!("{line:?}") };
        assert_eq!(&points[..], &[Vec3::ZERO, Vec3::new(29.7, 0.0, 0.0)]);
        assert!(line.check().is_ok());
    }

    #[test]
    fn the_keys_turn_a_tool_round() {
        use SculptTool as T;
        assert_eq!(T::Raise.with_keys(false, true), (T::Raise, true));
        assert_eq!(T::Dig.with_keys(false, true), (T::Fill, false));
        assert_eq!(T::Fill.with_keys(false, true), (T::Dig, false));
        assert_eq!(T::Paint.with_keys(false, true), (T::Paint, false));
        assert_eq!(T::Flatten.with_keys(true, false), (T::Smooth, false));
        assert_eq!(T::Fill.with_keys(true, true), (T::Soften, false));
    }

    #[test]
    fn every_tool_makes_an_edit_the_terrain_takes() {
        let line = [Vec3::new(0.0, 1.0, 0.0), Vec3::new(4.0, 3.0, 2.0), Vec3::new(9.0, 2.0, -3.0)];
        for tool in SculptTool::ALL {
            let b = SculptBrush { material: Some("rock".into()), ..brush(tool) };
            let e = edit_of(&b, tool, false, &line, 0.5).unwrap();
            assert_eq!(e.op.name(), tool.word());
            assert_eq!(e.op.is_body(), tool.is_body());
            assert!(e.check().is_ok(), "{e:?}");
        }
        // a ramp runs straight, at the heights of its ends
        let b = brush(SculptTool::Ramp);
        let e = edit_of(&b, b.tool, false, &line, 0.5).unwrap();
        assert!(matches!(&e.place, Place::Path { points, .. } if points[..] == [line[0], line[2]]));
        assert!(edit_of(&b, b.tool, false, &line[..1], 0.5).is_none());
        // smoothing leaves the material, whatever the brush carries
        let b = SculptBrush { material: Some("rock".into()), ..brush(SculptTool::Smooth) };
        assert!(edit_of(&b, b.tool, false, &line, 0.5).unwrap().material.is_none());
    }
}
