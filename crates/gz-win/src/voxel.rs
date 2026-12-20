//! The game's voxel terrain library (`xrVoxel.dll`, the game's `docs/dead-air/VOXEL_TERRAIN.md`)
//! in this process: the one implementation of a voxel terrain, so a field, its edits, its meshes
//! and its file are the game's own, to the bit.
//!
//! [`VoxelLib::load`] loads the library of a game and checks it speaks this interface; everything
//! made with it holds it, and the file is let go of with the last of them. A [`VoxelField`] never
//! changes: an edit answers another one that shares what it left alone, so a clone costs a count
//! and a field may be read from any number of threads. [`VoxelCollider`] answers rays and boxes,
//! [`VoxelStream`] says which chunks a camera needs.
//!
//! Units are metres in the world, voxels inside. The library keeps no pointer it is handed, and
//! what it lends is copied before the call returns.

use std::ffi::{CStr, CString, c_char, c_void};
use std::fmt;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use windows::Win32::Foundation::{FreeLibrary, HMODULE};
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows::core::{PCSTR, PCWSTR};

/// The interface this module is written for (`VOX_ABI`). A library that answers it or more serves:
/// the interface only grows.
pub const VOXEL_ABI: u32 = 1;
/// Cells along a chunk's side, at every level of detail.
pub const VOXEL_CHUNK: u32 = 32;
/// The parts of a voxel: heights and mesh positions.
pub const VOXEL_UNIT: u32 = 128;
/// The voxels a field may hold vertically.
pub const VOXEL_HEIGHT: u32 = 512;
pub const VOXEL_MATERIALS: usize = 32;
pub const VOXEL_LEVELS: usize = 7;
/// "No material": an operation keeps what is there, a mesh asks the map of the surface.
pub const VOXEL_NO_MATERIAL: u32 = 255;
/// The points of a path.
pub const VOXEL_PATH: usize = 4096;

/// Why a library of a game does not serve.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VoxelLibError {
    /// It is there and does not load: what the system said.
    Load(String),
    /// It is no library of voxel terrains.
    Foreign(&'static str),
    /// It speaks an older interface.
    Abi(u32),
}

impl fmt::Display for VoxelLibError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Load(why) => write!(f, "the game's xrVoxel.dll does not load: {why}"),
            Self::Foreign(name) => write!(f, "the game's xrVoxel.dll has no {name}"),
            Self::Abi(n) => write!(
                f,
                "the game's xrVoxel.dll speaks interface {n}, this editor needs {VOXEL_ABI}: update the game"
            ),
        }
    }
}

/// The grid of a field (`vox_desc`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct VoxelDesc {
    /// The lowest x, y and z.
    pub origin: [f32; 3],
    /// Metres: 0.25, 0.5 or 1.
    pub voxel: f32,
    /// Columns along x and z, multiples of [`VOXEL_CHUNK`].
    pub size: [u32; 2],
    /// Voxels along y, [`VOXEL_HEIGHT`] at most.
    pub height: u32,
}

/// What matter is made of.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VoxelMaterial {
    pub name: String,
    /// The texture's name without its extension.
    pub texture: String,
    pub game_material: String,
    /// Metres one repeat of the texture covers.
    pub tile: f32,
    /// The material below the surface layer, its own index for none.
    pub under: u32,
    /// The material a slope shows, its own index for none.
    pub steep: u32,
    /// Grass may grow on it.
    pub grass: bool,
    /// No edit of the running game removes it.
    pub fixed: bool,
}

const MATERIAL_GRASS: u32 = 1;
const MATERIAL_FIXED: u32 = 2;

/// A box of the world; empty while `lo[0] > hi[0]`.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VoxelBox {
    pub lo: [f32; 3],
    pub hi: [f32; 3],
}

impl Default for VoxelBox {
    fn default() -> Self {
        Self { lo: [f32::MAX; 3], hi: [f32::MIN; 3] }
    }
}

