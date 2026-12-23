//! Follow a line with a tool: mark, cut, skive, bevel.
//!
//! The player can start at any place on a line, go in the two directions, stop, and continue at a
//! different place. The record of a line is a list of parts. Parts that meet become one part.

use std::f32::consts::PI;

use leather_core::{
    MAX_CUT_ERROR_MM, Point, angle_along, distance_to_path, nearest_on_path, path_length,
    point_along,
};

use crate::log::{PathLog, Points, exact, exact_point};
use crate::target::PathTarget;

/// The tool must start this near to a line.
const START_REACH_MM: f32 = 8.0;
/// The tool leaves the line when it is farther away than this.
pub const LINE_REACH_MM: f32 = 12.0;
/// A longer move is a jump. The tool does not work between its ends.
const JUMP_MM: f32 = 10.0;
/// The game fills a smaller space between two parts, or at the end of a line. So the player does not
/// look for very small spaces. On a short line it is a part of the length.
const JOIN_MM: f32 = 3.0;
const JOIN_PART: f32 = 0.1;
/// A smaller space gets no exact points.
const SMALL_MM: f32 = 1.0;
/// When the tool starts this near to the end of a line or of a part, it starts at that end.
const SNAP_MM: f32 = 4.0;
/// A smaller move changes nothing.
const MIN_STEP_MM: f32 = 0.5;
/// A longer move is divided into parts of this length.
const WALK_MM: f32 = 1.0;
/// One part of a move cannot go farther than this along the line.
const WALK_REACH_MM: f32 = 10.0;
/// A different line must be nearer by this distance before the tool goes to it.
const CHANGE_MM: f32 = 0.5;
/// A straight part of the record needs only one point in this length.
const MAX_GAP_MM: f32 = 5.0;
/// A point nearer to the straight line than this is not needed.
const STRAIGHT_MM: f32 = 0.03;

/// The tool on a line, from the start of a stroke.
#[derive(Clone, Copy, Debug)]
pub struct Stroke {
    /// Index of the target.
    pub path: usize,
    /// How far the tool is along the target.
    pub mm: f32,
    /// False: the tool goes to the start of the target.
    pub forward: bool,
    /// The place of the tool without a limit.
    raw: Point,
    /// The place that the record gets.
    at: Point,
}

impl Stroke {
    /// The place of the tool, and the direction of the work.
    pub fn place(&self, paths: &[PathTarget]) -> (Point, f32) {
        let angle_rad = angle_along(&paths[self.path].path, self.mm);
        (self.at, if self.forward { angle_rad } else { angle_rad + PI })
    }
}

impl PathLog {
    pub fn is_done(&self, target: &PathTarget) -> bool {
        let length = path_length(&target.path);
        self.from <= join_mm(length) && self.mm >= length - join_mm(length)
    }
}

fn join_mm(length: f32) -> f32 {
    JOIN_MM.min(length * JOIN_PART)
}

/// True when the full line has work.
pub fn is_line_done(logs: &[PathLog], paths: &[PathTarget], path: usize) -> bool {
    logs.iter().any(|l| l.path == path && l.is_done(&paths[path]))
}

/// The parts of a line without work, in mm from its start.
pub fn gaps(logs: &[PathLog], path: usize, length: f32) -> Vec<(f32, f32)> {
    let mut done: Vec<_> = logs.iter().filter(|l| l.path == path).map(|l| (l.from, l.mm)).collect();
    done.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut gaps = Vec::new();
    let mut start = 0.0;
    for (from, to) in done.into_iter().chain([(length, length)]) {
        if from - start > join_mm(length) {
            gaps.push((start, from));
        }
        start = to.max(start);
    }
    gaps
}

/// The part of a line from `from` to `to`.
pub fn cut_out(path: &[Point], from: f32, to: f32) -> Vec<Point> {
    let mut out = vec![point_along(path, from)];
    let mut mm = 0.0;
    for pair in path.windows(2) {
        mm += pair[0].distance(pair[1]);
        if mm > from && mm < to {
            out.push(pair[1]);
        }
    }
    out.push(point_along(path, to));
    out
}

/// Moves the tool to `to`. `lines` holds the indexes of the lines that it can work on. True: the
/// record is longer now.
pub fn advance(
    logs: &mut Vec<PathLog>,
    stroke: &mut Option<Stroke>,
    paths: &[PathTarget],
    lines: &[usize],
    to: Point,
) -> bool {
    let from = match stroke {
        Some(s) if s.raw.distance(to) <= JUMP_MM => s.raw,
        _ => {
            *stroke = None;
            to
        }
    };
    let moved = from.distance(to);
    if stroke.is_some() && moved < MIN_STEP_MM {
        return false;
    }
    let count = (moved / WALK_MM).ceil().max(1.0) as usize;
    let mut marked = false;
    for i in 1..=count {
        let raw = from.lerp(to, i as f32 / count as f32);
        marked |= step(logs, stroke, paths, lines, raw);
    }
    marked
}

