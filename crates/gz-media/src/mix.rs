//! The sound mix (`*.sndmix`, `sndmix = 1`): how loud the buses of the game's mix are, what steps
//! back for what, how many sounds of a kind there are at once, and the states the whole mix goes
//! into. The game lays it over its own table ([`crate::sound::MIX_FILE`]): a row of a name the
//! table has changes only what it says, any other is new. It has no source and is published as it is.
//!
//! - [`SoundMix`] - the file as a typed value with the issues of its own values;
//!   [`SoundMix::laid_over`] - what only the game's table and the module's other mixes can tell.
//! - [`BaseMix`] - the game's own table, [`Buses`] - every bus there is with the mix laid over it,
//!   and what a bus gets in the end ([`Buses::always`], [`Buses::in_state`]).
//! - [`in_file_order`], [`set`] - the file's value as an editor of it reads and changes it.

use gz_base::Severity;
use gz_luadata::{LuaDoc, Seg, Table, Value};

use crate::fields::{MIX_BUS, MIX_CHANGE, MIX_DUCK, MIX_LIMIT, MIX_STATE};
use crate::read::{self, Cx, Issue};

/// A bus or a parent nobody has.
pub const UNKNOWN_BUS: &str = "M124";
/// A bus or a state past the last one the game takes.
pub const TOO_MANY: &str = "M125";
/// A row the game takes nothing from.
pub const SAYS_NOTHING: &str = "M126";

/// How many buses the game has at most, its own among them.
pub const MAX_BUSES: usize = 32;
/// How many states it has at most.
pub const MAX_STATES: usize = 16;

/// The buses that are always there and belong to none: the player's volume of sounds, of music in
/// the game, and of the music of the menu and the loading screens.
pub const ROOTS: [&str; 3] = ["effects", "music", "menu"];
/// The place of `effects` in [`Buses`].
const EFFECTS: usize = 0;

/// The states the game goes into by itself, and when; any other is a script's.
pub const GAME_STATES: [(&str, &str); 4] = [
    ("stunned", "The game goes into it when a blast close by stuns the player."),
    ("psi", "The game goes into it under psi influence, as deep as it has got."),
    ("pause", "The game goes into it while it is paused."),
    ("talk", "The game goes into it while the player talks with somebody."),
];

/// The lists of a mix's file, each a table of rows by name.
const LISTS: [&str; 4] = ["buses", "ducking", "limits", "states"];

/// A name as the game compares it: lower case, back slashes, none in front.
#[must_use]
pub fn normal(name: &str) -> String {
    name.trim().replace('/', "\\").to_lowercase().trim_start_matches('\\').to_owned()
}

/// When the game goes into a state by itself; `None`: a script turns it on.
#[must_use]
pub fn game_state(name: &str) -> Option<&'static str> {
    let name = normal(name);
    GAME_STATES.iter().find(|(n, _)| *n == name).map(|(_, when)| *when)
}

// ---- the file ------------------------------------------------------------------------------------

/// A row of `buses`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BusRow {
    /// The name as the file writes it.
    pub key: String,
    /// The name as the game has it ([`normal`]).
    pub name: String,
    pub parent: Option<String>,
    /// Decibels.
    pub volume: Option<f64>,
    /// Whether it says any key the game takes.
    pub says: bool,
}

/// A row of `ducking`: the buses it names, each with the place that names it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DuckRow {
    pub key: String,
    pub name: String,
    pub by: Vec<(Vec<Seg>, String)>,
    pub of: Vec<(Vec<Seg>, String)>,
}

/// A row of `limits`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LimitRow {
    pub key: String,
    pub name: String,
    pub at_once: Option<i64>,
}

/// What a state does to a bus; a key left out leaves it as it is.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Change {
    /// A share: 1 is as it is.
    pub volume: Option<f64>,
    /// What is left of the tones above 5 kHz, a share.
    pub highs: Option<f64>,
}

impl Change {
    fn is_empty(self) -> bool {
        self.volume.is_none() && self.highs.is_none()
    }
}

