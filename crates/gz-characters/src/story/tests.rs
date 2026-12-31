#![allow(clippy::unwrap_used)]

use std::path::PathBuf;
use std::sync::Arc;

use gz_asset::AssetFile;
use gz_base::RelPath;
use gz_game::LifeRows;

use super::air::{Air, Source};
use super::{STORY_MD, TEMPLATE, build_errors, edit, graph, kind, names, names_text, problems};

fn read(file: &str, text: &str) -> AssetFile {
    gz_asset::read_text(&Arc::new(kind()), RelPath::new(file).unwrap(), PathBuf::new(), text, &[]).unwrap()
}

/// `E131 4:5`: the code and the place of every problem, in the file's order.
fn faults_in(air: &Air, file: &str, text: &str) -> Vec<String> {
    let found = problems(air, &read(file, text));
    found.iter().map(|p| format!("{} {}:{}", p.code, p.line.unwrap(), p.column.unwrap())).collect()
}

fn faults(text: &str) -> Vec<String> {
    faults_in(&linked(&[]), "air/x.storyasset", text)
}

/// What [`faults_in`] says of one problem at the first `marker` of the text.
fn at(code: &str, text: &str, marker: &str) -> String {
    let before = &text[..text.find(marker).unwrap_or_else(|| panic!("no {marker} in {text}"))];
    let line = before.matches('\n').count() + 1;
    let column = before.rsplit('\n').next().unwrap().chars().count() + 1;
    format!("{code} {line}:{column}")
}

/// A linked game with rows of its own, and the project `mod` with these files: `game:<path>` is a
/// story of the game, `other:<path>` one of an installed module.
fn linked(files: &[(&str, &str)]) -> Air {
    let rows = LifeRows {
        there: true,
        callings: vec!["hunter".into(), "medic".into()],
        dreams: vec!["home".into()],
        communities: vec!["stalker".into(), "bandit".into()],
        ..LifeRows::default()
    };
    Air::new(true, "mod", Some(Arc::new(rows)), sources(files), vec!["other".into()])
}

fn sources(files: &[(&str, &str)]) -> Vec<Arc<Source>> {
    let one = |(file, text): &(&str, &str)| {
        let (module, path, own) = match file.split_once(':') {
            Some(("game", path)) => ("", path, false),
            Some((module, path)) => (module, path, false),
            None => ("mod", *file, true),
        };
        Arc::new(Source::new(module, path, own, &read(path, text).doc))
    };
    files.iter().map(one).collect()
}

/// A story of three pieces: fields of its head, conditions of the first of the cast, fields of
/// its line.
fn story(head: &str, cast: &str, line: &str) -> String {
    format!(
        "return {{\nstory = 1,\n{head}\ncast = {{ one = {{ {cast} }}, two = {{ later = true }} }},\nlines = {{ {{ rus = \"а\", eng = \"a\", {line} }} }},\n}}\n"
    )
}

const CALL: &str = "call = \"visit\",";

// ---- whole stories -------------------------------------------------------------------------

#[test]
fn the_template_is_a_whole_story() {
    let file = read("NewStory.storyasset", TEMPLATE);
    assert!(file.notes.is_empty() && !file.headerless);
    assert_eq!(faults(TEMPLATE), [""; 0]);
    assert!(TEMPLATE.contains("rus = ") && TEMPLATE.contains("eng = "));
}

#[test]
fn every_field_in_its_place_is_no_fault() {
    let text = r#"return {
        story = 1, id = "wager", on = "hunted", pay = 0, urgent = false, own_net = true,
        weight = 1000, loud = 100, rest = "never", reach = "1d12h",
        cast = {
            doer = { rank = "veteran", dead = false },
            first = {
                rank = { "novice", "master" }, faction = { "stalker", "bandit" }, calling = "hunter",
                dream = { "home" }, place = { "camp", "underground" }, part = { "saw", "heard", "told" },
                courage = { -100, -20 }, greed = { min = 5 }, purse = 2000, people = { min = 1, max = 4 },
                needs = { rest = 60, pay = { 0, 50 } }, has = { valuables = 200 }, counts = { beasts = 20 },
                home = true, player = false, knows_player = true,
                after = { killed = "2d", evening = { "1h", "3d" } },
                no = { war = true, knows_player = { "saviour", "foe" } },
            },
            second = {
                later = true, with = "first", fellow = "victim", tie = { first = 20, doer = { -100, -20 } },
                bond = { first = { "debtor", "friend" } }, within = { first = "6h" },
                more = { count = "beasts", than = "first" },
            },
        },
        when = {
            hour = { 20, 4 }, after_emission = { "1h", "12h" }, age = { 0, 30 }, amount = 5, ago = { "1h", "8h" },
            by = "beast",
            why = { "pay", "duty" }, chance = 30, first = { days = 10 },
        },
        parts = {
            taunt_2 = {
                rus = { "$first взял $beasts.by_one", "$thing" }, eng = "$faction.by $place",
                bandit = { rus = "Братва", eng = { "Brothers", "$doer.faction.by_one" } },
                sniper = { rus = "Издалека", eng = "From afar" },
            },
        },
        lines = {
            {
                rus = { "$doer.last взял $beasts.whom $place, $first?", "$count. $hours" }, eng = "$player: $victim $taunt_2",
                to = "second", tells = true,
                does = {
                    { "tie", "first", "second", -20 }, { "bond", "first", "doer", "foe" },
                    { "pay", "first", "second", 500 }, { "give", "first", "second", "meals", 3 },
                    { "join", "first", "second" }, { "leave", "first" }, { "dream", "first", "home" },
                    { "remember", "helped", "first", "second" },
                },
                voices = {
                    { as = { faction = "bandit", tie = { second = { -100, -20 } } }, rus = "$first", eng = { "a", "b" } },
                    { when = { second = { rank = "novice" }, hour = { 20, 4 } }, rus = "а", eng = "a" },
                },
                stirs = {
                    { "hunt", chance = 25, most = 2, reach = "8h", when = { reader = { calling = "hunter", part = "heard" } } },
                    { "pursue" },
                },
            },
            {
                { who = "second", after = { "5m", "2h" }, wait = "3d", when = { second = { greed = 50 } }, rus = "Да", eng = "Yes", ends = true },
                { who = "second", after = "10m", rus = "Нет", eng = "No", does = { "mark", "beasts" }, stirs = { "avoid", chance = 40 },
                  lines = { { rus = "Почему?", eng = "Why?", lines = { { who = "second", rus = "Так.", eng = "So." } } } } },
            },
        },
        dead = { who = "second", rus = "$first.first", eng = "$faction $good $money" },
        silence = { { who = "second", rus = "Молчит.", eng = "Silent." }, { who = "first", rus = "Нет его.", eng = "Gone." } },
        face = { rus = "$taunt_2", eng = { "I", "Me" } }, thanks = { rus = "Вот", eng = "Here" },
    }"#;
    assert_eq!(faults(text), [""; 0]);
}

