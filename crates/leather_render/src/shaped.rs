//! The finished form of items that folds and side panels do not make: a roll, a tray with pinched
//! corners, and a pouch that a lace pulls together. `leather_data::Closed` names it.
//! All lengths are in mm.

use std::f32::consts::{FRAC_1_SQRT_2, PI, TAU};

use bevy::prelude::*;
use craft::ItemWork;
use leather_core::Point;
use leather_data::{Closed, Fitting, Job};

use crate::arrange::{PieceDrawing, surface};
use crate::fold::{mm, world};
use crate::form::Row;
use crate::hardware::{Fitted, LACE_MM, What};

/// Half of the space between two layers that touch.
const TOUCH_MM: f32 = 0.15;

/// A surface in space for a flat piece. The surface goes through the middle of the leather.
#[derive(Clone, Debug, PartialEq)]
pub enum Shaped {
    Roll(Roll),
    Tray(Tray),
    Gather(Gather),
}

/// The piece rolls along x around the line x = 0, height = 0.
#[derive(Clone, Debug, PartialEq)]
pub struct Roll {
    /// The first x, at the centre of the roll, and the last x.
    pub from: f32,
    pub to: f32,
    /// The radius at the first x, and how much one turn adds.
    pub radius: f32,
    pub pitch: f32,
    pub fringe: Option<Fringe>,
}

/// The strips below `top` hang free. Each strip goes its own way.
#[derive(Clone, Debug, PartialEq)]
pub struct Fringe {
    pub top: f32,
    pub low: f32,
    /// The x of the sides of the strips, in order.
    pub sides: Vec<f32>,
}

impl Fringe {
    /// `outline` has one point at `top` for each cut.
    fn new(top: f32, outline: &[Point]) -> Self {
        let (low, high) = leather_data::shape::bounds(outline);
        let at_top = |p: &&Point| (p.y - top).abs() < 0.5;
        let mut sides: Vec<f32> = outline.iter().filter(at_top).map(|p| p.x).collect();
        sides.extend([low.x, high.x]);
        sides.sort_by(f32::total_cmp);
        sides.dedup_by(|a, b| (*a - *b).abs() < 0.5);
        Self { top, low: low.y, sides }
    }

    /// The middle x of the strip at `x`, and how far its end goes out and along the roll, in mm.
    fn strip(&self, x: f32) -> (f32, Vec2) {
        let last = self.sides.len().saturating_sub(2);
        let strip = self.sides.partition_point(|side| *side < x).saturating_sub(1).min(last);
        let middle = (self.sides[strip] + self.sides[strip + 1]) / 2.0;
        // The outer strips go out more, so the layers do not touch. The rest makes the strips
        // different.
        let part = strip as f32 / last.max(1) as f32;
        let own = |a: f32, b: f32| (strip as f32 * a + b).sin();
        (middle, Vec2::new(0.5 + 7.5 * part + 1.6 * own(2.4, 0.4), 3.0 * own(4.1, 1.3)))
    }
}

/// The base is flat. A side goes up at each edge, and two sides meet in a pinched corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tray {
    pub half: Vec2,
    pub wall: f32,
    pub thick: f32,
}

/// A disc that hangs from a ring of holes. The form is upside down, with the grain outside.
#[derive(Clone, Debug, PartialEq)]
pub struct Gather {
    pub waves: f32,
    lace_mm: f32,
    /// The distance from the axis and from the base, for each mm from the centre of the disc.
    line: Vec<Vec2>,
}

impl Shaped {
    /// The place of a point of the flat piece, in the middle of the leather. The space is the space
    /// of a piece: x, height, -y.
    fn at(&self, p: Vec2) -> Vec3 {
        match self {
            Shaped::Roll(roll) => roll.at(p),
            Shaped::Tray(tray) => tray.at(p),
            Shaped::Gather(gather) => gather.at(p),
        }
    }

