//! Hold the left button and move along a line: mark, cut, skive, bevel. The player can start at any
//! place on the line and go in the two directions.

use craft::{Gesture, LINE_REACH_MM};
use leather_core::{Point, angle_along, distance_to_path, nearest_on_path};

use crate::goal::Goal;
use crate::tool::Desk;

/// A fast movement is divided into parts of this length, so it cannot miss a line.
const PART_MM: f32 = 2.0;
/// A smaller movement sends nothing.
const LEAST_MM: f32 = 0.5;

/// One movement of the tool, from press to release.
#[derive(Default)]
pub struct Stroke {
    /// The last place that was sent. `None` when the pointer was too far away.
    last: Option<Point>,
}

impl Stroke {
    pub fn move_to(&mut self, pointer: Option<Point>, desk: &mut Desk) {
        let near = |p: &Point| desk.goal.iter().any(|goal| is_near(*p, goal));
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
            desk.send(Gesture::Follow { at: start.lerp(p, i as f32 / count as f32) });
        }
        self.last = Some(p);
    }
}

/// True when the tool can work on a line here.
pub fn is_near(p: Point, goal: &Goal) -> bool {
    goal.paths().any(|path| distance_to_path(p, &path.path) <= LINE_REACH_MM)
}

/// The nearest place on a line, and the direction of the line there.
pub fn on_line(p: Point, goal: &Goal) -> Option<(Point, f32)> {
    let nearest = goal
        .paths()
        .filter_map(|path| Some((nearest_on_path(p, &path.path)?, &path.path)))
        .min_by(|a, b| a.0.distance_mm.total_cmp(&b.0.distance_mm))?;
    let (hit, path) = nearest;
    (hit.distance_mm <= LINE_REACH_MM).then(|| (hit.at, angle_along(path, hit.along_mm)))
}
