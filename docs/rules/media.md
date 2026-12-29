# Media assets

## Media assets (gz-media, `docs/assets/MODEL.md`, `TEXTURE.md`, `SOUND.md`)

- **A model, a texture and a sound are text assets over a source file**: `*.meshasset` (`mesh = 1`) over a
  `.glb` / `.gltf` / `.obj` / `.object`, over a compiled model - an `.ogf` of the project, or a model of the
  game (`source = "game:<name>.ogf"`, read through `gz_media::GameModels`, never written) - or with its geometry
  written in it as `parts` (box, ramp, cylinder, plane, prism - a blockout an agent types). Over a compiled
  model the asset says what changes (`surfaces` by the name of the texture a part wears, `userdata`, a bone's
  mass and material): static, its geometry is compiled like any model; dynamic, it is published as the same
  file with that said again (`gz_fmt_ogf::restate`: every chunk nobody asked to change is copied byte for
  byte, so the skeleton, the motions and the levels of detail stay the game's); `*.texasset` (`tex = 1`) over a picture, saying all a `.thm` says in words;
  `*.sndasset` (`snd = 1`) over a `.wav` or `.ogg`. Their keys are tables (`gz-media`'s `fields.rs`) that generate
  the references; a test fails on a hand edit. The X-Ray SDK library (`.object`, `.thm`) stays what it is.
  What the level build would refuse is an error of the asset's own check, said first: a surface without a texture
  (`M112`), a surface's game material the game lacks (`M107`). A surface that names no material is the game's
  `default`. A word the game reads is the game's word: a sound's `type` is one or a list of the game's own sound
  types, its `rule` and its `bus` are those of the game's `dead_air_x64_sound_rules.ltx` and
  `dead_air_x64_sound_mix.ltx`, and the buses the module's own sound mixes add (one nobody has is a warning, `M123`
  and `M120`: another module may add it), and a form of a key the game takes (`bump = true`, `detail = false`) the editor takes too.
- **A sound event is a description alone** (`*.sndevent`, `sndevent = 1`; `gz-media`'s `event.rs`, `docs/assets/SOUND_EVENT.md`):
  layers (loops whose loudness and pitch follow a value the thing says) and moments, each naming a sound. It has no
  source and nothing of it is baked: the build ships its text as `sounds\<name>.sndevent`, and the Text tab opens
  it. What the game would leave out of it is an error (`M122`), a sound nobody has a warning (`M121`).
- **A sound mix is a description alone too** (`*.sndmix`, `sndmix = 1`; `gz-media`'s `mix.rs`, `docs/assets/SOUND_MIX.md`):
  buses, ducking, limits and states laid over the game's own table by their names, in the file's order - a bus belongs to
  one written before it. It ships as `sounds\<name>.sndmix` for a game that states `sound-states`, and the Mixer edits its
  text: a key is written when it is moved, Reset takes it out, and a table left empty goes with it, but for a state and a
  bus of the module's own. A bus nobody has (`M124`) and a row that says nothing (`M126`) are warnings, the seventeenth
  bus or state an error (`M125`).
- **Nothing an asset or a model names leaves the project.** A glTF's buffers and pictures and an OBJ's library
  and maps are files beside the document: a name with a drive or a server in it is never opened
  (`gz_fmt_mesh::beside`). An asset's `source` that climbs out of the project is an error (`M113`).
- **The description is text and ships; the data is binary and is baked.** The module build publishes every asset
  that ships (a texture, a sound, a dynamic model): the data baked into the game's own long-lived containers
  (`.dds` and the bump pair, `.ogg`, `.ogf` / `.omf`) under the game's place for its `name`, with the asset's
  text beside it (a model's with `surfaces` written one row per child of the baked model, in the children's
  order: the game reads them by position, the author writes them by name), cached in the project's
  `temp\media` and deterministic. An asset where it lies and its
  source are sources: never shipped as they are - but a source that is the game's container already (below).
  **The game reads the description** over the data (a texture's
  in place of a `.thm`, a sound's parameters, a model's surfaces, bones, user data and its own motions' flags):
  what a key means lives in the game, and a key the game reads means the same in the editor. A static model is
  compiled into the level and ships nothing.
- **A file in the game's container already is published as it is** (`gz-media`'s `publish.rs`): a `.dds` and its
  `#` companion, an `.ogg` whose parameters are the asset's (or a stream that reads with none the game reads,
  under an asset that states none), a project's `.ogf` the asset changes nothing of - byte for byte, nothing
  baked. Over such a picture the keys that say how a picture is made (`texture::MAKING_KEYS`) apply to nothing and
  are a warning at each. Under the module's own `gamedata\textures\`, `sounds\`, `meshes\` such a file has its asset
  beside it, named by its path below that folder (`Entry::takes`, `Index::taken`: an asset's source and the `.thm`
  beside it are its own wherever they lie, a `game:` model's file of the project too, while the asset is not
  excluded; a file it only names - a picture a model wears - is its only where it publishes it). `asset.import`
  makes those assets in place from what the game reads of the file - a `.thm` beside
  a picture (every key the game reads stated, none only the SDK reads), a `.thm` alone (`source =
  "game:<name>"`, a description of the game's texture), an `.ogg`'s comment, a `.ogf` there (dynamic) - each read
  back from the text it writes, else no asset and the file stays as it is. The `.thm` stays (read by nobody, never
  shipped) unless the caller says `remove_descriptions` (the destroy door: what only the SDK read of it goes with
  it). A picture the game cannot load by its name (`files::texture_name_reached`) or that is no DDS, a file the
  asset cannot say the same way, and a file of the game's formats in `gamedata` outside its kind's folder (a level's
  lightmap), get no asset; the second ships as it is (`auto::kept_as_files`), the first does not. A file of the project brought into
  another folder is copied there; one from outside takes the name of where it lands. A `.thm` is read the way the
  game reads one (`gz-fmt-tex`'s `texture_chunk`: the game's byte-by-byte chunk search, read on in the file);
  change both or neither.
- **A raw file is the project's only through its wrapper** (`docs/ASSETS.md` section 6): a picture, a sound, a model
  or what goes with one (`.thm`, `.bin`, `.mtl`, `#.dds`) has ONE asset and is nothing without it - never a tile of
  the content browser, never shipped on its own (`gz_project::is_raw`). Two assets over one file are `M117` on
  both. One no asset wraps is left out of the build (`LeftOutReason::Raw`: "raw data no asset wraps") and listed
  nowhere, but for what another owner ships where it lies (`MediaPlan::ships`, said by the publishers: a screen's
  layer, a page's or a sequence's folder and a track's file - `gz-screens`; the thumbnail and what `[vfs]` mounts -
  `gz-release`; the files of the module's game data no asset can say - `gz_media::auto::kept_as_files`), an
  item's icon (a source of the atlas), a level build's files in `levels\` and `gamedata\levels\` and the X-Ray SDK
  library (`rawdata\`). The content browser's guards (a deletion's count, a paste's clashes) read the project's
  files, not the tiles: a raw file no tile shows is still named. Raw files under the module's `gamedata\textures|sounds|meshes` that
  nothing wraps are imported in place by themselves (`gz-media`'s `auto.rs`: when the project opens and when one
  appears, a job of the project it planned for that never replaces a file - a commandlet does not watch - and a
  module build does it first as its own step, `gz_media::auto::import_now`, so a file dropped there a moment ago
  ships in any build, and the build's answer names the assets it made); a kept
  `.thm` ships no more, and one
  that says to the game what its asset does not is `M118`. `asset.export` (and the browser's Export...) writes an
  asset's file back out as it was brought in: its source with what goes with it, or the game's file it describes;
  a model of `parts` has none.
- **What a thing is lives in its asset and nowhere else.** A sound says in its `.sndasset` whether it is
  copyrighted and what plays instead (`copyrighted`, `streamer`: a sound that is not copyrighted; `M114`-`M116`),
  and the Sound tab (`sound`, `gz-ui-previews`' `sound.rs`: Play / Stop and the asset's keys as a grid made from
  the sound table, saved into the file's text as it is edited) is the one place the editor sets it - Copyrighted
  and, under it, Plays Instead, a picker that offers only sounds without the mark. A track, a playlist, a radio
  only REFER to sounds and show the mark as a fact with Open Sound; no manifest key, check or switch of theirs
  repeats it. The same holds for every asset: a property is one key of one file, and what refers to the thing
  never carries a copy of it.
- `gz-fmt-mesh` reads glTF 2.0 and OBJ into the very model a library `.object` is (the game's handedness, hard
  edges from the source's normals, skins as bones and weights, clips as motions): everything downstream - the
  picture, the rays, the level compiler, the OGF export - is one code path. A scene object refers to a model asset
  by its project path (`ref = "models/hut.meshasset"`).
- `asset.import` brings files in (the sources copied, the assets written, a texture asset for every picture a
  model names); files dropped from Explorer and Add > Import run it. The content browser shows the asset as the
  tile and the source as its companion; the previews open an asset and follow its files.
- **Every reader of what a module ships reads every version up to its own and refuses a newer one by name** -
  the editor's kinds through their migration chains (`KindOps.migrations`; the scene's and the group's own reads
  apply them too), the game's readers through theirs. A change of a shipped format is a new version with its
  step, on both sides.
