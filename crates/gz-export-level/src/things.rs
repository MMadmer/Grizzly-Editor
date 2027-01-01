//! What a level takes from a module as text: `levels\<level>\overlay.things`, which the game
//! reads beside the level's own files (its `XMS_ARCHITECTURE.md`, 8.5; a game says
//! `level-things` among its abilities).
//!
//! - Over a level of the game ([`Over::Game`]) it holds everything the module adds beside its
//!   picture, its collision and its spawns: the sounds, the particle effects, the lights that
//!   shine in the game, the environment modifiers, the glows, the fog volumes and the sound
//!   environments.
//! - On a level of the module's own ([`Over::Own`]) the level's own files carry most of that,
//!   and the file holds what they cannot: the glows (the game draws none of a level's own
//!   file), the sound environments (the level compiler makes no file of them) and the spot
//!   lights that shine in the game (the game loads every light of a level's own file as a
//!   point light).
//! - On either, the decor models and the cameras: no file of a level carries them. A game reads
//!   them when it states [`MODELS_ABILITY`]; for any other they are left out with a sentence.
//! - On either, the AI links (a jump, a drop, a ladder, a door): the ways over a gap of the
//!   level's AI map, for a game that states [`LINKS_ABILITY`].
//!
//! Blocks of `[kind:name]` with `key = value` lines, numbers separated by commas, metres and
//! radians as the game holds them. Nothing of the level's own is replaced: the game puts these
//! beside what the level has.

use std::collections::{BTreeMap, HashMap};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use gz_scene::math::{Mat4, Vec3, box_parts};
use gz_scene::objects::{
    CF_BOX, CameraData, DecorData, FLICKER_FIRE, FLICKER_NONE, FV_EMITTER, FV_OCCLUSION, GlowShader,
    LT_DIRECT, LT_SPOT, PointKind, SHAPE_TRODDEN_SNOW, ShapeData, decor, env_flags, glow_shader, light_flags,
};
use gz_scene::{ObjData, Object, SceneState};

/// The ability a game states when it reads the file.
pub const ABILITY: &str = "level-things";
/// The ability a game states when it shows the file's decor models and cameras.
pub const MODELS_ABILITY: &str = gz_game::version::words::LEVEL_MODELS;
/// The ability a game states when its creatures go by the file's AI links.
pub const LINKS_ABILITY: &str = gz_game::version::words::LEVEL_LINKS;

/// What the file asks of the models its decor models wear. Its answers may read files: the
/// writer runs on the IO pool when it is given a library.
pub trait Models {
    /// The name the game knows a model asset of the project by - a dynamic model asset the
    /// module build publishes as a model of its own; `None` when it publishes none.
    fn published(&self, reference: &str) -> Option<String>;
    /// Where a bone of a model stands in the pose the reference names (the first frame of a
    /// cycle, `<name>.ogf#<cycle>`; else at rest), in the model's space; `None` when the model or
    /// the bone is not there.
    fn bone(&self, reference: &str, bone: &str) -> Option<Mat4>;
}

/// No model can be read: a decor model on a bone, or one that wears a model asset, is left out
/// with a sentence.
pub struct NoModels;

impl Models for NoModels {
    fn published(&self, _: &str) -> Option<String> {
        None
    }

    fn bone(&self, _: &str, _: &str) -> Option<Mat4> {
        None
    }
}

impl Models for gz_objlib::library::Library {
    fn published(&self, reference: &str) -> Option<String> {
        self.load(reference).ok()?.published.as_ref().map(ToString::to_string)
    }

    fn bone(&self, reference: &str, bone: &str) -> Option<Mat4> {
        self.load(reference).ok()?.bone_at_rest(bone)
    }
}

/// What a writing takes besides the scene.
pub struct Options<'a> {
    /// The models the decor models wear.
    pub models: &'a dyn Models,
    /// Whether the game shows decor models and cameras ([`MODELS_ABILITY`]).
    pub models_shown: bool,
    /// Whether the game reads AI links ([`LINKS_ABILITY`]).
    pub links_read: bool,
}

/// Whose level the file is written for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Over {
    /// A level of the game: what the scene marks as the module's own.
    Game,
    /// A level of the module's own: every object of the scene.
    Own,
}

/// How many things of each kind the file holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub sounds: u32,
    pub particles: u32,
    pub lights: u32,
    pub envs: u32,
    pub glows: u32,
    pub fogs: u32,
    pub sound_envs: u32,
    pub models: u32,
    pub cameras: u32,
    pub trodden: u32,
    pub links: u32,
}

impl Counts {
    #[must_use]
    pub fn total(&self) -> u32 {
        self.named().iter().map(|(_, n)| n).sum()
    }

    /// The counts by the names the answers use.
    #[must_use]
    pub fn named(&self) -> [(&'static str, u32); 11] {
        [
            ("sounds", self.sounds),
            ("particles", self.particles),
            ("lights", self.lights),
            ("envs", self.envs),
            ("glows", self.glows),
            ("fogs", self.fogs),
            ("sound_envs", self.sound_envs),
            ("models", self.models),
            ("cameras", self.cameras),
            ("trodden", self.trodden),
            ("links", self.links),
        ]
    }
}

/// The file with what it holds and what it could not say as the scene has it, a sentence each.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Things {
    pub text: String,
    pub counts: Counts,
    pub warnings: Vec<String>,
}

/// The radius of a patch of trodden snow the game takes, metres (its reader clamps to it).
const TRODDEN_RADIUS: (f32, f32) = (0.3, 50.0);

/// `<project>\levels\<level>\overlay.things`.
#[must_use]
pub fn path(root: &Path, level: &str) -> PathBuf {
    crate::gather::level_dir(root, level).join("overlay.things")
}

/// The file's first line: what tells a file the level build made from one somebody wrote.
pub const HEADER: &str = "; What the module adds to the level beside its picture and its spawns. Made by the level build: do not edit.";

/// The version of the file the build writes (`[things] version`): the game reads every version up
/// to its own and refuses a newer one by name (its `XMS_ARCHITECTURE.md` 8.5). A change of the
/// file is a new version, with its step in the game.
pub const VERSION: u32 = 1;

/// Whether a file of this text is the level build's own: it starts with the build's line. A
/// file that does not was written by somebody, and the build neither replaces nor removes it.
#[must_use]
pub fn is_builds(text: &str) -> bool {
    text.trim_start_matches('\u{feff}').starts_with(HEADER)
}

/// A name as a line of the file says one - a sound, an effect, a texture, a shader, an
/// environment, a profile: back slashes between its folders. `None` for a name the file cannot
/// say: an empty one, or one with a `;` (the rest of the line would be a comment) or a line
/// break (the rest would be another line of the block).
fn said(name: &str) -> Option<String> {
    let name = name.trim();
    (!name.is_empty() && !name.contains([';', '\r', '\n'])).then(|| name.replace('/', "\\"))
}

