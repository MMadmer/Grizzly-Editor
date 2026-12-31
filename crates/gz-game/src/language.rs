//! The languages of the game's texts (the game's `LOCALIZATION.md`): a folder of
//! `configs\text` with string tables in it is a language, its `language.ltx` says what it is called,
//! its code, the code page its texts are in the game and the language that stands in for what it
//! lacks. A module brings one the same way, or a part of one. Nothing here is a list of languages the
//! editor allows: [`KNOWN`] is what the game takes for a folder that describes itself with nothing.
//!
//! - [`Language`]: a description read ([`Language::read`]) and written ([`Language::text`]).
//! - [`Languages`]: the languages of the linked game and of the open project.
//! - [`check_description`], [`check_table`]: the problems `T040`..`T045` of a `language.ltx` and of a
//!   string table.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use std::sync::Arc;

use futures::future::BoxFuture;
use gz_base::text::CodePage;
use gz_base::{Problem, RelPath, Rev};
use gz_editor::Editor;
use gz_ltx::{LtxDoc, quote, unquote};
use gz_project::{EntryKind, FileTree, Project};
use gz_query::Query;
use gz_vfs::GameFiles;

use crate::service::GameLink;
use crate::version;

/// The description of a language in its folder.
pub const FILE: &str = "language.ltx";
/// Where the folders of a project's languages are.
pub const FOLDER: &str = "gamedata/configs/text";
/// The version of the game that reads a `language.ltx` and the encoding a string table states.
/// An older one takes every text for windows-1251.
pub const SINCE: (u32, u32, u32) = (1, 7, 0);
/// How long the name of a language may be: a text of an asset is keyed by it.
pub const NAME_LIMIT: usize = 16;

const SECTION: &str = "language";
const KEYS: [&str; 7] = ["name", "code", "code_page", "base", "font_prefix", "font", "keyboard"];

/// A line of a description that is not read, or says what the game does not know.
pub const BAD_LINE: &str = "T040";
/// The base of a language that is not there.
pub const NO_BASE: &str = "T041";
/// A text with characters the code page of its language lacks.
pub const LACKS: &str = "T042";
/// What the linked game is too old for.
pub const TOO_OLD: &str = "T043";
/// A folder no text of an asset can be keyed by.
pub const BAD_FOLDER: &str = "T044";
/// A string table that says another code page than the one the game reads it in.
pub const OTHER_PAGE: &str = "T045";

/// A folder of `configs\text` that holds the descriptions of maps and no language.
const MAPS: &str = "map_desc";
/// The strings of the game's program, by the names of the file: a folder with nothing else in it was
/// made by the game and is no language.
const OF_THE_PROGRAM: [&str; 2] = ["grizzly.xml", "openxray.xml"];

/// The rows of the keyboard on the screen, and the characters of one.
const KEYBOARD: (usize, usize) = (4, 12);

/// A folder of the games of the series: what it is without a `language.ltx`.
#[derive(Clone, Copy, Debug)]
pub struct Known {
    pub folder: &'static str,
    /// The language in itself.
    pub name: &'static str,
    /// The language in English, for a list the author picks from.
    pub english: &'static str,
    pub code: &'static str,
    pub page: CodePage,
    pub base: &'static str,
}

const fn known(
    folder: &'static str,
    name: &'static str,
    english: &'static str,
    code: &'static str,
    page: CodePage,
    base: &'static str,
) -> Known {
    Known { folder, name, english, code, page, base }
}

/// The folders the games of the series have used, as the game has them. A language of two folders has
/// the one to make first.
pub const KNOWN: [Known; 14] = [
    known("rus", "Русский", "Russian", "ru", CodePage::Cp1251, "eng"),
    known("eng", "English", "English", "en", CodePage::Cp1251, "rus"),
    known("ukr", "Українська", "Ukrainian", "uk", CodePage::Cp1251, "rus"),
    known("bel", "Беларуская", "Belarusian", "be", CodePage::Cp1251, "rus"),
    known("pol", "Polski", "Polish", "pl", CodePage::Cp1250, "eng"),
    known("cze", "Čeština", "Czech", "cs", CodePage::Cp1250, "eng"),
    known("hun", "Magyar", "Hungarian", "hu", CodePage::Cp1250, "eng"),
    known("ger", "Deutsch", "German", "de", CodePage::Cp1252, "eng"),
    known("fra", "Français", "French", "fr", CodePage::Cp1252, "eng"),
    known("ita", "Italiano", "Italian", "it", CodePage::Cp1252, "eng"),
    known("spa", "Español", "Spanish", "es", CodePage::Cp1252, "eng"),
    known("por", "Português", "Portuguese", "pt", CodePage::Cp1252, "eng"),
    known("ru", "Русский", "Russian", "ru", CodePage::Cp1251, "rus"),
    known("deu", "Deutsch", "German", "de", CodePage::Cp1252, "eng"),
];

