//! Widgets the kit lacks, local to this crate until a second surface wants them
//! (docs/UI_DESIGN.md, section 4).

use egui::{
    Align, Align2, Context, CornerRadius, EventFilter, Id, Key, Layout, Modifiers, Painter, Rect, ScrollArea,
    Sense, Stroke, StrokeKind, Ui, UiBuilder, Vec2, WidgetInfo, pos2,
};
use gz_ui::text::{self, Clip};
use gz_ui::{Font, TipExt, Tx, audit, metrics, palette};

/// A pane: its padding, its fill, and a vertical scroll when `scroll`.
pub fn pane<R>(
    ui: &mut Ui,
    rect: Rect,
    salt: &str,
    canvas: bool,
    scroll: bool,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    if canvas {
        let p = palette(ui.ctx());
        ui.painter().rect_filled(rect, CornerRadius::ZERO, p.canvas);
    }
    let mut child = ui.new_child(
        UiBuilder::new().id_salt(salt).max_rect(rect.shrink(8.0)).layout(Layout::top_down(Align::Min)),
    );
    if scroll {
        ScrollArea::vertical().id_salt(salt).auto_shrink([false, false]).show(&mut child, add).inner
    } else {
        add(&mut child)
    }
}

/// A preview's title (Title type, ellipsized) and its facts under it (Small, muted).
pub fn local_heading(ui: &mut Ui, title: Tx<'_>, title_clip: Clip, facts: &[(Tx<'_>, Clip)]) {
    let p = palette(ui.ctx());
    text::label(ui, title, Font::Title, p.text, title_clip);
    for (line, clip) in facts {
        if !line.is_empty() {
            text::label(ui, line, Font::Small, p.text_muted, *clip);
        }
    }
}

/// Facts in one line, each in the window's language, joined with a middle dot: a status line.
/// The pieces are translated here, so the line is shown as it is.
#[must_use]
pub fn local_facts(ctx: &Context, parts: &[Tx<'_>]) -> Tx<'static> {
    let shown: Vec<String> = parts.iter().filter(|t| !t.is_empty()).map(|t| t.text(ctx)).collect();
    Tx::raw(shown.join(" \u{b7} "))
}

/// A muted line of Small text at the left and another at the right of one row: a timeline's
/// first and last frame, a curve's two ends.
pub fn local_ends(ui: &mut Ui, left: Tx<'_>, right: Tx<'_>) {
    let p = palette(ui.ctx());
    let h = Font::Small.line();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), h), Sense::hover());
    if ui.is_rect_visible(rect) {
        let font = Font::Small.id();
        let half = Some((rect.width() * 0.5 - 4.0).max(0.0));
        text::paint(
            ui.painter(),
            &font,
            rect.left_center(),
            Align2::LEFT_CENTER,
            p.text_muted,
            left,
            half,
            Clip::End,
        );
        text::paint(
            ui.painter(),
            &font,
            rect.right_center(),
            Align2::RIGHT_CENTER,
            p.text_muted,
            right,
            half,
            Clip::End,
        );
    }
}

/// A 2 pt line of the value colour across a rect: the swatch's and the timeline's frame.
pub fn local_frame(painter: &Painter, rect: Rect, color: egui::Color32, radius: u8) {
    painter.rect_stroke(
        rect,
        CornerRadius::same(radius),
        egui::Stroke::new(1.0, color),
        egui::StrokeKind::Inside,
    );
}

/// The wheel's turn this frame in notches (a line is one, 50 points one, a page ten): what a
/// canvas zooms by. Positive turns away from the author.
#[must_use]
pub fn local_wheel(ui: &Ui) -> f32 {
    ui.input(|i| {
        i.raw
            .events
            .iter()
            .map(|e| match e {
                egui::Event::MouseWheel { unit, delta, .. } => match unit {
                    egui::MouseWheelUnit::Line => delta.y,
                    egui::MouseWheelUnit::Point => delta.y / 50.0,
                    egui::MouseWheelUnit::Page => delta.y * 10.0,
                },
                _ => 0.0,
            })
            .sum()
    })
}

/// What a fader is and what it moves over.
pub struct Fader<'a> {
    /// What it sets, for the audit and a screen reader.
    pub label: Tx<'a>,
    pub tip: Tx<'a>,
    /// The values at its two ends.
    pub range: (f64, f64),
    /// The value that changes nothing: marked on the track, and the knob holds on to it.
    pub rest: f64,
    /// What a move is rounded to, and what an arrow key moves by.
    pub step: f64,
    /// The value is one the thing gets, not one of its own.
    pub dim: bool,
}