    fn thick(&self) -> f32 {
        // Only the tray has its place on the bench from the lower side of the leather.
        if let Shaped::Tray(tray) = self { tray.thick } else { 0.0 }
    }

    /// The new place and turn of a point. The turn follows the surface.
    pub fn place(&self, p: Vec3) -> (Isometry3d, f32) {
        const STEP: f32 = 0.05;
        let q = Vec2::new(p.x, -p.z);
        let x = self.at(q + Vec2::X * STEP) - self.at(q - Vec2::X * STEP);
        let down = self.at(q - Vec2::Y * STEP) - self.at(q + Vec2::Y * STEP);
        let up = down.cross(x).normalize_or(Vec3::Y);
        let x = x.normalize_or(Vec3::X);
        let turn = Quat::from_mat3(&Mat3::from_cols(x, up, x.cross(up)));
        let high = p.y - self.thick() / 2.0;
        (Isometry3d::new(self.at(q) + up * high, turn), 0.0)
    }

    pub fn rows(&self) -> Vec<Row> {
        let lines = |normal: Vec2, from: f32, to: f32, step: f32| {
            let count = ((to - from) / step).ceil().max(1.0) as usize;
            (0..=count)
                .map(move |i| Row { normal, at: from + (to - from) * i as f32 / count as f32 })
        };
        match self {
            Shaped::Roll(roll) => {
                let mut rows: Vec<Row> = lines(Vec2::X, roll.from, roll.to, 1.1).collect();
                if let Some(fringe) = &roll.fringe {
                    rows.extend(lines(Vec2::Y, fringe.low, fringe.top, 7.0));
                }
                rows
            }
            Shaped::Tray(tray) => {
                let mut rows = Vec::new();
                for (normal, half) in [(Vec2::X, tray.half.x), (Vec2::Y, tray.half.y)] {
                    // The sides bend near the corners, so the ends of the base also need points.
                    rows.extend(lines(normal, -half + 14.0, half - 14.0, 12.0));
                    for side in [-1.0, 1.0] {
                        rows.extend(
                            lines(normal, half - 14.0, half + tray.wall, 1.6)
                                .map(|row| Row { at: row.at * side, ..row }),
                        );
                    }
                }
                rows
            }
            Shaped::Gather(gather) => {
                let half = gather.line.len() as f32 - 1.0;
                let across = |normal| lines(normal, -half, half, 2.5);
                across(Vec2::X).chain(across(Vec2::Y)).collect()
            }
        }
    }
}

impl Roll {
    pub fn new(from: f32, to: f32, thick: f32, inside_mm: f32, gap_mm: f32) -> Self {
        let radius = (inside_mm + thick) / 2.0;
        Self { from, to, radius, pitch: thick + gap_mm, fringe: None }
    }

    /// The angle and the radius at an x of the piece.
    fn turn(&self, x: f32) -> (f32, f32) {
        let along = (x - self.from).max(-1.0);
        let per_rad = self.pitch / TAU;
        // The length of the spiral: radius * angle + per_rad * angle² / 2.
        let root = (self.radius * self.radius + 2.0 * per_rad * along).max(0.0).sqrt();
        let angle = (root - self.radius) / per_rad;
        (angle, root)
    }

    /// The radius of the outer layer, in the middle of the leather.
    pub fn outside(&self) -> f32 {
        self.turn(self.to).1
    }

    fn at(&self, p: Vec2) -> Vec3 {
        let (angle, radius) = self.turn(p.x);
        // The first layer starts below, so that the end of the roll is not on top.
        let first = PI * 1.25 - self.turn(self.to).0;
        let on_roll = |angle: f32| {
            let (sin, cos) = (angle + first).sin_cos();
            Vec3::new(sin, cos, 0.0)
        };
        let mut at = on_roll(angle) * radius - Vec3::Z * p.y;
        if let Some(fringe) = self.fringe.as_ref().filter(|f| p.y < f.top) {
            let down = ((fringe.top - p.y) / (fringe.top - fringe.low)).clamp(0.0, 1.0);
            // One strip moves in one direction, so it does not become wider.
            let (middle, end) = fringe.strip(p.x);
            let out = on_roll(self.turn(middle).0);
            at += (out * end.x + Vec3::new(out.y, -out.x, 0.0) * end.y) * down * down;
        }
        at
    }
}

