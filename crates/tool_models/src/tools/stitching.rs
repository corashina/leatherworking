//! Harness needles, waxed thread and a thread spool. All sizes are in cm.

use std::f32::consts::{PI, TAU};

use bevy::color::Color;
use bevy::math::{Mat3, Quat, Vec2, Vec3};
use bevy::transform::components::Transform;

use super::cutting::{no_wear, points, soft_step, solid};
use crate::iso::{line_distance, soft_cut};
use crate::model::ToolModel;
use crate::noise::{Rng, fbm, noise};
use crate::shape::{Shape, even_path, frames, smooth_path, spiral};
use crate::surface::Surface;

const LENGTH: f32 = 5.4;
const EYE_LOW: f32 = 4.96;
const EYE_HIGH: f32 = 5.22;
const EYE_HALF: f32 = 0.027;
/// Where the thread goes through: it pulls on the upper end of the eye.
const EYE: f32 = 5.218;

/// One needle: tip at the origin, eye at the top. The hole goes along Z.
fn needle_shape(sides: usize, cell: f32) -> Shape {
    const JOIN: f32 = 4.62;
    let mut profile = vec![Vec2::ZERO];
    // The tip is a small ball. Harness needles do not cut the leather.
    let ball = 0.019;
    profile.extend((1..=9).map(|i| {
        let a = 0.93 * PI / 2.0 * i as f32 / 9.0;
        Vec2::new(ball * a.sin(), ball * (1.0 - a.cos()))
    }));
    let from = profile[profile.len() - 1];
    profile.extend((1..=22).map(|i| {
        let t = i as f32 / 22.0;
        let y = from.y + (1.5 - from.y) * t * t;
        let s = (y - from.y) / (1.5 - from.y);
        Vec2::new(from.x + (0.05 - from.x) * (1.0 - (1.0 - s).powf(2.1)), y)
    }));
    profile.extend([2.3, 3.1, 3.9, JOIN + 0.04].map(|y| Vec2::new(0.05, y)));
    profile.extend([Vec2::new(0.047, JOIN + 0.08), Vec2::new(0.0, JOIN + 0.08)]);

    // The head is pressed flat, then the eye and its two grooves are cut.
    let half = |y: f32| {
        let t = soft_step(JOIN + 0.08, EYE_LOW, y);
        // The head comes out of the shank with no visible line.
        let round = 0.0498 + 0.0004 * soft_step(JOIN, JOIN + 0.1, y);
        (round + 0.0105 * t, round - 0.0105 * t)
    };
    let head = solid(
        Vec3::new(-0.085, JOIN - 0.03, -0.075),
        Vec3::new(0.085, LENGTH + 0.03, 0.075),
        cell,
        |p| {
            let (wide, thick) = half(p.y.min(LENGTH));
            let end = ((p.y - (LENGTH - 0.17)) / 0.17).max(0.0);
            let body = (Vec3::new(p.x / wide, p.z / thick, end).length() - 1.0) * thick;
            let body = body.max(JOIN - p.y);
            let flat = Vec3::new(p.x, p.y, 0.0);
            let hole = line_distance(flat, Vec3::Y * EYE_LOW, Vec3::Y * EYE_HIGH, EYE_HALF);
            let out = soft_step(JOIN + 0.06, EYE_LOW - 0.05, p.y)
                * (1.0 - soft_step(EYE_HIGH + 0.03, LENGTH - 0.01, p.y));
            let groove = Vec2::new(p.x, p.z.abs() - thick - 0.050 + 0.037 * out).length() - 0.030;
            soft_cut(soft_cut(body, groove, 0.016), hole, 0.016)
        },
    );
    let mut all = no_wear(Shape::lathe(&profile, sides).and(head));
    // Old polish stays in the grooves.
    all = all.marked(|p, mut m| {
        let low = half(p.y).1 - p.z.abs();
        m.dirt = 0.5
            * soft_step(0.006, 0.022, low)
            * soft_step(JOIN + 0.08, JOIN + 0.2, p.y)
            * (1.0 - soft_step(LENGTH - 0.2, LENGTH - 0.12, p.y))
            * (1.0 - soft_step(0.022, 0.034, p.x.abs()));
        m
    });
    all
}

fn nickel() -> Surface {
    Surface::chrome()
        .colors(Color::srgb(0.83, 0.815, 0.785), Color::srgb(0.30, 0.25, 0.20))
        .along(Vec3::Y)
        .roughness(0.11)
        .relief(0.2)
        .age(0.08)
}

