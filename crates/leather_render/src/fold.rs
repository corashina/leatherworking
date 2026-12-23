//! Finds the bend, the ring and the rivets of a folded item.

use std::f32::consts::PI;

use bevy::prelude::*;
use craft::ItemWork;
use leather_core::ecs::{MM_TO_WORLD, to_world};
use leather_core::{Point, polygon_contains};
use leather_data::{Action, Fitting, Fold, Job, shape::bounds};

use crate::arrange::{PieceDrawing, is_done};
use crate::assembly::line_piece;
use crate::bend::{Bend, NECK_MM};
use crate::hardware::{Fitted, hangs_in_fold};
use crate::ring::{WIRE_MM, ring_radius_mm};
use crate::shaped::{flat_lace, is_lace};

/// The radius where a flap starts to hang down.
const HANG_MM: f32 = 25.0;
/// A loop with a split ring is longer, because the wire is deep in it.
const RING_NECK_MM: f32 = 8.0;
/// The space between a closed flap and the front, on each side of the middle.
const FLAP_GAP_MM: f32 = 0.3;

/// The flap of a flat item. The other folds of 180 degrees close on the piece itself.
pub fn is_flap(fold: &Fold) -> bool {
    fold.id == "flap" && fold.angle_deg.abs() > 170.0
}

pub fn mm(place: Isometry3d) -> Isometry3d {
    Isometry3d::new(Vec3::from(place.translation) / MM_TO_WORLD, place.rotation)
}

pub fn world(place: Isometry3d) -> Isometry3d {
    Isometry3d::new(Vec3::from(place.translation) * MM_TO_WORLD, place.rotation)
}

fn point([x, y]: [f32; 2]) -> Point {
    Point { x, y }
}

/// `piece.hole` on the bench before the fold, in mm.
fn hole_place(job: &Job, group: &[PieceDrawing], name: &str) -> Option<Vec3> {
    let (piece, hole) = name.split_once('.')?;
    let hole = job.piece(piece)?.holes.iter().find(|h| h.id == hole)?;
    let drawing = group.iter().find(|d| d.id == piece)?;
    Some(drawing.place * to_world(point(hole.at), 0.0) / MM_TO_WORLD)
}

/// The folds of this group that are complete, with the space of each fold on the bench.
fn done_folds<'a>(
    work: &ItemWork,
    job: &Job<'a>,
    group: &[PieceDrawing],
) -> Vec<(&'a Fold, Isometry3d, f32)> {
    let folds = job.folds().filter_map(|fold| {
        let folded = group.iter().find(|d| d.id == fold.piece)?;
        let fold_step = |a: &Action| matches!(a, Action::Fold { fold: id } if *id == fold.id);
        let step = job.steps().find(|s| fold_step(&s.action))?;
        let thickness_mm = folded.view.thickness_mm;
        let to_fold = fold_space(fold, thickness_mm) * mm(folded.place).inverse();
        is_done(work, step).then_some((fold, to_fold, thickness_mm))
    });
    folds.collect()
}

/// The side of the fold that must stay flat for the work that comes later, -1.0 or 1.0.
/// `None`: later work is on the two sides, so the piece must stay flat.
fn side_to_keep(
    work: &ItemWork,
    job: &Job,
    group: &[PieceDrawing],
    fold: &Fold,
    across: &impl Fn(Vec3) -> f32,
) -> Option<f32> {
    let fold_step = |a: &Action| matches!(a, Action::Fold { fold: id } if *id == fold.id);
    let steps = job.steps().skip_while(|s| !fold_step(&s.action));
    let mut sides = Vec::new();
    for step in steps.filter(|s| work.step().is_some() && !is_done(work, s)) {
        let Action::SetHardware { fittings } = &step.action else {
            // The work on other pieces does not need this side.
            let current = work.step().is_some_and(|s| s.id == step.id);
            let here = |id: &str| group.iter().any(|d| d.id == id);
            if current && work.active_piece().is_some_and(|id| !here(id)) {
                continue;
            }
            return None;
        };
        let named = fittings.iter().filter_map(|id| job.fittings().find(|f| f.id == *id));
        let holes = named.filter_map(|f| hole_place(job, group, f.holes.first()?));
        sides.extend(holes.map(across));
    }
    let one_side = sides.iter().all(|s| *s < 0.0) || sides.iter().all(|s| *s > 0.0);
    one_side.then(|| sides.first().map_or(0.0, |s| s.signum()))
}

