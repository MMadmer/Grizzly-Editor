//! The update pack (the game's `MOD_UPDATES.md` 2.6 and `AUTO_UPDATE.md`, "The update pack"): an
//! optional asset beside the packages with what changed since the older releases, packed tighter
//! than a package can - a changed file whole with Zstandard, a patch from its older versions, its
//! chunks. The game takes from it what is fewer bytes than the byte ranges of the packages; a
//! release without one installs all the same, so nothing that goes wrong here refuses a release.
//!
//! - [`Older`] - which releases came before: the published ones of `[update] github`, read the
//!   way anyone reads them, and those in the project's `releases\`.
//! - [`shelf`] - a release as its packages hold it; of a published one only the parts of the
//!   packages that a patch starts from are fetched.
//! - [`write`] - the records, the pack, and the proof that it makes the files of the release.
//! - [`index`], [`chunks`], [`codec`] - the format, which is the game's.

mod chunks;
mod codec;
mod index;
mod shelf;
mod write;

use std::cmp::Ordering;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use futures::{StreamExt, TryStreamExt, stream};
use gz_base::io_reason;
use gz_editor::Editor;
use gz_github::ini::compare_versions;
use gz_github::{Github, PublicAsset, PublicRelease};
use gz_mod::validate_version;

use crate::crypto::sha256_hex;
use crate::format::{self, ASSET_LIMIT, Asset, INDEX_LIMIT, asset_name_ok, index_name, pack_name};
use crate::package::{Feeder, add_warning, cancelled, hash_file};
use index::{HEAD, OlderPack, read_head, read_index};
use shelf::{Shelf, Span, spans, unchanged};
use write::Job;

/// A pack holds patches from this many older releases, the newest. Who is further behind goes
/// from patch to patch through the older packs, or by the chunks.
const BASES: usize = 3;
/// The older packs that are looked into for such a way.
const OLDER_PACKS: usize = 16;
const FETCHES_AT_ONCE: usize = 4;
const FETCH_PIECE: u64 = 8 << 20;
/// The first look into an older pack: its head and, mostly, its whole index.
const FIRST_LOOK: u64 = 64 << 10;

/// The release a pack is made for.
#[derive(Clone, Debug)]
pub(crate) struct Ask {
    pub id: String,
    pub version: String,
    /// `[update] github`; empty: the project's `releases\` alone is asked for the older ones.
    pub repo: String,
    /// `<project>\releases`.
    pub releases: PathBuf,
    /// Where the finished packages and the file index lie; the pack is laid beside them.
    pub packages: PathBuf,
    /// A folder of the pack's own, gone with the packaging's stage.
    pub scratch: PathBuf,
}

/// What came of it.
#[derive(Debug, Default)]
pub(crate) struct Made {
    pub pack: Option<Asset>,
    /// What the author is told of a pack that is there, or that there is no need of.
    pub note: String,
    /// Why there is none, or what it lacks.
    pub warnings: String,
}

/// An older release of the module: as it was published, as it lies in the project, or both.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Older {
    version: String,
    published: Option<PublicRelease>,
    /// Its file index on this computer, the packages beside it.
    local: Option<PathBuf>,
}

/// `1.2.0` of `<id>-1.2.0.files`, when that is a version before `below`.
fn older_version(asset: &str, id: &str, below: &str) -> Option<String> {
    let version = asset.strip_prefix(id)?.strip_prefix('-')?.strip_suffix(".files")?;
    let older = validate_version(version) && compare_versions(version, below) == Ordering::Less;
    older.then(|| version.to_owned())
}

/// The file indexes of older releases in the project's `releases\` and the folders right below it.
fn local_releases(releases: &Path, id: &str, version: &str) -> Vec<(String, PathBuf)> {
    let listing = |dir: &Path| std::fs::read_dir(dir).into_iter().flatten().flatten();
    let mut folders = vec![releases.to_path_buf()];
    folders.extend(
        listing(releases).filter(|e| e.file_type().is_ok_and(|t| t.is_dir())).map(|entry| entry.path()),
    );
    let mut found = Vec::new();
    for entry in folders.iter().flat_map(|dir| listing(dir)) {
        if let Some(v) = entry.file_name().to_str().and_then(|name| older_version(name, id, version)) {
            found.push((v, entry.path()));
        }
    }
    found.sort();
    found
}

