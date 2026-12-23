//! The closed form of items that are not a stack and not a bag with side panels: a braid on a ring,
//! a round cover, and a box that was turned out. All lengths are in mm.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::prelude::*;
use craft::ItemWork;
use leather_core::ecs::MM_TO_WORLD;
use leather_core::{Point, distance_to_path};
use leather_data::{Action, Fold, Job, Line, Step, StitchKind};

use crate::arrange::{PieceDrawing, is_done};
use crate::assembly::line_piece;
use crate::bend::Bend;
use crate::fold::{fold_space, mm};
use crate::form::{Cone, Stand, Wrap};
use crate::hardware::{Fitted, What};
use crate::ring::{WIRE_MM, ring_radius_mm};

/// A strand of a braid is this much longer than the braid. `craft` uses the same number.
const LONGER: f32 = 1.6;
/// The loose ends below the knot.
const ENDS_MM: f32 = 15.0;
/// The radius of the soft corners of a box.
const CORNER_MM: f32 = 3.0;

/// The steps that make a braid of strands. A knot around it has one strand.
fn braid_steps<'a>(job: &'a Job) -> impl Iterator<Item = (&'a Step, &'a [String])> + 'a {
    job.steps().filter_map(|step| match &step.action {
        Action::Braid { pieces, .. } => Some((step, pieces.as_slice())),
        _ => None,
    })
}

/// The pieces that a braid joins now.
pub fn braided(work: &ItemWork, job: &Job) -> Vec<String> {
    let is_current = |step: &Step| work.step().is_some_and(|s| s.id == step.id);
    let joined = braid_steps(job).filter(|(step, pieces)| {
        // The player ties the knot on the bench. Then it goes on the braid.
        is_done(work, step) || (is_current(step) && pieces.len() > 1)
    });
    joined.flat_map(|(_, pieces)| pieces).cloned().collect()
}

/// Braids the strands from the ring to the right. The rest of each strand lies on the bench.
pub fn braid(work: &ItemWork, job: &Job, group: &mut [PieceDrawing], fitted: &mut [Fitted]) {
    let names = braided(work, job);
    let Some((step, strands)) = braid_steps(job).find(|(_, pieces)| pieces.len() > 1) else {
        return;
    };
    if !names.contains(&strands[0]) || !group.iter().any(|d| d.id == strands[0]) {
        return;
    }
    let part = if is_done(work, step) { 1.0 } else { work.progress() };
    let half =
        |drawing: &PieceDrawing| drawing.view.outline.iter().map(|p| p.x.abs()).fold(0.0, f32::max);
    let base = group.iter().find(|d| d.id == strands[0]).map(|d| (mm(d.place), half(d)));
    let Some((base, long)) = base else { return };
    let braid_mm = (long - ENDS_MM) / LONGER;
    let mut thick = 1.0;
    for drawing in group.iter_mut() {
        let is_knot = !strands.contains(&drawing.id);
        if is_knot && !names.contains(&drawing.id) {
            continue;
        }
        let wrap = if is_knot {
            knot(half(drawing), braid_mm, thick)
        } else {
            thick = drawing.view.thickness_mm;
            strand(drawing.id == strands[0], half(drawing), braid_mm, braid_mm * part, thick)
        };
        drawing.place = crate::fold::world(base);
        drawing.extra.form = default();
        drawing.extra.form.wrap(Isometry3d::IDENTITY, wrap);
    }
    // The wire of the ring goes through the loop at the start.
    for ring in fitted.iter_mut() {
        if let What::Hardware(id) = &ring.what
            && let Some(radius_mm) = ring_radius_mm(id)
        {
            let wire = Vec3::NEG_X * (radius_mm + WIRE_MM / 2.0);
            ring.place = crate::fold::world(base * Isometry3d::from_translation(wire));
        }
    }
}