/// The languages of [`KNOWN`] a project may still be given: neither `there` nor there under another
/// folder.
pub fn to_offer(there: &[Listed]) -> impl Iterator<Item = &'static Known> {
    KNOWN.iter().enumerate().filter_map(|(n, k)| {
        let taken = there.iter().any(|l| l.language.folder == k.folder || l.language.code == k.code);
        let second = KNOWN.iter().take(n).any(|first| first.code == k.code);
        (!taken && !second).then_some(k)
    })
}

/// What the game knows of a language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Language {
    /// Its folder: what the game's setting of the language holds, the key of a text of an asset.
    pub folder: String,
    /// How the options call it.
    pub name: String,
    /// BCP 47.
    pub code: String,
    /// What its texts are in the game.
    pub page: CodePage,
    /// The language whose text stands where this one has none.
    pub base: String,
    /// A `language.ltx` says it.
    pub described: bool,
}

impl Language {
    /// What the game takes a folder without a description for.
    #[must_use]
    pub fn of_folder(folder: &str) -> Self {
        let folder = folder.to_ascii_lowercase();
        let known = KNOWN.iter().find(|k| k.folder == folder);
        Self {
            name: known.map_or_else(|| folder.clone(), |k| k.name.to_owned()),
            code: known.map_or("en", |k| k.code).to_owned(),
            page: known.map_or(CodePage::Cp1251, |k| k.page),
            base: known.map_or("eng", |k| k.base).to_owned(),
            described: false,
            folder,
        }
    }

    /// The language with the description `text` over what its folder says; a key left out, or one
    /// with a value the game does not know, changes nothing.
    #[must_use]
    pub fn with_description(self, text: &str) -> Self {
        let doc = LtxDoc::parse(text);
        let said =
            |key: &str| doc.get(SECTION, key).map(|v| unquote(v).trim().to_owned()).filter(|v| !v.is_empty());
        let mut out = Self { described: true, ..self };
        if let Some(name) = said("name") {
            out.name = name;
        }
        if let Some(code) = said("code") {
            out.code = code;
        }
        if let Some(page) = said("code_page").as_deref().and_then(CodePage::parse) {
            out.page = page;
        }
        // an empty one says that the language has none
        if let Some(base) = doc.get(SECTION, "base") {
            out.base = unquote(base).trim().to_ascii_lowercase();
        }
        out
    }

    /// The language of a folder with the description `text`.
    #[must_use]
    pub fn read(folder: &str, text: &str) -> Self {
        Self::of_folder(folder).with_description(text)
    }

    /// The description as a file.
    #[must_use]
    pub fn text(&self) -> String {
        format!(
            "[{SECTION}]\r\nname       = {}\r\ncode       = {}\r\ncode_page  = {}\r\nbase       = {}\r\n",
            quote(&self.name),
            quote(&self.code),
            self.page.id(),
            self.base
        )
    }
}

/// Whether a folder may be a language a text of an asset is keyed by: the letters `a`-`z`, at most
/// [`NAME_LIMIT`] of them.
#[must_use]
pub fn is_language_key(folder: &str) -> bool {
    (1..=NAME_LIMIT).contains(&folder.len()) && folder.bytes().all(|b| b.is_ascii_lowercase())
}

/// Whether a game of this version reads a language's description and the encodings of its texts. A
/// game that says no version is not judged.
#[must_use]
pub fn reads_languages(game: Option<&str>) -> bool {
    game.is_none_or(|v| version::at_least(v, SINCE))
}

/// A language as the linked game and the project have it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub language: Language,
    /// The linked game has a folder of it.
    pub game: bool,
    /// The project has one.
    pub project: bool,
}

/// The code pages the game writes the texts of the assets in, each language in its own.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Pages {
    of: Vec<(String, CodePage)>,
    /// The linked game is older than [`SINCE`]: every text is windows-1251 there.
    old: bool,
}

impl Pages {
    fn new(all: &[Listed], game: Option<&str>) -> Self {
        let of = all.iter().map(|l| (l.language.folder.clone(), l.language.page)).collect();
        Self { of, old: !reads_languages(game) }
    }

    /// What a check of the texts by these pages is good for.
    #[must_use]
    pub fn rev(&self) -> Rev {
        let mut hash = DefaultHasher::new();
        self.hash(&mut hash);
        Rev(hash.finish())
    }

