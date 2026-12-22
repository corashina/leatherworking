//! Things that stay on the bench below the leather: cutting mat, punching board and stone slab.

use std::f32::consts::{PI, TAU};

use bevy::color::Color;
use bevy::math::{Vec2, Vec3};

use super::marking::flat_marks;
use crate::model::ToolModel;
use crate::noise::{Rng, fbm, noise};
use crate::outline::{Outline, circle, rounded_rect, triangulate};
use crate::shape::{Mark, Shape, inset};
use crate::surface::Surface;
use crate::text;

// Each board is made in the x-y plane with z up. This lays it on the bench.
fn lay(shape: Shape) -> Shape {
    shape.turned_x(-90.0)
}

// ---------------------------------------------------------------- small helpers

/// The same closed loop with points at an even distance.
fn even_loop(points: &[Vec2], step: f32) -> Vec<Vec2> {
    let next = |i: usize| points[(i + 1) % points.len()];
    let total: f32 = (0..points.len()).map(|i| points[i].distance(next(i))).sum();
    let count = (total / step).round() as usize;
    let step = total / count as f32;
    let mut out = Vec::with_capacity(count);
    let (mut i, mut before) = (0, 0.0);
    for k in 0..count {
        let want = k as f32 * step;
        while before + points[i].distance(next(i)) < want && i + 1 < points.len() {
            before += points[i].distance(next(i));
            i += 1;
        }
        let t = (want - before) / points[i].distance(next(i)).max(1e-6);
        out.push(points[i].lerp(next(i), t.clamp(0.0, 1.0)));
    }
    out
}

/// A flat face inside a loop that has no bends inward.
fn fan(ring: &[Vec3], up: bool) -> Shape {
    let n = ring.len() as u32;
    let mut points = ring.to_vec();
    points.push(ring.iter().sum::<Vec3>() / n as f32);
    let triangles =
        (0..n).map(|i| if up { [i, (i + 1) % n, n] } else { [(i + 1) % n, i, n] }).collect();
    Shape::from_triangles(&points, triangles)
}

/// A mark in a flat face: rings from the outer limit to the middle. The first ring is on the face.
struct Pit {
    rings: Vec<Vec<Vec3>>,
    centre: Vec2,
    reach: f32,
}

/// The cut of one chisel tooth in plastic. The material makes a small lip around it.
fn slit(centre: Vec2, angle: f32, half: Vec2, depth: f32) -> Pit {
    let n = 12;
    let ring = |long: f32, wide: f32, z: f32| -> Vec<Vec3> {
        (0..n)
            .map(|i| {
                let a = TAU * i as f32 / n as f32;
                // Between an ellipse and a diamond: this is the section of the tooth.
                let p = Vec2::new(a.cos(), a.sin() * (0.55 + 0.45 * a.sin().abs()));
                (centre + Vec2::from_angle(angle).rotate(p * Vec2::new(long, wide))).extend(z)
            })
            .collect()
    };
    let (l, w) = (half.x, half.y);
    Pit {
        rings: vec![
            // The first band is flat. Then the large face next to it stays flat too.
            ring(l + 0.065, w + 0.065, 0.0),
            ring(l + 0.045, w + 0.045, 0.0),
            ring(l + 0.010, w + 0.012, 0.0045),
            ring(l, w, -0.002),
            ring(l * 0.93, w * 0.62, -depth * 0.5),
            ring(l * 0.72, 0.0004, -depth),
        ],
        centre,
        reach: l + 0.07,
    }
}

/// The round cut of a hole punch, with the island that stays in the middle.
fn round_cut(centre: Vec2, radius: f32, depth: f32) -> Pit {
    let n = ((radius * 150.0) as usize).clamp(24, 48);
    let rings = [
        (0.065, 0.0),
        (0.045, 0.0),
        (0.010, 0.0045),
        (0.0, -0.002),
        (-0.010, -depth),
        (-0.030, -0.004),
        (-0.040, 0.001),
        (-0.060, -0.002),
    ]
    .map(|(more, z)| circle(centre, radius + more, n).iter().map(|p| p.extend(z)).collect());
    Pit { rings: rings.to_vec(), centre, reach: radius + 0.07 }
}

