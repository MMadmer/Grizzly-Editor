//! Height maps and masks: PNG and TIFF of any depth, and raw samples.
//!
//! A picture of whole numbers holds shares of its range, 0 black and 1 white; one of floating
//! point numbers holds what they are - metres, unless the edit gives a `low` and a `high`. A
//! colour picture is read by its first channel. Its first row is the north (+z).

use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;

use glam::Vec3;
use tiff::decoder::DecodingResult;

/// The endings of the pictures that say their own size.
pub const EXTENSIONS: &[&str] = &["png", "tif", "tiff"];
/// Those of raw samples: 16-bit whole numbers, and 32-bit floating point ones, little-endian.
pub const RAW_EXTENSIONS: &[&str] = &["raw", "r16", "r32"];
/// The longest side read.
pub const MAX_SIDE: u32 = 16_385;

/// What a picture holds, rows from the north.
#[derive(Clone, Debug, PartialEq)]
pub struct Heights {
    pub size: [u32; 2],
    pub values: Arc<[f32]>,
    /// The values are numbers of their own, not shares of a range.
    pub metres: bool,
}

/// Reads a picture. `name` says the kind by its ending, `pixels` the size of a raw one. Blocking.
pub fn read_picture(path: &Path, pixels: Option<[u32; 2]>) -> Result<Heights, String> {
    let bytes = std::fs::read(path).map_err(|e| gz_base::io_reason(&e))?;
    let ext = path.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    decode(&bytes, &ext, pixels)
}

/// The side of a raw square picture of `bytes` bytes; `None` when it is no square.
#[must_use]
pub fn side_of_raw(bytes: u64, ext: &str) -> Option<u32> {
    let count = bytes / if ext == "r32" { 4 } else { 2 };
    let side = count.isqrt();
    (side * side == count && side >= 2).then(|| u32::try_from(side).ok()).flatten()
}

fn sized(size: [u32; 2]) -> Result<[u32; 2], String> {
    if size.iter().any(|s| !(2..=MAX_SIDE).contains(s)) {
        return Err(format!("is {} x {} pixels: 2 to {MAX_SIDE} a side are read", size[0], size[1]));
    }
    Ok(size)
}

/// Reads a picture's bytes; `ext` is its ending in small letters.
pub fn decode(bytes: &[u8], ext: &str, pixels: Option<[u32; 2]>) -> Result<Heights, String> {
    match ext {
        "png" => from_png(bytes),
        "tif" | "tiff" => from_tiff(bytes),
        "raw" | "r16" | "r32" => from_raw(bytes, ext, pixels),
        _ => Err("is no height map: PNG, TIFF, RAW, R16 and R32 are read".into()),
    }
}

fn from_png(bytes: &[u8]) -> Result<Heights, String> {
    let bad = |e: png::DecodingError| format!("does not read as a PNG: {e}");
    let mut d = png::Decoder::new(Cursor::new(bytes));
    // a palette and 1, 2 or 4 bits become 8; 16 stay
    d.set_transformations(png::Transformations::EXPAND);
    let mut r = d.read_info().map_err(bad)?;
    let size = sized([r.info().width, r.info().height])?;
    let (color, depth) = r.output_color_type();
    let mut data = vec![0u8; r.output_buffer_size().ok_or("is too large")?];
    let frame = r.next_frame(&mut data).map_err(bad)?;
    let step = color.samples();
    let sixteen = depth == png::BitDepth::Sixteen;
    let mut values = Vec::with_capacity(size[0] as usize * size[1] as usize);
    for row in data.chunks_exact(frame.line_size).take(size[1] as usize) {
        if sixteen {
            values.extend(
                row.chunks_exact(step * 2)
                    .map(|p| f32::from(u16::from_be_bytes([p[0], p[1]])) / f32::from(u16::MAX)),
            );
        } else {
            values.extend(row.chunks_exact(step).map(|p| f32::from(p[0]) / 255.0));
        }
    }
    whole(size, values, false)
}

