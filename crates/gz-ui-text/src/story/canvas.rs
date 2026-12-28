//! The cards of a story and the ways between them, drawn: pan by a drag, zoom at the pointer by the
//! wheel, a click chooses a card, the right button has what can be done with it.

use egui::{Align2, CornerRadius, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui, Vec2, pos2, vec2};
use gz_base::Problem;
use gz_characters::story::{edit, graph};
use gz_luadata::Seg;
use gz_ui::{Font, Icon, MenuItem, Palette, Tx, icons, menu_item, palette, text};

use super::{Act, CARD_W, GLYPH, Ink, PAD, Seen, StoryView, Todo};

/// The canvas is never narrower.
pub const MIN_W: f32 = 320.0;
const ZOOM: std::ops::RangeInclusive<f32> = 0.3..=1.6;
/// The smallest letters worth drawing.
const LEAST: f32 = 4.5;
const MARGIN: f32 = 28.0;
/// Where the ways come in and go out, from the top of a card.
const PORT: f32 = 20.0;

/// What the canvas asks of the tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    /// The text beside the graph, at this line.
    ShowText(u32),
    /// Another card is chosen: the line it begins on.
    Chosen(u32),
}

/// What part of the graph is seen.
pub struct View {
    zoom: f32,
    /// The point of the graph at the top left of the canvas.
    at: Vec2,
    rect: Rect,
    framed: bool,
    /// Where the menu came up.
    menu: Pos2,
}

impl Default for View {
    fn default() -> Self {
        Self { zoom: 1.0, at: Vec2::splat(-MARGIN), rect: Rect::ZERO, framed: false, menu: Pos2::ZERO }
    }
}

impl View {
    pub fn zoom(&self) -> f32 {
        self.zoom
    }

    fn point(&self, at: [f32; 2]) -> Pos2 {
        self.rect.min + (vec2(at[0], at[1]) - self.at) * self.zoom
    }

    /// Where a card is on the screen.
    pub fn place(&self, card: &graph::Card) -> Rect {
        Rect::from_min_size(self.point(card.at), vec2(card.size[0], card.size[1]) * self.zoom)
    }

    /// All of the graph, no smaller than `least`; what does not fit then goes on to the right and
    /// down.
    fn frame(&mut self, size: [f32; 2], least: f32) {
        let room = self.rect.size() - Vec2::splat(MARGIN * 2.0);
        let fits = (room.x / size[0].max(1.0)).min(room.y / size[1].max(1.0));
        self.zoom = fits.clamp(least, 1.0);
        self.at = Vec2::splat(-MARGIN / self.zoom);
    }

    fn reveal(&mut self, card: &graph::Card) {
        let place = self.place(card);
        if self.rect.shrink(8.0).contains_rect(place) {
            return;
        }
        let half = self.rect.size() * 0.5 / self.zoom;
        let middle = vec2(card.at[0] + card.size[0] * 0.5, card.at[1] + card.size[1].min(half.y) * 0.5);
        self.at = middle - half;
    }
}

