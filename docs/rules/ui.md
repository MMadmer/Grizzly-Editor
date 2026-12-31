# The editor's window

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

## Text files (gz-text, gz-ui-text; docs/UI_DESIGN.md "Text")

- **Every text file of the project opens in the Text tab** (`text:<rel>`): scripts, configs and patches, XML,
  Markdown, JSON, `.txt` and any file whose bytes are text; Open as Text opens the editor's own assets as text
  too. What the browser opens is decided without touching the disk for a known extension; an unknown one is
  sniffed on the IO pool (no NUL in the first 8 KB).
- **The editor is the kit's `code`** (one widget: the Text tab, the PDA tab's Source pane, a Markdown code block),
  coloured by the theme's `syntax` tokens; Markdown's preview is the kit's `markdown`, only the blocks in view
  laid out. Neither parses or lays out the whole text in a frame that could stall.
- **A text file is written back as it was read** (`gz-text`): its encoding (UTF-8, BOM or not, Windows-1251 -
  what the game reads its scripts and configs in -, or the Windows-1250 / -1252 a string table declares) and its
  line endings stay, a line nobody touched keeps its own ending, an unchanged file is never written, and a
  character the encoding lacks refuses the save by line.
  The tab follows the file through the project's watcher and merges a change on disk into unsaved edits line by
  line (Take Theirs for the lines both changed).
- **Lua is read by LuaJIT's own parser** (compiled, never run): a syntax error is a problem at its line and
  column, beside what `gz_mod::code` says of the file; the same list is the tab's Problems and `asset.check`.
  The index of declarations (`script.lookup`, completion, Go to Definition) is made once per state of the linked
  game's scripts and the project's, inside `Query::fresh`; a script of the game opens read-only.
