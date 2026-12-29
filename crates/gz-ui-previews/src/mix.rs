//! The Mixer: the `mix` tab (docs/UI_DESIGN.md, section 6, "Mixer").
//!
//! One sound mix of the module (`*.sndmix`): at the left Always - the buses' own volumes - and the
//! states the file describes, at the right the strips of the chosen one, a bus each in the tree of
//! the game's buses. A strip shows what the bus gets; it is written when it is moved, and Reset
//! takes its key out again. Play puts a sound through what the selected strip comes to
//! ([`crate::hear`]).
//!
//! It saves as it is edited: an edit ([`Edit`]) is laid over what was read at once, and written into
//! the file's own text when the mouse button is let go, the file read from the disk again first, so
//! a comment and another writer's change stay. A frame reads the [`Model`] of [`crate::mix_load`] and
//! nothing else: loads, decodes, checks and writes run on the pools.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

use egui::{
    Align, Align2, Context, CornerRadius, Id, Key, Layout, Rect, Role, ScrollArea, Sense, Ui, UiBuilder,
    Vec2, WidgetInfo, pos2,
};
use gz_app::{DocCx, Document, OpenRequest};
use gz_base::Problem;
use gz_editor::Editor;
use gz_fmt_sound::Pcm;
use gz_luadata::Value;
use gz_media::fields::{Field, MIX_BUS, MIX_DUCK, MIX_LIMIT, Ty};
use gz_media::mix::{self, BaseRow, GAME_STATES, Level, MAX_BUSES, StateRow};
use gz_media::sound::FreeSound;
use gz_project::asset_kind::MediaKind;
use gz_ui::grid::{Grid, chips, format_number, number};
use gz_ui::text::{self, Clip};
use gz_ui::{
    Answer, Asker, Button, Combo, ConfirmSpec, Font, Icon, Kind, MenuItem, NavRowSpec, PickItem, PickList,
    PropFlags, PropertyGrid, TipExt, Tone, Toolbar, Tx, audit, icon_button, icon_button_sized, menu_item,
    metrics, nav_row, palette, state, tr,
};
use parking_lot::Mutex;
use rustc_hash::FxHashSet;
use serde_json::{Map, json};

use crate::audio::Player;
use crate::field::{self, Typing, shown};
use crate::hear::{Levels, through};
use crate::local::{Fader, local_facts, local_fader, local_heading};
use crate::mix_load::{
    Edit, HIGHS, Loaded, Model, Row, VOLUME, load, starts_with, tone_of, worst, write_edits,
};
use crate::sound::{COLUMN_W, clock, follow_asset};
use crate::sound_pick;

/// pt (docs/UI_DESIGN.md, section 6).
const LIST_W: f32 = 200.0;
const LIST_MIN: f32 = 140.0;
const STRIPS_MIN: f32 = 420.0;
const STRIP_H: f32 = 30.0;
const NUMBER_W: f32 = 66.0;
const RESET_W: f32 = 22.0;
const GAP: f32 = 12.0;
/// How strongly a value the file does not say itself is drawn.
const DIM: f32 = 0.55;

/// The picker's place in the window's memory.
const PICKER: &str = "mix_sound";

/// Why nothing plays yet.
const NO_SOUND: &str = "Choose a sound to listen to first.";

const PICK: sound_pick::Words = sound_pick::Words {
    nothing: "Choose a sound to listen to",
    clears: false,
    tip: "A sound of the module or of the linked game: it plays through the selected strip.",
    empty: "There are no sounds: add a sound asset, or link the game.",
};
const PICK_READING: sound_pick::Words = sound_pick::Words { empty: "Reading the sounds...", ..PICK };

/// The call a script turns a state on with.
#[must_use]
pub fn call_of(state: &str) -> String {
    format!("level.set_sound_state(\"{state}\", 1)")
}

/// A typed name as a row of the file has it: what the game compares, with no blank in it.
fn row_name(typed: &str) -> String {
    let words: Vec<&str> = typed.split_whitespace().collect();
    mix::normal(&words.join("_").replace(['"', '\'', ',', ';', '=', '/', '\\', '[', ']'], ""))
}

// ---- the tab ---------------------------------------------------------------------------------------

/// The list a new row's name is being typed for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Naming {
    State,
    Ducking,
    Limits,
}

impl Naming {
    fn list(self) -> &'static str {
        match self {
            Naming::State => "states",
            Naming::Ducking => "ducking",
            Naming::Limits => "limits",
        }
    }
}

/// A row whose name is being typed.
struct NewRow {
    of: Naming,
    name: String,
    /// The keyboard is on its field.
    focused: bool,
}

impl NewRow {
    fn new(of: Naming) -> Self {
        Self { of, name: String::new(), focused: false }
    }
}

/// What the author did to a strip.
enum Act {
    Select,
    /// A key moved to a value, or taken out.
    Move(&'static str, Option<f64>),
    Remove,
}

/// A sound put through the levels of a strip.
struct Copied {
    levels: Levels,
    pcm: Arc<Pcm>,
    /// Turned down as a whole: it would have clipped.
    limited: bool,
}

/// What came of a request for a copy: the sound it was made of, decoded, and the copy.
type Made = (FreeSound, Result<(Arc<Pcm>, Copied), String>);

/// What is listened to.
#[derive(Default)]
struct Listening {
    sound: Option<FreeSound>,
    source: Option<Arc<Pcm>>,
    copy: Option<Copied>,
    inbox: Arc<Mutex<Option<Made>>>,
    making: bool,
    /// Play was pressed: the copy that comes starts from the beginning.
    start: bool,
}

impl Listening {
    /// Whether a copy is still being made; one that has come is played by the next frame.
    fn awaits(&self) -> bool {
        (self.making || self.start) && self.inbox.lock().is_none()
    }
}

/// The sounds to pick from, and the state of the files they were read at.
type SoundRows = (u64, Arc<Vec<FreeSound>>);

/// The Mixer tab.
pub struct MixDoc {
    editor: Arc<Editor>,
    /// Project-relative, `\`.
    rel: String,
    loaded: Option<Arc<Loaded>>,
    inbox: Arc<Mutex<Option<Arc<Loaded>>>>,
    reading: Arc<AtomicBool>,
    /// Moves when the asset changes on the disk.
    follow: Arc<AtomicU64>,
    follow_seen: u64,
    /// The edits the file read last does not hold, oldest first, each with the write that takes it
    /// there (0: none yet).
    edits: Vec<(u64, Edit)>,
    model: Option<Arc<Model>>,
    writes: u64,
    /// The last write that ended.
    written: Arc<AtomicU64>,
    /// Writes under way; they wait for one another.
    busy: Arc<AtomicUsize>,
    turn: Arc<tokio::sync::Mutex<()>>,
    /// The last write's failure; empty when all is well.
    status: Arc<Mutex<String>>,
    /// The chosen state by its name; `None` is Always.
    state: Option<String>,
    /// The selected strip's bus; `None` is Everything Else (in Always: the first strip).
    strip: Option<String>,
    naming: Option<NewRow>,
    /// A bus being added: its name and the bus it stands under.
    adding: Option<(String, String)>,
    /// The path whose removal was confirmed.
    remove: Arc<Mutex<Option<Vec<String>>>>,
    typing: Typing,
    /// The folds a problem has opened: they stay open when it is solved.
    unfolded: FxHashSet<String>,
    listening: Listening,
    sounds: Option<SoundRows>,
    sounds_in: Arc<Mutex<Option<SoundRows>>>,
    sounds_asked: Option<u64>,
    /// `preview.mix show=sound`: the list goes up at the next frame.
    pub open_sounds: bool,
    /// `preview.mix show=states`: so does the + of the states.
    pub open_states: bool,
    /// A view command that asks for no list: the one up goes.
    pub close_lists: bool,
}

fn states_menu() -> Id {
    Id::unique("gz-ui-previews.mix_states")
}

fn new_bus_field() -> Id {
    Id::unique("gz-ui-previews.mix_new_bus")
}

impl MixDoc {
    #[must_use]
    pub fn new(editor: &Arc<Editor>, rel: String) -> Self {
        let follow = follow_asset(editor, &rel, Arc::default());
        let mut doc = Self {
            editor: editor.clone(),
            rel,
            loaded: None,
            inbox: Arc::default(),
            reading: Arc::default(),
            follow,
            follow_seen: 0,
            edits: Vec::new(),
            model: None,
            writes: 0,
            written: Arc::default(),
            busy: Arc::default(),
            turn: Arc::default(),
            status: Arc::default(),
            state: None,
            strip: None,
            naming: None,
            adding: None,
            remove: Arc::default(),
            typing: Typing::default(),
            unfolded: FxHashSet::default(),
            listening: Listening::default(),
            sounds: None,
            sounds_in: Arc::default(),
            sounds_asked: None,
            open_sounds: false,
            open_states: false,
            close_lists: false,
        };
        doc.read();
        doc
    }