#[test]
fn a_story_to_the_player_needs_no_deed() {
    assert_eq!(faults(&story("to_player = true,", "", "")), [""; 0]);
    assert_eq!(faults(&story("offer = \"killer\",", "", "")), [""; 0]);
    let quiet = story("", "", "");
    assert_eq!(faults(&quiet), [at("E138", &quiet, "return")]);
}

// ---- the faults, each at its place ---------------------------------------------------------

/// Checks that the story of these pieces has one fault, `code` at `marker`.
fn one(code: &str, (head, cast, line): (&str, &str, &str), marker: &str) {
    let text = story(head, cast, line);
    assert_eq!(faults(&text), [at(code, &text, marker)], "{text}");
}

#[test]
fn a_field_nobody_knows() {
    one("E131", ("call = \"visit\", colour = 1,", "", ""), "colour");
    one("E131", (CALL, "corage = 5", ""), "corage");
    one("E131", (CALL, "no = { corage = 5 }", ""), "corage");
    one("E131", (CALL, "", "tels = true"), "tels");
    one("E131", (CALL, "", "when = { nobody = {} }"), "nobody");
    one("E131", (CALL, "", "stirs = { { \"search\", luck = 5 } }"), "luck");
    // a stir has two people of its own
    one("E131", (CALL, "", "stirs = { { \"search\", when = { one = {} } } }"), "one = {} } }");
    one("E131", ("call = \"visit\", face = { russian = \"a\" },", "", ""), "russian");
}

#[test]
fn a_name_that_is_not_there() {
    one("E132", ("call = \"vist\",", "", ""), "call");
    one("E132", ("on = \"kiled\", to_player = true,", "", ""), "on = ");
    one("E132", ("offer = \"none\",", "", ""), "offer");
    one("E132", ("offer = { \"nest\", \"none\" },", "", ""), "\"none\"");
    one("E132", ("call = \"goods\", good = \"meal\",", "", ""), "good = ");
    one("E132", ("call = \"sale\", good = \"kit\",", "", ""), "good = ");
    one("E132", (CALL, "rank = { \"novice\", \"expert\" }", ""), "\"expert\"");
    one("E132", (CALL, "place = { \"camp\", \"barn\" }", ""), "\"barn\"");
    one("E132", (CALL, "counts = { beests = 5 }", ""), "beests");
    one("E132", (CALL, "after = { none = \"2d\" }", ""), "none = ");
    one("E132", (CALL, "bond = { two = \"fiend\" }", ""), "two = \"fiend\"");
    one("E132", (CALL, "", "when = { why = \"love\" }"), "why");
    one(
        "E132",
        ("on = \"killed\", to_player = true,", "", "when = { by = { \"beast\", \"cat\" } }"),
        "\"cat\"",
    );
    one("E132", (CALL, "", "does = { { \"tye\", \"one\", \"two\", 5 } }"), "\"tye\"");
    one("E132", (CALL, "", "does = { \"give\", \"one\", \"two\", \"meal\", 3 }"), "\"meal\"");
    // what the life itself draws conclusions from is not for a file to make up
    one("E132", (CALL, "", "does = { { \"remember\", \"killed\", \"one\", \"two\" } }"), "\"killed\"");
    one("E132", (CALL, "", "stirs = { { \"hnt\", chance = 5 } }"), "\"hnt\"");
}

#[test]
fn a_value_outside_what_its_field_takes() {
    one("E133", ("call = \"visit\", pay = 101,", "", ""), "pay");
    one("E133", ("call = \"visit\", weight = 0,", "", ""), "weight");
    one("E133", ("call = \"visit\", rest = \"2w\",", "", ""), "rest");
    one("E133", ("call = \"visit\", long = 1,", "", ""), "long");
    one("E133", ("event = \"\",", "", ""), "event");
    one("E133", (CALL, "courage = \"brave\"", ""), "courage");
    one("E133", (CALL, "greed = { min = 1, most = 5 }", ""), "greed");
    one("E133", (CALL, "home = 1", ""), "home");
    one("E133", (CALL, "within = { two = \"6\" }", ""), "two = \"6\"");
    one("E133", (CALL, "", "when = { chance = 0 }"), "chance");
    one("E133", (CALL, "", "when = { hour = { 20, 25 } }"), "25");
    one("E133", (CALL, "", "after = { \"2h\", \"5m\" }"), "after");
    one("E133", (CALL, "", "wait = 5"), "wait");
    one("E133", (CALL, "", "does = { { \"tie\", \"one\", \"two\", 101 } }"), "101");
    one("E133", (CALL, "", "stirs = { { \"hunt\", most = 9 } }"), "most");
    // a range nothing falls into is no fault of the game's, and no use to anybody
    one("W146", (CALL, "courage = { 30, 10 }", ""), "courage");
    one("W146", (CALL, "rank = { \"master\", \"novice\" }", ""), "rank");
}

