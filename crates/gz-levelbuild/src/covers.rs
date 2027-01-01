//! The covers of the AI map's nodes: how much of the ground around it an NPC on a node can be seen
//! from, on each of the four sides, standing and crouching.
//!
//! A node is looked at from every node a walk of [`REACH`] metres around it meets, along the level's
//! solid geometry - every static object and terrain that stops a body, and the voxel terrain -, by
//! the light's own ray model. Of the nodes farther off only some are looked from, each standing for
//! those around it ([`Ring`]). A side nobody can walk on counts as cover. The nodes themselves -
//! ids, places, links - are read and never changed, and the answer is the same on any number of
//! threads: it is counts of rays, not sums in an order.

use std::sync::atomic::{AtomicUsize, Ordering};

use glam::Vec3;
use gz_fmt_level::{AiMapNode, NodeCover, RayHit, compress_cover};
use gz_fmt_xr::ShadersXrlc;
use gz_lc_light::{NO_TRI, Opacity, RayFace, RayModel};
use gz_objlib::library::Library;
use gz_scene::SceneState;
use gz_scene_layers::collide::CollideModel;
use gz_voxel::World;
use rayon::prelude::*;
use rustc_hash::FxHashSet;

use crate::{BuildError, Result, Stop};

/// How far a node is looked at from, metres.
const REACH: f32 = 30.0;
/// The eyes of an NPC over its node, standing and crouching, metres.
const HIGH: f32 = 1.5;
const LOW: f32 = 0.6;
/// The sectors of the circle that make each side, in the order of a node's links: left, forward,
/// right, back.
const SIDES: [[usize; 4]; 4] = [[2, 3, 4, 5], [0, 1, 2, 3], [6, 7, 0, 1], [4, 5, 6, 7]];
/// The steps of a packed cover.
const STEPS: i32 = 15;

/// The nodes up to a distance: of `each` of them one is looked from, and counts for all. That is
/// less than a tenth of the looks from every node, and one packed cover in seven comes out a step
/// of its fifteen off, to either side alike.
struct Ring {
    /// Metres, the end of the ring.
    to: f32,
    each: i32,
    /// The nodes looked from are the cells with `x + slant * z` divisible by `each`: a square
    /// lattice turned so that every row and every column of cells has its share, or a passage one
    /// node wide would be seen or missed by the cell it lies in.
    slant: i32,
}

const RINGS: [Ring; 4] = [
    Ring { to: 4.0, each: 1, slant: 0 },
    Ring { to: 12.0, each: 5, slant: 2 },
    Ring { to: 20.0, each: 17, slant: 4 },
    Ring { to: REACH, each: 37, slant: 6 },
];

/// The covers before they are packed: 1 is open.
#[derive(Clone, Copy)]
struct Open {
    high: [f32; 4],
    low: [f32; 4],
}

/// The solid geometry around the nodes, to be measured with [`measure`].
pub fn solid(
    scene: &SceneState,
    lib: &Library,
    shaders: Option<&ShadersXrlc>,
    nodes: &[AiMapNode],
    stop: Stop<'_>,
) -> Result<RayModel> {
    // the author's own list narrows where nodes lie, never what hides them
    let ids = gz_scene_layers::ground::objects(scene, lib, None, None);
    let names = gz_scene_layers::ground::names(scene, &ids);
    let mut tris =
        CollideModel::build_until(scene, lib, &names, shaders, stop).ok_or_else(BuildError::stopped)?.tris;
    if let Some(world) = crate::voxels::world(scene, lib) {
        tris.extend(ground(&world, nodes, stop));
    }
    if stop() {
        return Err(BuildError::stopped());
    }
    model(&tris)
}

