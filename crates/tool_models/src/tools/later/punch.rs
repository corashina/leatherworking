//! Punches for straps: strap end, oblong and revolving punch.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::color::Color;
use bevy::math::{Quat, Vec2, Vec3};

use crate::model::{Joint, Motion, ToolModel};
use crate::noise::noise;
use crate::outline::{Outline, circle, round_each};
use crate::shape::{Mark, Shape, smooth_path};
use crate::surface::Surface;
use crate::text;
use crate::tools::cutting::{part, slotted_head};
use crate::tools::edge::{curve, dome, ramp};
use crate::tools::later::kit::settled;
use crate::tools::striking::{Milled, battered, etch, hammered, hit_face, hit_lip, lying, turned};

/// The number of sides of a round shank.
const SIDES: usize = 64;

// ---------------------------------------------------------------- shank

/// The upper end of a punch: a round bar with cut rings, a flat place for the size and a top
/// that shows many hits.
struct Shank {
    radius: f32,
    low: f32,
    top: f32,
    rings: usize,
    mark: &'static str,
    seed: u64,
}

impl Shank {
    fn add_to(&self, model: ToolModel, steel: Surface, ink: Surface) -> ToolModel {
        let (r, low, top, lip) = (self.radius, self.low, self.top, 0.08);
        let mut body =
            vec![(r - 0.14, low, 0.0), (r - 0.04, low, 0.02), (r + 0.05, low + 0.07, 0.03)];
        body.extend([(r + 0.05, low + 0.30, 0.03), (r - 0.05, low + 0.37, 0.03)]);
        let first = low + 0.55;
        for i in 0..self.rings {
            let y = first + 0.26 * i as f32;
            body.extend([
                (r - 0.05, y - 0.04, 0.0),
                (r, y, 0.03),
                (r, y + 0.16, 0.03),
                (r - 0.05, y + 0.20, 0.0),
            ]);
        }
        let end = first + 0.26 * self.rings as f32;
        let flat =
            Milled { radius: r, low: end + 0.65, high: end + 2.55, flat: r - 0.09, mill: 0.55 };
        body.extend([(r - 0.05, end + 0.02, 0.02), (r, end + 0.10, 0.03), (r, flat.ends().0, 0.0)]);
        // These corners are small, so two steps make each one round.
        let corners: Vec<_> = body.iter().map(|&(x, y, round)| (Vec2::new(x, y), round)).collect();
        let outline = open_corners(&corners);
        let mut upper = vec![Vec2::new(r, flat.ends().1)];
        upper.extend(hit_lip(r, top, lip));
        let hit = |s| battered(s, r, top, self.seed, 0.14);
        let shape = turned(&outline, SIDES).and(flat.shape()).and(hit(turned(&upper, SIDES)));
        let mark = text::raised(self.mark, 0.30, 0.04, 0.0012).turned_z(90.0).moved(
            0.0,
            end + 1.6,
            flat.flat,
        );
        let seed = self.seed as f32 * 0.13;
        model
            .part("shank", steel.around(Vec3::Y).seed(seed), shape)
            .part("hit_face", hammered().seed(seed + 0.1), hit(hit_face(r, top, lip)))
            .part("mark", ink.seed(seed + 0.2), mark)
            .view("mark", Vec3::new(0.0, end + 1.4, 0.0), Vec3::new(-0.3, 0.3, 1.0), 5.0)
    }
}

/// Rounds the corners of an open line of (radius, height) points. Both ends stay sharp.
fn open_corners(corners: &[(Vec2, f32)]) -> Vec<Vec2> {
    let mut all = corners.to_vec();
    let last = all.len() - 1;
    all[0].1 = 0.0;
    all[last].1 = 0.0;
    round_each(&all, 2)
}

// ---------------------------------------------------------------- strap end punch

/// Half of the width of the strap.
const STRAP_HALF: f32 = 1.9;