#[test]
fn somebody_the_cast_does_not_have() {
    one("E134", (CALL, "", "to = \"three\""), "to = ");
    one("E134", (CALL, "with = \"three\"", ""), "with");
    one("E134", (CALL, "tie = { three = 5 }", ""), "three");
    one("E134", (CALL, "more = { count = \"beasts\", than = \"three\" }", ""), "than");
    one("E134", (CALL, "", "does = { { \"visit\", \"one\", \"three\" } }"), "\"three\"");
    // the helper is there in a call, the doer and the victim in a story `on` something
    one("E134", (CALL, "", "to = \"victim\""), "to = ");
    one("E134", ("to_player = true,", "", "to = \"helper\""), "to = ");
    assert_eq!(faults(&story(CALL, "", "to = \"helper\"")), [""; 0]);
    assert_eq!(faults(&story("on = \"killed\", to_player = true,", "", "to = \"victim\"")), [""; 0]);
}

#[test]
fn a_word_nobody_has() {
    one("E135", (CALL, "", "ukr = \"$one, $nobody.first\""), "ukr");
    one("E135", (CALL, "", "ukr = { \"$two.whom\", \"5$ $one\" }"), "\"5$");
    assert_eq!(faults(&story(CALL, "", "ukr = \"$one.first, $helper $placeж\"")), [""; 0]);
}

#[test]
fn a_voice_of_a_line() {
    let line = |voice: &str| format!("voices = {{ {voice} }}");
    one("E130", (CALL, "", &line("{ rus = \"б\", eng = \"b\" }")), "{ rus = \"б\"");
    one("E130", (CALL, "", &line("{ as = { days = 5 } }")), "{ as = {");
    one(
        "E131",
        (CALL, "", &line("{ as = { days = 5 }, to = \"one\", eng = \"a\", rus = \"а\" }")),
        "to = \"one\", eng",
    );
    one("E132", (CALL, "", &line("{ as = { rank = \"boss\" }, eng = \"a\", rus = \"а\" }")), "rank");
    one("E130", (CALL, "", "voices = { as = { days = 5 } }"), "voices");
    one(
        "E135",
        (CALL, "", &line("{ as = { days = 5 }, eng = \"$nobody\", rus = \"а\" }")),
        "eng = \"$nobody",
    );
}

#[test]
fn more_than_a_story_holds() {
    let text = "return { story = 1, call = \"visit\",\ncast = { a = {}, b = {}, c = {}, d = {} },\nlines = { { eng = \"a\" } } }";
    assert_eq!(faults(text), [at("E136", text, "d = {}")]);
    let many = |one: &str, n: usize| vec![one; n].join(", ");
    let deeds = format!("does = {{ {} }}", many("{ \"leave\", \"one\" }", 9));
    one("E136", (CALL, "", &deeds), "does");
    one("E136", (CALL, "", &format!("stirs = {{ {} }}", many("{ \"home\" }", 5))), "stirs");
    one("E136", (CALL, "", &format!("ukr = {{ {} }}", many("\"a\"", 33))), "ukr");
    let ties = many("{ who = \"one\", rus = \"а\", eng = \"a\" }", 101);
    let long =
        format!("return {{ story = 1, call = \"visit\", cast = {{ one = {{}} }},\nlines = {{ {ties} }} }}");
    assert_eq!(faults(&long), [at("E136", &long, "lines")]);
    // the lines of a branch are counted with the others
    let said = |n: usize| many("{ rus = \"а\", eng = \"a\" }", n);
    let branch = |n: usize| story(CALL, "", &format!("lines = {{ {} }}", said(n)));
    assert_eq!(faults(&branch(99)), [""; 0]);
    let text = branch(100);
    let inner = text.rfind("lines = ").unwrap();
    assert_eq!(faults(&text), [at("E136", &text, &text[inner..])]);
    // sixty conditions of one line
    let after = |n: usize| {
        let asked: Vec<String> = names::ENTRIES[..n].iter().map(|e| format!("{e} = \"1d\"")).collect();
        format!("after = {{ {} }}", asked.join(", "))
    };
    let when = |n: usize| {
        story(CALL, "", &format!("when = {{ one = {{ {} }}, two = {{ {} }} }}", after(n), after(n)))
    };
    assert_eq!(faults(&when(30)), [""; 0]);
    assert_eq!(faults(&when(31)), [at("E136", &when(31), "when")]);
}

