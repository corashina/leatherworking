//! Hold and release to hit or press on one place: punch, stamp, set hardware, clip a side panel,
//! push out a corner.

use leather_core::{Point, SLIT_SLANT_RAD};
use leather_data::StepKind;

use crate::goal::Goal;

/// The tool goes to the line, but this much of the player's error stays.
const KEPT_ERROR_MM: f32 = 1.0;
/// The pointer must be this near to the exact place of a hit.
pub const REACH_MM: f32 = 6.0;
pub const FULL_FORCE_S: f32 = 0.6;
/// A very short hold still makes a small mark.
const LEAST_FORCE: f32 = 0.2;

/// Where the tool stands for a hit at one of the open places.
#[derive(Clone, Copy)]
pub struct HitPlace {
    /// For `Gesture::GoTo`.
    pub place: usize,
    pub at: Point,
    pub angle_rad: f32,
}

/// `None` when the pointer is too far away, or when it is at a place that already has a hit.
pub fn hit_place(pointer: Point, goal: &Goal) -> Option<HitPlace> {
    let (open, _, distance) = goal.nearest_open(pointer)?;
    let on_done = goal.done.iter().any(|done| done.distance(pointer) < distance);
    if distance > REACH_MM || on_done {
        return None;
    }
    let (place, target) = (open.place, &open.target);
    let (x, y) = (pointer.x - target.at.x, pointer.y - target.at.y);
    let slant = match goal.kind {
        StepKind::PunchSeam => SLIT_SLANT_RAD,
        StepKind::JoinPanel | StepKind::LastShape => 0.0,
        _ => {
            let part = (KEPT_ERROR_MM / distance.max(1e-6)).min(1.0);
            let at = target.at.lerp(pointer, part);
            return Some(HitPlace { place, at, angle_rad: target.angle_rad });
        }
    };
    // The chisel or the clip stays near to the line, but it can be too far along the line.
    let (sin, cos) = (target.angle_rad - slant).sin_cos();
    let along = x * cos + y * sin;
    let across = (y * cos - x * sin).clamp(-KEPT_ERROR_MM, KEPT_ERROR_MM);
    let at = Point {
        x: target.at.x + along * cos - across * sin,
        y: target.at.y + along * sin + across * cos,
    };
    Some(HitPlace { place, at, angle_rad: target.angle_rad })
}

/// A hit and a press get more force while the player holds the button.
pub fn force(held_s: f32) -> f32 {
    (LEAST_FORCE + (1.0 - LEAST_FORCE) * held_s / FULL_FORCE_S).min(1.0)
}