/// One short part of a move.
fn step(
    logs: &mut Vec<PathLog>,
    stroke: &mut Option<Stroke>,
    paths: &[PathTarget],
    lines: &[usize],
    raw: Point,
) -> bool {
    let Some(old) = *stroke else {
        return start(logs, stroke, paths, lines, raw);
    };
    let path = &paths[old.path];
    let length = path_length(&path.path);
    let Some((distance, mm, at)) = project(path, length, old.mm, raw) else { return false };
    if distance > LINE_REACH_MM {
        *stroke = None;
        return false;
    }
    let at_end = !path.closed && (mm < 0.01 || mm > length - 0.01);
    if at_end || is_covered(logs, old.path, mm.rem_euclid(length)) {
        let others = lines.iter().filter(|i| **i != old.path);
        let nearer = others
            .filter(|i| !is_line_done(logs, paths, **i))
            .any(|i| distance_to_path(raw, &paths[*i].path) < distance - CHANGE_MM);
        if nearer {
            *stroke = None;
            return start(logs, stroke, paths, lines, raw);
        }
    }
    let forward = if mm == old.mm { old.forward } else { mm > old.mm };
    let mut mark = |a: (f32, Point), b: (f32, Point)| {
        let (low, high) = if a.0 <= b.0 { (a, b) } else { (b, a) };
        work(logs, old.path, path, low, high)
    };
    // A closed line goes on over its start.
    let marked = if mm > length {
        mark((old.mm, old.at), (length, at)) | mark((0.0, at), (mm - length, at))
    } else if mm < 0.0 {
        mark((old.mm, old.at), (0.0, at)) | mark((length, at), (mm + length, at))
    } else {
        mark((old.mm, old.at), (mm, at))
    };
    let mm = if (0.0..=length).contains(&mm) { mm } else { mm.rem_euclid(length) };
    *stroke = Some(Stroke { path: old.path, mm, forward, raw, at });
    marked
}

/// The tool goes down on the nearest line.
fn start(
    logs: &mut Vec<PathLog>,
    stroke: &mut Option<Stroke>,
    paths: &[PathTarget],
    lines: &[usize],
    raw: Point,
) -> bool {
    let near = |i: &usize| {
        let hit = nearest_on_path(raw, &paths[*i].path)?;
        (hit.distance_mm <= START_REACH_MM).then_some((*i, hit))
    };
    // Where two lines meet, the one with open work near this place is first.
    let length = |i: usize| path_length(&paths[i].path);
    let cost = |(i, hit): &(usize, leather_core::PathHit)| {
        let (low, high) = (hit.along_mm - START_REACH_MM, hit.along_mm + START_REACH_MM);
        let open = gaps(logs, *i, length(*i)).iter().any(|gap| gap.0 < high && gap.1 > low);
        hit.distance_mm + if open { 0.0 } else { START_REACH_MM }
    };
    let nearest = lines.iter().filter_map(near).min_by(|a, b| cost(a).total_cmp(&cost(b)));
    let Some((path, hit)) = nearest else { return false };
    let (length, mm) = (length(path), hit.along_mm);
    let at = limited(hit.at, hit.distance_mm, raw);
    *stroke = Some(Stroke { path, mm, forward: true, raw, at });
    let gaps = gaps(logs, path, length);
    let Some((low, high)) = gaps.into_iter().find(|gap| gap.0 <= mm && mm <= gap.1) else {
        return false;
    };
    let snap = SNAP_MM.min(length / 4.0);
    let from = if mm - low <= snap { low } else { mm };
    let to = if high - mm <= snap { high } else { mm };
    add(logs, path, &paths[path], (from, to), &[at]);
    true
}

/// Adds the parts between two places that have no work yet. True: there was such a part.
fn work(
    logs: &mut Vec<PathLog>,
    path: usize,
    target: &PathTarget,
    low: (f32, Point),
    high: (f32, Point),
) -> bool {
    let mut done: Vec<_> = logs.iter().filter(|l| l.path == path).map(|l| (l.from, l.mm)).collect();
    done.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut open = Vec::new();
    let mut start = low.0;
    for (from, to) in done.into_iter().filter(|d| d.1 >= low.0 && d.0 <= high.0) {
        open.push((start, from));
        start = to.max(start);
    }
    open.push((start, high.0));
    let mut marked = false;
    for (from, to) in open.into_iter().filter(|(from, to)| to - from > 0.005) {
        let mut points = Vec::new();
        // The part before this one already has its last point.
        if from == low.0 && !is_covered(logs, path, from) {
            points.push(low.1);
        }
        if to == high.0 && !is_covered(logs, path, to) {
            points.push(high.1);
        }
        add(logs, path, target, (from, to), &points);
        marked = true;
    }
    marked
}

