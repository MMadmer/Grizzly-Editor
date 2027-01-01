//! The game's `system.ltx` tree as the editor reads it. Nothing is
//! unpacked: the includes are discovered breadth-first, every level read and parsed in
//! parallel straight from the index, then assembled in the engine's order.

use std::path::PathBuf;
use std::sync::Arc;

use gz_base::text::cp1251_to_utf8;
use gz_ltx::{Builder, Dialect, Loader, Ltx, LtxWarning, ParsedFile, include_path, parse_file};
use gz_vfs::{GameFiles, normalize};
use rayon::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};

/// The root of the tree, as the engine names it.
pub const SYSTEM_LTX: &str = "configs\\system.ltx";

/// How one of the game's own overlays is laid over the system config.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Overlay {
    /// Its sections, whole: one the tree has takes its keys, one it lacks is made.
    Sections(&'static str),
    /// The same of every `.ltx` below a folder, by name.
    Folder(&'static str),
    /// Its keys alone, each set on the section of that name as the game's own line; a section the
    /// tree lacks is skipped.
    Keys(&'static str),
}

impl Overlay {
    /// The file or the folder, under `configs`.
    #[must_use]
    pub const fn path(self) -> &'static str {
        match self {
            Self::Sections(p) | Self::Folder(p) | Self::Keys(p) => p,
        }
    }

    fn files(self, source: &dyn FileSource) -> Vec<String> {
        match self {
            Self::Folder(p) => source.configs_below(p),
            Self::Sections(p) | Self::Keys(p) => vec![normalize(p)],
        }
    }
}

/// The game's own overlays: files the engine lays over the system config after it is read, in
/// this order, before any module (its `ComposeGameConfig`). They are no `#include` of the tree, so
/// the reader has to know them: change both or neither.
pub const OVERLAYS: &[Overlay] = &[
    Overlay::Sections("configs\\dead_air_x64_ai.ltx"),
    Overlay::Sections("configs\\dead_air_x64_animals.ltx"),
    Overlay::Sections("configs\\dead_air_x64_pda3d_items.ltx"),
    Overlay::Sections("configs\\dead_air_x64_animations.ltx"),
    Overlay::Sections("configs\\dead_air_x64_life.ltx"),
    Overlay::Sections("configs\\dead_air_x64_gore.ltx"),
    Overlay::Folder("configs\\engine"),
    Overlay::Keys("configs\\dead_air_x64_aim_zoom.ltx"),
    Overlay::Keys("configs\\dead_air_x64_lamps.ltx"),
    Overlay::Keys("configs\\dead_air_x64_carried.ltx"),
];

/// Where the bytes of game files come from: the linked game's index, or a folder on disk (the
/// editor's bundled copy).
pub trait FileSource: Sync {
    /// The bytes of each key ([`normalize`]d path), in order; `None` for a file that is not there
    /// or does not read. Parallel on the caller's pool.
    fn read_keys(&self, keys: &[String]) -> Vec<Option<Vec<u8>>>;

    /// The keys of every `.ltx` below a folder, in their order.
    fn configs_below(&self, folder: &str) -> Vec<String>;
}

impl FileSource for GameFiles {
    fn read_keys(&self, keys: &[String]) -> Vec<Option<Vec<u8>>> {
        let refs: Vec<&str> = keys.iter().map(String::as_str).collect();
        self.read_many(&refs).into_iter().map(Result::ok).collect()
    }

    fn configs_below(&self, folder: &str) -> Vec<String> {
        self.find(folder, "ltx").iter().map(|f| f.path.to_owned()).collect()
    }
}

/// A folder on disk read as a game's `gamedata`.
#[derive(Clone, Debug)]
pub struct DiskFolder(pub PathBuf);

impl FileSource for DiskFolder {
    fn read_keys(&self, keys: &[String]) -> Vec<Option<Vec<u8>>> {
        keys.par_iter().map(|k| std::fs::read(self.0.join(k)).ok()).collect()
    }

    fn configs_below(&self, folder: &str) -> Vec<String> {
        let mut found = Vec::new();
        let mut folders = vec![normalize(folder)];
        while let Some(below) = folders.pop() {
            for entry in std::fs::read_dir(self.0.join(&below)).into_iter().flatten().flatten() {
                let key = normalize(&format!("{below}/{}", entry.file_name().to_string_lossy()));
                if entry.path().is_dir() {
                    folders.push(key);
                } else if key.ends_with(".ltx") {
                    found.push(key);
                }
            }
        }
        found.sort_unstable();
        found
    }
}

/// A loaded tree and what the reader read past.
#[derive(Clone, Debug)]
pub struct ConfigTree {
    pub ltx: Arc<Ltx>,
    pub warnings: Vec<LtxWarning>,
    /// How many files it was read from.
    pub files: usize,
}

struct Parsed(FxHashMap<String, ParsedFile>);

impl Loader for Parsed {
    fn file(&self, path: &str) -> Option<&ParsedFile> {
        self.0.get(&normalize(path))
    }
}

/// Reads `root` and every file it includes from `source`, and assembles them with the editor's
/// the ini reader rules (a missing include is skipped with a warning). `io` runs the reads (the IO
/// pool); parsing runs on the caller's pool. `missing` is the error when `root` is not there.
pub fn load_tree(
    source: &dyn FileSource,
    root: &str,
    io: Option<&rayon::ThreadPool>,
    missing: &str,
) -> Result<ConfigTree, String> {
    let read = |keys: &[String]| match io {
        Some(pool) => pool.install(|| source.read_keys(keys)),
        None => source.read_keys(keys),
    };
    let root_key = normalize(root);
    let mut parsed: FxHashMap<String, ParsedFile> = FxHashMap::default();
    let mut seen: FxHashSet<String> = FxHashSet::default();
    seen.insert(root_key.clone());
    let mut frontier = vec![root_key.clone()];
    // the overlays are read with the tree: they and what they include
    let overlays: Vec<(Overlay, String)> = if root_key == normalize(SYSTEM_LTX) {
        OVERLAYS.iter().flat_map(|o| o.files(source).into_iter().map(|file| (*o, file))).collect()
    } else {
        Vec::new()
    };
    for (_, o) in &overlays {
        if seen.insert(o.clone()) {
            frontier.push(o.clone());
        }
    }
    while !frontier.is_empty() {
        let bytes = read(&frontier);
        let level: Vec<(String, ParsedFile)> = frontier
            .into_par_iter()
            .zip(bytes)
            .filter_map(|(key, bytes)| bytes.map(|b| (key, parse_file(&cp1251_to_utf8(&b), Dialect::Editor))))
            .collect();
        let mut next = Vec::new();
        for (key, file) in &level {
            for inc in file.includes() {
                let target = normalize(&include_path(key, &inc.name));
                if seen.insert(target.clone()) {
                    next.push(target);
                }
            }
        }
        parsed.extend(level);
        frontier = next;
    }
    if !parsed.contains_key(&root_key) {
        return Err(missing.to_owned());
    }
    let files = parsed.len();
    let loader = Parsed(parsed);
    let loaded = Ltx::assemble(root, &loader, Dialect::Editor).map_err(|e| e.to_string())?;
    let present: Vec<&(Overlay, String)> =
        overlays.iter().filter(|(_, o)| loader.0.contains_key(o)).collect();
    if present.is_empty() {
        return Ok(ConfigTree { ltx: Arc::new(loaded.ltx), warnings: loaded.warnings, files });
    }
    // laid over the tree the way the engine does: a section of theirs that the tree has is merged,
    // or takes the keys alone
    let mut b = Builder::from_ltx(&loaded.ltx, Dialect::Editor);
    b.set_merge(true);
    let mut warnings = loaded.warnings;
    for (kind, o) in present {
        match kind {
            Overlay::Sections(_) | Overlay::Folder(_) => b.overlay(o, &loader).map_err(|e| e.to_string())?,
            Overlay::Keys(_) => {
                let keys = Ltx::assemble(o, &loader, Dialect::Editor).map_err(|e| e.to_string())?;
                warnings.extend(keys.warnings);
                b.set_keys(&keys.ltx, 0);
            }
        }
    }
    let laid = b.finish();
    warnings.extend(laid.warnings);
    Ok(ConfigTree { ltx: Arc::new(laid.ltx), warnings, files })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Map(FxHashMap<String, Vec<u8>>);

    impl FileSource for Map {
        fn read_keys(&self, keys: &[String]) -> Vec<Option<Vec<u8>>> {
            keys.iter().map(|k| self.0.get(k).cloned()).collect()
        }

        fn configs_below(&self, folder: &str) -> Vec<String> {
            let below = normalize(folder) + "/";
            let mut found: Vec<String> =
                self.0.keys().filter(|k| k.starts_with(&below) && k.ends_with(".ltx")).cloned().collect();
            found.sort_unstable();
            found
        }
    }

    fn source(files: &[(&str, &[u8])]) -> Map {
        Map(files.iter().map(|(k, v)| (normalize(k), v.to_vec())).collect())
    }

    #[test]
    fn includes_breadth_first() {
        // a parent must be loaded before the section that inherits it: the ini reader stores a
        // section only when the next one of its file starts, so [root] comes from an include
        let src = source(&[
            (
                "configs/system.ltx",
                b"#include \"base.ltx\"\n#include \"Weapons\\weapons.ltx\"\n#include \"missing.ltx\"\n",
            ),
            ("configs/base.ltx", b"[root]\na = 1\n"),
            ("configs/weapons/weapons.ltx", b"#include \"..\\items\\knife.ltx\"\n[wpn]:root\nb = \xc0\n"),
            ("configs/items/knife.ltx", b"[knife]\nc = 3\n"),
        ]);
        let tree = load_tree(&src, SYSTEM_LTX, None, "no root").unwrap();
        assert_eq!(tree.files, 4);
        assert_eq!(tree.ltx.r_string("wpn", "a").unwrap(), "1");
        assert_eq!(tree.ltx.r_string("wpn", "b").unwrap(), "А");
        assert_eq!(tree.ltx.r_string("knife", "c").unwrap(), "3");
        assert!(matches!(tree.warnings.as_slice(), [LtxWarning::IncludeSkipped { .. }]));
    }

    #[test]
    fn the_games_own_overlays_are_laid_over_the_tree() {
        // a section only an overlay has is there, and one the tree has too takes the overlay's keys
        let src = source(&[
            ("configs/system.ltx", b"[actor]\nhealth = 1\n[base]\na = 1\n"),
            (
                "configs/dead_air_x64_pda3d_items.ltx",
                b"#include \"pda_more.ltx\"\n[pda_show_animator]:base\nb = 2\n",
            ),
            ("configs/pda_more.ltx", b"[pda_more]\nc = 3\n"),
            ("configs/dead_air_x64_animations.ltx", b"[da_hud_animations]\nhands = x\n"),
            ("configs/dead_air_x64_life.ltx", b"[life_zone]\nceiling_days = 63\n"),
            ("configs/engine/lightning.ltx", b"[engine_lightning]\nhidden_share = 0.4\n"),
            ("configs/engine/readme.txt", b"[engine_nothing]\n"),
        ]);
        let tree = load_tree(&src, SYSTEM_LTX, None, "no root").unwrap();
        assert_eq!(tree.ltx.r_string("pda_show_animator", "a").unwrap(), "1");
        assert_eq!(tree.ltx.r_string("pda_show_animator", "b").unwrap(), "2");
        assert_eq!(tree.ltx.r_string("pda_more", "c").unwrap(), "3");
        assert_eq!(tree.ltx.r_string("da_hud_animations", "hands").unwrap(), "x");
        assert_eq!(tree.ltx.r_string("life_zone", "ceiling_days").unwrap(), "63");
        assert_eq!(tree.ltx.r_string("engine_lightning", "hidden_share").unwrap(), "0.4");
        assert!(!tree.ltx.section_exist("engine_nothing"));
        assert_eq!(tree.ltx.r_string("actor", "health").unwrap(), "1");
        // another root takes no overlay
        let other = load_tree(&src, "configs\\pda_more.ltx", None, "no root").unwrap();
        assert!(!other.ltx.section_exist("pda_show_animator"));
    }

    #[test]
    fn a_key_the_game_sets_reaches_the_heirs_of_its_section() {
        let src = source(&[
            (
                "configs/system.ltx",
                b"[wpn_abakan]\nscope_zoom_factor = 1.8\n\
                  [wpn_abakan_hud]:wpn_abakan\nhud = 1\n\
                  [wpn_abakan_1p29]:wpn_abakan\nscope_zoom_factor = 6.5\n",
            ),
            ("configs/dead_air_x64_aim_zoom.ltx", b"[wpn_abakan]\nscope_zoom_factor = 1.1\n"),
            // the later file wins
            (
                "configs/dead_air_x64_lamps.ltx",
                b"[wpn_abakan]\nlight_by_torch = true\n[wpn_abakan_hud]\nhud = 2\n",
            ),
        ]);
        let tree = load_tree(&src, SYSTEM_LTX, None, "no root").unwrap();
        let read = |s: &str, k: &str| tree.ltx.r_string(s, k).unwrap().to_owned();
        assert_eq!(read("wpn_abakan", "scope_zoom_factor"), "1.1");
        assert_eq!(read("wpn_abakan_hud", "scope_zoom_factor"), "1.1");
        assert_eq!(read("wpn_abakan_hud", "light_by_torch"), "true");
        assert_eq!(read("wpn_abakan_hud", "hud"), "2");
        // a line of the heir's own holds
        assert_eq!(read("wpn_abakan_1p29", "scope_zoom_factor"), "6.5");
        // the key is the section's own word, and a copy in its heir
        let own = |s: &str, k: &str| tree.ltx.section(s).and_then(|s| s.get(k)).unwrap().own;
        assert!(own("wpn_abakan", "light_by_torch") && !own("wpn_abakan_hud", "light_by_torch"));
        let it = tree.ltx.section("wpn_abakan").and_then(|s| s.get("scope_zoom_factor")).unwrap();
        assert_eq!(&*tree.ltx.files()[it.file as usize], normalize("configs/dead_air_x64_aim_zoom.ltx"));
        assert_eq!(tree.files, 3);
    }

    #[test]
    fn a_section_the_game_lacks_is_not_made_for_its_keys() {
        let src = source(&[
            ("configs/system.ltx", b"[device_flashlight]\ncost = 1\n"),
            (
                "configs/dead_air_x64_lamps.ltx",
                b"[device_flashlight]\nlight_by_torch = true\n[device_glowstick]\nlight_by_torch = true\n",
            ),
        ]);
        let tree = load_tree(&src, SYSTEM_LTX, None, "no root").unwrap();
        assert_eq!(tree.ltx.r_string("device_flashlight", "light_by_torch").unwrap(), "true");
        assert!(!tree.ltx.section_exist("device_glowstick"));
        assert_eq!(tree.ltx.section_count(), 1);
    }

    #[test]
    fn a_missing_root_is_the_callers_error() {
        let src = source(&[]);
        assert_eq!(
            load_tree(&src, SYSTEM_LTX, None, "the linked game has no configs\\system.ltx").unwrap_err(),
            "the linked game has no configs\\system.ltx"
        );
    }

    #[test]
    fn include_cycles_are_read_once() {
        let src = source(&[
            ("configs/system.ltx", b"#include \"a.ltx\"\n[s]\n"),
            ("configs/a.ltx", b"#include \"system.ltx\"\n[t]\n"),
        ]);
        // the engine refuses the loop; discovery itself must end
        assert!(load_tree(&src, SYSTEM_LTX, None, "x").is_err());
    }
}
