# Stories (`.storyasset`)

A story is what people of the game's world write to each other over their PDAs, and what comes of it: a call for help and its answers, a piece of news, a joke, a quarrel that goes on for weeks. Whoever writes is a person of the simulation of life who really is where he says, whoever reads may act on it, and the player reads the same lines and may answer a call like anybody. **One story is one file**, anywhere in the module: who takes part, when it fits, every line in every language, what each line changes and what others may do because of it.

The game reads the file as it is, when a game begins. Nothing is made of it: the text is the asset. In the editor it opens in the Text tab as its graph, a card for the beginning and one for every line, with a form for the card chosen; Split and Edit show the text itself, and either way it is the same file that changes. The build ships it where it lies, for a game that states `life` among its abilities. A file with an error is left out whole, so the build refuses it. `asset.reference kind=story` (`Grizzly-Cmd.exe reference story`) prints this page, every name each field takes, every deed a line can do, and the communities, callings and dreams of the linked game. The rules every kind keeps are `docs/ASSETS.md`; the game's own page of the format is its `docs/dead-air/STORIES.md`.

```lua
return {
  story = 1,
  on = "hunted",                                -- it is told of something that happened
  when = { hour = { 8, 22 }, chance = 60 },
  loud = 30,                                    -- the quiet ones are read in the PDA alone
  rest = "2d",                                  -- not again sooner

  cast = {
    doer = { dead = false },                    -- there of himself: who hunted
    witness = { part = { "saw", "heard" } },    -- the first of the others writes the first line
    friend = { later = true, fellow = "witness" },
  },

  parts = {                                     -- a line puts one in by `$relief`
    relief = {
      rus = { "Пока там чисто.", "Можно ходить." }, eng = { "It is clear for now.", "The way is open." },
      bandit = { rus = "Теперь дорога наша.", eng = "The road is ours now." },
    },
  },

  lines = {
    {
      rus = { "$doer.last завалил $beasts.whom $place. $relief", "$place чисто. Спасибо, $doer.first." },
      eng = { "$doer.last brought down $beasts $place. $relief", "It is clear $place. Thanks, $doer.first." },
      does = { { "tie", "witness", "doer", 5 } },
      stirs = { { "search", chance = 20, most = 2, reach = "6h", when = { reader = { needs = { pay = 40 } } } } },
    },
    {                                           -- a list of lines: the first that fits is said
      {
        who = "friend", to = "witness", after = { "5m", "40m" }, when = { friend = { courage = { -100, -20 } } },
        rus = "Я бы туда всё равно не совался.", eng = "I would not go there anyway.",
      },
      {
        who = "friend", to = "witness", after = { "5m", "40m" },
        rus = "Вовремя. Как раз туда собирался.", eng = "Just in time. I was about to go there.",
      },
    },
  },
}
```

## The name, a change and a removal

A story of a module is called `<module>/<name>`: the name is the file's, or `id`. A file under `gamedata\stories` stands among the game's own stories by its name alone, and one at the path of a file of the game takes its place. Elsewhere under `gamedata` the game looks for no stories.

```lua
return { story = 1, edit = "wounded_call", loud = 80, rest = "1d" }   -- the fields that differ
return { story = 1, edit = "wounded_call", off = true }               -- the story is taken away
```

`edit` names a story of the game, or `<module>/<name>` of a module. A field that is given replaces the whole field - `cast` its whole cast, `lines` every line -, the others stay. The check reads such a file as the story it makes, together with the module's other changes of it. The game takes a module's files in the order of their paths, so a change comes after the story it is of.

## The fields of a story

