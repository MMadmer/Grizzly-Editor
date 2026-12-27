//! The model of `[screens]`, `[screen.<id>]`, `[track.<id>]`, `[playlist.<id>]` and `[radio]`:
//! read off the manifest document, written back by the screens' edits.

use gz_mod::doc::Item;
use gz_mod::{Edit, ManifestDoc};

/// The surfaces a screen shows on or a track plays on.
pub const LOADING: u32 = 1;
pub const MENU: u32 = 2;
pub const PAUSE: u32 = 4;
pub const ALL: u32 = 7;
/// A track's `play`: the radios of the world shuffle it among the game's own radio music.
pub const RADIO: u32 = 8;

/// The sides of the policy: `[0]` the loading screen, `[1]` the main menu, `[2]` the pause menu.
pub const SIDES: usize = 3;
/// The pause menu's side.
pub const PAUSE_SIDE: usize = 2;
/// What of the pause menu's policy the file states (`pause_*`); a key it leaves out follows the
/// main menu's, as the game reads a manifest of before the pause menu had keys of its own.
pub const STATED_SCREENS: u8 = 1;
pub const STATED_MUSIC: u8 = 2;
pub const STATED_END: u8 = 4;

/// What a loading screen hides.
pub const HIDE_BAR: u32 = 1;
pub const HIDE_PERCENT: u32 = 2;
pub const HIDE_STAGE: u32 = 4;
pub const HIDE_TIP: u32 = 8;

/// How a layer's picture fills its rectangle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fit {
    #[default]
    Cover,
    Contain,
    Stretch,
}

impl Fit {
    /// `contain`, `stretch`, anything else `cover`.
    #[must_use]
    pub fn parse(v: &str) -> Self {
        match v {
            "contain" => Self::Contain,
            "stretch" => Self::Stretch,
            _ => Self::Cover,
        }
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Cover => "cover",
            Self::Contain => "contain",
            Self::Stretch => "stretch",
        }
    }
}

/// One layer: one file.
#[derive(Clone, Debug, PartialEq)]
pub struct Layer {
    /// Project-relative, `\` separators; empty: nothing put on it yet.
    pub file: String,
    /// A shader's own picture.
    pub texture: String,
    pub fit: Fit,
    pub opacity: f32,
    /// Per cent of the screen.
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub sound: bool,
}

impl Default for Layer {
    fn default() -> Self {
        Self {
            file: String::new(),
            texture: String::new(),
            fit: Fit::Cover,
            opacity: 1.0,
            x: 0.0,
            y: 0.0,
            w: 100.0,
            h: 100.0,
            sound: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    pub id: String,
    pub show: u32,
    pub levels: Vec<String>,
    pub modes: Vec<String>,
    pub weight: f32,
    /// `any`, `none`, `video` or `tracks`.
    pub music: String,
    /// The tracks of `music = tracks`.
    pub tracks: Vec<String>,
    /// The module's playlists it plays beside those tracks (`playlists`), each in its own order.
    pub playlists: Vec<String>,
    pub hide: u32,
    /// The module cares that it is seen: it comes before every screen that does not.
    pub important: bool,
    /// The days it shows on, as written (`12-20..01-14, 03-08`); empty: every day.
    pub dates: String,
    /// The level the main menu stands on under this screen; empty: none.
    pub world: String,
    /// The pause menu stands on the game's own still frame under this screen (`game_frame`).
    pub game_frame: bool,
    /// How strongly that frame is blurred, 0 to 1.
    pub game_frame_blur: f32,
    /// A `[camera:<name>]` of that level's `overlay.things`; empty: its first one.
    pub camera: String,
    /// Where the level's clock starts, as written (`HH:MM`); empty: the computer's clock.
    pub time: String,
    /// The level's clock stands at `time` (`clock = stop`) instead of running on.
    pub clock_stops: bool,
    /// Seconds of the level's clock per real second while it runs.
    pub clock_speed: f32,
    /// The level's date, as written: `player` or empty (the season of the game's options),
    /// `computer` (the computer's calendar) or a day `MM-DD`.
    pub date: String,
    /// With a day of its own and a running clock, the date goes on at midnight (`days = run`).
    pub days_run: bool,
    /// The weathers the level goes through, as written (comma separated); empty: the one the game
    /// runs.
    pub weather: String,
    /// Hours of the level's clock each weather of a list lasts.
    pub weather_hours: f32,
    /// The list goes in a new order each pass (`weather_order = shuffle`).
    pub weather_shuffle: bool,
    /// Who drives the weather, as written: empty or `player` (the game's options), `atmosfear` or
    /// `climate`.
    pub weather_engine: String,
    /// Bottom first.
    pub layers: Vec<Layer>,
}

impl Default for Screen {
    fn default() -> Self {
        Self {
            id: String::new(),
            show: ALL,
            levels: Vec::new(),
            modes: Vec::new(),
            weight: 1.0,
            music: "any".to_owned(),
            tracks: Vec::new(),
            playlists: Vec::new(),
            hide: 0,
            important: false,
            dates: String::new(),
            world: String::new(),
            game_frame: false,
            game_frame_blur: 1.0,
            camera: String::new(),
            time: String::new(),
            clock_stops: false,
            clock_speed: 1.0,
            date: String::new(),
            days_run: false,
            weather: String::new(),
            weather_hours: WEATHER_HOURS,
            weather_shuffle: false,
            weather_engine: String::new(),
            layers: Vec::new(),
        }
    }
}

/// A track of the music: a sound by its name, or a plain file. Whether it is copyrighted is its
/// sound's to say (the sound asset, else the game's own list) - a track carries no mark.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub id: String,
    /// The sound it plays, by its game name (`sounds\<name>.ogg`); wins over `file`.
    pub sound: String,
    /// A plain `.ogg` of the project, project-relative: a file has no description.
    pub file: String,
    /// The shuffles it joins: the surfaces' and [`RADIO`].
    pub play: u32,
    pub weight: f32,
    pub volume: f32,
    /// The lines of its section no key of a track reads (the mark a track carried before it was
    /// its sound's among them), in their order: written back as they are.
    pub extra: Vec<(String, String)>,
}

impl Default for Track {
    fn default() -> Self {
        Self {
            id: String::new(),
            sound: String::new(),
            file: String::new(),
            play: 0,
            weight: 1.0,
            volume: 1.0,
            extra: Vec::new(),
        }
    }
}

impl Track {
    /// What the track plays: its sound when it names one.
    #[must_use]
    pub fn is_sound(&self) -> bool {
        !self.sound.trim().is_empty()
    }

