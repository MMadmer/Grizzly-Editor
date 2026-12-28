//! The names of the format, as the game's reader of stories knows them (its `xrLife/Names.h` and
//! `run/life_stories`): the check and the reference read this one list.

use gz_game::life;

/// What happened in the world, the entries of its journal: `on`, `after`.
pub const ENTRIES: &[&str] = &[
    "killed",
    "lost",
    "wounded",
    "saved",
    "fought",
    "fled",
    "robbed",
    "paid_toll",
    "came_in",
    "left",
    "joined",
    "turned",
    "place_taken",
    "place_lost",
    "place_given",
    "place_settled",
    "nest_cleared",
    "nest_settled",
    "hunted",
    "found",
    "delivered",
    "caravan_lost",
    "ordered",
    "campaign_began",
    "campaign_over",
    "truce_made",
    "emission",
    "storm",
    "missing",
    "found_dead",
    "succeeded",
    "dream_reached",
    "rose",
    "evening",
    "helped",
    "threat",
    "told",
    "answered",
    "unanswered",
    "cheated",
    "dealt",
    "studied",
];
/// The events the game itself tells of; the scripts of a module may tell of others.
pub const EVENTS: &[&str] =
    &["found_medicine", "found_food", "bought", "finishes", "hostage", "air_support", "work", "bounty"];
/// The entries a line may write into the journal itself.
pub const REMEMBERED: &[&str] = &["evening", "helped", "answered", "cheated", "dealt", "threat"];
pub const CALLS: &[&str] =
    &["wounded", "goods", "sale", "nest", "missing", "escort", "comrades", "attacked", "visit"];
pub const OFFERS: &[&str] = &["goods", "nest", "missing", "killer", "escort", "captive"];
/// What a call for `goods` asks for and a call for a `sale` offers.
pub const GOODS: &[&str] = &["meals", "dressings", "rounds", ARTEFACTS];
/// The one kind of goods that is only sold.
pub const ARTEFACTS: &str = "artefacts";
pub const RANKS: &[&str] = &["novice", "experienced", "veteran", "master"];
pub const PLACES: &[&str] = &life::PLACE_KINDS;
pub const PARTS: &[&str] = &["did", "suffered", "saw", "heard", "told"];
pub const NEEDS: &[&str] = &["rest", "food", "supplies", "pay"];
pub const LOADS: &[&str] = &["valuables", "dressings", "meals", "rounds"];
pub const TALLIES: &[&str] = &["people", "beasts", "artefacts", "outings", "wounds", "saved", "places"];
pub const TIES: &[&str] = &["friend", "debtor", "saviour", "foe", "leader"];
pub const CAUSES: &[&str] = &["unknown", "person", "beast", "hazard", "field", "wound", "script", "player"];
/// Who attacks the writer of a call `attacked`, and what an event is `by`.
pub const ATTACKERS: &[&str] = &["person", "beast"];
pub const MOTIVES: &[&str] = &["none", "pay", "friend", "kindness", "duty"];
pub const MOVES: &[&str] = &["trade", "search", "hunt", "waylay", "avoid", "join", "pursue", "guard", "home"];

/// The lines a call has beside `lines`, each with the place in the cast of whoever says it when
/// the line names nobody.
pub const TURNS: &[(&str, usize)] = &[
    ("coming", HELPER),
    ("met", FIRST),
    ("cheated", HELPER),
    ("nobody", FIRST),
    ("late", FIRST),
    ("stranger", FIRST),
    (DEAD, 1),
    (SILENCE, 1),
];
/// The turns any story may have.
pub const DEAD: &str = "dead";
pub const SILENCE: &str = "silence";

/// Who writes first; who answers a call; who did what the story is `on`, and to whom.
pub const FIRST: usize = 0;
pub const HELPER: usize = 1;
pub const DOER: usize = 2;
pub const VICTIM: usize = 3;
/// Who is there of himself: the matter of the story names him, not its cast.
pub const THERE: &[&str] = &["doer", "victim", "helper", "other", "wanted"];
/// How many the cast takes, those among them who are there of themselves.
pub const CAST: usize = 4;

/// What is asked of somebody with `true` or `false`.
pub const FLAGS: &[&str] =
    &["dead", "home", "travels", "leads", "wounded", "war", "player", "player_near", "hunted"];
/// What is asked of somebody with a range.
pub const MEASURES: &[&str] =
    &["courage", "greed", "loyalty", "company", "diligence", "purse", "days", "people", KNOWS_PLAYER];
/// The one measure that takes `true` too, and a name of [`TIES`].
pub const KNOWS_PLAYER: &str = "knows_player";

