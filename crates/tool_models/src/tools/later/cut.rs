//! Large cutting tools: round knife, rotary cutter, strap cutter and shears.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::color::Color;
use bevy::math::{Quat, Vec2, Vec3};

use crate::model::{Joint, Motion, Part, ToolModel};
use crate::noise::noise;
use crate::outline::{Outline, circle, round_each, rounded_rect, smooth};
use crate::shape::{Mark, Shape, smooth_path};
use crate::surface::Surface;
use crate::text;
use crate::tools::cutting::{no_wear, part, slotted_head, soft_step};
use crate::tools::edge::{curve, mix, turned_corners};
use crate::tools::later::kit::{ferrule, settled, turned_handle};
use crate::tools::marking::{flat_marks, plate};
use crate::tools::striking::{etch, lying};

// ---------------------------------------------------------------- shared helpers

/// A closed ring around the Y axis at the height `y`. A `power` of 2.0 gives an ellipse, and a
/// larger one gives a box with round corners.
pub(super) fn flat_ring(half: Vec2, power: f32, y: f32, count: usize) -> Vec<Vec3> {
    (0..count)
        .map(|i| {
            let d = Vec2::from_angle(TAU * i as f32 / count as f32);
            let p = d.abs().powf(2.0 / power) * d.signum() * half;
            Vec3::new(p.x, y, p.y)
        })
        .collect()
}

/// A forged bar in the x-z plane. Each row is (place, half width, half height).
fn forged(rows: &[(Vec3, f32, f32)], closed: bool, sides: usize) -> Shape {
    let n = rows.len();
    let rings: Vec<Vec<Vec3>> = (0..n)
        .map(|i| {
            let (before, after) = if closed {
                (rows[(i + n - 1) % n].0, rows[(i + 1) % n].0)
            } else {
                (rows[i.saturating_sub(1)].0, rows[(i + 1).min(n - 1)].0)
            };
            let side = (after - before).with_y(0.0).normalize().cross(Vec3::Y);
            let (at, wide, high) = rows[i];
            flat_ring(Vec2::new(wide, high), 2.3, 0.0, sides)
                .iter()
                .map(|p| at + side * p.x + Vec3::Y * p.z)
                .collect()
        })
        .collect();
    if closed { Shape::closed_loft(&rings) } else { Shape::loft(&rings) }
}

// ---------------------------------------------------------------- round knife

/// The radius of the round edge.
const MOON: f32 = 6.7;
/// The edge goes to this angle on each side.
const MOON_END: f32 = 1.47;

/// One column of the blade: the point on the edge, the way to the middle of the circle, and the
/// point on the upper side. `s` goes from -1 at the left tip to 1 at the right tip.
fn moon_column(s: f32) -> (Vec2, Vec2, Vec2) {
    let inward = -Vec2::new((s * MOON_END).sin(), -(s * MOON_END).cos());
    let edge = Vec2::new(0.0, MOON) - inward * MOON;
    let x = [(0.0, 0.0), (0.15, 1.0), (0.35, 2.3), (0.6, 4.1), (0.8, 5.5), (1.0, 6.66)];
    let y = [(0.0, 5.3), (0.15, 5.18), (0.35, 4.88), (0.6, 4.74), (0.8, 5.15), (1.0, 6.02)];
    (edge, inward, Vec2::new(curve(&x, s.abs()) * s.signum(), curve(&y, s.abs())))
}