    /// The value of a line no key reads, by its key.
    #[must_use]
    pub fn extra(&self, key: &str) -> Option<&str> {
        self.extra.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
    }
}

/// The order a playlist plays its tracks in.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Order {
    /// Every track once a pass, in a new order each pass.
    #[default]
    Shuffle,
    /// In the playlist's order, round and round.
    List,
}

impl Order {
    /// `list`; anything else is `shuffle`, as the game reads it.
    #[must_use]
    pub fn parse(v: &str) -> Self {
        if v.trim().eq_ignore_ascii_case("list") { Self::List } else { Self::Shuffle }
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Shuffle => "shuffle",
            Self::List => "list",
        }
    }
}

/// A named list of the module's tracks, played in its order where `play` says - the loading
/// screen, the menus, the radio as a station the player picks - and where a screen names it.
#[derive(Clone, Debug, PartialEq)]
pub struct Playlist {
    pub id: String,
    /// What the player reads: text or a string table id; empty: the id.
    pub title: String,
    /// Track ids, in order.
    pub tracks: Vec<String>,
    pub order: Order,
    /// The surfaces whose music it is and [`RADIO`]; a file that says nothing makes it a station of
    /// the radio alone, as playlists were before they played anywhere else.
    pub play: u32,
}

impl Default for Playlist {
    fn default() -> Self {
        Self {
            id: String::new(),
            title: String::new(),
            tracks: Vec::new(),
            order: Order::Shuffle,
            play: RADIO,
        }
    }
}

/// The interface's cursor, drawn by the module in place of the game's own (`[cursor]`).
#[derive(Clone, Debug, PartialEq)]
pub struct Cursor {
    /// A picture, a GIF, a video or a shader, project-relative; empty: the game's own cursor.
    pub file: String,
    /// A shader's own picture.
    pub texture: String,
    /// Its height, per cent of the screen's.
    pub size: f32,
    /// The point that clicks, per cent of the picture from its left top corner.
    pub point: [f32; 2],
}

impl Default for Cursor {
    fn default() -> Self {
        Self { file: String::new(), texture: String::new(), size: 5.0, point: [0.0; 2] }
    }
}

impl Cursor {
    /// The sizes the game takes, per cent of the screen's height.
    pub const SIZES: (f32, f32) = (1.0, 100.0);

