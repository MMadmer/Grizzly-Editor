//! The painting of a scene's layers: the AI map, the detail objects, the wallmarks - all lying on
//! the ground ([`ground`]: every static scene object, narrowed only by a volume or a list).
//!
//! - The layers' data, the panels' switches and the one way they change are the scene's
//!   ([`gz_scene::bulk`]); here is what works a change out. [`commit`] computes an edit from a
//!   snapshot and, refused because the scene moved meanwhile, computes it again; a generation,
//!   which takes long, is dropped and says so.
//! - The work is pure ([`aimap`], [`motion`], [`collide`], [`details`], [`wallmark`]) and runs on
//!   the CPU pool; the generations are jobs of the Task Center (group `scene`).
//! - [`register`] adds `scene.ai_map`, `scene.details` and `scene.wallmarks`.

#![forbid(unsafe_code)]

pub mod aimap;
pub mod cmd;
pub mod collide;
pub mod details;
pub mod ground;
pub mod motion;
pub mod wallmark;

pub use cmd::register;

use std::sync::Arc;

use glam::Vec3;
use gz_base::Origin;
use gz_editor::{CmdError, Editor, Value};
use gz_objlib::library::Library;
use gz_scene::bulk::{BulkEdit, BulkToolState, Kind};
use gz_scene::{SceneCmd, SceneService, SceneState};
use parking_lot::RwLock;

/// What a computed change answers besides the edit.
pub type Outcome = (BulkEdit, Value);

/// Computes a change from the snapshot there is now and sends it; when the scene moved while it
/// was computed the result is dropped and computed again (four times at most). `f` runs on the
/// CPU pool.
pub async fn commit<F>(
    editor: &Arc<Editor>,
    svc: &SceneService,
    origin: Origin,
    f: F,
) -> Result<Value, CmdError>
where
    F: Fn(&SceneState, &Library) -> Result<Outcome, CmdError> + Send + Sync + 'static,
{
    let f = Arc::new(f);
    let mut last = CmdError::busy("the scene kept changing; ask again");
    for _ in 0..4 {
        let snap = svc.store.snapshot();
        if !snap.valid {
            return Err(CmdError::not_found("No scene is open."));
        }
        let lib = svc.library.clone();
        let g = f.clone();
        let (edit, answer) = editor.exec.cpu(move || g(&snap, &lib)).await?;
        match svc.store.send(SceneCmd::Bulk(Box::new(edit)), origin).await {
            Ok(_) => return Ok(answer),
            Err(e) if e.code == "busy" => last = e,
            Err(e) => return Err(e),
        }
    }
    Err(last)
}

/// Sets the panels' switches.
pub async fn set_switches(
    svc: &SceneService,
    origin: Origin,
    f: impl FnOnce(&mut BulkToolState),
) -> Result<BulkToolState, CmdError> {
    let mut s = svc.store.snapshot().tools.bulk.clone();
    f(&mut s);
    let edit = BulkEdit { tools: Some(s.clone()), kind: Kind::Switches, ..BulkEdit::default() };
    svc.store.send(SceneCmd::Bulk(Box::new(edit)), origin).await?;
    Ok(s)
}

/// What the viewport's camera is now: where it stands, where it looks, its up and right axes and
/// its heading - what a wallmark is laid by and the AI map's pad turns with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ViewInfo {
    pub position: Vec3,
    pub forward: Vec3,
    pub top: Vec3,
    pub right: Vec3,
    pub heading: f32,
}

type ViewSource = Box<dyn Fn() -> Option<ViewInfo> + Send + Sync>;

/// The viewport's camera axes, for the tools that must not depend on the viewport. The viewport
/// fills it; until it does, there is none.
#[derive(Default)]
pub struct ViewAxes {
    source: RwLock<Option<ViewSource>>,
}

impl ViewAxes {
    pub fn of(editor: &Editor) -> Arc<ViewAxes> {
        editor.services.get_or_init(ViewAxes::default)
    }

    /// The viewport says how to read its camera; a later call replaces the earlier one.
    pub fn provide(&self, f: impl Fn() -> Option<ViewInfo> + Send + Sync + 'static) {
        *self.source.write() = Some(Box::new(f));
    }

    #[must_use]
    pub fn filled(&self) -> bool {
        self.source.read().is_some()
    }

    #[must_use]
    pub fn get(&self) -> Option<ViewInfo> {
        self.source.read().as_ref().and_then(|f| f())
    }
}
