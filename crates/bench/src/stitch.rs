//! Hold, pull away from the line, and release to make a stitch.

use leather_core::{MAX_TENSION, PieceRecord, Point, angle_along, nearest_on_path};

const CORRECT_PULL_MM: f32 = 15.0;
/// The pointer must be this near to the hole.
const REACH_MM: f32 = 6.0;

/// 1.0 is correct. Less is loose, more is tight.
pub fn stitch_tension(pull_mm: f32) -> f32 {
    (pull_mm.max(0.0) / CORRECT_PULL_MM).min(MAX_TENSION)
}

/// The hole where the next stitch ends. `None` when the pointer is too far away.
pub fn needle_place(pointer: Point, record: &PieceRecord) -> Option<Point> {
    let hole = record.holes.get(record.stitches.len() + 1)?.at;
    (pointer.distance(hole) <= REACH_MM).then_some(hole)
}

/// The direction of the stitch line near `p`, in radians.
pub fn line_angle(p: Point, record: &PieceRecord) -> f32 {
    let line = &record.spec.stitch_line;
    nearest_on_path(p, line).map_or(0.0, |hit| angle_along(line, hit.along_mm))
}

/// One pull of the thread, from press to release.
pub struct Pull {
    hole: Point,
    line_angle: f32,
    start: Point,
    pointer: Point,
}

impl Pull {
    pub fn new(pointer: Point, hole: Point, record: &PieceRecord) -> Self {
        Self { hole, line_angle: line_angle(hole, record), start: pointer, pointer }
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

    /// Only the movement away from the line pulls the thread. Both sides are correct.
    pub fn tension(&self) -> f32 {
        let (sin, cos) = self.line_angle.sin_cos();
        let away = (self.pointer.y - self.start.y) * cos - (self.pointer.x - self.start.x) * sin;
        stitch_tension(away.abs())
    }
}