/// A row of `states`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StateRow {
    pub key: String,
    pub name: String,
    /// Seconds.
    pub enter: Option<f64>,
    pub leave: Option<f64>,
    /// Every bus right under `effects` that `buses` does not name.
    pub others: Option<Change>,
    /// The bus as the file writes it, as the game has it, and what is done to it.
    pub buses: Vec<(String, String, Change)>,
}

impl StateRow {
    /// What the state says of a bus itself.
    #[must_use]
    pub fn change(&self, bus: &str) -> Option<Change> {
        self.buses.iter().find(|(_, name, _)| name == bus).map(|(_, _, c)| *c)
    }
}

/// A sound mix as its file says; `None` is a key left out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SoundMix {
    pub name: Option<String>,
    pub buses: Vec<BusRow>,
    pub ducking: Vec<DuckRow>,
    pub limits: Vec<LimitRow>,
    pub states: Vec<StateRow>,
}

impl SoundMix {
    /// The rows are in the order of the value's keys: [`in_file_order`] gives the file's, which the
    /// game lists them in.
    #[must_use]
    pub fn from_value(v: &Value) -> (Self, Vec<Issue>) {
        let mut cx = Cx::default();
        let mix = SoundMix {
            name: read::text(&mut cx, v, "name"),
            buses: rows(&mut cx, v, "buses", bus_row),
            ducking: rows(&mut cx, v, "ducking", duck_row),
            limits: rows(&mut cx, v, "limits", limit_row),
            states: rows(&mut cx, v, "states", state_row),
        };
        (mix, cx.issues)
    }

    #[must_use]
    pub fn state(&self, name: &str) -> Option<&StateRow> {
        let name = normal(name);
        self.states.iter().find(|s| s.name == name)
    }

    #[must_use]
    pub fn bus(&self, name: &str) -> Option<&BusRow> {
        let name = normal(name);
        self.buses.iter().find(|b| b.name == name)
    }

    /// The names it adds, for the module's other files.
    #[must_use]
    pub fn names(&self) -> MixNames {
        MixNames {
            buses: self
                .buses
                .iter()
                .map(|b| OwnBus { name: b.name.clone(), parent: b.parent.clone() })
                .collect(),
            states: self.states.iter().map(|s| s.name.clone()).collect(),
        }
    }

    /// What the game makes of the mix over its own table and the module's `others`: a bus nobody
    /// has, a bus or a state too many, a row it takes nothing from.
    #[must_use]
    pub fn laid_over(&self, base: &BaseMix, others: &MixNames) -> Vec<Issue> {
        let all = Buses::new(base, others, self);
        let mut out = Vec::new();
        let mut say = |code, severity, path: Vec<Seg>, message: String| {
            out.push(Issue::new(code, severity, path, message));
        };
        let row = |list: &str, key: &str| vec![Seg::key(list), Seg::key(key)];

        for b in &self.buses {
            let Some(at) = all.find(&b.name) else { continue };
            if at >= MAX_BUSES {
                say(
                    TOO_MANY,
                    Severity::Error,
                    row("buses", &b.key),
                    format!(
                        "the game has {MAX_BUSES} buses at most, {} of them its own: '{}' is left out",
                        base.buses.len(),
                        b.key
                    ),
                );
            }
            if let Some(parent) = b.parent.as_deref().filter(|_| at >= ROOTS.len()) {
                let wrong = match all.find(parent) {
                    None => Some(format!(
                        "the mix has no bus '{parent}': '{}' belongs to the effects (there are {})",
                        b.key,
                        all.list()
                    )),
                    Some(p) if p >= at => Some(format!(
                        "'{parent}' is not written before '{}', and the game reads the buses in their order: it belongs to the effects",
                        b.key
                    )),
                    Some(_) => None,
                };
                if let Some(wrong) = wrong {
                    let mut path = row("buses", &b.key);
                    path.push(Seg::key("parent"));
                    say(UNKNOWN_BUS, Severity::Warning, path, wrong);
                }
            }
            if !b.says && base.buses.iter().any(|x| x.name == b.name) {
                say(
                    SAYS_NOTHING,
                    Severity::Warning,
                    row("buses", &b.key),
                    format!("the game has a bus '{}' already, and the row says nothing of it", b.key),
                );
            }
        }

        for d in &self.ducking {
            for (path, bus) in d.by.iter().chain(&d.of) {
                if all.find(bus).is_none() {
                    say(UNKNOWN_BUS, Severity::Warning, path.clone(), all.nobodys(bus));
                }
            }
            if (d.by.is_empty() || d.of.is_empty()) && !base.ducking.iter().any(|x| x.name == d.name) {
                say(
                    SAYS_NOTHING,
                    Severity::Warning,
                    row("ducking", &d.key),
                    format!(
                        "'{}' names the buses that are heard in `by` and those that step back in `of`: the game leaves out a row without both",
                        d.key
                    ),
                );
            }
        }

        for l in &self.limits {
            if l.at_once.is_none() && !base.limits.iter().any(|x| x.name == l.name) {
                say(
                    SAYS_NOTHING,
                    Severity::Warning,
                    row("limits", &l.key),
                    format!(
                        "'{}' says in `at_once` how many there are: the game leaves out a row without it",
                        l.key
                    ),
                );
            }
        }

        let mut known: Vec<&str> = base.states.iter().map(|s| s.name.as_str()).collect();
        for s in &others.states {
            if !known.contains(&s.as_str()) {
                known.push(s);
            }
        }
        for s in &self.states {
            if !known.contains(&s.name.as_str()) {
                known.push(&s.name);
                if known.len() > MAX_STATES {
                    say(
                        TOO_MANY,
                        Severity::Error,
                        row("states", &s.key),
                        format!("the game has {MAX_STATES} states at most: '{}' is left out", s.key),
                    );
                }
            }
            for (key, name, _) in &s.buses {
                if all.find(name).is_none() {
                    let mut path = row("states", &s.key);
                    path.extend([Seg::key("buses"), Seg::key(key)]);
                    say(UNKNOWN_BUS, Severity::Warning, path, all.nobodys(name));
                }
            }
        }
        out
    }
}

