//! Tools for wet work: glue brush, wool dauber and water sponge.

use std::f32::consts::{PI, TAU};

use bevy::color::Color;
use bevy::math::{IVec3, Quat, Vec2, Vec3};
use bevy::transform::components::Transform;

use super::edge::{curve, dome, hill, mix, ramp, rows, wire};
use crate::iso;
use crate::model::ToolModel;
use crate::noise::{Rng, fbm, noise};
use crate::shape::{Mark, Shape, hairs};
use crate::surface::Surface;
use crate::text;

const TIN: Color = Color::srgb(0.74, 0.75, 0.76);
const GLUE: Color = Color::srgb(0.86, 0.77, 0.56);

/// A flat ring with round sides: `half.x` is along X, `half.y` is along Z.
fn flat_ring(half: Vec2, power: f32, y: f32, count: usize) -> Vec<Vec3> {
    (0..count)
        .map(|i| {
            let (s, c) = (TAU * i as f32 / count as f32).sin_cos();
            let e = 2.0 / power;
            Vec3::new(
                s.signum() * s.abs().powf(e) * half.x,
                y,
                c.signum() * c.abs().powf(e) * half.y,
            )
        })
        .collect()
}

// ---------------------------------------------------------------- glue brush

/// A flat glue brush with real bristles, a tin ferrule and a wooden handle.
///
/// The handle stands up. The wide side is across X, and the brush moves along X.
/// The origin is the middle of the bristle tips.
pub fn glue_brush() -> ToolModel {
    const LIP: f32 = 2.15;
    const TOP: f32 = 4.05;
    const END: f32 = 17.8;
    const SIDES: usize = 76;
    let tin_half = |y: f32| {
        let t = ramp(LIP, TOP, y);
        Vec2::new(mix(0.30, 0.40, t), mix(0.98, 0.86, t))
    };
    let tin_power = |y: f32| mix(4.2, 2.7, ramp(LIP, TOP, y));

    // Three lines are pressed into the tin. The metal between them comes out a little.
    let pressed = [2.95, 3.22, 3.49];
    let press = |y: f32| -> f32 {
        pressed
            .iter()
            .map(|l| 0.034 * hill(y - l, 0.038) - 0.010 * hill((y - l).abs() - 0.085, 0.035))
            .sum()
    };
    let ferrule = {
        let fine: Vec<_> = pressed.iter().map(|l| (*l, 0.13)).chain([(LIP, 0.04)]).collect();
        let ys = rows(LIP, TOP, 26, &fine);
        let rim = |y: f32| 0.016 * (2.0 - dome(y - LIP, 0.016) - dome(TOP - y, 0.016));
        let mut rings: Vec<_> = ys
            .iter()
            .map(|&y| flat_ring(tin_half(y) - press(y) - rim(y), tin_power(y), y, SIDES))
            .collect();
        rings.extend(ys.iter().rev().step_by(4).map(|&y| {
            let y = y.clamp(LIP + 0.004, TOP - 0.004);
            flat_ring(tin_half(y) - 0.036 - press(y), tin_power(y), y, SIDES)
        }));
        Shape::closed_loft(&rings).bent(|p| {
            let dent = 0.007 * noise(p * 1.7 + 2.0);
            p + Vec3::new(p.x.signum() * dent, 0.0, 0.0)
        })
    };
    // Two small nails hold the tin on the wood, on each side.
    let nails =
        Shape::join([(-1.0, -0.42), (-1.0, 0.42), (1.0, -0.42), (1.0, 0.42)].map(|(side, z)| {
            let x = side * (tin_half(3.8).x - 0.004);
            Shape::ball(Vec3::new(0.022, 0.062, 0.062), 24).moved(x, 3.79, z)
        }));

    let handle_half = |y: f32| {
        let z = curve(
            &[
                (3.6, 0.80),
                (4.2, 0.80),
                (5.0, 0.72),
                (7.4, 0.44),
                (9.0, 0.42),
                (13.5, 0.66),
                (15.6, 0.70),
                (17.8, 0.55),
            ],
            y,
        );
        let x = curve(
            &[(3.6, 0.345), (4.2, 0.35), (7.4, 0.375), (9.0, 0.37), (13.5, 0.36), (17.8, 0.29)],
            y,
        );
        let end = dome(END - y, 0.62);
        Vec2::new(x * dome(END - y, 0.30), z * end)
    };
    let handle_power = |y: f32| mix(2.7, 2.25, ramp(4.0, 7.0, y));
    let handle = |from: f32, to: f32, more: f32, n: usize| {
        let rings: Vec<_> = rows(from, to, n, &[])
            .iter()
            .map(|&y| {
                let step = more * ramp(0.0, 0.05, y - from);
                let half = (handle_half(y) + step).max(Vec2::splat(1e-4));
                flat_ring(half, handle_power(y), y, SIDES)
            })
            .collect();
        Shape::loft(&rings).bent(|p| {
            let soft = 0.006 * noise(p * Vec3::new(1.0, 0.7, 1.0) + 9.0);
            p + Vec3::new(p.x.signum() * soft, 0.0, 0.10 * ramp(9.0, 17.0, p.y))
        })
    };
    let wood = handle(3.6, END - 0.02, 0.0, 60);
    // The end was dipped in lacquer. The lower limit of the lacquer is not straight.
    let dipped = handle(14.6, END, 0.012, 30).bent(|p| {
        let near = 1.0 - ramp(14.6, 15.6, p.y);
        p + Vec3::Y * near * (0.10 * noise(Vec3::new(p.x * 2.0, 1.0, p.z * 2.0)))
    });
    let size = text::raised("8", 0.46, 0.055, 0.003)
        .turned_z(90.0)
        .turned_y(90.0)
        .moved(0.0, 11.4, 0.0)
        .bent(|p| {
            let half = handle_half(p.y);
            let power = handle_power(p.y);
            let z = p.z / half.y;
            let x = half.x * (1.0 - z.abs().powf(power)).powf(1.0 / power);
            let soft = 0.006 * noise(Vec3::new(x, p.y * 0.7, p.z) + 9.0);
            Vec3::new(x + soft + 0.002 + p.x, p.y, p.z + 0.10 * ramp(9.0, 17.0, p.y))
        });

    // Bristles. Groups of them hold together, as after many uses with glue.
    let mut group_rng = Rng::new(77);
    let groups: Vec<Vec2> =
        (0..46).map(|_| Vec2::new(group_rng.signed(), group_rng.signed())).collect();
    let glue_at = |p: Vec3| {
        let high = ramp(1.35, 2.1, p.y + 0.45 * noise(p * Vec3::new(2.5, 1.0, 2.2) + 5.0));
        let some = ramp(-0.05, 0.35, noise(Vec3::new(p.x * 3.0, p.y * 0.8, p.z * 2.6) + 21.0));
        let low = 1.0 - ramp(0.10, 0.62, p.y + 0.3 * noise(p * 3.0));
        let tips = ramp(0.0, 0.4, noise(Vec3::new(p.x * 4.0, p.y * 0.7, p.z * 4.2) + 40.0));
        (high * some).max(low * tips)
    };
    let bristles = hairs(2700, 12, (0.0085, 0.0055), 3, |rng| {
        let mut d = Vec2::new(rng.signed(), rng.signed());
        if rng.unit() < 0.4 {
            // More bristles near the outer side, because only these are visible.
            let k = rng.range(0.90, 1.0) / d.abs().max_element().max(0.01);
            d = if d.x.abs() * 1.9 > d.y.abs() {
                Vec2::new(d.x.signum() * k.min(1.0), d.y)
            } else {
                d * k
            };
        }
        let stray = rng.unit() < 0.02;
        let near = groups
            .iter()
            .min_by(|a, b| a.distance_squared(d).total_cmp(&b.distance_squared(d)))
            .copied()
            .unwrap_or(d);
        let pull = 0.45 * rng.unit();
        let end = d.lerp(near, pull);
        // The bristles fill the round corners of the tin.
        let d = d / (d.x.abs().powf(4.0) + d.y.abs().powf(4.0)).powf(0.25).max(1.0);
        let root = Vec3::new(d.x * 0.245, LIP + 0.12, d.y * 0.90);
        let swell = if stray { rng.range(1.2, 1.5) } else { rng.range(1.02, 1.12) };
        let mut tip = Vec3::new(
            end.x * 0.20 + 0.02 * rng.signed(),
            0.11 * rng.signed() + 0.10 * end.y * end.y + 0.05 * noise(near.extend(1.0) * 9.0),
            end.y * 0.93 + 0.03 * rng.signed(),
        );
        if stray {
            tip += Vec3::new(0.30 * rng.signed(), rng.range(-0.05, 0.35), 0.30 * rng.signed());
        }
        let wave = Vec3::new(rng.signed(), 0.0, rng.signed()) * 0.018;
        let middle = Vec3::new(d.x * 0.29 * swell, 1.15, d.y * 0.97 * swell);
        (0..=6)
            .map(|i| {
                let t = i as f32 / 6.0;
                let a = root.lerp(middle, t);
                a.lerp(middle.lerp(tip, t), t) + wave * (t * 4.0 + d.x * 5.0).sin()
            })
            .collect()
    })
    .marked(|p, m| {
        // Between the bristles it is dark.
        let edge = (p.x.abs() / 0.28).max(p.z.abs() / 0.97);
        let deep = (1.0 - ramp(0.55, 0.95, edge)) * ramp(0.05, 0.5, p.y);
        let root = 0.55 * ramp(LIP - 0.28, LIP, p.y);
        Mark { mask: glue_at(p), dirt: (0.75 * deep).max(root), ..m }
    });
    let core = {
        let ring = |y: f32, k: f32| flat_ring(Vec2::new(0.215, 0.86) * k, 3.0, y, 40);
        Shape::loft(&[ring(0.35, 0.55), ring(0.8, 0.86), ring(1.5, 0.93), ring(2.3, 1.0)])
            .marked(|_, m| Mark { dirt: 0.9, id: 0.2, ..m })
    };
    // Dry glue between the bristles below the tin, and a thin edge of it on the tin.
    let lumps = {
        let shell = |p: Vec3| {
            // The outer side of the bristles, a little wider below.
            let out = Vec2::new(0.262, 0.93) * (1.0 + 0.05 * (LIP - p.y));
            let e = (p.x / out.x).abs().powf(4.2) + (p.z / out.y).abs().powf(4.2);
            let away = (e.powf(1.0 / 4.2) - 1.0) * out.x.min(0.5);
            // Long drops along the bristles.
            let q = Vec3::new(p.x * 3.0, p.y * 1.5, p.z * 5.5);
            let fall = (LIP + 0.02 - p.y).max(0.0);
            let n = noise(q) + 0.5 * noise(q * Vec3::new(2.2, 2.6, 2.4) + 9.0) - fall * 2.3 + 0.12;
            let thick = 0.046 * ramp(-0.05, 0.40, n) + 0.006 * noise(p * 16.0) - 0.012;
            (away.abs() - thick).max(p.y - LIP - 0.02 - 0.05 * noise(q * 1.3 + 4.0))
        };
        iso::surface(Vec3::new(-0.38, 1.35, -1.08), Vec3::new(0.38, 2.32, 1.08), 0.021, shell)
    };
    let bristle = Surface::fibre(Color::srgb(0.70, 0.55, 0.37));
    let dry = Surface::plastic(GLUE).roughness(0.38).gloss(0.3).age(0.5);
    let red = Surface::plastic(Color::srgb(0.42, 0.06, 0.045)).roughness(0.3).gloss(0.6).age(0.6);
    let tin = Surface { color: TIN, ..Surface::steel() };
    ToolModel::default()
        .part("bristles", Surface { second: GLUE, ..bristle }, bristles)
        .part("bristle core", bristle, core)
        .part("dry glue", dry, lumps)
        .part("ferrule", tin.along(Vec3::Y).relief(0.35).roughness(0.27).age(0.55), ferrule)
        .part("nails", tin.roughness(0.3).seed(3.0), nails)
        .part("handle", Surface::beech().gloss(0.4).age(0.5).seed(4.0), wood)
        .part("lacquer", red, dipped)
        .part("size", Surface::ink(), size)
        .lies(Quat::from_rotation_z(-90f32.to_radians()))
        .view("tips", Vec3::new(0.0, 0.75, 0.0), Vec3::new(1.0, 0.35, 0.55), 3.2)
        .view("ferrule", Vec3::new(0.0, 2.8, 0.0), Vec3::new(1.0, 0.45, 0.45), 4.2)
        .view("handle", Vec3::new(0.0, 12.9, 0.0), Vec3::new(1.0, 0.5, 0.5), 7.0)
}

