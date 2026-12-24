//! A pack's head and index (the game's `AUTO_UPDATE.md`, "The update pack"): which files the pack
//! makes, by which ways, and which ways lie in the packs of older releases.
//!
//! The head is 16 bytes: the magic, the packed and the unpacked length of the index. The index is
//! text, a record a line; a line that starts with an unknown word is passed by.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use crate::format::{asset_name_ok, is_sha256};

const MAGIC: &[u8; 8] = b"GRZPACK1";
pub(super) const HEAD: usize = 16;
/// The game reads no larger index, packed or not.
pub(super) const INDEX_LIMIT: usize = 16 << 20;

/// How a record makes its file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum How {
    /// The file itself.
    Whole,
    /// A patch of the file with this hash.
    Bytes { base: String },
    /// A patch between two builds of a program. The editor makes none - a module carries no
    /// programs -, but the pack of an older release may hold one.
    Image { base: String },
    /// The file's chunks behind a table of them; `packed` is the table's length.
    Chunks { count: usize },
}

/// One record: where it lies in its pack, and what it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Way {
    pub how: How,
    pub offset: u64,
    pub packed: u64,
}

impl Way {
    /// The hash of the file a patch starts from.
    pub fn base(&self) -> Option<&str> {
        match &self.how {
            How::Bytes { base } | How::Image { base } => Some(base),
            How::Whole | How::Chunks { .. } => None,
        }
    }

    fn write(&self, begin: u64, out: &mut String) {
        let (at, packed) = (begin + self.offset, self.packed);
        let _ = match &self.how {
            How::Whole => writeln!(out, "whole {at} {packed}"),
            How::Bytes { base } => writeln!(out, "bytes {at} {packed} {base}"),
            How::Image { base } => writeln!(out, "image {at} {packed} {base}"),
            How::Chunks { count } => writeln!(out, "chunks {at} {packed} {count}"),
        };
    }

    fn read(word: &str, rest: &str) -> Option<Self> {
        let mut fields = rest.split(' ');
        let (offset, packed) = (fields.next()?.parse().ok()?, fields.next()?.parse().ok()?);
        let mut base = || fields.next().filter(|b| is_sha256(b)).map(str::to_owned);
        let how = match word {
            "whole" => How::Whole,
            "bytes" => How::Bytes { base: base()? },
            "image" => How::Image { base: base()? },
            _ => How::Chunks { count: fields.next()?.parse().ok()? },
        };
        Some(Self { how, offset, packed })
    }

    fn inside(&self, size: u64) -> bool {
        self.packed > 0 && self.offset.checked_add(self.packed).is_some_and(|end| end <= size)
    }
}

/// A file and the ways to it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Target {
    pub sha256: String,
    pub size: u64,
    pub ways: Vec<Way>,
}

/// The pack of an older release, and what of it leads to this one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Source {
    pub tag: String,
    pub asset: String,
    pub size: u64,
    pub targets: Vec<Target>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct PackIndex {
    pub own: Vec<Target>,
    pub elsewhere: Vec<Source>,
}

fn write_targets(targets: &[Target], begin: u64, out: &mut String) {
    for t in targets {
        let _ = writeln!(out, "file {} {}", t.sha256, t.size);
        for way in &t.ways {
            way.write(begin, out);
        }
    }
}

impl PackIndex {
    /// The index as text; the offsets of the pack's own records count from `begin`.
    pub fn text(&self, begin: u64) -> String {
        let mut out = String::from("pack 1\n");
        write_targets(&self.own, begin, &mut out);
        for s in &self.elsewhere {
            let _ = writeln!(out, "source {} {} {}", s.tag, s.asset, s.size);
            write_targets(&s.targets, 0, &mut out);
        }
        out
    }