impl VoxelBox {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.lo[0] > self.hi[0]
    }

    /// The box that holds both.
    #[must_use]
    pub fn union(self, other: Self) -> Self {
        if self.is_empty() {
            return other;
        }
        if other.is_empty() {
            return self;
        }
        Self {
            lo: std::array::from_fn(|i| self.lo[i].min(other.lo[i])),
            hi: std::array::from_fn(|i| self.hi[i].max(other.hi[i])),
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VoxelStats {
    pub bytes: u64,
    pub tiles: u32,
    pub shared_tiles: u32,
    pub bricks: u32,
    pub edited_tiles: u32,
}

/// What an operation does (`vox_op_kind`).
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum VoxelOpKind {
    /// The surface by `value` metres.
    Raise = 0,
    /// The surface to the height `value`, by `strength`.
    Level = 1,
    Smooth = 2,
    /// `value` metres of fractal noise of the wavelength `wave`.
    Noise = 3,
    /// The surface to the heights of a path, `size[0]` metres to each side.
    Ramp = 4,
    /// The surface's material, by `strength`; over a rectangle with `grid`, by its shares of 0..1.
    Paint = 5,
    /// The heights of `grid` over the rectangle.
    Imprint = 6,
    /// Takes matter out of a body.
    Dig = 16,
    Fill = 17,
    /// The material of the matter in a body.
    Coat = 18,
    /// The density in a body, blurred by `strength`.
    Soften = 19,
}

/// Where an operation works.
#[derive(Clone, Debug, PartialEq)]
pub enum VoxelShape {
    /// A circle or a ball of the radius `size[0]` round `at`.
    Round,
    /// A rectangle or a box of the half sizes `size` round `at`, turned by `heading`.
    Rect,
    /// The same radius along a line.
    Path(Arc<[[f32; 3]]>),
}

/// Values over a rectangle, rows along z: heights in world metres, or shares.
#[derive(Clone, Debug, PartialEq)]
pub struct VoxelGrid {
    pub size: [u32; 2],
    pub data: Arc<[f32]>,
}

/// One operation (`vox_op`).
#[derive(Clone, Debug, PartialEq)]
pub struct VoxelOp {
    pub kind: VoxelOpKind,
    pub shape: VoxelShape,
    pub at: [f32; 3],
    /// The radius in `[0]`, or half sizes.
    pub size: [f32; 3],
    /// Radians round the vertical.
    pub heading: f32,
    /// Metres of fall-off inside the border.
    pub edge: f32,
    pub value: f32,
    pub strength: f32,
    pub wave: f32,
    pub seed: u32,
    /// [`VOXEL_NO_MATERIAL`] keeps what is there.
    pub material: u32,
    pub grid: Option<VoxelGrid>,
}

/// What an edit did.
#[derive(Clone, Debug, PartialEq)]
pub struct VoxelEditInfo {
    pub changed: VoxelBox,
    /// Cubic metres.
    pub removed: f32,
    pub added: f32,
}

/// A mesh's vertex (`vox_vertex`): [`VoxelDesc`] and the chunk say where it stands.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VoxelVertex {
    /// In 1 / [`VOXEL_UNIT`] of the level's voxel from the chunk's corner; `p[1]` from 32768.
    pub p: [i16; 3],
    /// The open share of the sky, 255 = all; here and on the next level.
    pub sky: u8,
    pub morph_sky: u8,
    pub morph_p: [i16; 3],
    /// Which of `material` is the vertex's own.
    pub corner: u16,
    /// Octahedral.
    pub n: [i8; 2],
    pub morph_n: [i8; 2],
    /// Of the triangle's corners; [`VOXEL_NO_MATERIAL`]: the surface's map says it.
    pub material: [u8; 3],
    pub spare: u8,
}

/// A chunk's mesh.
#[derive(Clone, Debug)]
pub struct VoxelMesh {
    /// The stream's number of it.
    pub id: u32,
    pub level: u32,
    pub x: i32,
    pub z: i32,
    pub vertices: Vec<VoxelVertex>,
    pub indices: Vec<u16>,
    pub bounds: VoxelBox,
}

/// What a ray met, or a triangle of a box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VoxelHit {
    pub corners: [[f32; 3]; 3],
    /// The index of the face's material.
    pub material: u32,
    /// Metres along the ray; 0 for a box.
    pub range: f32,
}

/// What a stream says for a frame.
#[derive(Clone, Debug, Default)]
pub struct VoxelFrame {
    /// Meshes to take in before drawing.
    pub uploads: Vec<VoxelMesh>,
    /// Numbers nothing draws any more.
    pub freed: Vec<u32>,
    pub draws: Vec<u32>,
    /// Chunks on their way.
    pub pending: u32,
    /// Changes with the draws.
    pub serial: u32,
}

// ---------------------------------------------------------------- the C interface

#[repr(C)]
struct RawMaterial {
    name: *const c_char,
    texture: *const c_char,
    game_material: *const c_char,
    tile: f32,
    under: u32,
    steep: u32,
    flags: u32,
}

#[repr(C)]
struct RawOp {
    kind: u32,
    shape: u32,
    a: [f32; 3],
    b: [f32; 3],
    size: [f32; 3],
    heading: f32,
    edge: f32,
    value: f32,
    strength: f32,
    wave: f32,
    seed: u32,
    material: u32,
    flags: u32,
    data: *const f32,
    data_size: [u32; 2],
}

#[repr(C)]
struct RawInfo {
    changed: VoxelBox,
    removed: f32,
    added: f32,
    removed_of: [f32; VOXEL_MATERIALS],
}

#[repr(C)]
struct RawMesh {
    id: u32,
    level: u32,
    x: i32,
    z: i32,
    vertices: *const VoxelVertex,
    indices: *const u16,
    vertex_count: u32,
    index_count: u32,
    bounds: VoxelBox,
}

