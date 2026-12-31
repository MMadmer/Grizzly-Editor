//! What is wrong with a story, as the game's reader of stories judges it (its
//! `run/life_stories`): an error is what the game leaves the story out for. The game stops at
//! the first thing wrong, this check goes on to the last, each at its place in the file.

use gz_base::Severity;
use gz_game::LifeRows;
use gz_luadata::{Seg, Table, Value};

use super::names::{self, Arg};

/// Not written the way the format has it: a table for a list, a line without a text.
pub const SHAPE: &str = "E130";
/// A field or a condition its table does not have.
pub const FIELD: &str = "E131";
/// A name that is not among those its field takes.
pub const NAME: &str = "E132";
/// A value outside what its field takes.
pub const VALUE: &str = "E133";
/// Somebody the cast does not have.
pub const ROLE: &str = "E134";
/// A `$word` nobody and nothing has.
pub const WORD: &str = "E135";
/// More of something than a story holds.
pub const TOO_MANY: &str = "E136";
/// Fields that do not go together, or one without the other it needs.
pub const TOGETHER: &str = "E137";
/// Nothing comes of the story.
pub const NOTHING: &str = "E138";
/// A line lacks a language the story has elsewhere.
pub const LANGUAGE: &str = "W142";
/// A community, a calling or a dream the linked game does not have.
pub const ROW: &str = "W143";
/// A condition that never holds: a range nothing falls into, an attack by what does not attack.
pub const NEVER: &str = "W146";

const MINUTE: u64 = 60;
const HOUR: u64 = 60 * MINUTE;
const DAY: u64 = 24 * HOUR;
/// The longest span of time a story names.
const LONGEST: u64 = 3650 * DAY;

/// The most of each thing a story holds.
const STEPS: usize = 100;
const LINES: usize = 255;
const CONDITIONS: usize = 60;
const VARIANTS: usize = 32;
const DEEDS: usize = 8;
const VOICES: usize = 32;
const STIRS: usize = 4;

/// One thing wrong, at the place in the file it is about: an empty path is the whole file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Issue {
    pub code: &'static str,
    pub path: Vec<Seg>,
    pub message: String,
}

impl Issue {
    #[must_use]
    pub fn new(code: &'static str, path: Vec<Seg>, message: impl Into<String>) -> Self {
        Self { code, path, message: message.into() }
    }

    #[must_use]
    pub fn severity(&self) -> Severity {
        if self.code.starts_with('E') { Severity::Error } else { Severity::Warning }
    }
}

/// The problems of a whole story. `cast` names its cast in the file's order: the first of them
/// writes the first line. `rows` are what the linked game has; without them communities, callings
/// and dreams are not looked up.
#[must_use]
pub fn story(value: &Value, cast: &[String], rows: Option<&LifeRows>) -> Vec<Issue> {
    let mut r = Reader::new(rows);
    r.story(value, cast, true);
    r.issues
}

/// The problems of the fields a file changes in a story that is not at hand: whatever depends on
/// the rest of that story is left alone.
#[must_use]
pub fn change(value: &Value, cast: &[String], rows: Option<&LifeRows>) -> Vec<Issue> {
    let mut r = Reader::new(rows);
    r.story(value, cast, false);
    r.issues
}

/// Seconds of `"30m"`, `"6h"`, `"1d12h"`; none for what is no span of time.
fn seconds(text: &str) -> Option<u64> {
    let (mut rest, mut sum) = (text, 0u64);
    while !rest.is_empty() {
        let digits = rest.find(|c: char| !c.is_ascii_digit())?;
        let count: u32 = rest.get(..digits)?.parse().ok()?;
        let unit = match rest.as_bytes().get(digits)? {
            b'd' => DAY,
            b'h' => HOUR,
            b'm' => MINUTE,
            b's' => 1,
            _ => return None,
        };
        sum = sum.saturating_add(u64::from(count) * unit);
        rest = rest.get(digits + 1..)?;
    }
    (!text.is_empty() && sum <= LONGEST).then_some(sum)
}

/// `a, b or c`; a long list is the reference's to print.
fn listed(all: &[&str]) -> String {
    match all {
        [rest @ .., last] if (1..12).contains(&rest.len()) => format!("{} or {last}", rest.join(", ")),
        [one] => (*one).to_owned(),
        _ => "one of the names `asset.reference kind=story` lists".to_owned(),
    }
}

/// The folder of a language a story takes: two or three letters.
pub(super) fn is_language(key: &str) -> bool {
    matches!(key.len(), 2 | 3) && key.bytes().all(|b| b.is_ascii_lowercase())
}

struct Reader<'a> {
    rows: Option<&'a LifeRows>,
    /// The story is `on` something, or of an `event`; it calls somebody, by an `offer`, of a killer,
    /// being attacked. `None`: the story is not at hand.
    on: Option<bool>,
    event: Option<bool>,
    asks: Option<bool>,
    offers: Option<bool>,
    killer: Option<bool>,
    attacked: Option<bool>,
    /// Who may be named here, with his place in the cast. `None`: the cast is not at hand.
    roles: Option<Vec<(String, usize)>>,
    /// The places of those who are cast from the beginning.
    present: Vec<usize>,
    /// The parts texts are put together of. `None`: the story is not at hand.
    parts: Option<Vec<String>>,
    in_part: bool,
    /// Where the reader stands.
    path: Vec<Seg>,
    issues: Vec<Issue>,
    conditions: usize,
    lines: usize,
    /// The steps of `lines`, a branch's among them.
    steps: usize,
    /// Where the reader stands lines lead to lines of their own.
    branches: bool,
    /// A line does, stirs or tells something.
    comes: bool,
    /// The languages of every text, by its place.
    texts: Vec<(Vec<Seg>, Vec<String>)>,
}