/// One harness needle.
pub fn needle() -> ToolModel {
    ToolModel::default()
        .part("needle", nickel(), needle_shape(64, 0.005))
        .lies(Quat::from_mat3(&Mat3::from_cols(Vec3::NEG_Z, Vec3::X, Vec3::NEG_Y)))
        .view("eye", Vec3::new(0.0, 5.08, 0.0), Vec3::new(0.35, 0.25, 1.0), 1.1)
        .view("tip", Vec3::new(0.0, 0.35, 0.0), Vec3::new(0.3, 0.3, 1.0), 1.2)
        .view("near", Vec3::new(0.0, 4.2, 0.0), Vec3::new(0.5, 0.3, 1.0), 3.0)
}

// ---------------------------------------------------------------- thread

/// The radius of the 0.6 mm thread.
const THREAD: f32 = 0.03;

/// Three strands with a twist. `radius` gets the distance from the start and from the end.
/// The places in `parts` are distances where the radius starts or stops to change.
fn twine(path: &[Vec3], pitch: f32, parts: &[f32], radius: impl Fn(f32, f32) -> f32) -> Shape {
    let path = even_path(path, pitch / 7.0);
    let step = path[0].distance(path[1]);
    let total = step * (path.len() - 1) as f32;
    let around = frames(&path);
    let size = |i: usize| radius(step * i as f32, total - step * i as f32);
    let mut cuts: Vec<usize> = parts
        .iter()
        .map(|d| if *d < 0.0 { total + d } else { *d })
        .map(|d| (d / step).round() as usize)
        .chain([0, path.len() - 1])
        .filter(|i| *i < path.len())
        .collect();
    cuts.sort_unstable();
    cuts.dedup();
    let part = (PI / 3.0).sin();
    let mut all = Shape::default();
    for k in 0..3 {
        let line: Vec<Vec3> = around
            .iter()
            .enumerate()
            .map(|(i, (at, x, y))| {
                let a = TAU * (step * i as f32 / pitch + k as f32 / 3.0);
                *at + (*x * a.cos() + *y * a.sin()) * (size(i) / (1.0 + part))
            })
            .collect();
        for cut in cuts.windows(2) {
            let strand = |i: usize| size(i) * part / (1.0 + part) * 1.12;
            let id = 0.42 + 0.08 * k as f32;
            // The parts go into each other a bit, so there is no gap.
            let (from, to) = (cut[0].saturating_sub(1), (cut[1] + 1).min(line.len() - 1));
            all.add(Shape::hair(&line[from..=to], 5, strand(from), strand(to), id));
        }
    }
    // The places between the strands are dark.
    all.marked(|p, mut m| {
        let i = (0..path.len())
            .min_by(|a, b| p.distance_squared(path[*a]).total_cmp(&p.distance_squared(path[*b])))
            .unwrap_or(0);
        m.dirt = 0.75 * (1.0 - soft_step(0.45, 0.88, p.distance(path[i]) / size(i)));
        m
    })
}

/// Makes a path softer without a change of its ends.
fn soften(mut path: Vec<Vec3>, times: usize) -> Vec<Vec3> {
    for _ in 0..times {
        let old = path.clone();
        for i in 1..path.len() - 1 {
            path[i] = (old[i - 1] + old[i] * 2.0 + old[i + 1]) / 4.0;
        }
    }
    path
}

/// A thread that lies on the bench. Where it crosses itself, it goes over the older part.
fn on_bench(line: &[Vec2]) -> Vec<Vec3> {
    let flat: Vec<Vec3> = line.iter().map(|p| Vec3::new(p.x, THREAD, p.y)).collect();
    let mut path = even_path(&flat, 0.03);
    let near = 0.02;
    let mut i = 0;
    while i < path.len() {
        let below = (0..i.saturating_sub(40))
            .filter(|&j| {
                let d = path[i] - path[j];
                Vec2::new(d.x, d.z).length_squared() < near * near
            })
            .map(|j| path[j].y)
            .fold(0.0, f32::max);
        if below > 0.0 {
            let high = below + THREAD * 1.9;
            for k in i.saturating_sub(26)..(i + 27).min(path.len()) {
                let t = (k as f32 - i as f32).abs() / 26.0;
                path[k].y =
                    path[k].y.max(THREAD + (high - THREAD) * (1.0 - soft_step(0.03, 1.0, t)));
            }
            i += 6;
        }
        i += 1;
    }
    path
}

/// How a needle lies on the bench: the tip is near `tip`, and the eye end is a bit higher,
/// because the thread is below it.
fn laid(tip: Vec2, way: Vec2) -> Transform {
    let flat = Vec3::new(way.x, 0.0, way.y).normalize();
    let along = (flat + Vec3::Y * 0.0125).normalize();
    let side = along.cross(Vec3::Y).normalize();
    let up = side.cross(along);
    Transform::from_translation(Vec3::new(tip.x, 0.037, tip.y))
        .with_rotation(Quat::from_mat3(&Mat3::from_cols(side, along, up)))
}

