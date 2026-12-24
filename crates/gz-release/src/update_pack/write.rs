//! Writes the pack and proves it: every file that changed, by every way that is worth its bytes.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::{self, BufWriter, Read, Seek, SeekFrom, Write};
use std::path::Path;

use gz_base::io_reason;
use gz_editor::Executors;
use zstd::bulk::Compressor;

use super::chunks::{LONGEST, cut};
use super::codec::{LEVEL, Stop, apply, expand, memory, patch, shrink, streamed_hash};
use super::index::{HEAD, How, INDEX_LIMIT, OlderPack, PackIndex, Target, Way, chains, head, read_index};
use super::shelf::{Held, Shelf};
use crate::crypto::{sha256, sha256_hex};
use crate::package::Feeder;

/// A way is kept when it is this much smaller than the next best one.
const WORTH: f64 = 0.95;
/// A file of this size and up is offered in chunks as well, for a player whose version is none
/// of the bases.
const CHUNKS_FROM: u64 = 1 << 20;
/// A row of a chunk table: the chunk's length, its packed length, the first half of its SHA-256.
const ROW: usize = 24;
/// What the compressions side by side may hold in memory; one that needs more runs alone.
const MEMORY: u64 = 2 << 30;

/// What a pack is made of.
pub(super) struct Job<'a> {
    pub exec: &'a Executors,
    pub feeder: &'a Feeder,
    pub release: &'a Shelf,
    /// The older releases a patch starts from, the newest first.
    pub bases: &'a [Shelf],
    pub older: &'a [OlderPack],
    pub scratch: &'a Path,
    pub out: &'a Path,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Written {
    /// The pack lies at `out`. Not so when it would save too little against the packages.
    pub made: bool,
    /// `<version>: <path>` of every file of an older release that is not what its index says.
    pub damaged: Vec<String>,
}

/// A changed file, and what it was in the older releases.
struct Work<'a> {
    path: &'a str,
    new: &'a Held,
    /// With the version it is of.
    olds: Vec<(&'a str, &'a Held)>,
}

struct Record {
    how: How,
    packed: u64,
    data: Vec<u8>,
}

/// What lies in the file of the records.
#[derive(Default)]
struct Records<'a> {
    targets: Vec<Target>,
    /// How many bytes the best ways save against the packages.
    saved: u64,
    /// The older files the patches start from, by their hashes.
    from: BTreeMap<&'a str, &'a Held>,
}

/// `items` in runs that hold no more than `MEMORY` each.
fn runs<T>(items: Vec<T>, weight: impl Fn(&T) -> u64) -> Vec<Vec<T>> {
    let mut out: Vec<Vec<T>> = Vec::new();
    let mut held = 0u64;
    for item in items {
        let bytes = weight(&item);
        match out.last_mut() {
            Some(run) if held + bytes <= MEMORY => {
                run.push(item);
                held += bytes;
            }
            _ => {
                out.push(vec![item]);
                held = bytes;
            }
        }
    }
    out
}

/// The files of the release that a base has not, each once. What every base holds already is no
/// news to them, and the older packs know the way there for those before.
fn changed<'a>(release: &'a Shelf, bases: &'a [Shelf]) -> Vec<Work<'a>> {
    let mut out: Vec<Work<'a>> = Vec::new();
    let mut at: BTreeMap<&str, usize> = BTreeMap::new();
    for (path, new) in release.files.iter().filter(|(_, new)| new.fits()) {
        let before = |b: &'a Shelf| b.files.get(path).map(|old| (b.version.as_str(), old));
        if bases.iter().all(|b| before(b).is_some_and(|(_, old)| old.sha256 == new.sha256)) {
            continue;
        }
        let slot = *at.entry(&new.sha256).or_insert_with(|| {
            out.push(Work { path, new, olds: Vec::new() });
            out.len() - 1
        });
        let Some(work) = out.get_mut(slot) else { continue };
        for (version, old) in bases.iter().filter_map(before) {
            let known = old.sha256 == new.sha256 || work.olds.iter().any(|(_, o)| o.sha256 == old.sha256);
            if !known && old.fits() {
                work.olds.push((version, old));
            }
        }
    }
    out
}