impl<'a> Reader<'a> {
    fn new(rows: Option<&'a LifeRows>) -> Self {
        Self {
            // a game from before the life has no rows to look into
            rows: rows.filter(|r| r.there),
            on: None,
            event: None,
            asks: None,
            offers: None,
            killer: None,
            attacked: None,
            roles: None,
            present: Vec::new(),
            parts: None,
            in_part: false,
            path: Vec::new(),
            issues: Vec::new(),
            conditions: 0,
            lines: 0,
            steps: 0,
            branches: false,
            comes: false,
            texts: Vec::new(),
        }
    }

    fn say(&mut self, code: &'static str, message: impl Into<String>) {
        self.issues.push(Issue::new(code, self.path.clone(), message));
    }

    fn within<T>(&mut self, seg: Seg, f: impl FnOnce(&mut Self) -> T) -> T {
        self.path.push(seg);
        let out = f(self);
        self.path.pop();
        out
    }

    fn fields(&mut self, table: &Table, mut f: impl FnMut(&mut Self, &str, &Value)) {
        for (key, value) in &table.fields {
            self.within(Seg::Key(key.clone()), |r| f(r, key, value));
        }
    }

    fn items(&mut self, list: &[Value], mut f: impl FnMut(&mut Self, &Value)) {
        for (i, value) in list.iter().enumerate() {
            self.within(Seg::Index(i), |r| f(r, value));
        }
    }

    // ---- values ---------------------------------------------------------------------------------

    fn truth(&mut self, key: &str, v: &Value) -> bool {
        let said = v.as_bool();
        if said.is_none() {
            self.say(VALUE, format!("'{key}' is true or false"));
        }
        said.unwrap_or(false)
    }

    fn number(&mut self, key: &str, v: &Value, least: f64, most: f64) {
        if !v.as_number().is_some_and(|n| n >= least && n <= most) {
            self.say(VALUE, format!("'{key}' is a number from {least} to {most}"));
        }
    }

    fn span(&mut self, key: &str, v: &Value) -> Option<u64> {
        let found = v.as_str().and_then(seconds);
        if found.is_none() {
            self.say(VALUE, format!("'{key}' is a span of time such as \"30m\", \"6h\" or \"2d\""));
        }
        found
    }

    /// `"6h"`, the most, or `{ "1h", "12h" }`.
    fn spans(&mut self, key: &str, v: &Value) {
        let [from, to] = v.arr() else {
            self.span(key, v);
            return;
        };
        let from = self.within(Seg::Index(0), |r| r.span(key, from));
        let to = self.within(Seg::Index(1), |r| r.span(key, to));
        if from.zip(to).is_some_and(|(from, to)| from > to) {
            self.nothing_between(key);
        }
    }

    /// A number, the least there must be, `{ from, to }` or `{ min = , max = }`.
    fn range(&mut self, key: &str, v: &Value) {
        let ends = match v {
            Value::Number(n) => Some((*n, *n)),
            Value::Table(t) if !t.arr.is_empty() => match t.arr.as_slice() {
                [Value::Number(from), Value::Number(to)] => Some((*from, *to)),
                _ => None,
            },
            Value::Table(t) if t.fields.iter().any(|(k, _)| k == "min" || k == "max") => {
                let end = |name, open| t.get(name).map_or(Some(open), Value::as_number);
                let alone = t.fields.iter().all(|(k, _)| k == "min" || k == "max");
                end("min", f64::MIN).zip(end("max", f64::MAX)).filter(|_| alone)
            }
            _ => None,
        };
        match ends {
            None => self.say(VALUE, format!("'{key}' is a number, {{ from, to }} or {{ min = , max = }}")),
            Some((from, to)) if from > to => self.nothing_between(key),
            Some(_) => {}
        }
    }

    fn nothing_between(&mut self, key: &str) {
        self.say(NEVER, format!("'{key}' goes from the greater to the lesser: nothing falls into it"));
    }

    /// The place of a name among those a field takes.
    fn name(&mut self, key: &str, v: &Value, all: &[&str]) -> Option<usize> {
        let at = v.as_str().and_then(|n| all.iter().position(|x| *x == n));
        if at.is_none() {
            let wrong = match v.as_str() {
                Some(n) => format!("'{key}': there is no '{n}'"),
                None => format!("'{key}' is a name"),
            };
            self.say(NAME, format!("{wrong}: it takes {}", listed(all)));
        }
        at
    }

    /// A community, a calling or a dream: a row of the game's configs.
    fn row(&mut self, key: &str, v: &Value) {
        let Some(name) = v.as_str() else { return self.say(NAME, format!("'{key}' is a name")) };
        let Some(rows) = self.rows else { return };
        let (what, all) = match key {
            "calling" => ("calling", &rows.callings),
            "faction" => ("community", &rows.communities),
            _ => ("dream", &rows.dreams),
        };
        if !all.iter().any(|row| row == name) {
            self.say(
                ROW,
                format!(
                    "the linked game has no {what} '{name}': unless another module brings it, the game leaves the story out"
                ),
            );
        }
    }

