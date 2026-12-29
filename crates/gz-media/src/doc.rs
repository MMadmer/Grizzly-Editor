//! The references of the media kinds, made from the same tables the reader uses:
//! `docs/assets/MODEL.md`, `TEXTURE.md`, `SOUND.md`, `SOUND_EVENT.md` and `SOUND_MIX.md` are this
//! text, and `asset.reference kind=model|texture|sound|sndevent|sndmix` answers it.

use gz_project::asset_kind::MediaKind;

use crate::fields::{
    ANIMATION, BONE, BUMP, DETAIL, EVENT, EVENT_LAYER, EVENT_MOMENT, EVENT_SHAPE, EVENT_VARY, Field, MIX,
    MIX_BUS, MIX_CHANGE, MIX_DUCK, MIX_LIMIT, MIX_STATE, MODEL, PART, SOUND, SURFACE, TEXTURE, Ty,
};
use crate::mix::GAME_STATES;

fn esc(s: &str) -> String {
    s.replace('|', "\\|")
}

fn table(out: &mut String, fields: &[Field]) {
    out.push_str("| Key | Type | Default | Meaning |\n|---|---|---|---|\n");
    for f in fields {
        let ty = match f.ty {
            Ty::Number { min, max } => format!("number, {min} to {max}"),
            Ty::Integer { min, max } => format!("integer, {min} to {max}"),
            other => other.describe(),
        };
        let default = if f.default.is_empty() { "-".to_owned() } else { f.default.to_owned() };
        out.push_str(&format!("| `{}` | {} | {} | {} |\n", f.key, esc(&ty), esc(&default), esc(f.help)));
    }
}

const COMMON: &str = "\
Every key but the header may be left out. A key the editor does not know is kept where it is through every \
save and listed once as a note. The asset may lie anywhere in the project: the module build publishes it - the \
data baked from its source and a copy of this text - where the game looks for its `name`; the asset where it \
lies and its source never ship as they are. What is baked is kept in the project's `temp\\media\\`. `asset.check` \
names every problem at its key (`M1xx`); `asset.import from=<files> to=<folder>` brings files in and writes \
their assets. The rules every kind keeps are `docs/ASSETS.md`.\n\n";