fn model(tris: &[[Vec3; 3]]) -> Result<RayModel> {
    let face =
        RayFace { face: None, cast_shadow: true, opaque: true, texture: u32::MAX, uv: [glam::Vec2::ZERO; 3] };
    let corners: Vec<[u32; 3]> = (0..tris.len() as u32).map(|i| [i * 3, i * 3 + 1, i * 3 + 2]).collect();
    RayModel::new(tris.as_flattened(), &corners, vec![face; tris.len()], Opacity::Linear, false)
        .map_err(|e| BuildError::new(e.to_string()))
}

/// The voxel terrain at its finest where a look can pass: no farther from a node than half a reach,
/// for a look goes from node to node.
fn ground(world: &World, nodes: &[AiMapNode], stop: Stop<'_>) -> Vec<[Vec3; 3]> {
    let desc = world.field.desc();
    let side = desc.voxel * gz_voxel::CHUNK as f32;
    let chunk = |v: f32, origin: f32| ((v - origin) / side).floor() as i32;
    let mut near: FxHashSet<(i32, i32)> = FxHashSet::default();
    for n in nodes {
        let (x, z) = (n.pos.x, n.pos.z);
        let half = REACH * 0.5;
        for cz in chunk(z - half, desc.origin[2])..=chunk(z + half, desc.origin[2]) {
            for cx in chunk(x - half, desc.origin[0])..=chunk(x + half, desc.origin[0]) {
                near.insert((cx, cz));
            }
        }
    }
    let chunks: Vec<(u32, i32, i32)> =
        world.cover(0, |_, _, _| false).into_iter().filter(|&(_, x, z)| near.contains(&(x, z))).collect();
    let faces: Vec<Vec<[Vec3; 3]>> = chunks
        .par_iter()
        .map(|&(level, x, z)| if stop() { Vec::new() } else { world.faces(level, x, z) })
        .collect();
    faces.into_iter().flatten().collect()
}

/// The cover of every node, in the nodes' order; a node without links is open, for nobody walks to
/// it. `patch` is the side of a node's cell; `done` hears how many nodes are measured.
pub fn measure(
    nodes: &[AiMapNode],
    patch: f32,
    solid: &RayModel,
    done: &(dyn Fn(usize) + Sync),
    stop: Stop<'_>,
) -> Result<Vec<NodeCover>> {
    let measured = AtomicUsize::new(0);
    let rings: Vec<u8> = nodes
        .par_iter()
        .map(|n| {
            let (x, z) = ((n.pos.x / patch).round() as i32, (n.pos.z / patch).round() as i32);
            let looked = |r: &Ring| (x + r.slant * z).rem_euclid(r.each) == 0;
            RINGS.iter().enumerate().fold(0, |bits, (i, r)| bits | u8::from(looked(r)) << i)
        })
        .collect();
    // a worker's list of the nodes it has met is as long as the map: few blocks, not one a node
    let block = (nodes.len() / (rayon::current_num_threads() * 16)).max(64);
    let open: Vec<Vec<Open>> = (0..nodes.len())
        .into_par_iter()
        .step_by(block)
        .map(|first| {
            let mut look = Look::new(nodes, &rings, solid);
            let last = (first + block).min(nodes.len());
            let mut out = Vec::with_capacity(last - first);
            for id in first..last {
                if stop() {
                    break;
                }
                out.push(look.at(id));
                if out.len() % 64 == 0 {
                    done(measured.fetch_add(64, Ordering::Relaxed) + 64);
                }
            }
            out
        })
        .collect();
    if stop() {
        return Err(BuildError::stopped());
    }
    let open: Vec<Open> = open.into_iter().flatten().collect();
    let packed = |sides: [f32; 4]| sides.map(|v| compress_cover(v, STEPS));
    Ok((0..nodes.len())
        .into_par_iter()
        .map(|id| {
            let o = smoothed(nodes, &open, id);
            NodeCover { high: packed(o.high), low: packed(o.low) }
        })
        .collect())
}

