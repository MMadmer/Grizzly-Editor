//! Reading the stories a check needs: the linked game's and its modules', once per state of the
//! game; the project's, each once per state of its file; the rows of the life of the world, once
//! per tree of the configs.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};
use std::time::SystemTime;

use gz_base::{RelPath, Rev};
use gz_editor::{CmdError, Editor};
use gz_game::version::{GameWords, LINKED_GAME, game_version, words};
use gz_game::{ComposedConfigs, GameLink, LifeRows};
use gz_ltx::Ltx;
use gz_luadata::{Limits, LuaDoc, Value};
use gz_mod::ManifestService;
use gz_project::{AssetKind, EntryKind, Project};
use gz_vfs::GameFiles;
use parking_lot::Mutex;
use rustc_hash::FxHashMap;

use super::air::{Air, Source};

const EXTENSION: &str = "storyasset";

/// The state of a file: the module it was read for, its size and its time.
type Stamp = (String, u64, Option<SystemTime>);

/// What the linked game holds.
#[derive(Default)]
struct Installed {
    sources: Vec<Arc<Source>>,
    modules: Vec<String>,
}

/// A file of the project as it was read last; none when it has no story in it.
type Read = (Stamp, Option<Arc<Source>>);

/// What is kept between two checks (`session.services`).
#[derive(Default)]
struct Shelf {
    game: Mutex<Option<(Rev, Arc<Installed>)>>,
    own: Mutex<FxHashMap<String, Read>>,
    rows: Mutex<Option<(Weak<Ltx>, Arc<LifeRows>)>>,
}

/// A story file as the game takes it; none for one it leaves out unread.
fn source(module: &str, file: &str, own: bool, bytes: &[u8]) -> Option<Arc<Source>> {
    let doc = LuaDoc::parse_with(std::str::from_utf8(bytes).ok()?, "", Limits::asset()).ok()?;
    let version = doc.value().get(AssetKind::Story.header()).and_then(Value::as_number)?;
    let newest = f64::from(AssetKind::Story.version());
    (1.0..=newest).contains(&version).then(|| Arc::new(Source::new(module, file, own, &doc)))
}

impl Shelf {
    fn installed(&self, files: &GameFiles, rev: Rev) -> Arc<Installed> {
        let mut kept = self.game.lock();
        if let Some((of, found)) = &*kept
            && *of == rev
        {
            return found.clone();
        }
        let mut found = Installed::default();
        for f in files.find("stories", EXTENSION) {
            let read = files.read_ref(f).ok();
            found.sources.extend(read.and_then(|b| source("", &format!("gamedata/{}", f.path), false, &b)));
        }
        for module in files.modules() {
            found.modules.push(module.id.clone());
            let stories = module.iter().filter(|f| {
                f.name().rsplit_once('.').is_some_and(|(_, ext)| ext.eq_ignore_ascii_case(EXTENSION))
            });
            for f in stories {
                let read = std::fs::read(module.dir.join(f.path)).ok();
                found.sources.extend(read.and_then(|b| source(&module.id, f.path, false, &b)));
            }
        }
        let found = Arc::new(found);
        *kept = Some((rev, found.clone()));
        found
    }

    fn own(&self, root: &Path, rel: &RelPath, stamp: Stamp) -> Option<Arc<Source>> {
        let key = rel.as_str().to_owned();
        let kept = self.own.lock().get(&key).filter(|(of, _)| *of == stamp).map(|(_, found)| found.clone());
        if let Some(found) = kept {
            return found;
        }
        let read = std::fs::read(rel.to_fs(root)).ok();
        let found = read.and_then(|b| source(&stamp.0, rel.as_str(), true, &b));
        self.own.lock().insert(key, (stamp, found.clone()));
        found
    }

    fn rows(&self, tree: &Arc<Ltx>) -> Arc<LifeRows> {
        let mut kept = self.rows.lock();
        if let Some((of, rows)) = &*kept
            && of.upgrade().is_some_and(|live| Arc::ptr_eq(&live, tree))
        {
            return rows.clone();
        }
        let rows = Arc::new(LifeRows::read(tree));
        *kept = Some((Arc::downgrade(tree), rows.clone()));
        rows
    }
}

/// What the stories of the open project are checked against, as the files are now.
pub async fn air(editor: &Arc<Editor>) -> Result<Air, CmdError> {
    let (session, project) = Project::of(editor)?;
    let shelf = session.services.get_or_init(Shelf::default);
    let manifest = ManifestService::of_session(editor, &session).await?.snapshot();
    let (module, exclude) =
        manifest.manifest().map(|m| (m.id.clone(), m.exclude.clone())).unwrap_or_default();

    let (mut game, mut configs) = (None, None);
    if let Ok(link) = GameLink::of(editor)
        && let Ok(snapshot) = link.snapshot().await
    {
        game = Some(snapshot);
        // the configs a game with the module would read, so that its own rows count
        configs = match ComposedConfigs::get(editor).await {
            Some(tree) => Some(tree),
            None => link.configs().await.ok(),
        };
    }

    project.tree.refresh().await;
    let tree = project.tree.snapshot();
    let root = PathBuf::from(project.root());
    Ok(editor
        .exec
        .io(move || {
            let rows = configs.map(|c| shelf.rows(&c));
            let linked = game.is_some();
            let found = game.map(|(files, rev)| shelf.installed(&files, rev)).unwrap_or_default();
            // the module's last installed build is not another module
            let other = |id: &str| !id.eq_ignore_ascii_case(&module);
            let mut sources: Vec<Arc<Source>> =
                found.sources.iter().filter(|s| s.module.is_empty() || other(&s.module)).cloned().collect();
            for rel in tree.files_with_extension(EXTENSION) {
                if gz_mod::outside_build(&exclude, rel.as_str()) {
                    continue;
                }
                let state = match tree.entry(&rel).map(|e| &e.kind) {
                    Some(EntryKind::File { size, modified, .. }) => (*size, *modified),
                    _ => continue,
                };
                sources.extend(shelf.own(&root, &rel, (module.clone(), state.0, state.1)));
            }
            let installed = found.modules.iter().filter(|id| other(id)).cloned().collect();
            Air::new(linked, &module, rows, sources, installed)
        })
        .await)
}

/// What a module with stories is told of a linked game that keeps no life of the world.
pub async fn no_life(editor: &Arc<Editor>) -> Option<String> {
    let game = Project::of(editor).ok()?.1.game_root();
    if game.trim().is_empty() {
        return None;
    }
    let known = GameWords::of(editor);
    editor
        .exec
        .io(move || {
            let game = PathBuf::from(game);
            (!known.states(&game, &LINKED_GAME, words::LIFE))
                .then(|| no_life_warning(game_version(&game, &LINKED_GAME).as_deref()))
        })
        .await
}

fn no_life_warning(version: Option<&str>) -> String {
    format!(
        "The linked game{} does not state {}: it reads no stories, and nobody writes what the module's say.",
        version.map(|v| format!(" ({v})")).unwrap_or_default(),
        words::LIFE
    )
}
