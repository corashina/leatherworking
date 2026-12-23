//! Hold the left button and rub: dye, glue, wet, sand, finish an edge. Or press a fold, a lining or
//! a wet shape.

use craft::{GROUND_REACH_MM, Gesture, Target, surface_reach_mm};
use leather_core::{Point, angle_along, distance_to_path, nearest_on_path, polygon_contains};

use crate::goal::Goal;
use crate::hit::force;
use crate::tool::Desk;

/// The pressure of a brush or a stick. A mouse cannot measure it.
const RUB_PRESSURE: f32 = 0.8;
/// The radius of the tool on an edge or a fold.
const LINE_REACH_MM: f32 = 5.0;

/// One movement of the tool, from press to release.
#[derive(Default)]
pub struct Rub {
    /// The last place that was sent. `None` when the pointer was too far away.
    last: Option<Point>,
    held_s: f32,
}

impl Rub {
    pub fn move_to(&mut self, pointer: Option<Point>, desk: &mut Desk) {
        let Some(goal) = desk.goal.as_ref() else { return };
        let reach = reach_mm(goal);
        // From a place far away, the tool goes down again. So a jump makes no long line.
        let Some(p) = pointer.filter(|p| distance(*p, goal) <= 4.0 * reach) else {
            self.last = None;
            return;
        };
        let Some(start) = self.last else {
            self.dab(p, desk);
            return;
        };
        let (moved, step) = (start.distance(p), reach / 2.0);
        for i in 1..=(moved / step) as usize {
            self.dab(start.lerp(p, i as f32 * step / moved), desk);
        }
    }

    fn dab(&mut self, at: Point, desk: &mut Desk) {
        self.last = Some(at);
        let Some(goal) = desk.goal.as_ref() else { return };
        if distance(at, goal) > reach_mm(goal) {
            return;
        }
        let pressure = self.pressure(goal);
        desk.send(if is_press(goal) {
            Gesture::Press { at, pressure }
        } else {
            Gesture::Cover { at, pressure }
        });
    }

    /// A press gets more pressure while the player holds the button.
    pub fn hold(&mut self, seconds: f32, desk: &mut Desk) {
        let Some(goal) = desk.goal.as_ref() else { return };
        let before = self.pressure(goal);
        self.held_s += seconds;
        if self.pressure(goal) > before
            && let Some(at) = self.last
        {
            self.dab(at, desk);
        }
    }

    pub fn pressure(&self, goal: &Goal) -> f32 {
        if is_press(goal) { force(self.held_s) } else { RUB_PRESSURE }
    }
}

fn is_press(goal: &Goal) -> bool {
    matches!(goal.target, Target::Press { .. } | Target::PressArea { .. })
}

fn reach_mm(goal: &Goal) -> f32 {
    match &goal.target {
        Target::Area { outline, .. } | Target::PressArea { outline, .. } => {
            surface_reach_mm(outline)
        }
        Target::Ground { .. } => GROUND_REACH_MM,
        _ => LINE_REACH_MM,
    }
}

/// True when the tool can work here.
pub fn is_near(p: Point, goal: &Goal) -> bool {
    distance(p, goal) <= reach_mm(goal)
}

/// True when a press here starts to rub. The tool can come from a place beside the work.
pub fn can_start(p: Point, goal: &Goal) -> bool {
    distance(p, goal) <= 2.0 * reach_mm(goal)
}

/// The distance from the work.
fn distance(p: Point, goal: &Goal) -> f32 {
    match &goal.target {
        Target::Area { outline, .. } | Target::PressArea { outline, .. } => {
            if polygon_contains(outline, p) { 0.0 } else { distance_to_path(p, outline) }
        }
        Target::Ground { ground, .. } => {
            if ground.contains(p) {
                0.0
            } else {
                ground.distance_to_lines(p)
            }
        }
        Target::Press { line, .. } => distance_to_path(p, line),
        _ => goal.paths().map(|t| distance_to_path(p, &t.path)).fold(f32::INFINITY, f32::min),
    }
}

/// The direction of the edge or the fold near `p`, in radians.
pub fn edge_angle(p: Point, goal: &Goal) -> f32 {
    let angle = |path: &[Point]| {
        let hit = nearest_on_path(p, path)?;
        Some((hit.distance_mm, angle_along(path, hit.along_mm)))
    };
    let nearest = match &goal.target {
        Target::Press { line, .. } => angle(line),
        _ => goal.paths().filter_map(|t| angle(&t.path)).min_by(|a, b| a.0.total_cmp(&b.0)),
    };
    nearest.map_or(0.0, |n| n.1)
}
