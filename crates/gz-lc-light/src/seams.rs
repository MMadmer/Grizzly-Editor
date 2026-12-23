//! The seams between lightmap charts: where one smooth surface is cut into several charts, the
//! light on both sides of the cut is made to agree, so that no line shows there.
//!
//! The two sides of a cut are lit on texels of their own, and what the game reads between texels
//! differs. A seam is a pair of face edges of two charts that meet in one line, of one material and
//! under one normal; at points along it the two readings are drawn together, a few passes over all
//! of them in one fixed order. Only the sky's and the lamps' values of the texels move: the sun's is
//! a mask of its own shape, and the sizes and the markers, which the pages are packed by, are only
//! read.

use glam::Vec2;
use rayon::prelude::*;

use crate::color::BaseColor;
use crate::deflector::{Deflectors, LMAP_SIZE};
use crate::layer::{BORDER, LmLayer};
use crate::mesh::{DeflId, FaceId, Mesh, connect_by_edge_flags};
use crate::{Ctl, Result};

const PASSES: usize = 4;
/// The share of a difference one meeting takes away: points close together move the same texels.
const RELAX: f32 = 0.65;
/// The cosine under which two normals are two surfaces.
const SAME_NORMAL: f32 = 0.9999;
/// A texel the light reached, or that was grown from one: anything less is no light to read.
const LIT: u8 = (254 - BORDER) as u8;
/// What a face's lightmap coordinates are rounded to in the level's files, per unit.
const UV_STEPS: f32 = 32768.0;
/// The values that move: the sky and the lamps.
const CHANNELS: [fn(&mut BaseColor) -> &mut i16; 4] =
    [|c| &mut c.h, |c| &mut c.r, |c| &mut c.g, |c| &mut c.b];

/// What the stitching did.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SeamReport {
    pub seams: usize,
    /// The mean difference of the sky's light over the seams before and after, 0 to 1.
    pub before: f64,
    pub after: f64,
}

/// An edge of a face on its chart.
struct Edge {
    /// Its ends as bits, the lesser first: what two edges on one line share.
    key: [[u32; 3]; 2],
    /// Its chart, in the order of the charts given.
    chart: u32,
    face: FaceId,
    e: u8,
    /// Its ends on the chart's texels.
    uv: [Vec2; 2],
}

/// The texels two readings at one point of a seam are made of, with their weights: those of the
/// second side negative, so that the weighted sum is the difference.
struct Meeting {
    texels: [(u32, u32, f32); 8],
    count: usize,
    norm: f32,
}

/// Makes the light of the charts agree along their seams.
pub(crate) fn stitch(
    defls: &mut Deflectors,
    charts: &[DeflId],
    mesh: &Mesh,
    ctl: &Ctl<'_>,
) -> Result<SeamReport> {
    let mut edges: Vec<Edge> =
        charts.par_iter().enumerate().flat_map_iter(|(i, &d)| edges_of(defls, i as u32, d, mesh)).collect();
    ctl.check()?;
    edges.par_sort_unstable_by_key(|e| (e.key, e.chart, e.face.0, e.e));
    let seams: Vec<[&Edge; 2]> = edges
        .chunk_by(|a, b| a.key == b.key)
        .filter_map(|same| match same {
            [a, b] if meet(a, b, mesh) => Some([a, b]),
            _ => None,
        })
        .collect();
    if seams.is_empty() {
        return Ok(SeamReport::default());
    }
    let mut layers: Vec<LmLayer> = charts
        .iter()
        .map(|&d| defls.get_mut(d).map(|x| std::mem::take(&mut x.layer)).unwrap_or_default())
        .collect();
    let done = relax(&seams, &mut layers, ctl);
    for (&d, layer) in charts.iter().zip(layers) {
        if let Some(x) = defls.get_mut(d) {
            x.layer = layer;
        }
    }
    let (before, after) = done?;
    Ok(SeamReport { seams: seams.len(), before, after })
}

