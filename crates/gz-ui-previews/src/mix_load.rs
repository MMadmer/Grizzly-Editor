//! What the Mixer shows of a sound mix: the file as it was read and checked ([`Loaded`]), the edits
//! it does not hold yet ([`Edit`]), and the mix with them laid over it ([`Model`]) - what every strip
//! shows, what a sound on it goes through, and what moving it writes. No frame is needed for any of
//! it; the tab is [`crate::mix`].

use std::sync::Arc;

use gz_base::{Problem, RelPath, Severity};
use gz_editor::Editor;
use gz_luadata::{LuaDoc, Seg, Span, Value};
use gz_media::mix::{self, BaseMix, Buses, Level, MixNames, SoundMix, StateRow};
use gz_project::asset_kind::MediaKind;
use gz_ui::Tone;

use crate::hear::Levels;

pub(crate) const VOLUME: &str = "volume";
pub(crate) const HIGHS: &str = "highs";

/// The asset as it was read last.
#[derive(Clone, Debug, Default)]
pub struct Loaded {
    /// Why the file does not read; empty when it does.
    pub error: String,
    /// The file's value, its rows in the order they are written in.
    pub value: Value,
    /// The name it is published by.
    pub name: String,
    /// The linked game's own table, and what the module's other mixes add to it.
    pub base: BaseMix,
    pub others: MixNames,
    /// `asset.check`'s problems of the file.
    pub problems: Vec<Problem>,
    /// Where every key is written.
    pub spans: Vec<(Vec<String>, Span)>,
    /// The last write the file held when it was read.
    pub written: u64,
}

impl Loaded {
    /// The path of what a problem stands at: the innermost key around it; empty for the whole file.
    #[must_use]
    pub fn place_of(&self, p: &Problem) -> &[String] {
        let at = (p.line.unwrap_or(0), p.column.unwrap_or(1));
        self.spans
            .iter()
            .filter(|(_, s)| (s.line, s.column) <= at && at < (s.end_line, s.end_column))
            .max_by_key(|(path, _)| path.len())
            .map_or(&[], |(path, _)| path.as_slice())
    }

    /// The problems at a path and below it.
    pub fn problems_in<'a>(&'a self, path: &'a [&'a str]) -> impl Iterator<Item = &'a Problem> + 'a {
        self.problems.iter().filter(move |p| starts_with(self.place_of(p), path))
    }

    /// The worst tone of the problems at a path and below it.
    pub(crate) fn tone_in(&self, path: &[&str]) -> Option<Tone> {
        worst(self.problems_in(path))
    }
}

pub(crate) fn starts_with(place: &[String], path: &[&str]) -> bool {
    place.len() >= path.len() && place.iter().zip(path).all(|(a, b)| a == b)
}

pub(crate) fn tone_of(p: &Problem) -> Tone {
    match p.severity {
        Severity::Error => Tone::Error,
        Severity::Warning | Severity::Required => Tone::Warning,
        Severity::Note => Tone::Muted,
    }
}

pub(crate) fn worst<'a>(problems: impl Iterator<Item = &'a Problem>) -> Option<Tone> {
    let rank = |t: &Tone| match t {
        Tone::Error => 2,
        Tone::Warning => 1,
        _ => 0,
    };
    problems.map(tone_of).max_by_key(rank)
}

fn spans_of(doc: &LuaDoc, value: &Value) -> Vec<(Vec<String>, Span)> {
    fn walk(doc: &LuaDoc, v: &Value, at: &mut Vec<Seg>, out: &mut Vec<(Vec<String>, Span)>) {
        for (key, inner) in v.fields() {
            at.push(Seg::key(key));
            if let Some(span) = doc.span(at) {
                let names = at.iter().filter_map(|s| match s {
                    Seg::Key(k) => Some(k.to_string()),
                    _ => None,
                });
                out.push((names.collect(), span));
            }
            walk(doc, inner, at, out);
            at.pop();
        }
    }
    let mut out = Vec::new();
    walk(doc, value, &mut Vec::new(), &mut out);
    out
}