#[test]
fn fields_that_do_not_go_together() {
    // a story `on` something that calls has its doer, its victim and its helper beside one more
    let alone = |head: &str| {
        format!("return {{ story = 1, {head} cast = {{ a = {{}} }},\nlines = {{ {{ eng = \"a\" }} }} }}")
    };
    let both = alone("on = \"killed\", offer = \"nest\",");
    assert_eq!(faults(&both), [at("E137", &both, "offer")]);
    one("E137", ("event = \"shots\", offer = \"nest\",", "", ""), "offer");
    one("E137", ("offer = \"nest\", call = \"nest\",", "", ""), "call");
    one("E137", ("call = \"visit\", long = true,", "", ""), "long");
    one("E137", ("call = \"visit\", to_player = true,", "", ""), "to_player");
    one("E137", ("call = \"missing\",", "", ""), "call");
    assert_eq!(faults(&alone("call = \"missing\", on = \"missing\",")), [""; 0]);
    one("E137", ("on = \"killed\", to_player = true, met = { rus = \"а\", eng = \"a\" },", "", ""), "met");
    one("E137", (CALL, "part = \"saw\"", ""), "part");
    one("E137", (CALL, "no = { no = {} }", ""), "no = {} }");
    one("E137", (CALL, "", "when = { amount = 5 }"), "amount");
    one("E137", (CALL, "", "when = { ago = \"10m\" }"), "ago");
    one("E137", (CALL, "", "when = { by = \"beast\" }"), "by = ");
    one("E137", (CALL, "", "when = { foes = 3 }"), "foes");
    one("E137", ("call = \"visit\", good = \"meals\",", "", ""), "good");
    one("E137", ("offer = \"goods\", good = \"meals\",", "", ""), "good = ");
    one("E137", ("call = \"goods\", good = \"artefacts\",", "", ""), "good = ");
    assert_eq!(faults(&story("call = \"sale\", good = \"artefacts\",", "", "")), [""; 0]);
    one("E137", (CALL, "", "tells = true"), "tells");
    one("E137", (CALL, "", "stirs = { { \"pursue\" } }"), "\"pursue\"");
    // lines of its own have a line of `lines` that does not end the story
    one("E137", (CALL, "", "ends = true, lines = { { rus = \"а\", eng = \"a\" } }"), "ends");
    let turn =
        "call = \"visit\", nobody = { rus = \"а\", eng = \"a\", lines = { { rus = \"б\", eng = \"b\" } } },";
    one("E137", (turn, "", ""), "lines = { { rus = \"б\"");
    // who writes first
    one("E137", (CALL, "", "who = \"two\""), "{ rus = ");
    let text = story(CALL, "later = true", "");
    assert_eq!(faults(&text), [at("E137", &text, "one = ")]);
    let choice = "return { story = 1, call = \"visit\", cast = { a = {}, b = {} },\nlines = { { { eng = \"a\" }, { who = \"b\", eng = \"b\" } } } }";
    assert_eq!(faults(choice), [at("E137", choice, "{ who")]);
}

#[test]
fn a_call_of_one_attacked_says_by_whom() {
    let attacked = "call = \"attacked\",";
    let asked = story(attacked, "", "when = { by = { \"beast\", \"person\" }, foes = { 2, 9 } }");
    assert_eq!(faults(&asked), [""; 0]);
    one("E132", (attacked, "", "when = { by = \"dog\" }"), "by = ");
    // the game reads it, and it never holds
    one("W146", (attacked, "", "when = { by = { \"beast\", \"hazard\" } }"), "\"hazard\"");
}

#[test]
fn an_event_the_scripts_tell_of() {
    // whom it was about is there of himself, and it needs no deed
    let shots = "event = \"shots\",";
    assert_eq!(faults(&story(shots, "", "to = \"other\", when = { amount = 5, by = \"beast\" }")), [""; 0]);
    one("W146", (shots, "", "when = { by = \"wound\" }"), "by = ");
    one("E137", (shots, "part = \"saw\"", ""), "part");
    one("E134", (shots, "", "to = \"victim\""), "to = ");
}

#[test]
fn an_offer_is_told_by_the_giver_or_by_another() {
    let told = |offer: &str, lines: &str| {
        format!(
            "return {{ story = 1, offer = \"{offer}\", cast = {{ giver = {{}}, teller = {{}} }},\nlines = {{ {lines} }} }}"
        )
    };
    let by = |who: &str| format!("{{ who = \"{who}\", eng = \"a\" }}");
    let choice = |first: &str, second: &str| format!("{{ {}, {} }}", by(first), by(second));
    assert_eq!(faults(&told("nest", &by("teller"))), [""; 0]);
    assert_eq!(faults(&told("nest", &choice("teller", "teller"))), [""; 0]);
    let two = told("nest", &choice("teller", "giver"));
    assert_eq!(faults(&two), [at("E137", &two, "{ who = \"giver\"")]);
    // who tells is there from the beginning
    let late = told("nest", &by("teller")).replace("teller = {}", "teller = { later = true }");
    assert_eq!(faults(&late), [at("E137", &late, "{ who = \"teller\"")]);
    // whom a killer is looked for is there of himself
    assert_eq!(faults(&told("killer", "{ eng = \"$wanted.last\", to = \"wanted\" }")), [""; 0]);
    let nest = told("nest", "{ eng = \"a\", to = \"wanted\" }");
    assert_eq!(faults(&nest), [at("E134", &nest, "to = ")]);
    let several = nest.replace("\"nest\"", "{ \"killer\", \"nest\" }");
    assert_eq!(faults(&several), [at("E134", &several, "to = ")]);
}

