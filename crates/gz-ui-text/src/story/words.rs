//! What the names of a story mean, in the words of the window: what happened, what is asked of
//! somebody, what a line does. A name the lists do not hold is shown as it is written.

use gz_luadata::Value;
use gz_ui::{Icon, Tx, tr};

/// A name of the format and what it means.
pub type Word = (&'static str, &'static str);

pub const HAPPENED: &[Word] = &[
    ("killed", "Somebody is killed"),
    ("lost", "The Zone takes somebody"),
    ("wounded", "Somebody is wounded"),
    ("saved", "Somebody is saved"),
    ("fought", "A skirmish is over"),
    ("fled", "Somebody runs from beasts"),
    ("robbed", "Somebody is robbed"),
    ("paid_toll", "Somebody pays for the passage"),
    ("came_in", "Somebody comes into the Zone"),
    ("left", "Somebody leaves the Zone alive"),
    ("joined", "Somebody joins a group or a faction"),
    ("turned", "Somebody goes mad"),
    ("place_taken", "A place is taken by force"),
    ("place_lost", "A place is lost"),
    ("place_given", "A place is left behind"),
    ("place_settled", "A place is settled"),
    ("nest_cleared", "A lair is cleared"),
    ("nest_settled", "Beasts make a lair"),
    ("hunted", "Somebody brings down beasts"),
    ("found", "Somebody finds artefacts"),
    ("delivered", "A caravan gets through"),
    ("caravan_lost", "A caravan is lost"),
    ("ordered", "A caravan or a raid sets out"),
    ("campaign_began", "Factions go to war"),
    ("campaign_over", "A war is over"),
    ("truce_made", "A truce is made"),
    ("emission", "An emission has passed"),
    ("storm", "A psy-storm has passed"),
    ("missing", "Somebody has not come home"),
    ("found_dead", "Somebody is found dead"),
    ("succeeded", "Somebody takes another one's post"),
    ("dream_reached", "A dream comes true"),
    ("rose", "Somebody rises in rank"),
    ("evening", "An evening at another one's fire"),
    ("helped", "Somebody helps another one"),
    ("threat", "Somebody is threatened"),
    ("told", "A word is passed on"),
    ("answered", "A call for help is answered"),
    ("unanswered", "A call for help is not answered"),
    ("cheated", "Somebody is not paid"),
    ("dealt", "Two have traded"),
    ("studied", "Somebody measures a field"),
];

pub const CALLS: &[Word] = &[
    ("wounded", "Help for a wounded man"),
    ("goods", "Supplies"),
    ("sale", "A buyer"),
    ("nest", "Hands to clear a lair"),
    ("missing", "Search for a missing man"),
    ("escort", "An escort"),
    ("comrades", "Comrades for the road"),
    ("attacked", "Help in a fight"),
    ("visit", "Company at the fire"),
];

pub const OFFERS: &[Word] = &[
    ("goods", "Supplies are needed"),
    ("nest", "A lair is to be cleared"),
    ("missing", "Somebody is to be found"),
    ("killer", "A killer is to be found"),
    ("escort", "Somebody is to be escorted"),
    ("captive", "A captive is to be freed"),
];

/// The lines a call has beside the others, and those any story may have.
pub const TURNS: &[Word] = &[
    ("coming", "Somebody answers"),
    ("met", "The help is there"),
    ("cheated", "The helper is not paid"),
    ("nobody", "Nobody comes"),
    ("late", "Whoever promised does not come"),
    ("stranger", "The player helps"),
    ("dead", "Somebody of them is dead"),
    ("silence", "No word of somebody for days"),
];

