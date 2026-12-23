//! The setting `Easy mouse`: the tool goes a part of the way to the line, the edge or the ring, so a
//! small movement of the hand makes a smaller error.

use craft::Target;
use leather_core::{Point, nearest_on_path};

use crate::goal::Goal;

/// This part of the player's distance stays.
const KEPT: f32 = 0.4;
/// The help starts this near to a line, and to the next place.
const LINE_REACH_MM: f32 = 20.0;
const PLACE_REACH_MM: f32 = 14.0;

/// Where the tool goes when the pointer is at `p`.
pub fn steady(p: Point, goal: &Goal) -> Point {
    let near = match &goal.target {
        Target::Hits(_) | Target::Stitches { .. } | Target::Pulls { .. } => {
            let next = goal.next.as_ref().map(|next| next.at);
            next.filter(|at| at.distance(p) <= PLACE_REACH_MM)
        }
        Target::Paths(_) | Target::Edge(_) => nearest(p, goal.paths().map(|path| &path.path[..])),
        Target::Press { line, .. } => nearest(p, [&line[..]]),
        Target::Layout { .. }
        | Target::Design { .. }
        | Target::Area { .. }
        | Target::Ground { .. }
        | Target::PressArea { .. } => None,
    };
    near.map_or(p, |near| near.lerp(p, KEPT))
}

fn nearest<'a>(p: Point, lines: impl IntoIterator<Item = &'a [Point]>) -> Option<Point> {
    let hits = lines.into_iter().filter_map(|line| nearest_on_path(p, line));
    let hit = hits.min_by(|a, b| a.distance_mm.total_cmp(&b.distance_mm))?;
    (hit.distance_mm <= LINE_REACH_MM).then_some(hit.at)
}