fn edges_of(defls: &Deflectors, chart: u32, id: DeflId, mesh: &Mesh) -> Vec<Edge> {
    let Some(d) = defls.get(id) else { return Vec::new() };
    let l = &d.layer;
    let texels = l.area() as usize;
    if l.width == 0 || l.height == 0 || l.surface.len() != texels || l.marker.len() != texels {
        return Vec::new();
    }
    // the coordinates as the level's files hold them, back on the chart's own texels
    let on_texels = |v: f32| (v * UV_STEPS).floor() * (LMAP_SIZE as f32 / UV_STEPS) - 0.5;
    let tris = d.remap_uv_into(BORDER, BORDER, l.width, l.height, LMAP_SIZE, LMAP_SIZE, false);
    let mut out = Vec::with_capacity(tris.len() * 3);
    for t in tris {
        let Some(p) = mesh.positions(t.owner) else { continue };
        // a zero has one form
        let ends = p.map(|v| (v + glam::Vec3::ZERO).to_array().map(f32::to_bits));
        let uv = t.uv.map(|p| Vec2::new(on_texels(p.x), on_texels(p.y)));
        for (e, next) in [(0, 1), (1, 2), (2, 0)] {
            let (a, b) = (ends[e], ends[next]);
            out.push(Edge {
                key: [a.min(b), a.max(b)],
                chart,
                face: t.owner,
                e: e as u8,
                uv: [uv[e], uv[next]],
            });
        }
    }
    out
}

/// Whether two edges on one line are a cut through one smooth surface.
fn meet(a: &Edge, b: &Edge, mesh: &Mesh) -> bool {
    if a.chart == b.chart {
        return false;
    }
    let (Some(fa), Some(fb)) = (mesh.face(a.face), mesh.face(b.face)) else { return false };
    if fa.material != fb.material
        || !connect_by_edge_flags(fa.sm_group, fb.sm_group, u16::from(a.e), u16::from(b.e))
    {
        return false;
    }
    let (Some(pa), Some(pb)) = (mesh.positions(a.face), mesh.positions(b.face)) else { return false };
    let (Some(na), Some(nb)) = (mesh.normals(a.face), mesh.normals(b.face)) else { return false };
    // the faces of one surface run along their common edge in opposite directions
    (0..2).all(|i| {
        let (l, r) = ((usize::from(a.e) + i) % 3, (usize::from(b.e) + 1 - i) % 3);
        pa[l] == pb[r] && na[l].dot(nb[r]) >= SAME_NORMAL
    })
}

/// The passes over every seam in order; the mean difference of the sky's light before and after.
fn relax(seams: &[[&Edge; 2]], layers: &mut [LmLayer], ctl: &Ctl<'_>) -> Result<(f64, f64)> {
    let before = difference(seams, layers);
    for pass in 0..PASSES {
        for (i, seam) in seams.iter().enumerate() {
            if i % 4096 == 0 {
                ctl.check()?;
                ctl.progress(pass * seams.len() + i, PASSES * seams.len());
            }
            for m in meetings(seam, layers) {
                m.draw_together(layers);
            }
        }
    }
    Ok((before, difference(seams, layers)))
}

fn difference(seams: &[[&Edge; 2]], layers: &[LmLayer]) -> f64 {
    let (sum, count) = seams
        .iter()
        .flat_map(|s| meetings(s, layers))
        .fold((0.0f64, 0usize), |(sum, n), m| (sum + f64::from(m.sky(layers).abs()), n + 1));
    // a fixed-point colour is 16 at its largest value
    sum * 16.0 / (f64::from(i16::MAX) * count.max(1) as f64)
}

