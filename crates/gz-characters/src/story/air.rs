//! The stories a file stands among: those of the linked game, of the modules installed in it and
//! of the project, in the order the game reads them. A file that changes a story (`edit`) is
//! checked as the story it makes.

use std::sync::Arc;

use gz_base::text::game_order_key;
use gz_game::LifeRows;
use gz_luadata::{LuaDoc, Seg, Value, path::show};

use super::validate::{self, Issue, VALUE};

/// `edit` names a story that is not there.
pub const NOBODY: &str = "E139";
/// A name the story cannot have: another's, or one with a `/`.
pub const TAKEN: &str = "E140";
/// The changed story does not work any more.
pub const BROKEN: &str = "E141";
/// The game does not read the file, or a part of it.
pub const UNREAD: &str = "W144";

const EXTENSION: &str = ".storyasset";

/// Where a module's file stands for the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Among the module's own stories: `<module>/<name>`.
    Module,
    /// Under `gamedata\stories`: among the game's, by its name alone.
    Game,
    /// Elsewhere under `gamedata`, where the game looks for no stories.
    Nowhere,
}

impl Place {
    #[must_use]
    pub fn of(file: &str) -> Self {
        let file = file.replace('\\', "/").to_ascii_lowercase();
        match file.strip_prefix("gamedata/") {
            None => Place::Module,
            Some(rest) if rest.starts_with("stories/") => Place::Game,
            Some(_) => Place::Nowhere,
        }
    }
}

/// One story file as the others see it.
#[derive(Clone, Debug)]
pub struct Source {
    /// The module it is of; empty for the game's own.
    pub module: String,
    /// Its path in the module (the game's own: from `gamedata/` on).
    pub file: String,
    /// It is a file of the open project.
    pub own: bool,
    /// The story's name, the module's id included.
    pub name: String,
    /// The story it changes.
    pub edit: Option<String>,
    pub off: bool,
    pub value: Value,
    /// Its cast in the file's order.
    pub cast: Vec<String>,
}

impl Source {
    #[must_use]
    pub fn new(module: &str, file: &str, own: bool, doc: &LuaDoc) -> Self {
        let value = doc.value();
        let text =
            |key: &str| value.get(key).and_then(Value::as_str).filter(|s| !s.is_empty()).map(str::to_owned);
        let among_the_games = Place::of(file) == Place::Game;
        let name = text("id").unwrap_or_else(|| {
            let leaf = file.rsplit(['/', '\\']).next().unwrap_or(file);
            let stem = leaf.len().checked_sub(EXTENSION.len()).and_then(|n| leaf.get(..n)).unwrap_or(leaf);
            // the game knows the files of its own data by their names in small letters
            if among_the_games { stem.to_lowercase() } else { stem.to_owned() }
        });
        Self {
            module: module.to_owned(),
            file: file.replace('\\', "/"),
            own,
            name: if among_the_games { name } else { format!("{module}/{name}") },
            edit: text("edit"),
            off: value.get_bool("off", false),
            cast: doc.keys(&[Seg::key("cast")]).into_iter().map(|(name, _)| name.to_string()).collect(),
            value,
        }
    }

    /// Whether `name` is the story's. An installed module's files are listed in small letters.
    fn named(&self, name: &str) -> bool {
        if self.own { self.name == name } else { self.name.eq_ignore_ascii_case(name) }
    }

    fn is(&self, other: &Source) -> bool {
        self.own == other.own && self.module == other.module && self.file.eq_ignore_ascii_case(&other.file)
    }
}

/// What a story file is checked against.
#[derive(Clone, Default)]
pub struct Air {
    /// A game is linked: its stories are among `sources`.
    linked: bool,
    /// The project's module.
    module: String,
    rows: Option<Arc<LifeRows>>,
    /// Every story file, in the order the game reads them.
    sources: Vec<Arc<Source>>,
    /// The other modules the linked game holds.
    installed: Vec<String>,
}