/// The two parts of the blade: the ground bevel and the flat body.
fn moon_blade() -> (Shape, Shape) {
    const COLUMNS: usize = 80;
    let (mut bevel, mut body) = (Vec::new(), Vec::new());
    for i in 0..=COLUMNS {
        let s = 2.0 * i as f32 / COLUMNS as f32 - 1.0;
        let (edge, inward, top) = moon_column(s);
        // The bevel gets narrow and the steel gets thin near the tips.
        let long = edge.distance(top);
        let k = (long / 1.5).clamp(0.02, 1.0);
        let both = |side: Vec<(Vec2, f32)>| -> Vec<Vec3> {
            let front = side.iter().map(|(p, h)| p.extend(*h));
            front.chain(side.iter().rev().map(|(p, h)| p.extend(-h))).collect()
        };
        let ground = [(0.0, 0.0012), (0.05, 0.010), (0.34, 0.042), (0.68, 0.075)];
        bevel.push(both(ground.map(|(d, h)| (edge + inward * d * k, h * k)).to_vec()));
        let start = edge + inward * 0.68 * k;
        let rows = [(0.0, 0.0762), (0.05, 0.079), (0.5, 0.095), (0.96, 0.095), (0.99, 0.080)];
        let mut side: Vec<_> = rows.map(|(t, h)| (start.lerp(top, t), h * k)).to_vec();
        side.push((top, 0.04 * k));
        body.push(both(side));
    }
    (Shape::loft(&bevel), Shape::loft(&body))
}

/// Round knife: a half-moon blade with a straight wooden handle.
/// The origin is the lowest point of the round edge.
pub fn round_knife() -> ToolModel {
    let (bevel, body) = moon_blade();
    // The flat blade goes over into a round neck.
    let neck: Vec<_> = (0..=22)
        .map(|i| {
            let t = i as f32 / 22.0;
            let k = soft_step(0.0, 0.95, t);
            let half = Vec2::new(mix(1.35, 0.43, k.powf(0.7)), mix(0.09, 0.43, k * k));
            flat_ring(half, mix(3.4, 2.0, k), 4.75 + 2.2 * t, 48)
        })
        .collect();
    let form = [
        (0.60, 7.90),
        (0.74, 8.02),
        (0.76, 8.25),
        (0.69, 8.55),
        (0.72, 9.10),
        (0.92, 10.10),
        (1.24, 11.40),
        (1.46, 12.70),
        (1.44, 13.70),
        (1.20, 14.45),
        (0.72, 14.90),
        (0.25, 15.0),
    ];
    let grooves = [(8.62, 0.03, 0.03), (13.05, 0.024, 0.022), (13.19, 0.024, 0.022)];
    let steel = Surface::steel().roughness(0.22).relief(0.7).age(0.4);
    let mark = text::raised("14", 0.42, 0.05, 0.0012).moved(0.0, 3.55, 0.0953);
    let model = ToolModel::default()
        .part("blade", steel.along(Vec3::X).seed(0.2), body)
        .part("edge", Surface::polished_steel().along(Vec3::Y).age(0.15).seed(0.6), no_wear(bevel))
        .part("neck", steel.along(Vec3::Y).seed(0.9), Shape::loft(&neck))
        .part("mark", etch().seed(0.1), mark)
        .part(
            "ferrule",
            Surface::brass().around(Vec3::Y).age(0.4).seed(0.5),
            ferrule((0.53, 6.75), (0.66, 7.95), 72),
        )
        .part(
            "handle",
            Surface::rosewood().along(Vec3::Y).age(0.4).gloss(0.55).roughness(0.4).seed(4.2),
            turned_handle(&form, &grooves, 72, 1.0),
        )
        .view("blade", Vec3::new(0.0, 3.3, 0.0), Vec3::new(0.35, 0.25, 1.0), 15.0)
        .view("edge", Vec3::new(4.6, 2.2, 0.0), Vec3::new(0.5, -0.15, 1.0), 5.0)
        .view("ferrule", Vec3::new(0.0, 7.2, 0.0), Vec3::new(0.6, 0.3, 1.0), 4.6)
        .view("handle", Vec3::new(0.0, 11.4, 0.0), Vec3::new(0.3, 0.5, 1.0), 8.0);
    settled(model, lying(0.0))
}

// ---------------------------------------------------------------- rotary cutter

/// The radius of the round blade.
const WHEEL: f32 = 2.25;

