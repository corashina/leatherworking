//! The ruler lies along the straight line near the mouse, and the tool stays on that line. On a
//! curve there is no ruler, and the tool follows the mouse.

use std::f32::consts::PI;

use craft::{LINE_REACH_MM, Straight, Target};
use leather_core::ecs::RulerPlace;
use leather_core::{Point, nearest_on_path};

use crate::goal::Goal;

/// While the tool works, the mouse can go this far from the ruler.
const HOLD_MM: f32 = 20.0;
/// But when a different line is nearer by this distance, the tool goes there.
const LEAVE_MM: f32 = 5.0;
/// A different line must be nearer by this distance before the ruler goes there.
const CHANGE_MM: f32 = 1.0;
/// Two straight lines that are nearer than this meet in a corner.
const CORNER_MM: f32 = 3.0;
/// The part of the ruler that guides a tool, from its middle to one end.
const HALF_MM: f32 = 150.0;
/// On a longer line, the ruler moves when the tool is this far from its middle.
const SLIDE_MM: f32 = 120.0;
/// The width of the ruler.
const WIDTH_MM: f32 = 30.0;
/// Two lines with a smaller angle between them are parallel.
const PARALLEL_SIN: f32 = 0.3;
/// The space for half of the tool: a blade is thin, and a chisel is thick.
const BLADE_MM: f32 = 0.6;
const CHISEL_MM: f32 = 1.6;

#[derive(Default)]
pub struct Guide {
    /// The tool stays on this line.
    line: Option<Straight>,
    /// Where the ruler lies, also when the mouse is not near a line.
    lies: Option<Lies>,
}

#[derive(Clone, Copy)]
struct Lies {
    line: Straight,
    /// The side of the line.
    left: bool,
    /// The middle of the ruler, from the start of the line.
    middle_mm: f32,
}

impl Guide {
    /// Puts the ruler at the line near the mouse. `holds`: the tool works now. `eye`: the place of
    /// the camera above the bench.
    pub fn put(&mut self, pointer: Option<Point>, goal: &Goal, holds: bool, eye: Point) {
        // Without open work, the player looks at the result.
        if goal.next.is_none() && !holds {
            *self = Self::default();
            return;
        }
        let old = self.line.filter(|line| goal.straights.contains(line));
        self.line = pointer.and_then(|p| find(p, goal, old, holds));
        let on_curve = || pointer.is_some_and(|p| distance(p, goal) <= LINE_REACH_MM);
        let lies = self.lies.filter(|lies| goal.straights.contains(&lies.line));
        let line = match (self.line, lies) {
            (Some(line), _) => Some(line),
            (None, _) if on_curve() => None,
            (None, Some(lies)) => Some(lies.line),
            // The player just took the ruler, or the piece is new.
            (None, None) => goal.next.as_ref().and_then(|next| nearest(next.at, goal)),
        };
        self.lies = line.map(|line| {
            let mut lies = lies.filter(|lies| lies.line == line).unwrap_or_else(|| Lies {
                line,
                left: is_better_left(&line, goal, eye),
                middle_mm: line.length_mm() / 2.0,
            });
            let last = line.length_mm() - HALF_MM;
            if let Some(p) = pointer.filter(|_| last > HALF_MM) {
                let along = line.place_of(p).0;
                if (along - lies.middle_mm).abs() > SLIDE_MM {
                    lies.middle_mm = along;
                }
                lies.middle_mm = lies.middle_mm.clamp(HALF_MM, last);
            }
            lies
        });
    }

    /// The place on the ruler for the mouse. `None`: there is no ruler here.
    pub fn on_line(&self, p: Point) -> Option<Point> {
        self.line.map(|line| line.nearest(p))
    }

    pub fn line(&self) -> Option<Straight> {
        self.line
    }

    pub fn place(&self, goal: &Goal) -> Option<RulerPlace> {
        let Lies { line, left, middle_mm } = self.lies?;
        let angle_rad = line.angle_rad() + if left { 0.0 } else { PI };
        let space = if matches!(goal.target, Target::Hits(_)) { CHISEL_MM } else { BLADE_MM };
        let (sin, cos) = angle_rad.sin_cos();
        let at = line.at(middle_mm);
        Some(RulerPlace { at: Point { x: at.x - space * sin, y: at.y + space * cos }, angle_rad })
    }
}

/// The places that the tool goes through when the ruler moves from `old` to `new` while the tool
/// works. So a corner stays sharp. `None`: the tool goes up and down again.
pub fn corner(old: Option<Straight>, new: Option<Straight>, p: Point) -> Vec<Option<Point>> {
    if old == new {
        return Vec::new();
    }
    let end_near = |line: Straight, p: Point| {
        if line.from.distance(p) < line.to.distance(p) { line.from } else { line.to }
    };
    let end = old.map(|old| old.nearest(p));
    let mut way: Vec<_> = end.map(Some).into_iter().collect();
    if let Some(new) = new {
        let start = end_near(new, end.unwrap_or(p));
        if start.distance(end.unwrap_or(p)) <= CORNER_MM {
            way.push(Some(start));
        } else if old.is_some() {
            way.push(None);
        }
    }
    way
}

