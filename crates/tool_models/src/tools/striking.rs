//! Tools that hit or get hit: stitching chisel, mallet, round hole punch and rivet setter.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::color::Color;
use bevy::math::{Mat3, Quat, Vec2, Vec3};

use crate::model::ToolModel;
use crate::noise::{Rng, fbm, noise};
use crate::outline::round_each;
use crate::shape::{Mark, Shape, smooth_path};
use crate::surface::Surface;
use crate::text;

/// From the tip of one chisel tooth to the next, in cm.
pub const TOOTH_PITCH_CM: f32 = 0.4;
/// The number of teeth of the chisel.
pub const TOOTH_COUNT: usize = 4;
/// The angle between the row of teeth (+X) and the long side of each hole.
/// Seen from above, each hole goes from the front left to the back right: from +Z to -Z.
pub const TOOTH_SLANT_DEG: f32 = 45.0;

// ---------------------------------------------------------------- shared parts

/// The number of sides of a steel rod.
pub(super) const SIDES: usize = 96;
/// "No flat side", for `rod`.
const ROUND: f32 = 9.0;

/// Turns a standing tool so that it lies with its top to +X and its front (+Z) up.
/// `tilt` (degrees) lets the working end go down.
pub(super) fn lying(tilt: f32) -> Quat {
    Quat::from_rotation_z(tilt.to_radians())
        * Quat::from_mat3(&Mat3::from_cols(Vec3::Z, Vec3::X, Vec3::Y))
}