    fn mask(&mut self, key: &str, v: &Value, mut one: impl FnMut(&mut Self, &Value)) {
        match v {
            Value::String(_) => one(self, v),
            Value::Table(t) if !t.arr.is_empty() && t.fields.is_empty() => self.items(&t.arr, one),
            _ => self.say(SHAPE, format!("'{key}' is a name or a list of names")),
        }
    }

    /// Somebody of the cast: his place in it.
    fn role(&mut self, key: &str, name: Option<&str>) -> Option<usize> {
        let Some(roles) = &self.roles else {
            if name.is_none() {
                self.say(ROLE, format!("'{key}' names somebody of the cast"));
            }
            return None;
        };
        let found = roles.iter().find(|(role, _)| Some(role.as_str()) == name).map(|(_, slot)| *slot);
        if found.is_none() {
            let all: Vec<&str> = roles.iter().map(|(role, _)| role.as_str()).collect();
            let wrong = match name {
                Some(n) => format!("'{key}': nobody in `cast` is called '{n}'"),
                None => format!("'{key}' names somebody of the cast"),
            };
            let message = format!("{wrong}: there are {}", all.join(", "));
            self.say(ROLE, message);
        }
        found
    }

    fn needs_on(&mut self, what: &str) {
        if self.on == Some(false) {
            self.say(TOGETHER, format!("'{what}' is asked only in a story `on` something that happened"));
        }
    }

    // ---- conditions -----------------------------------------------------------------------------

    /// Reads conditions that are counted together.
    fn counted(&mut self, f: impl FnOnce(&mut Self)) {
        let outside = std::mem::take(&mut self.conditions);
        f(self);
        let count = std::mem::replace(&mut self.conditions, outside);
        if count > CONDITIONS {
            self.say(TOO_MANY, format!("there are {count} conditions here: {CONDITIONS} are the most"));
        }
    }

    /// What is asked of somebody; `no`: inside a `no`.
    fn person(&mut self, v: &Value, no: bool) {
        match v {
            Value::Table(t) if t.arr.is_empty() => self.fields(t, |r, key, v| r.of_person(key, v, no)),
            _ => self.say(
                SHAPE,
                "what is asked of somebody is written { condition = value }, {} when nothing is asked",
            ),
        }
    }

    fn of_person(&mut self, key: &str, v: &Value, no: bool) {
        match key {
            // where somebody is cast, not what is asked of him
            "later" => {
                self.truth(key, v);
                return;
            }
            "no" if no => return self.say(TOGETHER, "'no' within 'no'"),
            "no" => return self.person(v, true),
            names::KNOWS_PLAYER if v.is_bool() => {}
            names::KNOWS_PLAYER if v.is_string() || v.arr().first().is_some_and(Value::is_string) => self
                .mask(key, v, |r, one| {
                    r.name(key, one, names::TIES);
                }),
            _ if names::FLAGS.contains(&key) => {
                self.truth(key, v);
            }
            _ if names::MEASURES.contains(&key) => self.range(key, v),
            "rank" => self.rank(v),
            "calling" | "faction" | "dream" => self.mask(key, v, |r, one| r.row(key, one)),
            "place" => self.mask(key, v, |r, one| {
                r.name(key, one, names::PLACES);
            }),
            "part" => {
                self.needs_on(key);
                self.mask(key, v, |r, one| {
                    r.name(key, one, names::PARTS);
                });
            }
            "with" | "fellow" => {
                self.role(key, v.as_str());
            }
            "tie" | "bond" | "within" => {
                return self.each(key, v, "'?' names whom it is about: { somebody = ... }", |r, whom, v| {
                    r.role(key, Some(whom));
                    match key {
                        "tie" => r.range(key, v),
                        "bond" => r.mask(key, v, |r, one| {
                            r.name(key, one, names::TIES);
                        }),
                        _ => r.spans(key, v),
                    }
                });
            }
            "needs" | "counts" | "has" | "after" => {
                let all = match key {
                    "needs" => names::NEEDS,
                    "counts" => names::TALLIES,
                    "has" => names::LOADS,
                    _ => names::ENTRIES,
                };
                return self.each(key, v, "'?' is written { name = value }", |r, what, v| {
                    r.name(key, &Value::from(what), all);
                    if key == "after" { r.spans(key, v) } else { r.range(key, v) }
                });
            }
            "more" => match (v.get("count"), v.get("than")) {
                (Some(count), Some(than)) => {
                    self.within(Seg::key("count"), |r| r.name(key, count, names::TALLIES));
                    self.within(Seg::key("than"), |r| r.role(key, than.as_str()));
                }
                _ => self.say(SHAPE, "'more' is written { count = \"beasts\", than = \"somebody\" }"),
            },
            _ => return self.say(FIELD, format!("nothing is known of '{key}' to ask of somebody")),
        }
        self.conditions += 1;
    }

    fn rank(&mut self, v: &Value) {
        let [from, to] = v.arr() else {
            self.name("rank", v, names::RANKS);
            return;
        };
        let from = self.within(Seg::Index(0), |r| r.name("rank", from, names::RANKS));
        let to = self.within(Seg::Index(1), |r| r.name("rank", to, names::RANKS));
        if from.zip(to).is_some_and(|(from, to)| from > to) {
            self.nothing_between("rank");
        }
    }

