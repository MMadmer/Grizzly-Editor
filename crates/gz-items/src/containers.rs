//! An item that holds items, as its section says it (the game's `CONTAINERS.md`): `holds` and
//! `holds_not` are words - `all`, a kind of items, a section, or a word items give themselves with
//! `stored_as` - and the rest of the keys are its limits. The game leaves out a word it does not know
//! and a limit that is none, and says so in its log alone. It is a warning where it is written: in an
//! item asset by the item's check (`I435`, `I412`, `I417`), in a config or a patch by the check of its
//! text (`N006`).

use gz_base::Problem;
use gz_ltx::Ltx;

use crate::catalog::{KeyType, check_value};
use crate::names::{GameNames, at, container_lines};
use crate::parts::members;

/// A container's key in a config or a patch that says nothing the game takes.
pub const NOT_TAKEN: &str = "N006";

pub const HOLDS: &str = "holds";
pub const HOLDS_NOT: &str = "holds_not";
/// The words an item gives itself, for the containers.
pub const STORED_AS: &str = "stored_as";
/// Every item but a container.
pub const ALL: &str = "all";

/// The kinds of items a container may name, each with what a form calls it. The game compares
/// them letter for letter.
pub const KINDS: [(&str, &str); 14] = [
    ("artefact", "Artefacts"),
    ("weapon", "Firearms"),
    ("knife", "Knives"),
    ("ammo", "Ammunition"),
    ("grenade", "Grenades"),
    ("addon", "Weapon Addons"),
    ("outfit", "Outfits"),
    ("helmet", "Helmets"),
    ("backpack", "Backpacks"),
    ("food", "Food and Drinks"),
    ("medicine", "Medicine"),
    ("detector", "Detectors"),
    ("container", "Containers"),
    ("misc", "Other Items"),
];

/// Whether the members of a key are words of containers.
#[must_use]
pub fn takes_words(key: &str) -> bool {
    matches!(key, HOLDS | HOLDS_NOT)
}

/// Whether the key is one only a container has.
#[must_use]
pub fn is_containers(key: &str) -> bool {
    key == HOLDS || key.starts_with("holds_")
}

/// Whether a word means something to the game: `all`, a kind, a section of its configs, a word some
/// item gives itself.
#[must_use]
pub fn word_known(ltx: &Ltx, word: &str) -> bool {
    word == ALL
        || KINDS.iter().any(|(kind, _)| *kind == word)
        // the names of sections are lower case in the game, and a word is compared as written
        || (!word.bytes().any(|b| b.is_ascii_uppercase()) && ltx.section(word).is_some())
        || stored_as(ltx).any(|w| w == word)
}

/// Every word the items of a config tree give themselves, as often as they do.
pub fn stored_as(ltx: &Ltx) -> impl Iterator<Item = &str> {
    ltx.sections()
        .iter()
        .filter_map(|s| s.get(STORED_AS)?.value.as_deref())
        .flat_map(|list| members(list).map(|(_, word)| word))
}

/// What is wrong with the value of a container's key.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    /// A word of `holds` or `holds_not` that means nothing.
    Word(String),
    /// A limit that is none.
    Value(String),
    /// The section of the look of a filled container, which is not there.
    Section(String),
}

impl Fault {
    #[must_use]
    pub fn message(&self) -> &str {
        match self {
            Self::Word(say) | Self::Value(say) | Self::Section(say) => say,
        }
    }
}

/// What the game does not take of `key = value` in the section `own`, each with its byte offset and
/// length in the value. `word` and `section` answer whether such a word and such a section is there.
#[must_use]
pub fn faults(
    own: &str,
    key: &str,
    value: &str,
    word: &dyn Fn(&str) -> bool,
    section: &dyn Fn(&str) -> bool,
) -> Vec<(usize, usize, Fault)> {
    let start = value.len() - value.trim_start().len();
    let said = value.trim();
    let whole = |fault: Fault| vec![(start, said.len(), fault)];
    let limit = |why: &str| whole(Fault::Value(format!("'{key}' is \"{said}\": it takes {why}")));
    let above_zero = |n: &str| n.trim().parse::<i32>().is_ok_and(|n| n > 0);
    match key {
        HOLDS | HOLDS_NOT => members(value)
            .filter_map(|(offset, name)| {
                let say = if name == own {
                    format!("'{key}' names the container itself, which never lies in itself")
                } else if word(name) {
                    return None;
                } else {
                    format!(
                        "'{key}' names '{name}': that is no kind of items, no item and no word an item gives itself with '{STORED_AS}'"
                    )
                };
                Some((offset, name.len(), Fault::Word(say)))
            })
            .collect(),
        "holds_count" if !above_zero(said) => limit("a whole number of items, from 1"),
        "holds_weight" if !said.parse::<f32>().is_ok_and(|kg| kg.is_finite() && kg > 0.0) => {
            limit("a weight in kilograms above 0, or is left out where there is no limit")
        }
        "holds_size" if said.split(',').count() != 2 || !said.split(',').all(above_zero) => {
            limit("the cells of the largest item, its width and its height: 2, 3")
        }
        "holds_worn" if check_value(&KeyType::Bool, said, &[]).is_err() => limit("true or false"),
        "holds_look" if !section(said) => whole(Fault::Section(format!(
            "'{key}' names the section '{said}', which neither the game nor the project has"
        ))),
        _ => Vec::new(),
    }
}