/// A flat face with pits, at height z = 0. Pits must not touch each other.
fn pitted_face(outer: &[Vec2], pits: &[Pit]) -> Shape {
    let holes: Vec<Vec<Vec2>> =
        pits.iter().map(|p| p.rings[0].iter().map(|v| v.truncate()).collect()).collect();
    let points: Vec<Vec3> =
        outer.iter().chain(holes.iter().flatten()).map(|p| p.extend(0.0)).collect();
    // `triangulate` also gives triangles without area. They would look like sharp edges.
    let wide_enough = |t: &[u32; 3]| {
        let p = t.map(|i| points[i as usize].truncate());
        let longest = (0..3).map(|k| p[k].distance(p[(k + 1) % 3])).fold(0.0, f32::max);
        (p[1] - p[0]).perp_dot(p[2] - p[0]) > longest * 2e-4
    };
    let mut triangles = triangulate(outer, &holes);
    triangles.retain(wide_enough);
    let mut all = Shape::from_triangles(&points, triangles);
    for pit in pits {
        all.add(Shape::skin(&pit.rings)).add(fan(&pit.rings[pit.rings.len() - 1], true));
    }
    all
}

// ---------------------------------------------------------------- cutting mat

/// A self-healing mat with three layers and a printed grid.
pub fn cutting_mat() -> ToolModel {
    const SIZE: Vec2 = Vec2::new(45.0, 30.0);
    const HALF: Vec2 = Vec2::new(21.0, 13.5);
    const HIGH: f32 = 0.3;
    let hole = Vec2::new(SIZE.x / 2.0 - 0.8, SIZE.y / 2.0 - 0.8);
    let sheet =
        |less: f32| {
            Outline::new(rounded_rect(Vec2::ZERO, SIZE - 2.0 * less, 0.7 - less, 16))
                .with_hole(circle(hole, 0.32 + less, 48))
        };
    let layer = |low: f32, high: f32, (bottom, top): (f32, f32)| {
        let levels = [
            (bottom + 0.06, low),
            (bottom, low),
            (bottom * 0.3, low + bottom * 0.3),
            (0.0, low + bottom),
            (0.0, high - top),
            (top * 0.3, high - top * 0.3),
            (top, high),
            (top + 0.06, high),
        ];
        lay(Shape::extrude_levels(&sheet(0.0), &levels))
    };

    let ink = Surface::ink().colors(Color::srgb(0.76, 0.74, 0.55), Color::srgb(0.2, 0.36, 0.28));
    let mut lines = Vec::new();
    for (x, y) in [(HALF.x, 0.0), (0.0, HALF.y)] {
        for s in [-1.0, 1.0] {
            let half = Vec2::new(if x > 0.0 { 0.024 } else { HALF.x + 0.024 }, 0.024);
            let half = if x > 0.0 { Vec2::new(0.024, HALF.y + 0.024) } else { half };
            lines.push((Vec2::new(x, y) * s, half, 0.0));
        }
    }
    // Two help lines start at the corner: 45 and 60 degrees.
    let corner = -HALF;
    for degrees in [45.0f32, 60.0] {
        let way = Vec2::from_angle(degrees.to_radians());
        let long = 2.0 * HALF.y / way.y;
        lines.push((corner + way * long / 2.0, Vec2::new(long / 2.0, 0.011), degrees.to_radians()));
    }
    let mut print = flat_marks(&lines, 0.0012);
    let label = |n: u32| text::raised(&n.to_string(), 0.42, 0.05, 0.0012);
    for cm in (0..=40).step_by(5) {
        for s in [-1.0, 1.0] {
            print.add(label(cm).moved(cm as f32 - HALF.x, s * (HALF.y + 0.5), 0.0));
        }
    }
    for cm in (5..=25).step_by(5) {
        for s in [-1.0, 1.0] {
            let x = s * (HALF.x + 0.62);
            print.add(label(cm).moved(x, cm as f32 - HALF.y, 0.0));
        }
    }
    for (degrees, along) in [(45.0f32, 14.9), (60.0, 14.9)] {
        let way = Vec2::from_angle(degrees.to_radians());
        let at = corner + way * along + way.perp() * 0.3;
        let text = text::raised(&format!("{degrees}"), 0.32, 0.038, 0.0012);
        print.add(text.turned_z(degrees).moved(at.x, at.y, 0.0));
    }

    // Old cuts that closed again. Each is a very thin low ridge.
    let mut rng = Rng::new(71);
    let mut cuts = Shape::default();
    for i in 0..46 {
        let long = if i % 3 == 0 { rng.range(7.0, 19.0) } else { rng.range(1.2, 6.0) };
        let angle =
            [0.0, PI / 2.0, 0.6][i % 3] + rng.signed() * if i % 5 == 0 { 0.6 } else { 0.05 };
        let way = Vec2::from_angle(angle);
        let limit = SIZE / 2.0 - 1.2 - way.abs() * long / 2.0;
        let at = Vec2::new(rng.signed(), rng.signed()) * limit.max(Vec2::ZERO);
        let bend = rng.signed() * 0.02 * long;
        let n = 24;
        let wide = rng.range(0.004, 0.008);
        let rings: Vec<Vec<Vec3>> = (0..=n)
            .map(|k| {
                let t = k as f32 / n as f32 * 2.0 - 1.0;
                let middle = at + way * t * long / 2.0 + way.perp() * bend * (1.0 - t * t);
                let half = wide * (1.0 - t.powi(8)).max(0.02);
                [(-half, -0.001), (half, -0.001), (0.0, 0.0022)]
                    .map(|(s, z)| (middle + way.perp() * s).extend(z))
                    .to_vec()
            })
            .collect();
        cuts.add(Shape::loft(&rings));
    }

    let green = Surface::cutting_mat(Vec3::new(HALF.x, 0.0, HALF.y)).age(0.25).seed(1.0);
    let core = Color::srgb(0.035, 0.045, 0.042);
    let edge = Vec3::new(-SIZE.x / 2.0, HIGH, SIZE.y / 2.0);
    ToolModel::default()
        .part("top", green, layer(0.172, HIGH, (0.004, 0.022)))
        .part("bottom", green.seed(2.0), layer(0.0, 0.128, (0.022, 0.004)))
        .part(
            "core",
            Surface::rubber(core).age(0.2),
            lay(Shape::extrude(&sheet(0.007), 0.06, 0.0)).moved(0.0, 0.12, 0.0),
        )
        .part("print", ink, lay(print).moved(0.0, HIGH, 0.0))
        .part(
            "cuts",
            Surface::plastic(Color::srgb(0.055, 0.20, 0.155)).age(0.1).roughness(0.7),
            lay(cuts).moved(0.0, HIGH, 0.0),
        )
        .view("corner", edge + Vec3::new(1.5, -0.1, -1.0), Vec3::new(-0.5, 0.55, 1.0), 5.0)
        .view("edge", edge + Vec3::new(0.9, -0.15, -0.2), Vec3::new(-0.55, 0.3, 1.0), 2.0)
        .view("hole", Vec3::new(hole.x - 0.8, HIGH, -hole.y + 0.7), Vec3::new(0.3, 1.0, 0.7), 4.5)
        .view("grid", Vec3::new(-6.0, HIGH, 0.0), Vec3::new(-0.2, 1.0, 0.6), 9.0)
}