fn is_covered(logs: &[PathLog], path: usize, mm: f32) -> bool {
    logs.iter().any(|l| l.path == path && (l.from - 0.01..=l.mm + 0.01).contains(&mm))
}

/// Adds a part without work, and joins it to the parts beside it. The line in work is always the
/// last record.
fn add(
    logs: &mut Vec<PathLog>,
    path: usize,
    target: &PathTarget,
    (from, to): (f32, f32),
    points: &[Point],
) {
    let length = path_length(&target.path);
    let join = join_mm(length);
    let mut part = PathLog { path, from: exact(from), mm: exact(to), points: Points::default() };
    let mut take = |is_beside: &dyn Fn(&PathLog) -> bool| {
        let index = logs.iter().position(|l| l.path == path && is_beside(l))?;
        Some(logs.remove(index))
    };
    let before = take(&|l| l.from <= from && (from - l.mm).abs() <= join);
    let after = take(&|l| l.mm >= to && (l.from - to).abs() <= join);
    // The exact places in a space that the player did not work on.
    let space = |from: f32, to: f32| {
        let exact = if to - from > SMALL_MM { cut_out(&target.path, from, to) } else { Vec::new() };
        exact.into_iter().map(exact_point)
    };
    if let Some(before) = before {
        (part.from, part.points) = (before.from, before.points);
        space(before.mm, from).for_each(|p| push(&mut part.points.0, p));
        part.mm = part.mm.max(before.mm);
    }
    for p in points {
        push(&mut part.points.0, exact_point(*p));
    }
    if let Some(after) = &after {
        space(to, after.from).for_each(|p| push(&mut part.points.0, p));
    }
    if let Some(after) = after {
        part.mm = after.mm;
        let mut rest = after.points.0;
        // The new points are at the front of a long record. Only the first ones can be unnecessary.
        if part.points.0.len() < rest.len() {
            let mut front: Vec<Point> = part.points.0.into_iter().rev().collect();
            rest.reverse();
            for p in front.drain(..) {
                push(&mut rest, p);
            }
            rest.reverse();
            part.points.0 = rest;
        } else {
            rest.into_iter().for_each(|p| push(&mut part.points.0, p));
        }
    }
    if part.is_done(target) {
        let (first, last) = (space(0.0, part.from), space(part.mm, length));
        if part.from > SMALL_MM {
            part.points.0.splice(0..0, first);
            part.from = 0.0;
        }
        if part.mm < length - SMALL_MM {
            part.points.0.extend(last);
            part.mm = exact(length);
        }
    }
    logs.push(part);
}

fn push(points: &mut Vec<Point>, p: Point) {
    if let [.., a, b] = points[..]
        && a.distance(p) <= MAX_GAP_MM
        && distance_to_path(b, &[a, p]) <= STRAIGHT_MM
    {
        points.pop();
    }
    points.push(p);
}

/// The nearest place on the part of the line around `mm`. Gives its distance, its position along the
/// line, and `p` moved to the largest permitted error or less. On a closed line the position can be
/// less than 0 or more than the length.
fn project(target: &PathTarget, length: f32, mm: f32, p: Point) -> Option<(f32, f32, Point)> {
    let (from, to) = (mm - WALK_REACH_MM, mm + WALK_REACH_MM);
    let mut best: Option<(f32, f32, Point)> = None;
    let turns: &[f32] = if target.closed { &[0.0, -1.0, 1.0] } else { &[0.0] };
    for turn in turns {
        let mut start = turn * length;
        if start > to || start + length < from {
            continue;
        }
        for pair in target.path.windows(2) {
            let part = pair[0].distance(pair[1]);
            let (low, high) = (from.max(start), to.min(start + part));
            if part > 0.0 && low <= high {
                let at = |mm: f32| pair[0].lerp(pair[1], (mm - start) / part);
                let hit = nearest_on_path(p, &[at(low), at(high)])?;
                if best.is_none_or(|b| hit.distance_mm < b.0) {
                    best = Some((hit.distance_mm, low + hit.along_mm, hit.at));
                }
            }
            start += part;
        }
    }
    let (distance, mm, at) = best?;
    Some((distance, mm, limited(at, distance, p)))
}

/// `p` at the largest permitted distance from the place `at` on the line, or nearer.
fn limited(at: Point, distance: f32, p: Point) -> Point {
    at.lerp(p, (MAX_CUT_ERROR_MM / distance.max(1e-6)).min(1.0))
}
