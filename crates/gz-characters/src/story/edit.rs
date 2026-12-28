//! What the graph of a story does to its text. Every change is one of the text as the author wrote
//! it: what it does not touch stays byte for byte, and the answer names the card to stand on.

use gz_luadata::{LuaDoc, Seg, Slot, Table, Value};

use super::graph::{child, items, ways};

/// The new text and the card that is chosen in it.
pub type Changed = Result<(String, Vec<Seg>), String>;

/// The words of a line nobody has written yet.
const UNSAID: &str = "...";

fn read(text: &str) -> Result<LuaDoc, String> {
    LuaDoc::parse(text).map_err(|e| e.to_string())
}

fn told<T>(r: Result<T, gz_luadata::LuaDataError>) -> Result<T, String> {
    r.map_err(|e| e.to_string())
}

/// Where a line stands: the list of steps it is in and which of them it is, or its turn; and which
/// of the ways of the step.
struct Place {
    /// The path of the step: `lines[2]`, `met`.
    step: Vec<Seg>,
    way: Option<usize>,
}

impl Place {
    fn of(path: &[Seg]) -> Option<Place> {
        let key = path.iter().rposition(|seg| matches!(seg, Seg::Key(_)))?;
        let listed = matches!(&path[key], Seg::Key(k) if k == "lines");
        let step = key + 1 + usize::from(listed);
        let way = match path.get(step) {
            Some(Seg::Index(n)) => Some(*n),
            _ => None,
        };
        (path.len() >= step).then(|| Place { step: path[..step].to_vec(), way })
    }

    /// The list the step is in and its number there; none of a turn.
    fn listed(&self) -> Option<(&[Seg], usize)> {
        match self.step.split_last() {
            Some((Seg::Index(n), list)) => Some((list, *n)),
            _ => None,
        }
    }
}

/// The fields of a story and of a line in the order they are written; the languages stand before
/// what comes of the line.
const ORDER: &[&str] = &[
    "story",
    "id",
    "edit",
    "off",
    "on",
    "event",
    "offer",
    "call",
    "good",
    "pay",
    "long",
    "urgent",
    "own_net",
    "to_player",
    "weight",
    "loud",
    "rest",
    "reach",
    "who",
    "to",
    "after",
    "wait",
    "cast",
    "when",
    "parts",
    "as",
    LANGUAGE,
    "voices",
    "does",
    "stirs",
    "tells",
    "ends",
    "lines",
    "coming",
    "met",
    "cheated",
    "nobody",
    "late",
    "stranger",
    "dead",
    "silence",
    "face",
    "thanks",
];
const LANGUAGE: &str = "?";

fn rank(key: &str) -> Option<usize> {
    let key = if is_language(key) { LANGUAGE } else { key };
    ORDER.iter().position(|one| *one == key)
}

/// The tables that are nothing when they are empty.
const LOOSE: &[&str] = &["when", "does", "stirs", "voices", "parts", "no", "face", "thanks"];

/// Whether a table is the story or a line of it.
fn ordered(table: &[Seg]) -> bool {
    match table.last() {
        None | Some(Seg::Index(_) | Seg::Item { .. }) => true,
        Some(Seg::Key(name)) => super::names::TURNS.iter().any(|(turn, _)| *turn == name.as_str()),
    }
}

/// Sets what a path names, with the tables that lead to it when they are not written; nil takes it
/// away, and with it a table of conditions, deeds or stirs it leaves empty.
pub fn put(text: &str, path: &[Seg], value: Value) -> Result<String, String> {
    let mut doc = read(text)?;
    if value.is_nil() {
        told(doc.remove(path))?;
        let mut at = path;
        while let Some((_, table)) = at.split_last() {
            at = table;
            let Some(Seg::Key(name)) = table.last() else { continue };
            let empty = doc.get(table).is_some_and(|v| v.is_empty());
            // somebody a `when` asks nothing of any more
            let of_when = matches!(table, [.., Seg::Key(up), _] if up == "when");
            if !empty || !(of_when || LOOSE.contains(&name.as_str())) {
                break;
            }
            told(doc.remove(table))?;
        }
        return Ok(doc.into_text());
    }
    let there = (0..path.len()).rev().find(|n| doc.get(&path[..*n]).is_some()).unwrap_or(0);
    let mut whole = value;
    for seg in path.iter().skip(there + 1).rev() {
        let mut table = Table::new();
        match seg {
            Seg::Key(k) => table.put(k, whole),
            Seg::Index(0) => table.push(whole),
            _ => return Err(format!("nothing at {}", gz_luadata::path::show(path))),
        }
        whole = table.into();
    }
    let path = &path[..path.len().min(there + 1)];
    // a field that is not written yet goes to its place among the others
    if let Some((Seg::Key(key), table)) = path.split_last()
        && ordered(table)
        && doc.get(path).is_none()
        && let Some(rank) = rank(key)
        && let Some(beside) = doc.get(table).filter(|v| !v.fields().is_empty())
    {
        let before = |key: &str| self::rank(key).is_some_and(|one| one < rank);
        let after = doc.keys(table).into_iter().map(|(key, _)| key).rfind(|key| before(key));
        let slot = match after {
            None if beside.arr().is_empty() => Slot::Head(key.clone()),
            after => Slot::Key { key: key.clone(), after },
        };
        told(doc.insert(table, slot, &whole))?;
        return Ok(doc.into_text());
    }
    told(doc.set(path, &whole))?;
    Ok(doc.into_text())
}

