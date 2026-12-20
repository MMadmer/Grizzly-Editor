//! What the chunks of a voxel terrain are coloured by: the textures of its materials as one array,
//! and the maps of its topmost surface - the material and the slope of every column, with mips
//! whose texel is the most frequent material and the mean slope of the ones under it.

use std::sync::Arc;

use gz_fmt_tex::{DdsEncoding, Image, MipFilter, encode_dds, mip_chain, resize};

use crate::assets::{AssetGpu, AssetLoader, AssetRef};
use crate::material::texture_key;
use crate::texture::TextureData;
use crate::{Color, Result, invalid};

/// The mips of the maps: a texel of the last covers 64 columns, the grid a [`VoxelPatch`] lies on.
pub const VOXEL_MAP_MIPS: u32 = 7;
/// The columns of a patch's grid.
pub const VOXEL_PATCH: u32 = 1 << (VOXEL_MAP_MIPS - 1);
/// The most materials a terrain has.
pub const VOXEL_LOOKS: usize = 32;

/// How a material of the ground is laid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VoxelLook {
    /// Metres a repeat of its texture covers.
    pub tile: f32,
    /// The index of the material its steep slopes show.
    pub steep: u32,
}

/// A rectangle of the maps, on the grid of [`VOXEL_PATCH`] columns, every mip of it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VoxelPatch {
    pub x: u32,
    pub z: u32,
    pub w: u32,
    pub d: u32,
    /// Per mip the materials, row by row along x.
    pub ids: Vec<Vec<u8>>,
    /// Per mip the surface's rise along x and z, metres a metre, as half floats.
    pub slopes: Vec<Vec<[u16; 2]>>,
}

impl VoxelPatch {
    /// The patch of `w` by `d` columns from (`x`, `z`), all multiples of [`VOXEL_PATCH`].
    /// `heights` (in parts of `unit` metres) and `ids` hold a column more on every side: `w + 2`
    /// by `d + 2`. `voxel` is the metres between two columns.
    #[must_use]
    pub fn new(at: [u32; 2], size: [u32; 2], heights: &[u16], ids: &[u8], unit: f32, voxel: f32) -> Self {
        let [w, d] = size;
        let row = (w + 2) as usize;
        let h = |x: usize, z: usize| f32::from(heights.get(z * row + x).copied().unwrap_or(0));
        let k = unit / (2.0 * voxel);
        let mut slope = Vec::with_capacity((w * d) as usize);
        let mut id = Vec::with_capacity((w * d) as usize);
        for z in 1..=d as usize {
            id.extend_from_slice(ids.get(z * row + 1..z * row + 1 + w as usize).unwrap_or(&[]));
            for x in 1..=w as usize {
                slope.push([(h(x + 1, z) - h(x - 1, z)) * k, (h(x, z + 1) - h(x, z - 1)) * k]);
            }
        }
        id.resize((w * d) as usize, 0);
        let mut out = Self { x: at[0], z: at[1], w, d, ids: vec![id], slopes: vec![halves(&slope)] };
        for mip in 1..VOXEL_MAP_MIPS {
            let uw = (w >> (mip - 1)) as usize;
            let (mw, md) = ((w >> mip) as usize, (d >> mip) as usize);
            let up = out.ids.last().map_or(&[][..], Vec::as_slice);
            let mut ids = Vec::with_capacity(mw * md);
            let mut next = Vec::with_capacity(mw * md);
            for z in 0..md {
                for x in 0..mw {
                    let four = [0, 1, uw, uw + 1].map(|o| z * 2 * uw + x * 2 + o);
                    ids.push(most_frequent(four.map(|i| up.get(i).copied().unwrap_or(0))));
                    let sum = four
                        .iter()
                        .filter_map(|&i| slope.get(i))
                        .fold([0.0f32; 2], |s, v: &[f32; 2]| [s[0] + v[0], s[1] + v[1]]);
                    next.push(sum.map(|v| v * 0.25));
                }
            }
            slope = next;
            out.ids.push(ids);
            out.slopes.push(halves(&slope));
        }
        out
    }
}

fn halves(v: &[[f32; 2]]) -> Vec<[u16; 2]> {
    v.iter().map(|s| s.map(|f| half::f16::from_f32(f).to_bits())).collect()
}

/// The value that is there most; of two that are there twice, the first.
fn most_frequent(v: [u8; 4]) -> u8 {
    let count = |a: u8| v.iter().filter(|b| **b == a).count();
    let mut best = v[0];
    for a in v {
        if count(a) > count(best) {
            best = a;
        }
    }
    best
}

/// The widest layer of a palette: a repeat of a ground's texture covers a few metres.
const PALETTE_SIDE: u32 = 1024;

