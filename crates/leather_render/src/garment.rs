//! A finished garment lies on its back: the fronts close over the back.
//! The data has the pieces side by side, so they are one band around the body. The band follows a
//! flat ring. All lengths are in mm.

use std::f32::consts::PI;

use bevy::prelude::*;
use leather_core::ecs::MM_TO_WORLD;
use leather_core::{
    Point, angle_along, distance_to_path, nearest_on_path, path_length, point_along,
};
use leather_data::{Job, Seam, shape::bounds};

use crate::arrange::PieceDrawing;
use crate::assembly::{line_piece, on_bench};
use crate::bend::Bend;
use crate::fold::{mm, world};
use crate::form::{Meet, Stand, Wrap};
use crate::hardware::{Fitted, What};

/// Half of the space between the back and the fronts: without sleeves, and with sleeves.
const HALF_MM: f32 = 4.0;
const HALF_WITH_SLEEVES_MM: f32 = 6.0;
/// The space for the teeth of a zip between the two fronts.
const ZIP_MM: f32 = 9.2;
/// The front with the buttonholes is this much higher than the other front.
const OVER_MM: f32 = 3.5;
/// The edge in a seam is not wider than this.
const EDGE_MM: f32 = 16.0;

/// The name of the second piece of a mirrored pair ends with this.
pub const SECOND: &str = " (second)";
/// The sleeves point away from the body by this angle.
const SLEEVE_RAD: f32 = 0.42;
/// The seams of a sleeve are this far below its two folds.
const SLEEVE_FOLDS_MM: [f32; 2] = [22.0, 6.0];
const SLEEVE_RADIUS_MM: f32 = 1.5;
/// The space between the front and the back at the shoulder, and how far from it the leather bends.
const SHOULDER_MM: f32 = 3.0;
const SHOULDER_REACH_MM: f32 = 90.0;
/// Half of the length that a collar needs to turn from the back to the front.
const COLLAR_TURN_MM: f32 = 12.0;

/// The back and the fronts of a garment, from the seams at its sides.
struct Body {
    /// The side seams are at -half and at half on the band.
    half: f32,
    /// How far the fronts move on the band, to meet the back. y goes up.
    front: Vec2,
    /// The folds are this far from the side seams, so that a zip has its space.
    ease: f32,
    /// Half of the space between the back and the fronts.
    space: f32,
    over: f32,
}

fn v(p: Point) -> Vec2 {
    Vec2::new(p.x, p.y)
}

impl Body {
    fn of(job: &Job) -> Option<Self> {
        let back = job.piece("back").filter(|b| b.place.is_some())?;
        let seam = job.seams().find(|s| {
            let pieces: Vec<&str> = s.lines.iter().map(line_piece).collect();
            s.id.starts_with("side")
                && matches!(pieces[..], [front, "back"] if front.starts_with("front"))
        })?;
        let front_piece = job.piece(line_piece(&seam.lines[0]))?;
        let front = front_piece.place?;
        let middle = |i: usize| {
            let line = job.line(&seam.lines[i])?;
            Some(line.iter().map(|p| v(*p)).sum::<Vec2>() / line.len() as f32)
        };
        let on_back = middle(1)? + Vec2::from(back.place?.at);
        let on_front = middle(0)? + Vec2::from(front.at);
        let move_by = on_back - on_front;
        let half = on_back.x.abs();
        let has_buttons = job.fittings().any(|f| f.hardware.starts_with("button"));
        let (low, _) = bounds(&front_piece.outline.0);
        let wide = middle(0)?.x - low.x;
        let has_sleeves = job.pieces().any(|p| is_sleeve(&p.id));
        Some(Self {
            half,
            front: Vec2::new(move_by.x.abs(), move_by.y),
            ease: if has_buttons { 0.0 } else { (ZIP_MM / 2.0 + wide - half) / 2.0 },
            space: if has_sleeves { HALF_WITH_SLEEVES_MM } else { HALF_MM },
            over: if has_buttons { OVER_MM } else { 0.0 },
        })
    }