// ---------------------------------------------------------------- punching board

/// Marks on the used board: rows of chisel cuts, round cuts and single cuts.
fn board_marks(half: Vec2) -> Vec<Pit> {
    let mut rng = Rng::new(9);
    let mut pits: Vec<Pit> = Vec::new();
    let mut put = |new: Vec<Pit>| {
        let free = new.iter().all(|p| {
            let inside = (p.centre.abs() + p.reach + 0.25).cmplt(half).all();
            inside && pits.iter().all(|q| q.centre.distance(p.centre) > q.reach + p.reach + 0.01)
        });
        if free {
            pits.extend(new);
        }
    };
    for i in 0..140 {
        // People hit the middle most of the time.
        let at = rng.disc() * Vec2::new(9.4, 6.9) * rng.range(0.7, 1.0);
        let turn = [0.0, 0.0, PI / 2.0, 0.35][i % 4] + rng.signed() * 0.12;
        if i % 5 == 4 {
            let radius = [0.15, 0.2, 0.2, 0.25, 0.4][rng.range(0.0, 4.99) as usize];
            put(vec![round_cut(at, radius, rng.range(0.03, 0.08))]);
            continue;
        }
        let teeth = [2, 4, 4, 6, 1][rng.range(0.0, 4.99) as usize];
        let hit = rng.range(0.45, 1.0);
        let lean = rng.signed() * 0.25;
        let row = (0..teeth).map(|k| {
            let k = k as f32 - (teeth - 1) as f32 / 2.0;
            // The mallet does not hit exactly straight, so one side goes deeper.
            let deep = (hit * (1.0 + lean * k / 3.0)).clamp(0.3, 1.0);
            let centre = at + Vec2::from_angle(turn) * k * 0.4;
            slit(
                centre,
                turn + 0.72,
                Vec2::new(0.075 + 0.05 * deep, 0.012 + 0.018 * deep),
                0.15 * deep,
            )
        });
        put(row.collect());
    }
    pits
}

