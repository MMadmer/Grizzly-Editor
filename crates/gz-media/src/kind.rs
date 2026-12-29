//! The media kinds of `gz-asset`: their entries (extension, header, version, the keys
//! each level knows, the check, the reference) and the one read of a file through them - the
//! version checked, an older one migrated.

use std::path::PathBuf;
use std::sync::Arc;

use gz_asset::{KindOps, Migration};
use gz_base::RelPath;
use gz_luadata::{DiffRules, Limits, LuaDoc, Value};
use gz_project::asset_kind::MediaKind;

const MODEL_TOP: &[&str] = &[
    "mesh",
    "source",
    "name",
    "kind",
    "scale",
    "rotate",
    "surfaces",
    "parts",
    "bones",
    "animations",
    "userdata",
];
const MODEL_SURFACE: &[&str] = &["name", "texture", "shader", "compile", "material", "two_sided"];
const MODEL_PART: &[&str] =
    &["shape", "size", "pos", "rot", "surface", "tile", "radius", "height", "sides", "outline"];
const MODEL_BONE: &[&str] = &["name", "shape", "mass", "material"];
const MODEL_ANIMATION: &[&str] = &[
    "name",
    "clip",
    "speed",
    "loop",
    "no_mix",
    "sync_part",
    "foot_steps",
    "root_mover",
    "idle",
    "weapon_bone",
];

const TEXTURE_TOP: &[&str] = &[
    "tex",
    "source",
    "name",
    "use",
    "format",
    "mips",
    "mip_filter",
    "has_alpha",
    "binary_alpha",
    "dither",
    "dither_each_mip",
    "implicit_light",
    "alpha_border",
    "color_border",
    "border_color",
    "fade_to_color",
    "fade_to_alpha",
    "fade_color",
    "fade_amount",
    "fade_delay",
    "material",
    "weight",
    "normal_map",
    "bump",
    "detail",
    "extra_flags",
    "depth",
];
const TEXTURE_BUMP: &[&str] = &["texture", "source", "from", "depth", "parallax"];
const TEXTURE_DETAIL: &[&str] = &["texture", "scale", "on"];

const SOUND_TOP: &[&str] = &[
    "snd",
    "source",
    "name",
    "type",
    "min_distance",
    "max_distance",
    "volume",
    "ai_distance",
    "rule",
    "bus",
    "quality",
    "copyrighted",
    "streamer",
];

const EVENT_TOP: &[&str] = &[
    "sndevent",
    "name",
    "bus",
    "min_distance",
    "max_distance",
    "ai_distance",
    "settles",
    "layers",
    "moments",
];
const EVENT_LAYER: &[&str] = &["sound", "start", "fade", "gain", "pitch"];
const EVENT_MOMENT: &[&str] = &["when", "sound", "sounds", "vary", "fade", "gain", "pitch"];
const EVENT_VARY: &[&str] = &["pitch", "level"];

const MIX_TOP: &[&str] = &["sndmix", "name", "buses", "ducking", "limits", "states"];
const MIX_BUS: &[&str] =
    &["parent", "volume", "slider", "room", "flat_room", "crossfade", "fade_out", "vary_pitch", "vary_level"];
const MIX_DUCK: &[&str] = &["by", "of", "from", "full", "amount", "attack", "release"];
const MIX_LIMIT: &[&str] = &["at_once", "types"];
const MIX_STATE: &[&str] = &["enter", "leave", "others", "buses"];
const MIX_CHANGE: &[&str] = &["volume", "highs"];

/// The keys each level of a kind knows: any other is the author's, kept and noted.
#[must_use]
pub fn known(kind: MediaKind) -> &'static [(&'static str, &'static [&'static str])] {
    match kind {
        MediaKind::Model => &[
            ("", MODEL_TOP),
            ("surfaces.*", MODEL_SURFACE),
            ("parts.*", MODEL_PART),
            ("bones.*", MODEL_BONE),
            ("animations.*", MODEL_ANIMATION),
        ],
        MediaKind::Texture => &[("", TEXTURE_TOP), ("bump", TEXTURE_BUMP), ("detail", TEXTURE_DETAIL)],
        MediaKind::Sound => &[("", SOUND_TOP)],
        MediaKind::SoundEvent => &[
            ("", EVENT_TOP),
            ("layers.*", EVENT_LAYER),
            ("moments.*", EVENT_MOMENT),
            ("moments.*.vary", EVENT_VARY),
        ],
        MediaKind::SoundMix => &[
            ("", MIX_TOP),
            ("buses.*", MIX_BUS),
            ("ducking.*", MIX_DUCK),
            ("limits.*", MIX_LIMIT),
            ("states.*", MIX_STATE),
            ("states.*.others", MIX_CHANGE),
            ("states.*.buses.*", MIX_CHANGE),
        ],
    }
}