/// Thread through the eye. Gives the long part from the eye outward, and the short locked end.
fn through_eye(needle: Transform) -> (Vec<Vec3>, Vec<Vec3>) {
    let at = |y: f32, up: f32| needle.transform_point(Vec3::new(0.0, y, up));
    let half = |sign: f32| {
        [
            (0.0, 0.0),
            (0.006, 0.018),
            (0.028, 0.040),
            (0.07, 0.053),
            (0.13, 0.054),
            (0.2, 0.049),
            (0.3, 0.040),
        ]
        .map(|(y, up)| at(EYE + y, up * sign))
        .to_vec()
    };
    (half(1.0), half(-1.0)[1..].to_vec())
}

/// Two needles on one waxed thread, next to a wooden spool.
pub fn harness_needles() -> ToolModel {
    let first = laid(Vec2::new(-6.9, 1.75), Vec2::new(1.0, 0.10));
    let second = laid(Vec2::new(-6.35, 3.45), Vec2::new(1.0, -0.07));
    let leave = |t: Transform| {
        let p = t.transform_point(Vec3::Y * 5.62);
        let d = t.rotation * Vec3::Y;
        (Vec2::new(p.x, p.z), Vec2::new(d.x, d.z))
    };
    let (a, da) = leave(first);
    let (b, db) = leave(second);
    let loops = [
        a,
        a + da * 1.1,
        a + da * 2.3 + Vec2::new(0.0, 0.02),
        Vec2::new(2.6, 1.95),
        Vec2::new(4.35, 0.9),
        Vec2::new(4.75, -1.0),
        Vec2::new(3.5, -2.55),
        Vec2::new(1.6, -2.45),
        Vec2::new(0.75, -0.95),
        Vec2::new(1.75, 0.45),
        Vec2::new(3.6, 0.65),
        Vec2::new(5.6, 0.15),
        Vec2::new(6.75, 1.25),
        Vec2::new(6.2, 2.85),
        Vec2::new(4.4, 3.35),
        Vec2::new(2.7, 2.95),
        b + db * 2.3 + Vec2::new(0.0, -0.02),
        b + db * 1.1,
        b,
    ]
    .map(|p| p.extend(0.0));
    let flat: Vec<Vec2> = smooth_path(&loops, 24).iter().map(|p| p.truncate()).collect();
    let mut middle = on_bench(&flat);

    // Near each eye, the end of the thread goes through the long part and around it.
    const LOCK: f32 = 2.1;
    let step = middle[0].distance(middle[1]);
    let count = (LOCK / step) as usize;
    let mut ends = Vec::new();
    let n = middle.len();
    for (needle, back) in [(first, false), (second, true)] {
        let index = |i: usize| if back { n - 1 - i } else { i };
        let (long, short) = through_eye(needle);
        let mut tail = short;
        for i in 0..=count {
            let t = i as f32 / count as f32;
            let here = middle[index(i)];
            let d = (middle[index(i + 1)] - middle[index(i.saturating_sub(1))]).normalize();
            let side = d.cross(Vec3::Y).normalize();
            let a = PI / 2.0 + TAU * t * LOCK / 0.95;
            let apart = 0.030 * (1.0 - soft_step(0.86, 1.0, t));
            let shift = (Vec3::Y * a.sin() + side * a.cos()) * apart;
            let high = THREAD + 0.026 * (1.0 - soft_step(0.82, 1.0, t));
            let centre = Vec3::new(here.x, high, here.z);
            middle[index(i)] = centre + shift;
            tail.push(centre - shift);
        }
        ends.push((long, tail));
    }
    // One thread: end, eye, long part, eye, end.
    let mut whole: Vec<Vec3> = ends[0].1.iter().rev().copied().collect();
    whole.extend(&ends[0].0);
    whole.extend(&middle);
    whole.extend(ends[1].0.iter().rev());
    whole.extend(&ends[1].1);
    let whole = soften(even_path(&whole, step), 3);
    let far: Vec<f32> = [first, second]
        .iter()
        .map(|t| t.transform_point(Vec3::Y * EYE))
        .map(|eye| {
            let near = |i: &usize| whole[*i].distance_squared(eye);
            let i = (0..whole.len()).min_by(|a, b| near(a).total_cmp(&near(b))).unwrap_or(0);
            i as f32 * whole[0].distance(whole[1])
        })
        .collect();
    // The thread is thin near the needle, so it goes through the eye.
    const THIN: f32 = 0.0225;
    let mut parts = vec![0.35, -0.35];
    parts.extend(far.iter().flat_map(|d| [d - 1.0, d - 0.3, d + 0.3, d + 1.0]));
    let mut thread = twine(&whole, 0.27, &parts, |a, b| {
        let eye = (a - far[0]).abs().min((a - far[1]).abs());
        let size = THIN + (THREAD - THIN) * ((eye - 0.3) / 0.7).clamp(0.0, 1.0);
        size.min(0.006 + (THREAD - 0.006) * (a.min(b) / 0.35).min(1.0))
    });
    let mut rng = Rng::new(77);
    // A few loose fibres. Wax holds most of them.
    for _ in 0..46 {
        let i = 60 + (rng.unit() * (whole.len() - 130) as f32) as usize;
        let d = (whole[i + 1] - whole[i]).normalize();
        let out = (d.any_orthonormal_vector() * rng.signed()
            + Vec3::Y * rng.range(0.1, 1.0)
            + d.cross(Vec3::Y) * rng.signed())
        .normalize();
        let from = whole[i] + out * THREAD * 0.8;
        let long = rng.range(0.03, 0.10);
        let path =
            [from, from + (out * 0.5 + d) * long * 0.5, from + (out * 0.75 + d * 1.6) * long]
                .map(|p| p.with_y(p.y.max(0.002)));
        thread.add(Shape::hair(&path, 3, 0.0011, 0.0006, rng.unit()));
    }

    // ---- spool
    let spool_at = Vec3::new(-3.6, 0.0, -1.35);
    let flange = |y: f32, up: f32| -> Vec<Vec2> {
        let r = 1.32;
        points([
            (0.42, 0.0),
            (0.45, -0.02),
            (r - 0.14, -0.02),
            (r - 0.05, 0.01),
            (r - 0.01, 0.06),
            (r, 0.12),
            (r - 0.005, 0.22),
            (r - 0.04, 0.28),
            (r - 0.12, 0.33),
            (0.85, 0.46),
            (0.7, 0.50),
            (0.42, 0.50),
        ])
        .iter()
        .map(|p| Vec2::new(p.x, y + p.y * up))
        .collect()
    };
    let wood = Shape::lathe(&flange(0.02, 1.0), 64)
        .and(Shape::lathe(&flange(2.46, -1.0), 64))
        .and(Shape::lathe(&points([(0.42, 0.3), (0.72, 0.3), (0.72, 2.2), (0.42, 2.2)]), 64))
        .moved(spool_at.x, 0.0, spool_at.z);
    let (low, high) = (0.46, 2.02);
    let turns = ((high - low) / (THREAD * 2.02)).floor();
    let radius = |y: f32| 1.05 + 0.03 * (PI * (y - low) / (high - low)).sin();
    let winding: Vec<Vec3> = spiral(|t| radius(low + (high - low) * t), turns, high - low, 40)
        .iter()
        .map(|p| {
            let turn = p.y / (THREAD * 2.02);
            let more = 0.007 * noise(Vec3::new(turn.floor() * 3.7, p.x * 0.8, p.z * 0.8));
            let sink = 0.05 * (soft_step(0.3, 0.0, turn) + soft_step(turns - 0.3, turns, turn));
            *p * Vec3::new(1.0 + more - sink, 1.0, 1.0 + more - sink) + Vec3::Y * (low + more)
        })
        .collect();
    let wound = Shape::hair(&winding, 5, THREAD * 1.06, THREAD * 1.06, 0.5)
        .marked(|p, mut m| {
            let r = Vec2::new(p.x, p.z).length() - radius(p.y);
            m.dirt = 0.6 * (1.0 - soft_step(-0.004, 0.022, r));
            m.id = 0.5 + 0.12 * noise(Vec3::new(p.y * 16.0, 0.0, 0.0)) + 0.1 * fbm(p * 2.0, 2);
            m
        })
        .and(Shape::lathe(
            &points([
                (0.6, low - 0.05),
                (1.04, low - 0.05),
                (1.04, high + 0.05),
                (0.6, high + 0.05),
            ]),
            64,
        ))
        .moved(spool_at.x, 0.0, spool_at.z);

    let linen = Surface::fibre(Color::srgb(0.84, 0.765, 0.62)).roughness(0.48).gloss(0.12);
    let steel = nickel().along((first.rotation * Vec3::Y).normalize());
    let eye = first.transform_point(Vec3::Y * 5.15);
    ToolModel::default()
        .part("needle", steel.seed(1.0), needle_shape(36, 0.0105).placed(first))
        .part("needle", steel.seed(2.0), needle_shape(36, 0.0105).placed(second))
        .part("thread", linen, thread)
        .part("spool", Surface::beech().around(Vec3::Y).seed(3.0), wood)
        .part("spool_thread", linen.seed(2.0), wound)
        .view("eyes", eye + Vec3::new(0.55, 0.0, 0.0), Vec3::new(0.25, 1.0, 0.7), 2.2)
        .view("loops", Vec3::new(3.4, 0.0, 0.6), Vec3::new(0.1, 0.8, 0.9), 5.0)
        .view("spool", spool_at + Vec3::Y * 1.2, Vec3::new(0.3, 0.7, 1.0), 4.2)
}
