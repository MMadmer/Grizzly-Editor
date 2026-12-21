//! The dressing of a level the game draws from the module's text: a decor model (`[model:]` of
//! the level's `overlay.things`) and a camera (`[camera:]`). Their keys in the scene's files are
//! `crate::format::fields`; the level build writes them (`gz-export-level`'s `things.rs`).

use gz_base::SmolStr;

use crate::model::{ObjData, Object};

/// The field of view a camera looks with when its file says none, and the game's bounds.
pub const CAMERA_FOV: f32 = 55.0;
pub const CAMERA_FOV_MIN: f32 = 5.0;
pub const CAMERA_FOV_MAX: f32 = 140.0;
/// The bounds the game keeps a decor model's scale and motion speed in.
pub const DECOR_SCALE_MIN: f32 = 0.01;
pub const DECOR_SCALE_MAX: f32 = 100.0;
pub const DECOR_SPEED_MAX: f32 = 10.0;
/// How large the editor draws a camera.
pub const CAMERA_SIZE: f32 = 0.3;

/// A model that stands in the level as decor: drawn, casting and taking shadows, its cycle
/// played over and over; nothing collides with it and nothing saves it.
#[derive(Clone, Debug, PartialEq)]
pub struct DecorData {
    /// The model: a model of the game by its name under `meshes` (`dynamics\guitar`, without
    /// `.ogf`), or a model asset of the project (`models/guitar.meshasset`).
    pub visual: SmolStr,
    /// One of the model's own motions, played over and over; empty: none. The editor shows the
    /// model in its first frame.
    pub cycle: SmolStr,
    /// How fast the cycle plays, 0 to 10.
    pub speed: f32,
    /// Another decor model of the scene it hangs on; empty: none.
    pub parent: SmolStr,
    /// The bone of the parent it hangs on, where the bone stands in the first frame of the
    /// parent's cycle: the place it keeps on the bone while the cycle plays.
    pub bone: SmolStr,
}

impl Default for DecorData {
    fn default() -> Self {
        Self {
            visual: SmolStr::default(),
            cycle: SmolStr::default(),
            speed: 1.0,
            parent: SmolStr::default(),
            bone: SmolStr::default(),
        }
    }
}

impl DecorData {
    /// Whether the visual is a model asset of the project.
    #[must_use]
    pub fn is_asset(&self) -> bool {
        self.visual.trim().to_ascii_lowercase().ends_with(".meshasset")
    }
}

/// A place to look at the level from: where it stands and where it looks are its object's.
#[derive(Clone, Debug, PartialEq)]
pub struct CameraData {
    /// The field of view, degrees.
    pub fov: f32,
}

impl Default for CameraData {
    fn default() -> Self {
        Self { fov: CAMERA_FOV }
    }
}

/// What parts a compiled model's reference from the cycle it stands in the first frame of:
/// `<name>.ogf#<cycle>`.
pub const POSE_MARK: char = '#';

/// The library reference a decor model is drawn with: a model asset by its path, a model of the
/// game as `<name>.ogf`, and one that plays a cycle as `<name>.ogf#<cycle>` - the model in the
/// cycle's first frame, as the game shows it. `None` for one without a model.
#[must_use]
pub fn decor_ref(o: &Object) -> Option<String> {
    let ObjData::Decor(d) = &o.data else { return None };
    posed_ref(&d.visual, &d.cycle)
}

/// [`decor_ref`] of a visual and a cycle as the file says them.
#[must_use]
pub fn posed_ref(visual: &str, cycle: &str) -> Option<String> {
    let model = model_ref(visual)?;
    let cycle = cycle.trim();
    Some(if cycle.is_empty() || !model.ends_with(".ogf") || cycle.contains(POSE_MARK) {
        model
    } else {
        format!("{model}{POSE_MARK}{cycle}")
    })
}

/// [`decor_ref`] of a visual as the file says it.
#[must_use]
pub fn model_ref(visual: &str) -> Option<String> {
    let v = visual.trim();
    if v.is_empty() {
        return None;
    }
    if v.to_ascii_lowercase().ends_with(".meshasset") {
        return Some(v.replace('\\', "/"));
    }
    let name = match v.len().checked_sub(4) {
        Some(cut) if cut > 0 && v.is_char_boundary(cut) && v[cut..].eq_ignore_ascii_case(".ogf") => &v[..cut],
        _ => v,
    };
    Some(format!("{}.ogf", name.replace('/', "\\")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_visual_is_drawn_by_its_library_reference() {
        assert_eq!(model_ref("dynamics/guitar").as_deref(), Some("dynamics\\guitar.ogf"));
        assert_eq!(model_ref("dynamics\\guitar.OGF").as_deref(), Some("dynamics\\guitar.ogf"));
        assert_eq!(model_ref("models\\guitar.meshasset").as_deref(), Some("models/guitar.meshasset"));
        assert_eq!(model_ref("  "), None);
        // a compiled model playing a cycle stands in its first frame; a model asset has no cycles
        assert_eq!(
            posed_ref("actors/stalker", " sit_idle ").as_deref(),
            Some("actors\\stalker.ogf#sit_idle")
        );
        assert_eq!(posed_ref("actors/stalker", "").as_deref(), Some("actors\\stalker.ogf"));
        assert_eq!(posed_ref("models/hut.meshasset", "idle").as_deref(), Some("models/hut.meshasset"));
    }
}
