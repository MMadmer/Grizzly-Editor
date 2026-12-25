# The game as the library

## The game as the editor's library (gz-gamelib, `docs/GAME_LIBRARY.md`)

- **A wrapper, never a copy.** Everything of the linked game a level designer names - models, textures, sounds,
  particle effects, spawn sections, materials, light animations, sound environments, levels - is described as
  text in the editor's own data (`_appdata_\game_library\<game key>\`, one per game, shared by every project):
  what it is called and every fact that can be measured in the game's own file (a model's box, pivot, surfaces,
  collision share, floors, bones with their shapes). The triangles, pixels and samples stay in the game; the
  game is never written. `asset.find` searches it, `asset.card` answers one, `game.read` / `game.search` read
  the game's configs and scripts.
- **Always current, by a job of the editor** (`GameLibrary`): after every start, when another game takes the
  place of the one there was, when the game's index is read again (a build that installed a module, a
  refresh) and when a command reads the library - a library found current is not looked at again for 30
  seconds; per kind what is new, changed and gone is described again on every core, the state saved as it
  goes. The look takes in everything the library holds (`sync::stale_reason`): the files of the three kinds,
  every list against its source, every level against its files. A start with nothing changed opens no file of
  the game. Nothing watches the game's folder. A sync that is cut off leaves nothing half said: catalogs are
  written before the state that names them, a missing catalog is made again, and a level says it is done in
  its own `stamp.txt`; levels are made on every core at once, and Stop leaves the ones not begun.
- **A level of the game is a scene with a passport**, made from the files the game loads (`level`,
  `level.geom`, `level.cform`, `level.ai`, the entities of `all.spawn` by their own names): the passport says
  the ground, every structure with its floors (height, rectangle, clear height, AI nodes), the materials - a
  building's storeys are read, never guessed from a picture.
- **A module's scene lies over the level** (`base = "<level>"`, `gz-scene`'s `base.rs`): the level's objects
  stand in the scene marked the level's own (`ModMarks::base`), read from the game as the scene opens and never
  written; the files hold what the module adds (`authored` implied) and entries of `spawns.lua` that take a
  spawn point of the level out (`{ name, removed = true }`). Nothing of the level is changed; deleting a spawn
  point of it takes it out. `SceneState::written` is the one rule of what a save writes. A copy of the
  level's own (Duplicate, Paste, a group asset) is the module's object, written whole; the level's own stay
  out of a group, an object tool and a motion (`check_editable` is the one guard). The lines that take out
  what the scene holds no object for are the scene's (`Backdrop::pending`): a file made anew carries them.
- **No kind is second class over a level of the game.** A compiled model is a `ref` (`<name>.ogf`); a character
  of the module is a spawn section (`gz_game::OwnSections`: whoever owns assets the game makes sections of says
  them to the editor - never a quest to put a person somewhere); a zone has one `shape`; what a spawn point's
  entity wears stands there as a body in every ray, fit, audit and picture; the module's sounds, effects,
  `dynamic` lights (a spot with its cone), environment modifiers, glows, fog volumes, sound environments, trodden snow, decor models,
  cameras and AI links (ways over a gap of the AI map, `links.lua`; a game that states `level-links`) ship
  as `levels\<level>\overlay.things`, which the game puts beside the level's own (its `XMS_ARCHITECTURE.md` 8.5,
  ability `level-things`); wallmarks painted over the level are faces of the module's piece.
- **The scene reads the configs a game with the module would read** (`gz_game::ComposedConfigs`, said by the
  items area: the game's tree with the module's configs, patches and item assets laid over it). So a section
  the module makes - an item first of all - is a spawn section like any of the game's: listed, placed, checked
  and baked with no word of its own anywhere. A module that makes no section composes nothing.
