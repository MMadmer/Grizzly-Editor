# Quests and behaviour graphs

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