/// The path of one strand. Its centre is in the ring, and its two halves are in the braid.
/// The two halves turn the same way. The other strand turns the other way.
fn strand(first: bool, half: f32, braid_mm: f32, done_mm: f32, thick: f32) -> Wrap {
    const STEP_MM: f32 = 1.2;
    let (under, over) = (WIRE_MM / 2.0 + 0.2, WIRE_MM / 2.0 + 0.3 + thick);
    let (mean, wave) = ((under + over) / 2.0, (over - under) / 2.0);
    // This turn makes the strand longer than the braid by the correct part.
    let turn = (LONGER * LONGER - 1.0).sqrt() / (mean + thick / 2.0);
    let sign = if first { 1.0 } else { -1.0 };
    let radius = |x: f32| mean + sign * wave * (2.0 * turn * x).cos();
    let half_path = |side: f32| -> Vec<(Vec3, Vec3)> {
        let start = radius(0.0);
        let mut path: Vec<(Vec3, Vec3)> = Vec::new();
        // Around the wire of the ring.
        for i in 0..6 {
            let a = FRAC_PI_2 * i as f32 / 6.0;
            let out = Vec3::new(-a.cos(), side * a.sin(), 0.0);
            path.push((out * start, out));
        }
        let steps = (done_mm / STEP_MM) as usize;
        for i in 0..=steps {
            let x = i as f32 * STEP_MM;
            let (sin, cos) = (sign * turn * x).sin_cos();
            let out = Vec3::new(0.0, side * cos, side * sin);
            path.push((Vec3::X * x + out * radius(x), out));
        }
        // The rest is loose: it goes to its own side.
        let (at, out) = path[path.len() - 1];
        let apart = if first { side * 5.0 } else { side * 13.0 };
        let left = (half - LONGER * done_mm).max(1.0);
        let spread = (1.0 - done_mm / braid_mm.max(1.0)).clamp(0.3, 1.0);
        for i in 1..=20 {
            let s = i as f32 / 20.0;
            let soft = s * s * (3.0 - 2.0 * s);
            let to = Vec3::new(at.x + left * s, -mean, apart * spread);
            let y = at.y + (to.y - at.y) * (3.0 * s).min(1.0);
            path.push((
                Vec3::new(to.x, y, at.z + (to.z - at.z) * soft),
                out.lerp(Vec3::Y, (4.0 * s).min(1.0)).normalize_or(Vec3::Y),
            ));
        }
        path
    };
    let mut path = half_path(-1.0);
    path.reverse();
    let middle = path.len() - 1;
    path.extend(half_path(1.0).into_iter().skip(1));
    stands(&path, middle, 0.0)
}

/// A ring knot: the strand goes around the braid and waves from side to side.
fn knot(half: f32, braid_mm: f32, thick: f32) -> Wrap {
    const TURNS: f32 = 5.0;
    const WAVES: f32 = 4.0;
    const STEPS: usize = 160;
    let inside = WIRE_MM / 2.0 + 0.5 + 2.0 * thick;
    let radius = inside + thick * 0.8;
    // The width of the knot makes the path as long as the strand.
    let around = TAU * TURNS * radius;
    let more = ((2.0 * half).powi(2) - around * around).max(0.0).sqrt();
    let wide = (more / (4.0 * WAVES * TURNS / TURNS.max(1.0) * TURNS)).clamp(1.5, 4.0);
    let point = |i: usize| {
        let a = TAU * TURNS * i as f32 / STEPS as f32;
        let wave = a * WAVES / TURNS;
        let out = Vec3::new(0.0, a.cos(), a.sin());
        let high = radius + 0.6 * thick * (a * WAVES / TURNS * 5.0).cos();
        (Vec3::X * (braid_mm - wide - 1.0 + wide * wave.sin()) + out * high, out)
    };
    let path: Vec<(Vec3, Vec3)> = (0..=STEPS).map(point).collect();
    // A strand that is longer goes around again below the knot, so the player does not see it.
    let mut wrap = stands(&path, STEPS / 2, 0.0);
    let long = wrap.0[wrap.0.len() - 1].x.max(1.0);
    wrap.0.iter_mut().for_each(|stand| stand.x *= half / long);
    wrap
}

