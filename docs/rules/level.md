# Levels: text, terrain, the Level tab

## Level design by text (gz-scene's `sense`, `docs/LEVEL_DESIGN.md`)

- **Whoever writes a scene as text cannot see it; the editor answers what it is like.** `scene.query` answers the
  geometry in numbers (`ground` under points with the normal, the object and its surface; `heights` over an area;
  `ray`; `box`; `fit` and `free` for a model at a place; `ai`; `walls`), `scene.objects` / `scene.get` carry every
  object's box, `model.info` / `model.list` a model's size and surfaces. All of it runs without a window, on the
  pools, every list and grid capped with the cap named in the refusal.
- **Pictures an agent reads back into metres.** `shot.map` is the scene from above drawn on the processor
  (`gz-pix`: no window, no graphics card, the same bytes for the same scene): every object in a colour of its own
  with its name beside it, the ground shaded by its relief, a grid in metres with its coordinates at the edges,
  the caller's marks; `mode=height` draws heights with contour lines and spot heights, `mode=ai` the AI map. Its
  answer says `px_per_m`, where the map lies in the picture and a legend (object, colour, middle, area).
  `shot.viewport` takes a camera of the picture's own - `position` + `target`, or a `view` framing `objects` or an
  `area` - and never moves the author's camera or draws the working grid; `shot.models` is a sheet of models with
  their sizes. A new picture command draws into targets of its own and answers what a pixel means.
- **`scene.audit` is the check of where things stand**: a warning per finding at the object's line in the
  scene's files - floating (`S201`), buried (`S202`), overlapping (`S203`), twice there (`S204`), nothing under it
  (`S205`), a walker's spawn point or a way point off the AI map (`S206`, `S208`), a spawn point or a light under
  the ground (`S207`, `S209`), not the game's and not `authored` (`S210`), a terrain's border off the ground
  (`S211`), a terrain whose model cannot be made (`S212`) or that wears a ground that is not there (`S213`), an AI
  link with an end off the AI map or longer than a creature is led in one go (`S236`, `S237`). On a
  level of the game it reads what the module adds - a terrain among it, marked or not. A terrain is ground: what
  stands on it is not "in" it. A new kind of mistake an agent can make with a file gets a check here, with a
  scene that trips it and one that does not.
- **What a terrain is to the life of the world is derived, then said.** The game reads a place off the ways, the
  covers and the jobs named after its terrain; `gz_scene::life` is that derivation over the scene (`scene.life`) and
  follows the game's own (`life_seats.cpp`, `life_evidence.cpp`, `life_map.cpp` of the game) word for word: a change
  there is a paired change here. The `life` key of a spawn point says what no way tells and rides to the game in the
  terrain's own `[smart_terrain]` (`life_*`); a word the linked game does not read is `S239`.
- **A scene file with a typo costs nothing.** A part file (or the `.scene`) that does not parse changes nothing in
  the open scene and is left alone by a save (`scene.save` answers `skipped`); the problem has a line and a column;
  the scene follows the file again once it parses. What the scene changes of that file's objects meanwhile is
  unsaved work like any other: the scene holds the file's last good reading (`SceneFiles::held`), a save in between
  names the file under `unwritten`, and the change goes over the file's new text when it reads again. A recovery
  snapshot holds such a file's objects written whole, and a restored scene is saved against its files as they are
  on the disk - a restore and a save never remove or rewrite a file that does not read. A group written with a
  `ref` and no `members` is placed as the scene is read: a prefab is one line. Every problem of the scene's reader
  carries file, line and column.
- **A library object may exist in memory only** (`gz_scene::library`): a provider answers a reference that is no
  `.object` file - a model asset (a reference ending in `.meshasset`), a terrain (`@terrain\<name>`), the ground a
  terrain cuts (`@cut\<name>`) - with a `LibraryObject` made from a `gz_fmt_object::Object`, its `stamp` a hash of
  what it was made from. Such an object is drawn (under a mesh key that follows its stamp), hit by rays and
  compiled exactly like a file's; its owner forgets it when its source changes. A miss of a model the scene itself
  makes (`@...`) is never remembered: it may only not be there yet.
