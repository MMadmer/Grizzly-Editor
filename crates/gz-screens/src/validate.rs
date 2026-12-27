//! What is wrong with the screens and music. Each line starts with
//! its code: `E4nn` stops a build, `W4nn` does not.
//!
//! `E401` a layer's, a cursor's or a track's file does not exist, `E402` a layer's file is no kind the game
//! shows, `E403` a screen names a track the module does not have, `E404` a shader has no `.ps`
//! (or `.s`) beside it, `E408` the build leaves out a file a screen needs, `E409` a track's file is
//! not an `.ogg`; `W405` a layer or a cursor nothing was put on, `W406` a screen with no layers, `W407` a level
//! the linked game lacks, `W410` a track that plays nowhere, `W411` a screen asks for a video's
//! sound and has no video; `E412` a playlist names a track the module does not have, `W413` a
//! playlist without tracks, `W414` a playlist's title the game cannot show (outside cp1251);
//! `W415` a track that names a sound and a file (the sound plays), `E416` a track's sound that
//! neither the module nor the linked game has, `W417` a track that still says `copyrighted` or
//! `streamer` (the mark is its sound's), `E418` a track that names no music; `E419` a screen's
//! `dates` that are no days, `E420` its `time` that is no time of day, `W421` a screen on a level
//! that names other surfaces than the main menu (the game narrows it), `E422` a level that is no
//! level name or neither the module's nor the linked game's, `W423` a level or a weather nobody can
//! check (no linked game), `E424` a weather neither the game nor the module has, `W425` a camera the
//! level's scenes do not have, `W426` a key the linked game does not read (it lacks `screen-rules`
//! or `menu-worlds`); `E429` a screen names a playlist the module does not have, `W431` a screen on the game's frame that
//! names another surface or a level, `W430` a playlist
//! that plays nowhere.

use std::collections::BTreeMap;
use std::path::Path;

use gz_media::sound::{Facts, Mark};
use gz_mod::{Issue, Spot};

use crate::import::{FileKind, extension, file_kind};
use crate::model::{Cursor, MENU, PAUSE, Screen, Screens, Track};

/// The ability a game states when it reads the pause menu's keys, `important` and `dates`.
pub const SCREEN_RULES: &str = gz_game::version::words::SCREEN_RULES;
/// The ability a game states when a main menu screen may stand on a level (`world`).
pub const MENU_WORLDS: &str = gz_game::version::words::MENU_WORLDS;
/// The ability a game states when a pause menu screen may stand on its own frame (`game_frame`).
pub const PAUSE_FRAME: &str = gz_game::version::words::PAUSE_FRAME;

/// The ability a game states when it draws a module's cursor (`[cursor]`).
pub const MODULE_CURSOR: &str = gz_game::version::words::MODULE_CURSOR;

/// What the editor knows of the names a screen's level takes, and of the linked game.
#[derive(Clone, Debug, Default)]
pub struct Known {
    /// The linked game's levels; `None` while they are not known.
    pub game_levels: Option<Vec<String>>,
    /// The module's own levels: its scenes that lie over no level of the game, its built levels.
    pub own_levels: Vec<String>,
    /// The weathers of the game and of the module; `None` while the game's are not known.
    pub weathers: Option<Vec<String>>,
    /// The cameras the module's scenes give a level, by the level's name in lower case; `None`
    /// while the scenes are not read. The game looks for a screen's camera among its own module's.
    pub cameras: Option<BTreeMap<String, Vec<String>>>,
    /// What the linked game states; `None` without a linked game.
    pub abilities: Option<Abilities>,
}

/// What the linked game says it reads of the screens.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Abilities {
    pub screen_rules: bool,
    pub menu_worlds: bool,
    pub pause_frame: bool,
    pub module_cursor: bool,
}

impl Known {
    /// Whether `level` is the module's own or the linked game's; `None` when that cannot be told
    /// (a level of no list, and the game's not known).
    #[must_use]
    pub fn has_level(&self, level: &str) -> Option<bool> {
        let named = |l: &[String]| l.iter().any(|k| k.eq_ignore_ascii_case(level));
        if named(&self.own_levels) {
            return Some(true);
        }
        self.game_levels.as_deref().map(named)
    }

