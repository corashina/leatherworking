//! Quiet marks for the target of the current step.

use std::f32::consts::FRAC_PI_2;

use craft::{ItemWork, Target};
use leather_core::{Hole, Point, distance_to_path};
use leather_data::{Piece, shape::inset};

use bevy::prelude::*;

use crate::arrange::Drawings;
use crate::piece_mesh::{Builder, add_area, add_band};

/// The marks lie this far above the leather, but below the band of a cut.
const LIFT_MM: f32 = 0.008;
/// For each millimetre of a pixel, a mark lies this far above the leather.
const PIXEL_LIFT: f32 = 0.1;
/// A line is not thinner than this number of pixels.
const LEAST_PIXELS: f32 = 1.6;
/// The mark of an edge or an area lies this far inside the edge.
const INSIDE_MM: f32 = 0.7;

/// The whole sheet is in the picture, so the line of a pattern is wide.
const PATTERN_LINE_MM: f32 = 0.9;
/// From this distance a smaller space puts parts of the pattern behind the leather.
const PATTERN_LIFT_MM: f32 = 0.5;

/// A thin line on the leather, in the space of the active piece.
#[derive(Clone, Debug, PartialEq)]
pub struct TargetMark {
    pub line: Vec<Point>,
    /// The top of the leather here.
    pub height_mm: f32,
    pub strong: bool,
    /// The closed outline of a pattern in the layout step. A strong one is a card on the leather.
    pub pattern: bool,
}

/// The marks of the current step on the active piece. `on` gives the height of the leather.
pub fn target_marks(work: &ItemWork, active: &Piece, on: &Drawings) -> Vec<TargetMark> {
    if work.step().is_none() {
        return Vec::new();
    }
    let mark = |line: Vec<Point>, strong: bool| {
        let height_mm = line.iter().map(|p| on.top_mm(*p)).fold(0.0, f32::max);
        TargetMark { line, height_mm, strong, pattern: false }
    };
    match work.target() {
        Target::Edge(paths) => paths
            .into_iter()
            .filter(|p| p.piece == active.id)
            .map(|p| mark(beside_edge(&p.path, active), false))
            .collect(),
        Target::Area { piece, outline } | Target::PressArea { piece, outline }
            if piece == active.id =>
        {
            let mut line = inset(&outline, INSIDE_MM);
            line.extend(line.first().copied());
            vec![mark(line, false)]
        }
        Target::Stitches { .. } => next_stitch(work, active)
            .map(|holes| holes.map(|h| mark(short_line(h.at, h.angle_rad), true)).into())
            .unwrap_or_default(),
        // Only the parts without work, so the player sees what is left.
        Target::Paths(_) if work.active_piece() == Some(&active.id) => {
            work.open_lines().into_iter().map(|line| mark(line, false)).collect()
        }
        Target::Hits(_) if work.active_piece() == Some(&active.id) => {
            let next = work.next_hit();
            let open = work.open_places().into_iter().map(|open| open.target);
            open.map(|h| mark(short_line(h.at, h.angle_rad), Some(&h) == next.as_ref())).collect()
        }
        // The next place of a pull: a short line across it, in the direction of the pull.
        Target::Pulls { piece, .. } if piece == active.id => work
            .next_place()
            .map(|next| mark(short_line(next.at, next.angle_rad + FRAC_PI_2), true))
            .into_iter()
            .collect(),
        Target::Design { piece, .. } if piece == active.id => {
            let drawn = work.drawing().unwrap_or_default();
            let stamps =
                drawn.stamps.into_iter().map(|s| mark(short_line(s.at, s.angle_rad), true));
            drawn.cuts.into_iter().map(|cut| mark(cut.path, true)).chain(stamps).collect()
        }
        Target::Ground { piece, ground } if piece == active.id => {
            let mut outline = ground.outline;
            outline.extend(outline.first().copied());
            vec![mark(outline, false)]
        }
        Target::Press { piece, line } if piece == active.id => vec![mark(line.to_vec(), false)],
        _ => Vec::new(),
    }
}

/// A mark along a slit.
fn short_line(at: Point, angle_rad: f32) -> Vec<Point> {
    let (x, y) = (angle_rad.cos() * 1.1, angle_rad.sin() * 1.1);
    [-1.0, 1.0].map(|s| Point { x: at.x + x * s, y: at.y + y * s }).into()
}

