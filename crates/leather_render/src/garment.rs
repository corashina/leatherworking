//! A finished garment lies on its back: the fronts close over the back.
//! The data has the pieces side by side, so they are one band around the body. The band follows a
//! flat ring. All lengths are in mm.

use std::f32::consts::PI;

use bevy::prelude::*;
use leather_core::ecs::MM_TO_WORLD;
use leather_core::{Point, angle_along, distance_to_path, nearest_on_path, point_along};
use leather_data::Job;

use crate::arrange::PieceDrawing;
use crate::assembly::line_piece;
use crate::fold::{mm, world};
use crate::form::Wrap;
use crate::hardware::{Fitted, What};

/// Half of the space between the back and the fronts.
const HALF_MM: f32 = 4.0;
/// The front with the buttonholes is this much higher than the other front.
const OVER_MM: f32 = 3.5;
/// The edge in a seam is not wider than this.
const EDGE_MM: f32 = 16.0;

/// The back and the fronts of a garment, from the seams at its sides.
struct Body {
    /// The side seams are at -half and at half on the band.
    half: f32,
    /// How far the fronts move on the band, to meet the back. y goes up.
    front: Vec2,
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
        let front = job.piece(line_piece(&seam.lines[0]))?.place?;
        let middle = |i: usize| {
            let line = job.line(&seam.lines[i])?;
            Some(line.iter().map(|p| v(*p)).sum::<Vec2>() / line.len() as f32)
        };
        let on_back = middle(1)? + Vec2::from(back.place?.at);
        let on_front = middle(0)? + Vec2::from(front.at);
        let move_by = on_back - on_front;
        Some(Self { half: on_back.x.abs(), front: Vec2::new(move_by.x.abs(), move_by.y) })
    }

    /// The path of the band, seen from the lower edge of the garment.
    fn ring(&self) -> Wrap {
        let flat = self.half - PI * HALF_MM / 2.0;
        let turn = |side: f32| {
            (0..=8).map(move |i| {
                let (sin, cos) = (i as f32 / 8.0 * PI).sin_cos();
                Vec3::new(side * (flat + HALF_MM * sin), HALF_MM * (1.0 + cos), 0.0)
            })
        };
        let top = 2.0 * HALF_MM;
        let far = -self.half;
        // The left front is over the right front.
        let mut path = vec![
            Vec3::new(far, top + OVER_MM, 0.0),
            Vec3::new(40.0, top + OVER_MM, 0.0),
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

/// The lines of the seams that join two pieces, on the flat garment. Each has the names of its pieces.
fn joins<'a>(job: &'a Job, group: &[PieceDrawing]) -> Vec<(Vec<&'a str>, Vec<Point>)> {
    let two = job
        .seams()
        .filter(|s| s.lines.len() == 2 && line_piece(&s.lines[0]) != line_piece(&s.lines[1]));
    let lines = two.flat_map(|seam| {
        seam.lines.iter().filter_map(|line| {
            let id = line_piece(line);
            let drawing = group.iter().find(|d| d.id == id)?;
            let points = job.line(line)?.iter().map(|p| moved(mm(drawing.place), *p)).collect();
            let layers = seam.layers.iter().map(String::as_str);
            Some((layers.chain([id]).collect(), points))
        })
    });
    lines.collect()
}

fn moved(place: Isometry3d, p: Point) -> Point {
    let at = place * Vec3::new(p.x, 0.0, -p.y);
    Point { x: at.x, y: -at.z }
}

/// Removes the edges that are inside a seam between two pieces, and the marks on them.
fn trim(drawing: &mut PieceDrawing, joins: &[(Vec<&str>, Vec<Point>)]) {
    let to_piece = mm(drawing.place).inverse();
    let lines = joins.iter().filter(|(ids, _)| ids.contains(&drawing.id.as_str()));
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
        // The edge is on one side of the seam, and the piece is on the other side.
        let side = |p: Vec2, along_mm: f32| {
            let ahead = Vec2::from_angle(angle_along(&long, along_mm));
            ahead.perp_dot(p - v(point_along(&long, along_mm)))
        };
        let is_edge = |p: Point| {
            nearest_on_path(p, &long).is_some_and(|near| {
                side(v(p), near.along_mm) * side(middle, near.along_mm) < 0.0
                    && near.distance_mm < EDGE_MM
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
pub fn close_garment(job: &Job, group: &mut [PieceDrawing]) {
    let Some(body) = Body::of(job) else { return };
    let Some(back) = group.iter().find(|d| d.id == "back") else { return };
    let base = mm(back.place).inverse();
    let ring = body.ring();
    let joins = joins(job, group);
    for drawing in group.iter_mut() {
        trim(drawing, &joins);
        let mut place = base * mm(drawing.place);
        let x = place.translation.x;
        if x.abs() > body.half / 2.0 {
            place.translation.x -= x.signum() * body.front.x;
            place.translation.z -= body.front.y;
        }
        drawing.extra.form.wrap(place, ring.clone());
        drawing.place = world(place);
    }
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
        for item in ["vest"] {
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
