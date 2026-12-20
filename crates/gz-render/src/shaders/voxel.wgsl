// The ground of a voxel terrain. Appended to common.wgsl and mesh.wgsl. The look is the game's:
// what a pixel is made of and how it leans come from the maps of the topmost surface, a texel a
// column, whatever the chunk's level; below that surface - a cave, an overhang - from the
// triangle's corners. A slope shows its own material, a steep face is mapped from its side.

struct Voxels {
    // the corner (x, z), columns a metre, the last mip of the maps
    place: vec4<f32>,
    // the columns along x and z, the last mip of the textures
    size: vec4<f32>,
    // repeats a metre, the material of a slope
    materials: array<vec4<f32>, 32>,
};

@group(1) @binding(0) var<uniform> vx: Voxels;
@group(1) @binding(1) var vx_tex: texture_2d_array<f32>;
@group(1) @binding(2) var vx_samp: sampler;
@group(1) @binding(3) var vx_ids: texture_2d<u32>;
@group(1) @binding(4) var vx_slopes: texture_2d<f32>;
@group(1) @binding(5) var vx_clamp: sampler;

const NO_MATERIAL: u32 = 255u;

struct VoxelIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    // the place on the next level's surface; the open share of the sky
    @location(2) morph_xy: vec2<f32>,
    @location(3) morph_z_sky: vec2<f32>,
    // the materials of the triangle's corners, and which corner this is
    @location(4) materials: vec4<f32>,
    // the normal there, octahedral from 127; the open share of the sky there
    @location(5) morph_n: vec4<u32>,
};

struct VoxelOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) corners: vec2<f32>,
    @location(3) sky: f32,
    @location(4) @interpolate(flat) inst: u32,
    @location(5) @interpolate(flat) materials: vec3<u32>,
};

fn octahedral(e: vec2<f32>) -> vec3<f32> {
    let n = vec3<f32>(e.x, 1.0 - abs(e.x) - abs(e.y), e.y);
    if (n.y < 0.0) {
        let s = select(vec2<f32>(-1.0), vec2<f32>(1.0), n.xz >= vec2<f32>(0.0));
        let t = (vec2<f32>(1.0) - abs(n.zx)) * s;
        return normalize(vec3<f32>(t.x, n.y, t.y));
    }
    return normalize(n);
}

// A vertex slides onto the next level's surface as its distance nears the level's end, so chunks of
// two levels meet without a seam.
@vertex
fn vs_voxel(v: VoxelIn, @builtin(instance_index) ii: u32) -> VoxelOut {
    let inst = instances[ii];
    let at = (inst.model * vec4<f32>(v.position, 1.0)).xyz;
    let next = (inst.model * vec4<f32>(v.morph_xy, v.morph_z_sky.x, 1.0)).xyz;
    let d = at.xz - frame.camera_pos.xz;
    let k = clamp((sqrt(dot(d, d) + inst.n2.w) - inst.n0.w) * inst.n1.w, 0.0, 1.0);
    let n = octahedral((vec2<f32>(v.morph_n.xy) - vec2<f32>(127.0)) / 127.0);
    let corner = u32(v.materials.w * 255.0 + 0.5);
    var out: VoxelOut;
    out.world = mix(at, next, k);
    out.clip = frame.view_proj * vec4<f32>(out.world, 1.0);
    out.normal = mix(v.normal, n, k);
    out.corners = vec2<f32>(select(0.0, 1.0, corner == 1u), select(0.0, 1.0, corner == 2u));
    out.sky = mix(v.morph_z_sky.y, f32(v.morph_n.z) / 255.0, k);
    out.inst = ii;
    out.materials = vec3<u32>(v.materials.xyz * 255.0 + vec3<f32>(0.5));
    return out;
}

fn voxel_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = p - i;
    let u = f * f * (vec2<f32>(3.0) - 2.0 * f);
    let k = vec2<f32>(12.9898, 78.233);
    let h = fract(sin(vec4<f32>(
        dot(i, k),
        dot(i + vec2<f32>(1.0, 0.0), k),
        dot(i + vec2<f32>(0.0, 1.0), k),
        dot(i + vec2<f32>(1.0), k)
    )) * 43758.5453);
    return mix(mix(h.x, h.y, u.x), mix(h.z, h.w, u.x), u.y);
}

