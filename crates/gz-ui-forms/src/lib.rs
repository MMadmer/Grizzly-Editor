//! What the forms of the module's tabs - Characters, Items, Economy, World Rules - are made of: the
//! lists of the linked game their pickers offer, the pickers and the fields the kit lacks.
//!
//! - [`lists`] - what the pickers offer - the linked game's items, communities,
//!   dialogs, portraits and ranks (`gz_nq::Pickers`), its trade categories, the models of
//!   `meshes\actors` of the game and the project - read on the pools into a [`lists::ListsView`]
//!   the frames only look at; a list that is still loading shows busy.
//! - [`picker`] - what comes from a list is picked with the kit's `Combo` and `PickList`
//!   ([`picker::list_picker`], [`picker::row_combo`]); [`picker::item_picker`] is the one item picker
//!   every tab uses (a kit row, a stock row, the mode's start kit); [`picker::local_multi_combo`]:
//!   ticks over names, a name the list lacks kept.
//! - [`local`] - widgets the kit lacks: [`local::local_number_text`] (a number that may be empty, with
//!   a hint), [`local::local_value_text`] (an own value or the inherited one as its hint),
//!   [`local::local_add_field`], [`local::local_value_combo`], [`local::local_dirty_dot`],
//!   [`local::local_problems_drawer`], [`local::local_cell`] and [`local::drawer_height`].
//! - [`texts`] - a text in every language the module writes in, as the fields of a form.
//! - [`call`] - how a tab runs commands off the UI thread and how its `*.view` command brings it up.

#![forbid(unsafe_code)]

pub mod call;
pub mod lists;
pub mod local;
pub mod picker;
pub mod texts;

/// The Russian of this crate's texts.
pub const FORMS_RU: &str = include_str!("ru.lua");

/// Gives the shell this crate's translations.
pub fn install(b: &mut gz_app::ShellBuilder) {
    b.translation(FORMS_RU);
}

/// "name.eng: here "Ivan", on disk "Petro"": one value both the form and the file changed.
#[must_use]
pub fn conflict_line(c: &gz_luadata::Conflict) -> String {
    let show = |v: &Option<gz_luadata::Value>| match v {
        None => "removed".to_owned(),
        Some(v) => gz_luadata::inline(v).unwrap_or_else(|| "a long text".to_owned()),
    };
    format!("{}: here {}, on disk {}", gz_luadata::path::show(&c.path), show(&c.mine), show(&c.theirs))
}

#[cfg(test)]
mod i18n_tests {
    #[test]
    fn the_catalog_reads_with_the_kits_and_the_shells() {
        let c = gz_ui::i18n::Catalog::parse(&[gz_ui::i18n::KIT_RU, gz_app::lang::SHELL_RU, super::FORMS_RU])
            .expect("the catalogs read");
        let p = gz_ui::i18n::problems(&c);
        assert!(p.is_empty(), "{}", p.join("\n"));
    }
}