/// Bends all pieces of the group around each fold that is complete. Gives the hardware in the
/// folds and on the pieces.
///
/// The work after the fold must be on one flat side. Then this side stays at its place, and the
/// targets stay correct. If not, there is no bend until the item is complete.
/// `keep`: this place stays flat, whatever comes later.
pub fn fold_group(
    work: &ItemWork,
    job: &Job,
    group: &mut [PieceDrawing],
    keep: Option<Point>,
) -> Vec<Fitted> {
    let folds = done_folds(work, job, group);
    let many = folds.len() > 1;
    let book = many.then(|| cover_side(work, job, group, &folds)).flatten();
    let mut bends = Vec::new();
    for (fold, to_fold, thickness_mm) in folds {
        let across = |p: Vec3| (to_fold * p).x;
        let side = match keep {
            None if book.is_some() => across(book.unwrap_or_default()),
            Some(p) => across(Vec3::new(p.x, 0.0, -p.y)),
            None => {
                let Some(side) = side_to_keep(work, job, group, fold, &across) else { continue };
                // The letters stay on top.
                let letters = || {
                    job.steps().find_map(|s| match &s.action {
                        Action::Stamp { piece, at, .. } if is_done(work, s) => {
                            let drawing = group.iter().find(|d| d.id == *piece)?;
                            let at = drawing.place * to_world(point(*at), 0.0) / MM_TO_WORLD;
                            Some(across(at))
                        }
                        _ => None,
                    })
                };
                // With folds at the two ends, the middle stays.
                let middle = across(Vec3::ZERO);
                match side {
                    // A flap turns onto the front.
                    0.0 if (many || is_flap(fold)) && middle.abs() > 1.0 => middle,
                    // The long part of a strap stays, and its end turns over.
                    0.0 => letters().unwrap_or(if middle.abs() > 20.0 { middle } else { -1.0 }),
                    side => side,
                }
            }
        };
        bends.push((fold, to_fold, thickness_mm, side));
    }
    // The fold that is farthest from the flat side comes first.
    bends.sort_by(|a, b| b.3.abs().total_cmp(&a.3.abs()));
    let mut fitted = Vec::new();
    for (i, (fold, to_fold, thickness_mm, side)) in bends.iter().enumerate() {
        let (keep, thickness_mm) = (if *side < 0.0 { -1.0 } else { 1.0 }, *thickness_mm);
        let across = |p: Vec3| (*to_fold * p).x;
        // A rivet through the two sides closes the loop. Hardware in the fold does also.
        let closed = job.fittings().any(|f| {
            let holes = f.holes.iter().filter_map(|h| hole_place(job, group, h)).map(across);
            let holes: Vec<f32> = holes.collect();
            holes.iter().any(|s| *s < 0.0) && holes.iter().any(|s| *s > 0.0)
        });
        let hanging: Vec<&Fitting> = job.fittings().filter(|f| hangs_in(f, fold)).collect();
        // The end of a flap lies on the pocket at the front.
        let lean = if i == 0 && bends.len() > 1 { flap_lean(job, fold) } else { None };
        let radius_mm = if is_flap(fold) {
            // The flap lies on all pieces of the front.
            let tops = group.iter().flat_map(|d| {
                let place = *to_fold * mm(d.place);
                [0.0, d.view.thickness_mm].map(|y| place.transform_point(Vec3::Y * y).y)
            });
            (tops.fold(0.0, f32::max) - thickness_mm / 2.0) / 2.0 + FLAP_GAP_MM
        } else {
            fold.radius_mm
        };
        let bend_from = |to_fold| {
            let angle = fold.angle_deg.abs().to_radians() - lean.map_or(0.0, |l| l.1);
            let closed = !is_flap(fold) && (closed || !hanging.is_empty());
            let has_ring = hanging.iter().any(|f| ring_radius_mm(&f.hardware).is_some());
            let neck_mm = closed.then_some(if has_ring { RING_NECK_MM } else { NECK_MM });
            Bend::new(to_fold, angle, radius_mm, thickness_mm, keep, neck_mm)
        };
        let on_bench = bend_from(*to_fold);
        for drawing in group.iter_mut() {
            let bend = bend_from(*to_fold * mm(drawing.place));
            // Below the top of the pocket, the flap hangs down.
            if let Some((down_mm, lean)) = lean {
                let to_line = Isometry3d::from_translation(Vec3::X * keep * down_mm);
                let to_line = to_line * *to_fold * mm(drawing.place);
                let hang = Bend::new(to_line, lean, HANG_MM, thickness_mm, keep, None);
                let moves = |p: &Point| hang.across(Vec2::new(p.x, p.y)) * keep < 0.0;
                if drawing.view.outline.iter().any(moves) {
                    drawing.extra.form.bend(hang);
                }
            }
            let moves = |p: &Point| bend.across(Vec2::new(p.x, p.y)) * keep < 0.0;
            if drawing.view.outline.iter().any(moves) {
                drawing.extra.form.bend(bend);
            }
            drawing.view.dabs.retain(|d| d.0 != leather_data::StepKind::Fold);
        }
        for fitting in hanging {
            let mut place = if let Some(ring_mm) = ring_radius_mm(&fitting.hardware) {
                ring_place(fold, ring_mm, thickness_mm, keep)
            } else {
                hang_place(fold, thickness_mm, keep)
            };
            place = on_bench.from_fold(place);
            // The next folds also move this part.
            for (fold, to_fold, thickness_mm, side) in &bends[i + 1..] {
                let keep = if *side < 0.0 { -1.0 } else { 1.0 };
                let angle = fold.angle_deg.abs().to_radians();
                let next = Bend::new(*to_fold, angle, fold.radius_mm, *thickness_mm, keep, None);
                let moved = next.place(place.translation.into()).0;
                place = Isometry3d::new(moved.translation, moved.rotation * place.rotation);
            }
            fitted.push(Fitted::hardware(&fitting.hardware, world(place)));
        }
    }
    fitted
}