    /// The page of the texts keyed by `folder`; of a language nobody brings, what its folder says.
    #[must_use]
    pub fn page(&self, folder: &str) -> CodePage {
        if self.old {
            return CodePage::Cp1251;
        }
        let there = self.of.iter().find(|(f, _)| f.eq_ignore_ascii_case(folder));
        there.map_or_else(|| Language::of_folder(folder).page, |(_, page)| *page)
    }
}

/// The languages of the open project (`session.services`).
pub struct Languages {
    list: Query<(), Vec<Listed>>,
}

impl Languages {
    /// Every language of the linked game and of the project: `rus` and `eng` first, the rest by
    /// name. Without a game, the two and the project's.
    pub async fn of(editor: &Editor) -> Arc<Vec<Listed>> {
        let Ok((session, project)) = Project::of(editor) else { return Arc::default() };
        let keep = session.services.get_or_init(|| Languages { list: Query::new(editor.exec.clone()) });
        let tree = project.tree.snapshot();
        let game = match GameLink::of(editor) {
            Ok(link) => link.snapshot().await.ok(),
            Err(_) => None,
        };
        let rev = tree.rev().mix(game.as_ref().map_or(Rev::ZERO, |(_, rev)| *rev));
        let (files, root) = (game.map(|(files, _)| files), session.root.clone());
        let exec = editor.exec.clone();
        keep.list
            .fresh(&(), rev, move || exec.io_pool().install(|| listed(files.as_deref(), &tree, &root)))
            .await
    }

    /// What the texts of the project's assets become in the linked game.
    pub async fn pages(editor: &Editor) -> Pages {
        Pages::new(&Self::of(editor).await, linked_version(editor).await.as_deref())
    }

    /// The languages the linked game asks for a text, in their order ([`order`]). One older than
    /// [`SINCE`] is asked for `folder` alone: what stands in is in its scripts.
    pub async fn order(editor: &Editor, folder: &str) -> Vec<String> {
        if !reads_languages(linked_version(editor).await.as_deref()) {
            return vec![folder.to_owned()];
        }
        order(folder, &Self::of(editor).await)
    }

    /// The languages a form shows a text in: `rus` and `eng`, which every text of a module has, then
    /// those the project brings. Of the tree the project keeps in memory: a frame may ask.
    #[must_use]
    pub fn of_texts(editor: &Editor) -> Vec<String> {
        let own = Project::of(editor).map(|(_, p)| project_folders(&p.tree.snapshot())).unwrap_or_default();
        with_others(own.iter().map(|n| n.to_ascii_lowercase()).filter(|n| is_language_key(n)))
    }
}

/// The version of the linked game; `None` without one, or when it says none.
pub(crate) async fn linked_version(editor: &Editor) -> Option<String> {
    match GameLink::of(editor) {
        Ok(link) => link.game_version().await,
        Err(_) => None,
    }
}

/// In what order the game asks the languages for a text: this one, its base and the base's own, the
/// two of the game itself with theirs, then any other.
#[must_use]
pub fn order(folder: &str, all: &[Listed]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let own = ["eng", "rus"].map(str::to_owned);
    let rest = all.iter().map(|l| l.language.folder.clone());
    for start in std::iter::once(folder.to_owned()).chain(own).chain(rest) {
        let mut next = start;
        while !next.is_empty() && !out.contains(&next) {
            let there = all.iter().find(|l| l.language.folder == next);
            let base = there.map_or_else(|| Language::of_folder(&next).base, |l| l.language.base.clone());
            out.push(std::mem::replace(&mut next, base));
        }
    }
    out
}

/// `rus`, `eng`, then `others`, each once.
#[must_use]
pub fn with_others(others: impl IntoIterator<Item = String>) -> Vec<String> {
    let mut out = vec!["rus".to_owned(), "eng".to_owned()];
    for other in others {
        if !out.contains(&other) {
            out.push(other);
        }
    }
    out
}

/// The folders of languages a project has, as written.
fn project_folders(tree: &FileTree) -> Vec<String> {
    let Ok(under) = RelPath::new(FOLDER) else { return Vec::new() };
    let Some(folders) = tree.dir(&under) else { return Vec::new() };
    let names = folders.subdirs().map(|e| e.name.to_string());
    names.filter(|name| !name.eq_ignore_ascii_case(MAPS)).collect()
}

/// Whether a file of a folder of texts is a string table of the game or of a mod.
fn is_table(name: &str) -> bool {
    name.ends_with(".xml") && !OF_THE_PROGRAM.contains(&name)
}

