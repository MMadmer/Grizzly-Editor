//! The form of the chosen card: the beginning with its cast, or a line with who says it, its texts,
//! conditions and deeds. A field is one key of the file; what it holds goes into the text at once.

use egui::{Align, Id, Layout, Rect, ScrollArea, Ui, UiBuilder};
use gz_base::Problem;
use gz_characters::story::{edit, graph, names};
use gz_luadata::{Seg, Table, Value};
use gz_ui::grid::{Grid, PropFlags, PropertyGrid, switch};
use gz_ui::pick::Combo;
use gz_ui::section::Section;
use gz_ui::{Button, Font, Icon, PickItem, PickList, Tone, Tx, icon_button, palette, text, tr};

use super::words::{self, Word};
use super::{Act, Known, Seen, StoryView};

pub const MIN_W: f32 = 300.0;
pub const DEFAULT_W: f32 = 380.0;

/// How a value is put in.
enum Takes {
    YesNo,
    /// Some of these names.
    Names(Vec<(String, Tx<'static>)>),
    /// Somebody of the story.
    Somebody,
    /// As it is written, with an example.
    Written(&'static str),
}

/// The label column is one for every grid of the form.
const ROLE: &str = "text.story";

struct Form<'a> {
    ctx: egui::Context,
    id: Id,
    seen: &'a Seen,
    known: &'a Known,
    people: Vec<String>,
    draft: &'a mut Option<(Id, String)>,
    new_role: &'a mut String,
    out: &'a mut Option<Act>,
}

impl StoryView {
    pub(super) fn draw_form(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        problems: &[Problem],
        known: &Known,
        read_only: bool,
        out: &mut Option<Act>,
    ) {
        let Some(seen) = self.seen.take() else { return };
        let mut child = ui.new_child(
            UiBuilder::new()
                .id_salt("gz-ui-text.story.form")
                .max_rect(rect.shrink2(egui::vec2(8.0, 6.0)))
                .layout(Layout::top_down(Align::Min)),
        );
        child.set_clip_rect(rect.intersect(ui.clip_rect()));
        let card = seen.graph.cards.iter().position(|card| card.path == self.chosen).unwrap_or(0);
        let path = seen.graph.cards[card].path.clone();
        let value = seen.doc.get(&path).unwrap_or_default();
        let mut form = Form {
            ctx: child.ctx().clone(),
            id: child.scope_id(),
            seen: &seen,
            known,
            people: graph::people(&seen.story, &seen.cast),
            draft: &mut self.draft,
            new_role: &mut self.new_role,
            out,
        };
        ScrollArea::vertical().id_salt("form").auto_shrink([false, false]).show(&mut child, |ui| {
            if !self.refused.is_empty() {
                text::wrapped(ui, Tx::ui(self.refused.clone()), Font::Small, palette(ui.ctx()).error);
            }
            let here = |p: &&Problem| {
                p.line.and_then(|line| graph::card_at(&seen.graph, &seen.doc, line)) == Some(card)
            };
            for problem in problems.iter().filter(here) {
                let tone = match problem.severity {
                    gz_base::Severity::Error => Tone::Error,
                    gz_base::Severity::Warning => Tone::Warning,
                    _ => Tone::Info,
                };
                let color = palette(ui.ctx()).tone(tone);
                text::wrapped(ui, Tx::ui(problem.message.clone()), Font::Small, color);
            }
            if read_only {
                ui.disable();
            }
            if path.is_empty() {
                form.start(ui, &value);
            } else {
                form.line(ui, &seen.graph.cards[card], &value);
            }
            ui.add_space(24.0);
        });
        self.seen = Some(seen);
    }
}

/// A grid of the form: they all share one label column.
fn grid<R>(ui: &mut Ui, salt: &str, add: impl FnOnce(&mut Grid<'_>) -> R) -> R {
    ui.push_id(salt, |ui| PropertyGrid::new(ROLE).show(ui, add)).inner
}

/// What is left of a row beside an icon button.
fn beside_button(ui: &Ui) -> f32 {
    ui.available_width() - gz_ui::metrics::ICON_BUTTON - ui.spacing().item_spacing.x
}

fn key(name: &str) -> Seg {
    Seg::key(name)
}

fn at(path: &[Seg], name: &str) -> Vec<Seg> {
    graph::child(path, key(name))
}

/// Names of a list with their words.
fn listed(list: &[Word], all: &[&str]) -> Vec<(String, Tx<'static>)> {
    all.iter().map(|name| ((*name).to_owned(), words::of(list, name))).collect()
}

/// Names that are what they are called.
fn plain(all: &[String]) -> Vec<(String, Tx<'static>)> {
    all.iter().map(|name| (name.clone(), Tx::raw(name.clone()))).collect()
}

/// Names a value holds: one, or a list of them.
fn held(v: &Value) -> Vec<String> {
    match v {
        Value::String(one) => vec![one.to_string()],
        _ => v.arr().iter().filter_map(Value::as_str).map(str::to_owned).collect(),
    }
}

/// Items of a pick list: the word, and the name of the file beside it.
fn picks(items: &[(String, Tx<'static>)]) -> Vec<PickItem> {
    let item = |(name, word): &(String, Tx<'static>)| {
        let pick = PickItem::new(name.clone(), word.borrow());
        if word.en() == name.as_str() || name.is_empty() { pick } else { pick.detail(Tx::raw(name.clone())) }
    };
    items.iter().map(item).collect()
}

impl Form<'_> {
    fn field(&self, path: &[Seg]) -> Id {
        self.id.with(gz_luadata::path::show(path))
    }

    /// Writes a value; nil takes the key away.
    fn put(&mut self, path: &[Seg], value: Value, field: Option<Id>) {
        *self.out = Some(Act::Value(edit::put(self.seen.doc.text(), path, value), field));
    }

    fn act(&mut self, changed: edit::Changed) {
        *self.out = Some(Act::Cards(changed));
    }

    /// A value as it is written. While it does not read as one the field keeps what is typed, and
    /// the file what it had. `empty`: nothing typed takes the key away.
    #[allow(clippy::too_many_arguments)]
    fn written(
        &mut self,
        g: &mut Grid<'_>,
        label: Tx<'_>,
        help: &'static str,
        depth: u32,
        path: &[Seg],
        hint: &'static str,
        empty: bool,
    ) {
        let id = self.field(path);
        let now = self.seen.doc.get(path).map(|v| words::shown(&v)).unwrap_or_default();
        let typed = self.draft.as_ref().filter(|(of, _)| *of == id).map(|(_, typed)| typed.clone());
        let wrong = |typed: &str| words::read(typed).map_or(true, |v| v.is_nil() && !empty);
        let flags = match &typed {
            Some(typed) if wrong(typed) => PropFlags::INVALID,
            _ => PropFlags::NONE,
        };
        let mut said = typed.unwrap_or(now);
        let done = g.row(label, help, flags, depth, |ui| {
            let resp = gz_ui::form::row_field(ui, id, &mut said, Tx::raw(hint));
            (resp.changed(), resp.lost_focus())
        });
        match done {
            Some((true, _)) => {
                if let Ok(value) = words::read(&said)
                    && (empty || !value.is_nil())
                {
                    self.put(path, value, Some(id));
                }
                *self.draft = Some((id, said));
            }
            Some((_, true)) => *self.draft = None,
            _ => {}
        }
    }

    /// One of a list; `none` names its absence.
    #[allow(clippy::too_many_arguments)]
    fn one(
        &mut self,
        g: &mut Grid<'_>,
        label: Tx<'_>,
        help: &'static str,
        depth: u32,
        path: &[Seg],
        items: &[(String, Tx<'static>)],
        none: Option<&'static str>,
    ) {
        let id = self.field(path);
        let now = self.seen.doc.get(path).and_then(|v| v.as_str().map(str::to_owned));
        let mut all: Vec<(String, Tx<'static>)> =
            none.map(|n| (String::new(), n.into())).into_iter().collect();
        all.extend(items.iter().cloned());
        let current = now.clone().unwrap_or_default();
        let found = all.iter().find(|(name, _)| *name == current);
        let shown = found.map_or_else(|| Tx::raw(current.clone()), |(_, word)| word.clone());
        let lost = found.is_none() && now.is_some();
        let listed = picks(&all);
        let picked = g.row(label, help, PropFlags::NONE, depth, |ui| {
            Combo::new(id, shown)
                .warn(lost)
                .placeholder(now.is_none())
                .show(ui, PickList::new(id.with("list"), &listed).current(&current).hint("Search"))
        });
        if let Some(pick) = picked.flatten().and_then(|i| all.get(i)) {
            let value = if pick.0.is_empty() { Value::Nil } else { Value::from(pick.0.as_str()) };
            self.put(path, value, None);
        }
    }

    /// Some of a list: a pick adds a name or takes it away.
    fn some(
        &mut self,
        g: &mut Grid<'_>,
        label: Tx<'_>,
        depth: u32,
        path: &[Seg],
        v: &Value,
        items: &[(String, Tx<'static>)],
    ) {
        let id = self.field(path);
        let mut now = held(v);
        let ctx = self.ctx.clone();
        let word = |name: &String| {
            items
                .iter()
                .find(|(one, _)| one == name)
                .map_or_else(|| name.clone(), |(_, word)| word.text(&ctx))
        };
        let shown = now.iter().map(word).collect::<Vec<_>>().join(", ");
        let ticked = |mut item: PickItem| {
            if now.contains(&item.id) {
                item.icon = Icon::Check;
            }
            item
        };
        let listed: Vec<PickItem> = picks(items).into_iter().map(ticked).collect();
        let picked = g.row(
            label,
            "A pick adds one more or takes it away: any of them will do.",
            PropFlags::NONE,
            depth,
            |ui| {
                Combo::new(id, Tx::raw(shown))
                    .show(ui, PickList::new(id.with("list"), &listed).hint("Search"))
            },
        );
        if let Some((name, _)) = picked.flatten().and_then(|i| items.get(i)) {
            match now.iter().position(|one| one == name) {
                Some(i) if now.len() > 1 => drop(now.remove(i)),
                Some(_) => return,
                None => now.push(name.clone()),
            }
            let value = match now.as_slice() {
                [one] => Value::from(one.as_str()),
                all => all.iter().map(|one| Value::from(one.as_str())).collect::<Vec<_>>().into(),
            };
            self.put(path, value, None);
        }
    }

    /// A key that is `true` or not there.
    fn flag(&mut self, g: &mut Grid<'_>, label: &'static str, help: &'static str, path: &[Seg]) {
        let mut on = self.seen.doc.get(path).and_then(|v| v.as_bool()).unwrap_or(false);
        let flipped = g.row(label, help, PropFlags::INLINE, 0, |ui| switch(ui, &mut on).changed());
        if flipped == Some(true) {
            self.put(path, if on { Value::from(true) } else { Value::Nil }, None);
        }
    }

    fn known(&self, name: &str) -> Vec<(String, Tx<'static>)> {
        match name {
            "faction" => plain(&self.known.factions),
            "calling" => plain(&self.known.callings),
            _ => plain(&self.known.dreams),
        }
    }

    fn takes(&self, key: &str) -> Takes {
        match key {
            _ if names::FLAGS.contains(&key) => Takes::YesNo,
            "faction" | "calling" | "dream" => match self.known(key) {
                all if all.is_empty() => Takes::Written("stalker"),
                all => Takes::Names(all),
            },
            "place" => Takes::Names(listed(words::PLACES, names::PLACES)),
            "part" => Takes::Names(listed(words::PARTS, names::PARTS)),
            "by" => Takes::Names(listed(words::CAUSES, names::CAUSES)),
            "why" => Takes::Names(listed(words::MOTIVES, names::MOTIVES)),
            "with" | "fellow" => Takes::Somebody,
            "rank" => Takes::Written("veteran, master"),
            "needs" => Takes::Written("{ food = 30 }"),
            "has" => Takes::Written("{ meals = 1 }"),
            "counts" => Takes::Written("{ beasts = 5 }"),
            "after" => Takes::Written(r#"{ killed = "1d" }"#),
            "tie" => Takes::Written("{ friend = 20 }"),
            "bond" => Takes::Written(r#"{ friend = "debtor" }"#),
            "within" => Takes::Written(r#"{ friend = "6h" }"#),
            "more" => Takes::Written(r#"{ count = "beasts", than = "friend" }"#),
            "no" => Takes::Written("{ wounded = true }"),
            "hour" => Takes::Written("20, 4"),
            "after_emission" | "ago" => Takes::Written("1h, 12h"),
            "chance" => Takes::Written("50"),
            _ => Takes::Written("20, 100"),
        }
    }

    /// What a condition asks when it has just been added.
    fn first_value(&self, key: &str, of: Option<&str>) -> Value {
        let other = || {
            let other = self.people.iter().find(|one| Some(one.as_str()) != of);
            other.cloned().unwrap_or_default()
        };
        let about = |v: Value| {
            let mut t = Table::new();
            t.put(&other(), v);
            t.into()
        };
        match self.takes(key) {
            Takes::YesNo => true.into(),
            Takes::Somebody => other().into(),
            Takes::Names(all) => {
                let first =
                    if key == "by" { "person" } else { all.first().map_or("", |(name, _)| name.as_str()) };
                first.into()
            }
            Takes::Written(example) => match key {
                "tie" => about(20.0.into()),
                "bond" => about("friend".into()),
                "within" => about("6h".into()),
                "more" => {
                    let mut t = Table::new();
                    t.put("count", "beasts");
                    t.put("than", other());
                    t.into()
                }
                "rank" => "veteran".into(),
                "purse" => 1000.0.into(),
                "days" | "people" | "amount" | "foes" => 3.0.into(),
                _ if names::MEASURES.contains(&key) || key == "age" => 20.0.into(),
                _ => words::read(example).unwrap_or_default(),
            },
        }
    }

    /// A row of a condition with a cross that takes it away.
    fn condition(
        &mut self,
        g: &mut Grid<'_>,
        list: &[Word],
        name: &str,
        v: &Value,
        depth: u32,
        path: &[Seg],
    ) {
        let label = words::of(list, name);
        match self.takes(name) {
            Takes::YesNo if v.is_bool() => {
                let id = self.field(path);
                let answers = [PickItem::new("true", "Yes"), PickItem::new("false", "No")];
                let now = usize::from(v.as_bool() == Some(false));
                let shown = answers[now].label.clone();
                let picked = g.row(label, "", PropFlags::NONE, depth, |ui| {
                    Combo::new(id, shown).show(ui, PickList::new(id.with("list"), &answers).without_search())
                });
                if let Some(i) = picked.flatten() {
                    self.put(path, (i == 0).into(), None);
                }
            }
            Takes::Somebody if v.is_string() => {
                let people = plain(&self.people);
                self.one(g, label, "", depth, path, &people, None);
            }
            Takes::Names(all) if v.is_string() || !v.arr().is_empty() => {
                self.some(g, label, depth, path, v, &all);
            }
            Takes::Written(hint) => {
                let help = "As the file has it: a number asks for so much at least, two after a comma are from and to.";
                self.written(g, label, help, depth, path, hint, false);
            }
            _ => self.written(g, label, "", depth, path, "", false),
        }
        if g.trailing(Icon::Close, "Remove") {
            self.put(path, Value::Nil, None);
        }
    }

    /// The conditions of somebody: his name, a row each, and what adds one more.
    fn somebody(&mut self, ui: &mut Ui, who: &str, v: &Value, path: &[Seg], removable: bool) {
        ui.push_id(who, |ui| {
            if self.heading(ui, Icon::Person, Tx::raw(who.to_owned()), removable) {
                self.put(path, Value::Nil, None);
            }
            self.asked(ui, Some(who), v, path);
        });
    }

    /// What is asked of a person, a row each, and what adds one more.
    fn asked(&mut self, ui: &mut Ui, who: Option<&str>, v: &Value, path: &[Seg]) {
        grid(ui, "somebody", |g| {
            for (name, asked) in v.fields() {
                self.condition(g, words::ASKED, name, asked, 0, &at(path, name));
            }
        });
        let free: Vec<Word> = words::ASKED.iter().filter(|(name, _)| !v.has(name)).copied().collect();
        let names: Vec<&str> = free.iter().map(|(name, _)| *name).collect();
        let items = picks(&listed(&free, &names));
        if let Some(i) = self.add(ui, path, Tx::from("Add a Condition"), &items) {
            self.put(&at(path, names[i]), self.first_value(names[i], who), None);
        }
    }

    /// A `when`: of the world and the matter, and of whom it asks. `people`: whom it may ask about.
    fn when(&mut self, ui: &mut Ui, v: &Value, path: &[Seg], people: &[String]) {
        grid(ui, "when", |g| {
            for (name, asked) in v.fields() {
                if words::WHEN.iter().any(|(one, _)| *one == name.as_str()) {
                    self.condition(g, words::WHEN, name, asked, 0, &at(path, name));
                }
            }
        });
        for who in people {
            if let Some(asked) = v.get(who) {
                self.somebody(ui, who, asked, &at(path, who), true);
            }
        }
        let free = |name: &&str| !v.has(name);
        let world: Vec<&str> = words::WHEN.iter().map(|(name, _)| *name).filter(free).collect();
        let whom: Vec<&str> = people.iter().map(String::as_str).filter(free).collect();
        let mut items = picks(&listed(words::WHEN, &world));
        items.extend(whom.iter().map(|who| {
            PickItem::new(*who, tr!("Ask something of {who}", who = (*who).to_owned())).icon(Icon::Person)
        }));
        if let Some(i) = self.add(ui, path, Tx::from("Add a Condition"), &items) {
            match world.get(i) {
                Some(name) => self.put(&at(path, name), self.first_value(name, None), None),
                None => self.put(&at(path, whom[i - world.len()]), Table::new().into(), None),
            }
        }
    }

    /// A line of a list's item: its icon, its words and a cross. Whether the cross was pressed.
    fn heading(&self, ui: &mut Ui, icon: Icon, said: Tx<'_>, removable: bool) -> bool {
        let p = palette(ui.ctx());
        ui.horizontal(|ui| {
            let (glyph, _) = ui.allocate_exact_size(egui::Vec2::splat(14.0), egui::Sense::hover());
            gz_ui::icons::draw(ui.painter(), icon, glyph, p.text_muted);
            let room = if removable { beside_button(ui) } else { ui.available_width() };
            ui.allocate_ui(egui::vec2(room, gz_ui::metrics::FRAME), |ui| {
                ui.set_width(room);
                text::label(ui, said, Font::Strong, p.text, text::Clip::End);
            });
            removable && icon_button(ui, Icon::Close, "Remove", false, true).clicked()
        })
        .inner
    }

    /// A field at the end of a list that adds one of `items` to it.
    fn add(&mut self, ui: &mut Ui, path: &[Seg], label: Tx<'static>, items: &[PickItem]) -> Option<usize> {
        if items.is_empty() {
            return None;
        }
        let id = self.field(path).with("add");
        ui.add_space(2.0);
        let picked = Combo::new(id, label)
            .icon(Icon::Plus)
            .placeholder(true)
            .show(ui, PickList::new(id.with("list"), items).hint("Search"));
        ui.add_space(4.0);
        picked
    }

    /// What is said in every language: a field for each wording.
    fn texts(&mut self, ui: &mut Ui, v: &Value, path: &[Seg]) {
        let mut all = edit::languages(&self.seen.story);
        let said = v.fields().iter().map(|(name, _)| name.to_string());
        for name in self.known.languages.iter().cloned().chain(said) {
            if edit::is_language(&name) && !all.contains(&name) {
                all.push(name);
            }
        }
        for language in all {
            let of = at(path, &language);
            let word = match language.as_str() {
                "rus" => Tx::from("Russian"),
                "eng" => Tx::from("English"),
                _ => Tx::raw(language.clone()),
            };
            let said = v.get(&language).cloned().unwrap_or_default();
            let many = said.arr().len();
            ui.horizontal(|ui| {
                text::label(
                    ui,
                    word.borrow(),
                    Font::Small,
                    palette(ui.ctx()).text_secondary,
                    text::Clip::End,
                );
                let more = said.as_str().is_some() || many > 0;
                let tip = "Add a wording: one of them is drawn each time";
                if icon_button(ui, Icon::Plus, tip, false, more).clicked() {
                    match said.as_str() {
                        Some(one) => self.put(&of, vec![Value::from(one), "...".into()].into(), None),
                        None => self.put(&graph::child(&of, Seg::Index(many)), "...".into(), None),
                    }
                }
            });
            if many == 0 {
                self.wording(ui, &of, said.as_str().unwrap_or_default(), &word, true);
                continue;
            }
            for (i, one) in said.arr().iter().enumerate() {
                let own = graph::child(&of, Seg::Index(i));
                let removed = ui
                    .horizontal_top(|ui| {
                        let room = beside_button(ui);
                        ui.allocate_ui(egui::vec2(room, 0.0), |ui| {
                            ui.set_width(room);
                            self.wording(ui, &own, one.as_str().unwrap_or_default(), &word, false);
                        });
                        icon_button(ui, Icon::Close, "Remove", false, true).clicked()
                    })
                    .inner;
                if removed {
                    match said.arr() {
                        [a, b] => self.put(&of, if i == 0 { b } else { a }.clone(), None),
                        _ => self.put(&own, Value::Nil, None),
                    }
                }
            }
        }
    }

    /// One wording; `whole`: emptied, it takes its language away.
    fn wording(&mut self, ui: &mut Ui, path: &[Seg], now: &str, language: &Tx<'_>, whole: bool) {
        let id = self.field(path);
        let mut said = now.to_owned();
        let hint = "What is said. $name puts in somebody of the cast, $place where it was.";
        if gz_ui::form::area_field(ui, id, &mut said, language.borrow(), hint, 2).changed() {
            let said = said.replace(['\n', '\r'], " ");
            let gone = whole && said.trim().is_empty();
            self.put(path, if gone { Value::Nil } else { said.into() }, Some(id));
        }
        ui.add_space(4.0);
    }

    fn deeds(&mut self, ui: &mut Ui, line: &Value, path: &[Seg]) {
        let kinds: Vec<&str> = words::DEEDS.iter().map(|(name, _)| *name).collect();
        for (own, deed) in graph::items(line, path, "does") {
            ui.push_id(gz_luadata::path::show(&own), |ui| {
                let (icon, said) = words::deed(deed);
                if self.heading(ui, icon, said, true) {
                    self.put(&own, Value::Nil, None);
                }
                let name = deed.arr().first().and_then(Value::as_str).unwrap_or_default();
                let Some(known) = names::DEEDS.iter().find(|one| one.name == name) else { return };
                grid(ui, "deed", |g| {
                    let mut whom = 0;
                    for (i, takes) in known.takes.iter().enumerate() {
                        let arg = graph::child(&own, Seg::Index(i + 1));
                        self.argument(g, takes, &mut whom, &arg);
                    }
                });
            });
        }
        let items = picks(&listed(words::DEEDS, &kinds));
        if let Some(i) = self.add(ui, &at(path, "does"), Tx::from("Add What It Changes"), &items) {
            let added = edit::add_item(self.seen.doc.text(), path, "does", self.first_deed(kinds[i]));
            *self.out = Some(Act::Value(added, None));
        }
    }

    fn argument(&mut self, g: &mut Grid<'_>, takes: &names::Arg, whom: &mut usize, path: &[Seg]) {
        let list = |list: &[Word]| listed(list, &list.iter().map(|(name, _)| *name).collect::<Vec<_>>());
        let (label, items) = match takes {
            names::Arg::Somebody => {
                *whom += 1;
                (if *whom == 1 { "Who" } else { "Whom" }, plain(&self.people))
            }
            names::Arg::Number(..) => {
                self.written(g, "How Much".into(), "", 0, path, "10", false);
                return;
            }
            names::Arg::Tie => ("Becomes", list(words::TIES)),
            names::Arg::Load => ("What", list(words::LOADS)),
            names::Arg::Tally => ("What", list(words::TALLIES)),
            names::Arg::Dream => ("What", self.known("dream")),
            names::Arg::Entry => ("What", listed(words::HAPPENED, names::REMEMBERED)),
        };
        self.one(g, label.into(), "", 0, path, &items, None);
    }

    /// A deed as it is when it has just been added: of the first two of the cast.
    fn first_deed(&self, kind: &str) -> Value {
        let mut whom = 0;
        let mut out = vec![Value::from(kind)];
        let takes = names::DEEDS.iter().find(|one| one.name == kind).map_or(&[][..], |one| one.takes);
        for arg in takes {
            out.push(match arg {
                names::Arg::Somebody => {
                    whom += 1;
                    self.people.get(whom - 1).or(self.people.first()).cloned().unwrap_or_default().into()
                }
                names::Arg::Number(..) => match kind {
                    "pay" => 500.0.into(),
                    "give" => 1.0.into(),
                    _ => 10.0.into(),
                },
                names::Arg::Tie => "friend".into(),
                names::Arg::Load => "meals".into(),
                names::Arg::Tally => "beasts".into(),
                names::Arg::Dream => self.known.dreams.first().cloned().unwrap_or_default().into(),
                names::Arg::Entry => "helped".into(),
            });
        }
        out.into()
    }

    fn stirs(&mut self, ui: &mut Ui, line: &Value, path: &[Seg]) {
        let kinds: Vec<&str> = words::MOVES.iter().map(|(name, _)| *name).collect();
        let items = listed(words::MOVES, &kinds);
        for (own, stir) in graph::items(line, path, "stirs") {
            ui.push_id(gz_luadata::path::show(&own), |ui| {
                if self.heading(ui, Icon::Community, words::stir(stir), true) {
                    self.put(&own, Value::Nil, None);
                }
                grid(ui, "stir", |g| {
                    self.one(g, "What".into(), "", 0, &graph::child(&own, Seg::Index(0)), &items, None);
                    let chance = "Of a hundred who read it and may, so many do.";
                    self.written(g, "Chance, %".into(), chance, 0, &at(&own, "chance"), "100", true);
                    self.written(
                        g,
                        "At Most".into(),
                        "No more people than this.",
                        0,
                        &at(&own, "most"),
                        "",
                        true,
                    );
                    self.written(
                        g,
                        "From How Far".into(),
                        "On foot, in the time of the game.",
                        0,
                        &at(&own, "reach"),
                        "6h",
                        true,
                    );
                });
                let asked = stir.get("when").cloned().unwrap_or_default();
                self.when(ui, &asked, &at(&own, "when"), &["reader".to_owned(), "writer".to_owned()]);
            });
        }
        if let Some(i) = self.add(ui, &at(path, "stirs"), Tx::from("Add What Readers May Do"), &picks(&items))
        {
            let mut new = Table::new();
            new.push(kinds[i]);
            new.put("chance", 10.0);
            let added = edit::add_item(self.seen.doc.text(), path, "stirs", new.into());
            *self.out = Some(Act::Value(added, None));
        }
    }

    /// The words of a line for whoever is such a one: who speaks so, what else is asked, the texts.
    fn voices(&mut self, ui: &mut Ui, line: &Value, path: &[Seg]) {
        let list = at(path, "voices");
        let voices = line.get("voices").map(Value::arr).unwrap_or_default();
        for (i, voice) in voices.iter().enumerate() {
            let own = graph::child(&list, Seg::Index(i));
            ui.push_id(i, |ui| {
                let said = tr!("Voice {n}", n = i + 1);
                if self.heading(ui, Icon::Community, said, true) {
                    self.put(&own, Value::Nil, None);
                }
                let asked = |key: &str| voice.get(key).cloned().unwrap_or_default();
                self.asked(ui, None, &asked("as"), &at(&own, "as"));
                if voice.has("when") {
                    let people = self.people.clone();
                    self.when(ui, &asked("when"), &at(&own, "when"), &people);
                }
                self.texts(ui, voice, &own);
            });
        }
        ui.add_space(2.0);
        if Button::new("Add a Voice").icon(Icon::Plus).show(ui).clicked() {
            let (mut asked, mut new) = (Table::new(), Table::new());
            asked.put("rank", "novice");
            new.put("as", asked);
            for language in edit::languages(&self.seen.story) {
                new.put(&language, "...");
            }
            self.put(&graph::child(&list, Seg::Index(voices.len())), new.into(), None);
        }
    }

    fn line(&mut self, ui: &mut Ui, card: &graph::Card, v: &Value) {
        let path = card.path.clone();
        self.actions(ui, card);
        Section::new("text.story_line", "The Line").body(ui, |ui| {
            grid(ui, "line", |g| {
                let people = plain(&self.people);
                let first = if card.turn.is_some() { "Whoever the turn is" } else { "The first of the cast" };
                self.one(g, "Who".into(), "Who says it.", 0, &at(&path, "who"), &people, Some(first));
                self.one(g, "To Whom".into(), "Whom he answers.", 0, &at(&path, "to"), &people, Some("To everybody"));
                if card.turn.is_none() {
                    let after = "How long after the line before, in the time of the game: 10m, 2h. Two after a comma are from and to.";
                    self.written(g, "After".into(), after, 0, &at(&path, "after"), "1m, 10m", true);
                    let wait = "So long the line waits until its conditions hold; then the story ends.";
                    self.written(g, "Waits".into(), wait, 0, &at(&path, "wait"), "", true);
                }
            });
            self.texts(ui, v, &path);
        });
        Section::new("text.story_when", "Conditions").body(ui, |ui| {
            let people = self.people.clone();
            self.when(ui, &v.get("when").cloned().unwrap_or_default(), &at(&path, "when"), &people);
        });
        Section::new("text.story_voices", "Other Voices").default_open(v.has("voices")).body(ui, |ui| {
            self.voices(ui, v, &path);
        });
        Section::new("text.story_does", "What It Changes").body(ui, |ui| {
            self.deeds(ui, v, &path);
        });
        Section::new("text.story_stirs", "What Readers Do").body(ui, |ui| {
            self.stirs(ui, v, &path);
            grid(ui, "reader", |g| {
                let tells = "Whoever reads it knows of what the story is about from now on.";
                self.flag(g, "Readers Know of It Now", tells, &at(&path, "tells"));
                if card.turn.is_none() && !v.has("lines") {
                    self.flag(
                        g,
                        "The Story Ends Here",
                        "Nothing after this line is said.",
                        &at(&path, "ends"),
                    );
                }
            });
        });
    }

    /// What is done with a whole line.
    fn actions(&mut self, ui: &mut Ui, card: &graph::Card) {
        let text = self.seen.doc.text();
        let path = &card.path;
        let listed = matches!(path.first(), Some(Seg::Key(k)) if k == "lines");
        let movable = listed || card.way.is_some();
        let mut done = None;
        ui.horizontal(|ui| {
            let mut button = |icon, tip, on| icon_button(ui, icon, tip, false, on).clicked();
            if button(Icon::Plus, "Add a line after it", listed) {
                done = Some(edit::after(text, path));
            }
            if button(Icon::Flow, "Add another way: a line that may be said in its place", true) {
                done = Some(edit::way(text, path));
            }
            if button(Icon::Forward, "Add a line that is said only after it", listed) {
                done = Some(edit::branch(text, path));
            }
            if button(Icon::MoveUp, "Move it earlier", movable) {
                done = Some(edit::shift(text, path, -1));
            }
            if button(Icon::MoveDown, "Move it later", movable) {
                done = Some(edit::shift(text, path, 1));
            }
            if button(Icon::Delete, "Delete the line (Delete)", true) {
                done = Some(edit::remove(text, path));
            }
        });
        if let Some(changed) = done {
            self.act(changed);
        }
    }

    fn start(&mut self, ui: &mut Ui, v: &Value) {
        Section::new("text.story_start", "How It Begins").body(ui, |ui| self.beginning(ui, v));
        Section::new("text.story_cast", "Who Takes Part").body(ui, |ui| {
            for who in &self.seen.cast {
                let asked = v.get("cast").and_then(|c| c.get(who)).cloned().unwrap_or_default();
                self.somebody(ui, who, &asked, &[key("cast"), key(who)], true);
            }
            ui.horizontal(|ui| {
                let room = ui.available_width() - 90.0;
                let id = self.id.with("new_role");
                let hint = "A name in small Latin letters";
                gz_ui::form::hint_field(ui, id, self.new_role, hint, room);
                let name = self.new_role.trim().to_owned();
                let free = gz_luadata::is_ident(&name) && !self.seen.cast.contains(&name);
                if Button::new("Add")
                    .enabled(free, "Give a name that nobody of the cast has")
                    .show(ui)
                    .clicked()
                {
                    self.put(&[key("cast"), key(&name)], Table::new().into(), None);
                    self.new_role.clear();
                }
            });
        });
        Section::new("text.story_when", "Conditions").body(ui, |ui| {
            let people = self.people.clone();
            self.when(ui, &v.get("when").cloned().unwrap_or_default(), &[key("when")], &people);
        });
        let calls = v.has("call") || v.has("offer");
        Section::new("text.story_turns", "What May Come of It").body(ui, |ui| {
            let left: Vec<&str> = names::TURNS
                .iter()
                .map(|(turn, _)| *turn)
                .filter(|turn| !v.has(turn) && (calls || edit::of_anybody(turn)))
                .collect();
            let items = picks(&listed(words::TURNS, &left));
            if !v.has("lines") && Button::new("Add the First Line").icon(Icon::Plus).show(ui).clicked() {
                self.act(edit::first(self.seen.doc.text()));
            }
            if let Some(i) =
                self.add(ui, &[key("turns")], Tx::from("Add a Line for a Turn of the Story"), &items)
            {
                self.act(edit::turn(self.seen.doc.text(), left[i]));
            }
        });
        if calls {
            for (name, id, title) in [
                ("face", "text.story_face", "What He Says When the Player Comes"),
                ("thanks", "text.story_thanks", "What He Says When the Player Has Helped"),
            ] {
                Section::new(id, title).default_open(v.has(name)).body(ui, |ui| {
                    self.texts(ui, &v.get(name).cloned().unwrap_or_default(), &[key(name)]);
                });
            }
        }
        let parts = v.get("parts").map(Value::fields).unwrap_or_default();
        if !parts.is_empty() {
            Section::new("text.story_parts", "Pieces of the Texts").body(ui, |ui| {
                for (name, part) in parts {
                    let own = [key("parts"), key(name)];
                    self.heading(ui, Icon::FileText, Tx::raw(format!("${name}")), false);
                    self.texts(ui, part, &own);
                    for (case, said) in
                        part.fields().iter().filter(|(k, v)| !edit::is_language(k) && v.is_table())
                    {
                        self.heading(ui, Icon::Community, Tx::raw(format!("${name}, {case}")), false);
                        self.texts(ui, said, &at(&own, case));
                    }
                }
            });
        }
    }

    fn beginning(&mut self, ui: &mut Ui, v: &Value) {
        const KINDS: [&str; 4] = ["", "on", "event", "offer"];
        let kind = KINDS.iter().rposition(|kind| v.has(kind)).unwrap_or(0);
        let titles =
            ["By itself", "Something has happened", "The game tells of something", "A base is in need"];
        let changes = v.has("edit");
        grid(ui, "start", |g| {
            if changes {
                let help = "The story of the game or of another module this file changes.";
                self.written(g, "Changes the Story".into(), help, 0, &[key("edit")], "", false);
                self.flag(g, "Take It Away", "The story is not told at all.", &[key("off")]);
            }
            let id = self.id.with("kind");
            let items: Vec<PickItem> = titles.iter().zip(KINDS).map(|(t, k)| PickItem::new(k, *t)).collect();
            let picked = g.row("Begins", "What the story is told of.", PropFlags::NONE, 0, |ui| {
                Combo::new(id, titles[kind]).show(ui, PickList::new(id.with("list"), &items).without_search())
            });
            if let Some(to) = picked.flatten().filter(|to| *to != kind) {
                self.begin(KINDS[kind], KINDS[to]);
            }
            match KINDS[kind] {
                "on" => {
                    let all = listed(words::HAPPENED, names::ENTRIES);
                    let help = "Who did it is doer in the story, whom it was done to is victim.";
                    self.one(g, "What Happened".into(), help, 0, &[key("on")], &all, None);
                }
                "event" => {
                    let help = "The game tells of found_medicine, found_food, bought, finishes, hostage, air_support, work and bounty; a script of a module of its own.";
                    self.written(g, "What It Tells".into(), help, 0, &[key("event")], "work", false);
                }
                "offer" => {
                    let all = listed(words::OFFERS, names::OFFERS);
                    let now = v.get("offer").cloned().unwrap_or_default();
                    self.some(g, "What They Need".into(), 0, &[key("offer")], &now, &all);
                }
                _ => {}
            }
            if KINDS[kind] != "offer" {
                let all = listed(words::CALLS, names::CALLS);
                let help = "The first line asks others for something: whoever comes is helper.";
                self.one(g, "Calls For".into(), help, 0, &[key("call")], &all, Some("Nobody is called"));
            }
            if ["goods", "sale"].iter().any(|kind| v.get("call").and_then(Value::as_str) == Some(kind)) {
                let all = listed(words::GOODS, names::GOODS);
                self.one(g, "Goods".into(), "", 0, &[key("good")], &all, Some("Whatever there is"));
            }
            if v.has("call") {
                let pay = "What he promises, in hundredths of his money.";
                self.written(g, "Pays, %".into(), pay, 0, &[key("pay")], "0", true);
                let reach = "From how far they come, on foot, in the time of the game.";
                self.written(g, "From How Far".into(), reach, 0, &[key("reach")], "6h", true);
            }
            let rest = "Not again sooner than this: 12h, 3d. The word never: once in a game.";
            let own = if kind == 0 && !v.has("call") || v.has("long") { "never" } else { "12h" };
            self.written(g, "Not Again For".into(), rest, 0, &[key("rest")], own, true);
            let weight = "How often against the others: 100 is as often as any, 200 twice as often.";
            self.written(g, "How Often, %".into(), weight, 0, &[key("weight")], "100", true);
            let loud =
                "What it is worth to the eye of the player, 0 to 100: of several the loudest is shown.";
            self.written(g, "Loud".into(), loud, 0, &[key("loud")], "30", true);
            self.flag(g, "Goes On for Days", "Few of these run at once.", &[key("long")]);
            self.flag(
                g,
                "Does Not Wait for Its Turn",
                "It is written at once, whatever was written before it.",
                &[key("urgent")],
            );
            self.flag(g, "To Their Own Only", "In the net of the writer's faction.", &[key("own_net")]);
            self.flag(g, "To the Player Only", "Nobody else reads it.", &[key("to_player")]);
        });
    }

    /// Another beginning: the field of the old one gives way to the new one's.
    fn begin(&mut self, from: &str, to: &str) {
        let mut text = Ok(self.seen.doc.text().to_owned());
        let mut set = |name: &str, value: Value| {
            if let Ok(now) = &text {
                text = edit::put(now, &[key(name)], value);
            }
        };
        if !from.is_empty() {
            set(from, Value::Nil);
        }
        match to {
            "on" => set("on", "killed".into()),
            "event" => set("event", "work".into()),
            "offer" => {
                // an offer is a call of its own kind
                if self.seen.story.has("call") {
                    set("call", Value::Nil);
                }
                set("offer", "goods".into());
            }
            _ => {}
        }
        *self.out = Some(Act::Value(text, None));
    }
}
