//! Tools for the edge of the leather: sand, bevel, burnish, paint and fold.

use std::f32::consts::{PI, TAU};

use bevy::color::Color;
use bevy::math::{Quat, Vec2, Vec3};
use bevy::transform::components::Transform;

use crate::iso;
use crate::model::{Joint, Motion, ToolModel};
use crate::noise::{Rng, fbm, noise};
use crate::outline::{Outline, circle, round_each, rounded_rect};
use crate::shape::{Shape, smooth_path};
use crate::surface::Surface;
use crate::text;

// ---------------------------------------------------------------- help functions

/// From 0 at `a` to 1 at `b`, with soft ends.
pub(super) fn ramp(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

pub(super) fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// A hill with height 1 at 0.
pub(super) fn hill(x: f32, width: f32) -> f32 {
    (-(x / width).powi(2)).exp()
}

/// A soft curve through (x, y) points. It does not go above or below its neighbours.
pub(super) fn curve(points: &[(f32, f32)], x: f32) -> f32 {
    let n = points.len();
    let i = points.partition_point(|p| p.0 <= x).clamp(1, n - 1);
    let slope = |k: usize| {
        if k == 0 || k == n - 1 {
            let j = k.clamp(1, n - 1);
            return (points[j].1 - points[j - 1].1) / (points[j].0 - points[j - 1].0);
        }
        let a = (points[k].1 - points[k - 1].1) / (points[k].0 - points[k - 1].0);
        let b = (points[k + 1].1 - points[k].1) / (points[k + 1].0 - points[k].0);
        if a * b <= 0.0 { 0.0 } else { 2.0 * a * b / (a + b) }
    };
    let (a, b) = (points[i - 1], points[i]);
    let w = b.0 - a.0;
    let t = ((x - a.0) / w).clamp(0.0, 1.0);
    let (t2, t3) = (t * t, t * t * t);
    a.1 * (2.0 * t3 - 3.0 * t2 + 1.0)
        + slope(i - 1) * w * (t3 - 2.0 * t2 + t)
        + b.1 * (3.0 * t2 - 2.0 * t3)
        + slope(i) * w * (t3 - t2)
}

/// Heights from `from` to `to`. They are close together at both ends and near each fine place
/// (centre, half width).
pub(super) fn rows(from: f32, to: f32, count: usize, fine: &[(f32, f32)]) -> Vec<f32> {
    let mut all: Vec<f32> = (0..=count)
        .map(|i| mix(from, to, 0.5 - 0.5 * (PI * i as f32 / count as f32).cos()))
        .collect();
    for (centre, half) in fine {
        all.extend((0..=10).map(|i| centre + half * (i as f32 / 5.0 - 1.0)));
    }
    all.retain(|y| (from..=to).contains(y));
    all.sort_by(f32::total_cmp);
    all.dedup_by(|a, b| (*a - *b).abs() < 5e-4);
    all
}

/// The part of the full radius near a round end, `d` cm from the end.
pub(super) fn dome(d: f32, height: f32) -> f32 {
    let t = (1.0 - d / height).clamp(0.0, 1.0);
    (1.0 - t * t).max(0.0).sqrt()
}

/// A solid turned part. `radius(y)` gives the profile. Both ends close on the axis.
fn turned(heights: &[f32], sides: usize, radius: impl Fn(f32) -> f32) -> Shape {
    let mut profile = vec![Vec2::new(0.0, heights[0])];
    profile.extend(heights.iter().map(|&y| Vec2::new(radius(y).max(0.0), y)));
    profile.push(Vec2::new(0.0, heights[heights.len() - 1]));
    Shape::lathe(&profile, sides)
}

/// A solid turned part from (radius, height, round of this corner).
pub(super) fn turned_corners(points: &[(f32, f32, f32)], sides: usize) -> Shape {
    let corners: Vec<_> = points.iter().map(|p| (Vec2::new(p.0, p.1), p.2)).collect();
    Shape::lathe(&round_each(&corners, 5), sides)
}

/// A thin sheet. `f(u, v)` gives the upper and the lower point. x follows u and z follows v.
fn sheet(nu: usize, nv: usize, f: impl Fn(f32, f32) -> (Vec3, Vec3)) -> Shape {
    let mut points = Vec::new();
    for i in 0..=nu {
        for j in 0..=nv {
            let (a, b) = f(i as f32 / nu as f32, j as f32 / nv as f32);
            points.extend([a, b]);
        }
    }
    let at = |i: usize, j: usize, side: usize| (2 * (i * (nv + 1) + j) + side) as u32;
    let mut faces = Vec::new();
    let mut quad = |a: u32, b: u32, c: u32, d: u32| faces.extend([[a, b, c], [a, c, d]]);
    for i in 0..nu {
        for j in 0..nv {
            quad(at(i, j, 0), at(i, j + 1, 0), at(i + 1, j + 1, 0), at(i + 1, j, 0));
            quad(at(i, j, 1), at(i + 1, j, 1), at(i + 1, j + 1, 1), at(i, j + 1, 1));
        }
        quad(at(i, 0, 0), at(i + 1, 0, 0), at(i + 1, 0, 1), at(i, 0, 1));
        quad(at(i, nv, 0), at(i, nv, 1), at(i + 1, nv, 1), at(i + 1, nv, 0));
    }
    for j in 0..nv {
        quad(at(0, j, 0), at(0, j, 1), at(0, j + 1, 1), at(0, j + 1, 0));
        quad(at(nu, j, 0), at(nu, j + 1, 0), at(nu, j + 1, 1), at(nu, j, 1));
    }
    Shape::from_triangles(&points, faces)
}

// ---------------------------------------------------------------- sanding stick

/// A flat wooden stick with sandpaper on both wide faces: 320 below, 180 on top.
///
/// It lies flat on the edge and moves along X. The origin is the middle of the lower paper.
/// Turn it 180 degrees around X to use the 180 side.
pub fn sanding_stick() -> ToolModel {
    const LONG: f32 = 18.0;
    const WIDE: f32 = 2.5;
    const HIGH: f32 = 0.8;
    const PAPER: f32 = 0.046;
    // The end with the hole has no paper, so the wood is not in the middle.
    const OFF: f32 = -0.55;

    let outline = Outline::new(rounded_rect(Vec2::new(OFF, 0.0), Vec2::new(LONG, WIDE), 0.16, 8))
        .with_hole(circle(Vec2::new(OFF - LONG / 2.0 + 0.62, 0.0), 0.24, 48));
    let uneven = |p: Vec3| p + Vec3::Z * 0.012 * noise(p * 0.35);
    let wood = Shape::extrude_steps(&outline, HIGH, 0.055, 5)
        .turned_x(90.0)
        .moved(0.0, PAPER + HIGH, 0.0)
        .bent(uneven);

    // One paper on a face that looks up, with y = 0 on the wood.
    let paper = |seed: f32, lift: [f32; 4]| {
        let (hx, hz) = (8.1, 1.22);
        let place = move |u: f32, v: f32| {
            let v = v * 2.0 - 1.0;
            let u = u * 2.0 - 1.0;
            // More points near the edges.
            let v = mix(v, (v * PI / 2.0).sin(), 0.65);
            let z = v * (hz + 0.008 * noise(Vec3::new(u * 9.0, seed, 0.0)));
            let (kx, kz) = (usize::from(u > 0.0), usize::from(z > 0.0));
            let amount = lift[kx * 2 + kz];
            // Corners become round when they rub on the leather.
            let r = 0.10 + amount * 1.6;
            let over = (z.abs() - (hz - r)).clamp(0.0, r);
            let cut = r - (r * r - over * over).max(0.0).sqrt();
            let end = hx - cut + 0.010 * noise(Vec3::new(z * 5.0, seed, u.signum() * 3.0));
            let u = mix(u, (u * PI / 2.0).sin(), 0.55);
            let x = u * end;
            let reach = (hx - x.abs()) + (hz - z.abs());
            let t = (1.0 - reach / 1.5).max(0.0);
            let curl = amount * t * t + 0.003 * noise(Vec3::new(x * 1.3, seed, z * 1.3));
            Vec3::new(x - x.signum() * curl * 0.25, curl.max(0.0), z)
        };
        let up = Vec3::Y;
        let back = sheet(110, 18, move |u, v| {
            let p = place(u, v);
            (p + up * 0.031, p - up * 0.004)
        });
        let grit = sheet(110, 18, move |u, v| {
            let p = place(u, v);
            (p + up * PAPER, p + up * 0.030)
        })
        .marked(move |p, m| {
            // Leather dust stays in the middle. The edges and the ends stay cleaner.
            let q = Vec3::new(p.x * 0.55, seed, p.z * 1.4);
            let middle = 1.0 - ramp(2.2, 6.6, p.x.abs() + 1.1 * noise(q));
            let across = 1.0 - 0.55 * ramp(0.75, 1.25, p.z.abs() + 0.25 * noise(q * 2.0));
            let lines = 0.80 + 0.20 * noise(Vec3::new(p.x * 0.8, seed, p.z * 9.0));
            crate::shape::Mark { mask: (0.62 * middle * across * lines).clamp(0.0, 1.0), ..m }
        });
        (back, grit)
    };
    let (back_a, grit_a) = paper(3.0, [0.0, 0.10, 0.02, 0.0]);
    let (back_b, grit_b) = paper(8.0, [0.03, 0.0, 0.015, 0.13]);
    let down = |s: Shape| s.turned_x(180.0).moved(0.0, PAPER, 0.0);
    let top = |s: Shape| s.moved(0.0, PAPER + HIGH, 0.0);

    let kraft = Surface::plastic(Color::srgb(0.70, 0.60, 0.46)).roughness(0.85).age(0.6);
    let number = |s: &str, x: f32| {
        text::raised(s, 0.34, 0.045, 0.002)
            .moved(x, PAPER + HIGH / 2.0, WIDE / 2.0 - 0.0005)
            .bent(uneven)
    };
    ToolModel::default()
        .part(
            "stick",
            Surface::beech().along(Vec3::X).age(0.5).gloss(0.0).scale(0.7).seed(2.0),
            wood,
        )
        .part("fine paper", kraft.seed(1.0), down(back_a))
        .part(
            "fine grit",
            Surface::sandpaper()
                .scale(0.8)
                .colors(Color::srgb(0.40, 0.36, 0.34), Color::srgb(0.17, 0.15, 0.15))
                .seed(4.0),
            down(grit_a),
        )
        .part("coarse paper", kraft.seed(6.0), top(back_b))
        .part(
            "coarse grit",
            Surface::sandpaper()
                .colors(Color::srgb(0.60, 0.41, 0.30), Color::srgb(0.32, 0.20, 0.14))
                .scale(1.15)
                .relief(1.4)
                .seed(5.0),
            top(grit_b),
        )
        .part("number", Surface::ink(), number("180", -8.35))
        .view("corner", Vec3::new(7.4, 0.8, 0.6), Vec3::new(0.8, 0.75, 1.0), 3.4)
        .view("dust", Vec3::new(2.6, 0.8, 0.4), Vec3::new(0.2, 1.0, 0.8), 5.5)
        .view("hole", Vec3::new(-8.3, 0.6, 0.6), Vec3::new(-0.7, 0.8, 1.0), 4.0)
}

// ---------------------------------------------------------------- edge beveler

/// How far the handle leans back over the leather, in degrees.
const BEVELER_LEAN: f32 = 34.0;

/// The bent centre line of the steel. `u` is the length along it: 0 at the cutting edge, more
/// than 0 in the toes, less than 0 in the shank.
struct Bend {
    from: f32,
    step: f32,
    at: Vec<(Vec2, f32)>,
}

impl Bend {
    fn new(from: f32, to: f32) -> Self {
        let step = 0.002;
        let angle = |u: f32| {
            let back = -BEVELER_LEAN * (1.0 - ramp(-1.75, -0.05, u));
            (back + 11.0 * ramp(0.0, 0.55, u)).to_radians()
        };
        let count = ((to - from) / step).ceil() as usize;
        let mut at = Vec::with_capacity(count + 1);
        let mut p = Vec2::ZERO;
        for i in 0..=count {
            let u = from + step * i as f32;
            at.push((p, angle(u)));
            p += Vec2::from_angle(angle(u + step / 2.0)) * step;
        }
        let mut bend = Self { from, step, at };
        let zero = bend.point(0.0, 0.0);
        for (p, _) in &mut bend.at {
            *p -= zero.truncate();
        }
        bend
    }

    /// The place `v` cm above the centre line.
    fn point(&self, u: f32, v: f32) -> Vec3 {
        let k = ((u - self.from) / self.step).clamp(0.0, self.at.len() as f32 - 1.001);
        let (i, t) = (k as usize, k.fract());
        let (a, b) = (self.at[i], self.at[i + 1]);
        (a.0.lerp(b.0, t) + Vec2::from_angle(mix(a.1, b.1, t)).perp() * v).extend(0.0)
    }
}

/// Half of the thickness of the steel near the cutting edge.
const TIP_HALF: f32 = 0.088;
/// Half of the width of the slot between the toes. The bevel on the leather is about this wide.
const SLOT_HALF: f32 = 0.085;
/// How deep the hollow is in the lower side.
const HOLLOW: f32 = 0.052;

/// The end of the straight part of the toes.
const TOE: f32 = 0.26;

/// Half of the height, half of the width and the edge round of the steel.
fn beveler_section(u: f32) -> Vec3 {
    let stem = mix(0.225, 0.165, ramp(-5.2, -2.6, u));
    let v = mix(stem, TIP_HALF, ramp(-3.1, -1.15, u)) * (1.0 - 0.45 * ramp(0.02, 0.45, u));
    let w = mix(stem, 0.262, ramp(-2.7, -0.75, u)) + 0.018 * ramp(-0.2, 0.3, u);
    Vec3::new(v, w, mix(stem, 0.028, ramp(-2.9, -1.3, u)).min(v))
}

/// One half of the steel at the length `u`: a row of (side, height) points. It starts at the
/// inner end of the lower face, goes around the outer side and comes back on the upper face.
/// Then it goes down into the slot. The last point is the first point where the slot is open.
fn beveler_half(u: f32) -> Vec<Vec2> {
    let s = beveler_section(u);
    let (mut high, mut wide, mut round) = (s.x, s.y, s.z);
    let mut wall = SLOT_HALF;
    let toe = (wide - SLOT_HALF) / 2.0;
    if u > TOE {
        let middle = SLOT_HALF + toe;
        let half = toe * dome(toe - (u - TOE), toe).max(0.0004);
        (wide, wall) = (middle + half, middle - half);
        round = round.min(half * 0.9);
        high -= 0.026 * (1.0 - dome(TOE + toe - u, 0.026));
    }
    round = round.min(high);

    // The slot is a round channel that slopes down to the front.
    let (sin, cos) = 23f32.to_radians().sin_cos();
    let deep = |v: f32| (v + TIP_HALF - HOLLOW) * cos + u * sin;
    let height = |n: f32| (n - u * sin) / cos - TIP_HALF + HOLLOW;
    let floor = |w: f32| height(SLOT_HALF - (SLOT_HALF.powi(2) - w * w).max(0.0).sqrt());
    // The hollow is round too. It goes out in the shank.
    let r = 0.15;
    let centre = -high - r + mix(-0.03, HOLLOW, ramp(-1.25, -0.35, u));
    let below = |w: f32| (centre + (r * r - w * w).max(0.0).sqrt()).max(-high);
    let hollow_end = (r * r - (high + centre).powi(2)).max(0.0).sqrt();
    let hollow_end = if centre + r > -high { hollow_end } else { 0.0 };

    // Where the slot meets the hollow: the cutting edge.
    let inner = if floor(0.0) >= below(0.0) {
        0.0
    } else if wall > SLOT_HALF || floor(SLOT_HALF) < below(SLOT_HALF) {
        wall
    } else {
        let (mut low, mut top) = (0.0, SLOT_HALF);
        for _ in 0..30 {
            let w = (low + top) / 2.0;
            if floor(w) < below(w) { low = w } else { top = w }
        }
        low
    };
    // Where the slot meets the upper face.
    let rim = if deep(high) >= SLOT_HALF {
        wall
    } else if deep(high) > 0.0 {
        (SLOT_HALF.powi(2) - (SLOT_HALF - deep(high)).powi(2)).sqrt()
    } else {
        0.0
    };

    let mut out = Vec::new();
    let crease = hollow_end.min(wide - round).max(inner);
    out.extend((0..8).map(|i| mix(inner, crease, i as f32 / 8.0)).map(|w| Vec2::new(w, below(w))));
    out.extend((0..5).map(|i| Vec2::new(mix(crease, wide - round, i as f32 / 5.0), -high)));
    for (side, start) in [(-1.0, -PI / 2.0), (1.0, 0.0)] {
        let middle = Vec2::new(wide - round, side * (high - round));
        out.extend(
            (0..=8).map(|i| middle + Vec2::from_angle(start + PI / 2.0 * i as f32 / 8.0) * round),
        );
    }
    out.extend((1..=6).map(|i| Vec2::new(mix(wide - round, rim, i as f32 / 6.0), high)));
    // Down the wall, then along the round floor.
    let turn = |w: f32| (w / SLOT_HALF).clamp(0.0, 1.0).asin();
    let wall_end = if deep(high) >= SLOT_HALF { height(SLOT_HALF).max(below(wall)) } else { high };
    let straight = high - wall_end;
    let bow = if inner < wall { (turn(rim) - turn(inner)) * SLOT_HALF } else { 0.0 };
    let all = (straight + bow).max(1e-9);
    out.extend((1..=14).map(|i| {
        let d = all * i as f32 / 14.0;
        if d <= straight {
            Vec2::new(rim, high - d)
        } else {
            let w = SLOT_HALF * (turn(rim) - (d - straight) / SLOT_HALF).sin();
            Vec2::new(w, floor(w).min(high))
        }
    }));
    let last = out.len() - 1;
    if inner > 0.0 {
        out[last] = out[0];
    } else {
        out[last].x = 0.0;
    }
    out
}

/// The steel before the bend: x is the length, y the height, z the side.
fn beveler_steel() -> Shape {
    let toe = (beveler_section(TOE + 0.1).y - SLOT_HALF) / 2.0;
    // The rows are close together where the edge and the slot start.
    let slot = -(2.0 * TIP_HALF - HOLLOW) / 23f32.to_radians().tan();
    let mut at: Vec<f32> = (0..=26).map(|i| TOE * (i as f32 / 26.0).powi(2)).collect();
    at.extend((0..=16).map(|i| slot * (1.0 - (i as f32 / 16.0).powi(2))));
    at.extend((1..=16).map(|i| TOE + toe * (PI / 2.0 * i as f32 / 16.0).sin()));
    let (mut u, mut step) = (slot, 0.02);
    while u > -5.3 {
        u -= step;
        step = (step * 1.1f32).min(0.13);
        at.push(u);
    }
    at.sort_by(f32::total_cmp);
    at.dedup_by(|a, b| (*a - *b).abs() < 1e-4);

    let mut points = Vec::new();
    for &u in &at {
        points.extend(beveler_half(u).iter().map(|p| Vec3::new(u, p.y, p.x)));
    }
    let row = points.len() / at.len();
    let mut faces = Vec::new();
    for i in 0..at.len() - 1 {
        for j in 0..row - 1 {
            let (a, b) = ((i * row + j) as u32, (i * row + j + 1) as u32);
            let (c, d) = (b + row as u32, a + row as u32);
            let place = |k: u32| points[k as usize];
            if place(a).distance_squared(place(c)) < place(b).distance_squared(place(d)) {
                faces.extend([[a, c, b], [a, d, c]]);
            } else {
                faces.extend([[a, d, b], [b, d, c]]);
            }
        }
    }
    let half = Shape::from_triangles(&points, faces);
    let other = half.clone().placed(Transform::from_scale(Vec3::new(1.0, 1.0, -1.0)));
    half.and(other)
}

/// Cuts the sharp corner off a leather edge. It has a pear handle, a brass ferrule and a steel
/// shank that becomes a fork with two round toes.
///
/// The sharp hollow edge is at the inner end of the slot, at the origin. The toes ride on the
/// leather and the chip comes up through the slot. It moves to +X. To cut a corner, turn the tool
/// 45 degrees around X: then one toe is on the face and one toe is on the edge.
pub fn edge_beveler() -> ToolModel {
    let bend = Bend::new(-5.6, 0.7);
    let lift = TIP_HALF - HOLLOW;

    let steel = beveler_steel().bent(|p| bend.point(p.x, p.y + lift) + Vec3::Z * p.z);
    // The size number, pressed into the flat part.
    let number = text::raised("2", 0.21, 0.024, 0.0025).turned_x(-90.0).turned_y(-90.0).bent(|p| {
        let u = p.x - 1.35;
        bend.point(u, beveler_section(u).x + lift + p.y - 0.001) + Vec3::Z * p.z
    });

    // Handle parts are made upright, with the front at y = 0.
    let front = bend.point(-4.75, lift);
    let lean = Transform::from_translation(front)
        .with_rotation(Quat::from_rotation_z((90.0 - BEVELER_LEAN).to_radians()));
    let ferrule_lines = [(0.62, 0.05), (0.76, 0.05)];
    let ferrule = {
        let ys =
            rows(0.0, 1.05, 24, &[(0.04, 0.045), ferrule_lines[0], ferrule_lines[1], (1.0, 0.05)]);
        turned(&ys, 80, |y| {
            let body = curve(&[(0.0, 0.38), (0.35, 0.47), (0.8, 0.545), (1.05, 0.565)], y);
            let ends = 0.05 * (2.0 - dome(y, 0.05) - dome(1.05 - y, 0.05));
            let lines: f32 = ferrule_lines.iter().map(|l| 0.022 * hill(y - l.0, 0.018)).sum();
            body - ends - lines
        })
    };
    const LONG: f32 = 9.1;
    let burnt = [2.02, 2.2];
    let wood = {
        let ys =
            rows(0.95, LONG, 56, &[(1.1, 0.06), (1.42, 0.12), (burnt[0], 0.05), (burnt[1], 0.05)]);
        let more =
            |a: f32, y: f32| 0.006 * noise(Vec3::new(a.cos() * 1.2, y * 0.6, a.sin() * 1.2 + 4.0));
        let radius = |y: f32| {
            let body = curve(
                &[
                    (0.95, 0.60),
                    (1.12, 0.655),
                    (1.42, 0.60),
                    (2.6, 0.72),
                    (4.4, 1.02),
                    (6.3, 1.30),
                    (7.3, 1.35),
                    (9.1, 1.28),
                ],
                y,
            );
            let lines: f32 = burnt.iter().map(|l| 0.018 * hill(y - l, 0.017)).sum();
            body * dome(LONG - y, 1.25) - lines - 0.03 * (1.0 - dome(y - 0.95, 0.05))
        };
        let mut profile = vec![Vec2::new(0.0, 0.95)];
        profile.extend(ys.iter().map(|&y| Vec2::new(radius(y).max(0.0), y)));
        Shape::lathe_with(&profile, 88, more).marked(|p, m| {
            let line: f32 = burnt.iter().map(|l| hill(p.y - l, 0.022)).sum();
            crate::shape::Mark { dirt: line.min(1.0), ..m }
        })
    };
    let axis = lean.rotation * Vec3::Y;
    let cherry = Surface::beech()
        .colors(Color::srgb(0.66, 0.39, 0.22), Color::srgb(0.42, 0.21, 0.11))
        .gloss(0.5);
    ToolModel::default()
        .part(
            "steel",
            Surface::steel()
                .along(Vec3::new(0.35, -0.1, 1.0))
                .relief(0.4)
                .roughness(0.23)
                .age(0.2)
                .seed(3.0),
            steel,
        )
        .part("number", Surface::plastic(Color::srgb(0.13, 0.12, 0.115)).age(0.6), number)
        .part("ferrule", Surface::brass().around(axis).seed(1.0), ferrule.placed(lean))
        .part("handle", cherry.along(axis).seed(7.0), wood.placed(lean))
        .lies(Quat::from_rotation_z((BEVELER_LEAN - 7.2).to_radians()))
        .view("edge", Vec3::new(-0.02, 0.03, 0.0), Vec3::new(0.9, 0.75, 0.55), 1.7)
        .view("fork", Vec3::new(-0.6, 0.2, 0.0), Vec3::new(0.15, 1.0, 0.7), 3.0)
        .view("ferrule", front, Vec3::new(0.4, 0.7, 1.0), 4.5)
}

// ---------------------------------------------------------------- wood burnisher

/// A turned hand burnisher with 5 grooves for edges of 2 to 6 mm and a cone for holes.
///
/// The leather lies flat, its edge is along X and looks to +Z. The grooves go around the wood, so
/// the wood must stand across the edge: the axis of the tool is Y. The edge goes into the groove
/// from -Z, and the tool rubs along X. The origin is the bottom of the 3.5 mm groove, at its
/// middle: there the leather touches the wood. The axis is at +Z from the origin. The tool can
/// also turn around its axis, to use another side of the groove.
pub fn wood_burnisher() -> ToolModel {
    const LONG: f32 = 13.2;
    // (height from the tip, width)
    const GROOVES: [(f32, f32); 5] =
        [(2.22, 0.22), (2.86, 0.35), (3.68, 0.47), (4.66, 0.62), (5.52, 0.28)];
    let used = GROOVES[1];

    let outside = |y: f32| {
        let body = curve(
            &[
                (0.0, 0.10),
                (0.8, 0.50),
                (1.72, 0.93),
                (1.95, 1.0),
                (5.85, 1.0),
                (6.12, 0.86),
                (6.38, 0.80),
                (6.62, 0.93),
                (6.80, 0.95),
                (6.98, 0.90),
                (9.4, 1.17),
                (11.2, 1.08),
                (12.2, 1.10),
                (13.2, 1.12),
            ],
            y,
        );
        let lines: f32 = [12.05, 12.25].iter().map(|l| 0.022 * hill(y - l, 0.02)).sum();
        body * dome(LONG - y, 0.62) * dome(y, 0.12).max(0.02) - lines
    };
    let radius = move |y: f32| {
        let f = |r: f32| {
            let mut d = r - outside(y);
            for (at, wide) in GROOVES {
                if (y - at).abs() < wide {
                    let centre = outside(at) - wide * 0.62 + wide / 2.0;
                    let cut = Vec2::new(y - at, (r - centre).min(0.0)).length() - wide / 2.0;
                    d = iso::soft_cut(d, cut, 0.075);
                }
            }
            d
        };
        let (mut low, mut high) = (0.0, 2.0);
        for _ in 0..24 {
            let middle = (low + high) / 2.0;
            if f(middle) < 0.0 { low = middle } else { high = middle }
        }
        low
    };
    let mut fine: Vec<(f32, f32)> =
        vec![(12.05, 0.06), (12.25, 0.06), (0.05, 0.06), (6.6, 0.3), (12.75, 0.32)];
    for (at, wide) in GROOVES {
        let rim = wide / 2.0;
        fine.extend([(at, wide * 0.45), (at - rim, 0.075), (at + rim, 0.075)]);
    }
    let uneven = |a: f32, y: f32| 0.004 * noise(Vec3::new(a.cos() * 1.5, y * 0.5, a.sin() * 1.5));
    let mut ys = rows(0.0, LONG, 50, &fine);
    ys.dedup_by(|a, b| (*a - *b).abs() < 0.009);
    let mut profile = vec![Vec2::ZERO];
    profile.extend(ys.iter().map(|&y| Vec2::new(radius(y).max(0.0), y)));
    let wood = Shape::lathe_with(&profile, 84, uneven).marked(|p, m| {
        let lines: f32 = [12.05, 12.25].iter().map(|l| hill(p.y - l, 0.03)).sum();
        crate::shape::Mark { dirt: lines.min(1.0), ..m }
    });
    // The rubbed wood in the grooves is a very thin layer on the same surface.
    let rubbed = Shape::join(GROOVES.map(|(at, wide)| {
        // It uses the same heights as the wood. Then the two do not cross.
        let mut inside: Vec<f32> = ys.clone();
        inside.retain(|y| (y - at).abs() < wide * 0.5 + 0.02);
        let last = inside.len() - 1;
        let mut p: Vec<Vec2> = inside
            .iter()
            .enumerate()
            .map(|(i, &y)| Vec2::new(radius(y) + if i % last == 0 { -0.004 } else { 0.0018 }, y))
            .collect();
        p.extend([Vec2::new(0.4, inside[last]), Vec2::new(0.4, inside[0])]);
        Shape::lathe_with(&p, 84, uneven)
    }));

    let place = |s: Shape| s.moved(0.0, -used.0, radius(used.0));
    let rose = Surface::rosewood().seed(5.0).scale(0.75).age(0.45);
    let dark = rose
        .colors(Color::srgb(0.30, 0.13, 0.085), Color::srgb(0.13, 0.05, 0.035))
        .roughness(0.28)
        .relief(0.4)
        .gloss(0.9);
    ToolModel::default()
        .part("wood", rose, place(wood))
        .part("rubbed grooves", dark, place(rubbed))
        .lies(Quat::from_rotation_z(-88.7f32.to_radians()))
        .view("grooves", Vec3::new(0.0, 0.9, 0.7), Vec3::new(0.5, 0.35, 1.0), 6.0)
        .view("groove", Vec3::new(0.0, 0.1, 0.7), Vec3::new(1.0, 0.5, 0.7), 2.6)
        .view("grip", Vec3::new(0.0, 9.0, 0.7), Vec3::new(0.6, 0.6, 1.0), 6.0)
}

// ---------------------------------------------------------------- edge paint tool

/// A roller for edge paint: a knurled steel roller in a brass fork, with a slim wooden handle.
///
/// It rolls to +X, and the handle leans back. The origin is the lowest point of the roller.
/// Joint `roller`: a value of more than 0 is a roll to +X. At 360 the roller is at its start
/// again, so the game can go on from 0.
pub fn edge_paint_tool() -> ToolModel {
    const R: f32 = 0.36;
    const HALF: f32 = 0.5;
    const LEAN: f32 = 48.0;
    let turn = Quat::from_rotation_z((90.0 - LEAN).to_radians());
    // Fixed parts are made upright, with the middle of the roller at the origin.
    let place = Transform::from_xyz(0.0, R, 0.0).with_rotation(turn);

    // The knurl: two sets of lines cross and leave small points.
    const RIDGES: f32 = 28.0;
    const DEEP: f32 = 0.032;
    let pitch = TAU * R / RIDGES;
    let point = move |a: f32, y: f32| {
        let saw = |x: f32| (x.rem_euclid(1.0) * 2.0 - 1.0).abs();
        let k = a / TAU * RIDGES;
        (saw(k + y / pitch).min(saw(k - y / pitch)) * 1.25).min(1.0)
    };
    let knurled = move |a: f32, y: f32| {
        let inside = 1.0 - ramp(HALF - 0.055, HALF - 0.03, y.abs());
        (point(a, y) - 1.0) * DEEP * inside
    };
    let roller = {
        let n = (HALF * 2.0 / pitch * 6.0).round() as i32 / 2;
        let mut p = vec![Vec2::new(0.0, -HALF), Vec2::new(R - 0.075, -HALF)];
        p.push(Vec2::new(R - 0.06, -HALF + 0.004));
        p.push(Vec2::new(R - 0.032, -HALF + 0.03));
        for i in -n..=n {
            let y = i as f32 * pitch / 6.0;
            if y.abs() < HALF - 0.035 {
                p.push(Vec2::new(R, y));
            }
        }
        p.push(Vec2::new(R - 0.032, HALF - 0.03));
        p.push(Vec2::new(R - 0.06, HALF - 0.004));
        p.extend([Vec2::new(R - 0.075, HALF), Vec2::new(0.0, HALF)]);
        Shape::lathe_with(&p, 168, knurled).turned_x(90.0)
    };
    // Dry paint fills the knurl in some places.
    let paint_layer = {
        let ys = rows(-HALF + 0.02, HALF - 0.02, 28, &[]);
        let more = |a: f32, y: f32| {
            let q = Vec3::new(a.cos() * 1.1, y * 2.6, a.sin() * 1.1);
            let level = fbm(q * 1.4 + 3.0, 3) * 1.7 + 0.35 * noise(q * 6.0) + 0.12;
            let end = 0.05 * ramp(HALF - 0.09, HALF - 0.02, y.abs());
            (level * 0.034).clamp(-0.04, 0.012) - DEEP * 0.62 - end
        };
        let mut p = vec![Vec2::new(0.0, -HALF + 0.02)];
        p.extend(ys.iter().map(|&y| Vec2::new(R, y)));
        p.push(Vec2::new(0.0, HALF - 0.02));
        Shape::lathe_with(&p, 84, more).turned_x(90.0)
    };

    // The fork is one bent strip.
    let (arm, thick, wide) = (0.625, 0.115, 0.23);
    let (top, bend) = (0.80, 0.22);
    let fork = {
        let mut path: Vec<Vec3> = (0..=14)
            .map(|i| 1.0 - (PI / 2.0 * i as f32 / 14.0).cos())
            .map(|t| Vec3::new(0.0, -wide + wide * t, arm))
            .collect();
        path.extend((1..=6).map(|i| Vec3::new(0.0, (top - bend) * i as f32 / 6.0, arm)));
        path.extend((1..=12).map(|i| {
            let d = Vec2::from_angle(PI / 2.0 * i as f32 / 12.0) * bend;
            Vec3::new(0.0, top - bend + d.y, arm - bend + d.x)
        }));
        let back: Vec<Vec3> = path.iter().rev().map(|p| Vec3::new(p.x, p.y, -p.z)).collect();
        path.extend(back);
        let count = path.len() - 1;
        let lengths: Vec<Vec3> = path.clone();
        Shape::bar(&path, move |t| {
            let p = lengths[(t * count as f32).round() as usize];
            let low = (p.y.min(0.0) / wide).abs().min(0.995);
            let half = wide * (1.0 - low * low).sqrt();
            // The strip gets less wide toward the stem.
            let half = half * (1.0 - 0.22 * ramp(0.1, top - 0.1, p.y));
            rounded_rect(Vec2::ZERO, Vec2::new(half * 2.0, thick), 0.026, 4)
        })
    };
    let axle = {
        // Two spacers, and a round rivet head outside of each arm.
        let mut half = vec![
            Vec2::new(0.085, 0.0),
            Vec2::new(0.085, HALF - 0.004),
            Vec2::new(0.143, HALF - 0.004),
            Vec2::new(0.150, HALF + 0.004),
            Vec2::new(0.150, HALF + 0.060),
            Vec2::new(0.085, HALF + 0.064),
            Vec2::new(0.085, arm + thick / 2.0 - 0.01),
            Vec2::new(0.150, arm + thick / 2.0 - 0.01),
        ];
        half.extend((0..=12).map(|i| {
            let a = PI / 2.0 * i as f32 / 12.0;
            Vec2::new(0.150 * a.cos(), arm + thick / 2.0 + 0.008 + 0.075 * a.sin())
        }));
        half[20].x = 0.0;
        let mut p: Vec<Vec2> = half.iter().rev().map(|p| Vec2::new(p.x, -p.y)).collect();
        p.extend(&half[1..]);
        Shape::lathe(&p, 48).turned_x(90.0)
    };
    let stem = turned_corners(
        &[
            (0.0, top - 0.03, 0.0),
            (0.17, top - 0.03, 0.0),
            (0.17, top + 0.05, 0.0),
            (0.235, top + 0.05, 0.02),
            (0.235, top + 0.17, 0.02),
            (0.15, top + 0.20, 0.02),
            (0.135, 1.5, 0.0),
            (0.15, 2.6, 0.0),
            (0.0, 2.6, 0.0),
        ],
        64,
    );
    let sleeve_lines = [3.2, 3.38, 4.35];
    let sleeve = {
        let mut fine: Vec<_> = sleeve_lines.iter().map(|l| (*l, 0.05)).collect();
        fine.extend([(2.24, 0.04), (4.56, 0.04)]);
        turned(&rows(2.2, 4.6, 18, &fine), 64, |y| {
            let body = curve(&[(2.2, 0.255), (2.75, 0.40), (3.6, 0.475), (4.6, 0.50)], y);
            let lines: f32 = sleeve_lines.iter().map(|l| 0.024 * hill(y - l, 0.02)).sum();
            body - lines - 0.035 * (2.0 - dome(y - 2.2, 0.035) - dome(4.6 - y, 0.035))
        })
    };
    const END: f32 = 14.2;
    let wood = turned(&rows(4.5, END, 46, &[(4.62, 0.06)]), 64, |y| {
        let body = curve(
            &[(4.5, 0.515), (4.9, 0.53), (7.0, 0.60), (9.5, 0.50), (12.6, 0.43), (14.2, 0.47)],
            y,
        );
        body * dome(END - y, 0.42) - 0.02 * hill(y - 4.6, 0.03)
    });

    // Drops of dry paint on the fork.
    let mut rng = Rng::new(41);
    let drops = Shape::join((0..18).map(|i| {
        let side = if i % 2 == 0 { -1.0 } else { 1.0 };
        // Most drops are on the inner side, near the roller.
        let outer = i % 4 == 0;
        let y = rng.range(-0.19, 0.12) + 0.30 * rng.unit().powi(3);
        let x = rng.signed() * 0.15;
        let z = side * (arm + if outer { thick / 2.0 } else { -thick / 2.0 });
        let size = 0.012 + 0.045 * rng.unit().powi(2);
        let seed = i as f32 * 5.0;
        Shape::ball(Vec3::new(size, size * rng.range(1.0, 2.6), 0.007), 14)
            .bent(|p| p * (1.0 + 0.45 * noise(p * 24.0 + seed)))
            .moved(x, y, z)
    }));
    let ink =
        Surface::plastic(Color::srgb(0.085, 0.048, 0.034)).roughness(0.38).gloss(0.25).age(0.5);
    let axis = turn * Vec3::Y;
    let low = |s: Shape| s.moved(0.0, R, 0.0);
    ToolModel::default()
        .part("fork", Surface::brass().along(axis).seed(2.0), fork.placed(place))
        .part("axle", Surface::steel().around(Vec3::Z).seed(4.0), low(axle))
        .part("stem", Surface::steel().around(axis).seed(6.0), stem.placed(place))
        .part("sleeve", Surface::brass().around(axis).seed(8.0), sleeve.placed(place))
        .part("handle", Surface::walnut().along(axis).gloss(0.4).seed(9.0), wood.placed(place))
        .part("paint drops", ink.seed(1.0), drops.placed(place))
        .joint(Joint {
            name: "roller",
            origin: Vec3::new(0.0, R, 0.0),
            axis: Vec3::NEG_Z,
            motion: Motion::Turn,
            range: (0.0, 360.0),
            start: 0.0,
            parts: vec![
                crate::model::Part {
                    name: "roller",
                    shape: low(roller),
                    surface: Surface::steel().around(Vec3::Z).relief(0.4).seed(11.0),
                },
                crate::model::Part { name: "paint", shape: low(paint_layer), surface: ink },
            ],
        })
        .lies(Quat::from_rotation_z((LEAN - 2.1).to_radians()))
        .view("roller", Vec3::new(-0.1, 0.5, 0.0), Vec3::new(0.9, 0.55, 0.8), 2.4)
        .view("fork", Vec3::new(-0.35, 0.8, 0.0), Vec3::new(-0.2, 0.5, 1.0), 3.0)
        .view("sleeve", place.transform_point(Vec3::Y * 3.8), Vec3::new(0.4, 0.7, 1.0), 4.5)
}

// ---------------------------------------------------------------- bone folder

/// A folder from real bone: one round end and one pointed end.
///
/// The round end presses the fold. The folder leans back to -X, and it moves to +X.
/// The origin is the lowest point of the round end.
pub fn bone_folder() -> ToolModel {
    const LONG: f32 = 15.0;
    const LEAN: f32 = 42.0;
    // l is the length from the round end.
    let half_wide = |l: f32| {
        let body = curve(
            &[(0.0, 1.05), (2.5, 1.10), (7.0, 1.06), (10.0, 0.90), (12.6, 0.52), (15.0, 0.13)],
            l,
        );
        body * dome(l, 1.15) * dome(LONG - l, 0.20)
    };
    let half_thick = |l: f32| {
        let body =
            curve(&[(0.0, 0.075), (1.2, 0.135), (4.0, 0.175), (10.0, 0.165), (15.0, 0.085)], l);
        body * dome(l, 0.10) * dome(LONG - l, 0.11)
    };
    let mut lengths = rows(0.0, LONG, 190, &[]);
    lengths[0] = 1e-4;
    let last = lengths.len() - 1;
    lengths[last] = LONG - 1e-4;
    let around = 72;
    let rings: Vec<Vec<Vec3>> = lengths
        .iter()
        .map(|&l| {
            let (w, h) = (half_wide(l), half_thick(l));
            // One long side is a little more straight than the other.
            let side = 0.10 * ramp(6.0, 15.0, l);
            let bow = 0.30 * (1.0 - ((l - 7.0) / 8.0).powi(2));
            (0..around)
                .map(|i| {
                    let (s, c) = (TAU * i as f32 / around as f32).sin_cos();
                    let z = c.signum() * c.abs().powf(0.86) * w;
                    let mut y = s.signum() * s.abs().powf(0.92) * h;
                    let q = Vec3::new(l * 0.5, y * 2.0, z * 0.9);
                    if s < 0.0 {
                        // The inner side of the bone has a flat hollow.
                        let middle = hill(z / w.max(0.1) - 0.08, 0.42) * ramp(1.8, 4.5, l);
                        y += 0.062 * middle * (1.0 - ramp(10.5, 13.5, l)) * (1.0 + 0.3 * noise(q));
                    }
                    let soft = 1.0 + 0.030 * noise(q * 1.1 + 7.0);
                    Vec3::new(l, y * soft + bow, z * (1.0 + 0.012 * noise(q * 2.4)) + side)
                })
                .collect()
        })
        .collect();
    let body = Shape::loft(&rings).marked(|p, m| {
        // Old glue and skin fat stay in the hollow and near the used end.
        let bow = 0.30 * (1.0 - ((p.x - 7.0) / 8.0).powi(2));
        let under = ramp(0.0, 0.07, bow - p.y);
        let line = noise(Vec3::new(p.x * 0.8, 3.0, p.z * 11.0));
        let hollow = hill(p.z - 0.08, 0.36) * ramp(2.0, 5.0, p.x) * (1.0 - ramp(10.0, 13.0, p.x));
        let end = 0.12 * (1.0 - ramp(0.2, 1.6, p.x + 0.5 * noise(p * 1.6)));
        crate::shape::Mark {
            dirt: (under * hollow * (0.30 + 0.5 * line).max(0.0) + end).clamp(0.0, 1.0),
            ..m
        }
    });
    // From "length along X" to the working pose: the length goes up and back.
    let turn = Quat::from_rotation_z((180.0 - LEAN).to_radians()) * Quat::from_rotation_x(PI);
    let posed = body.turned(turn);
    let (low, _) = posed.bounds();
    // The lowest point has its x near the end of the arc.
    let mut best = Vec3::MAX;
    for ring in &rings[..60.min(rings.len())] {
        for p in ring {
            let q = turn * *p;
            if q.y < best.y - 1e-5 {
                best = q;
            }
        }
    }
    let shift = Vec3::new(-best.x, -low.y, 0.0);
    let at = |l: f32| turn * Vec3::new(l, 0.2, 0.0) + shift;
    ToolModel::default()
        .part(
            "bone",
            Surface::bone()
                .colors(Color::srgb(0.95, 0.90, 0.79), Color::srgb(0.80, 0.70, 0.54))
                .along(turn * Vec3::X)
                .gloss(0.75)
                .roughness(0.24)
                .age(0.45)
                .seed(3.0),
            posed.placed(Transform::from_translation(shift)),
        )
        .lies(Quat::from_rotation_z(LEAN.to_radians()))
        .view("round_end", at(1.3), Vec3::new(0.7, 0.7, 1.0), 4.5)
        .view("point", at(13.2), Vec3::new(0.4, 0.8, 1.0), 4.5)
        .view("bone", at(6.5), Vec3::new(-0.7, -0.35, 0.9), 5.0)
}

/// A soft path through points, for wire and thread.
pub(super) fn wire(points: &[Vec3], steps: usize, radius: f32, sides: usize) -> Shape {
    Shape::tube(&smooth_path(points, steps), sides, |_| radius)
}
