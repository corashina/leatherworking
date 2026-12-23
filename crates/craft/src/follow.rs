//! Follow a line with a tool: mark, cut, skive, bevel.

use leather_core::{MAX_CUT_ERROR_MM, Point, distance_to_path, nearest_on_path, path_length};

use crate::log::{PathLog, Points, exact, exact_point};
use crate::target::PathTarget;

/// The tool must start this near to the place where the line starts or continues.
pub const START_REACH_MM: f32 = 8.0;
/// A tool position farther from the line than this is ignored.
const REACH_MM: f32 = 50.0;
/// The line is complete when the tool is this near to its end.
const END_REACH_MM: f32 = 1.0;
/// A new point is added after the tool moved this far.
const MIN_STEP_MM: f32 = 0.5;
/// A longer move is divided into parts of this length.
const WALK_MM: f32 = 1.0;
/// One part of a move cannot go farther than this along the line.
const WALK_REACH_MM: f32 = 10.0;
/// A straight part of the record needs only one point in this length.
const MAX_GAP_MM: f32 = 5.0;
/// A point nearer to the straight line than this is not needed.
const STRAIGHT_MM: f32 = 0.03;

impl PathLog {
    pub fn new(path: usize) -> Self {
        Self { path, mm: 0.0, points: Points::default() }
    }

    pub fn is_done(&self, target: &PathTarget) -> bool {
        self.mm >= path_length(&target.path) - END_REACH_MM
    }

    /// Moves the tool. The record goes only forward and stays near to the line.
    pub fn advance(&mut self, target: &[Point], to: Point) {
        if distance_to_path(to, target) > REACH_MM {
            return;
        }
        // The end of a small ring is near its start. The tool must go around it.
        let part = path_length(target) / 2.5;
        let Some(from) = self.points.0.last().copied() else {
            if let Some((mm, p)) = project(target, self.mm, START_REACH_MM.min(part), to) {
                self.push(mm, p);
            }
            return;
        };
        let moved = from.distance(to);
        if moved < MIN_STEP_MM {
            return;
        }
        let count = (moved / WALK_MM).ceil() as usize;
        for i in 1..=count {
            let raw = from.lerp(to, i as f32 / count as f32);
            match project(target, self.mm, WALK_REACH_MM.min(part), raw) {
                Some((mm, p)) if mm > self.mm => self.push(mm, p),
                _ => {}
            }
        }
    }

    fn push(&mut self, mm: f32, p: Point) {
        self.mm = exact(mm);
        let p = exact_point(p);
        let points = &mut self.points.0;
        if let [.., a, b] = points[..]
            && a.distance(p) <= MAX_GAP_MM
            && distance_to_path(b, &[a, p]) <= STRAIGHT_MM
        {
            points.pop();
        }
        points.push(p);
    }
}

/// The nearest place on the part of `path` from `from` to `from + reach`. Gives its position along
/// the path, and `p` moved to the largest permitted error or less.
fn project(path: &[Point], from: f32, reach: f32, p: Point) -> Option<(f32, Point)> {
    let to = from + reach;
    let mut start = 0.0;
    let mut best: Option<(f32, f32, Point)> = None;
    for pair in path.windows(2) {
        let length = pair[0].distance(pair[1]);
        let (low, high) = (from.max(start), to.min(start + length));
        if length > 0.0 && low <= high {
            let at = |mm: f32| pair[0].lerp(pair[1], (mm - start) / length);
            let hit = nearest_on_path(p, &[at(low), at(high)])?;
            if best.is_none_or(|b| hit.distance_mm < b.0) {
                best = Some((hit.distance_mm, low + hit.along_mm, hit.at));
            }
        }
        start += length;
    }
    let (distance, mm, at) = best?;
    Some((mm, at.lerp(p, (MAX_CUT_ERROR_MM / distance.max(1e-6)).min(1.0))))
}