    /// A table of conditions of one kind, each a condition of its own.
    fn each(&mut self, key: &str, v: &Value, form: &str, mut one: impl FnMut(&mut Self, &str, &Value)) {
        match v {
            Value::Table(t) if !t.fields.is_empty() => self.fields(t, |r, name, v| {
                r.conditions += 1;
                one(r, name, v);
            }),
            _ => self.say(SHAPE, form.replace('?', key)),
        }
    }

    /// `when`: of the hour and the world, and of anybody of the cast by his name.
    fn when(&mut self, v: &Value) {
        match v {
            Value::Table(t) if t.arr.is_empty() => self.fields(t, Self::condition),
            _ => self.say(SHAPE, "'when' is written { condition = value, somebody = { ... } }"),
        }
    }

    fn condition(&mut self, key: &str, v: &Value) {
        match key {
            "hour" => {
                if v.arr().len() == 2 {
                    self.items(v.arr(), |r, one| r.number(key, one, 0.0, 24.0));
                } else {
                    self.say(SHAPE, "'hour' is { from, to }, over midnight too");
                }
            }
            "after_emission" => self.spans(key, v),
            "age" => self.range(key, v),
            "amount" => {
                if self.on == Some(false) && self.event == Some(false) {
                    self.say(TOGETHER, "'amount' is asked only of something that happened: `on` or `event`");
                }
                self.range(key, v);
            }
            "ago" => {
                self.needs_on(key);
                self.spans(key, v);
            }
            "foes" => {
                if self.attacked == Some(false) {
                    self.say(TOGETHER, "'foes' is asked only with `call = \"attacked\"`");
                }
                self.range(key, v);
            }
            "chance" => self.number(key, v, 1.0, 100.0),
            "by" => {
                let happened = self.on != Some(false) || self.event != Some(false);
                if !happened && self.attacked == Some(false) {
                    self.say(
                        TOGETHER,
                        "'by' is asked only of something that happened, `on` or `event`, and with `call = \"attacked\"`",
                    );
                }
                let narrow = self.attacked == Some(true) || self.event == Some(true);
                self.mask(key, v, |r, one| {
                    let known = r.name(key, one, names::CAUSES).is_some();
                    let holds = one.as_str().is_some_and(|name| names::ATTACKERS.contains(&name));
                    if known && !holds && narrow {
                        let all = listed(names::ATTACKERS);
                        r.say(NEVER, format!("an attack and an `event` are 'by' {all}: this never holds"));
                    }
                });
            }
            "why" => self.mask(key, v, |r, one| {
                r.name(key, one, names::MOTIVES);
            }),
            _ => {
                // a story that is not at hand may have anybody
                let known = match &self.roles {
                    Some(roles) => roles.iter().any(|(role, _)| role == key),
                    None => v.is_table(),
                };
                return if known {
                    self.person(v, false);
                } else {
                    self.say(
                        FIELD,
                        format!("'when': neither a condition nor somebody of the cast is called '{key}'"),
                    );
                };
            }
        }
        self.conditions += 1;
    }

    // ---- lines ----------------------------------------------------------------------------------

    /// `{ "tie", "asker", "friend", -20 }`.
    fn deed(&mut self, v: &Value) {
        let written = v.as_table().filter(|t| t.fields.is_empty()).and_then(|t| t.arr.split_first());
        let Some((what, args)) = written.and_then(|(what, args)| Some((what.as_str()?, args))) else {
            return self.say(SHAPE, "what a line does is written { \"tie\", \"somebody\", \"another\", 10 }");
        };
        let Some(deed) = names::DEEDS.iter().find(|d| d.name == what) else {
            let all: Vec<&str> = names::DEEDS.iter().map(|d| d.name).collect();
            return self.within(Seg::Index(0), |r| {
                r.say(NAME, format!("no line can do '{what}': it can {}", listed(&all)));
            });
        };
        let count = deed.takes.len();
        if args.len() != count {
            let s = if count == 1 { "" } else { "s" };
            return self.say(SHAPE, format!("'{what}' takes {count} value{s}: {}", deed.form));
        }
        for (i, (arg, v)) in deed.takes.iter().zip(args).enumerate() {
            self.within(Seg::Index(i + 1), |r| match arg {
                Arg::Somebody => {
                    r.role(what, v.as_str());
                }
                Arg::Number(least, most) => r.number(what, v, *least, *most),
                Arg::Dream => r.row("dream", v),
                Arg::Tie | Arg::Load | Arg::Tally | Arg::Entry => {
                    let all = match arg {
                        Arg::Tie => names::TIES,
                        Arg::Load => names::LOADS,
                        Arg::Tally => names::TALLIES,
                        _ => names::REMEMBERED,
                    };
                    r.name(what, v, all);
                }
            });
        }
    }

    fn does(&mut self, v: &Value) {
        let Some(t) = v.as_table().filter(|t| t.fields.is_empty()) else {
            return self.say(SHAPE, "'does' is a list of what the line does");
        };
        self.comes |= !t.arr.is_empty();
        if t.arr.len() > DEEDS {
            self.say(TOO_MANY, format!("a line does {DEEDS} things at most"));
        } else if t.arr.first().is_some_and(Value::is_string) {
            self.deed(v);
        } else {
            self.items(&t.arr, Self::deed);
        }
    }