/// The sentence for a thing left out for a name the file cannot say.
fn unsayable(what: &str, object: &str, key: &str, value: &str) -> String {
    format!(
        "The {what} {object} is left out: its {key} '{}' cannot be written into the file (a name has no `;` and no line break).",
        value.escape_debug()
    )
}

/// A block's name as the file takes it: the object's, with what would end the header or start
/// a comment there (a bracket, `;`, a line break) replaced - the name only tells the blocks apart.
fn block_name(name: &str) -> String {
    name.chars().map(|c| if matches!(c, ']' | '[' | ';' | '\r' | '\n') { '_' } else { c }).collect()
}

/// The glow's flag for a size that is the same on the screen at any distance.
const GLOW_FIXED_SIZE: u16 = 1 << 0;

fn num(v: f32) -> String {
    // the shortest text that reads back to the value; a zero has no sign
    if v == 0.0 { "0".to_owned() } else { format!("{v}") }
}

fn vec3(v: Vec3) -> String {
    format!("{}, {}, {}", num(v.x), num(v.y), num(v.z))
}

/// A colour `0x00RRGGBB` as three numbers from 0 to 1.
fn colour(c: u32) -> String {
    let part = |shift: u32| num(((c >> shift) & 0xff) as f32 / 255.0);
    format!("{}, {}, {}", part(16), part(8), part(0))
}

/// Where a light of the scene looks, as the level build tells it.
fn direction(heading: f32, pitch: f32) -> Vec3 {
    let (sh, ch) = heading.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    Vec3::new(-cp * sh, sp, cp * ch)
}

/// A box of the level as the file says one: where its middle is, how it is turned (heading,
/// pitch, bank) and how large it is. `skewed` when the matrix is no straight box, which the game
/// cannot be told.
struct BoxSaid {
    position: Vec3,
    rotation: Vec3,
    size: Vec3,
    skewed: bool,
}

fn box_of(m: &Mat4) -> BoxSaid {
    let b = box_parts(m);
    BoxSaid {
        position: b.position,
        rotation: Vec3::new(b.rotation.y, b.rotation.x, b.rotation.z),
        size: b.size,
        skewed: b.skewed,
    }
}

/// The boxes a shape of an object fills in the level. A sphere is said as the box around it.
fn boxes_of(o: &Object, shape: &ShapeData) -> (Vec<BoxSaid>, bool) {
    let world = o.world();
    let mut spheres = false;
    let boxes = shape
        .shapes
        .iter()
        .map(|sh| {
            if sh.kind == CF_BOX {
                box_of(&Mat4::mul_43(&world, &sh.matrix()))
            } else {
                spheres = true;
                let mut around = Mat4::IDENTITY;
                let d = sh.radius() * 2.0;
                (around.0[0][0], around.0[1][1], around.0[2][2]) = (d, d, d);
                let c = sh.center();
                (around.0[3][0], around.0[3][1], around.0[3][2]) = (c.x, c.y, c.z);
                box_of(&Mat4::mul_43(&world, &around))
            }
        })
        .collect();
    (boxes, spheres)
}

/// The patches of trodden snow a shape of an object makes: a sphere the disc of its circle, a box the
/// path along its longer side, as wide as its shorter one (the box's height says nothing). Each is
/// where it starts, where it ends (the start again for a disc) and its radius.
fn trodden_of(o: &Object, shape: &ShapeData) -> Vec<(Vec3, Vec3, f32)> {
    let world = o.world();
    let row = |m: &Mat4, i: usize| Vec3::new(m.0[i][0], m.0[i][1], m.0[i][2]);
    shape
        .shapes
        .iter()
        .map(|sh| {
            if sh.kind == CF_BOX {
                let m = Mat4::mul_43(&world, &sh.matrix());
                let (x, y, z, mut c) = (row(&m, 0), row(&m, 1), row(&m, 2), row(&m, 3));
                // the path lies on the box's base: the game measures a roof over it from there
                c.y -= 0.5 * (x.y.abs() + y.y.abs() + z.y.abs());
                let flat = |v: Vec3| Vec3::new(v.x, 0.0, v.z);
                let (long, short) = if flat(x).length() >= flat(z).length() {
                    (flat(x), flat(z))
                } else {
                    (flat(z), flat(x))
                };
                let radius = short.length() * 0.5;
                let half = (long.length() * 0.5 - radius).max(0.0);
                let along = long.normalize_or_zero() * half;
                (c - along, c + along, radius)
            } else {
                let c = world.transform_tiny(sh.center());
                let scale = (row(&world, 0).length() + row(&world, 2).length()) * 0.5;
                (c, c, sh.radius() * scale)
            }
        })
        .collect()
}

/// A name of the game's own as its reader of the file takes one: letters, digits and
/// `_ - \ / $` and spaces (the game's `plain_name`; change both or neither).
fn plain_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() < 128
        && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '\\' | '/' | '$' | ' '))
}

/// A file name under a folder of the game as its reader takes one: a plain name with dots that
/// never step up, not from the root (the game's `plain_file`; change both or neither).
fn plain_file(name: &str) -> bool {
    !name.is_empty()
        && name.len() < 128
        && !name.contains("..")
        && !name.starts_with(['\\', '/'])
        && name.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '\\' | '/' | '.'))
}