/// The cut line of the strap end as (x, z), from the back at +Z around the point to -Z.
/// `out` moves it outward.
fn strap_line(out: f32) -> Vec<Vec2> {
    let side: Vec<Vec2> = [-1.7, -1.1, -0.5].map(|x| Vec2::new(x, STRAP_HALF)).to_vec();
    let bend = (0..=16).map(|i| {
        let t = i as f32 / 16.0;
        let (a, b, c) = (Vec2::new(-0.2, STRAP_HALF), Vec2::new(1.15, 1.75), Vec2::new(1.98, 0.05));
        a.lerp(b, t).lerp(b.lerp(c, t), t)
    });
    let half: Vec<Vec2> = side.into_iter().chain(bend).collect();
    let mut line = half.clone();
    line.push(Vec2::new(2.0, 0.0));
    line.extend(half.iter().rev().map(|p| Vec2::new(p.x, -p.y)));
    let last = line.len() - 1;
    (0..=last)
        .map(|i| {
            let before = (line[i] - line[i.saturating_sub(1)]).normalize_or(Vec2::X);
            let after = (line[(i + 1).min(last)] - line[i]).normalize_or(-Vec2::X);
            let way = (before + after).normalize_or(before);
            let normal = way.perp();
            line[i] + normal * (out / normal.dot(before.perp()).max(0.6))
        })
        .collect()
}

/// The wall of the blade between two heights. Each row is (height, thickness).
/// The inner side goes straight up, so the strap keeps its size.
fn strap_wall(rows: &[(f32, f32)]) -> Shape {
    let inner = strap_line(0.0);
    let ring = |&(y, thick): &(f32, f32)| -> Vec<Vec3> {
        let outer = strap_line(thick);
        outer.iter().chain(inner.iter().rev()).map(|p| Vec3::new(p.x, y, p.y)).collect()
    };
    Shape::skin(&rows.iter().map(ring).collect::<Vec<_>>())
}

/// Punch that cuts an English point at the end of a 38 mm strap.
/// The point goes to +X, 2 cm from the origin. The sides are at z = 1.9 and z = -1.9.
pub fn strap_end_punch() -> ToolModel {
    let edge =
        strap_wall(&[(0.0, 0.0), (0.004, 0.004), (0.03, 0.012), (0.42, 0.15), (0.46, 0.162)]);
    let wall = strap_wall(&[(0.46, 0.166), (0.52, 0.18), (1.5, 0.24), (2.4, 0.30)])
        // It is dark between the walls.
        .marked(|p, m| {
            let inside = p.x < 1.9 && p.z.abs() < STRAP_HALF + 0.01;
            Mark { dirt: if inside { m.dirt.max(0.55 * ramp(0.6, 2.2, p.y)) } else { m.dirt }, ..m }
        });
    // The solid part above the walls gets narrow and becomes round.
    let neck = 0.60;
    let rings: Vec<Vec<Vec3>> = [
        (2.18, 0.26, 0.0),
        (2.22, 0.335, 0.0),
        (2.30, 0.36, 0.0),
        (2.75, 0.36, 0.0),
        (2.85, 0.34, 0.01),
    ]
    .into_iter()
    .chain((1..=14).map(|i| {
        let t = i as f32 / 14.0;
        (2.85 + 1.85 * t, 0.34, 0.01 + 0.99 * (1.0 - (1.0 - t).powf(2.3)))
    }))
    .map(|(y, out, round)| {
        let mut ring = strap_line(out);
        let (a, b) = (ring[ring.len() - 1], ring[0]);
        let back = (1..10).map(|i| a.lerp(b, i as f32 / 10.0));
        ring.extend(back.map(|p| p - Vec2::X * out * 0.3));
        ring.iter()
            .map(|p| p.lerp(p.normalize() * neck, round))
            .map(|p| Vec3::new(p.x, y, p.y))
            .collect()
    })
    .collect();
    let dark = Surface::dark_steel()
        .colors(Color::srgb(0.19, 0.195, 0.21), Color::srgb(0.58, 0.58, 0.60))
        .age(0.4);
    let model = ToolModel::default()
        .part("edge", Surface::polished_steel().age(0.2).seed(0.2), edge)
        .part("wall", dark.seed(0.3), wall)
        .part("shoulder", dark.seed(0.4), Shape::loft(&rings))
        .view("edge", Vec3::new(0.3, 0.7, 0.0), Vec3::new(0.8, -0.65, 0.9), 6.4)
        .view("side", Vec3::new(0.0, 2.0, 0.0), Vec3::new(0.9, 0.35, 1.0), 8.0)
        .view("back", Vec3::new(-0.5, 1.6, 0.0), Vec3::new(-1.0, 0.1, 0.45), 6.5);
    let shank = Shank { radius: 0.72, low: 4.62, top: 12.0, rings: 5, mark: "38 MM", seed: 17 };
    let model = shank.add_to(model, dark, Surface::steel().roughness(0.4));
    settled(model, lying(0.0))
}

// ---------------------------------------------------------------- oblong punch

