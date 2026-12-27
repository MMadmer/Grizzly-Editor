//! The format of `mod.ltx` as text: every section and key the editor reads or writes, with its
//! values, its default and one line of what it means. `asset.reference kind=manifest` answers
//! it; a test holds it to [`crate::Manifest::parse`], so a key the model learns without its
//! words here fails the build of the tests.
//!
//! The sections of the areas that read their own (`[world]`, `[start_kit]`, `[screens]`,
//! `[screen.<id>]`, `[track.<id>]`, `[playlist.<id>]`, `[radio]`, `[cursor]`) are described here too - an author learns the whole file from
//! one page - and held to their readers by a test in `grizzly`, which sees every crate.

use std::fmt::Write as _;
use std::sync::Arc;

use gz_base::Origin;
use gz_editor::{Args, Editor};
use serde_json::{Value, json};

/// Who reads a section: this crate's model, or the area that owns it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reader {
    /// [`crate::Manifest`].
    Manifest,
    /// `gz-world`: `[world]` and `[start_kit]`.
    World,
    /// `gz-screens`: `[screens]`, `[screen.<id>]`, `[track.<id>]`, `[playlist.<id>]`, `[radio]` and `[cursor]`.
    Screens,
    /// Not in the model: the build and the game act on it (`[vfs]`).
    Files,
}

/// How a key's value is judged: what the editor refuses to save and what the check reports for a
/// file written by hand. The words a key takes are its [`KeyDoc::values`]; a list here is the
/// same words as that text, and a test holds the two together.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Check {
    /// Any text.
    Free,
    /// A module id.
    Id,
    /// [`crate::validate_version`].
    Version,
    /// [`crate::validate_website`].
    Website,
    /// [`crate::validate_link`] of that kind.
    Link(crate::LinkKind),
    /// Words of the Mod Browser's vocabulary ([`crate::rules::TAG_VOCABULARY`]), lower case.
    Tags,
    /// One of the four targets.
    Target,
    /// A game mode id or `*`.
    Mode,
    /// The id of a mode the module adds: no `*`, 64 characters at most.
    OwnModeId,
    /// [`crate::validate_github_repo`].
    Repo,
    /// Room for the game's string buffer.
    Description,
    /// `true`, `false`, `1`, `0`, `yes`, `no`, `on`, `off`.
    Flag,
    /// The same words in any case: the game compares them without case.
    FlagAnyCase,
    /// One of these words.
    Choice(&'static [&'static str]),
    /// Comma separated words, each one of these.
    Words(&'static [&'static str]),
    /// A number.
    Number,
    /// A number from the first to the second, both included: the game takes anything outside
    /// as the nearest end.
    Range(i32, i32),
    /// A whole number.
    Count,
    /// Four numbers: x, y, width, height.
    Rect,
    /// Two numbers: x, y.
    Point,
}

/// One key of a section.
#[derive(Clone, Copy, Debug)]
pub struct KeyDoc {
    /// The key as written; `<...>` stands for a name the author chooses.
    pub key: &'static str,
    /// What it takes.
    pub values: &'static str,
    /// What it is when left out; `required` for a key the module cannot do without.
    pub default: &'static str,
    /// One line in words.
    pub meaning: &'static str,
    /// How a value is judged.
    pub check: Check,
}

/// One section of the manifest.
#[derive(Clone, Copy, Debug)]
pub struct SectionDoc {
    /// The section's name as written between the brackets; `<...>` stands for a name the author
    /// chooses.
    pub name: &'static str,
    pub reader: Reader,
    pub summary: &'static str,
    pub keys: &'static [KeyDoc],
}

const fn key(
    key: &'static str,
    values: &'static str,
    default: &'static str,
    meaning: &'static str,
) -> KeyDoc {
    KeyDoc { key, values, default, meaning, check: Check::Free }
}

impl KeyDoc {
    /// The same key, its value judged by `check`.
    const fn judged(mut self, check: Check) -> Self {
        self.check = check;
        self
    }
}

/// The tags the Mod Browser knows (`[module] tags`).
const TAGS: &str = "story, quests, gameplay, weapons, equipment, npcs, mutants, locations, graphics, audio, interface, fixes";

const SURFACES: &str = "loading, menu, pause";
const SURFACE_WORDS: &[&str] = &["loading", "menu", "pause"];
/// Where a track plays: the surfaces and the radio.
const PLAYS: &str = "loading, menu, pause, radio";
const PLAY_WORDS: &[&str] = &["loading", "menu", "pause", "radio"];
const ORDER_WORDS: &[&str] = &["shuffle", "list"];
const PLAYLIST_PLAYS: &str = "loading, menu, pause, radio | none";
const PLAYLIST_PLAY_WORDS: &[&str] = &["loading", "menu", "pause", "radio", "none"];
const MIX_ONLY: &[&str] = &["mix", "only"];
const CLOCK_WORDS: &[&str] = &["run", "stop"];
const LIST_SHUFFLE: &[&str] = &["list", "shuffle"];
const ENGINE_WORDS: &[&str] = &["player", "atmosfear", "climate"];
const LOOP_NEXT: &[&str] = &["loop", "next"];
const FIT_WORDS: &[&str] = &["cover", "contain", "stretch"];
const HIDE_WORDS: &[&str] = &["bar", "percent", "stage", "tip"];
/// The five rules of `[world]`, as `gz-world` reads them.
pub const WORLD_RULES: &[&str] =
    &["original_npcs", "random_stalkers", "mutants", "npc_quests", "story_quests"];

