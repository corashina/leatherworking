//! A finished pair of gloves lies with the backs up. Each hand piece is folded at the first finger.
//! The strips are between the fingers, and the thumb comes out of the palm. All lengths are in mm.

use std::f32::consts::PI;

use bevy::prelude::*;
use craft::ItemWork;
use leather_core::{Point, path_length, point_along};
use leather_data::{Job, Line, Piece};

use crate::arrange::{PieceDrawing, stack};
use crate::assembly::line_piece;
use crate::bend::Bend;
use crate::fold::world;
use crate::form::{Stand, Wrap};
use crate::garment::{add_second, flat, trim, v};

/// Half of the space between the back and the palm at the fold, and the space at the other side.
const FOLD_MM: f32 = 2.0;
const SIDE_MM: f32 = 0.6;
const THUMB_FOLD_MM: f32 = 0.8;
/// The thumb points away from the hand by this angle.
const THUMB_RAD: f32 = -0.75;
/// The edge in a seam is not wider than this.
const EDGE_MM: f32 = 4.5;
/// Half of the space between the two gloves.
const BETWEEN_MM: f32 = 38.0;

/// Folds the hand piece, then puts the strips and the thumb on it.
pub fn close_gloves(
    work: &ItemWork,
    job: &Job,
    others: &mut Vec<Vec<&Piece>>,
    group: &mut Vec<PieceDrawing>,
) {
    let Some(hand) = job.piece("trank") else { return };
    let mut drawn = stack(work, job, &[hand], hand);
    for piece in others.drain(..).flatten() {
        drawn.extend(stack(work, job, &[piece], piece));
    }
    let joins: Vec<_> = (job.seams().filter(|s| s.lines.len() == 2).flat_map(|s| &s.lines))
        .filter_map(|line| Some((vec![line_piece(line).to_string()], job.line(line)?)))
        .collect();
    drawn.iter_mut().for_each(|drawing| trim(drawing, &joins, EDGE_MM));
    let thick = drawn[0].view.thickness_mm;
    let above = 2.0 * (THUMB_FOLD_MM + thick) + 0.4 + thick;
    let half = v(hand.outline.0[0]).x.abs();
    let hand = ring(half, FOLD_MM, SIDE_MM, above);
    for drawing in &mut drawn {
        match drawing.id.as_str() {
            "trank" => drawing.extra.form.wrap(Isometry3d::IDENTITY, hand.clone()),
            "thumb" => thumb(job, drawing, &hand),
            _ => strip(job, drawing, &hand),
        }
        let aside = Isometry3d::from_translation(Vec3::X * -BETWEEN_MM);
        drawing.place = world(aside) * drawing.place;
    }
    *group = drawn;
    add_second(job, group);
}

/// The path of a piece that is folded at x = 0. The part at -x is above, and the fold is at the right.
fn ring(half: f32, fold_mm: f32, side_mm: f32, above: f32) -> Wrap {
    let flat = -PI * fold_mm / 2.0;
    let up = |y: f32| Vec3::Y * (above + y);
    let mut path = vec![Vec3::X * -half + up(side_mm)];
    path.extend((0..=8).map(|i| {
        let (sin, cos) = (i as f32 / 8.0 * PI).sin_cos();
        Vec3::X * (flat + fold_mm * sin) + up(fold_mm * (1.0 + cos))
    }));
    path.push(Vec3::X * -half + up(0.0));
    let length: f32 = path.windows(2).map(|p| p[0].distance(p[1])).sum();
    let upper = path[0].distance(path[1]) + PI * fold_mm / 2.0;
    Wrap::along(&path, [-upper, length - upper], |ahead| Vec3::new(-ahead.y, ahead.x, 0.0))
}

fn lines<'a>(job: &Job<'a>, id: &str) -> impl Iterator<Item = &'a [Line]> {
    let on = |lines: &&[Line]| lines.iter().any(|l| line_piece(l) == id);
    job.seams().map(|s| &s.lines[..]).filter(on).collect::<Vec<_>>().into_iter()
}

