use gz_media::sound::{Facts, Mark};
use gz_mod::{ManifestDoc, edit};

use super::*;
use crate::model::{HIDE_BAR, HIDE_TIP, LOADING, MENU, Order, PAUSE, Playlist, RADIO};
use crate::validate::{Abilities, Known, bad_dates, time_reads};

/// Every sound free and nobody's asset: what a check without a project reads.
fn free(_: &str) -> Facts {
    Facts { mark: Mark::Free, instead: String::new(), asset: None }
}

const TEXT: &str = "[module]\r\nid          = od\r\n\r\n\
[screens]\r\nloading_screens   = only\r\nmenu_music_end    = next\r\n\r\n\
[Screen.Night] ; the author's\r\nshow              = loading, pause\r\nlevels            = l01_escape, l02_garbage\r\nweight            = 2.5\r\nmusic             = rain, wind\r\nhide              = bar, tip\r\n\
layer             = screens\\night.dds\r\nfit               = contain\r\nopacity           = 0.5\r\nrect              = 10 20 30 40\r\n\
layer             = screens\\noise.ps\r\ntexture           = screens\\grain.dds\r\nsound             = off\r\n\r\n\
[track.rain]\r\nfile              = screens\\rain.ogg\r\nplay              = menu\r\nvolume            = 0.8\r\n\r\n\
[track.wind]\r\nfile              = screens\\wind.ogg\r\n";

fn apply(doc: &mut ManifestDoc, s: &Screens) {
    for e in s.edits(doc) {
        edit::apply(doc, e).unwrap();
    }
}

#[test]
fn the_model_reads_the_file() {
    let s = Screens::parse(&ManifestDoc::parse(TEXT));
    assert_eq!(s.only_screens, [true, false, false]);
    assert_eq!(s.next_track, [false, true, false]);
    // the pause menu says nothing of its own: it follows the main menu
    assert_eq!(s.pause_stated, 0);
    assert!(s.next_track_of(2) && !s.only_screens_of(2));
    let night = s.screen("night").unwrap();
    assert_eq!(night.show, LOADING | PAUSE);
    assert_eq!(night.levels, ["l01_escape", "l02_garbage"]);
    assert_eq!(night.weight, 2.5);
    assert_eq!(
        (night.music.as_str(), night.tracks.clone()),
        ("tracks", vec!["rain".to_owned(), "wind".to_owned()])
    );
    assert_eq!(night.hide, HIDE_BAR | HIDE_TIP);
    let (a, b) = (&night.layers[0], &night.layers[1]);
    assert_eq!(
        (a.file.as_str(), a.fit, a.opacity, a.x, a.y, a.w, a.h),
        ("screens\\night.dds", Fit::Contain, 0.5, 10.0, 20.0, 30.0, 40.0)
    );
    assert_eq!((b.texture.as_str(), b.sound), ("screens\\grain.dds", false));
    assert_eq!(s.track("rain").map(|t| (t.play, t.volume)), Some((MENU, 0.8)));
}

#[test]
fn the_model_round_trips() {
    let mut doc = ManifestDoc::parse(TEXT);
    let s = Screens::parse(&doc);
    apply(&mut doc, &s);
    assert_eq!(Screens::parse(&doc), s);
    // the same model writes the same file: in place, comments kept
    let once = doc.to_string();
    apply(&mut doc, &s);
    assert_eq!(doc.to_string(), once);
    assert!(once.contains("[Screen.Night] ; the author's"));
    assert!(once.contains("rect              = 10 20 30 40\r\n"));
    assert!(once.contains("[module]\r\nid          = od\r\n"));
}

#[test]
fn a_changed_model_writes_its_sections_in_its_order() {
    let mut doc = ManifestDoc::parse(TEXT);
    let mut s = Screens::parse(&doc);
    let id = s.new_screen_id("Night");
    assert_eq!(id, "night_2");
    s.screens.insert(
        0,
        Screen {
            id,
            layers: vec![Layer { file: "screens\\b.gif".into(), ..Layer::default() }],
            ..Screen::default()
        },
    );
    s.remove_track("rain");
    s.only_screens = [false; 3];
    s.next_track = [false; 3];
    apply(&mut doc, &s);
    let text = doc.to_string();
    assert!(!text.contains("[screens]"));
    assert!(!text.contains("[track.rain]"));
    assert!(text.find("[screen.night_2]").unwrap() < text.find("[screen.night]").unwrap());
    assert!(
        text.contains("show              = loading, menu, pause\r\nlayer             = screens\\b.gif\r\n")
    );
    let back = Screens::parse(&doc);
    assert_eq!(back, s);
    assert_eq!(back.screen("night").map(|d| d.tracks.clone()), Some(vec!["wind".to_owned()]));
}