/// The rows of a table by name; a row that is no table is one the game leaves out.
fn rows<T>(cx: &mut Cx, v: &Value, list: &str, read: fn(&mut Cx, &str, &Value) -> T) -> Vec<T> {
    let Some(raw) = v.get(list) else { return Vec::new() };
    if !raw.is_table() || !raw.arr().is_empty() {
        cx.bad(list, format!("'{list}' takes a table of rows by name: {{ my_name = {{ ... }} }}"));
        return Vec::new();
    }
    let mut out = Vec::new();
    for (key, row) in raw.fields() {
        cx.within(&[Seg::key(list), Seg::key(key)], |cx| {
            if row.is_table() && !normal(key).is_empty() {
                out.push(read(cx, key, row));
            } else {
                nothing(
                    cx,
                    format!("'{key}' of `{list}` is a name and a table: the game leaves this one out"),
                );
            }
        });
    }
    out
}

fn nothing(cx: &mut Cx, message: impl Into<String>) {
    let path = cx.path.clone();
    cx.issues.push(Issue::new(SAYS_NOTHING, Severity::Warning, path, message));
}

fn bus_row(cx: &mut Cx, key: &str, row: &Value) -> BusRow {
    for k in ["room", "flat_room", "crossfade", "fade_out", "vary_pitch", "vary_level"] {
        read::number(cx, row, MIX_BUS, k);
    }
    read::word(cx, row, MIX_BUS, "slider");
    BusRow {
        key: key.to_owned(),
        name: normal(key),
        parent: read::text(cx, row, "parent").map(|p| normal(&p)).filter(|p| !p.is_empty()),
        volume: read::number(cx, row, MIX_BUS, "volume"),
        says: MIX_BUS.iter().any(|f| row.has(f.key)),
    }
}

fn duck_row(cx: &mut Cx, key: &str, row: &Value) -> DuckRow {
    for k in ["from", "full", "amount", "attack", "release"] {
        read::number(cx, row, MIX_DUCK, k);
    }
    DuckRow {
        key: key.to_owned(),
        name: normal(key),
        by: bus_list(cx, row, "by"),
        of: bus_list(cx, row, "of"),
    }
}

