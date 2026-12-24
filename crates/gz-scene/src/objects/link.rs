//! A way over a gap of the AI map (`[link:]` of a level's `overlay.things`): where it begins and
//! ends, how a creature passes it and what it is worth to the search of a path. Its keys in the
//! scene's files are `crate::format::fields`; the level build writes it (`gz-export-level`'s
//! `things.rs`).

use crate::math::{Aabb, Vec3, point_box, ray_point};

/// How a creature passes a link, by the game's words (its `XMS_ARCHITECTURE.md` 8.5; it compares
/// them in the case they are written). A creature goes by the kinds its section names in
/// `nav_links` alone.
pub const LINK_KINDS: &[(&str, u32)] =
    &[("jump", 0), ("drop", 1), ("ladder", 2), ("door", 3), ("takeoff", 4), ("climb", 5)];

/// The metres of walking a link may be worth: the game keeps a cost between them.
pub const COST_MIN: f32 = 0.1;
pub const COST_MAX: f32 = 1000.0;
/// How far from the floor an end may be, metres: the game leaves out a link with an end that has no
/// AI node so near under or over it - one to take off by excepted ([`LinkData::flown`]).
pub const FLOOR_REACH: f32 = 1.0;
/// A link longer than this is a mistake rather than a step, a wall or a door, metres.
pub const LONG: f32 = 50.0;
/// The radius of the mark the editor draws at an end, and how high over the end it stands.
pub const END_SIZE: f32 = 0.3;
pub const END_LIFT: f32 = 0.3;
/// How near the line between the ends a ray picks the link, metres.
const LINE_REACH: f32 = 0.15;

/// The near end is where the object stands.
#[derive(Clone, Debug, PartialEq)]
pub struct LinkData {
    /// Where it leads; `None` until its file says so, and the game takes none of such.
    pub to: Option<Vec3>,
    /// One of [`LINK_KINDS`].
    pub kind: u32,
    /// The metres of walking it is worth; 0: its length.
    pub cost: f32,
    /// It is passed back as well.
    pub both: bool,
    /// Which ends are held in the viewport, the near one first: the gizmo moves them alone. Not
    /// saved.
    pub held: [bool; 2],
}

impl Default for LinkData {
    fn default() -> Self {
        Self { to: None, kind: 0, cost: 0.0, both: false, held: [false; 2] }
    }
}

impl LinkData {
    /// The game's word for how it is passed.
    #[must_use]
    pub fn word(&self) -> &'static str {
        LINK_KINDS.iter().find(|(_, n)| *n == self.kind).map_or(LINK_KINDS[0].0, |(w, _)| w)
    }

    /// Whether it is for who flies: its ends may be in the air, and who walks passes it by.
    #[must_use]
    pub fn flown(&self) -> bool {
        self.word() == "takeoff"
    }

    /// The marks of its ends for a link that begins at `from`.
    fn marks(&self, from: Vec3) -> (Vec3, Option<Vec3>) {
        let lift = Vec3::Y * END_LIFT;
        (from + lift, self.to.map(|t| t + lift))
    }

    /// The box round the marks of its ends.
    #[must_use]
    pub fn world_box(&self, from: Vec3) -> Aabb {
        let (a, b) = self.marks(from);
        let mut out = point_box(a, END_SIZE);
        if let Some(b) = b {
            out.merge(&point_box(b, END_SIZE));
        }
        out
    }

    /// Where a ray meets it: the mark of an end or the line between them.
    #[must_use]
    pub fn ray_pick(&self, from: Vec3, start: Vec3, dir: Vec3, range: f32) -> Option<f32> {
        let (a, b) = self.marks(from);
        let line = b.and_then(|b| ray_line(start, dir, a, b, LINE_REACH));
        [ray_point(start, dir, a, END_SIZE), b.and_then(|b| ray_point(start, dir, b, END_SIZE)), line]
            .into_iter()
            .flatten()
            .filter(|t| *t < range)
            .min_by(f32::total_cmp)
    }

    /// The end whose mark a ray meets: 0 the near one, 1 the far one.
    #[must_use]
    pub fn pick_end(&self, from: Vec3, start: Vec3, dir: Vec3, range: f32) -> Option<usize> {
        let (a, b) = self.marks(from);
        [Some(a), b]
            .into_iter()
            .enumerate()
            .filter_map(|(i, p)| ray_point(start, dir, p?, END_SIZE).map(|t| (i, t)))
            .filter(|(_, t)| *t < range)
            .min_by(|x, y| x.1.total_cmp(&y.1))
            .map(|(i, _)| i)
    }
}

