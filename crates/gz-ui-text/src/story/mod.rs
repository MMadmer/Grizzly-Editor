//! The graph of a story (docs/UI_DESIGN.md, section 6, "Text"): the file of the tab seen as cards -
//! the beginning, a line each - and the ways between them, with the form of the card that is chosen
//! beside it. It keeps nothing of its own: the cards are made of the text whenever the text is
//! another, and what is done here is a change of the text (`gz_characters::story::edit`), with the
//! same undo, save and checks.

mod canvas;
mod form;
#[cfg(test)]
mod tests;
mod words;

use egui::{Rect, Ui, pos2};
use gz_base::Problem;
use gz_characters::story::{Known, edit, graph};
use gz_editor::{Value as Json, json};
use gz_luadata::{LuaDoc, Seg, Value};
use gz_ui::text;
use gz_ui::{Font, Icon, Tone, Tx, tr};

pub use canvas::Ask;

/// A card is this wide, and its texts stand this far inside.
const CARD_W: f32 = 268.0;
const PAD: f32 = 10.0;
/// The room a row's icon takes.
const GLYPH: f32 = 18.0;

/// Whether a file is a story.
#[must_use]
pub fn is_story(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("storyasset"))
}

/// A line of a card, already broken to its width.
struct Row {
    icon: Icon,
    font: Font,
    ink: Ink,
    lines: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Ink {
    Text,
    Muted,
    Accent,
}

/// A text of the tab, read.
struct Seen {
    doc: LuaDoc,
    story: Value,
    cast: Vec<String>,
    graph: graph::Graph,
    rows: Vec<Vec<Row>>,
}

/// What was done to the text in this frame.
enum Act {
    /// The cards are others: which one to stand on.
    Cards(edit::Changed),
    /// A value of the chosen card, by the field it was typed into.
    Value(Result<String, String>, Option<egui::Id>),
}

/// What the graph draws: the tab's text with its hash, what the check says of it, the names it knows.
pub struct Shown<'a> {
    pub text: &'a str,
    pub hash: u64,
    pub problems: &'a [Problem],
    pub known: &'a Known,
    pub read_only: bool,
}

/// What the text is to become, and the card to stand on then.
pub struct Edit {
    pub text: String,
    chosen: Option<Vec<Seg>>,
    /// The field that is being typed into: its letters are one step of Undo.
    field: Option<egui::Id>,
}

#[derive(Default)]
pub struct StoryView {
    /// The text the cards are of, by its hash, the language and the size of the letters.
    key: Option<(u64, gz_ui::Lang, u32)>,
    seen: Option<Seen>,
    error: String,
    chosen: Vec<Seg>,
    /// The first card shown is the beginning, once the canvas knows its size.
    view: canvas::View,
    reveal: bool,
    /// The last field typed into.
    typing: Option<egui::Id>,
    /// What a field holds while it does not read as a value yet.
    draft: Option<(egui::Id, String)>,
    new_role: String,
    /// Why the last change could not be made.
    refused: String,
    /// What a key asks for, done as the graph is drawn.
    todo: Option<Todo>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Todo {
    Remove,
    FrameAll,
}

impl StoryView {
    /// Reads the text when it is another one than the last.
    fn see(&mut self, ctx: &egui::Context, text: &str, hash: u64) {
        gz_ui::i18n::scope(ctx, "story", || self.read(ctx, text, hash));
    }

    fn read(&mut self, ctx: &egui::Context, text: &str, hash: u64) {
        let key = (hash, gz_ui::i18n::lang(ctx), ctx.pixels_per_point().to_bits());
        if self.key == Some(key) {
            return;
        }
        self.key = Some(key);
        let doc = match LuaDoc::parse(text) {
            Ok(doc) => doc,
            Err(e) => {
                self.seen = None;
                self.error = e.to_string();
                return;
            }
        };
        self.error.clear();
        let story = doc.value();
        let cast = edit::cast(&doc);
        let russian = key.1 == gz_ui::Lang::Ru;
        let mut rows = Vec::new();
        let graph = graph::graph(&story, CARD_W, &mut |card, value| {
            let of = if card.is_start() {
                start_rows(ctx, value, &cast)
            } else {
                line_rows(ctx, card, value, &cast, russian)
            };
            let height = of.iter().map(|row| row.lines.len() as f32 * row.font.line() + 4.0).sum::<f32>();
            rows.push(of);
            height + PAD * 2.0 - 4.0
        });
        // the card that was chosen, or the nearest above it that is still there
        while !graph.cards.iter().any(|card| card.path == self.chosen) {
            if self.chosen.pop().is_none() {
                break;
            }
        }
        self.seen = Some(Seen { doc, story, cast, graph, rows });
    }

