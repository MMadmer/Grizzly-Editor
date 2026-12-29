# Sound mixes (`.sndmix`)

This page is generated from the editor's own tables of the kind's keys (`crates/gz-media/src/fields.rs`): the reader, the check and this reference are one list. A test of `gz-media` fails when this file is not what the tables say. A sound mix says what a module changes in the mix of all sounds and adds to it: how loud the buses are, buses of its own, which buses step back while others are heard, how many sounds of a kind there are at once, and the states the whole mix goes into - a dream, a drug, a drowned head. It has no source, and nothing refers to it: it is published as it is, `sounds\<name>.sndmix`, and the game that states `sound-states` among its abilities lays it over its own table (`configs\dead_air_x64_sound_mix.ltx`, which explains every word) as it starts. A row of a name the table has changes only what the row says; any other is new. A module may have several mixes, and a later module goes over an earlier one. A game without the ability passes the file by.

Every key but the header may be left out. A key the editor does not know is kept where it is through every save and listed once as a note. The asset may lie anywhere in the project. `asset.check` names every problem at its key (`M1xx`). The rules every kind keeps are `docs/ASSETS.md`. The editor's Mixer tab sets the same keys with faders and plays a sound through them.

```lua
return {
  sndmix = 1,
  buses = {
    cave = { parent = "world", volume = -3 },
    radio = { volume = -2 },
  },
  ducking = {
    thunder = { by = { "weapons" }, of = { "ambience" }, from = -40, full = -25, amount = 6 },
  },
  limits = {
    debris = { at_once = 8 },
  },
  states = {
    my_dream = {
      enter = 1.5,
      leave = 3,
      others = { volume = 0.4, highs = 0.2 },
      buses = { inner = { volume = 1, highs = 1 } },
    },
  },
}
```

## The keys

| Key | Type | Default | Meaning |
|---|---|---|---|
| `sndmix` | integer | - | The header: the format version (1). A file of a newer version is refused by name. |
| `name` | string (a game name) | the path below `gamedata\sounds` for an asset that lies there, else `<module id>\<file name>` | The name the mix is published by. Nothing refers to a mix: the game lays every one of a module over its own. |
| `buses` | a table of buses by name | - | How loud the buses are, and buses of the module's own; 32 at most with the game's. |
| `ducking` | a table of rows by name | - | Which buses step back while others are heard. |
| `limits` | a table of rows by name | - | How many sounds of a kind there are at once. |
| `states` | a table of states by name, 16 at most | - | What the whole mix goes into for a while and comes out of again. |

## A row of `buses`

