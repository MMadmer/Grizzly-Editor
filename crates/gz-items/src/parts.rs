//! What an object does by itself beside what its class does, as its section says it (the game's
//! MODDING.md, "Parts of an object" and "Seats"): `object_parts` names parts of the game, `seats` a
//! section for every seat. A name that is not there costs the object that part or that seat, and
//! the game says so in its log alone. It is a warning where it is written: in an item asset by the
//! item's check (`I412`, `I417`), in a config or a patch by the check of its text (`N005`).

use gz_base::Problem;

use crate::catalog::{self, Catalog};
use crate::names::{GameNames, at, system_lines};

/// A part or a seat's section, named in a config or a patch, that is not there.
pub const NOT_THERE: &str = "N005";

const PARTS_KEY: &str = "object_parts";
const SEATS_KEY: &str = "seats";
/// The parts of the game; the linked game's item catalog adds the ones it grew since.
const PARTS: [&str; 6] = ["rolling", "levitation", "discharge", "leaping", "fragile", "seats"];

/// Whether the game has a part of that name, letter for letter as the game compares it.
#[must_use]
pub fn part_known(catalog: &Catalog, name: &str) -> bool {
    PARTS.contains(&name)
        || catalog.key(catalog::ITEM, None, PARTS_KEY).is_some_and(|k| k.values.iter().any(|v| v == name))
}

/// What a name of a list is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Named {
    Part,
    SeatSection,
}

impl Named {
    /// What the members of `key` name, for the two keys.
    #[must_use]
    pub fn of_key(key: &str) -> Option<Self> {
        match key {
            PARTS_KEY => Some(Self::Part),
            SEATS_KEY => Some(Self::SeatSection),
            _ => None,
        }
    }

    /// The sentence about a member of `key` that is not there.
    #[must_use]
    pub fn missing(self, key: &str, name: &str) -> String {
        match self {
            Self::Part => format!("'{key}' names the part '{name}', which the game does not have"),
            Self::SeatSection => {
                format!("'{key}' names the section '{name}', which neither the game nor the project has")
            }
        }
    }
}

/// The members of a list as a config line holds it, each with its byte offset.
pub fn members(list: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut next = 0;
    list.split(',').filter_map(move |word| {
        let start = next + word.len() - word.trim_start().len();
        next += word.len() + 1;
        let word = word.trim();
        (!word.is_empty()).then_some((start, word))
    })
}

/// `N005` of a config of the module at `virt`, or of a patch: the members of `object_parts` and
/// `seats` that are not there, in the lines that go into the system config.
#[must_use]
pub fn missing_parts(virt: &str, text: &str, is_patch: bool, game: &dyn GameNames) -> Vec<Problem> {
    let mut out = Vec::new();
    for (start, line) in system_lines(virt, text, is_patch, game) {
        let said = line.split(';').next().unwrap_or(line);
        let Some((key, value)) = said.split_once('=') else { continue };
        let value_at = start + key.len() + 1;
        // a patch adds members with `+`; what it takes out with `-` names nothing new
        let key = key.trim();
        let key = if is_patch { key.trim_start_matches('+').trim_start() } else { key };
        let Some(what) = Named::of_key(key) else { continue };
        for (offset, name) in members(value) {
            let there = match what {
                Named::Part => game.part(name),
                Named::SeatSection => game.composed_section(name),
            };
            if !there {
                let p = Problem::warning(NOT_THERE, what.missing(key, name));
                out.push(at(p, text, value_at + offset, name.len()));
            }
        }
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
        fn in_tree(&self, file: &str) -> bool {
            file == "vehicles\\cars.ltx"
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
            name.eq_ignore_ascii_case("od_truck_driver")
        }
        fn part(&self, name: &str) -> bool {
            part_known(&Catalog::parse(""), name)
        }
        fn container_word(&self, _: &str) -> bool {
            true
        }
    }

    fn said(virt: &str, text: &str, is_patch: bool) -> Vec<(u32, u32, String)> {
        missing_parts(virt, text, is_patch, &Game)
            .into_iter()
            .map(|p| (p.line.unwrap_or(0), p.column.unwrap_or(0), p.message))
            .collect()
    }

    #[test]
    fn a_part_and_a_seat_that_are_not_there_are_said_at_their_names() {
        let text = "[od_truck]:vehicle\nobject_parts = seats, Rolling, glow ; not hum\nseats = od_truck_driver, od_truck_mate\n; object_parts = hum\nseat_role = driver\n";
        let found = said("configs\\xms\\od_truck.ltx", text, false);
        assert_eq!(
            found,
            [
                (2, 23, "'object_parts' names the part 'Rolling', which the game does not have".to_owned()),
                (2, 32, "'object_parts' names the part 'glow', which the game does not have".to_owned()),
                (
                    3,
                    26,
                    "'seats' names the section 'od_truck_mate', which neither the game nor the project has"
                        .to_owned()
                ),
            ]
        );
        assert_eq!(said("configs\\vehicles\\cars.ltx", text, false).len(), 3);
        // a config the scripts read by its path means by its keys what its script means
        assert!(said("configs\\scripts\\od\\truck.ltx", text, false).is_empty());
    }

    #[test]
    fn a_patch_is_read_with_its_directives() {
        let text = "[vehicle]\n+object_parts = glow\n-object_parts = hum\n!seats\n#file scripts\\od.ltx\n[a]\nseats = none\n#file\n[b]\nseats = none\n";
        let lines: Vec<u32> = said("patch", text, true).iter().map(|(l, _, _)| *l).collect();
        assert_eq!(lines, [2, 10]);
    }

    #[test]
    fn a_part_the_games_catalog_grew_is_known() {
        let grown = Catalog::parse(
            "[item.object_parts]\nfamilies = *\ntype = list\ngroup = parts\ntitle = Parts\nvalues = rolling, burning\n",
        );
        assert!(part_known(&grown, "burning") && part_known(&grown, "seats"));
        assert!(!part_known(&grown, "glow"));
    }
}
