//! Tools that measure and mark: ruler, scratch awl and wing divider.

use std::f32::consts::{PI, TAU};

use bevy::color::Color;
use bevy::math::{Mat3, Quat, Vec2, Vec3};

use crate::model::{Joint, Motion, Part, ToolModel};
use crate::outline::{Outline, arc, circle, round_each, rounded_rect, smooth};
use crate::shape::{Mark, Shape};
use crate::surface::Surface;
use crate::text;

// ---------------------------------------------------------------- small helpers

/// Flat ink marks on top of a surface: each one is (centre, half size, angle in radians).
/// The surface is the x-y plane, and the ink is at height `z`.
pub(super) fn flat_marks(marks: &[(Vec2, Vec2, f32)], z: f32) -> Shape {
    let mut points = Vec::with_capacity(marks.len() * 4);
    let mut triangles = Vec::with_capacity(marks.len() * 2);
    for &(centre, half, angle) in marks {
        let first = points.len() as u32;
        let (x, y) = (Vec2::from_angle(angle) * half.x, Vec2::from_angle(angle).perp() * half.y);
        points.extend([-x - y, x - y, x + y, -x + y].map(|p| (centre + p).extend(z)));
        triangles.extend([[first, first + 1, first + 2], [first, first + 2, first + 3]]);
    }
    Shape::from_triangles(&points, triangles)
}

/// A plate with round edges, from z = 0 to `depth`. A narrow flat band is next to each edge.
/// Without it, `finish` shows the wear of the edge on the long triangles of the flat face.
pub(super) fn plate(outline: &Outline, depth: f32, bevel: f32, band: f32) -> Shape {
    let mut levels = vec![(bevel + band, 0.0)];
    let round = |i: usize| {
        let a = PI / 2.0 * i as f32 / 4.0;
        (bevel * (1.0 - a.sin()), bevel * (1.0 - a.cos()))
    };
    levels.extend((0..=4).map(round));
    levels.extend((0..=4).rev().map(|i| (round(i).0, depth - round(i).1)));
    levels.push((bevel + band, depth));
    Shape::extrude_levels(outline, &levels)
}

/// The value at `at` in a table of (place, values). Between two rows it is a straight line.
fn row<const N: usize>(table: &[(f32, [f32; N])], at: f32) -> [f32; N] {
    let i = table.iter().position(|r| r.0 >= at).unwrap_or(table.len() - 1).max(1);
    let ((a, low), (b, high)) = (table[i - 1], table[i]);
    let t = ((at - a) / (b - a)).clamp(0.0, 1.0);
    std::array::from_fn(|k| low[k] + (high[k] - low[k]) * t)
}

/// Cuts small V grooves in a turned profile of (radius, height): each is (height, half width, depth).
pub(super) fn with_grooves(profile: &[Vec2], grooves: &[(f32, f32, f32)]) -> Vec<Vec2> {
    let radius = |y: f32| {
        let i = profile.iter().position(|p| p.y > y).unwrap_or(profile.len() - 1).max(1);
        let (a, b) = (profile[i - 1], profile[i]);
        a.x + (b.x - a.x) * ((y - a.y) / (b.y - a.y).max(1e-6)).clamp(0.0, 1.0)
    };
    let mut out: Vec<Vec2> = profile
        .iter()
        .copied()
        .filter(|p| grooves.iter().all(|g| (p.y - g.0).abs() > g.1 * 1.35))
        .collect();
    for &(y, half, depth) in grooves {
        let cut = [
            (-1.3, 0.0),
            (-1.0, 0.06),
            (-0.35, 0.85),
            (0.0, 1.0),
            (0.35, 0.85),
            (1.0, 0.06),
            (1.3, 0.0),
        ]
        .map(|(k, d)| {
            let at = y + half * k;
            Vec2::new(radius(at) - depth * d, at)
        });
        let place = out.iter().position(|p| p.y > y).unwrap_or(out.len());
        out.splice(place..place, cut);
    }
    out
}

