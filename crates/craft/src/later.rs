//! Targets of the later steps: lining, zip, side panel, wet shape, braid, turn out and boot last.
//! The item data does not name these edges and places, so this file finds them.

use std::f32::consts::PI;

use leather_core::{
    Point, angle_along, distance_to_path, nearest_on_path, path_length, point_along,
    polygon_contains,
};
use leather_data::shape::{bounds, span};
use leather_data::{Action, HoleTarget, Job, Piece, Step};

use crate::seam::{edge_side, line_piece};
use crate::target::{HitTarget, PathTarget};

/// The distance between two clips, and between two pulls of the lasting pliers.
const CLIP_MM: f32 = 40.0;
const LASTING_MM: f32 = 25.0;

/// The edges that hold the zip tape.
pub fn zip_edges(job: &Job<'static>, fitting: &str, pieces: &[String]) -> Option<Vec<PathTarget>> {
    let fitting = job.fittings().find(|f| f.id == fitting)?;
    let (on, at) = (fitting.on.as_deref()?, point(fitting.at?));
    let length = leather_data::catalog().hardware(&fitting.hardware)?.size_mm[0];
    let mut edges = Vec::new();
    // A window holds the tape on its two long sides.
    if let Some(window) = job.piece(on)?.cutouts.iter().map(|c| c.points()).find(|points| {
        let (low, high) = bounds(points);
        (low.x..=high.x).contains(&at.x) && (low.y..=high.y).contains(&at.y)
    }) {
        return Some(long_sides(&window).map(|side| PathTarget::new(on, side)).to_vec());
    }
    for id in pieces {
        let piece = job.piece(id)?;
        let outline = closed(&piece.outline.0);
        edges.push(PathTarget::new(id, around(&outline, at, length)));
        // The other half of the tape is on the other side of the fold. The fold can be on a layer.
        for fold in job.folds().filter(|f| f.angle_deg.abs() > 170.0) {
            let line = match (job.piece(&fold.piece)?.place, piece.place) {
                _ if fold.piece == *id => fold.line.map(point),
                (Some(from), Some(to)) => fold.line.map(|p| to.from_base(from.to_base(point(p)))),
                _ => continue,
            };
            // A fold beside this piece, such as the fold of a collar, does not turn it.
            if !polygon_contains(&outline, line[0].lerp(line[1], 0.5)) {
                continue;
            }
            edges.push(PathTarget::new(id, around(&outline, mirrored(at, line), length)));
        }
    }
    Some(edges)
}

/// The part of a closed outline with this length. Its centre is the place nearest to `at`.
fn around(outline: &[Point], at: Point, length: f32) -> Vec<Point> {
    let Some(middle) = nearest_on_path(at, outline) else { return Vec::new() };
    let all = path_length(outline);
    let half = length.min(all - 1.0) / 2.0;
    let place = |mm: f32| point_along(outline, mm.rem_euclid(all));
    let open = &outline[..outline.len() - 1];
    span(open, place(middle.along_mm - half), place(middle.along_mm + half))
}

/// The two long sides of a narrow closed shape, without its short ends. The two go the same way.
fn long_sides(outline: &[Point]) -> [Vec<Point>; 2] {
    let farthest = |from: Point| {
        let far = |a: &&Point, b: &&Point| a.distance(from).total_cmp(&b.distance(from));
        *outline.iter().max_by(far).unwrap_or(&from)
    };
    // The long axis, found from the point that is farthest from the centre.
    let (low, high) = bounds(outline);
    let a = farthest(low.lerp(high, 0.5));
    let b = farthest(a);
    let (length, width) = (a.distance(b), 1e-3);
    let axis = Point { x: (b.x - a.x) / length.max(width), y: (b.y - a.y) / length.max(width) };
    let centre = low.lerp(high, 0.5);
    let along = |p: Point| (p.x - centre.x) * axis.x + (p.y - centre.y) * axis.y;
    let across = |p: Point| (p.y - centre.y) * axis.x - (p.x - centre.x) * axis.y;
    let half = outline.iter().map(|p| across(*p).abs()).fold(0.0, f32::max);
    let end = outline.iter().map(|p| along(*p)).fold(0.0, f32::max) - half;
    [1.0, -1.0].map(|side| {
        let at = |x: f32| Point {
            x: centre.x + x * axis.x - side * half * axis.y,
            y: centre.y + x * axis.y + side * half * axis.x,
        };
        vec![at(-end), at(end)]
    })
}