#[test]
fn the_kind_is_the_extension() {
    assert_eq!(file_kind("a\\b.DDS"), FileKind::Picture);
    assert_eq!(file_kind("x.seq"), FileKind::Picture);
    assert_eq!(file_kind("x.gif"), FileKind::Gif);
    for v in ["x.mp4", "x.webm", "x.wmv", "x.ogm"] {
        assert_eq!(file_kind(v), FileKind::Video);
    }
    assert_eq!(file_kind("x.s"), FileKind::Shader);
    assert_eq!(file_kind("x.ps"), FileKind::Shader);
    assert_eq!(file_kind("x.htm"), FileKind::Page);
    assert_eq!(file_kind("x.ogg"), FileKind::Music);
    for v in ["x.png", "x.jpg", "x.jpeg", "x.tga", "x.bmp"] {
        assert_eq!(file_kind(v), FileKind::Convert);
    }
    assert_eq!(file_kind("x.txt"), FileKind::None);
    assert_eq!(file_kind("folder.png\\x"), FileKind::None);
}

#[test]
fn import_decisions() {
    let root = "D:\\Mods\\OD";
    let inside = plan(root, "screens/night.png").unwrap();
    assert_eq!(inside.source, "D:\\Mods\\OD\\screens\\night.png");
    assert!(!inside.copy && inside.convert && !inside.shader_script);
    let outside = plan(root, "C:\\Pictures\\night.dds").unwrap();
    assert!(outside.copy && !outside.convert);
    let shader = plan(root, "c:/shaders//glow.ps").unwrap();
    assert_eq!(shader.source, "c:\\shaders\\glow.ps");
    assert!(shader.copy && shader.shader_script && shader.kind == FileKind::Shader);
    // the root's own case does not make a file foreign
    assert!(!plan(root, "d:\\mods\\od\\a.ogg").unwrap().copy);
    assert_eq!(
        plan(root, "notes.txt").unwrap_err(),
        "The game shows pictures, GIFs, videos, shaders and HTML pages, and plays .ogg music - not notes.txt."
    );
}