/// The byte a line and a column (both from 1, in characters) stand at.
fn offset(text: &str, line: u32, column: u32) -> usize {
    let start = match line {
        0 | 1 => 0,
        _ => text.match_indices('\n').nth(line as usize - 2).map_or(text.len(), |(i, _)| i + 1),
    };
    let rest = &text[start..];
    start + rest.char_indices().nth(column.max(1) as usize - 1).map_or(rest.len(), |(i, _)| i)
}

/// The value a path names as it is written: its bytes, and the indentation of the line it begins on.
fn written(doc: &LuaDoc, path: &[Seg]) -> Result<(std::ops::Range<usize>, String), String> {
    let text = doc.text();
    let span = doc.value_span(path).ok_or_else(|| format!("nothing at {}", gz_luadata::path::show(path)))?;
    let start = offset(text, span.line, span.column);
    let line = &text[offset(text, span.line, 1)..];
    let indent = line.chars().take_while(|c| matches!(c, ' ' | '\t')).collect();
    Ok((start..offset(text, span.end_line, span.end_column), indent))
}

/// The indentation the file goes in by.
fn unit(doc: &LuaDoc) -> String {
    let step = doc.keys(&[]).first().map_or(5, |(_, span)| span.column.max(2)) as usize - 1;
    let tab = doc.text().lines().any(|l| l.starts_with('\t'));
    if tab { "\t".to_owned() } else { " ".repeat(step) }
}

/// A line that is alone in its step becomes the first of a choice, as it is written.
fn choice(doc: LuaDoc, step: &[Seg]) -> Result<LuaDoc, String> {
    let (bytes, indent) = written(&doc, step)?;
    let deeper = unit(&doc);
    let nl = if doc.text().contains("\r\n") { "\r\n" } else { "\n" };
    let one = &doc.text()[bytes.clone()];
    // the lines of a long string are its own
    let one = if one.contains("[[") || one.contains("[=") {
        one.to_owned()
    } else {
        one.replace('\n', &format!("\n{deeper}"))
    };
    let mut text = doc.into_text();
    text.replace_range(bytes, &format!("{{{nl}{indent}{deeper}{one},{nl}{indent}}}"));
    read(&text)
}

/// A choice of one line becomes that line.
fn alone(doc: LuaDoc, step: &[Seg]) -> Result<LuaDoc, String> {
    let (bytes, _) = written(&doc, step)?;
    let (inner, _) = written(&doc, &child(step, Seg::Index(0)))?;
    let one = &doc.text()[inner];
    let one = if one.contains("[[") || one.contains("[=") {
        one.to_owned()
    } else {
        one.replace(&format!("\n{}", unit(&doc)), "\n")
    };
    let mut text = doc.into_text();
    text.replace_range(bytes, &one);
    read(&text)
}

/// The cast in the order it is written.
#[must_use]
pub fn cast(doc: &LuaDoc) -> Vec<String> {
    doc.keys(&[Seg::key("cast")]).into_iter().map(|(name, _)| name.to_string()).collect()
}

/// Who says a line that names nobody: the first of the cast who is not there of himself.
#[must_use]
pub fn first_of(cast: &[String]) -> Option<&String> {
    cast.iter().find(|who| !super::names::THERE.contains(&who.as_str()))
}

/// Whether a key of a line is a language.
#[must_use]
pub fn is_language(key: &str) -> bool {
    // (`who`, `off` and `met` have three letters too)
    super::validate::is_language(key) && !ORDER.contains(&key)
}