/// A round head with a screwdriver slot. It stands on z = 0, around the z axis.
fn slotted_head(radius: f32, height: f32, slot: f32, bevel: f32) -> Shape {
    let floor = height * 0.45;
    let base = [
        (0.0, -0.02),
        (radius, -0.02),
        (radius, floor * 0.96),
        (radius - 0.004, floor),
        (0.0, floor),
    ]
    .map(Vec2::from);
    let edge = ((slot / 2.0) / radius).asin();
    let half = Outline::new(arc(Vec2::ZERO, radius, edge, PI - edge, 40));
    let top = Shape::extrude(&half, height - floor + 0.01, bevel);
    Shape::lathe(&base, 80)
        .turned_x(90.0)
        .and(top.clone().moved(0.0, 0.0, floor - 0.01))
        .and(top.turned_z(180.0).moved(0.0, 0.0, floor - 0.01))
}

/// A low round rivet head on z = 0.
fn rivet_head(radius: f32, height: f32) -> Shape {
    let mut p = vec![Vec2::new(0.0, -0.02), Vec2::new(radius, -0.02)];
    p.extend((0..=8).map(|i| {
        let a = PI / 2.0 * i as f32 / 8.0;
        let x = radius * a.cos();
        Vec2::new(if i == 8 { 0.0 } else { x }, 0.012 + height * a.sin())
    }));
    Shape::lathe(&p, 48).turned_x(90.0)
}

// ---------------------------------------------------------------- steel ruler

/// A ruler of 30 cm with a scale on both long edges and cork below.
pub fn steel_ruler() -> ToolModel {
    const LENGTH: f32 = 31.4;
    const WIDTH: f32 = 3.0;
    const CORK: f32 = 0.09;
    const THICK: f32 = 0.1;
    let zero = -LENGTH / 2.0;
    let (x, y) = (LENGTH / 2.0, WIDTH / 2.0);
    let plate = Outline::new(round_each(
        &[
            (Vec2::new(x, y), 0.45),
            (Vec2::new(-x, y), 0.05),
            (Vec2::new(-x, -y), 0.05),
            (Vec2::new(x, -y), 0.45),
        ],
        10,
    ))
    .with_hole(circle(Vec2::new(x - 0.62, 0.0), 0.27, 56));

    let mut marks = Vec::new();
    let mut numbers = Shape::default();
    for side in [1.0, -1.0] {
        for mm in 1..=300 {
            let (long, thin) = match mm {
                _ if mm % 10 == 0 => (0.62, 0.010),
                _ if mm % 5 == 0 => (0.46, 0.0085),
                _ => (0.32, 0.0075),
            };
            let at = Vec2::new(zero + mm as f32 * 0.1, side * (y - 0.018 - long / 2.0));
            marks.push((at, Vec2::new(thin, long / 2.0), 0.0));
        }
        for cm in 1..=30 {
            let label = text::raised(&cm.to_string(), 0.29, 0.034, 0.001);
            numbers.add(label.moved(zero + cm as f32, side * (y - 0.83), 0.0));
        }
    }
    let up = THICK + CORK;
    let flat = |s: Shape| s.turned_x(-90.0);
    numbers
        .add(text::raised("MM", 0.17, 0.022, 0.001).moved(zero + 0.42, y - 0.78, 0.0))
        .add(text::raised("MM", 0.17, 0.022, 0.001).moved(zero + 0.42, -y + 0.78, 0.0))
        .add(text::raised("INOX", 0.17, 0.02, 0.001).moved(zero + 28.8, 0.0, 0.0));

    let cork = Outline::new(rounded_rect(
        Vec2::new(-0.45, 0.0),
        Vec2::new(LENGTH - 1.3, WIDTH - 0.36),
        0.12,
        5,
    ));
    ToolModel::default()
        .part(
            "plate",
            Surface::steel().along(Vec3::X).roughness(0.34).relief(0.55).age(0.3).seed(1.3),
            flat(self::plate(&plate, THICK, 0.018, 0.03)).moved(0.0, CORK, 0.0),
        )
        .part(
            "marks",
            Surface::ink().age(0.1),
            flat(flat_marks(&marks, 0.0008).and(numbers)).moved(0.0, up, 0.0),
        )
        .part(
            "cork",
            Surface::leather(Color::srgb(0.70, 0.50, 0.31), Color::srgb(0.33, 0.19, 0.10))
                .roughness(0.85)
                .scale(0.32)
                .seed(4.0),
            flat(Shape::extrude(&cork, CORK + 0.004, 0.01)),
        )
        .view("scale", Vec3::new(zero + 2.0, up, 0.6), Vec3::new(-0.1, 1.0, 0.45), 4.6)
        .view("hole", Vec3::new(x - 1.6, up, 0.2), Vec3::new(0.45, 0.8, 0.8), 4.4)
        .view("corner", Vec3::new(zero + 0.4, up * 0.6, y - 0.2), Vec3::new(-0.7, 0.14, 1.0), 1.8)
}