    #[must_use]
    pub fn is_set(&self) -> bool {
        !self.file.trim().is_empty()
    }
}

/// The module's screens and music. The policy's sides are [`SIDES`]: `[0]` the loading screen,
/// `[1]` the main menu, `[2]` the pause menu - whose value counts only where `pause_stated` says the
/// file states it (read the policy through [`Screens::only_screens_of`] and its siblings).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Screens {
    pub only_screens: [bool; SIDES],
    pub only_music: [bool; SIDES],
    pub next_track: [bool; SIDES],
    /// [`STATED_SCREENS`], [`STATED_MUSIC`], [`STATED_END`]: the `pause_*` keys the file states.
    pub pause_stated: u8,
    pub screens: Vec<Screen>,
    pub tracks: Vec<Track>,
    pub playlists: Vec<Playlist>,
    /// `[radio] music = only`: this module's radio tracks are the radios' whole common music.
    pub only_radio: bool,
    pub cursor: Cursor,
}

/// C `atof`: the longest number at the start of the text (after white space), 0 without one.
#[must_use]
pub fn atof(s: &str) -> f64 {
    scan_number(s).map_or(0.0, |(v, _)| v)
}

/// A C `strtod` prefix: the number and the bytes it took (white space included).
fn scan_number(s: &str) -> Option<(f64, usize)> {
    let b = s.as_bytes();
    let mut i = 0;
    while b.get(i).is_some_and(|c| matches!(c, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)) {
        i += 1;
    }
    let start = i;
    if matches!(b.get(i), Some(b'+' | b'-')) {
        i += 1;
    }
    let digits_from = i;
    while b.get(i).is_some_and(u8::is_ascii_digit) {
        i += 1;
    }
    let mut digits = i - digits_from;
    if b.get(i) == Some(&b'.') {
        i += 1;
        let frac = i;
        while b.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        digits += i - frac;
    }
    if digits == 0 {
        return None;
    }
    if matches!(b.get(i), Some(b'e' | b'E')) {
        let mut j = i + 1;
        if matches!(b.get(j), Some(b'+' | b'-')) {
            j += 1;
        }
        let exp = j;
        while b.get(j).is_some_and(u8::is_ascii_digit) {
            j += 1;
        }
        if j > exp {
            i = j;
        }
    }
    s.get(start..i).and_then(|t| t.parse::<f64>().ok()).map(|v| (v, i))
}

/// `sscanf("%f %f %f %f")`: as many numbers as read from the start, up to `n`.
#[must_use]
pub fn scan_floats(s: &str, n: usize) -> Vec<f32> {
    let mut out = Vec::with_capacity(n);
    let mut rest = s;
    while out.len() < n {
        let Some((v, used)) = scan_number(rest) else { break };
        out.push(v as f32);
        rest = rest.get(used..).unwrap_or("");
    }
    out
}