#[test]
fn a_part_of_a_text() {
    let parts = |part: &str| format!("call = \"visit\", parts = {{ {part} }},");
    let fine = parts("plea = { rus = \"а\", eng = \"$one $thing\", bandit = { rus = \"а\", eng = \"a\" } }");
    let used = format!("{fine} thanks = {{ rus = \"$plea\", eng = \"$plea\" }},");
    assert_eq!(faults(&story(&used, "", "")), [""; 0]);
    let wrong = |code: &str, part: &str, marker: &str| one(code, (&parts(part), "", ""), marker);
    // what the doer shot with, where there is a doer
    let shot = "a = { rus = \"а\", eng = \"a\", pistol = { rus = \"а\", eng = \"a\" } }";
    wrong("E137", shot, "pistol");
    let killed = format!("on = \"killed\", to_player = true, parts = {{ {shot} }},");
    assert_eq!(faults(&story(&killed, "", "")), [""; 0]);
    wrong("E130", "", "parts");
    wrong("E130", "plea = \"a\"", "plea");
    wrong("E130", "plea = { bandit = { rus = \"а\", eng = \"a\" } }", "plea");
    wrong("E130", "plea = { rus = \"а\", eng = {} }", "eng");
    wrong("E130", "plea = { rus = \"а\", eng = \"a\", bandit = \"a\" }", "bandit");
    wrong("E131", "plea = { rus = \"а\", eng = \"a\", bandit = { russian = \"a\" } }", "russian");
    // its name is its own
    wrong("E132", "one = { rus = \"а\", eng = \"a\" }", "one = ");
    wrong("E132", "money = { rus = \"а\", eng = \"a\" }", "money");
    wrong("E132", "[\"a b\"] = { rus = \"а\", eng = \"a\" }", "[\"a b\"]");
    // no part within a part, and no word nobody has
    let two = "a = { rus = \"а\", eng = \"$b\" }, b = { rus = \"а\", eng = \"b\" }";
    wrong("E135", two, "eng = \"$b\"");
    wrong("E135", "a = { rus = \"а\", eng = \"$c\" }", "eng = \"$c\"");
    wrong("W142", "a = { rus = \"а\", eng = \"a\", bandit = { rus = \"а\" } }", "bandit");
    wrong("W143", "a = { rus = \"а\", eng = \"a\", bandits = { rus = \"а\", eng = \"a\" } }", "bandits");
    // a change that does not give the parts leaves the words to the story it is of
    let change =
        "return { story = 1, edit = \"some/story\", cast = { a = {} }, lines = { { eng = \"$plea $b\" } } }";
    assert_eq!(faults(change), [""; 0]);
}

#[test]
fn what_is_not_written_the_way_it_is_read() {
    let e130 = |text: &str, marker: &str| assert_eq!(faults(text), [at("E130", text, marker)], "{text}");
    e130("return { story = 1, call = \"visit\", lines = { { eng = \"a\" } } }", "return");
    e130("return { story = 1, call = \"visit\", cast = { a = {} } }", "return");
    e130("return { story = 1, call = \"visit\",\ncast = { {} }, lines = { { eng = \"a\" } } }", "cast");
    e130("return { story = 1, call = \"visit\", cast = { a = {} },\nlines = { eng = \"a\" } }", "lines");
    e130("return { story = 1, call = \"visit\", cast = { a = {} },\nlines = { { who = \"a\" } } }", "{ who");
    e130("return { story = 1, call = \"visit\", cast = { a = {} },\nlines = { { eng = \"\" } } }", "eng");
    one("E130", (CALL, "place = { camp = true }", ""), "place");
    one("E130", (CALL, "needs = \"food\"", ""), "needs");
    one("E130", (CALL, "", "when = { hour = 20 }"), "hour");
    one("E130", (CALL, "", "does = { { \"tie\", \"one\" } }"), "{ \"tie\"");
    one("E130", (CALL, "", "does = { tie = 5 }"), "does");
    one("E130", (CALL, "", "stirs = { { \"hunt\", \"trade\" } }"), "{ \"hunt\"");
}

#[test]
fn a_line_without_a_language_the_story_has_elsewhere() {
    let text = "return { story = 1, call = \"visit\", cast = { a = {} },\nlines = {\n{ rus = \"а\", eng = \"a\" },\n{ rus = \"б\" },\n},\nthanks = { eng = \"b\" },\n}";
    assert_eq!(faults(text), [at("W142", text, "{ rus = \"б\""), at("W142", text, "thanks")]);
}

#[test]
fn a_language_of_two_letters_is_one() {
    let text =
        "return { story = 1, call = \"visit\", cast = { a = {} },\nlines = { { eng = \"a\", ua = \"б\" } } }";
    assert_eq!(faults(text), [""; 0]);
    // a field of the story is not a language wherever it stands
    one("E131", (CALL, "", "on = \"kill\""), "on = ");
}

#[test]
fn what_only_the_linked_game_knows() {
    one("W143", (CALL, "calling = { \"hunter\", \"hnter\" }", ""), "\"hnter\"");
    one("W143", (CALL, "faction = \"Stalker\"", ""), "faction");
    one("W143", (CALL, "", "does = { { \"dream\", \"one\", \"fame\" } }"), "\"fame\"");
    // without a game, or with one from before the life, nobody is asked
    let text = story(CALL, "calling = \"hnter\", faction = \"nobody\"", "");
    assert_eq!(faults_in(&Air::default(), "x.storyasset", &text), [""; 0]);
    let old = Air::new(true, "mod", Some(Arc::new(LifeRows::default())), Vec::new(), Vec::new());
    assert_eq!(faults_in(&old, "x.storyasset", &text), [""; 0]);
}

// ---- among the other stories ---------------------------------------------------------------

const TORN: &str = "return { story = 1, call = \"wounded\", cast = { asker = {}, friend = { later = true } },\nlines = { { eng = \"a\" }, { who = \"friend\", eng = \"b\" } } }";