- **A long job reads a library of its own** (`SceneService::library_for`, a `Library::fork`): the level build and
  the level exports load what the scene names and keep it, so a model the watcher has forgotten meanwhile is
  still there for them - most of the editor reads the cache without loading (`cached`), and a job must not find it
  emptied half way. A rescan (the watcher lost count) forgets only what is another file now
  (`Library::revalidate`), never the whole library. A fork leaves behind what the scene itself makes (`@...`,
  `add_scene_provider`): the job's library makes its terrains from the state the job works on. And loading the
  models for a command (`prefetch_library`) first makes again a terrain made for an earlier state of the scene:
  whoever asks reads the scene as it is now.

## Terrain (gz-terrain; `docs/assets/SCENE.md`, the game's `XMS_ARCHITECTURE.md` 8.4)

- **Changed ground is an object of the scene written as text** (`terrain.lua`): a height grid over a rectangle
  (`pos` its centre, `rot` its heading, `size`, `cell`), `base = "ground"` (every point starts at the level's
  ground under it - the surface nearest `pos` under the centre, followed outward, so a roof or a tree's crown over
  the ground is not the ground -, blended back to it over `edge` metres at the border) or a height, `edits` in
  order (`flatten`, `rect`, `raise`, `ramp`, `smooth`, `noise`) or `rows` written out, `surface = "ground"` (the
  look and texture coordinates of what is under each face) or a surface of its own. Its mesh is made from the text
  (`gz-terrain`: pure, deterministic) and is a library object in memory.
- **With `cut` the ground a terrain replaces is gone wherever the editor looks** - the picture, every ray, the
  drop to ground, the AI map's generation, the audit, the level build's geometry and shadow casters: the static
  objects that are not `authored` are read as their cut models. The clip is the game's, ported line by line
  (`gz-terrain`'s `clip.rs`; the normative text and the reference are the game's `XMS_ARCHITECTURE.md` 8.4 and
  `xms_cut_clip.cpp`): change both or neither.
- **On a level of the game a terrain is the module's**: its picture goes into the module's piece, its triangles
  into `overlay.xcform`, and the build writes `overlay.cut` (the regions with the old ground's heights) and
  `overlay.aiedit` (the level's AI nodes under it: new heights, closed where the new ground is too steep or
  something `authored` stands) - the game clips its collision and its own visuals exactly and moves its nodes in
  place, so the vertex ids saves keep are untouched; grass follows the collision. The piece says `stream =
  false` with a cut. A face that took the ground's look keeps the level's own light texture instead of being lit
  again. A game that does not state `level-cuts` refuses such a build by name; without `ai-edits` it is warned.
  On a level of the module's own a terrain is level geometry like any static object.

## Voxel terrain (gz-voxel; the game's `VOXEL_TERRAIN.md`, `docs/assets/SCENE.md`)

- **A level of the module's own may stand on ground of matter**: hills, caves, overhangs, dug while the game runs. A
  level of the game never gets one (`S234`): it keeps its ground, and a Terrain changes it in places.
- **The terrain is text** (`voxels.lua`, one object a scene): the area, the voxel's side, the materials by name and the
  list of edits in order (`raise`, `flatten`, `smooth`, `noise`, `ramp`, `paint`, `dig`, `fill`, `coat`, `soften`,
  `heightmap`), in world metres. A brush stroke is ONE edit and one undo step. No sidecar holds sculpted matter: what
  an edit makes is derived, and an agent changes the ground by changing a line.
- **One implementation, the game's**: `xrVoxel.dll` of the linked game makes the ground in the editor's process
  (`gz-win`'s `voxel.rs`, by its C interface and its `VOX_ABI`), and the same library reads the built file in the game.
  The editor never grows a second one. No game, or one without `voxel-terrain` among its abilities: the scene opens and
  saves its text, says why there is no ground, and a build refuses.
- **The words are shared**: `voxels.lua`, a module's `overlay.voxels` (what it changes of another module's level) and the
  game's `xms.terrain.edit` take the same edits (a height map is the editor's
  alone: a picture does not ship). A new edit is a new word on both sides with a version; a word a game
  does not know is left out with its reason, never a stop.
- **A height map is a picture of the project** (a 16-bit PNG, a TIFF, `.r16` / `.r32` / `.raw`), copied beside the scene
  by `scene.voxels action=import` and laid by a `heightmap` edit with its low and high; changed, it makes the ground
  again by itself. It does not ship, like every file of a scene.
- **The scene's header says version 3 only when the scene has a voxel terrain, a decor model, a camera, an AI link, a light that flickers as a fire or trodden snow**: every other
  scene stays readable by the released editors (`PLAIN_VERSION`).