/// Every section the editor reads or writes, in the order the page tells them.
pub const SECTIONS: &[SectionDoc] = &[
    SectionDoc {
        name: "module",
        reader: Reader::Manifest,
        summary: "The module itself: its id, the texts the game's Mods menu shows, and the game it is for.",
        keys: &[
            key(
                "id",
                "a-z 0-9 _ . -",
                "required",
                "The module's id: its folder under the game's modules folder (so no dot at its end, and no xms. at \
                 its start: that is the game's own), and what other modules and \
                 mode gates call it. A project's folder name seeds it.",
            ).judged(Check::Id),
            key(
                "name",
                "text",
                "the id",
                "The title the Mods menu prints. Free text: it owes nothing to the id or to the project's folder.",
            ),
            key(
                "version",
                "1 to 4 numbers separated by dots, 32 characters at most (1.2.0)",
                "1.0.0 in a new project",
                "The release number: the game's updater orders releases by it.",
            ).judged(Check::Version),
            key("author", "text", "empty", "Who made it, shown in the Mods menu."),
            key(
                "description",
                "text, 4095 bytes at most, line breaks allowed (quote it)",
                "empty",
                "What the module is, shown in the Mods menu.",
            ).judged(Check::Description),
            key(
                "website",
                "an https link on ap-pro.ru or moddb.com",
                "empty",
                "The module's one page, as modules wrote it before [links]: the game reads it as the AP-PRO or \
                 the ModDB link while [links] names none of that kind, and mod.set writes it there. Any \
                 other host is refused by the editor (mod.set, the check, the build) and ignored by the game.",
            ).judged(Check::Website),
            key(
                "thumbnail",
                "a project-relative path to a 256 x 256 DXT1 or DXT5 .dds",
                "empty",
                "The picture the Mods menu and the Mod Browser show. mod.thumbnail from=<picture> makes \
                 thumbnail.dds at the project's root from any picture and sets this key.",
            ),
            key(
                "tags",
                TAGS,
                "empty",
                "Words the Mod Browser filters by, comma separated, in lower case. A word outside the list is \
                 refused by mod.set and is an error of the check and of the build.",
            ).judged(Check::Tags),
            key(
                "api",
                "1",
                "1 in a new project",
                "The version of this file's format the module is written for.",
            ).judged(Check::Choice(&["1"])),
            key(
                "target",
                "default | existing | new | any",
                "empty: the build refuses a module with no target, no mode and no [provides_mode]",
                "Which game the module is for, stated outright. default: the ordinary game (no mode key). \
                 existing: one mode of the linked game or several (mode = <id>, <id>, plain among them for \
                 the ordinary game too). new: a mode the module adds ([provides_mode]), with the modes \
                 named in mode beside it. any: every game (mode = *). A mode or a [provides_mode] section \
                 also answers the question; target = default is how the ordinary game is chosen on purpose.",
            ).judged(Check::Target),
            key(
                "mode",
                "a game mode id (a-z 0-9 _ . -), several joined by commas (plain: the ordinary game), or *",
                "empty: the ordinary game only",
                "Limits the module's work on levels (spawns, level overlays, the AI map, the game graph) \
                 to the game modes it names - any of them active, plain being a game started with no mode; \
                 * lifts the limit. Files, configs and scripts mount in every game whatever the mode. A list \
                 needs a game that states mode-lists (Dead Air: Refined 1.6.5 or newer). The ids the linked \
                 game has are listed at the end of this page.",
            ).judged(Check::Mode),
            key(
                "disable_game_updates",
                "true | false | 1 | 0",
                "false",
                "A last resort: turns off the game's own updates and bug reports for everyone who has the \
                 module. The game takes true (or 1) as on and anything else as off, so no other word is \
                 accepted.",
            ).judged(Check::Choice(&["true", "false", "1", "0"])),
        ],
    },
    SectionDoc {
        name: "provides_mode",
        reader: Reader::Manifest,
        summary: "A game mode the module adds: the game offers it in the new-game screen's list. Its presence is how a module says target = new.",
        keys: &[
            key(
                "id",
                "a-z 0-9 _ . -, 64 characters at most, not plain",
                "required",
                "The mode's id. The game turns new_game_<id>_mode back into it, and mode = <id> and the \
                 quests' mode checks compare against it. plain and * are words of the mode line: the game \
                 ignores a mode of either name. A mode is one name for the whole game - of two modules that \
                 bring it the game offers the first -, so the module's id is a word of it (od_night): one \
                 that is not is warned about.",
            ).judged(Check::OwnModeId),
            key(
                "title",
                "text or a string table id",
                "the id",
                "What the player reads in the list. The game shows it in cp1251: characters outside it are \
                 warned about.",
            ),
        ],
    },
    SectionDoc {
        name: "requires",
        reader: Reader::Manifest,
        summary: "Modules this one needs. One line each; the editor keeps the lines as written.",
        keys: &[key(
            "<module id>",
            "a note for readers, such as >=1.0",
            "-",
            "The game reads the id: this module is switched off while that one is missing or off, and it              loads after it. The value is not checked.",
        )],
    },
    SectionDoc {
        name: "order",
        reader: Reader::Manifest,
        summary: "Where the module loads, against others.",
        keys: &[
            key("after", "module ids, comma separated", "empty", "The module loads after these."),
            key("before", "module ids, comma separated", "empty", "The module loads before these."),
        ],
    },
    SectionDoc {
        name: "conflicts",
        reader: Reader::Manifest,
        summary: "Modules that cannot be on together with this one. One line each.",
        keys: &[key(
            "<module id>",
            "*",
            "-",
            "This module is switched off while that module is installed and on. The value is not read.",
        )],
    },
    SectionDoc {
        name: "update",
        reader: Reader::Manifest,
        summary: "Where the game finds new releases.",
        keys: &[key(
            "github",
            "owner/repo",
            "empty: no updates",
            "The repository whose latest release carries the module. A pasted github.com address is \
             shortened by mod.set. Publish Release writes to it.",
        ).judged(Check::Repo)],
    },
    SectionDoc {
        name: "links",
        reader: Reader::Manifest,
        summary: "Where the module's card leads: a small round picture per link in the Mods menu and the Mod \
                  Browser. Each key takes a page of its own service and nothing else; the GitHub link is \
                  [update] github and is not written here.",
        keys: &[
            key(
                "ap_pro",
                "an https link on ap-pro.ru",
                "empty",
                "The module's page or topic on AP-PRO. The Mod Browser lists a module that has this link or \
                 the ModDB one.",
            ).judged(Check::Link(crate::LinkKind::ApPro)),
            key("moddb", "an https link on moddb.com", "empty", "The module's page on ModDB.")
                .judged(Check::Link(crate::LinkKind::ModDb)),
            key(
                "telegram",
                "an https link to a page on t.me",
                "empty",
                "The module's or its author's Telegram channel or chat.",
            ).judged(Check::Link(crate::LinkKind::Telegram)),
            key(
                "discord",
                "an https invitation on discord.gg or discord.com/invite/",
                "empty",
                "The invitation to the module's Discord server.",
            ).judged(Check::Link(crate::LinkKind::Discord)),
            key("boosty", "an https link to a page on boosty.to", "empty", "The author's Boosty page.")
                .judged(Check::Link(crate::LinkKind::Boosty)),
            key("patreon", "an https link to a page on patreon.com", "empty", "The author's Patreon page.")
                .judged(Check::Link(crate::LinkKind::Patreon)),
        ],
    },
    SectionDoc {
        name: "exclude",
        reader: Reader::Manifest,
        summary: "What the build leaves out of the module. One entry per line, no key. The game ignores the section.",
        keys: &[key(
            "<path or pattern>",
            "a project path (a folder takes everything below it), a name at any depth (*.psd), or a path pattern (docs/*.md)",
            "empty",
            "The project may hold notes, sources and tools that never ship; editor files, .git and other \
             dot-names are left out already. mod.exclude path=<...> edits it.",
        )],
    },
    SectionDoc {
        name: "vfs",
        reader: Reader::Files,
        summary: "Publishes files under any layout: the game sees the project's file or folder at a path of its own.",
        keys: &[key(
            "<game path>",
            "a path inside the project (a file, or a folder taken whole); no ..",
            "-",
            "Written <game path> = <project path>, for example configs\\xms\\balance.ltx = tuning\\balance.ltx. \
             Mounts after the module's own gamedata folder, which is a convention, not a rule.",
        )],
    },
    SectionDoc {
        name: "vars",
        reader: Reader::Manifest,
        summary: "The module's global variables: one set every quest and behaviour graph of the module shares.",
        keys: &[key(
            "<name>",
            "a default: a number, true or false, or a quoted text",
            "-",
            "The name takes letters, digits and _. The default is kept as written; quests read the \
             variable's type from it. Another module's variable is <module id>.<name>.",
        )],
    },
    SectionDoc {
        name: "pda",
        reader: Reader::Manifest,
        summary: "The module's own PDA interface.",
        keys: &[key(
            "layout",
            "a project-relative .pdaasset",
            "empty: the stock PDA",
            "The layout the PDA shows; asset.reference kind=pda has its format.",
        )],
    },
    SectionDoc {
        name: "commands",
        reader: Reader::Manifest,
        summary: "Console commands the module adds. One line each.",
        keys: &[key(
            "<command name>",
            "<script>.<function>",
            "-",
            "The name takes a-z, 0-9 and _, 64 characters at most, and must not be a word the game has. A \
             command is one name for the whole game - the module that loads first keeps it -, so the \
             module's id is a word of it (od_status; W409 when it is not). The function lives in the \
             project's gamedata\\scripts\\<script>.script.",
        )],
    },
    SectionDoc {
        name: "command.<name>",
        reader: Reader::Manifest,
        summary: "Details of one command; only for a command [commands] declares.",
        keys: &[
            key("help", "text or a string table id", "empty", "The console's help line."),
            key(
                "args",
                "text",
                "empty",
                "What the command takes: shown by help and as the hint while typing.",
            ),
            key("cheat", "true | false", "false", "True: runs only in the game's debug mode.")
                .judged(Check::FlagAnyCase),
        ],
    },
    SectionDoc {
        name: "world",
        reader: Reader::World,
        summary: "What the module's mode keeps of the original game, where the player may go and which ways start closed. The section's presence declares a world; without it the game stays as it is. world.set edits it.",
        keys: &[
            key(
                "original_npcs",
                "true | false",
                "true",
                "Keep the characters the game placed by story id (traders, story people, their squads).",
            ).judged(Check::Flag),
            key("random_stalkers", "true | false", "true", "Keep the simulation's stalker squads.").judged(Check::Flag),
            key("mutants", "true | false", "true", "Keep the simulation's mutant squads.").judged(Check::Flag),
            key("npc_quests", "true | false", "true", "Keep the jobs squad leaders offer.").judged(Check::Flag),
            key(
                "story_quests",
                "true | false",
                "true",
                "Keep the tasks of named characters and the storylines.",
            ).judged(Check::Flag),
            key(
                "player_choice",
                "rule names (original_npcs, random_stalkers, mutants, npc_quests, story_quests), comma separated, three at most",
                "empty",
                "The rules the new-game screen lets the player change.",
            ).judged(Check::Words(WORLD_RULES)),
            key("levels", "level names, comma separated", "empty: everywhere", "Where the rules apply."),
            key(
                "area",
                "level names, comma separated",
                "empty: anywhere",
                "The only levels the player may reach.",
            ),
            key(
                "locked_levels",
                "level names, comma separated",
                "empty",
                "Every transition on these levels starts closed.",
            ),
            key("locked", "level changer names, comma separated", "empty", "These transitions start closed."),
        ],
    },
    SectionDoc {
        name: "start_kit",
        reader: Reader::World,
        summary: "What a new game of the module's mode begins with; it replaces the new-game screen's loadout. The section's presence declares a kit: an empty one starts the player with the PDA alone. world.set edits it.",
        keys: &[
            key("money", "a number", "the new-game screen's money", "The starting money.").judged(Check::Count),
            key("perks", "true | false", "true", "Whether the perks picked on the new-game screen stay.").judged(Check::Flag),
            key(
                "<item section>",
                "a count",
                "1",
                "An item of the game by its section name: item_section = 3. A bare name is one. Ammunition counts in boxes.",
            ).judged(Check::Count),
        ],
    },
    SectionDoc {
        name: "screens",
        reader: Reader::Screens,
        summary: "How the module's screens and music share the surfaces with the game's and other modules'. screens.set edits it.",
        keys: &[
            key(
                "loading_screens",
                "mix | only",
                "mix",
                "only: this module's loading screens are the whole pool.",
            ).judged(Check::Choice(MIX_ONLY)),
            key("menu_screens", "mix | only", "mix", "As loading_screens, for the menus.").judged(Check::Choice(MIX_ONLY)),
            key("loading_music", "mix | only", "mix", "only: this module's tracks are the loading music.").judged(Check::Choice(MIX_ONLY)),
            key("menu_music", "mix | only", "mix", "As loading_music, for the menus.").judged(Check::Choice(MIX_ONLY)),
            key(
                "loading_music_end",
                "loop | next",
                "loop",
                "What a loading track does at its end: start again, or give way to another one of the list.",
            ).judged(Check::Choice(LOOP_NEXT)),
            key("menu_music_end", "loop | next", "loop", "As loading_music_end, for the menus.").judged(Check::Choice(LOOP_NEXT)),
            key(
                "pause_screens",
                "mix | only",
                "as menu_screens",
                "As loading_screens, for the pause menu alone. Left out, the pause menu follows menu_screens. A game that states screen-rules reads it.",
            ).judged(Check::Choice(MIX_ONLY)),
            key(
                "pause_music",
                "mix | only",
                "as menu_music",
                "As loading_music, for the pause menu alone. Left out, the pause menu follows menu_music.",
            ).judged(Check::Choice(MIX_ONLY)),
            key(
                "pause_music_end",
                "loop | next",
                "as menu_music_end",
                "As loading_music_end, for the pause menu alone. Left out, the pause menu follows menu_music_end.",
            ).judged(Check::Choice(LOOP_NEXT)),
        ],
    },
    SectionDoc {
        name: "screen.<id>",
        reader: Reader::Screens,
        summary: "One screen: its place, its pool and a stack of layers, bottom first. The id takes a-z, 0-9 and _.",
        keys: &[
            key(
                "show",
                SURFACES,
                "all three",
                "The surfaces it shows on; pause is the menu over a loaded level.",
            ).judged(Check::Words(SURFACE_WORDS)),
            key(
                "levels",
                "level names, comma separated",
                "empty: everywhere",
                "Only while one of these levels loads or runs.",
            ),
            key("modes", "game mode ids, comma separated", "empty: every game", "Only in these game modes."),
            key(
                "weight",
                "a number, 0 to 1000",
                "1",
                "How often it comes up against the others of the pool; the game's own screen weighs 1.",
            ).judged(Check::Range(0, 1000)),
            key(
                "important",
                "true | false",
                "false",
                "True: while it may show, the game draws it instead of the screens that are not important (a holiday's screen over the rest). A game that states screen-rules reads it.",
            ).judged(Check::FlagAnyCase),
            key(
                "dates",
                "MM-DD..MM-DD ranges and MM-DD days, comma separated",
                "empty: every day",
                "The days of the year it may show on, by the computer's calendar; a range may run over the new year (12-24..01-07).",
            ),
            key(
                "world",
                "a level's name",
                "empty: no level",
                "The main menu stands on this level, drawn live behind the menu, the layers over it: a level of the module or of the game. Such a screen shows on the main menu alone. A game that states menu-worlds reads it.",
            ),
            key(
                "game_frame",
                "true | false",
                "false",
                "True: the pause menu stands on the game as the player left it, one still frame without the game's interface, the layers over it. Such a screen shows on the pause menu alone. A game that states pause-frame reads it.",
            ).judged(Check::FlagAnyCase),
            key(
                "game_frame_blur",
                "0 to 1",
                "1",
                "How strongly the game's frame is blurred: 0 leaves it as it is.",
            ).judged(Check::Range(0, 1)),
            key(
                "camera",
                "a camera's name",
                "empty: the level's first",
                "Where the main menu looks from: a camera the level's overlay.things gives ([camera:<name>], a camera of the module's scene).",
            ),
            key(
                "time",
                "HH:MM",
                "empty: the computer's clock",
                "Where the clock of the level behind the main menu starts.",
            ),
            key(
                "clock",
                "run | stop",
                "run",
                "run: the level's time of day goes on from time; stop: it stands there.",
            ).judged(Check::Choice(CLOCK_WORDS)),
            key(
                "clock_speed",
                "a number, 0 to 1000 (0.01 at the least)",
                "1",
                "Seconds of the level's clock per real second while it runs.",
            ).judged(Check::Range(0, 1000)),
            key(
                "date",
                "player | computer | MM-DD",
                "player",
                "The level's date - its season, snow, ice and moon: the season the game's options choose, the \
                 computer's calendar whatever they choose, or a day of the screen's own.",
            ),
            key(
                "days",
                "run | stop",
                "stop",
                "With a day MM-DD and a running clock: run lets the date go on at midnight; stop holds the day.",
            ).judged(Check::Choice(CLOCK_WORDS)),
            key(
                "weather",
                "weathers of the game, comma separated",
                "empty: the one the game runs",
                "The weather on the level behind the main menu, by its name under configs\\environment\\weathers; \
                 several: the level goes through them, each blended into the next.",
            ),
            key(
                "weather_hours",
                "a number, 0 to 240 (0.05 at the least)",
                "3",
                "Hours of the level's clock each weather of a list lasts.",
            ).judged(Check::Range(0, 240)),
            key(
                "weather_order",
                "list | shuffle",
                "list",
                "list: the weathers in the order written; shuffle: in a new order each pass.",
            ).judged(Check::Choice(LIST_SHUFFLE)),
            key(
                "weather_engine",
                "player | atmosfear | climate",
                "player",
                "Who drives the weather: the game's options, AtmosFear's own graphs and the season's snow, or the \
                 climate, whatever the player chose.",
            ).judged(Check::Choice(ENGINE_WORDS)),
            key(
                "music",
                "any | none | video | track ids, comma separated",
                "any",
                "any: the surface's music. none: silence. video: the video's own sound (loading only). \
                 Otherwise the tracks that play with this screen.",
            ),
            key(
                "playlists",
                "playlist ids, comma separated",
                "empty",
                "The module's playlists that play with this screen, beside the tracks music names, each in its own order.",
            ),
            key(
                "hide",
                "bar, percent, stage, tip",
                "empty",
                "What of the loading screen's interface it leaves out.",
            ).judged(Check::Words(HIDE_WORDS)),
            key(
                "layer",
                "a project-relative file",
                "-",
                "Starts a layer, drawn over the ones before it. The file's extension tells the kind: \
                 picture, sequence, GIF, video, shader (.s) or page (.html). The keys below belong to the \
                 layer they follow.",
            ),
            key(
                "fit",
                "cover | contain | stretch",
                "cover",
                "How a picture fills its place: cut to fit, whole, or pulled.",
            ).judged(Check::Choice(FIT_WORDS)),
            key("opacity", "0 to 1", "1", "How solid the layer is.").judged(Check::Range(0, 1)),
            key("rect", "x y width height, per cent of the screen", "0 0 100 100", "The layer's place.").judged(Check::Rect),
            key("texture", "a project-relative .dds", "empty", "What a shader layer gets as its picture."),
            key("sound", "true | false", "true", "False keeps a video layer quiet.").judged(Check::Flag),
        ],
    },
    SectionDoc {
        name: "track.<id>",
        reader: Reader::Screens,
        summary: "One music track. The id takes a-z, 0-9 and _; a screen's music key and a playlist's tracks name it.",
        keys: &[
            key(
                "sound",
                "a sound's name under sounds, without .ogg: a sound asset of the module (its name) or a sound of the game",
                "empty: the track plays its file",
                "The track's music by the sound's name. The sound says whether it is copyrighted and what plays \
                 instead in the streamer mode - a track carries no mark of its own. With file beside it, sound wins.",
            ),
            key(
                "file",
                "a project-relative .ogg file",
                "empty: the track plays its sound",
                "A plain file to play: it has no description, so no copyrighted mark. Make it a sound to give it one.",
            ),
            key(
                "play",
                PLAYS,
                "empty: only where a screen or a playlist names it",
                "The shuffles it joins: the surfaces', and radio - the music the radios of the world play among the game's own.",
            ).judged(Check::Words(PLAY_WORDS)),
            key(
                "weight",
                "a number, 0 to 1000",
                "1",
                "On the radio's common music, how often it comes up against the others; in a shuffled list of the \
                 menus and the loading screen, where every track plays once before any plays again, how early in a \
                 pass. 0: never.",
            )
            .judged(Check::Range(0, 1000)),
            key("volume", "0 to 1", "1", "How loud.").judged(Check::Range(0, 1)),
        ],
    },
    SectionDoc {
        name: "playlist.<id>",
        reader: Reader::Screens,
        summary: "A named list of the module's tracks, played where its play says: the loading screen, the menus, and the radio as a station the player tunes the radios to in the game's sound options (a radio of a level may name it too). A screen's playlists key plays it with that screen. The id takes a-z, 0-9 and _.",
        keys: &[
            key(
                "title",
                "text or a string table id",
                "the id",
                "What the player reads in the list of stations. The game shows it in cp1251: characters outside it are warned about.",
            ),
            key(
                "tracks",
                "track ids, comma separated",
                "empty: the playlist plays nothing",
                "Its tracks, in order. A track plays here whatever its own play says.",
            ),
            key(
                "order",
                "shuffle | list",
                "shuffle",
                "shuffle: every track once before any plays again, in a new order each pass. list: in this order, round \
                 and round. The game keeps where the list stands across its runs.",
            ).judged(Check::Choice(ORDER_WORDS)),
            key(
                "play",
                PLAYLIST_PLAYS,
                "radio",
                "Where it plays: the surfaces', and radio - a station of the radio. none: only where a screen names it.",
            ).judged(Check::Words(PLAYLIST_PLAY_WORDS)),
        ],
    },
    SectionDoc {
        name: "radio",
        reader: Reader::Screens,
        summary: "How the module's radio tracks share the radios with the game's music and other modules'. screens.set edits it.",
        keys: &[key(
            "music",
            "mix | only",
            "mix",
            "only: this module's radio tracks are the whole common music of the radios (the last module of the load \
             order that says so).",
        )
        .judged(Check::Choice(MIX_ONLY))],
    },
    SectionDoc {
        name: "cursor",
        reader: Reader::Screens,
        summary: "The cursor of the game's interface - the menus, the inventory, the PDA - drawn with a picture or a shader of the module in place of the game's own. One is shown: that of the last module of the load order which brings one and is for the current game. A game that states module-cursor reads it. screens.set action=cursor_set edits it.",
        keys: &[
            key(
                "file",
                "a project-relative file",
                "-",
                "What draws it, told by the extension: a picture, a sequence, a GIF, a video or a shader (.s). A picture keeps its proportions, a shader is given a square.",
            ),
            key("texture", "a project-relative .dds", "empty", "What a shader gets as its picture."),
            key("size", "1 to 100", "5", "Its height, per cent of the screen's.").judged(Check::Range(1, 100)),
            key(
                "point",
                "x y, per cent of the picture",
                "0 0",
                "The point that clicks, from the left top corner of the picture.",
            )
            .judged(Check::Point),
        ],
    },
];

