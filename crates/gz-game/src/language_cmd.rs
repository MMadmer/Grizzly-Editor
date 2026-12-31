//! The commands of the languages: `language.list` (what the linked game has and what the project
//! brings) and `language.add` (a language of the project: its folder, its description, the texts to
//! translate).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gz_base::text::CodePage;
use gz_base::{Origin, RelPath};
use gz_editor::fsx::{WriteGuard, read_opt, write_atomic};
use gz_editor::{CmdError, Editor, JsonSchema, Registry, Reply, Spec};
use gz_project::Project;
use serde::Deserialize;
use serde_json::json;

use crate::language::{self, FILE, FOLDER, Language, Languages, Listed};

pub(crate) fn register(reg: &mut Registry) {
    reg.area("language", "The languages of the texts: what the game has, what the project brings");
    reg.cmd(
        Spec::read(
            "language.list",
            "The languages of the linked game and of the project, and the folders the game knows by name.",
        ),
        list,
    );
    reg.cmd(
        Spec::write(
            "language.add",
            "Makes a language of the project: its folder, language.ltx and, when asked, texts to translate.",
        )
        .example("language=pol copy=true"),
        add,
    );
}

fn refuse(message: impl Into<String>) -> CmdError {
    CmdError::new("refused", message)
}

/// The version of the linked game when it is one that reads no `language.ltx`.
async fn too_old(ed: &Editor) -> Option<String> {
    language::linked_version(ed).await.filter(|v| !language::reads_languages(Some(v)))
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ListParams {}

async fn list(ed: Arc<Editor>, _p: ListParams, _origin: Origin) -> Reply {
    ed.project()?;
    let all = Languages::of(&ed).await;
    let rows: Vec<_> = all
        .iter()
        .map(|l| {
            json!({
                "language": l.language.folder,
                "name": l.language.name,
                "code": l.language.code,
                "code_page": l.language.page.id(),
                "base": l.language.base,
                "described": l.language.described,
                "game": l.game,
                "project": l.project,
            })
        })
        .collect();
    let known: Vec<_> = language::to_offer(&all)
        .map(|k| {
            json!({
                "language": k.folder,
                "name": k.name,
                "english": k.english,
                "code": k.code,
                "code_page": k.page.id(),
                "base": k.base,
            })
        })
        .collect();
    Ok(json!({
        "total": rows.len(),
        "languages": rows,
        "known": known,
        "supported": too_old(&ed).await.is_none(),
    }))
}

#[derive(Debug, Default, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct AddParams {
    /// The folder of the language, a-z: pol, ukr, ger. The game's setting and the texts of
    /// characters, items and quests call the language by it.
    #[serde(default)]
    language: String,
    /// What the options call it, in the language itself; left out: what the folder says.
    #[serde(default)]
    name: Option<String>,
    /// Its code: pl, uk, pt-BR; left out: what the folder says.
    #[serde(default)]
    code: Option<String>,
    /// What its texts are in the game: 1250, 1251, 1252 or utf-8. A one-byte page takes the game's
    /// own fonts; left out: what the folder says.
    #[serde(default)]
    code_page: Option<String>,
    /// The language whose text stands where this one has none; left out: what the folder says.
    #[serde(default)]
    base: Option<String>,
    /// Also copy the project's string tables of the base language, to be translated in place.
    #[serde(default)]
    copy: bool,
}

