# Sounds (`.sndasset`)

This page is generated from the editor's own tables of the kind's keys (`crates/gz-media/src/fields.rs`): the reader, the check and this reference are one list. A test of `gz-media` fails when this file is not what the tables say. A sound asset is a text file beside its sound (`.wav`, `.ogg`) that says what a sound's `.thm` says: how far it carries, how loud it is, what NPCs make of it. It is published as `sounds\<name>.ogg` - a `.wav` encoded at `quality`, an `.ogg` as it is with these parameters written into it - beside a copy of this text, which the game reads over what the `.ogg` carries.

A recording the module may not have streamed says `copyrighted = true`: while the game's streamer mode is on, the game plays it nowhere - its engine refuses to start it, the radio passes over it - unless `streamer` names a sound that plays in its place. The game keeps such a list of its own sounds; a replacement is never a copyrighted sound.

Every key but the header may be left out. A key the editor does not know is kept where it is through every save and listed once as a note. The asset may lie anywhere in the project: the module build publishes it - the data baked from its source and a copy of this text - where the game looks for its `name`; the asset where it lies and its source never ship as they are. What is baked is kept in the project's `temp\media\`. `asset.check` names every problem at its key (`M1xx`); `asset.import from=<files> to=<folder>` brings files in and writes their assets. The rules every kind keeps are `docs/ASSETS.md`.

```lua
return {
  snd = 1,
  source = "generator_hum.wav",
  name = "bunker\\generator_hum",
  max_distance = 40,
  type = "world_ambient",
}
```

## The keys

| Key | Type | Default | Meaning |
|---|---|---|---|
| `snd` | integer | - | The header: the format version (1). A file of a newer version is refused by name. |
| `source` | string (a file beside the asset) | the file with the asset's own name and `.wav` or `.ogg` | The sound. An `.ogg` whose own parameters are the asset's - or one with none the game reads (no comment, an encoder's tag) under an asset that states none - is published as it is; otherwise with the asset's parameters said again in it, its sound untouched. |
| `name` | string (a game name) | the path below `gamedata\sounds` for an asset that lies there, else `<module id>\<file name>` | The name the game knows the sound by: it is published as `sounds\<name>.ogg`. |
| `type` | one of these words, or a list of them: `"no_sound"` `"item_picking_up"` `"item_dropping"` `"item_hiding"` `"item_taking"` `"item_using"` `"weapon_shooting"` `"weapon_empty_clicking"` `"weapon_bullet_hit"` `"weapon_recharging"` `"monster_dying"` `"monster_injuring"` `"monster_step"` `"monster_talking"` `"monster_attacking"` `"monster_eating"` `"anomaly_idle"` `"world_object_breaking"` `"world_object_colliding"` `"world_object_exploding"` `"world_ambient"` `"weapon"` `"item"` `"monster"` `"anomaly"` `"world"` `"picking_up"` `"dropping"` `"hiding"` `"taking"` `"using"` `"shooting"` `"empty_clicking"` `"bullet_hit"` `"recharging"` `"dying"` `"injuring"` `"step"` `"talking"` `"attacking"` `"eating"` `"idle"` `"object_breaking"` `"object_colliding"` `"object_exploding"` `"ambient"` | "no_sound" | What NPCs make of it, in the game's own words. |
| `min_distance` | number, 0 to 1000000 | 1 | Up to this distance the sound plays at its full volume, metres. A distance the asset says is taken as it is; one left out, or one that only repeats what the source `.ogg` says of itself, is held between the bounds of the sound's `rule`. |
| `max_distance` | number, 0.1 to 1000000 | 300 | Beyond this distance it is not heard, metres. Said and left out like `min_distance`. |
| `volume` | number, 0 to 10 | 1 | How loud it is, on top of what its `rule` makes of the recording. A volume that only repeats what the source `.ogg` says of itself adds nothing. A game without rules plays the recording at this volume. |
| `ai_distance` | number, 0.1 to 1000000 | `max_distance` | How far NPCs hear it, metres. |
| `rule` | `"voice"` `"voice_fight"` `"voice_hurt"` `"voice_idle"` `"voice_sleep"` `"voice_breath"` `"voice_story"` `"voice_record"` `"radio"` `"creature"` `"creature_quiet"` `"creature_giant"` `"creature_psi"` `"creature_step"` `"small_step"` `"giant_step"` `"creature_body"` `"step"` `"step_player"` `"splash"` `"impact"` `"collision"` `"ice"` `"whine"` `"shell"` `"shot"` `"shot_suppressed"` `"shot_thin"` `"launch"` `"explosion"` `"hiss"` `"layer"` `"rocket"` `"reload"` `"click"` `"draw"` `"holster"` `"handling"` `"blade"` `"pain"` `"breath"` `"wear"` `"detector"` `"item"` `"use"` `"inner"` `"interface"` `"bed"` `"ambience"` `"murmur"` `"faint"` `"outdoors"` `"underground"` `"thunder"` `"storm"` `"wind"` `"foliage"` `"rain"` `"blowout"` `"blowout_bed"` `"world"` `"machine"` `"anomaly"` `"anomaly_idle"` `"acid"` `"campfire_music"` `"vehicle"` `"helicopter"` `"score"` | its use, name and type tell | What kind of a sound it is: the game's rule for that kind says how loud it is, from how far it is heard, how wide it is and which bus it goes to. A module that adds a rule (`configs\dead_air_x64_sound_rules.ltx`, `[rule_<name>]`) names it the same way; a game older than the key passes it by. |
| `bus` | `"voices"` `"radio"` `"interface"` `"weapons"` `"body"` `"inner"` `"creatures"` `"surfaces"` `"ambience"` `"score"` `"vehicles"` `"world"` | its rule tells | The bus of the game's mix it goes to: which volume of the player's it follows and what it steps back for. A module that adds a bus to the mix (`configs\dead_air_x64_sound_mix.ltx`) names it the same way; a game older than the key passes it by. |
| `quality` | number, -0.1 to 1 | 0 | The Vorbis quality a `.wav` source is encoded with. |
| `copyrighted` | boolean | false | A recording that may not be streamed: the game does not play it while its streamer mode is on. |
| `streamer` | string (a game name) | none: nothing plays | What plays in its place while the streamer mode is on, by its game name: a sound that is not copyrighted itself - a sound asset's `name` without `copyrighted`, or a sound of the game its own list (`configs\dead_air_x64_sound_rights.ltx`) does not name. Only for a copyrighted sound. |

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