/// Where each kind's reference is written down.
#[must_use]
pub fn reference_doc(kind: MediaKind) -> &'static str {
    match kind {
        MediaKind::Model => "docs/assets/MODEL.md",
        MediaKind::Texture => "docs/assets/TEXTURE.md",
        MediaKind::Sound => "docs/assets/SOUND.md",
        MediaKind::SoundEvent => "docs/assets/SOUND_EVENT.md",
        MediaKind::SoundMix => "docs/assets/SOUND_MIX.md",
    }
}

/// The steps from version n to n + 1 of each kind: none yet (every kind is at 1).
const NO_STEPS: &[Migration] = &[];

fn model_rules() -> DiffRules {
    DiffRules::new()
        .order("", MODEL_TOP)
        .keyed("surfaces", "name")
        .keyed("bones", "name")
        .keyed("animations", "name")
}

fn texture_rules() -> DiffRules {
    DiffRules::new().order("", TEXTURE_TOP).order("bump", TEXTURE_BUMP).order("detail", TEXTURE_DETAIL)
}

fn sound_rules() -> DiffRules {
    DiffRules::new().order("", SOUND_TOP)
}

fn event_rules() -> DiffRules {
    DiffRules::new().order("", EVENT_TOP)
}

fn mix_rules() -> DiffRules {
    DiffRules::new()
        .order("", MIX_TOP)
        .order("buses.*", MIX_BUS)
        .order("ducking.*", MIX_DUCK)
        .order("limits.*", MIX_LIMIT)
        .order("states.*", MIX_STATE)
        .order("states.*.others", MIX_CHANGE)
        .order("states.*.buses.*", MIX_CHANGE)
}

/// The entry of a kind, with `steps` as its migrations and `version` as its current version
/// (a test lifts both).
#[must_use]
pub fn ops_with(kind: MediaKind, version: u32, steps: &'static [Migration]) -> KindOps {
    let mut k = KindOps::of(gz_project::AssetKind::Quest);
    k.name = kind.name();
    k.ext = kind.extension();
    k.header = kind.header();
    k.version = version;
    k.limits = Limits::asset();
    k.migrations = steps;
    k.known = known(kind);
    k.reference_doc = reference_doc(kind);
    k.diff_rules = match kind {
        MediaKind::Model => model_rules,
        MediaKind::Texture => texture_rules,
        MediaKind::Sound => sound_rules,
        MediaKind::SoundEvent => event_rules,
        MediaKind::SoundMix => mix_rules,
    };
    k.check = match kind {
        MediaKind::Model => |ed, f| Box::pin(crate::check::check(ed, f, MediaKind::Model)),
        MediaKind::Texture => |ed, f| Box::pin(crate::check::check(ed, f, MediaKind::Texture)),
        MediaKind::Sound => |ed, f| Box::pin(crate::check::check(ed, f, MediaKind::Sound)),
        MediaKind::SoundEvent => |ed, f| Box::pin(crate::check::check(ed, f, MediaKind::SoundEvent)),
        MediaKind::SoundMix => |ed, f| Box::pin(crate::check::check(ed, f, MediaKind::SoundMix)),
    };
    k.reference = match kind {
        MediaKind::Model => |_| Box::pin(async { crate::doc::reference(MediaKind::Model) }),
        MediaKind::Texture => |_| Box::pin(async { crate::doc::reference(MediaKind::Texture) }),
        MediaKind::Sound => |_| Box::pin(async { crate::doc::reference(MediaKind::Sound) }),
        MediaKind::SoundEvent => |_| Box::pin(async { crate::doc::reference(MediaKind::SoundEvent) }),
        MediaKind::SoundMix => |_| Box::pin(async { crate::doc::reference(MediaKind::SoundMix) }),
    };
    k
}

/// The entry of a kind as the editor has it.
#[must_use]
pub fn ops(kind: MediaKind) -> KindOps {
    ops_with(kind, kind.version(), NO_STEPS)
}

/// The value of a file of `kind` through the kind's read: a newer version refused by name, an
/// older one migrated, a syntax error with its line. `rel` names the file in the sentences.
pub fn load_with(ops: &Arc<KindOps>, rel: &str, text: &str) -> Result<Value, String> {
    read_doc(ops, rel, text).map(|doc| doc.value())
}

fn read_doc(ops: &Arc<KindOps>, rel: &str, text: &str) -> Result<LuaDoc, String> {
    let path = RelPath::new(rel).map_err(|e| format!("{rel}: {e}"))?;
    match gz_asset::read_text(ops, path, PathBuf::new(), text, &[]) {
        Ok(f) => Ok(f.doc),
        Err(e) => Err(match (e.problem.line, e.problem.column) {
            (Some(l), Some(c)) => format!("{rel}:{l}:{c}: {}", e.problem.message),
            _ => format!("{rel}: {}", e.problem.message),
        }),
    }
}

/// [`load_with`] with the kind's own entry; the rows of a sound mix are in the order of its file, as
/// the game reads them.
pub fn load(kind: MediaKind, rel: &str, text: &str) -> Result<Value, String> {
    let doc = read_doc(&Arc::new(ops(kind)), rel, text)?;
    Ok(if kind == MediaKind::SoundMix { crate::mix::in_file_order(&doc) } else { doc.value() })
}