/// A cover of a book has two folds near to each other. This place on its front stays flat, with the
/// letters on top.
fn cover_side(
    work: &ItemWork,
    job: &Job,
    group: &[PieceDrawing],
    folds: &[(&Fold, Isometry3d, f32)],
) -> Option<Vec3> {
    const SPINE_MM: f32 = 40.0;
    let quarter = |f: &&(&Fold, Isometry3d, f32)| (f.0.angle_deg.abs() - 90.0).abs() < 1.0;
    let quarters: Vec<_> = folds.iter().filter(quarter).collect();
    let [(a, to_a, _), (b, to_b, _)] = quarters[..] else { return None };
    let [from, to] = [to_a, to_b].map(|to| Vec3::from(to.inverse().translation));
    if work.step().is_some() || a.piece != b.piece || from.distance(to) > SPINE_MM {
        return None;
    }
    let letters = job.steps().find_map(|s| match &s.action {
        Action::Stamp { piece, at, .. } if is_done(work, s) => {
            let drawing = group.iter().find(|d| d.id == *piece)?;
            Some(drawing.place * to_world(point(*at), 0.0) / MM_TO_WORLD)
        }
        _ => None,
    });
    Some(letters.unwrap_or(from + (from - to).normalize_or(Vec3::X) * 100.0))
}