fn limit_row(cx: &mut Cx, key: &str, row: &Value) -> LimitRow {
    read::word_set(cx, row, MIX_LIMIT, "types");
    LimitRow { key: key.to_owned(), name: normal(key), at_once: read::integer(cx, row, MIX_LIMIT, "at_once") }
}

fn state_row(cx: &mut Cx, key: &str, row: &Value) -> StateRow {
    let mut state = StateRow {
        key: key.to_owned(),
        name: normal(key),
        enter: read::number(cx, row, MIX_STATE, "enter"),
        leave: read::number(cx, row, MIX_STATE, "leave"),
        others: row.get("others").and_then(|v| change(cx, "others", v)),
        buses: Vec::new(),
    };
    match row.get("buses") {
        None => {}
        Some(buses) if buses.is_table() && buses.arr().is_empty() => cx.within(&[Seg::key("buses")], |cx| {
            for (bus, v) in buses.fields() {
                if let Some(c) = change(cx, bus, v) {
                    state.buses.push((bus.to_string(), normal(bus), c));
                }
            }
        }),
        Some(_) => cx.bad("buses", "'buses' takes changes by the bus: { inner = { volume = 1, highs = 1 } }"),
    }
    if state.buses.is_empty() && state.others.is_none_or(Change::is_empty) {
        nothing(
            cx,
            format!("'{key}' changes nothing yet: give a bus, or everything else, its volume or its highs"),
        );
    }
    state
}

/// What `others` or a bus of a state says.
fn change(cx: &mut Cx, key: &str, v: &Value) -> Option<Change> {
    if !v.is_table() || !v.arr().is_empty() {
        cx.bad(key, format!("'{key}' takes a change: {{ volume = 0.4, highs = 0.2 }}"));
        return None;
    }
    cx.within(&[Seg::key(key)], |cx| {
        if !v.has("volume") && !v.has("highs") {
            nothing(
                cx,
                format!("the change of '{key}' says neither `volume` nor `highs`: 1 leaves them as they are"),
            );
        }
        Some(Change {
            volume: read::number(cx, v, MIX_CHANGE, "volume"),
            highs: read::number(cx, v, MIX_CHANGE, "highs"),
        })
    })
}

/// A bus, a line of them with commas or a list: each with the place that names it.
fn bus_list(cx: &mut Cx, row: &Value, key: &str) -> Vec<(Vec<Seg>, String)> {
    let Some(raw) = row.get(key) else { return Vec::new() };
    let at = cx.at(key);
    if let Some(line) = raw.as_str() {
        return words(line).map(|bus| (at.clone(), bus)).collect();
    }
    if !raw.is_table() || !raw.fields().is_empty() || raw.arr().iter().any(|x| x.as_str().is_none()) {
        cx.bad(key, format!("'{key}' takes the name of a bus, or a list of them"));
        return Vec::new();
    }
    raw.arr()
        .iter()
        .enumerate()
        .filter_map(|(i, x)| {
            let mut path = at.clone();
            path.push(Seg::Index(i));
            Some((path, normal(x.as_str()?)))
        })
        .collect()
}

fn words(line: &str) -> impl Iterator<Item = String> + '_ {
    line.split(',').map(normal).filter(|w| !w.is_empty())
}

// ---- the game's own table ------------------------------------------------------------------------

/// A row of the game's own table.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BaseRow {
    pub name: String,
    /// What it says, key by key, as text.
    pub says: Vec<(String, String)>,
}

impl BaseRow {
    #[must_use]
    pub fn say(&self, key: &str) -> Option<&str> {
        self.says.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }
}

/// The game's own mix: what a module's one goes over.
#[derive(Clone, Debug, PartialEq)]
pub struct BaseMix {
    /// The roots, then the others in the table's order.
    pub buses: Vec<BaseRow>,
    pub ducking: Vec<BaseRow>,
    pub limits: Vec<BaseRow>,
    pub states: Vec<BaseRow>,
}