impl Tray {
    const BEND_MM: f32 = 5.0;
    /// The sides lean out by this angle.
    const LEAN_RAD: f32 = 0.16;

    /// How far a side is out of the base, and its height, `u` mm after the edge of the base.
    fn side(&self, u: f32) -> Vec2 {
        let full = PI / 2.0 - Self::LEAN_RAD;
        let start = u + Self::BEND_MM * 0.5;
        if start <= 0.0 {
            return Vec2::new(u, 0.0);
        }
        let angle = (start / Self::BEND_MM).min(full);
        let (sin, cos) = angle.sin_cos();
        let round = Vec2::new(sin, 1.0 - cos) * Self::BEND_MM;
        let rest = (start - Self::BEND_MM * full).max(0.0);
        round + Vec2::new(cos, sin) * rest - Vec2::X * Self::BEND_MM * 0.5
    }

    /// The quarter with positive x and y.
    fn quarter(&self, p: Vec2) -> Vec3 {
        let (u, v) = (p.x - self.half.x, p.y - self.half.y);
        // The two halves are equal. This is the half at the side with the larger u.
        if v > u {
            let p = Tray { half: self.half.yx(), ..*self }.quarter(p.yx());
            return Vec3::new(-p.z, p.y, -p.x);
        }
        let side = self.side(u);
        let wall = Vec2::new(self.half.x + side.x, p.y);
        if v <= 0.0 {
            return Vec3::new(wall.x, side.y, -wall.y);
        }
        // The corner goes out at 45 degrees. Its two layers touch, and the fold between them is
        // round.
        let to_fold = (u - v) * FRAC_1_SQRT_2;
        let space = self.thick / 2.0 + TOUCH_MM;
        let round = (1.0 - to_fold / (space * PI / 2.0)).clamp(0.0, 1.0);
        let apart = space * (1.0 - round * round).sqrt();
        let start = self.half + side.x * 0.8;
        let out = Vec2::splat(FRAC_1_SQRT_2);
        let ear = start + out * (v * 0.96) + Vec2::new(out.x, -out.y) * apart;
        let part = (v / (0.3 * u + 1.0)).clamp(0.0, 1.0);
        let at = wall.lerp(ear, part * part * (3.0 - 2.0 * part));
        Vec3::new(at.x, side.y, -at.y)
    }

    fn at(&self, p: Vec2) -> Vec3 {
        let q = self.quarter(p.abs());
        let sign = |v: f32| if v < 0.0 { -1.0 } else { 1.0 };
        Vec3::new(q.x * sign(p.x), q.y + self.thick / 2.0, q.z * sign(p.y))
    }
}

impl Gather {
    /// The lace is `lace_mm` from the centre of the disc.
    pub fn new(radius: f32, lace_mm: f32, holes: usize) -> Self {
        // The direction of the leather, from the flat base to the edge. The numbers are parts of
        // the distance to the lace.
        const BASE: f32 = 0.27;
        const CLOSED: f32 = 0.75;
        const NECK: f32 = 0.91;
        let smooth = |x: f32| x * x * (3.0 - 2.0 * x);
        let (inward, outward) = (140f32.to_radians(), 78f32.to_radians());
        let mut at = Vec2::ZERO;
        let mut line = vec![at];
        for i in 0..radius.ceil() as usize {
            let s = (i as f32 + 0.5) / lace_mm;
            let angle = if s < CLOSED {
                inward * smooth(((s - BASE) / (CLOSED - BASE)).max(0.0))
            } else {
                let part = (s - NECK) / (radius / lace_mm - NECK);
                inward + (outward - inward) * smooth(part.clamp(0.0, 1.0))
            };
            at += Vec2::from_angle(angle);
            line.push(at);
        }
        Self { waves: holes as f32 / 2.0, lace_mm, line }
    }