/// A flap lies on a pocket: how far down it touches the pocket, and how much it leans until there.
fn flap_lean(job: &Job, fold: &Fold) -> Option<(f32, f32)> {
    let joins = || {
        job.steps().filter_map(|s| match &s.action {
            Action::JoinPanel { panel, to } => Some((panel, to)),
            _ => None,
        })
    };
    // The side panel joins the piece with the flap to the front. The other panel on the front is
    // the side of a pocket.
    let side = joins().find(|(_, to)| **to == fold.piece).map(|j| j.0);
    let front = joins().find(|(panel, to)| Some(*panel) == side && **to != fold.piece).map(|j| j.1);
    let pocket = joins().find(|(panel, to)| Some(*panel) != side && Some(*to) == front);
    let (Some((pocket, front)), true) = (pocket, (fold.angle_deg.abs() - 90.0).abs() < 1.0) else {
        return None;
    };
    let front = job.piece(front)?;
    let folds = job.folds().filter(|f| f.piece == *pocket).map(|f| f.line[0][1].abs());
    // The lining of the flap lies between the flap and the pocket. The flap also bends at the edge
    // of the pocket, so the lining needs its space two times.
    let lining = job.steps().find_map(|s| match &s.action {
        Action::AddLining { piece, lining, .. } if *piece == fold.piece => job.piece(lining),
        _ => None,
    });
    let layers = 3.0 * job.thickness_mm(front) + 2.0 * lining.map_or(0.0, |l| job.thickness_mm(l));
    let deep = 2.0 * folds.fold(0.0, f32::max) + layers + 4.0 * FLAP_GAP_MM;
    let lines = job.seams().filter(|s| s.lines.iter().any(|l| line_piece(l) == pocket));
    let on_front = lines
        .flat_map(|s| &s.lines)
        .filter(|l| line_piece(l) == front.id)
        .filter_map(|l| job.line(l))
        .flatten();
    let top = on_front.map(|p| p.y).fold(f32::NEG_INFINITY, f32::max);
    // The pocket goes up above the end of its seam.
    let face = joins().find(|(panel, to)| *panel == pocket && **to != front.id)?.1;
    let seams = job.seams().flat_map(|s| &s.lines).filter(|l| line_piece(l) == face);
    let ends = seams.filter_map(|l| job.line(l)).flatten();
    let end = ends.map(|p| p.y).fold(f32::NEG_INFINITY, f32::max);
    let over = bounds(&job.piece(face)?.outline.0).1.y - end;
    let (_, high) = bounds(&front.outline.0);
    let down = Vec2::new(deep, (high.y - top - over).max(1.0));
    Some((down.length() + fold.radius_mm, down.x.atan2(down.y)))
}

/// True when the part hangs in the loop of this fold.
fn hangs_in(fitting: &Fitting, fold: &Fold) -> bool {
    fitting.on.as_ref() == Some(&fold.piece)
        && hangs_in_fold(&fitting.hardware)
        && fold.angle_deg.abs() > 170.0
        && fitting.at.is_some_and(|at| {
            let at = to_world(point(at), 0.0) / MM_TO_WORLD;
            fold_space(fold, 0.0).transform_point(at).x.abs() < 1.0
        })
}

/// The bar goes through the loop. The part goes away from the strap, and its front is on the grain
/// side of the part that stays flat.
fn hang_place(fold: &Fold, thickness_mm: f32, keep: f32) -> Isometry3d {
    let bar = Vec3::Y * (thickness_mm / 2.0 + fold.radius_mm);
    let (x, y) = (Vec3::NEG_Y, Vec3::X * keep);
    Isometry3d::new(bar, Quat::from_mat3(&Mat3::from_cols(x, y, x.cross(y))))
}

/// From the piece to the space of the fold.
pub fn fold_space(fold: &Fold, thickness_mm: f32) -> Isometry3d {
    let [a, b] = fold.line.map(|p| to_world(point(p), thickness_mm / 2.0) / MM_TO_WORLD);
    let y = if fold.angle_deg > 0.0 { Vec3::Y } else { Vec3::NEG_Y };
    let z = (b - a).normalize_or(Vec3::Z);
    let turn = Quat::from_mat3(&Mat3::from_cols(y.cross(z), y, z));
    Isometry3d::new((a + b) / 2.0, turn).inverse()
}

