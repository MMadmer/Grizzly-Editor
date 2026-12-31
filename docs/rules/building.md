# How the editor is built and proven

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
  The GAME keeps one-byte pages: its configs, scripts and captions are cp1251, a text is in the page of its
  language (`gz-game`'s `language.rs`; cp1251 for every language before 1.7.0). Both are converted explicitly
  (`gz-base`'s `text.rs`: `CodePage`, `cp1251_to_utf8` / `utf8_to_cp1251`).