// ---------------------------------------------------------------- wool dauber

/// A wool fibre as a flat strip that looks away from `centre`. All fibres then get soft light.
fn fibre(path: &[Vec3], centre: Vec3, tilt: f32, half: f32, id: f32) -> Shape {
    let last = path.len() - 1;
    let mut points = Vec::with_capacity(path.len() * 2);
    for (i, &p) in path.iter().enumerate() {
        let way = (path[(i + 1).min(last)] - path[i.saturating_sub(1)]).normalize_or(Vec3::Y);
        let out = (p - centre).normalize_or(Vec3::Y);
        let side = way.cross(out).normalize_or(Vec3::X);
        let side = Quat::from_axis_angle(way, tilt) * side;
        let t = i as f32 / last as f32;
        let r = half * (1.0 - 0.6 * (2.0 * t - 1.0).powi(4));
        points.extend([p - side * r, p + side * r]);
    }
    let faces = (0..last as u32).flat_map(|i| {
        let a = 2 * i;
        [[a, a + 1, a + 3], [a, a + 3, a + 2]]
    });
    Shape::from_triangles(&points, faces.collect()).with_id(id)
}

/// A ball of wool on a twisted steel wire, for dye and finish. One wire goes up, makes the loop
/// and comes down again.
///
/// The wire stands up. The origin is the lowest point of the ball.
pub fn wool_dauber() -> ToolModel {
    const R: f32 = 1.25;
    const TOP: f32 = 11.4;
    let centre = Vec3::Y * R;
    let gauge = 0.068;

    let wire_shape = {
        let turns = 13.5;
        let low = 1.3;
        let strand = |t: f32, side: f32| {
            let a = TAU * turns * (t - 1.0);
            let sway = Vec3::new(
                0.07 * (t * 5.0).sin() * t,
                mix(low, TOP, t),
                0.05 * (t * 3.7 + 1.0).sin() * t,
            );
            let end = Vec3::new(0.07 * 5f32.sin(), 0.0, 0.05 * 4.7f32.sin());
            sway - end + Vec3::new(a.cos(), 0.0, a.sin()) * gauge * 0.99 * side
        };
        let count = 190;
        let mut path: Vec<Vec3> =
            (0..=count).map(|i| strand(i as f32 / count as f32, 1.0)).collect();
        // The loop is a drop shape in the X-Y plane.
        let half = [
            (0.10, 0.10),
            (0.22, 0.26),
            (0.40, 0.48),
            (0.52, 0.76),
            (0.50, 1.05),
            (0.33, 1.29),
            (0.0, 1.39),
        ];
        // It starts in the direction of the twist.
        let deep = |y: f32| 0.05 * (y / 0.12).min(1.0) * (1.0 - ramp(0.2, 0.9, y));
        let right = half.iter().map(|p| Vec3::new(p.0, TOP + p.1, deep(p.1)));
        let left = half.iter().rev().skip(1).map(|p| Vec3::new(-p.0, TOP + p.1, -deep(p.1)));
        let near = 1.0 - 0.12 / (TOP - low);
        let mut bow = vec![strand(near, 1.0), path[count]];
        bow.extend(right.chain(left));
        bow.extend([strand(1.0, -1.0), strand(near, -1.0)]);
        let soft = crate::shape::smooth_path(&bow, 7);
        path.extend(&soft[8..soft.len() - 8]);
        path.extend((0..=count).rev().map(|i| strand(i as f32 / count as f32, -1.0)));
        wire(&path, 1, gauge, 12)
    };

    // The ball becomes flat below, where it touches the leather.
    let press = |p: Vec3| {
        let y = p.y - R;
        let wide = 1.0 + 0.05 * ramp(0.2, -1.0, y);
        Vec3::new(p.x * wide, R + if y < -0.95 { -0.95 + (y + 0.95) * 0.55 } else { y }, p.z * wide)
    };
    let dye = |p: Vec3| {
        let y = p.y + 0.34 * fbm(p * 1.5 + 3.0, 3) + 0.12 * noise(p * 5.0);
        0.88 * (1.0 - ramp(0.55, 1.15, y))
    };
    let core = Shape::ball(Vec3::splat(1.0), 88)
        .bent(|p| p * (1.02 + 0.06 * fbm(p * 4.0, 3) + 0.035 * noise(p * 15.0)))
        .placed(Transform::from_translation(centre))
        .bent(press)
        .marked(|p, m| Mark { mask: dye(p), dirt: 0.22, id: 0.5, ..m });

    // Wool grows in locks. All fibres of a lock have almost the same curl.
    let (mut all, mut flat) = (Shape::default(), Shape::default());
    let mut rng = Rng::new(9);
    const LOCKS: usize = 840;
    for k in 0..LOCKS {
        let y = 1.0 - 2.0 * (k as f32 + 0.5) / LOCKS as f32;
        let a = k as f32 * 2.399_963;
        let r = (1.0 - y * y).sqrt();
        let base = (Vec3::new(a.cos() * r, y, a.sin() * r)
            + Vec3::new(rng.signed(), rng.signed(), rng.signed()) * 0.07)
            .normalize();
        if base.y > 0.985 {
            continue;
        }
        let side = Vec3::new(rng.signed(), rng.signed(), rng.signed()).normalize_or(Vec3::X);
        let (long, turns) = (rng.range(0.30, 0.60), rng.range(0.5, 1.05));
        let (phase, curl) = (rng.unit() * TAU, rng.range(0.04, 0.085));
        let hand = if rng.unit() < 0.5 { -1.0 } else { 1.0 };
        let high = rng.range(0.13, 0.24);
        for _ in 0..11 {
            let free = rng.unit() < 0.07;
            let jitter = Vec3::new(rng.signed(), rng.signed(), rng.signed());
            let n = (base + jitter * 0.085).normalize();
            let along = (side - n * side.dot(n) + jitter * 0.12).normalize();
            let across = n.cross(along);
            let (long, high) = if free {
                (long * 1.05, high + rng.range(0.03, 0.11))
            } else {
                (long * rng.range(0.8, 1.1), high * rng.range(0.6, 1.05))
            };
            let phase = phase + 0.5 * rng.signed();
            let parts = if free { 10 } else { 6 };
            let path: Vec<Vec3> = (0..=parts)
                .map(|i| {
                    let t = i as f32 / parts as f32;
                    let angle = phase + hand * TAU * turns * t;
                    let c = curl * (0.4 + 0.8 * t);
                    let rise = high * (PI * (0.08 + 0.72 * t)).sin();
                    let p = (n + along * long * (t - 0.4)).normalize()
                        * (0.97 + rise + c * 0.7 * angle.sin())
                        + across * c * angle.cos();
                    press(p + centre)
                })
                .collect();
            if free {
                all.add(Shape::hair(&path, 2, 0.0048, 0.003, rng.unit()));
            } else {
                flat.add(fibre(&path, centre, jitter.x * 0.6, 0.0058, rng.unit()));
            }
        }
    }
    let all = all.and(flat);
    let (low, _) = all.bounds();
    let fibres = all.marked(|p, m| {
        let depth = (press(centre) - p).length();
        Mark { mask: dye(p), dirt: 0.32 * (1.0 - ramp(0.98, 1.14, depth)), ..m }
    });

    let wool = Surface {
        second: Color::srgb(0.36, 0.145, 0.055),
        mask_shine: 0.0,
        ..Surface::fibre(Color::srgb(0.90, 0.84, 0.72))
    }
    .roughness(1.0);
    let down = |s: Shape| s.moved(0.0, -low.y, 0.0);
    ToolModel::default()
        .part("wire", Surface::steel().along(Vec3::Y).relief(0.2).roughness(0.26), down(wire_shape))
        .part("wool core", wool, down(core))
        .part("wool", wool, down(fibres))
        .lies(Quat::from_rotation_z(-96.1f32.to_radians()) * Quat::from_rotation_y(PI / 2.0))
        .view("wool", Vec3::new(0.0, 1.2, 0.0), Vec3::new(0.6, 0.25, 1.0), 4.2)
        .view("fibres", Vec3::new(0.3, 0.9, 0.9), Vec3::new(0.35, 0.2, 1.0), 1.8)
        .view("loop", Vec3::new(0.0, 11.3, 0.0), Vec3::new(0.3, 0.3, 1.0), 4.5)
}