/// The strip goes down one finger and up the next finger. It is folded in, between the back and the
/// palm.
fn strip(job: &Job, drawing: &mut PieceDrawing, hand: &Wrap) {
    let seam = lines(job, &drawing.id).find(|lines| {
        let first = job.line(&lines[0]);
        lines.len() == 2 && first.is_some_and(|line| line[0].x < 0.0)
    });
    let Some([on_hand, on_strip]) = seam else { return };
    let (Some(on_hand), Some(on_strip)) = (job.line(on_hand), job.line(on_strip)) else { return };
    let thick = drawing.view.thickness_mm;
    let place = |p: Point| Vec3::from(hand.place(flat(p)).0.translation);
    let low = hand.place(Vec3::X * 60.0).0.translation.y;
    let middle = v(on_hand[on_hand.len() / 2]);
    let space = (place(on_hand[0]).y - low).max(0.4);
    let wide = on_strip.iter().map(|p| p.y.abs()).fold(1.0, f32::max);
    // The fold line is the centre line of the strip. Its grain is inside the fold.
    let lean = (space / (2.0 * wide)).clamp(0.0, 1.0).acos();
    let turn = Quat::from_mat3(&Mat3::from_cols(Vec3::NEG_Z, Vec3::Y, Vec3::X));
    let to_fold = Isometry3d::new(Vec3::Y * thick / 2.0, turn).inverse();
    drawing.extra.form.bend(Bend::new(to_fold, 2.0 * lean, 0.2, thick, -1.0, false));
    let upright = Isometry3d::from_rotation(Quat::from_rotation_x(-lean));

    let (length, own) = (path_length(&on_hand), path_length(&on_strip));
    let count = 48;
    let at = |i: usize| place(point_along(&on_hand, i as f32 / count as f32 * length));
    let mut stands = Vec::new();
    for i in 0..=count {
        let ahead = (at((i + 1).min(count)) - at(i.saturating_sub(1))) * Vec3::new(1.0, 0.0, 1.0);
        let x = ahead.normalize_or(Vec3::Z);
        // The grain looks to the slot.
        let out = x.cross(Vec3::Y);
        let to_slot = Vec3::new(middle.x - at(i).x, 0.0, 0.0);
        debug_assert!(i > 8 || out.dot(to_slot) > -1.0);
        let turn = Quat::from_mat3(&Mat3::from_cols(x, out, x.cross(out)));
        let on_own = point_along(&on_strip, i as f32 / count as f32 * own).x;
        let centre = at(i).with_y(low + space / 2.0);
        stands.push(Stand { x: on_own, at: centre, turn });
    }
    drawing.extra.form.wrap(upright, Wrap(stands));
    drawing.place = world(upright);
}

/// The thumb is folded at its centre line. Its round end is in the hole of the palm.
fn thumb(job: &Job, drawing: &mut PieceDrawing, hand: &Wrap) {
    let set = lines(job, "thumb").find(|lines| line_piece(&lines[0]) == "trank");
    let Some(hole) = set.and_then(|lines| job.line(&lines[0])) else { return };
    let half = drawing.view.outline.iter().map(|p| p.x).fold(0.0, f32::max);
    let low = drawing.view.outline.iter().map(|p| p.y).fold(0.0, f32::min);
    let ring = ring(half, THUMB_FOLD_MM, THUMB_FOLD_MM, drawing.view.thickness_mm);
    let centre = hole.iter().map(|p| v(*p)).sum::<Vec2>() / hole.len() as f32;
    let hole = Vec3::from(hand.place(Vec3::new(centre.x, 0.0, -centre.y)).0.translation);
    let end = Vec3::new(-half / 2.0, 0.0, -(low + half * 0.75));
    let turn = Isometry3d::from_rotation(Quat::from_rotation_y(THUMB_RAD));
    let place =
        Isometry3d::from_translation(hole.with_y(0.0)) * turn * Isometry3d::from_translation(-end);
    drawing.extra.form.wrap(Isometry3d::IDENTITY, ring);
    drawing.place = world(place);
}
