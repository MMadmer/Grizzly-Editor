//! `build.ground`: the ground of a voxel terrain as the level compiler reads it. The game draws
//! and collides the terrain by itself (`level.voxels`); to the compiler it is what the light's
//! rays meet, and what grass stands on.

use std::collections::HashMap;

use glam::Vec3;
use gz_chunk::{Reader, Writer};

use crate::{LevelError, Result};

/// The version written and the newest read.
pub const BUILD_GROUND_VERSION: u32 = 1;

mod chunk {
    pub const HEAD: u32 = 0;
    pub const VERTS: u32 = 1;
    pub const TRIS: u32 = 2;
}

/// A soup of triangles with shared corners.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BuildGround {
    /// How far a triangle may lie from the ground it stands for, in metres.
    pub slack: f32,
    pub verts: Vec<Vec3>,
    pub tris: Vec<[u32; 3]>,
}

impl BuildGround {
    /// Triangles by their corners; equal corners are one.
    #[must_use]
    pub fn of(faces: impl IntoIterator<Item = [Vec3; 3]>, slack: f32) -> Self {
        let mut out = Self { slack, ..Self::default() };
        let mut known: HashMap<[u32; 3], u32> = HashMap::new();
        for f in faces {
            let tri = f.map(|p| {
                *known.entry(p.to_array().map(f32::to_bits)).or_insert_with(|| {
                    out.verts.push(p);
                    out.verts.len() as u32 - 1
                })
            });
            out.tris.push(tri);
        }
        out
    }

    /// The corners of every triangle.
    pub fn faces(&self) -> impl Iterator<Item = [Vec3; 3]> + '_ {
        self.tris.iter().map(|t| t.map(|i| self.verts.get(i as usize).copied().unwrap_or(Vec3::ZERO)))
    }

    pub fn read(bytes: &[u8]) -> Result<Self> {
        let r = Reader::new(bytes);
        let bad = |why: &str| LevelError::Invalid(format!("build.ground: {why}"));
        let need = |id: u32| r.sub(id)?.ok_or_else(|| bad(&format!("the chunk {id} is missing")));
        let mut head = need(chunk::HEAD)?;
        let version = head.r_u32()?;
        if version != BUILD_GROUND_VERSION {
            return Err(LevelError::Version { what: "build.ground", found: version });
        }
        let mut out = Self { slack: head.r_f32()?, ..Self::default() };
        let mut v = need(chunk::VERTS)?;
        let mut t = need(chunk::TRIS)?;
        out.verts.reserve_exact(v.elapsed() / 12);
        while !v.eof() {
            out.verts.push(v.r_vec3()?);
        }
        out.tris.reserve_exact(t.elapsed() / 12);
        while !t.eof() {
            out.tris.push([t.r_u32()?, t.r_u32()?, t.r_u32()?]);
        }
        if out.tris.iter().flatten().any(|i| *i as usize >= out.verts.len()) {
            return Err(bad("a triangle names a corner it has not"));
        }
        Ok(out)
    }

    #[must_use]
    pub fn write(&self) -> Vec<u8> {
        let mut w = Writer::with_capacity(48 + (self.verts.len() + self.tris.len()) * 12);
        w.chunk(chunk::HEAD, |w| {
            w.w_u32(BUILD_GROUND_VERSION);
            w.w_f32(self.slack);
        });
        w.chunk(chunk::VERTS, |w| self.verts.iter().for_each(|v| w.w_vec3(*v)));
        w.chunk(chunk::TRIS, |w| self.tris.iter().flatten().for_each(|i| w.w_u32(*i)));
        w.into_bytes()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_ground_reads_back_and_shares_its_corners() {
        let quad = [
            [Vec3::ZERO, Vec3::Z, Vec3::new(1.0, 0.0, 1.0)],
            [Vec3::ZERO, Vec3::new(1.0, 0.0, 1.0), Vec3::X],
        ];
        let g = BuildGround::of(quad, 0.5);
        assert_eq!(g.verts.len(), 4);
        let read = BuildGround::read(&g.write()).unwrap();
        assert_eq!(read, g);
        assert_eq!(read.faces().collect::<Vec<_>>(), quad);
    }

    #[test]
    fn a_damaged_ground_is_refused() {
        let g = BuildGround::of([[Vec3::ZERO, Vec3::Z, Vec3::X]], 0.0);
        let mut bytes = g.write();
        let last = bytes.len() - 4;
        bytes[last] = 9;
        assert!(BuildGround::read(&bytes).is_err());
        let mut newer = g.write();
        newer[8] = 2;
        assert!(BuildGround::read(&newer).is_err());
        assert!(BuildGround::read(&[]).is_err());
    }
}
