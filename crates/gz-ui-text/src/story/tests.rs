//! The graph drawn in frames of a context without a window: what a press and a key do to the text.

use egui::{Context, Event, Modifiers, PointerButton, Pos2, RawInput, Rect, vec2};
use gz_characters::story::Known;

use super::{Ask, Shown, StoryView};
use crate::model::hash;

const SALT: &str = "text:stories/a.storyasset";
const STORY: &str = r#"return {
    story = 1, on = "killed",
    cast = { witness = { courage = 20 }, friend = {} }, -- who is left
    when = { hour = { 20, 4 } },
    lines = {
        { rus = { "Он мёртв.", "Всё." }, eng = "He is dead.", does = { "tie", "witness", "friend", 5 } },
        {
            { who = "friend", when = { chance = 30, witness = { home = true } }, rus = "Жаль.", eng = "A pity.",
              stirs = { "hunt", chance = 5 } },
            { who = "friend", after = "1h", rus = "Пусть.", eng = "So be it.", ends = true },
        },
    },
    dead = { who = "friend", rus = "И этот.", eng = "This one too." },
}
"#;

struct Bench {
    ctx: Context,
    view: StoryView,
    text: String,
    ask: Option<Ask>,
    t: f64,
}

impl Bench {
    fn new(text: &str) -> Self {
        let ctx = Context::default();
        gz_ui::theme::install(&ctx, gz_ui::theme::Theme::default_theme());
        let mut bench = Self { ctx, view: StoryView::default(), text: text.to_owned(), ask: None, t: 0.0 };
        bench.frame(Vec::new());
        bench
    }

    /// One frame of the graph and its form, as the tab draws them.
    fn frame(&mut self, events: Vec<Event>) {
        self.t += 0.1;
        let rect = Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 900.0));
        let input = RawInput { screen_rect: Some(rect), time: Some(self.t), events, ..RawInput::default() };
        let ctx = self.ctx.clone();
        let known = Known { factions: vec!["stalker".into()], ..Known::default() };
        let mut out = ctx.run_ui(input, |ui| {
            let (text, hash) = (&self.text, hash(&self.text));
            let shown = Shown { text, hash, problems: &[], known: &known, read_only: false };
            let (edit, ask) = self.view.draw(ui, rect, &shown);
            self.ask = ask.or(self.ask);
            if let Some(edit) = edit {
                let step = self.view.took(&edit);
                gz_ui::code::put(&ctx, SALT, &mut self.text, edit.text, step);
            }
        });
        out.textures_delta.clear();
    }

    fn cards(&mut self) -> Vec<(String, Rect)> {
        let state = self.view.state(&self.ctx, &self.text, hash(&self.text));
        let number = |v: &serde_json::Value| v.as_f64().unwrap_or_default() as f32;
        let cards = state["cards"].as_array().cloned().unwrap_or_default();
        cards
            .iter()
            .map(|c| {
                let at = Pos2::new(number(&c["x"]), number(&c["y"]));
                let size = vec2(number(&c["w"]), number(&c["h"]));
                (c["card"].as_str().unwrap_or_default().to_owned(), Rect::from_min_size(at, size))
            })
            .collect()
    }

    fn click(&mut self, at: Pos2) {
        let button = |pressed| {
            vec![Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]
        };
        for events in [vec![Event::PointerMoved(at)], button(true), button(false), Vec::new()] {
            self.frame(events);
        }
    }
}

#[test]
fn every_card_shows_its_form_and_changes_nothing() {
    let mut b = Bench::new(STORY);
    let cards: Vec<String> = b.cards().into_iter().map(|(card, _)| card).collect();
    assert_eq!(cards, ["", "lines[0]", "lines[1][0]", "lines[1][1]", "dead"]);
    for card in &cards {
        b.view.choose(card);
        b.frame(Vec::new());
        b.frame(Vec::new());
        assert_eq!(b.text, STORY, "{card}");
        let state = b.view.state(&b.ctx, &b.text, hash(&b.text));
        assert_eq!(state["chosen"], *card);
        assert_eq!(state["refused"], "");
    }
}

#[test]
fn a_press_chooses_a_card_and_delete_takes_it_away() {
    let mut b = Bench::new(STORY);
    let (card, place) = b.cards().swap_remove(2);
    b.click(place.center());
    assert_eq!(b.view.chosen, gz_luadata::path::path(&card).unwrap());
    assert_eq!(b.ask, Some(Ask::Chosen(8)));
    b.view.remove();
    b.frame(Vec::new());
    assert!(!b.text.contains("Жаль."));
    assert!(b.text.contains("-- who is left"));
    // the way that is left is the line itself now, and is chosen
    b.frame(Vec::new());
    assert_eq!(b.view.chosen, gz_luadata::path::path("lines[1]").unwrap());
    // one step takes it back, one brings it again
    let without = b.text.clone();
    assert!(gz_ui::code::history(&b.ctx, SALT, &mut b.text, false));
    assert_eq!(b.text, STORY);
    assert!(gz_ui::code::history(&b.ctx, SALT, &mut b.text, true));
    assert_eq!(b.text, without);
}

/// Presses down the column of the form's values, a letter after each: every field that takes it
/// changes its own value and leaves the file one that reads.
#[test]
fn a_field_of_the_form_writes_its_own_value() {
    let mut changed = Vec::new();
    for y in (40..860).step_by(12) {
        let mut b = Bench::new(STORY);
        b.view.choose("lines[0]");
        b.frame(Vec::new());
        b.click(Pos2::new(1270.0, y as f32));
        b.frame(vec![Event::Text("Z".to_owned())]);
        b.frame(Vec::new());
        if b.text == STORY {
            continue;
        }
        gz_luadata::LuaDoc::parse(&b.text).unwrap();
        let other = |(a, b): &(&str, &str)| a != b;
        let lines: Vec<_> = STORY.lines().zip(b.text.lines()).filter(other).collect();
        assert!(lines.len() <= 1, "{lines:?}");
        changed.push(b.text);
    }
    assert!(
        changed.iter().any(|text| text.contains("мёртв.Z\"") || text.contains("мёZ")),
        "{}",
        changed.len()
    );
    assert!(changed.iter().any(|text| text.contains('Z') && text.contains("Он мёртв.")), "{}", changed.len());
}

#[test]
fn a_line_of_the_text_chooses_its_card() {
    let mut b = Bench::new(STORY);
    let (ctx, text) = (b.ctx.clone(), b.text.clone());
    b.view.go(&ctx, &text, hash(&text), 10);
    assert_eq!(b.view.chosen, gz_luadata::path::path("lines[1][1]").unwrap());
    b.view.go(&ctx, &text, hash(&text), 1);
    assert!(b.view.chosen.is_empty());
}

#[test]
fn a_text_that_does_not_read_says_so_and_keeps_the_card() {
    let mut b = Bench::new(STORY);
    b.view.choose("dead");
    b.frame(Vec::new());
    b.text = STORY.replace("lines = {", "lines = ");
    b.frame(Vec::new());
    let state = b.view.state(&b.ctx, &b.text, hash(&b.text));
    assert!(state["error"].as_str().is_some_and(|e| !e.is_empty()));
    b.text = STORY.to_owned();
    b.frame(Vec::new());
    assert_eq!(b.view.chosen, gz_luadata::path::path("dead").unwrap());
}