/// The wire goes through the loop. The far side of the ring lies down on the bench.
fn ring_place(fold: &Fold, ring_mm: f32, thickness_mm: f32, keep: f32) -> Isometry3d {
    // The wire is round, so it touches the loop at the two edges of the strap. In the middle of
    // the strap it is deeper in the loop.
    let [a, b] = fold.line.map(Vec2::from);
    let half = (a.distance(b) / 2.0).min(ring_mm * 0.95);
    let round = ring_mm - (ring_mm * ring_mm - half * half).sqrt();
    let at_edges = (thickness_mm + WIRE_MM) / 2.0 + 0.2;
    let wire = Vec3::Y * (thickness_mm / 2.0 + fold.radius_mm).max(at_edges + round);
    let outside = fold.radius_mm + thickness_mm;
    let down = ((outside - WIRE_MM) / (2.0 * ring_mm)).clamp(0.0, 0.8).asin();
    let stands = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
    Isometry3d::new(wire, Quat::from_rotation_z(-keep * down))
        * Isometry3d::new(Vec3::NEG_Y * ring_mm, stands)
}

/// The hardware on the leather: the caps of the rivets and snaps, and the parts without holes.
/// A rivet has two caps: +y of a cap goes out of the leather.
pub fn on_leather(work: &ItemWork, job: &Job, group: &[PieceDrawing]) -> Vec<Fitted> {
    let mut result = Vec::new();
    for step in job.steps() {
        let Action::SetHardware { fittings } = &step.action else { continue };
        let named: Vec<&Fitting> =
            fittings.iter().filter_map(|id| job.fittings().find(|f| f.id == *id)).collect();
        // One hit sets one part. The parts without holes need no hit when others have holes.
        let holes = named.iter().filter(|f| !f.holes.is_empty()).count();
        let all = if holes > 0 { holes } else { named.len() };
        let is_current = work.step().is_some_and(|s| s.id == step.id);
        let count = if is_done(work, step) {
            usize::MAX
        } else if is_current {
            (work.progress() * all as f32).round() as usize
        } else {
            0
        };
        // The lace of a finished item has the form of the item.
        for fitting in named.iter().filter(|f| is_lace(f) && work.step().is_some()) {
            let part = if is_done(work, step) { 1.0 } else { work.progress() };
            let count = if is_current || part == 1.0 {
                (part * fitting.holes.len() as f32).round() as usize
            } else {
                0
            };
            result.extend(flat_lace(job, fitting, group, count));
        }
        for fitting in named.iter().filter(|f| !f.holes.is_empty() && !is_lace(f)).take(count) {
            caps(job, group, fitting, &mut result);
        }
        let first = if holes > 0 && count < usize::MAX { 0 } else { count };
        for fitting in named.iter().filter(|f| f.holes.is_empty()).take(first) {
            let in_fold = job.folds().any(|fold| hangs_in(fitting, fold));
            let (Some(on), Some(at)) = (&fitting.on, fitting.at) else { continue };
            let Some(drawing) = group.iter().find(|d| d.id == *on).filter(|_| !in_fold) else {
                continue;
            };
            let at = Vec3::new(at[0], drawing.view.thickness_mm, -at[1]);
            let place = drawing.extra.form.place(at).0;
            result.push(Fitted::hardware(&fitting.hardware, drawing.place * world(place)));
        }
    }
    result
}