/// The keys a track had while it carried the copyrighted mark itself: the mark is its sound's
/// now. The screens' check says so at their line, where the mark went - `gz-screens` knows the
/// sound - so the rows of the page leave them out and the check of the values passes them by.
pub const TRACK_MARK_KEYS: &[&str] = &["copyrighted", "streamer"];

/// The key of `section` a written key is, as the reader spells it (exactly, and `[world]`'s five
/// rules in any case); a `<...>` key takes any other name.
#[must_use]
pub fn key_of(section: &'static SectionDoc, key: &str) -> Option<&'static KeyDoc> {
    let exact = section.keys.iter().find(|k| k.key == key);
    let rule = || {
        (section.name == "world" && WORLD_RULES.iter().any(|r| r.eq_ignore_ascii_case(key)))
            .then(|| section.keys.iter().find(|k| k.key.eq_ignore_ascii_case(key)))
            .flatten()
    };
    exact.or_else(rule).or_else(|| section.keys.iter().find(|k| k.key.starts_with('<')))
}

/// The section and the key of the reference a written `[section] key` is.
#[must_use]
pub fn key_doc(section: &str, key: &str) -> Option<(&'static SectionDoc, &'static KeyDoc)> {
    let s = section_named(section)?;
    key_of(s, key).map(|k| (s, k))
}

/// The section's description for a name as written in a file (`screen.night` is `screen.<id>`).
#[must_use]
pub fn section_named(name: &str) -> Option<&'static SectionDoc> {
    let lower = name.to_ascii_lowercase();
    SECTIONS.iter().find(|s| {
        s.name == lower
            || s.name.split_once('<').is_some_and(|(stem, _)| !stem.is_empty() && lower.starts_with(stem))
    })
}