fn from_tiff(bytes: &[u8]) -> Result<Heights, String> {
    let bad = |e: tiff::TiffError| format!("does not read as a TIFF: {e}");
    let mut d = tiff::decoder::Decoder::new(Cursor::new(bytes)).map_err(bad)?;
    let (w, h) = d.dimensions().map_err(bad)?;
    let size = sized([w, h])?;
    let count = w as usize * h as usize;
    fn first<T: Copy>(v: &[T], count: usize, f: impl Fn(T) -> f32) -> Vec<f32> {
        v.iter().step_by((v.len() / count).max(1)).map(|x| f(*x)).collect()
    }
    let (values, metres) = match d.read_image().map_err(bad)? {
        DecodingResult::U8(v) => (first(&v, count, |x| f32::from(x) / 255.0), false),
        DecodingResult::U16(v) => (first(&v, count, |x| f32::from(x) / f32::from(u16::MAX)), false),
        DecodingResult::U32(v) => (first(&v, count, |x| (f64::from(x) / f64::from(u32::MAX)) as f32), false),
        // whole metres, as a survey's elevation models hold them
        DecodingResult::I16(v) => (first(&v, count, f32::from), true),
        DecodingResult::F32(v) => (first(&v, count, |x| x), true),
        DecodingResult::F64(v) => (first(&v, count, |x| x as f32), true),
        _ => return Err("holds numbers of a kind that is not read: 8, 16 or 32 bits are".into()),
    };
    whole(size, values, metres)
}

fn from_raw(bytes: &[u8], ext: &str, pixels: Option<[u32; 2]>) -> Result<Heights, String> {
    let wide = if ext == "r32" { 4 } else { 2 };
    let size = match pixels {
        Some(p) => p,
        None => side_of_raw(bytes.len() as u64, ext)
            .map(|s| [s, s])
            .ok_or("says no size and is no square: write pixels = { width, height }")?,
    };
    let size = sized(size)?;
    let need = u64::from(size[0]) * u64::from(size[1]) * wide;
    if need != bytes.len() as u64 {
        return Err(format!("holds {} bytes: {} x {} pixels take {need}", bytes.len(), size[0], size[1]));
    }
    let values = if wide == 4 {
        bytes.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect()
    } else {
        bytes.as_chunks::<2>().0.iter().map(|b| f32::from(u16::from_le_bytes(*b)) / 65535.0).collect()
    };
    whole(size, values, wide == 4)
}

fn whole(size: [u32; 2], mut values: Vec<f32>, metres: bool) -> Result<Heights, String> {
    if values.len() != size[0] as usize * size[1] as usize {
        return Err("ends before its last row".into());
    }
    if metres {
        // what a survey did not measure is a number far off, or none at all: the lowest it did
        let sound = |v: f32| v.is_finite() && v.abs() < 30_000.0;
        let low = values.iter().copied().filter(|v| sound(*v)).fold(f32::INFINITY, f32::min);
        if !low.is_finite() {
            return Err("holds no height".into());
        }
        for v in &mut values {
            if !sound(*v) {
                *v = low;
            }
        }
    }
    Ok(Heights { size, values: values.into(), metres })
}

impl Heights {
    /// The least and the greatest value.
    #[must_use]
    pub fn range(&self) -> [f32; 2] {
        self.values.iter().fold([f32::INFINITY, f32::NEG_INFINITY], |[a, b], v| [a.min(*v), b.max(*v)])
    }

    /// The rows from the south, no finer than `voxel` needs over a rectangle of the half sizes
    /// `half`: several pixels a column become their mean, so a large picture neither aliases nor
    /// costs more than the terrain holds.
    fn rows(&self, voxel: f32, half: Vec3, f: impl Fn(f32) -> f32) -> ([u32; 2], Arc<[f32]>) {
        let by = |pixels: u32, half: f32| {
            let need = (half * 2.0 / voxel).max(1.0);
            ((pixels as f32 / need).floor() as u32).clamp(1, (pixels / 2).max(1))
        };
        let [w, h] = self.size;
        let (bx, bz) = (by(w, half.x), by(h, half.z));
        let size = [w.div_ceil(bx), h.div_ceil(bz)];
        let mut out = Vec::with_capacity(size[0] as usize * size[1] as usize);
        for j in (0..size[1]).rev() {
            let rows = j * bz..((j + 1) * bz).min(h);
            for i in 0..size[0] {
                let cols = i * bx..((i + 1) * bx).min(w);
                let mut sum = 0.0f64;
                for r in rows.clone() {
                    let at = r as usize * w as usize;
                    sum += self.values[at + cols.start as usize..at + cols.end as usize]
                        .iter()
                        .map(|v| f64::from(*v))
                        .sum::<f64>();
                }
                out.push(f((sum / (rows.len() * cols.len()) as f64) as f32));
            }
        }
        (size, out.into())
    }