// One material mapped from one side. A repeat's own light and dark sides are the grid the eye
// finds: the texture over its sixteenth, times its mean.
fn voxel_read(id: u32, uv: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>) -> vec3<f32> {
    let c = textureSampleGrad(vx_tex, vx_samp, uv, id, gx, gy).rgb;
    let part = textureSampleLevel(vx_tex, vx_samp, uv, id, max(vx.size.z - 2.0, 0.0)).rgb;
    let mean = textureSampleLevel(vx_tex, vx_samp, uv, id, vx.size.z).rgb;
    return c * clamp(mean / max(part, vec3<f32>(0.01)), vec3<f32>(0.5), vec3<f32>(2.0));
}

// A material's repeat grows with the distance, 3.7 times a step and turned at every one.
fn voxel_turn(level: f32) -> mat2x2<f32> {
    let k = pow(3.7, -level);
    let s = sin(level * 0.65) * k;
    let c = cos(level * 0.65) * k;
    return mat2x2<f32>(vec2<f32>(c, s), vec2<f32>(-s, c));
}

struct VoxelSides {
    side: vec3<f32>,
    p: vec3<f32>,
    px: vec3<f32>,
    py: vec3<f32>,
};

fn voxel_sides(id: u32, s: VoxelSides, turn: mat2x2<f32>) -> vec3<f32> {
    let m = vx.materials[id].x;
    var c = vec3<f32>(0.0);
    var total = 0.0;
    if (s.side.y > 0.02) {
        c += s.side.y * voxel_read(id, turn * (s.p.xz * m), turn * (s.px.xz * m), turn * (s.py.xz * m));
        total += s.side.y;
    }
    if (s.side.x > 0.02) {
        c += s.side.x * voxel_read(id, turn * (s.p.zy * m), turn * (s.px.zy * m), turn * (s.py.zy * m));
        total += s.side.x;
    }
    if (s.side.z > 0.02) {
        c += s.side.z * voxel_read(id, turn * (s.p.xy * m), turn * (s.px.xy * m), turn * (s.py.xy * m));
        total += s.side.z;
    }
    return c / max(total, 0.02);
}