// ---------------------------------------------------------------- scratch awl

/// A thin polished needle in a turned hardwood handle.
pub fn scratch_awl() -> ToolModel {
    const TOP: f32 = 13.0;
    // The needle: a very small round tip, then a long taper that gets slower.
    let mut needle = vec![Vec2::ZERO, Vec2::new(0.004, 0.0015), Vec2::new(0.0075, 0.006)];
    needle.extend((1..=44).map(|i| {
        let t = i as f32 / 44.0;
        Vec2::new(0.0075 + 0.158 * (1.0 - (1.0 - t * t).powf(1.55)), 0.006 + 3.45 * t * t)
    }));
    needle.extend([(0.166, 3.7), (0.166, 4.2), (0.0, 4.2)].map(Vec2::from));

    // The ferrule: a brass tube with a rolled front edge, two cut lines and three punch marks.
    let mut tube = vec![Vec2::new(0.0, 3.66), Vec2::new(0.178, 3.66), Vec2::new(0.184, 3.615)];
    tube.extend(arc(Vec2::new(0.335, 3.665), 0.075, PI * 1.5, TAU, 8));
    tube.extend([(0.411, 3.72), (0.414, 3.76)].map(Vec2::from));
    tube.extend((1..=56).map(|i| {
        let t = i as f32 / 56.0;
        Vec2::new(0.414 + 0.055 * t, 3.76 + 1.12 * t)
    }));
    tube.extend(arc(Vec2::new(0.452, 4.9), 0.018, 0.0, PI / 2.0, 4));
    tube.push(Vec2::new(0.0, 4.918));
    let tube = with_grooves(&tube, &[(3.88, 0.022, 0.014), (3.95, 0.022, 0.014)]);
    let dents = |angle: f32, y: f32| {
        let dent = |k: i32| {
            let a = (angle - 0.6 - TAU * k as f32 / 3.0 + PI).rem_euclid(TAU) - PI;
            let d = Vec2::new(a * 0.45, y - 4.55).length() / 0.085;
            -0.030 * (1.0 - d * d).max(0.0).powi(2) + 0.003 * (-(d - 1.15).powi(2) * 9.0).exp()
        };
        dent(0) + dent(1) + dent(2)
    };

    // The handle: small bead, thin neck, large bulb.
    let form = [
        (0.500, 5.02),
        (0.560, 5.16),
        (0.560, 5.30),
        (0.500, 5.44),
        (0.492, 5.75),
        (0.520, 6.30),
        (0.640, 7.20),
        (0.850, 8.20),
        (1.120, 9.25),
        (1.350, 10.20),
        (1.425, 10.90),
        (1.370, 11.60),
        (1.180, 12.25),
        (0.860, 12.70),
        (0.480, 12.93),
        (0.240, 12.985),
    ]
    .map(Vec2::from);
    let mut handle = vec![Vec2::new(0.0, 4.90), Vec2::new(0.475, 4.90)];
    handle.extend(arc(Vec2::new(0.475, 4.93), 0.03, -PI / 2.0, 0.0, 4));
    handle.push(Vec2::new(0.503, 4.985));
    handle.extend(smooth(&form, 8, false));
    // The place where the lathe held the wood: a small ring and a shallow centre.
    handle.extend(
        [(0.215, 12.984), (0.200, 12.972), (0.185, 12.974), (0.09, 12.978), (0.0, 12.966)]
            .map(Vec2::from),
    );
    let lines = [
        (5.44, 0.030, 0.030),
        (8.72, 0.024, 0.024),
        (8.84, 0.034, 0.036),
        (8.96, 0.024, 0.024),
        (11.98, 0.022, 0.020),
    ];
    let handle = with_grooves(&handle, &lines);
    // Two contact points hold the awl: the tip and the bulb.
    let tilt = handle.iter().chain(&tube).map(|p| p.x.atan2(p.y)).fold(0.0, f32::max);
    // The burnt line is only in the groove.
    let burnt = move |p: Vec3, m: Mark| {
        let deep = lines
            .iter()
            .map(|l| 1.0 - ((p.y - l.0).abs() / l.1 - 0.25).clamp(0.0, 0.75) / 0.75)
            .fold(0.0, f32::max);
        Mark { dirt: m.dirt.max(deep), ..m }
    };
    // Handmade: the bulb is not perfectly round.
    let soft = |p: Vec3| {
        let k = ((p.y - 5.6) / 3.0).clamp(0.0, 1.0) * ((TOP - p.y) / 1.0).clamp(0.0, 1.0);
        let more = 1.0 + 0.006 * k * crate::noise::noise(p * 0.8 + 3.0);
        Vec3::new(p.x * more, p.y, p.z * more)
    };
    let wood = Surface::rosewood().along(Vec3::Y).seed(2.7).age(0.4).gloss(0.6).roughness(0.4);
    ToolModel::default()
        .part(
            "needle",
            Surface::polished_steel().around(Vec3::Y).age(0.12).seed(0.4),
            Shape::lathe(&needle, 48),
        )
        .part(
            "ferrule",
            Surface::brass().around(Vec3::Y).age(0.4).seed(1.1),
            Shape::lathe_with(&tube, 132, dents),
        )
        .part("handle", wood, Shape::lathe(&handle, 96).bent(soft).marked(burnt))
        .lies(Quat::from_rotation_z(tilt - PI / 2.0))
        .view("ferrule", Vec3::new(0.0, 4.4, 0.0), Vec3::new(0.6, 0.25, 1.0), 3.6)
        .view("handle", Vec3::new(0.0, 10.4, 0.0), Vec3::new(0.3, 0.55, 1.0), 5.6)
        .view("tip", Vec3::new(0.0, 0.7, 0.0), Vec3::new(0.3, 0.3, 1.0), 2.4)
}

