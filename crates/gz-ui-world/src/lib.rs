//! The World Rules tab (docs/UI_DESIGN.md, section 6, "World Rules"; docs/rules/world-pda-screens.md).
//!
//! - [`world`]: the `world_rules` singleton tab, saved to `mod.ltx` as it is
//!   edited through `world.set`: Original Game, Player Start and Starting Kit on the surface,
//!   Applies On, Playable Area and Transitions under one folded More; a problems bar and drawer
//!   only when there are problems. Empty World... asks through `dlg.empty_world`.
//! - [`register`] - `world.view`; [`install`] - the tab and its Mod menu row (at
//!   `gz_ui_mod::mod_menu_slot`).
//!
//! The levels World Rules picks are the kit's `PickList`; the item picker and the fields are
//! `gz-ui-forms`'.
//!
//! Nothing here writes a file or computes inside a frame: every edit is a command or a service
//! call on the pools (`world.set`, `scene.place`, `viewport.camera`); what a frame shows comes from
//! snapshots and from data read on the pools.

#![forbid(unsafe_code)]

mod view_cmd;
pub mod world;

use gz_app::{Action, ShellBuilder, args};
use gz_editor::Registry;
use gz_ui::Icon;

/// Plugs the World Rules tab and its Mod menu row into the shell.
pub fn install(b: &mut ShellBuilder) {
    b.translation(include_str!("ru.lua"));
    world::install(b);
    b.action(
        Action::new(gz_ui_mod::menu::WORLD_RULES, "World Rules", "Mod", "ui.tab")
            .icon(Icon::World)
            .args(|_| args(&[("action", "open"), ("kind", world::TAB)]))
            .enabled(gz_ui_mod::menu::with_project),
    );
    gz_ui_mod::menu::row(b, gz_ui_mod::menu::WORLD_RULES, None);
}

/// The command of this package: `world.view`.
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