/// What is asked of somebody.
pub const ASKED: &[Word] = &[
    ("rank", "Rank"),
    ("faction", "Faction"),
    ("calling", "Calling"),
    ("dream", "Dream"),
    ("place", "Place"),
    ("part", "Part in it"),
    ("courage", "Courage"),
    ("greed", "Greed"),
    ("loyalty", "Loyalty"),
    ("company", "Company"),
    ("diligence", "Diligence"),
    ("purse", "Money"),
    ("days", "Days in the Zone"),
    ("people", "People along"),
    ("needs", "Lacks"),
    ("has", "Carries"),
    ("counts", "Has done"),
    ("after", "Lived through"),
    ("home", "Is at home"),
    ("travels", "Is on the way"),
    ("leads", "Leads a group"),
    ("wounded", "Is wounded"),
    ("hunted", "Is hunted"),
    ("dead", "Is dead"),
    ("war", "The faction is at war"),
    ("player", "Is the player"),
    ("player_near", "The player is near"),
    ("knows_player", "Knows the player"),
    ("with", "Is at one place with"),
    ("fellow", "Is of one faction with"),
    ("tie", "Attitude to"),
    ("bond", "Bond with"),
    ("within", "Distance to"),
    ("more", "Has done more"),
    ("no", "Unless"),
];

/// What is asked of the hour, of the world and of the matter.
pub const WHEN: &[Word] = &[
    ("chance", "Chance, %"),
    ("hour", "Hour"),
    ("age", "Day of the decay"),
    ("after_emission", "Since the emission"),
    ("ago", "Since it happened"),
    ("amount", "How much"),
    ("by", "Who did it"),
    ("foes", "Attackers"),
    ("why", "Why the helper came"),
];

pub const DEEDS: &[Word] = &[
    ("tie", "Think better or worse of somebody"),
    ("bond", "Bind somebody to another one"),
    ("pay", "Pay"),
    ("give", "Hand something over"),
    ("visit", "Go to somebody"),
    ("pursue", "Go after somebody"),
    ("join", "Join somebody"),
    ("leave", "Leave the group"),
    ("mark", "Begin to count"),
    ("dream", "Want something else of life"),
    ("remember", "Stay in the memory"),
];

pub const MOVES: &[Word] = &[
    ("trade", "come here to trade"),
    ("search", "come here for artefacts"),
    ("hunt", "come here to hunt"),
    ("waylay", "lie in wait here"),
    ("avoid", "keep away from here"),
    ("join", "come to the writer"),
    ("pursue", "go after whoever did it"),
    ("guard", "man the posts at the writer's home"),
    ("home", "go home"),
];

pub const TIES: &[Word] = &[
    ("friend", "a friend"),
    ("debtor", "a debtor"),
    ("saviour", "a saviour"),
    ("foe", "a foe"),
    ("leader", "a leader"),
];

pub const LOADS: &[Word] =
    &[("valuables", "valuables"), ("dressings", "dressings"), ("meals", "food"), ("rounds", "ammunition")];

/// What is sold and asked for: the loads and the finds of the Zone.
pub const GOODS: &[Word] =
    &[("meals", "food"), ("dressings", "dressings"), ("rounds", "ammunition"), ("artefacts", "artefacts")];

pub const TALLIES: &[Word] = &[
    ("people", "people killed"),
    ("beasts", "beasts killed"),
    ("artefacts", "artefacts found"),
    ("outings", "outings"),
    ("wounds", "wounds"),
    ("saved", "people saved"),
    ("places", "places taken"),
];

pub const PLACES: &[Word] = &[
    ("base", "a base"),
    ("camp", "a camp"),
    ("outpost", "an outpost"),
    ("shelter", "a shelter"),
    ("field", "a field of anomalies"),
    ("lair", "a lair"),
    ("source", "a way into the Zone"),
    ("neutral", "a neutral place"),
    ("underground", "underground"),
];

pub const PARTS: &[Word] = &[
    ("did", "did it"),
    ("suffered", "suffered it"),
    ("saw", "saw it"),
    ("heard", "heard it from near by"),
    ("told", "was told of it"),
];

pub const CAUSES: &[Word] = &[
    ("unknown", "nobody knows"),
    ("person", "people"),
    ("beast", "beasts"),
    ("hazard", "an emission or a storm"),
    ("field", "an anomaly"),
    ("wound", "wounds"),
    ("script", "the plot"),
    ("player", "the player"),
];

pub const MOTIVES: &[Word] = &[
    ("none", "no reason"),
    ("pay", "for the pay"),
    ("friend", "for a friend"),
    ("kindness", "out of kindness"),
    ("duty", "out of duty"),
];