/// The older releases of the module, the newest first, each version once - of two published under
/// one version the later one, which is what players have.
fn older_releases(
    published: Vec<PublicRelease>,
    local: Vec<(String, PathBuf)>,
    id: &str,
    version: &str,
) -> Vec<Older> {
    let mut out: Vec<Older> = Vec::new();
    for release in published {
        let Some(v) = release.assets.iter().find_map(|a| older_version(&a.name, id, version)) else {
            continue;
        };
        if !out.iter().any(|o| o.version == v) {
            out.push(Older { version: v, published: Some(release), local: None });
        }
    }
    for (v, index) in local {
        match out.iter_mut().find(|o| o.version == v) {
            Some(known) if known.local.is_none() => known.local = Some(index),
            Some(_) => {}
            None => out.push(Older { version: v, published: None, local: Some(index) }),
        }
    }
    out.sort_by(|a, b| compare_versions(&b.version, &a.version));
    out
}

/// The releases a patch is worth making from: the newest published ones - what players have -,
/// and only when there are too few of them those that never left this computer.
fn bases(older: &[Older]) -> Vec<&Older> {
    let (published, local): (Vec<&Older>, Vec<&Older>) = older.iter().partition(|o| o.published.is_some());
    let mut out: Vec<&Older> = published.into_iter().chain(local).take(BASES).collect();
    out.sort_by(|a, b| compare_versions(&b.version, &a.version));
    out
}

fn append(file: &Path, bytes: &[u8]) -> std::io::Result<()> {
    std::fs::OpenOptions::new().create(true).append(true).open(file)?.write_all(bytes)
}

/// Network side of a pack: the repository of the module, read without an account.
struct Remote<'a> {
    gh: &'a Github,
    feeder: &'a Feeder,
    ask: &'a Ask,
}