/// The textures `names` as layers of one size, each with every mip, in blocks where the device
/// samples them.
pub(crate) fn palette(names: &[String], loader: Option<&dyn AssetLoader>, bc: bool) -> TextureData {
    use rayon::prelude::*;
    let pictures: Vec<Image> = names
        .par_iter()
        .map(|name| {
            let bytes = loader.and_then(|l| l.load(AssetRef::Texture(&texture_key(name))).ok());
            bytes.and_then(|b| picture(&b.bytes, b.ext.as_deref())).unwrap_or_else(missing)
        })
        .collect();
    let side = pictures.iter().map(|p| p.width.min(p.height)).max().unwrap_or(4);
    let side = (1u32 << side.max(4).ilog2()).min(PALETTE_SIDE);
    let layers: Vec<TextureData> = pictures
        .into_par_iter()
        .map(|p| layer(&p, side, bc).or_else(|_| layer(&missing(), side, bc)))
        .filter_map(Result::ok)
        .collect();
    let format = layers.first().map_or(crate::TexelFormat::Rgba8, |l| l.format);
    TextureData {
        width: side,
        height: side,
        format,
        layers: layers.len() as u32,
        levels: layers.into_iter().flat_map(|l| l.levels).collect(),
    }
}

/// A texture's picture, no larger than a layer needs it.
fn picture(bytes: &[u8], ext: Option<&str>) -> Option<Image> {
    let mut t = TextureData::decode(bytes, ext, false).ok()?;
    let fits = (0..t.mips()).rev().find(|&m| {
        let (w, h) = t.level_size(m);
        w.min(h) >= PALETTE_SIDE
    });
    let mip = fits.unwrap_or(0);
    let (width, height) = t.level_size(mip);
    Some(Image { width, height, rgba: std::mem::take(t.levels.get_mut(mip as usize)?) })
}

fn missing() -> Image {
    let mut t = TextureData::checker(64, 8, Color::rgb(200, 200, 200), Color::rgb(140, 140, 140));
    Image { width: t.width, height: t.height, rgba: t.levels.swap_remove(0) }
}

fn layer(p: &Image, side: u32, bc: bool) -> Result<TextureData> {
    let top =
        if (p.width, p.height) == (side, side) { p.clone() } else { resize(p, side, side, MipFilter::Box)? };
    let mut levels = vec![top];
    levels.extend(mip_chain(&levels[0], MipFilter::Box)?);
    if bc {
        return TextureData::decode(&encode_dds(&levels, DdsEncoding::Dxt1)?, Some("dds"), true);
    }
    Ok(TextureData {
        width: side,
        height: side,
        format: crate::TexelFormat::Rgba8,
        layers: 1,
        levels: levels.into_iter().map(|l| l.rgba).collect(),
    })
}