/// The word of a name in one of the lists.
#[must_use]
pub fn of(list: &[Word], name: &str) -> Tx<'static> {
    match list.iter().find(|(one, _)| *one == name) {
        Some((_, word)) => Tx::ui_in("story", *word),
        None => Tx::raw(name.to_owned()),
    }
}

/// A value on one line, as the file has it.
fn inline(v: &Value) -> String {
    match v {
        Value::Nil => "nil".to_owned(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => gz_luadata::format_number(*n),
        Value::String(s) => gz_luadata::quote(s),
        Value::Table(t) if t.is_empty() => "{}".to_owned(),
        Value::Table(t) => {
            let named = t.fields.iter().map(|(key, v)| match gz_luadata::is_ident(key) {
                true => format!("{key} = {}", inline(v)),
                false => format!("[{}] = {}", gz_luadata::quote(key), inline(v)),
            });
            let all: Vec<String> = t.arr.iter().map(inline).chain(named).collect();
            format!("{{ {} }}", all.join(", "))
        }
    }
}

/// A value the way a person writes it in a field: a word without its quotes, a list of them after
/// commas, a range from and to; anything else as the file has it. [`read`] takes it back.
#[must_use]
pub fn shown(v: &Value) -> String {
    let plain = |v: &Value| match v {
        Value::String(s) if !s.contains([',', '{', '"']) => Some(s.to_string()),
        Value::Number(_) | Value::Bool(_) => Some(inline(v)),
        _ => None,
    };
    if let Some(one) = plain(v) {
        return one;
    }
    let all: Option<Vec<String>> = v.arr().iter().map(plain).collect();
    match all {
        Some(all) if !all.is_empty() && v.fields().is_empty() => all.join(", "),
        _ => inline(v),
    }
}

/// What is typed does not read as a value yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unfinished;

/// What a field holds, as a value; nothing of an empty one, an error of one that is not finished.
pub fn read(text: &str) -> Result<Value, Unfinished> {
    let text = text.trim();
    if text.is_empty() {
        return Ok(Value::Nil);
    }
    if text.starts_with(['{', '"', '\'']) {
        return gz_luadata::parse(&format!("return {{ {text} }}"))
            .ok()
            .and_then(|v| v.arr().first().cloned())
            .ok_or(Unfinished);
    }
    let one = |word: &str| match word.trim() {
        "" => Err(Unfinished),
        "true" => Ok(Value::from(true)),
        "false" => Ok(Value::from(false)),
        word if word.contains(['{', '}', '=', '"']) => Err(Unfinished),
        word => Ok(word.parse::<f64>().ok().filter(|n| n.is_finite()).map_or(Value::from(word), Value::from)),
    };
    let mut all = text.split(',').map(one).collect::<Result<Vec<_>, Unfinished>>()?;
    Ok(if all.len() == 1 { all.swap_remove(0) } else { all.into() })
}

/// A deed as a sentence, with the icon of its kind.
#[must_use]
pub fn deed(v: &Value) -> (Icon, Tx<'static>) {
    let arg = |i: usize| v.arr().get(i).map(shown).unwrap_or_default();
    let (a, b) = (arg(1), arg(2));
    match arg(0).as_str() {
        "tie" => {
            let by = v.arr().get(3).and_then(Value::as_number).unwrap_or_default();
            let n = shown(&by.abs().into());
            let said = if by < 0.0 {
                tr!("{a} thinks worse of {b}: -{n}", a = a, b = b, n = n)
            } else {
                tr!("{a} thinks better of {b}: +{n}", a = a, b = b, n = n)
            };
            (Icon::Relation, said)
        }
        "bond" => {
            let said = match arg(3).as_str() {
                "debtor" => tr!("{a} owes {b}", a = a, b = b),
                "saviour" => tr!("{b} once saved {a}", a = a, b = b),
                "foe" => tr!("{b} is a foe to {a}", a = a, b = b),
                "leader" => tr!("{a} follows {b}", a = a, b = b),
                _ => tr!("{b} is a friend to {a}", a = a, b = b),
            };
            (Icon::Relation, said)
        }
        "pay" => (Icon::Money, tr!("{a} pays {b} {n}", a = a, b = b, n = arg(3))),
        "give" => (
            Icon::Item,
            tr!("{a} gives {b} {what} × {n}", a = a, b = b, what = of(LOADS, &arg(3)), n = arg(4)),
        ),
        "visit" => (Icon::Way, tr!("{a} goes to {b}", a = a, b = b)),
        "pursue" => (Icon::Way, tr!("{a} goes after {b}", a = a, b = b)),
        "join" => (Icon::Squad, tr!("{a} joins {b}", a = a, b = b)),
        "leave" => (Icon::Squad, tr!("{a} leaves the group", a = a)),
        "mark" => (Icon::Timer, tr!("The count begins: {what}", what = a)),
        "dream" => (Icon::Star, tr!("{a} now wants: {what}", a = a, what = b)),
        "remember" => (
            Icon::History,
            tr!("It is remembered: {what} ({a}, {b})", what = of(HAPPENED, &a), a = b, b = arg(3)),
        ),
        _ => (Icon::Warning, Tx::raw(inline(v))),
    }
}

/// What readers may do, as a sentence.
#[must_use]
pub fn stir(v: &Value) -> Tx<'static> {
    let what = of(MOVES, v.arr().first().and_then(Value::as_str).unwrap_or_default());
    match v.get("chance").and_then(Value::as_number) {
        Some(chance) => tr!("A reader may {what} ({n}%)", what = what, n = shown(&chance.into())),
        None => tr!("A reader may {what}", what = what),
    }
}