/// The files of a folder of texts the linked game has.
fn game_files(files: &GameFiles, folder: &str) -> Vec<String> {
    let there = files.list(&format!("configs/text/{folder}")).into_iter();
    there
        .filter_map(|e| match e {
            gz_vfs::Listed::File(f) => Some(f.name().to_owned()),
            gz_vfs::Listed::Dir(_) => None,
        })
        .collect()
}

fn listed(files: Option<&GameFiles>, tree: &FileTree, root: &Path) -> Vec<Listed> {
    let own = project_folders(tree);
    let of_game: Vec<String> = files
        .map(|f| {
            f.list("configs/text")
                .into_iter()
                .filter_map(|e| match e {
                    gz_vfs::Listed::Dir(name) => Some(name.to_owned()),
                    gz_vfs::Listed::File(_) => None,
                })
                .filter(|name| name != MAPS && game_files(f, name).iter().any(|n| is_table(n)))
                .collect()
        })
        .unwrap_or_default();
    let mut names = with_others(of_game.iter().cloned().chain(own.iter().map(|n| n.to_ascii_lowercase())));
    if let Some(rest) = names.get_mut(2..) {
        rest.sort_unstable();
    }
    names
        .into_iter()
        .map(|folder| {
            let mine = own.iter().find(|n| n.eq_ignore_ascii_case(&folder));
            // a file of the module comes over the game's of the same name
            let read = |name: &str| {
                mine.and_then(|m| gz_editor::fsx::read_opt(&root.join(FOLDER).join(m).join(name)).ok()?)
                    .or_else(|| files?.read(&format!("configs/text/{folder}/{name}")).ok())
            };
            let mut language = Language::of_folder(&folder);
            if !KNOWN.iter().any(|k| k.folder == folder)
                && let Some(page) = page_of_tables(files, tree, &folder, &read)
            {
                language.page = page;
            }
            if let Some(said) = read(FILE) {
                language = language.with_description(&gz_base::text::decode_guess(&said));
            }
            Listed { language, game: of_game.contains(&folder), project: mine.is_some() }
        })
        .collect()
}

/// The code page of a folder nobody knows: the one the first of its tables that says any says.
fn page_of_tables(
    files: Option<&GameFiles>,
    tree: &FileTree,
    folder: &str,
    read: &dyn Fn(&str) -> Option<Vec<u8>>,
) -> Option<CodePage> {
    let mut names: Vec<String> = Vec::new();
    if let Some(files) = files {
        names.extend(game_files(files, folder));
    }
    if let Ok(under) = RelPath::new(&format!("{FOLDER}/{folder}"))
        && let Some(dir) = tree.dir(&under)
    {
        let files = dir.entries.iter().filter(|e| matches!(e.kind, EntryKind::File { .. }));
        names.extend(files.map(|e| e.name.to_ascii_lowercase()));
    }
    names.retain(|name| is_table(name));
    names.sort_unstable();
    names.dedup();
    names.iter().find_map(|name| gz_fmt_xml::declared_page(&read(name)?))
}

// ---- the checks ----------------------------------------------------------------------------------

/// A 1-based place of a part of a line.
fn part(p: Problem, line: usize, text: &str, start: usize, len: usize) -> Problem {
    let number = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    let column = number(text.get(..start).map_or(0, |s| s.chars().count()) + 1);
    let width = number(text.get(start..start + len).map_or(1, |s| s.chars().count()).max(1));
    p.at(number(line), column, number(line), column + width)
}

