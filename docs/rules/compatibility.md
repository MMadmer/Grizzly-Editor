# Compatibility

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