/// The body of the rotary cutter between two places of its middle line, from 0.0 to 1.0.
/// `more` makes it thicker.
fn cutter_body(from: f32, to: f32, rings: usize, more: impl Fn(f32) -> f32) -> Shape {
    let line = smooth_path(
        &[
            Vec3::new(1.05, 1.35, 0.42),
            Vec3::new(-0.45, 2.7, 0.42),
            Vec3::new(-2.6, 4.8, 0.30),
            Vec3::new(-5.6, 7.35, 0.0),
            Vec3::new(-9.0, 9.35, 0.0),
            Vec3::new(-12.6, 10.55, 0.0),
            Vec3::new(-14.9, 10.6, 0.0),
        ],
        16,
    );
    let last = line.len() as f32 - 1.0;
    let at = |t: f32| {
        let f = (t * last).clamp(0.0, last);
        let i = (f as usize).min(line.len() - 2);
        line[i].lerp(line[i + 1], f - i as f32)
    };
    let half = |t: f32| {
        let deep = curve(
            &[(0.0, 1.05), (0.14, 1.42), (0.3, 1.25), (0.5, 1.45), (0.75, 1.62), (1.0, 1.35)],
            t,
        );
        let wide = curve(&[(0.0, 0.27), (0.2, 0.32), (0.42, 0.80), (0.7, 1.02), (1.0, 0.85)], t);
        // Both ends are round.
        let end = |d: f32| (1.0 - (1.0 - (d / 0.07).min(1.0)).powi(2)).max(0.0).sqrt();
        let round = end(t).min(end(1.0 - t)).max(0.03);
        (wide * (0.4 + 0.6 * round) * round.min(0.3) / 0.3, deep * round)
    };
    let rings: Vec<Vec<Vec3>> = (0..=rings)
        .map(|i| {
            let k = i as f32 / rings as f32;
            // The rings are close together at both ends.
            let k = mix(k, 0.5 - 0.5 * (PI * k).cos(), 0.7);
            let t = mix(from, to, k);
            let way = (at(t + 0.01) - at(t - 0.01)).normalize();
            let up = Vec3::Z.cross(way).normalize();
            let (wide, deep) = half(t);
            let add = more(k);
            flat_ring(Vec2::new(wide + add, deep + add), 2.7, 0.0, 44)
                .iter()
                .map(|p| at(t) + Vec3::Z * p.x + up * p.z)
                .collect()
        })
        .collect();
    Shape::loft(&rings)
}

