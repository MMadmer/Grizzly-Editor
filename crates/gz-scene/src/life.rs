//! What the life of the world derives from a terrain (`scene.life`): the game reads a place off
//! the level around it - the ways and the covers named after the terrain, the jobs written in its
//! file - and only what those do not say is for the `life` key. This is the game's own derivation
//! over the scene, with the reason an author needs when the answer is not the one he meant: a
//! numbering with a gap, a job file that says nothing of its seat.
//!
//! What only the whole world tells is not here: somebody who serves at the terrain makes it a
//! base, a passage of the level beside it a way in, more posts than beds beside such a place an
//! outpost, a level without a sky the underground. The game adds these, and never to a terrain
//! that says its kinds.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use gz_base::SmolStr;
use gz_editor::Editor;
use gz_entities::{Class, Settings};
use gz_game::LifeRows;
use gz_game::life::{PLACE_KINDS, SEATS, parts};
use gz_ltx::Ltx;
use rustc_hash::FxHashMap;
use serde_json::{Map, Value, json};

use crate::class::ObjClass;
use crate::game::config_tree;
use crate::math::Vec3;
use crate::model::{ObjData, Object, SceneState};
use crate::objects::life::TERRAIN_SECTION;

/// The rows of the life in the configs a game with the module would read.
pub async fn rows(editor: &Arc<Editor>) -> LifeRows {
    match crate::game::settings(editor).await {
        Some(g) => editor.exec.cpu(move || LifeRows::read(g.ltx())).await,
        None => LifeRows::default(),
    }
}

/// What the derivation reads besides the terrain.
pub struct LifeCx<'a> {
    pub state: &'a SceneState,
    pub rows: &'a LifeRows,
    /// The configs: whose squads a terrain gives birth to.
    pub settings: Option<&'a dyn Settings>,
    /// A config file's text by its path under `configs`.
    pub read: &'a dyn Fn(&str) -> Option<String>,
}

/// One seat somebody of the terrain can take.
#[derive(Clone, Debug, PartialEq)]
pub struct Seat {
    /// One of [`SEATS`].
    pub kind: &'static str,
    /// The way, the cover or the job it is.
    pub name: String,
    pub at: Vec3,
    /// A post or a lookout in the outer third of the place: whoever comes meets it first.
    pub outer: bool,
}

/// What the game makes of a terrain.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Place {
    pub name: String,
    pub kinds: Vec<&'static str>,
    /// The `life_*` keys the terrain says, its own custom data before its file.
    pub said: BTreeMap<&'static str, String>,
    /// How many squads it takes at most (`max_population`).
    pub room: u32,
    pub neutral: bool,
    pub can_fall: bool,
    pub sources: Vec<String>,
    pub region: String,
    pub seats: Vec<Seat>,
    /// Ways and covers named after the terrain the game never comes to: a number is missing
    /// before theirs.
    pub unread: Vec<String>,
}

/// The ways of a terrain and the seats each gives: `<terrain><word><n><tail>`.
const WAYS: [(&str, &str, &str, u32); 7] = [
    ("_sleep_", "", "bed", 1),
    ("_guard_", "_walk", "post", 2),
    ("_camper_", "_walk", "post", 1),
    ("_sniper_", "_walk", "lookout", 1),
    ("_walker_", "_walk", "walk", 1),
    ("_collector_", "_walk", "field", 1),
    ("_surge_", "_walk", "shelter", 1),
];
const PATROL: (&str, &str) = ("_patrol_", "_walk");
const PATROL_MEN: u32 = 3;
const PATROL_MOST: u32 = 16;
const COVERS: [(&str, &str); 2] = [("_animpoint_", "bench"), ("_surge_animpoint_", "shelter")];
const FIRES: &str = "_campfire_";
const ROUND_ONE_FIRE: u32 = 6;
/// Directions around a spot, the game's.
const AROUND: [(f32, f32); 8] = [
    (1.0, 0.0),
    (-0.5, 0.866_025_4),
    (-0.5, -0.866_025_4),
    (0.5, 0.866_025_4),
    (-1.0, 0.0),
    (0.5, -0.866_025_4),
    (0.0, 1.0),
    (0.0, -1.0),
];
const KEYS: [&str; 5] = ["life_kind", "life_neutral", "life_can_fall", "life_source", "life_region"];

