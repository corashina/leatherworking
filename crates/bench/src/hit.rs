//! Hold and release to hit or press on one place: punch, stamp, set hardware, clip a side panel,
//! push out a corner.

use leather_core::{Point, SLIT_SLANT_RAD};
use leather_data::StepKind;

use crate::goal::Goal;

/// The tool goes to the line, but this much of the player's error stays.
const KEPT_ERROR_MM: f32 = 1.0;
/// The pointer must be this near to the exact place of the next hit.
const REACH_MM: f32 = 6.0;
const FULL_FORCE_S: f32 = 0.6;
/// A very short hold still makes a small mark.
const LEAST_FORCE: f32 = 0.2;

/// Where the tool stands for the next hit. `None` when the pointer is too far away, or when it is
/// still at the last hit.
pub fn hit_place(pointer: Point, goal: &Goal) -> Option<Point> {
    let next = goal.next.as_ref()?;
    let distance = pointer.distance(next.at);
    let at_last = goal.last_hit.is_some_and(|last| last.distance(pointer) < distance);
    if distance > REACH_MM || at_last {
        return None;
    }
    let (x, y) = (pointer.x - next.at.x, pointer.y - next.at.y);
    let slant = match goal.kind {
        StepKind::PunchSeam => SLIT_SLANT_RAD,
        StepKind::JoinPanel | StepKind::LastShape => 0.0,
        _ => {
            let part = (KEPT_ERROR_MM / distance.max(1e-6)).min(1.0);
            return Some(next.at.lerp(pointer, part));
        }
    };
    // The chisel or the clip stays near to the line, but it can be too far along the line.
    let (sin, cos) = (next.angle_rad - slant).sin_cos();
    let along = x * cos + y * sin;
    let across = (y * cos - x * sin).clamp(-KEPT_ERROR_MM, KEPT_ERROR_MM);
    Some(Point {
        x: next.at.x + along * cos - across * sin,
        y: next.at.y + along * sin + across * cos,
    })
}

/// A hit and a press get more force while the player holds the button.
pub fn force(held_s: f32) -> f32 {
    (LEAST_FORCE + (1.0 - LEAST_FORCE) * held_s / FULL_FORCE_S).min(1.0)
}
