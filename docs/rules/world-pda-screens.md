# The mode's world, PDA interfaces, screens and music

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
  is as wide there as in the game. The device of 1.7.0 is drawn by the looks of the interface's theme
  (`configs\ui\ui_theme*.xml`, read by `gz-pda`'s `theme.rs`): the page of the module, the strip of tabs with the
  layout's `tab`, a widget's `look` under it - fill, border and corners, the material stays the game's -, and a look no
  theme has is `W325`. An older game's device is drawn by its sheet, as before. It plays the actions the way the engine does; what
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
- **What a screen stands on under its layers**: a level (`world`, the main menu alone) or the game's own still frame
  (`game_frame`, `game_frame_blur`, the pause menu alone; the game states `pause-frame`). One or the other, never both.
- A layer's `rect` is per cent of the screen (`0 0 100 100`), a track is an `.ogg`, and `screens.set` refuses a
  word the game would drop, by name, before anything is written or converted. The screens' problems, like the
  world's, are at their line of `mod.ltx`: an area says which section and key a problem is about
  (`gz_mod::Spot`) and the manifest's check places it there.
- **The cursor** (`[cursor]`: `file`, `texture`, `size`, `point`) is the interface's, on every surface of the game alike:
  a picture or a shader, never a page. It is the module's, not a screen's; the game states `module-cursor`, and its files
  are checked by the one `picture_issues` a layer's are.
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