- **`overlay.things` is every level's**: over a level of the game it holds all the module adds beside objects
  and spawns; on a level of the module's own, what the level's own files cannot carry - the glows (the game
  draws none of a level's file), the sound environments (no compiler makes their file) and the spot lights that
  shine in the game (a level's file makes every light a point light). `gz-export-level`'s `things.rs`
  (`Over::Game` / `Over::Own`) is the one writer; its normative text is the game's. The file is the build's
  by its first line (`things::HEADER`): one somebody wrote is neither replaced nor removed, and the build
  says so; a name the file cannot say (a `;`, a line break) leaves its thing out with a sentence. Play on a
  level of the module's own stages the file with the level's pieces, as the module Play makes for them.
- **What a level of the game does not take from a module is a check, never silence**: a directional light asked
  to shine (`S221`: the game's one is the level's sun), sectors, portals and the level's bounds (`S222`), details
  or an AI map painted over it (`S223`: the game grows the level's own grass alone, and the level's AI map
  changes under a cutting terrain only). A build over such a level reads no sector of the module either.
- **Queries and the audit read what stops a body** (`RayKinds::Solid`): a level's collision, the faces of a
  model whose surfaces collide; a cutting terrain takes the old ground out of a level's collision as out of
  its picture (`cut_solid`). A command that reads the scene first takes in what another program wrote into
  its files (`catch_up`). **A scene's files have one reader or writer at a time** (`SceneService::turn`): a
  save, a load, a new scene and the taking in of an outside change never cross, a change that is in already
  is no change (`files_differ`: the files' sizes and times first, then their texts against the documents),
  and a reading goes into the scene it was made of or nowhere (`Reload`'s `of`).
- **The level compiler reads a texture the editor's data lacks from the linked game** (`gz_lc::Sources`:
  the project's texture asset, the editor's textures folder, then the game's `.thm` and picture, a picture
  without a description told by itself): the piece of a module over any level of the game builds. **A texture
  of the game is a DDS or a KTX2** (the game's IMAGES.md section 6): every reader of one by name asks
  `GameFiles::texture` (`gz-vfs`), which answers the container the game reads - the one it mounted later, the
  KTX2 of two in one place - and `gz-fmt-tex` decodes both (`read_dds_info` / `read_dds_level` take either).
  A module ships DDS.
- **A picture needs no window**: `asset.preview`, `asset.thumbnail` and `shot.scene` are drawn on the processor
  (`gz-pix`'s `raster.rs`), a face in its texture's average colour, and answer what a pixel means.
- **A name picked from the game is checked** (`S220`): the scene's crate knows no list of the game, it asks
  whoever holds them (`gz_scene::names`, registered by the library). The same source says which models the
  game draws nothing for (a model's card: `invisible`): an object that wears one is `S224` at its line, the
  bake names it in its answer, and a section whose own model is such - a stash - is left alone. What is there
  and the game would still not take is said the same way, with the reason (`Names::refusal`: a fog profile
  without what the volume's loader reads - the game's rule, ported: change both or neither); a glow's shader
  no glow is drawn with is `S225`.
- **A compiled model placed as a static object is level geometry.** Its parts name the shader the model was
  made for (`models\model`), which the game compiles for a model's vertices and draws nothing with on a
  level: the level build compiles such a surface with the game's shader for level geometry that treats the
  texture's alpha the same way (`gz_fmt_xr::Shaders::level_twin` - by the classes and the properties of the
  game's own `shaders.xr`, never by a list of names) and says so in the step's `notes`. A face of such a part
  the compiler would refuse on a level (`gz_lc_light::takes_face`: too small to light, its texture coordinates
  in one point - the tip of a log -, as it is or once the compiler's weld has moved its corners) is left out and counted in the notes; the author's own geometry keeps it,
  and the compiler names it as an invalid face to fix. The library's shader
  rows say what each is for (`draws`, `alpha`, `as_level`), and `level.inspect part=visuals piece=<name>`
  reads what a piece really holds.
- **A static object with `stash` bakes an `inventory_box` over itself** (`gz_scene::objects::stash`, the bake's
  `stash_op`): the object stays geometry, the box goes into the spawn layer under the object's own name -
  which a quest reaches it by (`{ name = ... }`), so a name the layer cannot write as it is or writes another
  object under is `S226` and refused - wearing the model's unseen `<ref>_case` (else the box's own case,
  `S218`), its custom data only `[xms_stash]` for a false `random` / `loot` (the game's contract). No story id.
- QA: `tools/qa/test_game_library.py --project <project>` over the linked game on a COPY, in a window (the
  library's answers, a scene over a level with its guards and files, the pictures, what the build ships); the
  first time on a machine it reads the game.