/// Rotary cutter with a round blade of 45 mm. It rolls to +X.
/// The origin is the point where the blade touches the leather.
pub fn rotary_cutter() -> ToolModel {
    let hub = Vec3::new(0.0, WHEEL, 0.0);
    // A round part around the axle. Its profile goes to -Z.
    let axle = |s: Shape| s.turned_x(-90.0).moved(hub.x, hub.y, hub.z);
    let blade = turned_corners(
        &[
            (0.0, -0.02, 0.0),
            (WHEEL - 0.16, -0.02, 0.0),
            (WHEEL, -0.001, 0.0),
            (WHEEL, 0.001, 0.0),
            (WHEEL - 0.16, 0.02, 0.0),
            (0.0, 0.02, 0.0),
        ],
        120,
    );

    // The guard: a disc with a long hole for the nut and a place for the thumb.
    let way = Vec2::new(-0.70, 0.714);
    let slot = crate::outline::slot(Vec2::ZERO, -way * 0.6, 0.42, 14);
    let mut outer = circle(Vec2::ZERO, 2.02, 72);
    // The thumb pulls at the upper side.
    for p in &mut outer {
        let k = (p.normalize().dot(way) - 0.80).max(0.0) / 0.20;
        *p += way * 0.75 * k.min(1.0).powf(0.7);
    }
    let guard = plate(&Outline::new(outer).with_hole(slot), 0.16, 0.05, 0.04)
        .and(Shape::join((0..4).map(|i| {
            let at = way * (1.95 + 0.17 * i as f32);
            Shape::block(Vec3::new(0.07, 0.95 - 0.12 * i as f32, 0.12), 0.03)
                .turned(Quat::from_rotation_z(way.to_angle()))
                .moved(at.x, at.y, 0.01)
        })))
        .moved(way.x * 0.36, WHEEL + way.y * 0.36, -0.23);

    let nut = Shape::lathe_with(
        &round_each(
            &[(0.0, 0.0), (0.88, 0.0), (0.88, 0.34), (0.70, 0.46), (0.0, 0.46)]
                .map(|p| (Vec2::from(p), if p.0 == 0.0 { 0.0 } else { 0.05 })),
            4,
        ),
        120,
        |a, y| {
            if y > 0.03 && y < 0.37 { -0.045 * (0.5 + 0.5 * (a * 20.0).cos()).powi(3) } else { 0.0 }
        },
    );
    let bolt = slotted_head(0.30, 0.10, 0.075, 0.03);

    let turning = Joint {
        name: "blade",
        origin: hub,
        axis: -Vec3::Z,
        motion: Motion::Turn,
        range: (0.0, 360.0),
        start: 0.0,
        parts: vec![part(
            "blade",
            Surface::polished_steel().around(Vec3::Z).age(0.15).seed(0.2),
            no_wear(axle(blade)),
        )],
    };
    let sliding = Joint {
        name: "guard",
        origin: hub,
        axis: -way.extend(0.0),
        motion: Motion::Slide,
        range: (0.0, 0.62),
        start: 0.0,
        parts: vec![part(
            "guard",
            Surface::plastic(Color::srgb(0.07, 0.07, 0.075)).roughness(0.45).seed(0.7),
            guard,
        )],
    };
    let ribs = |k: f32| {
        let end = soft_step(0.0, 0.05, k) * soft_step(1.0, 0.95, k);
        -0.05 + end * (0.09 + 0.035 * (k * TAU * 11.0).cos())
    };
    let model = ToolModel::default()
        .part(
            "body",
            Surface::plastic(Color::srgb(0.80, 0.58, 0.16))
                .colors(Color::srgb(0.80, 0.56, 0.14), Color::srgb(0.60, 0.44, 0.20))
                .age(0.45)
                .seed(0.4),
            cutter_body(0.0, 1.0, 72, |_| 0.0),
        )
        .part(
            "grip",
            Surface::rubber(Color::srgb(0.075, 0.075, 0.08)).age(0.4).seed(0.8),
            cutter_body(0.42, 0.86, 90, ribs),
        )
        .part(
            "nut",
            Surface::plastic(Color::srgb(0.08, 0.08, 0.085)).age(0.4).seed(0.5),
            axle(nut).moved(0.0, 0.0, -0.24),
        )
        .part("bolt", Surface::steel().age(0.4).seed(0.6), axle(bolt).moved(0.0, 0.0, -0.69))
        .joint(turning)
        .joint(sliding)
        .view("blade", Vec3::new(-0.4, 2.4, 0.0), Vec3::new(0.35, 0.25, -1.0), 7.5)
        .view("back", Vec3::new(-0.8, 2.8, 0.0), Vec3::new(0.5, 0.35, 1.0), 8.0)
        .view("grip", Vec3::new(-8.0, 8.4, 0.0), Vec3::new(-0.2, 0.7, -1.0), 11.0);
    // It lies on its flat side, with the nut up.
    let turn = Quat::from_rotation_y(-0.6) * Quat::from_rotation_x(FRAC_PI_2);
    settled(model, turn)
}

// ---------------------------------------------------------------- strap cutter

/// The gap for the leather, between the two bars.
const GAP: f32 = 0.42;
/// The bars go from here to the other side of the blade.
const BAR_END: f32 = -14.6;

/// A bar of wood along Z, from `BAR_END` to `end`. `low` and `high` are heights.
fn bar(low: f32, high: f32, half: f32, end: f32) -> Shape {
    Shape::block(Vec3::new(2.0 * half, high - low, end - BAR_END), 0.045).moved(
        0.0,
        (low + high) / 2.0,
        (BAR_END + end) / 2.0,
    )
}

