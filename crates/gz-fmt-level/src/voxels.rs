//! The head of `level.voxels`, the voxel terrain of a level (the game's `VOXEL_TERRAIN.md`, "The
//! file"): its grid and its materials. The ground itself is read by the game's own library alone.

use gz_chunk::Reader;

use crate::{Aabb, LevelError, Result};

/// The newest version read.
pub const VOXELS_VERSION: u32 = 1;
const MAGIC: &[u8; 4] = b"GVOX";
/// The numbers of the head after the magic and the version.
const MAX_MATERIALS: u32 = 255;

#[derive(Clone, Debug, PartialEq)]
pub struct VoxelFileMaterial {
    pub name: String,
    pub texture: String,
    /// The game material of it.
    pub material: String,
    /// Metres a repeat of the texture covers.
    pub tile: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct VoxelHeader {
    pub version: u32,
    /// The corner of the least x, y and z, metres.
    pub origin: glam::Vec3,
    /// The step of the grid, metres.
    pub voxel: f32,
    /// Columns along x and z.
    pub size: [u32; 2],
    /// Voxels upwards.
    pub height: u32,
    /// The parts the ground is coded in.
    pub regions: u32,
    pub materials: Vec<VoxelFileMaterial>,
}

impl VoxelHeader {
    pub fn read(bytes: &[u8]) -> Result<Self> {
        let bad = |why: &str| LevelError::Invalid(format!("level.voxels: {why}"));
        let Some(rest) = bytes.strip_prefix(MAGIC) else { return Err(bad("it is no voxel terrain")) };
        let mut r = Reader::new(rest);
        let version = r.r_u32()?;
        if version == 0 || version > VOXELS_VERSION {
            return Err(LevelError::Version { what: "level.voxels", found: version });
        }
        if r.r_u32()? != 0 {
            return Err(bad("it holds the changes of a terrain, not a terrain"));
        }
        let regions = r.r_u32()?;
        let origin = glam::Vec3::new(r.r_f32()?, r.r_f32()?, r.r_f32()?);
        let voxel = r.r_f32()?;
        let size = [r.r_u32()?, r.r_u32()?];
        let height = r.r_u32()?;
        let count = r.r_u32()?;
        let (_palette, _reserved) = (r.r_u32()?, r.r_u32()?);
        if !origin.is_finite() || !(voxel > 0.0 && voxel.is_finite()) || count > MAX_MATERIALS {
            return Err(bad("its head is broken"));
        }
        let mut text = || -> Result<(String, String, String, f32)> {
            let mut one = || -> Result<String> {
                let n = usize::from(r.r_u16()?);
                if n > r.elapsed() {
                    return Err(bad("a name of its materials is cut off"));
                }
                Ok(String::from_utf8_lossy(r.take(n)?).into_owned())
            };
            let (name, texture, material) = (one()?, one()?, one()?);
            let tile = r.r_f32()?;
            let _under_steep_flags = [r.r_u32()?, r.r_u32()?, r.r_u32()?];
            Ok((name, texture, material, tile))
        };
        let mut materials = Vec::new();
        for _ in 0..count {
            let (name, texture, material, tile) = text()?;
            materials.push(VoxelFileMaterial { name, texture, material, tile });
        }
        Ok(Self { version, origin, voxel, size, height, regions, materials })
    }

    /// The box the ground may fill.
    #[must_use]
    pub fn bounds(&self) -> Aabb {
        let side = glam::Vec3::new(self.size[0] as f32, self.height as f32, self.size[1] as f32);
        Aabb::new(self.origin, self.origin + side * self.voxel)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn file(version: u32) -> Vec<u8> {
        let mut b = b"GVOX".to_vec();
        for v in [version, 0, 4] {
            b.extend(v.to_le_bytes());
        }
        for v in [-16.0f32, 2.0, -32.0, 0.5] {
            b.extend(v.to_le_bytes());
        }
        for v in [64u32, 128, 96, 1, 0, 0] {
            b.extend(v.to_le_bytes());
        }
        for t in ["grass", "terrain\\grass", "materials\\grass"] {
            b.extend((t.len() as u16).to_le_bytes());
            b.extend(t.as_bytes());
        }
        b.extend(2.5f32.to_le_bytes());
        b.extend([0u8; 12]);
        b
    }

    #[test]
    fn the_head_says_the_grid_and_the_materials() {
        let h = VoxelHeader::read(&file(1)).unwrap();
        assert_eq!((h.size, h.height, h.regions), ([64, 128], 96, 4));
        assert_eq!(h.bounds().max, glam::Vec3::new(16.0, 50.0, 32.0));
        assert_eq!(h.materials[0].texture, "terrain\\grass");
        assert!((h.materials[0].tile - 2.5).abs() < 1e-6);
    }

    #[test]
    fn a_newer_or_a_broken_file_is_refused() {
        assert!(matches!(VoxelHeader::read(&file(2)), Err(LevelError::Version { found: 2, .. })));
        assert!(VoxelHeader::read(b"nothing").is_err());
        let whole = file(1);
        for cut in 4..whole.len() {
            assert!(VoxelHeader::read(&whole[..cut]).is_err(), "{cut}");
        }
    }
}