/// The block of a decor model, or the sentence it is left out with. `written` tells whether the
/// file holds an object of the scene: a parent must be one of its decor models.
fn decor_block(
    scene: &SceneState,
    o: &Object,
    d: &DecorData,
    models: &dyn Models,
    written: &dyn Fn(&Object) -> bool,
) -> Result<String, String> {
    let name = &o.name;
    named_for_the_game("decor model", name)?;
    if d.visual.trim().is_empty() {
        return Err(format!("The decor model {name} names no model: it is left out."));
    }
    let visual = if d.is_asset() {
        decor::model_ref(&d.visual).and_then(|r| models.published(&r)).ok_or_else(|| {
            format!(
                "The decor model {name} wears the model asset {}, which the module does not publish as a model of its own (only a dynamic model asset is): it is left out.",
                d.visual
            )
        })?
    } else {
        d.visual.trim().to_owned()
    };
    let visual = visual.replace('/', "\\");
    let visual = match visual.len().checked_sub(4) {
        Some(cut) if visual.is_char_boundary(cut) && visual[cut..].eq_ignore_ascii_case(".ogf") => {
            visual[..cut].to_owned()
        }
        _ => visual,
    };
    if !plain_file(&visual) {
        return Err(format!(
            "The decor model {name} is left out: its model '{}' is no name the game takes (letters, digits, `_`, `-`, `.` and folders, never `..`).",
            visual.escape_debug()
        ));
    }
    let cycle = d.cycle.trim();
    if !cycle.is_empty() && !plain_name(cycle) {
        return Err(format!(
            "The decor model {name} is left out: its motion '{}' is no name the game takes (letters, digits, `_`, `-`, `$`, spaces and folders).",
            cycle.escape_debug()
        ));
    }
    let world = o.world();
    let (place, parent) = if d.parent.trim().is_empty() {
        let r = o.rotation();
        (
            BoxSaid {
                position: o.position(),
                rotation: Vec3::new(r.y, r.x, r.z),
                size: o.scale(),
                skewed: false,
            },
            None,
        )
    } else {
        let parent_name = d.parent.trim();
        let Some(p) = scene.objects.values().find(|p| p.name == parent_name) else {
            return Err(format!(
                "The decor model {name} hangs on {parent_name}, which is no object of the scene: it is left out."
            ));
        };
        let ObjData::Decor(pd) = &p.data else {
            return Err(format!(
                "The decor model {name} hangs on {parent_name}, which is no decor model: it is left out."
            ));
        };
        if !written(p) {
            return Err(format!(
                "The decor model {name} hangs on {parent_name}, which the file does not hold (it is not the module's own): it is left out."
            ));
        }
        if !plain_name(&block_name(parent_name)) {
            return Err(format!(
                "The decor model {name} is left out: the name of {parent_name}, which it hangs on, is no name the game takes for a parent (letters, digits, `_`, `-`, `$`, spaces and folders)."
            ));
        }
        let bone = d.bone.trim();
        if !plain_name(bone) {
            return Err(format!(
                "The decor model {name} hangs on {parent_name} and names no bone of it: it is left out."
            ));
        }
        let on_bone = gz_scene::objects::decor_ref(p)
            .and_then(|r| models.bone(&r, bone))
            .ok_or_else(|| {
                format!(
                    "The decor model {name} hangs on the bone {bone} of {parent_name}, which its model {} does not have, or the model could not be read: it is left out.",
                    pd.visual
                )
            })?;
        // the game places it at its parent's place times the bone times its own: its own is
        // what is left of where it stands in the scene
        let parent_at = Mat4::mul_43(&p.world(), &on_bone);
        let local = Mat4::mul_43(&Mat4::invert_43(&parent_at), &world);
        (box_of(&local), Some((block_name(parent_name), bone.to_owned())))
    };
    let s = place.size;
    let scale = (s.x + s.y + s.z) / 3.0;
    let mut out = format!(
        "\r\n[model:{}]\r\nvisual = {visual}\r\nposition = {}\r\nrotation = {}\r\n",
        block_name(name),
        vec3(place.position),
        vec3(place.rotation),
    );
    if (scale - 1.0).abs() > 1e-4 {
        let _ =
            write!(out, "scale = {}\r\n", num(scale.clamp(decor::DECOR_SCALE_MIN, decor::DECOR_SCALE_MAX)));
    }
    if !cycle.is_empty() {
        let _ = write!(out, "motion = {cycle}\r\n");
        if (d.speed - 1.0).abs() > 1e-4 {
            let _ = write!(out, "speed = {}\r\n", num(d.speed.clamp(0.0, decor::DECOR_SPEED_MAX)));
        }
    }
    if let Some((parent, bone)) = parent {
        let _ = write!(out, "parent = {parent}\r\nbone = {bone}\r\n");
    }
    Ok(out)
}

/// Whether a decor model is scaled the same way in every direction, as the game scales one.
fn evenly_scaled(o: &Object) -> bool {
    let s = o.scale();
    let mid = (s.x + s.y + s.z) / 3.0;
    [s.x, s.y, s.z].iter().all(|v| (v - mid).abs() <= 1e-3 * mid.abs().max(1.0))
}

/// The longest name of a block the game's reader keeps whole: a decor model and a camera are
/// found by theirs (the game's reader of a level's things; change both or neither).
const BLOCK_NAME_MAX: usize = 64;

/// A decor model or a camera is found in the game by its name, which the game reads up to
/// [`BLOCK_NAME_MAX`] bytes: a longer one is left out rather than found as another.
fn named_for_the_game(what: &str, name: &str) -> Result<(), String> {
    if block_name(name).len() > BLOCK_NAME_MAX {
        return Err(format!(
            "The {what} {name} is left out: the game reads a name of {BLOCK_NAME_MAX} bytes at most and finds it by that name."
        ));
    }
    Ok(())
}

/// The block of a camera, or the sentence it is left out with.
fn camera_block(o: &Object, c: &CameraData) -> Result<String, String> {
    named_for_the_game("camera", &o.name)?;
    let r = o.rotation();
    let mut out = format!(
        "\r\n[camera:{}]\r\nposition = {}\r\ndirection = {}\r\nfov = {}\r\n",
        block_name(&o.name),
        vec3(o.position()),
        vec3(direction(r.y, r.x)),
        num(c.fov.clamp(decor::CAMERA_FOV_MIN, decor::CAMERA_FOV_MAX)),
    );
    if r.z.abs() > 1e-4 {
        let _ = write!(out, "bank = {}\r\n", num(r.z));
    }
    Ok(out)
}

fn box_lines(out: &mut String, b: &BoxSaid) {
    let _ = write!(
        out,
        "position = {}\r\nrotation = {}\r\nsize = {}\r\n",
        vec3(b.position),
        vec3(b.rotation),
        vec3(b.size)
    );
}

/// The file for what the scene holds; `None` when it holds none of it. Decor models are written
/// as a game that shows them reads them, with no model read: one that hangs on a bone or wears a
/// model asset is left out ([`text_with`] reads them).
#[must_use]
pub fn text(scene: &SceneState, over: Over) -> Option<Things> {
    text_with(scene, over, &Options { models: &NoModels, models_shown: true, links_read: true })
}