fn find(p: Point, goal: &Goal, old: Option<Straight>, holds: bool) -> Option<Straight> {
    let distance = distance(p, goal);
    if let Some(old) = old.filter(|_| holds) {
        let (along, side) = old.place_of(p);
        let reach = HOLD_MM.min(distance + LEAVE_MM);
        if (0.0..=old.length_mm()).contains(&along) && side.abs() <= reach {
            return Some(old);
        }
    }
    if distance > LINE_REACH_MM {
        return None;
    }
    let hole = hole_at(p, goal);
    let has_hole = |line: &&Straight| hole.is_none_or(|hole| line.holds(hole));
    let is_near = |line: &Straight| line.nearest(p).distance(p) <= distance + CHANGE_MM;
    // The nearest place can be on a curve. Then no straight line is at this distance.
    let is_nearest = |line: &Straight| line.nearest(p).distance(p) <= distance + 0.01;
    let lines = || goal.straights.iter().filter(has_hole);
    if let Some([a, b]) = open_part_at(p, goal, distance + CHANGE_MM) {
        // Where lines meet, the one with open work is first. It can be too short for the ruler.
        return lines().copied().find(|line| line.holds(a) && line.holds(b));
    }
    // At the end of a line, the tool goes on immediately. The two sides of a slot are very near.
    let old = old.filter(|line| !holds && has_hole(&line) && is_near(line));
    if hole.is_some() {
        return old.or_else(|| {
            let away = |line: &Straight| line.nearest(p).distance(p);
            lines().copied().min_by(|a, b| away(a).total_cmp(&away(b)))
        });
    }
    old.or_else(|| lines().copied().find(is_nearest))
}

/// The distance to the nearest line or row.
fn distance(p: Point, goal: &Goal) -> f32 {
    if let Target::Hits(_) = goal.target {
        return nearest(p, goal).map_or(f32::INFINITY, |line| line.nearest(p).distance(p));
    }
    let paths = goal.paths().filter_map(|path| nearest_on_path(p, &path.path));
    paths.map(|hit| hit.distance_mm).fold(f32::INFINITY, f32::min)
}

/// The nearest part of a line without work.
fn open_part_at(p: Point, goal: &Goal, reach_mm: f32) -> Option<[Point; 2]> {
    let hits = goal.open_lines.iter().filter_map(|line| Some((nearest_on_path(p, line)?, line)));
    let (hit, line) = hits.min_by(|a, b| a.0.distance_mm.total_cmp(&b.0.distance_mm))?;
    let part = line.get(hit.segment..hit.segment + 2)?;
    (hit.distance_mm <= reach_mm).then(|| [part[0], part[1]])
}

/// The hole near the mouse. It can be in a row that is not straight.
fn hole_at(p: Point, goal: &Goal) -> Option<Point> {
    let Target::Hits(hits) = &goal.target else { return None };
    let holes = hits.iter().filter(|hit| hit.piece == goal.piece).map(|hit| hit.at);
    holes.min_by(|a, b| a.distance(p).total_cmp(&b.distance(p)))
}

fn nearest(p: Point, goal: &Goal) -> Option<Straight> {
    let away = |line: &Straight| line.nearest(p).distance(p);
    goal.straights.iter().copied().min_by(|a, b| away(a).total_cmp(&away(b)))
}

/// The ruler lies behind the line, so its edge does not hide the line. When it hides a parallel line
/// there, it lies on the other side.
fn is_better_left(line: &Straight, goal: &Goal, eye: Point) -> bool {
    let is_behind_left = line.place_of(eye).1 < 0.0;
    let hidden = |left: bool| {
        let others = goal.straights.iter().filter(|other| *other != line);
        let others = others.filter(|other| {
            (other.angle_rad() - line.angle_rad()).sin().abs() < PARALLEL_SIN && {
                let (along, side) = line.place_of(other.from.lerp(other.to, 0.5));
                let side = if left { side } else { -side };
                let reach = (line.length_mm() + other.length_mm()) / 2.0;
                (0.5..WIDTH_MM).contains(&side)
                    && (along - line.length_mm() / 2.0).abs() < reach.min(HALF_MM)
            }
        });
        others.map(Straight::length_mm).sum::<f32>()
    };
    let (behind, front) = (hidden(is_behind_left), hidden(!is_behind_left));
    if behind > front { !is_behind_left } else { is_behind_left }
}