/// The strip follows the points. `middle`: the point where the x of the strip is `x`.
/// The second vector of each point is the direction of the grain.
pub fn stands(path: &[(Vec3, Vec3)], middle: usize, x: f32) -> Wrap {
    let mut along = vec![0.0; path.len()];
    for i in 1..path.len() {
        along[i] = along[i - 1] + path[i].0.distance(path[i - 1].0);
    }
    let start = along[middle] - x;
    let stand = |i: usize| {
        let ahead = path[(i + 1).min(path.len() - 1)].0 - path[i.saturating_sub(1)].0;
        let ahead = ahead.normalize_or(Vec3::X);
        let up = path[i].1.reject_from(ahead).normalize_or(Vec3::Y);
        let turn = Quat::from_mat3(&Mat3::from_cols(ahead, up, ahead.cross(up)));
        Stand { x: along[i] - start, at: path[i].0, turn }
    };
    Wrap((0..path.len()).map(stand).collect())
}

/// Closes a cover whose two short sides meet, and puts its small end down.
pub fn round_cover(job: &Job, group: &mut [PieceDrawing]) {
    let ends = job.seams().find_map(|seam| {
        let [Line::Free(a), Line::Free(b)] = &seam.lines[..] else { return None };
        (seam.kind == StitchKind::Cross && a.piece == b.piece)
            .then(|| (a.piece.clone(), job.line(&seam.lines[0]), job.line(&seam.lines[1])))
    });
    let Some((id, Some(a), Some(b))) = ends else { return };
    let (Some(piece), Some(sleeve)) = (job.piece(&id), group.iter().find(|d| d.id == id)) else {
        return;
    };
    let v = |p: &Point| Vec2::new(p.x, p.y);
    // The two short sides, beside the lines of the seam.
    let outline = &piece.outline.0;
    let sides = [a, b].map(|line| {
        let middle = line[0].lerp(line[line.len() - 1], 0.5);
        let side = |i: usize| [outline[i], outline[(i + 1) % outline.len()]];
        let away = |[p, q]: &[Point; 2]| p.lerp(*q, 0.5).distance(middle);
        (0..outline.len()).map(side).min_by(|a, b| away(a).total_cmp(&away(b)))
    });
    let [Some([a, a_end]), Some([b, b_end])] = sides else { return };
    let (a, b) = (v(&a), v(&b));
    let (along_a, along_b) =
        ((v(&a_end) - a).normalize_or_zero(), (v(&b_end) - b).normalize_or_zero());
    // The two sides point to the centre of the ring.
    let cross = along_a.perp_dot(along_b);
    if cross.abs() < 1e-3 {
        return;
    }
    let centre = a + along_a * ((b - a).perp_dot(along_b) / cross);
    let middle = (a - centre).normalize() + (b - centre).normalize();
    let to_edge = |p: &Point| middle.angle_to(v(p) - centre).abs();
    let half_rad = piece.outline.0.iter().map(to_edge).fold(0.0, f32::max);
    let cone = Cone { centre, middle_rad: middle.to_angle(), half_rad, closed: 1.0 };
    let base = mm(sleeve.place);
    let over = Isometry3d::from_rotation(Quat::from_rotation_z(PI));
    for drawing in group.iter_mut() {
        let to_sleeve = base.inverse() * mm(drawing.place);
        drawing.extra.form.cone(to_sleeve, cone);
        drawing.place = over * drawing.place;
    }
}

/// The half sizes of the base of a bag that was turned out: its base has a corner seam at each end.
fn box_base<'a>(work: &ItemWork, job: &Job<'a>) -> Option<(&'a Fold, Vec2)> {
    let turned =
        job.steps().any(|s| matches!(s.action, Action::TurnOut { .. }) && is_done(work, s));
    let is_box = |fold: &&Fold| {
        let corner = |s: &leather_data::Seam| {
            s.lines.len() == 2 && s.lines.iter().all(|l| line_piece(l) == fold.piece)
        };
        job.seams().filter(|s| corner(s)).count() >= 4 && (fold.angle_deg + 90.0).abs() < 1.0
    };
    let fold = job.folds().find(is_box).filter(|_| turned && work.step().is_none())?;
    let [x, y] = fold.line[0].map(f32::abs);
    Some((fold, Vec2::new(x, y)))
}