/// The chunk table and the chunks behind it.
fn in_chunks(data: &[u8], stop: Stop<'_>) -> io::Result<Record> {
    let mut compressor = Compressor::new(LEVEL)?;
    compressor.include_checksum(true)?;
    let (mut table, mut frames, mut count) = (Vec::new(), Vec::new(), 0usize);
    for chunk in cut(data) {
        if stop() {
            return Err(io::Error::other("cancelled"));
        }
        let frame = compressor.compress(chunk)?;
        let part = if frame.len() < chunk.len() { &frame[..] } else { chunk };
        table.extend_from_slice(&(chunk.len() as u32).to_le_bytes());
        table.extend_from_slice(&(part.len() as u32).to_le_bytes());
        table.extend_from_slice(&sha256(chunk)[..16]);
        frames.extend_from_slice(part);
        count += 1;
    }
    let mut record = shrink(&table, stop)?;
    let packed = record.len() as u64;
    record.append(&mut frames);
    Ok(Record { how: How::Chunks { count }, packed, data: record })
}

fn worth(bytes: usize, limit: u64) -> bool {
    (bytes as f64) < limit as f64 * WORTH
}

/// Every way to one file that is worth its bytes: whole, against what the packages hold of it; a
/// patch, against the better of the two.
fn ways_to(new: &Held, data: &[u8], olds: &[(&Held, Vec<u8>)], stop: Stop<'_>) -> io::Result<Vec<Record>> {
    let mut out = Vec::new();
    let mut limit = new.packed;
    let whole = shrink(data, stop)?;
    if worth(whole.len(), limit) {
        limit = whole.len() as u64;
        out.push(Record { how: How::Whole, packed: limit, data: whole });
    }
    for (base, old) in olds {
        if let Some(frame) = patch(data, old, stop)?.filter(|f| worth(f.len(), limit)) {
            let how = How::Bytes { base: base.sha256.clone() };
            out.push(Record { how, packed: frame.len() as u64, data: frame });
        }
    }
    // the chunks of a program move with every address in it
    if new.size >= CHUNKS_FROM && !data.starts_with(b"MZ") {
        out.push(in_chunks(data, stop)?);
    }
    Ok(out)
}

