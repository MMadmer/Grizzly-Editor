//! The points an object is made of, which a click in the viewport picks one by one and a drag moves
//! by themselves: a way path's, and the two ends of an AI link.

use super::ObjData;
use crate::apply::SelectMode;
use crate::math::Vec3;
use crate::model::Object;

/// Its points in order, each with whether it is selected; none for an object of another kind.
#[must_use]
pub fn of(o: &Object) -> Vec<(Vec3, bool)> {
    match &o.data {
        ObjData::Way(w) => w.points.iter().map(|p| (p.position, p.selected)).collect(),
        ObjData::Link(l) => {
            std::iter::once((o.xform.position, l.held[0])).chain(l.to.map(|t| (t, l.held[1]))).collect()
        }
        _ => Vec::new(),
    }
}

/// The selected ones, with their indices.
#[must_use]
pub fn selected(o: &Object) -> Vec<(usize, Vec3)> {
    of(o).into_iter().enumerate().filter(|(_, (_, on))| *on).map(|(i, (p, _))| (i, p)).collect()
}

/// Puts a point at a place; `false` when there is no such point.
pub fn put(o: &mut Object, index: usize, at: Vec3) -> bool {
    match &mut o.data {
        ObjData::Way(w) => match w.points.get_mut(index) {
            Some(p) => p.position = at,
            None => return false,
        },
        ObjData::Link(l) => match index {
            0 => o.xform.position = at,
            1 if l.to.is_some() => l.to = Some(at),
            _ => return false,
        },
        _ => return false,
    }
    true
}

/// Changes which points are selected; answers how many of `points` there are.
pub fn select(o: &mut Object, points: &[usize], mode: SelectMode) -> usize {
    let mut flags: Vec<&mut bool> = match &mut o.data {
        ObjData::Way(w) => w.points.iter_mut().map(|p| &mut p.selected).collect(),
        ObjData::Link(l) => l.held.iter_mut().collect(),
        _ => Vec::new(),
    };
    if mode == SelectMode::Set {
        for f in &mut flags {
            **f = false;
        }
    }
    let mut n = 0;
    for i in points {
        let Some(f) = flags.get_mut(*i) else { continue };
        n += 1;
        **f = match mode {
            SelectMode::Set | SelectMode::Add => true,
            SelectMode::Remove => false,
            SelectMode::Toggle => !**f,
        };
    }
    n
}

/// The point whose mark a ray meets within `range`.
#[must_use]
pub fn pick(o: &Object, start: Vec3, dir: Vec3, range: f32) -> Option<usize> {
    match &o.data {
        ObjData::Way(w) => crate::objtools::way::pick_point(w, start, dir, range).map(|(i, _)| i),
        ObjData::Link(l) => l.pick_end(o.xform.position, start, dir, range),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::class::ObjClass;
    use crate::objects::{LinkData, WayData};

    #[test]
    fn the_points_of_a_way_and_the_ends_of_a_link_are_picked_and_moved_alike() {
        let way = WayData::build(&[Vec3::ZERO, Vec3::X * 5.0], false);
        let link = LinkData { to: Some(Vec3::X * 5.0), ..LinkData::default() };
        for mut o in [
            Object::new(ObjClass::Way, "path", ObjData::Way(way)),
            Object::new(ObjClass::Link, "gap", ObjData::Link(link)),
        ] {
            assert_eq!(pick(&o, Vec3::new(5.0, 10.0, 0.0), Vec3::NEG_Y, 100.0), Some(1), "{}", o.name);
            assert_eq!(select(&mut o, &[1, 7], SelectMode::Set), 1);
            assert_eq!(selected(&o), [(1, Vec3::X * 5.0)]);
            assert!(put(&mut o, 1, Vec3::X * 6.0) && !put(&mut o, 2, Vec3::ZERO));
            assert_eq!(of(&o), [(Vec3::ZERO, false), (Vec3::X * 6.0, true)]);
            select(&mut o, &[1], SelectMode::Toggle);
            assert!(selected(&o).is_empty());
        }
        // a link that leads nowhere has its near end alone
        let mut lost = Object::new(ObjClass::Link, "lost", ObjData::Link(LinkData::default()));
        assert_eq!(of(&lost).len(), 1);
        assert!(!put(&mut lost, 1, Vec3::X));
    }
}