impl StoryView {
    pub(super) fn draw_canvas(
        &mut self,
        ui: &mut Ui,
        rect: Rect,
        problems: &[Problem],
        read_only: bool,
        out: &mut Option<Act>,
    ) -> Option<Ask> {
        let ctx = ui.ctx().clone();
        let p = palette(&ctx);
        let Some(seen) = &self.seen else { return None };
        self.view.rect = rect;
        if !std::mem::replace(&mut self.view.framed, true) {
            self.view.frame(seen.graph.size, 0.75);
        }
        let doc = seen.doc.text();
        match self.todo.take() {
            Some(Todo::FrameAll) => self.view.frame(seen.graph.size, *ZOOM.start()),
            Some(Todo::Remove) if !read_only && !self.chosen.is_empty() => {
                *out = Some(Act::Cards(edit::remove(doc, &self.chosen)));
            }
            _ => {}
        }
        let chosen = seen.graph.cards.iter().position(|card| card.path == self.chosen);
        if std::mem::take(&mut self.reveal)
            && let Some(chosen) = chosen
        {
            self.view.reveal(&seen.graph.cards[chosen]);
        }

        let painter = ui.painter_at(rect);
        painter.rect_filled(rect, CornerRadius::ZERO, p.canvas);
        let id = ui.scope_id().with("gz-ui-text.story.canvas");
        let resp = ui.interact(rect, id, Sense::click_and_drag());
        if resp.dragged() {
            self.view.at -= resp.drag_delta() / self.view.zoom;
        }
        let pointer = resp.hover_pos();
        if let Some(pointer) = pointer {
            let wheel: f32 = ctx.input(|i| {
                let turned = |e: &egui::Event| match e {
                    egui::Event::MouseWheel { delta, .. } => delta.y,
                    _ => 0.0,
                };
                i.events.iter().map(turned).sum()
            });
            if wheel != 0.0 {
                let under = self.view.at + (pointer - rect.min) / self.view.zoom;
                let step = if wheel > 0.0 { 1.15 } else { 1.0 / 1.15 };
                self.view.zoom = (self.view.zoom * step).clamp(*ZOOM.start(), *ZOOM.end());
                self.view.at = under - (pointer - rect.min) / self.view.zoom;
            }
        }
        let hot = pointer
            .and_then(|at| seen.graph.cards.iter().position(|card| self.view.place(card).contains(at)));
        let menu = id.with("menu");
        let mut chose = None;
        if (resp.clicked() || resp.secondary_clicked())
            && let Some(hot) = hot
        {
            self.chosen = seen.graph.cards[hot].path.clone();
            chose = seen.doc.span(&self.chosen).map(|span| Ask::Chosen(span.line));
        }
        if resp.secondary_clicked() && hot.is_some() {
            self.view.menu = pointer.unwrap_or(rect.min);
            egui::Popup::open_id(&ctx, menu);
        }

        for fork in &seen.graph.forks {
            draw_fork(&painter, &p, &self.view, &seen.graph, fork);
        }
        for (i, card) in seen.graph.cards.iter().enumerate() {
            let place = self.view.place(card);
            if !place.expand(4.0).intersects(rect) {
                continue;
            }
            let stroke = match Self::tone_of(seen, problems, i) {
                _ if card.path == self.chosen => Stroke::new(2.0, p.accent_bright),
                Some(tone) => Stroke::new(1.5, p.tone(tone)),
                None if hot == Some(i) => Stroke::new(1.0, p.border_strong),
                None => Stroke::new(1.0, p.border),
            };
            draw_card(&painter, &p, &self.view, seen, i, place, stroke);
            if let Some(tone) = Self::tone_of(seen, problems, i) {
                let mark = Rect::from_center_size(place.right_top() + vec2(-4.0, 4.0), Vec2::splat(14.0));
                painter.circle_filled(mark.center(), 9.0, p.canvas);
                icons::draw(&painter, gz_ui::state::tone_icon(tone), mark, p.tone(tone));
            }
            if gz_ui::audit::wanted(&ctx) {
                let says: Vec<String> = seen.rows[i].iter().map(|row| row.lines.join(" ")).collect();
                gz_ui::audit::control(&ctx, &says.join(" | "), true, None, None, place.intersect(rect));
            }
        }

        self.draw_menu(ui, menu, read_only, out).or(chose)
    }

    fn draw_menu(&self, ui: &Ui, id: egui::Id, read_only: bool, out: &mut Option<Act>) -> Option<Ask> {
        let seen = self.seen.as_ref()?;
        let text = seen.doc.text();
        let start = self.chosen.is_empty();
        let listed = matches!(self.chosen.first(), Some(Seg::Key(key)) if key == "lines");
        let anchor = Rect::from_min_size(self.view.menu, Vec2::ZERO);
        let mut ask = None;
        gz_ui::menu::menu_popup(ui.ctx(), id, anchor, ui.layer_id(), |ui| {
            let on = |enabled: bool, icon| MenuItem {
                icon,
                enabled: enabled && !read_only,
                ..MenuItem::default()
            };
            let mut act = |changed| *out = Some(Act::Cards(changed));
            if start {
                if menu_item(ui, "Add the First Line", on(!seen.story.has("lines"), Icon::Plus)) {
                    act(edit::first(text));
                }
            } else {
                if menu_item(ui, "Add a Line After It", on(listed, Icon::Plus)) {
                    act(edit::after(text, &self.chosen));
                }
                if menu_item(ui, "Add Another Way", on(true, Icon::Flow)) {
                    act(edit::way(text, &self.chosen));
                }
                if menu_item(ui, "Add a Line Only After It", on(listed, Icon::Flow)) {
                    act(edit::branch(text, &self.chosen));
                }
                ui.separator();
                if menu_item(ui, "Move Earlier", on(true, Icon::MoveUp)) {
                    act(edit::shift(text, &self.chosen, -1));
                }
                if menu_item(ui, "Move Later", on(true, Icon::MoveDown)) {
                    act(edit::shift(text, &self.chosen, 1));
                }
                ui.separator();
            }
            if menu_item(ui, "Show in the Text", MenuItem { icon: Icon::FileText, ..MenuItem::default() }) {
                ask = self.line().map(Ask::ShowText);
            }
            if !start {
                let delete = MenuItem { keys: "Delete", danger: true, ..on(true, Icon::Delete) };
                if menu_item(ui, "Delete", delete) {
                    act(edit::remove(text, &self.chosen));
                }
            }
        });
        ask
    }
}