@fragment
fn fs_voxel(in: VoxelOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let dist = distance(in.world, frame.camera_pos.xyz);
    let tc = (in.world.xz - vx.place.xy) * vx.place.z;
    let tx = dpdx(tc);
    let ty = dpdy(tc);
    var s: VoxelSides;
    s.p = in.world;
    s.px = dpdx(in.world);
    s.py = dpdy(in.world);

    let corner = vec3<f32>(1.0 - in.corners.x - in.corners.y, in.corners);
    let below = dot(corner, select(vec3<f32>(0.0), vec3<f32>(1.0), in.materials != vec3<u32>(NO_MATERIAL)));
    var n = safe_normalize(in.normal);
    if (below < 0.999) {
        let uv = (tc + vec2<f32>(0.5)) / vx.size.xy;
        let slope = textureSampleGrad(vx_slopes, vx_clamp, uv, tx / vx.size.xy, ty / vx.size.xy).rg;
        n = safe_normalize(mix(safe_normalize(vec3<f32>(-slope.x, 1.0, -slope.y)), n, below));
    }

    // the materials under the pixel, with their shares
    var ids = array<u32, 7>(0u, 0u, 0u, 0u, 0u, 0u, 0u);
    var w = array<f32, 7>(0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
    if (below < 0.999) {
        let lod = clamp(0.5 * log2(max(max(dot(tx, tx), dot(ty, ty)), 1e-8)), 0.0, vx.place.w);
        let mip = i32(lod + 0.5);
        // a border is no row of texels: the place is pushed about by up to a half of one
        let push = (vec2<f32>(voxel_noise(tc * 0.83), voxel_noise(tc.yx * 0.83 + vec2<f32>(37.0))) - vec2<f32>(0.5))
            * 1.3 * clamp(1.5 - lod, 0.0, 1.0);
        let at = (tc + push + vec2<f32>(0.5)) / f32(1u << u32(mip)) - vec2<f32>(0.5);
        let t0 = vec2<i32>(floor(at));
        let last = max(vec2<i32>(textureDimensions(vx_ids, mip)), vec2<i32>(1)) - vec2<i32>(1);
        let f = at - vec2<f32>(t0);
        let a = clamp(t0, vec2<i32>(0), last);
        let b = clamp(t0 + vec2<i32>(1), vec2<i32>(0), last);
        let share = 1.0 - below;
        ids[0] = textureLoad(vx_ids, a, mip).r;
        ids[1] = textureLoad(vx_ids, vec2<i32>(b.x, a.y), mip).r;
        ids[2] = textureLoad(vx_ids, vec2<i32>(a.x, b.y), mip).r;
        ids[3] = textureLoad(vx_ids, b, mip).r;
        w[0] = share * (1.0 - f.x) * (1.0 - f.y);
        w[1] = share * f.x * (1.0 - f.y);
        w[2] = share * (1.0 - f.x) * f.y;
        w[3] = share * f.x * f.y;
    }
    if (in.materials.x != NO_MATERIAL) {
        ids[4] = in.materials.x;
        w[4] = corner.x;
    }
    if (in.materials.y != NO_MATERIAL) {
        ids[5] = in.materials.y;
        w[5] = corner.y;
    }
    if (in.materials.z != NO_MATERIAL) {
        ids[6] = in.materials.z;
        w[6] = corner.z;
    }
    // one material once
    for (var i = 1u; i < 7u; i++) {
        for (var j = 0u; j < i; j++) {
            if (ids[j] == ids[i]) {
                w[j] += w[i];
                w[i] = 0.0;
                break;
            }
        }
    }

    s.side = max(abs(n) - vec3<f32>(0.5), vec3<f32>(1e-3));
    s.side = s.side * s.side * s.side;
    s.side = s.side / (s.side.x + s.side.y + s.side.z);
    let steepness = smoothstep(0.37, 0.53, 1.0 - abs(n.y));
    let far_step = max(log2(max(dist, 0.01) / 18.0) * 0.5, 0.0);
    let over = smoothstep(0.66, 1.0, fract(far_step));
    let near_turn = voxel_turn(floor(far_step));
    let far_turn = voxel_turn(floor(far_step) + 1.0);

    var c = vec3<f32>(0.0);
    var total = 0.0;
    for (var i = 0u; i < 7u; i++) {
        let id = min(ids[i], 31u);
        let steep = min(u32(vx.materials[id].y + 0.5), 31u);
        for (var side = 0u; side < 2u; side++) {
            if (side == 1u && steep == id) {
                break;
            }
            var share = w[i];
            if (steep != id) {
                share *= select(1.0 - steepness, steepness, side == 1u);
            }
            if (share < 0.02) {
                continue;
            }
            let of_ = select(id, steep, side == 1u);
            var layer = voxel_sides(of_, s, near_turn);
            if (over > 0.01) {
                layer = mix(layer, voxel_sides(of_, s, far_turn), over);
            }
            // materials meet by their relief: the light grains of one over the hollows of the other
            let relief = share * (0.35 + dot(layer, vec3<f32>(0.299, 0.587, 0.114)));
            c += layer * relief;
            total += relief;
        }
    }
    c = c / max(total, 1e-4) * instances[in.inst].color.rgb;
    if (frame.mode.x != MODE_UNLIT && frame.mode.x != MODE_WIRE) {
        c *= shade(in.world, n, front) * mix(0.3, 1.0, in.sky);
    }
    return vec4<f32>(fogged(c, in.world), 1.0);
}

@fragment
fn fs_voxel_id(in: VoxelOut) -> @location(0) u32 {
    return id_of(in.inst);
}

@fragment
fn fs_voxel_wire(in: VoxelOut) -> @location(0) vec4<f32> {
    return wire_of(in.inst);
}
