//! A story of the air (`*.storyasset`, `story = 1`): what people of the game's world write to each
//! other over their PDAs - who takes part, when it fits, every line in every language, what each
//! changes and what others may do because of it. The game reads the file as it is, from any folder
//! of a module; the editor makes nothing of it and says what the game would leave it out for. The
//! format is `docs/assets/STORY.md`; the authority is the game's reader (`run/life_stories`).
//!
//! - [`names`] - the names of the format, one list for the check and the reference.
//! - [`validate`] - [`validate::story`]: a whole story, every problem at its path;
//!   [`validate::change`]: the fields a file changes in a story that is not at hand.
//! - [`graph`], [`edit`] - the story as cards and the ways between them, and what is done to its text
//!   there: the editor's window shows the same file so.
//! - [`air`] - [`air::Air`]: the stories a file stands among. A file with `edit` is checked as the
//!   story it makes of the one it names.

pub mod air;
pub mod edit;
pub mod graph;
pub mod names;
mod shelf;
#[cfg(test)]
mod tests;
pub mod validate;

use std::path::Path;
use std::sync::Arc;

use futures::future::BoxFuture;
use gz_asset::{AssetFile, KindOps, Kinds};
use gz_base::{Problem, RelPath, Severity};
use gz_build::{BuildCheck, BuildChecks, BuildWalk, FileFrom};
use gz_editor::{Editor, ProjectSession};
use gz_game::LifeRows;
use gz_project::{AssetKind, AssetTemplates, TemplateKind};

use air::{Air, Source};
use validate::Issue;

/// The story format: what it is for, an example, every field.
const STORY_MD: &str = include_str!("../../../../docs/assets/STORY.md");

/// What the build says while the stories' check runs.
const STAGE: &str = "Checking the stories";

/// The linked game keeps no life of the world.
const NO_LIFE: &str = "W145";

/// A new story: a call for help with one answer, a line put together of a part.
const TEMPLATE: &str = r#"-- What people of the game's world write to each other over their PDAs. Here somebody is attacked
-- and calls, a friend answers, and whoever stands by him in the fight, the player too, is paid.
-- `Grizzly-Cmd.exe reference story` lists every field and every name.
return {
  story = 1,
  call = "attacked",
  -- a fifth of the money he has with him
  pay = 20,
  loud = 60,
  rest = "1d",

  -- the first of the cast writes the first line; the friend is looked for when his line is due
  cast = {
    asker = {},
    friend = { later = true, tie = { asker = 20 } },
  },

  -- a line puts a part in by `$plea`; people of a faction named here say it in their own words
  parts = {
    plea = {
      rus = { "Кто рядом, выручайте.", "Помогите, кто слышит." },
      eng = { "Anybody near, help me out.", "Help, whoever hears me." },
      bandit = { rus = "Братва, подтягивайтесь.", eng = "Brothers, get over here." },
    },
  },

  lines = {
    -- a list of lines: the first that fits is said
    {
      {
        when = { by = "beast" },
        rus = "Зверьё прёт $place, патроны кончаются. $plea Заплачу $money.",
        eng = "Beasts are coming at me $place, I am running out of rounds. $plea I will pay $money.",
      },
      {
        rus = "Меня зажали $place, головы не поднять. $plea Заплачу $money.",
        eng = "I am pinned down $place, cannot raise my head. $plea I will pay $money.",
      },
    },
    {
      who = "friend", to = "asker", after = { "1m", "5m" },
      rus = "$asker.first, держись. Не высовывайся.",
      eng = "$asker.first, hold on. Keep your head down.",
      does = { { "tie", "asker", "friend", 4 } },
    },
  },

  coming = { rus = "Слышу стрельбу. Иду к тебе.", eng = "I hear the shots. On my way to you." },
  met = {
    rus = "Отбились. $helper, я твой должник.",
    eng = "We fought them off. $helper, I owe you.",
    does = { { "bond", "asker", "helper", "debtor" } },
  },
  nobody = { rus = "Понятно. Каждый сам за себя.", eng = "I see. Every man for himself." },

  face = { rus = "Ты вовремя. Ещё немного, и всё.", eng = "Just in time. A little more and I was done." },
  thanks = { rus = "Держи, как обещал. Выручил.", eng = "Here, as I promised. You saved me." },
}
"#;

/// What the stories hang on the editor: the `file.create` template, the build's check, the kind of
/// `gz-asset`.
pub fn install(editor: &Editor) {
    AssetTemplates::of(editor).provide(TemplateKind::Story, |_| Ok(TEMPLATE.as_bytes().to_vec()));
    BuildChecks::of(editor).add(Arc::new(StoriesCheck));
    let kinds = Kinds::of(editor);
    kinds.add(kind());
    kinds.covers_build_stage(STAGE);
}

/// The story kind of `gz-asset`. A field the game does not know is an error of the check, never a
/// key that is kept: the game leaves such a file out.
#[must_use]
pub fn kind() -> KindOps {
    let mut k = KindOps::of(AssetKind::Story);
    k.reference_doc = "docs/assets/STORY.md";
    k.check = check;
    k.reference = |ed| {
        Box::pin(async move {
            let rows = shelf::air(&ed).await.ok().and_then(|air| air.rows().cloned());
            format!("{STORY_MD}{}", names_text(rows.as_ref()))
        })
    };
    k
}