// ---------------------------------------------------------------- wing divider

/// The hinge is this high above the points.
const HINGE: f32 = 14.1;
/// The middle of the wing is this far from the hinge.
const WING: f32 = 6.6;
/// The largest angle of one leg. The points are then 6 cm apart.
const OPEN: f32 = 12.3;

/// A diamond knurl on a turned part: how far the surface goes in.
fn knurl(angle: f32, y: f32, teeth: f32, pitch: f32, depth: f32) -> f32 {
    let wave = |t: f32| (1.0 - (t.rem_euclid(1.0) * 2.0 - 1.0).abs()).min(0.72) / 0.72;
    let (a, b) = (angle / TAU * teeth, y / pitch);
    -depth * (1.0 - wave(a + b).min(wave(a - b)))
}

/// The point at an angle from the hinge. 0 degrees is straight down, and more goes to +x.
fn below(radius: f32, degrees: f32) -> Vec2 {
    let a = degrees.to_radians();
    Vec2::new(radius * a.sin(), -radius * a.cos())
}

/// The right leg, closed, with the hinge at the origin. The left leg is the same part, turned by
/// 180 degrees. Each leg has one half of the round hinge plate.
fn leg() -> Shape {
    const PLATE: f32 = 0.78;
    const HALF: f32 = 0.30;
    let foot = [Vec2::new(0.70, -1.90), Vec2::new(0.62, -2.02), Vec2::new(0.004, -2.02)];
    let start = (0.70 / PLATE).acos();
    let mut back = arc(Vec2::ZERO, PLATE, -start, PI * 1.5, 72);
    back.extend(foot.iter().rev());
    // The arc ends with a small flat, so no thin horn is there.
    // Its steps are longer than the bevel, so the bevel does not cross itself.
    let end = (0.60 / (PLATE + 0.022)).acos();
    let mut front = arc(Vec2::new(0.004, 0.0), PLATE + 0.022, -PI / 2.0, -end, 10);
    front.push(front[front.len() - 1] + Vec2::new(0.10, 0.01));
    front.extend(foot);
    let (b, gap) = (0.035, 0.007);
    let round = |i: usize| {
        let a = PI / 2.0 * i as f32 / 4.0;
        (b * (1.0 - a.sin()), b * (1.0 - a.cos()))
    };
    let mut low = vec![(b + 0.012, -HALF)];
    low.extend((0..=4).map(|i| (round(i).0, -HALF + round(i).1)));
    low.extend([(0.0, -gap - 0.006), (0.006, -gap)]);
    let mut high = vec![(0.0, -gap - 0.006), (0.0, gap)];
    high.extend((0..=4).rev().map(|i| (round(i).0, HALF - round(i).1)));
    high.push((b + 0.012, HALF));

    // (height, [width, half thickness, corner radius]). The inner side is always near x = 0.
    let table = [
        (2.10, [0.262, 0.131, 0.131]),
        (2.16, [0.268, 0.134, 0.134]),
        (2.30, [0.350, 0.180, 0.080]),
        (3.40, [0.415, 0.205, 0.075]),
        (6.50, [0.540, 0.240, 0.075]),
        (12.2, [0.620, 0.262, 0.075]),
    ];
    let mut heights = vec![0.0, 0.015, 0.03];
    heights.extend((1..=30).map(|i| 0.05 + 2.05 * i as f32 / 30.0));
    heights.extend([2.13, 2.16, 2.18, 2.29, 2.31]);
    heights.extend((1..=24).map(|i| 2.31 + 9.8 * i as f32 / 24.0));
    let rings: Vec<Vec<Vec3>> = heights
        .iter()
        .map(|&h| {
            let [mut w, mut half, mut radius] = row(&table, h);
            if h < 2.1 {
                // The hard round point: a slim cone that bends softly into the shank.
                half = 0.006 + 0.125 * (1.0 - (1.0 - h / 2.1).powf(1.5));
                (w, radius) = (2.0 * half, half);
            }
            let size = Vec2::new(w, half * 2.0);
            rounded_rect(Vec2::new(0.004 + w / 2.0, 0.0), size, radius, 8)
                .iter()
                .map(|p| Vec3::new(p.x, h - HINGE, p.y))
                .collect()
        })
        .collect();

    // The guide block with a slot. The wing goes through it.
    let middle = Vec2::new(0.0, below(WING, 3.4).y);
    let round_block = rounded_rect(middle, Vec2::new(0.74, 1.30), 0.10, 6);
    let guide =
        Outline::new(round_block).with_hole(rounded_rect(middle, Vec2::new(0.145, 0.80), 0.02, 3));
    Shape::extrude_levels(&Outline::new(back), &low)
        .and(Shape::extrude_levels(&Outline::new(front), &high))
        .and(Shape::loft(&rings))
        .and(plate(&guide, 0.736, 0.04, 0.012).turned_y(90.0).moved(0.004, 0.0, 0.0))
}