#[repr(C)]
struct RawStreamDesc {
    threads: u32,
    detail: f32,
    sky: u32,
}

#[repr(C)]
struct RawFrame {
    uploads: *const RawMesh,
    upload_count: u32,
    freed: *const u32,
    freed_count: u32,
    draws: *const u32,
    draw_count: u32,
    pending: u32,
    serial: u32,
}

#[repr(C)]
struct RawHit {
    v: [*const f32; 3],
    id: u32,
    dummy: u32,
    range: f32,
    u: f32,
    v_: f32,
}

#[repr(C)]
struct RawColliderDesc {
    first_triangle: u32,
    first_vertex: u32,
    budget: u64,
    dummies: [u32; VOXEL_MATERIALS],
}

// the layouts of xrVoxel.h
const _: () = assert!(size_of::<VoxelDesc>() == 28 && size_of::<VoxelVertex>() == 24);
const _: () = assert!(size_of::<RawMaterial>() == 40 && size_of::<RawOp>() == 96);
const _: () = assert!(size_of::<RawMesh>() == 64 && size_of::<RawHit>() == 48);
const _: () = assert!(size_of::<RawColliderDesc>() == 144 && size_of::<RawInfo>() == 160);
const _: () = assert!(size_of::<RawFrame>() == 56 && size_of::<VoxelStats>() == 24);

const SHAPE_ROUND: u32 = 0;
const SHAPE_RECT: u32 = 1;
const SHAPE_PATH: u32 = 2;
const RAY_CULL: u32 = 1;
const RAY_NEAREST: u32 = 4;

type Ptr = *mut c_void;
type Sink = extern "C" fn(*mut c_void, *const c_void, u64);
type Emit = extern "C" fn(*mut c_void, *const RawHit, u32);

macro_rules! table {
    ($($name:ident: $ty:ty,)*) => {
        /// The library's functions.
        struct Table { $($name: $ty,)* }

        impl Table {
            fn read(module: HMODULE) -> Result<Self, VoxelLibError> {
                Ok(Self { $($name: {
                    const NAME: &str = concat!(stringify!($name), "\0");
                    // SAFETY: `module` is loaded and NAME ends with a zero.
                    let f = unsafe { GetProcAddress(module, PCSTR::from_raw(NAME.as_ptr())) }
                        .ok_or(VoxelLibError::Foreign(stringify!($name)))?;
                    // SAFETY: the library's function of this name has this signature in every
                    // interface from VOXEL_ABI on (xrVoxel.h); `load` calls nothing but `vox_abi`
                    // before it knows the interface.
                    unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, $ty>(f) }
                },)* })
            }
        }
    };
}

table! {
    vox_abi: unsafe extern "C" fn() -> u32,
    vox_error: unsafe extern "C" fn() -> *const c_char,
    vox_create: unsafe extern "C" fn(*const VoxelDesc, *const RawMaterial, u32, f32) -> Ptr,
    vox_retain: unsafe extern "C" fn(Ptr),
    vox_release: unsafe extern "C" fn(Ptr),
    vox_get_desc: unsafe extern "C" fn(Ptr, *mut VoxelDesc),
    vox_material_count: unsafe extern "C" fn(Ptr) -> u32,
    vox_get_material: unsafe extern "C" fn(Ptr, u32, *mut RawMaterial),
    vox_hash: unsafe extern "C" fn(Ptr) -> u64,
    vox_bounds: unsafe extern "C" fn(Ptr, *mut VoxelBox),
    vox_get_stats: unsafe extern "C" fn(Ptr, *mut VoxelStats),
    vox_edit: unsafe extern "C" fn(Ptr, *const RawOp, u32, *mut RawInfo) -> Ptr,
    vox_as_base: unsafe extern "C" fn(Ptr) -> Ptr,
    vox_diff: unsafe extern "C" fn(Ptr, Ptr, *mut VoxelBox),
    vox_height_at: unsafe extern "C" fn(Ptr, f32, f32) -> f32,
    vox_density_at: unsafe extern "C" fn(Ptr, *const f32) -> f32,
    vox_material_at: unsafe extern "C" fn(Ptr, *const f32) -> u32,
    vox_read_top: unsafe extern "C" fn(Ptr, u32, u32, u32, u32, *mut u16, *mut u8),
    vox_floors: unsafe extern "C" fn(Ptr, f32, f32, f32, *mut f32, u32) -> u32,
    vox_save: unsafe extern "C" fn(Ptr, Sink, *mut c_void) -> i32,
    vox_load: unsafe extern "C" fn(*const c_void, u64) -> Ptr,
    vox_build_mesh: unsafe extern "C" fn(Ptr, u32, i32, i32, i32) -> *mut RawMesh,
    vox_mesh_free: unsafe extern "C" fn(*mut RawMesh),
    vox_stream_create: unsafe extern "C" fn(*const RawStreamDesc) -> Ptr,
    vox_stream_destroy: unsafe extern "C" fn(Ptr),
    vox_stream_set: unsafe extern "C" fn(Ptr, Ptr, *const VoxelBox),
    vox_stream_update: unsafe extern "C" fn(Ptr, *const f32, u64, i32, *mut RawFrame),
    vox_stream_morph: unsafe extern "C" fn(Ptr, *mut f32, *mut f32, *mut f32),
    vox_collider_create: unsafe extern "C" fn(*const RawColliderDesc) -> Ptr,
    vox_collider_destroy: unsafe extern "C" fn(Ptr),
    vox_collider_set: unsafe extern "C" fn(Ptr, Ptr, *const VoxelBox),
    vox_collider_tick: unsafe extern "C" fn(Ptr),
    vox_ray: unsafe extern "C" fn(Ptr, *const f32, *const f32, f32, u32, *mut RawHit) -> u32,
    vox_box_query: unsafe extern "C" fn(Ptr, *const f32, *const f32, Emit, *mut c_void),
}

