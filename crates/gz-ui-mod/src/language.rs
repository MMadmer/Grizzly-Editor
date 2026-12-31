//! Add Language (docs/UI_DESIGN.md, section 6, "Add Language"): a language of the module - its folder
//! of `configs/text`, the description the game reads, the texts to translate. `language.list` says
//! what there is to pick from, `language.add` writes it.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;

use egui::Ui;
use gz_app::{DialogDesc, DocCx, ShellBuilder};
use gz_base::text::CodePage;
use gz_editor::{Args, Value};
use gz_project::Project;
use gz_ui::form::row_field;
use gz_ui::grid::{Grid, combo, switch};
use gz_ui::text;
use gz_ui::{Dialog, DialogSize, Kind, PropFlags, PropertyGrid, Tone, Tx, tr};
use parking_lot::Mutex;

use crate::call;

/// The MCP id of the dialog.
pub const ADD_LANGUAGE: &str = "add_language";

/// The code pages in the order of [`CodePage::ALL`].
const PAGES: [&str; 4] = ["Central European (1250)", "Cyrillic (1251)", "Western (1252)", "UTF-8"];

/// A language as `language.list` names it.
#[derive(Clone, Debug, Default, PartialEq)]
struct Named {
    folder: String,
    name: String,
    /// Its name in English; empty for one that is there.
    english: String,
    code: String,
    page: String,
    base: String,
}

impl Named {
    fn read(v: &Value) -> Self {
        let of = |key: &str| v.get(key).and_then(Value::as_str).unwrap_or_default().to_owned();
        Self {
            folder: of("language"),
            name: of("name"),
            english: of("english"),
            code: of("code"),
            page: of("code_page"),
            base: of("base"),
        }
    }
}

/// What there is to pick from.
#[derive(Clone, Debug, Default, PartialEq)]
struct Lists {
    /// The languages the game knows and nobody has brought.
    known: Vec<Named>,
    there: Vec<Named>,
    /// The linked game reads languages of modules.
    supported: bool,
}

impl Lists {
    fn read(reply: &Value) -> Self {
        let rows = |key: &str| -> Vec<Named> {
            reply.get(key).and_then(Value::as_array).into_iter().flatten().map(Named::read).collect()
        };
        Self {
            known: rows("known"),
            there: rows("languages"),
            supported: reply.get("supported").and_then(Value::as_bool) != Some(false),
        }
    }
}

/// What the commands answered since the last frame.
#[derive(Default)]
struct Inbox {
    lists: Option<Result<Lists, String>>,
    added: Option<Result<(), String>>,
}

#[derive(Default)]
struct LanguageDialog {
    open: bool,
    lists: Option<Lists>,
    /// The row of the pick list; past the last known one it is Other.
    pick: usize,
    /// What will be written; `english` is not.
    made: Named,
    copy: bool,
    adding: bool,
    refused: String,
    inbox: Arc<Mutex<Inbox>>,
}

impl LanguageDialog {
    fn open(&mut self, cx: &mut DocCx<'_>) -> Result<(), String> {
        Project::of(cx.editor).map_err(|e| e.message)?;
        *self = Self { open: true, copy: true, ..Self::default() };
        let inbox = self.inbox.clone();
        call::call_then(cx.editor, "language.list", Args::new(), move |reply, _| {
            let read = if call::ok(reply) { Ok(Lists::read(reply)) } else { Err(call::error_text(reply)) };
            inbox.lock().lists = Some(read);
        });
        Ok(())
    }

    /// The fields take what the picked row says.
    fn take_pick(&mut self) {
        let Some(lists) = &self.lists else { return };
        self.made = lists.known.get(self.pick).cloned().unwrap_or_else(|| Named {
            page: CodePage::Utf8.id().to_owned(),
            base: "eng".to_owned(),
            ..Named::default()
        });
    }