/// Wooden strap cutter. The player pulls it to +X. The fence follows the edge of the leather.
/// The origin is on the blade, in the middle of the gap for the leather.
pub fn strap_cutter() -> ToolModel {
    let (over, under) = (GAP / 2.0, -GAP / 2.0);
    let top = over + 1.05;
    let upper = bar(over, top, 0.72, 1.15);
    let lower = bar(under - 0.46, under, 0.72, 1.15);
    // A piece of wood holds the two bars apart at the end.
    let spacer =
        Shape::block(Vec3::new(1.40, GAP + 0.02, 1.3), 0.01).moved(0.0, 0.0, BAR_END + 0.7);

    // The scale starts at the blade.
    let mut lines = Vec::new();
    for i in 1..=58 {
        let z = i as f32 * 0.2;
        let long = if i % 5 == 0 { 0.62 } else { 0.30 };
        let wide = if i % 5 == 0 { 0.014 } else { 0.009 };
        lines.push((Vec2::new(0.68 - long / 2.0, z), Vec2::new(long / 2.0, wide), 0.0));
    }
    let mut scale = flat_marks(&lines, 0.0);
    for cm in [2, 4, 6, 8, 10] {
        scale.add(
            text::raised(&cm.to_string(), 0.42, 0.05, 0.0015)
                .turned_z(90.0)
                .moved(-0.28, cm as f32, 0.0),
        );
    }
    let scale = scale.turned_x(-90.0).moved(0.0, top + 0.001, 0.0);

    // The blade goes through both bars. Its edge looks to +X, because the tool moves there.
    let blade: Vec<Vec<Vec3>> = [(-1.05, -0.20), (1.75, 0.42)]
        .iter()
        .map(|&(y, front)| {
            [
                (front, 0.0008),
                (front - 0.16, 0.02),
                (-0.62, 0.02),
                (-0.62, -0.02),
                (front - 0.16, -0.02),
                (front, -0.0008),
            ]
            .map(|(x, z)| Vec3::new(x + 0.12, y, z))
            .to_vec()
        })
        .collect();
    let slots = Shape::block(Vec3::new(1.12, 0.012, 0.085), 0.005).moved(-0.02, top, 0.0);
    // Two screws press the wood on the blade.
    let screws = Shape::join([(-0.36, 0.75), (0.40, 1.0)].map(|(x, y)| {
        slotted_head(0.19, 0.07, 0.045, 0.02).turned_y(25.0 + 60.0 * x).turned_x(90.0).moved(
            x,
            y - 0.05,
            1.145,
        )
    }));

    // The fence and the handle are one piece of beech.
    let thick = 2.5;
    let outline = Outline::new(smooth(
        &[
            (-2.6, -1.15),
            (0.0, -1.2),
            (2.4, -1.15),
            (3.4, -0.72),
            (5.0, -0.50),
            (7.5, -0.80),
            (10.2, -0.98),
            (12.2, -0.78),
            (13.0, 0.15),
            (12.3, 1.18),
            (10.2, 1.50),
            (7.5, 1.42),
            (5.0, 1.36),
            (3.5, 1.72),
            (2.5, 2.15),
            (0.0, 2.25),
            (-2.4, 2.1),
            (-2.95, 1.5),
            (-3.0, 0.5),
            (-2.95, -0.6),
        ]
        .map(Vec2::from),
        6,
        true,
    ));
    let round = 0.42;
    let mut levels: Vec<(f32, f32)> = (0..=6)
        .map(|i| {
            let a = FRAC_PI_2 * i as f32 / 6.0;
            (round * (1.0 - a.sin()), round * (1.0 - a.cos()))
        })
        .collect();
    levels.extend(levels.clone().iter().rev().map(|&(d, z)| (d, thick - z)));
    let fence = Shape::extrude_levels(&outline, &levels).moved(0.0, 0.0, -thick - 0.12).bent(|p| {
        // The grip is thinner than the fence.
        let k = 1.0 - 0.24 * soft_step(2.6, 5.0, p.x);
        Vec3::new(p.x, p.y, (p.z + thick / 2.0) * k - thick / 2.0)
    });
    let brass = plate(
        &Outline::new(rounded_rect(Vec2::new(-0.1, 0.45), Vec2::new(4.3, 2.75), 0.3, 6)),
        0.14,
        0.03,
        0.03,
    )
    .moved(0.0, 0.0, -0.14);
    let pins =
        Shape::join([(-1.85, -0.6), (1.65, -0.6), (-1.85, 1.5), (1.65, 1.5)].map(|(x, y)| {
            slotted_head(0.15, 0.022, 0.04, 0.008)
                .turned_y(40.0 * x)
                .turned_x(90.0)
                .moved(x, y, -0.003)
        }));
    // The dark lines around the hole of the bars.
    let hole = |z: f32| {
        let one = |low: f32, high: f32| {
            Shape::block(Vec3::new(1.52, high - low + 0.08, 0.02), 0.004).moved(
                0.0,
                (low + high) / 2.0,
                z,
            )
        };
        one(over, top).and(one(under - 0.46, under))
    };
    let wing = {
        let ear = Outline::new(smooth(
            &[
                (0.18, 0.12),
                (0.7, 0.35),
                (1.15, 0.75),
                (1.2, 1.15),
                (0.85, 1.25),
                (0.5, 0.95),
                (0.18, 0.72),
            ]
            .map(Vec2::from),
            4,
            true,
        ));
        let ear = Shape::extrude(&ear, 0.17, 0.07).moved(0.0, 0.0, -0.085);
        let hub = turned_corners(
            &[
                (0.0, 0.0, 0.0),
                (0.42, 0.0, 0.03),
                (0.36, 0.68, 0.06),
                (0.17, 0.72, 0.02),
                (0.17, 1.0, 0.04),
                (0.0, 1.0, 0.0),
            ],
            48,
        );
        let washer = turned_corners(
            &[(0.0, -0.09, 0.0), (0.6, -0.09, 0.02), (0.6, 0.0, 0.02), (0.0, 0.0, 0.0)],
            48,
        );
        hub.and(washer).and(ear.clone()).and(ear.turned_y(180.0))
    };
    let beech = Surface::beech().age(0.5).roughness(0.45);
    let sliding = Joint {
        name: "fence",
        origin: Vec3::ZERO,
        axis: -Vec3::Z,
        motion: Motion::Slide,
        range: (0.6, 11.0),
        start: 3.0,
        parts: vec![
            part("fence", beech.along(Vec3::X).seed(3.1), fence),
            part("fence_plate", Surface::brass().along(Vec3::X).age(0.5).seed(0.3), brass),
            part("plate_screws", Surface::brass().age(0.4).seed(0.8), pins),
            part(
                "holes",
                Surface::ink().roughness(0.9).seed(0.4),
                hole(0.0).and(hole(-thick - 0.12)),
            ),
            part(
                "wing_nut",
                Surface::brass().age(0.4).roughness(0.3).seed(1.4),
                wing.turned_y(35.0).moved(0.0, 2.33, -thick / 2.0 - 0.12),
            ),
        ],
    };
    ToolModel::default()
        .part("upper_bar", Surface::maple().along(Vec3::Z).age(0.4).seed(1.7), upper)
        .part("lower_bar", Surface::maple().along(Vec3::Z).age(0.4).seed(2.6), lower)
        .part("spacer", Surface::walnut().along(Vec3::X).seed(0.9), spacer)
        .part("scale", Surface::ink().seed(0.2), scale)
        .part("slot", Surface::ink().roughness(0.9).seed(0.5), slots)
        .part(
            "blade",
            Surface::polished_steel().along(Vec3::X).seed(0.1),
            no_wear(Shape::loft(&blade)),
        )
        .part("screws", Surface::brass().age(0.4).seed(0.6), screws)
        .joint(sliding)
        .view("blade", Vec3::new(0.1, 0.4, 0.2), Vec3::new(1.0, 0.45, 0.8), 5.0)
        .view("scale", Vec3::new(0.0, 1.0, -2.0), Vec3::new(0.35, 1.0, 0.25), 8.5)
        .view("handle", Vec3::new(5.0, 0.6, -4.2), Vec3::new(0.35, 0.7, 1.0), 18.0)
}