const CODES: &str = "\
## Problems\n\n\
| Code | Severity | What |\n|---|---|---|\n\
| `M101` | error | The source is not there: no such file, or a model neither the project nor the linked game has. |\n\
| `M102` | error | The source cannot be read (the reader's sentence). |\n\
| `M103` | error | Two assets of the kind publish one name (on both). |\n\
| `M104` | warning | A texture nobody has: not a texture asset, not a file of the project, not the game's. |\n\
| `M105` | warning, error | An engine shader the linked game does not have; a shader of the renderer's scripts on a static model, which the level build cannot compile (an error). |\n\
| `M106` | warning | A compiler shader the linked game does not have. |\n\
| `M107` | error | A surface's game material the linked game does not have: the level build refuses it (a bone's: a warning). |\n\
| `M108` | note | A dynamic model whose source has no bones: it gets one bone, `root`. |\n\
| `M109` | error | A value outside what its key takes. |\n\
| `M110` | error | `parts` together with `source`. |\n\
| `M111` | warning, error | What the model cannot take: `rotate` on a model with bones, a part that makes no faces (an error when no part makes any: there is no model), a row of `surfaces` that names no surface of the model, and over a compiled dynamic model `scale`, `rotate`, a bone the file lacks, an animation's `clip` and a row of `animations` that names no motion the file itself holds. |\n\
| `M112` | error | A surface that wears no texture: no level build and no model of the game takes it. |\n\
| `M113` | error | A source that lies outside the project: a project names nothing outside itself. |\n\
| `M114` | warning | A sound's `streamer` on a sound that is not `copyrighted`: the replacement never plays. |\n\
| `M115` | error | A sound's replacement that is copyrighted itself: the streamer mode keeps it from playing too. |\n\
| `M116` | error | A sound's replacement nobody has: no sound asset of the project, no sound of the linked game. |\n\
| `M117` | error | Two assets over one file (on both): a file has one asset, which says where it ships. |\n\
| `M118` | warning | The `.thm` beside a texture's picture says to the game what the asset does not: the game reads the asset, and the `.thm` ships no more - remove it, or say it in the asset. |\n\
| `M119` | warning | A shader of a level's geometry (lit by lightmaps or by its vertices) on a dynamic model: the game draws such a surface flat and pale - name a shader for models (`models\\model`). |\n\
| `M120` | warning | A `bus` neither the game's mix nor a sound mix of the module has: unless another module adds it, the key does nothing. |\n\
| `M121` | warning | A sound of a sound event nobody has: not a sound asset, not the game's. |\n\
| `M122` | error | What the game leaves out of a sound event: a layer without a sound, a moment that names no sound or does not say when it is, a layer past the eighth, a fade or a curve that changes nothing. |\n\
| `M123` | warning | A `rule` for a sound the game does not have: unless a module adds it, the key does nothing. |\n\
| `M124` | warning | A bus of a sound mix nobody has - neither the game's table nor a mix of the module -, or a `parent` that is not written before the bus: the game passes the first by, and the second belongs to the effects. |\n\
| `M125` | error | A bus of a sound mix past the thirty-second or a state past the sixteenth, the game's own counted: the game leaves it out. |\n\
| `M126` | warning | A row of a sound mix the game takes nothing from: a state that changes nothing, a change without `volume` and `highs`, a bus of the game the row says nothing of, `ducking` without `by` and `of`, a limit without `at_once`. |\n";

