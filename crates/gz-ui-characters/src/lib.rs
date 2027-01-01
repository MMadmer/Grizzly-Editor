//! The Characters tab (docs/UI_DESIGN.md, section 6, "Characters"; docs/rules/characters-and-items.md).
//!
//! - [`characters`]: the `characters` singleton tab - a list of 260 pt with a
//!   search, dirty dots and Template badges, a splitter, and a form of up to 760 pt: Identity,
//!   Name and Bio (a row per language), Appearance, Profile, Dialogs, the Starting Kit table and
//!   Trade. The form binds to the RAW stored values (`gz_characters::text_raw`), never the
//!   resolved ones; what the base gives shows as a hint or a muted row. Ctrl+S saves through
//!   `Characters::save` (only what changed reaches the file), Delete... asks through
//!   `dlg.delete_character` and runs `file.delete`; unsaved edits ask before any switch.
//!   Validation runs on change, on the pools.
//! - [`portraits`]: the faces of every portrait sheet, [`portraits::local_portrait_gallery`].
//! - [`register`] - `characters.view`; [`install`] - the tab and its Mod menu row (at
//!   `gz_ui_mod::mod_menu_slot`).
//!
//! Nothing here writes a file or computes inside a frame: every edit is a command or a service
//! call on the pools (`Characters::save`, `file.delete`, `preview.model`); what a frame shows comes
//! from snapshots and from data read on the pools.

#![forbid(unsafe_code)]

mod char_form;
pub mod characters;
pub mod portraits;
mod view_cmd;

use gz_app::{Action, ShellBuilder, args};
use gz_editor::Registry;
use gz_ui::Icon;

/// Plugs the Characters tab and its Mod menu row into the shell.
pub fn install(b: &mut ShellBuilder) {
    b.translation(include_str!("ru.lua"));
    characters::install(b);
    b.action(
        Action::new(gz_ui_mod::menu::CHARACTERS, "Characters", "Mod", "ui.tab")
            .icon(Icon::Character)
            .args(|_| args(&[("action", "open"), ("kind", characters::TAB)]))
            .enabled(gz_ui_mod::menu::with_project),
    );
    gz_ui_mod::menu::row(b, gz_ui_mod::menu::CHARACTERS, None);
}

/// The command of this package: `characters.view`.
pub fn register(reg: &mut Registry) {
    view_cmd::register(reg);
}

#[cfg(test)]
mod i18n_tests {
    #[test]
    fn the_catalog_reads_with_the_kits_and_the_shells() {
        let c = gz_ui::i18n::Catalog::parse(&[
            gz_ui::i18n::KIT_RU,
            gz_app::lang::SHELL_RU,
            gz_ui_forms::FORMS_RU,
            include_str!("ru.lua"),
        ])
        .expect("the catalogs read");
        let p = gz_ui::i18n::problems(&c);
        assert!(p.is_empty(), "{}", p.join("\n"));
    }
}