/// The problems of a `language.ltx`: a line the game does not read (`T040`), a base nobody has
/// (`T041`). `there` answers whether a language of that folder is there.
#[must_use]
pub fn check_description(text: &str, there: &dyn Fn(&str) -> bool) -> Vec<Problem> {
    let mut out = Vec::new();
    let mut section: Option<String> = None;
    let (rows, columns) = KEYBOARD;
    for (n, line) in text.lines().enumerate().map(|(n, line)| (n + 1, line)) {
        let body = line.trim();
        if body.is_empty() || body.starts_with(';') || body.starts_with("//") {
            continue;
        }
        let start = line.len() - line.trim_start().len();
        if let Some(name) = body.strip_prefix('[').and_then(|b| b.split(']').next()) {
            section = Some(name.trim().to_ascii_lowercase());
            if !name.trim().eq_ignore_ascii_case(SECTION) {
                let p = Problem::warning(
                    BAD_LINE,
                    format!("[{}] is not read: a language is described in [{SECTION}]", name.trim()),
                );
                out.push(part(p, n, line, start, body.len()));
            }
            continue;
        }
        if section.as_deref().is_some_and(|s| s != SECTION) {
            continue;
        }
        let (key, value) = body.split_once('=').unwrap_or((body, ""));
        let key = key.trim();
        let lower = key.to_ascii_lowercase();
        if section.is_none() || !KEYS.contains(&lower.as_str()) {
            let why = if section.is_none() {
                format!("'{key}' stands before [{SECTION}] and is not read")
            } else {
                format!("'{key}' is no key of a language: {}", KEYS.join(", "))
            };
            out.push(part(Problem::warning(BAD_LINE, why), n, line, start, key.len()));
            continue;
        }
        // a comment may follow a value, but for the keyboard, whose rows are any characters
        let end = [" ;", "\t;"].iter().filter_map(|c| value.find(c)).min().filter(|_| lower != "keyboard");
        let word = unquote(value.get(..end.unwrap_or(value.len())).unwrap_or(value).trim()).trim();
        let at = line.rfind(word).filter(|_| !word.is_empty()).unwrap_or(start);
        let problem = match lower.as_str() {
            "name" | "code" | "code_page" if word.is_empty() => {
                Some(Problem::warning(BAD_LINE, format!("'{lower}' says nothing")))
            }
            "code_page" if CodePage::parse(word).is_none() => Some(Problem::warning(
                BAD_LINE,
                format!("'code_page' takes 1250, 1251, 1252 or utf-8, not '{word}'"),
            )),
            "code" if !is_code(word) => Some(Problem::warning(
                BAD_LINE,
                format!("'code' takes a language's code (pl, pt-BR), not '{word}'"),
            )),
            "keyboard" if !fits_keyboard(word) => Some(Problem::warning(
                BAD_LINE,
                format!("'keyboard' is up to {rows} rows of up to {columns} characters, spaces between"),
            )),
            // a language without a base stands on its own
            "base" if !word.is_empty() && !there(&word.to_ascii_lowercase()) => Some(Problem::warning(
                NO_BASE,
                format!("'base' names the language '{word}', which neither the game nor the project has"),
            )),
            _ => None,
        };
        if let Some(p) = problem {
            out.push(part(p, n, line, at, word.len().max(key.len())));
        }
    }
    if section.is_none() {
        let say = format!("there is no [{SECTION}]: the file says nothing");
        out.push(Problem::warning(BAD_LINE, say).at_line(1));
    }
    out
}

/// Whether the rows of a keyboard fit the one on the screen.
fn fits_keyboard(rows: &str) -> bool {
    rows.split_whitespace().count() <= KEYBOARD.0
        && rows.split_whitespace().all(|row| row.chars().count() <= KEYBOARD.1)
}

/// A tag of BCP 47 by its shape: letters and digits in parts of 1 to 8, the first of letters.
pub(crate) fn is_code(word: &str) -> bool {
    word.split('-').enumerate().all(|(n, p)| {
        (1..=8).contains(&p.len())
            && p.bytes().all(|b| b.is_ascii_alphanumeric())
            && (n > 0 || (p.len() > 1 && p.bytes().all(|b| b.is_ascii_alphabetic())))
    })
}

/// `T042` of a string table of `language`: the characters outside its comments that the language's
/// code page lacks, said once at the first of them.
#[must_use]
pub fn check_table(text: &str, language: &Language) -> Option<Problem> {
    let (mut first, mut count) = (None, 0usize);
    let mut at = 0;
    while let Some(rest) = text.get(at..).filter(|r| !r.is_empty()) {
        // what a comment says stays in the file
        if let Some(body) = rest.strip_prefix("<!--") {
            at += body.find("-->").map_or(rest.len(), |end| 4 + end + 3);
            continue;
        }
        let Some(c) = rest.chars().next() else { break };
        if c != '\u{feff}' && !language.page.holds(c) {
            first.get_or_insert((at, c));
            count += 1;
        }
        at += c.len_utf8();
    }
    let (at, c) = first?;
    let before = text.get(..at)?;
    let line = before.matches('\n').count() + 1;
    let start = before.rfind('\n').map_or(0, |n| n + 1);
    let head = text.get(start..)?.lines().next()?;
    let what = if count == 1 { format!("'{c}'") } else { format!("'{c}' and {} more characters", count - 1) };
    let p = Problem::warning(
        LACKS,
        format!(
            "the texts of '{}' are {} in the game, which has no {what}: the player sees a plain letter or \
             '?' in its place",
            language.folder,
            language.page.name()
        ),
    );
    Some(part(p, line, head, at - start, c.len_utf8()))
}