/// A language as asked for; what is not said is what the folder says.
fn asked(p: &AddParams, all: &[Listed]) -> Result<Language, CmdError> {
    let folder = p.language.trim().to_ascii_lowercase();
    if folder.is_empty() {
        return Err(CmdError::invalid("language.add needs language=<folder>: pol, ukr, ger"));
    }
    if !language::is_language_key(&folder) {
        return Err(CmdError::invalid(format!(
            "'{folder}' cannot be a language's folder: a-z, {} letters at most",
            language::NAME_LIMIT
        )));
    }
    let said = |v: &Option<String>| v.as_deref().map(str::trim).filter(|v| !v.is_empty()).map(str::to_owned);
    let there = all.iter().find(|l| l.language.folder == folder);
    let mut out = there.map_or_else(|| Language::of_folder(&folder), |l| l.language.clone());
    if let Some(name) = said(&p.name) {
        out.name = name;
    }
    if let Some(code) = said(&p.code) {
        if !language::is_code(&code) {
            return Err(CmdError::invalid(format!("'{code}' is no code of a language: pl, uk, pt-BR")));
        }
        out.code = code;
    }
    if let Some(page) = said(&p.code_page) {
        out.page = CodePage::parse(&page).ok_or_else(|| {
            CmdError::invalid(format!("code_page takes 1250, 1251, 1252 or utf-8, not '{page}'"))
        })?;
    }
    if let Some(base) = said(&p.base) {
        out.base = base.to_ascii_lowercase();
    }
    if out.base == folder || !all.iter().any(|l| l.language.folder == out.base) {
        return Err(CmdError::invalid(format!(
            "'{}' cannot stand in for '{folder}': the game and the project have {}",
            out.base,
            all.iter().map(|l| l.language.folder.as_str()).collect::<Vec<_>>().join(", ")
        )));
    }
    Ok(out)
}

async fn add(ed: Arc<Editor>, p: AddParams, _origin: Origin) -> Reply {
    let (session, project) = Project::of(&ed)?;
    if let Some(version) = too_old(&ed).await {
        let (major, minor, patch) = language::SINCE;
        return Err(refuse(format!(
            "the linked game ({version}) takes no language of a module: that needs Dead Air Refined \
             {major}.{minor}.{patch} or newer"
        )));
    }
    project.tree.refresh().await;
    let all = Languages::of(&ed).await;
    let made = asked(&p, &all)?;
    let folder = RelPath::new(&format!("{FOLDER}/{}", made.folder)).map_err(|e| refuse(e.to_string()))?;
    let tables = if p.copy { base_tables(&project, &made.base) } else { Vec::new() };
    // what the game describes itself is not said again: the module brings its texts alone
    let own =
        !matches!(made.folder.as_str(), "rus" | "eng") && !all.iter().any(|l| l.game && l.language == made);
    let (root, guard) = (session.root.clone(), project.write_guard(None));
    let (into, language) = (folder.clone(), made.clone());
    let written = ed
        .exec
        .io(move || write(&root, &guard, &into, own.then_some(&language), &tables))
        .await
        .map_err(|why| refuse(format!("Cannot add the language: {why}")))?;
    project.tree.mark_fs(&session.root.join(FOLDER));
    project.tree.mark_fs(&folder.to_fs(&session.root));
    project.tree.refresh().await;
    Ok(json!({
        "language": made.folder,
        "name": made.name,
        "code": made.code,
        "code_page": made.page.id(),
        "base": made.base,
        "path": folder.to_string(),
        "files": written.iter().map(ToString::to_string).collect::<Vec<_>>(),
    }))
}

/// The project's string tables of a language.
fn base_tables(project: &Project, base: &str) -> Vec<RelPath> {
    let Ok(folder) = RelPath::new(&format!("{FOLDER}/{base}")) else { return Vec::new() };
    let files = project.tree.snapshot().files_under(&folder);
    files.into_iter().map(|(path, _)| path).filter(|p| p.has_extension("xml")).collect()
}