| Field | Takes | Left out | Means |
|---|---|---|---|
| `story` | integer | - | The format version (1). |
| `id` | string without `/` | the file's name | The story's name. |
| `edit` | the name of a story | - | The file changes that story. |
| `off` | `true` | `false` | With `edit`: takes the story away. |
| `on` | what happened | - | The story is told of an entry of the world's journal: who did it is `doer`, to whom `victim`. |
| `event` | a name | - | The story is told when a script says that this has just happened; whom it was about is `other`. The game itself tells of `found_medicine`, `found_food`, `bought`, `finishes`, `hostage`, `air_support`, `work` and `bounty`, a module of its own by `dead_air_x64_life_air.happened("name", who, whom, section, amount)`. |
| `call` | the kind of the call | - | Somebody asks for something, and others may answer: who does is `helper`. |
| `offer` | a need of a base, or a list of them | - | A base tells of a need over the air: the first of the cast is its giver. It is a call of its own kind, without `call`. Of a `killer` alone, whom the giver looks for is `wanted`. |
| `good` | a kind of goods | whatever he lacks | What a call for `goods` asks for: `meals`, `dressings` or `rounds`; or what a `sale` has to sell: one of these or `artefacts`, which it is when left out. |
| `pay` | number, 0 to 100 | nothing | What he promises, in hundredths of his purse. |
| `long` | `true` | `false` | Goes on for days: few run at once. Not with a call. |
| `urgent` | `true` | `false` | Does not wait for its turn; a call with it is a cry of despair. |
| `own_net` | `true` | `false` | In the net of the writer's faction alone. |
| `to_player` | `true` | `false` | To the player alone. Not with a call. |
| `weight` | number, 1 to 1000 | 100 | How often, in percent. |
| `loud` | number, 0 to 100 | 30 | What it is worth to the player's eye. |
| `rest` | a span of time, `"never"` | `"12h"` for one with `on`, `event`, `offer` or `call`; `"never"` for any other and for a `long` one | The same story not again sooner; `"never"`: once in a game. |
| `reach` | a span of time | `"6h"` | From how far a call is answered, on foot. |
| `cast` | `{ somebody = { ... } }` | - | Who takes part, four at most, those who are there of themselves among them. |
| `when` | conditions | always | When the story fits. |
| `parts` | `{ name = part }` | - | Pieces the texts are put together of, below. |
| `lines` | a list of lines | - | What is said, 100 at most, 255 with every choice counted. |
| `face`, `thanks` | texts by language | - | What the writer says when the player comes to him, and when the player has helped. |

A story has one beginning at most: `on`, `event` or `offer`.

A span of time is `"30m"`, `"6h"`, `"2d"`, `"1d12h"`, in the time of the game. A range is a number (at least so much), `{ from, to }` or `{ min = , max = }`.

Lines of a call beside `lines`, each a line or a choice of lines: `coming` (the helper sets out), `met` (it is done), `cheated` (the helper was not paid), `nobody` (nobody came), `late` (whoever had promised does not come), `stranger` (the player helped). Any story may have `dead`, by whoever of the others has heard that somebody of the cast died, and `silence`, by whoever has heard nothing of him for days.

## The cast

`{ somebody = { condition = value } }`; the names are yours, `{}` asks nothing, every condition must hold. The first who is not there of himself (`doer`, `victim`, `other`, `helper`, `wanted`) writes the first line, every choice of it; an `offer` may be told by another one who is not `later`. Somebody `later` (`later = true`) is looked for only when his line is due, and the line is left out when there is nobody.

| Condition | Asks |
|---|---|
| `rank` | One of the four, or from and to. |
| `faction`, `calling`, `dream`, `place`, `part` | One name or a list of them. `part` is his part in what the story is `on`: `heard` it from near by, was `told` of it by others. |
| `courage`, `greed`, `loyalty`, `company`, `diligence` | His character, a range of -100 to 100. |
| `purse`, `days`, `people` | His money, his days in the Zone, how many go with him: a range. |
| `needs`, `has`, `counts` | `{ name = range }`: what he lacks, carries, has done. |
| `after` | `{ entry = span }`: he did such a thing, or it was done to him, within so long. Of `killed`, `lost` and `found_dead`: somebody he liked died so. |
| `home`, `travels`, `leads`, `wounded`, `hunted`, `dead`, `war`, `player`, `player_near` | `true` or `false`. |
| `knows_player` | `true`, a range of what he thinks of the player, or what binds him to the player (a name, as of `bond`). |
| `with`, `fellow` | Somebody of the cast: is at one place with him, is of his faction. |
| `tie`, `bond`, `within` | `{ somebody = value }`: what he thinks of him (a range), what binds him (a name), how far away he is on foot (a span). |
| `more` | `{ count = "beasts", than = "somebody" }`: he has done more of it. |
| `no` | None of these conditions. |

## `when`

