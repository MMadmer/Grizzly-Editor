# Commands, assets and the philosophy of a mod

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
- **A language is a folder, never a list in the code** (`gz-game`'s `language.rs`, the port of the game's
  `xrLocalization`; its LOCALIZATION.md is the contract): what is there comes from `Languages::of`, the rows of a form
  from `Languages::of_texts` (rus, eng, the project's folders), a text's code page from `Languages::pages`. `KNOWN` is
  what the game takes for a folder without a description, and changes with the game's table alone. What only a newer
  game reads is said (`T043`), never refused: `SINCE` holds the version.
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