/// The place in the cast of whoever says a turn that names nobody.
#[must_use]
pub fn says(turn: &str) -> usize {
    super::names::TURNS.iter().find(|(one, _)| *one == turn).map_or(super::names::FIRST, |(_, by)| *by)
}

/// Whether a story that calls nobody may have the turn.
#[must_use]
pub fn of_anybody(turn: &str) -> bool {
    [super::names::DEAD, super::names::SILENCE].contains(&turn)
}

/// The languages the story is written in.
#[must_use]
pub fn languages(story: &Value) -> Vec<String> {
    let mut lines = story.get("lines").map(Value::arr).unwrap_or_default().first();
    while let Some([first, ..]) = lines.map(Value::arr) {
        lines = Some(first);
    }
    let all: Vec<String> = lines
        .map(Value::fields)
        .unwrap_or_default()
        .iter()
        .filter(|(key, _)| is_language(key))
        .map(|(key, _)| key.to_string())
        .collect();
    if all.is_empty() { vec!["rus".to_owned(), "eng".to_owned()] } else { all }
}

/// A new line: who says it to whom, some time after the one before, in every language of the story.
fn line(story: &Value, who: Option<&str>, to: Option<&str>, after: bool) -> Table {
    let mut t = Table::new();
    if let Some(who) = who {
        t.put("who", who);
    }
    if let Some(to) = to {
        t.put("to", to);
    }
    if after {
        t.put("after", vec![Value::from("10m"), Value::from("2h")]);
    }
    for language in languages(story) {
        t.put(&language, UNSAID);
    }
    t
}

/// Who answers the line at `path`, and whom.
fn answer(doc: &LuaDoc, line: &Value) -> (Option<String>, Option<String>) {
    let cast = cast(doc);
    let said = line.get("who").and_then(Value::as_str).or(first_of(&cast).map(String::as_str));
    let to = line.get("to").and_then(Value::as_str);
    let other = || cast.iter().map(String::as_str).find(|who| Some(*who) != said && *who != "victim");
    (to.or_else(other).map(str::to_owned), said.map(str::to_owned))
}

/// A line after this one: the next step of its list, or of a turn nothing.
pub fn after(text: &str, path: &[Seg]) -> Changed {
    let mut doc = read(text)?;
    let place = Place::of(path).ok_or("choose a line")?;
    let (list, step) = place.listed().ok_or("a turn of a call has one line")?;
    let (who, to) = answer(&doc, &doc.get(path).unwrap_or_default());
    let new = line(&doc.value(), who.as_deref(), to.as_deref(), true);
    told(doc.insert(list, Slot::Position(step + 1), &new.into()))?;
    Ok((doc.into_text(), child(list, Seg::Index(step + 1))))
}

/// The first line of a story that has none yet.
pub fn first(text: &str) -> Changed {
    let doc = read(text)?;
    let new = Value::from(line(&doc.value(), None, None, false));
    let path = vec![Seg::key("lines"), Seg::Index(0)];
    Ok((put(text, &path, new)?, path))
}

/// Another line that may be said in the place of this one. The first that fits is said, so beside a
/// line without a condition the new one comes before it, by chance.
pub fn way(text: &str, path: &[Seg]) -> Changed {
    let mut doc = read(text)?;
    let place = Place::of(path).ok_or("choose a line")?;
    let beside = doc.get(path).ok_or("choose a line")?;
    let own = |key: &str| beside.get(key).and_then(Value::as_str);
    let mut new = line(&doc.value(), own("who"), own("to"), false);
    if let Some(after) = beside.get("after") {
        let at = new.fields.iter().take_while(|(key, _)| key == "who" || key == "to").count();
        new.fields.insert(at, ("after".into(), after.clone()));
    }
    if place.way.is_none() {
        doc = choice(doc, &place.step)?;
    }
    let count = doc.get(&place.step).map_or(0, |v| v.arr().len());
    let at = place.way.unwrap_or(0) + usize::from(beside.has("when"));
    if at < count {
        let mut when = Table::new();
        when.put("chance", 50.0);
        let texts = new.fields.iter().take_while(|(key, _)| !is_language(key)).count();
        new.fields.insert(texts, ("when".into(), when.into()));
    }
    told(doc.insert(&place.step, Slot::Position(at), &new.into()))?;
    Ok((doc.into_text(), child(&place.step, Seg::Index(at))))
}