- **The build** writes `level.voxels` and the light's ground (`build.ground`), compiles `level.details` on it and gives
  `level.ai` (version 13) a node in every cell, spares without links where nobody can stand yet: digging changes links
  and heights, never ids. The ground is no part of `build.prj`, so a stroke never makes the geometry stale.

## The Level tab

- **One selection, no edit target.** A click selects whatever is under it, of any kind; selection, deletion,
  hiding, locking and the marquee take any kinds together, and the gizmo offers what every selected object can do.
  What the viewport's clicks do is the **mode** (`scene.mode`): Select, Place (what is armed in the Place panel),
  Paint (a layer: AI Map, Foliage, Decals), Zones and Sculpt (the voxel terrain). A mode never filters what the Outliner or a command selects.
- **Place is one panel with one search over everything placeable** - objects, lights, spawn points, shapes and
  volumes, sounds, particles, way paths, groups, with Recent - dragged into the viewport or armed and clicked
  (`level.view`, `scene.place`). A category whose list is still being read shows a spinner, never a count of 0. Way points are sub-objects of their way; a volume's job is its `usage` (a shape
  with `usage = "ai_map_bounds"` bounds the AI map).
- **Details shows what the selection is**: Transform first, rare rows under More, a Reset arrow on a value off its
  default, several objects showing the rows they share. Every row has a stable key, a Title Case label, a unit and
  words instead of numbers (`gz-scene`'s `props.rs`; a test fails on a key without a label). A value from a list is
  picked in the chooser (`dlg.choose`: search, pictures, a preview), never typed.
- **Terrain** is placed from the Place panel or written into `terrain.lua` (above, "Terrain"); the **voxel terrain** is
  sculpted in Sculpt mode or written into `voxels.lua` (above, "Voxel terrain").
- **Building a level is one command and one job**, `level.build` (`gz-levelbuild`): the steps `game`,
  `spawn_layer`, `voxels`, `ai_map`, `game_graph`, `spawn`, `geometry`, `details`, `light`, `detail_light`, `piece`, each fresh,
  stale (with why: "12 objects moved"), never built, failed or not needed - judged by fingerprints of what the step
  reads, kept in `gamedata\levels\<level>\build.state`. A build first checks in seconds what a later step would
  refuse (no actor or graph point for the spawn, a scene that fails its checks, an input no step makes) and refuses
  with the problem on the thing it is about; then it runs what is stale, in order. **An error ends the build at
  once**, like Unreal's: the finished steps stay, the answer names the failed step and the steps not run; a warning
  never stops it, and what leaves a usable result is a warning. **Stop ends the step in progress within about a
  second** in any phase (every long loop of the steps and the compilers checks it per item); finished steps stay,
  the compiler's stage folders go. The job's stage follows the compiler's phases by their plain names, passed on
  within the throttle period even while the compiler is silent. Nothing is made by hand
  first: the build generates an AI map the scene lacks (over the ground, from the spawn points, as one undo step;
  a map the author made is kept), completes the visibility cells and portals in its own copy, and removes what an
  earlier build left. The ground of the painted layers is every static object, narrowed by a list or a volume.
- **What a build made is read, not guessed**: `level.inspect` answers a built level by part (`summary`, `files`,
  `visuals`, `sectors`, `portals`, `lights`, `lightmaps`, `collision`, `ai_map`, `graph`, `pieces`) - the open
  level, a level of the project by name or any folder, paged and filtered (a box, a sector, a shader) - and
  `build.report` beside `build.state` is the last build as Lua data: every step and phase with its seconds, the
  lighter, the samples, the structure's hash, the warnings. The compiled files stay the engine's formats; an agent
  reads them through these and changes the scene, never the build's output.
- **A level's picture can come in pieces** the game loads beside the level and hangs on its sectors (the game's
  `XMS_ARCHITECTURE.md` 8.3; a game says `level-pieces` among its abilities): a piece is visuals, their buffers,
  shaders and lightmap pages in `levels\<level>\pieces\<name>` of a module, nothing else - collision, the AI map
  and spawns stay the overlays they were. **Streaming Cells** (`build.cell_size`, metres; 0 is none) builds a level
  of the project's own that way: what is larger than a cell stays the level's with its sectors, portals and lights,
  the rest is a piece per cell (`cell_<x>_<z>`), each on lightmap pages of its own no larger than it needs. With
  cells off a level's files are the same bytes as before there were any. A cell is 8 m or more, and cells are
  built only for a level of the module's own and a game that states `level-pieces` (`service::cells_of`):
  anywhere else the level is built whole and the build says why - a level sent in cells to a game that reads
  none would lose every visual smaller than a cell.
