//! A release as its packages hold it: the file index, and where the bytes of each file lie - in
//! the finished packages of this computer, or in the parts of them that were fetched. A file is
//! read by its own record and checked against its hash, so a damaged package is told, file by
//! file, from a sound one.

use std::collections::BTreeMap;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::ops::Range;
use std::path::{Path, PathBuf};

use flate2::read::DeflateDecoder;

use crate::crypto::sha256_hex;
use crate::format::{IndexRecord, read_index};

/// A larger file travels out of the packages alone: a patch holds both files in memory.
pub(super) const MAX_FILE: u64 = 512 << 20;
/// Two parts of a package this close are fetched as one.
const GAP: u64 = 256 << 10;

/// A file of a release and where its stored bytes lie.
#[derive(Clone, Debug)]
pub(super) struct Held {
    pub sha256: String,
    pub size: u64,
    pub packed: u64,
    deflated: bool,
    file: PathBuf,
    offset: u64,
}

impl Held {
    fn new(r: &IndexRecord, file: PathBuf, offset: u64) -> Self {
        Self {
            sha256: r.sha256.clone(),
            size: r.size,
            packed: r.packed,
            deflated: r.method == 8,
            file,
            offset,
        }
    }

    /// Whether the file is one a record may make or start from.
    pub fn fits(&self) -> bool {
        (1..=MAX_FILE).contains(&self.size)
    }

    /// The file's own bytes; `None` when they are not what the index says.
    pub fn read(&self) -> Option<Vec<u8>> {
        let mut file = File::open(&self.file).ok()?;
        file.seek(SeekFrom::Start(self.offset)).ok()?;
        let stored = file.take(self.packed);
        let mut data = Vec::with_capacity(usize::try_from(self.size).ok()?);
        // one byte past the size tells a longer file
        let limit = self.size + 1;
        if self.deflated {
            DeflateDecoder::new(stored).take(limit).read_to_end(&mut data).ok()?;
        } else {
            stored.take(limit).read_to_end(&mut data).ok()?;
        }
        (data.len() as u64 == self.size && sha256_hex(&data) == self.sha256).then_some(data)
    }
}

/// A release: its files by path.
#[derive(Clone, Debug, Default)]
pub(super) struct Shelf {
    pub version: String,
    pub files: BTreeMap<String, Held>,
}

impl Shelf {
    /// The release whose index lies at `index`, its packages beside it; `None` when the index
    /// cannot be read, is not the one with the hash `sha256`, or a package is missing or short.
    pub fn on_disk(version: &str, index: &Path, sha256: Option<&str>) -> Option<Self> {
        let text = std::fs::read(index).ok()?;
        if sha256.is_some_and(|want| sha256_hex(&text) != want) {
            return None;
        }
        let (packages, records) = read_index(std::str::from_utf8(&text).ok()?)?;
        let folder = index.parent()?;
        let mut on_disk = Vec::with_capacity(packages.len());
        for name in &packages {
            let path = folder.join(name);
            let size = std::fs::metadata(&path).ok().filter(std::fs::Metadata::is_file)?.len();
            on_disk.push((path, size));
        }
        let mut files = BTreeMap::new();
        for r in &records {
            let (path, size) = on_disk.get(r.pack as usize - 1)?;
            if r.offset + r.packed > *size {
                return None;
            }
            files.insert(r.path.clone(), Held::new(r, path.clone(), r.offset));
        }
        Some(Self { version: version.to_owned(), files })
    }
}

/// A part of a package to fetch, and the files in it.
#[derive(Clone, Debug)]
pub(super) struct Span {
    /// The package's asset name.
    pub package: String,
    pub range: Range<u64>,
    files: Vec<IndexRecord>,
}

impl Span {
    pub fn length(&self) -> u64 {
        self.range.end - self.range.start
    }

    /// Puts the span's files on a shelf, once its bytes lie in `file`.
    pub fn shelve(&self, file: &Path, shelf: &mut Shelf) {
        for r in &self.files {
            let held = Held::new(r, file.to_path_buf(), r.offset - self.range.start);
            shelf.files.insert(r.path.clone(), held);
        }
    }
}

/// The files `release` holds as the older release held them: nothing to fetch, and nothing to pack.
pub(super) fn unchanged(records: &[IndexRecord], release: &Shelf) -> BTreeMap<String, Held> {
    let same = |r: &IndexRecord| release.files.get(&r.path).filter(|new| new.sha256 == r.sha256).cloned();
    records.iter().filter_map(|r| Some((r.path.clone(), same(r)?))).collect()
}

/// The parts of the packages of an older release that hold what `release` has changed since:
/// all a patch can start from. Neighbours are taken together.
pub(super) fn spans(packages: &[String], records: Vec<IndexRecord>, release: &Shelf) -> Vec<Span> {
    let mut wanted: Vec<IndexRecord> = records
        .into_iter()
        .filter(|r| (1..=MAX_FILE).contains(&r.size) && r.packed > 0)
        .filter(|r| release.files.get(&r.path).is_some_and(|new| new.fits() && new.sha256 != r.sha256))
        .collect();
    wanted.sort_by_key(|r| (r.pack, r.offset));
    let mut out: Vec<Span> = Vec::new();
    for r in wanted {
        let Some(package) = packages.get(r.pack as usize - 1) else { continue };
        let end = r.offset + r.packed;
        if let Some(last) = out.last_mut()
            && last.package == *package
            && r.offset <= last.range.end + GAP
        {
            last.range.end = last.range.end.max(end);
            last.files.push(r);
            continue;
        }
        out.push(Span { package: package.clone(), range: r.offset..end, files: vec![r] });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn neighbours_are_fetched_together() {
        let record = |path: &str, pack: u32, offset: u64| IndexRecord {
            sha256: "a".repeat(64),
            size: 200,
            pack,
            offset,
            packed: 100,
            method: 8,
            path: path.to_owned(),
        };
        let packages = ["od-1.0.part1.zip".to_owned(), "od-1.0.part2.zip".to_owned()];
        let records = vec![
            record("same", 1, 100),
            record("b", 1, 1000),
            record("a", 1, 300),
            record("far", 1, 1100 + GAP + 1),
            record("other", 2, 1300),
            record("gone", 2, 5000),
        ];
        let mut release = Shelf::default();
        for (path, sha) in [("same", "a"), ("a", "b"), ("b", "b"), ("far", "b"), ("other", "b"), ("new", "b")]
        {
            let r = IndexRecord { sha256: sha.repeat(64), ..record(path, 1, 0) };
            release.files.insert(path.to_owned(), Held::new(&r, PathBuf::new(), 0));
        }
        assert_eq!(unchanged(&records, &release).into_keys().collect::<Vec<_>>(), ["same"]);
        let found = spans(&packages, records, &release);
        let shown: Vec<_> = found
            .iter()
            .map(|s| {
                let files: Vec<&str> = s.files.iter().map(|r| r.path.as_str()).collect();
                (s.package.as_str(), s.range.clone(), files)
            })
            .collect();
        assert_eq!(
            shown,
            [
                ("od-1.0.part1.zip", 300..1100, vec!["a", "b"]),
                ("od-1.0.part1.zip", 1101 + GAP..1201 + GAP, vec!["far"]),
                ("od-1.0.part2.zip", 1300..1400, vec!["other"]),
            ]
        );
        let mut shelf = Shelf::default();
        found[0].shelve(Path::new("x"), &mut shelf);
        assert_eq!(shelf.files["b"].offset, 700);
    }
}
