//! The life of the world as the linked game's rows tell it (`configs\dead_air_x64_life.ltx`; the
//! game's `MODDING.md`, "The life of the world"): the words its keys take, the rows a character
//! or a terrain names, and what it says of terrains by their names. Read out of the configs a
//! game with the module would read, so a module's own rows are among them.

use gz_ltx::Ltx;

/// `life_class` of a character: a person of the world, one of a place, one who may not be lost,
/// one the life never touches.
pub const CLASSES: [&str; 4] = ["free", "household", "tethered", "fixed"];
/// `life_traits` of a character, each from -100 to 100.
pub const TRAITS: [&str; 5] = ["courage", "greed", "loyalty", "company", "diligence"];
/// `life_kind` of a terrain.
pub const PLACE_KINDS: [&str; 9] =
    ["base", "camp", "outpost", "shelter", "field", "lair", "source", "neutral", "underground"];
/// `life_seats` of an exclusive job, in the game's order.
pub const SEATS: [&str; 10] =
    ["bed", "fire", "post", "walk", "lookout", "counter", "bench", "shelter", "field", "ground"];

const WORLD: &str = "life";
const FACTION: &str = "life_faction_";
const CALLING: &str = "life_calling_";
const DREAM: &str = "life_dream_";
const REGION: &str = "life_region_";

/// The parts of a list value (`a, b`), trimmed, the empty ones left out.
pub fn parts(value: &str) -> impl Iterator<Item = &str> {
    value.split(',').map(str::trim).filter(|p| !p.is_empty())
}

/// A row that joins levels or single terrains into one region.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Region {
    pub name: String,
    pub levels: Vec<String>,
    pub terrains: Vec<String>,
}

/// The rows characters and terrains name, and the terrains the rows name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LifeRows {
    /// The configs hold the life: a game from before it has no `[life]`.
    pub there: bool,
    pub callings: Vec<String>,
    /// What somebody may want of his life.
    pub dreams: Vec<String>,
    pub communities: Vec<String>,
    pub regions: Vec<Region>,
    /// Terrains where nobody attacks anybody.
    pub neutral: Vec<String>,
    /// Terrains no war is about.
    pub never_falls: Vec<String>,
    /// The terrains a community enters and leaves the Zone by.
    pub sources: Vec<(String, Vec<String>)>,
}

impl LifeRows {
    #[must_use]
    pub fn read(ltx: &Ltx) -> Self {
        let list = |section: &str, key: &str| -> Vec<String> {
            ltx.r_string(section, key).map(|v| parts(v).map(str::to_owned).collect()).unwrap_or_default()
        };
        let rows = |prefix: &'static str| {
            ltx.sections().iter().filter_map(move |s| s.name.strip_prefix(prefix)).filter(|n| !n.is_empty())
        };
        let named = |prefix: &'static str| -> Vec<String> {
            rows(prefix).filter(|n| *n != "default").map(str::to_owned).collect()
        };
        // "stalker, 0, monolith, 1": the names between their numbers
        let communities = list("game_relations", "communities");
        Self {
            there: ltx.section_exist(WORLD),
            callings: named(CALLING),
            dreams: named(DREAM),
            communities: communities.into_iter().filter(|c| c.parse::<i64>().is_err()).collect(),
            regions: rows(REGION)
                .map(|name| {
                    let section = format!("{REGION}{name}");
                    Region {
                        name: name.to_owned(),
                        levels: list(&section, "levels"),
                        terrains: list(&section, "terrains"),
                    }
                })
                .collect(),
            neutral: list(WORLD, "neutral"),
            never_falls: list(WORLD, "never_falls"),
            sources: rows(FACTION)
                .map(|name| (name.to_owned(), list(&format!("{FACTION}{name}"), "sources")))
                .filter(|(_, terrains)| !terrains.is_empty())
                .collect(),
        }
    }

    /// The region of a terrain that names none itself: the row that lists the terrain, the row
    /// that lists its level, the level alone.
    #[must_use]
    pub fn region_of<'a>(&'a self, terrain: &str, level: &'a str) -> &'a str {
        let has = |list: &[String], name: &str| list.iter().any(|x| x.eq_ignore_ascii_case(name));
        self.regions
            .iter()
            .find(|r| has(&r.terrains, terrain))
            .or_else(|| self.regions.iter().find(|r| has(&r.levels, level)))
            .map_or(level, |r| r.name.as_str())
    }

    /// The communities whose people enter the Zone by a terrain, as their rows say.
    #[must_use]
    pub fn sources_of(&self, terrain: &str) -> Vec<&str> {
        self.sources
            .iter()
            .filter(|(_, list)| list.iter().any(|t| t.eq_ignore_ascii_case(terrain)))
            .map(|(name, _)| name.as_str())
            .collect()
    }

    /// The names a terrain's `life_region` may have beside its level's own: the rows', then the
    /// levels they join.
    #[must_use]
    pub fn region_names(&self) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for name in self.regions.iter().map(|r| &r.name).chain(self.regions.iter().flat_map(|r| &r.levels)) {
            if !out.iter().any(|x| x.eq_ignore_ascii_case(name)) {
                out.push(name.clone());
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gz_ltx::{Dialect, parse_file};
    use rustc_hash::FxHashMap;

    fn rows(text: &str) -> LifeRows {
        let mut files = FxHashMap::default();
        files.insert("system.ltx".to_owned(), parse_file(text, Dialect::Editor));
        LifeRows::read(&Ltx::assemble_map("system.ltx", &files, Dialect::Editor).unwrap().ltx)
    }

    #[test]
    fn the_rows_name_callings_regions_and_terrains() {
        let r = rows(
            "[game_relations]\ncommunities = loners, 0, guards, 1\n\
             [life]\nneutral = inn, ferry\nnever_falls = inn\n\
             [life_faction_default]\n[life_faction_loners]\nsources = road_in\n[life_faction_guards]\n\
             [life_calling_default]\n[life_calling_hunter]\n\
             [life_dream_default]\n[life_dream_home]\n[life_dream_kit]\n\
             [life_region_north]\nlevels = hills, caves\nterrains = far_mill\n",
        );
        assert!(r.there);
        assert_eq!(r.callings, ["hunter"]);
        assert_eq!(r.dreams, ["home", "kit"]);
        assert_eq!(r.communities, ["loners", "guards"]);
        assert_eq!(r.neutral, ["inn", "ferry"]);
        assert_eq!(r.never_falls, ["inn"]);
        assert_eq!(r.sources_of("ROAD_IN"), ["loners"]);
        assert!(r.sources_of("inn").is_empty());
        assert_eq!(r.region_of("inn", "caves"), "north");
        assert_eq!(r.region_of("far_mill", "marsh"), "north");
        assert_eq!(r.region_of("inn", "marsh"), "marsh");
        assert_eq!(r.region_names(), ["north", "hills", "caves"]);
    }

    #[test]
    fn a_game_from_before_the_life_has_no_rows() {
        let r = rows("[stalker]\nclass = AI_STL_S\n");
        assert_eq!(r, LifeRows::default());
    }
}