    fn take_inbox(&mut self) {
        let answers = std::mem::take(&mut *self.inbox.lock());
        match answers.lists {
            Some(Ok(lists)) => {
                self.lists = Some(lists);
                self.take_pick();
            }
            Some(Err(why)) => self.refused = why,
            None => {}
        }
        match answers.added {
            Some(Ok(())) => self.open = false,
            Some(Err(why)) => {
                self.adding = false;
                self.refused = why;
            }
            None => {}
        }
    }

    fn draw(&mut self, ui: &mut Ui, cx: &mut DocCx<'_>) {
        if !self.open {
            return;
        }
        self.take_inbox();
        let (mut add, mut cancel) = (false, false);
        let supported = self.lists.as_ref().is_none_or(|l| l.supported);
        let why = if self.lists.is_none() {
            "Reading the languages of the game"
        } else if self.adding {
            "The language is being written"
        } else if !supported {
            "The linked game takes no languages of modules"
        } else {
            "Name its folder first: a-z, at most 16 letters"
        };
        let can = self.lists.is_some()
            && supported
            && !self.adding
            && gz_game::language::is_language_key(self.made.folder.trim());
        let mut open = self.open;
        let _ = Dialog::new("Add Language", "dlg.add_language", DialogSize::M).show(
            ui,
            &mut open,
            |ui| self.body(ui, supported),
            |f| {
                add = f.button("Add Language", Kind::Primary, true, can, why);
                cancel = f.button("Cancel", Kind::Secondary, false, true, "");
            },
        );
        self.open = open && !cancel;
        if add && can {
            self.add(cx);
        }
    }

    fn body(&mut self, ui: &mut Ui, supported: bool) {
        if !supported {
            let _ = text::prose(
                ui,
                "The linked game reads no languages of modules: that needs Dead Air Refined 1.7.0 or newer.",
            );
            return;
        }
        if self.lists.is_none() {
            if self.refused.is_empty() {
                gz_ui::state::busy_line(ui, "Reading the languages of the game...");
            } else {
                let _ = text::prose(ui, Tx::ui(self.refused.clone()));
            }
            return;
        }
        let frac = gz_ui::units::em(8.0) / ui.available_width().max(1.0);
        PropertyGrid::new("add_language").label_frac(frac).show(ui, |g| self.rows(g));
    }

    fn rows(&mut self, g: &mut Grid<'_>) {
        let Some(lists) = self.lists.clone() else { return };
        let other = self.pick >= lists.known.len();
        let mut names: Vec<Tx<'static>> =
            lists.known.iter().map(|k| Tx::raw(format!("{}  ({})", k.name, k.english))).collect();
        names.push(Tx::from("Other..."));
        let help = "The languages the game knows by the names of their folders.";
        if g.row("Language", help, PropFlags::NONE, 0, |ui| combo(ui, "language", &mut self.pick, &names))
            == Some(true)
        {
            self.refused.clear();
            self.take_pick();
        }
        let made = &mut self.made;
        let help = "What the game's options call it, in the language itself.";
        g.row(Tx::ctx("dlg.add_language", "Name"), help, PropFlags::NONE, 0, |ui| {
            row_field(ui, ("add_language", "name"), &mut made.name, "")
        });
        let there: Vec<Tx<'static>> =
            lists.there.iter().map(|l| Tx::raw(format!("{}  ({})", l.name, l.folder))).collect();
        let mut base = lists.there.iter().position(|l| l.folder == made.base).unwrap_or(0);
        let help = "The language whose text the player reads where this one has none.";
        g.row("Stands In", help, PropFlags::NONE, 0, |ui| combo(ui, "base", &mut base, &there));
        if let Some(base) = lists.there.get(base) {
            made.base.clone_from(&base.folder);
        }
        let help = tr!(
            "The module's own texts in '{base}' come along, to be translated in place.",
            base = made.base.as_str()
        );
        g.row("Copy the Texts", help, PropFlags::INLINE, 0, |ui| switch(ui, &mut self.copy));
        g.section("More", other, None, |g| {
            let help =
                "The folder of configs\\text, a-z. The game and the texts of assets call the language by it.";
            let flags = if other { PropFlags::REQUIRED } else { PropFlags::READ_ONLY };
            g.row("Folder", help, flags, 0, |ui| {
                if other {
                    let _ = row_field(ui, ("add_language", "folder"), &mut made.folder, "nor");
                } else {
                    gz_ui::grid::read_only(ui, Tx::raw(made.folder.as_str()), text::Clip::End);
                }
            });
            let help = "The code of the language: pl, pt-BR. The narrator speaks by it.";
            g.row("Code", help, PropFlags::NONE, 0, |ui| {
                row_field(ui, ("add_language", "code"), &mut made.code, "en")
            });
            let help = "What the texts are in the game; the files may be written in any encoding they state.";
            let mut page = CodePage::ALL.iter().position(|p| p.id() == made.page).unwrap_or(0);
            g.row("Code Page", help, PropFlags::NONE, 0, |ui| combo(ui, "code_page", &mut page, &PAGES));
            if let Some(page) = CodePage::ALL.get(page) {
                made.page = page.id().to_owned();
            }
        });
        if !self.refused.is_empty() {
            g.message(Tone::Error, Tx::ui(self.refused.clone()));
        }
    }