fn caps(job: &Job, group: &[PieceDrawing], fitting: &Fitting, caps: &mut Vec<Fitted>) {
    let mut add = |place: Isometry3d| caps.push(Fitted::hardware(&fitting.hardware, place));
    // One place for each layer that the part goes through.
    let mut ends: Vec<(Vec3, Vec3)> = Vec::new();
    for name in &fitting.holes {
        let Some((id, hole)) = name.split_once('.') else { continue };
        let Some(hole) = job.piece(id).and_then(|p| p.holes.iter().find(|h| h.id == hole)) else {
            continue;
        };
        let Some(drawing) = group.iter().find(|d| d.id == id) else { continue };
        let place = |height: f32| {
            let p = Vec3::new(hole.at[0], height, -hole.at[1]);
            let place = mm(drawing.place) * drawing.extra.form.place(p).0;
            (Vec3::from(place.translation), place.rotation * Vec3::Y)
        };
        let (top, up) = place(drawing.view.thickness_mm);
        ends.push((top, up));
        ends.push((place(0.0).0, -up));
    }
    let Some((start, axis)) = ends.first().copied() else { return };
    // Layers without a hole in the data are also below the caps.
    let more: Vec<_> = group
        .iter()
        .filter(|d| {
            let p = mm(d.place).inverse() * start;
            d.extra.form.is_flat() && polygon_contains(&d.view.outline, Point { x: p.x, y: -p.z })
        })
        .filter(|d| (d.place.rotation * Vec3::Y).dot(axis).abs() > 0.99)
        .flat_map(|d| {
            let p = mm(d.place).inverse() * start;
            let end = |mm_high: f32| mm(d.place) * Vec3::new(p.x, mm_high, p.z);
            let up = d.place.rotation * Vec3::Y;
            [(end(d.view.thickness_mm), up), (end(0.0), -up)]
        })
        .filter(|(p, _)| (*p - start).reject_from(axis).length() < 1.0)
        .collect();
    ends.extend(more);
    // The two outer surfaces hold the caps.
    let along = |p: &(Vec3, Vec3)| (p.0 - start).dot(axis);
    let far = |sign: f32| {
        ends.iter().max_by(|a, b| (along(a) * sign).total_cmp(&(along(b) * sign))).map(|p| p.0)
    };
    for (sign, end) in [(1.0, far(1.0)), (-1.0, far(-1.0))] {
        // `from_rotation_arc` is not exact when the cap looks almost straight down.
        let up = axis.normalize_or(Vec3::Y) * sign;
        let turn = if up.y < -0.999 {
            Quat::from_rotation_x(PI)
        } else {
            Quat::from_rotation_arc(Vec3::Y, up)
        };
        add(world(Isometry3d::new(end.unwrap_or(start), turn)));
    }
}

#[cfg(test)]
mod tests {
    use craft::robot::{Player, finish};

    use super::*;
    use crate::finished;

    /// The space between the pocket and the flap in front of it, at each place of the pocket edge.
    fn space_behind_flap(leather: &str) -> Vec<f32> {
        let mut work = ItemWork::start("satchel", leather, "AB").unwrap();
        finish(&mut work, &Player::PERFECT);
        let done = finished(&work).item;
        let on = |id: &str, places: &[Point]| -> Vec<Vec3> {
            let piece = done.pieces.iter().find(|p| p.id == id).unwrap();
            let sides = [0.0, piece.view.thickness_mm];
            let place = |p| mm(piece.place) * Vec3::from(piece.extra.form.place(p).0.translation);
            places
                .iter()
                .flat_map(|p| sides.map(|mm| Vec3::new(p.x, mm, -p.y)))
                .map(place)
                .collect()
        };
        let line = |y: f32| (-13..=13).map(move |i| Point { x: i as f32 * 10.0, y });
        let flap: Vec<Point> = (200..510).flat_map(|i| line(i as f32 / 2.0)).collect();
        let flap = [on("back", &flap), on("back_lining", &flap)].concat();
        let edge: Vec<Point> = (0..12).flat_map(|i| line(85.0 - i as f32 * 4.0)).collect();
        let space = |p: &Vec3| {
            let near = flap.iter().filter(|q| (q.y - p.y).abs() < 0.6 && (q.x - p.x).abs() < 6.0);
            near.map(|q| q.z - p.z).fold(f32::INFINITY, f32::min)
        };
        on("pocket", &edge).iter().map(space).filter(|space| space.is_finite()).collect()
    }

    #[test]
    fn the_pocket_does_not_come_through_the_flap() {
        for leather in ["veg_tan", "pull_up", "water_buffalo"] {
            let spaces = space_behind_flap(leather);
            assert!(!spaces.is_empty());
            let least = spaces.into_iter().fold(f32::INFINITY, f32::min);
            assert!((0.3..2.5).contains(&least), "{leather}: {least} mm");
        }
    }
}