Of a story, of a line and of a stir, 60 conditions at most: `hour = { 20, 4 }`, `after_emission` (a span, or from and to), `age` (a range: the day of the Zone's decay), `chance` (1 to 100), `why` (why the helper came), `amount` (how much of it, for a story `on` something or of an `event`), `ago` (a span, or from and to: how long ago it happened, for a story `on` something), `by` (what did it, for a story `on` something; of an `event` and of a call `attacked`, `person` or `beast`), `foes` (a range: how many attack, for a call `attacked`), and anybody of the cast by his name with the conditions above.

## A line

| Field | Takes | Left out | Means |
|---|---|---|---|
| `rus`, `eng`, ... | a text, or a list of 32 at most | the text of the language that stands in for this one, else of any other | What is said, by the folder of the language (two or three letters); of a list one is drawn. |
| `who` | somebody of the cast | the first | Who says it. |
| `to` | somebody of the cast | - | Whom he answers. |
| `after` | a span, or from and to | `{ "1m", "10m" }` | How long after the line before. |
| `wait` | a span | - | How long the line waits until its `when` holds; then the story ends. |
| `when` | conditions | always | When the line fits. |
| `voices` | a list of voices, 32 at most | - | Other words of the line for whoever is such a one: `{ as = { faction = "bandit", rank = "novice" }, rus = "...", eng = "..." }`. `as` is asked of who says the line (the conditions of the cast), `when` of anybody and anything else (as of a line). The first voice that fits speaks; when none does, the texts of the line are said. What the line changes is the same in every voice. |
| `does` | a list of deeds, 8 at most | - | What it changes: `{ "tie", "a", "b", 15 }`. |
| `stirs` | a list of moves, 4 at most | - | What readers may do: `{ "hunt", chance = 25, most = 2, reach = "8h", when = { ... } }`. The two people of its `when` are `reader` and `writer`. |
| `tells` | `true` | `false` | Whoever reads it knows of what the story is `on`. |
| `ends` | `true` | `false` | The story ends here. |
| `lines` | a list of lines | - | What is said once this line has been; the lines after it are then left out. Lines may lead to lines of their own in their turn, and all of them count together. Not with `ends`, nor of a line beside `lines`. |

A list of lines in the place of one is a choice: the first whose `when` holds is said. A choice whose lines have `lines` of their own is where a story parts: each way goes on by itself to its own end. Words of a text:

| Word | Forms, or what it is |
|---|---|
| `$name` of anybody of the cast | `.first`, `.last`, `.faction`; after `.faction` a form of the next row: `$doer.faction.by_one` |
| `$beasts`, `$faction`, `$good` | `.whom` ("of several"); the first two also `.by` ("by several"), `.whom_one` ("of one of them") and `.by_one` ("by one of them") |
| `$thing` | The very thing of the `good` in question the writer has with him; of an artefact in a story `on = "found"`. |
| `$player`, `$place`, `$money`, `$count`, `$hours` | - |
| `$name` of a part | - |

A word that begins a sentence gets its capital by itself. A name in Russian stays in the nominative.

**Whatever is written must matter**: a story in which no line does, stirs or tells anything is an error, unless it calls somebody, is told of an `event` or is written `to_player`.

## Parts

`parts = { name = part }`: a text puts one in by `$name`. A part is written like the texts of a line - `rus`, `eng`, ..., each a text or a list of 32 at most - and may have texts for a case beside them, each a table of languages again. A case is the community of whoever writes (`bandit = { rus = ..., eng = ... }`) or, in a story `on` something, what the `doer` shot with: `pistol`, `rifle`, `sniper`, `shotgun`, `launcher`, `grenade`, `knife`. The plain languages are said when no case fits and must be there. The name is letters, digits and `_`, and nobody of the cast and no word above has it. The texts of a part take every word but another part.

## Problems

`asset.check` names every problem at its place; the build refuses a module with an error in a story it ships.

| Code | Severity | What |
|---|---|---|
| `E130` | error | Not written the way the format has it: a table for a list, a line without a text, no `cast` or no `lines`, a part without its plain languages. |
| `E131` | error | A field, a condition or a language that is none. |
| `E132` | error | A name that is not among those its field takes. |
| `E133` | error | A value outside what its field takes. |
| `E134` | error | Somebody the cast does not have. |
| `E135` | error | A `$word` nobody and nothing has. |
| `E136` | error | More people, lines, conditions, variants, deeds or stirs than a story holds. |
| `E137` | error | Fields that do not go together, or one without the other it needs. |
| `E138` | error | Nothing comes of the story. |
| `E139` | error | `edit` names a story that is not there, that is read later or that another file takes away. A story of a module the editor does not know is no error. |
| `E140` | error | The name is another story's, or has a `/` in it. |
| `E141` | error | With the change the story it is of does not work: a field the file does not give says so. |
| `W142` | warning | A line lacks a language another line has: the game says it in another language. |
| `W143` | warning | A community (a case of a part among them), a calling or a dream the linked game does not have: unless another module brings it, the game leaves the story out. Not looked up when no game is linked. |
| `W144` | warning | The game does not read the file, or a part of it. |
| `W145` | warning | The linked game does not state `life`: it reads no stories. |
| `W146` | warning | A condition that never holds: a range from the greater to the lesser, or an attack or an `event` `by` anything but `person` and `beast`. |
