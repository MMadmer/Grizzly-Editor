//! An edit of the text as the library's operation: the game's own rule for the same words
//! (its reader of edits), so a line means one ground in the editor and in the game.

use glam::{Vec2, Vec3};
use gz_win::{VOXEL_NO_MATERIAL, VoxelGrid, VoxelOp, VoxelOpKind, VoxelShape};

use crate::model::{Edit, Op, Place, Spec};
use crate::picture::Heights;

/// The operation of an edit on a terrain standing round `middle`; `picture` is what its file
/// holds, for an edit that reads one.
pub fn op_of(spec: &Spec, middle: Vec3, e: &Edit, picture: Option<&Heights>) -> Result<VoxelOp, String> {
    spec.check_edit(e)?;
    let desc = spec.desc(middle);
    let body = e.op.is_body();
    let (mut value, mut strength, mut wave, mut seed) = (0.0, 1.0, 8.0, 0);
    let kind = match &e.op {
        Op::Raise { amount } => {
            value = *amount;
            VoxelOpKind::Raise
        }
        Op::Flatten { height, strength: s } => {
            (value, strength) = (*height, *s);
            VoxelOpKind::Level
        }
        Op::Smooth { strength: s } => {
            strength = *s;
            VoxelOpKind::Smooth
        }
        Op::Noise { amount, scale, seed: s } => {
            (value, wave, seed) = (*amount, *scale, *s);
            VoxelOpKind::Noise
        }
        Op::Ramp { strength: s } => {
            strength = *s;
            VoxelOpKind::Ramp
        }
        Op::Paint { strength: s, seed: n, .. } => {
            (strength, seed) = (*s, *n);
            VoxelOpKind::Paint
        }
        Op::Heightmap { strength: s, .. } => {
            strength = *s;
            VoxelOpKind::Imprint
        }
        Op::Dig => VoxelOpKind::Dig,
        Op::Fill => VoxelOpKind::Fill,
        Op::Coat => VoxelOpKind::Coat,
        Op::Soften { strength: s } => {
            strength = *s;
            VoxelOpKind::Soften
        }
        // `check_edit` refused it
        Op::Unread { why, .. } => return Err(why.clone()),
    };
    // the fall-off lies outside of what an edit of the ground does whole; the library counts it
    // into the size
    let edge = match (&e.place, picture) {
        // a picture over all of the terrain ends where the terrain does
        (Place::Everywhere, Some(_)) => desc.voxel,
        (Place::Everywhere, None) => e.falloff.max(desc.voxel),
        _ => e.falloff,
    };
    let grow = if body { 0.0 } else { edge };
    let flat = |p: Vec3| if e.op.has_heights() { p } else { Vec3::new(p.x, desc.origin[1], p.z) };
    let mut heading = 0.0f32;
    let (shape, at, size) = match &e.place {
        Place::Everywhere => {
            let half = Vec2::new(desc.size[0] as f32, desc.size[1] as f32) * desc.voxel * 0.5;
            (
                VoxelShape::Rect,
                Vec3::new(desc.origin[0] + half.x, 0.0, desc.origin[2] + half.y),
                // past the border: an edit works in full on the outermost columns too
                Vec3::new(half.x + edge, 0.0, half.y + edge),
            )
        }
        Place::Round { at, radius } => (VoxelShape::Round, flat(*at), Vec3::X * (radius + grow)),
        Place::Rect { at, size, heading: h } => {
            heading = h.to_radians();
            let half = *size * 0.5;
            (VoxelShape::Rect, flat(*at), half + Vec3::new(grow, 0.0, grow))
        }
        Place::Path { points, radius } => (
            VoxelShape::Path(points.iter().map(|p| flat(*p).to_array()).collect()),
            flat(points[0]),
            Vec3::X * (radius + grow),
        ),
    };
    // a picture lies within the fall-off, over the place the text says
    let over = size - Vec3::new(edge, 0.0, edge);
    let grid = match (&e.op, picture) {
        (Op::Heightmap { range, .. }, Some(p)) => Some(p.grid(*range, desc.voxel, over)?),
        (Op::Paint { file: Some(_), .. }, Some(p)) => Some(p.shares(desc.voxel, over)),
        (op, None) if op.picture().is_some() => {
            return Err(format!("({}) its picture was not read", op.name()));
        }
        _ => None,
    };
    Ok(VoxelOp {
        kind,
        shape,
        at: at.to_array(),
        size: size.to_array(),
        heading,
        edge,
        value,
        strength,
        wave,
        seed,
        material: e.material.as_deref().and_then(|m| spec.material(m)).unwrap_or(VOXEL_NO_MATERIAL),
        grid: grid.map(|(size, data)| VoxelGrid { size, data }),
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::model::{Material, Picture};

    fn spec() -> Spec {
        Spec {
            size: Vec2::splat(64.0),
            materials: vec![Material { name: "soil".into(), ..Material::default() }],
            ..Spec::default()
        }
    }

    #[test]
    fn the_falloff_lies_outside_of_the_place_on_the_ground_alone() {
        let s = spec();
        let mut e =
            Edit::new(Op::Raise { amount: 2.0 }, Place::Round { at: Vec3::new(1.0, 99.0, 2.0), radius: 5.0 });
        e.falloff = 3.0;
        let o = op_of(&s, Vec3::ZERO, &e, None).unwrap();
        assert_eq!((o.size[0], o.edge, o.at), (8.0, 3.0, [1.0, -32.0, 2.0]));
        assert_eq!(o.material, VOXEL_NO_MATERIAL);
        e.op = Op::Fill;
        e.material = Some("soil".into());
        let o = op_of(&s, Vec3::ZERO, &e, None).unwrap();
        assert_eq!((o.size[0], o.edge, o.at, o.material), (5.0, 3.0, [1.0, 99.0, 2.0], 0));
        let e =
            Edit::new(Op::Dig, Place::Rect { at: Vec3::ZERO, size: Vec3::new(2.0, 4.0, 6.0), heading: 90.0 });
        let o = op_of(&s, Vec3::ZERO, &e, None).unwrap();
        assert_eq!((o.size, o.shape), ([1.0, 2.0, 3.0], VoxelShape::Rect));
        assert!((o.heading - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
    }

    #[test]
    fn a_picture_lies_over_the_terrain() {
        let s = spec();
        let e = Edit::new(
            Op::Heightmap {
                file: Picture { file: "a.png".into(), pixels: None },
                range: Some([10.0, 20.0]),
                strength: 1.0,
            },
            Place::Everywhere,
        );
        let p = Heights { size: [2, 2], values: vec![0.0, 0.5, 1.0, 0.25].into(), metres: false };
        let o = op_of(&s, Vec3::ZERO, &e, Some(&p)).unwrap();
        // a voxel more to each side: the outermost columns take all of it
        assert_eq!((o.size, o.edge), ([32.5, 0.0, 32.5], 0.5));
        // the picture's first row is the north, which is the last row along z
        assert_eq!(&*o.grid.unwrap().data, [20.0, 12.5, 10.0, 15.0]);
        assert!(op_of(&s, Vec3::ZERO, &e, None).is_err());
    }
}
