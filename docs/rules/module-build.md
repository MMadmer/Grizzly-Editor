# Modes, exports, what a build ships, dangerous operations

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
  - **media assets and their sources** where they lie (`*.meshasset`, `*.texasset`, `*.sndasset`, `*.sndevent`, `*.sndmix`
    and the files they name): the build publishes what they bake to instead, with the asset's text, under the game's place for the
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