impl Air {
    #[must_use]
    pub fn new(
        linked: bool,
        module: &str,
        rows: Option<Arc<LifeRows>>,
        mut sources: Vec<Arc<Source>>,
        installed: Vec<String>,
    ) -> Self {
        // what the project lays over a file of the game stands in its place
        let laid: Vec<String> = sources
            .iter()
            .filter(|s| s.own && Place::of(&s.file) == Place::Game)
            .map(|s| s.file.to_ascii_lowercase())
            .collect();
        sources.retain(|s| match Place::of(&s.file) {
            Place::Module => true,
            Place::Game => s.own || !laid.contains(&s.file.to_ascii_lowercase()),
            Place::Nowhere => false,
        });
        sources.sort_by_cached_key(|s| {
            let of_module = Place::of(&s.file) == Place::Module;
            (of_module, of_module && s.own, game_order_key(&s.file))
        });
        Self { linked, module: module.to_owned(), rows, sources, installed }
    }

    #[must_use]
    pub fn module(&self) -> &str {
        &self.module
    }

    /// The rows of the life of the world, the module's own among them; none without a game.
    #[must_use]
    pub fn rows(&self) -> Option<&LifeRows> {
        self.rows.as_deref()
    }

    /// What is wrong with a file of the project, as the game would read it among the others.
    #[must_use]
    pub fn check(&self, file: &Source) -> Vec<Issue> {
        let mut out = Vec::new();
        if Place::of(&file.file) == Place::Nowhere {
            out.push(Issue::new(
                UNREAD,
                Vec::new(),
                "the game reads no story here: one lies in any folder of the module outside gamedata, or under gamedata\\stories to stand among the game's",
            ));
        }
        for (key, what) in
            [("id", "is the name of the story"), ("edit", "is the name of the story it changes")]
        {
            let named = file.value.get(key).is_none_or(|v| v.as_str().is_some_and(|s| !s.is_empty()));
            if !named {
                out.push(Issue::new(VALUE, vec![Seg::key(key)], format!("'{key}' {what}")));
            }
        }
        if file.value.get("off").is_some_and(|v| !v.is_bool()) {
            out.push(Issue::new(VALUE, vec![Seg::key("off")], "'off' is true or false"));
        }
        match &file.edit {
            Some(name) => self.check_change(file, name, &mut out),
            // a file with a wrong `edit` is no story of its own
            None if file.value.has("edit") => {}
            None => self.check_story(file, &mut out),
        }
        out
    }

    fn check_story(&self, file: &Source, out: &mut Vec<Issue>) {
        if file.off {
            out.push(Issue::new(
                UNREAD,
                vec![Seg::key("off")],
                "the game does not take this story: `off = true` takes away the one `edit` names, and here is none",
            ));
            return;
        }
        if Place::of(&file.file) == Place::Game && file.name.contains('/') {
            out.push(Issue::new(TAKEN, vec![Seg::key("id")], "the name of a story has no '/' in it"));
        }
        let twin = |s: &&Arc<Source>| s.edit.is_none() && !s.off && !s.is(file) && s.named(&file.name);
        if let Some(twin) = self.sources.iter().find(twin) {
            let path = if file.value.has("id") { vec![Seg::key("id")] } else { Vec::new() };
            out.push(Issue::new(
                TAKEN,
                path,
                format!("there is another story '{}': {}", file.name, twin.file),
            ));
        }
        out.extend(validate::story(&file.value, &file.cast, self.rows.as_deref()));
    }