/// `N006` of a config of the module at `virt`, or of a patch: what the keys of its containers say
/// that the game does not take.
#[must_use]
pub fn not_taken(virt: &str, text: &str, is_patch: bool, game: &dyn GameNames) -> Vec<Problem> {
    let mut out = Vec::new();
    let mut own = String::new();
    for (start, line) in container_lines(virt, text, is_patch, game) {
        let said = line.split(';').next().unwrap_or(line);
        if let Some(name) = said.trim_start().strip_prefix('[').and_then(|s| s.split(']').next()) {
            own = name.trim().to_ascii_lowercase();
            continue;
        }
        let Some((key, value)) = said.split_once('=') else { continue };
        let value_at = start + key.len() + 1;
        // a patch adds members with `+`; what it takes out with `-` names nothing new
        let key = key.trim();
        let key = if is_patch { key.trim_start_matches('+').trim_start() } else { key };
        let found = faults(&own, key, value, &|w| game.container_word(w), &|s| game.composed_section(s));
        out.extend(found.into_iter().map(|(offset, len, fault)| {
            at(Problem::warning(NOT_TAKEN, fault.message()), text, value_at + offset, len)
        }));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Game;

    impl GameNames for Game {
        fn section(&self, _: &str) -> bool {
            false
        }
        fn in_tree(&self, _: &str) -> bool {
            false
        }
        fn string(&self, _: &str) -> bool {
            false
        }
        fn file(&self, _: &str) -> bool {
            false
        }
        fn module_section(&self, _: &str) -> bool {
            false
        }
        fn other_module(&self, _: &str) -> bool {
            false
        }
        fn composed_section(&self, name: &str) -> bool {
            name == "od_case_full"
        }
        fn part(&self, _: &str) -> bool {
            false
        }
        fn container_word(&self, word: &str) -> bool {
            ["all", "artefact", "sample", "od_case_full"].contains(&word)
        }
    }

    fn said(virt: &str, text: &str, is_patch: bool) -> Vec<(u32, u32, String)> {
        not_taken(virt, text, is_patch, &Game)
            .into_iter()
            .map(|p| (p.line.unwrap_or(0), p.column.unwrap_or(0), p.message))
            .collect()
    }

    #[test]
    fn a_container_is_checked_at_its_words_and_limits() {
        let good = "[od_case]:identity_immunities\nholds = artefact, sample ; not a glow\nholds_not = od_case_full\nholds_count = 3\nholds_weight = 2.5\nholds_size = 2, 3\nholds_worn = on\nholds_look = od_case_full\nstored_as = anything\n";
        assert!(said("configs\\xms\\od_case.ltx", good, false).is_empty());
        let bad = "[od_case]\nholds = artefact, Artefact, od_case\nholds_count = 0\nholds_weight = heavy\nholds_size = 2\nholds_worn = maybe\nholds_look = od_none\n";
        let found = said("configs\\xms\\od_case.ltx", bad, false);
        let places: Vec<(u32, u32)> = found.iter().map(|(l, c, _)| (*l, *c)).collect();
        assert_eq!(places, [(2, 19), (2, 29), (3, 15), (4, 16), (5, 14), (6, 14), (7, 14)], "{found:?}");
        assert!(found[0].2.contains("no kind of items") && found[1].2.contains("never lies in itself"));
        assert!(found[2].2.starts_with("'holds_count' is \"0\": it takes a whole number"), "{found:?}");
    }

    #[test]
    fn the_games_file_of_containers_is_read_in_place_and_in_a_patch() {
        let text = "[bottle]\nholds = glow\n";
        assert_eq!(said("configs\\dead_air_x64_af_container.ltx", text, false).len(), 1);
        // another config the scripts read by its path
        assert!(said("configs\\plugins\\bottles.ltx", text, false).is_empty());
        let patch = "[a]\n+holds = glow\n-holds = hum\n#file dead_air_x64_af_container.ltx\n[b]\nholds = glow\n#file plugins\\b.ltx\n[c]\nholds = glow\n";
        let lines: Vec<u32> = said("patch", patch, true).iter().map(|(l, _, _)| *l).collect();
        assert_eq!(lines, [2, 6]);
    }
}