    /// Heights of the world for the library.
    pub(crate) fn grid(
        &self,
        range: Option<[f32; 2]>,
        voxel: f32,
        half: Vec3,
    ) -> Result<([u32; 2], Arc<[f32]>), String> {
        match range {
            Some([low, high]) => Ok(self.rows(voxel, half, |v| low + (high - low) * v)),
            None if self.metres => Ok(self.rows(voxel, half, |v| v)),
            None => Err("(heightmap) takes low and high: the picture says no metres".into()),
        }
    }

    /// Shares of 0 to 1 for the library.
    pub(crate) fn shares(&self, voxel: f32, half: Vec3) -> ([u32; 2], Arc<[f32]>) {
        self.rows(voxel, half, |v| v.clamp(0.0, 1.0))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn png16(w: u32, h: u32, color: png::ColorType, data: &[u16]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut e = png::Encoder::new(&mut out, w, h);
        e.set_color(color);
        e.set_depth(png::BitDepth::Sixteen);
        let bytes: Vec<u8> = data.iter().flat_map(|v| v.to_be_bytes()).collect();
        e.write_header().unwrap().write_image_data(&bytes).unwrap();
        out
    }

    #[test]
    fn every_kind_reads() {
        let p = decode(&png16(2, 2, png::ColorType::Grayscale, &[0, 65535, 1, 32768]), "png", None).unwrap();
        assert_eq!((p.size, p.metres), ([2, 2], false));
        assert_eq!(p.values[1], 1.0);
        assert!((p.values[2] - 1.0 / 65535.0).abs() < 1e-9);
        let p =
            decode(&png16(2, 2, png::ColorType::Rgb, &[7, 0, 0, 9, 0, 0, 1, 0, 0, 65535, 0, 0]), "png", None)
                .unwrap();
        assert_eq!(p.values[3], 1.0);

        let mut t = Cursor::new(Vec::new());
        tiff::encoder::TiffEncoder::new(&mut t)
            .unwrap()
            .write_image::<tiff::encoder::colortype::Gray32Float>(
                2,
                3,
                &[1.5, 2.5, -9999999.0, 4.0, 5.0, 6.0],
            )
            .unwrap();
        let p = decode(t.get_ref(), "tif", None).unwrap();
        assert_eq!((p.size, p.metres), ([2, 3], true));
        assert_eq!(&*p.values, [1.5, 2.5, 1.5, 4.0, 5.0, 6.0]);

        let raw: Vec<u8> = [0u16, 65535, 65535, 0].iter().flat_map(|v| v.to_le_bytes()).collect();
        assert_eq!(decode(&raw, "r16", None).unwrap().size, [2, 2]);
        assert!(decode(&raw[..6], "raw", None).unwrap_err().contains("pixels"));
        assert!(decode(&raw, "r16", Some([2, 3])).unwrap_err().contains("12"));
        assert!(decode(b"not a picture", "png", None).is_err());
        assert!(decode(&raw, "jpg", None).unwrap_err().contains("PNG, TIFF"));
    }

    #[test]
    fn a_large_picture_comes_down_to_the_grid() {
        let values: Arc<[f32]> = (0..64 * 64).map(|i| if (i / 64) < 32 { 1.0 } else { 0.0 }).collect();
        let p = Heights { size: [64, 64], values, metres: true };
        // 8 m of half a metre: 16 columns
        let (size, data) = p.grid(None, 0.5, Vec3::splat(4.0)).unwrap();
        assert_eq!(size, [16, 16]);
        assert_eq!((data[0], data[255]), (0.0, 1.0));
        // a small one is left to the library
        assert_eq!(p.grid(None, 0.5, Vec3::splat(100.0)).unwrap().0, [64, 64]);
        let shares = Heights { metres: false, ..p };
        assert!(shares.grid(None, 0.5, Vec3::ONE).unwrap_err().contains("low and high"));
    }
}