/// The example: a complete manifest of a module with a mode of its own.
pub const EXAMPLE: &str = "\
[module]
id          = night_watch
name        = \"Night Watch\"
version     = 1.0.0
author      = Sid
description = \"A short story module.\"
website     = https://www.moddb.com/mods/night-watch
tags        = story, quests
api         = 1
target      = new

[provides_mode]
id          = night_watch
title       = \"Night Watch\"

[update]
github      = Sid/night-watch

[requires]
some.library = >=1.0

[order]
after       = some.overhaul

[exclude]
docs
*.psd

[vars]
kills       = 0

[commands]
nw_status   = nw_cmd.status

[command.nw_status]
help        = \"Shows how the watch is going\"
";

const SYNTAX: &str = "\
mod.ltx - the module manifest

The one file every module has, at the root of its project. LTX, not Lua: [sections] of `key = value`
lines. The game reads it and the editor reads and writes it; the editor keeps what it does not know
(an unknown key, an unknown section) exactly where it is, and rewrites only the lines it changes.

Writing it
  - Section names are read without case, keys exactly. A key written twice keeps its last value.
  - `;` starts a comment outside a quoted value (// does not: a website is https://...).
  - A text that holds `;`, quotes or line breaks is quoted: name = \"Night; Watch\", with \\\" for a
    quote and \\n for a line break inside.
  - A list is comma separated; a section of lines (requires, exclude, vars, commands) is one entry
    per line.
  - Edit the file with your own tools, or run mod.set for the sections it takes (help mod.set); check
    it with asset.check path=mod.ltx (Grizzly-Cmd.exe check mod.ltx).
  - The check reads every value this page lists. A wrong one is an error at its line, and the build
    refuses it. A key that [world], [start_kit], [screens], [screen.<id>], [track.<id>],
    [playlist.<id>], [radio] or [cursor] do not read, a value they do not read as written, an id of a
    [screen.<id>], [track.<id>] or [playlist.<id>] section that takes other characters than a-z, 0-9
    and _, and a key of [module] or [provides_mode] spelled like one
    of this page's in another case or one letter off, are warnings: the build goes on and the game
    ignores them. What is written in a section the editor keeps ([budget], [redirects], any other)
    is left as it is and never reported.

First, the target: which games a module is for
  A finished module states which games it is for, and the build refuses one that does not. Pick one:
    ordinary game        [module] target = default
    modes of the game    [module] target = existing   and   mode = <id>, <id>   (ids at the end of this page;
                                                            plain among them is the ordinary game too)
    a mode of its own    [module] target = new        and a [provides_mode] section with id = <id>
                                                      (mode = <id>, ... names the other modes it is for)
    every game           [module] target = any        and   mode = *
  The two lines go together, and the check and mod.set refuse a pair that does not: default takes no
  mode; existing takes one mode id or several (not *, not plain alone); new takes a [provides_mode] and
  no *; any takes mode = *. A list of modes needs a game that reads one (mode-lists: Dead Air: Refined
  1.6.5 or newer).
  mod.set sets them: mod.set set={\"module\":{\"target\":\"default\"}} (setting mode also sets target
  to existing, and a [provides_mode] to new, unless target is given).
";

const TAIL: &str = "\
Left as written
  [budget] (spawns) and [redirects] belong to the game; the editor does not read them and keeps them.
  The game's own rules for every section are in its docs/dead-air/MODDING.md.
";

/// Wraps `text` at `width` columns, every line after `indent` spaces.
fn wrapped(out: &mut String, text: &str, indent: usize, width: usize) {
    let pad = " ".repeat(indent);
    let mut line = String::new();
    for word in text.split_whitespace() {
        if !line.is_empty() && indent + line.len() + 1 + word.len() > width {
            let _ = writeln!(out, "{pad}{line}");
            line.clear();
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        let _ = writeln!(out, "{pad}{line}");
    }
}

fn section_text(out: &mut String, s: &SectionDoc) {
    let _ = writeln!(out, "[{}]", s.name);
    wrapped(out, s.summary, 2, 104);
    for k in s.keys {
        let _ = writeln!(out);
        let _ = writeln!(out, "  {} = {}", k.key, k.values);
        let mut meaning = k.meaning.to_owned();
        match k.default {
            "" | "-" => {}
            "required" => meaning.push_str(" Required."),
            d => {
                let _ = write!(meaning, " Default: {d}.");
            }
        }
        wrapped(out, &meaning, 6, 104);
    }
    let _ = writeln!(out);
}

/// The page without what only the linked game knows.
#[must_use]
pub fn reference_text() -> String {
    let mut out = String::from(SYNTAX);
    let _ = writeln!(out);
    for s in SECTIONS {
        section_text(&mut out, s);
    }
    out.push_str("Example\n");
    for line in EXAMPLE.lines() {
        if line.is_empty() {
            out.push('\n');
        } else {
            let _ = writeln!(out, "  {line}");
        }
    }
    out.push('\n');
    out.push_str(TAIL);
    out
}

/// What the linked game adds: the modes it has, by the names a player reads.
async fn modes_text(ed: &Arc<Editor>) -> String {
    let mut args = Args::new();
    args.insert("type".to_owned(), json!("mode"));
    args.insert("limit".to_owned(), json!(200));
    let reply = ed.call("game.lookup", args, Origin::Mcp).await;
    let known = reply.get("ok").and_then(Value::as_bool) == Some(true)
        && reply.get("available").and_then(Value::as_bool) == Some(true);
    let mut out =
        String::from("\nModes of the linked game (mode = <id>, <id>; plain is the ordinary game)\n");
    if !known {
        wrapped(
            &mut out,
            "No game is linked, or its new-game screen could not be read: link one to list its modes              (game.lookup type=mode lists them).",
            2,
            104,
        );
        return out;
    }
    let entries = reply.get("entries").and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
    if entries.is_empty() {
        out.push_str("  The linked game has no mode besides the ordinary game: target = default.\n");
    }
    for e in entries {
        let id = e.get("id").and_then(Value::as_str).unwrap_or_default();
        let name = e.get("name").and_then(Value::as_str).unwrap_or_default();
        let from = e.get("extra").and_then(Value::as_str).filter(|x| *x != "game");
        let _ = write!(out, "  {id}");
        if !name.is_empty() && name != id {
            let _ = write!(out, " - {name}");
        }
        if let Some(from) = from {
            let _ = write!(out, " (from the module {from})");
        }
        out.push('\n');
    }
    out
}

/// `asset.reference kind=manifest`: the page, and the modes of the linked game when one is
/// known.
pub async fn reference(ed: Arc<Editor>) -> String {
    let text = reference_text();
    // the modes go before the closing note
    let (head, tail) = text.split_at(text.rfind("Left as written").unwrap_or(text.len()));
    format!("{head}{}\n{tail}", modes_text(&ed).await.trim_start_matches('\n'))
}

/// Whether a word names the manifest as a kind of asset.
#[must_use]
pub fn is_manifest_word(word: &str) -> bool {
    let w = word.trim().to_ascii_lowercase();
    matches!(w.as_str(), "manifest" | "module manifest" | "mod.ltx")
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::{Manifest, ManifestDoc, accepts, validate};

    /// The string literals a source line opens a match arm with (`"id" =>`, `"x" if ...`).
    fn arm_literal(line: &str) -> Option<&str> {
        let rest = line.trim_start().strip_prefix('"')?;
        let end = rest.find('"')?;
        let after = rest.get(end + 1..)?;
        (after.starts_with(" =>") || after.starts_with(" if ")).then(|| rest.get(..end)).flatten()
    }

    /// The keys and the sections [`Manifest::parse`] matches, read from its source.
    fn parsed_names() -> (Vec<String>, Vec<String>) {
        let src = include_str!("model.rs");
        let from = src.find("pub fn parse(doc").expect("parse is in model.rs");
        let to = src.find("pub fn title").expect("title follows parse");
        let (mut keys, mut sections) = (Vec::new(), Vec::new());
        for line in src.get(from..to).unwrap_or("").lines() {
            if let Some(name) = arm_literal(line) {
                if line.contains("=> Sec::") {
                    sections.push(name.to_owned());
                } else {
                    keys.push(name.to_owned());
                }
            }
            // a section with one key is read as `if key == "layout"`
            if let Some(at) = line.find("key == \"") {
                let rest = line.get(at + 8..).unwrap_or("");
                if let Some(end) = rest.find('"') {
                    keys.push(rest.get(..end).unwrap_or("").to_owned());
                }
            }
            if line.contains("starts_with(\"command.\")") {
                sections.push("command.<name>".to_owned());
            }
        }
        (keys, sections)
    }

    #[test]
    fn every_section_and_key_the_model_reads_is_in_the_page() {
        let (keys, sections) = parsed_names();
        // the scan itself must see the model: a parser rewritten so that it finds nothing fails here
        assert!(keys.len() >= 20 && sections.len() >= 10, "{keys:?} {sections:?}");
        let page = reference_text();
        for s in &sections {
            assert!(
                SECTIONS.iter().any(|d| d.name == s && d.reader == Reader::Manifest),
                "the model reads [{s}], the reference has no section of that name"
            );
            assert!(page.contains(&format!("[{s}]")), "[{s}] is not in the text");
        }
        for k in &keys {
            assert!(
                // (a key of a section another reader owns - a playlist's `play` - has its words there)
                SECTIONS.iter().flat_map(|d| d.keys).any(|d| d.key == k),
                "the model reads the key '{k}', the reference has no words for it"
            );
        }
    }

    #[test]
    fn no_key_is_invented() {
        let (keys, sections) = parsed_names();
        for s in SECTIONS.iter().filter(|s| s.reader == Reader::Manifest) {
            assert!(sections.iter().any(|n| n == s.name), "the model does not read [{}]", s.name);
            for k in s.keys.iter().filter(|k| !k.key.starts_with('<')) {
                assert!(keys.iter().any(|n| n == k.key), "the model does not read [{}] {}", s.name, k.key);
            }
        }
    }

    #[test]
    fn the_example_is_a_valid_manifest_of_every_section_it_shows() {
        let m = Manifest::parse(&ManifestDoc::parse(EXAMPLE));
        let found = validate(&ManifestDoc::parse(EXAMPLE));
        assert!(found.is_empty(), "{found:?}");
        assert_eq!(m.id, "night_watch");
        assert_eq!(m.target, "new");
        assert_eq!(m.provides_modes.len(), 1);
        assert_eq!((m.update_github.as_str(), m.after.len(), m.exclude.len()), ("Sid/night-watch", 1, 2));
        assert_eq!((m.vars.len(), m.commands.len(), m.requires.len(), m.tags.len()), (1, 1, 1, 2));
        assert!(m.commands[0].declared && !m.commands[0].help.is_empty());
        assert!(crate::validate_website(&m.website) && crate::validate_version(&m.version));
        // every section it names is one the page describes
        for name in ManifestDoc::parse(EXAMPLE).sections() {
            assert!(section_named(name).is_some(), "[{name}] has no words");
        }
    }

    #[test]
    fn the_page_says_the_target_values_and_the_command() {
        let page = reference_text();
        for word in
            ["default", "existing", "new", "any", "mod.set set=", "target = default", "[provides_mode]"]
        {
            assert!(page.contains(word), "{word}");
        }
        assert!(
            is_manifest_word("module manifest") && is_manifest_word("MOD.LTX") && !is_manifest_word("quest")
        );
        assert_eq!(section_named("screen.night").map(|s| s.name), Some("screen.<id>"));
        assert_eq!(section_named("World").map(|s| s.name), Some("world"));
        assert!(section_named("nothing").is_none());
    }

    #[test]
    fn the_lists_of_the_checks_are_the_words_of_the_page() {
        // the tags' text is the vocabulary the check and the hook of gz-release judge by
        assert_eq!(TAGS, crate::rules::TAG_VOCABULARY.join(", "));
        assert_eq!(SURFACES, SURFACE_WORDS.join(", "));
        assert_eq!(PLAYS, PLAY_WORDS.join(", "));
        assert!(SURFACE_WORDS.iter().all(|w| PLAY_WORDS.contains(w)));
        assert_eq!(HIDE_WORDS.join(", "), "bar, percent, stage, tip");
        for s in SECTIONS {
            for k in s.keys {
                match k.check {
                    Check::Choice(words) => {
                        assert_eq!(k.values, words.join(" | "), "[{}] {}", s.name, k.key);
                    }
                    Check::Words(words) => {
                        for w in words {
                            assert!(k.values.contains(w), "[{}] {}: {w}", s.name, k.key);
                        }
                    }
                    // the range the check holds is the one the page says
                    Check::Range(lo, hi) => {
                        assert!(
                            k.values.contains(&format!("{lo} to {hi}")),
                            "[{}] {}: {}",
                            s.name,
                            k.key,
                            k.values
                        );
                    }
                    _ => {}
                }
            }
        }
        // the player's rules, the surfaces and the flags are what the readers' own tables say
        assert!(
            accepts(Check::Words(WORLD_RULES), "mutants, npc_quests")
                && !accepts(Check::Words(WORLD_RULES), "mutant")
        );
        assert!(accepts(Check::Flag, "off") && !accepts(Check::Flag, "Off"));
        assert!(accepts(Check::FlagAnyCase, "Off") && !accepts(Check::FlagAnyCase, "maybe"));
        assert!(accepts(Check::Range(0, 1), "0.5") && accepts(Check::Range(0, 1), "1"));
        assert!(!accepts(Check::Range(0, 1), "7") && !accepts(Check::Range(0, 1), "x"));
    }

    #[test]
    fn a_key_is_found_as_its_reader_spells_it() {
        assert_eq!(key_doc("world", "Mutants").map(|(_, k)| k.key), Some("mutants"));
        assert!(key_doc("world", "Levels").is_none());
        assert_eq!(key_doc("start_kit", "wpn_ak74").map(|(_, k)| k.key), Some("<item section>"));
        assert_eq!(key_doc("screen.night", "show").map(|(s, _)| s.name), Some("screen.<id>"));
        assert!(key_doc("screens", "nothing").is_none() && key_doc("nowhere", "x").is_none());
    }
}