/// A node's covers with its neighbours': twice its own and once each of theirs.
fn smoothed(nodes: &[AiMapNode], open: &[Open], id: usize) -> Open {
    let own = open[id];
    let near: Vec<Open> =
        nodes[id].links.iter().flatten().filter_map(|&l| open.get(l as usize).copied()).collect();
    let mean = |of: fn(&Open) -> &[f32; 4]| {
        std::array::from_fn(|side| {
            let sum: f32 = near.iter().map(|o| of(o)[side]).sum();
            (2.0 * of(&own)[side] + sum) / (2.0 + near.len() as f32)
        })
    };
    Open { high: mean(|o| &o.high), low: mean(|o| &o.low) }
}

/// One worker's look around a node.
struct Look<'a> {
    nodes: &'a [AiMapNode],
    /// Per node: a bit for each of [`RINGS`] it is looked from in.
    rings: &'a [u8],
    solid: &'a RayModel,
    /// Per node: the node it was last met from, plus one.
    met: Vec<u32>,
    open: Vec<u32>,
    scratch: Vec<RayHit>,
    cached: [u32; 2],
}

impl<'a> Look<'a> {
    fn new(nodes: &'a [AiMapNode], rings: &'a [u8], solid: &'a RayModel) -> Self {
        Self {
            nodes,
            rings,
            solid,
            met: vec![0; nodes.len()],
            open: Vec::new(),
            scratch: Vec::new(),
            cached: [NO_TRI; 2],
        }
    }

    fn at(&mut self, id: usize) -> Open {
        let from = self.nodes[id].pos;
        if self.nodes[id].links == [None; 4] {
            return Open { high: [1.0; 4], low: [1.0; 4] };
        }
        let mark = id as u32 + 1;
        let mut total = [0u32; 8];
        let mut seen = [[0u32; 8]; 2];
        self.met[id] = mark;
        self.open.push(id as u32);
        while let Some(at) = self.open.pop() {
            for link in self.nodes[at as usize].links.into_iter().flatten() {
                let Some(met) = self.met.get_mut(link as usize) else { continue };
                if *met == mark {
                    continue;
                }
                *met = mark;
                let way = self.nodes[link as usize].pos - from;
                let far = way.length_squared();
                if far > REACH * REACH {
                    continue;
                }
                self.open.push(link);
                let range = far.sqrt();
                let ring = RINGS.iter().position(|r| range <= r.to).unwrap_or(RINGS.len() - 1);
                if far <= 0.0 || self.rings[link as usize] & (1 << ring) == 0 {
                    continue;
                }
                let nodes = RINGS[ring].each as u32;
                let dir = way / range;
                let s = sector(dir);
                total[s] += nodes;
                for (k, height) in [HIGH, LOW].into_iter().enumerate() {
                    let eye = from + Vec3::Y * height;
                    let free =
                        self.solid.trace(&[], &mut self.scratch, &mut self.cached[k], eye, dir, range, None);
                    seen[k][s] += u32::from(free > 0.0) * nodes;
                }
            }
        }
        let side = |seen: &[u32; 8]| {
            SIDES.map(|sectors| {
                sectors.iter().map(|&s| seen[s] as f32 / total[s].max(1) as f32).sum::<f32>() / 4.0
            })
        };
        Open { high: side(&seen[0]), low: side(&seen[1]) }
    }
}

