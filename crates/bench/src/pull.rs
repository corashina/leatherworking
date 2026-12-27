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

/// The hole for the needle. A stitch can start at each open hole.
#[derive(Clone, Copy)]
pub struct NeedlePlace {
    /// For `Gesture::GoTo`.
    pub place: usize,
    pub hole: Point,
    /// The direction of the stitch, in radians.
    pub line_angle: f32,
}

/// `None` when the pointer is too far from all open holes.
pub fn needle_place(pointer: Point, goal: &Goal) -> Option<NeedlePlace> {
    let (open, hole, distance) = goal.nearest_open(pointer)?;
    let place = NeedlePlace { place: open.place, hole, line_angle: open.target.angle_rad };
    (distance <= REACH_MM).then_some(place)
}

/// One pull of the thread, from press to release.
pub struct Pull {
    pub needle: NeedlePlace,
    start: Point,
    pointer: Point,
    /// Only a pull to the left of the line counts. See `Target::Pulls`.
    one_side: bool,
}

impl Pull {
    /// `None` when the pointer is too far from all open holes.
    pub fn new(pointer: Point, goal: &Goal) -> Option<Self> {
        let needle = needle_place(pointer, goal)?;
        let one_side = matches!(goal.target, Target::Pulls { .. });
        Some(Self { needle, start: pointer, pointer, one_side })
    }

    pub fn move_to(&mut self, pointer: Point) {
        self.pointer = pointer;
    }

    /// True when the thread is long enough. The rest of the movement does not make it tight.
    pub fn stop_at_correct(&mut self) -> bool {
        let times = self.pull_mm() / CORRECT_PULL_MM;
        if times < 1.0 {
            return false;
        }
        let correct = |from: f32, to: f32| from + (to - from) / times;
        self.pointer = Point {
            x: correct(self.start.x, self.pointer.x),
            y: correct(self.start.y, self.pointer.y),
        };
        true
    }

    /// The needle moves the same distance as the pointer.
    pub fn at(&self) -> Point {
        Point {
            x: self.needle.hole.x + self.pointer.x - self.start.x,
            y: self.needle.hole.y + self.pointer.y - self.start.y,
        }
    }

    pub fn tension(&self) -> f32 {
        stitch_tension(self.pull_mm())
    }

    /// Only the movement away from the line pulls the thread. For a stitch, both sides are correct.
    fn pull_mm(&self) -> f32 {
        let (sin, cos) = self.needle.line_angle.sin_cos();
        let away = (self.pointer.y - self.start.y) * cos - (self.pointer.x - self.start.x) * sin;
        if self.one_side { away } else { away.abs() }
    }
}