/// The reference of a kind, as Markdown.
#[must_use]
pub fn reference(kind: MediaKind) -> String {
    let mut out = String::new();
    let generated = "This page is generated from the editor's own tables of the kind's keys \
(`crates/gz-media/src/fields.rs`): the reader, the check and this reference are one list. A test of \
`gz-media` fails when this file is not what the tables say. ";
    match kind {
        MediaKind::Model => {
            out.push_str("# Models (`.meshasset`)\n\n");
            out.push_str(generated);
            out.push_str(
                "A model asset is a text file beside its geometry - a glTF 2.0 (`.glb`, `.gltf`), a Wavefront OBJ, \
an X-Ray SDK `.object` or a compiled model (`.ogf`) -, over a model of the game (`source = \"game:...\"`), or with \
its geometry written in it (`parts`). A scene object refers to it by its project \
path: `ref = \"models/bunker/wall_long.meshasset\"` (any slashes, any case); any other reference is a library \
object as before. A static model is compiled into the level by the level build; a dynamic one is published as \
`meshes\\<name>.ogf` (and `.omf` with its motions) beside this text, which the game reads over the \
model: each surface's texture and shader, each bone's physics, the user data, each motion's speed and flags. \
The game reads the rows of `surfaces` by position - row n is the nth part the model is drawn in -, so the \
text that ships has one row for each of them, in their order; here a row is found by its `name`, and rows may \
be left out or stand in any order.\n\n\
glTF and OBJ are right-handed and the game is left-handed: Z is negated as the source is read and every \
triangle turned to face the same way; hard edges of the source's normals are kept; a skin becomes bones and \
weights (the four heaviest), its clips motions sampled 30 times a second.\n\n",
            );
            out.push_str(COMMON);
            out.push_str(
                "```lua\nreturn {\n  mesh = 1,\n  source = \"wall_long.glb\",\n  surfaces = {\n    { name = \"brick\", texture = \"bunker\\\\wall_brick\", material = \"materials\\\\bricks\" },\n  },\n}\n```\n\n\
A model of the game dressed differently - no geometry of the module's own; `asset.find kind=model` lists the \
game's models and `asset.card` says what each part wears:\n\n\
```lua\nreturn {\n  mesh = 1,\n  kind = \"dynamic\",\n  name = \"bunker\\\\box_red\",\n  source = \"game:dynamics/box/box_wood_01.ogf\",\n  surfaces = {\n    { name = \"box_wood_01\", texture = \"bunker\\\\box_red\" },\n  },\n}\n```\n\n\
A blockout, no source:\n\n\
```lua\nreturn {\n  mesh = 1,\n  parts = {\n    { shape = \"box\", size = { 4, 3, 0.3 }, pos = { 0, 0, 0 }, surface = \"brick\", tile = 2 },\n    { shape = \"ramp\", size = { 2, 1, 4 }, pos = { 3, 0, 0 }, surface = \"concrete\" },\n    { shape = \"cylinder\", radius = 0.2, height = 3, sides = 12, pos = { 0, 0, 2 }, surface = \"metal\" },\n    { shape = \"plane\", size = { 10, 10 }, surface = \"concrete\", tile = 4 },\n    { shape = \"prism\", outline = { { 0, 0 }, { 6, 0 }, { 6, 4 }, { 0, 4 } }, height = 3, surface = \"brick\" },\n  },\n}\n```\n\n\
## The keys\n\n",
            );
            table(&mut out, MODEL);
            out.push_str(
                "\n## Over a compiled model\n\n\
A source that is an `.ogf` - a file of the project, or `game:<name under meshes>.ogf`, read from the project's \
own `gamedata\\meshes` first and then from the linked game - is a model that is compiled already. The asset \
says what changes and nothing else:\n\n\
- **`surfaces`**: one surface per texture and shader pair the model's parts wear, named after the texture's \
last name (`prop\\prop_crate` is the surface `prop_crate`; `model.info` lists them). A row gives it another \
`texture`, `shader`, and - for a static model - `compile`, `material`, `two_sided`.\n\
- **static** (the default): the model's geometry at rest is compiled into the level like any other; `scale` \
and `rotate` apply.\n\
- **dynamic**: published as `meshes\\<name>.ogf` - the same file with each changed part's texture and shader, \
`userdata` and a bone's `mass` said again; a file nothing is asked of is published byte for byte. Its \
skeleton, its motions (and the motion files it names) and its levels of detail stay its own: `scale` and \
`rotate` are not applied and say so (`M111`), and a row of `bones` names a bone of the file. The rest is said \
to the game in the description shipped beside the model, and the game applies it as the model loads: a \
bone's `material` when it is a dynamic one, a bone's `shape` as the kind alone - the game switches to it when \
the model holds the size of such a shape for the bone -, and a row of `animations` as the `speed` and the \
flags of a motion the file itself holds (a motion of a motion file it names is shared with other models and \
keeps its own; `clip` names nothing here).\n\n\
The game is never written: what ships is the module's own file under the module's own name.\n",
            );
            out.push_str("\n## A row of `surfaces`\n\n");
            table(&mut out, SURFACE);
            out.push_str(
                "\n## A row of `parts`\n\n\
Every face of a part looks outward and every edge is hard; the texture is laid by box mapping in the part's \
own frame, one texture every `tile` metres.\n\n",
            );
            table(&mut out, PART);
            out.push_str("\n## A row of `bones`\n\n");
            table(&mut out, BONE);
            out.push_str("\n## A row of `animations`\n\n");
            table(&mut out, ANIMATION);
        }
        MediaKind::Texture => {
            out.push_str("# Textures (`.texasset`)\n\n");
            out.push_str(generated);
            out.push_str(
                "A texture asset is a text file beside its picture (`.png`, `.jpg`, `.tga`, `.bmp`, `.dds`) that says \
what a texture description (`.thm`) says, as named keys: nothing a `.thm` can say is unsayable here. It is \
published as `textures\\<name>.dds` (with the bump pair `<name>_bump.dds` and `<name>_bump#.dds` when `bump` has a \
`source`) beside a copy of this text, which the game registers as the texture's description; a `.thm` of the \
same name loses to it. A key left out is what the texture's `use` needs.\n\n",
            );
            out.push_str(COMMON);
            out.push_str(
                "```lua\nreturn {\n  tex = 1,\n  source = \"wall_brick.png\",\n  name = \"bunker\\\\wall_brick\",\n  material = \"phong\",\n  weight = 0.3,\n  bump = { source = \"wall_brick_height.png\", depth = 0.03 },\n  detail = { texture = \"detail\\\\detail_brick\", scale = 4 },\n}\n```\n\n\
## The keys\n\n",
            );
            table(&mut out, TEXTURE);
            out.push_str("\n## `bump`\n\n");
            table(&mut out, BUMP);
            out.push_str("\n## `detail`\n\n");
            table(&mut out, DETAIL);
        }
        MediaKind::Sound => {
            out.push_str("# Sounds (`.sndasset`)\n\n");
            out.push_str(generated);
            out.push_str(
                "A sound asset is a text file beside its sound (`.wav`, `.ogg`) that says what a sound's `.thm` says: \
how far it carries, how loud it is, what NPCs make of it. It is published as `sounds\\<name>.ogg` - a `.wav` \
encoded at `quality`, an `.ogg` as it is with these parameters written into it - beside a copy of this text, \
which the game reads over what the `.ogg` carries.\n\n\
A recording the module may not have streamed says `copyrighted = true`: while the game's streamer mode is on, \
the game plays it nowhere - its engine refuses to start it, the radio passes over it - unless `streamer` names \
a sound that plays in its place. The game keeps such a list of its own sounds; a replacement is never a \
copyrighted sound.\n\n",
            );
            out.push_str(COMMON);
            out.push_str(
                "```lua\nreturn {\n  snd = 1,\n  source = \"generator_hum.wav\",\n  name = \"bunker\\\\generator_hum\",\n  max_distance = 40,\n  type = \"world_ambient\",\n}\n```\n\n\
## The keys\n\n",
            );
            table(&mut out, SOUND);
        }
        MediaKind::SoundEvent => {
            out.push_str("# Sound events (`.sndevent`)\n\n");
            out.push_str(generated);
            out.push_str(
                "A sound event is the sound of a thing that changes while it sounds: loops laid over one another by \
the thing's numbers - an engine's turns, its load, its speed - and sounds of its moments, a start or a change of \
gear. It has no source: it names sounds, each with an asset of its own (`docs/assets/SOUND.md`) or the game's. \
It is published as it is, `sounds\\<name>.sndevent`, for a game that states `sound-events` among its abilities.\n\n\
An event has its name among the sounds: a thing that names a loop plays the event of that name when there is one, \
else the sound. A game without the ability never looks for events, so a name that is new there is an `.ogg` too, \
or the thing is silent.\n\n\
Every key but the header may be left out. A key the editor does not know is kept where it is through every save \
and listed once as a note. The asset may lie anywhere in the project. `asset.check` names every problem at its \
key (`M1xx`). The rules every kind keeps are `docs/ASSETS.md`.\n\n",
            );
            out.push_str(
                "```lua\nreturn {\n  sndevent = 1,\n  name = \"uaz\\\\engine\",\n  bus = \"vehicles\",\n  layers = {\n    { sound = \"uaz\\\\idle\",\n      fade = { by = \"rpm\", to = { 1100, 1700 } },\n      pitch = { by = \"rpm\", { 800, 1 }, { 1700, 1.6 } } },\n    { sound = \"uaz\\\\pull\",\n      fade = { { by = \"rpm\", from = { 1100, 1700 } }, { by = \"load\", from = { 0.1, 0.6 } } },\n      pitch = { by = \"rpm\", { 1100, 0.7 }, { 4500, 1.8 } } },\n    { sound = \"uaz\\\\tyres\", start = \"random\",\n      gain = { by = \"speed\", { 0, 0 }, { 5, 0.3 }, { 20, 1 } } },\n  },\n  moments = {\n    { when = \"gear\", sounds = { \"uaz\\\\gear_1\", \"uaz\\\\gear_2\" }, vary = { pitch = 0.04, level = 2 } },\n  },\n}\n```\n\n\
## The keys\n\n",
            );
            table(&mut out, EVENT);
            out.push_str("\n## A row of `layers`\n\n");
            table(&mut out, EVENT_LAYER);
            out.push_str("\n## A row of `moments`\n\n");
            table(&mut out, EVENT_MOMENT);
            out.push_str("\n### `vary`\n\n");
            table(&mut out, EVENT_VARY);
            out.push_str(
                "\n## What a layer and a moment both say\n\n\
Everything a row says is multiplied together. A curve is `{ by = \"rpm\", { 800, 0.9 }, { 4500, 1.8 } }`: \
straight between its points, beyond them the outermost value.\n\n",
            );
            table(&mut out, EVENT_SHAPE);
            out.push_str(
                "\n## Who plays it\n\n\
| The thing | Where its loop is named | Numbers | Moments |\n|---|---|---|---|\n\
| A car | `snd_name` of `[car_sound]` in the model's user data | `rpm`, turns a minute; `load`, 0 to 1; `speed`, m/s; `slip`, m/s, how much faster or slower the driving wheels roll than the car goes; `gear`, 0 is the reverse | `start`, `stop`, `gear` |\n\
| A helicopter | `engine_sound` of the spawned object | `speed` and `climb`, m/s; `load`, 0 to 1 | - |\n\
| A rocket, a grenade in flight | `snd_fly_sound` of its section | `speed`, m/s; `load`, 1 while its engine burns, else 0 | - |\n\
| Anything else | a script: `xms.sound_event(name, object)` | those the event names | those the event names |\n",
            );
        }
        MediaKind::SoundMix => {
            out.push_str("# Sound mixes (`.sndmix`)\n\n");
            out.push_str(generated);
            out.push_str(
                "A sound mix says what a module changes in the mix of all sounds and adds to it: how loud the buses are, \
buses of its own, which buses step back while others are heard, how many sounds of a kind there are at once, and \
the states the whole mix goes into - a dream, a drug, a drowned head. It has no source, and nothing refers to it: \
it is published as it is, `sounds\\<name>.sndmix`, and the game that states `sound-states` among its abilities \
lays it over its own table (`configs\\dead_air_x64_sound_mix.ltx`, which explains every word) as it starts. A row \
of a name the table has changes only what the row says; any other is new. A module may have several mixes, and a \
later module goes over an earlier one. A game without the ability passes the file by.\n\n\
Every key but the header may be left out. A key the editor does not know is kept where it is through every save \
and listed once as a note. The asset may lie anywhere in the project. `asset.check` names every problem at its \
key (`M1xx`). The rules every kind keeps are `docs/ASSETS.md`. The editor's Mixer tab sets the same keys with \
faders and plays a sound through them.\n\n",
            );
            out.push_str(
                "```lua\nreturn {\n  sndmix = 1,\n  buses = {\n    cave = { parent = \"world\", volume = -3 },\n    radio = { volume = -2 },\n  },\n  ducking = {\n    thunder = { by = { \"weapons\" }, of = { \"ambience\" }, from = -40, full = -25, amount = 6 },\n  },\n  limits = {\n    debris = { at_once = 8 },\n  },\n  states = {\n    my_dream = {\n      enter = 1.5,\n      leave = 3,\n      others = { volume = 0.4, highs = 0.2 },\n      buses = { inner = { volume = 1, highs = 1 } },\n    },\n  },\n}\n```\n\n\
## The keys\n\n",
            );
            table(&mut out, MIX);
            out.push_str(
                "\n## A row of `buses`\n\n\
The roots `effects`, `music` and `menu` are always there: the player's volume of sounds, of music in the game, and \
of the music of the menu and the loading screens. The game's own buses belong to `effects`: `voices`, `radio`, \
`interface`, `weapons`, `body`, `inner` (what is in the player's head), `creatures`, `surfaces`, `ambience`, \
`score` (music the scripts play as a sound), `vehicles`, `world`. What the game's table says of its own bus stands \
where the row says nothing; the defaults below are those of a new one. A sound goes to a bus by the `bus` of its \
asset, else by its rule.\n\n",
            );
            table(&mut out, MIX_BUS);
            out.push_str("\n## A row of `ducking`\n\n");
            table(&mut out, MIX_DUCK);
            out.push_str("\n## A row of `limits`\n\n");
            table(&mut out, MIX_LIMIT);
            out.push_str("\n## A row of `states`\n\n");
            table(&mut out, MIX_STATE);
            out.push_str(
                "\n### What it does to a bus\n\n\
What is done to a bus is done to all that belong to it. `others` is for the buses right under `effects` that the \
state does not name, those of modules too; `music` and `menu` are changed by name alone. Several states at once are \
multiplied.\n\n",
            );
            table(&mut out, MIX_CHANGE);
            out.push_str("\n## Who turns a state on\n\n| State | When |\n|---|---|\n");
            for (name, when) in GAME_STATES {
                out.push_str(&format!("| `{name}` | {when} |\n"));
            }
            out.push_str(
                "| any other | A script: `level.set_sound_state(\"my_dream\", 1)` turns it on, 0 turns it off, and what is \
between is a part of it. A third word names the owner, for several scripts that hold one state. |\n",
            );
        }
    }
    out.push('\n');
    out.push_str(CODES);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(kind: MediaKind) -> std::path::PathBuf {
        let name = match kind {
            MediaKind::Model => "MODEL.md",
            MediaKind::Texture => "TEXTURE.md",
            MediaKind::Sound => "SOUND.md",
            MediaKind::SoundEvent => "SOUND_EVENT.md",
            MediaKind::SoundMix => "SOUND_MIX.md",
        };
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/assets").join(name)
    }

    /// `GRIZZLY_WRITE_REFERENCE=1 bash tools/rust/cg.sh test -p gz-media reference` writes them.
    #[test]
    fn the_reference_documents_are_what_the_tables_say() {
        for kind in MediaKind::ALL {
            let path = file(kind);
            if std::env::var("GRIZZLY_WRITE_REFERENCE").is_ok_and(|v| v == "1") {
                std::fs::write(&path, reference(kind)).unwrap_or_default();
            }
            let written = std::fs::read_to_string(&path).unwrap_or_default().replace("\r\n", "\n");
            assert!(
                written == reference(kind),
                "{} is not what the tables say: run the test with GRIZZLY_WRITE_REFERENCE=1",
                path.display()
            );
        }
    }

    #[test]
    fn every_key_has_its_meaning_and_its_row() {
        for (kind, lists) in [
            (MediaKind::Model, vec![MODEL, SURFACE, PART, BONE, ANIMATION]),
            (MediaKind::Texture, vec![TEXTURE, BUMP, DETAIL]),
            (MediaKind::Sound, vec![SOUND]),
            (MediaKind::SoundEvent, vec![EVENT, EVENT_LAYER, EVENT_MOMENT, EVENT_VARY, EVENT_SHAPE]),
            (MediaKind::SoundMix, vec![MIX, MIX_BUS, MIX_DUCK, MIX_LIMIT, MIX_STATE, MIX_CHANGE]),
        ] {
            let text = reference(kind);
            for list in lists {
                for f in list {
                    assert!(!f.help.is_empty() && text.contains(&format!("| `{}` |", f.key)), "{}", f.key);
                }
            }
        }
    }
}