/// True for a bag that stands on a base without side panels.
pub fn is_box(work: &ItemWork, job: &Job) -> bool {
    box_base(work, job).is_some()
}

/// Turns the ends of the front and the back of a box to its sides. The folds of the base come after
/// this. The edges in the seams are inside the bag, so the picture does not have them.
pub fn box_sides(work: &ItemWork, job: &Job, group: &mut [PieceDrawing]) {
    let Some((fold, base)) = box_base(work, job) else { return };
    let Some(bottom) = group.iter().find(|d| d.id == fold.piece) else { return };
    let (thick, to_bottom) = (bottom.view.thickness_mm, mm(bottom.place).inverse());
    let arc = |radius: f32| (radius + thick / 2.0) * PI / 4.0;
    // The sides start where the bend of the base ends.
    let start = base + Vec2::new(arc(CORNER_MM), arc(fold.radius_mm)) + 0.2;
    let end = base.x + base.y;
    let sides = [1.0, -1.0].map(|side| {
        let line = [[side * base.x, -600.0], [side * base.x, 600.0]];
        let fold = Fold { line, radius_mm: CORNER_MM, ..fold.clone() };
        (fold_space(&fold, thick), -side)
    });
    let hidden: Vec<Vec<Point>> = job
        .seams()
        .filter(|s| s.lines.len() == 2 && s.lines.iter().all(|l| line_piece(l) == fold.piece))
        .flat_map(|s| s.lines.iter().filter_map(|l| job.line(l)))
        .collect();
    for drawing in group.iter_mut() {
        let place = to_bottom * mm(drawing.place);
        let on_bottom = |p: Point| {
            let at = place * Vec3::new(p.x, 0.0, -p.y);
            Point { x: at.x, y: -at.z }
        };
        let is_bottom = drawing.id == fold.piece;
        let in_seam = |p: Point| {
            let q = on_bottom(p);
            q.x.abs() > end - 1.0
                || (is_bottom && hidden.iter().any(|line| distance_to_path(p, line) < 1.0))
        };
        let view = &mut drawing.view;
        view.holes.retain(|hole| !in_seam(hole.at));
        view.stitches.retain(|(a, b, _)| !in_seam(*a) && !in_seam(*b));
        view.lines.retain(|(_, line)| !line.iter().any(|p| in_seam(*p)));
        let back = place.inverse();
        for p in &mut view.outline {
            let mut q = on_bottom(*p);
            q.x = q.x.clamp(-end, end);
            if is_bottom {
                // The inner corners of the cut.
                if (q.x.abs() - base.x).abs() < 12.0 {
                    q.x = q.x.signum() * start.x;
                }
                if (q.y.abs() - base.y).abs() < 12.0 {
                    q.y = q.y.signum() * start.y;
                }
            }
            let at = back * Vec3::new(q.x, 0.0, -q.y);
            *p = Point { x: at.x, y: -at.z };
        }
        for (to_fold, keep) in &sides {
            let to_fold = *to_fold * place;
            let bend = Bend::new(to_fold, FRAC_PI_2, CORNER_MM, thick, *keep, None);
            let moves = |p: &Point| bend.across(Vec2::new(p.x, p.y)) * keep < 0.0;
            if drawing.view.outline.iter().any(moves) {
                drawing.extra.form.bend(bend);
            }
        }
    }
}

/// The top of each handle that has its two ends on the item. +x goes along the hand, +y is up.
pub fn handles(job: &Job, drawn: &[PieceDrawing]) -> Vec<Isometry3d> {
    let sewn = |id: &str| {
        let lines = job.seams().filter(|s| s.lines.len() > 1).flat_map(|s| &s.lines);
        lines.filter(|l| line_piece(l) == id).count() > 1
    };
    let handles = drawn.iter().filter(|d| d.id.starts_with("handle") && sewn(&d.id));
    let top = |d: &PieceDrawing| {
        let at = Vec3::Y * d.view.thickness_mm;
        let place = d.extra.form.place(at).0;
        d.place * Isometry3d::new(place.translation * MM_TO_WORLD, place.rotation)
    };
    handles.map(top).collect()
}