pub(super) fn soft_step(low: f32, high: f32, x: f32) -> f32 {
    let t = ((x - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The angle is 0 at +Z and goes to +X.
fn round_point(angle: f32, radius: f32, y: f32) -> Vec3 {
    Vec3::new(radius * angle.sin(), y, radius * angle.cos())
}

/// A turned surface around Y. Each point is (radius, height).
/// The profile starts at the lower side, goes outward and up. A hole goes the other way.
pub(super) fn turned(profile: &[Vec2], sides: usize) -> Shape {
    let ring = |p: &Vec2| {
        (0..sides).map(|i| round_point(TAU * i as f32 / sides as f32, p.x, p.y)).collect()
    };
    Shape::skin(&profile.iter().map(ring).collect::<Vec<_>>())
}

/// A turned rod with flat places at the front and at the back.
/// `flat(y)` is the distance from the axis to the flat place.
pub(super) fn rod(profile: &[Vec2], bevel: f32, flat: impl Fn(f32) -> f32) -> Shape {
    let half = SIDES / 2;
    let ring = |p: &Vec2| -> Vec<Vec3> {
        let (r, h) = (p.x, flat(p.y).min(p.x));
        let corner = if r > 0.0 { (h / r).acos() } else { 0.0 };
        let wide = r * corner.sin();
        let b = bevel.min(wide * 0.4);
        // The points of the round side stay at their angle. Points on the flat go to its corner.
        let first = if wide > 1e-4 { corner + b / r } else { 0.0 };
        let mut side: Vec<Vec3> = (0..=half)
            .map(|i| {
                let t = i as f32 / half as f32;
                round_point((PI * t).clamp(first, PI - first), r, p.y)
            })
            .collect();
        // The round of the corner, then the flat place.
        let edge = Vec2::new(wide, h) - Vec2::new(0.35, 0.18) * b;
        side.push(Vec3::new(edge.x, p.y, -edge.y));
        side.extend((0..=6).map(|i| {
            let t = 1.0 - i as f32 / 3.0;
            Vec3::new((wide - b) * t, p.y, -h)
        }));
        side.push(Vec3::new(-edge.x, p.y, -edge.y));
        let front = side.clone();
        side.truncate(half + 1);
        let mut all = side;
        all.extend(&front[half + 1..]);
        let back: Vec<Vec3> = all.iter().map(|q| Vec3::new(-q.x, q.y, -q.z)).collect();
        all.extend(back);
        all
    };
    Shape::skin(&profile.iter().map(ring).collect::<Vec<_>>())
}

/// Rounds the corners of a profile. Each point is (radius, height, round).
pub(super) fn profile(points: &[(f32, f32, f32)]) -> Vec<Vec2> {
    let last = points.len() - 1;
    let each: Vec<_> = points
        .iter()
        .enumerate()
        .map(|(i, &(x, y, r))| (Vec2::new(x, y), if i == 0 || i == last { 0.0 } else { r }))
        .collect();
    round_each(&each, 4)
}

/// A round rod with a milled flat place at the front and at the back, from `low` to `high`.
/// The mill leaves a curve at both ends. The shape goes past the curves by a small distance.
pub(super) struct Milled {
    pub(super) radius: f32,
    pub(super) low: f32,
    pub(super) high: f32,
    /// From the axis to the flat place.
    pub(super) flat: f32,
    pub(super) mill: f32,
}

impl Milled {
    /// The length of the curve at each end.
    pub(super) fn run(&self) -> f32 {
        let rest = self.mill - (self.radius - self.flat);
        (self.mill * self.mill - rest * rest).sqrt()
    }

    /// The lower and the upper end of the shape.
    pub(super) fn ends(&self) -> (f32, f32) {
        (self.low - self.run() - 0.01, self.high + self.run() + 0.01)
    }

    pub(super) fn shape(&self) -> Shape {
        let (first, last) = self.ends();
        // The outline changes fast at the tip of the curve, so the rings are near each other there.
        let over: Vec<f32> = (0..=14)
            .map(|i| {
                let t = i as f32 / 14.0;
                self.run() * (1.0 - (1.0 - t).powf(1.9))
            })
            .collect();
        let mut heights = vec![first];
        heights.extend(over.iter().rev().map(|o| self.low - o));
        heights.extend(over.iter().map(|o| self.high + o));
        heights.push(last);
        let points: Vec<Vec2> = heights.iter().map(|y| Vec2::new(self.radius, *y)).collect();
        rod(&points, 0.012, |y| milled(y, self.low, self.high, self.flat, self.mill))
    }
}

/// The distance to a milled flat from `low` to `high`. The mill leaves a curve at both ends.
pub(super) fn milled(y: f32, low: f32, high: f32, distance: f32, mill: f32) -> f32 {
    let over = (low - y).max(y - high).max(0.0);
    if over >= mill { ROUND } else { distance + mill - (mill * mill - over * over).sqrt() }
}

/// The side of the top of a rod after many hits: wider, with a rolled lip.
pub(super) fn hit_lip(radius: f32, top: f32, lip: f32) -> Vec<Vec2> {
    [
        (0.0, 0.55),
        (0.08, 0.40),
        (0.30, 0.27),
        (0.62, 0.185),
        (0.88, 0.135),
        (1.0, 0.095),
        (0.97, 0.060),
        (0.80, 0.030),
        (0.52, 0.012),
        (0.20, 0.004),
    ]
    .map(|(out, down)| Vec2::new(radius + lip * out, top - down))
    .to_vec()
}

/// The face at the top, up to the lip of `hit_lip`. It has a low dome.
pub(super) fn hit_face(radius: f32, top: f32, lip: f32) -> Shape {
    let edge = radius + lip * 0.20;
    let points: Vec<Vec2> = (0..=20)
        .map(|i| {
            let t = 1.0 - i as f32 / 20.0;
            Vec2::new(edge * t, top - 0.004 + 0.016 * (1.0 - t * t))
        })
        .collect();
    turned(&points, SIDES)
}

/// Hammered steel without grinding lines.
pub(super) fn hammered() -> Surface {
    Surface::steel().along(Vec3::X).relief(0.45).roughness(0.34).age(0.35)
}

/// Dents and an uneven lip at the top of a steel tool.
/// `dent` is the size of the smallest dent, as a part of the radius.
pub(super) fn battered(s: Shape, radius: f32, top: f32, seed: u64, dent: f32) -> Shape {
    let mut rng = Rng::new(seed);
    let dents: Vec<(Vec2, f32, f32, f32)> = (0..(3.4 / dent) as usize)
        .map(|_| {
            let at = rng.disc() * radius * 0.95;
            let size = radius * dent * rng.range(1.0, 2.6);
            (at, size, rng.range(0.03, 0.085) * size, rng.range(0.0, PI))
        })
        .collect();
    let offset = seed as f32 * 3.1;
    s.bent(|p| {
        let near = soft_step(top - 0.45, top - 0.10, p.y);
        if near <= 0.0 {
            return p;
        }
        let flat = Vec2::new(p.x, p.z);
        let out = flat.length() / radius;
        // The lip is not even around the rod.
        let q = Vec3::new(flat.x, 0.0, flat.y) / radius;
        let wave = 0.014 * noise(q * 1.7 + offset) + 0.009 * noise(q * 5.0 + offset);
        let grow = 1.0 + wave * near * soft_step(0.7, 1.0, out);
        let mut y = p.y + 0.006 * near * noise(q * 2.2 + offset + 9.0);
        let on_top = soft_step(top - 0.10, top - 0.03, p.y);
        for &(at, size, depth, turn) in &dents {
            let d = Vec2::from_angle(turn).rotate(flat - at) / Vec2::new(size, size * 0.7);
            let k = (1.0 - d.length_squared()).max(0.0);
            y -= depth * k * k * on_top;
        }
        Vec3::new(p.x * grow, y, p.z * grow)
    })
}

/// A diamond knurl around Y: small pyramids with a flat top. `radius` is at the tops.
fn knurl(radius: f32, low: f32, high: f32, around: usize, depth: f32) -> Shape {
    let half = Vec2::new(PI / around as f32, 0.0);
    // The angle of the crossed cuts is 60 degrees.
    let tall = half.x * radius * 1.45;
    let rows = ((high - low) / tall).round() as usize;
    let tall = (high - low) / rows as f32;
    let (mut points, mut triangles) = (Vec::new(), Vec::new());
    for row in 0..=rows {
        for i in 0..around {
            let centre = TAU * (i as f32 + 0.5 * (row % 2) as f32) / around as f32;
            let y = low + row as f32 * tall;
            let start = points.len() as u32;
            for (scale, r) in [(1.0, radius - depth), (0.24, radius)] {
                for (a, b) in [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)] {
                    let up = (y + b * tall * scale).clamp(low, high);
                    points.push(round_point(centre + a * half.x * scale, r, up));
                }
            }
            for k in 0..4 {
                let (a, b) = (start + k, start + (k + 1) % 4);
                triangles.extend([[a, b, b + 4], [a, b + 4, a + 4]]);
            }
            triangles
                .extend([[start + 4, start + 5, start + 6], [start + 4, start + 6, start + 7]]);
        }
    }
    Shape::from_triangles(&points, triangles)
}

/// A hole through the front of a round wall.
struct Opening {
    /// The height of the middle of the hole.
    y: f32,
    /// Half of the hole, across and along the axis.
    half: Vec2,
    /// 2.0 gives an ellipse. A larger value gives a slot with round corners.
    square: f32,
    /// The round of the outer edge.
    lip: f32,
    sides: usize,
    rings: usize,
}

const OPENING_ROWS: usize = 16;

impl Opening {
    /// The front half of a tube from `low` to `high`, with the hole. The wall goes from the
    /// `outer` radius to the `inner` one. When `bore` is false, the hole stops at `inner`.
    fn front(&self, low: f32, high: f32, outer: f32, inner: f32, bore: bool) -> Shape {
        let half = self.sides / 2;
        // The edge of the area, as (angle, height), counter-clockwise from outside.
        let at = |i: usize, n: usize| i as f32 / n as f32;
        let mut edge = Vec::new();
        let q = FRAC_PI_2;
        edge.extend((0..half).map(|i| Vec2::new(-q + PI * at(i, half), low)));
        edge.extend(
            (0..OPENING_ROWS).map(|i| Vec2::new(q, low + (high - low) * at(i, OPENING_ROWS))),
        );
        edge.extend((0..half).map(|i| Vec2::new(q - PI * at(i, half), high)));
        edge.extend(
            (0..OPENING_ROWS).map(|i| Vec2::new(-q, high + (low - high) * at(i, OPENING_ROWS))),
        );
        let middle = (low + high) / 2.0;
        let hole = |more: f32| -> Vec<Vec2> {
            edge.iter()
                .map(|e| {
                    let d = Vec2::new(e.x / q, (e.y - middle) / (high - low) * 2.0).normalize();
                    let round = d.abs().powf(2.0 / self.square) * d.signum();
                    Vec2::new(0.0, self.y) + round * (self.half + more)
                })
                .collect()
        };
        // A point of the hole on a wall with this radius.
        let on = |p: &Vec2, r: f32| Vec3::new(p.x, p.y, (r * r - p.x * p.x).max(0.0).sqrt());
        let spread = |more: f32, r: f32| -> Vec<Vec<Vec3>> {
            let start = hole(more);
            (0..=self.rings)
                .map(|k| {
                    let t = at(k, self.rings).powf(1.25);
                    let mix = |(h, e): (&Vec2, &Vec2)| {
                        let a = (h.x / r).clamp(-1.0, 1.0).asin();
                        round_point(a + (e.x - a) * t, r, h.y + (e.y - h.y) * t)
                    };
                    start.iter().zip(&edge).map(mix).collect()
                })
                .collect()
        };
        let lip = self.lip;
        let mut rings = spread(lip, outer);
        rings.reverse();
        for (more, deep) in [(0.62, 0.08), (0.29, 0.29), (0.08, 0.62), (0.0, 1.0)] {
            rings.push(hole(more * lip).iter().map(|p| on(p, outer - deep * lip)).collect());
        }
        if bore {
            rings.extend(spread(0.0, inner));
        } else {
            rings.push(hole(0.0).iter().map(|p| on(p, inner)).collect());
        }
        Shape::skin(&rings)
    }
}

/// The back half of a round wall. `inside` turns the faces to the axis.
fn back_half(low: f32, high: f32, radius: f32, sides: usize, inside: bool) -> Shape {
    let sign = if inside { -1.0 } else { 1.0 };
    Shape::grid(sides / 2, OPENING_ROWS, |u, v| {
        round_point(PI + sign * PI * (u - 0.5), radius, low + (high - low) * v)
    })
}

/// A number such as `4.0`. The point has a small space only.
pub(super) fn short_number(whole: char, part: char, height: f32, line: f32) -> Shape {
    let one = |c: char, x: f32| {
        text::raised(&c.to_string(), height, line, 0.0012).moved(x * height, 0.0, 0.0)
    };
    one(whole, -0.55).and(one('.', 0.0)).and(one(part, 0.55))
}

/// A size in mm on a flat place at the front. It reads from the bottom to the top.
pub(super) fn etched_size(whole: char, height: f32, y: f32, z: f32) -> Shape {
    let line = height * 0.13;
    short_number(whole, '0', height, line)
        .moved(-1.15 * height, 0.0, 0.0)
        .and(text::raised("MM", height, line, 0.0012).moved(1.15 * height, 0.0, 0.0))
        .turned_z(90.0)
        .moved(0.0, y, z)
}

pub(super) fn etch() -> Surface {
    Surface::ink().colors(Color::srgb(0.10, 0.095, 0.09), Color::srgb(0.32, 0.31, 0.30)).age(0.5)
}

// ---------------------------------------------------------------- stitching chisel

/// The height where the teeth go into the head.
pub(super) const TOOTH_ROOT: f32 = 1.18;
/// Half of the thickness of the head at the teeth.
pub(super) const ROOT_HALF: f32 = 0.155;

/// One tooth with its middle at x = 0. `sides` gives the left and the right limit at the root.
pub(super) fn tooth(sides: (f32, f32), pitch: f32) -> Shape {
    // Half of the long and of the short side of the diamond section.
    let (long, short) = (0.132, 0.050);
    let slant = Vec2::from_angle(TOOTH_SLANT_DEG.to_radians());
    let gap = pitch / 2.0 - long * slant.x;
    let mut heights: Vec<f32> =
        [0.0, 0.03, 0.08, 0.15, 0.22, 0.28, 0.33, 0.38, 0.44, 0.52, 0.62].to_vec();
    // The grinding wheel makes a round end. There the rings are close to each other.
    heights.extend((0..=22).map(|i| {
        let a = FRAC_PI_2 * i as f32 / 22.0;
        TOOTH_ROOT - 0.42 + 0.42 * a.sin()
    }));
    let part = |y: f32, length: f32| ((y - (TOOTH_ROOT - length)) / length).clamp(0.0, 1.0);
    let rings: Vec<Vec<Vec3>> = heights
        .iter()
        .map(|&y| {
            // A pointed end, then a long and slightly conical part.
            let point = (y / 0.36).min(1.0);
            let size = 0.012 + (1.0 - (1.0 - point).powf(1.35)) * 0.90 + 0.10 * y / TOOTH_ROOT;
            // The gap has a round end. The front and the back go to the head in a longer curve.
            let across = 1.0 - (1.0 - part(y, gap).powi(2)).max(0.0).sqrt();
            let deep = part(y, 0.62).powf(2.6);
            let diamond =
                [slant * long, slant.perp() * short, -slant * long, -slant.perp() * short];
            let root = [(sides.1, 1.0), (sides.0, 1.0), (sides.0, -1.0), (sides.1, -1.0)];
            let rounds = [0.004, 0.012, 0.004, 0.012];
            let corners: Vec<(Vec2, f32)> = (0..4)
                .map(|k| {
                    let d = diamond[k] * size;
                    let r = Vec2::new(root[k].0, root[k].1 * ROOT_HALF);
                    let p = Vec2::new(d.x + (r.x - d.x) * across, d.y + (r.y - d.y) * deep);
                    (p, (rounds[k] * size.min(1.0) * (1.0 - across)).max(2e-4))
                })
                .collect();
            round_each(&corners, 3).iter().map(|p| Vec3::new(p.x, y, -p.y)).collect()
        })
        .collect();
    Shape::loft(&rings)
}

/// Diamond stitching chisel: 4 teeth, 4 mm from tooth to tooth.
/// The origin is the middle of the row at the tips.
pub fn stitching_chisel_4mm() -> ToolModel {
    let mark = short_number('4', '0', 0.32, 0.044)
        .moved(0.0, 3.06, 0.205)
        .and(text::raised("MM", 0.19, 0.026, 0.0012).moved(0.0, 2.71, 0.205));
    chisel((TOOTH_COUNT, TOOTH_PITCH_CM), 0.745, (3.25, 4.35), mark)
        .view("teeth", Vec3::new(0.0, 0.8, 0.0), Vec3::new(0.45, 0.22, 1.0), 2.9)
        .view("tips", Vec3::new(0.0, 0.35, 0.0), Vec3::new(-0.35, -0.75, 0.8), 2.2)
        .view("mark", Vec3::new(0.0, 3.2, 0.2), Vec3::new(-0.35, 0.25, 1.0), 3.6)
        .view("hit_end", Vec3::new(0.0, 10.4, 0.0), Vec3::new(0.35, 0.75, 0.8), 2.6)
}

/// The chisel for tight curves and for the last hole. Its tooth is equal to those of the 4 mm chisel.
pub fn one_tooth_chisel() -> ToolModel {
    let mark = text::raised("1", 0.15, 0.022, 0.0012).moved(0.0, 2.2, 0.205);
    chisel((1, TOOTH_PITCH_CM), 0.25, (2.5, 4.35), mark)
        .view("teeth", Vec3::new(0.0, 0.8, 0.0), Vec3::new(0.45, 0.22, 1.0), 2.4)
        .view("mark", Vec3::new(0.0, 2.4, 0.2), Vec3::new(-0.35, 0.25, 1.0), 2.4)
}

/// A chisel with a number of teeth and the distance from tooth to tooth in cm.
/// `head_half` is half of the width of the head. The head becomes round between the two heights.
pub(super) fn chisel(
    (count, pitch): (usize, f32),
    head_half: f32,
    (low, high): (f32, f32),
    mark: Shape,
) -> ToolModel {
    let first = -pitch * (count as f32 - 1.0) / 2.0;
    // The sides of the head are round, so its corners are a little nearer to the middle.
    let limit = (head_half * head_half - ROOT_HALF * ROOT_HALF).sqrt();
    let teeth = Shape::join((0..count).map(|i| {
        let x = first + pitch * i as f32;
        let half = pitch / 2.0;
        let sides = (
            if i == 0 { -limit - x } else { -half },
            if i + 1 == count { limit - x } else { half },
        );
        tooth(sides, pitch).moved(x, 0.0, 0.0)
    }));

    let mut head = vec![Vec2::new(0.0, TOOTH_ROOT)];
    let steps = 80;
    head.extend((0..=steps).map(|i| {
        let y = TOOTH_ROOT + (4.56 - TOOTH_ROOT) * i as f32 / steps as f32;
        let r = head_half + (0.49 - head_half) * soft_step(low, high, y);
        Vec2::new(r, y)
    }));
    let flat = |y: f32| {
        let thin = (0.205 - ROOT_HALF) * soft_step(TOOTH_ROOT, 2.1, y);
        milled(y, 0.0, low + 0.1, ROOT_HALF + thin, 1.9)
    };
    let head = rod(&head, 0.022, flat);

    let mut shaft = profile(&[
        (0.49, 4.56, 0.0),
        (0.452, 4.60, 0.02),
        (0.452, 4.67, 0.02),
        (0.50, 4.71, 0.02),
        (0.50, 4.93, 0.02),
        (0.460, 4.97, 0.02),
        (0.460, 5.03, 0.02),
        (0.50, 5.07, 0.02),
        (0.50, 9.0, 0.0),
    ]);
    let (radius, top, lip) = (0.505, 10.6, 0.07);
    shaft.extend(hit_lip(radius, top, lip));
    let hit = |s| battered(s, radius, top, 11, 0.13);

    ToolModel::default()
        .part("teeth", Surface::polished_steel().age(0.12).seed(0.1), teeth)
        .part("head", Surface::steel().roughness(0.26).age(0.4).seed(0.2), head)
        .part(
            "shaft",
            Surface::steel().around(Vec3::Y).age(0.5).seed(0.3),
            hit(turned(&shaft, SIDES)),
        )
        .part("hit_face", hammered().seed(0.35), hit(hit_face(radius, top, lip)))
        .part("mark", etch().seed(0.4), mark)
        .lies(lying(-0.6))
}

// ---------------------------------------------------------------- mallet

const MALLET_TOP: f32 = 9.0;
const MALLET_RADIUS: f32 = 2.72;
const MALLET_SIDES: usize = 144;

/// A mark of a steel rod on the face of the mallet.
struct Hit {
    at: Vec2,
    radius: f32,
    depth: f32,
    /// The mallet was not straight, so one side of the mark is deeper.
    lean: Vec2,
}

fn hits(seed: u64, count: usize) -> Vec<Hit> {
    let mut rng = Rng::new(seed);
    (0..count)
        .map(|i| {
            let small = i % 3 == 2;
            Hit {
                at: rng.disc() * 1.75,
                radius: if small { rng.range(0.18, 0.30) } else { rng.range(0.42, 0.56) },
                depth: if small { rng.range(0.014, 0.026) } else { rng.range(0.008, 0.022) },
                lean: rng.disc() * 0.95,
            }
        })
        .collect()
}

/// How deep all marks are at a point of the face.
fn hit_depth(hits: &[Hit], p: Vec2) -> f32 {
    hits.iter().fold(0.0, |deep: f32, h| {
        let d = (p - h.at) / h.radius;
        let flat_part = if h.radius < 0.35 { 0.0 } else { 0.68 };
        let edge = 1.0 - soft_step(flat_part, 1.08, d.length());
        let one = h.depth * edge * (1.0 + h.lean.dot(d)).max(0.0);
        // A second hit at the same place goes a little deeper only.
        deep.max(one) + 0.25 * deep.min(one)
    })
}

fn mallet_head() -> Shape {
    let (low, high, r) = (1.55, MALLET_TOP - 1.55, MALLET_RADIUS);
    // The lower end, from the middle of the face to the side.
    let mut end: Vec<Vec2> = (0..=36).map(|i| Vec2::new(2.56 * i as f32 / 36.0, 0.0)).collect();
    end.extend(
        [
            (2.65, 0.018),
            (2.715, 0.055),
            (2.762, 0.115),
            (2.785, 0.20),
            (2.79, 0.30),
            (2.775, 0.44),
            (2.745, 0.62),
            (2.725, 0.82),
            (r, 1.0),
            (r, 1.16),
            (r - 0.012, 1.185),
            (r - 0.035, 1.20),
            (r - 0.035, 1.245),
            (r - 0.012, 1.26),
            (r, 1.285),
            (r, low),
        ]
        .map(Vec2::from),
    );
    let mut top: Vec<Vec2> = end.iter().map(|p| Vec2::new(p.x, MALLET_TOP - p.y)).collect();
    top.reverse();
    let eye = Opening {
        y: MALLET_TOP / 2.0,
        half: Vec2::new(0.716, 0.966),
        square: 2.15,
        lip: 0.035,
        sides: MALLET_SIDES,
        rings: 15,
    };
    let side = eye.front(low, high, r, 1.9, false);
    let marks = [hits(5, 13), hits(21, 11)];
    turned(&end, MALLET_SIDES)
        .and(turned(&top, MALLET_SIDES))
        .and(side.clone().turned_y(90.0))
        .and(side.turned_y(-90.0))
        .bent(|p| {
            let flat = Vec2::new(p.x, p.z);
            let from_end = p.y.min(MALLET_TOP - p.y);
            let upper = p.y > MALLET_TOP / 2.0;
            let q = Vec3::new(p.x, if upper { 20.0 } else { 0.0 }, p.z);
            // The swollen edge is not even. The face is a little hollow and hand-worn.
            let edge = (1.0 - soft_step(0.35, 1.0, from_end)) * soft_step(1.8, 2.6, flat.length());
            let grow = 1.0 + edge * (0.010 * noise(q * 0.9) + 0.005 * noise(q * 2.6));
            let face = 1.0 - soft_step(0.0, 0.10, from_end);
            let deep = hit_depth(&marks[upper as usize], flat) + 0.012 * (fbm(q * 0.8, 3) + 0.3);
            let inward = if upper { -1.0 } else { 1.0 };
            Vec3::new(p.x * grow, p.y + inward * deep * face, p.z * grow)
        })
        .marked(|p, m| {
            let flat = Vec2::new(p.x, p.z);
            let upper = p.y > MALLET_TOP / 2.0;
            let face = if p.y.min(MALLET_TOP - p.y) < 0.08 { 1.0 } else { 0.0 };
            // Steel leaves grey marks. The hole of the handle is dark.
            let grey = (hit_depth(&marks[upper as usize], flat) * 22.0).min(0.6) * face;
            let hole = soft_step(0.03, 0.12, MALLET_RADIUS - flat.length())
                * if (p.y - MALLET_TOP / 2.0).abs() < 1.2 { 1.0 } else { 0.0 };
            Mark { dirt: (m.dirt + grey + hole).min(1.0), ..m }
        })
}

/// Half of the height and of the width of the handle at a place along it.
fn mallet_handle() -> Shape {
    let y = MALLET_TOP / 2.0;
    let mut sizes = vec![
        Vec3::new(2.80, 0.905, 0.655),
        Vec3::new(2.792, 0.930, 0.680),
        Vec3::new(2.77, 0.947, 0.697),
        Vec3::new(2.73, 0.955, 0.705),
        Vec3::new(-2.50, 0.955, 0.705),
        Vec3::new(-2.51, 1.04, 0.80),
    ];
    let long = [
        (-2.55, 1.12, 0.88),
        (-3.6, 1.13, 0.89),
        (-6.0, 1.08, 0.83),
        (-9.0, 1.08, 0.82),
        (-12.5, 1.24, 0.95),
        (-16.0, 1.46, 1.13),
        (-19.0, 1.50, 1.17),
        (-21.4, 1.40, 1.09),
        (-23.0, 1.50, 1.18),
        (-23.55, 1.50, 1.18),
    ]
    .map(Vec3::from);
    sizes.extend(smooth_path(&long, 6));
    // A round end.
    sizes.extend((1..=9).map(|i| {
        let a = FRAC_PI_2 * i as f32 / 9.0;
        let back = 1.0 - 0.42 * (1.0 - a.cos());
        Vec3::new(-23.55 - 0.55 * a.sin(), 1.50 * back, 1.18 * back)
    }));
    sizes.extend(
        [0.7, 0.4, 0.15]
            .map(|t| Vec3::new(-24.1 - 0.03 * (1.0 - t), 1.5 * 0.58 * t, 1.18 * 0.58 * t)),
    );
    let sides = 76;
    let rings: Vec<Vec<Vec3>> = sizes
        .iter()
        .map(|s| {
            (0..sides)
                .map(|i| {
                    let d = Vec2::from_angle(TAU * i as f32 / sides as f32);
                    let round = d.abs().powf(0.93) * d.signum();
                    Vec3::new(s.x, y + round.x * s.y, round.y * s.z)
                })
                .collect()
        })
        .collect();
    Shape::loft(&rings).bent(|p| {
        // Someone shaped the grip by hand.
        let hand = soft_step(-3.0, -7.0, p.x);
        let k = 1.0 + 0.012 * hand * noise(p * Vec3::new(0.35, 0.8, 0.8) + 4.0);
        Vec3::new(p.x, y + (p.y - y) * k, p.z * k)
    })
}

/// Poly mallet with a hardwood handle.
/// It hits down (-Y). The origin is the middle of the lower face. The handle goes to -X.
pub fn mallet() -> ToolModel {
    let y = MALLET_TOP / 2.0;
    // The wedges are in the end of the handle: one of wood, one small one of steel.
    let wood = Shape::block(Vec3::new(1.2, 1.76, 0.17), 0.012)
        .bent(|p| Vec3::new(p.x + 0.006 * p.y, p.y, p.z * (1.0 + 0.10 * p.y)))
        .moved(2.232, y, 0.02);
    let kerf = Shape::block(Vec3::new(1.2, 1.80, 0.215), 0.002).moved(2.2015, y, 0.02);
    let steel =
        Shape::block(Vec3::new(1.0, 0.11, 0.80), 0.02).turned_x(-7.0).moved(2.352, y - 0.14, 0.01);
    // The head lies on its side, and the end of the handle touches the bench.
    let lies = Quat::from_rotation_z(3.75f32.to_radians()) * Quat::from_rotation_x(FRAC_PI_2);
    ToolModel::default()
        .part(
            "head",
            Surface::plastic(Color::srgb(0.90, 0.865, 0.765))
                .colors(Color::srgb(0.90, 0.865, 0.765), Color::srgb(0.70, 0.66, 0.58))
                .roughness(0.40)
                .age(0.75)
                .seed(0.15),
            mallet_head(),
        )
        .part(
            "handle",
            Surface::oak()
                .along(Vec3::X)
                .colors(Color::srgb(0.74, 0.53, 0.33), Color::srgb(0.49, 0.29, 0.15))
                .gloss(0.3)
                .age(0.6)
                .seed(0.37),
            mallet_handle(),
        )
        .part("kerf", Surface::ink().roughness(0.9).seed(0.2), kerf)
        .part("wedge", Surface::walnut().along(Vec3::X).gloss(0.05).seed(0.61), wood)
        .part("steel_wedge", Surface::steel().along(Vec3::Z).age(0.8).seed(0.5), steel)
        .lies(lies)
        .view("head", Vec3::new(0.2, 4.4, 0.0), Vec3::new(1.0, 0.45, 0.9), 13.0)
        .view("wedge", Vec3::new(2.7, y, 0.0), Vec3::new(1.0, 0.35, 0.45), 4.2)
        .view("face", Vec3::new(0.0, 0.3, 0.0), Vec3::new(0.5, -0.9, 0.75), 6.4)
        .view("handle", Vec3::new(-19.0, y, 0.0), Vec3::new(-0.35, 0.6, 1.0), 12.0)
}

// ---------------------------------------------------------------- round hole punch

/// Drive punch for round holes of 3 mm. The leather plugs come out of the window at the front.
/// The origin is the middle of the round cutting edge.
pub fn round_hole_punch() -> ToolModel {
    let (low, high) = (1.35, 2.95);
    let (wall, bore) = (0.43, 0.182);
    // The inner side goes down, the outer side goes up.
    let edge = [
        (0.166, 0.44),
        (0.156, 0.16),
        (0.1502, 0.010),
        (0.1500, 0.0),
        (0.1512, 0.001),
        (0.1560, 0.012),
        (0.1900, 0.104),
        (0.2450, 0.253),
        (0.3000, 0.402),
        (0.3090, 0.430),
        (0.3140, 0.450),
    ]
    .map(Vec2::from);
    let edge = turned(&edge, SIDES);

    let outside =
        profile(&[(0.314, 0.45, 0.0), (0.330, 0.56, 0.1), (wall, 1.12, 0.6), (wall, low, 0.0)]);
    let inside = [(bore, low), (bore, 0.8), (0.166, 0.44)].map(Vec2::from);
    let window = Opening {
        y: 2.16,
        half: Vec2::new(0.168, 0.62),
        square: 4.5,
        lip: 0.022,
        sides: SIDES,
        rings: 8,
    };
    let mut neck = turned(&outside, SIDES)
        .and(turned(&inside, SIDES))
        .and(window.front(low, high, wall, bore, true))
        .and(back_half(low, high, wall, SIDES, false))
        .and(back_half(low, high, bore, SIDES, true));
    // The drill leaves a cone at the end of the hole.
    neck.add(turned(&[(0.0, high + 0.11), (bore, high)].map(Vec2::from), SIDES));
    neck.add(turned(
        &profile(&[
            (wall, high, 0.0),
            (wall, 3.22, 0.35),
            (0.545, 3.62, 0.08),
            (0.545, 3.70, 0.012),
            (0.520, 3.725, 0.0),
        ]),
        SIDES,
    ));
    // It is dark in the hole.
    let neck = neck.marked(|p, m| {
        let r = p.x.hypot(p.z);
        let deep = 1.0 - soft_step(bore + 0.01, wall - 0.03, r);
        Mark { dirt: (m.dirt + 0.75 * deep).min(1.0), ..m }
    });

    let grip = 0.575;
    let mut body = profile(&[
        (0.45, 3.715, 0.0),
        (0.52, 3.72, 0.0),
        (0.52, 3.80, 0.015),
        (0.605, 3.815, 0.0),
        (0.635, 3.845, 0.02),
        (0.635, 4.075, 0.02),
        (0.605, 4.105, 0.01),
        (0.54, 4.11, 0.015),
        (0.54, 4.19, 0.015),
        (0.575, 4.20, 0.01),
        (0.588, 4.215, 0.01),
        (0.588, 4.33, 0.012),
        (0.535, 4.355, 0.0),
        (0.535, 7.145, 0.0),
        (0.588, 7.17, 0.012),
        (0.588, 7.285, 0.01),
        (0.575, 7.30, 0.01),
        (0.51, 7.31, 0.015),
        (0.51, 7.42, 0.015),
        (0.55, 7.46, 0.015),
        (0.55, 7.60, 0.0),
    ]);
    let (radius, top, lip) = (0.55, 11.0, 0.075);
    let flat = Milled { radius, low: 8.0, high: 9.62, flat: 0.468, mill: 0.55 };
    body.push(Vec2::new(radius, flat.ends().0));
    let mut upper = vec![Vec2::new(radius, flat.ends().1)];
    upper.extend(hit_lip(radius, top, lip));
    let hit = |s| battered(s, radius, top, 7, 0.13);
    let body = turned(&body, SIDES).and(flat.shape()).and(hit(turned(&upper, SIDES)));

    // Plugs of leather from the last holes. The top one is not straight.
    let plug = |seed: f32| {
        let p = [
            (0., 0.),
            (0.150, 0.),
            (0.158, 0.010),
            (0.160, 0.075),
            (0.156, 0.145),
            (0.140, 0.160),
            (0., 0.164),
        ];
        Shape::lathe(&p.map(Vec2::from), 56)
            .bent(move |p| p + Vec3::new(1.0, 0.6, 1.0) * 0.004 * noise(p * 12.0 + seed))
    };
    // One lies on the other in the tube.
    let plugs = Shape::join([
        plug(1.0).turned_x(4.0).moved(0.008, 1.42, 0.004),
        plug(5.0).turned_y(70.0).turned_z(-6.0).moved(-0.006, 1.60, 0.010),
        plug(9.0).turned_y(20.0).turned_x(24.0).turned_z(9.0).moved(0.004, 1.80, 0.030),
    ]);

    ToolModel::default()
        .part("edge", Surface::polished_steel().around(Vec3::Y).age(0.3).seed(0.1), edge)
        .part("neck", Surface::steel().around(Vec3::Y).age(0.45).seed(0.25), neck)
        .part("body", Surface::steel().around(Vec3::Y).age(0.5).seed(0.4), body)
        .part(
            "knurl",
            Surface::steel().relief(0.4).age(0.5).seed(0.55),
            knurl(grip, 4.29, 7.21, 30, 0.036),
        )
        .part(
            "plugs",
            Surface::leather(Color::srgb(0.70, 0.46, 0.27), Color::srgb(0.42, 0.24, 0.12))
                .scale(0.28),
            plugs,
        )
        .part("hit_face", hammered().seed(0.65), hit(hit_face(radius, top, lip)))
        .part("mark", etch().seed(0.7), etched_size('3', 0.29, 8.81, flat.flat))
        .lies(lying(-0.6))
        .view("window", Vec3::new(0.0, 1.9, 0.0), Vec3::new(-0.22, 0.30, 1.0), 3.0)
        .view("edge", Vec3::new(0.0, 0.25, 0.0), Vec3::new(0.35, -0.75, 0.9), 1.6)
        .view("knurl", Vec3::new(0.0, 4.5, 0.0), Vec3::new(-0.3, 0.3, 1.0), 3.0)
        .view("hit_end", Vec3::new(0.0, 10.1, 0.0), Vec3::new(0.3, 0.55, 0.8), 4.2)
}

// ---------------------------------------------------------------- rivet setter

/// The points of a hollow part of a ball, from the middle to the edge at height 0.
pub(super) fn dish(radius: f32, depth: f32, steps: usize) -> Vec<Vec2> {
    let ball = (radius * radius + depth * depth) / (2.0 * depth);
    let end = (radius / ball).asin();
    (0..=steps)
        .map(|i| {
            let a = end * i as f32 / steps as f32;
            Vec2::new(ball * a.sin(), ball * a.cos() - (ball - depth))
        })
        .collect()
}

/// Steel rivet setter. The polished cup in the lower end holds the round cap of a rivet.
/// The origin is the middle of the rim of the cup.
pub fn rivet_setter() -> ToolModel {
    let cup = turned(&dish(0.425, 0.165, 24), SIDES)
        .marked(|p, m| Mark { dirt: (0.85 * soft_step(0.03, 0.16, p.y)).min(1.0), ..m });
    let points = [
        (0.425, 0.0, 0.0),
        (0.442, -0.004, 0.006),
        (0.480, -0.004, 0.012),
        (0.575, 0.20, 0.03),
        (0.575, 1.55, 0.02),
        (0.52, 1.60, 0.02),
        (0.52, 1.68, 0.02),
        (0.60, 1.74, 0.02),
        (0.60, 2.55, 0.06),
        (0.545, 2.68, 0.05),
    ];
    let mut body = profile(&points);
    // Round rings make the grip.
    let (first, pitch, count) = (2.80, 0.27, 13);
    body.push(Vec2::new(0.545, first));
    for i in 0..count {
        let (start, wide) = (first + pitch * i as f32 + 0.035, pitch - 0.07);
        body.push(Vec2::new(0.545, start - 0.004));
        body.extend((0..=9).map(|k| {
            let a = PI * k as f32 / 9.0;
            let high = 0.018 + 0.042 * a.sin().max(0.0).powf(0.6);
            Vec2::new(0.545 + high, start + wide * (0.5 - 0.5 * a.cos()))
        }));
        body.push(Vec2::new(0.545, start + wide + 0.004));
    }
    let end = first + pitch * count as f32;
    let (radius, top, lip) = (0.60, 10.0, 0.06);
    let flat = Milled { radius, low: 7.25, high: 8.75, flat: 0.515, mill: 0.55 };
    body.extend(profile(&[
        (0.545, end + 0.06, 0.0),
        (0.545, end + 0.08, 0.05),
        (radius, end + 0.20, 0.06),
        (radius, flat.ends().0, 0.0),
    ]));
    let mut upper = vec![Vec2::new(radius, flat.ends().1)];
    upper.extend(hit_lip(radius, top, lip));
    let hit = |s| battered(s, radius, top, 3, 0.12);
    let body = turned(&body, SIDES).and(flat.shape()).and(hit(turned(&upper, SIDES)));
    let steel = Surface::steel()
        .around(Vec3::Y)
        .colors(Color::srgb(0.70, 0.70, 0.71), Color::srgb(0.33, 0.29, 0.25))
        .roughness(0.34);
    ToolModel::default()
        .part("cup", Surface::polished_steel().around(Vec3::Y).roughness(0.1).age(0.3), cup)
        .part("body", steel.age(0.48).seed(0.45), body)
        .part("hit_face", hammered().seed(0.5), hit(hit_face(radius, top, lip)))
        .part("mark", etch().seed(0.8), etched_size('8', 0.29, 8.0, flat.flat))
        .lies(lying(-0.3))
        .view("cup", Vec3::new(0.0, 0.1, 0.0), Vec3::new(0.35, -0.5, 1.0), 2.4)
        .view("grip", Vec3::new(0.0, 5.0, 0.0), Vec3::new(-0.35, 0.3, 1.0), 4.0)
        .view("hit_end", Vec3::new(0.0, 9.2, 0.0), Vec3::new(0.3, 0.6, 0.8), 3.8)
}

/// The small anvil below a rivet: a steel disc with a dish. The origin is the middle of its base.
pub fn rivet_anvil() -> ToolModel {
    let top = 0.8;
    let mut points = vec![(0.0, 0.0, 0.0), (1.21, 0.0, 0.03), (1.25, 0.04, 0.03)];
    points.extend([
        (1.25, 0.70, 0.03),
        (1.16, top, 0.03),
        (0.50, top, 0.02),
        (0.47, top - 0.006, 0.0),
    ]);
    let mut dish = dish(0.47, 0.11, 18);
    dish.reverse();
    let dish: Vec<Vec2> = dish.iter().map(|p| Vec2::new(p.x, top - 0.006 - p.y)).collect();
    let dish =
        turned(&dish, 96).marked(|p, m| Mark { dirt: 0.7 * soft_step(0.02, 0.12, top - p.y), ..m });
    ToolModel::default()
        .part("base", Surface::steel().around(Vec3::Y).seed(0.2), turned(&profile(&points), 128))
        .part("dish", Surface::polished_steel().around(Vec3::Y), dish)
        .view("dish", Vec3::new(0.0, top, 0.0), Vec3::new(0.2, 0.9, 0.7), 3.2)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Parts without a hole point outward, also when they are open.
    #[test]
    fn faces_point_outward() {
        for tool in [
            stitching_chisel_4mm(),
            one_tooth_chisel(),
            mallet(),
            round_hole_punch(),
            rivet_setter(),
            rivet_anvil(),
        ] {
            for part in &tool.parts {
                let (low, high) = part.shape.bounds();
                assert!(low.is_finite() && high.is_finite(), "{}", part.name);
                let middle = part.shape.clone().placed(
                    bevy::transform::components::Transform::from_translation(-(low + high) / 2.0),
                );
                // The two dishes are open and look away from their metal.
                if !["cup", "dish", "edge", "hit_face"].contains(&part.name) {
                    assert!(middle.volume() > 0.0, "{}", part.name);
                }
            }
            assert!(tool.triangle_count() <= 60_000, "{}", tool.triangle_count());
        }
    }

    #[test]
    fn the_teeth_have_the_correct_pitch() {
        let teeth = &stitching_chisel_4mm().parts[0].shape;
        let (low, high) = teeth.bounds();
        assert!(low.y.abs() < 1e-4 && (high.y - TOOTH_ROOT).abs() < 1e-4);
        assert!((high.x + low.x).abs() < 1e-4);
        assert!((high.x - 1.5 * TOOTH_PITCH_CM) < TOOTH_PITCH_CM / 2.0);
    }

    #[test]
    fn main_sizes_are_real() {
        let size = |t: ToolModel| {
            let (low, high) = t.bounds(Quat::IDENTITY);
            high - low
        };
        assert!((10.0..11.2).contains(&size(stitching_chisel_4mm()).y));
        assert!((8.9..9.1).contains(&size(mallet()).y));
        assert!((26.5..27.5).contains(&size(mallet()).x));
        assert!((10.8..11.2).contains(&size(round_hole_punch()).y));
        assert!((9.8..10.2).contains(&size(rivet_setter()).y));
    }
}