#[test]
fn import_copies_from_outside_and_reuses_a_twin() {
    let base = std::env::temp_dir().join(format!("gz-screens-import-{}", std::process::id()));
    let (root, outside) = (base.join("project"), base.join("outside"));
    std::fs::create_dir_all(&root).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    let ogg = outside.join("song.ogg");
    std::fs::write(&ogg, b"OggS one").unwrap();
    let r = root.to_string_lossy().into_owned();
    assert_eq!(import(&r, &ogg.to_string_lossy()).unwrap(), "screens\\song.ogg");
    // the same file again is the same copy; another with the name gets a number
    assert_eq!(import(&r, &ogg.to_string_lossy()).unwrap(), "screens\\song.ogg");
    let other = base.join("other");
    std::fs::create_dir_all(&other).unwrap();
    std::fs::write(other.join("song.ogg"), b"OggS two").unwrap();
    assert_eq!(import(&r, &other.join("song.ogg").to_string_lossy()).unwrap(), "screens\\song_2.ogg");
    // a .ps gets its .s
    std::fs::write(outside.join("glow.ps"), b"float4 main() : COLOR { return 1; }").unwrap();
    assert_eq!(import(&r, &outside.join("glow.ps").to_string_lossy()).unwrap(), "screens\\glow.ps");
    assert!(root.join("screens").join("glow.s").is_file());
    assert!(import(&r, "missing.dds").unwrap_err().starts_with("The file does not exist: "));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn validation_says_what_is_wrong() {
    let base = std::env::temp_dir().join(format!("gz-screens-validate-{}", std::process::id()));
    std::fs::create_dir_all(base.join("screens")).unwrap();
    std::fs::write(base.join("screens").join("a.dds"), b"DDS ").unwrap();
    std::fs::write(base.join("screens").join("glow.s"), b"x").unwrap();
    let s = Screens {
        screens: vec![
            Screen { id: "empty".into(), ..Screen::default() },
            Screen {
                id: "one".into(),
                music: "video".into(),
                levels: vec!["l99_nowhere".into()],
                layers: vec![
                    Layer::default(),
                    Layer { file: "screens\\a.png".into(), ..Layer::default() },
                    Layer { file: "screens\\gone.dds".into(), ..Layer::default() },
                    Layer { file: "screens\\glow.s".into(), ..Layer::default() },
                    Layer { file: "screens\\a.dds".into(), ..Layer::default() },
                ],
                ..Screen::default()
            },
            Screen {
                id: "two".into(),
                music: "tracks".into(),
                tracks: vec!["nope".into()],
                layers: vec![Layer { file: "screens\\a.dds".into(), ..Layer::default() }],
                ..Screen::default()
            },
        ],
        tracks: vec![Track { id: "t".into(), file: "screens\\t.wav".into(), ..Track::default() }],
        ..Screens::default()
    };
    let known = Known { game_levels: Some(vec!["l01_escape".to_owned()]), ..Known::default() };
    let out = validate(&base, &s, &|_| false, &known, &free);
    let codes: Vec<&str> = out.iter().map(|l| l.get(..4).unwrap()).collect();
    assert_eq!(codes, ["W406", "W405", "E402", "E401", "E404", "W411", "W407", "E403", "E409", "W410"]);
    assert_eq!(out[0], "W406 screen empty: it has no layers, so it is never shown");
    assert_eq!(out[2], "E402 screen one: layer 2: the game shows no .png file");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_problem_carries_its_section_and_key_and_the_document_puts_it_at_the_line() {
    let text = "[module]\r\nid = od\r\n\r\n[screens]\r\nloading_screens = only\r\n\r\n[screen.night]\r\nshow = loading\r\nlayer = art/a.dds\r\nopacity = 0.5\r\nlayer = art/gone.dds\r\ntexture = art/none.dds\r\nmusic = nope, rain\r\n\r\n[screen.bare]\r\nshow = menu\r\n\r\n[track.t1]\r\nfile = music/t.ogg\r\n\r\n[track.rain]\r\nfile = music/rain.wav\r\nplay = loading\r\n";
    let doc = gz_mod::ManifestDoc::parse(text);
    let s = Screens::parse(&doc);
    let base = std::env::temp_dir().join(format!("gz-screens-spots-{}", std::process::id()));
    std::fs::create_dir_all(base.join("art")).unwrap();
    std::fs::write(base.join("art").join("a.dds"), b"DDS ").unwrap();
    let found = crate::validate::issues(&base, &s, &|_| false, &Known::default(), &free);
    let at = |code: &str, text: &str| {
        let i = found
            .iter()
            .find(|i| i.code == code && i.text.contains(text))
            .unwrap_or_else(|| panic!("{code} {text}: {found:?}"));
        (i.spot.clone(), doc.locate(&i.spot).map(|p| p.line))
    };
    // a layer's file at its `layer` line, its texture at its `texture` line
    assert_eq!(at("E401", "layer 2: the file").1, Some(11));
    assert_eq!(at("E401", "layer 2: the shader's texture").1, Some(12));
    // a screen named by a track that is not there at its `music` line
    assert_eq!(at("E403", "nope").1, Some(13));
    assert_eq!(at("E403", "nope").0, gz_mod::Spot::key("screen.night", "music"));
    // a screen with no layers and a track that plays nowhere at their headers
    assert_eq!(at("W406", "it has no layers").1, Some(15));
    assert_eq!(at("W410", "track t1").1, Some(18));
    // a track that is no .ogg and a track whose file is missing at their `file` line
    assert_eq!(at("E409", "track rain").1, Some(22));
    assert_eq!(at("E401", "track t1").1, Some(19));
    // the same problems as lines are what the answers have always said
    let lines: Vec<String> = found.iter().map(gz_mod::Issue::line).collect();
    assert_eq!(lines, validate(&base, &s, &|_| false, &Known::default(), &free));
    // and as problems of the manifest's check they carry the spot
    let p = found[0].problem();
    assert_eq!(gz_mod::Spot::of(&p), Some(found[0].spot.clone()));
    let _ = std::fs::remove_dir_all(&base);
}

const RADIO_TEXT: &str = "[module]\r\nid = od\r\n\r\n\
[track.night]\r\nsound = od\\night\r\nplay = menu, radio\r\ncopyrighted = true\r\n\r\n\
[track.calm]\r\nfile = music/calm.ogg\r\nplay = radio\r\n\r\n\
[playlist.road] ; the author's\r\ntitle = \"Road; Songs\"\r\ntracks = night, calm\r\norder = list\r\n\r\n\
[radio]\r\nmusic = only\r\n";

#[test]
fn the_radio_reads_writes_and_keeps_its_place() {
    let mut doc = ManifestDoc::parse(RADIO_TEXT);
    let s = Screens::parse(&doc);
    let night = s.track("night").unwrap();
    assert_eq!((night.play, night.sound.as_str(), night.is_sound()), (MENU | RADIO, "od\\night", true));
    // a key no track reads is kept as it is, the mark that is the sound's now among them
    assert_eq!(night.extra("copyrighted"), Some("true"));
    assert!(!s.track("calm").unwrap().is_sound());
    let road = s.playlist("road").unwrap();
    assert_eq!(
        (road.title.as_str(), road.tracks.clone(), road.order),
        ("Road; Songs", vec!["night".to_owned(), "calm".to_owned()], Order::List)
    );
    assert!(s.only_radio);
    // the same model writes the same file, the author's comment kept
    apply(&mut doc, &s);
    let once = doc.to_string();
    assert!(once.contains("[playlist.road] ; the author's"), "{once}");
    assert!(once.contains("title             = \"Road; Songs\"\r\n"), "{once}");
    assert!(
        once.contains("sound             = od\\night\r\nplay              = menu, radio\r\n")
            && once.contains("copyrighted       = true\r\n")
            && !once.contains("file              = \r\n"),
        "{once}"
    );
    assert_eq!(Screens::parse(&doc), s);
    // a track taken out leaves the playlists that named it
    let mut s2 = s.clone();
    s2.remove_track("calm");
    assert_eq!(s2.playlist("road").unwrap().tracks, ["night"]);
    // the mix, a shuffled playlist and a new one write their defaults away
    let mut s3 = s.clone();
    s3.only_radio = false;
    s3.playlists[0].order = Order::Shuffle;
    let id = s3.new_playlist_id("Road");
    assert_eq!(id, "road_2");
    s3.playlists.push(Playlist { id, ..Playlist::default() });
    apply(&mut doc, &s3);
    let text = doc.to_string();
    assert!(
        !text.contains("[radio]") && !text.contains("order") && text.contains("[playlist.road_2]"),
        "{text}"
    );
    assert_eq!(Screens::parse(&doc), s3);
    // radio is a word of a track's play and no surface a screen shows on
    assert_eq!(crate::model::plays("radio, loading"), RADIO | LOADING);
    assert_eq!(crate::model::surfaces("radio"), 0);
}

#[test]
fn the_radio_says_what_is_wrong_at_its_lines() {
    let text = "[module]\r\nid = od\r\n\r\n\
[track.a]\r\nsound = od\\a\r\nplay = radio\r\nstreamer = b\r\n\r\n\
[track.b]\r\nfile = b.ogg\r\nplay = radio\r\ncopyrighted = true\r\n\r\n\
[track.c]\r\nsound = nowhere\r\nfile = c.ogg\r\nplay = radio\r\n\r\n\
[track.d]\r\nplay = radio\r\n\r\n\
[playlist.p]\r\ntitle = Дорога ★\r\ntracks = a, gone\r\n\r\n\
[playlist.empty]\r\ntitle = x\r\n";
    let doc = ManifestDoc::parse(text);
    let s = Screens::parse(&doc);
    let base = std::env::temp_dir().join(format!("gz-screens-radio-{}", std::process::id()));
    std::fs::create_dir_all(&base).unwrap();
    for f in ["b.ogg", "c.ogg"] {
        std::fs::write(base.join(f), b"OggS").unwrap();
    }
    let sounds = |n: &str| match n {
        "nowhere" => Facts { mark: Mark::Missing, ..free(n) },
        "od\\a" => Facts { asset: Some("sounds/a.sndasset".into()), ..free(n) },
        _ => free(n),
    };
    let found = crate::validate::issues(&base, &s, &|_| false, &Known::default(), &sounds);
    let at = |code: &str, text: &str| {
        let i = found
            .iter()
            .find(|i| i.code == code && i.text.contains(text))
            .unwrap_or_else(|| panic!("{code} {text}: {found:?}"));
        doc.locate(&i.spot).map(|p| p.line)
    };
    // the mark a track still carries is said at its line, naming where it is set now: the
    // track's sound asset, or Make It a Sound for a plain file
    assert_eq!(at("W417", "sounds/a.sndasset"), Some(7));
    assert_eq!(at("W417", "action=track_sound id=b"), Some(12));
    // a sound nobody has at its line, and the file beside it at its own (the sound plays)
    assert_eq!(at("E416", "track c:"), Some(15));
    assert_eq!(at("W415", "track c:"), Some(16));
    // a track that names no music at its header
    assert_eq!(at("E418", "track d:"), Some(19));
    // a playlist's missing track, its title outside cp1251, an empty one at its header
    assert_eq!(at("E412", "gone"), Some(24));
    assert_eq!(at("W414", "★"), Some(23));
    assert_eq!(at("W413", "playlist empty:"), Some(26));
    // the mark's warning is no warning of the manifest's own check too
    let own: Vec<String> = gz_mod::validate(&doc).iter().map(|p| p.code.to_string()).collect();
    assert!(!own.iter().any(|c| c == "mod.key"), "{own:?}");
    // a track the radio plays plays somewhere
    assert!(!found.iter().any(|i| i.code == "W410" && i.text.starts_with("track a:")), "{found:?}");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_playlist_written_by_hand_takes_a_change() {
    let text = "[module]\r\nid = od\r\n\r\n[track.night]\r\nfile              = a.ogg\r\n\r\n[track.calm]\r\nfile              = b.ogg\r\n\r\n[playlist.road_songs]\r\ntitle             = Road Songs\r\ntracks            = night, gone\r\n\r\n[radio]\r\nmusic             = only\r\n";
    let mut doc = ManifestDoc::parse(text);
    let mut s = Screens::parse(&doc);
    s.playlist_mut("road_songs").unwrap().tracks = vec!["night".into(), "calm".into()];
    apply(&mut doc, &s);
    assert!(doc.to_string().contains("tracks            = night, calm"), "{}", doc);
}

const PAUSE_TEXT: &str = "[module]\r\nid = od\r\n\r\n\
[screens]\r\nmenu_screens = only\r\npause_music = only\r\nmenu_music_end = next\r\npause_music_end = loop\r\n\r\n\
[screen.camp]\r\nshow = menu\r\nimportant = true\r\ndates = 12-24..01-07, 10-31\r\nworld = od_camp\r\ncamera = fire\r\ntime = 21:30\r\nweather = w_storm\r\n";

#[test]
fn the_pause_menu_follows_the_main_menu_in_what_it_does_not_say() {
    let mut doc = ManifestDoc::parse(PAUSE_TEXT);
    let s = Screens::parse(&doc);
    // pause_screens is not written: the main menu's only
    assert!(s.only_screens_of(2));
    // pause_music and pause_music_end are the pause menu's own
    assert!(s.only_music_of(2) && !s.only_music_of(1));
    assert!(!s.next_track_of(2) && s.next_track_of(1));
    assert!(!s.pause_states(crate::model::STATED_SCREENS));
    assert!(s.pause_states(crate::model::STATED_MUSIC) && s.pause_states(crate::model::STATED_END));
    // the model writes what it read, and the same model writes the same file
    apply(&mut doc, &s);
    assert_eq!(Screens::parse(&doc), s);
    let once = doc.to_string();
    apply(&mut doc, &s);
    assert_eq!(doc.to_string(), once);
    let mut t = s.clone();
    for bit in [crate::model::STATED_SCREENS, crate::model::STATED_MUSIC, crate::model::STATED_END] {
        t.follow_menu(bit);
    }
    apply(&mut doc, &t);
    let text = doc.to_string();
    assert!(!text.contains("pause_music"), "{text}");
    assert!(text.contains("menu_screens"));
    assert_eq!(Screens::parse(&doc), t);
}

#[test]
fn a_screen_on_a_level_reads_and_writes_its_keys() {
    let mut doc = ManifestDoc::parse(PAUSE_TEXT);
    let s = Screens::parse(&doc);
    let d = s.screen("camp").unwrap();
    assert!(d.important);
    assert_eq!(
        (d.dates.as_str(), d.world.as_str(), d.camera.as_str(), d.time.as_str(), d.weather.as_str()),
        ("12-24..01-07, 10-31", "od_camp", "fire", "21:30", "w_storm")
    );
    let mut t = s.clone();
    let c = t.screens.iter_mut().find(|d| d.id == "camp").unwrap();
    c.important = false;
    c.weather.clear();
    apply(&mut doc, &t);
    let text = doc.to_string();
    assert!(!text.contains("important") && !text.contains("weather"), "{text}");
    assert!(text.contains("od_camp\r\n"));
    assert_eq!(Screens::parse(&doc), t);
}

#[test]
fn days_and_times_read_as_the_game_reads_them() {
    assert_eq!(bad_dates(""), None);
    assert_eq!(bad_dates("12-24..01-07, 10-31"), None);
    assert_eq!(bad_dates("13-01"), Some("13-01".to_owned()));
    assert_eq!(bad_dates("12-24..x, 01-01"), Some("12-24..x".to_owned()));
    assert_eq!(bad_dates("christmas"), Some("christmas".to_owned()));
    assert!(time_reads("21:30") && time_reads("0:05") && time_reads("23:59"));
    assert!(!time_reads("24:00") && !time_reads("12") && !time_reads("noon") && !time_reads("12:60"));
}

#[test]
fn a_screen_on_a_level_is_checked_against_what_is_known() {
    let base = std::env::temp_dir().join(format!("gz-screens-world-{}", std::process::id()));
    std::fs::create_dir_all(&base).unwrap();
    let text = "[module]\r\nid = od\r\n\r\n[screens]\r\npause_screens = only\r\n\r\n\
[screen.good]\r\nshow = menu\r\nworld = od_camp\r\ncamera = fire\r\nweather = w_storm\r\n\r\n\
[screen.bad]\r\nshow = loading, menu\r\ndates = 13-01\r\ntime = 25:00\r\nworld = nowhere\r\nweather = w_none\r\nimportant = true\r\n\r\n\
[screen.cam]\r\nshow = menu\r\nworld = l01_escape\r\ncamera = gone\r\n";
    let doc = ManifestDoc::parse(text);
    let s = Screens::parse(&doc);
    let mut known = Known {
        game_levels: Some(vec!["l01_escape".to_owned()]),
        own_levels: vec!["od_camp".to_owned()],
        weathers: Some(vec!["w_storm".to_owned()]),
        abilities: Some(Abilities {
            screen_rules: true,
            menu_worlds: true,
            pause_frame: true,
            module_cursor: true,
        }),
        ..Known::default()
    };
    known.cameras =
        Some([("od_camp".into(), vec!["fire".into()]), ("l01_escape".into(), vec!["gate".into()])].into());
    let found = crate::validate::issues(&base, &s, &|_| false, &known, &free);
    let codes = |id: &str| -> Vec<&str> {
        found.iter().filter(|i| i.text.starts_with(&format!("screen {id}:"))).map(|i| i.code).collect()
    };
    // a screen on a level needs no layer
    assert!(codes("good").is_empty(), "{found:?}");
    assert_eq!(codes("bad"), ["E419", "E420", "W421", "E422", "E424"]);
    assert_eq!(codes("cam"), ["W425"]);
    let at = |code: &str| found.iter().find(|i| i.code == code).map(|i| doc.locate(&i.spot).map(|p| p.line));
    assert_eq!(at("W421"), Some(Some(14)));
    assert_eq!(at("E419"), Some(Some(15)));
    // nothing known of the game: a level and a weather of no list are not checked
    let blind = Known { own_levels: vec!["od_camp".to_owned()], ..Known::default() };
    let found = crate::validate::issues(&base, &s, &|_| false, &blind, &free);
    let w423 = found.iter().filter(|i| i.code == "W423").count();
    assert_eq!(w423, 4, "{found:?}");
    // a game that reads none of it: each key that would be lost is said once, at its line
    known.abilities = Some(Abilities::default());
    let found = crate::validate::issues(&base, &s, &|_| false, &known, &free);
    let lost: Vec<String> =
        found.iter().filter(|i| i.code == "W426").map(|i| format!("{:?}", i.spot)).collect();
    assert_eq!(lost.len(), 5, "{lost:?}");
    assert!(found.iter().any(|i| i.code == "W426" && i.text.contains("screen-rules")));
    assert!(found.iter().any(|i| i.code == "W426" && i.text.contains("menu-worlds")));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_pause_screen_stands_on_the_games_frame() {
    let text = "[module]\r\nid = od\r\n\r\n\
[screen.stopped]\r\nshow = pause\r\ngame_frame = true\r\ngame_frame_blur = 0.6\r\n\r\n\
[screen.wide]\r\nshow = menu, pause\r\ngame_frame = yes\r\n\r\n\
[screen.both]\r\nshow = menu\r\ngame_frame = on\r\nworld = od_camp\r\n";
    let mut doc = ManifestDoc::parse(text);
    let mut s = Screens::parse(&doc);
    assert!(s.screens.iter().all(|d| d.game_frame));
    assert_eq!(s.screen("stopped").map(|d| d.game_frame_blur), Some(0.6));
    assert_eq!(s.screen("wide").map(|d| d.game_frame_blur), Some(1.0));
    let mut known = Known {
        own_levels: vec!["od_camp".to_owned()],
        abilities: Some(Abilities {
            screen_rules: true,
            menu_worlds: true,
            pause_frame: true,
            module_cursor: true,
        }),
        ..Known::default()
    };
    let check = |s: &Screens, known: &Known| {
        crate::validate::issues(std::path::Path::new("."), s, &|_| false, known, &free)
            .into_iter()
            .map(|i| (i.code, i.spot))
            .collect::<Vec<_>>()
    };
    // a screen on the frame needs no layer
    assert_eq!(
        check(&s, &known),
        [
            ("W431", gz_mod::Spot::key("screen.wide", "show")),
            ("W431", gz_mod::Spot::key("screen.both", "game_frame")),
        ]
    );
    known.abilities = Some(Abilities { pause_frame: false, ..known.abilities.unwrap() });
    assert_eq!(check(&s, &known).iter().filter(|(code, _)| *code == "W426").count(), 3);

    // put on the frame, a screen leaves its level and its other surfaces
    let both = s.screen_mut("both").unwrap();
    both.stand_on_game_frame(true, true);
    both.game_frame_blur = 0.25;
    assert_eq!((both.world.as_str(), both.show), ("", PAUSE));
    s.screen_mut("stopped").unwrap().stand_on_game_frame(false, true);
    apply(&mut doc, &s);
    let again = Screens::parse(&ManifestDoc::parse(&doc.to_string()));
    assert_eq!(
        again.screen("both").map(|d| (d.game_frame, d.game_frame_blur, d.show)),
        Some((true, 0.25, PAUSE))
    );
    assert_eq!(again.screen("stopped").map(|d| (d.game_frame, d.show)), Some((false, PAUSE)));
}

#[test]
fn a_screen_on_a_level_says_its_clock_its_date_and_its_weathers() {
    let text = "[module]\r\nid = od\r\n\r\n\
[screen.eve]\r\nshow = menu\r\nworld = od_camp\r\ntime = 23:00\r\nclock = stop\r\ndate = 12-31\r\n\
weather = w_snow, w_storm\r\nweather_hours = 1.5\r\nweather_order = shuffle\r\nweather_engine = atmosfear\r\n";
    let mut doc = ManifestDoc::parse(text);
    let s = Screens::parse(&doc);
    let d = s.screen("eve").unwrap();
    assert!(d.clock_stops && !d.days_run && d.weather_shuffle);
    assert_eq!((d.date.as_str(), d.weather_hours, d.clock_speed), ("12-31", 1.5, 1.0));
    assert_eq!(d.weathers(), ["w_snow", "w_storm"]);
    assert_eq!(d.weather_engine, "atmosfear");
    // the model writes what it read, and the same model writes the same file
    apply(&mut doc, &s);
    assert_eq!(Screens::parse(&doc), s);
    let once = doc.to_string();
    apply(&mut doc, &s);
    assert_eq!(doc.to_string(), once);
    let mut t = s.clone();
    let e = t.screens.iter_mut().find(|d| d.id == "eve").unwrap();
    e.clock_stops = false;
    e.weather_hours = crate::model::WEATHER_HOURS;
    e.weather_engine.clear();
    e.clock_speed = 60.0;
    apply(&mut doc, &t);
    let written = doc.to_string();
    assert!(
        !written.contains("clock ")
            && !written.contains("weather_hours")
            && !written.contains("weather_engine")
    );
    assert!(written.contains("clock_speed       = 60\r\n"), "{written}");
    assert_eq!(Screens::parse(&doc), t);
    // the dates as the game reads them
    use crate::validate::{ScreenDate, date_reads};
    assert_eq!(date_reads(""), Some(ScreenDate::Player));
    assert_eq!(date_reads("Computer"), Some(ScreenDate::Computer));
    assert_eq!(date_reads("01-01"), Some(ScreenDate::Day(0)));
    assert_eq!(date_reads("12-31"), Some(ScreenDate::Day(364)));
    assert_eq!(date_reads("02-30"), None);
    assert_eq!(date_reads("winter"), None);
}

#[test]
fn a_screen_s_date_and_weathers_are_checked() {
    let base = std::env::temp_dir().join(format!("gz-screens-date-{}", std::process::id()));
    std::fs::create_dir_all(&base).unwrap();
    let text = "[module]\r\nid = od\r\n\r\n\
[screen.good]\r\nshow = menu\r\nworld = od_camp\r\ndate = 12-31\r\ndays = run\r\nweather = w_storm, w_snow\r\n\r\n\
[screen.bad]\r\nshow = menu\r\nworld = od_camp\r\ndate = 02-30\r\ndays = run\r\nweather = w_storm, w_none\r\n";
    let doc = ManifestDoc::parse(text);
    let s = Screens::parse(&doc);
    let known = Known {
        own_levels: vec!["od_camp".to_owned()],
        weathers: Some(vec!["w_storm".to_owned(), "w_snow".to_owned()]),
        abilities: Some(Abilities {
            screen_rules: true,
            menu_worlds: true,
            pause_frame: true,
            module_cursor: true,
        }),
        ..Known::default()
    };
    let found = crate::validate::issues(&base, &s, &|_| false, &known, &free);
    let codes = |id: &str| -> Vec<&str> {
        found.iter().filter(|i| i.text.starts_with(&format!("screen {id}:"))).map(|i| i.code).collect()
    };
    assert!(codes("good").is_empty(), "{found:?}");
    assert_eq!(codes("bad"), ["E427", "W428", "E424"]);
    let at = |code: &str| found.iter().find(|i| i.code == code).map(|i| doc.locate(&i.spot).map(|p| p.line));
    assert_eq!(at("E427"), Some(Some(14)));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_playlist_plays_where_it_says_and_with_the_screens_that_name_it() {
    let text = "[module]\r\nid = od\r\n\r\n\
[screen.camp]\r\nshow = menu\r\nplaylists = camp, gone\r\n\r\n\
[track.a]\r\nsound = od\\a\r\n\r\n\
[playlist.camp]\r\ntracks = a\r\nplay = menu, pause\r\n\r\n\
[playlist.station]\r\ntracks = a\r\n\r\n\
[playlist.quiet]\r\ntracks = a\r\nplay = none\r\n";
    let mut doc = ManifestDoc::parse(text);
    let mut s = Screens::parse(&doc);
    // `play` left out: a station of the radio alone, as playlists were before
    assert_eq!(s.playlist("station").map(|p| p.play), Some(RADIO));
    assert_eq!(s.playlist("camp").map(|p| p.play), Some(MENU | PAUSE));
    assert_eq!(s.playlist("quiet").map(|p| p.play), Some(0));
    assert_eq!(
        s.screen("camp").map(|d| d.playlists.clone()),
        Some(vec!["camp".to_owned(), "gone".to_owned()])
    );
    // read and written back the same
    apply(&mut doc, &s);
    assert_eq!(Screens::parse(&doc), s);
    assert!(doc.to_string().contains("play              = none"), "{doc}");
    // a playlist nobody has at the screen's line, one that plays nowhere at its own
    let found = crate::validate::issues(std::path::Path::new("."), &s, &|_| false, &Known::default(), &free);
    let line =
        |code: &str| found.iter().find(|i| i.code == code).and_then(|i| doc.locate(&i.spot)).map(|p| p.line);
    assert_eq!(line("E429"), Some(6));
    assert_eq!(line("W430"), Some(20));
    // a game that reads neither says so at both
    let old = Known { abilities: Some(Abilities::default()), ..Known::default() };
    let found = crate::validate::issues(std::path::Path::new("."), &s, &|_| false, &old, &free);
    assert!(found.iter().filter(|i| i.code == "W426").count() >= 2, "{found:?}");
    // a playlist taken out leaves the screens that named it
    s.remove_playlist("camp");
    assert_eq!(s.screen("camp").map(|d| d.playlists.clone()), Some(vec!["gone".to_owned()]));
    // a playlist the radio alone plays writes no play
    s.playlist_mut("quiet").unwrap().play = RADIO;
    apply(&mut doc, &s);
    assert!(!doc.to_string().contains("play              = none"), "{doc}");
}

#[test]
fn the_words_and_the_playlists_are_read_in_any_case_as_the_game_reads_them() {
    let text = "[module]\r\nid = od\r\n\r\n\
[screen.camp]\r\nshow = Menu\r\nplaylists = Camp\r\n\r\n\
[track.a]\r\nsound = od\\a\r\n\r\n\
[playlist.camp]\r\ntracks = a\r\nplay = Menu, PAUSE\r\n";
    let doc = ManifestDoc::parse(text);
    let s = Screens::parse(&doc);
    assert_eq!(s.playlist("camp").map(|p| p.play), Some(MENU | PAUSE));
    assert_eq!(s.playlist("CAMP").map(|p| p.play), Some(MENU | PAUSE));
    let found = crate::validate::issues(std::path::Path::new("."), &s, &|_| false, &Known::default(), &free);
    assert!(!found.iter().any(|i| i.code == "E429" || i.code == "W430"), "{found:?}");
}

#[test]
fn a_cursor_is_read_written_checked_and_shipped() {
    use crate::model::Cursor;
    let base = std::env::temp_dir().join(format!("gz-screens-cursor-{}", std::process::id()));
    std::fs::create_dir_all(base.join("screens")).unwrap();
    for f in ["arrow.s", "arrow.ps", "arrow.dds"] {
        std::fs::write(base.join("screens").join(f), b"x").unwrap();
    }
    let text = "[module]\r\nid = od\r\n\r\n[cursor]\r\nfile = screens\\arrow.s\r\ntexture = screens\\arrow.dds\r\n\
size = 3.5\r\npoint = 10 20\r\n";
    let mut doc = ManifestDoc::parse(text);
    let mut s = Screens::parse(&doc);
    assert_eq!(
        (s.cursor.file.as_str(), s.cursor.size, s.cursor.point),
        ("screens\\arrow.s", 3.5, [10.0, 20.0])
    );
    apply(&mut doc, &s);
    assert_eq!(Screens::parse(&doc), s);
    let ships = crate::cmd::ships_of(&s);
    for f in ["screens/arrow.s", "screens/arrow.dds"] {
        assert!(ships.contains(f), "{f}: {ships:?}");
    }

    let codes = |s: &Screens, module_cursor: bool| -> Vec<&'static str> {
        let abilities =
            Some(Abilities { screen_rules: true, menu_worlds: true, pause_frame: true, module_cursor });
        let known = Known { abilities, ..Known::default() };
        crate::validate::issues(&base, s, &|_| false, &known, &free).iter().map(|i| i.code).collect()
    };
    assert!(codes(&s, true).is_empty());
    assert_eq!(codes(&s, false), ["W426"]);
    std::fs::remove_file(base.join("screens").join("arrow.ps")).unwrap();
    s.cursor.texture = "screens\\gone.dds".to_owned();
    assert_eq!(codes(&s, true), ["E404", "E401"]);
    s.cursor.file = "screens\\arrow.html".to_owned();
    assert_eq!(codes(&s, true), ["E402"]);
    s.cursor.file.clear();
    assert_eq!(codes(&s, true), ["W405"]);

    // the game's own cursor is no section at all
    s.cursor = Cursor::default();
    apply(&mut doc, &s);
    assert!(!doc.to_string().contains("[cursor]"), "{doc}");
    assert!(codes(&s, false).is_empty());
    let _ = std::fs::remove_dir_all(&base);
}
