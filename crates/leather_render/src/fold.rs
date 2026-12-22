//! Finds the bend, the ring and the rivets of a folded item.

use bevy::prelude::*;
use craft::ItemWork;
use leather_core::ecs::{MM_TO_WORLD, to_world};
use leather_core::{Point, polygon_contains};
use leather_data::{Action, Fitting, Fold, Job};

use crate::arrange::{PieceDrawing, extent, is_done};
use crate::bend::Bend;
use crate::ring::{RADIUS_MM, WIRE_MM};

fn mm(place: Isometry3d) -> Isometry3d {
    Isometry3d::new(Vec3::from(place.translation) / MM_TO_WORLD, place.rotation)
}

fn world(place: Isometry3d) -> Isometry3d {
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

/// Bends all pieces of the group around a fold that is complete. Gives the ring in the fold.
///
/// The work after the fold must be on one flat side. Then this side stays at its place, and the
/// targets stay correct. If not, there is no bend until the item is complete.
pub fn bend_group(work: &ItemWork, job: &Job, group: &mut [PieceDrawing]) -> Vec<Isometry3d> {
    for fold in job.folds() {
        let fold_step = |a: &Action| matches!(a, Action::Fold { fold: id } if *id == fold.id);
        let mut steps = job.steps().skip_while(|s| !fold_step(&s.action));
        let done = steps.next().is_some_and(|s| is_done(work, s));
        let Some(folded) = group.iter().find(|d| d.id == fold.piece).filter(|_| done) else {
            continue;
        };
        let to_fold = fold_space(fold, folded.view.thickness_mm) * mm(folded.place).inverse();
        let across = |p: Vec3| (to_fold * p).x;

        let mut sides = Vec::new();
        let mut possible = true;
        for step in steps.filter(|s| work.step().is_some() && !is_done(work, s)) {
            let Action::SetHardware { fittings } = &step.action else {
                possible = false;
                break;
            };
            let named = fittings.iter().filter_map(|id| job.fittings().find(|f| f.id == *id));
            let holes = named.filter_map(|f| hole_place(job, group, f.holes.first()?));
            sides.extend(holes.map(across));
        }
        possible &= sides.iter().all(|s| *s < 0.0) || sides.iter().all(|s| *s > 0.0);
        if !possible {
            continue;
        }
        // The letters stay on top.
        let letters = job.steps().find_map(|s| match &s.action {
            Action::Stamp { piece, at, .. } if is_done(work, s) => {
                let drawing = group.iter().find(|d| d.id == *piece)?;
                Some(across(drawing.place * to_world(point(*at), 0.0) / MM_TO_WORLD))
            }
            _ => None,
        });
        let keep = sides.first().copied().or(letters).unwrap_or(-1.0).signum();
        // A rivet through the two sides closes the loop.
        let closed = job.fittings().any(|f| {
            let holes = f.holes.iter().filter_map(|h| hole_place(job, group, h)).map(across);
            let holes: Vec<f32> = holes.collect();
            holes.iter().any(|s| *s < 0.0) && holes.iter().any(|s| *s > 0.0)
        });
        let thickness_mm = folded.view.thickness_mm;
        let bend_from = |to_fold| {
            let angle = fold.angle_deg.abs().to_radians();
            Bend::new(to_fold, angle, fold.radius_mm, thickness_mm, keep, closed)
        };
        let on_bench = bend_from(to_fold);
        for drawing in group.iter_mut() {
            let bend = bend_from(to_fold * mm(drawing.place));
            let sides = drawing.view.outline.iter();
            let moves = |p: &Point| bend.across(Vec2::new(p.x, p.y)) * keep < 0.0;
            if sides.clone().any(moves) {
                drawing.extra.bend = Some(bend);
            }
            drawing.view.dabs.retain(|d| d.0 != leather_data::StepKind::Fold);
        }
        let in_fold = |f: &&Fitting| {
            f.on.as_ref() == Some(&fold.piece)
                && f.hardware == "split_ring_25"
                && f.at.is_some_and(|at| {
                    fold_space(fold, 0.0)
                        .transform_point(to_world(point(at), 0.0) / MM_TO_WORLD)
                        .x
                        .abs()
                        < 1.0
                })
        };
        return job
            .fittings()
            .filter(in_fold)
            .map(|_| world(on_bench.from_fold(ring_place(fold, thickness_mm, keep))))
            .collect();
    }
    Vec::new()
}

/// From the piece to the space of the fold.
fn fold_space(fold: &Fold, thickness_mm: f32) -> Isometry3d {
    let [a, b] = fold.line.map(|p| to_world(point(p), thickness_mm / 2.0) / MM_TO_WORLD);
    let y = if fold.angle_deg > 0.0 { Vec3::Y } else { Vec3::NEG_Y };
    let z = (b - a).normalize_or(Vec3::Z);
    let turn = Quat::from_mat3(&Mat3::from_cols(y.cross(z), y, z));
    Isometry3d::new((a + b) / 2.0, turn).inverse()
}

/// The wire goes through the loop. The far side of the ring lies down on the bench.
fn ring_place(fold: &Fold, thickness_mm: f32, keep: f32) -> Isometry3d {
    let wire = Vec3::Y * (thickness_mm / 2.0 + fold.radius_mm);
    let outside = fold.radius_mm + thickness_mm;
    let down = ((outside - WIRE_MM) / (2.0 * RADIUS_MM)).clamp(0.0, 0.8).asin();
    let stands = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
    Isometry3d::new(wire, Quat::from_rotation_z(-keep * down))
        * Isometry3d::new(Vec3::NEG_Y * RADIUS_MM, stands)
}

/// The caps of the rivets that are in the leather, on the bench. Each rivet has two caps: +y of a
/// cap goes out of the leather.
pub fn rivets(work: &ItemWork, job: &Job, group: &[PieceDrawing]) -> Vec<Isometry3d> {
    let mut result = Vec::new();
    for step in job.steps() {
        let Action::SetHardware { fittings } = &step.action else { continue };
        let is_current = work.step().is_some_and(|s| s.id == step.id);
        let count = if is_done(work, step) {
            usize::MAX
        } else if is_current {
            // One hit sets one rivet.
            let with_holes = fittings.iter().filter_map(|id| job.fittings().find(|f| f.id == *id));
            let all = with_holes.filter(|f| !f.holes.is_empty()).count();
            (work.progress() * all as f32).round() as usize
        } else {
            0
        };
        let named = fittings.iter().filter_map(|id| job.fittings().find(|f| f.id == *id));
        for fitting in named.filter(|f| !f.holes.is_empty()).take(count) {
            caps(job, group, fitting, &mut result);
        }
    }
    result
}

fn caps(job: &Job, group: &[PieceDrawing], fitting: &Fitting, caps: &mut Vec<Isometry3d>) {
    let mut places: Vec<Vec3> = Vec::new();
    for at in fitting.holes.iter().filter_map(|h| hole_place(job, group, h)) {
        if places.iter().all(|p| p.xz().distance(at.xz()) > 1.0) {
            places.push(at);
        }
    }
    let fold =
        group.iter().find(|d| d.extra.bend.is_some() && job.folds().any(|f| f.piece == d.id));
    for at in &places {
        let inside = group.iter().filter(|d| {
            let p = d.place.inverse() * (*at * MM_TO_WORLD) / MM_TO_WORLD;
            polygon_contains(&d.view.outline, Point { x: p.x, y: -p.z })
        });
        let (low, high) = inside
            .map(extent)
            .fold((f32::INFINITY, f32::NEG_INFINITY), |a, b| (a.0.min(b.0), a.1.max(b.1)));
        if low > high {
            continue;
        }
        let over = Quat::from_rotation_x(std::f32::consts::PI);
        let top = Isometry3d::new(Vec3::new(at.x, high, at.z), Quat::IDENTITY);
        let bottom = Isometry3d::new(Vec3::new(at.x, low, at.z), over);
        let (Some(folded), true) = (fold, places.len() > 1) else {
            caps.extend([world(top), world(bottom)]);
            continue;
        };
        // The rivet goes through the two sides of the fold: a cap on the outer side of each.
        let Some(bend) = &folded.extra.bend else { continue };
        let grain_out = job.folds().any(|f| f.piece == folded.id && f.angle_deg < 0.0);
        let place = mm(folded.place);
        let up = (place.rotation * Vec3::Y).y > 0.0;
        let cap = if grain_out == up { top } else { bottom };
        let local = place.inverse() * cap;
        let moved = bend.place(Vec3::from(local.translation)).0;
        caps.push(world(
            place * Isometry3d::new(moved.translation, moved.rotation * local.rotation),
        ));
    }
}