/// The library of a game. Its handle is kept as a number, so the value travels between threads;
/// the file is let go of when the last thing made with it is dropped.
pub struct VoxelLib {
    module: isize,
    f: Table,
}

impl fmt::Debug for VoxelLib {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VoxelLib").field("module", &self.module).finish_non_exhaustive()
    }
}

impl VoxelLib {
    /// Loads `path` - a full one - and checks it. Blocking.
    pub fn load(path: &Path) -> Result<Arc<Self>, VoxelLibError> {
        let name: Vec<u16> = path.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        // SAFETY: `name` is zero-terminated and alive for the call; what the library needs is looked
        // for beside it and in the system's folder alone.
        let module = unsafe {
            LoadLibraryExW(
                PCWSTR::from_raw(name.as_ptr()),
                None,
                LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32,
            )
        }
        .map_err(|e| VoxelLibError::Load(e.message()))?;
        let table = Table::read(module).and_then(|f| {
            // SAFETY: the function answers a number and takes nothing in every version.
            let abi = unsafe { (f.vox_abi)() };
            if abi >= VOXEL_ABI { Ok(f) } else { Err(VoxelLibError::Abi(abi)) }
        });
        match table {
            Ok(f) => Ok(Arc::new(Self { module: module.0 as isize, f })),
            Err(e) => {
                // SAFETY: `module` was loaded above and nothing of it is in use.
                let _ = unsafe { FreeLibrary(module) };
                Err(e)
            }
        }
    }

    /// What this thread's last refusal was.
    fn error(&self) -> String {
        // SAFETY: the function answers null or a string that lives until this thread's next call.
        unsafe {
            let p = (self.f.vox_error)();
            if p.is_null() { String::new() } else { CStr::from_ptr(p).to_string_lossy().into_owned() }
        }
    }

    fn field(self: &Arc<Self>, p: Ptr) -> Result<VoxelField, String> {
        if p.is_null() { Err(self.error()) } else { Ok(VoxelField { lib: self.clone(), at: p as usize }) }
    }
}

impl Drop for VoxelLib {
    fn drop(&mut self) {
        // SAFETY: loaded by `load`; everything made with the library holds it, so nothing of it is
        // in use any more.
        let _ = unsafe { FreeLibrary(HMODULE(self.module as *mut c_void)) };
    }
}

extern "C" fn take_bytes(ctx: *mut c_void, data: *const c_void, size: u64) {
    if size == 0 {
        return;
    }
    // SAFETY: `ctx` is the Vec<u8> the call that hands this function over holds for its own length;
    // `data` is `size` bytes the library lends for this call.
    unsafe {
        let out = &mut *ctx.cast::<Vec<u8>>();
        out.extend_from_slice(std::slice::from_raw_parts(data.cast::<u8>(), size as usize));
    }
}

/// A field: matter in space, never changed. A clone is the same one.
pub struct VoxelField {
    lib: Arc<VoxelLib>,
    at: usize,
}

impl fmt::Debug for VoxelField {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "VoxelField({:#x})", self.at)
    }
}

impl Clone for VoxelField {
    fn clone(&self) -> Self {
        // SAFETY: the handle is alive while `self` is; the count is taken before the copy is made.
        unsafe { (self.lib.f.vox_retain)(self.raw()) };
        Self { lib: self.lib.clone(), at: self.at }
    }
}

impl Drop for VoxelField {
    fn drop(&mut self) {
        // SAFETY: this value owns one count of the handle.
        unsafe { (self.lib.f.vox_release)(self.raw()) };
    }
}

/// The same field; two that only hold the same matter differ ([`VoxelField::hash`]).
impl PartialEq for VoxelField {
    fn eq(&self, other: &Self) -> bool {
        self.at == other.at
    }
}

impl VoxelField {
    fn raw(&self) -> Ptr {
        self.at as Ptr
    }

