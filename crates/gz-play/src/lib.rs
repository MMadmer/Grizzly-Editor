//! Running the linked game from the editor: the game root Play keeps, what is staged in it, and the
//! game as a process.
//!
//! - [`play_root`] - what may be Play's game root; [`play`] - the root made and refreshed (the
//!   game's loose gamedata mirrored as hard links), the level staged - or, on a level the game has,
//!   the module installed into its `modules\` ([`module_play`]: Play's Player Start, the new game's
//!   mode); the installed engine runs in place on the root's fs config, and an engine that does not
//!   say it can is refused before anything is built.
//! - [`process`] - the game as a `tokio::process` child: its output followed into the job's
//!   stage, Stop ends the whole process tree.
//!
//! The command, `level.play`, is the level build's (`gz-levelbuild`): what is stale is built first.

#![forbid(unsafe_code)]

pub mod module_play;
pub mod play;
pub mod play_root;
pub mod process;