    /// Whether the game or the module has the weather; `None` when it cannot be told.
    #[must_use]
    pub fn has_weather(&self, weather: &str) -> Option<bool> {
        self.weathers.as_deref().map(|w| w.iter().any(|k| k.eq_ignore_ascii_case(weather)))
    }

    /// Every level a screen may stand on: the module's own first, then the game's, once each.
    #[must_use]
    pub fn levels(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for l in self.own_levels.iter().chain(self.game_levels.iter().flatten()) {
            if !out.iter().any(|k| k.eq_ignore_ascii_case(l)) {
                out.push(l.clone());
            }
        }
        out
    }
}

/// A level's name as the game takes one: a-z, 0-9 and `_` (read lower case).
#[must_use]
pub fn plain_level(name: &str) -> bool {
    !name.is_empty() && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// `%d` of C's `sscanf`: white space, a sign, digits; what follows is left.
fn scan_int(text: &str) -> Option<(i64, &str)> {
    let t = text.trim_start();
    let digits_at = usize::from(t.starts_with(['+', '-']));
    let end = t[digits_at..].find(|c: char| !c.is_ascii_digit()).map_or(t.len(), |e| e + digits_at);
    if end == digits_at {
        return None;
    }
    Some((t[..end].parse().ok()?, &t[end..]))
}

/// A day as the game reads one: `MM-DD`, the month 1 to 12, the day 1 to 31.
fn scan_day(text: &str) -> Option<(i64, i64)> {
    let (month, rest) = scan_int(text)?;
    let (day, _) = scan_int(rest.strip_prefix('-')?)?;
    ((1..=12).contains(&month) && (1..=31).contains(&day)).then_some((month, day))
}

/// The first part of a `dates` value that is no day and no range of days, as the game reads it
/// (`MM-DD..MM-DD` and `MM-DD`, separated by commas); `None` when every part reads.
#[must_use]
pub fn bad_dates(value: &str) -> Option<String> {
    crate::model::split(value, ',').into_iter().find(|part| {
        let ok = match part.split_once("..") {
            Some((from, to)) => scan_day(from).is_some() && scan_day(to).is_some(),
            None => scan_day(part).is_some(),
        };
        !ok
    })
}

/// A screen's `date` as the game reads it: `player` (or empty), `computer`, or a day of the year
/// `MM-DD` - the day of the 365-day year from 0, 1 January. `None`: the game does not read it.
#[must_use]
pub fn date_reads(value: &str) -> Option<ScreenDate> {
    const BEFORE: [i64; 12] = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    const LENGTH: [i64; 12] = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    let t = value.trim();
    if t.is_empty() || t.eq_ignore_ascii_case("player") {
        return Some(ScreenDate::Player);
    }
    if t.eq_ignore_ascii_case("computer") {
        return Some(ScreenDate::Computer);
    }
    let (month, day) = scan_day(t)?;
    let m = usize::try_from(month - 1).ok()?;
    (day <= LENGTH[m]).then(|| ScreenDate::Day(BEFORE[m] + day - 1))
}

/// What a screen's `date` says.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenDate {
    /// The season of the game's options.
    Player,
    /// The computer's calendar.
    Computer,
    /// A day of the year from 0.
    Day(i64),
}

/// Whether a `time` reads as the game reads one: `HH:MM`, hours 0 to 23, minutes 0 to 59.
#[must_use]
pub fn time_reads(value: &str) -> bool {
    let Some((hours, rest)) = scan_int(value) else { return false };
    let Some((minutes, _)) = rest.strip_prefix(':').and_then(scan_int) else { return false };
    (0..24).contains(&hours) && (0..60).contains(&minutes)
}