    /// Reads the index of a pack of `size` bytes. `None`: another format, or a record that lies
    /// outside its pack.
    pub fn parse(text: &str, size: u64) -> Option<Self> {
        let mut lines = text.lines();
        if lines.next()? != "pack 1" {
            return None;
        }
        let mut index = Self::default();
        for line in lines {
            let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
            match word {
                "source" => {
                    let fields: Vec<&str> = rest.split(' ').collect();
                    let [tag, asset, size] = fields[..] else { return None };
                    if !asset_name_ok(tag) || !asset_name_ok(asset) {
                        return None;
                    }
                    index.elsewhere.push(Source {
                        tag: tag.to_owned(),
                        asset: asset.to_owned(),
                        size: size.parse().ok()?,
                        targets: Vec::new(),
                    });
                }
                "file" => {
                    let (sha256, size) = rest.split_once(' ')?;
                    if !is_sha256(sha256) {
                        return None;
                    }
                    let target =
                        Target { sha256: sha256.to_owned(), size: size.parse().ok()?, ways: Vec::new() };
                    index.elsewhere.last_mut().map_or(&mut index.own, |s| &mut s.targets).push(target);
                }
                "whole" | "bytes" | "image" | "chunks" => {
                    let way = Way::read(word, rest)?;
                    let last = index.elsewhere.last_mut();
                    let size = last.as_ref().map_or(size, |s| s.size);
                    if !way.inside(size) {
                        return None;
                    }
                    last.map_or(&mut index.own, |s| &mut s.targets).last_mut()?.ways.push(way);
                }
                _ => {}
            }
        }
        Some(index)
    }
}

/// The head in front of an index.
pub(super) fn head(packed: usize, unpacked: usize) -> [u8; HEAD] {
    let mut out = [0u8; HEAD];
    let length = |n: usize| u32::try_from(n).unwrap_or(u32::MAX).to_le_bytes();
    out[..8].copy_from_slice(MAGIC);
    out[8..12].copy_from_slice(&length(packed));
    out[12..].copy_from_slice(&length(unpacked));
    out
}

/// The packed and the unpacked length of the index of the pack that starts with `data`.
pub(super) fn read_head(data: &[u8]) -> Option<(usize, usize)> {
    let length = |at: usize| {
        let bytes: [u8; 4] = data.get(at..at + 4)?.try_into().ok()?;
        let n = u32::from_le_bytes(bytes) as usize;
        (1..=INDEX_LIMIT).contains(&n).then_some(n)
    };
    if !data.starts_with(MAGIC) {
        return None;
    }
    Some((length(8)?, length(12)?))
}

/// The index of the pack of `size` bytes that starts with `data`: its head and its packed index
/// at least.
pub(super) fn read_index(data: &[u8], size: u64) -> Option<PackIndex> {
    let (packed, unpacked) = read_head(data)?;
    let text = super::codec::expand(data.get(HEAD..HEAD + packed)?, unpacked)?;
    PackIndex::parse(std::str::from_utf8(&text).ok()?, size)
}

/// The pack of an older release, as it lies on GitHub.
#[derive(Clone, Debug)]
pub(super) struct OlderPack {
    pub tag: String,
    pub asset: String,
    pub size: u64,
    /// What lies in that pack itself.
    pub own: Vec<Target>,
}