/// The mix at `rel` read and checked; `written` is the last write it can hold.
pub(crate) async fn load(editor: Arc<Editor>, rel: String, written: u64) -> Loaded {
    let Ok(path) = RelPath::new(&rel.replace('\\', "/")) else {
        return Loaded { error: format!("{rel} is no path of the project"), written, ..Loaded::default() };
    };
    let file = match gz_asset::read(&editor, &path).await {
        Ok(f) => f,
        Err(f) => {
            let problem = *f.problem;
            return Loaded {
                error: problem.message.clone(),
                problems: vec![problem],
                written,
                ..Loaded::default()
            };
        }
    };
    let value = mix::in_file_order(&file.doc);
    let mut out = Loaded {
        spans: spans_of(file.place_doc(), &value),
        problems: file.notes_of(Severity::Note),
        value,
        written,
        ..Loaded::default()
    };
    if let Ok(media) = gz_media::Media::of(&editor).await {
        let index = media.fresh_index().await;
        out.name = index.at(&rel).map(|e| e.name.clone()).unwrap_or_default();
        out.base = media.game_lists(&editor).await.mix.clone();
        out.others = index.mix_names(&rel);
        out.problems
            .extend(gz_media::check::check(editor.clone(), Arc::new(file), MediaKind::SoundMix).await);
    }
    out
}

/// A key of the file set (`Some`) or taken out.
#[derive(Clone, Debug, PartialEq)]
pub struct Edit {
    pub path: Vec<String>,
    pub value: Option<Value>,
    /// The row it is in stays when it is left empty (`gz_media::mix::set`).
    pub stays: bool,
}

impl Edit {
    pub(crate) fn new(path: &[&str], value: Option<Value>, stays: bool) -> Self {
        Self { path: path.iter().map(|s| (*s).to_owned()).collect(), value, stays }
    }

    fn lay_over(&self, value: &mut Value) {
        let path: Vec<&str> = self.path.iter().map(String::as_str).collect();
        mix::set(value, &path, self.value.clone(), self.stays);
    }
}

/// The mix with the edits the file does not hold yet, and what every bus gets of it.
#[derive(Clone, Debug, Default)]
pub struct Model {
    pub value: Value,
    pub mix: SoundMix,
    pub buses: Buses,
}

impl Model {
    pub(crate) fn new<'a>(l: &Loaded, edits: impl Iterator<Item = &'a Edit>) -> Self {
        let mut value = l.value.clone();
        for e in edits {
            e.lay_over(&mut value);
        }
        let (mix, _) = SoundMix::from_value(&value);
        let buses = Buses::new(&l.base, &l.others, &mix);
        Self { value, mix, buses }
    }

    pub(crate) fn name(&self, bus: usize) -> &str {
        self.buses.0.get(bus).map_or("", |b| b.name.as_str())
    }

    /// The name of a bus as the file writes it.
    pub(crate) fn bus_key(&self, bus: usize) -> &str {
        let name = self.name(bus);
        self.mix.bus(name).map_or(name, |r| r.key.as_str())
    }

    /// Whether this file is what adds the bus: its row is there for that.
    pub(crate) fn adds(&self, l: &Loaded, bus: usize) -> bool {
        self.buses.0.get(bus).is_some_and(|b| b.own && !l.others.has_bus(&b.name))
    }

    /// The rows of the strips: Everything Else first in a state, then the buses' tree.
    pub(crate) fn rows(&self, state: Option<&StateRow>) -> Vec<Row> {
        let mut out = Vec::with_capacity(self.buses.0.len() + 1);
        if let Some(s) = state {
            let others = s.others.unwrap_or_default();
            let level = |own: Option<f64>| Level {
                own,
                here: own.unwrap_or(1.0),
                gets: own.unwrap_or(1.0),
                from: if own.is_some() { mix::From::Own } else { mix::From::Nothing },
            };
            out.push(Row {
                bus: None,
                depth: 0,
                volume: level(others.volume),
                highs: Some(level(others.highs)),
            });
        }
        out.extend(self.buses.tree().into_iter().map(|(bus, depth)| {
            let (volume, highs) = match state {
                None => (self.buses.always(&self.mix, bus), None),
                Some(s) => {
                    let (volume, highs) = self.buses.in_state(s, bus);
                    (volume, Some(highs))
                }
            };
            Row { bus: Some(bus), depth, volume, highs }
        }));
        out
    }

    /// What a sound on a bus goes through; no bus: what everything else of the state does.
    pub(crate) fn levels(&self, state: Option<&StateRow>, bus: Option<usize>) -> Levels {
        let Some(bus) = bus else {
            let others = state.and_then(|s| s.others).unwrap_or_default();
            return Levels { volume: others.volume.unwrap_or(1.0), highs: others.highs.unwrap_or(1.0) };
        };
        let always = mix::decibels_to_gain(self.buses.always(&self.mix, bus).gets);
        state.map_or(Levels { volume: always, highs: 1.0 }, |s| {
            let (volume, highs) = self.buses.in_state(s, bus);
            Levels { volume: always * volume.gets, highs: highs.gets }
        })
    }

    /// What a strip's key moved to `value` writes: decibels for Always, percent for a state.
    pub(crate) fn moved(
        &self,
        l: &Loaded,
        state: Option<&StateRow>,
        bus: Option<usize>,
        key: &'static str,
        value: Option<f64>,
    ) -> Vec<Edit> {
        let Some(s) = state else {
            let Some(bus) = bus else { return Vec::new() };
            let path = ["buses", self.bus_key(bus), key];
            return vec![Edit::new(&path, value.map(Value::from), self.adds(l, bus))];
        };
        let share = value.map(|v| (v * 100.0).round() / 10_000.0);
        let Some(bus) = bus else {
            return vec![Edit::new(&["states", &s.key, "others", key], share.map(Value::from), true)];
        };
        let name = self.name(bus);
        let row = s.buses.iter().find(|(_, n, _)| n == name).map_or(name, |(k, _, _)| k.as_str());
        let mut out = Vec::new();
        // a bus the state names is no longer one of the others: what they did to its other key is
        // said with it, so only the key that is moved changes
        if share.is_some()
            && s.change(name).is_none()
            && self.buses.0.get(bus).and_then(|b| b.parent) == self.buses.find("effects")
            && let Some(o) = s.others
        {
            let (other, had) = if key == VOLUME { (HIGHS, o.highs) } else { (VOLUME, o.volume) };
            if let Some(had) = had.filter(|v| *v != 1.0) {
                out.push(Edit::new(&["states", &s.key, "buses", row, other], Some(Value::from(had)), true));
            }
        }
        out.push(Edit::new(&["states", &s.key, "buses", row, key], share.map(Value::from), true));
        out
    }
}

