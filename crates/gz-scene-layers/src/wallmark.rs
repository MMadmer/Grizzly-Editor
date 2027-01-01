//! How a wallmark is laid: a mark is made from the triangle a ray hits and the triangles round it
//! that face the same way ([`build_mark`]: a collector, an adjacency walk and a 3D ortho-frustum).
//! The marks and the layer's chunk are the scene's ([`gz_scene::wallmark`]).

use glam::Vec3;
use gz_fmt_level::Collector;
use gz_objlib::library::Library;
use gz_scene::class::ObjClass;
use gz_scene::math::Aabb;
use gz_scene::model::{ObjId, SceneState};
use gz_scene::wallmark::{LitVert, MAX_VERTICES, Mark, SELECTED};
use gz_scene::xr::{self, EPS, EPS_L, Frustum, M43, fsimilar};

/// How a mark is laid: its size, rotation and the axes it is aligned with.
#[derive(Clone, Copy, Debug)]
pub struct Lay {
    pub width: f32,
    pub height: f32,
    pub rotate: f32,
    pub axis_align: bool,
    /// Used unless the mark is axis-aligned.
    pub camera_top: Vec3,
    pub camera_right: Vec3,
}

/// The projection of a mark onto the surface at `from` with normal `n`.
#[must_use]
pub fn build_matrix(n: Vec3, from: Vec3, lay: &Lay) -> M43 {
    let (inv_w, inv_h) = (2.0 / lay.width, 2.0 / lay.height);
    let at = from - n;
    let y = if lay.axis_align {
        if n.y.abs() > 0.99 { Vec3::X } else { Vec3::Y }
    } else if fsimilar(xr::dot(lay.camera_top, n), 1.0, EPS) {
        lay.camera_right
    } else {
        lay.camera_top
    };
    let right = xr::cross(y, n);
    let up = xr::cross(n, right);
    let mut view = M43::camera(from, at, up);
    view = view.mul_a_43(&M43::rotate_z(lay.rotate));
    view.mul_a_43(&M43::scale(inv_w, inv_h, inv_w.max(inv_h)))
}

/// A mark once the geometry is gathered: `hit` is the triangle the ray met and
/// `contact` the point on it; `around` the triangles of the box round it. `Err` names why no
/// mark could be made.
pub fn build_mark(hit: [Vec3; 3], contact: Vec3, around: &[[Vec3; 3]], lay: &Lay) -> Result<Mark, String> {
    let normal = xr::mknormal(hit[0], hit[1], hit[2]);
    let mut col = Collector::new();
    col.add_face_packed_d(hit[0], hit[1], hit[2], 0, Collector::DEFAULT_EPS);
    for t in around {
        let tn = xr::mknormal(t[0], t[1], t[2]);
        if xr::dot(tn, normal) < 0.1 {
            continue;
        }
        col.add_face_packed_d(t[0], t[1], t[2], 0, Collector::DEFAULT_EPS);
    }
    col.remove_duplicate_tris();
    let adjacency = col.calc_adjacency();
    let view = build_matrix(normal, contact, lay);
    let clipper = Frustum::from_matrix_lrtb(&view);
    let verts = col.verts();
    let tris = col.tris();
    let tri = |t: usize| -> Option<[Vec3; 3]> {
        let v = tris.get(t)?.verts;
        Some([*verts.get(v[0] as usize)?, *verts.get(v[1] as usize)?, *verts.get(v[2] as usize)?])
    };
    let lit = |p: Vec3| {
        let uv = view.transform_tiny(p);
        LitVert { p, color: 0, uv: [(1.0 + uv.x) * 0.5, (1.0 - uv.y) * 0.5] }
    };
    let mut out: Vec<LitVert> = Vec::new();
    let mut visited = vec![false; tris.len()];
    // the recursion from triangle 0, as a stack of (triangle, next edge)
    let mut stack: Vec<(usize, usize)> = Vec::new();
    let mut enter = |t: usize, out: &mut Vec<LitVert>, stack: &mut Vec<(usize, usize)>| {
        if visited.get(t).copied().unwrap_or(true) {
            return;
        }
        if let Some(v) = visited.get_mut(t) {
            *v = true;
        }
        let Some(src) = tri(t) else { return };
        let Some(poly) = clipper.clip_poly(&src) else { return };
        let (v0, mut v1) = (lit(poly[0]), lit(poly[1]));
        for p in poly.iter().skip(2) {
            let v2 = lit(*p);
            out.extend([v0, v1, v2]);
            v1 = v2;
        }
        stack.push((t, 0));
    };
    enter(0, &mut out, &mut stack);
    while let Some(top) = stack.last_mut() {
        let (t, i) = *top;
        if i >= 3 {
            stack.pop();
            continue;
        }
        top.1 += 1;
        let adj = adjacency.get(3 * t + i).copied().unwrap_or(u32::MAX);
        if adj == u32::MAX {
            continue;
        }
        let Some(a) = tri(adj as usize) else { continue };
        if xr::dot(xr::mknormal(a[0], a[1], a[2]), normal) < EPS {
            continue;
        }
        enter(adj as usize, &mut out, &mut stack);
    }
    if out.len() < 3 || out.len() > MAX_VERTICES {
        return Err(format!("Invalid wallmark vertex count. [Min: 3. Max: {MAX_VERTICES}]."));
    }
    let mut bbox = Aabb::INVALID;
    for v in &out {
        bbox.modify(v.p);
    }
    let center = bbox.center();
    let radius = xr::dist_sqr(center, bbox.max).sqrt();
    bbox.grow(EPS_L);
    Ok(Mark {
        flags: SELECTED,
        bbox,
        center,
        radius,
        w: lay.width,
        h: lay.height,
        r: lay.rotate,
        verts: out.into(),
    })
}

