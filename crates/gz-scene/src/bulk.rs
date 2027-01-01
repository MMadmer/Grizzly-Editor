//! The painted layers as the scene keeps them - the AI map, the detail objects, the wallmarks - and
//! the one way they change. What works a change out, and the commands, are `gz-scene-layers`'.
//!
//! - The data is the scene's [`crate::BulkData`]: the AI map in tiles ([`crate::tools::AiMapPart`],
//!   exact nodes and the packed ones the files hold), the details, the wallmarks.
//! - Every change is one [`BulkEdit`] sent as [`crate::SceneCmd::Bulk`]: the new parts, computed
//!   from a snapshot and refused when the scene moved meanwhile. One undo step each, a brush stroke
//!   one merged step; a change of the selection alone is no undo step and leaves nothing unsaved.
//! - The panels' switches ([`BulkToolState`]: Ignore Constraints, Auto Link, the link mode, the
//!   ignored materials, the detail slots' selection) live in [`crate::ToolSettings::bulk`]; Undo
//!   does not take them back.

use std::sync::Arc;

use gz_base::SmolStr;
use gz_editor::CmdError;
use gz_store::Apply;

use crate::apply::SceneReply;
use crate::model::SceneState;
use crate::tools::{AiMapPart, DetailsPart, WallmarkPart};

/// The section of the scene's reference (`docs/assets/SCENE.md`) on what the painted layers lie on.
pub const REFERENCE: &str = "## The ground of the painted layers\n\n\
The AI map, the detail objects and the wallmarks lie on **the ground**: every static scene object the collision \
build takes (not in visual mode, its library object not dynamic, no sound occluder, no HOM), every terrain and \
the voxel terrain. A layer narrows it \
only by:\n\n\
- an explicit list of object names - the AI map's and the details' own list, kept in their layer files (a list \
that names every static object is the same as none; terrains are ground whatever it names);\n\
- for the AI map, the **AI Map Bounds** volume: a shape of usage `ai_map_bounds` (2, beside `common` 0 and \
`level_bound` 1). With one or more such shapes the map is generated inside their box, without one over the whole \
ground.\n\n\
The AI map's generation parameters are the layer's own (`scene.ai_map action=set`). The build regenerates an AI \
map it generated itself when the ground, the bounds or the parameters moved, and keeps a map the author edited \
(`build.state` in the level folder says which). The nodes' covers are no part of the layer: the build measures \
them - how far each side of a node is open to those who stand around it, standing and crouching - against every \
static object, terrain and the voxel terrain, whatever list narrows the ground, so an object that moves makes \
`level.ai` stale and leaves the nodes where they are. The detail objects are the game's 2 m slots, painted per mesh \
(`scene.details`); the layer keeps its meshes with their density, scale range and waving.\n\n";

/// What a side button does to the links.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LinkMode {
    #[default]
    Add,
    Remove,
    Invert,
}

impl LinkMode {
    #[must_use]
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s.to_ascii_lowercase().as_str() {
            "add" | "append" => Self::Add,
            "remove" => Self::Remove,
            "invert" => Self::Invert,
            _ => return None,
        })
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Add => "add",
            Self::Remove => "remove",
            Self::Invert => "invert",
        }
    }
}

/// The switches of the AI map panel and the detail slots' selection.
#[derive(Clone, Debug, PartialEq)]
pub struct BulkToolState {
    /// Ignore Constraints: nodes made and linked whatever the height and slope limits say.
    pub ignore_constraints: bool,
    /// Auto Link: a node added links to its neighbours.
    pub auto_link: bool,
    /// What a side button does.
    pub link_mode: LinkMode,
    /// The game materials the AI map is not generated on.
    pub ignored: Vec<SmolStr>,
    /// Whether each detail slot is selected.
    pub slots_selected: Arc<[bool]>,
}

impl Default for BulkToolState {
    fn default() -> Self {
        Self {
            ignore_constraints: false,
            auto_link: true,
            link_mode: LinkMode::Add,
            ignored: Vec::new(),
            slots_selected: Arc::from([]),
        }
    }
}

/// What kind of change an edit is.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Kind {
    /// Content: an undo step.
    #[default]
    Step,
    /// Only the selection (node, slot or mark flags): no undo step, nothing unsaved.
    Selection,
    /// Only the panels' switches.
    Switches,
}

/// A change of the bulk tools, one undo step.
#[derive(Clone, Debug, Default)]
pub struct BulkEdit {
    /// The snapshot it was computed from; `None` when it was computed inside the store.
    pub serial: Option<u64>,
    /// `Some(None)` removes the part.
    pub ai_map: Option<Option<Arc<AiMapPart>>>,
    pub details: Option<Option<Arc<DetailsPart>>>,
    pub wallmarks: Option<Option<Arc<WallmarkPart>>>,
    pub tools: Option<BulkToolState>,
    pub kind: Kind,
    pub label: String,
    /// A gesture's key: edits with one key in a row are one undo step.
    pub merge: Option<SmolStr>,
}

impl BulkEdit {
    #[must_use]
    pub fn new(label: &str, serial: u64) -> Self {
        Self { serial: Some(serial), label: label.to_owned(), ..Self::default() }
    }

    #[must_use]
    pub fn selection(mut self) -> Self {
        self.kind = Kind::Selection;
        self
    }

    #[must_use]
    pub fn with_ai(mut self, part: AiMapPart) -> Self {
        self.ai_map = Some(Some(Arc::new(part)));
        self
    }

    #[must_use]
    pub fn with_details(mut self, part: DetailsPart) -> Self {
        self.details = Some(Some(Arc::new(part)));
        self
    }

    #[must_use]
    pub fn with_wallmarks(mut self, part: WallmarkPart) -> Self {
        self.wallmarks = Some(Some(Arc::new(part)));
        self
    }

    fn is_empty(&self) -> bool {
        self.ai_map.is_none() && self.details.is_none() && self.wallmarks.is_none() && self.tools.is_none()
    }
}

/// Applies an edit (the store's side of [`SceneCmd::Bulk`]).
pub(crate) fn apply(state: &mut SceneState, e: BulkEdit, cx: &mut Apply) -> Result<SceneReply, CmdError> {
    if let Some(serial) = e.serial
        && serial != state.serial
    {
        return Err(CmdError::busy("the scene changed meanwhile; ask again"));
    }
    if e.is_empty() {
        cx.unchanged();
        return Ok(SceneReply::None);
    }
    if let Some(a) = e.ai_map {
        state.bulk.ai_map = a;
    }
    if let Some(d) = e.details {
        state.bulk.details = d;
    }
    if let Some(w) = e.wallmarks {
        state.bulk.wallmarks = w;
    }
    if let Some(t) = e.tools {
        state.tools.bulk = t;
    }
    match e.kind {
        Kind::Step => {
            state.serial += 1;
            match e.merge {
                Some(key) => cx.undoable_merged(e.label, key),
                None => cx.undoable(e.label),
            }
        }
        // a computation from a snapshot before the selection changed is stale
        Kind::Selection => state.serial += 1,
        Kind::Switches => {}
    }
    Ok(SceneReply::None)
}