/// The file for what the scene holds, the decor models' models read through `opts`; `None` when
/// it holds none of it.
#[must_use]
pub fn text_with(scene: &SceneState, over: Over, opts: &Options<'_>) -> Option<Things> {
    let mut out = format!("{HEADER}\r\n[things]\r\nversion = {VERSION}\r\n");
    let mut n = Counts::default();
    let mut warnings = Vec::new();
    let game = over == Over::Game;
    let written = |o: &Object| !o.marks.base && !o.marks.removed && (!game || o.marks.authored);
    let (mut unshown, mut unread) = (0u32, 0u32);
    let mut names: Vec<&Object> = scene.objects.values().filter(|o| written(o)).map(|o| &**o).collect();
    names.sort_by_cached_key(|o| o.name.to_lowercase());
    // the decor models first, by name: one that hangs on a model left out is left out with it,
    // which the game would do with no more than a line of its log
    let mut decor_blocks: Vec<Option<Result<String, String>>> = vec![None; names.len()];
    if opts.models_shown {
        let mut by_name: HashMap<&str, usize> = HashMap::new();
        for (i, o) in names.iter().enumerate() {
            if let ObjData::Decor(d) = &o.data {
                by_name.entry(o.name.as_str()).or_insert(i);
                decor_blocks[i] = Some(decor_block(scene, o, d, opts.models, &written));
            }
        }
        loop {
            let orphan = names.iter().enumerate().find_map(|(i, o)| {
                let ObjData::Decor(d) = &o.data else { return None };
                let parent = d.parent.trim();
                let lost = by_name.get(parent).is_some_and(|&p| matches!(decor_blocks[p], Some(Err(_))));
                (lost && matches!(decor_blocks[i], Some(Ok(_)))).then_some((i, parent))
            });
            let Some((i, parent)) = orphan else { break };
            decor_blocks[i] = Some(Err(format!(
                "The decor model {} hangs on {parent}, which is left out: it is left out with it.",
                names[i].name
            )));
        }
    }
    // the fog volumes by group: the emitter, then what it flows around
    let mut fog: BTreeMap<u32, (Option<&Object>, Vec<&Object>)> = BTreeMap::new();
    for (index, o) in names.into_iter().enumerate() {
        let at = o.position();
        match &o.data {
            ObjData::SoundSrc(s) if game && !s.wav.is_empty() => {
                let Some(wav) = said(&s.wav) else {
                    warnings.push(unsayable("sound source", &o.name, "sound", &s.wav));
                    continue;
                };
                let ms = |v: [f32; 2]| {
                    format!("{}, {}", (v[0] * 1000.0).max(0.0) as u32, (v[1] * 1000.0).max(0.0) as u32)
                };
                let _ = write!(
                    out,
                    "\r\n[sound:{}]\r\nname = {}\r\nposition = {}\r\nvolume = {}\r\nfrequency = {}\r\nactive = {}\r\nplay = {}\r\npause = {}\r\n",
                    block_name(&o.name),
                    wav,
                    vec3(at),
                    num(s.volume),
                    num(s.freq),
                    ms(s.active_time),
                    ms(s.play_time),
                    ms(s.random_pause),
                );
                n.sounds += 1;
            }
            ObjData::Particles(p) if game && !p.reference.is_empty() => {
                let Some(effect) = said(&p.reference) else {
                    warnings.push(unsayable("particle effect", &o.name, "effect", &p.reference));
                    continue;
                };
                let r = o.rotation();
                let _ = write!(
                    out,
                    "\r\n[particles:{}]\r\nname = {}\r\nposition = {}\r\nrotation = {}\r\n",
                    block_name(&o.name),
                    effect,
                    vec3(at),
                    // heading, pitch, bank
                    vec3(Vec3::new(r.y, r.x, r.z)),
                );
                n.particles += 1;
            }
            // a light that shines in the game; one that only lights the lightmaps is baked. The
            // game has one directional light, the level's sun: a directional object is none here.
            // A level of the module's own carries its steady point lights itself.
            ObjData::Light(l)
                if l.flags & light_flags::AFFECT_DYNAMIC != 0
                    && l.kind != LT_DIRECT
                    && (game || l.kind == LT_SPOT || l.flicker != FLICKER_NONE) =>
            {
                let r = o.rotation();
                let c = Vec3::new(l.color[0], l.color[1], l.color[2]) * l.brightness;
                let _ = write!(
                    out,
                    "\r\n[light:{}]\r\ntype = {}\r\nposition = {}\r\ndirection = {}\r\ncolor = {}\r\nrange = {}\r\ncone = {}\r\n",
                    block_name(&o.name),
                    if l.kind == LT_SPOT { "spot" } else { "point" },
                    vec3(at),
                    vec3(direction(r.y, r.x)),
                    vec3(c),
                    num(l.range),
                    num(l.cone),
                );
                if l.flags & light_flags::CAST_SHADOW != 0 {
                    out.push_str("shadows = 1\r\n");
                }
                if l.flicker == FLICKER_FIRE {
                    let _ = write!(out, "flicker = fire\r\nfire_size = {}\r\n", num(l.fire_size));
                }
                n.lights += 1;
            }
            ObjData::Spawn(d) if game && d.kind == PointKind::EnvMod => {
                let e = &d.env;
                let _ = write!(
                    out,
                    "\r\n[env:{}]\r\nposition = {}\r\nradius = {}\r\npower = {}\r\n",
                    block_name(&o.name),
                    vec3(at),
                    num(e.radius),
                    num(e.power)
                );
                // a value it does not change is not said
                if e.flags & env_flags::VIEW_DIST != 0 {
                    let _ = write!(out, "far_plane = {}\r\n", num(e.view_dist));
                }
                if e.flags & env_flags::FOG_COLOR != 0 {
                    let _ = write!(out, "fog_color = {}\r\n", colour(e.fog_color));
                }
                if e.flags & env_flags::FOG_DENSITY != 0 {
                    let _ = write!(out, "fog_density = {}\r\n", num(e.fog_density));
                }
                if e.flags & env_flags::AMBIENT_COLOR != 0 {
                    let _ = write!(out, "ambient = {}\r\n", colour(e.ambient_color));
                }
                if e.flags & env_flags::SKY_COLOR != 0 {
                    let _ = write!(out, "sky_color = {}\r\n", colour(e.sky_color));
                }
                if e.flags & env_flags::HEMI_COLOR != 0 {
                    let _ = write!(out, "hemi_color = {}\r\n", colour(e.hemi_color));
                }
                n.envs += 1;
            }
            ObjData::Glow(g) if !g.texture.is_empty() => {
                let Some(texture) = said(&g.texture) else {
                    warnings.push(unsayable("glow", &o.name, "texture", &g.texture));
                    continue;
                };
                let _ = write!(
                    out,
                    "\r\n[glow:{}]\r\nposition = {}\r\nradius = {}\r\ntexture = {texture}\r\n",
                    block_name(&o.name),
                    vec3(at),
                    num(g.radius),
                );
                // the game draws a glow with the lens flares' shader unless it is told the sun's:
                // no other name changes anything there, and none is said
                if glow_shader(&g.shader) == GlowShader::Sun {
                    out.push_str("shader = effects\\sun\r\n");
                }
                if g.flags & GLOW_FIXED_SIZE != 0 {
                    out.push_str("fixed = true\r\n");
                }
                n.glows += 1;
            }
            ObjData::Glow(_) => {
                warnings.push(format!("The glow {} names no texture: it is left out.", o.name))
            }
            ObjData::Link(_) if !opts.links_read => unread += 1,
            ObjData::Link(l) => {
                let Some(to) = l.to else {
                    warnings
                        .push(format!("The AI link {} says no place it leads to: it is left out.", o.name));
                    continue;
                };
                let _ = write!(
                    out,
                    "\r\n[link:{}]\r\nposition = {}\r\nto = {}\r\nkind = {}\r\n",
                    block_name(&o.name),
                    vec3(at),
                    vec3(to),
                    l.word()
                );
                if l.cost > 0.0 {
                    let _ = write!(out, "cost = {}\r\n", num(l.cost));
                }
                if l.both {
                    out.push_str("both = true\r\n");
                }
                n.links += 1;
            }
            ObjData::Decor(_) | ObjData::Camera(_) if !opts.models_shown => unshown += 1,
            ObjData::Decor(d) => match decor_blocks[index]
                .take()
                .unwrap_or_else(|| decor_block(scene, o, d, opts.models, &written))
            {
                Ok(block) => {
                    if !evenly_scaled(o) {
                        warnings.push(format!(
                            "The decor model {} is scaled unevenly: the game scales a decor model the same way in every direction, by the middle of the three.",
                            o.name
                        ));
                    }
                    out.push_str(&block);
                    n.models += 1;
                }
                Err(sentence) => warnings.push(sentence),
            },
            ObjData::Camera(c) => match camera_block(o, c) {
                Ok(block) => {
                    out.push_str(&block);
                    n.cameras += 1;
                }
                Err(sentence) => warnings.push(sentence),
            },
            ObjData::SoundEnv(e) => {
                if e.inner.is_empty() || e.outer.is_empty() {
                    warnings.push(format!(
                        "The sound environment {} does not name both its inner and its outer environment: it is left out.",
                        o.name
                    ));
                    continue;
                }
                let (Some(inner), Some(outer)) = (said(&e.inner), said(&e.outer)) else {
                    let bad = if said(&e.inner).is_none() { &e.inner } else { &e.outer };
                    warnings.push(unsayable("sound environment", &o.name, "environment", bad));
                    continue;
                };
                let (boxes, spheres) = boxes_of(o, &e.shape);
                if spheres {
                    warnings.push(format!(
                        "The sound environment {} has a sphere: the game takes sound environments as boxes, so the box around it is used.",
                        o.name
                    ));
                }
                for (k, b) in boxes.iter().enumerate() {
                    if b.skewed {
                        warnings.push(format!(
                            "The box of the sound environment {} is skewed (a turned shape in an object scaled unevenly): the game takes it as a straight box.",
                            o.name
                        ));
                    }
                    let name = if k == 0 {
                        block_name(&o.name)
                    } else {
                        format!("{}_{}", block_name(&o.name), k + 1)
                    };
                    let _ = write!(out, "\r\n[sound_env:{name}]\r\n");
                    box_lines(&mut out, b);
                    let _ = write!(out, "inner = {inner}\r\nouter = {outer}\r\n");
                    n.sound_envs += 1;
                }
            }
            ObjData::Shape(s) if s.usage == SHAPE_TRODDEN_SNOW => {
                for (k, (from, to, radius)) in trodden_of(o, s).into_iter().enumerate() {
                    let name = if k == 0 {
                        block_name(&o.name)
                    } else {
                        format!("{}_{}", block_name(&o.name), k + 1)
                    };
                    if !(TRODDEN_RADIUS.0..=TRODDEN_RADIUS.1).contains(&radius) {
                        warnings.push(format!(
                            "The trodden snow {} is {} m across: the game takes {} to {} m, and makes it so.",
                            o.name,
                            num(radius * 2.0),
                            num(TRODDEN_RADIUS.0 * 2.0),
                            num(TRODDEN_RADIUS.1 * 2.0)
                        ));
                    }
                    let _ = write!(
                        out,
                        "\r\n[trodden:{name}]\r\nposition = {}\r\nradius = {}\r\n",
                        vec3(from),
                        num(radius)
                    );
                    if to.distance(from) > 1e-3 {
                        let _ = write!(out, "to = {}\r\n", vec3(to));
                    }
                    n.trodden += 1;
                }
            }
            // a level of the module's own carries its fog volumes in its own file
            ObjData::FogVolume(f) if game => {
                let group = fog.entry(f.group_id).or_default();
                match f.kind {
                    FV_EMITTER if group.0.is_none() => group.0 = Some(o),
                    FV_OCCLUSION => group.1.push(o),
                    _ => warnings.push(format!(
                        "The fog volume {} is a second emitter of its group: a group has one, it is left out.",
                        o.name
                    )),
                }
            }
            _ => {}
        }
    }
    for (emitter, occluders) in fog.into_values() {
        let Some(o) = emitter else {
            for c in occluders {
                warnings.push(format!(
                    "The fog volume {} occludes a group that has no emitter: it is left out.",
                    c.name
                ));
            }
            continue;
        };
        let ObjData::FogVolume(f) = &o.data else { continue };
        let Some(profile) = said(&f.profile) else {
            warnings.push(unsayable("fog volume", &o.name, "profile", &f.profile));
            continue;
        };
        let _ = write!(out, "\r\n[fog:{}]\r\nprofile = {profile}\r\n", block_name(&o.name));
        box_lines(&mut out, &box_of(&o.world()));
        for c in occluders {
            let b = box_of(&c.world());
            let _ =
                write!(out, "occluder = {}, {}, {}\r\n", vec3(b.position), vec3(b.rotation), vec3(b.size));
        }
        n.fogs += 1;
    }
    if unshown > 0 {
        warnings.push(format!(
            "{unshown} decor model(s) and camera(s) are left out: the linked game does not state {MODELS_ABILITY}, so it shows none of a level's."
        ));
    }
    if unread > 0 {
        warnings.push(format!(
            "{unread} AI link(s) are left out: the linked game does not state {LINKS_ABILITY}, so its creatures go by none."
        ));
    }
    (n.total() > 0 || !warnings.is_empty()).then_some(Things { text: out, counts: n, warnings })
}