    #[must_use]
    pub fn rel(&self) -> &str {
        &self.rel
    }

    /// Whether a read, a write or a copy of the sound is under way.
    #[must_use]
    fn settling(&self) -> bool {
        self.reading.load(Ordering::Acquire)
            || self.inbox.lock().is_some()
            || self.busy.load(Ordering::Acquire) > 0
            || self.follow.load(Ordering::Acquire) != self.follow_seen
            || self.edits.iter().any(|(write, _)| *write == 0)
            || self.listening.awaits()
    }

    /// Whether the file is read and nothing is under way; with `sounds`, the sounds to pick from are
    /// read too.
    pub fn settled(&mut self, sounds: bool) -> bool {
        self.refresh();
        let listed = !sounds || self.sound_rows(false).is_some();
        listed && self.loaded.is_some() && !self.settling()
    }

    /// The file read again, off the UI thread.
    fn read(&mut self) {
        if self.reading.swap(true, Ordering::AcqRel) {
            return;
        }
        let (ed, rel, inbox, flag) =
            (self.editor.clone(), self.rel.clone(), self.inbox.clone(), self.reading.clone());
        let written = self.written.load(Ordering::Acquire);
        self.editor.exec.spawn(async move {
            let loaded = load(ed.clone(), rel, written).await;
            *inbox.lock() = Some(Arc::new(loaded));
            flag.store(false, Ordering::Release);
            ed.exec.wake().ping();
        });
    }

    /// What arrived, and a read when the file moved.
    fn refresh(&mut self) {
        let arrived = self.inbox.lock().take();
        if let Some(l) = arrived {
            self.edits.retain(|(write, _)| *write == 0 || *write > l.written);
            self.loaded = Some(l);
            self.model = None;
        }
        let removed = self.remove.lock().take();
        if let Some(path) = removed {
            self.change(vec![Edit { path, value: None, stays: false }]);
        }
        let seen = self.follow.load(Ordering::Acquire);
        if seen != self.follow_seen && !self.reading.load(Ordering::Acquire) {
            self.follow_seen = seen;
            self.read();
        }
    }

    /// The mix with the edits, built anew when either changed.
    fn model(&mut self) -> Option<Arc<Model>> {
        self.model = self.built();
        self.model.clone()
    }

    fn built(&self) -> Option<Arc<Model>> {
        self.model.clone().or_else(|| {
            let l = self.loaded.as_ref().filter(|l| l.error.is_empty())?;
            Some(Arc::new(Model::new(l, self.edits.iter().map(|(_, e)| e))))
        })
    }

    /// Lays edits over what is shown; [`Self::write`] takes them to the file.
    fn change(&mut self, edits: Vec<Edit>) {
        for e in edits {
            // a fader on its way says one key again and again: the last one counts
            self.edits.retain(|(write, old)| *write != 0 || old.path != e.path);
            self.edits.push((0, e));
            self.model = None;
        }
    }

    /// Writes what the file does not have yet, after the writes that are under way.
    fn write(&mut self) {
        let mut batch = Vec::new();
        for (write, e) in &mut self.edits {
            if *write == 0 {
                *write = self.writes + 1;
                batch.push(e.clone());
            }
        }
        if batch.is_empty() {
            return;
        }
        self.writes += 1;
        self.busy.fetch_add(1, Ordering::AcqRel);
        let (ed, rel, busy, status, follow, written, turn, number) = (
            self.editor.clone(),
            self.rel.clone(),
            self.busy.clone(),
            self.status.clone(),
            self.follow.clone(),
            self.written.clone(),
            self.turn.clone(),
            self.writes,
        );
        self.editor.exec.spawn(async move {
            let turn = turn.lock().await;
            let done = write_edits(&ed, &rel, &batch).await;
            *status.lock() = done.err().unwrap_or_default();
            written.store(number, Ordering::Release);
            drop(turn);
            busy.fetch_sub(1, Ordering::AcqRel);
            follow.fetch_add(1, Ordering::AcqRel);
            ed.exec.wake().ping();
        });
    }

