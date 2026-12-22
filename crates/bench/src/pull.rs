//! Hold, pull away from the line, and release: a stitch, a crossing of a braid, or a pull over a
//! boot last.

use craft::Target;
use leather_core::{MAX_TENSION, Point};

use crate::goal::Goal;

const CORRECT_PULL_MM: f32 = 15.0;
/// The pointer must be this near to the hole.
const REACH_MM: f32 = 6.0;

/// 1.0 is correct. Less is loose, more is tight.
pub fn stitch_tension(pull_mm: f32) -> f32 {
    (pull_mm.max(0.0) / CORRECT_PULL_MM).min(MAX_TENSION)
}

/// The hole where the next stitch ends. `None` when the pointer is too far away.
pub fn needle_place(pointer: Point, goal: &Goal) -> Option<Point> {
    let hole = goal.next.as_ref()?.at;
    (pointer.distance(hole) <= REACH_MM).then_some(hole)
}

/// One pull of the thread, from press to release.
pub struct Pull {
    hole: Point,
    /// The direction of the stitch, in radians.
    pub line_angle: f32,
    start: Point,
    pointer: Point,
    /// Only a pull to the left of the line counts. See `Target::Pulls`.
    one_side: bool,
}

impl Pull {
    /// `None` when the pointer is too far from the hole.
    pub fn new(pointer: Point, goal: &Goal) -> Option<Self> {
        let hole = needle_place(pointer, goal)?;
        let line_angle = goal.next.as_ref()?.angle_rad;
        let one_side = matches!(goal.target, Target::Pulls { .. });
        Some(Self { hole, line_angle, start: pointer, pointer, one_side })
    }

    pub fn move_to(&mut self, pointer: Point) {
        self.pointer = pointer;
    }

    /// The needle moves the same distance as the pointer.
    pub fn needle(&self) -> Point {
        Point {
            x: self.hole.x + self.pointer.x - self.start.x,
            y: self.hole.y + self.pointer.y - self.start.y,
        }
    }

    /// Only the movement away from the line pulls the thread. For a stitch, both sides are correct.
    pub fn tension(&self) -> f32 {
        let (sin, cos) = self.line_angle.sin_cos();
        let away = (self.pointer.y - self.start.y) * cos - (self.pointer.x - self.start.x) * sin;
        stitch_tension(if self.one_side { away } else { away.abs() })
    }
}