/// Pieces between `sep`, trimmed, empty ones dropped.
#[must_use]
pub fn split(s: &str, sep: char) -> Vec<String> {
    s.split(sep)
        .map(|p| p.trim_matches([' ', '\t', '\r', '\n']))
        .filter(|p| !p.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The surfaces of a file's `show` / `play`: names separated by `,`, in any case as the game reads them.
#[must_use]
pub fn surfaces(value: &str) -> u32 {
    split(value, ',').iter().fold(0, |m, n| {
        m | match n.to_ascii_lowercase().as_str() {
            "loading" => LOADING,
            "menu" => MENU,
            "pause" => PAUSE,
            _ => 0,
        }
    })
}

/// Where a track plays (`play`): the surfaces and the radio.
#[must_use]
pub fn plays(value: &str) -> u32 {
    split(value, ',').iter().fold(0, |m, n| {
        m | match n.to_ascii_lowercase().as_str() {
            "radio" => RADIO,
            other => surfaces(other),
        }
    })
}

/// `loading, menu, pause, radio` as the file writes them.
#[must_use]
pub fn surfaces_text(mask: u32) -> String {
    let names: Vec<&str> = [(LOADING, "loading"), (MENU, "menu"), (PAUSE, "pause"), (RADIO, "radio")]
        .into_iter()
        .filter(|(b, _)| mask & b != 0)
        .map(|(_, n)| n)
        .collect();
    names.join(", ")
}

/// `%g` of a float, as the file writes numbers.
#[must_use]
pub fn number(v: f32) -> String {
    gz_luadata::format_g(f64::from(v), 6)
}

/// An id made of a name: lower case letters, digits and `_`.
#[must_use]
pub fn sanitize(name: &str) -> String {
    let out: String = name
        .bytes()
        .map(|c| match c {
            b'A'..=b'Z' => char::from(c - b'A' + b'a'),
            b'a'..=b'z' | b'0'..=b'9' | b'_' => char::from(c),
            _ => '_',
        })
        .collect();
    if out.is_empty() { "item".to_owned() } else { out }
}

fn unique_id(base: &str, taken: impl Fn(&str) -> bool) -> String {
    let mut id = sanitize(base);
    let mut n = 2u32;
    while taken(&id) {
        id = format!("{}_{n}", sanitize(base));
        n += 1;
    }
    id
}

/// Hours of the level's clock each weather of a screen's list lasts when the screen does not say.
pub const WEATHER_HOURS: f32 = 3.0;

/// The game's reading of a number key: the number clamped to its range, `fallback` when the value
/// does not start with one.
fn number_or(val: &str, fallback: f32, lo: f32, hi: f32) -> f32 {
    let t = val.trim();
    if t.starts_with(|c: char| c.is_ascii_digit() || matches!(c, '-' | '+' | '.')) {
        (atof(t) as f32).clamp(lo, hi)
    } else {
        fallback
    }
}

impl Screen {
    /// The weathers of `weather`, in order.
    #[must_use]
    pub fn weathers(&self) -> Vec<String> {
        split(&self.weather, ',')
    }

    /// Puts the screen on the game's frame or takes it off: a frame leaves no level under it, and
    /// the game shows it on the pause menu alone (`narrow`: the surfaces follow at once).
    pub fn stand_on_game_frame(&mut self, on: bool, narrow: bool) {
        self.game_frame = on;
        if on {
            self.world.clear();
            self.camera.clear();
            if narrow {
                self.show = PAUSE;
            }
        }
    }
}

/// What the game reads as yes: `true`, `1`, `yes`, `on`, any case.
#[must_use]
pub fn is_yes(val: &str) -> bool {
    ["true", "1", "yes", "on"].iter().any(|w| val.eq_ignore_ascii_case(w))
}

fn parse_screen_key(s: &mut Screen, key: &str, val: &str) {
    match key {
        "layer" => s.layers.push(Layer { file: val.to_owned(), ..Layer::default() }),
        "show" => s.show = surfaces(val),
        "levels" => s.levels = split(val, ','),
        "modes" => s.modes = split(val, ','),
        "weight" => s.weight = atof(val) as f32,
        "important" => s.important = is_yes(val),
        "dates" => s.dates = val.to_owned(),
        "world" => s.world = val.to_owned(),
        "game_frame" => s.game_frame = is_yes(val),
        "game_frame_blur" => s.game_frame_blur = number_or(val, 1.0, 0.0, 1.0),
        "camera" => s.camera = val.to_owned(),
        "time" => s.time = val.to_owned(),
        "clock" => s.clock_stops = val.eq_ignore_ascii_case("stop"),
        "clock_speed" => s.clock_speed = number_or(val, 1.0, 0.01, 1000.0),
        "date" => s.date = val.to_owned(),
        "days" => s.days_run = val.eq_ignore_ascii_case("run"),
        "weather" => s.weather = val.to_owned(),
        "weather_hours" => s.weather_hours = number_or(val, WEATHER_HOURS, 0.05, 240.0),
        "weather_order" => s.weather_shuffle = val.eq_ignore_ascii_case("shuffle"),
        "weather_engine" => s.weather_engine = val.to_owned(),
        "music" => {
            s.tracks.clear();
            if val.is_empty() || val == "any" {
                s.music = "any".to_owned();
            } else if val == "none" || val == "video" {
                s.music = val.to_owned();
            } else {
                s.music = "tracks".to_owned();
                s.tracks = split(val, ',');
            }
        }
        "playlists" => s.playlists = split(val, ','),
        "hide" => {
            s.hide = split(val, ',').iter().fold(0, |m, n| {
                m | match n.as_str() {
                    "bar" => HIDE_BAR,
                    "percent" => HIDE_PERCENT,
                    "stage" => HIDE_STAGE,
                    "tip" => HIDE_TIP,
                    _ => 0,
                }
            });
        }
        _ => {
            let Some(layer) = s.layers.last_mut() else { return };
            match key {
                "fit" => layer.fit = Fit::parse(val),
                "opacity" => layer.opacity = atof(val) as f32,
                "rect" => {
                    let v = scan_floats(val, 4);
                    for (slot, n) in
                        [&mut layer.x, &mut layer.y, &mut layer.w, &mut layer.h].into_iter().zip(v)
                    {
                        *slot = n;
                    }
                }
                "texture" => layer.texture = val.to_owned(),
                "sound" => layer.sound = !matches!(val, "false" | "0" | "no" | "off"),
                _ => {}
            }
        }
    }
}

fn parse_track_key(t: &mut Track, key: &str, val: &str) {
    match key {
        "sound" => t.sound = val.to_owned(),
        "file" => t.file = val.to_owned(),
        "play" => t.play = plays(val),
        "weight" => t.weight = atof(val) as f32,
        "volume" => t.volume = atof(val) as f32,
        _ => t.extra.push((key.to_owned(), val.to_owned())),
    }
}

fn parse_playlist_key(p: &mut Playlist, key: &str, val: &str) {
    match key {
        "title" => p.title = gz_mod::text::text_value(val),
        "tracks" => p.tracks = split(val, ','),
        "order" => p.order = Order::parse(val),
        "play" => p.play = plays(val),
        _ => {}
    }
}

fn parse_radio_key(s: &mut Screens, key: &str, val: &str) {
    if key == "music" {
        s.only_radio = val == "only";
    }
}

fn parse_cursor_key(c: &mut Cursor, key: &str, val: &str) {
    match key {
        "file" => val.clone_into(&mut c.file),
        "texture" => val.clone_into(&mut c.texture),
        "size" => c.size = atof(val) as f32,
        "point" => {
            for (slot, n) in c.point.iter_mut().zip(scan_floats(val, 2)) {
                *slot = n;
            }
        }
        _ => {}
    }
}

/// `key = value` with the key padded to 17, as a screens row is written.
fn row(key: &str, value: &str) -> String {
    format!("{key:<17} = {value}")
}

#[derive(Clone, Copy)]
enum Sec {
    Other,
    Screens,
    Screen(usize),
    Track(usize),
    Playlist(usize),
    Radio,
    Cursor,
}

impl Screens {
    /// The model of a manifest document: a section header read lower case,
    /// every `[screen.<id>]` header a screen of its own, keys and values as written.
    #[must_use]
    pub fn parse(doc: &ManifestDoc) -> Self {
        let mut s = Screens::default();
        let mut sec = Sec::Other;
        for item in doc.items() {
            match item {
                Item::Section(name) => {
                    let sn = name.to_ascii_lowercase();
                    sec = if sn == "screens" {
                        Sec::Screens
                    } else if let Some(id) = sn.strip_prefix("screen.").filter(|id| !id.is_empty()) {
                        s.screens.push(Screen { id: id.to_owned(), ..Screen::default() });
                        Sec::Screen(s.screens.len() - 1)
                    } else if let Some(id) = sn.strip_prefix("track.").filter(|id| !id.is_empty()) {
                        s.tracks.push(Track { id: id.to_owned(), ..Track::default() });
                        Sec::Track(s.tracks.len() - 1)
                    } else if let Some(id) = sn.strip_prefix("playlist.").filter(|id| !id.is_empty()) {
                        s.playlists.push(Playlist { id: id.to_owned(), ..Playlist::default() });
                        Sec::Playlist(s.playlists.len() - 1)
                    } else if sn == "radio" {
                        Sec::Radio
                    } else if sn == "cursor" {
                        Sec::Cursor
                    } else {
                        Sec::Other
                    };
                }
                Item::Entry { key, value, .. } => match sec {
                    Sec::Screens => {
                        let (only, next) = (value == "only", value == "next");
                        match key {
                            "loading_screens" => s.only_screens[0] = only,
                            "menu_screens" => s.only_screens[1] = only,
                            "loading_music" => s.only_music[0] = only,
                            "menu_music" => s.only_music[1] = only,
                            "loading_music_end" => s.next_track[0] = next,
                            "menu_music_end" => s.next_track[1] = next,
                            "pause_screens" => {
                                s.only_screens[PAUSE_SIDE] = only;
                                s.pause_stated |= STATED_SCREENS;
                            }
                            "pause_music" => {
                                s.only_music[PAUSE_SIDE] = only;
                                s.pause_stated |= STATED_MUSIC;
                            }
                            "pause_music_end" => {
                                s.next_track[PAUSE_SIDE] = next;
                                s.pause_stated |= STATED_END;
                            }
                            _ => {}
                        }
                    }
                    Sec::Screen(i) => {
                        if let Some(screen) = s.screens.get_mut(i) {
                            parse_screen_key(screen, key, value);
                        }
                    }
                    Sec::Track(i) => {
                        if let Some(track) = s.tracks.get_mut(i) {
                            parse_track_key(track, key, value);
                        }
                    }
                    Sec::Playlist(i) => {
                        if let Some(p) = s.playlists.get_mut(i) {
                            parse_playlist_key(p, key, value);
                        }
                    }
                    Sec::Radio => parse_radio_key(&mut s, key, value),
                    Sec::Cursor => parse_cursor_key(&mut s.cursor, key, value),
                    Sec::Other => {}
                },
                Item::Other => {}
            }
        }
        s
    }

    /// The lines of `[screens]`: empty when every policy is the default. A `pause_*` key is written
    /// whenever the model states it, whatever its value: left out, it follows the main menu's.
    #[must_use]
    pub fn policy_lines(&self) -> Vec<String> {
        let mut out = Vec::new();
        let stated = |bit: u8| self.pause_stated & bit != 0;
        for (side, name) in [(0, "loading"), (1, "menu")] {
            if self.only_screens[side] {
                out.push(row(&format!("{name}_screens"), "only"));
            }
            if self.only_music[side] {
                out.push(row(&format!("{name}_music"), "only"));
            }
        }
        if stated(STATED_SCREENS) {
            out.push(row("pause_screens", if self.only_screens[PAUSE_SIDE] { "only" } else { "mix" }));
        }
        if stated(STATED_MUSIC) {
            out.push(row("pause_music", if self.only_music[PAUSE_SIDE] { "only" } else { "mix" }));
        }
        if self.next_track[0] {
            out.push(row("loading_music_end", "next"));
        }
        if self.next_track[1] {
            out.push(row("menu_music_end", "next"));
        }
        if stated(STATED_END) {
            out.push(row("pause_music_end", if self.next_track[PAUSE_SIDE] { "next" } else { "loop" }));
        }
        out
    }

    /// Whether a side's screens are this module's alone, as the game reads the file: the pause
    /// menu follows the main menu unless the file states its own.
    #[must_use]
    pub fn only_screens_of(&self, side: usize) -> bool {
        self.only_screens[self.side_read(side, STATED_SCREENS)]
    }

    /// Whether a side's music is this module's alone ([`Screens::only_screens_of`]'s rule).
    #[must_use]
    pub fn only_music_of(&self, side: usize) -> bool {
        self.only_music[self.side_read(side, STATED_MUSIC)]
    }

    /// Whether a side's music goes on to the next track ([`Screens::only_screens_of`]'s rule).
    #[must_use]
    pub fn next_track_of(&self, side: usize) -> bool {
        self.next_track[self.side_read(side, STATED_END)]
    }

    /// The side whose value a side reads: the pause menu's own when stated, else the main menu's.
    fn side_read(&self, side: usize, bit: u8) -> usize {
        match side.min(SIDES - 1) {
            PAUSE_SIDE if self.pause_stated & bit == 0 => 1,
            s => s,
        }
    }

    /// Whether the pause menu states the policy `bit` itself ([`STATED_SCREENS`], ...).
    #[must_use]
    pub fn pause_states(&self, bit: u8) -> bool {
        self.pause_stated & bit != 0
    }

    /// The pause menu's key of `bit` left out again: it follows the main menu.
    pub fn follow_menu(&mut self, bit: u8) {
        self.pause_stated &= !bit;
        let slot = match bit {
            STATED_SCREENS => &mut self.only_screens[PAUSE_SIDE],
            STATED_MUSIC => &mut self.only_music[PAUSE_SIDE],
            _ => &mut self.next_track[PAUSE_SIDE],
        };
        *slot = false;
    }

    /// The lines of a screen's section.
    #[must_use]
    pub fn screen_lines(d: &Screen) -> Vec<String> {
        let mut out = vec![row("show", &surfaces_text(d.show))];
        if !d.levels.is_empty() {
            out.push(row("levels", &d.levels.join(", ")));
        }
        if !d.modes.is_empty() {
            out.push(row("modes", &d.modes.join(", ")));
        }
        if d.weight != 1.0 {
            out.push(row("weight", &number(d.weight)));
        }
        if d.important {
            out.push(row("important", "true"));
        }
        if !d.dates.trim().is_empty() {
            out.push(row("dates", d.dates.trim()));
        }
        if d.music == "tracks" {
            out.push(row("music", &d.tracks.join(", ")));
        } else if d.music != "any" {
            out.push(row("music", &d.music));
        }
        if !d.playlists.is_empty() {
            out.push(row("playlists", &d.playlists.join(", ")));
        }
        if d.hide != 0 {
            let names: Vec<&str> =
                [(HIDE_BAR, "bar"), (HIDE_PERCENT, "percent"), (HIDE_STAGE, "stage"), (HIDE_TIP, "tip")]
                    .into_iter()
                    .filter(|(b, _)| d.hide & b != 0)
                    .map(|(_, n)| n)
                    .collect();
            out.push(row("hide", &names.join(", ")));
        }
        if d.game_frame {
            out.push(row("game_frame", "true"));
        }
        if d.game_frame_blur != 1.0 {
            out.push(row("game_frame_blur", &number(d.game_frame_blur)));
        }
        for (key, value) in [("world", &d.world), ("camera", &d.camera), ("time", &d.time)] {
            if !value.trim().is_empty() {
                out.push(row(key, value.trim()));
            }
        }
        if d.clock_stops {
            out.push(row("clock", "stop"));
        }
        if d.clock_speed != 1.0 {
            out.push(row("clock_speed", &number(d.clock_speed)));
        }
        if !d.date.trim().is_empty() {
            out.push(row("date", d.date.trim()));
        }
        if d.days_run {
            out.push(row("days", "run"));
        }
        if !d.weather.trim().is_empty() {
            out.push(row("weather", d.weather.trim()));
        }
        if d.weather_hours != WEATHER_HOURS {
            out.push(row("weather_hours", &number(d.weather_hours)));
        }
        if d.weather_shuffle {
            out.push(row("weather_order", "shuffle"));
        }
        if !d.weather_engine.trim().is_empty() {
            out.push(row("weather_engine", d.weather_engine.trim()));
        }
        for l in &d.layers {
            out.push(row("layer", &l.file));
            match l.fit {
                Fit::Contain => out.push(row("fit", "contain")),
                Fit::Stretch => out.push(row("fit", "stretch")),
                Fit::Cover => {}
            }
            if l.opacity != 1.0 {
                out.push(row("opacity", &number(l.opacity)));
            }
            if l.x != 0.0 || l.y != 0.0 || l.w != 100.0 || l.h != 100.0 {
                out.push(row(
                    "rect",
                    &format!("{} {} {} {}", number(l.x), number(l.y), number(l.w), number(l.h)),
                ));
            }
            if !l.texture.is_empty() {
                out.push(row("texture", &l.texture));
            }
            if !l.sound {
                out.push(row("sound", "false"));
            }
        }
        out
    }

    /// The lines of a track's section.
    #[must_use]
    pub fn track_lines(t: &Track) -> Vec<String> {
        let mut out = Vec::new();
        if !t.sound.is_empty() {
            out.push(row("sound", &t.sound));
        }
        if !t.file.is_empty() || t.sound.is_empty() {
            out.push(row("file", &t.file));
        }
        if t.play != 0 {
            out.push(row("play", &surfaces_text(t.play)));
        }
        if t.weight != 1.0 {
            out.push(row("weight", &number(t.weight)));
        }
        if t.volume != 1.0 {
            out.push(row("volume", &number(t.volume)));
        }
        out.extend(t.extra.iter().map(|(k, v)| row(k, v)));
        out
    }

    /// The lines of a playlist's section.
    #[must_use]
    pub fn playlist_lines(p: &Playlist) -> Vec<String> {
        let mut out = Vec::new();
        if !p.title.is_empty() {
            out.push(row("title", &gz_mod::text::display_value(&p.title, false)));
        }
        out.push(row("tracks", &p.tracks.join(", ")));
        if p.order == Order::List {
            out.push(row("order", "list"));
        }
        if p.play != RADIO {
            let plays = if p.play == 0 { "none".to_owned() } else { surfaces_text(p.play) };
            out.push(row("play", &plays));
        }
        out
    }

    /// The lines of `[radio]`: empty when the radio mixes in.
    #[must_use]
    pub fn radio_lines(&self) -> Vec<String> {
        if self.only_radio { vec![row("music", "only")] } else { Vec::new() }
    }

    /// The lines of `[cursor]`: empty when the cursor is the game's own.
    #[must_use]
    pub fn cursor_lines(&self) -> Vec<String> {
        let (c, own) = (&self.cursor, Cursor::default());
        let mut out = Vec::new();
        for (key, file) in [("file", &c.file), ("texture", &c.texture)] {
            if !file.is_empty() {
                out.push(row(key, file));
            }
        }
        if c.size != own.size {
            out.push(row("size", &number(c.size)));
        }
        if c.point != own.point {
            out.push(row("point", &format!("{} {}", number(c.point[0]), number(c.point[1]))));
        }
        out
    }

    /// The edits that make `doc` hold this model. Sections that keep their names and order are
    /// rewritten in place (the author's comments around them stay); when screens or tracks were
    /// added, removed, renamed or reordered, their sections are written anew in the model's
    /// order, after the rest of the file.
    #[must_use]
    pub fn edits(&self, doc: &ManifestDoc) -> Vec<Edit> {
        let mut out = vec![
            Edit::lines("screens", self.policy_lines()),
            Edit::lines("radio", self.radio_lines()),
            Edit::lines("cursor", self.cursor_lines()),
        ];
        let screens: Vec<(String, Vec<String>)> =
            self.screens.iter().map(|d| (format!("screen.{}", d.id), Self::screen_lines(d))).collect();
        let tracks: Vec<(String, Vec<String>)> =
            self.tracks.iter().map(|t| (format!("track.{}", t.id), Self::track_lines(t))).collect();
        let playlists: Vec<(String, Vec<String>)> =
            self.playlists.iter().map(|p| (format!("playlist.{}", p.id), Self::playlist_lines(p))).collect();
        for (prefix, want) in [("screen.", screens), ("track.", tracks), ("playlist.", playlists)] {
            let have: Vec<String> = doc
                .sections_with_prefix(prefix)
                .into_iter()
                .filter(|n| n.len() > prefix.len())
                .map(str::to_ascii_lowercase)
                .collect();
            let same = have.len() == want.len()
                && have.iter().zip(&want).all(|(h, (w, _))| *h == w.to_ascii_lowercase());
            if !same {
                out.extend(have.into_iter().map(|section| Edit::RemoveSection { section }));
            }
            out.extend(want.into_iter().map(|(section, lines)| Edit::SetLines { section, lines }));
        }
        out
    }

    #[must_use]
    pub fn screen(&self, id: &str) -> Option<&Screen> {
        self.screens.iter().find(|d| d.id == id)
    }

    pub fn screen_mut(&mut self, id: &str) -> Option<&mut Screen> {
        self.screens.iter_mut().find(|d| d.id == id)
    }

    #[must_use]
    pub fn track(&self, id: &str) -> Option<&Track> {
        self.tracks.iter().find(|d| d.id == id)
    }

    pub fn track_mut(&mut self, id: &str) -> Option<&mut Track> {
        self.tracks.iter_mut().find(|d| d.id == id)
    }

    /// A screen id made of `base` that no screen has.
    #[must_use]
    pub fn new_screen_id(&self, base: &str) -> String {
        unique_id(base, |id| self.screen(id).is_some())
    }

    /// A track id made of `base` that no track has.
    #[must_use]
    pub fn new_track_id(&self, base: &str) -> String {
        unique_id(base, |id| self.track(id).is_some())
    }

    #[must_use]
    /// A playlist by its id, in any case as the game reads section names.
    pub fn playlist(&self, id: &str) -> Option<&Playlist> {
        self.playlists.iter().find(|p| p.id.eq_ignore_ascii_case(id))
    }

    pub fn playlist_mut(&mut self, id: &str) -> Option<&mut Playlist> {
        self.playlists.iter_mut().find(|p| p.id.eq_ignore_ascii_case(id))
    }

    /// A playlist id made of `base` that no playlist has.
    #[must_use]
    pub fn new_playlist_id(&self, base: &str) -> String {
        unique_id(base, |id| self.playlist(id).is_some())
    }

    /// Takes a playlist out, and out of every screen that names it.
    pub fn remove_playlist(&mut self, id: &str) {
        self.playlists.retain(|p| p.id != id);
        for d in &mut self.screens {
            d.playlists.retain(|p| p != id);
        }
    }

    /// Takes a track out, and out of every screen and playlist that names it.
    pub fn remove_track(&mut self, id: &str) {
        self.tracks.retain(|t| t.id != id);
        for p in &mut self.playlists {
            p.tracks.retain(|t| t != id);
        }
        for d in &mut self.screens {
            d.tracks.retain(|t| t != id);
            if d.music == "tracks" && d.tracks.is_empty() {
                "any".clone_into(&mut d.music);
            }
        }
    }
}