/// The first point of every way, and the covers and the fires, by name.
struct Spots<'a> {
    ways: FxHashMap<&'a str, (&'a str, Vec3)>,
    covers: FxHashMap<&'a str, Vec3>,
}

impl<'a> Spots<'a> {
    fn of(state: &'a SceneState) -> Self {
        let ways = state
            .of_class(ObjClass::Way)
            .filter(|o| !o.marks.removed)
            .filter_map(|o| {
                let ObjData::Way(w) = &o.data else { return None };
                w.points.first().map(|p| (o.name.as_str(), (p.name.as_str(), p.position)))
            })
            .collect();
        let covers = state
            .of_class(ObjClass::SpawnPoint)
            .filter(|o| !o.marks.removed && is_spot(o))
            .map(|o| (o.name.as_str(), o.position()))
            .collect();
        Self { ways, covers }
    }
}

/// A smart cover or a fire people sit around.
fn is_spot(o: &Object) -> bool {
    let ObjData::Spawn(d) = &o.data else { return false };
    d.entity
        .as_ref()
        .and_then(crate::objects::SpawnEntity::entity)
        .and_then(gz_entities::Entity::class_info)
        .is_some_and(|c| c.class == Class::SmartCover || c.clsid.trim() == "Z_CFIRE")
}

/// A line of a section that says something.
fn said<'l>(ltx: &'l Ltx, section: &str, key: &str) -> Option<&'l str> {
    let value = ltx.section(&section.to_ascii_lowercase())?.get(key)?.value.as_deref()?;
    Some(value.trim()).filter(|v| !v.is_empty())
}

/// What a condition list may answer, without the terms it stands under and without what it does.
fn without_terms(list: &str) -> String {
    let mut plain = String::with_capacity(list.len());
    let mut closes = None;
    for c in list.chars() {
        match (closes, c) {
            (Some(end), _) if c == end => closes = None,
            (Some(_), _) => {}
            (None, '{') => closes = Some('}'),
            (None, '%') => closes = Some('%'),
            (None, _) => plain.push(c),
        }
    }
    plain
}

fn says_yes(text: &str) -> bool {
    ["on", "yes", "true", "1"].iter().any(|y| text.trim().eq_ignore_ascii_case(y))
}

/// The number text starts with, as the game's `atoi` reads it.
fn whole(text: &str) -> u32 {
    let digits: String = text.trim().chars().take_while(char::is_ascii_digit).collect();
    digits.parse().unwrap_or(0)
}

/// The words of a terrain: its own custom data, then the file its `cfg` names.
struct Written {
    own: Option<Ltx>,
    file: Option<Ltx>,
    names_file: bool,
}

impl Written {
    fn of(custom_data: &str, read: &dyn Fn(&str) -> Option<String>) -> Self {
        // the custom data is a config of its own, whatever its name
        const OWN: &str = "custom_data";
        let own = config_tree(OWN, &|p| if p == OWN { Some(custom_data.to_owned()) } else { read(p) });
        let cfg = own.as_ref().and_then(|l| said(l, TERRAIN_SECTION, "cfg")).map(str::to_owned);
        let file = cfg.as_deref().and_then(|p| config_tree(p, read));
        Self { own, file, names_file: cfg.is_some() }
    }

    fn get(&self, key: &str) -> Option<&str> {
        self.own
            .as_ref()
            .and_then(|l| said(l, TERRAIN_SECTION, key))
            .or_else(|| self.file.as_ref().and_then(|l| said(l, TERRAIN_SECTION, key)))
    }

