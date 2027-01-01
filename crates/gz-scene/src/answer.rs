//! Numbers, points and boxes as the answers of the scene's commands write them.

use serde_json::{Value, json};

use crate::math::{Aabb, Vec3};

/// A length or a factor as answers write it.
#[must_use]
pub fn r4(v: f32) -> f64 {
    (f64::from(v) * 10_000.0).round() / 10_000.0
}

/// A point or a size as answers write it.
#[must_use]
pub fn v3(v: Vec3) -> Value {
    json!([r4(v.x), r4(v.y), r4(v.z)])
}

/// A box as answers write it: `{min, max}`.
#[must_use]
pub fn bounds_json(b: &Aabb) -> Value {
    json!({ "min": v3(b.min), "max": v3(b.max) })
}

/// A box's size as answers write it.
#[must_use]
pub fn size_json(b: &Aabb) -> Value {
    v3(b.max - b.min)
}