/// A slot outline at height `y`. `long` and `wide` are half of its size. An equal `long` and
/// `wide` give a circle.
fn slot_ring(long: f32, wide: f32, y: f32) -> Vec<Vec3> {
    let half = 20;
    [1.0, -1.0]
        .iter()
        .flat_map(|&side| {
            (0..=half).map(move |i| {
                let a = PI * i as f32 / half as f32;
                let (x, z) = (side * (long - wide + wide * a.sin()), side * wide * a.cos());
                Vec3::new(x, y, z)
            })
        })
        .collect()
}

/// Punch for the slot of a buckle, 25 x 5 mm. The plugs come out of the window at the front.
/// The origin is the middle of the cutting edge.
pub fn oblong_punch() -> ToolModel {
    const SLOT: Vec2 = Vec2::new(1.25, 0.25);
    const WALL: f32 = 0.27;
    let (low, high) = (1.35, 3.1);
    let ring = |more: f32, y: f32| slot_ring(SLOT.x + more, SLOT.y + more, y);
    // The hole gets a little wider to the top, so the plugs do not stop in it.
    let edge = Shape::closed_loft(&[
        ring(0.012, 0.45),
        ring(0.003, 0.12),
        ring(0.0, 0.004),
        ring(0.001, 0.0),
        ring(0.004, 0.006),
        ring(0.135, 0.42),
        ring(0.140, 0.45),
    ]);
    let lower = Shape::closed_loft(&[
        ring(0.02, low),
        ring(0.012, 0.45),
        ring(0.140, 0.45),
        ring(0.155, 0.52),
        ring(0.225, 0.95),
        ring(WALL - 0.012, 1.2),
        ring(WALL, low),
    ]);
    // The part with the window. Its back wall comes to the front, so the plugs fall out.
    let (long, wide) = (SLOT.x + WALL, SLOT.y + WALL);
    let window = 1.16;
    let rows = 14;
    let middle: Vec<Vec<Vec3>> = (0..=rows)
        .map(|i| {
            let t = i as f32 / rows as f32;
            let y = low + (high - low) * t;
            let back = -SLOT.y + (wide + SLOT.y - 0.004) * t.powf(2.2);
            // The window gets narrow at its upper end.
            let half = window - 0.42 * (1.0 - (1.0 - ramp(0.55, 1.0, t).powi(2)).sqrt());
            // The round end starts at the corner of the window.
            let first = ((half - (long - wide)) / wide).clamp(0.0, 1.0).asin();
            let bow = |side: f32| {
                (0..=16).map(move |k| {
                    let a = first + (PI - first) * k as f32 / 16.0;
                    let x = side * (long - wide + wide * a.sin());
                    (Vec2::new(x, wide * a.cos()), 0.0)
                })
            };
            let front = wide * first.cos();
            let mut outline = vec![(Vec2::new(half, front), 0.0)];
            outline.extend(bow(1.0));
            outline.extend(bow(-1.0).rev());
            outline.extend([
                (Vec2::new(-half, front), 0.0),
                (Vec2::new(-half, back), 0.003),
                (Vec2::new(half, back), 0.003),
            ]);
            round_each(&outline, 3).iter().map(|p| Vec3::new(p.x, y, p.y)).collect()
        })
        .collect();
    let middle = Shape::skin(&middle);
    let mut rings = vec![slot_ring(long, wide, high), slot_ring(long, wide, high + 0.3)];
    rings.extend((1..=14).map(|i| {
        let t = i as f32 / 14.0;
        let (narrow, round) = (ramp(0.0, 1.0, t), ramp(0.1, 1.0, t));
        slot_ring(
            long + (0.56 - long) * narrow,
            wide + (0.56 - wide) * round,
            high + 0.3 + 1.35 * t,
        )
    }));
    let body = lower.and(middle).and(Shape::loft(&rings)).marked(|p, m| {
        // It is dark in the hole.
        let inside = p.z.abs() < SLOT.y + 0.03 && p.x.abs() < SLOT.x + 0.03 && p.y < high - 0.02;
        Mark { dirt: if inside { m.dirt.max(0.6) } else { m.dirt }, ..m }
    });
    let steel = Surface::steel()
        .colors(Color::srgb(0.70, 0.70, 0.71), Color::srgb(0.33, 0.29, 0.25))
        .roughness(0.32)
        .age(0.45);
    let model = ToolModel::default()
        .part("edge", Surface::polished_steel().age(0.2).seed(0.7), edge)
        .part("body", steel.seed(0.8), body)
        .view("edge", Vec3::new(0.0, 0.4, 0.0), Vec3::new(0.4, -0.8, 0.8), 4.0)
        .view("window", Vec3::new(0.0, 2.1, 0.0), Vec3::new(-0.35, 0.3, 1.0), 5.6);
    let shank = Shank { radius: 0.62, low: 4.70, top: 11.4, rings: 7, mark: "25X5", seed: 23 };
    settled(shank.add_to(model, steel, etch()), lying(0.0))
}

