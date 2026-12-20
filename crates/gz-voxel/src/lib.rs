//! A voxel terrain of the scene (`docs/assets/SCENE.md`, the game's
//! `docs/dead-air/VOXEL_TERRAIN.md`): ground of its own for a level of the module's, with caves
//! and overhangs, which the running game can dig and build on.
//!
//! - [`Spec`] - what the file says: the grid, the [`Material`]s and the ordered list of [`Edit`]s.
//!   [`Spec::check`] says what is wrong with it in a sentence.
//! - [`Picture`]s - the height maps and masks an edit reads: PNG, TIFF, raw ([`read_picture`]).
//! - [`Voxels`] - the linked game's library and what it made lately; [`Voxels::make`] answers the
//!   [`World`] of a spec: the field itself, rays, triangles, the level's file.
//!
//! The text is the terrain. Nothing here works out matter by itself: that is the game's own
//! library, so the editor's ground is the game's to the bit.

mod make;
mod model;
mod ops;
mod picture;

pub use gz_win::{
    VOXEL_CHUNK as CHUNK, VOXEL_HEIGHT as HEIGHT, VOXEL_UNIT as UNIT, VoxelBox, VoxelDesc, VoxelField,
    VoxelHit, VoxelLib, VoxelMesh, VoxelStream, VoxelVertex,
};
pub use make::{Missing, Voxels, World};
pub use model::{Edit, MAX_COLUMNS, Material, Op, Picture, Place, Spec, VOXELS, simplify};
pub use ops::op_of;
pub use picture::{EXTENSIONS, Heights, MAX_SIDE, RAW_EXTENSIONS, decode, read_picture, side_of_raw};