// ---------------------------------------------------------------- water sponge

/// The distance to the nearest random bubble. `size` is the space between bubbles, in cm.
/// Only a bubble that opens the skin wide enough counts. `depth` gives the place below the skin.
fn bubbles(
    p: Vec3,
    size: f32,
    (small, large): (f32, f32),
    seed: i32,
    depth: impl Fn(Vec3) -> f32,
) -> f32 {
    let q = p / size;
    let cell = q.floor().as_ivec3();
    let mut best = f32::MAX;
    for z in -1..=1 {
        for y in -1..=1 {
            for x in -1..=1 {
                let c = cell + IVec3::new(x, y, z);
                let key = (c.x as i64 * 73_856_093)
                    ^ (c.y as i64 * 19_349_663)
                    ^ (c.z as i64 * 83_492_791)
                    ^ (seed as i64 * 7_919);
                let mut rng = Rng::new(key as u64);
                let at = Vec3::new(rng.unit(), rng.unit(), rng.unit());
                let r = mix(small, large, rng.unit().powf(2.0));
                // The bubbles are a little flat, and not all in the same direction.
                let flat = Vec3::new(rng.range(0.7, 1.1), rng.range(0.8, 1.3), rng.range(0.7, 1.1));
                let centre = (c.as_vec3() + at) * size;
                let d = ((p - centre) * flat).length() - r;
                if d < best.min(0.12) && (-0.5..0.36).contains(&(depth(centre) / r)) {
                    best = d;
                }
            }
        }
    }
    best.min(1.0)
}