/// The curved plate with its slot, and the ink scale on it. It is fixed to the left leg.
fn wing() -> (Shape, Shape) {
    let (low, high) = (WING - 0.35, WING + 0.35);
    let (from, to) = (-8.4f32, 36.5f32);
    let sweep = |r: f32, a: f32, b: f32, n: usize| {
        (0..=n).map(move |i| below(r, a + (b - a) * i as f32 / n as f32))
    };
    // The corners stand alone, so there is space for their large radius.
    let mut outer = Vec::new();
    for (r, a, b) in [(high, from, to), (low, to, from)] {
        let inner = 3.6 * (b - a).signum();
        outer.push((below(r, a), 0.22));
        outer.extend(sweep(r, a + inner, b - inner, 72).map(|p| (p, 0.0)));
        outer.push((below(r, b), 0.22));
    }
    let turn = 2.0 * OPEN;
    let (a, b) = (3.4 - 0.6, 3.4 + turn + 0.6);
    let mut hole: Vec<Vec2> = sweep(WING + 0.095, a, b, 48).collect();
    let end = |at: f32, first: f32| {
        let centre = below(WING, at);
        (1..12).map(move |i| {
            let k = first + PI * i as f32 / 12.0;
            centre + Vec2::from_angle(at.to_radians() + k) * 0.095
        })
    };
    hole.extend(end(b, -PI / 2.0));
    hole.extend(sweep(WING - 0.095, b, a, 48));
    hole.extend(end(a, PI / 2.0));
    let plate = Outline::new(round_each(&outer, 8)).with_hole(hole);
    let plate = self::plate(&plate, 0.12, 0.016, 0.02).moved(0.0, 0.0, -0.06);

    // The outer side of the right guide block points at the distance between the points, in cm.
    let mut marks = Vec::new();
    let mut numbers = Shape::default();
    for half_cm in 1..=12 {
        let d = half_cm as f32 / 2.0;
        let angle =
            (0.74f32 / WING).asin().to_degrees() + 2.0 * (d / (2.0 * HINGE)).asin().to_degrees();
        let long = if half_cm % 2 == 0 { 0.12 } else { 0.07 };
        let turn = angle.to_radians();
        marks.push((below(high - 0.02 - long / 2.0, angle), Vec2::new(0.007, long / 2.0), turn));
        if half_cm % 2 == 0 {
            let label = text::raised(&(half_cm / 2).to_string(), 0.145, 0.019, 0.001);
            let at = below(low + 0.125, angle);
            numbers.add(label.turned_z(angle).moved(at.x, at.y, 0.0));
        }
    }
    (plate, flat_marks(&marks, 0.0008).and(numbers).moved(0.0, 0.0, 0.06))
}