#[cfg(test)]
mod tests {
    use gz_scene::ObjClass;
    use gz_scene::objects::{LightData, ParticlesData, SoundSrcData};

    use super::*;

    #[test]
    fn a_link_is_two_places_on_any_level_and_waits_for_a_game_that_reads_it() {
        use gz_scene::objects::LinkData;
        let mut s = SceneState::default();
        let mut put = |name: &str, data: LinkData, authored: bool| {
            let mut o = Object::new(ObjClass::Link, name, ObjData::Link(data));
            o.xform.position = Vec3::new(12.4, 0.1, -30.2);
            o.marks.authored = authored;
            s.insert(o);
        };
        let to = Some(Vec3::new(12.9, 3.3, -31.0));
        put("attic", LinkData { to, kind: 2, both: true, ..LinkData::default() }, true);
        put("ditch", LinkData { to, cost: 8.5, held: [true, true], ..LinkData::default() }, false);
        put("lost", LinkData::default(), true);
        let over = text(&s, Over::Game).unwrap();
        assert_eq!(over.counts, Counts { links: 1, ..Counts::default() });
        assert!(
            over.text.contains(
                "[link:attic]\r\nposition = 12.4, 0.1, -30.2\r\nto = 12.9, 3.3, -31\r\nkind = ladder\r\nboth = true\r\n"
            ),
            "{}",
            over.text
        );
        assert!(over.warnings.len() == 1 && over.warnings[0].contains("lost"), "{:?}", over.warnings);
        // on a level of the module's own every link of the scene
        let own = text(&s, Over::Own).unwrap();
        assert_eq!(own.counts.links, 2);
        assert!(own.text.contains("kind = jump\r\ncost = 8.5\r\n"), "{}", own.text);
        let old = Options { models: &NoModels, models_shown: true, links_read: false };
        let unread = text_with(&s, Over::Own, &old).unwrap();
        assert_eq!(unread.counts.total(), 0);
        assert!(
            unread.warnings.len() == 1 && unread.warnings[0].contains(LINKS_ABILITY),
            "{:?}",
            unread.warnings
        );
    }