impl Job<'_> {
    pub fn run(&self) -> Result<Written, String> {
        let mut written = Written::default();
        let records = self.scratch.join("records");
        let Records { targets, saved, from } = self.write_records(&records, &mut written.damaged)?;
        let release: BTreeSet<&str> = self.release.files.values().map(|f| f.sha256.as_str()).collect();
        let elsewhere = chains(self.older, &release, &targets);
        let index = PackIndex { own: targets, elsewhere };
        let front = Front::of(&index, &|| self.feeder.cancelled())?;
        // the game reads the front before it saves anything
        if index.elsewhere.is_empty() && saved <= front.begin() as u64 {
            return Ok(written);
        }
        let part = self.scratch.join("update.part");
        let cant = |e: io::Error| format!("it could not be written: {}", io_reason(&e));
        front.write(&records, &part).map_err(cant)?;
        let _ = std::fs::remove_file(&records);
        self.prove(&part, &from)?;
        std::fs::rename(&part, self.out).map_err(cant)?;
        written.made = true;
        Ok(written)
    }

    /// The records of every changed file, one behind the other.
    fn write_records(&self, to: &Path, damaged: &mut Vec<String>) -> Result<Records<'_>, String> {
        let cant = |e: io::Error| format!("it could not be written: {}", io_reason(&e));
        let works = changed(self.release, self.bases);
        self.feeder.stage("Making the update pack", works.iter().map(|w| w.new.size).sum(), works.len());
        let stop = || self.feeder.cancelled();
        let mut out = BufWriter::new(File::create(to).map_err(cant)?);
        let (mut written, mut at) = (Records::default(), 0u64);
        let heavy = |w: &Work<'_>| {
            let olds: u64 = w.olds.iter().map(|(_, o)| o.size).sum();
            let widest = w.olds.iter().map(|(_, o)| o.size).max().unwrap_or(0);
            2 * w.new.size + olds + memory(w.new.size, widest)
        };
        for run in runs(works, heavy) {
            // read on the IO pool, compressed on the CPU pool, written in order
            let read = self.exec.par_io(run, |w| {
                let data = w.new.read();
                let olds: Vec<_> = w.olds.iter().map(|&(version, old)| (version, old, old.read())).collect();
                (w, data, olds)
            });
            let mut loaded = Vec::with_capacity(read.len());
            for (w, data, olds) in read {
                let data = data.ok_or_else(|| format!("{} does not read back out of its package", w.path))?;
                let mut sound = Vec::new();
                for (version, old, bytes) in olds {
                    match bytes {
                        Some(bytes) => {
                            written.from.insert(&old.sha256, old);
                            sound.push((old, bytes));
                        }
                        None => damaged.push(format!("{version}: {}", w.path)),
                    }
                }
                loaded.push((w, data, sound));
            }
            let packed = self.exec.par_cpu(loaded, |(w, data, olds)| {
                let ways = ways_to(w.new, &data, &olds, &stop);
                self.feeder.file(w.path, w.new.size);
                (w, ways)
            });
            for (w, ways) in packed {
                let ways = ways.map_err(|e| {
                    if stop() {
                        "cancelled".to_owned()
                    } else {
                        format!("{} could not be packed: {e}", w.path)
                    }
                })?;
                if ways.is_empty() {
                    continue;
                }
                let alone = ways.iter().filter(|r| !matches!(r.how, How::Chunks { .. }));
                written.saved += alone.map(|r| w.new.packed - r.packed).max().unwrap_or(0);
                let mut target = Target { sha256: w.new.sha256.clone(), size: w.new.size, ways: Vec::new() };
                for record in ways {
                    out.write_all(&record.data).map_err(cant)?;
                    target.ways.push(Way { how: record.how, offset: at, packed: record.packed });
                    at += record.data.len() as u64;
                }
                written.targets.push(target);
            }
        }
        out.flush().map_err(cant)?;
        Ok(written)
    }

    /// Makes every file of the finished pack the way the game will - out of the pack and the
    /// older files alone - and wants the very bytes of the release.
    fn prove(&self, pack: &Path, from: &BTreeMap<&str, &Held>) -> Result<(), String> {
        let unsound = || "it does not make the files of the release".to_owned();
        let index = read_back(pack).ok_or_else(unsound)?;
        let mut checks = Vec::new();
        for target in &index.own {
            for way in &target.ways {
                let base = match way.base() {
                    Some(sha256) => Some(*from.get(sha256).ok_or_else(unsound)?),
                    None => None,
                };
                checks.push(Check { target, way, base });
            }
        }
        self.feeder.stage(
            "Checking the update pack",
            checks.iter().map(|c| c.target.size).sum(),
            checks.len(),
        );
        let heavy = |c: &Check<'_>| 2 * c.target.size + c.way.packed + c.base.map_or(0, |b| b.size);
        for run in runs(checks, heavy) {
            if self.feeder.cancelled() {
                return Err("cancelled".to_owned());
            }
            let read = self.exec.par_io(run, |c| {
                let (record, base) = (c.record(pack), c.base.map(Held::read));
                (c, record, base)
            });
            let sound = self.exec.par_cpu(read, |(c, record, base)| {
                let good = record.is_some_and(|record| match base {
                    Some(old) => old.is_some_and(|old| c.patched(&record, &old)),
                    None => c.makes(&record),
                });
                self.feeder.file("", c.target.size);
                good
            });
            if !sound.into_iter().all(|good| good) {
                return Err(unsound());
            }
        }
        Ok(())
    }
}

/// What lies before the records: the head, the packed index and the zeros up to the first one.
struct Front(Vec<u8>);