/// The model of a ground object - a scene object a terrain cuts as its cut model, a terrain - and
/// where it stands: a terrain's is in the world already.
pub(crate) fn model_of(
    state: &SceneState,
    lib: &Library,
    o: &gz_scene::model::Object,
) -> Option<(std::sync::Arc<gz_objlib::library::LibraryObject>, gz_fmt_object::Mat4)> {
    let world = if o.class == ObjClass::Terrain { gz_fmt_object::Mat4::IDENTITY } else { o.world() };
    gz_scene::objects::terrain::mesh_of(state, lib, o).map(|lo| (lo, world))
}

/// A ray over the ground's objects: the nearest front face, its range
/// and its world triangle.
#[must_use]
pub fn ray_triangle(
    state: &SceneState,
    lib: &Library,
    ids: &[ObjId],
    start: Vec3,
    dir: Vec3,
    range: f32,
) -> Option<(f32, [Vec3; 3])> {
    let mut best: Option<(f32, [Vec3; 3])> = None;
    for id in ids {
        let Some(o) = state.get(*id) else { continue };
        let reach = best.map_or(range, |b| b.0);
        if o.class == ObjClass::Voxel {
            if let Some(h) = lib.ground().and_then(|w| w.ray(start, dir, reach)) {
                best = Some((h.range, gz_scene::objects::voxels::tri_of(&h)));
            }
            continue;
        }
        let Some((lo, world)) = model_of(state, lib, o) else { continue };
        let Some(bvh) = &lo.bvh else { continue };
        let inv = gz_fmt_object::Mat4::invert_43(&world);
        let mut ray = gz_fmt_level::Ray::new(inv.transform_tiny(start), inv.transform_dir(dir), reach);
        ray.cull_back = true;
        let Some(hit) = bvh.ray_nearest(&ray) else { continue };
        if hit.t >= reach {
            continue;
        }
        let Some(t) = lo.tri(hit.tri) else { continue };
        best = Some((
            hit.t,
            [world.transform_tiny(t[0]), world.transform_tiny(t[1]), world.transform_tiny(t[2])],
        ));
    }
    best
}

/// A box over the ground's objects: the world triangles meeting it, object by
/// object in the list's order, each object's in its own order.
#[must_use]
pub fn box_triangles(state: &SceneState, lib: &Library, ids: &[ObjId], b: &Aabb) -> Vec<[Vec3; 3]> {
    let mut out = Vec::new();
    let (c, e) = (b.center(), (b.max - b.min) * 0.5);
    for id in ids {
        let Some(o) = state.get(*id) else { continue };
        if o.class == ObjClass::Voxel {
            out.extend(
                lib.ground()
                    .iter()
                    .flat_map(|w| w.triangles(b.min, b.max))
                    .map(|h| gz_scene::objects::voxels::tri_of(&h))
                    .filter(|t| xr::tri_box(c, e, t, true)),
            );
            continue;
        }
        let Some((lo, world)) = model_of(state, lib, o) else { continue };
        let Some(bvh) = &lo.bvh else { continue };
        let inv = gz_fmt_object::Mat4::invert_43(&world);
        let local = gz_scene::math::xform_box(b, &inv);
        let mut found = Vec::new();
        bvh.query_box(&local, &mut found);
        found.sort_unstable();
        for t in found {
            let Some(tri) = lo.tri(t) else { continue };
            let w =
                [world.transform_tiny(tri[0]), world.transform_tiny(tri[1]), world.transform_tiny(tri[2])];
            if xr::tri_box(c, e, &w, true) {
                out.push(w);
            }
        }
    }
    out
}