/// A thick board of white plastic with the marks of much work.
pub fn punching_board() -> ToolModel {
    const HALF: Vec2 = Vec2::new(10.0, 7.5);
    const HIGH: f32 = 1.3;
    const BEVEL: f32 = 0.05;
    let loop_ = rounded_rect(Vec2::ZERO, HALF * 2.0, 0.25, 8);
    let fine = even_loop(&loop_, 0.056);
    let level = |inward: f32, z: f32, rough: f32| -> Vec<Vec3> {
        inset(&fine, inward)
            .iter()
            .map(|p| {
                let way = (*p / HALF).abs();
                // The saw made lines across the edge. They lean a little and bend a little.
                let along = if way.x > way.y { p.y } else { p.x };
                let s = along + 0.10 * z + 0.03 * z * z + if way.x > way.y { 40.0 } else { 0.0 };
                let cut = noise(Vec3::new(s * 3.1, 0.5, 0.0)) * 0.35
                    + noise(Vec3::new(s * 9.5, 7.5, z * 0.4)) * 0.65
                    + noise(Vec3::new(p.x * 2.0, p.y * 2.0, z * 3.0)) * 0.3;
                let out =
                    if way.x > way.y { Vec2::X * p.x.signum() } else { Vec2::Y * p.y.signum() };
                (*p + out * cut * 0.013 * rough).extend(z)
            })
            .collect()
    };
    let mut rings = vec![level(BEVEL, 0.0, 0.0)];
    rings.extend((0..=3).map(|i| level(0.0, BEVEL + (HIGH - 2.0 * BEVEL) * i as f32 / 3.0, 1.0)));
    rings.extend([
        level(BEVEL * 0.3, HIGH - BEVEL * 0.3, 0.6),
        level(BEVEL, HIGH, 0.0),
        // This goes below the top face, so no light comes through the joint.
        level(BEVEL + 0.06, HIGH - 0.004, 0.0),
    ]);
    let pits = board_marks(HALF);
    // A narrow flat band is between the edge and the large face.
    let limit = [BEVEL, BEVEL + 0.08].map(|d| inset(&loop_, d));
    let band = Shape::skin(&limit.clone().map(|r| r.iter().map(|p| p.extend(0.0)).collect()));
    let top = pitted_face(&limit[1], &pits)
        .and(band)
        .marked(|p, m| Mark { dirt: (-p.z * 14.0).clamp(0.0, 0.95), ..m })
        .moved(0.0, 0.0, HIGH);
    let body = Shape::skin(&rings).and(fan(&rings[0], false)).and(top);

    let cream = Color::srgb(0.90, 0.87, 0.78);
    ToolModel::default()
        .part(
            "board",
            Surface::plastic(cream)
                .colors(cream, Color::srgb(0.62, 0.55, 0.44))
                .age(0.6)
                .roughness(0.4)
                .relief(0.6)
                .seed(3.0),
            lay(body),
        )
        .view("marks", Vec3::new(0.0, HIGH, 0.0), Vec3::new(0.2, 0.9, 0.7), 5.5)
        .view("cuts", Vec3::new(1.0, HIGH, 1.0), Vec3::new(0.6, 0.7, 0.7), 2.4)
        .view("side", Vec3::new(-8.8, HIGH * 0.6, 7.2), Vec3::new(-0.6, 0.45, 1.0), 4.0)
}