impl Remote<'_> {
    async fn range(&self, url: &str, range: std::ops::Range<u64>) -> Result<Vec<u8>, String> {
        self.gh.fetch_range(url, range, &self.feeder.ctx.cancel).await
    }

    fn address(&self, tag: &str, asset: &str) -> String {
        self.gh.endpoints().release_download(&self.ask.repo, tag, asset)
    }

    /// One part of a package into a file of its own.
    async fn fetch_span(&self, url: String, span: Span, to: PathBuf) -> Result<(Span, PathBuf), String> {
        let mut at = span.range.start;
        while at < span.range.end {
            let end = span.range.end.min(at + FETCH_PIECE);
            let bytes = self.range(&url, at..end).await?;
            let file = to.clone();
            self.feeder
                .ctx
                .exec
                .io(move || append(&file, &bytes))
                .await
                .map_err(|e| format!("what was fetched could not be written: {}", io_reason(&e)))?;
            self.feeder.bytes(end - at);
            at = end;
        }
        Ok((span, to))
    }

    /// What a patch can start from of a published release.
    async fn fetch(
        &self,
        published: &PublicRelease,
        index: &PublicAsset,
        version: &str,
        release: &Arc<Shelf>,
    ) -> Result<Shelf, String> {
        let exec = &self.feeder.ctx.exec;
        let url = self.address(&published.tag, &index.name);
        let (status, text) = self.gh.fetch_public(&url, INDEX_LIMIT, &self.feeder.ctx.cancel).await?;
        if status != 200 {
            return Err(format!("GitHub answered {status}"));
        }
        let (release, digest) = (release.clone(), index.sha256.clone());
        let (parts, files) = exec
            .cpu(move || {
                if !digest.is_empty() && sha256_hex(&text) != digest {
                    return None;
                }
                let (packages, records) = format::read_index(std::str::from_utf8(&text).ok()?)?;
                let files = unchanged(&records, &release);
                Some((spans(&packages, records, &release), files))
            })
            .await
            .ok_or_else(|| "its file index does not read".to_owned())?;

        let bytes = parts.iter().map(Span::length).sum();
        self.feeder.stage(&format!("Fetching {version} from GitHub"), bytes, 0);
        let work: Vec<_> = parts
            .into_iter()
            .enumerate()
            .map(|(n, span)| {
                let url = self.address(&published.tag, &span.package);
                self.fetch_span(url, span, self.ask.scratch.join(format!("{version}-{n}")))
            })
            .collect();
        let fetched: Vec<(Span, PathBuf)> =
            stream::iter(work).buffer_unordered(FETCHES_AT_ONCE).try_collect().await?;
        let mut shelf = Shelf { version: version.to_owned(), files };
        for (span, file) in &fetched {
            span.shelve(file, &mut shelf);
        }
        Ok(shelf)
    }

    /// An older release to patch from: the packages of this computer when they are what was
    /// published, else the parts of the published ones that are needed.
    async fn shelf(&self, older: &Older, release: &Arc<Shelf>) -> Result<Shelf, String> {
        let name = index_name(&self.ask.id, &older.version);
        let published =
            older.published.as_ref().and_then(|p| Some((p, p.assets.iter().find(|a| a.name == name)?)));
        if let Some(path) = older.local.clone() {
            let (version, digest) = (older.version.clone(), published.map(|(_, a)| a.sha256.clone()));
            let on_disk = move || Shelf::on_disk(&version, &path, digest.as_deref());
            if let Some(shelf) = self.feeder.ctx.exec.io(on_disk).await {
                return Ok(shelf);
            }
        }
        match published {
            Some((release_there, index)) => self.fetch(release_there, index, &older.version, release).await,
            None => Err("its packages in the project's releases folder are not whole".to_owned()),
        }
    }

    /// The index of a published pack; `None` when it does not read.
    async fn read_pack(&self, tag: &str, asset: &PublicAsset) -> Option<OlderPack> {
        let url = self.address(tag, &asset.name);
        let first = asset.size.min(FIRST_LOOK);
        let mut start = self.range(&url, 0..first).await.ok()?;
        let end = (HEAD + read_head(&start)?.0) as u64;
        if end > asset.size {
            return None;
        }
        if end > first {
            start.extend(self.range(&url, first..end).await.ok()?);
        }
        let size = asset.size;
        let index = self.feeder.ctx.exec.cpu(move || read_index(&start, size)).await?;
        Some(OlderPack { tag: tag.to_owned(), asset: asset.name.clone(), size, own: index.own })
    }

    /// The packs of the older releases. One that does not read is passed by: all it costs is a
    /// longer way for a player several versions behind.
    async fn older_packs(&self, older: &[Older]) -> Vec<OlderPack> {
        let work: Vec<_> = older
            .iter()
            .filter_map(|o| {
                let there = o.published.as_ref().filter(|p| asset_name_ok(&p.tag))?;
                let name = pack_name(&self.ask.id, &o.version);
                let asset = there.assets.iter().find(|a| a.name == name)?;
                Some(self.read_pack(&there.tag, asset))
            })
            .take(OLDER_PACKS)
            .collect();
        let read: Vec<Option<OlderPack>> = stream::iter(work).buffered(FETCHES_AT_ONCE).collect().await;
        read.into_iter().flatten().collect()
    }
}

/// `12.3 MB`, `15 KB`.
fn size_text(bytes: u64) -> String {
    if bytes >= 1 << 20 {
        format!("{:.1} MB", bytes as f64 / 1_048_576.0)
    } else {
        format!("{} KB", bytes.div_ceil(1024))
    }
}