/// A condition as it is told on a card: `Courage 20`, `not at home`, `friend: Courage 20`.
#[must_use]
pub fn condition(list: &[Word], key: &str, v: &Value, ctx: &egui::Context) -> String {
    if let ("chance", Some(n)) = (key, v.as_number()) {
        return tr!("Chance {n}%", n = shown(&n.into())).text(ctx);
    }
    let name = of(list, key).text(ctx);
    match v {
        Value::Bool(true) => name,
        Value::Bool(false) => tr!("not: {what}", what = name).text(ctx),
        Value::Table(t) if !t.fields.is_empty() => {
            let inner: Vec<String> = t.fields.iter().map(|(k, v)| condition(ASKED, k, v, ctx)).collect();
            format!("{name}: {}", inner.join(", "))
        }
        _ => match v.arr() {
            [from @ Value::Number(_), to @ Value::Number(_)] => {
                format!("{name} {}…{}", shown(from), shown(to))
            }
            _ => format!("{name} {}", shown(v)),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::{Unfinished, Value, read, shown};

    #[test]
    fn a_field_says_a_value_and_takes_it_back() {
        for text in ["veteran", "20", "-100, -20", "1h, 3d", "true", "{ first = 20 }", "{ max = 7, min = 5 }"]
        {
            assert_eq!(shown(&read(text).unwrap()), text);
        }
        assert_eq!(read(" "), Ok(Value::Nil));
        for unfinished in ["{ first = ", "10m,", "first = 20"] {
            assert_eq!(read(unfinished), Err(Unfinished), "{unfinished}");
        }
        // a text with a comma keeps its quotes, or it would come back as a list
        let comma = Value::from("one, two");
        assert_eq!(read(&shown(&comma)), Ok(comma));
    }

    #[test]
    fn every_name_of_the_format_has_its_word() {
        use gz_characters::story::names;
        let known = |list: &[super::Word], names: &[&str]| {
            for name in names {
                assert!(list.iter().any(|(one, _)| one == name), "no word for '{name}'");
            }
            assert_eq!(list.len(), names.len());
        };
        known(super::HAPPENED, names::ENTRIES);
        known(super::CALLS, names::CALLS);
        known(super::OFFERS, names::OFFERS);
        known(super::MOVES, names::MOVES);
        known(super::TIES, names::TIES);
        known(super::LOADS, names::LOADS);
        known(super::GOODS, names::GOODS);
        known(super::TALLIES, names::TALLIES);
        known(super::PLACES, names::PLACES);
        known(super::PARTS, names::PARTS);
        known(super::CAUSES, names::CAUSES);
        known(super::MOTIVES, names::MOTIVES);
        known(super::DEEDS, &names::DEEDS.iter().map(|d| d.name).collect::<Vec<_>>());
        known(super::TURNS, &names::TURNS.iter().map(|(turn, _)| *turn).collect::<Vec<_>>());
    }
}