// ---------------------------------------------------------------- leather shears

/// The pivot is this far from the tips.
const SHEAR: f32 = 10.6;

/// One half of the shears with its finger ring on the -Z side. `ring` is half of the size of the
/// opening. The parts are: steel, blade, painted handle.
fn shear_half(ring: Vec2, seed: f32) -> [Shape; 3] {
    let front = 5.6;
    let centre = Vec2::new(-SHEAR - front - ring.x - 0.45, -ring.y - 0.62);
    let spine = smooth_path(
        &[
            Vec3::new(-SHEAR + 0.6, 0.27, 0.10),
            Vec3::new(-SHEAR - 0.9, 0.27, -0.28),
            Vec3::new(-SHEAR - 2.2, 0.17, -0.74),
            Vec3::new(-SHEAR - 3.7, 0.02, -0.92),
            Vec3::new(-SHEAR - front + 0.5, 0.0, mix(-0.95, centre.y, 0.45)),
            Vec3::new(-SHEAR - front - 0.45, 0.0, mix(-0.95, centre.y, 0.85)),
        ],
        12,
    );
    let row = |at: Vec3| {
        let d = -SHEAR - at.x;
        let wide = curve(
            &[(-0.6, 0.95), (0.6, 0.90), (2.2, 0.62), (3.8, 0.52), (5.2, 0.60), (6.1, 0.9)],
            d,
        );
        let high = curve(&[(-0.6, 0.24), (0.8, 0.26), (2.4, 0.36), (4.0, 0.42), (6.1, 0.40)], d);
        (at, wide, high)
    };
    let rows: Vec<_> = spine.iter().map(|&p| row(p)).collect();
    let cut = spine.iter().position(|p| -SHEAR - p.x > 2.0).unwrap_or(1);
    let steel = forged(&rows[..=cut + 1], false, 34);
    // The paint makes the handle a little thicker.
    let painted: Vec<_> = rows[cut..].iter().map(|&(p, w, h)| (p, w + 0.018, h + 0.018)).collect();
    let mut handle = forged(&painted, false, 34);
    let bow: Vec<(Vec3, f32, f32)> = (0..80)
        .map(|k| {
            let a = TAU * k as f32 / 80.0;
            let d = Vec2::from_angle(a);
            let p = d.abs().powf(0.88) * d.signum() * (ring + 0.42);
            let root = (0.5 + 0.5 * (a - 0.5).cos()).powi(5);
            let outer = 0.5 - 0.5 * a.sin();
            let more = 1.0 + 0.02 * noise(Vec3::new(p.x, seed, p.y));
            let at = Vec3::new(centre.x + p.x, 0.0, centre.y + p.y);
            (at, (0.40 + 0.05 * outer + 0.10 * root) * more, (0.46 + 0.05 * outer) * more)
        })
        .collect();
    handle.add(forged(&bow, true, 28));

    // The round place at the pivot. The two halves meet at y = 0.
    let disc = turned_corners(
        &[
            (0.0, 0.005, 0.0),
            (1.12, 0.005, 0.0),
            (1.20, 0.05, 0.03),
            (1.20, 0.44, 0.06),
            (0.0, 0.52, 0.0),
        ],
        72,
    )
    .moved(-SHEAR, 0.0, 0.0);

    const ROWS: usize = 40;
    let blade: Vec<Vec<Vec3>> = (0..=ROWS)
        .map(|i| {
            let t = 1.0 - (1.0 - i as f32 / ROWS as f32).powf(1.5);
            let x = (-SHEAR + 0.3) * (1.0 - t);
            // A round end at the tip.
            let tip = (x / -0.45).clamp(0.0, 1.0);
            let tip = (1.0 - (1.0 - tip) * (1.0 - tip)).sqrt();
            let back = (1.05 - 0.72 * t.powf(1.15)) * tip + 0.006;
            let edge = -(0.55 - 0.47 * t) * tip - 0.004;
            let thick = (0.44 - 0.22 * t) * (0.35 + 0.65 * tip);
            let wide = back - edge;
            let (ridge, low) = (back - 0.52 * wide, edge + 0.09 * wide);
            let start = thick * 0.34;
            let mut each = vec![
                (Vec2::new(back, 0.005), 0.015 * tip.max(0.02)),
                (Vec2::new(back, thick * 0.80), 0.05 * tip.max(0.02)),
                (Vec2::new(back - 0.10 * wide, thick), 0.03 * tip.max(0.02)),
                (Vec2::new(ridge, thick), 0.0),
            ];
            each.extend((1..5).map(|k| {
                let s = k as f32 / 5.0;
                let sag = 0.10 * thick * (PI * s).sin();
                (Vec2::new(mix(ridge, low, s), mix(thick, start, s) - sag), 0.0)
            }));
            each.push((Vec2::new(low, start), 0.0));
            each.push((Vec2::new(edge, 0.005), 0.0));
            // Hollow on the inner side.
            each.extend((1..4).map(|k| {
                let s = k as f32 / 4.0;
                (Vec2::new(edge + wide * s, 0.005 + 0.05 * thick * (PI * s).sin()), 0.0)
            }));
            round_each(&each, 3).iter().map(|p| Vec3::new(x, p.y, p.x)).collect()
        })
        .collect();
    [no_wear(steel).and(disc), no_wear(Shape::loft(&blade)), no_wear(handle)]
}