/// The knurled brass screw that holds the wing, around the z axis. The guide block is at z = 0.
fn lock_screw() -> Shape {
    let (low, high) = (0.12, 0.60);
    let mut p = vec![Vec2::new(0.0, -0.03), Vec2::new(0.16, -0.03), Vec2::new(0.16, 0.09)];
    p.extend(arc(Vec2::new(0.19, 0.09), 0.03, PI, PI / 2.0, 4));
    p.extend(
        [
            (0.375, low),
            (0.388, low + 0.004),
            (0.418, low + 0.035),
            (0.418, high - 0.035),
            (0.388, high - 0.004),
            (0.378, high),
            (0.31, high),
            (0.300, high - 0.004),
            (0.285, high - 0.03),
            (0.275, high - 0.034),
            (0.10, high - 0.034),
            (0.088, high - 0.03),
            (0.075, high - 0.012),
            (0.06, high - 0.006),
            (0.0, high - 0.004),
        ]
        .map(Vec2::from),
    );
    // The knurl is a band around the head. Its ends go in at 45 degrees.
    let (from, rows) = (low + 0.03, 32);
    let long = high - low - 0.06;
    let mut band = vec![Vec2::new(0.40, from)];
    band.extend((0..=rows).map(|i| {
        let t = i as f32 / rows as f32;
        let edge = (t.min(1.0 - t) * long / 0.03).min(1.0);
        Vec2::new(0.415 + 0.027 * edge, from + long * t)
    }));
    band.push(Vec2::new(0.40, from + long));
    let teeth = 28.0;
    let cut = |a: f32, y: f32| {
        let end = ((y - from).min(from + long - y) / 0.03).clamp(0.0, 1.0);
        knurl(a, y - low, teeth, 0.0933, 0.022) * end
    };
    Shape::lathe(&p, 96).and(Shape::lathe_with(&band, 224, cut)).turned_x(90.0)
}