/// The language's folder and the file's name of a file of a language of the project; `None` for any
/// other file.
#[must_use]
pub fn of_file(rel: &RelPath) -> Option<(&str, &str)> {
    let mut parts = rel.segments();
    for want in FOLDER.split('/') {
        if !parts.next()?.eq_ignore_ascii_case(want) {
            return None;
        }
    }
    let folder = parts.next()?;
    parts.next()?;
    Some((folder, rel.file_name()))
}

fn too_old(game: &str, what: &str) -> Problem {
    let (major, minor, patch) = SINCE;
    Problem::warning(
        TOO_OLD,
        format!(
            "the linked game ({game}) {what}: that needs Dead Air Refined {major}.{minor}.{patch} or newer"
        ),
    )
}

/// `asset.check` of a `language.ltx` and of a string table of the project.
pub(crate) fn text_check(editor: Arc<Editor>, rel: RelPath) -> BoxFuture<'static, Vec<Problem>> {
    Box::pin(async move {
        let Some((folder, file)) = of_file(&rel) else { return Vec::new() };
        let (folder, described) = (folder.to_ascii_lowercase(), file.eq_ignore_ascii_case(FILE));
        if !described && !rel.has_extension("xml") {
            return Vec::new();
        }
        let Ok(session) = editor.project() else { return Vec::new() };
        let game = linked_version(&editor).await;
        let languages = Languages::of(&editor).await;
        let path = session.fs(&rel);
        let found = editor
            .exec
            .io(move || {
                let Some(bytes) = gz_editor::fsx::read_opt(&path).ok().flatten() else { return Vec::new() };
                let reads = reads_languages(game.as_deref());
                let game = game.unwrap_or_default();
                if described {
                    description_problems(&folder, &bytes, &languages, (!reads).then_some(game.as_str()))
                } else {
                    table_problems(&folder, &bytes, &languages, (!reads).then_some(game.as_str()))
                }
            })
            .await;
        found.into_iter().map(|p| p.in_file(rel.clone())).collect()
    })
}

/// `old`: the version of a linked game that reads no description.
fn description_problems(folder: &str, bytes: &[u8], all: &[Listed], old: Option<&str>) -> Vec<Problem> {
    let mut out = Vec::new();
    if std::str::from_utf8(bytes).is_err() {
        let say = "the file is not UTF-8: the game reads the name of the language wrong";
        out.push(Problem::warning(BAD_LINE, say).at_line(1));
    }
    let text = gz_base::text::decode_guess(bytes);
    out.extend(check_description(&text, &|base| {
        base != folder && all.iter().any(|l| l.language.folder == base)
    }));
    if !is_language_key(folder) {
        out.push(
            Problem::warning(
                BAD_FOLDER,
                format!(
                    "no text of a character, an item or a quest can be written for '{folder}': the name of a \
                     language's folder is a-z, {NAME_LIMIT} letters at most"
                ),
            )
            .at_line(1),
        );
    }
    if let Some(game) = old {
        out.push(too_old(game, "reads no language.ltx").at_line(1));
    }
    out
}

