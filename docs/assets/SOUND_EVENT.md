# Sound events (`.sndevent`)

This page is generated from the editor's own tables of the kind's keys (`crates/gz-media/src/fields.rs`): the reader, the check and this reference are one list. A test of `gz-media` fails when this file is not what the tables say. A sound event is the sound of a thing that changes while it sounds: loops laid over one another by the thing's numbers - an engine's turns, its load, its speed - and sounds of its moments, a start or a change of gear. It has no source: it names sounds, each with an asset of its own (`docs/assets/SOUND.md`) or the game's. It is published as it is, `sounds\<name>.sndevent`, for a game that states `sound-events` among its abilities.

An event has its name among the sounds: a thing that names a loop plays the event of that name when there is one, else the sound. A game without the ability never looks for events, so a name that is new there is an `.ogg` too, or the thing is silent.

Every key but the header may be left out. A key the editor does not know is kept where it is through every save and listed once as a note. The asset may lie anywhere in the project. `asset.check` names every problem at its key (`M1xx`). The rules every kind keeps are `docs/ASSETS.md`.

```lua
return {
  sndevent = 1,
  name = "uaz\\engine",
  bus = "vehicles",
  layers = {
    { sound = "uaz\\idle",
      fade = { by = "rpm", to = { 1100, 1700 } },
      pitch = { by = "rpm", { 800, 1 }, { 1700, 1.6 } } },
    { sound = "uaz\\pull",
      fade = { { by = "rpm", from = { 1100, 1700 } }, { by = "load", from = { 0.1, 0.6 } } },
      pitch = { by = "rpm", { 1100, 0.7 }, { 4500, 1.8 } } },
    { sound = "uaz\\tyres", start = "random",
      gain = { by = "speed", { 0, 0 }, { 5, 0.3 }, { 20, 1 } } },
  },
  moments = {
    { when = "gear", sounds = { "uaz\\gear_1", "uaz\\gear_2" }, vary = { pitch = 0.04, level = 2 } },
  },
}
```

## The keys

| Key | Type | Default | Meaning |
|---|---|---|---|
| `sndevent` | integer | - | The header: the format version (1). A file of a newer version is refused by name. |
| `name` | string (a game name) | the path below `gamedata\sounds` for an asset that lies there, else `<module id>\<file name>` | The name the game knows the event by, among the sounds: a thing that names a loop of this name plays the event in its place. |
| `bus` | `"voices"` `"radio"` `"interface"` `"weapons"` `"body"` `"inner"` `"creatures"` `"surfaces"` `"ambience"` `"score"` `"vehicles"` `"world"` | each sound finds its own | The bus of the game's mix all its sounds go to. A module that adds a bus to the mix (`configs\dead_air_x64_sound_mix.ltx`) names it the same way. |
| `min_distance` | number, 0 to 1000000 | each sound's own | Up to this distance all its sounds play at their full volume, metres. |
| `max_distance` | number, 0.1 to 1000000 | each sound's own | Beyond this distance none of its sounds is heard, metres. |
| `ai_distance` | number, 0 to 1000000 | the farthest of its loops | How far NPCs hear its loops, however loud each is, metres. Its moments are heard as their sounds say. |
| `settles` | seconds, or a table of them by number: { rpm = 0.1, load = 0.25 } | 0.05 | A number goes most of the way (63 %) to a new value in this time; 0 follows at once. |
| `layers` | a list, 8 at most | - | Loops that all play from the start to the stop. |
| `moments` | a list | - | Sounds played once. |

## A row of `layers`

| Key | Type | Default | Meaning |
|---|---|---|---|
| `sound` | string (a game name) | - | The sound that goes round and round. A layer without one is left out. |
| `start` | `"random"` | at its beginning | Begins somewhere inside the loop: two of the same thing side by side do not sound as one. |

## A row of `moments`

| Key | Type | Default | Meaning |
|---|---|---|---|
| `when` | string | - | The moment's name. Several rows of one moment sound together; a row without one is left out. |
| `sound` | string (a game name) | - | The sound it plays. |
| `sounds` | a list of game names | - | One of them plays, never the one of the last time. |
| `vary` | a table | - | How one playing differs from another: the keys below. |

### `vary`

| Key | Type | Default | Meaning |
|---|---|---|---|
| `pitch` | number, 0 to 0.5 | 0 | Each playing is up to this share of its speed faster or slower. |
| `level` | number, 0 to 24 | 0 | Each playing is up to so many decibels quieter. |

## What a layer and a moment both say