/// The game's table as the editor knows it, for a project without a linked game that has one.
const KNOWN: &str = "\
[mix]
buses = voices, radio, interface, weapons, body, inner, creatures, surfaces, ambience, score, vehicles, world
ducking = speech, talk, shots
limits = debris, steps
[bus_music]
crossfade = 0.8
fade_out = 0.8
[bus_menu]
crossfade = 0.8
fade_out = 0.8
[bus_voices]
slider = voices
[bus_radio]
slider = radio
crossfade = 0.8
fade_out = 0.3
[bus_interface]
slider = interface
[bus_weapons]
flat_room = 1
[bus_body]
flat_room = 1
[bus_surfaces]
flat_room = 1
vary_pitch = 0.03
vary_level = 1
[bus_ambience]
slider = ambience
[bus_score]
crossfade = 0.8
fade_out = 0.8
[bus_world]
flat_room = 1
[duck_speech]
by = voices
of = music, score, radio, ambience
from = -45
full = -30
amount = 4
attack = 0.15
release = 0.8
[duck_talk]
by = voices
of = radio
from = -28
full = -16
amount = 5
attack = 0.15
release = 0.8
[duck_shots]
by = weapons
of = ambience, radio
from = -30
full = -18
amount = 6
attack = 0.02
release = 1.2
[limit_debris]
at_once = 12
types = world_object_colliding
[limit_steps]
at_once = 16
types = monster_step
";

impl Default for BaseMix {
    fn default() -> Self {
        Self::parse(KNOWN)
    }
}

impl BaseMix {
    /// The table of [`crate::sound::MIX_FILE`].
    #[must_use]
    pub fn parse(text: &str) -> Self {
        let mut sections: Vec<BaseRow> = Vec::new();
        for raw in text.lines() {
            let line = raw.split(';').next().unwrap_or("").trim();
            if let Some(rest) = line.strip_prefix('[') {
                let name = rest.split(']').next().unwrap_or("").trim().to_lowercase();
                sections.push(BaseRow { name, says: Vec::new() });
            } else if let (Some(section), Some((key, value))) = (sections.last_mut(), line.split_once('=')) {
                section.says.push((key.trim().to_lowercase(), value.trim().to_lowercase()));
            }
        }
        let find = |name: &str| sections.iter().find(|s| s.name == name);
        let row = |prefix: &str, name: String| {
            let says = find(&format!("{prefix}{name}")).map(|s| s.says.clone()).unwrap_or_default();
            BaseRow { name, says }
        };
        let listed = |list: &str, prefix: &str| -> Vec<BaseRow> {
            let names = find("mix").and_then(|m| m.say(list)).unwrap_or("");
            words(names).map(|name| row(prefix, name)).collect()
        };
        let mut buses: Vec<BaseRow> = ROOTS.iter().map(|r| row("bus_", (*r).to_owned())).collect();
        // the engine starts the effects with all of the room, whatever the table leaves out
        if let Some(effects) = buses.first_mut().filter(|b| b.say("flat_room").is_none()) {
            effects.says.push(("flat_room".to_owned(), "1".to_owned()));
        }
        buses.extend(listed("buses", "bus_").into_iter().filter(|b| !ROOTS.contains(&b.name.as_str())));
        BaseMix {
            buses,
            ducking: listed("ducking", "duck_"),
            limits: listed("limits", "limit_"),
            states: listed("states", "state_"),
        }
    }

    /// The row of a list of the file (`buses`, `ducking`, `limits`, `states`) the game has already.
    #[must_use]
    pub fn row(&self, list: &str, name: &str) -> Option<&BaseRow> {
        let rows = match list {
            "buses" => &self.buses,
            "ducking" => &self.ducking,
            "limits" => &self.limits,
            "states" => &self.states,
            _ => return None,
        };
        let name = normal(name);
        rows.iter().find(|r| r.name == name)
    }
}

// ---- the buses there are, and what each gets -------------------------------------------------------

/// A bus a module's mix names.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OwnBus {
    pub name: String,
    pub parent: Option<String>,
}

/// The names the mixes of a module add.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MixNames {
    pub buses: Vec<OwnBus>,
    pub states: Vec<String>,
}

impl MixNames {
    pub fn extend(&mut self, more: &MixNames) {
        self.buses.extend(more.buses.iter().cloned());
        self.states.extend(more.states.iter().cloned());
    }