    /// Flat ground `level` metres over the origin, of the first material.
    pub fn create(
        lib: &Arc<VoxelLib>,
        desc: &VoxelDesc,
        materials: &[VoxelMaterial],
        level: f32,
    ) -> Result<Self, String> {
        // a zero inside a name ends it
        let c = |s: &str| CString::new(s.split('\0').next().unwrap_or_default()).unwrap_or_default();
        let texts: Vec<[CString; 3]> =
            materials.iter().map(|m| [c(&m.name), c(&m.texture), c(&m.game_material)]).collect();
        let raw: Vec<RawMaterial> = materials
            .iter()
            .zip(&texts)
            .map(|(m, t)| RawMaterial {
                name: t[0].as_ptr(),
                texture: t[1].as_ptr(),
                game_material: t[2].as_ptr(),
                tile: m.tile,
                under: m.under,
                steep: m.steep,
                flags: if m.grass { MATERIAL_GRASS } else { 0 } | if m.fixed { MATERIAL_FIXED } else { 0 },
            })
            .collect();
        // SAFETY: the descriptor, the materials and the strings they point into (`texts`) are alive
        // for the call.
        let p = unsafe { (lib.f.vox_create)(desc, raw.as_ptr(), raw.len() as u32, level) };
        lib.field(p)
    }

    /// A terrain's file.
    pub fn load(lib: &Arc<VoxelLib>, bytes: &[u8]) -> Result<Self, String> {
        // SAFETY: the bytes are alive for the call; the library checks everything in them.
        let p = unsafe { (lib.f.vox_load)(bytes.as_ptr().cast(), bytes.len() as u64) };
        lib.field(p)
    }

    pub fn save(&self) -> Result<Vec<u8>, String> {
        let mut out: Vec<u8> = Vec::new();
        // SAFETY: the sink is called during the call alone, with `out` as its context.
        let written = unsafe { (self.lib.f.vox_save)(self.raw(), take_bytes, (&raw mut out).cast()) };
        if written == 0 { Err(self.lib.error()) } else { Ok(out) }
    }