impl Front {
    /// The records' offsets are part of the index, whose packed length moves them: until it
    /// stands still.
    fn of(index: &PackIndex, stop: Stop<'_>) -> Result<Self, String> {
        let mut begin = HEAD;
        loop {
            let text = index.text(begin as u64).into_bytes();
            if text.len() > INDEX_LIMIT {
                return Err(format!("it would name too many files ({} bytes of index)", text.len()));
            }
            let packed = shrink(&text, stop).map_err(|e| format!("its index could not be packed: {e}"))?;
            if HEAD + packed.len() <= begin {
                let mut front = Vec::with_capacity(begin);
                front.extend_from_slice(&head(packed.len(), text.len()));
                front.extend_from_slice(&packed);
                front.resize(begin, 0);
                return Ok(Self(front));
            }
            begin = HEAD + packed.len() + 64;
        }
    }

    fn begin(&self) -> usize {
        self.0.len()
    }

    fn write(&self, records: &Path, to: &Path) -> io::Result<()> {
        let mut out = File::create(to)?;
        out.write_all(&self.0)?;
        io::copy(&mut File::open(records)?, &mut out)?;
        out.flush()
    }
}

/// The index of a finished pack, read the way a stranger reads it.
fn read_back(pack: &Path) -> Option<PackIndex> {
    let size = std::fs::metadata(pack).ok()?.len();
    let mut start = Vec::new();
    File::open(pack).ok()?.take((HEAD + INDEX_LIMIT) as u64).read_to_end(&mut start).ok()?;
    read_index(&start, size)
}

/// One record to prove.
struct Check<'a> {
    target: &'a Target,
    way: &'a Way,
    base: Option<&'a Held>,
}

impl Check<'_> {
    /// The record's bytes: a chunk table with every chunk behind it.
    fn record(&self, pack: &Path) -> Option<Vec<u8>> {
        let mut file = File::open(pack).ok()?;
        file.seek(SeekFrom::Start(self.way.offset)).ok()?;
        let mut data = Vec::new();
        Read::take(&mut file, self.way.packed).read_to_end(&mut data).ok()?;
        if let How::Chunks { count } = self.way.how {
            let behind: u64 = rows(&expand(&data, count * ROW)?).map(|r| r.packed as u64).sum();
            file.take(behind).read_to_end(&mut data).ok()?;
        }
        Some(data)
    }

    fn patched(&self, record: &[u8], old: &[u8]) -> bool {
        usize::try_from(self.target.size)
            .ok()
            .and_then(|size| apply(record, size, old))
            .is_some_and(|made| sha256_hex(&made) == self.target.sha256)
    }

    fn makes(&self, record: &[u8]) -> bool {
        match self.way.how {
            How::Whole => {
                streamed_hash(record, self.target.size).is_some_and(|sha| sha == self.target.sha256)
            }
            How::Chunks { count } => {
                self.joined(record, count).is_some_and(|made| sha256_hex(&made) == self.target.sha256)
            }
            // a patch without a base, which `prove` lets through to nobody
            How::Bytes { .. } | How::Image { .. } => false,
        }
    }

    /// The file out of its chunks, each held to its own hash.
    fn joined(&self, record: &[u8], count: usize) -> Option<Vec<u8>> {
        let (table, mut rest) = record.split_at_checked(usize::try_from(self.way.packed).ok()?)?;
        let mut made = Vec::with_capacity(usize::try_from(self.target.size).ok()?);
        for row in rows(&expand(table, count * ROW)?) {
            let (frame, tail) = rest.split_at_checked(row.packed)?;
            let chunk = expand(frame, row.length)?;
            if row.length > LONGEST || sha256(&chunk)[..16] != row.key {
                return None;
            }
            made.extend_from_slice(&chunk);
            rest = tail;
        }
        rest.is_empty().then_some(made)
    }
}

struct Row {
    length: usize,
    packed: usize,
    key: [u8; 16],
}

fn rows(table: &[u8]) -> impl Iterator<Item = Row> {
    let (rows, _) = table.as_chunks::<ROW>();
    rows.iter().map(|r| {
        let number = |at: usize| u32::from_le_bytes([r[at], r[at + 1], r[at + 2], r[at + 3]]) as usize;
        let mut key = [0u8; 16];
        key.copy_from_slice(&r[8..]);
        Row { length: number(0), packed: number(4), key }
    })
}