    #[test]
    fn the_file_holds_what_the_module_adds_and_nothing_of_the_level() {
        let mut s = SceneState::default();
        let mut own = |class: ObjClass, name: &str, data: ObjData, authored: bool| {
            let mut o = Object::new(class, name, data);
            o.xform.position = Vec3::new(1.0, 2.0, 3.0);
            o.marks.authored = authored;
            s.insert(o);
        };
        let sound = SoundSrcData {
            wav: "ambient/fire".into(),
            volume: 0.5,
            position: Vec3::new(1.0, 2.0, 3.0),
            ..SoundSrcData::default()
        };
        own(ObjClass::SoundSrc, "fire", ObjData::SoundSrc(sound.clone()), true);
        own(ObjClass::SoundSrc, "theirs", ObjData::SoundSrc(sound), false);
        own(
            ObjClass::Particles,
            "smoke",
            ObjData::Particles(ParticlesData {
                reference: "static\\smoke".into(),
                ..ParticlesData::default()
            }),
            true,
        );
        let lamp = LightData { flags: light_flags::AFFECT_DYNAMIC, range: 6.0, ..LightData::default() };
        own(ObjClass::Light, "lamp", ObjData::Light(lamp), true);
        // a light that only lights the lightmaps is the piece's
        let baked = LightData { flags: light_flags::AFFECT_STATIC, ..LightData::default() };
        own(ObjClass::Light, "baked", ObjData::Light(baked), true);
        let Things { text, counts: n, warnings } = text(&s, Over::Game).unwrap();
        assert_eq!(n, Counts { sounds: 1, particles: 1, lights: 1, ..Counts::default() });
        assert!(warnings.is_empty(), "{warnings:?}");
        // the build's line, then the file's version: what a later game reads it by
        assert!(
            text.starts_with(&format!("{HEADER}\r\n[things]\r\nversion = 1\r\n")) && is_builds(&text),
            "{text}"
        );
        assert!(
            text.contains("[sound:fire]\r\nname = ambient\\fire\r\nposition = 1, 2, 3\r\nvolume = 0.5\r\n"),
            "{text}"
        );
        assert!(text.contains("[particles:smoke]\r\nname = static\\smoke\r\n"), "{text}");
        assert!(
            text.contains("[light:lamp]\r\ntype = point\r\n") && text.contains("range = 6\r\n"),
            "{text}"
        );
        assert!(!text.contains("theirs") && !text.contains("baked"), "{text}");
        // a name cannot end its block's header or start a comment in it
        assert_eq!(block_name("gate]; x"), "gate__ x");
        // a scene that adds none of it has no file
        assert!(super::text(&SceneState::default(), Over::Game).is_none());
        // a level of the module's own carries its sounds, effects and point lights itself
        assert!(super::text(&s, Over::Own).is_none());
    }

    #[test]
    fn trodden_snow_is_a_patch_of_a_sphere_and_a_path_of_a_box() {
        use gz_scene::objects::ShapeDef;
        let mut s = SceneState::default();
        let mut put = |name: &str, shapes: Vec<ShapeDef>, at: Vec3, authored: bool| {
            let data = ShapeData { shapes, usage: SHAPE_TRODDEN_SNOW };
            let mut o = Object::new(ObjClass::Shape, name, ObjData::Shape(data));
            o.xform.position = at;
            o.marks.authored = authored;
            s.insert(o);
        };
        put("camp", vec![ShapeDef::sphere(Vec3::ZERO, 2.5)], Vec3::new(1.0, 0.0, 2.0), true);
        // a box 6 m along x, 1 m across and half a metre high: a path of half a metre's radius between
        // x = -2.5 and 2.5 on the box's base
        let mut m = Mat4::IDENTITY;
        (m.0[0][0], m.0[1][1], m.0[2][2]) = (6.0, 0.5, 1.0);
        put("path", vec![ShapeDef::boxed(&m)], Vec3::new(0.0, 1.0, 10.0), true);
        put("tiny", vec![ShapeDef::sphere(Vec3::ZERO, 0.1)], Vec3::ZERO, true);
        // a shape of no use of the snow's is no snow, and one of the level's is not the module's
        put("theirs", vec![ShapeDef::sphere(Vec3::ZERO, 2.0)], Vec3::ZERO, false);
        let mut plain = Object::new(ObjClass::Shape, "volume", ObjData::Shape(ShapeData::unit_box()));
        plain.marks.authored = true;
        s.insert(plain);
        let game = text(&s, Over::Game).unwrap();
        assert_eq!(game.counts, Counts { trodden: 3, ..Counts::default() });
        let t = &game.text;
        // a patch says no `to`: it ends where it starts
        assert!(t.contains("[trodden:camp]\r\nposition = 1, 0, 2\r\nradius = 2.5\r\n\r\n"), "{t}");
        assert!(
            t.contains(
                "[trodden:path]\r\nposition = -2.5, 0.75, 10\r\nradius = 0.5\r\nto = 2.5, 0.75, 10\r\n"
            ),
            "{t}"
        );
        assert!(!t.contains("theirs") && !t.contains("volume"), "{t}");
        assert!(
            game.warnings.iter().any(|w| w.contains("tiny") && w.contains("0.6 to 100 m")),
            "{:?}",
            game.warnings
        );
        // a level of the module's own carries it in the same file
        let own = text(&s, Over::Own).unwrap();
        assert_eq!(own.counts.trodden, 4);
    }