    #[must_use]
    pub fn has_bus(&self, bus: &str) -> bool {
        let bus = normal(bus);
        self.buses.iter().any(|b| b.name == bus)
    }
}

/// A bus as the game has it with the mix laid over its own table.
#[derive(Clone, Debug, PartialEq)]
pub struct Bus {
    pub name: String,
    /// Its place in [`Buses`]; a root has none.
    pub parent: Option<usize>,
    /// The module's, not the game's.
    pub own: bool,
    /// What the game's own table says of its volume, decibels.
    pub base_volume: f64,
}

/// Where a bus has what it gets from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum From {
    /// The file says it of the bus itself.
    Own,
    /// A bus it belongs to, by its place in [`Buses`].
    Parent(usize),
    /// `others` of the state.
    Others,
    /// The game's own table.
    Game,
    /// Nobody changes it.
    Nothing,
}

/// What a bus gets of one thing: decibels in [`Buses::always`], a share in [`Buses::in_state`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    /// What the file says of the bus itself.
    pub own: Option<f64>,
    /// What is done at the bus itself: by the file, by the state's `others` or by the game's own mix.
    pub here: f64,
    /// What it comes to with all it belongs to.
    pub gets: f64,
    pub from: From,
}

/// Every bus there is, a parent before its children: the game's, those of the module's other
/// mixes, those of this one.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Buses(pub Vec<Bus>);

impl Buses {
    #[must_use]
    pub fn new(base: &BaseMix, others: &MixNames, mix: &SoundMix) -> Self {
        let mut all: Vec<(Bus, Option<String>)> = Vec::new();
        for row in &base.buses {
            let volume = row.say("volume").and_then(|v| v.parse::<f64>().ok()).unwrap_or(0.0);
            all.push((
                Bus { name: row.name.clone(), parent: None, own: false, base_volume: volume },
                row.say("parent").map(normal),
            ));
        }
        let mine = mix.names();
        for more in others.buses.iter().chain(&mine.buses) {
            match all.iter_mut().find(|(b, _)| b.name == more.name) {
                Some((_, parent)) => {
                    if more.parent.is_some() {
                        parent.clone_from(&more.parent);
                    }
                }
                None => all.push((
                    Bus { name: more.name.clone(), parent: None, own: true, base_volume: 0.0 },
                    more.parent.clone(),
                )),
            }
        }
        let names: Vec<String> = all.iter().map(|(b, _)| b.name.clone()).collect();
        Buses(
            all.into_iter()
                .enumerate()
                .map(|(i, (bus, parent))| {
                    let said = parent.and_then(|p| names.iter().position(|n| *n == p)).filter(|p| *p < i);
                    Bus { parent: (i >= ROOTS.len()).then(|| said.unwrap_or(EFFECTS)), ..bus }
                })
                .collect(),
        )
    }

    #[must_use]
    pub fn find(&self, name: &str) -> Option<usize> {
        let name = normal(name);
        self.0.iter().position(|b| b.name == name)
    }

    /// The buses as a tree, each with how deep it stands: a child under its parent, the roots at 0.
    #[must_use]
    pub fn tree(&self) -> Vec<(usize, usize)> {
        fn under(all: &Buses, parent: Option<usize>, depth: usize, out: &mut Vec<(usize, usize)>) {
            for (i, _) in all.0.iter().enumerate().filter(|(_, b)| b.parent == parent) {
                out.push((i, depth));
                under(all, Some(i), depth + 1, out);
            }
        }
        let mut out = Vec::with_capacity(self.0.len());
        under(self, None, 0, &mut out);
        out
    }

    /// How loud a bus always is, in decibels.
    #[must_use]
    pub fn always(&self, mix: &SoundMix, bus: usize) -> Level {
        let Some(b) = self.0.get(bus) else {
            return Level { own: None, here: 0.0, gets: 0.0, from: From::Nothing };
        };
        let own = mix.buses.iter().find(|r| r.name == b.name).and_then(|r| r.volume);
        let up = b.parent.map(|p| (p, self.always(mix, p)));
        let (value, from) = match own {
            Some(v) => (v, From::Own),
            None if b.base_volume != 0.0 => (b.base_volume, From::Game),
            None => (0.0, inherited(up)),
        };
        Level { own, here: value, gets: value + up.map_or(0.0, |(_, l)| l.gets), from }
    }