    /// Whether the library that made the other one made this one: no other may read it.
    #[must_use]
    pub fn of_one_library(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.lib, &other.lib)
    }

    /// The same matter with no tile an edit's own.
    pub fn as_base(&self) -> Result<Self, String> {
        // SAFETY: the handle is alive.
        let p = unsafe { (self.lib.f.vox_as_base)(self.raw()) };
        self.lib.field(p)
    }

    /// Where another field of the same grid differs from this one; empty for nowhere, all of it
    /// for another grid or one of another library. Costs by what the two do not share.
    #[must_use]
    pub fn diff(&self, other: &Self) -> VoxelBox {
        if !self.of_one_library(other) {
            return other.bounds();
        }
        let mut b = VoxelBox::default();
        // SAFETY: both handles are alive and of one library; the box is written before the call
        // returns.
        unsafe { (self.lib.f.vox_diff)(self.raw(), other.raw(), &mut b) };
        b
    }

    /// The field the operations make, in order; itself when they change nothing.
    pub fn edit(&self, ops: &[VoxelOp]) -> Result<(Self, VoxelEditInfo), String> {
        let mut raw = Vec::with_capacity(ops.len());
        for o in ops {
            let (shape, data, data_size) = match (&o.shape, &o.grid) {
                (VoxelShape::Path(p), None) => (SHAPE_PATH, p.as_ptr().cast::<f32>(), [p.len() as u32, 3]),
                (VoxelShape::Path(_), Some(_)) => return Err("a grid lies over a rectangle".into()),
                (shape, grid) => {
                    let (data, size) = match grid {
                        Some(g) if g.size[0] as usize * g.size[1] as usize == g.data.len() => {
                            (g.data.as_ptr(), g.size)
                        }
                        Some(_) => return Err("the grid's values are not as many as its size says".into()),
                        None => (std::ptr::null(), [0, 0]),
                    };
                    (if *shape == VoxelShape::Rect { SHAPE_RECT } else { SHAPE_ROUND }, data, size)
                }
            };
            raw.push(RawOp {
                kind: o.kind as u32,
                shape,
                a: o.at,
                b: o.at,
                size: o.size,
                heading: o.heading,
                edge: o.edge,
                value: o.value,
                strength: o.strength,
                wave: o.wave,
                seed: o.seed,
                material: o.material,
                flags: 0,
                data,
                data_size,
            });
        }
        let mut info = RawInfo {
            changed: VoxelBox::default(),
            removed: 0.0,
            added: 0.0,
            removed_of: [0.0; VOXEL_MATERIALS],
        };
        // SAFETY: the operations and the arrays they point at (held by `ops`) are alive for the call;
        // every array is as long as its size says (a path's points are three numbers each); `info` is
        // written before the call returns.
        let p = unsafe { (self.lib.f.vox_edit)(self.raw(), raw.as_ptr(), raw.len() as u32, &mut info) };
        let field = self.lib.field(p)?;
        Ok((field, VoxelEditInfo { changed: info.changed, removed: info.removed, added: info.added }))
    }

    #[must_use]
    pub fn desc(&self) -> VoxelDesc {
        let mut d = VoxelDesc::default();
        // SAFETY: the handle is alive; the descriptor is written before the call returns.
        unsafe { (self.lib.f.vox_get_desc)(self.raw(), &mut d) };
        d
    }

    #[must_use]
    pub fn materials(&self) -> Vec<VoxelMaterial> {
        // SAFETY: the handle is alive; its strings live as it does and are copied here.
        unsafe {
            let count = (self.lib.f.vox_material_count)(self.raw());
            (0..count)
                .map(|i| {
                    let mut m = RawMaterial {
                        name: std::ptr::null(),
                        texture: std::ptr::null(),
                        game_material: std::ptr::null(),
                        tile: 0.0,
                        under: i,
                        steep: i,
                        flags: 0,
                    };
                    (self.lib.f.vox_get_material)(self.raw(), i, &mut m);
                    let text = |p: *const c_char| {
                        if p.is_null() {
                            String::new()
                        } else {
                            CStr::from_ptr(p).to_string_lossy().into_owned()
                        }
                    };
                    VoxelMaterial {
                        name: text(m.name),
                        texture: text(m.texture),
                        game_material: text(m.game_material),
                        tile: m.tile,
                        under: m.under,
                        steep: m.steep,
                        grass: m.flags & MATERIAL_GRASS != 0,
                        fixed: m.flags & MATERIAL_FIXED != 0,
                    }
                })
                .collect()
        }
    }

    /// Of the content: two fields of one hash hold the same matter.
    #[must_use]
    pub fn hash(&self) -> u64 {
        // SAFETY: the handle is alive.
        unsafe { (self.lib.f.vox_hash)(self.raw()) }
    }

    #[must_use]
    pub fn stats(&self) -> VoxelStats {
        let mut s = VoxelStats::default();
        // SAFETY: the handle is alive; the numbers are written before the call returns.
        unsafe { (self.lib.f.vox_get_stats)(self.raw(), &mut s) };
        s
    }

    /// The box of the surface.
    #[must_use]
    pub fn bounds(&self) -> VoxelBox {
        let mut b = VoxelBox::default();
        // SAFETY: as `stats`.
        unsafe { (self.lib.f.vox_bounds)(self.raw(), &mut b) };
        b
    }

    /// The topmost surface at a place; outside the grid, its border's.
    #[must_use]
    pub fn height_at(&self, x: f32, z: f32) -> f32 {
        // SAFETY: the handle is alive.
        unsafe { (self.lib.f.vox_height_at)(self.raw(), x, z) }
    }

    /// Roughly the metres to the surface; below zero inside.
    #[must_use]
    pub fn density_at(&self, p: [f32; 3]) -> f32 {
        // SAFETY: the handle is alive, `p` is three numbers.
        unsafe { (self.lib.f.vox_density_at)(self.raw(), p.as_ptr()) }
    }

    /// The material of the matter at or next below a place.
    #[must_use]
    pub fn material_at(&self, p: [f32; 3]) -> u32 {
        // SAFETY: as `density_at`.
        unsafe { (self.lib.f.vox_material_at)(self.raw(), p.as_ptr()) }
    }

    /// The topmost surface over a rectangle of columns inside the grid: heights in
    /// [`VOXEL_UNIT`] parts of a voxel over the origin, and materials, rows along z.
    #[must_use]
    pub fn read_top(&self, x: u32, z: u32, w: u32, h: u32) -> (Vec<u16>, Vec<u8>) {
        let size = self.desc().size;
        let (x, z) = (x.min(size[0]), z.min(size[1]));
        let (w, h) = (w.min(size[0] - x), h.min(size[1] - z));
        let mut heights = vec![0u16; w as usize * h as usize];
        let mut materials = vec![0u8; w as usize * h as usize];
        if !heights.is_empty() {
            // SAFETY: the rectangle lies in the grid, and each array holds w * h entries.
            unsafe {
                (self.lib.f.vox_read_top)(
                    self.raw(),
                    x,
                    z,
                    w,
                    h,
                    heights.as_mut_ptr(),
                    materials.as_mut_ptr(),
                );
            };
        }
        (heights, materials)
    }

    /// The surfaces one can stand on in a column with `clearance` metres over them, from the top.
    #[must_use]
    pub fn floors(&self, x: f32, z: f32, clearance: f32) -> Vec<f32> {
        let mut out = [0f32; 32];
        // SAFETY: the handle is alive; `out` holds the number said.
        let n = unsafe { (self.lib.f.vox_floors)(self.raw(), x, z, clearance, out.as_mut_ptr(), 32) };
        out[..(n as usize).min(32)].to_vec()
    }

    /// A chunk's mesh, worked out here and now; `None` for one without a surface.
    #[must_use]
    pub fn mesh(&self, level: u32, x: i32, z: i32, with_sky: bool) -> Option<VoxelMesh> {
        // SAFETY: the handle is alive; the mesh answered is ours until it is freed, and is copied
        // before.
        unsafe {
            let m = (self.lib.f.vox_build_mesh)(self.raw(), level, x, z, i32::from(with_sky));
            if m.is_null() {
                return None;
            }
            let out = copy_mesh(&*m);
            (self.lib.f.vox_mesh_free)(m);
            (!out.indices.is_empty()).then_some(out)
        }
    }
}

