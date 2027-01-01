# Grizzly Editor — project rules

Grizzly Editor is the level and mod editor for Dead Air Refined
(game engine: `D:\Games\Dead Air\DeadAir-x64`, its rules live in
`PROJECT_RULES.md` there). Mods built with this editor target Dead Air
Refined STRICTLY and are not required to work on the original Dead Air.

**This file is loaded into every request, so it holds only what every task needs. The full rules lie in
`docs/rules/`: read the file of an area before changing that area.** A new rule goes there; a line comes here only
when it binds every task.

## Rules by area

| Before work on | Read |
|---|---|
| formats, versions, old modules and saves | `docs/rules/compatibility.md` |
| the workspace, threads, the GPU, performance, startup, building, tests, QA, languages of the text | `docs/rules/building.md` |
| a command, an asset kind, the project file, whose a property is | `docs/rules/commands-and-assets.md` |
| scenes, terrain, voxel terrain, `level.build`, Play, the Level tab | `docs/rules/level.md` |
| the linked game's data, a scene over a level of the game | `docs/rules/game-library.md` |
| textures, sounds, models | `docs/rules/media.md` |
| any surface: the kit, the shell, the Start page, the Content Browser, icons, the Text tab | `docs/rules/ui.md` |
| game modes, export targets, what a build ships, deletion and overwriting | `docs/rules/module-build.md` |
| converting a classic mod | `docs/rules/classic-mods.md` |
| packages, GitHub releases, the catalog, VirusTotal, updates, reports | `docs/rules/releases.md` |
| characters, items, traders, loot, recipes | `docs/rules/characters-and-items.md` |
| quests (NQ) and behaviour graphs | `docs/rules/quests.md` |
| World Rules, PDA interfaces, screens, music, radio | `docs/rules/world-pda-screens.md` |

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

## What binds every task

- **Nothing leaves this computer without the author's word**: no push, no release of the editor, no module release,
  no catalog submission.
- **The editor is released (0.7.0).** A shipped format and an author's file change only as a new version with its
  migration step, or by an optional addition: never a silent break. Every reader reads every older version and
  refuses a newer one by name.
- **The game keeps its obligations**: old mods and saves work; a change of the protocol is a paired change of both
  repositories. The game never names the editor, and the linked game's installation is never written, but for the
  module's own `modules\<id>` and the flat `gamedata_<id>`.
- **The editor describes, the game does.** One thing, one place: a property is one key of the file of the thing that
  owns it. Nothing is bent to one mod.
- **Everything with a name is a command** with a card and a typed struct; the window's actions, MCP and commandlets run
  the same one. A command never asks a question: it refuses with a `code`. What loses data goes through the destroy
  door, what reaches players through the release door.
- **Everything an author makes is text** an agent edits directly; a save writes only what changed, never the whole
  model printed anew. Problems carry file, line and column.
- **A subject of its own is a crate of its own**, in its layer of `docs/ARCHITECTURE.md`, section 8
  (`tools/rust/check_layers.py`); a feature spread over several crates is not finished.
- **State changes through a store's commands only**; no `static` state, no singleton. `unsafe` only in `gz-win`.
- **The UI thread never waits** on a file, the network, a lock a job may hold or the GPU. Long work is a job with a
  stage and a Stop.
- **The kit (`gz-ui`) is the only way to draw UI**; a UI change is a change of `docs/UI_DESIGN.md` first. A surface is
  one task in one view, the rare under More, problems on the thing they are about.
- **A destructive operation of the window asks, naming what disappears**, with the safe answer the default. Deletion is
  final: no Recycle Bin.
- **Code, logs, cards and documents are English**, in an official tone; the window speaks English and Russian through
  the crates' `src/ru.lua`. No word of another program in the sources (`check_words.py`). The game reads cp1251.

## Building and proving

- Every cargo command: `bash tools/rust/cg.sh <cargo args>`; everyday build
  `bash tools/rust/cg.sh build -p grizzly -p gz-mcp-bridge`; release `pwsh -NoProfile -File .\Build.ps1` (pwsh 7).
- Three proofs, once at the end: `bash tools/rust/check.sh`, `bash tools/rust/test.sh`, `python tools/qa/run_all.py`.
  While working: one crate, one suite, one phase. A program that may hang runs under `tools/rust/limited.py`, a
  measurement under `tools/rust/alone.py`.
- QA works on a COPY of a project in the temp folder, on its own port and home, never with a real service or the
  author's key. No test writes a program file.
- A picture is one call (`shot.*`) and always current; prefer `scene.query`, `scene.audit`, `asset.check` and
  `level.inspect` to pictures.
- Nothing of a task's is left in `Intermediate`, the temp folder or the game's folder when it ends.