    /// The path of the band, seen from the lower edge of the garment.
    fn ring(&self) -> Wrap {
        let flat = self.half + self.ease - PI * self.space / 2.0;
        let turn = |side: f32| {
            (0..=8).map(move |i| {
                let (sin, cos) = (i as f32 / 8.0 * PI).sin_cos();
                Vec3::new(side * (flat + self.space * sin), self.space * (1.0 + cos), 0.0)
            })
        };
        let top = 2.0 * self.space;
        let far = -self.half;
        // The left front is over the right front.
        let mut path = vec![
            Vec3::new(far, top + self.over, 0.0),
            Vec3::new(40.0, top + self.over, 0.0),
            Vec3::new(100.0, top, 0.0),
        ];
        path.extend(turn(1.0));
        let length = |path: &[Vec3]| path.windows(2).map(|p| p[0].distance(p[1])).sum::<f32>();
        let start = -length(&path) - flat;
        path.extend(turn(-1.0).collect::<Vec<_>>().into_iter().rev());
        path.push(Vec3::new(-far, top, 0.0));
        let end = start + length(&path);
        Wrap::along(&path, [start, end], |ahead| Vec3::new(-ahead.y, ahead.x, 0.0))
    }
}

fn is_sleeve(id: &str) -> bool {
    id.contains("sleeve")
}

fn mirrored(p: Point) -> Point {
    Point { x: -p.x, y: p.y }
}

/// The player makes one side of the garment. This is the same piece for the other side.
fn second(first: &PieceDrawing) -> PieceDrawing {
    let mut copy = first.clone();
    copy.id += SECOND;
    // The mesh needs the points in the same direction around the piece.
    let around = |line: &mut Vec<Point>| {
        line.iter_mut().for_each(|p| *p = mirrored(*p));
        line.reverse();
    };
    let along = |line: &mut Vec<Point>| line.iter_mut().for_each(|p| *p = mirrored(*p));
    let view = &mut copy.view;
    around(&mut view.outline);
    copy.extra.openings.iter_mut().for_each(around);
    view.cut_so_far.iter_mut().for_each(along);
    view.lines.iter_mut().for_each(|line| along(&mut line.1));
    view.skived.iter_mut().for_each(|line| along(&mut line.0));
    let edges = view.edge_finish.iter_mut().chain(&mut copy.extra.joined_edges);
    edges.for_each(|edge| along(&mut edge.path));
    for hole in &mut view.holes {
        hole.at = mirrored(hole.at);
        hole.angle_rad = PI - hole.angle_rad;
    }
    view.round_holes.iter_mut().for_each(|hole| hole.0 = mirrored(hole.0));
    for stitch in &mut view.stitches {
        (stitch.0, stitch.1) = (mirrored(stitch.0), mirrored(stitch.1));
    }
    view.dabs.iter_mut().for_each(|dab| dab.1 = mirrored(dab.1));
    copy.extra.flaws.iter_mut().for_each(|flaw| flaw.0 = mirrored(flaw.0));
    view.stamp = None;
    let (at, turn) = (first.place.translation, first.place.rotation);
    copy.place = Isometry3d::new(
        Vec3::new(-at.x, at.y, at.z),
        Quat::from_xyzw(turn.x, -turn.y, -turn.z, turn.w),
    );
    copy
}

/// The lines of the seams that join two pieces, on the flat garment. Each has the names of its pieces.
fn joins(job: &Job, group: &[PieceDrawing]) -> Vec<(Vec<String>, Vec<Point>)> {
    let two = job
        .seams()
        .filter(|s| s.lines.len() == 2 && line_piece(&s.lines[0]) != line_piece(&s.lines[1]));
    let has_second = |id: &str| job.piece(id).is_some_and(|p| p.mirrored_copy);
    let mut result = Vec::new();
    for seam in two {
        for line in &seam.lines {
            let id = line_piece(line);
            let (Some(drawing), Some(points)) = (group.iter().find(|d| d.id == id), job.line(line))
            else {
                continue;
            };
            let points: Vec<Point> = points.iter().map(|p| moved(mm(drawing.place), *p)).collect();
            let ids: Vec<String> = seam.layers.iter().cloned().chain([id.to_string()]).collect();
            if seam.lines.iter().any(|line| has_second(line_piece(line))) {
                let name =
                    |id: &String| if has_second(id) { format!("{id}{SECOND}") } else { id.clone() };
                let other = points.iter().map(|p| mirrored(*p)).collect();
                result.push((ids.iter().map(name).collect(), other));
            }
            result.push((ids, points));
        }
    }
    result
}