/// The problems of one screen's season and level (`dates`, `time`, `world`, `camera`,
/// `weather`) and of the keys the linked game does not read.
fn level_issues(d: &Screen, known: &Known, problems: &mut Vec<Issue>) {
    let tag = format!("screen {}: ", d.id);
    let section = format!("screen.{}", d.id);
    let at = |key: &str| Spot::key(&section, key);
    let mut said = |code: &'static str, text: String, key: &str| {
        problems.push(Issue::new(code, format!("{tag}{text}"), at(key)));
    };
    if let Some(bad) = bad_dates(&d.dates) {
        said(
            "E419",
            format!(
                "'{bad}' is no day and no range of days: dates takes MM-DD..MM-DD ranges and MM-DD days, comma separated"
            ),
            "dates",
        );
    }
    let time = d.time.trim();
    if !time.is_empty() && !time_reads(time) {
        said("E420", format!("'{time}' is no time of day: time takes HH:MM, from 00:00 to 23:59"), "time");
    }
    let date = date_reads(&d.date);
    if date.is_none() {
        said(
            "E427",
            format!("'{}' is no date: date takes player, computer or a day of the year MM-DD", d.date.trim()),
            "date",
        );
    }
    if d.days_run && !matches!(date, Some(ScreenDate::Day(_))) {
        said(
            "W428",
            "days = run lets a day of the screen's own go on at midnight; the date is not such a day, so it changes nothing".to_owned(),
            "days",
        );
    }
    let world = d.world.trim();
    if d.game_frame && !world.is_empty() {
        said(
            "W431",
            "it stands on a level: the game's frame is the pause menu's, and the game leaves it out"
                .to_owned(),
            "game_frame",
        );
    } else if d.game_frame && d.show & !PAUSE != 0 {
        said(
            "W431",
            "it stands on the game's frame, and the game shows such a screen on the pause menu only: the other surfaces it names are left out".to_owned(),
            "show",
        );
    }
    if !world.is_empty() {
        if d.show & !MENU != 0 {
            said(
                "W421",
                "it stands on a level, and the game shows such a screen on the main menu only: the other surfaces it names are left out".to_owned(),
                "show",
            );
        }
        if !plain_level(world) {
            said(
                "E422",
                format!("'{world}' is no level name (a-z, 0-9 and _): the screen stands on no level"),
                "world",
            );
        } else {
            match known.has_level(world) {
                Some(true) => {}
                Some(false) => said(
                    "E422",
                    format!(
                        "there is no level '{world}': neither the module nor the linked game has one, and the game does not draw the screen"
                    ),
                    "world",
                ),
                None => said(
                    "W423",
                    format!("the linked game's levels are not known, so the level '{world}' is not checked"),
                    "world",
                ),
            }
        }
        let camera = d.camera.trim();
        let none = Vec::new();
        if !camera.is_empty()
            && let Some(all) = &known.cameras
            && let cameras = all.get(&world.to_ascii_lowercase()).unwrap_or(&none)
            && !cameras.iter().any(|c| c.eq_ignore_ascii_case(camera))
        {
            let text = if cameras.is_empty() {
                format!(
                    "the module gives the level '{world}' no camera named '{camera}': it has none, and the game looks at the level from above its middle"
                )
            } else {
                format!(
                    "the module gives the level '{world}' no camera named '{camera}' - its cameras are {}",
                    cameras.join(", ")
                )
            };
            said("W425", text, "camera");
        }
    }
    for weather in d.weathers() {
        let weather = weather.as_str();
        match known.has_weather(weather) {
            Some(true) => {}
            Some(false) => said(
                "E424",
                format!(
                    "there is no weather '{weather}': neither the linked game nor the module has one (configs\\environment\\weathers)"
                ),
                "weather",
            ),
            None => said(
                "W423",
                format!(
                    "the linked game's weathers are not known, so the weather '{weather}' is not checked"
                ),
                "weather",
            ),
        }
    }
    let Some(game) = known.abilities else { return };
    if !game.screen_rules && (d.important || !d.dates.trim().is_empty()) {
        let key = if d.important { "important" } else { "dates" };
        said(
            "W426",
            format!(
                "the linked game does not read important and dates (it does not state {SCREEN_RULES}): it draws the screen among the others on every day"
            ),
            key,
        );
    }
    if !game.pause_frame && d.game_frame {
        said(
            "W426",
            format!(
                "the linked game stands no screen on its own frame (it does not state {PAUSE_FRAME}): it draws the layers alone"
            ),
            "game_frame",
        );
    }
    if !game.menu_worlds && !world.is_empty() {
        let what = if d.layers.is_empty() {
            "it has no layers, so it never shows the screen"
        } else {
            "it draws the layers alone"
        };
        said(
            "W426",
            format!("the linked game stands no screen on a level (it does not state {MENU_WORLDS}): {what}"),
            "world",
        );
    }
}