/// Large forged shears for leather, 25 cm long. The halves cross at the pivot.
/// At 0 degrees, the tips touch at the origin.
pub fn leather_shears() -> ToolModel {
    let [thumb_steel, thumb_blade, thumb] = shear_half(Vec2::new(1.75, 1.25), 1.0);
    let [finger_steel, finger_blade, finger] = shear_half(Vec2::new(3.3, 1.45), 5.0);
    let pivot = Vec3::new(-SHEAR, 0.0, 0.0);
    let screw = slotted_head(0.52, 0.17, 0.11, 0.05).turned_y(35.0).moved(-SHEAR, 0.50, 0.0);
    let nut = Shape::extrude(
        &Outline::new((0..6).map(|i| Vec2::from_angle(TAU * i as f32 / 6.0) * 0.56).collect()),
        0.26,
        0.04,
    )
    .and(
        Shape::lathe(
            &[(0.0, -0.09), (0.22, -0.09), (0.26, -0.05), (0.26, 0.1), (0.0, 0.1)].map(Vec2::from),
            40,
        )
        .turned_x(90.0),
    )
    .turned_x(-90.0)
    .moved(-SHEAR, -0.77, 0.0);

    let ground = Surface::steel().along(Vec3::Z).roughness(0.2).relief(0.7).age(0.3);
    let forged_steel = Surface::steel().along(Vec3::X).roughness(0.3).relief(0.6).age(0.45);
    let bolt = Surface::steel().around(Vec3::Y).roughness(0.24).age(0.4);
    let paint = Surface::paint(Color::srgb(0.045, 0.045, 0.05)).age(0.5).roughness(0.3);
    let joint = |name, axis, parts: Vec<Part>| Joint {
        name,
        origin: pivot,
        axis,
        motion: Motion::Turn,
        range: (0.0, 25.0),
        start: 6.0,
        parts,
    };
    let upper = vec![
        part("handle", paint.seed(1.0), thumb),
        part("steel", forged_steel.seed(2.0), thumb_steel),
        part("blade", ground.seed(3.0), thumb_blade),
        part("screw", bolt.along(Vec3::X).seed(4.0), screw),
    ];
    let lower = vec![
        part("handle", paint.seed(5.0), finger.turned_x(180.0)),
        part("steel", forged_steel.seed(6.0), finger_steel.turned_x(180.0)),
        part("blade", ground.seed(7.0), finger_blade.turned_x(180.0)),
        part("nut", bolt.seed(8.0), nut),
    ];
    ToolModel::default()
        .joint(joint("upper_half", -Vec3::Y, upper))
        .joint(joint("lower_half", Vec3::Y, lower))
        .view("pivot", pivot + Vec3::new(0.2, 0.2, 0.0), Vec3::new(0.3, 1.0, 0.6), 7.0)
        .view("tips", Vec3::new(-3.2, 0.0, 0.0), Vec3::new(0.3, 0.8, 0.6), 8.0)
        .view("handles", pivot + Vec3::new(-9.0, 0.0, 0.0), Vec3::new(-0.3, 0.9, 0.7), 15.0)
}

/// Dust in the deep places of a part, as `mark` from 0.0 to 1.0.
pub(super) fn dusty(s: Shape, mark: impl Fn(Vec3) -> f32) -> Shape {
    s.marked(|p, m| Mark { dirt: (m.dirt + mark(p)).min(1.0), ..m })
}