    /// The distance from the axis and the height, `s` mm from the centre.
    pub fn line_at(&self, s: f32) -> Vec2 {
        let i = (s.max(0.0) as usize).min(self.line.len() - 2);
        self.line[i] + (self.line[i + 1] - self.line[i]) * (s - i as f32)
    }

    fn at(&self, p: Vec2) -> Vec3 {
        let s = p.length();
        let line = self.line_at(s);
        let angle = p.to_angle();
        // The ring of leather is longer than the ring of the pouch. The rest goes into waves.
        let longer = (s / line.x.max(0.1)).max(1.0);
        let wave = 0.5 * PI * (longer * longer - 1.0).sqrt() * line.x / self.waves;
        // No two folds of a real pouch are equal.
        let own = 0.5 * (3.0 * angle + 1.0).sin() + 0.5 * (5.0 * angle).sin();
        let radius =
            line.x + wave.min(0.6 * line.x) * (0.75 + 0.25 * own) * (self.waves * angle).cos();
        // Above the lace, the folds also lean to a side and up or down.
        let free = ((s - self.lace_mm) / 12.0).max(0.0);
        let high = line.y + 2.5 * free * (4.0 * angle + 2.0).sin();
        let angle = angle + 0.16 * free * (2.0 * angle).sin();
        Vec3::new(radius * angle.cos(), -high, -radius * angle.sin())
    }
}

/// Gives the finished item its form. `fitted` has the parts that hang in folds.
pub fn close(work: &ItemWork, job: &Job, group: &mut [PieceDrawing], fitted: &mut Vec<Fitted>) {
    let Some(closed) = job.item.closed.as_ref().filter(|_| work.step().is_none()) else { return };
    let find = |id: &str| group.iter().position(|d| d.id == *id);
    match closed {
        Closed::Rolled { piece, around, inside_mm, gap_mm, fringe_from } => {
            let Some(main) = find(piece) else { return };
            let (low, high) = leather_data::shape::bounds(&group[main].view.outline);
            let thick = group[main].view.thickness_mm;
            let mut roll = Roll::new(low.x, high.x, thick, *inside_mm, *gap_mm);
            roll.fringe = fringe_from.map(|top| Fringe::new(top, &group[main].view.outline));
            let base = mm(group[main].place);
            if let Some(core) = around.as_ref().and_then(|id| find(id)) {
                // The centre of the flat piece goes to the axis of the roll. Its parts follow.
                let to_piece = base.inverse();
                let places = surface(&group[core]);
                let places = places.iter().map(|p| to_piece * *p);
                let (low, high) = places
                    .map(|p| (p, p))
                    .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
                    .unwrap_or_default();
                let middle = (low + high) / 2.0 * Vec3::new(1.0, 1.0, 0.0);
                let to = base * Isometry3d::from_translation(-middle) * to_piece;
                group[core].place = world(to * mm(group[core].place));
                for part in fitted.iter_mut() {
                    part.place = world(to * mm(part.place));
                }
            }
            let own = group[main].place;
            for drawing in group.iter_mut().filter(|d| Some(&d.id) != around.as_ref()) {
                let to = (own.inverse()) * drawing.place;
                drawing.extra.form.shape(mm(to), Shaped::Roll(roll.clone()));
            }
        }
        Closed::Tray { piece, base_mm } => {
            let Some(main) = find(piece) else { return };
            let (_, high) = leather_data::shape::bounds(&group[main].view.outline);
            let half = Vec2::from(*base_mm) / 2.0;
            let thick = group[main].view.thickness_mm;
            let tray = Tray { half, wall: high.x - half.x, thick };
            // Small parts on the base stay flat.
            group[main].extra.form.shape(Isometry3d::IDENTITY, Shaped::Tray(tray));
        }
        Closed::Gathered { piece, lace } => {
            let Some(main) = find(piece) else { return };
            let Some(lace) = job.fittings().find(|f| f.id == *lace) else { return };
            let (_, high) = leather_data::shape::bounds(&group[main].view.outline);
            let ring = Vec2::from(holes(job, lace)[0]).length();
            let gather = Gather::new(high.x, ring, lace.holes.len());
            // The opening goes up, and the ends of the lace come to the front.
            let over = Quat::from_rotation_y(-PI / 2.0) * Quat::from_rotation_x(PI);
            let place = Isometry3d::from_rotation(over);
            let drawing = &mut group[main];
            drawing.place = place;
            drawing.extra.form = default();
            fitted.push(Fitted { what: What::LeatherLace(tied(&gather, ring)), place });
            drawing.extra.form.shape(Isometry3d::IDENTITY, Shaped::Gather(gather));
        }
    }
}