impl Fader<'_> {
    /// Where on the track a value stands: 0 at the left end, 1 at the right.
    fn share(&self, value: f64) -> f64 {
        let (lo, hi) = self.range;
        (value.clamp(lo, hi) - lo) / (hi - lo)
    }

    /// The value a place on the track stands for.
    fn value(&self, share: f64) -> f64 {
        let (lo, hi) = self.range;
        self.rounded(lo + (hi - lo) * share.clamp(0.0, 1.0))
    }

    fn rounded(&self, value: f64) -> f64 {
        ((value / self.step).round() * self.step).clamp(self.range.0, self.range.1)
    }
}

/// The fader's knob, pt.
const KNOB: Vec2 = Vec2::new(8.0, 16.0);
/// How near the resting value the knob is held by it, pt.
const HOLD: f32 = 3.0;

/// A horizontal fader as wide as the room it is given: a press or a drag puts the knob under the
/// pointer, the left and right arrows move it by a step while it has the keyboard. Returns the value
/// it was moved to.
pub fn local_fader(ui: &mut Ui, id: Id, value: f64, f: &Fader<'_>) -> Option<f64> {
    let ctx = ui.ctx().clone();
    let p = palette(&ctx);
    let size = Vec2::new(ui.available_width().max(KNOB.x * 3.0), metrics::FRAME);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let resp = ui.interact(rect, id, Sense::click_and_drag());
    let (from, to) = (rect.min.x + KNOB.x * 0.5, rect.max.x - KNOB.x * 0.5);
    let x_of = |v: f64| from + (to - from) * f.share(v) as f32;

    let mut moved = None;
    if resp.is_pointer_button_down_on()
        && ctx.input(|i| i.pointer.primary_down())
        && let Some(at) = resp.interact_pointer_pos()
    {
        resp.request_focus();
        moved = Some(if (at.x - x_of(f.rest)).abs() <= HOLD {
            f.rest
        } else {
            f.value(f64::from((at.x - from) / (to - from)))
        });
    } else if resp.has_focus() {
        let arrows = EventFilter { horizontal_arrows: true, ..EventFilter::default() };
        ctx.memory_mut(|m| m.set_focus_lock_filter(id, arrows));
        let steps = ctx.input_mut(|i| {
            let mut pressed = |key| i.count_and_consume_key(Modifiers::NONE, key) as f64;
            pressed(Key::ArrowRight) - pressed(Key::ArrowLeft)
        });
        if steps != 0.0 {
            moved = Some(f.rounded(value + steps * f.step));
        }
    }
    let moved = moved.filter(|v| *v != value);
    let shown = moved.unwrap_or(value);

    let label = f.label.text(&ctx);
    resp.widget_info(|| WidgetInfo::slider(true, shown, &label));
    audit::control(&ctx, &label, true, None, None, rect);
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let cy = rect.center().y;
        let bar =
            |x0: f32, x1: f32| Rect::from_min_max(pos2(x0.min(x1), cy - 2.0), pos2(x0.max(x1), cy + 2.0));
        let (x, rest) = (x_of(shown), x_of(f.rest));
        painter.rect_filled(bar(from, to), CornerRadius::same(2), p.inset);
        painter.rect_filled(bar(rest, x), CornerRadius::ZERO, if f.dim { p.border_strong } else { p.accent });
        painter.vline(rest, cy - 6.0..=cy + 6.0, Stroke::new(1.0, p.border_strong));
        let knob = Rect::from_center_size(pos2(x, cy), KNOB);
        let fill = if resp.hovered() || resp.is_pointer_button_down_on() {
            p.text
        } else if f.dim {
            p.text_disabled
        } else {
            p.text_secondary
        };
        painter.rect_filled(knob, CornerRadius::same(2), fill);
        if resp.has_focus() {
            painter.rect_stroke(
                knob.expand(2.0),
                CornerRadius::same(3),
                Stroke::new(metrics::FOCUS_RING, p.accent_bright),
                StrokeKind::Outside,
            );
        }
    }
    let _ = resp.tip(&f.tip);
    moved
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_fader_goes_from_end_to_end_in_steps() {
        let f = Fader {
            label: Tx::raw("Volume"),
            tip: Tx::EMPTY,
            range: (-60.0, 12.0),
            rest: 0.0,
            step: 0.5,
            dim: false,
        };
        assert_eq!((f.value(0.0), f.value(1.0), f.value(7.0)), (-60.0, 12.0, 12.0));
        assert_eq!(f.value(0.504), -23.5);
        assert!((f.share(-24.0) - 0.5).abs() < 1e-9);
        assert_eq!((f.share(-90.0), f.share(30.0)), (0.0, 1.0));
        assert_eq!(f.rounded(-3.2), -3.0);
    }
}