// ---------------------------------------------------------------- stone slab

/// Polished granite with rough sides, on four rubber feet.
pub fn stone_slab() -> ToolModel {
    const HALF: Vec2 = Vec2::new(10.0, 7.5);
    const FOOT: f32 = 0.35;
    const TOP: f32 = FOOT + 3.0;
    const CHAMFER: f32 = 0.16;
    let fine = even_loop(&rounded_rect(Vec2::ZERO, HALF * 2.0, 0.3, 8), 0.13);
    let out = inset(&fine, -1.0);
    // The polished part ends in a line with small chips.
    let limit = |p: Vec2| {
        let chip = (noise(p.extend(2.0) * 1.7) - 0.35).max(0.0) * 0.16;
        TOP - CHAMFER - 0.03 - chip - 0.02 * noise(p.extend(0.0) * 6.0).abs()
    };
    let flat = |inward: f32, z: f32| -> Vec<Vec3> {
        inset(&fine, inward).iter().map(|p| p.extend(z)).collect()
    };
    let end: Vec<Vec3> = fine.iter().map(|p| p.extend(limit(*p))).collect();
    let polished = [
        end.clone(),
        flat(0.0, TOP - CHAMFER),
        flat(0.006, TOP - CHAMFER + 0.008),
        flat(CHAMFER - 0.008, TOP - 0.006),
        flat(CHAMFER, TOP),
    ];
    let top = Shape::skin(&polished).and(fan(&polished[4], true));

    // Below that line the stone is broken.
    let rows = 24;
    let mut rough: Vec<Vec<Vec3>> = (0..=rows)
        .map(|k| {
            let t = k as f32 / rows as f32;
            end.iter()
                .zip(&out)
                .map(|(e, o)| {
                    let way = o - e.truncate();
                    let z = FOOT + (e.z - FOOT) * t;
                    let p = e.truncate().extend(z);
                    let ridges = 0.5 - fbm(p * Vec3::new(0.9, 0.9, 1.3) + 11.0, 3).abs() * 1.9;
                    let push = 0.17 * ridges + 0.10 * fbm(p * 2.6 + 5.0, 3);
                    // No push at the polished line. The lower edge is broken away a little.
                    let ramp = ((e.z - z) / 0.35).clamp(0.0, 1.0).powf(0.6);
                    let low = ((FOOT + 0.25 - z) / 0.25).clamp(0.0, 1.0);
                    let side = push * ramp - 0.14 * low * low;
                    (e.truncate() + way.normalize_or_zero() * side).extend(z)
                })
                .collect()
        })
        .collect();
    let bottom = fan(&rough[0], false);
    let sides = Shape::skin(&std::mem::take(&mut rough)).and(bottom).masked(1.0);

    let foot = [
        (0.0, 0.0),
        (0.72, 0.0),
        (0.80, 0.03),
        (0.84, 0.09),
        (0.90, FOOT - 0.03),
        (0.88, FOOT + 0.05),
        (0.0, FOOT + 0.05),
    ]
    .map(Vec2::from);
    let feet =
        Shape::join([(1., 1.), (-1., 1.), (-1., -1.), (1., -1.)].map(|(x, z)| {
            Shape::lathe(&foot, 64).moved(x * (HALF.x - 1.7), 0.0, z * (HALF.y - 1.7))
        }));
    let stone = Surface::granite().seed(2.0).age(0.25);
    ToolModel::default()
        .part("stone", stone, lay(top.and(sides)))
        .part("feet", Surface::rubber(Color::srgb(0.045, 0.045, 0.048)), feet)
        .view("edge", Vec3::new(-8.0, TOP - 0.7, 7.2), Vec3::new(-0.55, 0.5, 1.0), 5.5)
        .view("top", Vec3::new(2.0, TOP, 1.0), Vec3::new(0.2, 0.8, 0.8), 6.0)
        .view("side", Vec3::new(3.0, TOP * 0.45, 7.5), Vec3::new(0.35, 0.12, 1.0), 6.0)
}