    /// The one that has a section.
    fn with(&self, section: &str) -> Option<&Ltx> {
        let has = |l: &&Ltx| l.section_exist(&section.to_ascii_lowercase());
        self.own.as_ref().filter(has).or_else(|| self.file.as_ref().filter(has))
    }

    /// Where the exclusive jobs are written: the file when one is named.
    fn jobs(&self) -> Option<&Ltx> {
        if self.names_file { self.file.as_ref() } else { self.own.as_ref() }
    }
}

/// The seats of one terrain, found in the game's order.
struct Finder<'a> {
    spots: &'a Spots<'a>,
    name: &'a str,
    at: Vec3,
    room: u32,
    seats: Vec<Seat>,
    unread: Vec<String>,
}

impl Finder<'_> {
    fn add(&mut self, kind: &'static str, name: String, at: Vec3) {
        self.seats.push(Seat { kind, name, at, outer: false });
    }

    fn numbered(&self, word: &str, n: u32, tail: &str) -> String {
        format!("{}{word}{n}{tail}", self.name)
    }

    /// The names of a numbering the game stops before: it counts from 1 and ends at the first
    /// number that is missing.
    fn beyond<'n>(&mut self, names: impl Iterator<Item = &'n str>, word: &str, tail: &str, first: u32) {
        let mut lost: Vec<(u32, String)> = names
            .filter_map(|n| {
                let digits = n.strip_prefix(self.name)?.strip_prefix(word)?.strip_suffix(tail)?;
                let number =
                    digits.bytes().all(|b| b.is_ascii_digit()).then(|| digits.parse::<u32>().ok())??;
                // `_01` is no `_1`
                let read = (1..first).contains(&number) && digits == number.to_string();
                (!read).then(|| (number, n.to_owned()))
            })
            .collect();
        lost.sort();
        self.unread.extend(lost.into_iter().map(|(_, n)| n));
    }

    fn ways(&mut self, word: &str, tail: &str, kind: &'static str, men: impl Fn(&str) -> u32) {
        let spots = self.spots;
        let mut n = 1;
        loop {
            let name = self.numbered(word, n, tail);
            let Some((point, at)) = spots.ways.get(name.as_str()).copied() else { break };
            for _ in 0..men(point) {
                self.add(kind, name.clone(), at);
            }
            n += 1;
        }
        self.beyond(spots.ways.keys().copied(), word, tail, n);
    }

    fn covers(&mut self, word: &str, kind: &'static str) {
        let spots = self.spots;
        let mut n = 1;
        while let Some(at) = spots.covers.get(self.numbered(word, n, "").as_str()).copied() {
            self.add(kind, self.numbered(word, n, ""), at);
            n += 1;
        }
        self.beyond(spots.covers.keys().copied(), word, "", n);
    }

    /// As many jobs as the scripts make for a fire and for the open ground.
    fn loose_jobs(&self) -> u32 {
        if self.room == 0 { 1 } else { self.room * 3 }
    }

    fn fires(&mut self) {
        let spots = self.spots;
        let mut burning = Vec::new();
        while let Some(at) =
            spots.covers.get(self.numbered(FIRES, burning.len() as u32 + 1, "").as_str()).copied()
        {
            burning.push(at);
        }
        self.beyond(spots.covers.keys().copied(), FIRES, "", burning.len() as u32 + 1);
        let fires = burning.len() as u32;
        for i in 0..self.loose_jobs().min(fires * ROUND_ONE_FIRE) {
            let (x, z) = AROUND[(i / fires) as usize];
            let at = burning[(i % fires) as usize] + Vec3::new(x, 0.0, z) * 1.6;
            self.add("fire", self.numbered(FIRES, i % fires + 1, ""), at);
        }
    }

    fn ground(&mut self) {
        for (i, (x, z)) in (0..self.loose_jobs()).zip(AROUND.into_iter().cycle()) {
            let metres = 2.5 + 1.5 * (i / 8) as f32;
            self.add("ground", self.name.to_owned(), self.at + Vec3::new(x, 0.0, z) * metres);
        }
    }

    /// The jobs written in the terrain's file: a counter where somebody trades or is marked on
    /// the map, any other by its `life_seats`.
    fn written(&mut self, written: &Written, read: &dyn Fn(&str) -> Option<String>) {
        let Some(ini) = written.jobs() else { return };
        let mut jobs: Vec<(String, String)> = Vec::new();
        if let Some(own) = ini.section("exclusive") {
            jobs.extend(own.items.iter().filter_map(|i| {
                let file = i.value.as_deref().map(str::trim).filter(|v| !v.is_empty())?;
                Some((i.key.to_string(), file.to_owned()))
            }));
        } else {
            for n in 1.. {
                let job = format!("work{n}");
                let Some(file) = said(ini, TERRAIN_SECTION, &job) else { break };
                jobs.push((job, file.to_owned()));
            }
        }
        for (job, file) in jobs {
            if let Some(ini) = config_tree(&format!("scripts\\{file}"), read) {
                self.job(&ini, &format!("logic@{job}"));
            }
        }
    }

    fn job(&mut self, ini: &Ltx, logic: &str) {
        let kind = match said(ini, logic, "life_seats") {
            Some(word) => SEATS.into_iter().find(|s| *s == word),
            None if said(ini, logic, "trade").or_else(|| said(ini, logic, "level_spot")).is_some() => {
                Some("counter")
            }
            None => None,
        };
        let Some(kind) = kind else { return };
        let Some(active) = said(ini, logic, "active").filter(|a| ini.section_exist(&a.to_ascii_lowercase()))
        else {
            return;
        };
        if let Some(cover) = said(ini, active, "cover_name") {
            if let Some(at) = self.spots.covers.get(cover).copied() {
                self.add(kind, cover.to_owned(), at);
            }
            return;
        }
        let Some(way) = ["path_walk", "path_main", "path_home"].iter().find_map(|k| said(ini, active, k))
        else {
            return;
        };
        let name = match said(ini, logic, "prefix_name") {
            Some("nil") => way.to_owned(),
            prefix => format!("{}_{way}", prefix.unwrap_or(self.name)),
        };
        if let Some((_, at)) = self.spots.ways.get(name.as_str()).copied() {
            self.add(kind, name, at);
        }
    }

    /// The posts at the edge are those in the outer third of the place.
    fn mark_edge(&mut self) {
        let middle = self.at;
        let far = |s: &Seat| (s.at.x - middle.x).powi(2) + (s.at.z - middle.z).powi(2);
        let farthest = self.seats.iter().map(far).fold(0.0, f32::max);
        for s in &mut self.seats {
            s.outer = matches!(s.kind, "post" | "lookout") && far(s) * 9.0 >= farthest * 4.0;
        }
    }
}