/// The holes of a fitting that are on the first piece.
fn holes(job: &Job, fitting: &Fitting) -> Vec<[f32; 2]> {
    let hole = |name: &String| {
        let (piece, hole) = name.split_once('.')?;
        job.piece(piece)?.holes.iter().find(|h| h.id == hole).map(|h| h.at)
    };
    fitting.holes.iter().filter_map(hole).collect()
}

/// The lace of a closed pouch, upside down as the pouch: a ring through all holes, and two ends.
fn tied(gather: &Gather, lace_mm: f32) -> Vec<Vec<Vec3>> {
    const ENDS_MM: f32 = 46.0;
    let neck = gather.line_at(lace_mm);
    let half = PI / (2.0 * gather.waves);
    let on_ring = |angle: f32| Vec3::new(neck.x * angle.cos(), -neck.y, -neck.x * angle.sin());
    let ring = (0..=60).map(|i| on_ring(half + (TAU - 2.0 * half) * i as f32 / 60.0)).collect();
    let mut lines = vec![ring];
    let widest = gather.line.iter().map(|p| p.x).fold(0.0, f32::max) + 5.0;
    for side in [-1.0, 1.0] {
        let start = on_ring(side * half);
        // Out of the hole, over the folds, then down along the pouch.
        let points = [
            start,
            Vec3::new(neck.x * 1.7, start.y - 1.0, start.z * 1.3),
            Vec3::new(widest, start.y + 12.0, start.z * 1.9),
            Vec3::new(widest + 2.0, start.y + ENDS_MM * 0.8, start.z * 2.6),
        ];
        lines.push(curve(points));
    }
    lines
}

/// A smooth line from the first to the last of four points.
fn curve([a, b, c, d]: [Vec3; 4]) -> Vec<Vec3> {
    let point = |i: usize| {
        let t = i as f32 / 24.0;
        let s = 1.0 - t;
        a * s * s * s + b * 3.0 * s * s * t + c * 3.0 * s * t * t + d * t * t * t
    };
    (0..=24).map(point).collect()
}

/// A lace that goes through the first `count` holes of a flat piece, down and up in turn.
pub fn flat_lace(
    job: &Job,
    fitting: &Fitting,
    group: &[PieceDrawing],
    count: usize,
) -> Option<Fitted> {
    let (piece, _) = fitting.holes.first()?.split_once('.')?;
    let drawing = group.iter().find(|d| d.id == piece)?;
    let thick = drawing.view.thickness_mm;
    let holes = holes(job, fitting);
    if count < 2 {
        return None;
    }
    let mut line = Vec::new();
    for (i, pair) in holes[..count.min(holes.len())].windows(2).enumerate() {
        let [a, b] = [pair[0], pair[1]].map(Vec2::from);
        let high = if i % 2 == 0 { thick + LACE_MM } else { -LACE_MM * 0.6 };
        for (part, high) in [(0.0, thick / 2.0), (0.12, high), (0.5, high), (0.88, high)] {
            let p = a.lerp(b, part);
            line.push(Vec3::new(p.x, high, -p.y));
        }
        line.push(Vec3::new(b.x, thick / 2.0, -b.y));
    }
    line.dedup();
    Some(Fitted { what: What::LeatherLace(vec![line]), place: drawing.place })
}