    /// What a state does to a bus once it is there: its volume and its highs, as shares.
    #[must_use]
    pub fn in_state(&self, state: &StateRow, bus: usize) -> (Level, Level) {
        (self.share(state, bus, |c| c.volume), self.share(state, bus, |c| c.highs))
    }

    fn share(&self, state: &StateRow, bus: usize, key: fn(&Change) -> Option<f64>) -> Level {
        let Some(b) = self.0.get(bus) else {
            return Level { own: None, here: 1.0, gets: 1.0, from: From::Nothing };
        };
        let up = b.parent.map(|p| (p, self.share(state, p, key)));
        let named = state.change(&b.name);
        let own = named.as_ref().and_then(key);
        // what stands under a bus of the effects gets it through that bus
        let others =
            state.others.as_ref().filter(|_| named.is_none() && b.parent == Some(EFFECTS)).and_then(key);
        let (value, from) = match (own, others) {
            (Some(v), _) => (v, From::Own),
            (None, Some(v)) => (v, From::Others),
            (None, None) => (1.0, inherited(up)),
        };
        Level { own, here: value, gets: value * up.map_or(1.0, |(_, l)| l.gets), from }
    }

    fn list(&self) -> String {
        self.0.iter().map(|b| b.name.as_str()).collect::<Vec<_>>().join(", ")
    }

    fn nobodys(&self, bus: &str) -> String {
        format!("the mix has no bus '{bus}': the game passes it by (there are {})", self.list())
    }
}

/// Where a bus that nothing is said of has what it gets from: the nearest one above it that says it.
fn inherited(up: Option<(usize, Level)>) -> From {
    match up {
        Some((_, Level { from: From::Nothing, .. })) | None => From::Nothing,
        Some((_, Level { from: From::Parent(p), .. })) | Some((p, _)) => From::Parent(p),
    }
}

/// Decibels as the gain the game plays with.
#[must_use]
pub fn decibels_to_gain(db: f64) -> f64 {
    10f64.powf(db / 20.0)
}

// ---- the file as it is edited ----------------------------------------------------------------------

/// The value of a mix's file with the rows of its lists in the order they are written in: the game
/// lists them in it, and a bus belongs to one before it.
#[must_use]
pub fn in_file_order(doc: &LuaDoc) -> Value {
    let mut v = doc.value();
    if let Value::Table(top) = &mut v {
        for list in LISTS {
            if let Some(Value::Table(rows)) = top.get_mut(list) {
                rows.fields.sort_by_cached_key(|(name, _)| {
                    doc.span(&[Seg::key(list), Seg::key(name)]).map_or((u32::MAX, 0), |s| (s.line, s.column))
                });
            }
        }
    }
    v
}

/// How deep a row of a list stands: `states.my_dream`.
const ROW: usize = 2;

/// Writes the key a path names, or takes it out (`None`). Tables on the way are made; one that is
/// left empty goes out with its last key, but for a row that `stays` - a state, a bus of the module's
/// own - which means something while it says nothing.
pub fn set(top: &mut Value, path: &[&str], value: Option<Value>, stays: bool) {
    if let Some(table) = top.table_mut() {
        set_in(table, path, value, 0, stays);
    }
}

fn set_in(table: &mut Table, path: &[&str], value: Option<Value>, depth: usize, stays: bool) {
    let Some((key, rest)) = path.split_first() else { return };
    if rest.is_empty() {
        match value {
            Some(v) => match table.get_mut(key) {
                Some(slot) => *slot = v,
                None => table.put(key, v),
            },
            None => table.erase(key),
        }
        return;
    }
    if !table.get(key).is_some_and(Value::is_table) {
        if value.is_none() {
            return;
        }
        table.erase(key);
        table.put(key, Table::new());
    }
    let Some(Value::Table(inner)) = table.get_mut(key) else { return };
    set_in(inner, rest, value, depth + 1, stays);
    if inner.is_empty() && !(stays && depth + 1 == ROW) {
        table.erase(key);
    }
}