fn moved(place: Isometry3d, p: Point) -> Point {
    let at = place * Vec3::new(p.x, 0.0, -p.y);
    Point { x: at.x, y: -at.z }
}

/// Removes the edges that are inside a seam between two pieces, and the marks on them.
fn trim(drawing: &mut PieceDrawing, joins: &[(Vec<String>, Vec<Point>)]) {
    let to_piece = mm(drawing.place).inverse();
    let lines = joins.iter().filter(|(ids, _)| ids.contains(&drawing.id));
    let lines: Vec<Vec<Point>> =
        lines.map(|(_, line)| line.iter().map(|p| moved(to_piece, *p)).collect()).collect();
    let view = &mut drawing.view;
    let middle = view.outline.iter().map(|p| v(*p)).sum::<Vec2>() / view.outline.len() as f32;
    for line in &lines {
        let ([first, second, ..], [.., before, last]) = (&line[..], &line[..]) else { continue };
        // The seam stops a little before the end of the edge.
        let longer = |a: &Point, b: &Point| {
            let end = v(*b) + (v(*b) - v(*a)).normalize_or_zero() * EDGE_MM;
            Point { x: end.x, y: end.y }
        };
        let mut long = vec![longer(second, first)];
        long.extend(line);
        long.push(longer(before, last));
        let side = |p: Vec2, along_mm: f32| {
            let ahead = Vec2::from_angle(angle_along(&long, along_mm));
            ahead.perp_dot(p - v(point_along(&long, along_mm)))
        };
        // The outline goes along the seam at the outer side of the edge.
        let length = path_length(&long);
        let outer: f32 = (view.outline.iter())
            .filter_map(|p| Some((v(*p), nearest_on_path(*p, &long)?)))
            .filter(|(_, near)| near.distance_mm < EDGE_MM)
            .filter(|(_, near)| (EDGE_MM..=length - EDGE_MM).contains(&near.along_mm))
            .map(|(p, near)| side(p, near.along_mm))
            .sum();
        let outer = if outer == 0.0 { -side(middle, length / 2.0) } else { outer };
        let is_edge = |p: Point| {
            nearest_on_path(p, &long).is_some_and(|near| {
                side(v(p), near.along_mm) * outer > 0.0 && near.distance_mm < EDGE_MM
            })
        };
        let n = view.outline.len();
        let edge: Vec<bool> = view.outline.iter().map(|p| is_edge(*p)).collect();
        // The first point of the outline that stays, after the edge.
        let Some(start) = (0..n).find(|i| !edge[*i] && edge[(i + n - 1) % n]) else { continue };
        // Where the outline goes over the seam. The first place stays, and the second is the edge.
        let over = |mut stays: Point, mut goes: Point| {
            for _ in 0..16 {
                let half = stays.lerp(goes, 0.5);
                *(if is_edge(half) { &mut goes } else { &mut stays }) = half;
            }
            stays
        };
        let along = |p: Point| nearest_on_path(p, &long).map_or(0.0, |near| near.along_mm);
        let mut outline: Vec<Point> = Vec::with_capacity(n);
        for (i, next) in (0..n).map(|i| ((start + i) % n, (start + i + 1) % n)) {
            let (p, q) = (view.outline[i], view.outline[next]);
            match (edge[i], edge[next]) {
                (false, false) => outline.push(p),
                (false, true) => outline.extend([p, over(p, q)]),
                (true, true) => {}
                (true, false) => {
                    let (from, end) = (along(outline[outline.len() - 1]), over(q, p));
                    let to = along(end);
                    let mut mm = 0.0;
                    let mut corners: Vec<(f32, Point)> = Vec::new();
                    for (k, corner) in long.iter().enumerate() {
                        mm += if k > 0 { corner.distance(long[k - 1]) } else { 0.0 };
                        if mm > from.min(to) + 0.5 && mm < from.max(to) - 0.5 {
                            corners.push((mm, *corner));
                        }
                    }
                    if to < from {
                        corners.reverse();
                    }
                    outline.extend(corners.into_iter().map(|c| c.1).chain([end]));
                }
            }
        }
        outline.dedup_by(|a, b| a.distance(*b) < 0.05);
        view.outline = outline;
    }
    let in_seam = |p: &Point| lines.iter().any(|line| distance_to_path(*p, line) < 1.0);
    view.holes.retain(|hole| !in_seam(&hole.at));
    view.stitches.retain(|(a, b, _)| !in_seam(a) && !in_seam(b));
    view.lines.retain(|(_, line)| !line.iter().all(in_seam));
}