    fn state_row<'m>(&self, m: &'m Model) -> Option<&'m StateRow> {
        m.mix.state(self.state.as_deref()?)
    }

    /// The selected strip's bus: in Always there is always one, in a state `None` is Everything Else.
    fn selected(&self, m: &Model) -> Option<usize> {
        let bus = self.strip.as_deref().and_then(|b| m.buses.find(b));
        bus.or_else(|| self.state.is_none().then_some(0))
    }

    /// Chooses a state (`always` for the buses' own volumes) and a strip (`others` for Everything
    /// Else).
    pub fn select(&mut self, state: Option<&str>, bus: Option<&str>) -> Result<(), String> {
        let m = self.model().ok_or("the sound mix is not read")?;
        if let Some(state) = state {
            let name = mix::normal(state);
            if name == "always" {
                self.state = None;
            } else if m.mix.state(&name).is_some() {
                self.state = Some(name);
            } else {
                let all: Vec<&str> = m.mix.states.iter().map(|s| s.key.as_str()).collect();
                return Err(format!("the mix has no state '{state}': there are always, {}", all.join(", ")));
            }
        }
        if let Some(bus) = bus {
            if mix::normal(bus) == "others" && self.state.is_some() {
                self.strip = None;
            } else if let Some(i) = m.buses.find(bus) {
                self.strip = Some(m.name(i).to_owned());
            } else {
                let all: Vec<&str> = m.buses.0.iter().map(|b| b.name.as_str()).collect();
                return Err(format!("the mix has no bus '{bus}': there are {}", all.join(", ")));
            }
        }
        Ok(())
    }

    // ---- listening ---------------------------------------------------------------------------------

    /// Every sound of the module and of the linked game, read off the UI thread; read again while
    /// the list is `up` and the files moved.
    pub fn sound_rows(&mut self, up: bool) -> Option<Arc<Vec<FreeSound>>> {
        let arrived = self.sounds_in.lock().take();
        if arrived.is_some() {
            self.sounds = arrived;
        }
        let tree = gz_project::Project::of(&self.editor).map_or(0, |(_, p)| p.tree.rev().0);
        let stale = self.sounds.as_ref().is_none_or(|(at, _)| up && *at != tree);
        if stale && self.sounds_asked != Some(tree) {
            self.sounds_asked = Some(tree);
            let (out, ed) = (self.sounds_in.clone(), self.editor.clone());
            self.editor.exec.spawn(async move {
                let Ok(media) = gz_media::Media::of(&ed).await else { return };
                let index = media.fresh_index().await;
                let game = media.game_lists(&ed).await;
                let rows = ed.exec.io(move || gz_media::sound::all_sounds(&index, &game)).await;
                *out.lock() = Some((tree, Arc::new(rows)));
                ed.exec.wake().ping();
            });
        }
        self.sounds.as_ref().map(|(_, rows)| rows.clone())
    }

    /// Picks the sound that is listened to, by its game name or its asset's path.
    pub fn pick_sound(&mut self, name: &str) -> Result<(), String> {
        let rows = self.sound_rows(false).ok_or("the sounds are still being read")?;
        let (game, path) = (gz_media::read::name_key(name), name.replace('\\', "/"));
        let found = rows.iter().find(|r| {
            gz_media::read::name_key(&r.name) == game
                || r.asset.as_deref().is_some_and(|a| a.replace('\\', "/").eq_ignore_ascii_case(&path))
        });
        let Some(found) = found else {
            return Err(format!("neither the module nor the linked game has a sound '{name}'"));
        };
        self.listen_to(found.clone());
        Ok(())
    }

    /// Takes a sound to listen to; what plays gives way to it.
    fn listen_to(&mut self, sound: FreeSound) {
        if self.listening.sound.as_ref() == Some(&sound) {
            return;
        }
        let playing = self.listening.start || self.position().is_some();
        self.stop();
        self.listening.sound = Some(sound);
        self.listening.source = None;
        self.listening.copy = None;
        self.listening.start = playing;
    }

    /// Plays the picked sound from its start through the selected strip.
    pub fn play(&mut self) -> Result<(), String> {
        if self.listening.sound.is_none() {
            return Err(NO_SOUND.to_owned());
        }
        self.listening.start = true;
        self.editor.exec.wake().ping();
        Ok(())
    }

    pub fn stop(&mut self) {
        self.listening.start = false;
        if self.position().is_some() {
            Player::of(&self.editor).stop();
        }
    }

    /// Where the sound is while it plays, in seconds.
    #[must_use]
    pub fn position(&self) -> Option<f64> {
        Player::of(&self.editor).progress(&self.listening.copy.as_ref()?.pcm)
    }

    /// Keeps what is heard to what the selected strip comes to: a copy made for other levels gives
    /// way to a new one, which goes on where it was.
    fn hear(&mut self, levels: Levels) {
        let player = Player::of(&self.editor);
        let made = self.listening.inbox.lock().take();
        let h = &mut self.listening;
        if let Some((sound, made)) = made {
            h.making = false;
            // a sound picked meanwhile is not this one
            if h.sound.as_ref() == Some(&sound) {
                match made {
                    Ok((source, copy)) => {
                        let on = h.copy.as_ref().and_then(|c| player.frame_of(&c.pcm));
                        if std::mem::take(&mut h.start) {
                            player.play_at(copy.pcm.clone(), 0);
                        } else if let Some(frame) = on {
                            player.play_at(copy.pcm.clone(), frame);
                        }
                        h.source = Some(source);
                        h.copy = Some(copy);
                    }
                    Err(e) => {
                        h.start = false;
                        self.editor.notices.error(e);
                    }
                }
            }
        }
        let fits = h.copy.as_ref().is_some_and(|c| c.levels == levels);
        if fits && std::mem::take(&mut h.start) {
            if let Some(c) = &h.copy {
                player.play_at(c.pcm.clone(), 0);
            }
            return;
        }
        let playing = h.copy.as_ref().is_some_and(|c| player.frame_of(&c.pcm).is_some());
        if h.making || fits || !(h.start || playing) {
            return;
        }
        let Some(sound) = h.sound.clone() else { return };
        h.making = true;
        let (ed, out, source) = (self.editor.clone(), h.inbox.clone(), h.source.clone());
        self.editor.exec.spawn(async move {
            let source = match source {
                Some(pcm) => Ok(pcm),
                None => crate::cmd::decode_listed(&ed, &sound).await.map(Arc::new),
            };
            let made = match source {
                Ok(pcm) => {
                    let from = pcm.clone();
                    let (copy, limited) = ed.exec.cpu(move || through(&from, levels)).await;
                    Ok((pcm, Copied { levels, pcm: Arc::new(copy), limited }))
                }
                Err(e) => Err(e),
            };
            *out.lock() = Some((sound, made));
            ed.exec.wake().ping();
        });
    }

    // ---- what the commands answer ------------------------------------------------------------------

    /// `preview.mix`'s fields after `tab` and `active`.
    #[must_use]
    pub fn state_json(&self) -> Map<String, serde_json::Value> {
        let mut out = Map::new();
        out.insert("open".into(), json!(true));
        out.insert("path".into(), json!(self.rel.replace('\\', "/")));
        let Some(l) = self.loaded.clone() else {
            out.insert("reading".into(), json!(true));
            return out;
        };
        out.insert("reading".into(), json!(self.settling()));
        out.insert("error".into(), json!(l.error));
        out.insert("status".into(), json!(self.status.lock().clone()));
        out.insert("name".into(), json!(l.name));
        if let Some(m) = self.built() {
            let state = self.state_row(&m);
            let selected = self.selected(&m);
            let states: Vec<_> = m
                .mix
                .states
                .iter()
                .map(|s| json!({ "name": s.key, "by_itself": mix::game_state(&s.name).is_some() }))
                .collect();
            out.insert("states".into(), json!(states));
            out.insert("state".into(), state.map_or(json!("always"), state_facts));
            let strips: Vec<_> = m.rows(state).iter().map(|r| strip_facts(&m, r)).collect();
            out.insert("strips".into(), json!(strips));
            out.insert("selected".into(), json!(selected.map_or("others", |b| m.name(b))));
            let levels = m.levels(state, selected);
            let position = self.position();
            out.insert(
                "heard".into(),
                json!({
                    "sound": self.listening.sound.as_ref().map(|s| &s.name),
                    "volume": rounded(levels.volume),
                    "highs": rounded(levels.highs),
                    "playing": position.is_some(),
                    "position": position.map(rounded),
                    "limited": position.is_some() && self.limited(),
                }),
            );
        }
        let problem = |p: &Problem| {
            json!({
                "code": p.code.as_str(),
                "severity": format!("{:?}", p.severity).to_lowercase(),
                "text": p.message,
                "line": p.line,
                "key": l.place_of(p).join("."),
            })
        };
        out.insert("problems".into(), json!(l.problems.iter().map(problem).collect::<Vec<_>>()));
        out
    }

    /// The sound list's rows as the answer names them.
    #[must_use]
    pub fn sounds_json(&self, limit: usize) -> serde_json::Value {
        let Some((_, rows)) = &self.sounds else { return json!({ "reading": true }) };
        let first: Vec<_> = rows
            .iter()
            .take(limit)
            .map(|r| {
                let from = if r.asset.is_some() { "sound_asset" } else { "game" };
                json!({ "name": r.name, "from": from, "asset": r.asset })
            })
            .collect();
        json!({ "count": rows.len(), "rows": first })
    }

    fn limited(&self) -> bool {
        self.listening.copy.as_ref().is_some_and(|c| c.limited)
    }

    // ---- drawing -----------------------------------------------------------------------------------

    fn toolbar_items(&mut self, tb: &mut Toolbar<'_, '_>) {
        let playing = self.position().is_some();
        let picked = self.listening.sound.is_some();
        tb.group(2);
        if tb.action(
            "play",
            Icon::Play,
            Tx::ctx("playback", "Play"),
            if picked { "Play the sound through the selected strip" } else { NO_SOUND },
            picked,
            false,
            Kind::Ghost,
        ) && let Err(e) = self.play()
        {
            self.editor.notices.error(e);
        }
        if tb.action(
            "stop",
            Icon::Stop,
            Tx::ctx("playback", "Stop"),
            "Stop the sound",
            playing,
            false,
            Kind::Ghost,
        ) {
            self.stop();
        }
        tb.separator();
        tb.group(1);
        if tb.action(
            "reveal",
            Icon::Reveal,
            "Show in Content Browser",
            "Select it in the Content Browser",
            true,
            false,
            Kind::Ghost,
        ) {
            self.editor.post(
                "content.view",
                gz_app::args(&[("action", "reveal"), ("source", "project"), ("path", &self.rel)]),
            );
        }
        tb.group(0);
        tb.separator();
        let status = self.status.lock().clone();
        if status.is_empty() {
            tb.status("Saved to the file as you edit", Tone::Muted);
        } else {
            tb.status(Tx::ui(status), Tone::Error);
        }
    }

    /// Always and the states, with + in the header.
    fn list(&mut self, ui: &mut Ui, l: &Loaded, m: &Model) {
        let ctx = ui.ctx().clone();
        let p = palette(&ctx);
        let plus = ui
            .horizontal(|ui| {
                let w = (ui.available_width() - metrics::ICON_BUTTON - 6.0).max(20.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(w, metrics::ICON_BUTTON),
                    Layout::left_to_right(Align::Center),
                    |ui| {
                        ui.set_width(w);
                        text::label(ui, "States", Font::Strong, p.text, Clip::End);
                    },
                );
                icon_button(ui, Icon::Plus, "Add a state", false, true)
            })
            .inner;
        if plus.clicked() || std::mem::take(&mut self.open_states) {
            egui::Popup::open_id(&ctx, states_menu());
        }
        let mut add: Option<&'static str> = None;
        let mut custom = false;
        let _ = gz_ui::menu::menu_popup(&ctx, states_menu(), plus.rect, ui.layer_id(), |ui| {
            // as wide as the longest sentence: a menu measures only its rows
            let sentence = |when: &'static str| text::width(&ctx, &Font::Small.id(), when);
            ui.set_min_width(GAME_STATES.iter().map(|(_, when)| sentence(when)).fold(0.0, f32::max) + 38.0);
            for (name, when) in GAME_STATES.iter().filter(|(n, _)| m.mix.state(n).is_none()) {
                if menu_item(ui, Tx::raw(*name), MenuItem { icon: Icon::SoundMix, ..MenuItem::default() }) {
                    add = Some(*name);
                }
                ui.horizontal(|ui| {
                    ui.add_space(30.0);
                    text::label(ui, *when, Font::Small, p.text_muted, Clip::End);
                });
                ui.add_space(4.0);
            }
            custom = menu_item(
                ui,
                "Custom Name...",
                MenuItem {
                    icon: Icon::Rename,
                    tip: "A state of the module's own: a script turns it on".into(),
                    ..MenuItem::default()
                },
            );
        });
        if let Some(name) = add {
            self.add_row(Naming::State, name.to_owned(), m);
        }
        if custom {
            self.naming = Some(NewRow::new(Naming::State));
        }

        ui.add_space(4.0);
        let of_always = |p: &&Problem| l.place_of(p).first().is_some_and(|k| k != "states");
        let spec = NavRowSpec {
            icon: Icon::SoundSource,
            tip: "The buses' own volumes".into(),
            dot: worst(l.problems.iter().filter(of_always)),
            ..NavRowSpec::default()
        };
        if nav_row(ui, "always", "Always", self.state.is_none(), &spec).clicked {
            self.state = None;
        }
        for s in &m.mix.states {
            let spec = NavRowSpec {
                icon: Icon::SoundMix,
                tip: mix::game_state(&s.name).unwrap_or("A script turns it on.").into(),
                dot: l.tone_in(&["states", &s.key]),
                action: Icon::Close,
                action_tip: "Delete the state".into(),
                ..NavRowSpec::default()
            };
            let chosen = self.state.as_deref() == Some(s.name.as_str());
            let row = nav_row(ui, &s.name, Tx::raw(s.key.as_str()), chosen, &spec);
            if row.action {
                self.ask_remove(&ctx, "states", &s.key);
            } else if row.clicked {
                self.state = Some(s.name.clone());
            }
        }
        self.name_row(ui, Naming::State, m);
    }

    /// The name field of a list's new row, while one is typed: Enter adds the row, Escape leaves it.
    fn name_row(&mut self, ui: &mut Ui, of: Naming, m: &Model) {
        let Some(mut row) = self.naming.take_if(|n| n.of == of) else { return };
        let hint = if of == Naming::State { "Name of the state" } else { "Name of the row" };
        match name_field(ui, &mut row, hint) {
            Named::Typing => self.naming = Some(row),
            Named::Done(name) => self.add_row(of, name, m),
            Named::Left => {}
        }
    }

    /// Puts an empty row at the end of a list; one that is there already is only chosen.
    fn add_row(&mut self, of: Naming, name: String, m: &Model) {
        let rows = m.value.get(of.list()).map_or(&[][..], Value::fields);
        if !rows.iter().any(|(k, _)| mix::normal(k) == name) {
            self.change(vec![Edit::new(&[of.list(), &name], Some(Value::table()), true)]);
        }
        if of == Naming::State {
            self.state = Some(name);
        } else {
            self.unfolded.insert(format!("{}.{name}", of.list()));
        }
    }

    /// Asks before a row goes out of the file, naming it.
    fn ask_remove(&self, ctx: &Context, list: &'static str, key: &str) {
        let (title, consequence): (&'static str, &'static str) = match list {
            "states" => (
                "Delete State",
                "Deleted for good - this cannot be undone. The game no longer changes the mix for it.",
            ),
            "buses" => (
                "Delete Bus",
                "Deleted for good - this cannot be undone. The sounds of the bus play as effects.",
            ),
            _ => ("Delete Row", "Deleted for good - this cannot be undone."),
        };
        let spec = ConfirmSpec {
            id: "delete_mix_row".to_owned(),
            title: title.into(),
            headline: tr!("Delete \"{name}\"?", name = key),
            items: vec![Tx::raw(format!("{list}.{key}"))],
            total: 0,
            consequence: consequence.into(),
            action: "Delete".into(),
            destructive: true,
        };
        let asker = if self.editor.flags.unattended { Asker::Unattended } else { Asker::Ui };
        let (remove, wake) = (self.remove.clone(), self.editor.exec.wake().clone());
        let path = vec![list.to_owned(), key.to_owned()];
        let line = gz_ui::dialog::confirm(ctx, asker, spec, move |answer| {
            if answer == Answer::Yes {
                *remove.lock() = Some(path);
                wake.ping();
            }
        });
        if let Some(line) = line {
            self.editor.log.finding(&line);
        }
    }

    /// Play, Stop, the sound and what it goes through.
    fn listen(&mut self, ui: &mut Ui, m: &Model) {
        let ctx = ui.ctx().clone();
        let p = palette(&ctx);
        let open = std::mem::take(&mut self.open_sounds);
        let rows = self.sound_rows(sound_pick::is_up(&ctx, PICKER));
        let picked = self.listening.sound.clone();
        let position = self.position();
        let (mut play, mut stop, mut asked) = (false, false, sound_pick::Asked::default());
        ui.horizontal(|ui| {
            play = Button::new(Tx::ctx("playback", "Play"))
                .icon(Icon::Play)
                .enabled(picked.is_some(), NO_SOUND)
                .show(ui)
                .clicked();
            stop = Button::new(Tx::ctx("playback", "Stop"))
                .icon(Icon::Stop)
                .enabled(position.is_some(), "Nothing is playing.")
                .show(ui)
                .clicked();
            let w = ui.available_width().max(80.0);
            asked = ui
                .scope(|ui| {
                    ui.set_width(w);
                    let words = if rows.is_some() { &PICK } else { &PICK_READING };
                    let current = picked.as_ref().map_or("", |s| s.name.as_str());
                    let rows = rows.as_ref().map_or(&[][..], |r| r.as_slice());
                    sound_pick::picker(ui, PICKER, words, current, rows, open)
                })
                .inner;
        });
        let row = |i: Option<usize>| rows.as_ref().and_then(|r| r.get(i?)).cloned();
        if let Some(sound) = row(asked.picked) {
            self.listen_to(sound);
        }
        if let Some(sound) = row(asked.play) {
            self.listen_to(sound);
            play = true;
        }
        if play && let Err(e) = self.play() {
            self.editor.notices.error(e);
        }
        if stop {
            self.stop();
        }

        let state = self.state_row(m);
        let bus = self.selected(m);
        let levels = m.levels(state, bus);
        self.hear(levels);
        let percent = |v: f64| format_number(v * 100.0, 0);
        let on = bus.map_or(Tx::from("Everything Else"), |b| Tx::raw(m.name(b).to_owned()));
        let mut facts = vec![
            tr!("On {bus}", bus = on),
            tr!("volume {n} %", n = percent(levels.volume)),
            tr!("highs {n} %", n = percent(levels.highs)),
        ];
        if let Some(at) = position {
            facts.insert(0, Tx::raw(clock(at)));
            if self.limited() {
                facts.push("turned down as a whole so that it does not clip".into());
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        text::label(ui, local_facts(&ctx, &facts), Font::Small, p.text_muted, Clip::End);
        if let Some(e) = Player::of(&self.editor).error() {
            text::status(ui, Tone::Error, Tx::ui(e));
        }
    }

    /// Who turns the state on, and the seconds it comes and goes in.
    fn state_head(&mut self, ui: &mut Ui, l: &Loaded, s: &StateRow) {
        let ctx = ui.ctx().clone();
        let p = palette(&ctx);
        match mix::game_state(&s.name) {
            Some(when) => {
                text::wrapped(ui, when, Font::Body, p.text_secondary);
            }
            None => {
                let call = call_of(&s.name);
                ui.horizontal(|ui| {
                    text::label(ui, "A script turns it on:", Font::Body, p.text_secondary, Clip::End);
                    let w = (ui.available_width() - metrics::ICON_BUTTON - 6.0).max(40.0);
                    let w = w.min(text::width(&ctx, &Font::Mono.id(), Tx::raw(call.as_str())) + 2.0);
                    ui.scope(|ui| {
                        ui.set_max_width(w);
                        text::label(ui, Tx::raw(call.as_str()), Font::Mono, p.text, Clip::End);
                    });
                    if icon_button(ui, Icon::Copy, "Copy the call", false, true).clicked() {
                        ctx.copy_text(call.clone());
                    }
                });
            }
        }
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            for (key, title, tip, own, default) in [
                ("enter", "Enter", "The seconds from nothing of the state to the whole of it.", s.enter, 0.3),
                ("leave", "Leave", "The seconds from the whole of the state to nothing of it.", s.leave, 0.6),
            ] {
                text::label(ui, title, Font::Body, p.text, Clip::End).tip(tip);
                let size = Vec2::new(NUMBER_W + 14.0, metrics::FRAME);
                let now = own.unwrap_or(default);
                let mut v = now as f32;
                let resp = ui
                    .allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
                        ui.set_width(size.x);
                        if own.is_none() {
                            ui.multiply_opacity(DIM);
                        }
                        number(ui, &mut v, 0.05, "s")
                    })
                    .inner;
                let path = ["states", &s.key, key];
                if resp.changed() {
                    let seconds = ((f64::from(v) * 100.0).round() / 100.0).clamp(0.0, 60.0);
                    if (seconds - now).abs() > 1e-9 {
                        self.change(vec![Edit::new(&path, Some(Value::from(seconds)), true)]);
                    }
                }
                if own.is_some()
                    && icon_button_sized(
                        ui,
                        Icon::Undo,
                        "Reset to default",
                        false,
                        true,
                        RESET_W,
                        metrics::GLYPH_ROW,
                    )
                    .clicked()
                {
                    self.change(vec![Edit::new(&path, None, true)]);
                }
                ui.add_space(GAP);
            }
        });
        // what is wrong with the state itself; its buses and the others say theirs at their strips
        let of_state = |p: &&Problem| {
            let place = l.place_of(p);
            starts_with(place, &["states", &s.key])
                && place.len() < 4
                && place.get(2).is_none_or(|k| k != "others")
        };
        problem_lines(ui, 0.0, l.problems.iter().filter(of_state));
    }

    /// The strips of the chosen row and what the author did to them.
    fn strips(&mut self, ui: &mut Ui, l: &Loaded, m: &Model) {
        let ctx = ui.ctx().clone();
        let state = self.state_row(m);
        let selected = self.selected(m);
        strip_titles(ui, state.is_some());
        let mut acts: Vec<(Option<usize>, Act)> = Vec::new();
        for r in m.rows(state) {
            let strip = Strip {
                label: r.bus.map_or(Tx::from("Everything Else"), |b| Tx::raw(m.name(b))),
                own: r.bus.is_some_and(|b| m.buses.0.get(b).is_some_and(|b| b.own)),
                removable: state.is_none() && r.bus.is_some_and(|b| m.adds(l, b)),
                tip: match r.bus {
                    None => "Every bus that stands under effects and that the state does not name.".into(),
                    Some(_) => Tx::EMPTY,
                },
                salt: r.bus.map_or("others", |b| m.name(b)),
                depth: r.depth,
                knobs: knobs(m, &r),
            };
            if let Some(act) = draw_strip(ui, &strip, r.bus == selected) {
                acts.push((r.bus, act));
            }
            let indent = metrics::INDENT * r.depth as f32 + 8.0;
            match (state, r.bus) {
                (None, Some(b)) => problem_lines(ui, indent, l.problems_in(&["buses", m.bus_key(b)])),
                (Some(s), None) => problem_lines(ui, indent, l.problems_in(&["states", &s.key, "others"])),
                (Some(s), Some(b)) => {
                    let name = m.name(b);
                    if let Some((key, _, _)) = s.buses.iter().find(|(_, n, _)| n == name) {
                        problem_lines(ui, indent, l.problems_in(&["states", &s.key, "buses", key]));
                    }
                }
                (None, None) => {}
            }
        }
        for (bus, act) in acts {
            self.strip = bus.map(|b| m.name(b).to_owned());
            match act {
                Act::Select => {}
                Act::Move(key, value) => self.change(m.moved(l, state, bus, key, value)),
                Act::Remove => {
                    if let Some(b) = bus {
                        self.ask_remove(&ctx, "buses", m.bus_key(b));
                    }
                }
            }
        }
        // a row about a bus the game does not take has no strip: it is said here, with a way out
        let nobodys: Vec<(Vec<&str>, &str)> = match state {
            None => m.mix.buses.iter().map(|b| (vec!["buses", b.key.as_str()], b.name.as_str())).collect(),
            Some(s) => {
                let row = |key| vec!["states", s.key.as_str(), "buses", key];
                s.buses.iter().map(|(key, name, _)| (row(key.as_str()), name.as_str())).collect()
            }
        };
        for (path, name) in nobodys.iter().filter(|(_, name)| m.buses.find(name).is_none()) {
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                let color = palette(ui.ctx()).text_disabled;
                text::label(ui, Tx::raw(*name), Font::Body, color, Clip::End);
                if icon_button(ui, Icon::Close, "Take it out of the file", false, true).clicked() {
                    self.change(vec![Edit::new(path, None, state.is_some())]);
                }
            });
            problem_lines(ui, 8.0, l.problems_in(path));
        }
    }

    /// Add Bus, and while one is added its name and the bus it stands under.
    fn add_bus(&mut self, ui: &mut Ui, m: &Model) {
        ui.add_space(6.0);
        let Some((mut name, mut parent)) = self.adding.take() else {
            let room = m.buses.0.len() < MAX_BUSES;
            let add = Button::new("Add Bus")
                .icon(Icon::Plus)
                .kind(Kind::Ghost)
                .enabled(room, tr!("The game has {n} buses at most, and they are all taken.", n = MAX_BUSES))
                .tip("A bus of the module's own: what is done to the bus it stands under is done to it");
            if add.show(ui).clicked() {
                let under = self.selected(m).map_or("effects", |b| m.name(b));
                self.adding = Some((String::new(), under.to_owned()));
                ui.ctx().memory_mut(|mem| mem.request_focus(new_bus_field()));
            }
            return;
        };
        let items = bus_items(m, m.buses.0.len());
        let (mut done, mut gone) = (false, false);
        ui.horizontal(|ui| {
            let p = palette(ui.ctx());
            let resp = gz_ui::form::hint_field(ui, new_bus_field(), &mut name, "Name of the bus", 180.0);
            done = resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            gone = resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Escape));
            text::label(ui, Tx::ctx("mixer", "under"), Font::Body, p.text_secondary, Clip::End);
            let picked = Combo::new("gz-ui-previews.mix_new_parent", Tx::raw(parent.clone()))
                .width(150.0)
                .show(ui, PickList::new("gz-ui-previews.mix_new_parents", &items).current(&parent));
            if let Some(i) = picked.and_then(|i| items.get(i)) {
                parent.clone_from(&i.id);
            }
            let new = row_name(&name);
            let free = !new.is_empty() && m.buses.find(&new).is_none();
            let why =
                if new.is_empty() { "Give the bus a name." } else { "There is a bus of this name already." };
            done = (done || Button::new("Add").primary().enabled(free, why).show(ui).clicked()) && free;
            gone |= Button::new("Cancel").kind(Kind::Ghost).show(ui).clicked();
        });
        if done {
            let name = row_name(&name);
            let mut edits = vec![Edit::new(&["buses", &name], Some(Value::table()), true)];
            if parent != "effects" {
                edits.push(Edit::new(&["buses", &name, "parent"], Some(Value::from(parent)), true));
            }
            self.change(edits);
            self.strip = Some(name);
        } else if !gone {
            self.adding = Some((name, parent));
        }
    }

    /// The rest of the selected bus, what steps back for what, and the limits.
    fn more(&mut self, ui: &mut Ui, l: &Loaded, m: &Model) {
        let bus = self.selected(m);
        let mut unfolded = std::mem::take(&mut self.unfolded);
        let mut typing = std::mem::take(&mut self.typing);
        let mut edits: Vec<Edit> = Vec::new();
        let mut ask: Option<(&'static str, String)> = None;
        // a fold with a problem in it opens, and stays open when the problem is solved
        for list in ["ducking", "limits"] {
            for p in l.problems_in(&[list]) {
                let place = l.place_of(p);
                unfolded.extend(["more".to_owned(), list.to_owned()]);
                if place.len() > 1 {
                    unfolded.extend(place.get(1).map(|key| format!("{list}.{}", mix::normal(key))));
                }
            }
        }
        if unfolded.iter().any(|f| f.contains('.')) {
            unfolded.insert("more".to_owned());
        }
        PropertyGrid::new("mix").label_frac(0.34).show(ui, |g| {
            g.section("More", unfolded.contains("more"), None, |g| {
                if let Some(b) = bus {
                    let name = m.name(b);
                    let key = m.bus_key(b);
                    let table = Table {
                        list: "buses",
                        key,
                        file: m.value.get("buses").and_then(|v| v.get(key)),
                        game: l.base.row("buses", name),
                        stays: m.adds(l, b),
                        says: false,
                    };
                    let root = m.buses.0.get(b).is_some_and(|b| b.parent.is_none());
                    g.section(Tx::raw(name), true, None, |g| {
                        for f in MIX_BUS.iter().filter(|f| f.key != VOLUME && !(root && f.key == "parent")) {
                            table_row(g, l, m, &table, f, &mut typing, &mut edits);
                        }
                    });
                }
                for (title, of, fields, game) in [
                    ("Ducking", Naming::Ducking, MIX_DUCK, &l.base.ducking),
                    ("Limits", Naming::Limits, MIX_LIMIT, &l.base.limits),
                ] {
                    let list = of.list();
                    let inside = format!("{list}.");
                    let open = unfolded.contains(list) || unfolded.iter().any(|f| f.starts_with(&inside));
                    g.section(title, open, None, |g| {
                        for (key, base) in table_keys(m, list, game) {
                            let table = Table {
                                list,
                                key: &key,
                                file: m.value.get(list).and_then(|v| v.get(&key)),
                                game: base,
                                stays: base.is_none(),
                                says: true,
                            };
                            let open = unfolded.contains(&format!("{list}.{}", mix::normal(&key)));
                            g.section(Tx::raw(key.as_str()), open, None, |g| {
                                for f in fields {
                                    table_row(g, l, m, &table, f, &mut typing, &mut edits);
                                }
                                // the row's own problems stand under its last key
                                for p in l.problems_in(&[list, &key]).filter(|p| l.place_of(p).len() == 2) {
                                    g.message(tone_of(p), Tx::ui(p.message.clone()));
                                }
                                if base.is_none()
                                    && g.block(|ui| {
                                        Button::new("Delete Row...")
                                            .icon(Icon::Delete)
                                            .kind(Kind::GhostDanger)
                                            .show(ui)
                                            .clicked()
                                    })
                                {
                                    ask = Some((list, key.clone()));
                                }
                            });
                        }
                        g.block(|ui| {
                            if self.naming.as_ref().is_some_and(|n| n.of == of) {
                                self.name_row(ui, of, m);
                                return;
                            }
                            let add = Button::new("Add Row").icon(Icon::Plus).kind(Kind::Ghost);
                            if add.show(ui).clicked() {
                                self.naming = Some(NewRow::new(of));
                            }
                        });
                    });
                }
            });
        });
        // a row added meanwhile has put its fold beside those taken
        unfolded.extend(std::mem::take(&mut self.unfolded));
        self.unfolded = unfolded;
        self.typing = typing;
        self.change(edits);
        if let Some((list, key)) = ask {
            self.ask_remove(ui.ctx(), list, &key);
        }
    }

    /// The tab: the list at the left, the strips at the right.
    fn draw(&mut self, ui: &mut Ui) {
        self.refresh();
        if std::mem::take(&mut self.close_lists) {
            egui::Popup::close_id(ui.ctx(), states_menu());
            sound_pick::close(ui.ctx(), PICKER);
        }
        let full = ui.max_rect();
        let Some(l) = self.loaded.clone() else {
            state::busy_line(ui, tr!("Reading {name}...", name = crate::paths::leaf(&self.rel)));
            return;
        };
        let Some(m) = self.model() else {
            let mut child =
                ui.new_child(UiBuilder::new().max_rect(full).layout(Layout::top_down(Align::Center)));
            state::error_state(&mut child, "This sound mix cannot be read", Tx::ui(l.error.clone()), None);
            ui.allocate_rect(full, Sense::hover());
            return;
        };
        // a state another writer took out of the file is not shown any more
        if self.state_row(&m).is_none() {
            self.state = None;
        }
        let gap = ui.spacing().item_spacing.x;
        let split = gz_ui::splitter::splitter(ui, "mix.list", true, LIST_MIN, STRIPS_MIN, LIST_W);
        let left = Rect::from_min_max(full.min, pos2((full.min.x + split.size).min(full.max.x), full.max.y));
        let right = Rect::from_min_max(pos2((left.max.x + gap).min(full.max.x), full.min.y), full.max);
        crate::library::pane(ui, left, "mix.states", false, true, |ui| self.list(ui, &l, &m));
        let strips = UiBuilder::new().id_salt("mix.strips").max_rect(right.shrink(8.0));
        let mut child = ui.new_child(strips.layout(Layout::top_down(Align::Min)));
        ScrollArea::vertical().id_salt("gz-ui-previews.mix_scroll").auto_shrink([false, false]).show(
            &mut child,
            |ui| {
                let avail = ui.available_width();
                let column = avail.min(COLUMN_W);
                let x0 = ui.cursor().min.x + ((avail - column) * 0.5).max(0.0);
                let col = Rect::from_min_size(pos2(x0, ui.cursor().min.y), Vec2::new(column, f32::INFINITY));
                ui.scope_builder(UiBuilder::new().max_rect(col).layout(Layout::top_down(Align::Min)), |ui| {
                    ui.set_width(column);
                    self.column(ui, &l, &m);
                });
            },
        );
        ui.allocate_rect(full, Sense::hover());
        // a fader writes once, when it is let go
        if !ui.input(|i| i.pointer.any_down()) {
            self.write();
        }
    }

    /// The chosen row in its column.
    fn column(&mut self, ui: &mut Ui, l: &Loaded, m: &Model) {
        let ctx = ui.ctx().clone();
        let title = self.state_row(m).map_or(Tx::from("Always"), |s| Tx::raw(s.key.clone()));
        local_heading(ui, title, Clip::End, &[(Tx::raw(l.name.as_str()), Clip::Start)]);
        ui.add_space(6.0);
        // what is about no row of the window
        problem_lines(ui, 0.0, l.problems.iter().filter(|p| l.place_of(p).len() < 2));
        self.listen(ui, m);
        ui.add_space(10.0);
        if let Some(s) = self.state_row(m) {
            self.state_head(ui, l, s);
            ui.add_space(8.0);
        }
        self.strips(ui, l, m);
        if self.state.is_none() {
            self.add_bus(ui, m);
            ui.add_space(8.0);
            self.more(ui, l, m);
        }
        // an edit on its way to the file changes the next frame
        if self.edits.iter().any(|(write, _)| *write == 0) {
            ctx.request_repaint();
        }
    }
}

