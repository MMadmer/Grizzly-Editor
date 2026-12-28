//! A story as a graph: the beginning, a card for every line, the ways from one to the next. It is a
//! view of the file's own table and nothing beside it: a card is the path of what it shows, where it
//! stands is worked out anew, and [`super::edit`] changes the text itself.

use gz_luadata::{LuaDoc, Seg, Value};

/// The columns stand this far apart, the cards of one column this far.
pub const COLUMN: f32 = 72.0;
pub const ROW: f32 = 28.0;

/// A card: the beginning (the empty path) or a line.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub path: Vec<Seg>,
    /// The turn it stands in: `met`, `dead`.
    pub turn: Option<&'static str>,
    /// Which way of how many it is, when one of several lines is said.
    pub way: Option<(usize, usize)>,
    pub at: [f32; 2],
    pub size: [f32; 2],
}

impl Card {
    #[must_use]
    pub fn is_start(&self) -> bool {
        self.path.is_empty()
    }
}

/// From these cards the story goes on to one of those; `otherwise`: when none of the ways between
/// them fits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fork {
    pub from: Vec<usize>,
    pub to: Vec<usize>,
    pub otherwise: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Graph {
    /// The beginning first, then the lines in the order they are met.
    pub cards: Vec<Card>,
    pub forks: Vec<Fork>,
    pub size: [f32; 2],
}

/// Which turn follows which: a call is answered, and then one of three things comes of it.
const TURNS: &[(&str, &[&str])] = &[
    ("coming", &["met", "cheated", "late"]),
    ("nobody", &[]),
    ("stranger", &[]),
    (super::names::DEAD, &[]),
    (super::names::SILENCE, &[]),
];

/// The ways of a step: itself, or each line of the choice.
#[must_use]
pub fn ways<'v>(step: &'v Value, path: &[Seg]) -> Vec<(Vec<Seg>, &'v Value)> {
    match step.arr() {
        [] => vec![(path.to_vec(), step)],
        all => all.iter().enumerate().map(|(i, one)| (child(path, Seg::Index(i)), one)).collect(),
    }
}

/// Everybody a line of this story may name: its cast, and whoever is there of himself.
#[must_use]
pub fn people(story: &Value, cast: &[String]) -> Vec<String> {
    let killer = |offer: &Value| match offer.arr() {
        [] => offer.as_str() == Some("killer"),
        all => all.iter().all(|one| one.as_str() == Some("killer")),
    };
    let there = [
        ("doer", story.has("on")),
        ("victim", story.has("on")),
        ("other", story.has("event")),
        ("helper", story.has("call") || story.has("offer")),
        ("wanted", story.get("offer").is_some_and(killer)),
    ];
    let mut out = cast.to_vec();
    for (name, _) in there.iter().filter(|(_, there)| *there) {
        if !out.iter().any(|one| one == name) {
            out.push((*name).to_owned());
        }
    }
    out
}

/// `path` and one step more.
#[must_use]
pub fn child(path: &[Seg], seg: Seg) -> Vec<Seg> {
    let mut out = path.to_vec();
    out.push(seg);
    out
}

/// The graph of a story. `size` says how large a card with this value is; every card of a column is
/// as wide as `width`.
pub fn graph(story: &Value, width: f32, size: &mut dyn FnMut(&Card, &Value) -> f32) -> Graph {
    let mut l = Layout { width, size, out: Graph::default() };
    let start = l.card(Vec::new(), story, None, None, [0.0, 0.0]);
    let x = width + COLUMN;
    let mut y = 0.0;
    let mut below = |height: f32| {
        if height > 0.0 {
            y += height + ROW;
        }
        y
    };
    let mut at = 0.0;
    if let Some(lines) = story.get("lines") {
        at = below(l.steps(lines.arr(), &[Seg::key("lines")], 0, x, at, vec![start], false));
    }
    for (turn, then) in TURNS {
        let (ids, height) = l.turn(story, turn, x, at);
        // without an answer of its own what comes of the call follows the call
        let (from, next) = if ids.is_empty() { (vec![start], x) } else { (ids.clone(), x + width + COLUMN) };
        if !ids.is_empty() {
            l.fork(vec![start], ids);
        }
        let mut deep = at;
        for turn in *then {
            let (ids, height) = l.turn(story, turn, next, deep);
            if !ids.is_empty() {
                l.fork(from.clone(), ids);
                deep += height + ROW;
            }
        }
        at = below(height.max(deep - at - ROW).max(0.0));
    }
    let mut out = l.out;
    for card in &out.cards {
        out.size[0] = out.size[0].max(card.at[0] + card.size[0]);
        out.size[1] = out.size[1].max(card.at[1] + card.size[1]);
    }
    out
}

struct Layout<'a> {
    width: f32,
    size: &'a mut dyn FnMut(&Card, &Value) -> f32,
    out: Graph,
}