    fn check_change(&self, file: &Source, name: &str, out: &mut Vec<Issue>) {
        let wrong = |message: String| Issue::new(NOBODY, vec![Seg::key("edit")], message);
        let given: Vec<&str> = file
            .value
            .fields()
            .iter()
            .map(|(k, _)| k.as_str())
            .filter(|k| !matches!(*k, "story" | "edit" | "off" | "id"))
            .collect();
        match (file.off, given.is_empty()) {
            (true, false) => out.push(Issue::new(
                UNREAD,
                vec![Seg::key("off")],
                "the story is taken away: nothing else of this file is read",
            )),
            (false, true) => out.push(Issue::new(
                UNREAD,
                vec![Seg::key("edit")],
                "nothing is changed: give the fields that differ, or `off = true` to take the story away",
            )),
            _ => {}
        }
        let me = self.sources.iter().position(|s| s.is(file)).unwrap_or(self.sources.len());
        let base = self.sources.iter().position(|s| s.edit.is_none() && !s.off && s.named(name));
        let Some(at) = base else {
            match self.absent(name) {
                Some(message) => out.push(wrong(message)),
                // nobody here knows the story: what the file says is checked by itself
                None if !file.off => {
                    out.extend(validate::change(&file.value, &file.cast, self.rows.as_deref()));
                }
                None => {}
            }
            return;
        };
        let Some(story) = self.sources.get(at) else { return };
        if at > me {
            out.push(wrong(format!(
                "the game reads {} after this file: what changes a story comes after it, in the order of the paths",
                story.file
            )));
            return;
        }
        let gone = |s: &&Arc<Source>| s.own && s.off && !s.is(file) && s.edit.as_deref() == Some(name);
        if let Some(gone) = self.sources.iter().take(me).find(gone) {
            out.push(wrong(format!("{} takes the story '{name}' away before this file", gone.file)));
            return;
        }
        if !file.off {
            self.check_changed(file, name, at, me, out);
        }
    }

    /// Why the story `name` cannot be changed; none when it may be there and is not known here.
    fn absent(&self, name: &str) -> Option<String> {
        let Some((module, story)) = name.split_once('/') else {
            let own = format!("{}/{name}", self.module);
            let hint = if self.sources.iter().any(|s| s.edit.is_none() && s.named(&own)) {
                format!(": the module's own is called '{own}'")
            } else {
                String::new()
            };
            return self.linked.then(|| format!("the linked game has no story '{name}'{hint}"));
        };
        if module == self.module {
            return Some(format!("this module has no story '{story}'"));
        }
        let known = self.installed.iter().any(|m| m.eq_ignore_ascii_case(module));
        known.then(|| format!("the module '{module}' the linked game holds has no story '{story}'"))
    }

    /// The story at `at` with every change the project makes to it: what is wrong with a field
    /// this file gives is this file's, and so is what the change breaks in the story.
    fn check_changed(&self, file: &Source, name: &str, at: usize, me: usize, out: &mut Vec<Issue>) {
        let Some(story) = self.sources.get(at) else { return };
        let (mut value, mut cast) = (story.value.clone(), story.cast.clone());
        // the fields the changes give, and whether this file is the last to give each
        let mut given: Vec<(String, bool)> = Vec::new();
        let mut lay = |s: &Source, mine: bool| {
            for (key, v) in s.value.fields().iter().filter(|(k, _)| k != "edit" && k != "story") {
                value.set(key, v.clone());
                given.retain(|(k, _)| k.as_str() != key.as_str());
                given.push((key.to_string(), mine));
                if key == "cast" {
                    cast.clone_from(&s.cast);
                }
            }
        };
        for (i, s) in self.sources.iter().enumerate().skip(at + 1) {
            if i == me {
                lay(file, true);
            } else if s.own && !s.off && s.edit.as_deref() == Some(name) {
                lay(s, false);
            }
        }
        if me >= self.sources.len() {
            lay(file, true);
        }

        let rows = self.rows.as_deref();
        let before = validate::story(&story.value, &story.cast, rows);
        for issue in validate::story(&value, &cast, rows) {
            let field = issue.path.first().and_then(|seg| match seg {
                Seg::Key(key) => given.iter().find(|(k, _)| k.as_str() == key.as_str()),
                _ => None,
            });
            match field {
                Some((_, true)) => out.push(issue),
                // another file's to say
                Some((_, false)) => {}
                None if issue.code.starts_with('E') && !before.contains(&issue) => {
                    let place = show(&issue.path);
                    let colon = if place.is_empty() { "" } else { ": " };
                    out.push(Issue::new(
                        BROKEN,
                        vec![Seg::key("edit")],
                        format!(
                            "with this change the story '{name}' no longer works: {place}{colon}{}",
                            issue.message
                        ),
                    ));
                }
                None => {}
            }
        }
    }
}