    #[test]
    fn a_fire_light_flickers_on_a_level_of_the_modules_own_too() {
        let mut s = SceneState::default();
        let mut put = |name: &str, data: LightData| {
            let mut o = Object::new(ObjClass::Light, name, ObjData::Light(data));
            o.xform.position = Vec3::new(0.0, 0.7, 2.0);
            o.marks.authored = true;
            s.insert(o);
        };
        let fire = LightData {
            flags: light_flags::AFFECT_DYNAMIC | light_flags::CAST_SHADOW,
            range: 12.0,
            flicker: FLICKER_FIRE,
            fire_size: 0.8,
            ..LightData::default()
        };
        put("campfire", fire);
        // a steady point light of the module's own level is the level's file's, not this one's
        put("lamp", LightData { flags: light_flags::AFFECT_DYNAMIC, ..LightData::default() });
        let own = text(&s, Over::Own).unwrap();
        assert_eq!(own.counts, Counts { lights: 1, ..Counts::default() });
        let t = &own.text;
        assert!(t.contains("[light:campfire]\r\ntype = point\r\n") && !t.contains("[light:lamp]"), "{t}");
        assert!(t.contains("shadows = 1\r\nflicker = fire\r\nfire_size = 0.8\r\n"), "{t}");
        // over a level of the game both shine from the file, and only the fire flickers
        let game = text(&s, Over::Game).unwrap();
        assert_eq!(game.counts.lights, 2);
        let lamp = game.text.split("[light:lamp]").nth(1).unwrap();
        assert!(!lamp.contains("flicker") && !lamp.contains("shadows"), "{}", game.text);
    }

    #[test]
    fn decor_models_and_cameras_are_said_as_the_game_reads_them() {
        use gz_scene::objects::{CameraData, DecorData};

        /// A guitar whose `hand` bone stands half a metre over its pivot in the first frame of its
        /// `idle` and a quarter at rest, published under the module's name when it is a model asset.
        struct Guitar;
        impl Models for Guitar {
            fn published(&self, reference: &str) -> Option<String> {
                (reference == "models/statue.meshasset").then(|| "mymod\\statue".to_owned())
            }
            fn bone(&self, reference: &str, bone: &str) -> Option<Mat4> {
                let up = match reference {
                    "dynamics\\guitar.ogf#idle" => 0.5,
                    "dynamics\\guitar.ogf" => 0.25,
                    _ => return None,
                };
                let mut m = Mat4::IDENTITY;
                m.set_c(Vec3::new(0.0, up, 0.0));
                (bone == "hand").then_some(m)
            }
        }
        let mut s = SceneState::default();
        let mut put = |class: ObjClass, name: &str, data: ObjData, at: Vec3, authored: bool| {
            let mut o = Object::new(class, name, data);
            o.xform.position = at;
            o.marks.authored = authored;
            s.insert(o);
        };
        let decor = |visual: &str, cycle: &str, parent: &str, bone: &str| {
            ObjData::Decor(DecorData {
                visual: visual.into(),
                cycle: cycle.into(),
                speed: 0.5,
                parent: parent.into(),
                bone: bone.into(),
            })
        };
        put(
            ObjClass::Decor,
            "guitar",
            decor("dynamics/guitar.ogf", "idle", "", ""),
            Vec3::new(1.0, 2.0, 3.0),
            true,
        );
        // where it hangs in the first frame of the parent's cycle: on the bone itself
        put(
            ObjClass::Decor,
            "pick",
            decor("dynamics\\pick", "", "guitar", "hand"),
            Vec3::new(1.0, 2.5, 3.0),
            true,
        );
        put(ObjClass::Decor, "lost", decor("dynamics/guitar.ogf", "", "guitar", "neck"), Vec3::ZERO, true);
        // a model that hangs on one left out goes with it
        put(ObjClass::Decor, "string", decor("dynamics\\pick", "", "lost", "hand"), Vec3::ZERO, true);
        put(ObjClass::Decor, "statue", decor("models/statue.meshasset", "", "", ""), Vec3::ZERO, true);
        put(ObjClass::Decor, "theirs", decor("dynamics\\pick", "", "", ""), Vec3::ZERO, false);
        put(
            ObjClass::Camera,
            "view",
            ObjData::Camera(CameraData { fov: 60.0 }),
            Vec3::new(0.0, 5.0, 0.0),
            true,
        );
        // a name longer than the game reads is no name it finds
        put(ObjClass::Camera, &"c".repeat(65), ObjData::Camera(CameraData { fov: 60.0 }), Vec3::ZERO, true);
        let mut tilted = Object::new(ObjClass::Camera, "tilted", ObjData::Camera(CameraData { fov: 50.0 }));
        tilted.xform.rotation = Vec3::new(0.0, 0.0, 0.25);
        tilted.marks.authored = true;
        s.insert(tilted);

        let shown = Options { models: &Guitar, models_shown: true, links_read: true };
        let Things { text, counts: n, warnings } = text_with(&s, Over::Game, &shown).unwrap();
        assert_eq!(n, Counts { models: 3, cameras: 2, ..Counts::default() });
        assert!(
            text.contains("[model:guitar]\r\nvisual = dynamics\\guitar\r\nposition = 1, 2, 3\r\nrotation = 0, 0, 0\r\nmotion = idle\r\nspeed = 0.5\r\n"),
            "{text}"
        );
        assert!(
            text.contains("[model:pick]\r\nvisual = dynamics\\pick\r\nposition = 0, 0, 0\r\nrotation = 0, 0, 0\r\nparent = guitar\r\nbone = hand\r\n"),
            "{text}"
        );
        assert!(text.contains("[model:statue]\r\nvisual = mymod\\statue\r\n"), "{text}");
        assert!(
            text.contains("[camera:view]\r\nposition = 0, 5, 0\r\ndirection = 0, 0, 1\r\nfov = 60\r\n"),
            "{text}"
        );
        assert!(
            text.contains(
                "[camera:tilted]\r\nposition = 0, 0, 0\r\ndirection = 0, 0, 1\r\nfov = 50\r\nbank = 0.25\r\n"
            ),
            "{text}"
        );
        assert!(
            !text.contains("theirs") && !text.contains("[model:lost]") && !text.contains("[model:string]"),
            "{text}"
        );
        assert_eq!(warnings.len(), 3, "{warnings:?}");
        assert!(warnings.iter().any(|w| w.contains("the bone neck of guitar")), "{warnings:?}");
        assert!(
            warnings.iter().any(|w| w.contains("string hangs on lost, which is left out")),
            "{warnings:?}"
        );
        assert!(warnings.iter().any(|w| w.contains("reads a name of 64 bytes at most")), "{warnings:?}");

        // with no model read, what needs one is left out with its sentence
        let read_none =
            text_with(&s, Over::Own, &Options { models: &NoModels, models_shown: true, links_read: true })
                .unwrap();
        assert_eq!(read_none.counts.models, 2, "{}", read_none.text);
        assert!(
            read_none.warnings.iter().any(|w| w.contains("model asset models/statue.meshasset")),
            "{:?}",
            read_none.warnings
        );
        // a game that shows none of them gets none, and the build says why
        let unshown =
            text_with(&s, Over::Game, &Options { models: &Guitar, models_shown: false, links_read: true })
                .unwrap();
        assert_eq!(unshown.counts.total(), 0);
        assert!(unshown.warnings.iter().any(|w| w.contains(MODELS_ABILITY)), "{:?}", unshown.warnings);
    }