/// The lines on the body where a side panel goes: the seams of the next stitches. The holes are
/// there already in some items, and come after this step in others.
pub fn panel_lines(job: &Job<'static>, step: &Step, to: &str) -> Option<Vec<PathTarget>> {
    let next = job.steps().skip_while(|s| s.id != step.id).find_map(|s| match &s.action {
        Action::Stitch { seams } => Some(seams),
        _ => None,
    })?;
    let mut paths = Vec::new();
    for seam in next.iter().filter_map(|id| job.seam(id)) {
        if let Some(line) = seam.lines.iter().find(|line| line_piece(line) == to) {
            paths.push(PathTarget::new(to, job.line(line)?));
        }
    }
    (!paths.is_empty()).then_some(paths)
}

/// Clips on each line: the centre, the two ends, then the places between them.
pub fn clips(paths: &[PathTarget]) -> Vec<HitTarget> {
    paths.iter().flat_map(|path| places(path, CLIP_MM, true)).collect()
}

/// The places where the pliers pull. The outside of the piece is on the left of each place.
pub fn lasting_places(job: &Job<'static>, path: &PathTarget) -> Vec<HitTarget> {
    let mut places = places(path, LASTING_MM, false);
    for place in &mut places {
        let hole = HoleTarget { at: place.at, angle_rad: place.angle_rad };
        if edge_side(job, &path.piece, &hole).is_some_and(|side| side < 0.0) {
            place.angle_rad += PI;
        }
    }
    places
}

/// Equal places on a line, from the centre to the ends.
fn places(path: &PathTarget, gap_mm: f32, ends_first: bool) -> Vec<HitTarget> {
    let length = path_length(&path.path);
    let half = (length / gap_mm / 2.0).ceil().max(1.0) as i32;
    let mut order: Vec<i32> = (-half..=half).skip(usize::from(path.closed)).collect();
    order.sort_by_key(|i| {
        let from_centre = if ends_first && i.abs() == half { 1 } else { 2 * i.abs() };
        (from_centre, *i)
    });
    let place = |i: i32| {
        let mm = length * (i + half) as f32 / (2 * half) as f32;
        let (at, angle_rad) = (point_along(&path.path, mm), angle_along(&path.path, mm));
        HitTarget { piece: path.piece.clone(), at, angle_rad }
    };
    order.into_iter().map(place).collect()
}

/// The lower edge of an upper part: the line of the seam that later holds the sole. A lining has
/// no such seam. It uses the line of the part that lies on it.
pub fn lasting_line(job: &Job<'static>, step: &Step, piece: &str) -> Option<PathTarget> {
    let later: Vec<_> = job
        .steps()
        .skip_while(|s| s.id != step.id)
        .filter_map(|s| match &s.action {
            Action::PunchSeam { seams } | Action::Stitch { seams } => Some(seams),
            _ => None,
        })
        .flatten()
        .filter_map(|id| job.seam(id))
        .filter(|seam| seam.lines.len() > 1)
        .collect();
    let lines = || later.iter().flat_map(|s| &s.lines);
    if let Some(line) = lines().find(|line| line_piece(line) == piece) {
        return Some(PathTarget::new(piece, job.line(line)?));
    }
    let own = job.piece(piece)?;
    let (outline, place) = (closed(&own.outline.0), own.place?);
    lines().find_map(|line| {
        let from = job.piece(line_piece(line))?.place?;
        let path: Vec<_> =
            job.line(line)?.into_iter().map(|p| place.from_base(from.to_base(p))).collect();
        let near = path.iter().all(|p| distance_to_path(*p, &outline) < 12.0);
        near.then(|| PathTarget::new(piece, path))
    })
}

/// The corners and the finger tips of a piece: the places to push out after it is turned.
pub fn corners(job: &Job<'static>, piece: &str) -> Option<Vec<HitTarget>> {
    const STEP_MM: f32 = 2.0;
    /// The turn is measured from this far before a place to this far after it.
    const REACH_MM: f32 = 14.0;
    const LEAST_TURN: f32 = PI / 4.5;
    let outline = closed(&job.piece(piece)?.outline.0);
    let length = path_length(&outline);
    let count = (length / STEP_MM).ceil().max(1.0) as usize;
    let place = |i: i32| point_along(&outline, (i as f32 * STEP_MM).rem_euclid(length));
    let reach = (REACH_MM / STEP_MM) as i32;
    let turns: Vec<f32> = (0..count as i32)
        .map(|i| {
            let (a, b, c) = (place(i - reach), place(i), place(i + reach));
            let (before, after) = ((b.y - a.y).atan2(b.x - a.x), (c.y - b.y).atan2(c.x - b.x));
            // The outline is counter-clockwise, so a corner turns to the left.
            (after - before + PI).rem_euclid(2.0 * PI) - PI
        })
        .collect();
    let mut order: Vec<usize> = (0..count).filter(|i| turns[*i] > LEAST_TURN).collect();
    order.sort_by(|a, b| turns[*b].total_cmp(&turns[*a]));
    let mut found: Vec<usize> = Vec::new();
    for i in order {
        let apart = |j: &usize| {
            let steps = i.abs_diff(*j);
            steps.min(count - steps) as f32 * STEP_MM > 2.0 * REACH_MM
        };
        if found.iter().all(apart) {
            found.push(i);
        }
    }
    found.sort_unstable();
    let hit = |i: usize| {
        let angle_rad = angle_along(&outline, i as f32 * STEP_MM);
        HitTarget { piece: piece.into(), at: place(i as i32), angle_rad }
    };
    Some(found.into_iter().map(hit).collect())
}