fn rounded(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

fn state_facts(s: &StateRow) -> serde_json::Value {
    json!({
        "name": s.key,
        "enter": s.enter.unwrap_or(0.3),
        "leave": s.leave.unwrap_or(0.6),
        "turned_on": mix::game_state(&s.name).map_or_else(|| call_of(&s.name), str::to_owned),
    })
}

/// A strip as `preview.mix` answers it: decibels in Always, shares in a state, as the file has them.
fn strip_facts(m: &Model, r: &Row) -> serde_json::Value {
    let level = |level: &Level| {
        let from = match level.from {
            mix::From::Own => "file",
            mix::From::Parent(_) => "parent",
            mix::From::Others => "others",
            mix::From::Game => "game",
            mix::From::Nothing => "nothing",
        };
        json!({ "gets": rounded(level.gets), "set": level.own, "from": from })
    };
    let bus = r.bus.and_then(|b| m.buses.0.get(b));
    let mut out = json!({
        "bus": bus.map_or("others", |b| b.name.as_str()),
        "parent": bus.and_then(|b| b.parent).map(|p| m.name(p)),
        "own": bus.is_some_and(|b| b.own),
        "volume": level(&r.volume),
    });
    if let (Some(highs), Some(out)) = (&r.highs, out.as_object_mut()) {
        out.insert(HIGHS.to_owned(), level(highs));
    }
    out
}

// ---- the strips --------------------------------------------------------------------------------------

/// One thing a strip sets: a fader, its number and its Reset.
struct Knob {
    key: &'static str,
    label: &'static str,
    unit: Tx<'static>,
    range: (f64, f64),
    rest: f64,
    step: f64,
    /// In the knob's unit.
    shown: f64,
    /// The file says it of this bus.
    own: bool,
    tip: Tx<'static>,
}

struct Strip<'a> {
    label: Tx<'a>,
    tip: Tx<'static>,
    salt: &'a str,
    depth: usize,
    /// The module's, not the game's.
    own: bool,
    removable: bool,
    knobs: Vec<Knob>,
}