    fn stirs(&mut self, v: &Value) {
        self.comes = true;
        match v.arr() {
            [] => self.say(SHAPE, "'stirs' is a list of what readers may do"),
            all if all.len() > STIRS => {
                self.say(TOO_MANY, format!("a line stirs readers to {STIRS} things at most"));
            }
            [Value::String(_), ..] => self.stir(v),
            all => self.items(all, Self::stir),
        }
    }

    /// `{ "search", chance = 20, most = 2, reach = "6h", when = { reader = { ... } } }`.
    fn stir(&mut self, v: &Value) {
        let (Some(t), [what @ Value::String(_)]) = (v.as_table(), v.arr()) else {
            return self.say(SHAPE, "what readers may do is written { \"search\", chance = 20 }");
        };
        self.within(Seg::Index(0), |r| {
            r.name("stirs", what, names::MOVES);
            if what.as_str() == Some("pursue") && r.on == Some(false) {
                r.say(TOGETHER, "'pursue' needs somebody the story is `on`");
            }
        });
        self.fields(t, |r, key, v| match key {
            "chance" => r.number(key, v, 1.0, 100.0),
            "most" => r.number(key, v, 1.0, 8.0),
            "reach" => {
                r.span(key, v);
            }
            "when" => {
                // two people of its own
                let two = vec![("writer".to_owned(), names::FIRST), ("reader".to_owned(), names::HELPER)];
                let cast = r.roles.replace(two);
                r.counted(|r| r.when(v));
                r.roles = cast;
            }
            _ => r.say(FIELD, format!("a stir has no '{key}': it has chance, most, reach and when")),
        });
    }

    /// Every `$word` of a text is somebody of the cast, a part or something the matter has.
    fn words(&mut self, text: &str) {
        for part in text.split('$').skip(1) {
            let end = part.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(part.len());
            let word = part.get(..end).unwrap_or_default();
            if word.is_empty() {
                self.say(WORD, "a '$' stands before a name: $place, $money, somebody of the cast");
                continue;
            }
            if names::WORDS.contains(&word)
                || self.roles.as_ref().is_none_or(|roles| roles.iter().any(|(role, _)| role == word))
            {
                continue;
            }
            match &self.parts {
                Some(parts) if !parts.iter().any(|part| part == word) => {
                    self.say(WORD, format!("nobody and nothing is called '${word}'"));
                }
                Some(_) if self.in_part => {
                    self.say(WORD, format!("a part has no other part in it: '${word}'"));
                }
                _ => {}
            }
        }
    }

    /// The texts of one language.
    fn said(&mut self, language: &str, v: &Value) {
        let good = |v: &Value| v.as_str().is_some_and(|s| !s.is_empty());
        match v {
            Value::String(s) if !s.is_empty() => self.words(s),
            Value::Table(t) if !t.arr.is_empty() && t.fields.is_empty() && t.arr.iter().all(good) => {
                if t.arr.len() > VARIANTS {
                    self.say(TOO_MANY, format!("'{language}' has more than {VARIANTS} variants"));
                }
                self.items(&t.arr, |r, one| r.words(one.as_str().unwrap_or_default()));
            }
            _ => self.say(SHAPE, format!("'{language}' is a text or a list of texts")),
        }
    }

    /// One line; `by` says it when it names nobody. Who says it, by his place in the cast.
    fn line(&mut self, v: &Value, by: usize) -> Option<usize> {
        self.lines += 1;
        let Some(t) = v.as_table() else {
            self.say(SHAPE, "a line is a table");
            return None;
        };
        let mut who = Some(by);
        let mut languages = Vec::new();
        self.fields(t, |r, key, v| match key {
            "who" => who = r.role(key, v.as_str()),
            "to" => {
                r.role(key, v.as_str());
            }
            "after" => r.after(v),
            "wait" => {
                r.span(key, v);
            }
            "when" => r.counted(|r| r.when(v)),
            "does" => r.does(v),
            "stirs" => r.stirs(v),
            "voices" => r.voices(v),
            "tells" => {
                if r.truth(key, v) {
                    r.comes = true;
                    if r.on == Some(false) {
                        r.say(TOGETHER, "'tells' hands on what happened: the story is `on` nothing");
                    }
                }
            }
            "ends" => {
                if r.truth(key, v) && t.get("lines").is_some() {
                    r.say(TOGETHER, "a line that `ends` the story has no lines of its own");
                }
            }
            "lines" if r.branches => r.steps(v),
            "lines" => r.say(TOGETHER, "only a line of `lines` has lines of its own"),
            // a field of the story in a line is a slip, not a language of that name
            _ if super::edit::is_language(key) => {
                languages.push(key.to_owned());
                r.said(key, v);
            }
            _ => r.say(FIELD, format!("a line has no '{key}'")),
        });
        if languages.is_empty() {
            self.say(SHAPE, "nothing is said: rus = \"...\", eng = \"...\"");
        } else {
            self.texts.push((self.path.clone(), languages));
        }
        who
    }

    /// `voices`: other words of the line for whoever is such a one.
    fn voices(&mut self, v: &Value) {
        match v.as_table() {
            Some(t) if !t.arr.is_empty() && t.fields.is_empty() => {
                if t.arr.len() > VOICES {
                    self.say(TOO_MANY, format!("a line has {VOICES} voices at most"));
                }
                self.items(&t.arr, Self::voice);
            }
            _ => self.say(SHAPE, "'voices' is a list of { as = { ... }, rus = \"...\", eng = \"...\" }"),
        }
    }