/// A terrain's place and materials.
#[derive(Clone, Debug)]
pub struct VoxelSurface {
    /// The corner of its first column, x and z.
    pub corner: [f32; 2],
    /// Metres between two columns.
    pub voxel: f32,
    /// The columns along x and z, multiples of 32.
    pub columns: [u32; 2],
    pub looks: Vec<VoxelLook>,
    /// The materials' textures: a layer each, with every mip.
    pub textures: Arc<TextureData>,
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Block {
    place: [f32; 4],
    size: [f32; 4],
    materials: [[f32; 4]; VOXEL_LOOKS],
}

/// The device's side of a [`VoxelSurface`].
pub(crate) struct VoxelGpu {
    columns: [u32; 2],
    textures: Arc<TextureData>,
    array: wgpu::Texture,
    ids: wgpu::Texture,
    slopes: wgpu::Texture,
    pub bind: Arc<wgpu::BindGroup>,
}

pub(crate) fn layout_entries() -> [(u32, wgpu::BindingType); 6] {
    let texture = |sample_type, view_dimension| wgpu::BindingType::Texture {
        sample_type,
        view_dimension,
        multisampled: false,
    };
    let float = wgpu::TextureSampleType::Float { filterable: true };
    let sampler = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
    let uniform = wgpu::BindingType::Buffer {
        ty: wgpu::BufferBindingType::Uniform,
        has_dynamic_offset: false,
        min_binding_size: None,
    };
    [
        (0, uniform),
        (1, texture(float, wgpu::TextureViewDimension::D2Array)),
        (2, sampler),
        (3, texture(wgpu::TextureSampleType::Uint, wgpu::TextureViewDimension::D2)),
        (4, texture(float, wgpu::TextureViewDimension::D2)),
        (5, sampler),
    ]
}

impl VoxelGpu {
    /// The surface on the device; what `was` holds of it already is kept - its textures, and its
    /// maps while the columns stay.
    pub fn new(gpu: &AssetGpu, s: &VoxelSurface, was: Option<&Self>) -> Result<Self> {
        use wgpu::util::DeviceExt;
        if s.looks.is_empty() || s.looks.len() > VOXEL_LOOKS || s.textures.layers as usize != s.looks.len() {
            return Err(invalid("a voxel terrain's materials and textures do not match"));
        }
        let [w, d] = s.columns;
        if w == 0 || d == 0 || w.max(d) > gpu.max_side {
            return Err(invalid(format!(
                "a voxel terrain of {w} x {d} columns is larger than the graphics device takes"
            )));
        }
        let array = match was.filter(|o| Arc::ptr_eq(&o.textures, &s.textures)) {
            Some(o) => o.array.clone(),
            None => crate::assets::upload_array(gpu, &s.textures, "gz-render voxel materials")?,
        };
        // a side of 32 columns has fewer mips than a patch carries
        let mips = VOXEL_MAP_MIPS.min(w.min(d).ilog2() + 1);
        let map = |format, label| {
            gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width: w, height: d, depth_or_array_layers: 1 },
                mip_level_count: mips,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            })
        };
        let (ids, slopes) = match was.filter(|o| o.columns == s.columns) {
            Some(o) => (o.ids.clone(), o.slopes.clone()),
            None => (
                map(wgpu::TextureFormat::R8Uint, "gz-render voxel materials map"),
                map(wgpu::TextureFormat::Rg16Float, "gz-render voxel slopes"),
            ),
        };
        let mut block = Block {
            place: [s.corner[0], s.corner[1], 1.0 / s.voxel, (mips - 1) as f32],
            size: [w as f32, d as f32, (s.textures.mips().max(1) - 1) as f32, 0.0],
            materials: [[0.0; 4]; VOXEL_LOOKS],
        };
        for (to, look) in block.materials.iter_mut().zip(&s.looks) {
            *to = [1.0 / look.tile.max(0.05), look.steep as f32, 0.0, 0.0];
        }
        let ubo = gpu.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("gz-render voxel terrain"),
            contents: bytemuck::bytes_of(&block),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let view = |t: &wgpu::Texture, dimension| {
            t.create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(dimension),
                ..wgpu::TextureViewDescriptor::default()
            })
        };
        let layers = view(&array, wgpu::TextureViewDimension::D2Array);
        let ids_view = view(&ids, wgpu::TextureViewDimension::D2);
        let slopes_view = view(&slopes, wgpu::TextureViewDimension::D2);
        let bind = Arc::new(gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("gz-render voxel terrain"),
            layout: &gpu.voxel_layout,
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: ubo.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&layers) },
                wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&gpu.sampler) },
                wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&ids_view) },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&slopes_view),
                },
                wgpu::BindGroupEntry { binding: 5, resource: wgpu::BindingResource::Sampler(&gpu.clamp) },
            ],
        }));
        Ok(Self { columns: s.columns, textures: s.textures.clone(), array, ids, slopes, bind })
    }

    /// Puts a patch into the maps.
    pub fn write(&self, gpu: &AssetGpu, p: &VoxelPatch) {
        #[cfg(windows)]
        let _drawing = gz_win::drawing_priority();
        let [w, d] = self.columns;
        for mip in 0..self.ids.mip_level_count() {
            let (x, z) = (p.x >> mip, p.z >> mip);
            let (row, rows) = (p.w >> mip, p.d >> mip);
            // a patch may reach past a side that is no multiple of its grid
            let extent = wgpu::Extent3d {
                width: row.min((w >> mip).saturating_sub(x)),
                height: rows.min((d >> mip).saturating_sub(z)),
                depth_or_array_layers: 1,
            };
            if extent.width == 0 || extent.height == 0 {
                continue;
            }
            let put = |t: &wgpu::Texture, bytes: &[u8], texel: u32| {
                gpu.queue.write_texture(
                    wgpu::TexelCopyTextureInfo {
                        texture: t,
                        mip_level: mip,
                        origin: wgpu::Origin3d { x, y: z, z: 0 },
                        aspect: wgpu::TextureAspect::All,
                    },
                    bytes,
                    wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(row * texel),
                        rows_per_image: Some(rows),
                    },
                    extent,
                );
            };
            if let Some(ids) = p.ids.get(mip as usize) {
                put(&self.ids, ids, 1);
            }
            if let Some(slopes) = p.slopes.get(mip as usize) {
                put(&self.slopes, bytemuck::cast_slice(slopes), 4);
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::time::Duration;

    use glam::{Mat4, Vec3};

    use super::*;
    use crate::testing::{TEST_DEVICE_LIMIT, test_device};
    use crate::{
        Camera, Color, DrawList, EditorMaterial, Instance, MaterialDesc, MeshData, MeshVertex, Renderer,
        SubMesh, TexelFormat, View, build_packet,
    };

    /// A plane that rises half a metre a metre along x, its second half of another material.
    fn patch() -> VoxelPatch {
        let (w, d) = (64usize, 64usize);
        let heights: Vec<u16> = (0..(w + 2) * (d + 2)).map(|i| ((i % (w + 2)) * 64) as u16).collect();
        let ids: Vec<u8> = (0..(w + 2) * (d + 2)).map(|i| u8::from(i % (w + 2) > w / 2)).collect();
        VoxelPatch::new([0, 0], [64, 64], &heights, &ids, 1.0 / 128.0, 1.0)
    }

    #[test]
    fn a_patch_holds_the_slope_and_the_most_frequent_material_of_every_mip() {
        let p = patch();
        assert_eq!((p.ids.len(), p.slopes.len()), (7, 7));
        for (mip, (ids, slopes)) in p.ids.iter().zip(&p.slopes).enumerate() {
            let side = 64usize >> mip;
            assert_eq!((ids.len(), slopes.len()), (side * side, side * side));
            let s = slopes[side / 2].map(|v| half::f16::from_bits(v).to_f32());
            assert!((s[0] - 0.5).abs() < 1e-3 && s[1].abs() < 1e-3, "{mip}: {s:?}");
            if side > 1 {
                assert_eq!((ids[0], ids[side - 1]), (0, 1));
            }
        }
    }

    #[test]
    fn the_ground_wears_the_material_of_each_place() {
        let Some((device, queue)) = test_device(TEST_DEVICE_LIMIT) else { return };
        let rt =
            gz_task::Runtime::start(gz_task::ExecOptions { async_threads: 1, cpu_threads: 2, io_threads: 1 })
                .unwrap();
        let renderer = Renderer::new(device, queue, gz_task::Gate::default(), rt.exec()).unwrap();
        let assets = renderer.assets().clone();
        // a flat square of 64 m: the left half red, the right half green
        let at = |x: f32, z: f32, corner: u8| MeshVertex {
            position: [x, 0.0, z],
            normal: [0.0, 1.0, 0.0],
            uv: [x, 0.0],
            uv2: [z, 1.0],
            color: [255, 255, 255, corner],
            bones: [127, 127, 255, 0],
            weights: [0; 4],
        };
        let quad = [(0.0, 0.0), (0.0, 64.0), (64.0, 64.0), (0.0, 0.0), (64.0, 64.0), (64.0, 0.0)];
        let vertices = quad.iter().enumerate().map(|(i, (x, z))| at(*x, *z, (i % 3) as u8)).collect();
        let part = SubMesh { indices: 0..6, material: MaterialDesc::new(EditorMaterial::Voxel) };
        let mesh = assets.add_mesh("ground", MeshData::new(vertices, (0..6).collect(), vec![part]).unwrap());
        let layer = |c: [u8; 4]| [c.repeat(4), c.to_vec()];
        let textures = TextureData {
            width: 2,
            height: 2,
            format: TexelFormat::Rgba8,
            layers: 2,
            levels: [layer([200, 0, 0, 255]), layer([0, 200, 0, 255])].concat(),
        };
        let surface = VoxelSurface {
            corner: [0.0, 0.0],
            voxel: 1.0,
            columns: [64, 64],
            looks: vec![VoxelLook { tile: 2.0, steep: 0 }, VoxelLook { tile: 2.0, steep: 1 }],
            textures: Arc::new(textures),
        };
        assets.set_voxels(Some(&surface), &[patch()]).unwrap();
        let mut list = DrawList::new();
        let mut ground = Instance::new(mesh, Mat4::IDENTITY);
        ground.morph = [1.0e6, 1.0, 0.0];
        list.push(ground);
        let eye = Vec3::new(32.0, 40.0, 32.1);
        let view = View::new(Camera::look_at(eye, Vec3::new(32.0, 0.0, 32.0)), [64, 64]);
        assert!(assets.prepare(&list, Duration::from_secs(5)));
        let picture = renderer.render_offscreen(&build_packet(&list, &view, &assets), view.size).unwrap();
        let at = |x: usize| {
            let i = (32 * 64 + x) * 4;
            Color::rgb(picture.rgba[i], picture.rgba[i + 1], picture.rgba[i + 2]).0
        };
        let (a, b) = (at(12), at(52));
        let red = |c: [u8; 4]| c[0] > c[1].saturating_add(40);
        let green = |c: [u8; 4]| c[1] > c[0].saturating_add(40);
        assert!((red(a) && green(b)) || (green(a) && red(b)), "{a:?} {b:?}");
    }
}
