//! The tabs that show one asset (docs/UI_DESIGN.md, section 6, "Model Preview and Texture
//! Preview").
//!
//! - **The model preview** ([`model`], the `model` tab): an orbit viewport of its own - a
//!   `gz_render::Renderer` whose target is sized to the canvas, fed a draw list built here (the
//!   model, a floor grid under it, the bones when asked) and shown through the window's egui
//!   renderer - with Frame, Reset View | Wireframe, Bones | Studio / Unlit | Details. The model
//!   is read, measured and made into a mesh on the pools ([`model_load`]); a visual only the
//!   linked game holds draws with the game's textures through [`loader::Sources`], which reads
//!   the project, then the editor, then the game.
//! - **The texture preview** ([`texture`], the `texture` tab): the file read and uploaded on the
//!   pools, as the GPU takes it when it can (BC1-BC7, 32-bit, every level the file holds),
//!   decoded to B8G8R8A8 otherwise ([`texture_load`]); Fit, 1:1, Zoom | RGBA / R / G / B / A |
//!   Mip | Details, pan and zoom at the cursor, a checker clipped to the view.
//!
//! - **The sound preview** ([`sound`], the `sound` tab): one sound asset - Play / Stop, its file
//!   and format, and what the asset says as the property grid of `gz-media`'s sound table, saved
//!   into the file's own text as it is edited; Copyrighted and, under it, Plays Instead
//!   ([`sound_pick`]), the one place the editor says whether a sound is copyrighted.
//!
//! - **The Mixer** ([`mix`], the `mix` tab): one sound mix - Always and its states at the left, a
//!   strip per bus at the right with its volume and highs, the rest of a bus, the ducking and the
//!   limits under More - saved as the sound preview saves; a sound of the module or of the game plays
//!   through the selected strip ([`hear`]).
//!
//! [`install`] plugs the four tabs into the shell. [`register`] adds `preview.model`,
//! `preview.texture`, `preview.sound`, `preview.mix`, `shot.asset` and `shot.models`; [`tab`] is how
//! a command puts a tab up and answers with it.
//!
//! Widgets the kit lacks, local to this crate: [`local::local_heading`] (a preview's title and
//! its facts), [`local::local_ends`] (a row's two end labels), [`local::local_fader`] (the Mixer's
//! faders), [`local::local_frame`] and [`local::pane`].
//!
//! A frame never computes, decodes or touches a file: loads, decodes, uploads, walks and saves
//! run on the pools; a frame registers what arrived with egui and draws it.

#![forbid(unsafe_code)]

pub mod audio;
mod cmd;
pub mod field;
pub mod gpu;
pub mod hands;
pub mod hear;
pub mod image_pass;
pub mod loader;
pub mod local;
pub mod mix;
pub mod mix_load;
pub mod model;
pub mod model_load;
pub mod paths;
pub mod pending;
mod sheet;
pub mod sound;
pub mod sound_pick;
pub mod tab;
pub mod texture;
pub mod texture_load;

use gz_app::ShellBuilder;
use gz_editor::Registry;

/// Plugs the model, texture and sound previews and the Mixer into the shell.
pub fn install(b: &mut ShellBuilder) {
    b.translation(include_str!("ru.lua"));
    b.document("model", model::factory);
    b.document("texture", texture::factory);
    b.document("sound", sound::factory);
    b.document("mix", mix::factory);
}

/// The commands of this package: `preview.*`, `shot.asset`, `shot.models`.
pub fn register(reg: &mut Registry) {
    cmd::register(reg);
}

#[cfg(test)]
mod i18n_tests {
    #[test]
    fn the_catalog_reads_with_the_kits_and_the_shells() {
        let c = gz_ui::i18n::Catalog::parse(&[
            gz_ui::i18n::KIT_RU,
            gz_app::lang::SHELL_RU,
            include_str!("ru.lua"),
        ])
        .expect("the catalogs read");
        let p = gz_ui::i18n::problems(&c);
        assert!(p.is_empty(), "{}", p.join("\n"));
    }
}
