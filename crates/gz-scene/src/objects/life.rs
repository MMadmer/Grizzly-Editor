//! What a terrain says to the life of the world (`life` of a spawn point; the game's
//! `MODDING.md`, "The life of the world"): what kind of place it is, whether anybody fights over
//! it, who enters the Zone by it. All of it is optional: the game derives a place from the ways
//! and the covers named after it, and [`crate::life`] says what it derives. The bake writes what
//! is said into the `[smart_terrain]` section of the terrain's custom data.

use gz_base::SmolStr;
use gz_entities::Entity;
use gz_ltx::LtxDoc;

use super::{SpawnData, SpawnEntity};

/// The engine class of a terrain.
const TERRAIN_CLASS: &str = "SMRTTRRN";
/// The section of a terrain's custom data the game reads all of this from.
pub const TERRAIN_SECTION: &str = "smart_terrain";

/// The author's word on a terrain; what is empty the game decides.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TerrainLife {
    /// `base`, `camp`, `outpost`, ...: said, they replace what the game sees.
    pub kinds: Vec<SmolStr>,
    /// Nobody attacks anybody there.
    pub neutral: Option<bool>,
    /// It may be a stake of a war.
    pub can_fall: Option<bool>,
    /// The communities whose people enter the Zone there.
    pub sources: Vec<SmolStr>,
    /// The region it belongs to, when it is not its level's.
    pub region: SmolStr,
}

impl TerrainLife {
    #[must_use]
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }

    /// The lines of `[smart_terrain]`, in the game's order.
    #[must_use]
    pub fn lines(&self) -> Vec<(&'static str, String)> {
        let yes_no = |b: Option<bool>| b.map_or("", |b| if b { "yes" } else { "no" }).to_owned();
        let list = |names: &[SmolStr]| names.iter().map(SmolStr::as_str).collect::<Vec<_>>().join(", ");
        [
            ("life_kind", list(&self.kinds)),
            ("life_neutral", yes_no(self.neutral)),
            ("life_can_fall", yes_no(self.can_fall)),
            ("life_source", list(&self.sources)),
            ("life_region", self.region.to_string()),
        ]
        .into_iter()
        .filter(|(_, v)| !v.is_empty())
        .collect()
    }

    /// The custom data with these lines in it, everything else as it was, and the keys that were
    /// written there by hand with another value.
    #[must_use]
    pub fn written_into(&self, custom_data: &str) -> (String, Vec<&'static str>) {
        let mut doc = LtxDoc::parse(custom_data);
        let mut replaced = Vec::new();
        for (key, value) in self.lines() {
            match doc.get(TERRAIN_SECTION, key) {
                Some(old) if old.trim() == value => continue,
                Some(_) => replaced.push(key),
                None => {}
            }
            doc.set(TERRAIN_SECTION, key, &value);
        }
        (doc.to_string(), replaced)
    }
}

/// Whether an entity is a terrain of the game.
#[must_use]
pub fn is_terrain(e: &Entity) -> bool {
    e.class_info().is_some_and(|c| c.clsid.trim() == TERRAIN_CLASS)
}

impl SpawnData {
    /// The entity of a terrain; `None` for any other point.
    #[must_use]
    pub fn terrain(&self) -> Option<&Entity> {
        self.entity.as_ref().and_then(SpawnEntity::entity).filter(|e| is_terrain(e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said() -> TerrainLife {
        TerrainLife {
            kinds: vec!["base".into(), "neutral".into()],
            can_fall: Some(false),
            sources: vec!["stalker".into()],
            ..TerrainLife::default()
        }
    }

    #[test]
    fn it_is_written_into_the_terrains_own_section() {
        let own = "[smart_terrain]\r\ncfg = scripts\\mill.ltx\r\nlife_can_fall = yes\r\n[story_object]\r\nstory_id = mill\r\n";
        let (text, replaced) = said().written_into(own);
        assert_eq!(replaced, ["life_can_fall"]);
        let doc = LtxDoc::parse(&text);
        let of = |key: &str| doc.get(TERRAIN_SECTION, key).map(str::trim);
        assert_eq!(of("cfg"), Some("scripts\\mill.ltx"));
        assert_eq!(of("life_kind"), Some("base, neutral"));
        assert_eq!(of("life_can_fall"), Some("no"));
        assert_eq!(of("life_source"), Some("stalker"));
        assert!(!doc.has_key(TERRAIN_SECTION, "life_neutral"));
        assert_eq!(doc.get("story_object", "story_id"), Some("mill"));
        // the same word again changes nothing
        assert_eq!(said().written_into(&text), (text.clone(), Vec::new()));
    }

    #[test]
    fn a_terrain_without_custom_data_gets_its_section() {
        let (text, replaced) = said().written_into("");
        assert!(replaced.is_empty());
        assert!(text.starts_with("[smart_terrain]"), "{text}");
        assert!(TerrainLife::default().is_empty() && TerrainLife::default().lines().is_empty());
    }
}