/// What a strip sets, in the units the window shows.
fn knobs(m: &Model, r: &Row) -> Vec<Knob> {
    let decibels = r.highs.is_none();
    let value = |v: f64| {
        if decibels {
            tr!("{n} dB", n = format_number(v, 2))
        } else {
            Tx::raw(format!("{} %", format_number(v * 100.0, 0)))
        }
    };
    let whence = |level: &Level| match level.from {
        mix::From::Parent(p) => {
            tr!("From {bus}, the bus it stands under: {value}", bus = m.name(p), value = value(level.gets))
        }
        _ if (level.here - level.gets).abs() > 1e-6 => {
            tr!("With what is done to the bus it stands under: {value}", value = value(level.gets))
        }
        mix::From::Own => "Set in the file".into(),
        mix::From::Others => "From Everything Else".into(),
        mix::From::Game => "As the game's own mix has it".into(),
        mix::From::Nothing => "Nothing changes it".into(),
    };
    let knob = |key, label, range, rest, step, level: &Level| {
        Knob {
            key,
            label,
            unit: if decibels { "dB".into() } else { Tx::raw("%") },
            range,
            rest,
            step,
            shown: if decibels { level.here } else { (level.here * 1000.0).round() / 10.0 },
            own: level.own.is_some(),
            tip: whence(level),
        }
    };
    match &r.highs {
        None => vec![knob(VOLUME, "Volume", (-60.0, 12.0), 0.0, 0.5, &r.volume)],
        Some(highs) => vec![
            knob(VOLUME, "Volume", (0.0, 400.0), 100.0, 1.0, &r.volume),
            knob(HIGHS, "Highs", (0.0, 100.0), 100.0, 1.0, highs),
        ],
    }
}