#[test]
fn a_change_names_a_story_that_is_there() {
    let files = [
        ("game:gamedata/stories/calls/torn.storyasset", TORN),
        ("other:quarrel.storyasset", TORN),
        ("air/b_own.storyasset", TORN),
    ];
    let air = linked(&files);
    let edit = |name: &str| format!("return {{ story = 1,\nedit = \"{name}\", loud = 70 }}");
    for there in ["torn", "other/quarrel", "mod/b_own", "unknown/story"] {
        assert_eq!(faults_in(&air, "air/c.storyasset", &edit(there)), [""; 0], "{there}");
    }
    for not_there in ["tern", "b_own", "other/quarel", "mod/own"] {
        assert_eq!(faults_in(&air, "air/c.storyasset", &edit(not_there)), ["E139 2:1"], "{not_there}");
    }
    // the game takes the files in the order of their paths
    let early = edit("mod/b_own");
    let mut with_early = files.to_vec();
    with_early.push(("air/a.storyasset", &early));
    assert_eq!(faults_in(&linked(&with_early), "air/a.storyasset", &early), ["E139 2:1"]);
    // without a game its stories are not known
    let alone = Air::new(false, "mod", None, Vec::new(), Vec::new());
    assert_eq!(faults_in(&alone, "air/c.storyasset", &edit("tern")), [""; 0]);
    assert_eq!(faults_in(&alone, "air/c.storyasset", &edit("mod/own")), ["E139 2:1"]);
}

#[test]
fn a_change_is_checked_as_the_story_it_makes() {
    let game = ("game:gamedata/stories/torn.storyasset", TORN);
    let check = |text: &str| faults_in(&linked(&[game]), "air/c.storyasset", text);
    // the cast is the one of the story that is changed
    let lines = "return { story = 1, edit = \"torn\",\nlines = { { eng = \"a\", to = \"friend\" }, { who = \"fiend\", eng = \"b\" } } }";
    assert_eq!(check(lines), [at("E134", lines, "who")]);
    let cast = "return { story = 1, edit = \"torn\", cast = { asker = {} } }";
    assert_eq!(check(cast), [at("E141", cast, "edit")]);
    let field = "return { story = 1, edit = \"torn\",\nlod = 5 }";
    assert_eq!(check(field), [at("E131", field, "lod")]);
    let long = "return { story = 1, edit = \"torn\",\nlong = true }";
    assert_eq!(check(long), [at("E137", long, "long")]);
    // what another file of the module gives counts
    let other = "return { story = 1, edit = \"torn\",\nlines = { { eng = \"a\" } } }";
    let both = linked(&[game, ("air/b.storyasset", other)]);
    assert_eq!(faults_in(&both, "air/c.storyasset", cast), [""; 0]);
    assert_eq!(faults_in(&both, "air/b.storyasset", other), [""; 0]);
    // a story that is not at hand: the fields by themselves
    let blind = "return { story = 1, edit = \"some/story\",\nlod = 5, lines = { { who = \"anybody\", eng = \"$anybody\", tells = true, after = \"5\" } } }";
    assert_eq!(check(blind), [at("E131", blind, "lod"), at("E133", blind, "after")]);
}

#[test]
fn a_story_taken_away() {
    let game = ("game:gamedata/stories/torn.storyasset", TORN);
    let off = "return { story = 1, edit = \"torn\", off = true }";
    let air = linked(&[game, ("a.storyasset", off)]);
    assert_eq!(faults_in(&air, "a.storyasset", off), [""; 0]);
    let after = "return { story = 1, edit = \"torn\", loud = 5 }";
    assert_eq!(faults_in(&air, "b.storyasset", after), [at("E139", after, "edit")]);
    let idle = "return { story = 1, edit = \"torn\", off = true, loud = 5 }";
    assert_eq!(faults_in(&linked(&[game]), "a.storyasset", idle), [at("W144", idle, "off")]);
    let empty = "return { story = 1, edit = \"torn\" }";
    assert_eq!(faults_in(&linked(&[game]), "a.storyasset", empty), [at("W144", empty, "edit")]);
    let alone = "return { story = 1, off = true }";
    assert_eq!(faults(alone), [at("W144", alone, "off")]);
    let wrong = "return { story = 1, edit = 5, off = \"yes\" }";
    assert_eq!(faults(wrong), [at("E133", wrong, "edit"), at("E133", wrong, "off")]);
}

#[test]
fn a_name_has_one_story() {
    let game = ("game:gamedata/stories/calls/torn.storyasset", TORN);
    let twins = linked(&[game, ("a/lost.storyasset", TORN), ("b/lost.storyasset", TORN)]);
    assert_eq!(faults_in(&twins, "b/lost.storyasset", TORN), ["E140 1:1"]);
    // a module's story of the same name is another one: `mod/torn`
    assert_eq!(faults_in(&twins, "a/torn.storyasset", TORN), [""; 0]);
    // under gamedata\stories it stands among the game's, in the place of the file it lies over
    assert_eq!(faults_in(&twins, "gamedata/stories/torn.storyasset", TORN), ["E140 1:1"]);
    let over = "gamedata/stories/calls/Torn.storyasset";
    assert_eq!(faults_in(&linked(&[game, (over, TORN)]), over, TORN), [""; 0]);
    let slash = TORN.replace("story = 1,", "story = 1, id = \"a/b\",");
    assert_eq!(faults_in(&twins, "gamedata/stories/x.storyasset", &slash), [at("E140", &slash, "id")]);
    assert_eq!(faults_in(&twins, "gamedata/configs/x.storyasset", TORN), ["W144 1:1"]);
}

// ---- the kind ------------------------------------------------------------------------------

#[test]
fn the_kind_and_its_reference() {
    let k = kind();
    assert_eq!((k.name, k.ext, k.header, k.version), ("story", ".storyasset", "story", 1));
    assert!(k.named("story") && k.named("storyasset") && k.known.is_empty());
    assert!(k.reference_doc.ends_with("STORY.md"));
    let text =
        names_text(Some(&LifeRows { there: true, callings: vec!["hunter".into()], ..LifeRows::default() }));
    for (_, all) in names::LISTS {
        assert!(all.iter().all(|n| text.contains(&format!("`{n}`"))));
    }
    assert!(names::DEEDS.iter().all(|d| text.contains(d.form)));
    assert!(text.contains("| `calling` | `hunter` |"));
    assert!(names_text(None).contains("open a project"));
}

