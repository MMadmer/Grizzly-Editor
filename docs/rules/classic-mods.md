# Classic mods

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
