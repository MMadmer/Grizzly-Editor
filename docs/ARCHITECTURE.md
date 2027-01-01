# Grizzly Editor - architecture

How the editor is built and what it owes the game. This document is the contract of the code's shape: a change
of plan is a change here first. The other contracts stand beside it: `docs/COMMANDS.md` (commands and the three
ways in), `docs/ASSETS.md` (text assets and projects), `docs/UPDATES.md` (the editor's own updates),
`docs/UI_DESIGN.md` (the UI), `docs/NQ_ARCHITECTURE.md` (quests and behaviour graphs).

## 1. Principles

1. **Published data is immutable.** Whatever more than one thread can see is an `Arc` of a value nobody changes.
2. **One writer per store.** A store owns its state, takes commands from a queue and publishes a new snapshot.
   Nothing else writes.
3. **Everything that takes time is a task.** It reads a snapshot, runs on a pool, and comes back as a command or
   a query result. The UI thread never waits on a file, the network, a lock a job may hold, a GPU readback or a
   pipeline compile.
4. **No singletons.** Stores, pools and services are handles passed down from the editor. There is no `static`
   holding mutable state.
5. **The domain knows no window.** Crates below the presentation layer depend on neither egui nor wgpu, so the
   whole editor except the picture runs without a window - as a commandlet, or as a server.
6. **Everything the editor does is a command**, with a card that says what it is, what it takes and what it can
   do to the world. The window, an agent and a shell run the same ones (`docs/COMMANDS.md`).
7. **What an author makes is text on disk**, read and written without touching what was not changed, and
   followed live. The files are the source of truth; the editor is one way to work on them (`docs/ASSETS.md`).

## 2. Threads and executors

| Executor | Runs | Rule |
|---|---|---|
| UI thread | the message pump, the egui pass with its tessellation, command emission, the presentation of the window | reads snapshots with one atomic load; never blocks; runs above normal priority |
| Render threads | the device is made on a thread of its own; the viewport's renderer, the offscreen passes (thumbnails, previews) and every readback run on theirs | a slow GPU frame of the viewport delays no input and no command; a render thread never waits for the GPU, and every submission passes the window's gate (`gz_app::gpu_gate`, a `gz_task::Gate`), which the window closes while it configures a surface - the graphics runtime refuses a configuration a submission crosses. The runtime serialises everything a queue is asked behind one lock, and the window's frame takes it too: a pool thread that takes it (an asset going to the GPU) holds `gz_win::drawing_priority()` meanwhile, or a busy machine would make the UI thread wait for a thread it took the processor from |
| Async runtime (tokio, multi-thread) | store actors, the control endpoint, network, timers, job orchestration | no blocking call inside; file work goes to the IO pool |
| CPU pool (rayon) | data-parallel work: validation, hashing, meshes, culling, layout, compression, the level compiler | pure functions over snapshots |
| The baker's device | the level compiler's light on the graphics card (`gz-lc-gpu`): a compute shader fed from the CPU pool in batches of about a tenth of a second | an instance and a device of its own, made for a build and dropped with it: it shares nothing with the window's device, so it passes no gate; whatever it fails at is lit on the CPU pool and the build goes on |
| IO pool (bounded) | blocking file operations | sized to overlap latency: a start costs touches, not bytes |
| Watcher | file change notifications of the open project | one per project; debounced; the editor's own writes filtered out |
| Heartbeat | wakes every 10 ms and notes how late it was | tells a UI thread that waited from a machine with no processor to give (section 6) |

The pools run at normal priority on every logical core: the editor's work takes what the hardware has, and no
pool is made smaller or slower for smoothness. The thread that draws runs above normal instead, so the window
gets its slice first; the process opts out of Windows' power throttling. No thread is made by the UI thread:
a thread of its own (a device's loop, a renderer's start) is started with `Executors::thread`, where a pool
thread makes it.

## 3. State

**Stores, snapshots, commands** (`gz-store`). A store is an actor: a task that owns a state value and applies
commands one at a time. Applying a command builds a new state from the old one and swaps the pointer; a command
that fails or panics leaves the published state exactly as it was. Large collections are persistent structures,
so a snapshot per command shares the rest; bulk data (meshes, textures, AI map tiles, detail slots) is immutable
blobs behind handles. **Undo is the previous snapshot**: every document has its own history, and undo cannot
disagree with the model. Stores never await one another: work that spans stores is a job that sends commands to
each. What a tab edits lives in a store of the editor or the project, never in the tab: a command changes it
without a window, and the tab, when one is open, follows (the libraries' pending edits: `LibraryStores`).

**Derived data is a query** (`gz-query`): a pure function of snapshots and file revisions, memoised by those
revisions, computed on the CPU pool. It answers at once with `Fresh`, `Stale` or `Pending`; the UI draws what it
has. Nobody invalidates anything: an input changed, so its revision changed.

**Jobs** (`gz-task`): one system for everything long - builds, packaging, publishing, scans, scene loads, level
builds, thumbnails, the editor's update. A job has a name, stages, progress, a cancel token, a result and an
owner: the editor, or the open project - a project's jobs stop when it closes. The Task Center shows them; a
command that starts one waits for it or answers its id (`wait=false`); `job.*` follows any of them.

**Who asked travels with a command** (`Origin`): the window (a question opens a dialog), a caller (the caller
decided: nothing is asked, and losing data takes an explicit parameter and its own door), an unattended run
(the logged answers).

## 4. Commands

`gz-editor` holds the registry. A command is registered with its card (`Spec`: the name `area.verb`, a one-line
summary, the effect - `read`, `view`, `write`, `destroy`, `publish`) and a parameter struct the request is read
into; `help` prints the registry, so the documentation of a command is its code. A request names the door it
came through, and a command whose effect belongs to another door is refused with that door's name.

Three ways in, one model (`docs/COMMANDS.md` 4):

- **The window**: menus, toolbars, shortcuts and the palette are *actions* - a command with its arguments, a
  title, an icon and default keys (`gz-app`'s `actions.rs`). Direct manipulation goes to a store's commands.
- **MCP**: `grizzly-mcp.exe`, six tools (`help`, `state`, `run`, `destroy`, `release`, `look`) over the editor's
  control endpoint (JSON lines on 127.0.0.1).
- **A shell**: commandlets - `Grizzly-Cmd.exe run <command> ...`, `script`, `help`, `check`, `build`, ... - the
  editor without a window and without a port, with an exit code.

Requests whose answer is a drawn frame are held until the frames they need were presented; a request past its
timeout answers `code: running` with its job, never a guess.

## 5. Files

- **Assets** (`gz-luadata`, `gz-asset`): every text asset is Lua data kept as a lossless document (`LuaDoc`);
  a typed model saves by applying the difference between what it read and what it holds, so comments, order,
  unknown keys and untouched bytes survive. `gz-asset` is the one list of kinds: versions, migrations, checks
  with positions, references. `mod.ltx` is edited the same way through `gz-ltx`'s lossless line model.
- **A text file that is no asset** (`gz-text`: a script, a config, XML, Markdown) is read and written as the bytes
  it is: its encoding (UTF-8, Windows-1251, -1250, -1252) and line endings are kept, a line nobody touched keeps its own ending,
  and a file that was not changed is never written. A script's syntax (LuaJIT's parser), an XML or JSON file that
  does not read and what the build says of code are problems with positions, in the Text tab and in `asset.check`.
- **The project** (`gz-project`): `<Name>.grizzly` is the project; nothing inside a project names a place
  outside it; this machine's state lives in the editor's home by the project's id. One watcher per project
  feeds the content browser, the caches and every open document, which reload or rebase their unsaved edits.
- **The linked game** (`gz-vfs`, `gz-game`) is read and never written: a virtual file index over the project,
  the game (`gamedata`, `modules\`, `mods\`, archives) and the editor's library, persisted between starts.
  Text is UTF-8 inside; a code page is converted explicitly where the game's files are read or written
  (`gz_base::text::CodePage`): cp1251 for scripts and configs, the page of its language for a text.
- **Every writer passes one guard** (`gz_editor::fsx::WriteGuard`): nothing under the linked game's root, judged
  as written and where the path really is, except the module's `modules\<id>` (with its stage in
  `modules\.new`), the flat `gamedata_<id>` and whatever really lies in the open project: a project is its author's
  wherever it is kept, inside the game's folder too (a link in it still carries no write into the game). The editor's library is written through a guard of its own
  (`gz_project::library_guard`): nothing under any game this editor knows, with no exception.
- **The editor's own updates** (`gz-update`, `docs/UPDATES.md`): one archive per release, a ranged delta, a
  journalled swap with rollback.
- **Feedback to the editor's author** (`gz-feedback`, `docs/REPORTS.md`): a bug report or a suggestion with an
  anonymous diagnostic package, a crash offered at the next start, sent to the report hub the game's reports go to.

## 6. The UI

- **egui**, immediate mode: a surface is a function of snapshots and its own view state that emits commands.
  The frame loop is the editor's own (`gz-app`'s `window.rs`: winit, egui-winit, egui-wgpu); frames run on
  demand, and a scene pass only when its picture can change.
- **The kit (`gz-ui`) is the only way to draw**, one widget per job; sizes are points, colours are tokens;
  `docs/UI_DESIGN.md` is the contract. Every kit widget registers itself in a per-frame tree, which is what
  `ui.list` and `ui.audit` answer from.
- **A surface never computes**: anything beyond a few microseconds is a query or a job.
- **The stall monitor** (`gz-app`'s `stalls.rs`) is the proof: every UI pass and event is timed; one over 100 ms
  is a stall, kept for `perf.stalls` with what ran. A long pass during which the heartbeat thread could not run
  either is the machine's (`starved`), not a stall. Every QA suite ends by asking.
- **The renderer** (`gz-render`) is wgpu, a forward renderer written for the editor: engine shader names map to
  a small set of WGSL materials; extraction reads a scene snapshot and hands an immutable packet to the render
  thread; `gz-render` knows no scene. Thumbnails, previews and `preview.png` are offscreen passes run as jobs.
- The window frame (caption, hit test, DPI, dropped files, the file association, the single-instance handover)
  is the one place that needs Win32 directly; it lives in `gz-win`.

## 7. Rust rules

- **`unsafe` only in `gz-win`** (the Win32 that `std` lacks), every block with a `// SAFETY:` line, a safe API
  outside; no `unsafe impl Send` / `Sync` anywhere. Every other crate is `#![forbid(unsafe_code)]` through the
  workspace lints; `check.sh` fails on `unsafe` elsewhere.
- **No `static` holding state**, no lazily initialised global, no singleton accessor. `Rc` and `RefCell` only
  in a surface's own view state on the UI thread. A mutex guards a small private structure and is never held
  across an `.await`, a frame or a call into another module.
- Fallible code returns `Result`; `unwrap` and `expect` are denied outside tests. A panic inside a command or a
  job fails that command or job, writes a crash report and leaves every store on its last good snapshot.
- **Dependencies**: pure Rust first; the C dependencies are three, all vendored behind safe APIs - LuaJIT
  (`mlua`), libvorbis (`vorbis_rs`) and Zstandard (`zstd`, the update packs). No strong copyleft is linked:
  `tools/rust/notices.py` holds the list of licenses a linked crate may have and writes
  `licenses/THIRD_PARTY_NOTICES.txt`. The editor is MIT. TLS trusts the Windows certificate store. The toolchain
  is pinned in `rust-toolchain.toml`.
- **No test writes a program file**, and **nothing a script starts may wait for ever** (`tools/rust/limited.py`).
- Every line a program prints is a `writeln!` whose failure stops the printing: a reader that leaves is not an
  error.

## 8. The workspace

`Cargo.toml` at the repository root, crates under `crates/`. A lower layer never depends on a higher one; layers
0-3 depend on neither egui nor the window's graphics. One crate below the presentation holds a graphics runtime,
`gz-lc-gpu`, and only to compute: it draws nothing and knows no window.

| Layer | Crates |
|---|---|
| 0 Base | `gz-base` (ids, revisions, paths, cp1251, `Origin`, `Problem`), `gz-task` (executors, jobs, cancel), `gz-store`, `gz-query`, `gz-log`, `gz-crash`, `gz-win`, `gz-ico` (the editor's icon as a resource) |
| 1 Formats | `gz-ltx` (the lossless line model of LTX text), `gz-luadata` (Lua data: the reader that refuses code, the lossless document), `gz-chunk` (chunk streams, LZO), `gz-corpus` (support of the corpus tests), `gz-fmt-object`, `gz-fmt-ogf`, `gz-fmt-mesh` (glTF 2.0 and OBJ read into the `.object` model: the game's handedness, hard edges, skins, clips as motions), `gz-terrain` (a terrain of the scene: its height grid, its edits, its mesh; the game's exact cut of the ground, line by line, and `overlay.cut` / `overlay.aiedit`), `gz-voxel` (the voxel terrain of a scene: its text as a model, the height maps it reads, the ground the linked game's own library makes of it), `gz-fmt-tex` (DDS, TGA, THM), `gz-pix` (pictures made on the processor: a canvas, lines, polygons, a built-in dot-matrix face, PNG), `gz-fmt-level` (collision, AI map, details), `gz-fmt-spawn` (`all.spawn`, game graph, patrols), `gz-entities` (server entity schema, packets, named properties), `gz-fmt-xr` (`shaders.xr`, `gamemtl.xr`, `lanims.xr`, `particles.xr`), `gz-fmt-xml`, `gz-fmt-sound` |
| 2 Game link | `gz-vfs`, `gz-lua` (host for the game's pure-Lua readers) |
| 3 Domain | `gz-editor` (the editor's handle, services, the command registry, `help`, `job.*`, the frame clock, the write guard), `gz-project` (the project file, machine state, the watcher, file operations, the library), `gz-asset` (the kinds, checks, references), `gz-game` (the linked game: configs, strings, modes, lookups), `gz-mod`, `gz-nq`, `gz-characters`, `gz-items` (the inventory items: what one resolves to in the game's configs, its check, the item catalog, the icon atlas the build bakes), `gz-pda`, `gz-text` (the project's text files: a file's language, its encoding and line endings as read and written back, the checks of scripts, XML and JSON as positioned problems, the index of the scripts' declarations), `gz-media` (the model, texture and sound assets: their keys, checks, index, the models the scene draws, the import, the bake the build publishes), `gz-screens`, `gz-world`, `gz-build`, `gz-release`, `gz-github`, `gz-publish`, `gz-catalog`, `gz-update`, `gz-feedback` (reports to the editor's author: the package, its sanitizer, the crashes, the upload), `gz-recovery` (the recovery snapshots of a scene: when one is taken, what is kept, what is offered back), `gz-objlib` (the library objects a scene names: the files read, measured and kept, the makers of the models no file holds, what a model is in numbers), `gz-scene` (the level scene: its model, its files, undo, selection, picking and the `scene.*` commands), `gz-scene-layers` (the painting of a scene's layers: the AI map, the detail objects, the wallmarks), `gz-scene-sense` (what a scene answers about its geometry: `scene.query`, `scene.audit`, `shot.map`), `gz-particles`, `gz-export-level`, `gz-lc-light` (the baker: samples in, colours out, the CPU's lighter and its tracer), `gz-lc-gpu` (the card's lighter, the choice of a build's lighter) and `gz-lc` (the level compiler), `gz-levelbuild` (the level's build pipeline, `level.inspect`, `build.report`, `level.play`), `gz-play` (the linked game run from the editor: Play's root, what is staged in it, the process), `gz-gamelib` (the game as the editor's library, `docs/GAME_LIBRARY.md`: everything of the linked game described as text in the editor's own data and kept current, the game's levels as scenes with passports and as what a module's scene lies over, the names a scene's check asks for, the pictures drawn on the processor - `asset.find`, `asset.card`, `asset.preview`, `asset.thumbnail`, `shot.scene`, `game.library`, `game.read`, `game.search`) |
| 4 Presentation | `gz-mcp` (the control endpoint), `gz-ui` (the kit, icons), `gz-render`, `gz-app` (the window, the shell, actions), and a crate per surface: `gz-ui-app` (Start page, Preferences, updates), `gz-ui-content`, `gz-ui-graph`, `gz-ui-level`, `gz-ui-viewport`, `gz-ui-mod`, `gz-ui-pda`, `gz-ui-previews` (the model, texture and sound previews, the Mixer), `gz-ui-library` (the libraries' tabs), `gz-ui-release`, `gz-ui-text` (the Text tab), `gz-ui-characters`, `gz-ui-items` (Items and Economy), `gz-ui-world` (World Rules), and `gz-ui-forms`, no surface itself: the pickers, the lists they offer and the fields the forms of those three are made of |
| Programs | `grizzly` (`Grizzly.exe`, a window program, and `Grizzly-Cmd.exe`, its twin for a shell), `gz-mcp-bridge` (`grizzly-mcp.exe`) |

**A subject of its own is a crate of its own.** What has state, rules and a life apart from what calls it is a crate with
a place in the table above, tests that run without the window and without the linked game, and the least dependencies it
can do with; what it needs of the rest it asks by a trait of its own or takes as a value. What only changes a subject that
has a home goes to that home. A feature spread over several crates, or a second subject grown inside one, is not finished.
`tools/rust/check_layers.py` holds the table and the directions.

An area crate is its domain plus `service.rs` and `cmd.rs` with one `register(reg)`; a surface crate has one
`install(builder)`. The scripts that check and test the workspace are `tools/rust/check.sh` and
`tools/rust/test.sh`; the QA suites run through `tools/qa/run_all.py`.

**A preview build** (`Build.ps1 -Preview -Out <folder>`, the feature `preview` of `grizzly`) is the editor for
trying a module out before the editor's release: nothing it makes reaches players. It registers no command of
`gz-release`, `gz-publish`, `gz-catalog` and `gz-ui-release` (no `mod.package`, `mod.thumbnail`, `release.*`),
installs no `gz-ui-release` surface (Publish Release, Releases, Submit to Mod Browser) and `gz-ui-mod` leaves
Package Release out (`ShellBuilder::without_releases`, read by a surface as it installs). The builds into the
game and into a folder stay. It is no package (`-Package` is refused): without an installation manifest it has
no updater. The editor's test `a_preview_build_offers_nothing_that_reaches_players` holds it.

## 9. The contract with the game

Every artifact that leaves the editor for the game, a release or the catalog, and every file of the game the
editor reads. The normative text is where the first column says; the editor is held to it by the proof in the
last one. The game knows modules and nothing of this editor.

| Artifact | Normative text | Proof |
|---|---|---|
| `mod.ltx`, all sections | game `MODDING.md`, `XMS_ARCHITECTURE.md` | lossless round trip over the corpus; `asset.check`; its reference (`gz-mod`'s `reference.rs`), whose rows also judge every value (`accepts`, `refusal`, `validate`; `target_pairing` for the target and the mode; an area's problem placed at its key through `Spot`), held to every reader of the manifest by `gz-mod`'s tests and `grizzly`'s `manifest_reference` |
| `.nqasset`, `.behasset` | `docs/nq/NQ_FORMAT.md`, game `NQ_RUNTIME.md` | the game's `run_lua.py test_examples.lua`; the catalogue parity test of the game; `test_graph_ui.py`, `test_behaviours.py` |
| `.npcasset` | game `MODDING.md`, "A module's characters" | `test_characters.py`; the game's `Run-ScreensQa.ps1 -Part Descriptions` |
| `.storyasset` | game `STORIES.md`; the game states `life` among its abilities | the unit tests of `gz-characters`' `story`, which hold every rule of the game's reader |
| `.pdaasset` | `docs/pda/PDA_FORMAT.md` | the game's `xms_pda_layout.script` executed unchanged; `test_pda.py`; the game's `test_pda_layout.lua` |
| Screens and music files | game `MODDING.md`, "Screens and music" | `test_screens.py`; the game's `Run-ScreensQa.ps1` |
| The level layers of a module: `.xspawn`, `spawn\custom_data\*.ltx`, `overlay_visuals.ltx`, `overlay.xcform`, the cut, exported `.ogf`, the AI map | game `MODDING.md` "World rules", `XMS_ARCHITECTURE.md` | golden files in `gz-export-level/tests`; `test_level_commands.py`; `test_world.py` |
| What Play builds on a new level: the collision, the game graph, the cross table, the spawn | engine formats | the game loads the level (`test_play_game.py`: a new game, the player, the level's geometry and collision); unit tests hold what the game's loader relies on |
| Play on a level the linked game has: the module in the root's `modules\<id>` (the module build's own pass), its Player Start (`op = start`, Play's copy only), the new game's modes (`[character_creation] new_game_<mode>_mode` of the root's `configs\axr_options.ltx`), `-start server(all/single/alife/new)` | game `MODDING.md` "World rules", `XMS_ARCHITECTURE.md` 7.2-7.4, `xms_game.cpp` `SyncModesFromNewGameOptions`, `xms_core.cpp` (`$fs_root$\modules`) | `test_level_commands.py` (the root's module, its start and the command line, `dry_run`); `test_play_game.py` (`--with-game`: the new game on the stock level, the installed game unchanged) |
| A compiled level (`level`, `level.geom`, `level.cform`, the lightmaps, `level.details`) | engine formats | `test_level_compile.py`: the CPU's build against its own records (`tools/qa/golden/compile`), the card's build against the CPU's structure hash, collision and `level.geomx`; the game loads it (`test_play_game.py`) |
| A module's level things (`levels\<level>\overlay.things`, text: the sound sources, particle effects, `dynamic` lights and environment modifiers of a scene over a level of the game) | game `XMS_ARCHITECTURE.md` 8.5; the game states `level-things` among its abilities | `gz-export-level`'s `things.rs` test (what the file holds and what it leaves to the piece); a module built over `l03_agroprom` and started in the game: `[level things] l03_agroprom: 16 things` in its log |
| A piece of a level (`levels\<level>\pieces\<name>`: `piece.ltx`, `piece`, `piece.geom`, `piece.geomx`, its lightmap pages) | game `XMS_ARCHITECTURE.md` 8.3; the game states `level-pieces` among its abilities | `gz-lc`'s `tests_pieces.rs` and `gz-fmt-level`'s reader (`piece_problems`); `test_play_game.py --scene l01_escape_piece` (a module's piece of a level of the game: found, attached to the sector the game finds, none refused) and `--scene mp_close_combat_cells` (a level's own cells, staged by Play as a module) |
| The installed module (`modules\<id>`, `.new\<id>`, hard links, tooling left out) | this repository's rules, game `xms_core.cpp` | `test_build_job.py`, `test_build_contents.py` |
| Flat export `gamedata_<id>` | - | `test_build_contents.py` |
| `<id>.update.ltx`, `<id>-<version>.files`, the packages | game `MOD_UPDATES.md` - **frozen** | the index read back from the finished archive and each record's range checked (`gz-release`); `test_mod_publish.py` against the mock |
| `<id>-<version>.pack`, the update pack (optional) | game `MOD_UPDATES.md` 2.6, `AUTO_UPDATE.md` "The update pack" | every record applied to its source gives the SHA-256 of the index before the pack takes its name (`gz-release`'s `update_pack`, its tests); `test_mod_publish.py` phase P against the mock; the game's `GrizzlyDelta --check-pack` reads one |
| `[card]`, `[signature]`, `author.xkey`, issue bodies, content rules | game `MOD_CATALOG.md` | both ways against the catalog's `xms_catalog.py` and `catalog.py`; `test_mod_catalog.py`; the game verifies the signature |
| `thumbnail.dds` | game `MOD_CATALOG.md` | format, size and mip chain checked; the game shows it |
| Reads of the linked game (never written): `all.spawn`, configs, string tables, `textures_descr`, UI XML, fonts, the kind catalogue, archives | the game's files as they are | `game.lookup`, `world.lookup` in `test_world.py`, `test_characters.py` |
| A level's voxel terrain (`level.voxels`; `level.ai` of version 13 with a node for every cell of the ground) | game `VOXEL_TERRAIN.md`; the game states `voxel-terrain` among its abilities | the file is written by the game's own `xrVoxel.dll`, so there is one writer and one reader; `gz-voxel`'s and `gz-levelbuild`'s `voxels.rs` tests over the linked game; `test_voxels.py` (a terrain from a height map, sculpted, built, and played with `--with-game`) |
| Play | the game's `CONTENT_BUNDLES.md`: started on another fs config (`-fsltx`) the game writes nothing into its installation, and says so in the version resource of the engine (and of its libraries, before 1.7.0) | `test_play_game.py` lists the installed game before and after and wants it equal |

Two consequences worth stating: a signature differs in bytes for the same input (ECDSA picks a nonce) - the
contract is verification; and a package's compressed bytes are whatever the writer made - the index states what
is on disk, read back from the finished archive.

**A level build writes into the open project** (`gamedata\levels\<level>`, `gamedata\spawns`, the build's state
beside them) and never into the game; a level folder is wiped only when its real path lies below the project's
levels folder and is no link. It is one job of steps that checks first what a later step would refuse, ends at
the first error (a warning never ends it) and stops within about a second in any phase; on a level the linked
game has, the compile steps are not needed for the module, and Play builds the module instead of the level. A level's
picture can also come in pieces the game loads beside the level (the game's `XMS_ARCHITECTURE.md` 8.3): on a
level the linked game has, the build's `piece` step compiles the static objects the module places, lit beside the
rest of the scene as occluders, into the module's `levels\<level>\pieces\main` (its scratch under `temp`), their
collision into `overlay.xcform`; a level of the module's own with Streaming Cells (`build.cell_size`) keeps its
sectors, portals, lights and its visuals larger than a cell, and every cell's visuals become a piece of their own in
`levels\<level>\pieces\cell_<x>_<z>`. `level.inspect part=pieces` reads them. A piece is the picture alone:
collision, the AI map, the graph and the spawn are the level's or the overlays they were, so a piece changes no
save and no other module's delta. Play of a level built in cells stages them as a module of its own in the root
(`modules\grizzly_play_level`, every mode): the game reads pieces from modules.

**The voxel terrain is the game's code in the editor's process.** What matter an edit of the text makes is worked out by
`xrVoxel.dll` of the linked game and by nothing else (`gz-voxel`; the calls are `gz-win`'s `voxel.rs`, the C interface is
the game's `VOXEL_TERRAIN.md`): the editor's ground is the game's to the bit, and there is no second implementation to
drift. The library is asked for its interface version before anything else, throws nothing over the boundary and frees
what it made. Without a game that has it the scene opens, keeps the terrain's text and saves it, and one sentence says why
there is no ground; a build refuses. The text is the truth and the ground is derived: the library of the scene holds it
(`Library::ground`), made on the pools, kept per place in the list of edits so that a change of the last edit remakes that
edit alone, and an undo finds the one before. The build's `voxels` step writes `level.voxels` and `build.ground`, the same
ground as triangles for the light: fine near the static objects, coarse far from them. It is no part of `build.prj`: a
stroke far from every static object makes neither the geometry nor the light stale - the light's fingerprint holds the
edits near the objects alone -, while the light of the grass and the AI map follow every change. `level.ai` then has a node
for every cell of the ground, spares without links where nobody can stand, so the running game can move and link them and
the ids the saves keep never change; the cross table gives a spare the game vertex of its neighbours.

**The AI map's covers are measured** (`gz-levelbuild`'s `covers.rs`, in the `ai_map` step). For each of its four sides
a node of `level.ai` says how far it is open to those who stand around it, at 1.5 m and at 0.6 m over the ground: the
share of the nodes within a walk of 30 m that see it, by rays of the light's own ray model along everything solid - every
static object that collides, the terrains, the voxel terrain at its finest -, smoothed with the linked neighbours. A side
nobody can walk on counts as cover, and a node without links is open: the game measures it when digging links it. Far
nodes stand for those around them, which leaves less than a tenth of the rays. The covers are counts of rays, so any
number of threads gives the same bytes; the nodes - ids, places, links - are the map's and are never changed by them.

**One baker lights everything** (`gz-lc-light`'s `bake.rs`). A phase that needs light - lightmaps, static models,
terrain, vertices, details - makes samples (a point, a normal, flags) and takes colours back; who lights them is
the build's `Lighter`: the CPU's, which is the reference, or the card's (`gz-lc-gpu`), which is held to the
reference on a sample of every scene and replaced by it on any failure. `light=auto|gpu|cpu` picks.
Before the charts are packed, the light of two charts that meet inside one smooth surface is drawn together along their
common edges (`seams.rs`): the sky's and the lamps' values of the texels the game reads there, never the sun's mask, a
chart's size or its markers - after either lighter, in one fixed order.
**Structure is never the light's**: visuals are merged before the light, and `structure` - a hash over the
visuals with their vertices and faces, the hierarchy, the sectors, the portals, the collision and the cells -
is the same for one scene on any machine, lighter and number of threads. The light's own are the lightmaps and
the vertex colours: the pixels, and because a chart the light left flat is shrunk before the pages are packed,
the pages, the charts' places, the lightmap coordinates and the page names with them; one lighter gives the same
bytes of those too (`light=cpu` on every machine). `level.ai`, the game graph and the spawn are made before the
compiler, so a rebuilt level is the level the saves and the other modules know. The compiler's files take their
places in a swap that a crash or a failure rolls back: what was moved aside goes back before anything of the
stage is removed.

## 10. Proof

Three entry points, each bounded: `bash tools/rust/check.sh` (clippy, fmt, `unsafe` only in `gz-win`, the
commands' cards through the commandlet, the text encodings, no test writing a program file, the icon and the
kind of the release programs, the notices), `bash tools/rust/test.sh` (only the test binaries that changed since
they were green; `--all` for everything), `python tools/qa/run_all.py` (the QA suites side by side, each on a
copy of a project, in a home and on a port of its own; `--with-game` adds the one that starts the real game).
`GRIZZLY_QA_EXE` points them at another build. Nothing that already passed is run again to check something
new: one crate, one suite or one phase while fixing, the three once at the end.