#[test]
fn the_page_names_every_field_and_every_code() {
    let named =
        |word: &str| assert!(STORY_MD.contains(&format!("`{word}`")), "STORY.md says nothing of {word}");
    for field in [
        "story",
        "id",
        "edit",
        "off",
        "on",
        "event",
        "call",
        "offer",
        "good",
        "pay",
        "long",
        "urgent",
        "own_net",
        "to_player",
        "weight",
        "loud",
        "rest",
        "reach",
        "cast",
        "when",
        "parts",
        "lines",
        "face",
        "thanks",
        "who",
        "to",
        "after",
        "wait",
        "does",
        "stirs",
        "voices",
        "as",
        "tells",
        "ends",
        "later",
        "other",
        "wanted",
        "foes",
    ] {
        named(field);
    }
    for (turn, _) in names::TURNS {
        named(turn);
    }
    for code in [
        "E130", "E131", "E132", "E133", "E134", "E135", "E136", "E137", "E138", "E139", "E140", "E141",
        "W142", "W143", "W144", "W145", "W146",
    ] {
        named(code);
    }
    // its example is a whole story
    let example = STORY_MD.split("```lua\n").nth(1).and_then(|t| t.split("```").next()).unwrap();
    assert_eq!(faults(example), [""; 0]);
}

#[test]
fn a_build_stops_at_every_fault_and_says_where() {
    let root = std::env::temp_dir().join(format!("gz-story-{}", std::process::id()));
    std::fs::create_dir_all(&root).unwrap();
    let wrong = story(CALL, "corage = 5, calling = \"hnter\"", "");
    let files = [
        ("good.storyasset", TEMPLATE.to_owned()),
        ("wrong.storyasset", wrong),
        ("bare.storyasset", TORN.replace("story = 1, ", "")),
        ("newer.storyasset", TORN.replace("story = 1", "story = 2")),
    ];
    let mut rels = Vec::new();
    for (name, text) in &files {
        std::fs::write(root.join(name), text).unwrap();
        rels.push(RelPath::new(name).unwrap());
    }
    let found = build_errors(&linked(&[]), &root, &rels);
    std::fs::remove_dir_all(&root).unwrap();
    let codes: Vec<&str> = found.iter().map(|p| p.code.as_str()).collect();
    assert_eq!(codes, ["E131", "E001", "newer_version"], "{found:?}");
    assert!(
        found[0].message.starts_with("wrong.storyasset: line 4: nothing is known of 'corage'"),
        "{found:?}"
    );
}

// ---- the graph -------------------------------------------------------------------------------

const PARTS_WAYS: &str = r#"return {
    story = 1,
    cast = { one = {}, two = {} },
    lines = {
        { rus = "Да.", eng = "Yes." }, -- the first word
        {
            { who = "two", when = { chance = 30 }, rus = "А.", eng = "A.",
              lines = { { rus = "Б.", eng = "B." }, { rus = "В.", eng = "C.", ends = true } } },
            { who = "two", rus = "Г.", eng = "D.", does = { "join", "two", "one" } },
        },
        { rus = "Е.", eng = "E." },
    },
    dead = { who = "two", rus = "Ж.", eng = "F." },
}
"#;

fn shown(text: &str) -> (Vec<String>, Vec<String>) {
    let doc = gz_luadata::LuaDoc::parse(text).unwrap();
    let g = graph::graph(&doc.value(), 100.0, &mut |_, _| 50.0);
    let name = |i: &usize| gz_luadata::path::show(&g.cards[*i].path);
    let forks = |f: &graph::Fork| {
        let list = |all: &[usize]| all.iter().map(name).collect::<Vec<_>>().join(" ");
        format!("{} > {}{}", list(&f.from), list(&f.to), if f.otherwise { " otherwise" } else { "" })
    };
    // no card lies over another
    for (i, a) in g.cards.iter().enumerate() {
        for b in &g.cards[i + 1..] {
            let apart = (0..2).any(|k| a.at[k] + a.size[k] <= b.at[k] || b.at[k] + b.size[k] <= a.at[k]);
            assert!(apart, "{a:?} lies over {b:?}");
        }
    }
    (g.cards.iter().map(|c| gz_luadata::path::show(&c.path)).collect(), g.forks.iter().map(forks).collect())
}

#[test]
fn a_story_is_shown_as_its_ways() {
    let (cards, forks) = shown(PARTS_WAYS);
    assert_eq!(cards.len(), 8, "{cards:?}");
    assert_eq!(
        forks,
        [
            " > lines[0]",
            "lines[0] > lines[1][0] lines[1][1]",
            "lines[1][0] > lines[1][0].lines[0]",
            "lines[1][0].lines[0] > lines[1][0].lines[1]",
            "lines[1][1] > lines[2]",
            " > dead",
        ]
    );
    // the call of the template: whoever comes, and what comes of it
    let (_, forks) = shown(TEMPLATE);
    assert!(forks.contains(&" > coming".to_owned()) && forks.contains(&"coming > met".to_owned()));
    // when every way has a condition and lines of its own, the story goes on when none of them fits
    let text = PARTS_WAYS.replace(
        "{ who = \"two\", rus = \"Г.\"",
        "{ who = \"two\", ends = true, when = { chance = 1 }, rus = \"Г.\"",
    );
    assert!(shown(&text).1.contains(&"lines[0] > lines[2] otherwise".to_owned()));
}