/// The points along a seam where both sides have light to read, two a texel.
fn meetings(seam: &[&Edge; 2], layers: &[LmLayer]) -> Vec<Meeting> {
    let [a, b] = *seam;
    let long = a.uv[0].distance(a.uv[1]).max(b.uv[0].distance(b.uv[1]));
    let steps = ((long * 2.0).ceil() as usize).max(1);
    (0..=steps)
        .filter_map(|j| {
            let t = j as f32 / steps as f32;
            let mut m = Meeting { texels: [(0, 0, 0.0); 8], count: 0, norm: 0.0 };
            (m.read(a, t, 1.0, layers) && m.read(b, 1.0 - t, -1.0, layers)).then_some(m)
        })
        .collect()
}

impl Meeting {
    /// Adds the texels the game blends at `t` of an edge; `false` when one of them holds no light.
    fn read(&mut self, edge: &Edge, t: f32, sign: f32, layers: &[LmLayer]) -> bool {
        let Some(layer) = layers.get(edge.chart as usize) else { return false };
        let (w, h) = ((layer.width + 2 * BORDER) as i32, (layer.height + 2 * BORDER) as i32);
        let p = edge.uv[0].lerp(edge.uv[1], t);
        let (x, y) = (p.x.floor() as i32, p.y.floor() as i32);
        for (u, v) in [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)] {
            let weight = (1.0 - (p.x - u as f32).abs()) * (1.0 - (p.y - v as f32).abs());
            if weight == 0.0 {
                continue;
            }
            if u < 0 || v < 0 || u >= w || v >= h {
                return false;
            }
            let at = (v * w + u) as usize;
            if layer.marker.get(at).is_none_or(|&m| m < LIT) {
                return false;
            }
            if let Some(slot) = self.texels.get_mut(self.count) {
                *slot = (edge.chart, at as u32, sign * weight);
                self.count += 1;
                self.norm += weight * weight;
            }
        }
        true
    }

    fn sky(&self, layers: &[LmLayer]) -> f32 {
        self.texels[..self.count]
            .iter()
            .map(|&(c, at, w)| w * f32::from(layers[c as usize].surface[at as usize].h))
            .sum()
    }

    fn draw_together(&self, layers: &mut [LmLayer]) {
        let texels = &self.texels[..self.count];
        for channel in CHANNELS {
            let value = |layers: &mut [LmLayer], c: u32, at: u32| {
                f32::from(*channel(&mut layers[c as usize].surface[at as usize]))
            };
            let apart: f32 = texels.iter().map(|&(c, at, w)| w * value(layers, c, at)).sum();
            let step = -RELAX * apart / self.norm;
            for &(c, at, w) in texels {
                let moved = (value(layers, c, at) + step * w + 0.5).floor();
                *channel(&mut layers[c as usize].surface[at as usize]) =
                    moved.clamp(0.0, f32::from(i16::MAX)) as i16;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;
    use crate::deflector::{Deflector, UvTri};

    const SIDE: u32 = 8;
    const COLUMN: usize = (SIDE + 2 * BORDER) as usize;

    /// A flat square of 4 m from `x`, of soft edges, a chart of its own lit evenly.
    fn chart(mesh: &mut Mesh, defls: &mut Deflectors, x: f32, up: Vec3, light: BaseColor) -> DeflId {
        let corners = [(0.0, 0.0), (0.0, 4.0), (4.0, 4.0), (4.0, 0.0)].map(|(dx, z)| {
            let v = mesh.create_vertex(Vec3::new(x + dx, 0.0, z));
            mesh.vertex_mut(v).unwrap().n = up;
            v
        });
        let id = defls.create();
        let mut polys = Vec::new();
        for k in [[0, 1, 2], [0, 2, 3]] {
            let owner = mesh.create_face(k.map(|i| corners[i]));
            mesh.face_mut(owner).unwrap().sm_group = 0;
            let uv = mesh.positions(owner).unwrap().map(|p| Vec2::new(p.x, p.z));
            polys.push(UvTri { uv, owner });
        }
        let texels = COLUMN * COLUMN;
        let layer =
            LmLayer { width: SIDE, height: SIDE, surface: vec![light; texels], marker: vec![255; texels] };
        *defls.get_mut(id).unwrap() = Deflector { uv_polys: polys, layer, ..Deflector::default() };
        id
    }

    fn even(v: i16) -> BaseColor {
        BaseColor { r: v, g: v / 2, b: v / 4, h: v, s: v, t: v }
    }

    /// Two squares side by side, the second under the normal `up`.
    fn pair(up: Vec3) -> (Mesh, Deflectors, [DeflId; 2]) {
        let (mut mesh, mut defls) = (Mesh::default(), Deflectors::default());
        let a = chart(&mut mesh, &mut defls, 0.0, Vec3::Y, even(1000));
        let b = chart(&mut mesh, &mut defls, 4.0, up, even(1400));
        (mesh, defls, [a, b])
    }

    #[test]
    fn the_light_meets_over_a_cut_and_the_sun_and_the_layout_stay() {
        let (mesh, mut defls, ids) = pair(Vec3::Y);
        let was = defls.clone();
        let done = stitch(&mut defls, &ids, &mesh, &Ctl::quiet()).unwrap();
        assert_eq!(done.seams, 1);
        assert!(done.after < done.before * 0.05, "{done:?}");
        for id in ids {
            let (l, w) = (&defls.get(id).unwrap().layer, &was.get(id).unwrap().layer);
            assert_eq!((l.width, l.height, &l.marker), (w.width, w.height, &w.marker));
            assert!(l.surface.iter().zip(&w.surface).all(|(a, b)| (a.s, a.t) == (b.s, b.t)));
            assert_ne!(l.surface, w.surface);
        }
        // each side gives way to the other, and what is far from the cut is as it was lit
        let row = |id: DeflId, column: usize| defls.get(id).unwrap().layer.surface[5 * COLUMN + column];
        let (a, b) = (row(ids[0], SIDE as usize), row(ids[1], 1));
        assert!((1150..1250).contains(&a.h) && (1150..1250).contains(&b.h), "{a:?} {b:?}");
        assert!((a.r - b.r).abs() < 40 && (a.g - b.g).abs() < 20 && (a.b - b.b).abs() < 10);
        assert_eq!((row(ids[0], 1), row(ids[1], SIDE as usize)), (even(1000), even(1400)));
    }

    #[test]
    fn an_edge_of_the_surface_is_no_seam() {
        // another normal
        let (mesh, defls, ids) = pair(Vec3::new(0.1, 1.0, 0.0).normalize());
        // a hard edge
        let (mut hard, on_hard, _) = pair(Vec3::Y);
        let face = on_hard.get(ids[0]).unwrap().uv_polys[1].owner;
        hard.face_mut(face).unwrap().sm_group = 7;
        // another material
        let (mut other, on_other, _) = pair(Vec3::Y);
        let face = on_other.get(ids[1]).unwrap().uv_polys[0].owner;
        other.face_mut(face).unwrap().material = 1;
        // texels no light reached
        let (dark, mut on_dark, _) = pair(Vec3::Y);
        on_dark.get_mut(ids[1]).unwrap().layer.marker.fill(0);
        for (mesh, mut defls) in [(mesh, defls), (hard, on_hard), (other, on_other), (dark, on_dark)] {
            let was = defls.clone();
            let done = stitch(&mut defls, &ids, &mesh, &Ctl::quiet()).unwrap();
            assert_eq!((done.before, done.after), (0.0, 0.0));
            assert_eq!(defls.get(ids[0]), was.get(ids[0]));
            assert_eq!(defls.get(ids[1]), was.get(ids[1]));
        }
    }

    #[test]
    fn a_stopped_stitch_leaves_every_chart_its_layer() {
        let (mesh, mut defls, ids) = pair(Vec3::Y);
        let cancel = gz_task::Cancel::new();
        cancel.cancel();
        assert!(stitch(&mut defls, &ids, &mesh, &Ctl::with_cancel(&cancel)).is_err());
        assert!(ids.iter().all(|&d| defls.get(d).unwrap().layer.width == SIDE));
    }
}