/// Where a strip has its name and its knobs.
fn strip_columns(rect: Rect, knobs: usize) -> (Rect, Vec<Rect>) {
    let name_w = (rect.width() * 0.29).clamp(110.0, 220.0);
    let name = Rect::from_min_size(rect.min, Vec2::new(name_w, rect.height()));
    let n = knobs.max(1) as f32;
    let from = name.max.x + GAP;
    let each = ((rect.max.x - from - GAP * (n - 1.0)) / n).max(1.0);
    let at = |i: usize| {
        let x = from + (each + GAP) * i as f32;
        Rect::from_min_max(pos2(x, rect.min.y), pos2(x + each, rect.max.y))
    };
    (name, (0..knobs).map(at).collect())
}

/// The line over the strips that says what each column sets.
fn strip_titles(ui: &mut Ui, state: bool) {
    let p = palette(ui.ctx());
    let size = Vec2::new(ui.available_width(), Font::Small.line() + 4.0);
    let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
    let titles: &[&'static str] = if state { &["Volume", "Highs"] } else { &["Volume"] };
    let (_, columns) = strip_columns(rect, titles.len());
    for (title, at) in titles.iter().zip(columns) {
        text::paint(
            ui.painter(),
            &Font::Small.id(),
            at.left_center(),
            Align2::LEFT_CENTER,
            p.text_muted,
            *title,
            Some(at.width()),
            Clip::End,
        );
    }
}

fn draw_strip(ui: &mut Ui, s: &Strip<'_>, selected: bool) -> Option<Act> {
    let ctx = ui.ctx().clone();
    let p = palette(&ctx);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), STRIP_H), Sense::click());
    let label = s.label.text(&ctx);
    resp.widget_info(|| WidgetInfo::selected(Role::ListItem, true, selected, &label));
    audit::control(&ctx, &label, true, None, None, rect);
    if !ui.is_rect_visible(rect) {
        return None;
    }
    let over = ui.rect_contains_pointer(rect);
    if selected || over {
        let fill = if selected { p.selection } else { p.hover };
        ui.painter().rect_filled(rect, CornerRadius::same(3), fill);
    }
    let mut act = resp.clicked().then_some(Act::Select);
    let (name, columns) = strip_columns(rect, s.knobs.len());
    let mut right = name.max.x;
    if s.removable && (over || selected) {
        let at = Rect::from_center_size(pos2(right - RESET_W * 0.5, rect.center().y), Vec2::splat(RESET_W));
        let mut child = ui.new_child(UiBuilder::new().id_salt((s.salt, "remove")).max_rect(at));
        let cross = icon_button_sized(
            &mut child,
            Icon::Close,
            "Delete the bus",
            false,
            true,
            RESET_W,
            metrics::GLYPH_STATUS,
        );
        if cross.clicked() {
            act = Some(Act::Remove);
        }
        right = at.min.x - 4.0;
    }
    if s.own {
        let font = Font::Small.id();
        let at = pos2(right, rect.center().y);
        text::paint(ui.painter(), &font, at, Align2::RIGHT_CENTER, p.text_muted, "Module", None, Clip::End);
        right -= text::width(&ctx, &font, "Module") + 6.0;
    }
    let x = rect.min.x + 8.0 + metrics::INDENT * s.depth as f32;
    text::paint(
        ui.painter(),
        &Font::Body.id(),
        pos2(x, rect.center().y),
        Align2::LEFT_CENTER,
        p.text,
        &s.label,
        Some((right - x).max(0.0)),
        Clip::End,
    );
    let _ = resp.tip(&s.tip);
    for (k, at) in s.knobs.iter().zip(columns) {
        if let Some(value) = draw_knob(ui, at, s, k) {
            act = Some(Act::Move(k.key, value));
        }
    }
    act
}