/// The distance along a ray (`dir` of length one) to where it passes a segment within `reach`.
fn ray_line(start: Vec3, dir: Vec3, a: Vec3, b: Vec3, reach: f32) -> Option<f32> {
    let along = b - a;
    let from = start - a;
    let (len2, slant, off) = (along.length_squared(), along.dot(dir), dir.dot(from));
    // the place on the segment nearest the ray's line, then the ray's nearest to that place
    let denominator = len2 - slant * slant;
    let s = if denominator > 1e-6 { (along.dot(from) - slant * off) / denominator } else { 0.0 };
    let on = a + along * s.clamp(0.0, 1.0);
    let t = (on - start).dot(dir);
    (t > 0.0 && (start + dir * t).distance(on) <= reach).then_some(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ladder() -> LinkData {
        LinkData { to: Some(Vec3::new(4.0, 3.0, 0.0)), kind: 2, ..LinkData::default() }
    }

    #[test]
    fn a_ray_picks_an_end_or_the_way_between_them() {
        let l = ladder();
        let down = |x: f32, z: f32| (Vec3::new(x, 10.0, z), Vec3::NEG_Y);
        let at = |x: f32, z: f32| {
            let (s, d) = down(x, z);
            (l.ray_pick(Vec3::ZERO, s, d, 100.0), l.pick_end(Vec3::ZERO, s, d, 100.0))
        };
        // over each end its mark, over the middle the line and no end, beside it nothing
        assert!(matches!(at(0.0, 0.0), (Some(_), Some(0))));
        assert!(matches!(at(4.0, 0.0), (Some(_), Some(1))));
        let (line, end) = at(2.0, 0.0);
        assert!(end.is_none() && line.is_some_and(|t| (t - 8.2).abs() < 0.1), "{line:?}");
        assert_eq!(at(2.0, 1.0), (None, None));
        // out of the ray's range, and behind it
        assert_eq!(l.ray_pick(Vec3::ZERO, Vec3::new(2.0, 10.0, 0.0), Vec3::NEG_Y, 5.0), None);
        assert_eq!(l.ray_pick(Vec3::ZERO, Vec3::new(2.0, 10.0, 0.0), Vec3::Y, 100.0), None);
    }

    #[test]
    fn its_box_holds_both_ends_and_one_that_leads_nowhere_is_its_near_end() {
        let b = ladder().world_box(Vec3::ZERO);
        assert!(b.min.x < 0.0 && b.max.x > 4.0 && b.max.y > 3.0);
        let lost = LinkData::default();
        assert!(lost.world_box(Vec3::ZERO).max.x < 1.0);
        assert_eq!(lost.pick_end(Vec3::ZERO, Vec3::new(0.0, 10.0, 0.0), Vec3::NEG_Y, 100.0), Some(0));
    }

    #[test]
    fn the_words_are_the_games() {
        assert_eq!(ladder().word(), "ladder");
        assert!(LinkData { kind: 4, ..ladder() }.flown() && !ladder().flown());
        let words: Vec<&str> = LINK_KINDS.iter().map(|(w, _)| *w).collect();
        assert_eq!(words, ["jump", "drop", "ladder", "door", "takeoff", "climb"]);
    }
}