    fn voice(&mut self, v: &Value) {
        let Some(t) = v.as_table().filter(|t| t.arr.is_empty()) else {
            return self.say(SHAPE, "a voice is written { as = { ... }, rus = \"...\", eng = \"...\" }");
        };
        let mut languages = Vec::new();
        self.counted(|r| {
            r.fields(t, |r, key, v| match key {
                "as" => r.person(v, false),
                "when" => r.when(v),
                _ if super::edit::is_language(key) => {
                    languages.push(key.to_owned());
                    r.said(key, v);
                }
                _ => r.say(FIELD, format!("a voice has no '{key}': it has as, when and its texts")),
            });
        });
        let asks = |key: &str| t.get(key).is_some_and(|v| !v.fields().is_empty());
        if !asks("as") && !asks("when") {
            self.say(SHAPE, "whose voice is it? 'as' says who speaks so, 'when' what else is asked");
        }
        if languages.is_empty() {
            self.say(SHAPE, "nothing is said: rus = \"...\", eng = \"...\"");
        } else {
            self.texts.push((self.path.clone(), languages));
        }
    }

    fn after(&mut self, v: &Value) {
        let [from, to] = v.arr() else {
            self.span("after", v);
            return;
        };
        let from = self.within(Seg::Index(0), |r| r.span("after", from));
        let to = self.within(Seg::Index(1), |r| r.span("after", to));
        if from.zip(to).is_some_and(|(from, to)| from > to) {
            self.say(VALUE, "'after' goes from the shorter span to the longer one");
        }
    }

    /// One line, or several of which the first that fits is said. Who says each.
    fn step(&mut self, v: &Value, by: usize) -> Vec<Option<usize>> {
        let several = v.as_table().filter(|t| !t.arr.is_empty());
        let Some(t) = several else { return vec![self.line(v, by)] };
        if !t.fields.is_empty() {
            self.say(SHAPE, "a line, or a list of lines of which the first that fits is said");
            return Vec::new();
        }
        t.arr.iter().enumerate().map(|(i, one)| self.within(Seg::Index(i), |r| r.line(one, by))).collect()
    }

    /// The first line is the first's; an offer another one may tell. Every choice of it is the
    /// same one's.
    fn opening(&mut self, who: &[Option<usize>]) {
        let Some(first) = who.first().copied().flatten() else { return };
        if self.offers == Some(false) && first != names::FIRST {
            self.say(TOGETHER, "the first of the cast writes the first line");
        } else if self.offers == Some(true) && self.roles.is_some() && !self.present.contains(&first) {
            self.say(TOGETHER, "whoever writes the first line is there from the beginning");
        } else if let Some(i) = who.iter().position(|one| one.is_some_and(|slot| slot != first)) {
            self.within(Seg::Index(i), |r| {
                r.say(TOGETHER, "every choice of the first line has the same `who`");
            });
        }
    }

    // ---- parts ----------------------------------------------------------------------------------