/// The problems of a file the module draws - a screen's layer or the cursor - and of its shader's
/// other half and texture. `lead` opens each sentence; `said` takes the code, the sentence and
/// whether it is about the texture.
fn picture_issues(
    file: &str,
    texture: &str,
    lead: &str,
    exists: &dyn Fn(&str) -> bool,
    outside: &dyn Fn(&str) -> bool,
    said: &mut dyn FnMut(&'static str, String, bool),
) {
    let kind = file_kind(file);
    if matches!(kind, FileKind::None | FileKind::Music | FileKind::Convert) {
        said("E402", format!("{lead}the game shows no {} file", extension(file)), false);
    } else if !exists(file) {
        said("E401", format!("{lead}the file does not exist: {file}"), false);
    } else if outside(file) {
        said("E408", format!("{lead}the build leaves this file out: {file}"), false);
    }
    if kind == FileKind::Shader && exists(file) && !exists(&format!("{}.ps", without_ext(file))) {
        said("E404", format!("{lead}there is no .ps beside this shader"), false);
    }
    if kind == FileKind::Shader && extension(file) == ".ps" && !exists(&format!("{}.s", without_ext(file))) {
        said("E404", format!("{lead}there is no .s beside this shader"), false);
    }
    if !texture.is_empty() && !exists(texture) {
        said("E401", format!("{lead}the shader's texture does not exist: {texture}"), true);
    }
}

/// The problems of the module's cursor.
fn cursor_issues(
    c: &Cursor,
    exists: &dyn Fn(&str) -> bool,
    outside: &dyn Fn(&str) -> bool,
    known: &Known,
    problems: &mut Vec<Issue>,
) {
    const SECTION: &str = "cursor";
    if *c == Cursor::default() {
        return;
    }
    let mut said = |code: &'static str, text: String, spot: Spot| {
        problems.push(Issue::new(code, format!("cursor: {text}"), spot));
    };
    if !c.is_set() {
        said("W405", "it names no file, so the game draws its own".to_owned(), Spot::section(SECTION));
        return;
    }
    if known.abilities.is_some_and(|game| !game.module_cursor) {
        said(
            "W426",
            format!(
                "the linked game draws no module's cursor (it does not state {MODULE_CURSOR}): it draws its own"
            ),
            Spot::section(SECTION),
        );
    }
    if file_kind(&c.file) == FileKind::Page {
        said(
            "E402",
            "a page is no cursor: a picture, a GIF, a video or a shader is".to_owned(),
            Spot::key(SECTION, "file"),
        );
        return;
    }
    picture_issues(&c.file, &c.texture, "", exists, outside, &mut |code, text, texture| {
        said(code, text, Spot::key(SECTION, if texture { "texture" } else { "file" }));
    });
}

/// The whole path without its extension (`substr(0, rfind('.'))`).
fn without_ext(file: &str) -> &str {
    file.rfind('.').and_then(|d| file.get(..d)).unwrap_or(file)
}

/// The problems of `s` as lines, each starting with its code (see [`issues`]).
pub fn validate(
    root: &Path,
    s: &Screens,
    outside: &dyn Fn(&str) -> bool,
    known: &Known,
    sounds: &dyn Fn(&str) -> Facts,
) -> Vec<String> {
    issues(root, s, outside, known, sounds).iter().map(Issue::line).collect()
}

/// What a track that still carries the mark is told, at the key's line, and what `screens.set`
/// refuses `copyrighted` and `streamer` with: the mark is the sound's, and where to set it.
/// `asset` is the module's sound asset the track plays, when it plays one.
#[must_use]
pub fn mark_moved(key: &str, track: &Track, asset: Option<&str>) -> String {
    let lead = format!(
        "{key} is no key of a track: whether music is copyrighted, and what plays instead in the streamer mode, is its sound's to say"
    );
    match asset {
        Some(a) => {
            format!("{lead} - tick Copyrighted in its sound asset {a} (its copyrighted and streamer keys)")
        }
        None if track.is_sound() => format!(
            "{lead} - the track plays the game's sound {}, which the game's own list describes",
            track.sound
        ),
        None => format!(
            "{lead} - make the track a sound first (Make It a Sound; screens.set action=track_sound id={}), then tick Copyrighted in its sound asset",
            track.id
        ),
    }
}