/// True for a lace that goes through the holes of its fitting.
pub fn is_lace(fitting: &Fitting) -> bool {
    fitting.hardware.starts_with("leather_lace")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The leather can bend. It cannot become much longer or shorter.
    fn check_length(shaped: &Shaped, points: &[Vec2], most: f32) {
        for p in points {
            for way in [Vec2::X, Vec2::Y] {
                let part = (shaped.at(*p + way * 0.1) - shaped.at(*p - way * 0.1)).length() / 0.2;
                assert!((1.0 / most..most).contains(&part), "{p}: {way} becomes {part}");
            }
        }
    }

    #[test]
    fn a_roll_keeps_the_length_of_the_leather() {
        let roll = Roll::new(-55.0, 55.0, 1.2, 9.0, 0.15);
        assert!((8.0..11.0).contains(&roll.outside()), "{}", roll.outside());
        let points: Vec<Vec2> = (-53..53).map(|x| Vec2::new(x as f32, 10.0)).collect();
        check_length(&Shaped::Roll(roll), &points, 1.03);
    }

    #[test]
    fn the_layers_of_a_roll_do_not_touch() {
        let roll = Roll::new(-55.0, 55.0, 1.2, 9.0, 0.15);
        let (angle, radius) = roll.turn(-20.0);
        let next = (-200..550).map(|x| roll.turn(x as f32 / 10.0));
        let next =
            next.min_by(|a, b| (a.0 - angle - TAU).abs().total_cmp(&(b.0 - angle - TAU).abs()));
        assert!((next.unwrap().1 - radius - 1.35).abs() < 0.02);
    }

    #[test]
    fn the_corners_of_a_tray_are_pinched() {
        let tray = Tray { half: Vec2::new(85.0, 60.0), wall: 32.0, thick: 2.0 };
        // The two holes of a corner lie on each other, one layer apart.
        let [a, b] = [Vec2::new(107.0, 69.0), Vec2::new(94.0, 82.0)].map(|p| tray.at(p));
        assert!((1.9..2.6).contains(&a.distance(b)), "{a} {b}");
        // The sides go up, and the base stays on the bench.
        assert!(tray.at(Vec2::new(117.0, 0.0)).y > 28.0);
        assert_eq!(tray.at(Vec2::new(20.0, -30.0)), Vec3::new(20.0, 1.0, 30.0));
        // No gap at the fold of a corner.
        let near = |by: f32| tray.at(Vec2::new(105.0 + by, 80.0 - by));
        assert!(near(0.01).distance(near(-0.01)) < 0.4);
        let sides: Vec<Vec2> = (-6..=6).map(|i| Vec2::new(100.0, i as f32 * 9.0)).collect();
        check_length(&Shaped::Tray(tray), &sides, 1.1);
    }

    #[test]
    fn the_grain_of_a_pouch_is_outside() {
        let gather = Shaped::Gather(Gather::new(100.0, 88.0, 20));
        // At the widest place, the grain looks away from the axis.
        for p in [Vec2::new(52.0, 0.0), Vec2::new(0.0, -52.0)] {
            let place = gather.place(Vec3::new(p.x, 0.0, -p.y)).0;
            let at = Vec3::from(place.translation) * Vec3::new(1.0, 0.0, 1.0);
            assert!((place.rotation * Vec3::Y).dot(at.normalize()) > 0.4, "{p}");
        }
        // Each hole is on the ring of the lace.
        let Shaped::Gather(gather) = gather else { unreachable!() };
        let neck = gather.line_at(88.0).x;
        for i in 0..20 {
            let p = Vec2::from_angle(TAU * (i as f32 + 0.5) / 20.0) * 88.0;
            let at = gather.at(p) * Vec3::new(1.0, 0.0, 1.0);
            assert!((at.length() - neck).abs() < 0.1);
        }
    }
}