Everything a row says is multiplied together. A curve is `{ by = "rpm", { 800, 0.9 }, { 4500, 1.8 } }`: straight between its points, beyond them the outermost value.

| Key | Type | Default | Meaning |
|---|---|---|---|
| `fade` | { by = "rpm", from = { a, b }, to = { c, d } }, or a list of them | - | Comes in while the number goes from `a` to `b`, goes out while it goes from `c` to `d`; `from` or `to` may be left out. Two layers that share a stretch - one's `to`, the other's `from` - are together as loud all the way across. |
| `gain` | a number, a curve, or a list of curves | 1 | How loud, 1 as recorded. |
| `pitch` | a number, a curve, or a list of curves | 1 | How fast, 1 as recorded. |

## Who plays it

| The thing | Where its loop is named | Numbers | Moments |
|---|---|---|---|
| A car | `snd_name` of `[car_sound]` in the model's user data | `rpm`, turns a minute; `load`, 0 to 1; `speed`, m/s; `slip`, m/s, how much faster or slower the driving wheels roll than the car goes; `gear`, 0 is the reverse | `start`, `stop`, `gear` |
| A helicopter | `engine_sound` of the spawned object | `speed` and `climb`, m/s; `load`, 0 to 1 | - |
| A rocket, a grenade in flight | `snd_fly_sound` of its section | `speed`, m/s; `load`, 1 while its engine burns, else 0 | - |
| Anything else | a script: `xms.sound_event(name, object)` | those the event names | those the event names |

## Problems

| Code | Severity | What |
|---|---|---|
| `M101` | error | The source is not there: no such file, or a model neither the project nor the linked game has. |
| `M102` | error | The source cannot be read (the reader's sentence). |
| `M103` | error | Two assets of the kind publish one name (on both). |
| `M104` | warning | A texture nobody has: not a texture asset, not a file of the project, not the game's. |
| `M105` | warning, error | An engine shader the linked game does not have; a shader of the renderer's scripts on a static model, which the level build cannot compile (an error). |
| `M106` | warning | A compiler shader the linked game does not have. |
| `M107` | error | A surface's game material the linked game does not have: the level build refuses it (a bone's: a warning). |
| `M108` | note | A dynamic model whose source has no bones: it gets one bone, `root`. |
| `M109` | error | A value outside what its key takes. |
| `M110` | error | `parts` together with `source`. |
| `M111` | warning, error | What the model cannot take: `rotate` on a model with bones, a part that makes no faces (an error when no part makes any: there is no model), a row of `surfaces` that names no surface of the model, and over a compiled dynamic model `scale`, `rotate`, a bone the file lacks, an animation's `clip` and a row of `animations` that names no motion the file itself holds. |
| `M112` | error | A surface that wears no texture: no level build and no model of the game takes it. |
| `M113` | error | A source that lies outside the project: a project names nothing outside itself. |
| `M114` | warning | A sound's `streamer` on a sound that is not `copyrighted`: the replacement never plays. |
| `M115` | error | A sound's replacement that is copyrighted itself: the streamer mode keeps it from playing too. |
| `M116` | error | A sound's replacement nobody has: no sound asset of the project, no sound of the linked game. |
| `M117` | error | Two assets over one file (on both): a file has one asset, which says where it ships. |
| `M118` | warning | The `.thm` beside a texture's picture says to the game what the asset does not: the game reads the asset, and the `.thm` ships no more - remove it, or say it in the asset. |
| `M119` | warning | A shader of a level's geometry (lit by lightmaps or by its vertices) on a dynamic model: the game draws such a surface flat and pale - name a shader for models (`models\model`). |
| `M120` | warning | A `bus` neither the game's mix nor a sound mix of the module has: unless another module adds it, the key does nothing. |
| `M121` | warning | A sound of a sound event nobody has: not a sound asset, not the game's. |
| `M122` | error | What the game leaves out of a sound event: a layer without a sound, a moment that names no sound or does not say when it is, a layer past the eighth, a fade or a curve that changes nothing. |
| `M123` | warning | A `rule` for a sound the game does not have: unless a module adds it, the key does nothing. |
| `M124` | warning | A bus of a sound mix nobody has - neither the game's table nor a mix of the module -, or a `parent` that is not written before the bus: the game passes the first by, and the second belongs to the effects. |
| `M125` | error | A bus of a sound mix past the thirty-second or a state past the sixteenth, the game's own counted: the game leaves it out. |
| `M126` | warning | A row of a sound mix the game takes nothing from: a state that changes nothing, a change without `volume` and `highs`, a bus of the game the row says nothing of, `ducking` without `by` and `of`, a limit without `at_once`. |