fn table_problems(folder: &str, bytes: &[u8], all: &[Listed], old: Option<&str>) -> Vec<Problem> {
    let stated = gz_fmt_xml::declared_page(bytes);
    if let Some(game) = old {
        let other = stated.filter(|p| *p != CodePage::Cp1251 && !bytes.is_ascii());
        let say = |p: CodePage| format!("takes every text for windows-1251, and this file is {}", p.name());
        return other.map(|p| too_old(game, &say(p)).at_line(1)).into_iter().collect();
    }
    let language = all
        .iter()
        .find(|l| l.language.folder == folder)
        .map_or_else(|| Language::of_folder(folder), |l| l.language.clone());
    // the encoding a file states wrongly is said by the check of its text (`T021`)
    if let Ok(text) = std::str::from_utf8(bytes) {
        return check_table(text, &language).into_iter().collect();
    }
    // the game believes what a file says as long as the page of its language has the letters: many a
    // translator has copied the first line of a file in another language
    let own = if language.page == CodePage::Utf8 { CodePage::Cp1251 } else { language.page };
    let other = stated.filter(|p| *p != CodePage::Utf8 && *p != own);
    if let Some(other) = other
        && language.page != CodePage::Utf8
        && !language.page.fits(&other.decode(bytes))
    {
        let say = format!(
            "the file says {}, and '{folder}' is {} without all the letters of it: the game reads the file \
             as {}",
            other.name(),
            own.name(),
            own.name()
        );
        return vec![Problem::note(OTHER_PAGE, say).at_line(1)];
    }
    check_table(&other.unwrap_or(own).decode(bytes), &language).into_iter().collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_description_reads_over_what_the_folder_says() {
        let plain = Language::of_folder("POL");
        assert_eq!((plain.name.as_str(), plain.code.as_str()), ("Polski", "pl"));
        assert_eq!((plain.page, plain.base.as_str(), plain.described), (CodePage::Cp1250, "eng", false));
        let unknown = Language::of_folder("elvish");
        assert_eq!((unknown.name.as_str(), unknown.code.as_str()), ("elvish", "en"));
        assert_eq!(unknown.page, CodePage::Cp1251);
        assert_eq!(Language::of_folder("eng").base, "rus");
        let read = Language::read(
            "cze",
            "[language]\nname = \"Čeština\" ; its own name\ncode_page = UTF-8\nbase = RUS\n",
        );
        assert_eq!((read.name.as_str(), read.page, read.base.as_str()), ("Čeština", CodePage::Utf8, "rus"));
        assert_eq!((read.code.as_str(), read.described), ("cs", true));
        // what is written reads back
        assert_eq!(Language::read("cze", &read.text()), read);
        assert_eq!(Language::read("ger", "[language]\nbase =\n").base, "");
        // a page the game does not know is the folder's
        assert_eq!(Language::read("pol", "[language]\ncode_page = 866\n").page, CodePage::Cp1250);
        for k in &KNOWN {
            assert!(is_language_key(k.folder) && is_code(k.code), "{}", k.folder);
            assert!(k.page.fits(k.name), "{}", k.folder);
            assert!(KNOWN.iter().any(|b| b.folder == k.base && b.folder != k.folder), "{}", k.folder);
        }
    }

    #[test]
    fn a_text_of_an_asset_has_the_page_of_its_language() {
        let own = Listed {
            language: Language::read("pol", "[language]\ncode_page = utf-8\n"),
            game: false,
            project: true,
        };
        let pages = Pages::new(std::slice::from_ref(&own), Some("1.7.0"));
        assert_eq!((pages.page("pol"), pages.page("cze")), (CodePage::Utf8, CodePage::Cp1250));
        assert_eq!((pages.page("rus"), pages.page("elvish")), (CodePage::Cp1251, CodePage::Cp1251));
        assert_eq!(Pages::new(&[own], Some("1.6.8")).page("pol"), CodePage::Cp1251);
        assert_eq!(Pages::default().page("ger"), CodePage::Cp1252);
    }

    #[test]
    fn what_stands_in_for_a_missing_text() {
        let of = |folder: &str, base: &str| {
            let text = format!("[language]\nbase = {base}\n");
            Listed { language: Language::read(folder, &text), game: false, project: true }
        };
        let all = [of("rus", "eng"), of("eng", "rus"), of("ger", ""), of("qa", "ger")];
        assert_eq!(order("qa", &all), ["qa", "ger", "eng", "rus"]);
        assert_eq!(order("rus", &all), ["rus", "eng", "ger", "qa"]);
        // of a language nobody brings, what its folder says
        assert_eq!(order("ukr", &all)[..3], ["ukr", "rus", "eng"]);
    }

    #[test]
    fn a_language_is_offered_once() {
        let there: Vec<Listed> = ["rus", "eng", "deu"]
            .map(|f| Listed { language: Language::of_folder(f), game: true, project: false })
            .into();
        let offered: Vec<&str> = to_offer(&there).map(|k| k.folder).collect();
        assert!(offered.contains(&"pol") && !offered.contains(&"ru") && !offered.contains(&"ger"));
        assert_eq!(offered.len(), 9);
    }

    fn said(text: &str) -> Vec<(String, u32, u32)> {
        check_description(text, &|base| base == "eng")
            .into_iter()
            .map(|p| (p.code.to_string(), p.line.unwrap_or(0), p.column.unwrap_or(0)))
            .collect()
    }

    #[test]
    fn a_description_is_checked_at_its_lines() {
        let good = "[language]\r\nname = Polski\r\ncode = pl\r\ncode_page = 1250\r\nbase = eng\r\n";
        assert!(said(good).is_empty(), "{:?}", said(good));
        let whole = "; a description\n[Language]\nName = Polski ; its own\nbase =\nfont_prefix =\n\
                     font = pol\nkeyboard = 1234567890-= qwertyuiop[] asdfghjkl;' zxcvbnm,./\n";
        assert!(said(whole).is_empty(), "{:?}", said(whole));
        assert_eq!(said("[language]\nkeyboard = 1 2 3 4 5\n"), [(BAD_LINE.to_owned(), 2, 12)]);
        let bad = "[language]\nname =\ncode = p_l\ncode_page = 866\nbase = rus\ntitle = x\n";
        assert_eq!(
            said(bad),
            [
                (BAD_LINE.to_owned(), 2, 1),
                (BAD_LINE.to_owned(), 3, 8),
                (BAD_LINE.to_owned(), 4, 13),
                (NO_BASE.to_owned(), 5, 8),
                (BAD_LINE.to_owned(), 6, 1),
            ]
        );
        assert_eq!(said("name = Polski\n").len(), 2);
        assert_eq!(said("[lang]\nname = Polski\n"), [(BAD_LINE.to_owned(), 1, 1)]);
    }

    #[test]
    fn a_table_says_what_its_code_page_lacks() {
        let pol = Language::of_folder("pol");
        let ok = "<!-- примечание -->\n<string_table><string id=\"a\"><text>Żołnierz</text></string>";
        assert_eq!(check_table(ok, &pol), None);
        let p = check_table("<a>\n  <text>Żo, привет</text>\n</a>", &pol).unwrap();
        assert_eq!((p.line, p.column), (Some(2), Some(13)));
        assert!(p.message.contains("'п' and 5 more characters"), "{}", p.message);
        let any = Language { page: CodePage::Utf8, ..pol };
        assert_eq!(check_table("<text>привет</text>", &any), None);
    }

    #[test]
    fn the_file_of_a_language_is_told_by_its_path() {
        let of = |p: &str| {
            let rel = RelPath::new(p).unwrap();
            of_file(&rel).map(|(folder, file)| (folder.to_owned(), file.to_owned()))
        };
        assert_eq!(of("gamedata/configs/text/pol/language.ltx"), Some(("pol".into(), "language.ltx".into())));
        assert_eq!(of("gamedata/Configs/text/pol/od/st.xml"), Some(("pol".into(), "st.xml".into())));
        assert_eq!(of("gamedata/configs/text/st.xml"), None);
        assert_eq!(of("gamedata/configs/ui/pol/st.xml"), None);
        assert!(is_language_key("rus") && !is_language_key("pt-br") && !is_language_key(""));
        assert!(!is_language_key("abcdefghijklmnopq"));
    }

    #[test]
    fn an_older_game_is_told_what_it_does_not_read() {
        assert!(reads_languages(None) && reads_languages(Some("1.7.0")) && !reads_languages(Some("1.6.8")));
        let text = "[language]\nname = Polski\nbase = eng\n";
        let all: Vec<Listed> = ["eng", "pol"]
            .map(|f| Listed { language: Language::of_folder(f), game: false, project: true })
            .into();
        let codes = |old| -> Vec<String> {
            let found = description_problems("pol", text.as_bytes(), &all, old);
            found.iter().map(|p| p.code.to_string()).collect()
        };
        assert!(codes(None).is_empty());
        assert_eq!(codes(Some("1.6.8")), [TOO_OLD]);
        let table = "<?xml version=\"1.0\" encoding=\"utf-8\"?><text>Żołnierz</text>".as_bytes();
        assert!(table_problems("pol", table, &all, None).is_empty());
        // the first line of a file is often another language's
        let head = "<?xml version=\"1.0\" encoding=\"windows-1251\"?>";
        let copied = [head.as_bytes(), b"<text>\xAFo\xB3nierz</text>"].concat();
        let copied = table_problems("pol", &copied, &all, None);
        assert!(copied.len() == 1 && copied[0].code == OTHER_PAGE, "{copied:?}");
        let old = table_problems("pol", table, &all, Some("1.6.8"));
        assert!(old.len() == 1 && old[0].code == TOO_OLD, "{old:?}");
    }

    #[test]
    fn the_languages_of_a_project() {
        let dir = tempfile::tempdir().unwrap();
        let pol = dir.path().join("gamedata/configs/text/pol");
        std::fs::create_dir_all(&pol).unwrap();
        for folder in ["rus", "Map_Desc"] {
            std::fs::create_dir_all(dir.path().join("gamedata/configs/text").join(folder)).unwrap();
        }
        std::fs::write(pol.join(FILE), "[language]\nname = Polski (moje)\nbase = rus\n").unwrap();
        let all = listed(None, &FileTree::scan(dir.path()), dir.path());
        let seen: Vec<(&str, &str, bool)> =
            all.iter().map(|l| (l.language.folder.as_str(), l.language.name.as_str(), l.project)).collect();
        assert_eq!(
            seen,
            [("rus", "Русский", true), ("eng", "English", false), ("pol", "Polski (moje)", true)]
        );
    }
}