    fn add(&mut self, cx: &mut DocCx<'_>) {
        self.adding = true;
        self.refused.clear();
        let made = &self.made;
        let mut args = call::args([
            ("language", call::s(made.folder.trim())),
            ("code_page", call::s(&made.page)),
            ("base", call::s(&made.base)),
            ("copy", Value::Bool(self.copy)),
        ]);
        for (key, typed) in [("name", &made.name), ("code", &made.code)] {
            if !typed.trim().is_empty() {
                args.insert(key.to_owned(), call::s(typed.trim()));
            }
        }
        let (inbox, folder) = (self.inbox.clone(), made.folder.trim().to_owned());
        call::call_then(cx.editor, "language.add", args, move |reply, ctx| {
            let done = if call::ok(reply) { Ok(()) } else { Err(call::error_text(reply)) };
            if done.is_ok() {
                let said = tr!("The module has the language '{language}' now", language = folder.as_str());
                gz_ui::state::toast(ctx, Tone::Success, said);
            }
            inbox.lock().added = Some(done);
        });
    }
}

pub(crate) fn install(b: &mut ShellBuilder) {
    let state = Rc::new(RefCell::new(LanguageDialog::default()));
    let (open_state, draw_state) = (state.clone(), state);
    b.dialog(DialogDesc {
        id: ADD_LANGUAGE.into(),
        window: "Add Language###dlg.add_language".into(),
        needs_project: true,
        open: Box::new(move |cx| open_state.borrow_mut().open(cx)),
        draw: Box::new(move |ui, cx| draw_state.borrow_mut().draw(ui, cx)),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fields_follow_the_language_picked() {
        let reply = gz_editor::json!({
            "ok": true,
            "languages": [{ "language": "eng", "name": "English" }],
            "known": [
                { "language": "pol", "name": "Polski", "english": "Polish", "code": "pl",
                  "code_page": "1250", "base": "eng" },
            ],
            "supported": true,
        });
        let mut d = LanguageDialog { lists: Some(Lists::read(&reply)), ..LanguageDialog::default() };
        d.take_pick();
        assert_eq!((d.made.folder.as_str(), d.made.page.as_str()), ("pol", "1250"));
        // Other is typed whole
        d.pick = 1;
        d.take_pick();
        assert!(d.made.folder.is_empty());
        assert_eq!((d.made.page.as_str(), d.made.base.as_str()), ("utf-8", "eng"));
        assert_eq!(PAGES.len(), CodePage::ALL.len());
    }
}