// ---------------------------------------------------------------- revolving punch

/// The hole sizes of the wheel in mm. The first one is at the origin when `turret` is 0.
const HOLES_MM: [f32; 6] = [3.0, 3.5, 4.0, 4.5, 2.0, 2.5];
/// From the middle of the wheel to the edge of each tube.
const WHEEL: f32 = 1.9;
/// The bolt that joins the two halves of the pliers.
const PIVOT: Vec2 = Vec2::new(-3.7, 0.15);
/// Half of the thickness of the inner half.
const INNER: f32 = 0.46;
/// The thickness of the two outer plates.
const PLATE: f32 = 0.2;

/// A flat bar with round ends along a line. `half(x)` is half of its width.
fn strip(line: &[(f32, f32)], half: &[(f32, f32)]) -> Outline {
    let points: Vec<Vec3> = line.iter().map(|p| Vec3::new(p.0, p.1, 0.0)).collect();
    let line = crate::shape::even_path(&smooth_path(&points, 10), 0.22);
    let last = line.len() - 1;
    let total: f32 = line.windows(2).map(|w| w[0].distance(w[1])).sum();
    let step = total / last as f32;
    // More points at both ends, where the outline is round.
    let mut places: Vec<f32> = (1..last).map(|i| i as f32 * step).collect();
    for i in 1..8 {
        let near = 0.45 * (1.0 - (FRAC_PI_2 * i as f32 / 8.0).cos());
        places.extend([near, total - near]);
    }
    places.sort_by(f32::total_cmp);
    places.dedup_by(|a, b| (*a - *b).abs() < 0.004);
    let at = |d: f32| {
        let f = (d / step).clamp(0.0, last as f32 - 1e-3);
        let i = f as usize;
        let p = line[i].lerp(line[i + 1], f - i as f32).truncate();
        let way = (line[(i + 2).min(last)] - line[i.saturating_sub(1)]).truncate();
        (p, way.normalize().perp())
    };
    let side = |d: f32, sign: f32| {
        let (p, normal) = at(d);
        let wide = curve(half, p.x);
        p + normal * sign * wide * dome(d.min(total - d), wide)
    };
    let mut outline = vec![at(0.0).0];
    outline.extend(places.iter().map(|&d| side(d, 1.0)));
    outline.push(at(total).0);
    outline.extend(places.iter().rev().map(|&d| side(d, -1.0)));
    Outline::new(outline)
}

/// One steel tube of the wheel. Its edge is at y = 0, and it looks down.
fn punch_tube(hole_mm: f32) -> Shape {
    let r = hole_mm / 20.0;
    let points = [
        (r + 0.004, 0.75),
        (r, 0.10),
        (r, 0.003),
        (r + 0.002, 0.0),
        (r + 0.006, 0.006),
        (r + 0.055, 0.17),
        (r + 0.066, 0.19),
        (r + 0.070, 0.22),
        (r + 0.070, 0.56),
        (r + 0.12, 0.62),
        (r + 0.12, 0.90),
        (r + 0.004, 0.90),
    ]
    .map(Vec2::from);
    Shape::lathe(&points, 36).marked(|p, m| {
        let inside = p.x.hypot(p.z) < r + 0.005 && p.y > 0.02;
        Mark { dirt: if inside { 1.0 } else { m.dirt }, ..m }
    })
}