/// The problems of `s`, each with the section and the key of `mod.ltx` it is about: a layer's
/// file at its `layer` line, a track's file at its `file` line, a screen without layers at its
/// header. `outside` says whether the build leaves a project path out; `known` what the linked
/// game and the project say of levels, weathers, cameras and abilities (W407 is not checked while
/// the game's levels are not known); `sounds` says what a sound name is to the streamer mode and
/// whose it is. Blocking: a file is looked for on the disk.
pub fn issues(
    root: &Path,
    s: &Screens,
    outside: &dyn Fn(&str) -> bool,
    known: &Known,
    sounds: &dyn Fn(&str) -> Facts,
) -> Vec<Issue> {
    let exists = |rel: &str| root.join(rel.replace('/', "\\")).is_file();
    let mut problems = Vec::new();
    if s.pause_stated != 0
        && let Some(game) = known.abilities
        && !game.screen_rules
    {
        let key = ["pause_screens", "pause_music", "pause_music_end"]
            .into_iter()
            .zip([crate::model::STATED_SCREENS, crate::model::STATED_MUSIC, crate::model::STATED_END])
            .find(|(_, bit)| s.pause_states(*bit))
            .map_or("pause_screens", |(k, _)| k);
        problems.push(Issue::new(
            "W426",
            format!("the linked game reads no pause_* key (it does not state {SCREEN_RULES}): its pause menu follows the main menu's"),
            Spot::key("screens", key),
        ));
    }
    cursor_issues(&s.cursor, &exists, outside, known, &mut problems);
    for d in &s.screens {
        let tag = format!("screen {}: ", d.id);
        let section = format!("screen.{}", d.id);
        let at = |key: &str| Spot::key(&section, key);
        level_issues(d, known, &mut problems);
        // a screen on a level or on the game's frame shows it, layers or none
        if d.layers.is_empty() && d.world.trim().is_empty() && !d.game_frame {
            problems.push(Issue::new(
                "W406",
                format!("{tag}it has no layers, so it is never shown"),
                Spot::section(&section),
            ));
        }
        let mut video = false;
        for (i, l) in d.layers.iter().enumerate() {
            let (n, layer) = (format!("layer {}", i + 1), Spot::within(&section, "layer", i, None));
            let mut said = |code: &'static str, text: String, spot: &Spot| {
                problems.push(Issue::new(code, format!("{tag}{text}"), spot.clone()));
            };
            if l.file.is_empty() {
                said("W405", format!("{n} is empty and is not drawn"), &layer);
                continue;
            }
            video |= file_kind(&l.file) == FileKind::Video;
            let texture = Spot::within(&section, "layer", i, Some("texture"));
            picture_issues(
                &l.file,
                &l.texture,
                &format!("{n}: "),
                &exists,
                outside,
                &mut |code, text, of_texture| {
                    said(code, text, if of_texture { &texture } else { &layer });
                },
            );
        }
        if d.music == "tracks" {
            for t in &d.tracks {
                if s.track(t).is_none() {
                    problems.push(Issue::new(
                        "E403",
                        format!("{tag}it names a track the module does not have: {t}"),
                        at("music"),
                    ));
                }
            }
        }
        for p in d.playlists.iter().filter(|p| s.playlist(p).is_none()) {
            problems.push(Issue::new(
                "E429",
                format!("{tag}it names a playlist the module does not have: {p}"),
                at("playlists"),
            ));
        }
        if !d.playlists.is_empty()
            && let Some(game) = known.abilities
            && !game.screen_rules
        {
            problems.push(Issue::new(
                "W426",
                format!("{tag}the linked game plays no playlist on a screen (it does not state {SCREEN_RULES}): it plays the screen's music without them"),
                at("playlists"),
            ));
        }
        if d.music == "video" && !video {
            problems.push(Issue::new(
                "W411",
                format!("{tag}it asks for a video's sound and has no video"),
                at("music"),
            ));
        }
        // a level of the module's own is a level too
        for level in d.levels.iter().filter(|l| known.has_level(l) == Some(false)) {
            problems.push(Issue::new(
                "W407",
                format!("{tag}neither the linked game nor the module has a level {level}"),
                at("levels"),
            ));
        }
    }
    for t in &s.tracks {
        let tag = format!("track {}: ", t.id);
        let section = format!("track.{}", t.id);
        let file = Spot::key(&section, "file");
        if t.is_sound() {
            let at = Spot::key(&section, "sound");
            if !t.file.trim().is_empty() {
                problems.push(Issue::new(
                    "W415",
                    format!(
                        "{tag}it names its music twice, by sound and by file: the sound plays, {} does not",
                        t.file
                    ),
                    file,
                ));
            }
            if sounds(&t.sound).mark == Mark::Missing {
                problems.push(Issue::new(
                    "E416",
                    format!(
                        "{tag}nobody has the sound {}: no sound asset of the module publishes it, and the linked game has none of that name",
                        t.sound
                    ),
                    at,
                ));
            }
        } else if t.file.trim().is_empty() {
            problems.push(Issue::new(
                "E418",
                format!(
                    "{tag}it names no music: sound = <a sound's name> or file = <an .ogg of the project>"
                ),
                Spot::section(&section),
            ));
        } else if extension(&t.file) != ".ogg" {
            problems.push(Issue::new(
                "E409",
                format!("{tag}the game plays .ogg files only: {}", t.file),
                file,
            ));
        } else if !exists(&t.file) {
            problems.push(Issue::new("E401", format!("{tag}the file does not exist: {}", t.file), file));
        } else if outside(&t.file) {
            problems.push(Issue::new(
                "E408",
                format!("{tag}the build leaves this file out: {}", t.file),
                file,
            ));
        }
        let named = s.screens.iter().any(|d| d.music == "tracks" && d.tracks.contains(&t.id))
            || s.playlists.iter().any(|p| p.tracks.contains(&t.id));
        if t.play == 0 && !named {
            problems.push(Issue::new(
                "W410",
                format!("{tag}it joins no shuffle and no screen or playlist names it, so it never plays"),
                Spot::section(&section),
            ));
        }
        for key in gz_mod::reference::TRACK_MARK_KEYS {
            if t.extra(key).is_some() {
                let asset = if t.is_sound() { sounds(&t.sound).asset } else { None };
                problems.push(Issue::new(
                    "W417",
                    format!("{tag}{}", mark_moved(key, t, asset.as_deref())),
                    Spot::key(&section, key),
                ));
            }
        }
    }
    for p in &s.playlists {
        let tag = format!("playlist {}: ", p.id);
        let section = format!("playlist.{}", p.id);
        if p.tracks.is_empty() {
            problems.push(Issue::new(
                "W413",
                format!("{tag}it has no tracks, so it plays nothing"),
                Spot::section(&section),
            ));
        }
        for t in &p.tracks {
            if s.track(t).is_none() {
                problems.push(Issue::new(
                    "E412",
                    format!("{tag}it names a track the module does not have: {t}"),
                    Spot::key(&section, "tracks"),
                ));
            }
        }
        let named = s.screens.iter().any(|d| d.playlists.iter().any(|n| n.eq_ignore_ascii_case(&p.id)));
        if p.play == 0 && !named {
            problems.push(Issue::new(
                "W430",
                format!("{tag}it plays nowhere and no screen names it, so it never plays"),
                Spot::key(&section, "play"),
            ));
        }
        if p.play != crate::model::RADIO
            && let Some(game) = known.abilities
            && !game.screen_rules
        {
            problems.push(Issue::new(
                "W426",
                format!("{tag}the linked game reads no play of a playlist (it does not state {SCREEN_RULES}): it is a station of the radio alone"),
                Spot::key(&section, "play"),
            ));
        }
        if let Some(bad) = gz_mod::text::outside_cp1251(&p.title) {
            problems.push(Issue::new(
                "W414",
                format!("{tag}the game shows the title in cp1251 and has no {bad}: the player sees a look-alike or ?"),
                Spot::key(&section, "title"),
            ));
        }
    }
    problems
}