#[cfg(test)]
mod tests {
    use craft::robot::{Player, finish};
    use leather_data::catalog;

    use super::*;

    use crate::{Finished, finished};

    fn complete(item: &str) -> (ItemWork, Finished) {
        let leather = &catalog().item(item).unwrap().leathers[0].leather;
        let mut work = ItemWork::start(item, leather, "AB").unwrap();
        finish(&mut work, &Player::PERFECT);
        let item = finished(&work);
        (work, item)
    }

    #[test]
    fn each_item_is_complete_and_has_its_real_size() {
        std::thread::scope(|scope| {
            for item in &catalog().items {
                scope.spawn(move || {
                    let id = &item.id;
                    let (work, done) = complete(id);
                    let (low, high) = done.item.bounds().unwrap();
                    assert!(low.is_finite() && high.is_finite(), "{id}");
                    assert!(low.y.abs() < 0.01, "{id} starts at {}", low.y);
                    // Only the long straps of a bag are loose, and two stiff parts of a boot.
                    for group in &done.loose {
                        let name = &group.pieces[0].id;
                        let known = ["strap", "upper", "lower", "buckle_", "counter", "toe_piece"];
                        assert!(known.iter().any(|k| name.starts_with(k)), "{id}: {name} is loose");
                    }
                    let all = crate::arrange(&work);
                    let (low, high) = all.bounds().unwrap();
                    assert!((high - low).max_element() < 170.0, "{id}: {low} {high}");
                });
            }
        });
    }

    #[test]
    fn the_sides_of_the_cup_cover_touch() {
        let (_, done) = complete("mate_cup_cover");
        let sleeve = done.item.pieces.iter().find(|p| p.id == "sleeve").unwrap();
        let place = |x: f32, y: f32| {
            Vec3::from(sleeve.extra.form.place(Vec3::new(x, 0.0, -y)).0.translation)
        };
        for (x, y) in [(97.145, -50.763), (124.639, 30.17)] {
            let gap = place(x, y).distance(place(-x, y));
            assert!(gap < 0.3, "the gap is {gap} mm");
        }
    }

    #[test]
    fn a_bag_stands_on_its_base_with_its_handles_up() {
        for (item, height) in [("tote", 32.0), ("travel_bag", 28.0)] {
            let (_, done) = complete(item);
            assert_eq!(done.handles.len(), 2, "{item}");
            for hand in &done.handles {
                assert!(hand.translation.y > height, "{item}: {}", hand.translation);
                assert!((hand.rotation * Vec3::Y).y > 0.9, "{item}");
            }
        }
    }

    #[test]
    fn a_sheath_stands_with_its_belt_loop_behind() {
        let (_, done) = complete("knife_sheath");
        let (low, high) = done.item.bounds().unwrap();
        assert!((high.y - low.y - 16.0).abs() < 0.5, "{low} {high}");
        let of = |id: &str| {
            let pieces = done.item.pieces.iter().filter(|p| p.id == id).cloned().collect();
            crate::Drawings { pieces, ..default() }.bounds().unwrap()
        };
        let (loop_low, loop_high) = of("belt_loop");
        assert!(loop_low.y > 6.0 && loop_high.z < of("welt").0.z, "{loop_low} {loop_high}");
    }

    #[test]
    fn the_long_strap_of_a_bag_hangs_from_its_rings() {
        for item in ["satchel", "flap_purse", "shoulder_bag"] {
            let (work, done) = complete(item);
            assert_eq!(done.strap_ends.len(), 2, "{item}");
            let all = crate::arrange(&work);
            let (low, high) = done.item.bounds().unwrap();
            for piece in all.pieces.iter().filter(|p| p.id.starts_with("strap")) {
                let one = crate::Drawings { pieces: vec![piece.clone()], ..default() };
                let (a, b) = one.bounds().unwrap();
                assert!(b.y < high.y + 4.0 && a.y > low.y - 0.5, "{item} {}: {a} {b}", piece.id);
                assert!(b.x - a.x < high.x - low.x + 12.0, "{item} {}: {a} {b}", piece.id);
            }
        }
    }
}
