//! The sound event (`*.sndevent`, `sndevent = 1`): the sound of a thing that changes while it
//! sounds - loops laid over one another by the thing's numbers, and sounds of its moments. It has
//! no source: it is made of sounds that have assets of their own. What the game leaves out of an
//! event is an error at the row it is about (`M122`).

use gz_base::Severity;
use gz_luadata::{Seg, Value};

use crate::fields::{EVENT, EVENT_VARY};
use crate::read::{self, Cx, Issue};

/// What the game leaves out of an event: a layer or a moment that says too little to be played.
pub const LEFT_OUT: &str = "M122";

/// How many layers of an event the game plays: the first ones.
pub const LAYERS: usize = 8;

/// What the editor asks of a sound event: its name, its bus and the sounds it is made of.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SoundEvent {
    pub name: Option<String>,
    /// The bus of the game's mix all its sounds go to, as written.
    pub bus: Option<String>,
    /// Every sound it names, with the place that names it.
    pub sounds: Vec<(Vec<Seg>, String)>,
}

impl SoundEvent {
    #[must_use]
    pub fn from_value(v: &Value) -> (Self, Vec<Issue>) {
        let mut cx = Cx::default();
        let mut event = SoundEvent {
            name: read::text(&mut cx, v, "name"),
            bus: read::text(&mut cx, v, "bus").filter(|s| !s.trim().is_empty()),
            sounds: Vec::new(),
        };
        for key in ["min_distance", "max_distance", "ai_distance"] {
            read::number(&mut cx, v, EVENT, key);
        }
        settles(&mut cx, v);

        let layers = read::list(&mut cx, v, "layers");
        for (i, row) in layers.iter().enumerate() {
            cx.within(&[Seg::key("layers"), Seg::Index(i)], |cx| event.layer(cx, row));
        }
        if layers.len() > LAYERS {
            cx.within(&[Seg::key("layers"), Seg::Index(LAYERS)], |cx| {
                left_out(
                    cx,
                    format!("the game plays the first {LAYERS} layers, and there are {}", layers.len()),
                );
            });
        }
        for (i, row) in read::list(&mut cx, v, "moments").iter().enumerate() {
            cx.within(&[Seg::key("moments"), Seg::Index(i)], |cx| event.moment(cx, row));
        }
        (event, cx.issues)
    }

    /// Takes a sound the event names; whether it is one.
    fn sound(&mut self, path: Vec<Seg>, name: &str) -> bool {
        let named = !name.trim().is_empty();
        if named {
            self.sounds.push((path, name.to_owned()));
        }
        named
    }

    fn layer(&mut self, cx: &mut Cx, row: &Value) {
        let named = read::text(cx, row, "sound").is_some_and(|name| self.sound(cx.at("sound"), &name));
        if !named {
            left_out(cx, "a layer names its `sound`: the game leaves this one out");
        }
        if read::text(cx, row, "start").is_some_and(|s| s != "random") {
            cx.bad("start", "'start' takes \"random\"; left out, the loop begins at its beginning");
        }
        shape(cx, row);
    }

    fn moment(&mut self, cx: &mut Cx, row: &Value) {
        let when = read::text(cx, row, "when").is_some_and(|w| !w.trim().is_empty());
        let mut named = read::text(cx, row, "sound").is_some_and(|name| self.sound(cx.at("sound"), &name));
        for (i, item) in read::list(cx, row, "sounds").iter().enumerate() {
            let mut path = cx.at("sounds");
            path.push(Seg::Index(i));
            match item.as_str() {
                Some(name) => named |= self.sound(path, name),
                None => cx.issues.push(Issue::new(
                    read::BAD_VALUE,
                    Severity::Error,
                    path,
                    "'sounds' takes a list of sound names",
                )),
            }
        }
        if !when || !named {
            left_out(
                cx,
                "a moment says `when` it is and names a `sound` or `sounds`: the game leaves this one out",
            );
        }
        match row.get("vary") {
            None => {}
            Some(vary) if vary.is_table() => cx.within(&[Seg::key("vary")], |cx| {
                for f in EVENT_VARY {
                    read::number(cx, vary, EVENT_VARY, f.key);
                }
            }),
            Some(_) => cx.bad("vary", "'vary' takes a table: { pitch = 0.04, level = 2 }"),
        }
        shape(cx, row);
    }
}

