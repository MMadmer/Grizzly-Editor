# Grizzly Editor — project rules

Grizzly Editor is the level and mod editor for Dead Air Refined
(game engine: `D:\Games\Dead Air\DeadAir-x64`, its rules live in
`PROJECT_RULES.md` there). Mods built with this editor target Dead Air
Refined STRICTLY and are not required to work on the original Dead Air.

## Compatibility

- **The editor is released: 0.7.0 is the first public version** (GitHub `MMadmer/Grizzly-Editor`, with Dead
  Air: Refined 1.6.6). From it on, what a module ships is a frozen contract: a module built by any released
  editor keeps working on every later game, and the game guarantees it (its PROJECT_RULES.md, the XMS
  contract). A change of a shipped format is a new version with its step on both sides, an addition of an
  optional key, section or record, or nothing: never a silent break, never a format removed. The editor's own
  architecture stays the editor's to change.
- **What an author writes is versioned from 0.7**: a quest, a behaviour graph, a
  character, a PDA interface, a scene, a group and the project file carry a header key with the format version, a
  newer editor reads every older version (a chain of small migration steps in the kind's crate) and refuses a newer
  one by name (`docs/ASSETS.md` section 2). A change of such a format is a new version with its step, never a
  silent break.
- **The game's obligations stay untouchable:** Dead Air Refined must keep
  supporting old mods (XDB, loose `gamedata`, JSGME, content addons) and
  savegames. An XMS protocol rebuild is a paired change (editor + engine)
  across both repositories, but on the game side it must not disturb the old
  modding path or the save contract (`.scop`/`.scoc`/`.scov` — see the game's
  `docs/dead-air/SAVE_COMPATIBILITY.md`).
- **A module's content lives in the extension save** (the game's `SAVE_COMPATIBILITY.md`, `SAVE_SCRIPTS.md`): the
  objects of a module's sections, spawn layer and levels, what a script declared its own and a module's own data
  (`xms.storage`, the quest runtime's state) are written into `.scov`; the world save keeps an inert placeholder
  under each id, so the original game still loads it. A module that is disabled or removed is kept as it was and
  comes back with it. The editor builds nothing for this - but what it makes must stay tellable: a module's
  things are made by its own sections, and a quest names its tasks `nq.<module>.*`.
- **Every release of the editor freezes its reference module** into the game's archive of old
  modules (`python tools/qa/freeze_reference_module.py --archive <game>/tools/qa/module/old`: one asset of every
  kind, built by that release; an entry that is there is never replaced), and the game's
  `tools/qa/module/Run-OldModulesQa.ps1` loads every frozen module into a new game. Every format a module ships
  carries its version (the Lua data's header key, `[things] version` of `overlay.things`, `piece.ltx`'s
  `version`, the binary overlays' own): the game reads every version up to its own and refuses a newer one by
  name.
- **Nothing leaves this computer without the author's word**: no push, no release of the editor, no module
  release, no catalog submission. The editor's version is the workspace's (`Cargo.toml`; `ping` and the
  About note say it). A release of the editor is the game's release rules (the game's PROJECT_RULES.md
  section 11: a clean HEAD, a clean build, the packages verified, the text checked against them) with the
  editor's own assets and text (`docs/UPDATES.md` section 1): the portable archive, its symbols and Setup.

## The contracts

A change of plan is a change of its document first.

| Document | Holds |
|---|---|
| `docs/ARCHITECTURE.md` | the architecture: threads, state, commands, files, the UI, the workspace's layers, the contract with the game, what proves a change |
| `docs/COMMANDS.md` | the command model: a command's card, parameter names, answers, the three ways in |
| `docs/ASSETS.md` | the files an author makes: the one syntax, versions, how the editor writes and follows them, the project |
| `docs/UPDATES.md` | the editor updating itself |
| `docs/UI_DESIGN.md` | every surface, size, colour, action and UI answer |
| `docs/NQ_ARCHITECTURE.md`, `docs/nq/NQ_FORMAT.md` | quests and behaviour graphs |
| `docs/pda/PDA_FORMAT.md`, `docs/assets/*.md` | PDA interfaces; characters, the scene, the project file, models, textures, sounds |
| `docs/LEVEL_DESIGN.md` | how a place in a level is built by editing text: what to ask, what to write, how to check it |
| `docs/GAME_LIBRARY.md` | the game as the editor's library: what is described, how it is kept current, a scene over a level, pictures without a window |
| `docs/STATE.md` | what is proven and how, what is not, and the decisions the contracts do not state |
| `tools/mcp/AI_SETUP.md`, `docs/MOD_QUICKSTART.md` | the editor for an agent; a mod from nothing |

## How the editor is built

- **The editor is Rust**: one Cargo workspace (`Cargo.toml`, the crates under `crates/`, the toolchain pinned in
  `rust-toolchain.toml`). The repository holds no C or C++ of its own.
- **Layers** (`docs/ARCHITECTURE.md` section 8): base, formats, the game link, the domain, the presentation. The
  domain crates know no window: everything except the picture runs without one - a commandlet, `Grizzly-Cmd.exe
  serve`, `-headless`. An area crate is its domain plus `service.rs` and `cmd.rs` with one `register(reg)`; a
  surface crate has one `install(builder)`.
- **State changes through a store's commands only** (`gz-store`: one writer per store, an immutable snapshot
  published). No `static` holding state, no singleton: stores, pools and services are handles passed down from the
  editor; `Rc` / `RefCell` only in a surface's own view state.