/// The buttons come through the front that is above them.
pub fn button_up(job: &Job, fitted: &mut [Fitted]) {
    if Body::of(job).is_none() {
        return;
    }
    let is_button =
        |f: &&mut Fitted| matches!(&f.what, What::Hardware(id) if id.starts_with("button"));
    for button in fitted.iter_mut().filter(is_button) {
        button.place.translation.y += OVER_MM * MM_TO_WORLD;
    }
}

/// Closes a complete garment.
pub fn close_garment(job: &Job, group: &mut Vec<PieceDrawing>) {
    let Some(body) = Body::of(job) else { return };
    let Some(back) = group.iter().find(|d| d.id == "back") else { return };
    let base = back.place.inverse();
    group.iter_mut().for_each(|drawing| drawing.place = base * drawing.place);
    let has_second = |d: &&PieceDrawing| job.piece(&d.id).is_some_and(|p| p.mirrored_copy);
    let more: Vec<_> = group.iter().filter(has_second).map(second).collect();
    let joins = joins(job, group);
    group.extend(more);
    group.iter_mut().for_each(|drawing| trim(drawing, &joins));
    let ring = body.ring();
    let shoulders = shoulders(job, group, &body);
    for drawing in group.iter_mut().filter(|d| !is_sleeve(&d.id) && d.id != "collar") {
        let mut place = mm(drawing.place);
        let x = place.translation.x;
        if x.abs() > body.half / 2.0 {
            place.translation.x -= x.signum() * body.front.x;
            place.translation.z -= body.front.y;
            for (side, [front, _]) in &shoulders {
                if side * x > 0.0 {
                    drawing.extra.form.meet(place, *front);
                }
            }
        } else {
            shoulders.iter().for_each(|(_, [_, back])| drawing.extra.form.meet(place, *back));
        }
        drawing.extra.form.wrap(place, ring.clone());
        drawing.place = world(place);
    }
    sleeve(job, group, "", 1.0);
    sleeve(job, group, SECOND, -1.0);
    collar(job, group);
}

/// Brings the front and the back together at each shoulder. Gives the side on the band, and how the
/// front and the back move.
fn shoulders(job: &Job, group: &[PieceDrawing], body: &Body) -> Vec<(f32, [Meet; 2])> {
    let ends = |id: &str, line: &[Point]| {
        let place = mm(group.iter().find(|d| d.id == id)?.place);
        let end = |p: &Point| v(moved(place, *p));
        Some([end(line.first()?), end(line.last()?)])
    };
    let one = |seam: &Seam| {
        let [front, back] = &seam.lines[..] else { return None };
        let (front_id, back_id) = (line_piece(front), line_piece(back));
        if !front_id.starts_with("front") || back_id != "back" {
            return None;
        }
        let mut front = ends(front_id, &job.line(front)?)?;
        let back = ends(back_id, &job.line(back)?)?;
        let side = front[0].x.signum();
        front.iter_mut().for_each(|p| *p += Vec2::new(-side * body.front.x, body.front.y));
        let down = Vec3::NEG_Y * (body.space - SHOULDER_MM / 2.0);
        let by = [0, 1].map(|i| {
            // The front goes the other way on the band.
            let x = back[i].x + front[i].x - side * 2.0 * (body.half + body.ease);
            let y = back[i].y - front[i].y;
            Vec3::new(-x, 0.0, -y) / 2.0
        });
        let front_by = by.map(|by| by + down);
        let back_by = by.map(|by| Vec3::new(by.x, 0.0, -by.z) + down);
        let meet = |line, by| Meet { line, by, reach_mm: SHOULDER_REACH_MM };
        Some((
            side,
            [meet(front, front_by), meet(back, back_by)],
            job.piece(front_id)?.mirrored_copy,
        ))
    };
    let mut result = Vec::new();
    for (side, meets, has_second) in
        job.seams().filter(|s| s.id.starts_with("shoulder")).filter_map(one)
    {
        if has_second {
            let other = meets.map(|m| Meet {
                line: m.line.map(|p| Vec2::new(-p.x, p.y)),
                by: m.by.map(|by| Vec3::new(-by.x, by.y, by.z)),
                ..m
            });
            result.push((-side, other));
        }
        result.push((side, meets));
    }
    result
}