fn draw_card(
    painter: &egui::Painter,
    p: &Palette,
    view: &View,
    seen: &Seen,
    i: usize,
    place: Rect,
    stroke: Stroke,
) {
    let card = &seen.graph.cards[i];
    let z = view.zoom;
    let corner = CornerRadius::same((6.0 * z).round() as u8);
    painter.rect(place, corner, p.raised, stroke, StrokeKind::Outside);
    let family = match card.turn {
        _ if card.is_start() => p.accent_bright,
        Some(turn) if edit::of_anybody(turn) => p.warning,
        Some(_) => p.success,
        None => p.border_strong,
    };
    let bar = Rect::from_min_size(place.min + vec2(0.0, 6.0) * z, vec2(3.0, card.size[1] - 12.0) * z);
    painter.rect_filled(bar, CornerRadius::same(1), family);
    let mut y = place.min.y + PAD * z;
    for row in &seen.rows[i] {
        let color = match row.ink {
            Ink::Text => p.text,
            Ink::Muted => p.text_secondary,
            Ink::Accent => p.accent_bright,
        };
        let line = row.font.line() * z;
        let mut x = place.min.x + PAD * z;
        if row.icon != Icon::None {
            let glyph = Rect::from_center_size(pos2(x + 6.0 * z, y + line * 0.5), Vec2::splat(12.0 * z));
            icons::draw(painter, row.icon, glyph, if row.ink == Ink::Accent { color } else { p.text_muted });
            x += GLYPH * z;
        }
        let size = row.font.size() * z;
        for said in &row.lines {
            if size >= LEAST {
                painter.text(pos2(x, y + line * 0.5), Align2::LEFT_CENTER, said, row.font.at(size), color); // ui-text: resolved with the row
            }
            y += line;
        }
        y += 4.0 * z;
    }
}

/// The ways from some cards to others: through one point when there are several of either.
fn draw_fork(painter: &egui::Painter, p: &Palette, view: &View, graph: &graph::Graph, fork: &graph::Fork) {
    let cards = |all: &[usize]| all.iter().map(|i| &graph.cards[*i]).collect::<Vec<_>>();
    let (from, to) = (cards(&fork.from), cards(&fork.to));
    let (Some(first), false) = (to.first(), from.is_empty()) else { return };
    let stroke = Stroke::new((1.5 * view.zoom).max(1.0), p.wire_base);
    let out = |card: &graph::Card| [card.at[0] + CARD_W, card.at[1] + PORT];
    let into = |card: &graph::Card| [card.at[0], card.at[1] + PORT];
    let knot = [first.at[0] - graph::COLUMN * 0.5, first.at[1] + PORT];
    let curve = |a: [f32; 2], b: [f32; 2]| {
        let (a, b) = (view.point(a), view.point(b));
        let bend = vec2((b.x - a.x).abs().max(8.0) * 0.5, 0.0);
        painter.add(Shape::CubicBezier(egui::epaint::CubicBezierShape::from_points_stroke(
            [a, a + bend, b - bend, b],
            false,
            egui::Color32::TRANSPARENT,
            stroke,
        )));
    };
    if let ([one], [other]) = (from.as_slice(), to.as_slice()) {
        curve(out(one), into(other));
    } else {
        for card in &from {
            curve(out(card), knot);
        }
        for card in &to {
            curve(knot, into(card));
        }
        painter.circle_filled(view.point(knot), 3.0 * view.zoom, p.wire_base);
    }
    for card in &to {
        let tip = view.point(into(card));
        let side = 5.0 * view.zoom;
        let points = vec![tip, tip + vec2(-side, -side * 0.7), tip + vec2(-side, side * 0.7)];
        painter.add(Shape::convex_polygon(points, p.wire_base, Stroke::NONE));
    }
    let size = Font::Small.size() * view.zoom;
    if fork.otherwise && size >= LEAST {
        let at = view.point([first.at[0], first.at[1] - 10.0]);
        let said = Tx::ui_in("story", "when none of the ways fits");
        text::paint(
            painter,
            &Font::Small.at(size),
            at,
            Align2::LEFT_CENTER,
            p.text_muted,
            said,
            None,
            text::Clip::End,
        );
    }
}
