//! Hold the left button and move along a line: mark, cut, skive, bevel.

use craft::{Change, Gesture};
use leather_core::{
    CUT_REACH_MM, MAX_CUT_ERROR_MM, Point, angle_along, clamp_to_path, distance_to_path,
    nearest_on_path,
};

use crate::goal::Goal;
use crate::tool::Desk;

/// A fast movement is divided into parts of this length, so it cannot miss the start of a line.
const PART_MM: f32 = 2.0;
/// A smaller movement sends nothing.
const LEAST_MM: f32 = 0.5;

/// One movement of the tool, from press to release.
#[derive(Default)]
pub struct Stroke {
    /// The last place that was sent. `None` when the pointer was too far away.
    last: Option<Point>,
    /// False until the tool comes to the place where the line continues.
    pub in_leather: bool,
}

impl Stroke {
    pub fn move_to(&mut self, pointer: Option<Point>, desk: &mut Desk) {
        let near = |p: &Point| {
            let paths = desk.goal.iter().flat_map(|g| g.paths());
            paths.into_iter().any(|path| distance_to_path(*p, &path.path) <= CUT_REACH_MM)
        };
        let Some(p) = pointer.filter(near) else {
            self.last = None;
            return;
        };
        let start = self.last.unwrap_or(p);
        let distance = start.distance(p);
        if self.last.is_some() && distance < LEAST_MM {
            return;
        }
        let count = (distance / PART_MM).ceil().max(1.0) as usize;
        for i in 1..=count {
            let at = start.lerp(p, i as f32 / count as f32);
            self.in_leather |= desk.send(Gesture::Follow { at }) == Some(Change::Marked);
        }
        self.last = Some(p);
    }
}

/// The place and the angle of the tool. In the leather, it has the same limit as the line.
pub fn blade(p: Point, in_leather: bool, goal: &Goal) -> (Point, f32) {
    let nearest = goal
        .paths()
        .filter_map(|path| Some((nearest_on_path(p, &path.path)?, &path.path)))
        .min_by(|a, b| a.0.distance_mm.total_cmp(&b.0.distance_mm));
    let Some((hit, path)) = nearest else { return (p, 0.0) };
    let at = if in_leather { clamp_to_path(p, path, MAX_CUT_ERROR_MM) } else { p };
    (at, angle_along(path, hit.along_mm))
}