fn flat(p: Point) -> Vec3 {
    Vec3::new(p.x, 0.0, -p.y)
}

/// The two lines of a seam: on the first piece, and on the second piece.
fn seam_lines(job: &Job, id: &str) -> Option<[Vec<Point>; 2]> {
    let seam = job.seam(id)?;
    Some([job.line(seam.lines.first()?)?, job.line(seam.lines.get(1)?)?])
}

/// Folds the upper sleeve around the under sleeve. The end at the shoulder is below the front.
/// `side`: -1.0 for the mirrored sleeve.
fn sleeve(job: &Job, group: &mut [PieceDrawing], name: &str, side: f32) -> Option<()> {
    let [front_seam, under_front] = seam_lines(job, "sleeve_front")?;
    let [back_seam, under_back] = seam_lines(job, "sleeve_back")?;
    let [armhole, cap] = seam_lines(job, "arm_2")?;
    let find = |id: &str| group.iter().find(|d| d.id == format!("{id}{name}"));
    let at_side = |p: Point| Vec2::new(p.x * side, p.y);
    let on_side = |p: &Point| flat(Point { x: p.x * side, y: p.y });
    let shoulder = on_bench(find("front")?, on_side(armhole.last()?)).translation;

    let upper = find("upper_sleeve")?;
    let (upper_place, thick) = (mm(upper.place), upper.view.thickness_mm);
    let low = thick + 2.0 * SLEEVE_RADIUS_MM + 0.6;
    let turn = Isometry3d::from_rotation(Quat::from_rotation_y(SLEEVE_RAD * side));
    let shoulder = Isometry3d::from_translation(Vec3::new(shoulder.x, low, shoulder.z));
    let new_upper = shoulder * turn * Isometry3d::from_translation(-on_side(cap.last()?));

    let ends = |line: &[Point]| [at_side(line[0]), at_side(line[line.len() - 1])];
    let middle =
        |lines: [&[Point]; 2]| lines.map(|l| ends(l)[0] + ends(l)[1]).iter().sum::<Vec2>() / 4.0;
    let centre = middle([&front_seam, &back_seam]);
    let under_centre = middle([&under_front, &under_back]);
    let bends = [(&front_seam, SLEEVE_FOLDS_MM[0]), (&back_seam, SLEEVE_FOLDS_MM[1])];
    let to_folds = bends.map(|(seam, inside)| {
        // The space of the fold: x goes out of the sleeve, y goes to the flesh side.
        let [a, b] = ends(seam);
        let mut out = (b - a).normalize_or(Vec2::Y).perp();
        if out.dot(a.midpoint(b) - centre) < 0.0 {
            out = -out;
        }
        let at = a.midpoint(b) - out * inside;
        let x = Vec3::new(out.x, 0.0, -out.y);
        let turn = Quat::from_mat3(&Mat3::from_cols(x, Vec3::NEG_Y, x.cross(Vec3::NEG_Y)));
        Isometry3d::new(Vec3::new(at.x, thick / 2.0, -at.y), turn).inverse()
    });
    // The under sleeve lies below, with its grain down.
    let under_place = mm(find("under_sleeve")?.place);
    let over = Isometry3d::from_rotation(Quat::from_rotation_z(PI));
    let move_by = Vec2::new(centre.x + under_centre.x, centre.y - under_centre.y);
    let below = Vec3::new(move_by.x, -2.0 * SLEEVE_RADIUS_MM, -move_by.y);
    let new_under = new_upper * Isometry3d::from_translation(below) * over;

    let is_second = |id: &str| id.ends_with(SECOND);
    for drawing in
        group.iter_mut().filter(|d| is_sleeve(&d.id) && is_second(&d.id) != name.is_empty())
    {
        let is_upper = drawing.id.starts_with("upper");
        let (old, new) = if is_upper { (upper_place, new_upper) } else { (under_place, new_under) };
        let to_sleeve = old.inverse() * mm(drawing.place);
        drawing.place = world(new * to_sleeve);
        for to_fold in to_folds.iter().filter(|_| is_upper) {
            let to_fold = *to_fold * to_sleeve;
            drawing.extra.form.bend(Bend::new(to_fold, PI, SLEEVE_RADIUS_MM, thick, -1.0, false));
        }
    }
    Some(())
}