/// Lines of its own for this one: what is said only after it.
pub fn branch(text: &str, path: &[Seg]) -> Changed {
    let doc = read(text)?;
    let at = doc.get(path).ok_or("choose a line")?;
    let list = child(path, Seg::key("lines"));
    if at.has("lines") {
        return after(text, &child(&list, Seg::Index(at.get("lines").map_or(1, |v| v.arr().len()) - 1)));
    }
    let listed = path.iter().any(|seg| matches!(seg, Seg::Key(k) if k == "lines"));
    if !listed {
        return Err("only a line of the story has lines of its own".to_owned());
    }
    let (who, to) = answer(&doc, &at);
    let new = Value::from(line(&doc.value(), who.as_deref(), to.as_deref(), true));
    let text =
        if at.has("ends") { put(text, &child(path, Seg::key("ends")), Value::Nil)? } else { text.to_owned() };
    let first = child(&list, Seg::Index(0));
    Ok((put(&text, &first, new)?, first))
}

/// The line of a turn that has none: `met`, `dead`.
pub fn turn(text: &str, name: &str) -> Changed {
    let doc = read(text)?;
    if doc.get(&[Seg::key(name)]).is_some() {
        return Err(format!("the story has '{name}' already"));
    }
    let cast = cast(&doc);
    // whoever is left speaks of the others
    let second = of_anybody(name).then(|| {
        let first = first_of(&cast);
        cast.iter().find(|who| Some(*who) != first && !super::names::THERE.contains(&who.as_str())).or(first)
    });
    let new = line(&doc.value(), second.flatten().map(String::as_str), None, false);
    let path = vec![Seg::key(name)];
    Ok((put(text, &path, new.into())?, path))
}

/// Takes a line away: the way of a choice, the step it is alone in, the turn, and with the last of
/// them the list of a branch.
pub fn remove(text: &str, path: &[Seg]) -> Changed {
    let mut doc = read(text)?;
    let place = Place::of(path).ok_or("choose a line")?;
    let count = |doc: &LuaDoc, at: &[Seg]| doc.get(at).map_or(0, |v| v.arr().len());
    if let Some(way) = place.way
        && count(&doc, &place.step) > 1
    {
        told(doc.remove(path))?;
        if count(&doc, &place.step) == 1 {
            let doc = alone(doc, &place.step)?;
            return Ok((doc.into_text(), place.step));
        }
        let left = way.min(count(&doc, &place.step) - 1);
        return Ok((doc.into_text(), child(&place.step, Seg::Index(left))));
    }
    let Some((list, step)) = place.listed() else {
        told(doc.remove(&place.step))?;
        return Ok((doc.into_text(), Vec::new()));
    };
    if count(&doc, list) > 1 {
        told(doc.remove(&place.step))?;
        let left = child(list, Seg::Index(step.min(count(&doc, list) - 1)));
        let value = doc.get(&left).unwrap_or_default();
        let left = ways(&value, &left).swap_remove(0).0;
        return Ok((doc.into_text(), left));
    }
    let (_, line) = list.split_last().ok_or("choose a line")?;
    if line.is_empty() {
        return Err("a story has one line at least".to_owned());
    }
    told(doc.remove(list))?;
    Ok((doc.into_text(), line.to_vec()))
}

/// Moves a line by one: a way among the ways, a step among the steps.
pub fn shift(text: &str, path: &[Seg], by: isize) -> Changed {
    let mut doc = read(text)?;
    let place = Place::of(path).ok_or("choose a line")?;
    let (list, from) = match (place.way, place.listed()) {
        (Some(way), _) => (place.step.clone(), way),
        (None, Some((list, step))) => (list.to_vec(), step),
        _ => return Err("it has no other place".to_owned()),
    };
    let to = from.checked_add_signed(by).ok_or("it is the first already")?;
    told(doc.move_item(&list, from, to)).map_err(|_| "it is the last already".to_owned())?;
    Ok((doc.into_text(), child(&list, Seg::Index(to))))
}

/// One more deed or stir of a line.
pub fn add_item(text: &str, path: &[Seg], field: &str, item: Value) -> Result<String, String> {
    let doc = read(text)?;
    let line = doc.get(path).ok_or("choose a line")?;
    let list = child(path, Seg::key(field));
    let single = line.get(field).is_some_and(|v| v.arr().first().is_some_and(Value::is_string));
    let count = items(&line, path, field).len();
    let text = if single { choice(doc, &list)?.into_text() } else { text.to_owned() };
    put(&text, &child(&list, Seg::Index(count)), item)
}
