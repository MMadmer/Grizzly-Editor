//! The frames of an update pack's records: Zstandard at its highest level, the window as wide as
//! the file and what it is made from, so one patch reaches every byte of the older file.

use std::io::{self, Read, Write};

use zstd::stream::read::Decoder;
use zstd::stream::write::Encoder;
use zstd::zstd_safe::DCtx;

use crate::crypto::Sha256Stream;

/// Asked between two pieces of a long compression: whether to give it up.
pub(super) type Stop<'a> = &'a (dyn Fn() -> bool + Sync);

pub(super) const LEVEL: i32 = 22;
/// The widest window a stream is read with; a patch is read in one go and may take more.
const STREAM_WINDOW: u32 = 27;
const PATCH_WINDOW: u32 = 31;
/// From this window on the compressor looks for long matches apart, as it does by itself above it.
const LONG_MATCHES_FROM: u32 = 24;
const PIECE: usize = 1 << 20;
/// What a trained dictionary starts with. An older file that does would be read as one, not as
/// the bytes a patch copies from.
const DICTIONARY: [u8; 4] = [0x37, 0xA4, 0x30, 0xEC];

/// What compressing `new` bytes over `old` holds in memory: the window and the search tables.
pub(super) fn memory(new: u64, old: u64) -> u64 {
    let window = (new + old).next_power_of_two();
    window + (window * 16).min(640 << 20)
}

fn feed(mut to: Encoder<'_, Vec<u8>>, data: &[u8], window: u32, stop: Stop<'_>) -> io::Result<Vec<u8>> {
    to.set_pledged_src_size(Some(data.len() as u64))?;
    to.window_log(window)?;
    to.long_distance_matching(window >= LONG_MATCHES_FROM)?;
    to.include_checksum(true)?;
    to.include_contentsize(true)?;
    for piece in data.chunks(PIECE) {
        if stop() {
            return Err(io::Error::other("cancelled"));
        }
        to.write_all(piece)?;
    }
    to.finish()
}

fn window(reach: usize, widest: u32) -> u32 {
    (usize::BITS - reach.leading_zeros()).clamp(10, widest)
}

/// `data` in one frame, or as it is when a frame does not make it smaller: a reader tells the
/// two apart by the length.
pub(super) fn shrink(data: &[u8], stop: Stop<'_>) -> io::Result<Vec<u8>> {
    let frame = feed(Encoder::new(Vec::new(), LEVEL)?, data, window(data.len(), STREAM_WINDOW), stop)?;
    Ok(if frame.len() < data.len() { frame } else { data.to_vec() })
}

/// `data` as a patch of `old`; `None` when `old` cannot be patched from.
pub(super) fn patch(data: &[u8], old: &[u8], stop: Stop<'_>) -> io::Result<Option<Vec<u8>>> {
    if old.is_empty() || old.starts_with(&DICTIONARY) {
        return Ok(None);
    }
    let to = Encoder::with_ref_prefix(Vec::new(), LEVEL, old)?;
    feed(to, data, window(data.len() + old.len(), PATCH_WINDOW), stop).map(Some)
}

/// The file a patch makes of `old`.
pub(super) fn apply(frame: &[u8], size: usize, old: &[u8]) -> Option<Vec<u8>> {
    let mut out = vec![0u8; size];
    let made = DCtx::create().decompress_using_dict(out.as_mut_slice(), frame, old).ok()?;
    (made == size).then_some(out)
}

/// What [`shrink`] was given.
pub(super) fn expand(record: &[u8], size: usize) -> Option<Vec<u8>> {
    if record.len() == size { Some(record.to_vec()) } else { apply(record, size, &[]) }
}

/// The SHA-256 of a file packed whole, read through a stream as the game reads it; `None` when
/// the record is not exactly the file's one frame.
pub(super) fn streamed_hash(record: &[u8], size: u64) -> Option<String> {
    let mut sha = Sha256Stream::default();
    if record.len() as u64 == size {
        sha.update(record);
        return Some(sha.finish_hex());
    }
    let mut from = Decoder::with_buffer(record).ok()?.single_frame();
    let mut piece = vec![0u8; PIECE];
    let mut made = 0u64;
    loop {
        let n = from.read(&mut piece).ok()?;
        if n == 0 {
            break;
        }
        made += n as u64;
        if made > size {
            return None;
        }
        sha.update(piece.get(..n)?);
    }
    (made == size && from.finish().is_empty()).then(|| sha.finish_hex())
}

#[cfg(test)]
mod tests {
    use super::super::tests::noise;
    use super::*;
    use crate::crypto::sha256_hex;

    #[test]
    fn a_frame_and_a_patch_read_back() {
        let go = || false;
        let text = "a line of a script that repeats itself\n".repeat(4000).into_bytes();
        let frame = shrink(&text, &go).unwrap();
        assert!(frame.len() < text.len() / 100);
        assert_eq!(expand(&frame, text.len()).unwrap(), text);
        assert_eq!(streamed_hash(&frame, text.len() as u64), Some(sha256_hex(&text)));
        // the record is the frame and nothing else
        assert_eq!(streamed_hash(&[&frame[..], b"x"].concat(), text.len() as u64), None);
        assert_eq!(streamed_hash(&frame[..frame.len() - 1], text.len() as u64), None);
        assert_eq!(streamed_hash(&frame, text.len() as u64 - 1), None);

        // noise does not shrink: stored
        let old = noise(1, 300_000);
        let stored = shrink(&old, &go).unwrap();
        assert_eq!(stored, old);
        assert_eq!(expand(&stored, old.len()).unwrap(), old);

        // but a patch of it holds what changed alone, wherever that is
        let mut new = old.clone();
        drop(new.splice(150_000..150_010, noise(2, 500)));
        let diff = patch(&new, &old, &go).unwrap().unwrap();
        assert!(diff.len() < 2000, "{}", diff.len());
        assert_eq!(apply(&diff, new.len(), &old).unwrap(), new);
        let mut damaged = old.clone();
        damaged[10] ^= 1;
        assert_ne!(apply(&diff, new.len(), &damaged), Some(new.clone()));
        assert_eq!(apply(&diff, new.len() + 1, &old), None);

        // a file that reads as a trained dictionary is no base
        let dictionary = [&DICTIONARY[..], &old].concat();
        assert!(patch(&new, &dictionary, &go).unwrap().is_none());
        assert!(shrink(&text, &|| true).is_err());
    }

    #[test]
    fn windows() {
        assert_eq!(window(1, 27), 10);
        assert_eq!(window((1 << 20) - 1, 27), 20);
        assert_eq!(window(1 << 20, 27), 21);
        assert_eq!(window(1 << 30, 27), 27);
    }
}