/// A cellulose sponge, wet on its lower side. It wipes along X.
/// The origin is the middle of the lower face.
pub fn water_sponge() -> ToolModel {
    let half = Vec3::new(4.5, 1.75, 3.0);
    let outer = move |p: Vec3| {
        let q = p + Vec3::new(noise(p * 0.45), 0.7 * noise(p * 0.4 + 7.0), noise(p * 0.45 + 13.0))
            * 0.22;
        // One long side is pressed in by fingers.
        let squeeze = 0.16 * hill(p.x - 0.8, 1.6) * ramp(1.2, 3.0, p.z);
        iso::box_distance(q + Vec3::Z * squeeze, half - 0.05, 0.55)
    };
    let f = move |p: Vec3| {
        let body = outer(p);
        // Only the skin needs holes.
        if body > 0.12 || body < -0.75 {
            return body;
        }
        let depth = |q: Vec3| -outer(q);
        let holes = bubbles(p, 1.25, (0.16, 0.52), 1, depth)
            .min(bubbles(p, 0.72, (0.11, 0.27), 2, depth))
            .min(bubbles(p, 0.46, (0.085, 0.16), 3, depth));
        let rough = body + 0.022 * noise(p * 5.5);
        // Deep inside the sponge is full, so there are no closed bubbles.
        iso::soft_cut(rough, holes, 0.045)
    };
    let limit = half + 0.35;
    let shape = iso::surface(-limit, limit, 0.068, f)
        .marked(|p, m| {
            let deep = ramp(0.05, 0.42, -outer(p));
            let wet =
                1.0 - ramp(-1.05, -0.05, p.y + 0.35 * fbm(p * 0.9, 3) + 0.08 * noise(p * 4.0));
            Mark { dirt: 0.9 * deep, mask: wet * 0.95, ..m }
        })
        .moved(0.0, half.y - 0.05, 0.0);
    let (low, _) = shape.bounds();
    ToolModel::default()
        .part(
            "sponge",
            Surface { second: Color::srgb(0.62, 0.43, 0.20), ..Surface::sponge() }
                .scale(0.8)
                .seed(2.0),
            shape.moved(0.0, -low.y, 0.0),
        )
        .view("corner", Vec3::new(3.2, 1.9, 2.0), Vec3::new(0.8, 0.8, 1.0), 5.0)
        .view("holes", Vec3::new(0.5, 3.4, 0.8), Vec3::new(0.1, 1.0, 0.7), 3.0)
        .view("wet_side", Vec3::new(-1.0, 0.9, 3.0), Vec3::new(-0.3, 0.25, 1.0), 4.5)
}