- **A level the linked game has (a stock level: its game graph lists it) is the game's**: the module adds to it
  (the spawn layer from what the scene marks `authored` / `removed`, the overlays the author exports), so its
  compile steps (`game`, `ai_map`, `game_graph`, `spawn`, `geometry`, `details`, `light`, `detail_light`) are not
  needed - the status and the Build chip never ask for them, and Build Level builds the spawn layer. Build Step and
  Rebuild All still compile one on purpose; that output is the author's and ships. A scene that lies over the
  level (`base`) holds nothing of the level to compile: there a forced build (`force`, Rebuild All) builds the
  module's own layers again, and a step that compiles the level, asked by name, is refused in a sentence. Files a build left in a stock
  level's folder replace the game's own in every game that mounts the module: a warning on the level, whose fix
  (`level.clean`, the destroy door; a confirmation naming them in the window) removes exactly what the build
  wrote. The build's own files (`build.prj`, `build.state`, the other `build.*`, `level_stat.*`, the compiler's
  stage folders) never ship. **What the module adds to the level's picture is its piece**: the `piece` step compiles
  the static objects the scene marks `authored`, lit under the whole scene (every other static object only casts
  shadows), into `levels\<level>\pieces\main`, and their collision into `overlay.xcform`; its scratch is the
  project's `temp\piece_<level>`. It is the one compile step a stock level needs, and only when the module places
  such objects; the game's own level is never rebuilt for it, so every other module keeps the level it knows.
  A static object the piece carries is no object of the spawn layer too (`SpawnInput::statics_in_piece`): where
  the game loads pieces the bake leaves it out, or it would stand in the game twice; a game without pieces
  gets it as a prop of the spawn layer, as before there were pieces. **A module build builds the piece first when
  it is due** (`gz_build::PrepareHook`, after the media import's; `gz-levelbuild`'s `before_module_build`: Build
  Mod, `mod.build`, the
  packaging), as it was built last, inside the build's job - so a static object placed over a level of the game is
  in the game after a module build alone; on a level of the module's own the build only says, in a warning, which
  steps are not built (Build Level builds them: their light may take hours).
- **Problems are on the thing they are about**: `level.problems` rows carry the object or the place, the Problems
  panel selects and frames it, the viewport draws refused faces. `level.status` and the status bar's Build chip
  read the same status without waiting (`LevelBuild::status_now`).
- **Play** (`level.play`) on a stock level - or in a project without a scene, a module that changes the game
  and adds no level: the module built the same way, a new game at the game's own start, nothing of a level
  staged - plays the module and compiles nothing: the module built the real way
  (`gz-build`'s module build with its bake) into the root's `modules\<id>`, a Player Start where the camera looks
  added to Play's copy when the scene has none (never to the project), and a new game started
  (`-start server(all/single/alife/new)`) with the module's mode on - Play's own `axr_options.ltx` in the root
  says it, as the new-game screen would. It refuses, in seconds and naming them, while the module holds files that
  replace the level's own (the game loads them over its level and stops: `level.clean` first). The module's piece
  of the level is built first when it is stale, as it was built last (its quality, its flags, where its light was
  baked) unless the call says otherwise. On a new level it builds what is stale at the quality the level was
  last built with and starts the installed game on it; a level built in cells has them staged as a module of Play's
  own in the root (`modules\grizzly_play_level`, every mode), because the game reads pieces from modules. Its
  answer and its job say which way it went (Dangerous operations, below).
- Level has two size classes, **Wide** (1400 x 640 pt and up: browser, log and Problems docked) and **Compact**
  (drawers only); crossing one rebuilds the layout unless the author customised it (`gz-ui-level`'s `layout.rs`).
- Viewport stats are off by default and a Mono pill over the viewport - nothing is printed into the render target.
- QA: `test_scene_tools.py`, `test_level_commands.py`, `test_level_compile.py` (the compiler on the processor
  against its records under `tools/qa/golden/compile`, the card's build against the processor's structure),
  `test_properties.py`, `test_play_game.py` (`--with-game`; `--scene l01_escape` plays a module over a level of
  the game, `l01_escape_piece` builds the module's piece of it and wants the game to attach it,
  `mp_close_combat_cells` plays a level in streaming cells).
