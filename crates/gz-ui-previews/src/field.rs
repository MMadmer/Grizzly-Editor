//! A row's field made from a key of `gz-media`'s tables (`gz_media::fields`): a pick list for its
//! words, a text field for a number or a text, the default as the field's hint. The Sound tab and
//! the Mixer draw their rows with it.

use egui::Ui;
use gz_luadata::Value;
use gz_media::fields::{Field, Ty};
use gz_ui::grid::{format_number, parse_number};
use gz_ui::text::{self, Clip};
use gz_ui::{Combo, Font, PickItem, PickList, Tx, palette};
use rustc_hash::FxHashMap;

/// A number's field, pt.
const NUMBER_W: f32 = 140.0;
const UNIT_W: f32 = 22.0;

/// The fields being typed: the row's salt and its text.
pub type Typing = FxHashMap<String, String>;

/// A value of the file as the window writes it in a field.
#[must_use]
pub fn shown(v: &Value) -> String {
    match v {
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => format_number(*n, 4),
        Value::String(s) => s.to_string(),
        Value::Table(t) => t.arr.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(", "),
        Value::Nil => String::new(),
    }
}

/// The words of a word list, each once, in its order.
#[must_use]
pub fn words(list: &[(&'static str, u32)]) -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for (w, _) in list {
        if !out.contains(w) {
            out.push(w);
        }
    }
    out
}

/// The value written for a typed text, or `None` to take the key out; `Err` for a text the key
/// does not take.
pub(crate) fn typed_value(f: &Field, typed: &str) -> Result<Option<Value>, ()> {
    let t = typed.trim();
    if t.is_empty() {
        return Ok(None);
    }
    match f.ty {
        Ty::Number { min, max } => parse_number(t).map(|v| Some(Value::from(v.clamp(min, max)))).ok_or(()),
        Ty::Integer { min, max } => {
            parse_number(t).map(|v| Some(Value::from((v.round() as i64).clamp(min, max) as f64))).ok_or(())
        }
        Ty::GameName => Ok(Some(Value::from(t.replace('/', "\\")))),
        _ => Ok(Some(Value::from(t))),
    }
}

/// The field of a key: `now` is what the file says (empty: nothing), `hint` what the key left out
/// is, `more` the words of the module's own a word list offers after its own. `salt` tells the rows
/// of a tab apart. Returns the value to write, or `Some(None)` to take the key out.
pub fn edit(
    ui: &mut Ui,
    salt: &str,
    f: &Field,
    now: &str,
    hint: &str,
    more: &[String],
    typing: &mut Typing,
) -> Option<Option<Value>> {
    if let Ty::Words(list) | Ty::WordSet(list) = f.ty {
        let mut all: Vec<&str> = words(list);
        all.extend(more.iter().map(String::as_str));
        let items: Vec<PickItem> = all.iter().map(|w| PickItem::new(*w, Tx::raw(*w))).collect();
        // a default that is no word of the list is a sentence of the editor's
        let shown_tx = match (now.is_empty(), all.contains(&hint)) {
            (true, false) => Tx::ui(hint.to_owned()),
            (true, true) => Tx::raw(hint),
            (false, _) => Tx::raw(now),
        };
        let picked = Combo::new(("gz-ui-previews.words", salt), shown_tx)
            .placeholder(now.is_empty())
            .show(ui, PickList::new(("gz-ui-previews.words_list", salt), &items).current(now));
        return picked.and_then(|i| all.get(i)).map(|w| Some(Value::from(*w)));
    }
    let id = egui::Id::unique(("gz-ui-previews.field", salt));
    let focused = ui.ctx().memory(|m| m.has_focus(id));
    let mut typed = typing.get(salt).filter(|_| focused).cloned().unwrap_or_else(|| now.to_owned());
    // a number is short: its field is too, its unit right after it
    let room = (ui.available_width() - if f.unit.is_empty() { 0.0 } else { UNIT_W }).max(40.0);
    let width =
        if matches!(f.ty, Ty::Number { .. } | Ty::Integer { .. }) { room.min(NUMBER_W) } else { room };
    let resp = gz_ui::form::hint_field(ui, id, &mut typed, Tx::raw(hint), width);
    if !f.unit.is_empty() {
        let p = palette(ui.ctx());
        text::label(ui, Tx::ui(f.unit), Font::Body, p.text_muted, Clip::End);
    }
    if resp.lost_focus() {
        typing.remove(salt);
        return (typed.trim() != now).then(|| typed_value(f, &typed).ok()).flatten();
    }
    if resp.has_focus() {
        typing.insert(salt.to_owned(), typed);
    }
    None
}