/// A fader, its number and, for a value of the bus's own, its Reset. Returns the value it was moved
/// to, `Some(None)` for a Reset.
fn draw_knob(ui: &mut Ui, at: Rect, s: &Strip<'_>, k: &Knob) -> Option<Option<f64>> {
    let cy = at.center().y;
    let cell = |x0: f32, x1: f32| {
        Rect::from_min_max(pos2(x0, cy - metrics::FRAME * 0.5), pos2(x1, cy + metrics::FRAME * 0.5))
    };
    let child = |ui: &mut Ui, part: &str, rect: Rect| {
        let layout = Layout::left_to_right(Align::Center);
        let salt = (s.salt, k.key, part);
        let mut child = ui.new_child(UiBuilder::new().id_salt(salt).max_rect(rect).layout(layout));
        if !k.own {
            child.multiply_opacity(DIM);
        }
        child
    };
    let reset_x = at.max.x - RESET_W;
    let number_x = reset_x - 4.0 - NUMBER_W;
    let mut out = None;
    let mut fader_ui = child(ui, "fader", cell(at.min.x, (number_x - 8.0).max(at.min.x + 24.0)));
    let fader = Fader {
        label: k.label.into(),
        tip: k.tip.borrow(),
        range: k.range,
        rest: k.rest,
        step: k.step,
        dim: !k.own,
    };
    let id = Id::unique(("gz-ui-previews.mix_fader", s.salt, k.key));
    if let Some(v) = local_fader(&mut fader_ui, id, k.shown, &fader) {
        out = Some(Some(v));
    }
    let mut number_ui = child(ui, "number", cell(number_x, number_x + NUMBER_W));
    let mut v = k.shown as f32;
    let resp = number(&mut number_ui, &mut v, k.step as f32 * 0.4, k.unit.borrow());
    if resp.changed() {
        // a drag goes in the fader's steps, a typed number is taken as it is
        let step = if resp.dragged() { k.step } else { 0.01 };
        let value = ((f64::from(v) / step).round() * step).clamp(k.range.0, k.range.1);
        if (value - k.shown).abs() > 1e-9 {
            out = Some(Some(value));
        }
    }
    if k.own {
        let mut reset_ui = child(ui, "reset", cell(reset_x, at.max.x));
        let reset = icon_button_sized(
            &mut reset_ui,
            Icon::Undo,
            "Reset to default",
            false,
            true,
            RESET_W,
            metrics::GLYPH_ROW,
        );
        if reset.clicked() {
            out = Some(None);
        }
    }
    out
}

fn problem_lines<'a>(ui: &mut Ui, indent: f32, problems: impl Iterator<Item = &'a Problem>) {
    for p in problems {
        ui.horizontal(|ui| {
            ui.add_space(indent);
            text::status(ui, tone_of(p), Tx::ui(p.message.clone()));
        });
    }
}

// ---- the names and the rows of More -------------------------------------------------------------------

/// What became of a name field this frame.
enum Named {
    Typing,
    Done(String),
    Left,
}

/// The field a new row's name is typed in, the keyboard on it.
fn name_field(ui: &mut Ui, row: &mut NewRow, hint: &'static str) -> Named {
    let id = Id::unique("gz-ui-previews.mix_new_row");
    let width = ui.available_width().min(240.0);
    let resp = gz_ui::form::hint_field(ui, id, &mut row.name, hint, width);
    // the click that asked for the field would take the keyboard from it again: it is given after
    if !std::mem::replace(&mut row.focused, true) {
        resp.request_focus();
        return Named::Typing;
    }
    if resp.has_focus() {
        return Named::Typing;
    }
    let name = row_name(&row.name);
    let entered = ui.input(|i| i.key_pressed(Key::Enter));
    if entered && !name.is_empty() { Named::Done(name) } else { Named::Left }
}

/// A table of the file as the grid shows it.
struct Table<'a> {
    list: &'static str,
    /// The row's name as the file writes it.
    key: &'a str,
    file: Option<&'a Value>,
    /// The game's own row of the name.
    game: Option<&'a BaseRow>,
    stays: bool,
    /// The problems are written under the keys; a bus says them at its strip.
    says: bool,
}

/// The rows of `ducking` or `limits`: the game's, then those only the file has.
fn table_keys<'a>(m: &Model, list: &str, game: &'a [BaseRow]) -> Vec<(String, Option<&'a BaseRow>)> {
    let file = m.value.get(list).map_or(&[][..], Value::fields);
    let written = |name: &str| file.iter().map(|(k, _)| k.as_str()).find(|k| mix::normal(k) == name);
    let mut out: Vec<(String, Option<&BaseRow>)> =
        game.iter().map(|r| (written(&r.name).unwrap_or(&r.name).to_owned(), Some(r))).collect();
    for (key, row) in file {
        if row.is_table() && !game.iter().any(|r| r.name == mix::normal(key)) {
            out.push((key.to_string(), None));
        }
    }
    out
}