/// Everything a mark needs of the scene for a ray: the mark, or why there is none
/// (`Ok(None)`: the ray hit nothing).
pub fn mark_at(
    state: &SceneState,
    lib: &Library,
    start: Vec3,
    dir: Vec3,
    range: f32,
    lay: &Lay,
) -> Result<Option<Mark>, String> {
    let ids = crate::ground::objects(state, lib, None, None);
    let Some((t, hit)) = ray_triangle(state, lib, &ids, start, dir, range) else { return Ok(None) };
    let contact = xr::mad(start, dir, t);
    let mut bbox = Aabb::new(contact, contact);
    bbox.grow(lay.height.max(lay.width) * 2.0);
    let around = box_triangles(state, lib, &ids, &bbox);
    build_mark(hit, contact, &around, lay).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gz_scene::wallmark::{DEFAULT_SHADER, Wallmarks};

    fn lay() -> Lay {
        Lay {
            width: 1.0,
            height: 1.0,
            rotate: 0.0,
            axis_align: true,
            camera_top: Vec3::Y,
            camera_right: Vec3::X,
        }
    }

    /// Two faces of a box corner at the origin: the floor (y = 0, x and z > 0) and a wall
    /// (x = 0, facing +x).
    fn corner() -> Vec<[Vec3; 3]> {
        let s = 4.0;
        vec![
            [Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, 0.0, s), Vec3::new(s, 0.0, s)],
            [Vec3::new(0.0, 0.0, 0.0), Vec3::new(s, 0.0, s), Vec3::new(s, 0.0, 0.0)],
            [Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, s, 0.0), Vec3::new(0.0, s, s)],
            [Vec3::new(0.0, 0.0, 0.0), Vec3::new(0.0, s, s), Vec3::new(0.0, 0.0, s)],
        ]
    }

    #[test]
    fn a_mark_is_clipped_against_a_box_corner() {
        let tris = corner();
        // on the floor 0.2 m from the wall: the mark (1 m wide) is cut at the wall, and the wall
        // (at right angles) is not painted
        let contact = Vec3::new(0.2, 0.0, 2.0);
        let m = build_mark(tris[0], contact, &tris, &lay()).unwrap();
        assert!(m.verts.len() >= 3 && m.verts.len().is_multiple_of(3));
        for v in m.verts.iter() {
            assert!(v.p.y.abs() < 1e-5, "only the floor is painted: {:?}", v.p);
            assert!(v.p.x >= -1e-5, "nothing behind the wall: {:?}", v.p);
            assert!((v.p.x - contact.x).abs() <= 0.5 + 1e-4 && (v.p.z - contact.z).abs() <= 0.5 + 1e-4);
            assert!((0.0..=1.0).contains(&v.uv[0]) && (0.0..=1.0).contains(&v.uv[1]));
        }
        assert!(m.bbox.min.x >= -EPS_L * 2.0 && m.selected());
    }

    #[test]
    fn the_chunk_round_trips_and_a_close_mark_replaces() {
        let tris = corner();
        let m = build_mark(tris[0], Vec3::new(2.0, 0.0, 2.0), &tris, &lay()).unwrap();
        let mut w = Wallmarks { texture: "wm\\wm_blood".into(), ..Wallmarks::default() };
        let tex = w.texture.clone();
        assert!(!w.insert(DEFAULT_SHADER, &tex, m.clone()).2);
        assert!(w.insert(DEFAULT_SHADER, &tex, m.clone()).2);
        assert_eq!(w.count(), 1);
        let back = Wallmarks::read(&w.write()).unwrap();
        assert_eq!(back, w);
        w.select_all(true);
        assert_eq!(w.remove_selected(), 1);
        assert_eq!(w.count(), 0);
        // an empty slot is written and not read back
        assert!(Wallmarks::read(&w.write()).unwrap().slots.is_empty());
    }
}