/// A strand of a braid is this much longer than the braid that it makes.
const LONGER: f32 = 1.6;

/// The place of a complete braid. The player works on it, and not on each strand.
/// It is on the strand that is in the ring.
pub fn braid_area(job: &Job, pieces: &[String]) -> Option<(String, Vec<Point>)> {
    let strands = job.steps().find_map(|s| match &s.action {
        Action::Braid { pieces: strands, .. } if strands.len() > 1 => Some(strands),
        _ => None,
    })?;
    let first = strands.first().filter(|id| pieces.contains(id))?;
    let (low, high) = bounds(&job.piece(first)?.outline.0);
    let (long, wide) = ((high.x - low.x) / 2.0 / LONGER, 2.0 * (high.y - low.y));
    let corners = [(0.0, -wide), (long, -wide), (long, wide), (0.0, wide)];
    Some((first.clone(), corners.map(|(x, y)| Point { x, y }).into()))
}

/// The two ends of the slits that divide a strap into strands.
pub fn slits(piece: &Piece) -> Option<[f32; 2]> {
    let slits = piece.cutouts.iter().map(|cutout| {
        let (low, high) = bounds(&cutout.outline.0);
        [cutout.at[0] + low.x, cutout.at[0] + high.x]
    });
    slits.reduce(|a, b| [a[0].min(b[0]), a[1].max(b[1])])
}

/// One place for each crossing of a braid. The strands come from the two sides in turn, so the
/// player takes the outer strand of one side, then the outer strand of the other side.
pub fn crossings(job: &Job<'static>, pieces: &[String], strands: u8) -> Option<Vec<HitTarget>> {
    /// A ring knot crosses itself this many times in one turn around the braid.
    const KNOT_CROSSINGS: usize = 4;
    /// A strap with slits needs sets of six crossings. Then it lies flat again.
    const PLAIT_CROSSINGS: usize = 12;
    let piece = pieces.first()?;
    let (low, high) = bounds(&job.piece(piece)?.outline.0);
    let (long, wide) = (high.x - low.x, high.y - low.y);
    if let Some([from, to]) = slits(job.piece(piece)?) {
        let place = |i: usize| {
            let side = if i.is_multiple_of(2) { 1.0 } else { -1.0 };
            let x = from + (to - from) * (i as f32 + 0.5) / PLAIT_CROSSINGS as f32;
            let at = Point { x, y: side * wide * 0.5 };
            HitTarget { piece: piece.clone(), at, angle_rad: if side > 0.0 { PI } else { 0.0 } }
        };
        return Some((0..PLAIT_CROSSINGS).map(place).collect());
    }
    let knot = pieces.len() == 1;
    // Each strand of a braid hangs from its centre, so it counts two times.
    let doubled = usize::from(strands) > pieces.len() && !knot;
    let (start, length) = if doubled { (0.0, long / 2.0) } else { (low.x, long) };
    let count = if knot {
        usize::from(strands) * KNOT_CROSSINGS
    } else {
        (length / LONGER / wide.max(1.0)) as usize
    };
    let place = |i: usize| {
        let side = if i.is_multiple_of(2) { 1.0 } else { -1.0 };
        let x = start + length / LONGER * (i as f32 + 0.5) / count as f32;
        let at = Point { x, y: side * 2.0 * wide };
        // The strand goes to the other side: to the left of this direction.
        let angle_rad = if side > 0.0 { PI } else { 0.0 };
        HitTarget { piece: piece.clone(), at, angle_rad }
    };
    (count > 0).then(|| (0..count).map(place).collect())
}

fn mirrored(p: Point, [a, b]: [Point; 2]) -> Point {
    let (x, y) = (b.x - a.x, b.y - a.y);
    let t = ((p.x - a.x) * x + (p.y - a.y) * y) / (x * x + y * y).max(1e-6);
    let foot = Point { x: a.x + t * x, y: a.y + t * y };
    Point { x: 2.0 * foot.x - p.x, y: 2.0 * foot.y - p.y }
}

fn closed(outline: &[Point]) -> Vec<Point> {
    outline.iter().chain(outline.first()).copied().collect()
}

fn point([x, y]: [f32; 2]) -> Point {
    Point { x, y }
}