/// # Safety
/// The mesh's arrays hold the numbers it says.
unsafe fn copy_mesh(m: &RawMesh) -> VoxelMesh {
    // SAFETY: the caller's promise.
    let (vertices, indices) =
        unsafe { (copy_of(m.vertices, m.vertex_count), copy_of(m.indices, m.index_count)) };
    VoxelMesh { id: m.id, level: m.level, x: m.x, z: m.z, vertices, indices, bounds: m.bounds }
}

/// # Safety
/// `p` is `count` values, or anything for a count of 0.
unsafe fn copy_of<T: Copy>(p: *const T, count: u32) -> Vec<T> {
    if count == 0 || p.is_null() {
        return Vec::new();
    }
    // SAFETY: the caller's promise.
    unsafe { std::slice::from_raw_parts(p, count as usize) }.to_vec()
}

fn lock(m: &Mutex<()>) -> MutexGuard<'_, ()> {
    // nothing is left half done by a panic in between: the lock only orders the calls
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The triangles of a field's finest level for rays and boxes, made where a query first comes.
pub struct VoxelCollider {
    lib: Arc<VoxelLib>,
    at: usize,
    /// One call that changes it at a time.
    change: Mutex<()>,
}

impl fmt::Debug for VoxelCollider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "VoxelCollider({:#x})", self.at)
    }
}

impl VoxelCollider {
    /// Keeps up to `budget` bytes of chunks.
    pub fn new(field: &VoxelField, budget: u64) -> Result<Self, String> {
        let desc = RawColliderDesc {
            first_triangle: 0,
            first_vertex: 0,
            budget,
            dummies: std::array::from_fn(|i| i as u32),
        };
        // SAFETY: the descriptor is alive for the call.
        let p = unsafe { (field.lib.f.vox_collider_create)(&desc) };
        if p.is_null() {
            return Err(field.lib.error());
        }
        let made = Self { lib: field.lib.clone(), at: p as usize, change: Mutex::new(()) };
        made.set(field, None);
        Ok(made)
    }

    /// The field from now on; `changed` is what differs (`None`: all of it). `false`, and nothing
    /// done, for a field of another library.
    pub fn set(&self, field: &VoxelField, changed: Option<&VoxelBox>) -> bool {
        if !Arc::ptr_eq(&self.lib, &field.lib) {
            return false;
        }
        let _one = lock(&self.change);
        // SAFETY: both handles are alive and of one library; the lock makes this the only change.
        unsafe {
            (self.lib.f.vox_collider_set)(
                self.at as Ptr,
                field.raw(),
                changed.map_or(std::ptr::null(), std::ptr::from_ref),
            );
            (self.lib.f.vox_collider_tick)(self.at as Ptr);
        }
        true
    }

    /// The nearest face a ray meets; `cull` passes through faces seen from behind.
    #[must_use]
    pub fn ray(&self, start: [f32; 3], dir: [f32; 3], range: f32, cull: bool) -> Option<VoxelHit> {
        let mut hit = RawHit { v: [std::ptr::null(); 3], id: 0, dummy: 0, range: 0.0, u: 0.0, v_: 0.0 };
        let mode = RAY_NEAREST | if cull { RAY_CULL } else { 0 };
        // SAFETY: the handle is alive, the vectors are three numbers each; the corners a hit points
        // at stay readable for two seconds and are copied at once.
        unsafe {
            let n = (self.lib.f.vox_ray)(self.at as Ptr, start.as_ptr(), dir.as_ptr(), range, mode, &mut hit);
            (n > 0).then(|| copy_hit(&hit))
        }
    }

    /// Every triangle whose box meets a box, in no order.
    #[must_use]
    pub fn triangles(&self, lo: [f32; 3], hi: [f32; 3]) -> Vec<VoxelHit> {
        extern "C" fn take(ctx: *mut c_void, hits: *const RawHit, count: u32) {
            if count == 0 {
                return;
            }
            // SAFETY: `ctx` is the Vec below, alive for the query; `hits` is `count` hits lent for
            // this call, their corners readable.
            unsafe {
                let out = &mut *ctx.cast::<Vec<VoxelHit>>();
                out.extend(std::slice::from_raw_parts(hits, count as usize).iter().map(|h| copy_hit(h)));
            }
        }
        let middle: [f32; 3] = std::array::from_fn(|i| (lo[i] + hi[i]) * 0.5);
        let half: [f32; 3] = std::array::from_fn(|i| ((hi[i] - lo[i]) * 0.5).max(0.0));
        let mut out: Vec<VoxelHit> = Vec::new();
        // SAFETY: the handle is alive; `take` is called during the call alone, with `out`.
        unsafe {
            (self.lib.f.vox_box_query)(
                self.at as Ptr,
                middle.as_ptr(),
                half.as_ptr(),
                take,
                (&raw mut out).cast(),
            );
        }
        out
    }
}