/// Two steel legs on a hinge, with a curved wing and a lock screw.
pub fn wing_divider() -> ToolModel {
    let up = |s: Shape| s.moved(0.0, HINGE, 0.0);
    let steel = Surface::steel().along(Vec3::Y).roughness(0.27).relief(0.75).age(0.4);
    let brass = Surface::brass().around(Vec3::Z).age(0.4);
    let (plate, scale) = wing();

    // The middle of the slot in the guide block.
    let hold = below(WING, 3.4);
    let rivets =
        Shape::join([0.2, 0.55].map(|x| {
            let head = rivet_head(0.12, 0.05).moved(-x, below(WING, -3.4).y, 0.37);
            head.clone().and(head.placed(bevy::transform::components::Transform::from_scale(
                Vec3::new(1.0, 1.0, -1.0),
            )))
        }));
    let screw_end =
        Shape::screw(0.15, 0.018, 0.05, 0.12, 48).turned_x(-90.0).moved(hold.x, hold.y, -0.31);

    let rim = [(0.0, 0.0), (0.45, 0.0), (0.46, 0.01), (0.46, 0.036), (0.456, 0.046), (0.446, 0.05)];
    let mut rim: Vec<Vec2> = rim.map(Vec2::from).to_vec();
    rim.push(Vec2::new(0.0, 0.05));
    let washer = Shape::lathe(&rim, 88).turned_x(90.0);
    let pin = slotted_head(0.33, 0.13, 0.075, 0.018).moved(0.0, 0.0, 0.345).turned_z(28.0);
    let back = rivet_head(0.30, 0.055).turned_y(180.0).moved(0.0, 0.0, -0.345);

    let part = |name, surface, shape| Part { name, surface, shape };
    let joint = |name, axis, parts| Joint {
        name,
        origin: Vec3::new(0.0, HINGE, 0.0),
        axis,
        motion: Motion::Turn,
        range: ((0.1 / HINGE).asin().to_degrees(), OPEN),
        start: (0.2 / HINGE).asin().to_degrees(),
        parts,
    };
    ToolModel::default()
        .joint(joint(
            "left_leg",
            Vec3::NEG_Z,
            vec![
                part("left_leg", steel.seed(1.7), up(leg().turned_y(180.0))),
                part(
                    "wing",
                    Surface::steel()
                        .around(Vec3::Z)
                        .roughness(0.24)
                        .relief(0.6)
                        .age(0.35)
                        .seed(5.2),
                    up(plate),
                ),
                part("scale", Surface::ink(), up(scale)),
                part("rivets", brass.seed(3.0), up(rivets)),
            ],
        ))
        .joint(joint(
            "right_leg",
            Vec3::Z,
            vec![
                part("right_leg", steel.seed(6.4), up(leg())),
                part(
                    "hinge_pin",
                    Surface::steel().around(Vec3::Z).roughness(0.2).seed(2.2),
                    up(pin.and(back)),
                ),
                part(
                    "washers",
                    brass.seed(8.0),
                    up(washer.clone().moved(0.0, 0.0, 0.299).and(washer.moved(0.0, 0.0, -0.349))),
                ),
                part(
                    "lock_screw",
                    brass.seed(4.1).relief(0.3).centred(Vec3::new(hold.x, HINGE + hold.y, 0.0)),
                    up(lock_screw().moved(hold.x, hold.y, 0.37).and(screw_end)),
                ),
            ],
        ))
        // It lies on its back, with the points to +x.
        .lies(Quat::from_mat3(&Mat3::from_cols(Vec3::NEG_Z, Vec3::NEG_X, Vec3::Y)))
        .view("hinge", Vec3::new(0.0, HINGE - 0.5, 0.2), Vec3::new(0.45, 0.35, 1.0), 4.0)
        .view("wing", Vec3::new(1.0, HINGE - WING, 0.3), Vec3::new(0.45, 0.3, 1.0), 6.0)
        .view("screw", Vec3::new(0.6, HINGE - WING, 0.6), Vec3::new(1.0, 0.5, 0.7), 2.8)
        .view("points", Vec3::new(0.0, 1.2, 0.0), Vec3::new(0.35, 0.3, 1.0), 3.6)
}