/// The full lists of the names, as the check has them, and the rows of the linked game.
#[must_use]
pub fn names_text(rows: Option<&LifeRows>) -> String {
    let coded = |all: &[&str]| all.iter().map(|n| format!("`{n}`")).collect::<Vec<_>>().join(", ");
    let mut out = String::from("\n## Every name\n\n| Where | Names |\n|---|---|\n");
    for (place, all) in names::LISTS {
        out.push_str(&format!("| {place} | {} |\n", coded(all)));
    }
    out.push_str("\n## Every deed of `does`\n\n| Deed | Changes |\n|---|---|\n");
    for deed in names::DEEDS {
        out.push_str(&format!("| `{}` | {} |\n", deed.form, deed.changes));
    }
    let Some(rows) = rows.filter(|r| r.there) else {
        out.push_str(
            "\nCommunities (`faction`), callings (`calling`) and dreams (`dream`) are rows of the linked game's configs: open a project with a game that keeps the life of the world to see them.\n",
        );
        return out;
    };
    out.push_str("\n## What the linked game adds\n\n| Where | Names |\n|---|---|\n");
    for (place, all) in
        [("`faction`", &rows.communities), ("`calling`", &rows.callings), ("`dream`", &rows.dreams)]
    {
        let all: Vec<&str> = all.iter().map(String::as_str).collect();
        out.push_str(&format!("| {place} | {} |\n", coded(&all)));
    }
    out
}

/// The problems of a file, each at its place, in the file's order.
fn problems(air: &Air, file: &AssetFile) -> Vec<Problem> {
    let source = Source::new(air.module(), file.path.as_str(), true, &file.doc);
    let placed = |issue: Issue| {
        let problem = Problem::new(issue.code, issue.severity(), issue.message);
        if issue.path.is_empty() { file.place_head(problem) } else { file.place(problem, &issue.path) }
    };
    let mut out: Vec<Problem> = air.check(&source).into_iter().map(placed).collect();
    out.sort_by_key(|p| (p.line, p.column));
    out
}

/// The rows of the linked game a story names, for a form to offer.
#[derive(Clone, Debug, Default)]
pub struct Known {
    pub factions: Vec<String>,
    pub callings: Vec<String>,
    pub dreams: Vec<String>,
    /// The languages the texts of the module are in.
    pub languages: Vec<String>,
}

/// The problems of a story as it is typed, before it is saved, and the names it may use.
pub async fn check_text(ed: &Arc<Editor>, rel: &RelPath, text: String) -> (Vec<Problem>, Known) {
    let (Ok(session), Ok(air)) = (ed.project(), shelf::air(ed).await) else { return Default::default() };
    let mut known = air.rows().map_or_else(Known::default, |rows| Known {
        factions: rows.communities.clone(),
        callings: rows.callings.clone(),
        dreams: rows.dreams.clone(),
        languages: Vec::new(),
    });
    known.languages = gz_game::Languages::of_texts(ed);
    let (abs, rel) = (session.fs(rel), rel.clone());
    let found = ed.exec.cpu(move || match gz_asset::read_text(&Arc::new(kind()), rel, abs, &text, &[]) {
        Err(failure) => vec![*failure.problem],
        Ok(file) => file.notes.iter().cloned().chain(problems(&air, &file)).collect(),
    });
    (found.await, known)
}

fn check(ed: Arc<Editor>, file: Arc<AssetFile>) -> BoxFuture<'static, Vec<Problem>> {
    Box::pin(async move {
        let Ok(air) = shelf::air(&ed).await else { return Vec::new() };
        let mut out = problems(&air, &file);
        out.extend(shelf::no_life(&ed).await.map(|why| file.place_head(Problem::warning(NO_LIFE, why))));
        out
    })
}

/// What stops a build: every error of every story it ships, a line each. Blocking.
fn build_errors(air: &Air, root: &Path, files: &[RelPath]) -> Vec<Problem> {
    let ops = Arc::new(kind());
    let mut out = Vec::new();
    for rel in files {
        let abs = rel.to_fs(root);
        let found = match std::fs::read_to_string(&abs) {
            Err(e) => vec![Problem::error("E100", gz_base::io_reason(&e))],
            Ok(text) => match gz_asset::read_text(&ops, rel.clone(), abs, &text, &[]) {
                Err(failure) => vec![*failure.problem],
                Ok(file) => file.notes.iter().cloned().chain(problems(air, &file)).collect(),
            },
        };
        out.extend(found.into_iter().filter(|p| p.severity == Severity::Error).map(|p| {
            let line = p.line.map(|n| format!(" line {n}:")).unwrap_or_default();
            Problem::error(p.code, format!("{rel}:{line} {}", p.message))
        }));
    }
    out
}

/// The game leaves out a story with a fault, whole: a module that ships one does not say what its
/// author wrote, so an error stops the build.
struct StoriesCheck;

impl BuildCheck for StoriesCheck {
    fn stage(&self) -> &'static str {
        STAGE
    }

    fn check(
        &self,
        editor: Arc<Editor>,
        session: Arc<ProjectSession>,
        walk: Arc<BuildWalk>,
    ) -> BoxFuture<'static, Vec<Problem>> {
        Box::pin(async move {
            let ops = kind();
            let files: Vec<RelPath> = walk
                .files
                .iter()
                .filter(|f| f.from == FileFrom::Project && ops.owns(f.rel.file_name()))
                .map(|f| f.rel.clone())
                .collect();
            if files.is_empty() {
                return Vec::new();
            }
            let Ok(air) = shelf::air(&editor).await else { return Vec::new() };
            let root = session.root.clone();
            let mut out = editor.exec.io(move || build_errors(&air, &root, &files)).await;
            out.extend(shelf::no_life(&editor).await.map(|why| Problem::warning(NO_LIFE, why)));
            out
        })
    }
}