impl Layout<'_> {
    fn card(
        &mut self,
        path: Vec<Seg>,
        value: &Value,
        turn: Option<&'static str>,
        way: Option<(usize, usize)>,
        at: [f32; 2],
    ) -> usize {
        let mut card = Card { path, turn, way, at, size: [self.width, 0.0] };
        card.size[1] = (self.size)(&card, value);
        self.out.cards.push(card);
        self.out.cards.len() - 1
    }

    fn fork(&mut self, from: Vec<usize>, to: Vec<usize>) {
        self.out.forks.push(Fork { from, to, otherwise: false });
    }

    /// The cards of a turn, one under another, and how high they stand.
    fn turn(&mut self, story: &Value, turn: &'static str, x: f32, y: f32) -> (Vec<usize>, f32) {
        let Some(step) = story.get(turn) else { return (Vec::new(), 0.0) };
        let ways = ways(step, &[Seg::key(turn)]);
        let several = !step.arr().is_empty();
        let mut height = 0.0;
        let mut ids = Vec::new();
        for (i, (path, value)) in ways.iter().enumerate() {
            let way = several.then_some((i, ways.len()));
            let id = self.card(path.clone(), value, Some(turn), way, [x, y + height]);
            height += self.out.cards[id].size[1] + ROW;
            ids.push(id);
        }
        (ids, height - ROW)
    }

    /// The steps of a list from the `i`-th on, and all they lead to, from (x, y) to the right and
    /// down. How high they stand.
    #[allow(clippy::too_many_arguments)] // where in the list, where on the canvas, from what
    fn steps(
        &mut self,
        all: &[Value],
        list: &[Seg],
        i: usize,
        x: f32,
        y: f32,
        from: Vec<usize>,
        otherwise: bool,
    ) -> f32 {
        let Some(step) = all.get(i) else { return 0.0 };
        let ways = ways(step, &child(list, Seg::Index(i)));
        let several = !step.arr().is_empty();
        let ids: Vec<usize> = ways
            .iter()
            .enumerate()
            .map(|(n, (path, value))| {
                let way = several.then_some((n, ways.len()));
                self.card(path.clone(), value, None, way, [x, y])
            })
            .collect();
        self.out.forks.push(Fork { from: from.clone(), to: ids.clone(), otherwise });
        // a line with lines of its own, or one that ends the story, does not lead to the next step
        let on: Vec<bool> = ways.iter().map(|(_, v)| !v.has("lines") && !v.get_bool("ends", false)).collect();
        let next = x + self.width + COLUMN;
        let rest = i + 1 < all.len();
        let host = on.iter().position(|on| *on).filter(|_| rest);
        let mut below = y;
        let mut n = 0;
        while n < ways.len() {
            let top = below;
            let mut deep = 0.0;
            if Some(n) == host {
                // what follows stands beside the first of the ways that lead to it
                while n < ways.len() && on[n] {
                    self.out.cards[ids[n]].at[1] = below;
                    below += self.out.cards[ids[n]].size[1] + ROW;
                    n += 1;
                }
                let lead = ids.iter().zip(&on).filter(|(_, on)| **on).map(|(id, _)| *id).collect();
                deep = self.steps(all, list, i + 1, next, top, lead, false);
            } else {
                let (path, value) = &ways[n];
                self.out.cards[ids[n]].at[1] = below;
                below += self.out.cards[ids[n]].size[1] + ROW;
                if let Some(lines) = value.get("lines") {
                    let list = child(path, Seg::key("lines"));
                    deep = self.steps(lines.arr(), &list, 0, next, top, vec![ids[n]], false);
                }
                n += 1;
            }
            below = below.max(top + deep + ROW);
        }
        if rest && host.is_none() {
            // it is said only when no way before it fits; no way to it at all when one always does
            let passed = ways.iter().all(|(_, v)| v.has("when"));
            let from = if passed { from } else { Vec::new() };
            below += self.steps(all, list, i + 1, x, below, from, passed) + ROW;
        }
        below - ROW - y
    }
}

/// The card a line of the text belongs to: the innermost that is written over it.
#[must_use]
pub fn card_at(graph: &Graph, doc: &LuaDoc, line: u32) -> Option<usize> {
    let over = |card: &Card| {
        let span = doc.span(&card.path)?;
        (span.line <= line && line <= span.end_line).then_some(card.path.len())
    };
    let deepest = graph.cards.iter().enumerate().filter_map(|(i, c)| over(c).map(|n| (n, i)));
    deepest.max_by_key(|(n, i)| (*n, std::cmp::Reverse(*i))).map(|(_, i)| i)
}

/// The deeds or the stirs of a line, each with its path: a list of them, or a single one.
#[must_use]
pub fn items<'v>(line: &'v Value, path: &[Seg], field: &str) -> Vec<(Vec<Seg>, &'v Value)> {
    let Some(list) = line.get(field) else { return Vec::new() };
    let at = child(path, Seg::key(field));
    if list.arr().first().is_some_and(Value::is_string) {
        return vec![(at, list)];
    }
    list.arr().iter().enumerate().map(|(i, one)| (child(&at, Seg::Index(i)), one)).collect()
}
