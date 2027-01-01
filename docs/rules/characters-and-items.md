# Characters and items

## Characters (the module's own NPCs)

- One `.npcasset` per character (`gz-characters`; `docs/assets/CHARACTER.md`), declarative Lua like a
  quest. **Mod → Characters** (a tab: a list, then the form; `gz-ui-characters`' `characters.rs`, `char_form.rs`), the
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
  one row per language: rus and eng, the languages of the module's own text folders and
  those the text has already (`gz-ui-forms`' `texts.rs`). The game FALLS BACK - an English
  install with no `eng` string reads the text of the language that stands in - but the FORM must not: it binds to the raw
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
  the portrait and opens a gallery of portraits (`gz-ui-characters`' `portraits.rs`), `Dialog` lists the dialogs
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
- **What the life of the world makes of a character is six optional keys** (`life_class`, `life_may_die`,
  `life_calling`, `life_traits`, `life_home`, `life_succession`; `gz-characters`' `model.rs`, `Life`; the tab's
  Life of the World): the game writes each into the character's section under the same name. Left out, the game
  decides, and no key gets a default of ours. The words and the rows are the LINKED game's (`gz-game`'s `life.rs`,
  read from the composed configs, so a module's own `[life_calling_*]` counts). The traits are inherited or
  replaced as a whole, as the game reads them. Codes: `W124` class, `W125` calling, `W126` trait, `W127` home,
  `W128` successor, `W129` a game from before the life. An item's own word is `life_fixed`, a key of the item
  catalogue like any other.
- `npc.set_name` is NOT this. It renames an NPC at run time, for when the player
  learns who someone is; it needs no profile and changes nothing on disk.
- QA: `tools/qa/test_characters.py --project <project>` runs the whole path over
  MCP on a COPY of the project and wants the asset shipped and nothing made of it; what the
  game makes of it is the game's `tools/qa/screens/Run-ScreensQa.ps1 -Part Descriptions`.

## Stories (what people of the world write to each other)

- One `.storyasset` per story (`gz-characters`' `story`; `docs/assets/STORY.md`), anywhere in the module. It is
  text; the Text tab shows it as its graph (`gz-ui-text`'s `story`), a second view of that text with no file and no
  state of its own: a card is a whole step, its form writes one place through `story::edit`, and what the form does
  not show stays as the author wrote it. A field the format gains is a row in `story/names.rs`, `story/edit.rs`
  (its place in a line) and the form's words with their Russian. **Add > Story** (`file.create kind=story`) makes one
  from its template. The build ships the file as it is and the game reads it (its `run/life_stories.cpp`, the
  authority on every rule; its page is `docs/dead-air/STORIES.md`).
- **The check is the game's reader over again, and says everything at once**: the game leaves a file with one error
  out whole, so an error stops the build. The names live in one list (`story/names.rs`), which the check and the
  reference share: a name the game gains is a row there. A field nobody knows is an error, so a story has no
  `editor` key and the kind declares no known keys to `gz-asset`.
- **A file with `edit` is checked as the story it makes** (`story/air.rs`): the story it names - the linked game's
  or a module's -, with every change the project makes to it, in the order the game reads the files. A fault in a
  field belongs to the file that gave the field last; what a change breaks elsewhere is said at its `edit`
  (`E141`). A story of a module the editor does not know is no error.
- Communities, callings and dreams are rows of the LINKED game's configs (`gz-game`'s `life.rs`): one that is not
  there is a warning (`W143`), for another module may bring it. A module with stories asks for a game that states
  `life` (`W145`), in `asset.check` and in the build.

## Items (the module's own inventory items)

- One `.itemasset` per item (`gz-items`; `docs/assets/ITEM.md`, generated from the crate's `fields.rs`): a NEW
  item (`id`, `section` - `<module>_<id>` when left out -, `base`, `abstract`) or a CHANGE of one that exists
  (`edit`: the game's, or another module's), never both. An agent writes the file and checks it with
  `asset.check`: the asset is text, so that path is the primary one. Mod > Items (a tab: the list, then the
  form; `gz-ui-items`' `items.rs`, `item_form.rs`; `items.view`) is the same for a person, the content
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
  `validate_table` (the codes are the items'). Mod > Economy (`economy`, `gz-ui-items`' `economy.rs`: a page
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
- **A container is an item with `holds`** (the game's CONTAINERS.md, from 1.7.0): the item form shows the catalogue's
  Container group with picks of kinds, sections and the words items give themselves. `gz-items`' `containers.rs` is the
  one place that knows the words: a word nobody knows, a key of a container without `holds` (`I435`), a wrong limit
  (`I412`), a `holds_look` nobody has (`I417`) in an item, and the same in a config or a patch (`N006`). Nothing about a
  container is written in the thing it holds, but for the word it gives itself (`stored_as`).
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
  lays them (whole sections, those of `configs\engine` last and by name, then the files whose keys alone are set): without them a key the engine adds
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
  `gz-ui-items`' `items.ru.lua` (`ctx = "item"`, `"item_help"`), held to the bundled catalog by a test.
- **In the Hands is shown, not typed** (`gz-ui-previews`' `hands.rs`, `gz-ui-items`' `item_hands.rs`): the hands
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