/// The steel handle and its soft grip. `line` goes from the front to the back.
fn handle(line: &[(f32, f32)], seed: f32) -> (Shape, Shape) {
    let points: Vec<Vec3> = line.iter().map(|p| Vec3::new(p.0, p.1, 0.0)).collect();
    let path = crate::shape::even_path(&smooth_path(&points, 10), 0.3);
    let section = |half: Vec2, power: f32, count: usize| -> Vec<Vec2> {
        (0..count)
            .map(|i| {
                let d = Vec2::from_angle(TAU * i as f32 / count as f32);
                d.abs().powf(power) * d.signum() * half
            })
            .collect()
    };
    let steel = Shape::bar(&path[..path.len() / 2], |_| section(Vec2::new(0.43, 0.42), 0.45, 32));
    // The grip starts after the steel comes out. Its ends are round.
    let start = path.len() * 2 / 5;
    let grip = crate::shape::even_path(&path[start..], 0.12);
    let long = 0.12 * (grip.len() - 1) as f32;
    let grip = Shape::bar(&grip, |t| {
        let (d, end) = (t * long, (1.0 - t) * long);
        let ribs = ramp(0.7, 1.0, d) * ramp(1.0, 1.4, end);
        let rib = 0.022 * ribs * (TAU * d / 0.72).cos();
        let lip = 0.05 * (1.0 - ramp(0.25, 0.45, d));
        let size = Vec2::new(0.62, 0.56) + 0.07 * ramp(4.0, 1.0, end) + rib + lip;
        let round = (0.72 + 0.28 * dome(d, 0.12)) * dome(end, 0.5).max(0.02);
        section(size * round, 0.72, 36)
    })
    .bent(|p| p + Vec3::Y * 0.012 * noise(p * 1.3 + seed));
    (steel, grip)
}