/// Writes the description, for a language the game does not have, and the tables; a file that is
/// there already is the author's and stays. Answers what was written.
fn write(
    root: &Path,
    guard: &WriteGuard,
    folder: &RelPath,
    language: Option<&Language>,
    tables: &[RelPath],
) -> Result<Vec<RelPath>, String> {
    let description = folder.join(FILE).map_err(|e| e.to_string())?;
    let mut files: Vec<(RelPath, PathBuf, Vec<u8>)> = Vec::new();
    for table in tables {
        let Some(tail) = table.strip_prefix(&folder.parent().unwrap_or_else(RelPath::root)) else { continue };
        let leaf = tail.segments().skip(1).collect::<Vec<_>>().join("/");
        let to = folder.join(&leaf).map_err(|e| e.to_string())?;
        let at = to.to_fs(root);
        if at.exists() {
            continue;
        }
        let bytes = read_opt(&table.to_fs(root)).map_err(|e| format!("{table}: {e}"))?.unwrap_or_default();
        let text = gz_fmt_xml::with_page(&gz_fmt_xml::decode(&bytes), CodePage::Utf8);
        files.push((to, at, text.into_bytes()));
    }
    if let Some(language) = language
        && !description.to_fs(root).exists()
    {
        files.push((description.clone(), description.to_fs(root), language.text().into_bytes()));
    }
    if files.is_empty() {
        return Err(format!("nothing to write: {folder} has it all, or its base has no texts to copy"));
    }
    for (rel, at, bytes) in &files {
        guard.check(at).map_err(|e| e.to_string())?;
        write_atomic(at, bytes).map_err(|e| format!("{rel}: {e}"))?;
    }
    Ok(files.into_iter().map(|(rel, _, _)| rel).collect())
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn there(names: &[&str]) -> Vec<Listed> {
        names
            .iter()
            .map(|n| Listed { language: Language::of_folder(n), game: true, project: false })
            .collect()
    }

    #[test]
    fn a_language_is_what_its_folder_says_and_what_is_asked() {
        let all = there(&["rus", "eng"]);
        let of = |language: &str, base: Option<&str>, page: Option<&str>| {
            let p = AddParams {
                language: language.into(),
                base: base.map(Into::into),
                code_page: page.map(Into::into),
                ..AddParams::default()
            };
            asked(&p, &all)
        };
        let pol = of("POL", None, None).unwrap();
        assert_eq!((pol.folder.as_str(), pol.name.as_str(), pol.base.as_str()), ("pol", "Polski", "eng"));
        assert_eq!(of("ukr", Some("rus"), Some("utf-8")).unwrap().page, CodePage::Utf8);
        for (language, base, page) in [
            ("", None, None),
            ("pt-br", None, None),
            ("pol", Some("pol"), None),
            ("pol", Some("ger"), None),
            ("pol", None, Some("866")),
        ] {
            assert!(of(language, base, page).is_err(), "{language} {base:?} {page:?}");
        }
    }

    #[test]
    fn a_language_is_written_with_the_tables_to_translate() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let rus = root.join("gamedata/configs/text/rus/od");
        std::fs::create_dir_all(&rus).unwrap();
        let (table, _) = gz_base::text::utf8_to_cp1251(
            "<?xml version=\"1.0\" encoding=\"windows-1251\"?>\n<string_table><string id=\"a\"><text>Привет</text></string></string_table>",
        );
        std::fs::write(rus.join("st.xml"), &table).unwrap();
        let rel = |p: &str| RelPath::new(p).unwrap();
        let folder = rel("gamedata/configs/text/ukr");
        let language = Language::of_folder("ukr");
        let tables = [rel("gamedata/configs/text/rus/od/st.xml")];
        let guard = WriteGuard::new("", None);
        let written = write(root, &guard, &folder, Some(&language), &tables).unwrap();
        assert_eq!(
            written,
            [rel("gamedata/configs/text/ukr/od/st.xml"), rel("gamedata/configs/text/ukr/language.ltx")]
        );
        let copy = std::fs::read_to_string(root.join("gamedata/configs/text/ukr/od/st.xml")).unwrap();
        assert!(copy.contains("encoding=\"utf-8\"") && copy.contains("Привет"), "{copy}");
        let said = std::fs::read_to_string(root.join("gamedata/configs/text/ukr/language.ltx")).unwrap();
        assert_eq!(Language::read("ukr", &said).name, language.name);
        // what is there is the author's
        assert!(write(root, &guard, &folder, Some(&language), &tables).is_err());
        // a language of the game gets the texts alone
        let folder = rel("gamedata/configs/text/bel");
        let written = write(root, &guard, &folder, None, &tables).unwrap();
        assert_eq!(written, [rel("gamedata/configs/text/bel/od/st.xml")]);
    }
}