The roots `effects`, `music` and `menu` are always there: the player's volume of sounds, of music in the game, and of the music of the menu and the loading screens. The game's own buses belong to `effects`: `voices`, `radio`, `interface`, `weapons`, `body`, `inner` (what is in the player's head), `creatures`, `surfaces`, `ambience`, `score` (music the scripts play as a sound), `vehicles`, `world`. What the game's table says of its own bus stands where the row says nothing; the defaults below are those of a new one. A sound goes to a bus by the `bus` of its asset, else by its rule.

| Key | Type | Default | Meaning |
|---|---|---|---|
| `parent` | string | "effects" | The bus it belongs to: what is done to that bus is done to this one too. One of the game's, or one of the module's own written before this one; the roots `effects`, `music` and `menu` belong to none. |
| `volume` | number, -60 to 12 | 0 | How loud the bus is, decibels. |
| `slider` | `"voices"` `"ambience"` `"interface"` `"radio"` | none | A volume of the player's own options the bus follows besides the one of its root. |
| `room` | number, 0 to 1 | 1 | How much of the room there is on its sounds that have a place in the world. |
| `flat_room` | number, 0 to 1 | 0 | How much of the room there is on its sounds that somebody plays without a place in the world; the bus `effects` starts with all of it. |
| `crossfade` | number, 0 to 10 | 0 | In how many seconds one sound of an owner takes over from another of his. |
| `fade_out` | number, 0 to 10 | 0 | In how many seconds a sound that is stopped goes out. |
| `vary_pitch` | number, 0 to 0.2 | 0 | Each playing is up to this share of its speed faster or slower. |
| `vary_level` | number, 0 to 12 | 0 | Each playing is up to so many decibels quieter. |

## A row of `ducking`

| Key | Type | Default | Meaning |
|---|---|---|---|
| `by` | a bus, or a list of them | - | While these buses are heard, the others step back. |
| `of` | a bus, or a list of them | - | The buses that step back. |
| `from` | number, -100 to 0 | -40 | The loudness of the first ones at which it begins, LUFS. |
| `full` | number, -100 to 0 | -20 | The loudness at which it has gone all the way, LUFS: above `from`. |
| `amount` | number, 0 to 60 | 0 | By how many decibels they step back. |
| `attack` | number, 0.001 to 10 | 0.05 | The seconds to about two thirds of the way back. |
| `release` | number, 0.001 to 30 | 0.5 | The seconds to about two thirds of the way forward again. |

## A row of `limits`

| Key | Type | Default | Meaning |
|---|---|---|---|
| `at_once` | integer, 1 to 10000 | - | How many of them there are at once: the loudest. A new row says it, or the game leaves the row out. |
| `types` | one of these words, or a list of them: `"no_sound"` `"item_picking_up"` `"item_dropping"` `"item_hiding"` `"item_taking"` `"item_using"` `"weapon_shooting"` `"weapon_empty_clicking"` `"weapon_bullet_hit"` `"weapon_recharging"` `"monster_dying"` `"monster_injuring"` `"monster_step"` `"monster_talking"` `"monster_attacking"` `"monster_eating"` `"anomaly_idle"` `"world_object_breaking"` `"world_object_colliding"` `"world_object_exploding"` `"world_ambient"` `"weapon"` `"item"` `"monster"` `"anomaly"` `"world"` `"picking_up"` `"dropping"` `"hiding"` `"taking"` `"using"` `"shooting"` `"empty_clicking"` `"bullet_hit"` `"recharging"` `"dying"` `"injuring"` `"step"` `"talking"` `"attacking"` `"eating"` `"idle"` `"object_breaking"` `"object_colliding"` `"object_exploding"` `"ambient"` | - | Whose sounds it is: the types they play with, unless their rule names a limit itself. |

## A row of `states`

| Key | Type | Default | Meaning |
|---|---|---|---|
| `enter` | number, 0 to 60 | 0.3 | The seconds from nothing of the state to the whole of it. |
| `leave` | number, 0 to 60 | 0.6 | The seconds back. |
| `others` | a change: { volume = 0.4, highs = 0.2 } | as they are | What it does to every bus right under `effects` that `buses` does not name. |
| `buses` | a table of changes by the bus: { inner = { volume = 1, highs = 1 } } | - | What it does to a bus and to all that belong to it. |

### What it does to a bus

What is done to a bus is done to all that belong to it. `others` is for the buses right under `effects` that the state does not name, those of modules too; `music` and `menu` are changed by name alone. Several states at once are multiplied.

| Key | Type | Default | Meaning |
|---|---|---|---|
| `volume` | number, 0 to 4 | 1 | How loud, as a share: 1 as it is, 0 not heard at all. |
| `highs` | number, 0 to 1 | 1 | How much is left of the tones above 5 kHz: 1 all of them, 0.2 a stunned ear. |

## Who turns a state on

| State | When |
|---|---|
| `stunned` | The game goes into it when a blast close by stuns the player. |
| `psi` | The game goes into it under psi influence, as deep as it has got. |
| `pause` | The game goes into it while it is paused. |
| `talk` | The game goes into it while the player talks with somebody. |
| any other | A script: `level.set_sound_state("my_dream", 1)` turns it on, 0 turns it off, and what is between is a part of it. A third word names the owner, for several scripts that hold one state. |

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