/// What a strip shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Row {
    /// Its place in [`Buses`]; `None` for Everything Else.
    pub(crate) bus: Option<usize>,
    pub(crate) depth: usize,
    /// Decibels in Always, a share in a state.
    pub(crate) volume: Level,
    /// Only in a state.
    pub(crate) highs: Option<Level>,
}

/// Writes edits into the file as it is on the disk now: the difference of the value, so the file's
/// own text stays.
pub(crate) async fn write_edits(editor: &Arc<Editor>, rel: &str, edits: &[Edit]) -> Result<(), String> {
    let path = RelPath::new(&rel.replace('\\', "/")).map_err(|e| e.to_string())?;
    let mut file = gz_asset::read(editor, &path).await.map_err(|f| f.problem.message.clone())?;
    let old = mix::in_file_order(&file.doc);
    let mut new = old.clone();
    for e in edits {
        e.lay_over(&mut new);
    }
    gz_asset::save(editor, &mut file, &old, &new).await.map(|_| ()).map_err(|e| e.message)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MIX: &str = r#"return {
  sndmix = 1,
  buses = {
    cave = { parent = "world", volume = -6 },
  },
  states = {
    dream = {
      others = { volume = 0.5, highs = 0.2 },
      buses = { inner = { volume = 1 }, attic = { volume = 0 } },
    },
  },
}
"#;

    fn loaded(text: &str) -> Loaded {
        let doc = LuaDoc::parse(text).unwrap();
        let value = mix::in_file_order(&doc);
        Loaded { spans: spans_of(&doc, &value), value, ..Loaded::default() }
    }

    fn model(l: &Loaded, edits: &[Edit]) -> Model {
        Model::new(l, edits.iter())
    }

    #[test]
    fn a_strip_shows_what_its_bus_gets() {
        let l = loaded(MIX);
        let m = model(&l, &[]);
        let row = |state: Option<&StateRow>, bus: &str| {
            let at = m.buses.find(bus);
            m.rows(state).into_iter().find(|r| r.bus == at).unwrap()
        };
        let cave = row(None, "cave");
        assert_eq!((cave.depth, cave.volume.own, cave.highs), (2, Some(-6.0), None));
        assert!(m.rows(None).iter().all(|r| r.bus.is_some()));
        let dream = m.mix.state("dream");
        let first = m.rows(dream)[0];
        assert_eq!((first.bus, first.volume.own, first.highs.unwrap().gets), (None, Some(0.5), 0.2));
        assert_eq!(row(dream, "world").volume.gets, 0.5);
        // a strip stands at what is done to its own bus, so a move of it does not do its parent's part again
        let under = row(dream, "cave").volume;
        assert_eq!((under.here, under.gets), (1.0, 0.5));
        assert_eq!(row(dream, "inner").highs.unwrap().gets, 1.0);

        // what is heard is the bus's own volume with what the state does to it
        let cave = m.buses.find("cave");
        let heard = m.levels(dream, cave);
        assert!((heard.volume - mix::decibels_to_gain(-6.0) * 0.5).abs() < 1e-9 && heard.highs == 0.2);
        assert_eq!(m.levels(dream, None), Levels { volume: 0.5, highs: 0.2 });
        assert_eq!(m.levels(None, m.buses.find("radio")), Levels { volume: 1.0, highs: 1.0 });
    }

    #[test]
    fn a_move_writes_its_key_and_a_reset_takes_it_out() {
        let l = loaded(MIX);
        let m = model(&l, &[]);
        let dream = m.mix.state("dream");
        let moved = |state: Option<&StateRow>, bus: &str, key: &'static str, value: Option<f64>| {
            m.moved(&l, state, m.buses.find(bus), key, value)
        };

        // Always is decibels at the bus, a state shares below its row
        let e = moved(None, "cave", VOLUME, Some(-3.5));
        assert_eq!(e, [Edit::new(&["buses", "cave", "volume"], Some(Value::from(-3.5)), true)]);
        // the row of a bus of the game's goes with its last key, the module's own stays
        assert!(!moved(None, "radio", VOLUME, Some(1.0))[0].stays);
        let e = moved(dream, "inner", HIGHS, Some(35.0));
        let inner = ["states", "dream", "buses", "inner", "highs"];
        assert_eq!(e, [Edit::new(&inner, Some(Value::from(0.35)), true)]);

        // a bus named for the first time keeps what the others did to its other key
        let e = moved(dream, "radio", VOLUME, Some(100.0));
        assert_eq!(e.len(), 2);
        let after = model(&l, &e);
        let radio = after.buses.find("radio").unwrap();
        let (volume, highs) = after.buses.in_state(after.mix.state("dream").unwrap(), radio);
        assert_eq!((volume.gets, highs.gets), (1.0, 0.2));
        // a child of another bus has nothing of the others to keep
        assert_eq!(moved(dream, "cave", VOLUME, Some(50.0)).len(), 1);

        // everything the state says reset: the state is there, empty
        let mut resets = m.moved(&l, dream, None, VOLUME, None);
        resets.extend(m.moved(&l, dream, None, HIGHS, None));
        resets.extend(moved(dream, "inner", VOLUME, None));
        resets.push(Edit::new(&["states", "dream", "buses", "attic"], None, true));
        let after = model(&l, &resets);
        assert_eq!(after.value.get("states").and_then(|s| s.get("dream")), Some(&Value::table()));
    }

    #[test]
    fn a_problem_stands_at_the_row_it_is_about() {
        let mut l = loaded(MIX);
        let doc = LuaDoc::parse(MIX).unwrap();
        let mut at = |path: &[&str]| {
            let path: Vec<Seg> = path.iter().map(|k| Seg::key(k)).collect();
            let span = doc.span(&path).unwrap();
            let p = Problem::warning("M124", "nobody has it");
            l.problems.push(p.at(span.line, span.column, span.end_line, span.end_column));
        };
        at(&["states", "dream", "buses", "attic"]);
        at(&["buses", "cave", "parent"]);
        let place = |i: usize| l.place_of(&l.problems[i]).join(".");
        assert_eq!(place(0), "states.dream.buses.attic");
        assert_eq!(place(1), "buses.cave.parent");
        assert_eq!(l.problems_in(&["states", "dream"]).count(), 1);
        assert_eq!(l.problems_in(&["states", "dream", "others"]).count(), 0);
        assert_eq!(l.tone_in(&["buses", "cave"]), Some(Tone::Warning));
        assert_eq!(l.tone_in(&["limits"]), None);
        // a problem of the whole file is about no row
        assert!(l.place_of(&Problem::warning("M126", "nothing")).is_empty());
    }
}