/// The collar follows the neck: along the back, then along the two fronts. It stands up.
fn collar(job: &Job, group: &mut [PieceDrawing]) -> Option<()> {
    let [on_back, back_collar] = seam_lines(job, "collar_back")?;
    let [on_front, front_collar] = seam_lines(job, "collar_front")?;
    let find = |id: &str| group.iter().find(|d| d.id == id);
    let (back, front) = (find("back")?, find("front")?);
    let thick = front.view.thickness_mm + 0.2;
    let corner = front_collar[0].x.midpoint(back_collar[back_collar.len() - 1].x).abs();
    // The places of one half of the collar: x on the collar, the angle of its grain, and the place.
    let half = |line: &[Point], collar: &[Point], piece: &PieceDrawing, angle: f32| {
        let (length, on_collar) = (path_length(line), path_length(collar));
        let places = (0..=24).map(|i| {
            let part = i as f32 / 24.0;
            let at = on_bench(piece, Vec3::Y * thick + flat(point_along(line, part * length)));
            (point_along(collar, part * on_collar).x, angle, Vec3::from(at.translation))
        });
        places.collect::<Vec<_>>()
    };
    let mut places = half(&on_back, &back_collar, back, -PI);
    places.retain(|p| p.0 <= 0.0 && p.0 > COLLAR_TURN_MM - corner);
    let mut fronts = half(&on_front, &front_collar, front, 0.0);
    fronts.retain(|p| p.0 < -COLLAR_TURN_MM - corner);
    let (from, to) = (*places.last()?, *fronts.first()?);
    let radius = (to.2.y - from.2.y) / 2.0;
    places.extend((1..8).map(|i| {
        let part = i as f32 / 8.0;
        let angle = (part - 1.0) * PI;
        let (sin, cos) = (part * PI).sin_cos();
        let line = from.2.lerp(to.2, part);
        let at = Vec3::new(line.x + radius * sin, from.2.y + radius * (1.0 - cos), line.z);
        (from.0 + (to.0 - from.0) * part, angle, at)
    }));
    places.extend(fronts);
    let seam_y = back_collar[0].y;
    let stand = |(x, angle, at): (f32, f32, Vec3)| {
        let turn = Quat::from_rotation_z(angle);
        Stand { x, at: at + Vec3::Z * seam_y, turn }
    };
    let other = places.iter().filter(|p| p.0 < 0.0);
    let other = other.map(|(x, angle, at)| (-x, -angle, Vec3::new(-at.x, at.y, at.z)));
    let mut stands: Vec<Stand> = other.chain(places.iter().copied()).map(stand).collect();
    stands.sort_by(|a, b| a.x.total_cmp(&b.x));
    let collar = group.iter_mut().find(|d| d.id == "collar")?;
    collar.extra.form.wrap(Isometry3d::IDENTITY, Wrap(stands));
    collar.place = Isometry3d::IDENTITY;
    Some(())
}

#[cfg(test)]
mod tests {
    use craft::ItemWork;
    use craft::robot::{Player, finish};
    use leather_data::catalog;

    use super::*;
    use crate::finished;

    /// No line of the outline goes through another line.
    #[test]
    fn a_trimmed_piece_has_a_clean_outline() {
        for item in ["vest", "jacket"] {
            let leather = &catalog().item(item).unwrap().leathers[0].leather;
            let mut work = ItemWork::start(item, leather, "AB").unwrap();
            finish(&mut work, &Player::PERFECT);
            for piece in finished(&work).item.pieces {
                let line = &piece.view.outline;
                let n = line.len();
                let side = |i: usize| (v(line[i]), v(line[(i + 1) % n]));
                for i in 0..n {
                    for k in i + 2..n {
                        if (k + 1) % n == i {
                            continue;
                        }
                        let ((a, b), (c, d)) = (side(i), side(k));
                        let turn = |a: Vec2, b: Vec2, c: Vec2| (b - a).perp_dot(c - a);
                        let cross = turn(a, b, c) * turn(a, b, d) < 0.0
                            && turn(c, d, a) * turn(c, d, b) < 0.0;
                        assert!(!cross, "{item} {}: {a} {b} and {c} {d}", piece.id);
                    }
                }
            }
        }
    }
}