    /// `parts`: pieces of text a `$name` puts in.
    fn parts(&mut self, v: &Value) {
        let Some(t) = v.as_table().filter(|t| t.arr.is_empty() && !t.fields.is_empty()) else {
            return self.say(SHAPE, "'parts' is written { name = { rus = \"...\", eng = \"...\" } }");
        };
        self.in_part = true;
        self.fields(t, |r, name, v| {
            if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
                r.say(NAME, format!("'{name}': the name of a part is letters, digits and '_'"));
            }
            let somebody = r.roles.as_ref().is_some_and(|roles| roles.iter().any(|(role, _)| role == name));
            if somebody || names::WORDS.contains(&name) {
                r.say(NAME, format!("'{name}': '${name}' means something else already"));
            }
            r.part(v);
        });
        self.in_part = false;
    }

    /// The texts of one part, and those it has for a case.
    fn part(&mut self, v: &Value) {
        let Some(t) = v.as_table().filter(|t| t.arr.is_empty()) else {
            return self.say(SHAPE, "a part is written { rus = \"...\", eng = \"...\" }");
        };
        let mut languages = Vec::new();
        self.fields(t, |r, key, v| {
            if is_language(key) {
                languages.push(key.to_owned());
                r.said(key, v);
                return;
            }
            let community = |rows: &LifeRows| rows.communities.iter().any(|name| name == key);
            if names::SHOTS.contains(&key) {
                if r.on == Some(false) {
                    r.say(TOGETHER, format!("'{key}' is what the `doer` shot with: the story is `on` nothing"));
                }
            } else if r.rows.is_some_and(|rows| !community(rows)) {
                r.say(
                    ROW,
                    format!(
                        "'{key}' is no language, nothing the doer shot with and no community of the linked game: unless another module brings it, the game leaves the story out"
                    ),
                );
            }
            r.aside(v);
        });
        if languages.is_empty() {
            self.say(SHAPE, "a part says nothing when no case fits: rus = \"...\", eng = \"...\"");
        } else {
            self.texts.push((self.path.clone(), languages));
        }
    }

    // ---- the story ------------------------------------------------------------------------------

    fn cast(&mut self, v: &Value, order: &[String]) {
        let Some(t) = v.as_table().filter(|t| t.arr.is_empty() && !t.fields.is_empty()) else {
            return self.say(SHAPE, "'cast' is written { somebody = { ... }, another = { ... } }");
        };
        let mut roles: Vec<(String, usize)> = Vec::new();
        let mut taken = [false; names::CAST];
        for (name, slot, there) in [
            ("doer", names::DOER, self.on),
            ("victim", names::VICTIM, self.on),
            ("helper", names::HELPER, self.asks),
            ("other", names::VICTIM, self.event),
            ("wanted", names::VICTIM, self.killer),
        ] {
            if there != Some(false) {
                roles.push((name.to_owned(), slot));
                taken[slot] |= there == Some(true);
            }
        }
        let mut writes = false;
        for name in order {
            // whom the matter itself names is counted on once he stands in the cast
            if let Some((_, slot)) = roles.iter().find(|(role, _)| role == name) {
                if *slot != names::HELPER {
                    self.present.push(*slot);
                }
                continue;
            }
            let slot = taken.iter().position(|t| !t);
            match slot {
                Some(slot) => taken[slot] = true,
                None => self.within(Seg::key(name), |r| {
                    r.say(TOO_MANY, format!("the cast is too large: '{name}' has no place in it"));
                }),
            }
            let slot = slot.unwrap_or(names::CAST);
            let later = t.get(name).is_some_and(|v| v.get_bool("later", false));
            if !later || slot == names::FIRST {
                self.present.push(slot);
            }
            if slot == names::FIRST {
                writes = true;
                if later {
                    self.within(Seg::key(name), |r| {
                        r.say(TOGETHER, "the first of the cast is not cast later");
                    });
                }
            }
            roles.push((name.clone(), slot));
        }
        if !writes {
            self.say(SHAPE, "'cast' names nobody who writes");
        }
        self.roles = Some(roles);
        self.fields(t, |r, _, v| r.person(v, false));
    }

    fn head(&mut self, key: &str, v: &Value) {
        match key {
            "on" => {
                self.name(key, v, names::ENTRIES);
            }
            "event" => {
                if v.as_str().is_none_or(str::is_empty) {
                    self.say(VALUE, "'event' is the name the scripts of the game call it by");
                }
            }
            "offer" => self.mask(key, v, |r, one| {
                r.name(key, one, names::OFFERS);
            }),
            "call" => {
                self.name(key, v, names::CALLS);
            }
            "good" => {
                self.name(key, v, names::GOODS);
            }
            "pay" | "loud" => self.number(key, v, 0.0, 100.0),
            "weight" => self.number(key, v, 1.0, 1000.0),
            "long" | "urgent" | "own_net" | "to_player" => {
                self.truth(key, v);
            }
            "rest" if v.as_str() == Some("never") => {}
            "rest" | "reach" => {
                self.span(key, v);
            }
            // each is read in its turn
            "story" | "id" | "edit" | "off" | "cast" | "when" | "parts" | "lines" | "face" | "thanks" => {}
            _ if names::TURNS.iter().any(|(turn, _)| *turn == key) => {}
            _ => self.say(FIELD, format!("a story has no '{key}'")),
        }
    }

    fn story(&mut self, v: &Value, cast: &[String], whole: bool) {
        let Some(t) = v.as_table() else { return self.say(SHAPE, "a story file returns one table") };
        if !t.arr.is_empty() {
            self.within(Seg::Index(0), |r| {
                r.say(SHAPE, "a story is written { name = value }: its lines stand in `lines`");
            });
        }
        self.stand(v, whole);
        self.fields(t, Self::head);
        self.heads_together(v, whole);

        self.counted(|r| {
            match v.get("cast") {
                Some(cast_of) => r.within(Seg::key("cast"), |r| r.cast(cast_of, cast)),
                None if whole => r.say(SHAPE, "there is no 'cast'"),
                None => {}
            }
            if let Some(when) = v.get("when") {
                r.within(Seg::key("when"), |r| r.when(when));
            }
        });

        if let Some(parts) = v.get("parts") {
            self.within(Seg::key("parts"), |r| r.parts(parts));
        }
        match v.get("lines") {
            Some(lines) => self.within(Seg::key("lines"), |r| r.steps(lines)),
            None if whole => self.say(SHAPE, "there is no 'lines': a list of what is said"),
            None => {}
        }
        for &(turn, by) in names::TURNS {
            let Some(said) = v.get(turn) else { continue };
            self.within(Seg::key(turn), |r| {
                if r.asks == Some(false) && ![names::DEAD, names::SILENCE].contains(&turn) {
                    r.say(TOGETHER, "only a call has such a line");
                }
                r.step(said, by);
            });
        }
        for aside in ["face", "thanks"] {
            if let Some(said) = v.get(aside) {
                self.within(Seg::key(aside), |r| r.aside(said));
            }
        }
        if self.lines > LINES {
            self.say(TOO_MANY, format!("a story has {LINES} lines at most, every choice counted"));
        }
        self.languages();
        let answered = self.asks == Some(true) || self.event == Some(true) || v.get_bool("to_player", false);
        if whole && !answered && !self.comes {
            self.say(
                NOTHING,
                "nothing comes of it: no line `does`, `stirs` or `tells` anything and nobody is called",
            );
        }
    }

    /// What kind of story it is, as far as the fields at hand say.
    fn stand(&mut self, v: &Value, whole: bool) {
        let there = |yes: bool| (whole || yes).then_some(yes);
        // a name, or a list of it alone
        let is = |key: &str, name: &str| {
            let one = |v: &Value| match v.arr() {
                [] => v.as_str() == Some(name),
                all => all.iter().all(|v| v.as_str() == Some(name)),
            };
            (whole || v.has(key)).then(|| v.get(key).is_some_and(one))
        };
        self.on = there(v.has("on"));
        self.event = there(v.has("event"));
        self.asks = there(v.has("call") || v.has("offer"));
        self.offers = there(v.has("offer"));
        self.killer = is("offer", "killer");
        self.attacked = is("call", "attacked");
        self.parts = (whole || v.has("parts")).then(|| {
            let parts = v.get("parts").map(Value::fields).unwrap_or_default();
            parts.iter().map(|(name, _)| name.to_string()).collect()
        });
    }

    /// The fields of the head that do not go with one another.
    fn heads_together(&mut self, v: &Value, whole: bool) {
        for key in ["on", "event", "offer"].into_iter().filter(|key| v.has(key)).skip(1) {
            self.within(Seg::key(key), |r| {
                r.say(TOGETHER, "a story has one beginning: `on`, `event` or `offer`");
            });
        }
        let call = v.get("call").and_then(Value::as_str);
        if v.has("call") && v.has("offer") {
            self.within(Seg::key("call"), |r| {
                r.say(TOGETHER, "an `offer` is a call of its own kind already");
            });
        } else if whole && call == Some("missing") && !v.has("on") {
            self.within(Seg::key("call"), |r| {
                r.say(TOGETHER, "somebody is missed `on = \"missing\"` or by an `offer`");
            });
        }
        let artefacts = v.get("good").and_then(Value::as_str) == Some(names::ARTEFACTS);
        let wrong = match call {
            Some("sale") => None,
            Some("goods") => artefacts.then_some("artefacts are only sold: `call = \"sale\"`"),
            _ if whole || v.has("call") => Some("'good' is of a call for `goods` and of a `sale`"),
            _ => None,
        };
        if let Some(wrong) = wrong.filter(|_| v.has("good")) {
            self.within(Seg::key("good"), |r| r.say(TOGETHER, wrong));
        }
        for key in ["long", "to_player"] {
            if self.asks == Some(true) && v.get(key).and_then(Value::as_bool) == Some(true) {
                self.within(Seg::key(key), |r| {
                    r.say(TOGETHER, "a call is neither `long` nor `to_player`");
                });
            }
        }
    }

    /// `lines` of the story, or of a line: what is said once that line has been.
    fn steps(&mut self, v: &Value) {
        let Some(t) = v.as_table().filter(|t| !t.arr.is_empty() && t.fields.is_empty()) else {
            return self.say(SHAPE, "'lines' is a list of what is said");
        };
        let opens = !std::mem::replace(&mut self.branches, true);
        if self.steps <= STEPS && self.steps + t.arr.len() > STEPS {
            self.say(TOO_MANY, format!("a story has {STEPS} lines at most, a choice counted as one"));
        }
        self.steps += t.arr.len();
        for (i, one) in t.arr.iter().enumerate() {
            self.within(Seg::Index(i), |r| {
                let who = r.step(one, names::FIRST);
                if i == 0 && opens {
                    r.opening(&who);
                }
            });
        }
        self.branches = !opens;
    }

    /// `face`, `thanks`: texts alone.
    fn aside(&mut self, v: &Value) {
        let Some(t) = v.as_table().filter(|t| !t.fields.is_empty()) else {
            return self.say(SHAPE, "it is written { rus = \"...\", eng = \"...\" }");
        };
        self.fields(t, |r, key, v| {
            if is_language(key) {
                r.said(key, v);
            } else {
                r.say(FIELD, format!("there is no language '{key}'"));
            }
        });
        let languages: Vec<String> =
            t.fields.iter().map(|(k, _)| k.to_string()).filter(|k| is_language(k)).collect();
        if !languages.is_empty() {
            self.texts.push((self.path.clone(), languages));
        }
    }

    /// The texts that lack a language another text of the story has.
    fn languages(&mut self) {
        let texts = std::mem::take(&mut self.texts);
        let mut all: Vec<&String> = texts.iter().flat_map(|(_, languages)| languages).collect();
        all.sort_unstable();
        all.dedup();
        for (path, said) in &texts {
            let missing: Vec<&str> = all.iter().filter(|l| !said.contains(l)).map(|l| l.as_str()).collect();
            if !missing.is_empty() {
                self.issues.push(Issue::new(
                    LANGUAGE,
                    path.clone(),
                    format!(
                        "no text in {}, which the story has elsewhere: the game says this one in another language",
                        missing.join(", ")
                    ),
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_of_time() {
        assert_eq!(seconds("30m"), Some(1800));
        assert_eq!(seconds("1d12h"), Some(DAY + 12 * HOUR));
        assert_eq!(seconds("3650d"), Some(LONGEST));
        for wrong in ["", "5", "h", "5 h", "-5h", "5w", "1.5h", "3651d", "99999999999d", "5ч"] {
            assert_eq!(seconds(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn names_as_a_sentence_lists_them() {
        assert_eq!(listed(&["one"]), "one");
        assert_eq!(listed(names::RANKS), "novice, experienced, veteran or master");
        assert!(listed(names::ENTRIES).contains("asset.reference"));
    }
}