/// The squads born at a terrain: `[smart_terrain] respawn_params` names rows, each row its
/// `spawn_squads`.
fn births(written: &Written) -> Vec<String> {
    let Some(rows) = written.get("respawn_params") else { return Vec::new() };
    let Some(ini) = written.with(rows).and_then(|l| l.section(&rows.to_ascii_lowercase())) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for row in &ini.items {
        let squads = written.with(&row.key).and_then(|l| said(l, &row.key, "spawn_squads"));
        if let Some(squads) = squads {
            out.extend(parts(&without_terms(squads)).map(str::to_owned));
        }
    }
    out
}

/// Whether a squad brings beasts: one of its members is a creature and no person.
fn of_beasts(settings: &dyn Settings, squad: &str) -> bool {
    ["npc", "npc_random"].iter().filter_map(|k| settings.r_string(squad, k)).flat_map(parts).any(|member| {
        settings.r_string(member, "class").is_some_and(|c| {
            let c = c.trim();
            !c.is_empty() && !c.starts_with("AI_STL") && !c.starts_with("AI_TRD")
        })
    })
}

/// What the game makes of the terrains of the scene, by name: of those `only` names (any case),
/// or of every one.
#[must_use]
pub fn places(cx: &LifeCx<'_>, only: Option<&[String]>) -> Vec<Place> {
    let spots = Spots::of(cx.state);
    let wanted = |o: &Object| only.is_none_or(|names| names.iter().any(|n| o.name.eq_ignore_ascii_case(n)));
    let mut out: Vec<Place> = cx
        .state
        .of_class(ObjClass::SpawnPoint)
        .filter(|o| !o.marks.removed && wanted(o))
        .filter_map(|o| place_of(cx, &spots, o))
        .collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

fn place_of(cx: &LifeCx<'_>, spots: &Spots<'_>, o: &Object) -> Option<Place> {
    let ObjData::Spawn(d) = &o.data else { return None };
    let terrain = d.terrain()?;
    // the keys of the scene ride in the custom data the build writes
    let (text, _) = d.life.written_into(terrain.custom_data().unwrap_or_default());
    let written = Written::of(&text, cx.read);

    let room = written
        .get("max_population")
        .map_or(0, |list| parts(&without_terms(list)).map(whole).max().unwrap_or(0));
    let mut finder = Finder {
        spots,
        name: o.name.as_str(),
        at: o.position(),
        room: room.min(255),
        seats: Vec::new(),
        unread: Vec::new(),
    };
    for (word, tail, kind, men) in WAYS {
        finder.ways(word, tail, kind, |_| men);
    }
    // the first point of a patrol says for how many men it is: `wp00|a=patrol|count=2`
    finder.ways(PATROL.0, PATROL.1, "walk", |point| {
        point.split_once("|count=").map_or(PATROL_MEN, |(_, n)| whole(n).min(PATROL_MOST))
    });
    for (word, kind) in COVERS {
        finder.covers(word, kind);
    }
    finder.fires();
    finder.written(&written, cx.read);
    finder.ground();
    finder.mark_edge();
    let Finder { room, mut seats, unread, .. } = finder;
    let order = |kind: &str| SEATS.iter().position(|s| *s == kind);
    seats.sort_by_key(|s| order(s.kind));

    let said: BTreeMap<&'static str, String> =
        KEYS.into_iter().filter_map(|k| Some((k, written.get(k)?.to_owned()))).collect();
    let listed = |names: &[String]| names.iter().any(|n| n.eq_ignore_ascii_case(&o.name));
    let neutral = said.get("life_neutral").map_or_else(|| listed(&cx.rows.neutral), |v| says_yes(v));
    let can_fall = said.get("life_can_fall").map_or_else(|| !listed(&cx.rows.never_falls), |v| says_yes(v));
    let sources: Vec<String> = match said.get("life_source") {
        Some(v) => parts(v).map(str::to_owned).collect(),
        None => cx.rows.sources_of(&o.name).into_iter().map(str::to_owned).collect(),
    };
    let level = cx.state.meta.level_name();
    let region = match said.get("life_region") {
        Some(v) => v.clone(),
        None => cx.rows.region_of(&o.name, &level).to_owned(),
    };

    let has = |kind: &str| seats.iter().any(|s| s.kind == kind);
    let mut kinds: BTreeSet<&str> = match said.get("life_kind") {
        Some(v) => {
            // letter for letter, as the game reads them
            parts(v).filter_map(|k| PLACE_KINDS.into_iter().find(|p| *p == k)).collect()
        }
        None => {
            let seen = [
                ("base", has("counter")),
                ("camp", !has("counter") && (has("bed") || has("fire"))),
                ("shelter", has("shelter")),
                ("field", has("field")),
                ("lair", cx.settings.is_some_and(|s| births(&written).iter().any(|q| of_beasts(s, q)))),
            ];
            seen.into_iter().filter(|(_, is)| *is).map(|(k, _)| k).collect()
        }
    };
    kinds.extend(neutral.then_some("neutral"));
    kinds.extend((!sources.is_empty()).then_some("source"));
    // said among the kinds it is neutral too
    let neutral = kinds.contains("neutral");
    let kinds = PLACE_KINDS.into_iter().filter(|k| kinds.contains(k)).collect();
    Some(Place {
        name: o.name.to_string(),
        kinds,
        said,
        room,
        neutral,
        can_fall,
        sources,
        region,
        seats,
        unread,
    })
}

/// A place as `scene.life` answers it; `seats` lists each one.
#[must_use]
pub fn answer(p: &Place, seats: bool) -> Value {
    let mut count: Map<String, Value> = Map::new();
    for kind in SEATS {
        let n = p.seats.iter().filter(|s| s.kind == kind).count();
        if n > 0 {
            count.insert(kind.to_owned(), json!(n));
        }
    }
    let mut out = Map::new();
    out.insert("name".into(), json!(p.name));
    out.insert("kinds".into(), json!(p.kinds));
    out.insert("said".into(), json!(p.said));
    out.insert("room".into(), json!(p.room));
    out.insert("neutral".into(), json!(p.neutral));
    out.insert("can_fall".into(), json!(p.can_fall));
    out.insert("sources".into(), json!(p.sources));
    out.insert("region".into(), json!(p.region));
    out.insert("seats".into(), Value::Object(count));
    out.insert("outer_posts".into(), json!(p.seats.iter().filter(|s| s.outer).count()));
    if !p.unread.is_empty() {
        out.insert("unread".into(), json!(p.unread));
    }
    if seats {
        let each: Vec<Value> = p
            .seats
            .iter()
            .filter(|s| s.kind != "ground")
            .map(|s| json!({ "kind": s.kind, "name": s.name, "pos": s.at.to_array(), "outer": s.outer }))
            .collect();
        out.insert("each".into(), json!(each));
    }
    Value::Object(out)
}

/// The words of a terrain's `life` that say nothing to the linked game (`S239`).
#[must_use]
pub fn faults(o: &Object, rows: Option<&LifeRows>) -> Vec<String> {
    let ObjData::Spawn(d) = &o.data else { return Vec::new() };
    if d.life.is_empty() {
        return Vec::new();
    }
    let decoded = d.entity.as_ref().and_then(crate::objects::SpawnEntity::entity).is_some();
    if decoded && d.terrain().is_none() {
        return vec![format!(
            "'{}' is no terrain: what it says to the life of the world is left out",
            o.name
        )];
    }
    // the game compares these letter for letter
    let known = |names: &[&str], name: &SmolStr| names.contains(&name.as_str());
    let mut out: Vec<String> = d
        .life
        .kinds
        .iter()
        .filter(|k| !known(&PLACE_KINDS, k))
        .map(|k| {
            format!("'{}' says it is '{k}': the kinds of a place are {}", o.name, PLACE_KINDS.join(", "))
        })
        .collect();
    let Some(rows) = rows else { return out };
    if !rows.there {
        out.push(format!(
            "'{}' speaks to the life of the world, which the linked game does not keep: it reads none of it",
            o.name
        ));
        return out;
    }
    let communities: Vec<&str> = rows.communities.iter().map(String::as_str).collect();
    out.extend(d.life.sources.iter().filter(|c| !communities.is_empty() && !known(&communities, c)).map(
        |c| {
            format!(
                "'{}' is a way into the Zone for '{c}', a community the linked game does not have",
                o.name
            )
        },
    ));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::objects::{PointKind, SpawnData, SpawnEntity, WayData, WayPoint};
    use gz_entities::{MapSettings, PropContext, PropValue};

    fn settings() -> MapSettings {
        MapSettings::new()
            .section("script", &[("current_server_entity_version", "12")])
            .section("smart_terrain", &[("class", "SMRTTRRN")])
            .section("campfire", &[("class", "Z_CFIRE")])
            .section("pack", &[("npc", "hound, hound")])
            .section("patrol", &[("npc", "guard")])
            .section("hound", &[("class", "SM_DOG_S")])
            .section("guard", &[("class", "AI_STL_S")])
    }

    fn point(s: &mut SceneState, section: &str, name: &str, custom_data: &str, at: Vec3) {
        let ctx = PropContext::default();
        let mut e = gz_entities::Entity::create(section, &settings()).unwrap();
        if !custom_data.is_empty() {
            let path = e.properties(&ctx).into_iter().find(|p| p.key() == "custom_data").unwrap().path;
            e.set(&path, &PropValue::Text(custom_data.to_owned()), &ctx).unwrap();
        }
        let mut d = SpawnData::of_kind(PointKind::Spawn);
        d.entity = Some(SpawnEntity::Decoded(Arc::new(e)));
        let mut o = Object::new(ObjClass::SpawnPoint, name, ObjData::Spawn(Box::new(d)));
        o.xform.position = at;
        s.insert(o);
    }

    fn way(s: &mut SceneState, name: &str, first: &str, at: Vec3) {
        let w = WayData { kind: 0, points: vec![WayPoint::new(first, at)] };
        s.insert(Object::new(ObjClass::Way, name, ObjData::Way(w)));
    }

    fn count(p: &Place, kind: &str) -> usize {
        p.seats.iter().filter(|s| s.kind == kind).count()
    }

    fn files(path: &str) -> Option<String> {
        Some(
            match path {
                "scripts\\mill.ltx" => {
                    "[smart_terrain]\nmax_population = {+rich} 3, 2\nrespawn_params = births\n\
                     [births]\npacks\n[packs]\nspawn_squads = pack\n\
                     [exclusive]\nseller = mill_seller.ltx\nidler = mill_idler.ltx\n"
                }
                "scripts\\mill_seller.ltx" => {
                    "[logic@seller]\nactive = walker@seller\ntrade = goods\n\
                     [walker@seller]\npath_walk = seller_walk\n"
                }
                "scripts\\mill_idler.ltx" => {
                    "[logic@idler]\nactive = walker@idler\n[walker@idler]\npath_walk = seller_walk\n"
                }
                _ => return None,
            }
            .to_owned(),
        )
    }

    fn read_place(s: &SceneState, rows: &LifeRows) -> Place {
        let st = settings();
        let cx = LifeCx { state: s, rows, settings: Some(&st), read: &files };
        let mut all = places(&cx, Some(&["MILL".to_owned()]));
        assert_eq!(all.len(), 1);
        all.remove(0)
    }

    #[test]
    fn a_place_is_what_its_ways_and_jobs_make_it() {
        let mut s = SceneState::default();
        point(&mut s, "smart_terrain", "mill", "[smart_terrain]\ncfg = scripts\\mill.ltx\n", Vec3::ZERO);
        point(&mut s, "campfire", "mill_campfire_1", "", Vec3::new(2.0, 0.0, 0.0));
        way(&mut s, "mill_sleep_1", "wp", Vec3::new(1.0, 0.0, 0.0));
        // the second is missing: the third is never read
        way(&mut s, "mill_sleep_3", "wp", Vec3::new(1.0, 0.0, 0.0));
        way(&mut s, "mill_guard_1_walk", "wp", Vec3::new(30.0, 0.0, 0.0));
        way(&mut s, "mill_sniper_1_walk", "wp", Vec3::new(3.0, 0.0, 0.0));
        way(&mut s, "mill_patrol_1_walk", "wp00|a=patrol|count=2", Vec3::ZERO);
        way(&mut s, "mill_seller_walk", "wp", Vec3::new(4.0, 0.0, 0.0));
        let p = read_place(&s, &LifeRows::default());
        assert_eq!(p.room, 3);
        assert_eq!(p.kinds, ["base", "lair"]);
        assert_eq!((count(&p, "bed"), count(&p, "post"), count(&p, "walk")), (1, 2, 2));
        // one fire has six seats round it, the open ground three for each squad there is room for
        assert_eq!((count(&p, "fire"), count(&p, "ground"), count(&p, "counter")), (6, 9, 1));
        assert_eq!(p.unread, ["mill_sleep_3"]);
        let edge: Vec<&str> = p.seats.iter().filter(|s| s.outer).map(|s| s.name.as_str()).collect();
        assert_eq!(edge, ["mill_guard_1_walk", "mill_guard_1_walk"]);
        let a = answer(&p, true);
        assert_eq!(a["seats"]["bed"], 1);
        assert_eq!(a["outer_posts"], 2);
        assert_eq!(a["each"].as_array().map(Vec::len), Some(1 + 2 + 2 + 6 + 1 + 1));
    }

    #[test]
    fn what_is_said_stands_before_what_is_seen_and_the_rows() {
        let mut s = SceneState::default();
        point(&mut s, "smart_terrain", "mill", "[smart_terrain]\nlife_region = marsh\n", Vec3::ZERO);
        way(&mut s, "mill_sleep_1", "wp", Vec3::ZERO);
        let rows = LifeRows {
            there: true,
            neutral: vec!["mill".into()],
            never_falls: vec!["mill".into()],
            communities: vec!["loners".into()],
            sources: vec![("loners".into(), vec!["mill".into()])],
            ..LifeRows::default()
        };
        let p = read_place(&s, &rows);
        assert_eq!(p.kinds, ["camp", "source", "neutral"]);
        assert!(p.neutral && !p.can_fall);
        assert_eq!((p.sources.as_slice(), p.region.as_str()), (&["loners".to_owned()][..], "marsh"));

        // the scene's own key over the custom data and the rows
        let mut o = (**s.find(ObjClass::SpawnPoint, "mill").unwrap()).clone();
        let ObjData::Spawn(d) = &mut o.data else { panic!() };
        d.life.kinds = vec!["outpost".into()];
        d.life.neutral = Some(false);
        d.life.region = "north".into();
        s.replace(o);
        let p = read_place(&s, &rows);
        assert_eq!(p.kinds, ["outpost", "source"]);
        assert_eq!((p.neutral, p.region.as_str()), (false, "north"));
    }

    #[test]
    fn a_word_nobody_reads_is_said() {
        let mut s = SceneState::default();
        point(&mut s, "smart_terrain", "mill", "", Vec3::ZERO);
        point(&mut s, "campfire", "fire", "", Vec3::ZERO);
        let say = |name: &str, rows: Option<&LifeRows>| {
            let mut o = (**s.find(ObjClass::SpawnPoint, name).unwrap()).clone();
            let ObjData::Spawn(d) = &mut o.data else { panic!() };
            d.life.kinds = vec!["base".into(), "Camp".into()];
            d.life.sources = vec!["loners".into(), "nobody".into()];
            faults(&o, rows)
        };
        let rows = LifeRows { there: true, communities: vec!["loners".into()], ..LifeRows::default() };
        let f = say("mill", Some(&rows));
        assert_eq!(f.len(), 2, "{f:?}");
        assert!(f[0].contains("'Camp'") && f[1].contains("'nobody'"), "{f:?}");
        assert_eq!(say("mill", None).len(), 1);
        assert!(say("mill", Some(&LifeRows::default()))[1].contains("does not keep"));
        assert!(say("fire", Some(&rows))[0].contains("is no terrain"));
        assert!(faults(s.find(ObjClass::SpawnPoint, "mill").unwrap(), Some(&rows)).is_empty());
    }
}