/// # Safety
/// The hit's corners are readable.
unsafe fn copy_hit(h: &RawHit) -> VoxelHit {
    // SAFETY: the caller's promise; a corner is three numbers.
    let corners = h.v.map(|p| unsafe { *p.cast::<[f32; 3]>() });
    VoxelHit { corners, material: h.dummy, range: h.range }
}

impl Drop for VoxelCollider {
    fn drop(&mut self) {
        // SAFETY: made by `new`, destroyed once; no query runs: `self` is not borrowed any more.
        unsafe { (self.lib.f.vox_collider_destroy)(self.at as Ptr) };
    }
}

/// Which chunks a camera needs, meshed by threads of its own. One owner at a time (`&mut`).
pub struct VoxelStream {
    lib: Arc<VoxelLib>,
    at: usize,
}

impl fmt::Debug for VoxelStream {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "VoxelStream({:#x})", self.at)
    }
}

impl VoxelStream {
    /// `detail` is the finest level's reach over the least one; `threads` 0 is the library's choice.
    pub fn new(field: &VoxelField, threads: u32, detail: f32) -> Result<Self, String> {
        let desc = RawStreamDesc { threads, detail, sky: 1 };
        // SAFETY: the descriptor is alive for the call.
        let p = unsafe { (field.lib.f.vox_stream_create)(&desc) };
        if p.is_null() {
            return Err(field.lib.error());
        }
        let mut made = Self { lib: field.lib.clone(), at: p as usize };
        made.set(field, None);
        Ok(made)
    }

    /// The field to draw from now on; `changed` is what differs (`None`: all of it). `false`, and
    /// nothing done, for a field of another library.
    pub fn set(&mut self, field: &VoxelField, changed: Option<&VoxelBox>) -> bool {
        if !Arc::ptr_eq(&self.lib, &field.lib) {
            return false;
        }
        // SAFETY: both handles are alive and of one library; `&mut self` makes this its owner.
        unsafe {
            (self.lib.f.vox_stream_set)(
                self.at as Ptr,
                field.raw(),
                changed.map_or(std::ptr::null(), std::ptr::from_ref),
            );
        }
        true
    }

    /// What to draw for a camera; `wait` waits for every chunk the view needs.
    pub fn update(&mut self, eye: [f32; 3], upload_bytes: u64, wait: bool) -> VoxelFrame {
        let mut raw = RawFrame {
            uploads: std::ptr::null(),
            upload_count: 0,
            freed: std::ptr::null(),
            freed_count: 0,
            draws: std::ptr::null(),
            draw_count: 0,
            pending: 0,
            serial: 0,
        };
        // SAFETY: as `set`; what the frame points at is valid until the next update and is copied here.
        unsafe {
            (self.lib.f.vox_stream_update)(
                self.at as Ptr,
                eye.as_ptr(),
                upload_bytes,
                i32::from(wait),
                &mut raw,
            );
            let uploads = if raw.upload_count == 0 || raw.uploads.is_null() {
                Vec::new()
            } else {
                std::slice::from_raw_parts(raw.uploads, raw.upload_count as usize)
                    .iter()
                    .map(|m| copy_mesh(m))
                    .collect()
            };
            VoxelFrame {
                uploads,
                freed: copy_of(raw.freed, raw.freed_count),
                draws: copy_of(raw.draws, raw.draw_count),
                pending: raw.pending,
                serial: raw.serial,
            }
        }
    }

    /// The distances of each level: a vertex keeps its own place to `.0[level]` and stands on the
    /// next level's from `.1[level]`; and the eye's height over the ground, which counts into them.
    #[must_use]
    pub fn morph(&self) -> ([f32; VOXEL_LEVELS], [f32; VOXEL_LEVELS], f32) {
        let (mut start, mut end, mut over) = ([0f32; VOXEL_LEVELS], [0f32; VOXEL_LEVELS], 0f32);
        // SAFETY: the handle is alive; each array holds VOXEL_LEVELS numbers.
        unsafe {
            (self.lib.f.vox_stream_morph)(self.at as Ptr, start.as_mut_ptr(), end.as_mut_ptr(), &mut over);
        }
        (start, end, over)
    }
}

impl Drop for VoxelStream {
    fn drop(&mut self) {
        // SAFETY: made by `new`, destroyed once; its threads are joined by the call.
        unsafe { (self.lib.f.vox_stream_destroy)(self.at as Ptr) };
    }
}