#[test]
fn a_line_of_the_text_has_its_card() {
    let doc = gz_luadata::LuaDoc::parse(PARTS_WAYS).unwrap();
    let g = graph::graph(&doc.value(), 100.0, &mut |_, _| 50.0);
    let at = |line| graph::card_at(&g, &doc, line).map(|i| gz_luadata::path::show(&g.cards[i].path));
    assert_eq!(
        [at(5).as_deref(), at(8).as_deref(), at(9).as_deref()],
        [Some("lines[0]"), Some("lines[1][0].lines[0]"), Some("lines[1][1]")]
    );
    assert_eq!(at(2).as_deref(), Some(""));
}

#[test]
fn a_field_goes_to_its_place_in_the_line() {
    use gz_luadata::Value;
    let path = |p: &str| gz_luadata::path::path(p).unwrap();
    let text = edit::put(PARTS_WAYS, &path("lines[0].when.one.courage"), 20.0.into()).unwrap();
    let text = edit::put(&text, &path("lines[0].who"), "one".into()).unwrap();
    let doc = gz_luadata::LuaDoc::parse(&text).unwrap();
    let keys: Vec<String> = doc.keys(&path("lines[0]")).into_iter().map(|(key, _)| key.to_string()).collect();
    assert_eq!(keys, ["who", "when", "rus", "eng"], "{text}");
    assert_eq!(faults(&text), [""; 0]);
    // the last question about somebody takes him and the `when` along
    let text = edit::put(&text, &path("lines[0].when.one.courage"), Value::Nil).unwrap();
    let doc = gz_luadata::LuaDoc::parse(&text).unwrap();
    assert!(doc.get(&path("lines[0].when")).is_none());
    // somebody of the cast of whom nothing is asked stays
    let text = edit::put(&text, &path("cast.third"), gz_luadata::Table::new().into()).unwrap();
    assert_eq!(edit::cast(&gz_luadata::LuaDoc::parse(&text).unwrap()), ["one", "two", "third"]);
}

#[test]
fn the_graph_writes_the_authors_text() {
    use gz_luadata::Value;
    let path = |p: &str| gz_luadata::path::path(p).unwrap();
    let get = |text: &str, p: &str| gz_luadata::LuaDoc::parse(text).unwrap().get(&path(p));
    let who = |text: &str, p: &str| {
        get(text, p).and_then(|v| v.get("who").and_then(Value::as_str).map(str::to_owned))
    };

    // a line after another is said by whoever it was said to
    let (text, at) = edit::after(PARTS_WAYS, &path("lines[0]")).unwrap();
    assert_eq!(at, path("lines[1]"));
    assert_eq!(who(&text, "lines[1]").as_deref(), Some("two"));
    assert!(text.contains("-- the first word"));
    assert_eq!(faults(&text), [""; 0]);
    // taken away again it leaves the text it was
    assert_eq!(edit::remove(&text, &at).unwrap().0, PARTS_WAYS);

    // another way beside a line alone: the line is kept as it is written
    let (text, at) = edit::way(PARTS_WAYS, &path("lines[2]")).unwrap();
    assert_eq!(at, path("lines[2][0]"));
    assert!(
        text.contains("{ rus = \"Е.\", eng = \"E.\" }") && get(&text, "lines[2][0].when.chance").is_some()
    );
    assert_eq!(faults(&text), [""; 0]);
    let (back, at) = edit::remove(&text, &at).unwrap();
    assert_eq!((back.as_str(), at), (PARTS_WAYS, path("lines[2]")));

    // a branch, and more of it; the last line of a branch takes the branch with it
    let (text, at) = edit::branch(PARTS_WAYS, &path("lines[1][1]")).unwrap();
    assert_eq!(at, path("lines[1][1].lines[0]"));
    let (text, at) = edit::branch(&text, &path("lines[1][1]")).unwrap();
    assert_eq!(at, path("lines[1][1].lines[1]"));
    assert_eq!(faults(&text), [""; 0]);
    let (text, _) = edit::remove(&text, &at).unwrap();
    let (text, at) = edit::remove(&text, &path("lines[1][1].lines[0]")).unwrap();
    assert_eq!((text.as_str(), at), (PARTS_WAYS, path("lines[1][1]")));

    // turns, and what may not be done
    let (text, at) = edit::turn(PARTS_WAYS, "silence").unwrap();
    assert_eq!((at, who(&text, "silence").as_deref()), (path("silence"), Some("two")));
    assert_eq!(faults(&text), [""; 0]);
    assert!(edit::turn(PARTS_WAYS, "dead").is_err() && edit::branch(PARTS_WAYS, &path("dead")).is_err());
    assert!(edit::shift(PARTS_WAYS, &path("lines[0]"), -1).is_err());
    assert_eq!(edit::shift(PARTS_WAYS, &path("lines[1][0]"), 1).unwrap().1, path("lines[1][1]"));
    let one = "return { story = 1, call = \"visit\", cast = { one = {} }, lines = { { eng = \"a\" } } }";
    assert!(edit::remove(one, &path("lines[0]")).is_err());

    // values: the tables that lead to one are written with it and go with the last of them
    let chance = path("lines[0].when.chance");
    let text = edit::put(PARTS_WAYS, &chance, 40.0.into()).unwrap();
    assert_eq!(get(&text, "lines[0].when.chance"), Some(40.0.into()));
    assert_eq!(get(&edit::put(&text, &chance, Value::Nil).unwrap(), "lines[0].when"), None);
    // a deed beside one that stands alone
    let deed = Value::from(vec!["leave".into(), "two".into()]);
    let text = edit::add_item(PARTS_WAYS, &path("lines[1][1]"), "does", deed).unwrap();
    assert_eq!(get(&text, "lines[1][1].does").unwrap().arr().len(), 2);
    assert_eq!(faults(&text), [""; 0]);
}