fn left_out(cx: &mut Cx, message: impl Into<String>) {
    let path = cx.path.clone();
    cx.issues.push(Issue::new(LEFT_OUT, Severity::Error, path, message));
}

fn settles(cx: &mut Cx, v: &Value) {
    let seconds = |x: &Value| x.as_number().is_some_and(|n| n.is_finite() && n >= 0.0);
    let Some(raw) = v.get("settles") else { return };
    if raw.is_table() && raw.arr().is_empty() {
        cx.within(&[Seg::key("settles")], |cx| {
            for (number, x) in raw.fields() {
                if !seconds(x) {
                    cx.bad(number, format!("'{number}' takes seconds, 0 or more"));
                }
            }
        });
    } else if !seconds(raw) {
        cx.bad("settles", "'settles' takes seconds, 0 or more, or a table of them by number: { rpm = 0.1 }");
    }
}

/// What a layer and a moment both say: how their loudness and speed follow the numbers.
fn shape(cx: &mut Cx, row: &Value) {
    followed(cx, row, "fade", "{ by = \"rpm\", from = { a, b }, to = { c, d } }", |cx, fade| {
        if fade.get("from").is_none() && fade.get("to").is_none() {
            left_out(cx, "a fade says `from`, `to` or both: this one changes nothing");
        }
        for key in ["from", "to"] {
            if read::numbers::<2>(cx, fade, key).is_some_and(|[a, b]| a > b) {
                cx.bad(key, format!("'{key}' goes upwards: {{ a, b }} with a no more than b"));
            }
        }
    });
    for key in ["gain", "pitch"] {
        match row.get(key).map(Value::as_number) {
            Some(Some(n)) if !n.is_finite() || n < 0.0 => {
                cx.bad(key, format!("'{key}' takes a number, 0 or more, or a curve"));
            }
            Some(None) => followed(cx, row, key, "{ by = \"rpm\", { 800, 1 }, { 4500, 1.8 } }", curve),
            _ => {}
        }
    }
}

fn curve(cx: &mut Cx, curve: &Value) {
    if curve.arr().is_empty() {
        left_out(cx, "a curve has a point or more, { number, value }: this one changes nothing");
    }
    for (i, point) in curve.arr().iter().enumerate() {
        let told = match point.arr() {
            [x, y] => x.as_number().zip(y.as_number()),
            _ => None,
        };
        if told.is_none_or(|(x, y)| !x.is_finite() || !y.is_finite() || y < 0.0) {
            let mut path = cx.path.clone();
            path.push(Seg::Index(i));
            cx.issues.push(Issue::new(
                read::BAD_VALUE,
                Severity::Error,
                path,
                "a point of a curve takes two numbers, { number, value }, the value 0 or more",
            ));
        }
    }
}

/// The rows of a key that takes one table with `by` or a list of them, each given to `each` at
/// its place.
fn followed(cx: &mut Cx, row: &Value, key: &str, form: &str, each: impl Fn(&mut Cx, &Value)) {
    let Some(raw) = row.get(key) else { return };
    let by = |v: &Value| v.get("by").and_then(Value::as_str).is_some_and(|s| !s.trim().is_empty());
    if raw.is_table() && by(raw) {
        cx.within(&[Seg::key(key)], |cx| each(cx, raw));
    } else if raw.is_table() && raw.fields().is_empty() && !raw.arr().is_empty() && raw.arr().iter().all(by) {
        for (i, one) in raw.arr().iter().enumerate() {
            cx.within(&[Seg::key(key), Seg::Index(i)], |cx| each(cx, one));
        }
    } else {
        cx.bad(key, format!("'{key}' names the number it follows: {form}, or a list of them"));
    }
}