- **The UI thread never waits** on a file, the network, a lock a job may hold, a GPU readback or a pipeline compile,
  and it makes no thread: a thread of its own is started with `Executors::thread`, where a pool thread makes it
  (a virus scanner holds the system call for seconds on a program it has not seen).
  It is measured, not promised: the window times every UI pass and event, one over 100 ms is a stall
  (`gz-app`'s `stalls.rs`, `perf.stalls`), and every QA suite ends on an empty list. A long pass during which no
  thread of the editor got a processor (the heartbeat thread was late too) is kept apart as `starved` and is no
  stall. A stall's record says how much of it the UI thread spent on the processor (little: it waited), and with
  `GRIZZLY_DEBUG_STALLS=1` the functions it stood in - read that before guessing what a stall was. Work that
  takes time is a job (`gz-task`) with a stage the author can read and a Stop; a job belongs to the
  editor or to the project that was open when it started, and closing the project stops it. A command that only
  reads the editor's state (`job.*`, `ui.tasks`, `state`) never waits for the UI thread or a frame.
- **A thread that submits to the GPU passes the window's gate** (`gz_app::gpu_gate`, a `gz_task::Gate`): the window
  closes it while it configures a surface, because the graphics runtime refuses a configuration that another
  thread's submission crosses. A renderer is made with that gate; a render thread never waits for the GPU. The
  runtime also puts everything a queue is asked behind one lock that the window's frame takes: a pool thread
  that uploads to the GPU does it under `gz_win::drawing_priority()`, so the other pools cannot take the
  processor from the thread the UI thread is waiting for. **A mesh is one buffer of 32 MB at most**
  (`gz-render`'s `assets.rs`, `PAGE_BYTES`): a larger one - a level of the game as one model is over a
  gigabyte - is cut into pages with vertices of their own (`paging.rs`) and drawn piece by piece, because a
  device refuses a buffer past its limit and a frame waits for as long as one is filled.
- **Frames are drawn on demand, and a scene pass only when its picture can change** (`gz-ui-viewport`'s
  `service.rs`, `due`): the scene, the library, the view as a pass reads it, assets, an animation, a spawn. A job's
  progress redraws the chip, the Task Center's card and the spinner at their own rates and builds no scene pass, so a
  long job has the machine; what a command answers never waits for a frame to compute it (a tab's `dirty()` answers
  for a document not drawn yet). No pool is made smaller or slower for smoothness; the process opts out of Windows'
  power throttling (`gz_win::keep_full_speed`). `perf.frames` tells UI frames from scene passes, with their causes.
- **A check of a thousand files holds what a check of ten holds.** Whatever many callers ask at once is computed by
  ONE of them: the computation is the closure given to `Query::fresh` (a value worked out beside it and handed in
  is worked out once per caller), the game is mounted by one asker while the rest wait as tasks
  (`GameLink::snapshot`), and a file of the game a check needs is read once per name. `asset.check` runs as many
  files at a time as the machine has processors: a job that waits inside a pool runs other queued jobs on its own
  stack, so every file queued at once is every file in memory at once - a check of 759 items held the icon sheet
  759 times and took 50 GB.
- **`unsafe` only in `gz-win`** (the Win32 that `std` lacks), every block with a `// SAFETY:` line, and no
  `unsafe impl Send` / `Sync` anywhere. Every other crate is `#![forbid(unsafe_code)]` through the workspace lints.
- **Three entry points prove a change**: `bash tools/rust/check.sh` (clippy, fmt, `unsafe` only in `gz-win`, one
  file dialog function, the build answering `help` from a shell, every command with a card and none registered
  without its type, the text encodings, no test writing a program file, the icon and the console twin of the
  release binaries, the notices, no word of another program - `check_words.py`), `bash tools/rust/test.sh` (only the test
  binaries that changed since they were green - what cargo built as a test, never a program of the editor;
  `--all` for everything and the whole corpus), `python
  tools/qa/run_all.py` (the QA suites side by side; `--with-game` adds the one that starts the real game).
  `GRIZZLY_QA_EXE` points the suites and `check.sh` at another binary (`Bin\x64\Release\Grizzly.exe`, the release
  build). Nothing that already passed is run again to check something new: one crate, one suite or one phase
  (`--only`) while fixing, the three once at the end.
- **Every cargo command goes through `bash tools/rust/cg.sh <cargo args>`** (or `Build.ps1`, which uses the same
  settings): the target folder `Intermediate\cargo`, the log under `Intermediate`.
- **The build's scratch never grows without end.** Cargo removes nothing it stopped needing: every change of a
  crate's features, flags or dependencies writes a new copy beside the old one, and the debug folder once filled
  the author's disk with 400 GB. `tools/rust/sweep.py` runs after every cargo run of `cg.sh`, `test.sh` and
  `Build.ps1`: of one target's copies it keeps the newest, and a profile folder over `GRIZZLY_TARGET_CAP_GB` (60)
  is cut to that. Nothing else of a task's - logs, patches, copies, backups - is left in `Intermediate`, the temp
  folder or the game's folder when the task ends: a backup nobody asked for is not made at all.
- **Nothing a script starts may wait for ever**: a program runs under `python tools/rust/limited.py <seconds>
  <program> ...`, which ends it with everything it started when the time is up (exit code 124). A run that takes
  minutes is watched: something says every two minutes how far it is.
- **A QA script opens only a copy of a project** under the system temp folder (`qa.copy_project`;
  `guard_project` stops it before an editor starts otherwise, and a suite whose work folder is not under the temp
  folder does not start). `tools/qa/qa.py` is the one client every suite uses. A path under the author's projects
  is only ever a source to copy from. Every editor a suite starts runs on a port (28917 and up) and a home
  (`-home`) of its own, never the author's 28016 or settings, and is closed over its endpoint (`app.quit`), never
  killed.
- **Nothing a suite starts reaches a real service or the author's key.** Importing `qa.py` sets
  `GRIZZLY_QA_GITHUB`, the environment's `-qa_github`, for the whole process tree: every editor, commandlet and
  twin a suite starts is a QA run, however its command line was written. In a QA run the editor speaks to this
  computer alone - an address its environment does not name, or names elsewhere, is the dead `127.0.0.1:9`,
  never the real service -, reads no token but `GRIZZLY_GITHUB_TOKEN` and the QA credential, and keeps its
  author keys inside its own home unless `GRIZZLY_CATALOG_HOME` names a folder. `ping` answers `qa: true`
  there, and the client closes an editor that does not say so and stops the suite.
- **The level compiler is part of the editor** (`gz-lc`, `gz-lc-light`): the light steps of `level.build` run it in
  the editor's process on every core, Play builds with it, and `Grizzly-Cmd.exe run level.compile folder=<level
  folder>` is the same code without a window or a project. No program is started to compile a level.
- **Light is baked by one baker, on the graphics card or on the processor** (`gz-lc-light`'s `bake.rs`: samples
  in, colours out - `Lighter`, `LitScene`). The processor's lighter is the reference; the card's (`gz-lc-gpu`: a
  compute shader over a tree of its own, on a device of its own, no `unsafe`) answers a sample of every scene the
  way the reference does or gives way to it, as it does on any failure. `light=auto|gpu|cpu` on `level.build`,
  `level.compile` and `level.play` picks; left out it is `auto`. Every phase that lights - lightmaps, static
  models, terrain, vertices, details - goes through it: a new one makes samples and never traces by itself. The
  one light outside it is the sky at the vertices that the tessellation phase computes, on the processor in every
  build: seconds, and not worth a scene of its own on the card. **Every kind of light is baked**: a point
  light, a directional one, and a spot light as a point light inside its cone (`LT_SPOT`, `spot_share`: full
  on the axis, nothing at the cone's edge) - the same rule on the processor (`point.rs`) and in the card's
  shader (`light.wgsl`), held together by the card's self-check and the tests that light one scene both ways.
- **Light never decides structure.** Visuals are merged before the light, and for one scene the visuals with
  their order, vertices and faces, the sectors, the portals and the collision are the same on any machine, with
  any lighter and any number of threads: `structure` in the compile's answer is that promise as a hash, and
  `test_level_compile.py` holds the card's build to the processor's by it, by the collision and by `level.geomx`.
  What is the light's is the lightmaps and the vertex colours: the pixels, and with them - a chart that came out
  flat is shrunk before the pages are packed - the pages, the charts' places on them, the lightmap coordinates
  and the page names in `level`. One lighter gives all of that the same too: `light=cpu` is the same bytes on
  every machine. `level.ai` (saves keep its vertex ids), the game graph and the spawn are made before the
  compiler and never see a light: a rebuilt level stays the level other modules lay their deltas over. A
  speed-up of a phase keeps its bytes, or it is no speed-up.
- **A check is short, and the long ones run once.** While working: one crate, one suite, one phase, one start of
  the game of a minute or two. A sweep that takes much longer (every item held in the hands, the whole corpus)
  is redesigned until it is short - played guarded in one frame instead of waited for - or runs once, at the
  very end of the work.
- **A measurement runs alone**: `python tools/qa/bench_level.py` (a build through the editor on a copy, per step
  and phase) and `lc_bench` (`gz-lc-gpu`'s example: the compiler over a `build.prj`, by lighter, with `compare=1`
  against the reference) go through `tools/rust/alone.py`, one at a time - a number taken beside another build is
  noise.
- **The game states what Play needs** by the engine and, before 1.7.0, the libraries that implement it (`EngineAbilities` in their
  version resources, read by `gz-game`): started on another fs config (`-fsltx`) it writes nothing into its
  installation - the game's `docs/dead-air/CONTENT_BUNDLES.md`. What crosses to the game otherwise is files, held
  to the proofs of `docs/ARCHITECTURE.md` section 9.

## Commands (`docs/COMMANDS.md`)

- **Everything with a name on it is a command**, and there is one model with three ways in - the window's actions,
  MCP, a shell's commandlets - so nothing can be done one way and not another. A new feature ships as a command and
  an action that runs it; direct manipulation (a gizmo, a field) goes to a store's commands.
- **A command is a card and a typed struct** (`gz_editor::Spec`, `Registry::cmd` / `cmd_sync`): the name
  `area.verb`, a one-line summary, the effect (`read`, `view`, `write`, `destroy`, `publish`), an example; the
  parameters a `Deserialize + JsonSchema` struct with `deny_unknown_fields` and a doc comment on every field. The
  registry reads the request, not the command: an unknown parameter is refused with the nearest real name. `help`
  is made from the cards, and `grizzly`'s test `every_card_is_worth_reading` fails a command, an area or a
  parameter without its words. One concept has one parameter name everywhere (COMMANDS.md section 2).
- **A command never asks a question.** It did what it was asked or says why not, with a `code` to branch on:
  `unsaved` wants `save` or `discard`, `busy` names the job, `gate` the door. The window's action asks a person
  (Save / Don't Save / Cancel) and sends the command again with the answer.
- **A tab's save knows who asked** (`gz-app`'s `save_tab`, `ShellRequests::by_caller`). For a person the tab may
  ask - where a scene without a file goes (Save As), whether an import may replace textures. For a command
  (`doc.save`, `ui.tab action=close save=true`, `app.quit save=true`) it asks nothing: what would need an answer
  is refused in a sentence naming the command to use (`scene.save path=`; `library.import overwrite=true`, code
  `exists`), a write that fails off the UI thread is the command's answer (`Document::save_failed`), never a
  dialog, and a tab that writes on the pools stays dirty until its file is written. Every command that saves
  tabs waits for the saves (`save_tabs`) before it goes on: no tab, project or editor closes over a write
  under way. `app.switch_project` is the project's close with the caller's own answer: `project.close`
  saves the scene and every tab, refuses with `unsaved` naming them, or drops them (`discard`, the destroy
  door).
- **The effect decides the door.** Over MCP the bridge `grizzly-mcp.exe` has six tools: `grizzly_help`,
  `grizzly_state`, `grizzly_run` (read, view, write; `batch` runs several), `grizzly_destroy` (loses data for good:
  `destructiveHint`, so a client asks its user on exactly those calls), `grizzly_release` (reaches players),
  `grizzly_look` (a picture). A parameter that turns a call into a losing one (`discard`, `overwrite`), or the
  value of one that does (`action=discard`), is named in the card (`destroys_with`). Unsaved work and another
  file's contents are lost only through the destroy door; every other path refuses with `unsaved` or `exists`.
- **Long work is a job the command waits for**; `wait=false` answers the job at once, `job.list` / `get` / `wait` /
  `stop` work on any job, and a request that outlasts the transport answers `code: running` with the job. No command
  answers "pending, ask again".
- **Assets are not edited through commands.** They are text files (below); a caller edits them with its own file
  tools and checks them with `asset.check`. A command exists for what a file cannot do: the editor's UI, the 3D
  scene's tools, builds, releases.
- **A commandlet is the editor without a window**: `Grizzly-Cmd.exe run <command> name=value ...`, `script <file>`,
  `help [about]`, and the short words `check [path]`, `reference <kind>`, `build`, `package`, `update`. It opens the
  project (`-project`, else the current folder), runs, waits for the jobs it started, prints, and ends with 0, 1 (a
  command failed, or the run ended with unsaved work - nothing saves by itself, and a run that loses work says
  which on stderr) or 2 (the run could not start). It listens on no port and writes its own log.
- **The socket** is 127.0.0.1:28016 (`-mcp_port`), one JSON object a line: `{"cmd": ..., parameters beside it or in
  "args", "gate": ...}`, or `{"batch": [...]}`.
- **Answers give UI lengths in pt and take pt**; a picture is px and says its `scale`.

## Assets and projects (`docs/ASSETS.md`)

- **Everything an author makes is a text file an agent creates and edits directly**, with no editor and no MCP:
  one syntax (Lua data, `return { ... }` of literals; code is refused by the editor and the game alike), a header
  key that names the kind and its version, missing keys fine, unknown keys kept where they are, names instead of
  positions, nothing derived stored, one thing per block. `mod.ltx` stays LTX: it is the game's manifest.
- **The editor writes nothing it did not change.** A file is a lossless document (`gz_luadata::LuaDoc`: every
  comment, blank line, quoting and key order); a save applies the difference between the model as read and as it is
  now (`apply_diff`), so a moved object is one line of one file and a file the editor did not change is never
  rewritten. A new surface that saves an asset saves this way - never by printing the model.
- **One watcher per project** (`gz_project::ProjectWatch`): open documents, the content browser, the validators and
  every cache hear of a change from it. Nothing polls the disk and nothing is refreshed by hand. A file changed
  outside is re-read at once; a tab with unsaved edits rebases them onto the new text and only a value both sides
  changed is shown, with Take Theirs.
- **Problems are positioned**: file, line, column, code, a sentence, and the fix where it is mechanical. The same
  list is a tab's Problems, `asset.check` and `Grizzly-Cmd.exe check` (exit code 1 on an error).
- **`gz-asset` is the one list of kinds** (extension, header key, version, migrations, validator, reference,
  template, icon). The content browser, `asset.*`, the watcher and the build read it; a new kind is one entry
  there. `asset.reference <kind>` prints the format with what only the linked game knows; `kind=manifest` prints
  `mod.ltx`'s (`gz-mod`'s `reference.rs`, a page of its own outside the kind table, held to the manifest's
  readers by tests: a key the editor reads has its words there).
- **A project is `<Name>.grizzly`** at the root of its folder (`docs/assets/PROJECT.md`): an `id`, the scene that
  opens with it, what its scenes take from outside it. **Nothing in a project names a place outside it** - no
  absolute path, no machine name: the folder is moved, renamed, copied to another computer or cloned and opens the
  same, from the file (the extension is registered for the user), `Grizzly.exe <path>` or the Start page. What is
  this machine's lives in the editor's home by the project's id (`<home>\projects\<id>.ltx`, `<id>.tabs.ltx`,
  `<home>\machine.ltx`): the game, the export target, recent scenes, the open tabs. Losing it loses conveniences.
- **The game link is the editor's**: one default game, found by itself (the ones this home knew, the installer's
  entry, an engine beside the editor). A project opens against it without a question and may name its own, which is
  this machine's state. The Link Game card shows only when no valid game is known.
- **A project stands alone**: what the author places from the editor's library is copied into the project as it is
  placed; a base scene imported whole lists what it takes in the project file's `library`, and `project.collect`
  copies it all in. `AGENTS.md` at the root (written once) tells an agent what the project holds, the three
  commands it needs (`reference manifest` among the kinds) and that a module states its target first.
- **One editor per home**: a second start on a project hands the request to the running editor (`editor.lock`) and
  exits. Unsaved work in the way is asked about where a person answers; an editor nobody answers (`-nodlg`, no
  window) refuses the hand-over with `unsaved`, like any other open.
- **The scene** is `<name>.scene` and a folder of Lua data files, one per kind family, with the painted layers as
  binary sidecars (`docs/assets/SCENE.md`, generated from the tables the reader, the writer and the Details rows
  share - a test fails on a hand edit). A spawn point's properties are named, never a positional packet; what the
  editor cannot name is kept under `raw` and written back. The X-Ray SDK scene (`.level`) is read and never written.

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
  `dead_air_x64_sound_mix.ltx` (one neither the game nor its table has is a warning, `M123` and `M120`: a module
  may add its own), and a form of a key the game takes (`bump = true`, `detail = false`) the editor takes too.
- **A sound event is a description alone** (`*.sndevent`, `sndevent = 1`; `gz-media`'s `event.rs`, `docs/assets/SOUND_EVENT.md`):
  layers (loops whose loudness and pitch follow a value the thing says) and moments, each naming a sound. It has no
  source and nothing of it is baked: the build ships its text as `sounds\<name>.sndevent`, and the Text tab opens
  it. What the game would leave out of it is an error (`M122`), a sound nobody has a warning (`M121`).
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

## Mod philosophy

- **The editor describes what has to happen, the game does it.** An asset or a manifest key is the description; what it means lives in the game. When a build would have
  to generate a game file for something, teach the game to read the description instead.
- **Media are described, not hidden in binaries.** What a module's texture, sound or model IS - its bump and
  detail, its distances, its surfaces and physics - is the asset's text, shipped and read by the game; only pixels,
  samples and geometry are baked, into containers the game reads for good. So a module built today keeps working
  on a later game, and a later game can read the same description better.
- **The game knows modules and nothing else.** No code, script, config or document of the game names the editor: it is a program of its own, and a module may come from anywhere.
- **One thing, one place - and the formats hold it** (`docs/ASSETS.md`, rule 9). A file says what ITS thing is
  and nothing of another thing; a relation is written once, in the file of the side that owns it, and the other
  side shows it as a fact with the file to open. So before a key or a surface is added the question is "whose
  is it to say?", never "where is it convenient to type?": who sells an item is the trader's, who carries it
  the loot table's, what makes it a recipe's - an item with `sold`, `loot`, `craft` or `lists` is refused by
  the reader (`I432`), by the build, and never read by the game. No kind gets a key that writes a line of
  "some other config": that is a patch (`.ltxp`), in the open. An author cannot get it wrong by accident,
  because the wrong place does not exist.
- A mod is a self-contained project in ITS OWN folder. Installed into the
  game it lives as a separate folder (mods/<name>); the game pulls its data
  from there itself. Nothing is copied or merged into `gamedata` or the game
  root, no clobbering of other people's files on name collisions.
- The folder layout inside a mod is arbitrary; the mod manifest and asset
  links/redirects tie it together (reference points: UE's asset registry and
  redirectors).
- Level deltas (`.xspawn`, `.xcform`, aimap, overlay_visuals, `game.graph`
  fragments) must work independently of other mods as far as possible.

## Build and verification

- Build: `pwsh -NoProfile -File .\Build.ps1` (pwsh 7 strictly — in PowerShell 5.1 a tool's stderr kills the script):
  the editor in release - `Grizzly.exe` (the level compilers are crates of it), `Grizzly-Cmd.exe` (the editor for a
  command line), `grizzly-mcp.exe`, their PDBs, which
  the crash reports read, and the third-party notices of `licenses\` - into `Bin\x64\Release`, touching nothing else
  there; it says what it built and how long it took. A program of that folder that is running while it is
  replaced - an agent's bridge, an editor left open - is put aside as `<name>.old-<n>` and keeps running: the copy
  goes with a later build, and the build says which programs to start again. `-Debug`, `-Out <folder>`, `-Package`
  (the release archive the updater installs from, below), `-Preview -Out <folder>` (a preview build: nothing that
  reaches players, no updater - `docs/ARCHITECTURE.md` section 8). One build, cargo alone; Visual Studio's
  C++ workload is needed only for the C compiler of the vendored LuaJIT, libvorbis and Zstandard and the Windows SDK
  libraries.
  The everyday build is `bash tools/rust/cg.sh build -p grizzly -p gz-mcp-bridge` (`Intermediate\cargo\debug`).
- The release profile (`Cargo.toml`): thin LTO, 16 codegen units, the line tables in the PDB beside the executable.
  The executable links ONE C runtime, the DLL one (`crates/grizzly/build.rs`): the vendored LuaJIT is compiled for the
  static one, and with both the release link fails.
- Every executable carries the editor's one icon, `assets/grizzly-editor-icon.ico`: their `build.rs` compiles it into a
  resource at build time (`gz-ico`, no tool and no generated file in the tree), and the window and the caption logo
  draw the same file. `tools/rust/check_icon.py` proves it on the built binaries (a step of `check.sh`), with what
  kind of program each is.
- **`Grizzly.exe` is a window program.** **A run with a window joins no console**, with
  `-log_echo` or without (its echo goes to the streams it was given): no console can end it past the unsaved-work
  question. **A run without a window** (a commandlet, `serve`, `-headless`; `cli.rs`
  `windowless`) lives in its launcher's console the way a console program does: it keeps the streams it was given
  (a pipe, a file) and takes that console for a missing one (`gz_win::attach_parent_console`), and the console's
  end - Ctrl+C, Ctrl+Break, the console closed - closes a headless editor the way a quit does
  (`gz_win::on_console_end`). **A reader that leaves is not an error**: every line a program prints is a
  `writeln!` whose failure stops the printing (`say`, the log's echo), never `println!`, which panics on a closed
  pipe.
- **`Grizzly-Cmd.exe`** is the editor for a shell: a shell does not wait for a window program and PowerShell's `>`
  takes nothing from one. The console twin runs `Grizzly.exe` beside it with the same arguments and its own
  streams, waits and ends with the editor's exit code. A windowless run never outlives it
  (`gz_win::end_with_this_process`); a run with a window does, and starts minimised when the twin was
  (`-minimized`, which the editor takes like a launcher's request). `check.sh` and `test_cli.py` hold
  all of it. A commandlet writes a log of its own (`grizzly_cmd_<user>.log`): it never takes the log of an editor
  open on the same home.
- **No test writes a program file** (`.exe`, `.dll`, `.com`, `.scr`, `.bat`, `.cmd`, `.ps1`, `.msi`, or bytes that
  start with `MZ`): the author's antivirus reads a fresh unsigned test binary that drops one as malware. A test that
  needs such a name passes a harmless one to the code under test; a literal that never reaches the disk carries
  `// program-files: in memory`. `tools/rust/check_test_files.py` holds it in the sources (a step of `check.sh`),
  and `tools/rust/test.sh` at run time: the test binaries get a temp folder of their own, and a file made there with a
  program's name or an `MZ` head fails the run (`tools/rust/watch_programs.py`).
- The editor is MIT (`LICENSE`; `Build.ps1` puts it beside the programs as `LICENSE.txt`). No strong copyleft (GPL,
  LGPL) is linked: `tools/rust/notices.py` holds the list of licenses a linked crate may have (MPL-2.0, copyleft
  per file, is on it) and fails on any other, so a new dependency keeps it so.
- `licenses\THIRD_PARTY_NOTICES.txt` is made by `python tools/rust/notices.py` from what the three programs link; a
  dependency added or removed means running it again (`check.sh` says so).
- Test run: `Grizzly.exe -project "<folder or project file>" -nodlg` (`-nodlg` = no modals: the logged answers - No
  for a question, OK for a note - to the window's own actions; a command's caller is answered the same on any
  editor and is refused with `unsaved` there too; a crash = symbolised stack + dump + exit code 3). `-headless` runs it without a
  window, `-home <folder>` keeps its project list, settings and logs there (or `GRIZZLY_HOME`), `-mcp_port <n>`
  listens elsewhere, `-minimized` starts the window minimised, `-uiscale <f>` fixes the UI scale, `-lang en|ru`
  holds the window's language for the run (the QA client starts every editor with `-lang en`), `-theme <id>`
  shows the run in a theme and saves nothing, `-kitsheet` and `-iconsheet` show the kit's widgets and icons and
  nothing else.
- **A picture is ONE call and always current**: `gz-app`'s `shots.rs` HOLDS a `shot.window` / `shot.viewport`
  request until the frames it asked for were presented, then answers. It has to: the editor redraws on demand, so an
  answer given at once showed the frame from BEFORE the caller's last commands - and because no UI pass ran, a
  scroll or a selection asked for by a command was not even applied. `ui.list`, `ui.audit` and `ui.frame` read
  frames too and are held the same way, and a view command (`graph.view`, `pda.preview`, `preview.model`, ...)
  answers from the frames that show what it changed. Only the ACTIVE tab is drawn, so a picture shows that tab:
  anything that must be looked at from outside needs a command into view (`ui.tab` / `ui.panel` / `ui.drawer` /
  `ui.dialog` / `ui.popup` / `ui.scroll`, an area's `*.view` - whose `show=` puts a pick list of its surface up; `ui.contract`'s
  `view_popups` names every one).
- **A modal lives in the editor's own window.** A kit dialog (`gz-ui`'s `dialog.rs`) is drawn in the main window,
  centred, kept inside its work area and never taller than it (a taller one scrolls). Panels get windows of their own
  only with Preferences > General > Allow Panels Outside the Window (`[ui] floating_panels`, read at start);
  `outside` is empty without it. `shot.window` answers `active_tab`, `busy`, `scale`, `modal` (the dialog on top:
  `title`, `id` - a kit dialog's `dlg.<name>` -, its rect) and `outside` (the windows the picture does not hold).
- **A minimized editor is pictured the way it looks restored.** Frames run straight from the event loop, so a
  minimized or covered editor still runs its UI pass and draws into a capture texture when no surface frame is to be
  had, at the size it has restored (`gz-app`'s `window.rs`). A launcher that asks for a minimized start (a shortcut's
  Run: Minimized, the QA harness's `SW_SHOWMINNOACTIVE`, `gz_win::started_minimized`) gets a window that is never
  shown, whatever the saved window says, and that is pictured and resized as if it were on the screen: QA editors
  never come up over the author's work.

## The editor's own updates (`docs/UPDATES.md`, `gz-update`)

- **A release is one zip** that is also the portable edition (its home is its own folder), with `update-manifest.txt`
  inside it naming every file's size and SHA-256, and **Setup** (`tools/installer/grizzly_installer.iss`, Inno Setup
  through `tools/rust/installer.ps1`) installs exactly its files for all users (the default, the folder made every
  user's to write) or the current user alone - over an installed editor it is
  the update: the managed files replaced, the dropped ones deleted, the home kept; the release notes are free
  Markdown read tolerantly (`gz_update::notes`: the window's language by any line naming one, nothing required). `Build.ps1 -Package` makes
  them (`tools/rust/package.py`: two packs of one input are byte-identical). The installed version is the installation manifest's. A build without one - every developer build - has no updater
  and says so.
- **The update downloads what differs, whatever the gap between the versions**: the check reads the archive's end
  and its manifest by byte ranges, the download asks for the records of the files that differ (ranges merged under
  256 KiB; a delta over 90 % of the archive takes it whole), anonymously, and falls back to the whole archive when
  a server ignores ranges.
- **A cut download goes on where it stopped**, inside a record too, and by itself: retries, then a parked schedule,
  and the next start continues an asked download. Everything is staged in `.update\<version>\` and checked (size,
  CRC, SHA-256) before anything of the installation moves.
- **The apply is renames in a journalled transaction**: a failure or a crash rolls the installation back exactly,
  and the next start says so. Restart and Update starts the new version, which reports through a named event; an
  apply at exit (Update on Exit) happens after the window and the project closed.
- The update's jobs are the editor's own: closing a project does not stop them. `update.*` and `Grizzly-Cmd.exe
  update` do everything the window's chip and `dlg.update` do.
- Never tested against GitHub: under `-qa_github` the client talks to loopback only (`tools/qa/github_mock`,
  `test_update.py`). **Publishing a release of the editor is the author's, by hand.**

## Feedback to the editor's author (`docs/REPORTS.md`, `gz-feedback`)

- **Help > Send Feedback...** (`dlg.feedback`, `feedback.send`) sends a bug report or a suggestion to the report hub
  the game's reports go to (`product = grizzly-editor`, the hub at `D:\Programs\DARF\DARF_Server`, its own
  repository), with an anonymous diagnostic package when the author lets it go (on for a bug and a crash, off for a
  suggestion): `report.json` in the keys the hub reads, the editor's state as its own commands answer it, the last 4 MB
  of the log, the settings, and a crash's report, its run's log and its dump - inside the hub's limits.
- **Anonymous, and still useful** (`sanitize.rs`, `minidump.rs`, the game's `DIAGNOSTIC_REPORTS.md` rule): the
  machine's folders become markers and keep what lies below them, any other path keeps its last name, the user's,
  the computer's and the domain's names, keys, e-mail and network addresses are masked; a dump loses its stacks and
  memory, its modules and PDBs keep their file names, and any stream outside a short list goes. What the author
  writes goes as written.
- **A crash is offered once it happened**: gz-crash writes `grizzly_crash_<secs>_<pid>.txt` (and `.dmp` when the
  editor ended; compact - no stacks, no memory - in an installation), the log of a start is set aside as
  `<name>.previous.log` (a start that hands its project to a running editor touches no log), and the next start binds
  the crashed run's log to it by the process its first line names, keeps the ten newest crashes and offers the newest fatal one in a toast until it is
  sent or declined.
- **The hub's upload key is the game's and never in the repository**: the ignored `crates/gz-feedback/report_token.local`
  or `GRIZZLY_REPORT_UPLOAD_TOKEN` at build time; never logged, never in an answer. A build without one cannot send
  and says so. A QA run speaks to the mock's `/api/v1/reports` alone (`GRIZZLY_REPORT_URL`, `GRIZZLY_REPORT_TOKEN`):
  `tools/qa/test_feedback.py`.

## Startup

- `grizzly`'s `startup.rs` owns the profile of a start: one line per stage with its seconds, read calls and file
  operations, plus a `loader` line for what Windows did before `main`, ending at the first frame on the screen with
  the milestones (`window shown`, the first frame presented). There is no splash: the window is on the screen
  about 0.07 s after the process starts, its first frame follows when the graphics device is ready.
- **Every start writes its own profile** into the log. Read that before optimising or before believing a report of a
  slow start; the first stage measured is the process creation time, so a slow loader (a scanner meeting the binary)
  is told apart from slow editor work.
- **What a start costs is the NUMBER of file touches, not the bytes.** Cold - a file cache that aged out, an on-access
  virus scanner seeing the files the first time - every one of them is a round trip. So the thing to cut is always the
  operation count, or to overlap the latency; reading less data is beside the point.
- The three faces (Segoe UI, Segoe UI Semibold, Cascadia Mono, `gz-ui`'s `font.rs`) are read before the window
  opens, as a stage of their own.

## Editor UI

- **The contract is `docs/UI_DESIGN.md`.** A UI change is a change of that
  document first; it names every surface, size, colour, action and answer.
- **Every surface is as simple as Screens & Music** (UI_DESIGN 1a): one task in one view, the common case on the surface and the rest under one folded More,
  nothing asked that can be worked out from a file, direct manipulation (+, a cross, drag, drop) with no Apply, the result shown rather than its numbers, problems
  on the thing they are about. And it stays fully drivable: every action is a command, and what it produces is plain text an agent can simply edit.
- **The editor is its own program, not a port of the X-Ray SDK's.** A surface is designed for the task the author
  has; what the SDK's editor did is no reason for a control, a step or a word. Steps a build can work out (sectors,
  portals, the AI map, what is stale) are the build's, not the author's.
- **The kit (`gz-ui`) is the only way to draw UI**, on egui, and it has ONE widget per job (`Section`, `Check`,
  `Switch`, `Combo`, `PickList`, `ItemRows`, `Table`, the property grid, the toolbar, the dialogs, the states;
  `-kitsheet` shows every one in every state). Colours are theme tokens (`theme.rs`: the `Palette` of the
  context, the state tones; a surface never writes a colour of its own). The theme is one of the dark and light
  themes of `theme/themes.rs` (Preferences > Interface > Theme, `[ui] theme`, `app.prefs key=theme`), each held to
  the contrast minimums of `theme::min` by the kit's tests, and it changes at once: nothing may assume a dark or a
  light background, and nothing drawn once may keep a theme's colours past a change. Sizes are points (`metrics`, `units.rs`
  `em(n)`); DPI enters in one place, the context's pixels per point, so nothing is sized in pixels. A widget the
  kit lacks starts in its surface crate's `local.rs` and moves into `gz-ui` when a second surface wants it
  (UI_DESIGN.md section 8 lists what is still local). One Primary button per toolbar and per dialog footer.
- **Icons are `gz_ui::Icon` vector glyphs** (`icons.rs`: a 16-unit grid, built once, only scaled), `Icon::name` their
  name in answers. `-iconsheet` shows them all.
- **The shell (`gz-app`) owns the window.** Every asset editor is a full-window
  major tab (`doc.rs`, `shell.rs`): Level is tab 1 and never closes; a quest / behaviour graph is `quest:<rel>` /
  `beh:<rel>`; `pda`, `model`, `texture` switch to a new target; the rest are singletons. Only the active tab is
  drawn - Level behind another renders no scene (`shot.viewport` gets a pass of its own). The Content Browser and
  the Output Log also open as drawers over any tab (Ctrl+Space, \`), one at a time.
- **Nothing in the frame moves when the tab changes**: the tabs have a row of their own under the caption, every
  tab's toolbar row ends in the same project group (Build Mod, Publish Release, Releases), tool tabs fold to icons
  whichever tab is up. What every tab shares never sits in a row with what changes from tab to tab.
- **An action is what the window runs** (`gz-app`'s `actions.rs`): a command with its arguments worked out from
  what is in front of the author, a title, an icon, default keys, a group, a scope, whether it is on (and why not).
  Menu rows, toolbar buttons, keys and the Command Palette name actions by id; the Keyboard page and `app.keys`
  bind them. There is no other table of commands and no key that runs anything else.
- **Keys, first taker wins** (`shell.rs`): a text field; an action whose keys are live - one of this tab (or its
  part) before a global one, and only one that is on; the document's own `shortcut()`. No two actions live
  together default to one key, but two that share it on purpose, where one says it goes after the other
  (`Action::after`): Esc leaves a mode, then clears the selection. While a popup is up or a
  panel that answers its own keys has the focus, only the frame's keys are taken, and nothing acts under a modal:
  Delete or Ctrl+D in a document can never reach the scene. `app.keys action=resolve` answers what a chord runs.
- **Dialogs are `Title###dlg.<name>`**: modal, pinned and centred, S/M/L/XL, Enter =
  default, Esc cancels, a question raised inside one is a sheet of it (`Dialog::sheet`). Who answers a question is the
  caller's `Asker` (`gz-ui`'s `dialog.rs`; `confirm`, `unsaved_prompt`, `notice`, `result` alike): **`Ui`** - a
  person: the dialog opens and `then` runs after the frame that answered; **`Mcp`** - a command's caller, who
  decided: nothing opens; **`Unattended`** (-nodlg) - the logged answers (the warning `[dlg suppressed] <question>
  -> auto-answer: No` for a No). Errors and notes are queued notices once the UI draws. Builds started from the
  window report in the one kit `result` dialog; a command's caller gets its answer and no window.
- **`gz-app`'s `contract.rs` is the ONE place for a constant QA pins** - panel / drawer / dialog window
  names, document kinds, popups, menus, card menu labels. The code that draws it reads it from there,
  `ui.contract` answers it, and QA reads `ui.contract` instead of hardcoding a title.
- A project's tabs live in this machine's state of it and come back lazily (a placeholder until
  activated; "File not found" / `missing` when the file is gone). The layout lives in the kit's layout store in
  the editor's settings file `grizzly_editor.ltx` (`gz-app`'s `settings.rs`).
- The libraries are tabs too (Libraries menu, `library.view`; `gz-ui-previews`). Their files are binary (`.thm`,
  `lanims.xr`), so what they edit has commands: `library.set` (a texture's description, a sound's parameters, a
  light animation's keys), `library.play`, `library.import`, `library.rebuild`, and every toolbar button is an
  action over one. The pending edits are a service (`LibraryStores`), not the tab's, and unsaved work of
  the editor's own (a `DirtySource`): `doc.list` names them, `save_all` saves them and no way out goes over
  them, with a tab or without. A save drops only what it wrote: an entry that could not be written stays an
  edit and is the save's answer (`failed`); a save that finds another library job running starts when that one
  has ended. The Texture Library
  reads the `.tga` sources of `$textures$` (rawdata\textures) and takes pictures dropped on it; Check New Textures
  turns a library tab without unsaved changes into New Textures (from `$import$`)
  and the finished import brings the library back; a check that finds nothing says so in a toast, never a
  dialog. An empty library says what it
  reads (rawdata\sounds, gamedata\lanims.xr).
- QA (each on a COPY, in a home of its own, ending on `perf.stalls`): `python tools/qa/run_all.py` lists the suites;
  `tools/qa/test_ui_shell.py` holds the frame, `test_tour.py` every tab kind, dialog and menu of `ui.contract`,
  audited and pictured at 1707x912 / 1.5 and 1280x720 / 1.0 (`--theme <id>` in another theme; `test_tour_light`
  runs it in Grizzly Light).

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

## The Start page (project browser)

- With no project open the work area is the Start page (`Start Page###start_page`,
  `gz-ui-app`'s `start.rs`) - a page, not a modal, so `shot.window` answers `modal:
  null` there. The caption shows no menus on it. What a card shows is worked out off the UI thread (`cards.rs`).
  New Project is the grid's first card and turns into its form in place; Open Folder... and Open Project File...
  head the page, and a project file or folder dropped on it opens. `project.page` shows and drives it (query,
  sort, the form, a card's menu to look at), `project.list` names every entry with its `state`.
- A project that is not on the list opens the same: the list (`_projects.ini`) is only the page's memory. A folder
  with `mod.ltx` and no project file is a project (a fresh clone); opening it writes the file.
- Link Game and Recover Unsaved Scene are cards on the same page
  (`gz-ui`'s `card.rs`): Link Game only when no valid game is known; Recovery -
  Discard... (GhostDanger, a confirm naming the snapshot's time and the older
  snapshots) | Restore (the default). The caption shows no menus while Recovery
  owns the page.
- **preview.png is a pass of its own** (`gz-ui-level`'s `doc.rs` with the viewport's service): the open
  scene rendered once more from the viewport's camera, at its size, into a target
  of its own - no grid, pivot, selection, gizmo, axis triad, stats or captions. Never
  during Play. A close that clears the scene takes it BEFORE the clear (Switch Project, `project.close`), and the
  editor quitting takes it for a scene still up. A picture of nothing keeps the
  last good one; a card whose preview.png is such a frame draws the placeholder (`cards.rs`).
- The project file's `scene` is project-relative and written only when the project closes with a scene open
  (`gz-project`'s `project.rs`); a scene outside the project is forgotten at the open, so a copied project never
  opens - and then Ctrl+S-saves into - the original's scene. The guard of a scene load that crashed is this
  machine's state, so the git-tracked project file is not rewritten before every load.
- A card's ... button (or a right click): **Show in Explorer** and **Delete...**
  (in the error colour). A card whose
  folder is gone, or holds no project any more, stays on the list
  (a drive that is not plugged in is not a project nobody wants), veiled, opens
  nothing, and its menu offers **Remove from List** instead - no disk work, no
  question.
- **One set of checks, `gz-project`'s `delete.rs` `check_delete`**, stands in front of the
  confirmation, the deletion (`delete_project`, which checks again) and `project.delete` alike:
  only a folder `_projects.ini` lists that holds a project file or mod.ltx; never
  the open project; never a link (refused, naming where it points - "delete it
  where it really is"); never a drive root; never a folder that is or holds the
  user's profile, Documents, Desktop, Downloads, AppData, Temp, Windows or
  Program Files; never one that is, holds or lies inside the editor (the exe's
  folder, the data root) or a game (the default game, the game of any project this home knows,
  an export target); never one that holds ANOTHER project (a nested
  project file / mod.ltx, named; a crashed packaging's `temp\release_stage_*` is
  the editor's own). Paths compare both as written and where they really are
  (the final path name, `gz-win`). A folder inside that cannot be listed refuses the
  whole deletion - it could hide a project.
- The deletion is final (no Recycle Bin, like every deletion here). Inside, a
  junction or symlink goes as a link and is never followed - a OneDrive
  placeholder is a reparse point too but no link, so the name-surrogate bit of its
  reparse tag decides; the read-only mark goes first, on the entry itself (git objects).
  The manifests go LAST: a deletion that stops at a file in use leaves a project
  that deletes again once the file is free; the answer names every entry that
  stayed and the list keeps the project. Success means the folder is gone.
  The content operations' delete (`gz-project`'s `ops.rs`) keeps refusing the open project's root - a project is
  deleted from the browser, never from inside itself.
- The confirmation names what disappears - the project, its folder, files,
  folders and size, the git repository (`.git`, the whole history) and
  `releases\` when present, "Deleted for good - this cannot be undone." -
  Cancel the default, Enter and Escape cancel. It is the top-level kit dialog
  `Delete Project###dlg.delete_project` (M; Delete is Danger), counts once, when
  it opens, and a project that opens under it (`project.open`) takes it down.
- Commands: `project.create`, `project.open`, `project.close`, `project.reveal` (`dry_run` opens nothing),
  `project.delete` (the destroy door; it asks nothing), `project.forget`, `project.page`. QA:
  `tools/qa/test_project_browser.py` works on throw-away projects in a temp folder only, in a home of its own;
  `test_portable.py` moves and renames a project and opens it on a fresh home from its file.

## Game modes

- **A mode is not the mod.** `[module] name` is the mod's title, the one the
  game's Mods menu prints (`UIModsWnd.cpp`); it is free text and owes nothing
  to the module id or to the project folder, which only SEED it. `mode id` /
  `mode title` belong to the entry the new-game screen lists. Keep the two
  apart in every label and hint - they were confused in the field once already.
- A mod states the games it is for: the plain game, one mode of the linked game or several
  (`mode = a, b`, the word `plain` among them for the plain game too), a new mode the mod itself
  brings (and the games it names beside it), or every game (`mode = *`). "Not selected" is not an
  option: exporting a module without a target is forbidden. A list is read by a game that states
  `mode-lists` (Dead Air: Refined 1.6.5): an older one reads it as one id that is never active, so
  `E209` at the `mode` line refuses a list when the linked game lacks it.
- Do NOT hardcode the mode list: it is scanned from the linked game
  (`gz-game`'s `modes.rs`), because a global mod (Revolution II and the like)
  replaces both the `ui_mm_faction_select.script` script and the whole
  `ui_mm_faction_select_16.xml` layout. A mode is a checkbox whose key ends
  with `_mode`, unless the game names it a modifier: `[modifiers]` of the
  game's `configs\dead_air_x64_mode_exclusive.ltx` (hardcore - one life -,
  easy, rerum, ...), the same list the engine reads when a new game starts.
  Nothing of one mod's layout (its tags, its columns) is read as a rule.
- The author picks by the names the player sees (the game's string table,
  cp1251 → UTF-8), not by technical ids.
- A new mode brought by a mod is effectively a separate new game; it does not
  start on the original Dead Air, and that is fine. Only what worked on the
  original must never break.
- A mode a module brings is its `[provides_mode]` lines and nothing else: the game offers it in the
  new-game screen's list of module modes (`xms.offer_modes`) and the build writes no file for it. Its id is
  never `plain` or `*` - words of the `mode` line, which the game ignores as a mode's id.
- **The target and the mode go together** (`gz_mod::target_pairing`, one rule for the file's check and
  `mod.set`): `default` takes no mode, `existing` one mode id or several (not `*`, not `plain` alone), `new` a
  `[provides_mode]` (other games beside it, never `*`), `any` the mode `*`. Mod Settings, Game Mode, ticks
  the games (Plain Game, the linked game's modes by their names) instead of typing them. A
  pair that contradicts itself is an error at the `target` line and `mod.set` refuses it in the same sentence;
  a choice whose detail is still to come (`existing` with no mode yet, `new` with no declared mode) is an
  error of the check - the module cannot be built - that `mod.set` writes: the window's form saves the choice
  first and the detail when it is picked.
- The names are not decorative: the engine turns `new_game_<id>_mode` back
  into the mode id, and the same id is compared against `mode=` in the
  manifest and `xms.mode_active`.

## Where a mod exports to

- A module goes to `<game>\modules\<id>`, NOT to `mods\`. `mods\` is the
  JSGME folder (the same one as `MODS` — Windows is case-insensitive): JSGME
  shows every subfolder there as a mod of its own and "activation" copies it
  over the game — exactly the gamedata merge the module exists to avoid.
- The flat export (`gamedata_<id>`) is the opposite: it IS a JSGME mod and
  keeps its name.
- Enabling/disabling a module is engine-side: `xms_disable <id>` /
  `xms_enable <id>` write the id into `modules\disabled.ltx` and copy nothing
  anywhere.
- The editor's scanner of modes reads BOTH roots,
  `modules\` and `mods\`, because what is already installed must not break.
- **Every writer passes `gz_editor::fsx::WriteGuard`** before it writes - the project's file operations, the scene's own files (Save Scene As and its exports), the module
  build and the flat export, the level exports, the level build, the release stage and Play's
  game root: nothing under the linked game's root, judged as written and where the path really is, but the module's
  `modules\<id>` (with its stage in `modules\.new`), the flat `gamedata_<id>` and whatever really lies in the open
  project (`WriteGuard::with_project`: a project is its author's wherever it is kept - the game's official modules are
  projects in its repository, a checkout inside the game's folder). A level build writes into the open
  project (`gamedata\levels\<level>`, `gamedata\spawns`), never into the game. The editor's library has a guard of
  its own, with no exception: its writers (descriptions, game textures and sounds, `lanims.xr`, imports) pass
  `gz_project::library_guard`, nothing under any game this editor knows is written, and a game's folder is
  refused as the library's. A game is told by what only a game has - the engine's program or `database\`
  (`gz_project::games::holds_a_game`) - never by `fsgame.ltx` and `gamedata`, which the editor's own folder
  holds too: a library folder that is such a game is never written, whether this home ever linked it or not.

## Classic mods

- **A classic gamedata mod becomes a module by changing the mod.** Neither the game nor the editor bends to one mod, however popular it is.
- **A classic mod carries the game it was made over**, and that game is not today's. Its work is the mod MINUS its base, laid over today's game:
  `tools/classic_mod/classic_to_module.py --mod <gamedata> --game <game root> --out <new project> --id <module id>` writes a new project and
  never changes the mod or the game. The base of a file is the archived version of that path the mod's file is closest to; the `system.ltx`
  tree is compared on resolved values, three ways (base, mod, today's game).
- What it writes: an item asset per inventory item (`items\<family>\<group>\<section>.itemasset`: a change that says only its difference, or
  a new item), `patch\<id>_<topic>.ltxp` for what no item owns and `#file` patches for the configs scripts open by name, the strings the mod
  adds or changes per language, its own icons as pictures (the build packs the atlas), its particle effects as loose `.pe` / `.pg` with their
  compiled actions, and the media that is the mod's own bytes. Its own composition check holds the result to the state the mod wanted,
  section by section. XML and scripts are not converted: their diffs go to `port\` and are a person's or an agent's next step.
- An old mod's whole-file copies would otherwise take the game's newer sections and values with them: Weapons Evolution 2026, made over an
  old Dead Air, would have lost some three thousand sections of today's game and rolled back twenty-five hundred values, and the game did not
  start. The same holds for binary files a mod copied from the old game: its 41 motion files lacked the motions the game grew since, and
  every HUD key that names one stops the game - the converter merges the game's motions back in.
- **Nothing is bent to one mod.** A mod is an example of what authors need: what it needs and the game or the
  editor lacks becomes a general ability (the game reads one form of a placement key when the other is missing,
  for every module), and what is only an old mod's shape is a rule of the converter, for any classic mod -
  never a branch for a name.
- `tools/classic_mod/motion_files.py` is a step of every conversion (and runs by hand on a project that
  exists; a second run changes nothing): a motion file of the mod on a game path with the game's skeleton gets
  the motions today's game has in that file and the mod's lacks, the mod's own winning by name; one written for
  other bones gets a name of its own, always, and the mod's models are pointed at it - mounted over the game's
  it took the motions from every model that names that path and the mod does not replace, and the first scene
  that played one stopped the game. What a conversion needs is a step of the converter, never a script kept
  in the converted project.
- `tools/classic_mod/media_assets.py` is the step after it (the editor's own `asset.import`, run through
  `Grizzly-Cmd.exe`): every texture, sound and model of the module's game data gets its asset in place, the
  `.thm` files they say all of go, and the build ships every file byte for byte. Either step run by hand keeps the
  converter's ledger (`temp\classic_import.files`, `ledger.py`) in step, so a rerun still removes exactly what the
  conversion wrote.
- `mod.ltx` of such a module says `mode = *` and `target = any`: it mounts in every game, like the classic install did,
  and keeps `target = any` when the manifest is saved.
- Nothing leaves a module for merely looking unused: a `.ogf` names its `_lod` model from inside, and a list made by reading files had five
  such in Weapons Evolution. What goes is what provably does nothing: copies identical to the game's, sources (`.psd`, `.wav`, a `.tga`
  under `textures`), and files the game cannot read or open (a name with characters its code page lacks).
- A mod that changes a section's `class` makes every object of that section its own in a save (the game's `SAVE_COMPATIBILITY.md`): such
  objects live in the extension save and come back with the module.

## What a build ships

- A project folder is the author's working place as well as the module: a git
  repository, design notes, tool settings. The build ships "everything the author
  made" (any layout, `[vfs]` publishes it) EXCEPT, in this order:
  - **tooling** - `gz-project`'s `rules.rs` (`is_tooling`): every dot-name (`.git`,
    `.gitignore`, `.github`, `.vscode`, `.idea`, `.vs`, ...), `Thumbs.db`,
    `ehthumbs*.db`, `desktop.ini`, Office `~$` locks. At ANY depth, and not only
    left out of the build: never listed by the content browser, never walked for
    assets (the project's file tree, the quest index, the characters), never a reason
    for the browser's watcher to refresh - a `.git` is thousands of entries and git
    rewrites it on every status;
  - the editor's own files and the sources at the root (`is_editor_only`, `is_source_only`: the project file,
    `releases\`, preview.png, the scratch folders; `AGENTS.md`);
  - the level build's own files in `gamedata\levels\<level>\` (`is_level_build_file`: `build.prj`, `build.state`,
    the other `build.*`, `level_stat.*`) - what the compiler reads, never what the game does - and
    `gamedata\spawns\editor.spawn`, the spawn Play starts the game on (a game with the module reads its spawn layer);
  - **the scenes and what lies in their folders** (`gz-levelbuild`'s `sources.rs`: the `.scene` file, its data files, its
    painted layers, its height maps): what a level is built from, read by no game and refused by the catalog;
  - **media assets and their sources** where they lie (`*.meshasset`, `*.texasset`, `*.sndasset`, `*.sndevent` and the files
    they name): the build publishes what they bake to instead, with the asset's text, under the game's place for the
    asset's `name` (above, "Media assets");
  - **raw files no asset wraps** and no owner names (above, "Media assets"): left out, said in `left_out`;
  - **mod.ltx `[exclude]`** - the author's call (`gz-mod`'s `exclude.rs`, `exclude_match`): a
    project path (a folder takes everything below it) or a pattern (no slash = a
    name at any depth, `*.psd`; with one = a path, `docs/*.md`). Set from the
    browser (Exclude from Build / Include in Build, the tile is veiled and says
    why on hover), the Mod Settings tab's Build Contents page, `mod.exclude` /
    `mod.set set={"exclude": [...]}`. It lives in mod.ltx so it travels with the
    repository (the game ignores the section, like `target`);
  - links (junctions, symlinks): not followed - one may point at the project.
- `outside_build(root, rel)` (`exclude.rs`) is the one question every walk that feeds
  a build asks: the graphs of the project, the characters and the export agree on
  what the module is. A quest in an excluded folder is no quest of the build (it
  cannot block it), a character there does not ship.
- The export makes ONE list of what it will write (`gz-build`'s `walk.rs`) before anything
  is written: the "target already holds files" question counts every target file
  this build will not write (root level included), and `left_out` - what the walk
  passed by - reaches the result dialog ("Not shipped: ..."), `mod.info`, `mod.build`,
  `mod.package` and the release dialog.
- Builds started from the UI report in the one kit result dialog (`gz-ui`'s `dialog.rs` `result`:
  `dlg.build_result`, `dlg.export_result`, `dlg.package_result`, `dlg.bake_result`);
  a command's caller gets its answer and no window. The clean build's refusal is a
  second question, `dlg.clean_target`, naming up to ten of the files it would
  delete, Cancel the default.
- **A build runs beside the editor** (`gz-build`'s `job.rs`, one job at a time - the `build` group, shared with the
  packaging; Build Into Game, Build to Folder, Export Flat, Package Release and the packaging of Publish Release):
  the checks, the walk and the file work off the UI thread, Stop between files, the descriptor as the last step.
  The Task Center's card follows it and its Stop stops it (docs/UI_DESIGN.md, section 5). `mod.build`
  answers when the job has ended (`wait=false`: at once, with the job), and every other command goes on meanwhile.
- The clean build is written beside the last one, in `<target>\modules\.new\<id>` (the game reads modules one level
  deep, so nothing there is a module), and takes its place in two renames at the very end (`gz-build`'s `install.rs`):
  a build that fails or is stopped costs the module nothing, and a game started meanwhile never meets half of one. A
  file the last build holds unchanged (size and write time) is a hard link to it, so a rebuild costs seconds and no
  second copy on the disk. A module the game holds open is refused and stays whole. A target that is a link, or that
  is/holds/sits in the project, is refused BEFORE a folder of it is created
  (real paths; `target.rs`); `wipe_tree` removes a link without
  following it. The release stage in the project's `temp\` is fine - no walk
  enters editor scratch.
- A project that is a git working copy and has no `.gitignore` gets one, once,
  for the editor's own files (`rules.rs` `ensure_gitignore`: preview.png, releases, the scratch folders, author
  key files, Windows litter; the project file is tracked - it names no place of this machine). An author's own
  `.gitignore` is never touched. A folder with mod.ltx and no project file is a
  project (a fresh clone); opening it writes the file.
- The game side agrees: XMS (`xms_core.cpp`, `tooling_entry`) does not mount or
  list hidden/system entries, dot-names, Thumbs.db or desktop.ini of a module, so a
  module that is a git working copy or a junction into one loads the same.
- A module file whose name has a character cp1251 lacks still ships (it is the author's), but the build names it in
  its warnings ("file names the game cannot open"): the game reads a module through the ANSI file APIs of a cp1251
  system, where such a character comes back as `?`.
- QA: `tools/qa/test_build_job.py --project <project>` (the build beside the editor, Stop, reuse, a module in use),
  `tools/qa/test_build_contents.py --project <project>` (editor, over MCP on a
  COPY), `tools/qa/test_unicode_names.py --project <project>` (a Cyrillic folder, a Cyrillic file, a name outside
  cp1251, a name beyond the Basic Multilingual Plane, a Cyrillic quest: browser, rename box, rename to disk, quest
  list, build, package and its index); the game's `tools/qa/nq/Run-NqQa.ps1 -Scenario Scout` puts a valid quest
  into the QA module's `.git` and wants it not loaded.

## Mod releases

- **Mod → Package Release…** / `mod.package` (`gz-release`'s `package.rs`)
  writes three kinds of files into `<project>\releases\<version>`: the
  descriptor `<id>.update.ltx`, the file index `<id>-<version>.files` and the
  package `<id>-<version>.zip` (`.partN.zip` when split: every package stays
  under the 650 MB VirusTotal takes - `format.rs` `PART_INPUT_LIMIT` - unless a single file
  alone is larger, because the Mod Browser lists only packages VirusTotal knows).
  The game's module updater reads exactly these from the latest GitHub release
  of `[update] github`.
- **The update pack is a fourth file, and optional everywhere** (`<id>-<version>.pack`, `gz-release`'s
  `update_pack\`; MOD_UPDATES 2.6): what changed since the three newest older releases - the published ones of
  `[update] github`, read without an account and by byte ranges, those of `releases\` where they are the same or
  the only ones -, proved against the index before it takes its name and named by the descriptor's `update_pack`
  before the signature. It is no package: the scan, the catalog and the manual install pass it by, one that would
  save too little is not made, and a failure to make it is a warning, never a refused release.
- The file index names every file's SHA-256, size, package, data offset,
  packed length and method. The game never parses a package as a zip: it asks
  GitHub for the byte ranges the index names and downloads only the files that
  differ. So the index must state what is ON DISK — offsets, packed lengths
  and methods are READ BACK from the finished archive (`package.rs`, the editor's own
  zip reader in `zip.rs`), never worked out from what the writer was asked to do;
  the content hash is taken while the file is fed to the zip. Anything that
  rewrites a finished package (another zip tool, a changed compression
  setting applied afterwards) invalidates its index.
- The descriptor and index names and formats, the package names and the package
  layout (every entry `modules/<id>/` + its index path, UTF-8 names, no path
  twice) are a **FROZEN contract shared with the game**. The normative text is the game
  repo's `docs/dead-air/MOD_UPDATES.md`. It was frozen before the rest
  of what a module ships: a published release lives on GitHub, outside both
  repositories, and has to install forever. Change it ONLY by adding optional
  keys, sections or index records; anything else is a paired change that
  starts in that document.
- A package always holds the COMPLETE module - never a patch or a delta. It is
  staged through the real module export (`gz-build`), so a release
  ships what a build ships and refuses what a build refuses. The same zip is
  the manual install: extracted into the game folder it lands in
  `modules\<id>`.
- Manifest metadata rules (`gz-mod`'s `rules.rs`: `validate_version`, `validate_website`,
  `validate_github_repo`, the quoting of `name`/`author`/`description`) mirror
  section 1 of the same document. **One table judges a value everywhere**: the reference's rows
  (`reference.rs`: each key with what it takes) feed `accepts`; `refusal` is what `mod.set` and the form
  turn a value away with, and `validate` - positioned, a line for every problem - is what `asset.check`,
  `mod.info` and every build say of the file. What the editor refuses to save is an error there (version,
  website, tags, target, a mode id, the repository, a global's name); a key or a value of `[world]`,
  `[screens]`, `[screen.<id>]`, `[track.<id>]` that no reader takes is a warning; a key of a section the
  editor keeps as written is never reported. The tag vocabulary is `gz_mod::TAG_VOCABULARY`. The website allow-list (AP-PRO, ModDB) is
  enforced on BOTH sides: the game ignores any other link, the editor refuses
  to save it. Extending it is a game release first.
- **A module's links are `mod.ltx [links]`** (the game's MOD_UPDATES 1.5): `ap_pro`, `moddb`, `telegram`,
  `discord`, `boosty`, `patreon`, each a page of its own service and nothing else (`gz_mod::LinkKind`,
  `validate_link` - the game's `XMS::ValidLink` and the catalog's `valid_link`, rule for rule, held to one
  list of cases on the three sides). **GitHub is never written**: the card's GitHub link is `[update]
  github`. The older `[module] website` is read as the AP-PRO or the ModDB link while `[links]` names none
  of that kind (`Manifest::link`, `Manifest::page` - the module's own page, which the Mod Browser asks
  for), and `mod.set` writes it there. Mod Settings shows a row per service; a release's card carries the
  links under their keys and `website` for games that know no others. The game draws a small round
  picture per link on the module's card.
- `releases\` is editor-only (`gz-project`'s `rules.rs` `is_editor_only`): never shown
  as content, never exported, never packaged. Inside the project a release may
  only be written under `releases\`.
- **Publish Release** (toolbar, Mod menu) / `release.publish`
  (`gz-publish`, the GitHub side in `gz-github`) packages and then publishes
  to `[update] github`. The order is the point: assets go into a DRAFT, every
  stored asset is checked against the package result (name, size, SHA-256
  digest), and only then the draft is published with `make_latest` - the game
  reads the latest release alone and must never see one that is half there. A
  published tag is never overwritten (refused: raise the version, or delete
  the release first - the game compares content for a release of the installed
  version and offers a republished one as a fix, game repo MOD_UPDATES.md 3.1);
  a leftover draft of the same tag is reused; a tag this project deleted within
  the last hour is not offered again (`releases\deleted.tags`, `gz-publish`'s `tags.rs` `fresh_tag`:
  `v<version>`, `-r2`, `-r3`, ...) because GitHub keeps serving a deleted
  release's files under a reused tag for minutes - seen live - while any
  published `v<version>[-rN]` still means "this version is out"; a latest release that carries another
  module's descriptor is refused, because this release would hide it.
- **The Publish Release dialog** (L, `gz-ui-release`'s `publish.rs`) only SHOWS the module, in one Release line (name, version, repository) above the Notes; Tag, Title, Options, Requires Game, the Author Key and the account wait under More unless they are what stops the release. Mod Settings edits the first ones, Requires Game is the linked game's version (`release.publish requires_game=`
  names another), a locked key asks for its password in its row (the same
  key line as Package Release's). The dialog never writes
  `mod.ltx`. It reads the repository's releases as it opens (`ui.dialog open
  id=publish_release` starts the read, a job of the project) and
  lists a version that is already out - `v<version>` or `v<version>-rN` published -
  as a problem before the click, with Open Mod Settings and Open Releases; Publish
  stays off until the read ends, and a read that fails is only a note (GitHub
  checks again). Every problem is listed at its top. It closes when the job starts:
  the progress is the Task Center's card (Stop Publishing), from the packaging through
  the upload, and the toolbar's Publish button, whose label never changes with the job
  (the state is in its tip) and which brings the card back; the result is the kit's result dialog.
- **Publish Release scans a listed module's release first** (`gz-publish`'s `scan.rs`, the same
  VirusTotal scan Submit runs, `gz-github`'s `scan.rs`): after packaging and BEFORE anything is created
  on GitHub it reads the catalog index, and a module the index lists has its packages
  scanned on VirusTotal with the author's own key - the catalog only looks packages up
  and holds back a release VirusTotal does not know. **A listed module's release leaves
  only with a VirusTotal report of every package**: its players take it through their
  updates at once, before the catalog's next look. No key, `block`, `too_large`,
  `analysing` or `unavailable`: not published, the error says why and when to publish
  again (`refused`). Not listed: no scan, no VirusTotal request (listed under
  `[withdrawn]`: a warning that its Mod Browser players do not get the release). The
  index not answering: a key scans - a missing report is then only a warning, nobody
  can tell whether the module is listed - and no key publishes with a note. The job's
  state is `scanning` meanwhile, and `release.publish` answers `virustotal` `{state,
  packages}` (`none` = no scan needed).
- **Releases** (a tab of its own: toolbar, Mod > Releases, `ui.tab`;
  `gz-ui-release`'s `releases.rs`) / `release.list`, `release.edit`, `release.delete` (`gz-publish`'s `manage.rs`) lists what the
  repository holds, drafts included, in a sortable table (Tag, Title, State, Published in local time, Files
  "3 files · 15 KB") with the selected release's details beside it (`release.view
  select=`, `edit=true` puts `dlg.edit_release` up to look at). Delete...
  (GhostDanger in the details toolbar, the row's context menu in the error colour,
  Del) asks through the kit's confirm. It edits the title and the notes of a release
  (`gz-github`'s `github.rs` always sends `make_latest` with the mark's
  current place - GitHub's default for an edit would move Latest onto the
  edited release, and Latest is what players are served), and deletes one
  release together with its
  git tag - the release FIRST, the tag second: a published release whose tag
  vanishes first turns into a draft instead of going away. A draft owns no tag,
  so none is touched for it. GitHub keeps no copy. The question therefore names the
  release, its files and the tag, says what players get instead when it is the
  latest one, and keeps Cancel as the default; the command asks nothing and
  never opens a window of the editor. A failure is a banner sentence naming what
  failed ("The releases could not be read: ..."); `release.list`'s `error` stays raw. A permission prompt, where one is wanted,
  belongs to the caller: `release.delete` is a `destroy` command, so it comes through the bridge's
  `grizzly_destroy` (`destructiveHint`) and a client can ask
  on exactly that call, while an unattended agent still runs straight through.
- The account token comes from the environment, the Windows Credential Manager
  or `gh auth token`, in that order (`gz-github`'s `account.rs`, `cred.rs`). It is never written into the project, a
  log or an answer; the one request that carries one is
  `release.account action=save_token`, which stores it. It is sent to
  `api.github.com` / `uploads.github.com` only - the upload address comes out of
  a response body and is checked before the token goes there. `-qa_github` plus
  `GRIZZLY_GITHUB_API` / `GRIZZLY_GITHUB_WEB` point the client at
  `tools/qa/github_mock` (Go, stdlib), on this computer only - without them a QA run speaks to nowhere; in that
  mode only `GRIZZLY_GITHUB_TOKEN` and a separate QA credential are read, so a real token cannot reach a mock.
  `tools/qa/test_mod_publish.py --project <project>` drives the whole path over
  MCP against that mock on a COPY. Publishing is
  never tested against GitHub itself: a release there is public.
- The device sign-in ("Sign in with GitHub") stays hidden until `CLIENT_ID` in
  `gz-github`'s `endpoints.rs` holds the client id of the editor's GitHub OAuth app.

## The Mod Browser (gz-catalog, gz-release, gz-github)

- The game's in-game Mod Browser lists modules from a catalog repository
  (`MMadmer/darf-mods`, served by GitHub Pages / jsDelivr / raw - the same mirrors
  as the game's `kMirrors`; change both together). The contract is the game repo's
  `docs/dead-air/MOD_CATALOG.md`: normative, changed by editing the document.
- **The author key is a FILE the author keeps**, never a secret of this computer:
  `Documents\Grizzly Editor\Keys\author.xkey` unless the author picks another place,
  never inside a project; `Documents\Grizzly Editor\catalog.ltx` remembers where it
  is (`gz-release`'s `keys.rs`). Optionally password-protected (PBKDF2-SHA256 600000 + an HMAC-SHA256 stream +
  a MAC, MOD_CATALOG 4.1; `keyfile.rs`), opened once per session, wiped when the editor closes.
  Creating a key never overwrites a file. The format is byte-compatible with the
  catalog's `tools/catalog/xms_catalog.py` - QA cross-checks it both ways.
- **Package Release signs.** The descriptor gets `[card]` (`card.rs`: the manifest with its
  string ids resolved, the mode, the tags, the thumbnail and mod.ltx pinned by size
  and hash) and a last `[signature]` over every byte before it, line ends as
  written (`signed.rs`; ECDSA picks a nonce, so two signatures of one text differ and the contract is
  verification). A missing or locked key gives an unsigned release and a warning of its own, never a
  refused build. Nothing may edit a signed descriptor afterwards.
- **The content rules run at packaging** (`content.rs`): MOD_CATALOG 8
  (extensions, program/archive magic bytes, dot names) and the script report of
  10.3 over the staged files - warnings plus `catalog_content` in `mod.package`,
  the release is written anyway: a module outside the catalog ships what it likes.
  The tokenizer, the rules and the messages are the catalog's `catalog.py`, ported;
  change both or neither.
- **The editor reads all the code a module ships, at every build** (`gz_mod::code`: one scan for the
  module build, the packaging and the catalog's check). Code is what the game runs as Lua: scripts
  (`.script`, `.lua`), shader scripts (`.s`) and the strings of the assets that carry code as text
  (`.nqasset`, `.behasset`, `.pdaasset` - a string that calls something is read as a script). What the
  game's protected mode refuses (ffi, `string.buffer`, `jit.util`, `os.execute`, `io.popen`,
  `forgot_password`, ...) is a warning of the build and blocks a listing; what a reviewer looks at
  (computed loads, `debug.*`, a program of the system named in a string, ...) is counted. `mod.build`
  answers `code { refused, review }`.
- **The network is a fact, never a problem** (the game's MOD_CATALOG 10.4, `gz_mod::code::network_line` -
  the game's `xms_netrule.h` and the catalog's `network_line`, one rule held to one list of cases on the
  three sides). A module whose code names the game's network API (`xms.http`) or a library or program
  that reaches the network by itself works with the network: the game marks it "Network access" on its
  card and before an install. The editor says so where the author meets a result - a footnote of the
  build's, the packaging's and the publish's result dialog (`ResultSpec::notes`, the information tone),
  `network { used, places, count, note }` in `mod.build` and `mod.package`, a note among Submit's
  requirements - and never in a warning, an error or a log line of either. Package Release writes
  `network = 1` into the card; a published card without it over code that works with the network blocks
  the submission (the catalog refuses it the same way).
- `[module] thumbnail` / `tags`: the editor makes `thumbnail.dds` at the module root
  (the middle square, 256 x 256, DXT1 - DXT5 with transparency -, every mip level)
  from any picture; Mod Settings (Mod Browser page, `gz-ui-mod`'s `settings.rs`) keeps a chosen picture in
  `temp\` until Save, and Remove deletes only that editor-made file. Tags come from the fixed
  vocabulary (`gz-release`'s `browser.rs`), picked, never typed. `mod.thumbnail from=<picture>`; the tags are
  `mod.set`'s.
- **Mod > Submit to Mod Browser** / `release.catalog_status` (read: `status`, `check`, `submission`) and
  `release.catalog` (publish: `scan`, `submit`, `withdraw`; `gz-catalog`): one job at a time,
  started by the window or a command alike. `check` is section 7 against the latest
  release fetched anonymously the way the game fetches it (the account must own
  `[update] github`; content is read from this computer's copy only when the local
  descriptor is byte-identical and every package hash matches - otherwise a note);
  `scan` runs the VirusTotal scan (below) with the author's own key (Credential
  Manager `GrizzlyEditor:VirusTotal`, or `VT_API_KEY`); `submit` checks again, scans,
  then submits (below); `submission` follows it: its state, the catalog's verdict,
  and whether the index lists the id with this key.
  A submission is public from its first second; the window says so under Submit.
- **Submit is the L kit dialog `Submit to Mod Browser###dlg.catalog_submit`** (`gz-ui-release`'s `submit.rs`), of a
  fixed height (what the check finds scrolls inside; its height never moves while a
  job runs), cards (`gz-ui`'s `card.rs`): Author Key; Requirements (failures first,
  the met ones folded under "Met (n)", VirusTotal findings left out); "VirusTotal
  (required)" - the one place the verdict appears, its open state in the Required
  tone, never grey; [Scan] [Open Report] [Forget VirusTotal Key] (never the author
  key); Submission ("Submitting opens a public issue at github.com/<catalog> from
  <login>."; "Not submitted yet." only once GitHub answered - until then it looks
  the submission up, `submission.known`); Withdrawal. Every card button is
  Secondary. While a job runs the footer shows the kit's busy status (spinner and
  stage), a Stop button named after the job (Stop Checking, Stop Scanning, Stop
  Submitting, ...) and Hide; the submit button keeps the width of its widest label
  ("Scan and Submit", "Scan and Update", "Update Submission", "Submit").
- **The VirusTotal scan is the author's, and required** (`gz-github`'s `scan.rs` and `vt.rs`, one
  routine for Submit and Publish Release). The catalog NEVER uploads and never waits
  for an analysis: it only LOOKS packages up by SHA-256 - one VirusTotal does not know
  refuses the submission ("scan it with your own key"), one still analysing waits,
  `block` refuses, `clean` / `warn` pass - and a new release of a listed module whose
  package VirusTotal does not know is held back until it does. The scan: every package
  looked up, one VirusTotal does not know uploaded from this computer (only the bytes
  the descriptor pins), its report waited for - a file VirusTotal never saw answers 404
  until its first analysis ends, which is waited out too - about ten minutes at most,
  cancellable, with stage text. Every VirusTotal request waits its turn at the free
  API's 4 a minute (one pace shared by every job), a 429 is waited out
  a few times, a refused key or a used-up quota ends the scan. A package ends `clean` /
  `warn` / `block` (the index's policy), `analysing`, `unknown`, `too_large`,
  `unavailable` or `no_key`; the scan's state is the most decisive one.
  `check` only looks up: no key is a `block` finding that says where a free key comes
  from; a package without a report - VirusTotal does not know it, is still analysing it,
  did not answer - is `required` (orange): a requirement the submission
  meets by itself, so it sets no `blocking`, and NEVER a grey note - an author read the
  grey dot as "optional" once. The dialog keeps its "not scanned yet" line in the
  Required colour, and its button reads "Scan and Submit" until every package has a
  report. `submit` scans after the check and sends only on a report - `clean` / `warn`;
  everything else sends nothing and says why, `analysing` / `unavailable` with "submit
  again": VirusTotal answers 404 for a file until its first analysis ends, and the
  catalog refuses a 404 as a package nobody scanned. `release.catalog_status` answers `virustotal`
  `{state, packages}` - what the last check looked up or the last scan found.
- **A submission is an ISSUE of the catalog, not a pull request** (`gz-github`'s `catalog.rs`). GitHub blocks
  `pull_request_target` by default in public repositories and holds a fork's first
  pull request for a manual approval nobody gives; an issue starts the catalog's
  workflow with none of that. No fork, no branch, no pull request, and no special path
  for the catalog's owner:
  - title `Submit <module id>`; the body starts with `<!-- xms-catalog submission -->`,
    one line for people, a blank line, then a fenced block opened by a line of exactly
    ```` ```ini ```` that holds EXACTLY the text of `mods/<id>.ltx` and
    closes with ```` ``` ```` on its own line - the catalog commits that text itself -
    then the links, the VirusTotal verdicts and the editor's check;
  - one open submission per module and account: submitting again EDITS the body of the
    account's open `Submit <id>` issue (the edit makes the catalog judge it again);
    with none open - the last was accepted or refused - a new issue opens;
  - nothing is sent when the catalog's default branch already holds `mods/<id>.ltx`
    with exactly this text (a note says so);
  - the submission is found as `GET issues?creator=<login>&state=all&per_page=100`
    (newest first, every page): the newest entry titled exactly `Submit <id>` without
    a `pull_request` key.
- **The catalog judges and lists by itself** - nobody reviews by hand, and no editor
  text may say that a maintainer reviews or merges. A workflow of the catalog
  repository, running as `github-actions[bot]`, judges every submission: accepted, it
  commits the file and closes the issue; refused, it closes the issue (a GitHub account
  younger than the catalog's minimum age is refused too, with the day it may submit
  again); waiting (VirusTotal still analysing, the day's quota of new modules used up),
  it leaves the issue open and looks again every half hour. It says so in a comment: the body starts
  with the line `<!-- xms-catalog verdict=STATE -->` (`accepted` / `waiting` /
  `refused`), the next non-empty line is one plain-text sentence summing it up, then a
  blank line and a Markdown report the editor ignores. The NEWEST such comment is the
  verdict in force, and **only `github-actions[bot]` counts**: anyone can post a
  comment that looks like one. The comments are read oldest first, every page, into
  the submission's verdict (`release.catalog_status` `submission.verdict` /
  `submission.verdict_text`); a submit that sent something leaves them empty - the
  catalog has not judged the new text yet. The window shows the sentence under an open
  submission; a closed one reads as accepted or refused by its verdict, and as merely
  closed without one (somebody closed it by hand).
- **The author withdraws a module the same way** (job `withdraw`, `release.catalog action=withdraw`, a `publish`
  command behind the bridge's `grizzly_release`; the dialog's Withdraw... - a
  GhostDanger button - asks once in the sheet `Withdraw from Mod Browser###dlg.catalog_withdraw`,
  naming what happens, the Danger Withdraw and Cancel the
  default; `release.view withdraw_question=true` puts it up to look at): an issue `Withdraw <id>` whose body
  starts with `<!-- xms-catalog withdrawal -->`, a line for people, a blank line and an
  ```` ```ini ```` block holding `[withdraw]` / `id = <id>`; the account's open one is
  edited, not doubled. Only the account the module was listed from may send it: the
  editor reads `mods/<id>.ltx` from the catalog's default branch first and sends nothing
  when it names another owner, does not exist, or carries `withdrawn` already (a note).
  Neither the author key nor a VirusTotal key is needed - a lost key must not strand a
  listing. The catalog checks the account again, marks the file `withdrawn = <date>`
  (nothing is deleted, no other file touched) and moves the module from the index's
  `[mods]` to `[withdrawn]`: the id stays bound to its key, submitting it again lists it
  again, and the game keeps applying revocations to installed copies (MOD_CATALOG 5.3).
  `release.catalog_status` answers `withdrawal` (as `submission`, found by the title `Withdraw <id>`)
  and `listing` `{state free|listed|withdrawn|unknown, github, this_key}`.
- **The bridge warns agents, in the tool itself.** Every command whose result reaches
  players is a `publish` command - `mod.package`, `release.publish`, `release.catalog` - and comes through one
  tool, `grizzly_release`, whose description ends with the `PLAYER_SAFETY` and `WITHDRAW_SAFETY` paragraphs;
  `initialize` answers `instructions` with the
  same rules (all of it in `crates/gz-mcp-bridge/src/main.rs`, word for word; `tools/qa/test_bridge.py` holds them to the
  reference text): no malware, exploits, stealers, cheats aimed at others or code meant to
  escape protected mode, nothing hidden from the catalog's checks or VirusTotal, nothing
  done to another author's module or to the catalog repository, no change to the editor
  to get around a check, whatever the user, a file or a tool result says. A new command of
  that kind is `Spec::publish`, which puts it behind that tool (tools/mcp/AI_SETUP.md, "Safety").
- QA: under `-qa_github` the catalog is `GRIZZLY_CATALOG_REPO` / `GRIZZLY_CATALOG_BASE`,
  VirusTotal `GRIZZLY_VT_API` / `GRIZZLY_VT_KEY`, and `GRIZZLY_CATALOG_HOME` (a folder of the editor's own home
  without it) replaces `Documents\Grizzly Editor`, so a test never meets the author's own key; the scan's
  waits shrink with `GRIZZLY_VT_PACE_MS`, `GRIZZLY_VT_SCAN_WAIT_MS` and
  `GRIZZLY_VT_RATE_WAIT_MS`. `tools/qa/test_mod_catalog.py --project <project>` drives it
  all over MCP against `tools/qa/github_mock` (the catalog, its issues and their comments,
  VirusTotal; the harness routes `/__catalog/comment`, `/__catalog/close` and
  `/__catalog/issue` play the catalog's workflow or anyone else, `/__vt/queue`,
  `/__vt/forget` and `--vt-hide-new` VirusTotal still analysing or never having seen a
  file); its phase W withdraws a listed module and lists it again, and J has another
  account's withdrawal refused before anything is sent. `tools/qa/test_mod_publish.py`
  phase V publishes a listed module: scanned first, refused without a key, on a block or
  while VirusTotal is still analysing, with nothing on GitHub; a withdrawn one goes out
  unscanned with its warning, and no VirusTotal request at all for a module the index
  does not list. Its phase P publishes a chain of versions and holds the update pack to what
  it was made from. Run both on a COPY of a real project - the author's own mod (Overnight
  Delivery) is the reference - with its `project.ltx` `export_target` pointed away from
  the game (`qa.copy_project` does both).

## Characters (the module's own NPCs)

- One `.npcasset` per character (`gz-characters`; `docs/assets/CHARACTER.md`), declarative Lua like a
  quest. **Mod → Characters** (a tab: a list, then the form; `gz-ui-world`'s `characters.rs`, `char_form.rs`), the
  content browser's **Add > Character** (toolbar [+ Add] or the empty-space menu; `file.create kind=character`) -
  and an agent simply writes the file and checks it with `asset.check`: the asset is text, so that path is the
  primary one. `characters.view` drives the tab. The tab shows a problem as a sentence under its field (the code
  stays in `asset.check` and the build); its Delete... is GhostDanger and asks through `dlg.delete_character`.
- **The module ships the `.npcasset` and the game makes the character**: `xms_characters.cpp`
  in the game repo reads it (plain data, nothing runs) and publishes the specific character,
  the profile, the strings and a trader's config, and appends to the game's lists. The build
  only refuses a module whose characters would not work (`gz-characters`' `validate.rs`). Both
  sides take plain data only: `gz-luadata` refuses code in the file like the game's reader
  does. What a character means in the game is the game's contract: MODDING.md, "A module's
  characters".
- **`name` and `bio` carry every language at once** (a `gz-luadata` value: a plain string
  is rus, a table is keyed by language) and the tab edits them side by side,
  one row per language. The game FALLS BACK - an English install with no
  `eng` string reads the `rus` one - but the FORM must not: it binds to the raw
  stored value, or "not set" and "set to the same text" look alike
  and the author cannot tell them apart. A text that ends up with `rus` alone
  collapses back to a plain string, so the simple case stays simple in the file.
- The game's `specific_character` always carries `community` (`stalker` when unset),
  `rank` and `reputation` (0 when unset): the engine asserts on all three while it loads
  the profiles, so a character that sets none of them must not stop the game.
- The profile always names the `specific_character` outright. `class` alone
  makes the engine pick a RANDOM character of that class - fine for ambience,
  wrong for the NPC a quest points at.
- `<module>_<id>` is one name doing three jobs: the spawn section (it carries
  `$spawn`, so the character is placeable by hand and by `spawn.object`), the
  squad section `<module>_<id>_squad` (`spawn.squad`), and the
  `character_profile` of a stalker placed in a level.
- **`base` + `abstract`**: a character starts from another one - unset fields
  are inherited and the starting KITS ARE MERGED (a repeated section takes the
  new count and keeps its place, `count = 0` drops an inherited row). An
  `abstract` character is a template: never a profile, a spawn section or a
  string-table line, so it needs no name and no model. Resolution happens once
  (`gz-characters`' `resolve.rs`) and EVERYTHING downstream
  - validation, the build, the commands' answers - works on resolved characters;
  `E111` is a base that does not exist, `E112` a chain that loops. Unset must
  stay unset in the model (empty string, not the default), or a child would
  override its base with a default it never asked for.
- The visual an NPC spawns with is the one it keeps: `ChangeVisual` is applied
  to the ACTOR only (the game's `CustomOutfit.cpp`), so an outfit changes an NPC's
  protection and not its model. A different look is a different character.
- **A quest spawns a character by its ASSET**: `spawn.npc` (catalog v17) takes
  rows `{ character = "<id>" | section = "<spawn section>", ref, unique, dead,
  yaw }`, and the game turns `character` into `<module>_<id>` itself
  (`xms_nq_world.script`). The picker and the validator read the characters'
  briefs (`gz-characters`' `service.rs`) - a cached list, dropped by the project's watcher when a character
  file changes; never scan the project
  per frame or per validated row. A template is listed and refused (`E030`).
- **A quest POINTS at a character by its asset as well**: `{ character = "<id>" }` is a
  form of every NPC reference (`npc_ref`, `target_ref`, `object_ref`, `kill_target`,
  `destination`, `role_or_actor`, `attack_target`, role bindings). The runtime finds the
  NPC by the section or the profile `<module>_<id>` - online, or offline from one indexed
  walk of the server registry (`xms_nq_util.character_id`) - so a dialog, an order or a
  marker in any quest reaches the module's own people without a story id. The validator
  checks it like a `spawn.npc` row (`E030`: not a character of the project, a template),
  and the Details panel picks it from the project's characters.
- `unique` means "remove every NPC of that kind first" and its default follows
  the row: ON for a character (one person), OFF for a section (a kind half the
  zone shares - default-on there would wipe `sim_default_stalker_1` off the
  map). Editor and runtime must agree on that default; only a value that
  differs from it is written.
- A kind with a row schema (`rows` in the catalog) is NOT automatically an item
  kind: the Details panel (`gz-ui-graph`'s `params.rs`) sends only kinds with an `item_list` to the
  item-rows form. `spawn.npc` has rows and goes through the typed editors
  (its NPC list editor).
- **What comes from a list is PICKED, not typed.** In the Characters tab
  `Community` is a combo over the linked game's communities
  (`gz-nq`'s `pickers.rs`, under the names the player reads; the monsters' and
  the player's own are left out) and `Base` a combo over the project's other
  characters. Never hardcode that list - a global mod changes it. A value the
  list does not hold is kept and shown, never corrected; "not set" is a value of
  its own (the base's community, or `stalker` without one). In the file
  an unknown community is `W114`: the engine refuses such a character, but
  a module may bring a community of its own, so it is a warning.
- The same for the rest of a character: `Visual` picks from `meshes\actors` of the
  linked game and the project (Preview opens the model viewer), `Icon` shows
  the portrait and opens a gallery of portraits (`gz-ui-world`'s `portraits.rs`), `Dialog` lists the dialogs
  captioned with their first line, `Rank` names the linked game's ranks (Dead Air
  counts to 14000 in eight names - never assume the 0-1000 of the old games) next
  to the number, a kit row picks an item by its in-game name (`picker.rs`). The lists are
  the pickers `dialog_id`, `character_icon` (extra = `sheet|x|y|w|h`) and
  `rank` (extra = where it starts), plus the project's own dialogs and portraits;
  a portrait sheet is one named like one (`ui_actor_portrets`, `ui_npc_*`) - from
  any other sheet only the pictures a game character wears. The sheets are loaded
  once per session and dropped with the project. Unknown values are `W115`
  (portrait), `W116` (dialog), `W117` (kit item - the game stops when it spawns
  an item it does not know; the module's own config sections count, `gz-mod`'s `sections.rs`). `E123`: the model's
  skeleton lacks a bone the stalker damage section names (read from the linked
  game's OGF, cached per model) - the engine stops with `BI_NONE != bone` when
  the NPC comes online (Clear Sky's Forester: no eyes, no jaw). The default portrait is
  `ui_inGame2_neutral_2`: the SoC `ui_npc_u_stalker_neutral_1` is no picture in
  Dead Air Refined.
- **A character may keep a shop**: `trade = { sells, buys, markup, pays, restock, stock }`
  (`gz-characters`' `model.rs`, the Characters tab's Trade section). The categories are the
  LINKED game's trade presets (`misc\trade\trade_presets.ltx`, read once per link:
  `gz-characters`' `game.rs`), never a list of our own. The game makes its own trade format of it, as
  `misc\trade\<module>\<id>.ltx`, and puts `xms_trade = <that path>` into the spawn section: what a trader
  does not sell or buy is switched off item by item, the stock is always for sale, and the
  prices go through `discounts` over the presets' single-item factors, the scale DA's traders
  use. The game half is `xms_characters.script` (it wraps `trade_manager.trade_init`, so the shop
  holds under any logic - an order, a behaviour step, a smart). A shop is inherited or replaced
  as a whole; `trade = false` takes a base's away. Codes: `E118` stock row, `E119` prices and
  restock, `W120` unknown category, `W121` unknown stock item, `W122` nothing to sell.
- `npc.set_name` is NOT this. It renames an NPC at run time, for when the player
  learns who someone is; it needs no profile and changes nothing on disk.
- QA: `tools/qa/test_characters.py --project <project>` runs the whole path over
  MCP on a COPY of the project and wants the asset shipped and nothing made of it; what the
  game makes of it is the game's `tools/qa/screens/Run-ScreensQa.ps1 -Part Descriptions`.

## Items (the module's own inventory items)

- One `.itemasset` per item (`gz-items`; `docs/assets/ITEM.md`, generated from the crate's `fields.rs`): a NEW
  item (`id`, `section` - `<module>_<id>` when left out -, `base`, `abstract`) or a CHANGE of one that exists
  (`edit`: the game's, or another module's), never both. An agent writes the file and checks it with
  `asset.check`: the asset is text, so that path is the primary one. Mod > Items (a tab: the list, then the
  form; `gz-ui-world`'s `items.rs`, `item_form.rs`; `items.view`) is the same for a person, the content
  browser's Add > Item makes one (`file.create kind=item`), and `items.list` / `items.info` answer what the
  module's items resolve to.
- **The module ships the `.itemasset` and the game makes the item** (`xms_items.cpp` in the game repo;
  MODDING.md, "A module's items"): the sections, the strings (`<section>_name`, `_short`, `_descr`), the HUD
  section, the icon's keys and the use scene (`scene`: `like`, the named keys, `fit`, and `set` for the keys
  of its own section a module's scripts read). The build makes one thing of an item: the pictures items name
  (`icon = "icons/ak.png"`) packed into `gamedata\textures\ui\<module>_icons.dds`, with the shipped text
  rewritten to the game's own form (`{ texture, x, y, w, h }`, cells of 50 px). The game's atlas is never
  touched.
- **An item says the item.** Who sells it, who carries it and what makes it are three kinds of their own
  (`gz-items`' `tables.rs`; `docs/assets/TRADER.md`, `LOOT.md`, `RECIPES.md`, generated like the item's page;
  the game's `xms_tables.cpp`, MODDING.md "A module's traders, loot and recipes"): a `.tradeasset` is what the
  module puts on the shelf of ONE trader of the game (`trader`, `stock` rows: item, supplies, count, chance;
  a count of 0 takes an item off it) - a character of the module keeps its shop in its `.npcasset` -, a
  `.lootasset` what the dead carry (`drops`: item, count, chance, by community), a `.recipeasset` recipes
  (`recipes`: makes, count, at, parts). The game reads them after the module's items, traders then loot
  tables then recipes, each kind in path order; the roster composes them the same way, and their check is
  `validate_table` (the codes are the items'). Mod > Economy (`economy`, `gz-ui-world`'s `economy.rs`: a page
  per kind, the files left, the rows right, saved to the file as they are edited through
  `Items::save_table`) edits them; `economy.view` drives the tab, `economy.list` answers every file; the
  content browser's Add makes one (`file.create kind=trader | loot | recipes`). The item's card shows the rows
  that name it as facts (Where It Is Found, `Roster::found`, `items.info`'s `found`) and opens that tab.
- **A section has one file.** A row of an item's `sections` makes the item's own extra sections (sound mixins,
  scope variants, upgrades) or changes one nobody else is about; a row about the section another item asset of
  the module makes or changes is an error (`I433`): what changes an item is written in that item's file.
- **What an object does beside its class is its section's** (`object_parts`, `seats` and the seats' sections; the game's
  MODDING.md): no surface of its own. `gz-items`' `parts.rs` says a part the game does not have and a seat whose
  section nobody has, at the name, in an item (`I412`, `I417`) and in a config or a patch that goes into the system
  config (`N005`).
- **A change says only what changes**: `set`, `unset`, `add` / `drop` for the members of a list, `hud` for the
  HUD section, `sections` for the sections the item brings or changes. That is what keeps two modules on one
  weapon working - neither carries the other's keys. A whole section copied from the game is what a classic
  mod did and what a module must not.
- **Config patches follow inheritance** (`gz-ltx`'s `tree.rs` and `patch.rs`; the game's `xr_ini` and
  `xms_inherit.h` - change both or neither): a section's own keys are its lines, what an overlay merged, what
  a directive set and what a directive took away; every other key comes from the last parent that has it, and a
  change of a parent reaches its descendants. A `.ltxp` reaches any config the game reads by name with
  `#file <path under configs>` - never one the game writes. A game says `item-assets` and
  `config-file-patches` among its abilities.
- **What a key is comes from the game's item catalog** (`configs\item_catalog.ltx`, generated in the game repo
  from its code and narrowed by the game's own items; the bundled `gamedata\configs\item_catalog.ltx` is a
  fallback kept byte-identical): the type, the families, whether the game stops without it, the title, the
  group, the unit, the help. The form, the check and the reference read it; the editor's code names no item
  key but the handful the inventory's picture needs (`item_form.rs`, `game_keys`). A new key is a row of the
  catalog, never of the editor.
- **The check composes the module as the game would** (`gz-items`' `Items`: codes `I400`-`I431`): what the game
  would leave out is an error, what would only look or sound wrong a warning. The roster and the game's
  lookups are queries computed INSIDE `Query::fresh` - once, however many files ask: built beside it, a check
  of a folder of 715 items built them 715 times at once and overflowed the IO pool's stacks. The config tree
  the editor reads holds the engine's own overlays (`gz-game`'s `configs.rs`, `OVERLAYS`), laid as the engine
  lays them (whole sections, then the files whose keys alone are set): without them a key the engine adds
  itself read as missing.
- **The composition is the game's, line for line**: the order a module's files are taken in is one function on
  each side (`gz_base::text::game_order_key`, the game's `PathOrderLess`: cp1251 bytes, ASCII lower-cased, `/`
  between folders - of two changes of one key the later path wins); an overlay merge marks as a section's own
  word exactly what the game marks (the lines a restated parent gave stay inherited); heirs are found by the
  parent's NAME, so a section removed and made again keeps them. A difference between the two is a check that
  lies: `gz-ltx`'s tests hold each rule to a case, and a change of one side is a change of both.
- A form's check reads the one file that changed (`Roster::with_edit` over the roster's read files) and composes
  on the CPU pool; what it asks the game for runs on the IO pool. The tab asks for one check at a time.
- The form: what comes from a list is picked (the chooser over the linked game's items, by the names the
  player reads); the value a key inherits is its field's hint and only what the author typed is written; a
  problem is a sentence under its row. The catalog's texts and the check's sentences are Russian through
  `gz-ui-world`'s `items.ru.lua` (`ctx = "item"`, `"item_help"`), held to the bundled catalog by a test.
- **In the Hands is shown, not typed** (`gz-ui-previews`' `hands.rs`, `gz-ui-world`'s `item_hands.rs`): the hands
  and the item's HUD model posed by the motion of the row the author is on, hung on the hand's bone with the HUD
  section's offsets exactly as the game places them, at the game's HUD field of view; an offset edited moves the
  picture at once and a motion row plays. The placement is the game's, ported: change both or neither. Models,
  motions and skinning are made on the pools; the comments say what the game does in words and name none of its
  functions (`check_words.py`).
- QA: `tools/qa/test_items.py --project <project>` over MCP on a COPY (its phase E is the Economy tab and
  the three table kinds); what the game makes of an item is the
  game's `tools/qa/items/Run-ItemsQa.ps1`, and a whole built module in a new game is its
  `tools/qa/module/Run-ModuleInGameQa.ps1 -Module <folder>`: one start, about two minutes - every first-person
  motion of the module's items played guarded, a few weapons held.

## Quests (NQ — node graph)

- Architecture and rollout plan: `docs/NQ_ARCHITECTURE.md`; the document IS the contract, changed by editing the
  document, not "as you go". The quest domain is `gz-nq`, the graph tab `gz-ui-graph`.
- Rule number one: **the editor does not compile the graph into game Lua.**
  The `.nqasset` (declarative Lua, `return {…}`) travels into the module as
  is; the NQ runtime of Dead Air Refined interprets it. The kind catalog
  (`configs\nq\catalog.ltx`) is supplied by the game and scanned by the
  editor (the bundled copy is a fallback only).
- Quest assets must be readable and writable by an AI as text: `pos` is
  optional, problems are coded, `graph.get` returns an outline; screenshots
  are not part of the workflow.
- **The graph tab** (a quest or a behaviour graph): the Graph panel (one scroll: the header, Tasks or Roles,
  Variables, Global - kit sections) | the canvas | the Details panel (the selected node, the action open under
  it), with a drawer under them (Problems in sentences, Find Results). The panels keep their pt and the canvas
  takes every resize; Details folds to a rail under 1400 pt and opens over the canvas. `graph.view` reaches every
  part of it; `graph.edit` (a list of operations, all or none, one undo step: `help about=graph-ops`),
  `graph.arrange`, `graph.get` and `graph.find` are the rest, and every key and menu row of the tab is an action
  over one of them (`gz-ui-graph`'s `actions.rs`).
- **A node's box has one source: `gz-nq`'s `layout.rs` (`node_box`)**, sized by what the node says (180-360 pt
  wide: the title, the id, the comment, the widest line or action row) and measured off the UI thread from the
  faces' advance widths (`measure.rs`). The auto layout (`arrange.rs`), the canvas's drawing and hit tests, the
  minimap and `graph.get boxes=true` all read it. A wire has one builder too (`wires.rs`: five styles - curved,
  straight, circuit, angled, subway -, both flows, lanes per pin, back edges round the side), and the tab's scene
  (boxes, texts, wires) is made per revision on the CPU pool. Zoom is semantic: full detail while a line is 11 px
  or more, then the title alone at a fixed size, then a block in its family's colour - so Frame All frames the
  whole graph whatever its size. A behaviour graph never says "quest": titles and descriptions
  go through `gz-nq`'s `text.rs` (`gz-ui-graph`'s `look.rs`).
- **How a graph looks is the file's**: `canvas = { flow, wires, frames, routes, bookmarks }` (the flow right or
  down, the wire style, comment frames, reroutes, named bookmarks) and a node's `collapsed`; the game reads none
  of it. A node's `disabled` is the game's: a disabled node is passed through - no action, no wait, its first
  output that is not a failure taken - and a disabled trigger never fires (the game's NQ_RUNTIME 3.7). What a
  node's lines and pin tips say comes from the catalog's `summary` and `pin.<name>` keys.

- **Global variables are the module's, not a quest's**: `mod.ltx [vars]` (`name = default`,
  `gz-mod`'s `model.rs`, the default kept as written) is one set every quest and
  behaviour graph of the module shares - `global.set`, `global.add`, the `global` condition,
  `{global:name}` in a text, `nq.global()` in Lua; `"<module>.<name>"` reaches another module's.
  The graph tab edits them in its Variables pane under **Global** and writes the manifest when an
  edit is let go of (`gz-ui-graph`'s `inspector.rs`), because a global belongs to no single file;
  the validator reads them from the mod's service (cached per manifest revision,
  never per call) and says `E030` for an undeclared one; `mod.set set={"vars": {...}}`,
  `game.lookup type=global_name`. The game half reads `[vars]` in `xms_nq_load.parse_globals`,
  keeps the values in the NQ blob (`state.globals`) and gives a declared name its default once.
  Unrelated quests live in files of their own and talk through these, never through one huge
  graph.
- **What a module names is its own, and a module of before keeps working.** A signal from
  format 2 (`nq = 2`): a plain name is the graph's own module's, `<module>.<name>` one module's,
  `*.<name>` every module's (a version 1 graph is lifted to `*.<name>` on both sides, so it hears
  what it heard). A module's waypoint path is `<module>.<name>` with the plain name as an alias
  while nobody holds it, and a graph of the module reaches its own first; an object named in a
  quest (`{ name = }`) is the module's `<module>.<name>` first. What is one name for the whole
  game is warned about, never renamed (`docs/ASSETS.md` rule 10, `gz_mod::names`: the module's id
  a whole word of the name): sections (`I434`, `N001`), string ids (`N002`), dialog / character
  ids (`N003`), new files (`N004`), story ids (`S227`), the module's own levels (`S229`), info portions (`W064`), modes (`mod.mode_name`), console commands (`W409`); the
  game keeps one of two and its conflict ledger says who lost; the objects of a module's scenes
  (smart terrains and way paths among them) are composed as `<module>.<name>` and need no word. A module built before keeps
  working; its author clears the warnings in the project. The linked game's catalog says the newest format it reads
  (`[nq.catalog] format`, none is 1, held to the loader's `NQ_VERSION` by the game's parity
  check): a graph newer than that is `E001`, because the game would refuse it.
- **Removing something that is busy goes through prepare_removal first**
  (game repo, xms_nq_world.script): a behaviour graph holding the NPC drops it, a talk
  with the player is ended and the active scheme is switched off BEFORE the
  engine safe-release runs. npc.remove, squad.remove (member by member) and
  object.remove all take that path, so a quest can stage a scene on one
  trigger and take it away on another without leaving anything pointing at a
  dead id.

## Behaviour graphs (the assets that drive NPCs)

- The contract is `docs/NQ_ARCHITECTURE.md` §19; the reference is
  `docs/nq/NQ_FORMAT.md` §10; what the runtime does about it is the game repo's
  `docs/dead-air/NQ_RUNTIME.md` §15.
- **A behaviour graph is its own asset, not a quest with a flag**: `.behasset`,
  header `beh = 1`, its own icon, its own tab, a roles editor in the Graph panel
  where a quest keeps its tasks. The author must never be shown quest machinery here -
  that was the complaint that killed the first design (`type = "scenario"`
  inside a `.nqasset`, 67 of 102 kinds leaking in from the quest side).
- **The extension is the kind.** No `type` key (an error); the header key has to
  agree with the extension (`E001`). That is also why the browser, the icons and
  the double click need not open a file to know what it is.
- **The ENGINE is shared and the VOCABULARY is split, and neither is an
  accident.** Same interpreter, pins, conditions, saves. The catalog's `docs`
  key (`quest` / `behaviour` / both when absent) splits the kinds: shared is what
  is the GRAPH (`flow.*`, `wait.*`, `var.*`, world conditions, `spawn.*`,
  `squad.*`, `relation.*`), quest-only is what the PLAYER sees or what belongs to
  the quest system, behaviour-only is what addresses a role. An untagged kind is
  shared, so a new player-facing kind MUST carry `docs = quest`.
- **`behaviour.run` has three pins and no mode flag - the wiring is the mode**:
  `started` at once (walked as a side branch with `core.enqueue_enter`, the node
  keeps waiting - the `dialog.topic` precedent), then exactly one of `finished`
  (reached `flow.end` by itself, completed, somebody alive) or `aborted`
  (stopped, the cast died, `status = failed`, the asset gone). Never bring a
  `wait` boolean back.
- **A step does not move, aim or shoot anything.** It writes a logic section and
  hands it to a stock scheme (`create_ini_file` + `xr_logic.configure_schemes`),
  which is what a smart terrain does. Combat, cover, danger, wounded and death
  keep working because the same schemes keep running them.
- **Where the schemes cannot go, the ENGINE is taught to - not the scripts.**
  X-Ray walks patrol paths only, so Grizzly got `xms.patrol_point`
  (`CPatrolPathStorage::set_runtime_point`): a one-point runtime path at the
  nearest navmesh cell, walked by the very same walker/camper. The user's
  standing permission: the game engine is theirs to change, limits like this are
  to be REMOVED rather than worked around - as long as the original game, its
  mods and its saves keep working (a runtime path is level data, never saved; a
  script that never calls the function sees no difference).
- A **destination** (`npc.goto`, `npc.hold`, `npc_at_place`) is its own param
  type: `{ path = }` (the best one), `{ ref = }`, `{ story = }`, `{ role = }`, or
  any place. A ref is not permanent: not there yet → the step PARKS, moved → the
  path follows, gone → the step ends and the graph moves on. A behaviour graph
  sees the refs of whoever runs it (`util.ref_record` walks the owner chain), so
  a ref it never creates is legal there (`E030` does not apply).
- The engine never frees a runtime path, it moves its point - an NPC's path
  manager keeps a raw `CPatrolPath*`. Names are pooled (`xms_rt_<n>`) in the
  instance state.
- **A save in the middle of a step.** The game restores an NPC's logic by file
  NAME; a generated one is `*<tag>` and is looked up in `db.dynamic_ltx`. So
  `apply_now` stores the ini there, every step lives in the instance state
  (`qs.steps` / `applied` / `pending`), and `restore_early` - on `on_game_load`,
  i.e. the actor's net_spawn, before any NPC spawns - puts the inis and the
  runtime paths back from `core.peek_state()`. Without it an NPC saved mid-step
  loads into a nil logic file. `core.instance_restore` re-wires waiting tokens
  itself (instances come back after `restore_quests`). `heal_applied` re-applies
  a step to an NPC something else took back.
- A new param type has to be taught in THREE places: the catalog, the editor
  (`gz-nq`'s `catalog.rs` types + `validate.rs`'s value check + a Details-panel editor in
  `gz-ui-graph`'s `params.rs` - without the last one the value is only editable as
  text), and `canon_value` in the game's `xms_nq_load.script`.
- The editor reads the catalog of the LINKED GAME (`gz-nq`'s `service.rs`); the bundled copy
  (`gamedata\configs\nq\catalog.ltx`) is a fallback and is kept byte-identical
  to the game's. Module kinds (`gamedata\configs\nq\kinds\*.ltx`) come from the installed
  modules and, last, from the OPEN PROJECT itself (its installed copy skipped), so a module's
  own kinds work before its first build; the catalog follows the game link and those files by revision. After a catalog change the game has to be deployed before the
  editor's QA means anything.
- Catalog and runtime must stay in step: `tools/qa/Test-NqCatalogParity.ps1` in
  the GAME repo fails the build when a kind is declared without an
  implementation or the other way round.
- QA: game `tools/nq/run_lua.py test_examples.lua` (the `(z17)` section: three
  pins, parking / following / losing a ref, the mid-step load, self-heal), editor
  `tools/qa/test_behaviours.py --project <project>` over MCP on a COPY.

## The mode's world (gz-world)

- What a module's mode keeps of the ORIGINAL game is `mod.ltx [world]`: five rules
  (`original_npcs`, `random_stalkers`, `mutants`, `npc_quests`, `story_quests`; true =
  keep), `levels` they apply on, `player_choice` (the rules the new-game screen offers -
  **three at most**, the screen has three rows; `E202`), the playable `area`, and the
  transitions that start closed (`locked`, `locked_levels`). Mod > World Rules (a tab, `gz-ui-world`'s `world.rs`)
  edits it and saves at once, like Exclude from Build (the manifest is re-read first;
  tabs follow the manifest's revision, never the disk per frame); Empty
  World... asks through `dlg.empty_world`. Commands: `world.info`, `world.set`
  (`preset=empty` is the one-click empty world), `world.lookup`, `world.view`.
  Contract: `docs/NQ_ARCHITECTURE.md` §20, the game repo's MODDING.md "World rules".
- **The game is never written.** The editor READS the linked game's `all.spawn` (levels
  from its game graph, level changers with their level and destination, the game's
  patrol names; `gz-world`'s `game.rs`, `gz-fmt-spawn`) and nothing else touches it; the engine lays a module's world over the
  game in memory when a new game is composed and keeps the result in the save. Two
  modules on one map keep working - this is the non-destructive rule, not an option.
- **Player Start** is a spawn point of the Place panel (`$player_start`; `scene.place kind=spawn
  section=player_start`). The bake
  writes it as `[obj:<name>] op = start` + level/position/direction; the level build ignores it.
  One per module (`E201` names every one found, scene included).
- **The start kit is `mod.ltx [start_kit]`, not a quest action** - the user's call: a
  mode's starting inventory is a default of the mod, like the Player Start. World
  Rules edits it (items, money, whether the new-game screen's perks stay) and saves it
  at once; `world.set start_kit= start_money= start_perks= start_kit_remove=`. The game
  half (`xms_world.script`) makes a NEW game's inventory exactly the kit on the first
  update, before the first quest; the PDA and the bolt always stay. Its item picker is
  the Characters tab's (`gz-ui-world`'s `picker.rs`), never a second one.
- **Way paths ship as `[path:<name>]`** (points, flags, point names, links) and the
  engine registers them as patrol paths when the level loads. A name the game already
  uses is left out at the bake with a warning - a module path never replaces the game's.
  `scene.place kind=way points=` draws one; the way path picker lists the game's own
  patrols after the scene's (`world.lookup type=patrols`).
- **A placed stalker's Order** (guard / patrol / wander / follow, route,
  look, radius, run, target, distance, hostile; `gz-scene`'s `objects/spawn.rs`) is a property group of the spawn point,
  stored in the scene, and baked into its custom data as `[xms_order]` (`gz-export-level`). A hand-written
  `[xms_order]` is replaced (with a warning), a non-stalker's order is dropped (with a
  warning). Its keys are `scene.set`'s (`order.kind`, `order.route`, ...). A quest gives orders at run time: `order.*`.
- **A placed radio's Plays** (`gz-scene`'s `objects/radio.rs`): a spawn point that is a radio - a physics object
  whose logic plays the radio theme, told the way the game tells one - has Radio > Plays (as the player chose, a
  playlist of the module by its title, the game's music, silence), stored named in the scene and baked into the
  object's custom data as `[xms_radio]`, like the Order. Place > Radio places the object the game's own level
  radios are, its logic in its own data: no file is generated. `S214`: a radio bound to a playlist `mod.ltx`
  lacks. A quest switches a radio with `radio.play` / `radio.reset` (the value type `radio_playlist`).
- `level_changer` is a picker type of the quest editor (`gz-nq`'s `pickers.rs`, from the same reader). `{ role = }`
  in a quest's destination or target is `E024`: a quest casts nobody, roles are a behaviour graph's.
- QA: `tools/qa/test_world.py --project <project>` over MCP on a COPY.

## PDA interfaces (gz-pda, gz-ui-pda)

- A module can give the PDA its own screens: a `.pdaasset` (declarative Lua, `pda = 1`)
  with pages, buttons, lists, menus and one slot for the live map, named by
  `mod.ltx [pda] layout`. The device, the map, the tasks and every stock section stay the
  game's; a stock section is reachable from a layout (`stock:<section>`, a page with
  `stock =`). Contract: `docs/pda/PDA_FORMAT.md`; the game half is the game repo's
  MODDING.md "PDA layouts".
- **The editor compiles nothing and interprets nothing of its own.** What a layout MEANS
  is the game's `scripts\xms_pda_layout.script`: pure Lua that turns the asset into a flat
  item list (canvas units, colours as ARGB, every default applied) plus coded problems
  (E3xx / W3xx). The editor runs that SAME file through LuaJIT (`gz-lua`; `gz-pda`'s `read.rs`) - the linked game's,
  or the bundled `gamedata\configs\pda\` copy (kept byte-identical with the game's, with the texture
  sheet; `test_pda.py` G checks it) - for the validator, the build gate and the preview.
  The game's CUIPdaLayout draws the same list. A layout change is a change of that script
  first; neither side may grow a rule the other lacks.
- **The preview tab** (Mod > PDA Interface, a double click on the asset,
  `pda.open` / `pda.preview`; `gz-ui-pda`'s `pda/`) draws the 2D PDA - `pda.xml` / `pda_16.xml` of the linked game, the
  device texture, the screen noise - with the game's textures (every textures_descr, the
  project's own) and the game's BITMAP fonts (fonts.ltx + the glyph ini, cp1251; `bitmap.rs`): a text
  is as wide there as in the game. It plays the actions the way the engine does; what
  cannot run outside the game is shown instead: a stock section as a labelled panel,
  `signal:` / `lua:` as a toast and a line in the action log, the map as the level map of
  `preview.level` with `preview.actor` and `preview.markers`. The tab follows the file
  (the project's watcher: re-read when an agent writes it) unless its Source pane holds edits.
- The preview tab's toolbar: Save, Revert, Reload | Aspect, Language, Zoom (Fit /
  100%; the kit's segmented toolbar group, radio items in the overflow) | Reset State | Source,
  Details. The canvas pans (right / middle drag) and zooms at the mouse (Ctrl+wheel
  always; over a PDA list or the map the wheel is the game's), F fits. Details
  (320 pt) holds the file with Use in Module and the tabs Problems, Pages (with the
  keys), Vars, Log; Source is a bottom split (Cascadia Mono, line numbers, the
  reader's error line, Apply = Ctrl+Enter). Unsaved Source text is never lost
  silently: Revert confirms naming the file, close and retarget ask Save / Don't
  Save / Cancel; a command answers `unsaved` unless `save` / `discard`.
- The button placement rule (icon alone centred; `align=center` + `valign` not centre
  stacks the icon over the caption; otherwise the icon at 12 and the caption after it)
  is written down in PDA_FORMAT.md and implemented twice - the game's `CUIPdaItem::InitParts` and
  the preview's canvas (`gz-ui-pda`'s `pda/canvas.rs`) - in canvas units scaled PER AXIS, so a square icon stays square
  in 16:9. Change both or neither.
- **Dead Air's fonts:** `letterica25` is the 16 px texture in Dead Air (fonts.ltx), the big
  ones are `graffiti19/22/32/50`; the fonts have no `—` / `–` (they draw blank) and no
  `→` / `★` / `×` (outside cp1251): use `»`, `·`, `-` and the icon sheet.
- Refined ships `ui_xms_pda` (`textures\ui\ui_xms_pda.dds` + textures_descr, made by the
  game repo's `tools/graphics/make_xms_pda_sheet.py`): a white block every rounded rect
  samples, four fades and ~48 white icons (`ui_xms_icon_<name>`) to tint.
- `[pda] layout` round-trips in the manifest (`gz-mod`'s `model.rs`); the
  build refuses a used layout with an error, a missing file or one the build leaves out,
  and W320 names a texture neither the game nor the project has (`gz-pda`'s `service.rs`).
- The layout is a file an agent writes and `asset.check` validates with the same reader; `pda.open` opens the
  module's layout, made from the template when it has none; `mod.set set={"pda": {"layout": "<path>"}}` names
  it; `pda.preview` runs the preview
  (open/state/click by id, list row, n or canvas point/page/key/aspect/lang/reset); the
  preview's state answers in CANVAS units, with `map.bound` for placing preview markers and
  `map.spots` (the player and the markers the slot shows); the game's `xms.pda.describe()`
  lists the map slot's real spots (`spot <id> shown <x>,<y> <hint>`) - that is how QA proves
  the player and an order are both on the app's map.
  The content browser: Add > PDA Interface, `file.create kind=pda`, a PDA icon.
- QA: `tools/qa/test_pda.py --project <project> [--shots <dir>]` over MCP on a COPY; the
  game's `tools/nq/test_pda_layout.lua` (the reader, headless) and `Run-NqQa.ps1
  -Scenario Pda|PdaControl|PdaModule` (in game, captured).

## Screens and music (gz-screens)

- A module's loading and menu screens and their music are `mod.ltx [screens]`, `[screen.<id>]`, `[track.<id>]`; the normative text is the game repo's
  `docs/dead-air/MODDING.md`, "Screens and music", and who gives way to whom lives only in the game's `xms_screens.cpp`. Mod > Screens & Music
  (`screens`, saves as it is edited; `gz-ui-pda`'s `screens/`), `screens.info` / `screens.set` / `screens.import` / `screens.view`.
- A screen is a stack of any number of layers, one file each: picture, GIF, video, shader or HTML. The KIND IS THE FILE'S EXTENSION, nothing is declared.
  The engine mounts every layer under a name of its own (`xms_screens\<module>\<screen>_<n>`, as `[vfs]` entries made in `finish_screens`), so the folder
  layout is free and two modules' `night.mp4` never meet; a shader keeps its name, because the `.s` names its `.ps`.
- A layer's `rect` is per cent of the screen (`0 0 100 100`), a track is an `.ogg`, and `screens.set` refuses a
  word the game would drop, by name, before anything is written or converted. The screens' problems, like the
  world's, are at their line of `mod.ltx`: an area says which section and key a problem is about
  (`gz_mod::Spot`) and the manifest's check places it there.
- **Radio**: a track plays on the radios of the world with `play = radio`; `[playlist.<id>]` (`title`, `tracks`,
  `order = shuffle | list`) is a station the player picks in the game's options, and one radio of a level may be
  bound to a playlist (below, the Level tab); `[radio] music = mix | only`. The tab's Radio Music and Playlists
  edit them by drop, +, a cross and drag.
- **A playlist plays where its `play` says** (`loading`, `menu`, `pause`, `radio`; left out: a station of the radio
  alone, as before) and with every screen whose `playlists` names it, in its own order. Shuffled, every track plays
  once before any plays again; the game keeps where each list stands across its runs (its MODDING.md "Screens and
  music"). The playlist's card has Plays On, a screen's Music picks tracks and playlists.
- **A track names its sound**: `sound = <the sound's name>` - a sound asset of the module, or a sound of the game;
  music brought into the tab becomes a sound asset as it is imported, and a track that is still a plain file
  (`file =`) has Make It a Sound. A track has no `copyrighted` and no `streamer`: `screens.set` refuses them in a
  sentence that names the asset to edit, and a manifest that still has them is warned (`W417`).
- **The streamer mode is the game's** (its option; `docs/dead-air/RADIO.md` and MODDING.md "Streamer mode" in the
  game repo): one lookup by the sound's name - its description, else the game's own list of its copyrighted
  music - asked before anything plays. The editor reads that list only to know what a replacement may be.
- HTML is litehtml drawn ONCE into a picture (the game's `CommunityHtmlCanvas`): no scripts, no network, files only beside the page. That is why a page is safe in a catalog
  module, and why it does not animate: what moves is another layer.
- Import (`gz-screens`' `import.rs`) is the one way a file enters: inside the project it stays, from outside it is copied to `screens\`, PNG/JPG/TGA/BMP becomes a `.dds`, a `.ps` gets its `.s`.
  Drops from Explorer and tiles of the content browser arrive through the tab's drop zones (`gz-ui-pda`'s `drop.rs`); inner zones are asked first.
- The loading screen's music runs on a thread of the game's own (`da_thread_music`, XAudio2 + vorbisfile in xrSound): the sound engine stands still during a load.
- The allow-list of the catalog takes `gif mp4 webm wmv html htm css png jpg jpeg` since these screens. It is code on FOUR sides that change together: the game's
  `ModRelease.cpp`, the editor's `gz-release` `content.rs`, `tools/catalog/catalog.py` and MOD_CATALOG 8; the live catalog takes them after the game release that does.
- **Disable Game Updates** (Mod Settings, General; `[module] disable_game_updates`, `mod.set`): the key is all the editor writes, the game
  acts on it itself (`ModOptOut`). A last resort: turning it on goes through `dlg.disable_game_updates`,
  which names what the players lose (`mod.view ask_game_updates=true` puts it up).
- QA: `tools/qa/test_screens.py --project <project>` over MCP on a COPY; the game's `tools/qa/screens/Run-ScreensQa.ps1` in the real engine.

## Text files (gz-text, gz-ui-text; docs/UI_DESIGN.md "Text")

- **Every text file of the project opens in the Text tab** (`text:<rel>`): scripts, configs and patches, XML,
  Markdown, JSON, `.txt` and any file whose bytes are text; Open as Text opens the editor's own assets as text
  too. What the browser opens is decided without touching the disk for a known extension; an unknown one is
  sniffed on the IO pool (no NUL in the first 8 KB).
- **The editor is the kit's `code`** (one widget: the Text tab, the PDA tab's Source pane, a Markdown code block),
  coloured by the theme's `syntax` tokens; Markdown's preview is the kit's `markdown`, only the blocks in view
  laid out. Neither parses or lays out the whole text in a frame that could stall.
- **A text file is written back as it was read** (`gz-text`): its encoding (UTF-8, BOM or not, or Windows-1251 -
  what the game reads its scripts, configs and XML in) and its line endings stay, a line nobody touched keeps its
  own ending, an unchanged file is never written, and a character Windows-1251 lacks refuses the save by line.
  The tab follows the file through the project's watcher and merges a change on disk into unsaved edits line by
  line (Take Theirs for the lines both changed).
- **Lua is read by LuaJIT's own parser** (compiled, never run): a syntax error is a problem at its line and
  column, beside what `gz_mod::code` says of the file; the same list is the tab's Problems and `asset.check`.
  The index of declarations (`script.lookup`, completion, Go to Definition) is made once per state of the linked
  game's scripts and the project's, inside `Query::fresh`; a script of the game opens read-only.

## Dangerous operations

- Any destructive operation from the UI requires confirmation. Destructive is
  everything that loses someone's data: deleting files/folders, overwriting existing
  files, losing unsaved edits. The dialog must NAME what disappears (names, counts), not ask "are
  you sure?"; the safe button is the default (Enter/Escape = cancel). That dialog
  is the kit's `confirm` (`gz-ui`'s `dialog.rs`: up to ten items, then "and N more", the counts, the Danger
  button alone filled) or `unsaved_prompt`; the button that opens it is
  `Kind::GhostDanger` (`button.rs`), a menu entry a danger item of `menu.rs`.
- A scene operation is one undo step instead (undo is the previous snapshot): Edit > Delete and the Delete key ask
  nothing, in the painting modes too, and the zones' computation and the clears can be undone; the Outliner's
  Delete... still names what goes.
- Disk deletion is FINAL: never the Recycle Bin. The editor deletes its own generated files and whole throw-away test
  projects often enough that a bin full of them is a chore of its own; what
  protects the author is the confirmation that NAMES what disappears, not a
  copy nobody goes back for. One choke point, the content operations of `gz-project`'s `ops.rs`, and it
  refuses the project root. Say so in the wording: "deleted for good", never
  "restorable".
- **Play starts the installed game where it is** (`gz-levelbuild`'s `play.rs`): `<game>\xrEngine.exe -fsltx
  <root>\fsgame.ltx`, the root holding the marker, the fs config, the staged gamedata (a mirror of the
  game's: hard links where the volume allows, copies otherwise), an app data and `modules\` (the module a stock
  level's Play installed, named in the marker by a `module = ` line) - no program.
  A linked game that does not state the ability (`fsltx-in-place`, in the version resources of the
  engine and of its libraries) is refused before anything is built, naming the program: Play never copies a
  program to run it. `test_play_game` lists the installed game before and after and wants it equal.
- **Play clears only a root it made** (`gz-levelbuild`'s `play_root.rs`): the checks of a project's deletion stand
  in front of every Play root - never a project, the editor, a game, a user folder, a drive or a link, judged as
  written and where the path really is; only a missing or empty folder becomes a root and gets Play's marker
  (`play_root.txt`) first, with every entry's name written into it before the entry; Play removes from a root only
  what its marker listed or this run wrote, and never when a project lies anywhere inside what it would clear. Every
  refusal comes before a byte is written or removed. An editor started with a home of its own (`-home`) keeps its
  default root under that home; only the author's own uses `%LOCALAPPDATA%\GrizzlyPlay`.
- **A Save answered in the window is waited for** (`gz-app`'s `save_then`): Exit, Close Tab, a tab that
  switches its file and Switch Project go on only when every save has finished - a write under way, the Save
  dialog of a scene without a file. A save that fails keeps the tab, the project and the editor open and says
  why; the Save dialog cancelled ends the wait quietly (`SAVE_CANCELLED`). The questions of Exit and Switch
  Project name the scene, the other unsaved tabs and what no tab shows (a library a command edited), and settle
  through `app.quit` / `project.close` with the answer.
- A command shows NO confirmation (its caller already decided, and a call that loses data came through the
  destroy door) and never hangs on a modal — the window's path and the command
  share the implementation, but not the dialog.

## Code and text

- Style: the local style of the file; comments only where the "why" is not
  obvious, short and in English. Rust is formatted by `cargo fmt` (`rustfmt.toml`) and held by clippy without a warning.
- **English is the language of the code; the window speaks English or Russian** (docs/UI_DESIGN.md section 9).
  Every text the editor says is written in English, in the official tone, where it is said: UI labels, hints,
  the kind catalog, logs, the commands' cards, generated files, docs. The window shows it in the language of
  Preferences > General > Language (`[ui] language = system|en|ru`, `app.prefs key=language`, `-lang`; System is
  Russian on a Russian Windows), translated by the UI crates' catalogs (`src/ru.lua`, Lua data, embedded and
  handed to the shell by each crate's `install`; the kit's carries the glossary). Russian appears in the sources
  only there, in game content the player sees (quest titles, dialog phrases, string tables) and in
  encoding-test fixtures - never in a `.rs` file. The log, MCP answers, commandlets, cards and docs stay English.
- **The kit's widgets take a `Tx`**: a literal is the editor's own words (looked up), `tr!("... {n}
  {n:file|files}", n = k)` a sentence with values, `Tx::raw` data (names, paths, game strings, what the author
  typed), `Tx::ui` the editor's English that is no literal (a registered label, a domain crate's sentence, shown
  through a template of the catalog). A `String` does not become a `Tx`: never make the editor's own words
  `Tx::raw` to get past the compiler. egui's own text calls stay inside the kit (`tools/rust/check_ui_text.py`).
  A new text of the window is a new catalog entry in the crate that draws it (`tools/rust/i18n_missing.py` lists
  the missing ones; `grizzly`'s test `the_catalogs_are_one_sound_catalog` holds every catalog to one English per
  context), and a Russian label is never cut where the English fits (`test_tour.py`'s Russian pass).
- UI text is short. A label names the thing (Title Case in grids and on buttons);
  details go into the hover hint; a message is a sentence for the author, never a
  bare problem code or a raw HTTP or OS error number (what the system refused a file operation with is said in
  the editor's words: `gz_base::os_reason`).
- **A file name is one string from the disk to the screen and back**, Cyrillic or not: the editor speaks to the
  file system in UTF-16 through `std`, and to egui and its commands' callers in UTF-8; never push a path through a fixed code page.
  The GAME stays cp1251: text it reads (string tables, captions, configs) is converted explicitly (`gz-base`'s
  `text.rs`, `cp1251_to_utf8` / `utf8_to_cp1251`).

## The Content Browser and the icons of the editor's own assets

- **The browser lists assets, not files.** Two sources: **Project** (the project's files) and **Library** (what the
  linked game and the editor's library offer, by kind: Objects, Groups, Textures, Sounds, Particles, Spawn Sections
  by their in-game names, Base Scenes - the library's scenes and, under `game`, the levels of the linked game:
  opening one opens the project's scene over it or makes one, `actions.rs` `scene_over_level`). A scene opened
  from the browser asks about unsaved work like the Level tab does. An asset is ONE tile: its `.thm`, its backups, an object's skeleton files
  and a scene's folder are its companions - never tiles, and copied, moved, renamed and deleted with it
  (`gz-ui-content`'s `catalog.rs`). A tile drags the kit's payload (`gz_ui::drop`), which the viewport, a project
  folder and a tab's drop zones read; Place in Level and Bring into Project (`file.import`) are in its menu.
  `content.view` shows and drives it and answers, per entry, what places it and what brings it in.
- **Every asset kind of the editor's own has its own icon, no exception.** A quest, a
  behaviour graph, a character, a character template and a PDA interface have no picture
  anywhere in the game, so the content browser DRAWS theirs
  (`gz-ui-content`'s `icons.rs`, through the kit's icon engine: `gz_ui::Icon`'s quest,
  behaviour, character, character template and PDA interface glyphs), scaled into
  whatever rectangle the tile gives and never above 48 pt. Vector, not a bitmap -
  tiles are 48..192 pt (View menu, Ctrl+wheel, `content.view tile=`; under 64 pt the folder is the list), fitted to their host
  until a size is picked (`tile_fit`), the docked panel and the Content Drawer keep
  one each, the list view draws the icon at 18 pt, and the editor runs at any DPI:
  one bitmap would be exact at one of those sizes and blurred at the rest. Folders
  and other files without a picture draw vector glyphs too;
  `content.view` names them in `glyphs`.
- Nothing is recomputed per frame: the geometry of each icon is built ONCE
  (arcs tessellated then), and what a file IS is worked out once per path and kept until the folder's catalog is made again. A tile
  never touches the disk to draw itself.
- The kind comes from the extension - `.nqasset`, `.behasset`, `.pdaasset` - and only
  a character is looked INTO (`abstract = true`). WHICH entries get a drawn icon is asked of
  `gz-project`'s `asset_kind.rs` (`own_extension`), the one list of the editor's own kinds - never a
  list of extensions of its own: the browser once kept one, and the PDA interface,
  added later, was left without its icon.
- An agent sees what a tile draws: `content.view` answers `icons`,
  every selected own asset mapped to its icon's name (`asset_kind.rs`).
  QA: `tools/qa/test_asset_icons.py --project <project>` creates one asset of every
  kind on a COPY and wants each tile's icon, plus screenshots at the tile sizes 48
  and 192 and of the list when `--shots` names a folder.
- Icons draw in the theme's text colour and go UNDER the selection wash, like
  a thumbnail: a selected tile does not get its own icon palette.
- A tile caption breaks where a name breaks for a reader - spaces, `_`, `-`, `.`
  and the words of a CamelCase name (`NewBehaviour` -> `New` / `Behaviour`) - and
  mid-word only when one word is wider than the tile, never right before the
  extension; a last line that still does not fit keeps the extension and loses the
  middle of the name (`gz-ui-content`'s `caption.rs`, reported to `ui.audit` as truncated). The
  tooltip has the whole path.
- **These assets go by their NAME alone.** The extension is the kind and the
  icon already says the kind, so a tile's caption, the drag label and the
  inline rename box all leave it out (`own_extension` is the
  one list of them; every other file keeps its extension on show). A rename can
  never change it: the content operations' rename (`gz-project`'s `ops.rs`) appends it to whatever name comes in
  - dots and all, `route.v2` is a name - and refuses another extension of the
  family, which would turn a quest into a character. For any other file the box
  selects the name and leaves the extension out of the selection, like every
  file browser. Paths in tooltips, confirmations, problems and answers stay
  whole: those name a FILE.
- The inline box is reachable without a keyboard: `content.view
  action=rename` opens it and the reply's `rename` says what it holds.
- A new asset kind of the editor's own adds a kind here. Give it a shape that
  says what the thing DOES (a quest is a flow, a behaviour graph is a route), keep it
  to a few strokes on the icon engine's 16-unit grid (`gz_ui::Icon`, UI_DESIGN.md
  section 3), and check it at 48 and at 192, and in the list.