/// Which eighth of the circle a direction lies in, counted from the right (+x) over forward (+z),
/// left and back.
fn sector(d: Vec3) -> usize {
    if d.x.abs() > d.z.abs() {
        match (d.x < 0.0, d.z > 0.0) {
            (true, true) => 3,
            (true, false) => 4,
            (false, true) => 0,
            (false, false) => 7,
        }
    } else {
        match (d.x < 0.0, d.z > 0.0) {
            (true, true) => 2,
            (true, false) => 5,
            (false, true) => 1,
            (false, false) => 6,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIDE: u32 = 21;

    /// A square of flat nodes a metre apart, its middle at the origin, linked to their neighbours
    /// but for a line at x = 0.5 that is crossed at its two ends alone.
    fn field() -> Vec<AiMapNode> {
        let id = |x: u32, z: u32| x * SIDE + z;
        (0..SIDE * SIDE)
            .map(|i| {
                let (x, z) = (i / SIDE, i % SIDE);
                let middle = (SIDE / 2) as f32;
                let crossed = |x: u32| x + 1 != SIDE / 2 + 1 || z < 2 || z + 2 >= SIDE;
                let mut n = AiMapNode::new(Vec3::new(x as f32 - middle, 0.0, z as f32 - middle), Vec3::Y);
                n.links = [
                    (x > 0 && crossed(x - 1)).then(|| id(x - 1, z)),
                    (z + 1 < SIDE).then(|| id(x, z + 1)),
                    (x + 1 < SIDE && crossed(x)).then(|| id(x + 1, z)),
                    (z > 0).then(|| id(x, z - 1)),
                ];
                n
            })
            .collect()
    }

    fn node(x: i32, z: i32) -> usize {
        let middle = SIDE as i32 / 2;
        ((x + middle) * SIDE as i32 + z + middle) as usize
    }

    /// A wall along z at `x`, from the ground to `top`.
    fn wall(x: f32, top: f32) -> Vec<[Vec3; 3]> {
        let p = |y: f32, z: f32| Vec3::new(x, y, z);
        vec![[p(-1.0, -40.0), p(top, -40.0), p(top, 40.0)], [p(-1.0, -40.0), p(top, 40.0), p(-1.0, 40.0)]]
    }

    fn covers(nodes: &[AiMapNode], tris: &[[Vec3; 3]]) -> Vec<NodeCover> {
        measure(nodes, 1.0, &model(tris).unwrap(), &|_| (), crate::NEVER).unwrap()
    }

    #[test]
    fn a_wall_covers_its_side_and_open_ground_none() {
        let nodes = field();
        let open = covers(&nodes, &[]);
        assert_eq!(open[node(0, 0)], NodeCover::OPEN);
        // the edge of the map is a side nobody can stand on
        assert_eq!(open[node(-10, 0)].high[2], 15);
        assert!(open[node(-10, 0)].high[0] < 6, "{:?}", open[node(-10, 0)]);

        // left of the wall it covers the right side, right of it the left one, at both heights
        let walled = covers(&nodes, &wall(0.5, 3.0));
        let (left, right) = (walled[node(0, 0)], walled[node(1, 0)]);
        assert!(left.high[2] <= 2 && left.low[2] <= 2, "{left:?}");
        assert!(right.high[0] <= 2 && right.low[0] <= 2, "{right:?}");
        assert_eq!((left.high[0], right.high[2]), (15, 15));

        // a node nobody walks to
        let mut alone = nodes.clone();
        alone.push(AiMapNode::new(Vec3::new(0.0, 5.0, 0.0), Vec3::Y));
        assert_eq!(covers(&alone, &wall(0.5, 9.0)).last(), Some(&NodeCover::OPEN));

        // a wall of a metre hides one who crouches and not one who stands
        let low = covers(&nodes, &wall(0.5, 1.0))[node(0, 0)];
        assert_eq!(low.high, [15; 4]);
        assert!(low.low[2] <= 2, "{low:?}");
    }

    #[test]
    fn the_same_covers_on_one_thread_and_on_eight() {
        let nodes = field();
        let tris = [wall(0.5, 1.0), wall(4.2, 3.0), wall(-6.7, 0.8)].concat();
        let on = |threads: usize| {
            let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build().unwrap();
            pool.install(|| covers(&nodes, &tris))
        };
        let one = on(1);
        assert_eq!(one.len(), nodes.len());
        assert_eq!(one, on(8));
    }

    #[test]
    fn a_stop_ends_the_measure() {
        let nodes = field();
        let solid = model(&[]).unwrap();
        assert!(measure(&nodes, 1.0, &solid, &|_| (), &|| true).unwrap_err().is_stopped());
    }
}