    /// Stands on the card a line of the text belongs to.
    pub fn go(&mut self, ctx: &egui::Context, text: &str, hash: u64, line: u32) {
        self.see(ctx, text, hash);
        if let Some(seen) = &self.seen
            && let Some(card) = graph::card_at(&seen.graph, &seen.doc, line)
        {
            self.chosen = seen.graph.cards[card].path.clone();
            self.reveal = true;
        }
    }

    /// Stands on the card a path names (`lines[1]`, `dead`; empty: the beginning).
    pub fn choose(&mut self, path: &str) {
        self.chosen =
            if path.is_empty() { Vec::new() } else { gz_luadata::path::path(path).unwrap_or_default() };
        self.reveal = true;
        // a path that is no card is brought to one by the next reading
        self.key = None;
    }

    /// Takes the chosen line away as the graph is drawn next.
    pub fn remove(&mut self) {
        self.todo = Some(Todo::Remove);
    }

    /// Shows all of the graph.
    pub fn frame_all(&mut self) {
        self.todo = Some(Todo::FrameAll);
    }

    /// The line of the text the chosen card begins on.
    fn line(&self) -> Option<u32> {
        self.seen.as_ref()?.doc.span(&self.chosen).map(|span| span.line)
    }

    /// Draws the graph and, where there is room for it, the form of the chosen card. What it
    /// answers is what the text is to become.
    pub fn draw(&mut self, ui: &mut Ui, rect: Rect, shown: &Shown<'_>) -> (Option<Edit>, Option<Ask>) {
        let &Shown { text, hash, problems, known, read_only } = shown;
        let ctx = ui.ctx().clone();
        self.see(&ctx, text, hash);
        if self.seen.is_none() {
            let mut c = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt("gz-ui-text.story.error")
                    .max_rect(rect.shrink(16.0))
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            gz_ui::state::error_state(
                &mut c,
                "The text does not read as a story",
                Tx::ui(self.error.clone()),
                None,
            );
            return (None, None);
        }
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("gz-ui-text.story")
                .max_rect(rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        let beside = rect.width() >= form::MIN_W + canvas::MIN_W;
        let form_w = if beside {
            gz_ui::splitter::splitter_tail(
                &mut child,
                "text.story_form",
                true,
                canvas::MIN_W,
                form::MIN_W,
                form::DEFAULT_W,
            )
            .size
        } else {
            0.0
        };
        let left = Rect::from_min_max(
            rect.min,
            pos2(rect.max.x - form_w - if beside { 6.0 } else { 0.0 }, rect.max.y),
        );
        let mut out = None;
        let ask = self.draw_canvas(&mut child, left, problems, read_only, &mut out);
        if beside {
            let right = Rect::from_min_max(pos2(rect.max.x - form_w, rect.min.y), rect.max);
            self.draw_form(&mut child, right, problems, known, read_only, &mut out);
        }
        let edit = match out {
            Some(Act::Cards(Ok((text, chosen)))) => Some(Edit { text, chosen: Some(chosen), field: None }),
            Some(Act::Value(Ok(text), field)) => Some(Edit { text, chosen: None, field }),
            Some(Act::Cards(Err(why)) | Act::Value(Err(why), _)) => {
                self.refused = why;
                return (None, ask);
            }
            None => None,
        };
        if edit.is_some() {
            self.refused.clear();
        }
        (edit, ask)
    }

    /// Takes an edit the tab has put into its text: where to stand, and whether it is a step of its
    /// own for Undo.
    pub fn took(&mut self, edit: &Edit) -> bool {
        if let Some(chosen) = &edit.chosen {
            self.reveal |= *chosen != self.chosen;
            self.chosen.clone_from(chosen);
        }
        let step = edit.field.is_none() || edit.field != self.typing;
        self.typing = edit.field;
        step
    }

    /// An error of the check at the chosen card, or a warning.
    fn tone_of(seen: &Seen, problems: &[Problem], card: usize) -> Option<Tone> {
        let at =
            |p: &&Problem| p.line.and_then(|line| graph::card_at(&seen.graph, &seen.doc, line)) == Some(card);
        problems
            .iter()
            .filter(at)
            .map(|p| p.severity)
            .min_by_key(|s| match s {
                gz_base::Severity::Error => 0,
                gz_base::Severity::Warning => 1,
                _ => 2,
            })
            .map(|s| match s {
                gz_base::Severity::Error => Tone::Error,
                gz_base::Severity::Warning => Tone::Warning,
                _ => Tone::Info,
            })
    }

    /// What `text.view` answers of the graph.
    pub fn state(&mut self, ctx: &egui::Context, text: &str, hash: u64) -> Json {
        self.see(ctx, text, hash);
        let Some(seen) = &self.seen else { return json!({ "error": self.error }) };
        let cards: Vec<Json> = seen
            .graph
            .cards
            .iter()
            .zip(&seen.rows)
            .map(|(card, rows)| {
                let span = seen.doc.span(&card.path).unwrap_or_default();
                let at = self.view.place(card);
                json!({
                    "card": gz_luadata::path::show(&card.path),
                    "line": span.line,
                    "says": rows.iter().map(|row| row.lines.join(" ")).collect::<Vec<_>>(),
                    "x": at.min.x, "y": at.min.y, "w": at.width(), "h": at.height(),
                })
            })
            .collect();
        json!({
            "chosen": gz_luadata::path::show(&self.chosen),
            "line": self.line(),
            "refused": self.refused,
            "zoom": self.view.zoom(),
            "cards": cards,
        })
    }
}

/// `text` broken to the width of a card, `most` lines of it.
fn row(ctx: &egui::Context, icon: Icon, font: Font, ink: Ink, text: &str, most: usize) -> Row {
    let room = CARD_W - PAD * 2.0 - if icon == Icon::None { 0.0 } else { GLYPH };
    let galley = ctx.fonts_mut(|f| f.layout(text.to_owned(), font.id(), egui::Color32::WHITE, room));
    let mut lines: Vec<String> = galley.rows.iter().map(|row| row.text().trim_end().to_owned()).collect();
    if lines.len() > most {
        lines.truncate(most);
        if let Some(last) = lines.last_mut() {
            *last = text::ellipsize(ctx, &font.id(), Tx::raw(format!("{last}…")), room, text::Clip::End).0;
        }
    }
    Row { icon, font, ink, lines }
}

/// The conditions of a table, a sentence each.
fn conditions(ctx: &egui::Context, when: &Value, list: &[words::Word]) -> Vec<String> {
    when.fields().iter().map(|(key, v)| words::condition(list, key, v, ctx)).collect()
}

fn start_rows(ctx: &egui::Context, story: &Value, cast: &[String]) -> Vec<Row> {
    let text = |key: &str| story.get(key).and_then(Value::as_str);
    let mut out = Vec::new();
    let mut say = |icon, font, ink, said: String| out.push(row(ctx, icon, font, ink, &said, 3));
    if let Some(name) = text("edit") {
        let what = if story.get_bool("off", false) {
            tr!("Takes away the story {name}", name = name.to_owned())
        } else {
            tr!("Changes the story {name}", name = name.to_owned())
        };
        say(Icon::Rename, Font::Strong, Ink::Text, what.text(ctx));
    }
    let offers = story.get("offer").map(|v| match v.arr() {
        [] => vec![words::shown(v)],
        all => all.iter().map(words::shown).collect(),
    });
    let begins = if let Some(name) = text("on") {
        Some(words::of(words::HAPPENED, name).text(ctx))
    } else if let Some(name) = text("event") {
        Some(tr!("The game tells of: {name}", name = name.to_owned()).text(ctx))
    } else if let Some(all) = offers {
        let all: Vec<String> = all.iter().map(|one| words::of(words::OFFERS, one).text(ctx)).collect();
        Some(all.join(" / "))
    } else {
        story.has("lines").then(|| Tx::ui_in("story", "It begins by itself").text(ctx))
    };
    if let Some(begins) = begins {
        say(Icon::Trigger, Font::Strong, Ink::Text, begins);
    }
    if let Some(call) = text("call") {
        let what = words::of(words::CALLS, call);
        say(Icon::PdaMsg, Font::Body, Ink::Text, tr!("A call: {what}", what = what).text(ctx));
    }
    for said in conditions(ctx, story.get("when").unwrap_or(&Value::Nil), words::WHEN) {
        say(Icon::Condition, Font::Small, Ink::Muted, said);
    }
    for name in cast {
        let who = story.get("cast").and_then(|c| c.get(name));
        let asked = conditions(ctx, who.unwrap_or(&Value::Nil), words::ASKED);
        let asked = asked.into_iter().filter(|one| !one.is_empty()).collect::<Vec<_>>().join(", ");
        let said = if asked.is_empty() { name.clone() } else { format!("{name}: {asked}") };
        say(Icon::Person, Font::Small, Ink::Muted, said);
    }
    out
}

fn line_rows(
    ctx: &egui::Context,
    card: &graph::Card,
    line: &Value,
    cast: &[String],
    russian: bool,
) -> Vec<Row> {
    let mut out = Vec::new();
    let mut say = |icon, font, ink, said: String, most| out.push(row(ctx, icon, font, ink, &said, most));
    if let Some(turn) = card.turn {
        say(Icon::Flow, Font::Small, Ink::Accent, words::of(words::TURNS, turn).text(ctx), 1);
    }
    if let Some((n, of)) = card.way {
        say(
            Icon::Flow,
            Font::Small,
            Ink::Accent,
            tr!("Way {n} of {total}", n = n + 1, total = of).text(ctx),
            1,
        );
    }
    let text = |key: &str| line.get(key).and_then(Value::as_str);
    let who = text("who").map(str::to_owned).or_else(|| speaker(card, cast)).unwrap_or_default();
    let head = match text("to") {
        Some(to) => format!("{who} → {to}"),
        None => who,
    };
    say(Icon::Person, Font::Strong, Ink::Text, head, 1);
    if let Some(after) = line.get("after") {
        let after = words::shown(after).replace(", ", "…");
        say(Icon::Timer, Font::Small, Ink::Muted, tr!("after {span}", span = after).text(ctx), 1);
    }
    for said in conditions(ctx, line.get("when").unwrap_or(&Value::Nil), words::WHEN) {
        say(Icon::Condition, Font::Small, Ink::Muted, said, 2);
    }
    let (own, other) = if russian { ("rus", "eng") } else { ("eng", "rus") };
    let said = line
        .get(own)
        .or_else(|| line.get(other))
        .or_else(|| line.fields().iter().find(|(key, _)| edit::is_language(key)).map(|(_, said)| said));
    if let Some(said) = said {
        let first = said.as_str().or_else(|| said.arr().first().and_then(Value::as_str));
        say(Icon::None, Font::Body, Ink::Text, first.unwrap_or_default().to_owned(), 4);
        if said.arr().len() > 1 {
            let more = tr!("and {n} {n:other wording|other wordings}", n = said.arr().len() - 1);
            say(Icon::None, Font::Small, Ink::Muted, more.text(ctx), 1);
        }
    }
    let voices = line.get("voices").map(|v| v.arr().len()).unwrap_or_default();
    if voices > 0 {
        let more = tr!("and {n} {n:other voice|other voices}", n = voices);
        say(Icon::Community, Font::Small, Ink::Muted, more.text(ctx), 1);
    }
    for (_, deed) in graph::items(line, &[], "does") {
        let (icon, what) = words::deed(deed);
        say(icon, Font::Small, Ink::Text, what.text(ctx), 2);
    }
    for (_, stir) in graph::items(line, &[], "stirs") {
        say(Icon::Community, Font::Small, Ink::Text, words::stir(stir).text(ctx), 2);
    }
    if line.get_bool("tells", false) {
        say(Icon::Log, Font::Small, Ink::Text, Tx::ui_in("story", "Readers know of it now").text(ctx), 1);
    }
    if line.get_bool("ends", false) {
        say(Icon::End, Font::Small, Ink::Muted, Tx::ui_in("story", "The story ends here").text(ctx), 1);
    }
    out
}

/// Who says a line that names nobody: the first of the cast, the helper of a turn that is the
/// helper's, the second of the cast of one who is gone.
fn speaker(card: &graph::Card, cast: &[String]) -> Option<String> {
    let by = card.turn.map_or(0, edit::says);
    match (by, card.turn) {
        (0, _) | (_, None) => edit::first_of(cast).cloned(),
        (_, Some(turn)) if edit::of_anybody(turn) => cast
            .iter()
            .filter(|who| !gz_characters::story::names::THERE.contains(&who.as_str()))
            .nth(1)
            .cloned(),
        _ => Some("helper".to_owned()),
    }
}