/// Makes the update pack of a release that is packed, beside its packages. `Err` when the job was
/// stopped; whatever else goes wrong is a warning, and the release goes out without a pack.
pub(crate) async fn make(editor: &Arc<Editor>, feeder: &Feeder, ask: &Ask) -> Result<Made, String> {
    let exec = &editor.exec;
    let stopped = || if feeder.cancelled() { Err(cancelled()) } else { Ok(()) };
    let mut made = Made::default();
    let gh = Github::of(editor);
    let remote = Remote { gh: &gh, feeder, ask };

    feeder.stage("Looking for the older releases", 0, 0);
    let (published, unread) = if ask.repo.is_empty() {
        (Vec::new(), None)
    } else {
        match gh.public_releases(&ask.repo, &feeder.ctx.cancel).await {
            Ok(list) => (list, None),
            Err(why) => (Vec::new(), Some(why)),
        }
    };
    stopped()?;
    let asked = ask.clone();
    let local = exec.io(move || local_releases(&asked.releases, &asked.id, &asked.version)).await;
    let older = older_releases(published, local, &ask.id, &ask.version);
    let chosen = bases(&older);
    if chosen.is_empty() {
        match unread {
            Some(why) => {
                made.warnings =
                    format!("no update pack: the releases of {} could not be read: {why}", ask.repo);
            }
            None => {
                made.note = "No update pack: the module has no older release to make it from.".to_owned();
            }
        }
        return Ok(made);
    }

    let (asked, index) = (ask.clone(), ask.packages.join(index_name(&ask.id, &ask.version)));
    let release = exec
        .io(move || {
            std::fs::create_dir_all(&asked.scratch).ok()?;
            Shelf::on_disk(&asked.version, &index, None)
        })
        .await;
    let Some(release) = release.map(Arc::new) else {
        made.warnings = "no update pack: the packages of the release do not read back".to_owned();
        return Ok(made);
    };
    let mut shelves = Vec::new();
    for older in chosen {
        let shelf = remote.shelf(older, &release).await;
        stopped()?;
        match shelf {
            Ok(shelf) => shelves.push(shelf),
            Err(why) => add_warning(
                &mut made.warnings,
                &format!("the update pack has no patch from {}: {why}", older.version),
            ),
        }
    }
    if shelves.is_empty() {
        return Ok(made);
    }
    let from: Vec<String> = shelves.iter().map(|s| s.version.clone()).collect();
    let packs = remote.older_packs(&older).await;
    stopped()?;

    let name = pack_name(&ask.id, &ask.version);
    let (io_feeder, scratch, out) = (feeder.clone(), ask.scratch.clone(), ask.packages.join(&name));
    let result = exec
        .io(move || {
            let job = Job {
                exec: &io_feeder.ctx.exec,
                feeder: &io_feeder,
                release: &release,
                bases: &shelves,
                older: &packs,
                scratch: &scratch,
                out: &out,
            };
            let written = job.run()?;
            if !written.made {
                return Ok((written, None));
            }
            let (sha256, size) = hash_file(&out, &io_feeder)?;
            if size >= ASSET_LIMIT {
                return Err(format!("it is {size} bytes - GitHub refuses a release asset of 2 GiB and more"));
            }
            Ok((written, Some(Asset { name, size, sha256 })))
        })
        .await;
    stopped()?;
    match result {
        Err(why) => add_warning(&mut made.warnings, &format!("no update pack: {why}")),
        Ok((written, pack)) => {
            if let Some(first) = written.damaged.first() {
                let line = format!(
                    "the update pack has no patch from {} damaged file(s) of the older releases, first: {first}",
                    written.damaged.len()
                );
                add_warning(&mut made.warnings, &line);
            }
            made.note = match &pack {
                Some(p) => format!(
                    "The update pack {} ({}) makes the update smaller for the players of {}.",
                    p.name,
                    size_text(p.size),
                    from.join(", ")
                ),
                None => "No update pack: it would save too little against the packages.".to_owned(),
            };
            made.pack = pack;
        }
    }
    Ok(made)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use std::collections::BTreeMap;

    use super::index::{How, PackIndex};
    use super::write::Written;
    use super::*;
    use crate::format::{IndexRecord, index_text, package_name};
    use crate::zip::{Packed, ZipWriter, deflate, read_layout};

    /// Bytes no compressor makes smaller, the same for one seed.
    pub(super) fn noise(seed: u64, length: usize) -> Vec<u8> {
        let mut state = seed;
        std::iter::repeat_with(|| {
            state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (state >> 56) as u8
        })
        .take(length)
        .collect()
    }

    fn text(lines: std::ops::Range<u32>) -> Vec<u8> {
        lines.map(|i| format!("line {i}: value = {}\r\n", i * 7919 % 1000)).collect::<String>().into_bytes()
    }

    struct Bench {
        folder: PathBuf,
        rt: gz_task::Runtime,
    }

    impl Bench {
        fn new(name: &str) -> Self {
            let folder = std::env::temp_dir().join(format!("gz-update-pack-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&folder);
            std::fs::create_dir_all(folder.join("scratch")).unwrap();
            let options = gz_task::ExecOptions { async_threads: 1, cpu_threads: 2, io_threads: 2 };
            Self { folder, rt: gz_task::Runtime::start(options).unwrap() }
        }

        /// A release as a packaging leaves it: its package and its index.
        fn release(&self, version: &str, files: &[(&str, &[u8])]) -> Shelf {
            let folder = self.folder.join("releases").join(version);
            std::fs::create_dir_all(&folder).unwrap();
            let package = package_name("od", version, 1, 1);
            let mut zip = ZipWriter::create(&folder.join(&package)).unwrap();
            for (path, data) in files {
                let entry = Packed {
                    name: format!("modules/od/{path}"),
                    dos_time: 0x0021_0000,
                    crc: crc32fast::hash(data),
                    size: data.len() as u64,
                    data: deflate(data).unwrap(),
                };
                zip.add(&entry).unwrap();
            }
            zip.finish().unwrap();
            let records: Vec<IndexRecord> = read_layout(&folder.join(&package))
                .unwrap()
                .iter()
                .zip(files)
                .map(|(stored, (path, data))| IndexRecord {
                    sha256: sha256_hex(data),
                    size: data.len() as u64,
                    pack: 1,
                    offset: stored.data_offset,
                    packed: stored.packed,
                    method: u32::from(stored.method),
                    path: (*path).to_owned(),
                })
                .collect();
            let index = folder.join(index_name("od", version));
            std::fs::write(&index, index_text(&[package], &records)).unwrap();
            Shelf::on_disk(version, &index, None).unwrap()
        }

        fn write(&self, release: &Shelf, bases: &[Shelf], older: &[OlderPack]) -> (Written, PathBuf) {
            let feeder = crate::package::tests::feeder(&self.rt);
            let out = self.folder.join(pack_name("od", &release.version));
            let job = Job {
                exec: &feeder.ctx.exec,
                feeder: &feeder,
                release,
                bases,
                older,
                scratch: &self.folder.join("scratch"),
                out: &out,
            };
            (job.run().unwrap(), out)
        }
    }

    impl Drop for Bench {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.folder);
        }
    }

    fn index_of(pack: &Path) -> PackIndex {
        let data = std::fs::read(pack).unwrap();
        read_index(&data, data.len() as u64).unwrap()
    }

    /// The words of the ways to a file, in the index's order.
    fn ways(index: &PackIndex, data: &[u8]) -> Vec<&'static str> {
        let sha256 = sha256_hex(data);
        let found = index.own.iter().filter(|t| t.sha256 == sha256).flat_map(|t| &t.ways);
        found
            .map(|w| match w.how {
                How::Whole => "whole",
                How::Bytes { .. } => "bytes",
                How::Image { .. } => "image",
                How::Chunks { .. } => "chunks",
            })
            .collect()
    }

    /// Makes `target` of `old` with the patch of `pack`, by the index alone.
    fn follow(pack: &Path, targets: &[index::Target], target: &str, old: &[u8]) -> Vec<u8> {
        let base = sha256_hex(old);
        let found = targets.iter().find(|t| t.sha256 == target).unwrap();
        let way = found.ways.iter().find(|w| w.base() == Some(base.as_str())).unwrap();
        let data = std::fs::read(pack).unwrap();
        let record = &data[way.offset as usize..(way.offset + way.packed) as usize];
        codec::apply(record, found.size as usize, old).unwrap()
    }

    #[test]
    fn a_pack_makes_what_changed() {
        let bench = Bench::new("made");
        let script = [text(0..4000), text(9000..9400), text(4000..8000)].concat();
        let (old_script, old_model) = (text(0..8000), noise(3, 1_500_000));
        let mut model = old_model.clone();
        model[700_000..700_040].copy_from_slice(&noise(4, 40));
        let (added, fresh) = (text(20_000..26_000), noise(5, 5000));
        let old = bench.release(
            "1.0.0",
            &[("mod.ltx", b"1.0.0"), ("a.script", &old_script), ("m.ogf", &old_model), ("same", b"same")],
        );
        let new = bench.release(
            "1.1.0",
            &[
                ("mod.ltx", b"1.1.0"),
                ("a.script", &script),
                ("m.ogf", &model),
                ("same", b"same"),
                ("copy.script", &script),
                ("added.txt", &added),
                ("fresh.dat", &fresh),
            ],
        );
        let (written, out) = bench.write(&new, &[old], &[]);
        assert_eq!(written, Written { made: true, damaged: Vec::new() });
        assert!(std::fs::metadata(&out).unwrap().len() < 1_600_000);
        let index = index_of(&out);
        assert!(index.elsewhere.is_empty());
        // each content once, whatever paths hold it
        assert_eq!(ways(&index, &script), ["whole", "bytes"]);
        assert_eq!(ways(&index, &model), ["bytes", "chunks"]);
        assert_eq!(ways(&index, &added), ["whole"]);
        assert!(ways(&index, &fresh).is_empty() && ways(&index, b"same").is_empty());
        assert_eq!(follow(&out, &index.own, &sha256_hex(&model), &old_model), model);
        assert_eq!(follow(&out, &index.own, &sha256_hex(&script), &old_script), script);
    }

    /// 1.0.0 -> 1.1.0 -> 1.2.0: who has the first reaches the last through both packs.
    #[test]
    fn a_player_two_versions_behind_goes_from_patch_to_patch() {
        let bench = Bench::new("chain");
        let versions = [noise(6, 200_000), noise(6, 200_100), noise(6, 200_200)];
        let [a, b, c] = ["1.0.0", "1.1.0", "1.2.0"].map(|v| {
            let data = &versions[usize::from(v.as_bytes()[2] - b'0')];
            bench.release(v, &[("mod.ltx", v.as_bytes()), ("m.ogf", data)])
        });
        let (_, first) = bench.write(&b, &[a], &[]);
        let older = OlderPack {
            tag: "v1.1.0".into(),
            asset: "od-1.1.0.pack".into(),
            size: std::fs::metadata(&first).unwrap().len(),
            own: index_of(&first).own,
        };
        let (written, second) = bench.write(&c, &[b], &[older]);
        assert!(written.made);
        let index = index_of(&second);
        assert_eq!(ways(&index, &versions[2]), ["bytes"]);
        let [source] = &index.elsewhere[..] else { panic!("one older pack leads here") };
        assert_eq!((source.tag.as_str(), source.asset.as_str()), ("v1.1.0", "od-1.1.0.pack"));
        let step = follow(&first, &source.targets, &sha256_hex(&versions[1]), &versions[0]);
        assert_eq!(step, versions[1]);
        assert_eq!(follow(&second, &index.own, &sha256_hex(&versions[2]), &step), versions[2]);
    }

    #[test]
    fn a_damaged_file_of_an_older_release_gives_no_patch() {
        let bench = Bench::new("damaged");
        let (old_a, old_b) = (noise(7, 60_000), noise(8, 60_000));
        let (mut a, mut b) = (old_a.clone(), old_b.clone());
        a[100] ^= 1;
        b[100] ^= 1;
        let old = bench.release("1.0.0", &[("mod.ltx", b"1.0.0"), ("a.dat", &old_a), ("b.dat", &old_b)]);
        let new = bench.release("1.1.0", &[("mod.ltx", b"1.1.0"), ("a.dat", &a), ("b.dat", &b)]);
        let package = bench.folder.join("releases").join("1.0.0").join("od-1.0.0.zip");
        let mut bytes = std::fs::read(&package).unwrap();
        let entries = read_layout(&package).unwrap();
        let at = entries.iter().find(|e| e.name.ends_with("a.dat")).unwrap().data_offset + 30_000;
        bytes[at as usize] ^= 0xFF;
        std::fs::write(&package, &bytes).unwrap();
        let (written, out) = bench.write(&new, &[old], &[]);
        assert_eq!(written, Written { made: true, damaged: vec!["1.0.0: a.dat".to_owned()] });
        let index = index_of(&out);
        assert!(ways(&index, &a).is_empty());
        assert_eq!(ways(&index, &b), ["bytes"]);

        // an index that names another content, or a package cut short, is no release to start from
        let index = bench.folder.join("releases").join("1.0.0").join("od-1.0.0.files");
        assert!(Shelf::on_disk("1.0.0", &index, Some(&"0".repeat(64))).is_none());
        bytes.truncate(1000);
        std::fs::write(&package, &bytes).unwrap();
        assert!(Shelf::on_disk("1.0.0", &index, None).is_none());
    }

    #[test]
    fn a_pack_that_saves_nothing_is_not_made() {
        let bench = Bench::new("nothing");
        let old = bench.release("1.0.0", &[("mod.ltx", b"1.0.0"), ("m.ogf", &noise(9, 1_200_000))]);
        let new = bench.release("1.1.0", &[("mod.ltx", b"1.1.0"), ("m.ogf", &noise(10, 1_200_000))]);
        let (written, out) = bench.write(&new, &[old], &[]);
        assert_eq!(written, Written::default());
        assert!(!out.exists());
    }

    #[test]
    fn which_releases_came_before() {
        let release = |tag: &str, names: &[&str]| PublicRelease {
            tag: tag.to_owned(),
            assets: names
                .iter()
                .map(|n| PublicAsset { name: (*n).to_owned(), ..PublicAsset::default() })
                .collect(),
        };
        let published = vec![
            release("v1.3.0", &["od-1.3.0.files"]),
            release("v1.2.0-r2", &["od-1.2.0.zip", "od-1.2.0.files"]),
            release("v1.2.0", &["od-1.2.0.files"]),
            release("other", &["odd-1.0.0.files", "od-beta.files", "od.update.ltx"]),
            release("v0.9.0", &["od-0.9.0.files"]),
        ];
        let bench = Bench::new("before");
        for v in ["1.10.0", "1.2.0", "1.1.0", "1.0.0", "1.3.0"] {
            bench.release(v, &[("mod.ltx", v.as_bytes())]);
        }
        let local = local_releases(&bench.folder.join("releases"), "od", "1.3.0");
        let versions = |of: &[(String, PathBuf)]| of.iter().map(|(v, _)| v.clone()).collect::<Vec<_>>();
        assert_eq!(versions(&local), ["1.0.0", "1.1.0", "1.2.0"]);

        let older = older_releases(published, local, "od", "1.3.0");
        let seen: BTreeMap<&str, (Option<&str>, bool)> = older
            .iter()
            .map(|o| (o.version.as_str(), (o.published.as_ref().map(|p| p.tag.as_str()), o.local.is_some())))
            .collect();
        assert_eq!(
            seen,
            BTreeMap::from([
                ("0.9.0", (Some("v0.9.0"), false)),
                ("1.0.0", (None, true)),
                ("1.1.0", (None, true)),
                ("1.2.0", (Some("v1.2.0-r2"), true)),
            ])
        );
        // what players have goes first, whatever its age
        assert_eq!(
            bases(&older).iter().map(|o| o.version.as_str()).collect::<Vec<_>>(),
            ["1.2.0", "1.1.0", "0.9.0"]
        );
        assert!(older_releases(Vec::new(), Vec::new(), "od", "1.0.0").is_empty());
        assert_eq!((size_text(1), size_text(3 << 19)), ("1 KB".to_owned(), "1.5 MB".to_owned()));
    }
}