/// Revolving punch: pliers with six tubes on a wheel.
/// The origin is the edge of the tube that works. The leather goes between it and the brass anvil.
pub fn revolving_punch() -> ToolModel {
    let pivot = PIVOT.extend(0.0);
    let middle = Vec3::new(0.0, WHEEL, 0.0);

    // The outer half: two plates that hold the wheel, and the lower handle.
    let plate = strip(
        &[(0.95, 1.98), (0.0, 1.9), (-1.9, 1.35), (PIVOT.x, PIVOT.y), (-5.2, -0.72), (-6.9, -1.25)],
        &[(-6.9, 0.40), (-5.4, 0.46), (PIVOT.x, 0.80), (-1.9, 0.66), (0.0, 0.92), (0.95, 0.92)],
    );
    let plate = Shape::extrude(&plate, PLATE, 0.035);
    let gap = INNER + 0.015;
    let frame = plate.clone().moved(0.0, 0.0, gap).and(plate.moved(0.0, 0.0, -gap - PLATE));
    let (steel, grip) = handle(
        &[
            (-5.5, -0.86),
            (-6.9, -1.25),
            (-9.5, -1.78),
            (-13.0, -2.05),
            (-16.5, -1.75),
            (-18.6, -1.45),
        ],
        1.0,
    );
    let outer = gap + PLATE;
    let bolt = |at: Vec2, radius: f32| {
        let head = slotted_head(radius, 0.13, 0.09, 0.03).turned_x(90.0).turned_z(35.0);
        let washer = Shape::lathe(
            &round_each(
                &[
                    (Vec2::new(0.0, 0.0), 0.0),
                    (Vec2::new(radius * 1.35, 0.0), 0.0),
                    (Vec2::new(radius * 1.35, 0.06), 0.02),
                    (Vec2::new(0.0, 0.06), 0.0),
                ],
                3,
            ),
            48,
        )
        .turned_x(90.0);
        let six: Vec<Vec2> = circle(Vec2::ZERO, radius * 1.12, 6);
        let nut = Shape::extrude(&Outline::new(six), 0.22, 0.03);
        head.moved(0.0, 0.0, outer + 0.05)
            .and(washer.moved(0.0, 0.0, outer - 0.005))
            .and(nut.moved(0.0, 0.0, -outer - 0.215))
            .moved(at.x, at.y, 0.0)
    };
    let bolts = bolt(PIVOT, 0.42).and(bolt(Vec2::new(0.0, WHEEL), 0.36));

    // The wheel: a body with six sides, a tube in each side.
    let six = circle(Vec2::ZERO, 1.27, 6).iter().map(|p| (*p, 0.10)).collect::<Vec<_>>();
    let hub = Shape::extrude(&Outline::new(round_each(&six, 3)), 2.0 * INNER - 0.04, 0.05)
        .moved(0.0, 0.0, -INNER + 0.02)
        .moved(0.0, WHEEL, 0.0);
    let tubes = Shape::join(HOLES_MM.iter().enumerate().map(|(i, &size)| {
        punch_tube(size).moved(0.0, -WHEEL, 0.0).turned_z(-60.0 * i as f32).moved(0.0, WHEEL, 0.0)
    }));

    // The inner half: the anvil below the wheel, and the upper handle.
    let arm = strip(
        &[
            (0.75, -0.78),
            (-0.6, -0.80),
            (-2.2, -0.52),
            (PIVOT.x, PIVOT.y),
            (-5.2, 1.02),
            (-6.9, 1.52),
        ],
        &[(-6.9, 0.40), (-5.2, 0.46), (PIVOT.x, 0.74), (-2.2, 0.46), (-0.6, 0.38), (0.75, 0.38)],
    );
    let arm = Shape::extrude(&arm, 2.0 * INNER, 0.05).moved(0.0, 0.0, -INNER);
    let (upper_steel, upper_grip) = handle(
        &[(-5.5, 1.14), (-6.9, 1.52), (-9.5, 2.05), (-13.0, 2.32), (-16.5, 2.02), (-18.6, 1.72)],
        6.0,
    );
    // The wheel leaves small rings in the soft anvil.
    let anvil: Vec<Vec2> = [
        (0.0, -0.45),
        (0.44, -0.45),
        (0.44, -0.035),
        (0.43, -0.01),
        (0.41, 0.0),
        (0.18, 0.0),
        (0.165, -0.008),
        (0.15, 0.0),
        (0.0, 0.0),
    ]
    .map(Vec2::from)
    .to_vec();
    let anvil = Shape::lathe(&anvil, 56);

    // A bent leaf of spring steel pushes the handles apart.
    let leaf = smooth_path(
        &[
            Vec3::new(-5.75, -0.50, 0.0),
            Vec3::new(-6.6, -0.72, 0.0),
            Vec3::new(-7.5, -0.72, 0.0),
            Vec3::new(-8.4, -0.10, 0.0),
            Vec3::new(-8.75, 0.75, 0.0),
            Vec3::new(-8.80, 1.40, 0.0),
        ],
        6,
    );
    let leaf = Shape::bar(&leaf, |_| {
        round_each(
            &[(0.27, 0.035), (-0.27, 0.035), (-0.27, -0.035), (0.27, -0.035)]
                .map(|p| (Vec2::from(p), 0.012)),
            2,
        )
    });

    let nickel = Surface::chrome().along(Vec3::X).roughness(0.2).relief(0.4).age(0.45);
    let vinyl = Surface::rubber(Color::srgb(0.42, 0.075, 0.06))
        .colors(Color::srgb(0.42, 0.075, 0.06), Color::srgb(0.24, 0.05, 0.045))
        .roughness(0.45)
        .relief(0.7);
    let model = ToolModel::default()
        .part("frame", nickel.seed(0.1), frame)
        .part("handle", nickel.seed(0.2), steel)
        .part("grip", vinyl.seed(0.3), grip)
        .part("bolts", Surface::steel().along(Vec3::X).roughness(0.22).seed(0.4), bolts)
        .joint(Joint {
            name: "turret",
            origin: middle,
            axis: Vec3::Z,
            motion: Motion::Turn,
            range: (0.0, 360.0),
            start: 0.0,
            parts: vec![
                part("wheel", nickel.along(Vec3::Z).roughness(0.28).seed(0.5), hub),
                part("tubes", Surface::steel().along(Vec3::Z).roughness(0.24).seed(0.6), tubes),
            ],
        })
        .joint(Joint {
            name: "anvil_handle",
            origin: pivot,
            axis: Vec3::NEG_Z,
            motion: Motion::Turn,
            range: (0.0, 12.0),
            start: 9.0,
            parts: vec![
                part("arm", nickel.seed(0.7), arm),
                part("handle", nickel.seed(0.8), upper_steel),
                part("grip", vinyl.seed(0.9), upper_grip),
                part("anvil", Surface::brass().around(Vec3::Y).age(0.6).seed(1.0), anvil),
            ],
        })
        .joint(Joint {
            name: "spring",
            origin: Vec3::new(-5.75, -0.50, 0.0),
            axis: Vec3::NEG_Z,
            motion: Motion::Turn,
            range: (0.0, 20.4),
            start: 15.3,
            parts: vec![part("leaf", Surface::steel().roughness(0.3).seed(1.1), leaf)],
        })
        .view("wheel", Vec3::new(-0.4, 1.3, 0.0), Vec3::new(0.45, 0.25, 1.0), 7.5)
        .view("tubes", Vec3::new(0.0, 0.5, 0.0), Vec3::new(0.9, 0.12, 0.6), 4.6)
        .view("pivot", Vec3::new(-5.0, 0.3, 0.0), Vec3::new(-0.2, 0.3, 1.0), 9.0)
        .view("grips", Vec3::new(-14.0, 0.8, 0.0), Vec3::new(-0.4, 0.4, 1.0), 13.0);
    settled(model, Quat::from_rotation_x(-FRAC_PI_2))
}