/// The names a key's list is made of, when it takes one.
fn names_for(f: &Field, m: &Model) -> Option<Vec<String>> {
    match (f.key, f.ty) {
        ("by" | "of", _) => Some(m.buses.0.iter().map(|b| b.name.clone()).collect()),
        (_, Ty::WordSet(list)) => Some(field::words(list).into_iter().map(str::to_owned).collect()),
        _ => None,
    }
}

fn split_names(line: &str) -> Vec<String> {
    line.split(',').map(mix::normal).filter(|n| !n.is_empty()).collect()
}

fn table_row(
    g: &mut Grid<'_>,
    l: &Loaded,
    m: &Model,
    t: &Table<'_>,
    f: &'static Field,
    typing: &mut Typing,
    edits: &mut Vec<Edit>,
) {
    let path = [t.list, t.key, f.key];
    let own = t.file.and_then(|v| v.get(f.key));
    let game = t.game.and_then(|r| r.say(f.key));
    let hint = game.map_or_else(|| f.default.replace(['`', '"'], ""), str::to_owned);
    let mut flags = if own.is_some() { PropFlags::MODIFIED } else { PropFlags::NONE };
    if l.tone_in(&path) == Some(Tone::Error) {
        flags = flags | PropFlags::INVALID;
    }
    let salt = path.join(".");
    let value = g.row(Tx::ui(f.title), Tx::ui(f.shown_tip()), flags, 0, |ui| {
        if let Some(all) = names_for(f, m) {
            let games = || game.map(split_names).unwrap_or_default();
            let now = own.map_or_else(games, |v| split_names(&shown(v)));
            return names_field(ui, &salt, own.is_some(), game.is_some(), &now, &all);
        }
        let now = own.map(shown).unwrap_or_default();
        if f.key == "parent" {
            return parent_field(ui, &salt, m, t.key, &now, &hint);
        }
        field::edit(ui, &salt, f, &now, &hint, &[], typing)
    });
    if let Some(value) = value.flatten() {
        edits.push(Edit::new(&path, value, t.stays));
    }
    if g.was_reset() {
        edits.push(Edit::new(&path, None, t.stays));
    }
    if t.says {
        for p in l.problems_in(&path) {
            g.message(tone_of(p), Tx::ui(p.message.clone()));
        }
    }
}

/// The first `count` buses as rows of a pick list.
fn bus_items(m: &Model, count: usize) -> Vec<PickItem> {
    let row = |name: &str| PickItem::new(name, Tx::raw(name));
    m.buses.0.iter().take(count).map(|b| row(&b.name)).collect()
}

/// The bus a bus stands under: one of those before it, as the game reads them.
fn parent_field(
    ui: &mut Ui,
    salt: &str,
    m: &Model,
    key: &str,
    now: &str,
    hint: &str,
) -> Option<Option<Value>> {
    let before = m.buses.find(key).unwrap_or(0);
    let items = bus_items(m, before);
    let current = if now.is_empty() { hint } else { now };
    let picked = Combo::new(("gz-ui-previews.mix_parent", salt), Tx::raw(current))
        .placeholder(now.is_empty())
        .show(ui, PickList::new(("gz-ui-previews.mix_parents", salt), &items).current(current));
    picked.and_then(|i| items.get(i)).map(|i| Some(Value::from(i.id.as_str())))
}

/// A list of names: each with its cross, and one more to add. The list the game's row has is dim
/// until the file says its own; an empty one is said over it, or it would come back.
fn names_field(
    ui: &mut Ui,
    salt: &str,
    own: bool,
    game: bool,
    now: &[String],
    all: &[String],
) -> Option<Option<Value>> {
    let mut names = now.to_vec();
    ui.vertical(|ui| {
        if !now.is_empty() {
            let labels: Vec<Tx<'_>> = now.iter().map(|n| Tx::raw(n.as_str())).collect();
            let gone = ui.scope(|ui| {
                if !own {
                    ui.multiply_opacity(DIM);
                }
                chips(ui, salt, &labels, true)
            });
            if let Some(i) = gone.inner {
                names.remove(i);
            }
            ui.add_space(2.0);
        }
        let rest: Vec<PickItem> = all
            .iter()
            .filter(|n| !now.contains(n))
            .map(|n| PickItem::new(n.as_str(), Tx::raw(n.as_str())))
            .collect();
        let picked = Combo::new(("gz-ui-previews.mix_names", salt), "Add...")
            .placeholder(true)
            .show(ui, PickList::new(("gz-ui-previews.mix_names_list", salt), &rest));
        if let Some(i) = picked.and_then(|i| rest.get(i)) {
            names.push(i.id.clone());
        }
    });
    (names != now).then(|| {
        let names: Vec<Value> = names.into_iter().map(Value::from).collect();
        match names.is_empty() {
            true => game.then(Value::table),
            false => Some(Value::from(names)),
        }
    })
}

impl Document for MixDoc {
    fn id(&self) -> &str {
        "mix"
    }
    fn kind(&self) -> &'static str {
        "mix"
    }
    fn label(&self) -> Tx<'static> {
        Tx::raw(crate::paths::label_of(&self.rel))
    }
    fn icon(&self) -> Icon {
        Icon::SoundMix
    }
    fn path(&self) -> Option<String> {
        Some(self.rel.clone())
    }
    fn tooltip(&self) -> Option<Tx<'static>> {
        Some(Tx::raw(self.rel.clone()))
    }

    fn toolbar<'a>(&'a mut self, tb: &mut Toolbar<'_, 'a>, _cx: &mut DocCx<'_>) {
        self.toolbar_items(tb);
    }

    fn body(&mut self, ui: &mut Ui, _cx: &mut DocCx<'_>) {
        // short words mean another thing elsewhere in the window: Enter, Leave, Release
        gz_ui::i18n::scope(&ui.ctx().clone(), "mixer", || self.draw(ui));
    }

    fn restore_arg(&self) -> Option<String> {
        Some(self.rel.clone())
    }

    fn mcp_state(&self) -> serde_json::Value {
        serde_json::Value::Object(self.state_json())
    }

    fn on_close(&mut self, _cx: &mut DocCx<'_>) {
        self.stop();
        self.write();
    }

    fn as_any_mut(&mut self) -> Option<&mut dyn std::any::Any> {
        Some(self)
    }
}

/// The `mix` factory: `path` names the sound mix, project-relative.
pub fn factory(editor: &Arc<Editor>, req: &OpenRequest) -> Result<Box<dyn Document>, String> {
    let rel = req.path.as_deref().unwrap_or("").replace('/', "\\");
    if rel.is_empty() || MediaKind::of_file(&rel) != Some(MediaKind::SoundMix) {
        return Err("open takes path= naming a sound mix of the project (.sndmix)".to_owned());
    }
    Ok(Box::new(MixDoc::new(editor, rel)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_name_is_one_the_game_reads() {
        assert_eq!(row_name("  My Dream "), "my_dream");
        assert_eq!(row_name("a\"b,c=d"), "abcd");
        assert_eq!(row_name(" / "), "");
        assert_eq!(call_of("my_dream"), "level.set_sound_state(\"my_dream\", 1)");
        assert_eq!(split_names("Weapons, radio,,"), ["weapons", "radio"]);
    }

    #[test]
    fn a_strip_divides_its_line() {
        let rect = Rect::from_min_size(pos2(10.0, 0.0), Vec2::new(760.0, STRIP_H));
        let (name, columns) = strip_columns(rect, 2);
        assert_eq!((name.width(), columns.len()), (220.0, 2));
        assert!((columns[1].max.x - rect.max.x).abs() < 0.01 && columns[0].max.x < columns[1].min.x);
        // the narrowest window leaves every knob room for its number, its Reset and a fader
        let narrow = Rect::from_min_size(pos2(0.0, 0.0), Vec2::new(STRIPS_MIN - 16.0, STRIP_H));
        assert!(strip_columns(narrow, 2).1.iter().all(|c| c.width() >= NUMBER_W + RESET_W + 36.0));
    }

    #[test]
    fn the_rows_of_a_list_are_the_games_and_the_files() {
        let text = "return { limits = { Debris = { at_once = 8 }, birds = {} } }";
        let m = Model { value: gz_luadata::parse(text).unwrap(), ..Model::default() };
        let base = mix::BaseMix::default();
        let keys = table_keys(&m, "limits", &base.limits);
        let names: Vec<(&str, bool)> = keys.iter().map(|(k, b)| (k.as_str(), b.is_some())).collect();
        assert_eq!(names, [("Debris", true), ("steps", true), ("birds", false)]);
    }
}