    #[test]
    fn glows_fog_and_sound_environments_are_said_as_places_and_boxes() {
        use gz_scene::objects::{FogData, GlowData, SoundEnvData};
        let mut s = SceneState::default();
        let mut put = |class: ObjClass, name: &str, data: ObjData, pos: Vec3, scale: Vec3, heading: f32| {
            let mut o = Object::new(class, name, data);
            o.xform.position = pos;
            o.xform.scale = scale;
            o.xform.rotation = Vec3::new(0.0, heading, 0.0);
            o.marks.authored = true;
            s.insert(o);
        };
        let glow = GlowData { texture: "glow\\glow_white".into(), radius: 0.4, ..GlowData::default() };
        put(ObjClass::Glow, "lamp_glow", ObjData::Glow(glow), Vec3::new(1.0, 2.0, 3.0), Vec3::ONE, 0.0);
        put(ObjClass::Glow, "bare", ObjData::Glow(GlowData::default()), Vec3::ZERO, Vec3::ONE, 0.0);
        let env =
            SoundEnvData { inner: "room".into(), outer: "open_space".into(), ..SoundEnvData::default() };
        put(
            ObjClass::SoundEnv,
            "hall",
            ObjData::SoundEnv(env),
            Vec3::new(10.0, 1.5, -4.0),
            Vec3::new(8.0, 3.0, 6.0),
            std::f32::consts::FRAC_PI_2,
        );
        let emitter = FogData { group_id: 1, ..FogData::default() };
        let wall = FogData { kind: FV_OCCLUSION, group_id: 1, ..FogData::default() };
        let lost = FogData { kind: FV_OCCLUSION, group_id: 7, ..FogData::default() };
        put(
            ObjClass::FogVolume,
            "mist",
            ObjData::FogVolume(emitter),
            Vec3::new(0.0, 1.0, 0.0),
            Vec3::new(20.0, 2.0, 20.0),
            0.0,
        );
        put(
            ObjClass::FogVolume,
            "mist_wall",
            ObjData::FogVolume(wall),
            Vec3::new(3.0, 1.0, 0.0),
            Vec3::new(1.0, 2.0, 4.0),
            0.0,
        );
        put(ObjClass::FogVolume, "lost", ObjData::FogVolume(lost), Vec3::ZERO, Vec3::ONE, 0.0);
        let spot = LightData {
            kind: LT_SPOT,
            flags: light_flags::AFFECT_DYNAMIC | light_flags::AFFECT_STATIC,
            ..LightData::default()
        };
        put(ObjClass::Light, "beam", ObjData::Light(spot), Vec3::new(0.0, 3.0, 0.0), Vec3::ONE, 0.0);
        let sun = LightData { kind: LT_DIRECT, flags: light_flags::AFFECT_DYNAMIC, ..LightData::default() };
        put(ObjClass::Light, "second_sun", ObjData::Light(sun), Vec3::ZERO, Vec3::ONE, 0.0);

        let over = text(&s, Over::Game).unwrap();
        assert_eq!(over.counts, Counts { lights: 1, glows: 1, fogs: 1, sound_envs: 1, ..Counts::default() });
        let t = &over.text;
        assert!(
            t.contains(
                "[glow:lamp_glow]\r\nposition = 1, 2, 3\r\nradius = 0.4\r\ntexture = glow\\glow_white\r\n\r\n"
            ),
            "{t}"
        );
        // the file is the build's by its first line
        assert!(is_builds(t) && !is_builds("; my own notes\r\n[glow:a]\r\n") && !is_builds(""));
        assert!(t.contains("[sound_env:hall]\r\nposition = 10, 1.5, -4\r\n"), "{t}");
        assert!(t.contains("size = 8, 3, 6\r\ninner = room\r\nouter = open_space\r\n"), "{t}");
        // the heading the object was turned by reads back from its box
        let turned = t.split("[sound_env:hall]").nth(1).unwrap().lines().nth(2).unwrap();
        let heading: f32 =
            turned.trim_start_matches("rotation = ").split(',').next().unwrap().trim().parse().unwrap();
        assert!((heading - std::f32::consts::FRAC_PI_2).abs() < 1e-4, "{turned}");
        assert!(
            t.contains("[fog:mist]\r\nprofile = environment\\fog\\default.ltx\r\nposition = 0, 1, 0\r\n")
                && t.contains("occluder = 3, 1, 0, 0, 0, 0, 1, 2, 4\r\n"),
            "{t}"
        );
        assert!(t.contains("[light:beam]\r\ntype = spot\r\n") && !t.contains("second_sun"), "{t}");
        assert_eq!(over.warnings.len(), 2, "{:?}", over.warnings);
        // the sun's shader and a fixed size are said; any other shader is the flares', unsaid;
        // a name the file cannot say leaves its thing out with a sentence
        let mut lit = SceneState::default();
        let mut glow = |name: &str, shader: &str, texture: &str, flags: u16| {
            let data = GlowData { shader: shader.into(), texture: texture.into(), radius: 0.1, flags };
            let mut o = Object::new(ObjClass::Glow, name, ObjData::Glow(data));
            o.marks.authored = true;
            lit.insert(o);
        };
        glow("a_sun", "effects/SUN", "glow\\a", GLOW_FIXED_SIZE);
        glow("b_other", "default", "glow\\b", 0);
        glow("c_cut", "", "glow\\c ; fixed = true", 0);
        let made = text(&lit, Over::Own).unwrap();
        let t = &made.text;
        assert!(t.contains("[glow:a_sun]\r\nposition = 0, 0, 0\r\nradius = 0.1\r\ntexture = glow\\a\r\nshader = effects\\sun\r\nfixed = true\r\n"), "{t}");
        assert!(
            t.contains("[glow:b_other]\r\nposition = 0, 0, 0\r\nradius = 0.1\r\ntexture = glow\\b\r\n")
                && !t.contains("default"),
            "{t}"
        );
        assert!(!t.contains("c_cut") && made.counts.glows == 2, "{t}");
        assert!(made.warnings.len() == 1 && made.warnings[0].contains("c_cut"), "{:?}", made.warnings);
        assert_eq!(
            (glow_shader("effects\\glow"), glow_shader("models\\model")),
            (GlowShader::Flare, GlowShader::Other)
        );
        assert!(
            over.warnings.iter().any(|w| w.contains("bare"))
                && over.warnings.iter().any(|w| w.contains("lost"))
        );

        // a level of the module's own: what its own files cannot carry
        let own = text(&s, Over::Own).unwrap();
        assert_eq!(own.counts, Counts { lights: 1, glows: 1, sound_envs: 1, ..Counts::default() });
        assert!(!own.text.contains("[fog:") && own.text.contains("[light:beam]"), "{}", own.text);
    }
}