/// The holes where the next stitch starts and ends. A line between them looks like a stitch.
fn next_stitch(work: &ItemWork, active: &Piece) -> Option<[Hole; 2]> {
    let end = work.next_place().filter(|place| place.piece == active.id)?;
    let (sin, cos) = end.angle_rad.sin_cos();
    // The start is the nearest hole exactly behind the end.
    let behind = |p: Point| (end.at.x - p.x) * cos + (end.at.y - p.y) * sin;
    let holes = work.piece_view(&active.id).holes;
    let last = *holes.iter().find(|h| h.at == end.at)?;
    let start = holes
        .into_iter()
        .filter(|h| behind(h.at) > 0.1 && h.at.distance(end.at) - behind(h.at) < 0.001)
        .min_by(|a, b| behind(a.at).total_cmp(&behind(b.at)))?;
    Some([start, last])
}

/// A line on the leather beside an edge. The leather is at the left of its edge, but at the right
/// of the edge of an opening.
fn beside_edge(path: &[Point], piece: &Piece) -> Vec<Point> {
    let middle = path[path.len() / 2];
    let on_opening = piece.cutouts.iter().any(|c| {
        let mut line = c.points();
        line.extend(line.first().copied());
        distance_to_path(middle, &line) < 0.1
    });
    let side = if on_opening { -INSIDE_MM } else { INSIDE_MM };
    let closed = path.len() > 3 && path[0].distance(path[path.len() - 1]) < 0.01;
    if closed {
        let mut line = inset(&path[..path.len() - 1], side);
        line.extend(line.first().copied());
        return line;
    }
    let at = |i: usize| Vec2::new(path[i].x, path[i].y);
    let moved = |i: usize| {
        let ahead = at((i + 1).min(path.len() - 1)) - at(i.saturating_sub(1));
        let p = at(i) + ahead.normalize_or(Vec2::X).perp() * side;
        Point { x: p.x, y: p.y }
    };
    (0..path.len()).map(moved).collect()
}

/// One mesh for all marks with this strength. `pixel_mm` is the size of a pixel on the leather.
pub fn target_mesh(marks: &[TargetMark], strong: bool, pixel_mm: f32) -> Mesh {
    let mut mesh = Builder::default();
    for mark in marks.iter().filter(|m| m.strong == strong) {
        let lift_mm = if mark.pattern {
            PATTERN_LIFT_MM
        } else {
            // From far away, a line that is too low breaks into points.
            LIFT_MM.max(pixel_mm * PIXEL_LIFT)
        };
        let height_mm = mark.height_mm + lift_mm;
        if mark.pattern && strong {
            add_area(&mut mesh, &mark.line, height_mm);
            continue;
        }
        let half_mm = match (mark.pattern, strong) {
            (true, _) => PATTERN_LINE_MM / 2.0,
            (false, true) => 0.2,
            (false, false) => 0.15,
        };
        let half_mm = f32::max(half_mm, pixel_mm * LEAST_PIXELS / 2.0);
        add_band(&mut mesh, &mark.line, half_mm, height_mm);
    }
    mesh.build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use craft::Gesture;
    use craft::robot::{Player, play_step};
    use leather_core::polygon_contains;

    use crate::arrange::arrange;

    fn before(item: &str, step: &str) -> ItemWork {
        let mut work = ItemWork::start(item, "veg_tan", "AB").unwrap();
        while work.step().is_some_and(|s| s.id != step) {
            play_step(&mut work, &Player::PERFECT);
            work.apply(Gesture::NextStep).unwrap();
        }
        work
    }

    #[test]
    fn a_stitch_step_shows_the_next_two_holes() {
        for step in ["stitch_rim", "secure_rim"] {
            let mut work = before("card_holder", step);
            let first = arrange(&work).targets;
            assert_eq!(first.len(), 2, "{step}");
            let length = first[0].line[0].distance(first[1].line[0]);
            assert!((3.0..5.0).contains(&length), "{length}");
            work.apply(Gesture::Pull { tension: 1.0 }).unwrap();
            let second = arrange(&work).targets;
            assert_eq!(second[0], first[1]);
        }
    }

    #[test]
    fn a_cover_step_shows_its_area_or_edge_on_the_leather() {
        for step in ["dye", "burnish"] {
            let work = before("key_fob", step);
            let drawings = arrange(&work);
            assert_eq!(drawings.targets.len(), 1, "{step}");
            let outline = &drawings.pieces[0].view.outline;
            assert!(drawings.targets[0].line.iter().all(|p| polygon_contains(outline, *p)));
        }
    }
}