/// What a `$word` of a text may be beside somebody of the cast.
pub const WORDS: &[&str] =
    &["player", "place", "beasts", "faction", "good", "thing", "money", "hours", "count"];
/// The forms of a word, after a dot.
pub const FORMS: &[&str] = &["who", "whom", "whom_one", "by", "by_one", "first", "last", "faction"];
/// The cases of a part beside the communities: what the `doer` shot with.
pub const SHOTS: &[&str] = &["pistol", "rifle", "sniper", "shotgun", "launcher", "grenade", "knife"];

/// What one value of a deed is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Arg {
    /// Somebody of the cast.
    Somebody,
    Number(f64, f64),
    Tie,
    Load,
    Tally,
    Dream,
    /// An entry of [`REMEMBERED`].
    Entry,
}

/// Something a line does.
pub struct Deed {
    pub name: &'static str,
    pub takes: &'static [Arg],
    /// How it is written.
    pub form: &'static str,
    pub changes: &'static str,
}

const fn deed(name: &'static str, takes: &'static [Arg], form: &'static str, changes: &'static str) -> Deed {
    Deed { name, takes, form, changes }
}

pub const DEEDS: &[Deed] = &[
    deed(
        "tie",
        &[Arg::Somebody, Arg::Somebody, Arg::Number(-100.0, 100.0)],
        r#"{"tie", a, b, 15}"#,
        "what a thinks of b, by so much (-100 to 100); b half as much of a",
    ),
    deed("bond", &[Arg::Somebody, Arg::Somebody, Arg::Tie], r#"{"bond", a, b, "foe"}"#, "what binds a to b"),
    deed(
        "pay",
        &[Arg::Somebody, Arg::Somebody, Arg::Number(1.0, 1_000_000.0)],
        r#"{"pay", a, b, 500}"#,
        "money, as much as he has (1 to 1000000)",
    ),
    deed(
        "give",
        &[Arg::Somebody, Arg::Somebody, Arg::Load, Arg::Number(1.0, 1000.0)],
        r#"{"give", a, b, "meals", 3}"#,
        "what he carries (1 to 1000)",
    ),
    deed("visit", &[Arg::Somebody, Arg::Somebody], r#"{"visit", a, b}"#, "a sets out to b"),
    deed("pursue", &[Arg::Somebody, Arg::Somebody], r#"{"pursue", a, b}"#, "a and his people go after b"),
    deed("join", &[Arg::Somebody, Arg::Somebody], r#"{"join", a, b}"#, "a goes with b from now on"),
    deed("leave", &[Arg::Somebody], r#"{"leave", a}"#, "a goes his own way"),
    deed(
        "mark",
        &[Arg::Tally],
        r#"{"mark", "beasts"}"#,
        "notes how many everybody of the cast has by now: `more` then compares what was done since",
    ),
    deed(
        "dream",
        &[Arg::Somebody, Arg::Dream],
        r#"{"dream", a, "home"}"#,
        "a wants something else of his life",
    ),
    deed(
        "remember",
        &[Arg::Entry, Arg::Somebody, Arg::Somebody],
        r#"{"remember", "helped", a, b}"#,
        "an entry of the journal: `evening`, `helped`, `answered`, `cheated`, `dealt` or `threat`",
    ),
];

/// The lists the reference prints, each with the fields that take a name of it.
pub const LISTS: &[(&str, &[&str])] = &[
    ("`on`, `after`: what happened", ENTRIES),
    ("`event` of the game itself; the scripts of a module may tell of others", EVENTS),
    ("`call`", CALLS),
    ("`offer`", OFFERS),
    ("`good`: `artefacts` only of a `call = \"sale\"`", GOODS),
    ("`rank`, from the lowest", RANKS),
    ("`place`", PLACES),
    ("`part`", PARTS),
    ("`needs`", NEEDS),
    ("`has`, and what `give` hands over", LOADS),
    ("`counts`, `more`, `mark`", TALLIES),
    ("`bond`, `knows_player`", TIES),
    ("`by`", CAUSES),
    ("`by` of a `call = \"attacked\"` and of an `event`", ATTACKERS),
    ("`why`", MOTIVES),
    ("`stirs`", MOVES),
    ("asked with `true` or `false`", FLAGS),
    ("asked with a range", MEASURES),
    ("`$words` of a text beside the names of the cast and of the parts", WORDS),
    ("the forms of a `$word`, after a dot; `who` is what stands there without one", FORMS),
    ("a case of `parts` beside the communities: what the `doer` shot with", SHOTS),
];