/// What the older packs hold of the `release`: the patches that lead on to a file of it or to a
/// base of this pack's patches, however many steps before it, and the files packed whole that
/// this pack has not. A player several versions behind goes from patch to patch.
pub(super) fn chains(older: &[OlderPack], release: &BTreeSet<&str>, own: &[Target]) -> Vec<Source> {
    let mut wanted = release.clone();
    let mut whole = release.clone();
    for t in own {
        wanted.extend(t.ways.iter().filter_map(Way::base));
        if t.ways.iter().any(|w| w.how == How::Whole) {
            whole.remove(t.sha256.as_str());
        }
    }
    let targets = || older.iter().flat_map(|p| &p.own);
    loop {
        let before = wanted.len();
        for t in targets() {
            if wanted.contains(t.sha256.as_str()) {
                wanted.extend(t.ways.iter().filter_map(Way::base));
            }
        }
        if wanted.len() == before {
            break;
        }
    }

    let mut out = Vec::new();
    for pack in older {
        let mut used = Vec::new();
        for t in &pack.own {
            let sha = t.sha256.as_str();
            let ways: Vec<Way> = t
                .ways
                .iter()
                .filter(|w| match w.how {
                    How::Whole => whole.contains(sha),
                    How::Bytes { .. } | How::Image { .. } => wanted.contains(sha),
                    // of use beside the file whole alone, which its own release holds
                    How::Chunks { .. } => false,
                })
                .cloned()
                .collect();
            if !ways.is_empty() {
                used.push(Target { sha256: t.sha256.clone(), size: t.size, ways });
            }
        }
        for t in used.iter().filter(|t| t.ways.iter().any(|w| w.how == How::Whole)) {
            whole.remove(t.sha256.as_str());
        }
        if !used.is_empty() {
            let (tag, asset) = (pack.tag.clone(), pack.asset.clone());
            out.push(Source { tag, asset, size: pack.size, targets: used });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sha(c: char) -> String {
        c.to_string().repeat(64)
    }

    fn target(c: char, ways: Vec<Way>) -> Target {
        Target { sha256: sha(c), size: 900, ways }
    }

    fn whole(offset: u64) -> Way {
        Way { how: How::Whole, offset, packed: 10 }
    }

    fn from(c: char, offset: u64) -> Way {
        Way { how: How::Bytes { base: sha(c) }, offset, packed: 10 }
    }

    #[test]
    fn the_text_reads_back() {
        let index = PackIndex {
            own: vec![target(
                'c',
                vec![whole(0), from('b', 10), Way { how: How::Chunks { count: 3 }, offset: 20, packed: 72 }],
            )],
            elsewhere: vec![Source {
                tag: "v1.1.0".into(),
                asset: "od-1.1.0.pack".into(),
                size: 5000,
                targets: vec![target('b', vec![from('a', 4000)])],
            }],
        };
        let (a, b, c) = (sha('a'), sha('b'), sha('c'));
        let text = index.text(100);
        assert_eq!(
            text,
            format!(
                "pack 1\nfile {c} 900\nwhole 100 10\nbytes 110 10 {b}\nchunks 120 72 3\n\
                 source v1.1.0 od-1.1.0.pack 5000\nfile {b} 900\nbytes 4000 10 {a}\n"
            )
        );
        let read = PackIndex::parse(&text, 192).unwrap();
        assert_eq!(read.text(0), text);
        assert_eq!(read.elsewhere, index.elsewhere);
        // a word of a later format is passed by
        assert_eq!(PackIndex::parse(&text.replace("whole ", "later x\nwhole "), 192), Some(read));

        assert_eq!(PackIndex::parse(&text, 191), None);
        for (from, to) in [
            ("pack 1", "pack 2"),
            ("source v1.1.0", "source ..\\v1"),
            ("bytes 110 10 ", "bytes 110 0 "),
            ("bytes 4000 10 ", "bytes 4995 10 "),
            ("whole 100 10", "whole 100"),
            ("bbbb", "BBBB"),
        ] {
            assert_eq!(PackIndex::parse(&text.replace(from, to), 192), None, "{to}");
        }
    }

    #[test]
    fn heads() {
        let bytes = head(300, 70_000);
        assert_eq!(read_head(&bytes), Some((300, 70_000)));
        assert_eq!(read_head(&bytes[..15]), None);
        assert_eq!(read_head(&head(0, 5)), None);
        assert_eq!(read_head(&head(5, INDEX_LIMIT + 1)), None);
        assert_eq!(read_head(b"GRZPACK2........"), None);
    }

    /// a -> b -> c -> d, a release each: a player of a reaches d through two older packs.
    #[test]
    fn patches_lead_on_from_pack_to_pack() {
        let pack = |v: &str, own: Vec<Target>| OlderPack {
            tag: format!("v{v}"),
            asset: format!("od-{v}.pack"),
            size: 100,
            own,
        };
        let older = [
            pack("3", vec![target('c', vec![whole(20), from('b', 30)]), target('e', vec![whole(40)])]),
            pack("2", vec![target('b', vec![whole(50), from('a', 60)]), target('e', vec![whole(70)])]),
        ];
        let (d, e) = (sha('d'), sha('e'));
        let release = BTreeSet::from([d.as_str(), e.as_str()]);
        let own = [target('d', vec![whole(0), from('c', 10)])];
        let found = chains(&older, &release, &own);
        // the whole files of the steps are of no use, and e is taken where it is met first
        assert_eq!(
            found.iter().map(|s| (s.tag.as_str(), s.targets.clone())).collect::<Vec<_>>(),
            [
                ("v3", vec![target('c', vec![from('b', 30)]), target('e', vec![whole(40)])]),
                ("v2", vec![target('b', vec![from('a', 60)])]),
            ]
        );
        assert!(chains(&older, &BTreeSet::from([d.as_str()]), &[target('d', vec![whole(0)])]).is_empty());
    }
}
