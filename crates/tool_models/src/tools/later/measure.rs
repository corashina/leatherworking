//! Tools that measure, mark and draw: square, gauge, wheel, groover, weights and pen.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::color::Color;
use bevy::math::{Quat, Vec2, Vec3};
use bevy::transform::components::Transform;

use crate::model::{Joint, Motion, ToolModel};
use crate::noise::{Rng, noise};
use crate::outline::{Outline, arc, circle, round_each, rounded_rect, smooth};
use crate::shape::{Shape, smooth_path};
use crate::surface::Surface;
use crate::text;
use crate::tools::cutting::{label, part, slotted_head};
use crate::tools::edge::ramp;
use crate::tools::later::kit::{ferrule, settled, turned_handle};
use crate::tools::marking::{flat_marks, plate};

/// Turns a flat drawing so that it lies on the bench. Its +Y goes to the back (-Z).
fn flat(s: Shape) -> Shape {
    s.turned_x(-90.0)
}

/// Turns a lathe part so that its axis is Z. Its +Y goes to the front (+Z).
fn to_front(s: Shape) -> Shape {
    s.turned_x(90.0)
}

/// A solid turned part around Y from (radius, height, round of this corner).
fn turned(points: &[(f32, f32, f32)], sides: usize) -> Shape {
    let corners: Vec<_> = points.iter().map(|p| (Vec2::new(p.0, p.1), p.2)).collect();
    Shape::lathe(&round_each(&corners, 3), sides)
}

/// Flat ink from letters: only their upper faces, at z = 0.001. The square has almost 100 numbers,
/// so the sides of the letters are too many triangles. No side of a triangle is longer than
/// `longest`, so the print can follow a round surface.
fn printed(letters: &Shape, longest: f32) -> Shape {
    let full = letters.finish();
    let mut to_cut: Vec<[Vec3; 3]> = full
        .triangles
        .iter()
        .map(|t| t.map(|i| full.positions[i as usize]))
        .filter(|t| t.iter().all(|p| p.z > 0.0009))
        .collect();
    let mut points = Vec::new();
    while let Some(t) = to_cut.pop() {
        let long = |k: usize| t[k].distance(t[(k + 1) % 3]);
        let k = (0..3).max_by(|&a, &b| long(a).total_cmp(&long(b))).unwrap_or(0);
        if long(k) <= longest {
            points.extend(t);
            continue;
        }
        let (a, b, c) = (t[k], t[(k + 1) % 3], t[(k + 2) % 3]);
        let middle = (a + b) / 2.0;
        to_cut.extend([[a, middle, c], [middle, b, c]]);
    }
    let triangles = (0..points.len() as u32 / 3).map(|i| [3 * i, 3 * i + 1, 3 * i + 2]).collect();
    Shape::from_triangles(&points, triangles)
}

/// The length for `printed` on a flat surface.
const ANY: f32 = f32::MAX;

/// A small screw head on a side of a tool. It looks to +Z or, with `back`, to -Z.
fn side_screw(radius: f32, turn: f32, z: f32, back: bool) -> Shape {
    let head = slotted_head(radius, 0.07, 0.045, 0.018).turned_y(turn);
    if back { head.turned_x(-90.0).moved(0.0, 0.0, -z) } else { to_front(head).moved(0.0, 0.0, z) }
}

// ---------------------------------------------------------------- steel square

/// An L-square from one steel sheet. The outer edges are 30 cm and 20 cm long.
///
/// It lies on the bench. The origin is the outer corner, at the lower face. The long arm goes to
/// +X and the short arm goes to -Z. All four scales start at the outer corner.
pub fn steel_square() -> ToolModel {
    const LONG: f32 = 30.6;
    const SHORT: f32 = 20.6;
    /// The width of the long arm and of the short arm.
    const WIDE: Vec2 = Vec2::new(3.0, 2.5);
    const THICK: f32 = 0.15;
    let corner = |x: f32, y: f32, r: f32| (Vec2::new(x, y), r);
    let mut sheet = Outline::new(round_each(
        &[
            corner(0.0, 0.0, 0.02),
            corner(LONG, 0.0, 0.3),
            corner(LONG, WIDE.x, 0.3),
            // A small round cut keeps the inner corner free from glue and dust.
            corner(WIDE.y + 0.22, WIDE.x, 0.05),
            corner(WIDE.y + 0.11, WIDE.x - 0.11, 0.1),
            corner(WIDE.y, WIDE.x + 0.22, 0.05),
            corner(WIDE.y, SHORT, 0.3),
            corner(0.0, SHORT, 0.3),
        ],
        6,
    ))
    .with_hole(circle(Vec2::new(LONG - 1.0, WIDE.x / 2.0), 0.3, 40));
    // The point of an awl goes in the small holes.
    for i in 0..11 {
        let at = Vec2::new(5.0 + 2.0 * i as f32, WIDE.x / 2.0);
        sheet = sheet.with_hole(circle(at, 0.1, 16));
    }

    let mut marks = Vec::new();
    let mut numbers = Shape::default();
    let mut scale = |from: usize, to: usize, edge: f32, inward: f32, upright: bool| {
        let place = |along: f32, across: f32| {
            if upright { Vec2::new(across, along) } else { Vec2::new(along, across) }
        };
        for mm in from..=to {
            let (long, thin) = match mm {
                _ if mm % 10 == 0 => (0.60, 0.010),
                _ if mm % 5 == 0 => (0.44, 0.0085),
                _ => (0.30, 0.0075),
            };
            let at = place(mm as f32 * 0.1, edge + inward * (0.018 + long / 2.0));
            marks.push((at, place(thin, long / 2.0), 0.0));
            // Near the corner there is space for only one of the two first numbers.
            if mm % 10 == 0 && !(upright && mm == 10) {
                let at = place(mm as f32 * 0.1, edge + inward * 0.82);
                let number = text::raised(&(mm / 10).to_string(), 0.27, 0.032, 0.001);
                let number = printed(&number, ANY);
                let number = if upright { number.turned_z(90.0) } else { number };
                numbers.add(number.moved(at.x, at.y, 0.0));
            }
        }
    };
    scale(10, 300, 0.0, 1.0, false);
    scale(29, 300, WIDE.x, -1.0, false);
    scale(10, 200, 0.0, 1.0, true);
    scale(34, 200, WIDE.y, -1.0, true);
    numbers
        .add(text::raised("90", 0.42, 0.045, 0.001).moved(1.45, 1.75, 0.0))
        .add(Shape::closed_loft(&ring_of_ink(Vec2::new(1.80, 1.99), 0.055)))
        .add(text::raised("MM", 0.17, 0.022, 0.001).moved(1.7, 1.25, 0.0));
    ToolModel::default()
        .part(
            "sheet",
            Surface::steel().along(Vec3::X).roughness(0.32).relief(0.55).age(0.35).seed(2.3),
            flat(plate(&sheet, THICK, 0.018, 0.02)),
        )
        .part(
            "marks",
            Surface::ink().age(0.15),
            flat(flat_marks(&marks, 0.0008).and(numbers)).moved(0.0, THICK, 0.0),
        )
        .view("corner", Vec3::new(2.6, THICK, -2.4), Vec3::new(-0.35, 1.0, 0.75), 7.5)
        .view("scale", Vec3::new(8.0, THICK, -1.5), Vec3::new(-0.15, 0.9, 0.7), 4.6)
        .view("end", Vec3::new(LONG - 1.8, THICK, -1.5), Vec3::new(0.5, 0.8, 0.8), 5.0)
}

/// The rings of a flat printed circle: the sign for degrees.
fn ring_of_ink(centre: Vec2, radius: f32) -> Vec<Vec<Vec3>> {
    let circle_at =
        |r: f32, z: f32| circle(centre, r, 20).into_iter().map(|p| p.extend(z)).collect::<Vec<_>>();
    vec![
        circle_at(radius - 0.02, 0.0),
        circle_at(radius + 0.02, 0.0),
        circle_at(radius + 0.02, 0.001),
        circle_at(radius - 0.02, 0.001),
    ]
}

// ---------------------------------------------------------------- thickness gauge

/// The middle of the dial is this high above the lower measuring face.
const DIAL_Y: f32 = 4.9;
/// From the hinge of the thumb lever to the measuring rod.
const LEVER_ARM: f32 = 1.6;
const LEVER_Y: f32 = 8.17;

/// A dial gauge for leather up to 10 mm, in a cast frame with a hole for the fingers.
///
/// The origin is the middle of the lower measuring face. The leather comes in from +X, and the
/// dial looks to +Z.
/// Joints, for a thickness of `t` cm: `spindle` = t, `needle` = 360 * t,
/// `thumb_lever` = asin(t / 1.6).
pub fn thickness_gauge() -> ToolModel {
    let p = |x: f32, y: f32, r: f32| (Vec2::new(x, y), r);
    let outline = Outline::new(round_each(
        &[
            p(0.85, -0.35, 0.18),
            p(0.85, -1.15, 0.5),
            p(-4.2, -1.75, 1.6),
            p(-7.3, -1.45, 1.5),
            p(-7.6, 2.0, 5.0),
            p(-7.1, 5.0, 1.6),
            p(-4.6, 5.9, 1.5),
            p(-2.2, 5.6, 0.0),
            p(-1.2, 3.4, 0.0),
            p(0.62, 2.35, 0.1),
            p(0.62, 1.35, 0.2),
            p(-3.5, 1.35, 0.45),
            p(-3.5, -0.35, 0.45),
        ],
        10,
    ))
    .with_hole(round_each(
        &[p(-4.75, -0.65, 0.8), p(-6.35, -0.5, 0.8), p(-6.5, 3.95, 0.9), p(-4.75, 4.5, 0.8)],
        10,
    ));
    let frame = Shape::extrude_steps(&outline, 1.04, 0.2, 4).moved(0.0, 0.0, -0.52);

    let at_dial = |s: Shape| to_front(s).moved(0.0, DIAL_Y, 0.0);
    let case = at_dial(turned(
        &[
            (0.0, -0.86, 0.0),
            (1.5, -0.86, 0.05),
            (1.55, -0.78, 0.05),
            (2.55, -0.74, 0.14),
            (2.62, 0.45, 0.02),
            (2.4, 0.5, 0.0),
            (0.0, 0.5, 0.0),
        ],
        72,
    ));
    // The milled ring around the dial. The player can turn a real one to set the zero.
    let bezel = {
        let ring = [
            (2.40, 0.46, 0.0),
            (2.72, 0.46, 0.02),
            (2.80, 0.52, 0.02),
            (2.80, 0.78, 0.02),
            (2.70, 0.92, 0.05),
            (2.48, 0.96, 0.03),
            (2.36, 0.72, 0.0),
        ];
        let corners: Vec<_> = ring.iter().map(|c| (Vec2::new(c.0, c.1), c.2)).collect();
        let notch = |a: f32, y: f32| {
            let k = (a * 30.0 / TAU).rem_euclid(1.0) - 0.5;
            let near = ramp(0.48, 0.53, y) * (1.0 - ramp(0.78, 0.88, y));
            -0.035 * near * (1.0 - ramp(0.10, 0.24, k.abs()))
        };
        at_dial(Shape::lathe_with(&round_each(&corners, 2), 180, notch))
    };
    let face = at_dial(turned(
        &[(0.0, 0.5, 0.0), (2.42, 0.5, 0.0), (2.42, 0.74, 0.0), (0.0, 0.74, 0.0)],
        72,
    ));
    // 100 lines, and one number for each mm.
    let mut lines = Vec::new();
    let mut print = Shape::default();
    for i in 0..100 {
        let way = Vec2::from_angle(FRAC_PI_2 - TAU * i as f32 / 100.0);
        let (long, thin) = match i {
            _ if i % 10 == 0 => (0.36, 0.016),
            _ if i % 5 == 0 => (0.27, 0.011),
            _ => (0.19, 0.007),
        };
        lines.push((way * (2.26 - long / 2.0), Vec2::new(long / 2.0, thin), way.to_angle()));
        if i % 10 == 0 {
            let at = way * 1.62;
            let number = text::raised(&(i / 10).to_string(), 0.36, 0.045, 0.001);
            print.add(printed(&number, ANY).moved(at.x, at.y, 0.0));
        }
    }
    print
        .add(flat_marks(&lines, 0.0008))
        .add(printed(&label("0.1", "MM", 0.2, 0.026, 0.001), ANY).moved(0.0, -1.02, 0.0));
    let print = print.moved(0.0, DIAL_Y, 0.74);

    // Two short tubes guide the measuring rod.
    let tubes = turned(
        &[
            (0.0, 1.28, 0.0),
            (0.36, 1.28, 0.03),
            (0.40, 1.34, 0.02),
            (0.40, 2.6, 0.0),
            (0.0, 2.6, 0.0),
        ],
        48,
    )
    .and(turned(
        &[
            (0.0, 7.4, 0.0),
            (0.38, 7.4, 0.0),
            (0.38, 7.82, 0.02),
            (0.31, 7.86, 0.02),
            (0.31, 8.02, 0.03),
            (0.0, 8.02, 0.0),
        ],
        48,
    ));
    let anvil = turned(
        &[
            (0.0, -0.5, 0.0),
            (0.34, -0.5, 0.0),
            (0.34, -0.2, 0.0),
            (0.5, -0.18, 0.02),
            (0.5, 0.0, 0.025),
            (0.0, 0.0, 0.0),
        ],
        56,
    );
    let rod = turned(
        &[
            (0.0, 0.0, 0.0),
            (0.5, 0.0, 0.025),
            (0.5, 0.17, 0.04),
            (0.2, 0.24, 0.05),
            (0.16, 0.4, 0.0),
            (0.16, 8.26, 0.0),
            (0.36, 8.26, 0.02),
            (0.36, 8.36, 0.02),
            (0.24, 8.42, 0.03),
            (0.24, 8.5, 0.03),
            (0.36, 8.58, 0.05),
            (0.34, 8.76, 0.08),
            (0.0, 8.8, 0.0),
        ],
        56,
    );

    // A thin steel strip with a fork at the rod and a wide end for the thumb.
    let hinge = Vec3::new(-LEVER_ARM, LEVER_Y, 0.0);
    let fork = Outline::new(round_each(
        &[
            p(0.34, 0.36, 0.08),
            p(-0.9, 0.33, 0.0),
            p(-0.9, -0.33, 0.0),
            p(0.34, -0.36, 0.08),
            p(0.34, -0.19, 0.04),
            p(-0.19, -0.19, 0.18),
            p(-0.19, 0.19, 0.18),
            p(0.34, 0.19, 0.04),
        ],
        5,
    ));
    let fork = flat(plate(&fork, 0.12, 0.03, 0.02)).moved(0.0, LEVER_Y - 0.06, 0.0);
    // The thumb end goes up a little.
    let path: Vec<Vec3> = (0..=40)
        .map(|i| {
            let x = -0.6 - 4.15 * (1.0 - (1.0 - i as f32 / 40.0).powf(1.5));
            let k = (-(x + 2.6)).max(0.0);
            Vec3::new(x, LEVER_Y + 0.12 * k * k - 0.012 * k * k * k, 0.0)
        })
        .collect();
    let ends = (path[0].x, path[40].x);
    let along = path.clone();
    let lever = fork.and(Shape::bar(&path, move |t| {
        let x = along[(t * 40.0).round() as usize].x;
        let body = 0.33 + (ends.0 - x) * -0.01 + 0.19 * ramp(3.0, 4.0, -x);
        let round = (1.0 - (x - ends.1) / 0.5).clamp(0.0, 0.995);
        let half = body * (1.0 - round * round).sqrt();
        rounded_rect(Vec2::ZERO, Vec2::new(half * 2.0, 0.12), 0.03, 3)
    }));
    let eye =
        turned(&[(0.0, -0.26, 0.0), (0.15, -0.26, 0.02), (0.15, 0.26, 0.02), (0.0, 0.26, 0.0)], 32);
    let eye = to_front(eye).moved(hinge.x, hinge.y, 0.0);
    // Two ears on the case hold the hinge pin.
    let ear = Outline::new(round_each(
        &[p(-0.45, -1.5, 0.0), p(0.45, -1.5, 0.0), p(0.24, 0.2, 0.2), p(-0.24, 0.2, 0.2)],
        6,
    ));
    let ear = Shape::extrude(&ear, 0.12, 0.025);
    let ears = Shape::join([0.30, -0.42].map(|z| ear.clone().moved(hinge.x, hinge.y, z)));
    let pin = side_screw(0.13, 30.0, 0.41, false)
        .and(side_screw(0.13, 80.0, 0.41, true))
        .moved(hinge.x, hinge.y, 0.0);

    let hand = {
        let blade = [
            (-0.075, -0.6),
            (0.075, -0.6),
            (0.06, 0.2),
            (0.012, 2.08),
            (-0.012, 2.08),
            (-0.06, 0.2),
        ]
        .map(Vec2::from)
        .to_vec();
        Shape::extrude(&Outline::new(blade), 0.025, 0.005).moved(0.0, DIAL_Y, 0.80).and(at_dial(
            turned(
                &[
                    (0.0, 0.73, 0.0),
                    (0.05, 0.73, 0.0),
                    (0.05, 0.79, 0.0),
                    (0.17, 0.79, 0.01),
                    (0.17, 0.85, 0.03),
                    (0.0, 0.87, 0.0),
                ],
                32,
            ),
        ))
    };
    let bright = Surface::chrome().age(0.3);
    let steel = Surface::steel().around(Vec3::Y).roughness(0.22);
    let round_z = Vec3::new(0.0, DIAL_Y, 0.0);
    settled(
        ToolModel::default()
            .part(
                "frame",
                Surface::paint(Color::srgb(0.13, 0.20, 0.19))
                    .roughness(0.42)
                    .relief(1.0)
                    .age(0.45)
                    .seed(1.0),
                frame,
            )
            .part("case", bright.around(Vec3::Z).centred(round_z).roughness(0.2).seed(2.0), case)
            .part("bezel", bright.around(Vec3::Z).centred(round_z).seed(3.0), bezel)
            .part(
                "dial",
                Surface::plastic(Color::srgb(0.90, 0.88, 0.82))
                    .roughness(0.5)
                    .relief(0.2)
                    .age(0.25),
                face,
            )
            .part("print", Surface::ink().age(0.1), print)
            .part("tubes", steel.seed(4.0), tubes)
            .part("anvil", steel.seed(5.0), anvil)
            .part("ears", Surface::steel().along(Vec3::Y).seed(6.0), ears)
            .part("hinge_pin", Surface::steel().along(Vec3::X).seed(7.0), pin)
            .joint(Joint {
                name: "spindle",
                origin: Vec3::ZERO,
                axis: Vec3::Y,
                motion: Motion::Slide,
                range: (0.0, 1.0),
                start: 0.0,
                parts: vec![part("rod", Surface::polished_steel().around(Vec3::Y).seed(8.0), rod)],
            })
            .joint(Joint {
                name: "needle",
                origin: round_z,
                axis: Vec3::NEG_Z,
                motion: Motion::Turn,
                range: (0.0, 360.0),
                start: 0.0,
                parts: vec![part("needle", Surface::ink().roughness(0.4), hand)],
            })
            .joint(Joint {
                name: "thumb_lever",
                origin: hinge,
                axis: Vec3::Z,
                motion: Motion::Turn,
                range: (0.0, 39.0),
                start: 0.0,
                parts: vec![part("lever", bright.along(Vec3::X).seed(9.0), lever.and(eye))],
            })
            .view("dial", Vec3::new(0.0, DIAL_Y, 0.8), Vec3::new(-0.2, 0.25, 1.0), 7.5)
            .view("jaws", Vec3::new(-0.8, 0.5, 0.0), Vec3::new(0.7, 0.3, 1.0), 5.0)
            .view("lever", Vec3::new(-1.6, 8.0, 0.0), Vec3::new(-0.3, 0.7, 1.0), 6.5),
        Quat::from_rotation_x(-FRAC_PI_2),
    )
}

// ---------------------------------------------------------------- overstitch wheel

/// The number of teeth of the wheel and the distance between two teeth, in cm.
const WHEEL_TEETH: usize = 12;
const WHEEL_PITCH: f32 = 0.4;

/// A wheel with blunt teeth in a steel fork. It marks one stitch in each 4 mm.
///
/// It rolls to +X, and the handle leans back. The origin is the end of the lowest tooth.
/// Joint `wheel`: a value of more than 0 is a roll to +X. One tooth is 30 degrees.
pub fn overstitch_wheel() -> ToolModel {
    const LEAN: f32 = 50.0;
    let radius = WHEEL_PITCH * WHEEL_TEETH as f32 / TAU;
    // All fixed parts are made upright, with the middle of the wheel at the origin.
    let place = Transform::from_xyz(0.0, radius, 0.0)
        .with_rotation(Quat::from_rotation_z((90.0 - LEAN).to_radians()));

    // Between two teeth is a round valley. The end of a tooth is short and flat.
    let mut rim = Vec::new();
    for i in 0..WHEEL_TEETH {
        let step = TAU / WHEEL_TEETH as f32;
        let middle = -FRAC_PI_2 + step * i as f32;
        for (k, r) in [
            (-0.13, 0.985),
            (-0.07, 1.0),
            (0.07, 1.0),
            (0.13, 0.985),
            (0.24, 0.885),
            (0.34, 0.822),
            (0.44, 0.797),
            (0.56, 0.797),
            (0.66, 0.822),
            (0.76, 0.885),
        ] {
            rim.push(Vec2::from_angle(middle + step * k) * radius * r);
        }
    }
    let wheel = Outline::new(rim).with_hole(circle(Vec2::ZERO, 0.11, 32));
    // The teeth are thinner than the middle of the wheel.
    let wheel = Shape::extrude_levels(
        &wheel,
        &[(0.022, 0.0), (0.008, 0.012), (0.0, 0.034), (0.0, 0.106), (0.008, 0.128), (0.022, 0.14)],
    )
    .moved(0.0, 0.0, -0.07);
    let hub = to_front(Shape::lathe(
        &[
            (0.11, -0.095),
            (0.27, -0.095),
            (0.29, -0.08),
            (0.29, 0.08),
            (0.27, 0.095),
            (0.11, 0.095),
        ]
        .map(Vec2::from),
        48,
    ));

    let cheek = {
        let mut side = arc(Vec2::ZERO, 0.24, PI, TAU, 14);
        side.extend([
            Vec2::new(0.24, 0.25),
            Vec2::new(0.29, 1.15),
            Vec2::new(-0.29, 1.15),
            Vec2::new(-0.24, 0.25),
        ]);
        Shape::extrude(&Outline::new(side), 0.11, 0.025)
    };
    let cheeks = cheek.clone().moved(0.0, 0.0, 0.105).and(cheek.moved(0.0, 0.0, -0.215));
    // The two cheeks go into one round neck.
    let neck = turned(
        &[
            (0.0, 0.98, 0.0),
            (0.30, 0.98, 0.05),
            (0.36, 1.12, 0.12),
            (0.36, 1.32, 0.12),
            (0.22, 1.50, 0.2),
            (0.17, 1.9, 0.2),
            (0.17, 3.4, 0.0),
            (0.0, 3.4, 0.0),
        ],
        56,
    );
    let screws = side_screw(0.17, 25.0, 0.205, false).and(side_screw(0.17, 70.0, 0.205, true));
    let tube = ferrule((0.33, 2.95), (0.47, 4.15), 64);
    let handle = turned_handle(
        &[
            (0.49, 4.12),
            (0.55, 4.24),
            (0.55, 4.42),
            (0.47, 4.62),
            (0.46, 5.1),
            (0.55, 6.2),
            (0.74, 7.6),
            (0.92, 8.9),
            (0.98, 10.0),
            (0.90, 11.1),
            (0.68, 11.85),
            (0.38, 12.18),
            (0.16, 12.24),
        ],
        &[(4.68, 0.028, 0.028), (7.7, 0.024, 0.022), (7.84, 0.024, 0.022)],
        64,
        2.0,
    );
    let axis = place.rotation * Vec3::Y;
    let centre = Vec3::new(0.0, radius, 0.0);
    let steel = Surface::steel().age(0.35);
    settled(
        ToolModel::default()
            .part("cheeks", steel.along(axis).roughness(0.24).seed(1.0), cheeks.placed(place))
            .part(
                "neck",
                steel.around(axis).centred(centre).roughness(0.24).seed(2.0),
                neck.placed(place),
            )
            .part("axle_screw", steel.along(Vec3::X).seed(3.0), screws.placed(place))
            .part(
                "ferrule",
                Surface::brass().around(axis).centred(centre).age(0.4).seed(4.0),
                tube.placed(place),
            )
            .part(
                "handle",
                Surface::walnut().along(axis).gloss(0.5).roughness(0.4).seed(5.0),
                handle.placed(place),
            )
            .joint(Joint {
                name: "wheel",
                origin: centre,
                axis: Vec3::NEG_Z,
                motion: Motion::Turn,
                range: (0.0, 360.0),
                start: 0.0,
                parts: vec![
                    part(
                        "wheel",
                        Surface::polished_steel().around(Vec3::Z).age(0.3).roughness(0.2).seed(6.0),
                        wheel.moved(0.0, radius, 0.0),
                    ),
                    part(
                        "hub",
                        Surface::brass().around(Vec3::Z).seed(7.0),
                        hub.moved(0.0, radius, 0.0),
                    ),
                ],
            })
            .view("wheel", Vec3::new(-0.2, 0.85, 0.0), Vec3::new(0.55, 0.35, 1.0), 3.0)
            .view("fork", place.transform_point(Vec3::Y * 1.6), Vec3::new(0.9, 0.6, 0.7), 4.0)
            .view("handle", place.transform_point(Vec3::Y * 8.0), Vec3::new(0.3, 0.6, 1.0), 9.5),
        Quat::from_rotation_z(LEAN.to_radians()),
    )
}

// ---------------------------------------------------------------- stitch groover

/// A small hollow cutter and a guide that moves along the edge of the leather.
///
/// The player pulls it to +X, and the handle leans to +X. The origin is the lowest point of the
/// cutter. The leather edge looks to +Z.
/// Joint `guide`: the distance from the groove to the edge of the leather, in cm.
pub fn stitch_groover() -> ToolModel {
    const LEAN: f32 = 28.0;
    let turn = Quat::from_rotation_z(-LEAN.to_radians());
    let place = Transform::from_rotation(turn);
    let axis = turn * Vec3::Y;
    // The hole for the arm of the guide is this far up the tool.
    const HEAD: f32 = 1.75;
    let head = axis * HEAD;

    // The cutter is a short tube. Its sharp front looks to +X.
    let ring = Shape::lathe(
        &[
            (0.060, 0.09),
            (0.066, 0.085),
            (0.095, 0.03),
            (0.095, -0.09),
            (0.088, -0.10),
            (0.060, -0.10),
        ]
        .map(Vec2::from),
        40,
    )
    .turned_z(-90.0)
    .moved(0.0, 0.095, 0.0);
    let stem = smooth_path(
        &[
            Vec3::new(-0.045, 0.165, 0.0),
            Vec3::new(-0.05, 0.36, 0.0),
            Vec3::new(0.10, 0.72, 0.0),
            axis * 1.1,
            axis * 1.5,
        ],
        8,
    );
    let stem = Shape::tube(&stem, 32, |t| 0.045 + 0.075 * ramp(0.0, 0.75, t));

    let block = turned(
        &[
            (0.0, 1.30, 0.0),
            (0.17, 1.30, 0.03),
            (0.31, 1.44, 0.12),
            (0.31, 2.06, 0.12),
            (0.20, 2.24, 0.15),
            (0.17, 2.6, 0.1),
            (0.17, 3.7, 0.0),
            (0.0, 3.7, 0.0),
        ],
        56,
    );
    let collar = |z: f32| {
        let tube = [(0.0, -0.06), (0.15, -0.06), (0.15, 0.05), (0.135, 0.065), (0.0, 0.065)];
        Shape::lathe(&tube.map(Vec2::from), 40)
            .turned_x(if z > 0.0 { 90.0 } else { -90.0 })
            .moved(head.x, head.y, z)
    };
    // The screw holds the arm. Its head has grip cuts, and it looks to the back (-X).
    let thumb = {
        let corners = [
            (0.0, 0.25, 0.0),
            (0.075, 0.25, 0.0),
            (0.075, 0.46, 0.0),
            (0.20, 0.46, 0.02),
            (0.27, 0.52, 0.02),
            (0.27, 0.74, 0.03),
            (0.18, 0.79, 0.03),
            (0.0, 0.77, 0.0),
        ];
        let corners: Vec<_> = corners.iter().map(|c| (Vec2::new(c.0, c.1), c.2)).collect();
        let grip = |a: f32, y: f32| {
            let near = ramp(0.46, 0.54, y) * (1.0 - ramp(0.70, 0.77, y));
            -0.016 * near * (0.5 + 0.5 * (a * 16.0).cos())
        };
        Shape::lathe_with(&round_each(&corners, 2), 96, grip).turned_z(90.0).moved(0.0, HEAD, 0.0)
    };

    // The arm goes through the head, then down to a shoe that touches the leather edge.
    let arm_radius = 0.085;
    let arm = smooth_path(
        &[
            Vec3::new(head.x, head.y, -2.3),
            Vec3::new(head.x, head.y, -1.2),
            Vec3::new(head.x, head.y, -0.22),
            Vec3::new(head.x, head.y - 0.07, 0.02),
            Vec3::new(head.x, head.y - 0.32, 0.115),
            Vec3::new(head.x - 0.05, 0.75, 0.115),
            Vec3::new(head.x - 0.10, 0.05, 0.115),
        ],
        7,
    );
    let mut guide =
        Shape::tube(&arm, 32, |t| arm_radius * (1.0 - 0.15 * (1.0 - ramp(0.0, 0.03, t))));
    let shoe =
        Outline::new(rounded_rect(Vec2::new(head.x - 0.12, -0.10), Vec2::new(1.15, 0.52), 0.22, 7));
    guide.add(Shape::extrude(&shoe, 0.12, 0.045));

    let tube = ferrule((0.31, 3.25), (0.48, 4.5), 64);
    let handle = turned_handle(
        &[
            (0.50, 4.47),
            (0.58, 4.60),
            (0.58, 4.78),
            (0.50, 4.98),
            (0.52, 5.5),
            (0.66, 6.6),
            (0.78, 7.8),
            (0.76, 9.2),
            (0.66, 10.6),
            (0.68, 11.8),
            (0.80, 12.7),
            (0.76, 13.3),
            (0.48, 13.68),
            (0.18, 13.74),
        ],
        &[(5.03, 0.028, 0.028), (12.05, 0.024, 0.022), (12.2, 0.024, 0.022)],
        64,
        7.0,
    );
    let steel = Surface::steel().roughness(0.24).age(0.35);
    settled(
        ToolModel::default()
            .part(
                "cutter",
                Surface::polished_steel().around(Vec3::X).centred(Vec3::Y * 0.095).seed(1.0),
                ring,
            )
            .part("stem", Surface::polished_steel().along(axis).age(0.3).seed(2.0), stem)
            .part(
                "head",
                steel.around(axis).seed(3.0),
                block.placed(place).and(collar(0.31)).and(collar(-0.31)),
            )
            .part(
                "thumb_screw",
                Surface::brass().around(turn * Vec3::X).centred(head).seed(4.0),
                thumb.placed(place),
            )
            .part("ferrule", Surface::brass().around(axis).age(0.45).seed(5.0), tube.placed(place))
            .part(
                "handle",
                Surface::beech().along(axis).gloss(0.45).age(0.5).seed(6.0),
                handle.placed(place),
            )
            .joint(Joint {
                name: "guide",
                origin: Vec3::ZERO,
                axis: Vec3::Z,
                motion: Motion::Slide,
                range: (0.2, 1.5),
                start: 0.4,
                parts: vec![part(
                    "guide",
                    Surface::chrome().along(Vec3::Z).roughness(0.14).age(0.35).seed(8.0),
                    guide,
                )],
            })
            .view("cutter", Vec3::new(0.15, 0.4, 0.0), Vec3::new(1.0, 0.45, -0.7), 2.0)
            .view("guide", Vec3::new(0.6, 0.95, 0.0), Vec3::new(0.35, 0.45, 1.0), 4.6)
            .view("screw", head, Vec3::new(-0.8, 0.45, 0.8), 3.6)
            .view("handle", axis * 8.6, Vec3::new(-0.3, 0.6, 1.0), 10.5),
        Quat::from_rotation_z((LEAN - 90.0).to_radians()),
    )
}

// ---------------------------------------------------------------- pattern weights

/// A cast weight with a painted surface, a brass knob and a leather disc below.
fn cast_weight(radius: f32, high: f32, text: (&str, &str), turn: f32) -> [Shape; 4] {
    let foot = 0.16;
    let body = turned(
        &[
            (0.0, foot - 0.02, 0.0),
            (radius - 0.06, foot - 0.02, 0.05),
            (radius, foot + 0.05, 0.05),
            (radius, high - 0.55, 0.12),
            (radius - 0.13, high - 0.42, 0.10),
            (radius - 0.13, high - 0.16, 0.14),
            (radius - 0.32, high, 0.14),
            // The top is a little lower than its border.
            (radius - 0.46, high, 0.05),
            (radius - 0.54, high - 0.06, 0.05),
            (0.0, high - 0.06, 0.0),
        ],
        60,
    )
    .bent(move |p| {
        // Sand from the mould leaves a soft uneven surface.
        let k = 0.012 * noise(p * 1.6 + radius) + 0.004 * noise(p * 5.0);
        let out = Vec3::new(p.x, 0.0, p.z).normalize_or_zero();
        p + out * k * ramp(0.2, 0.5, p.y)
    });
    let top = high - 0.06;
    let knob = turned(
        &[
            (0.0, top - 0.05, 0.0),
            (0.62, top - 0.05, 0.0),
            (0.62, top + 0.07, 0.03),
            (0.42, top + 0.13, 0.05),
            (0.30, top + 0.38, 0.15),
            (0.40, top + 0.62, 0.12),
            (0.72, top + 0.76, 0.12),
            (0.80, top + 0.98, 0.14),
            (0.70, top + 1.16, 0.14),
            (0.30, top + 1.27, 0.3),
            (0.0, top + 1.29, 0.0),
        ],
        56,
    );
    let size = radius * 0.17;
    let letters = flat(label(text.0, text.1, size, size * 0.17, 0.035))
        .moved(0.0, top - 0.008, (radius + 0.2) / 2.0)
        .turned_y(turn);
    let sole = turned(
        &[
            (0.0, 0.0, 0.0),
            (radius - 0.14, 0.0, 0.03),
            (radius - 0.12, foot, 0.03),
            (0.0, foot, 0.0),
        ],
        48,
    );
    [body, knob, letters, sole]
}

/// A steel disc in a leather cover: a side strip, a lid and a base, with hand stitches in the lid.
fn covered_weight(radius: f32, high: f32, seed: u64) -> [Shape; 3] {
    let lid = 0.2;
    let shift = seed as f32 * 7.0;
    let soft = move |p: Vec3| {
        let out = Vec3::new(p.x, 0.0, p.z).normalize_or_zero();
        p + out * 0.02 * noise(p * 0.9 + shift)
            + Vec3::Y * 0.012 * noise(p * 0.8 + shift + 5.0) * ramp(0.2, 0.8, p.y)
    };
    let side = turned(
        &[
            (0.0, 0.0, 0.0),
            (radius - 0.03, 0.0, 0.05),
            (radius - 0.03, lid - 0.01, 0.05),
            (radius - 0.13, lid + 0.01, 0.0),
            (radius - 0.09, high / 2.0, 0.0),
            (radius - 0.13, high - lid - 0.01, 0.0),
            (radius - 0.13, high - 0.05, 0.0),
            (0.0, high - 0.05, 0.0),
        ],
        60,
    )
    .bent(soft);
    // A line runs around the lid, and the stitches lie in it.
    let line = radius - 0.30;
    let mut top = turned(
        &[
            (0.0, high - lid, 0.0),
            (radius - 0.02, high - lid, 0.05),
            (radius, high - lid / 2.0, 0.07),
            (radius - 0.03, high, 0.06),
            (line + 0.055, high, 0.0),
            (line + 0.030, high - 0.022, 0.0),
            (line - 0.030, high - 0.022, 0.0),
            (line - 0.055, high, 0.0),
            (radius * 0.5, high + 0.03, 0.0),
            (0.0, high + 0.04, 0.0),
        ],
        60,
    );
    top = top.bent(soft);
    let count = (TAU * line / 0.42).round() as usize;
    let mut rng = Rng::new(seed);
    let stitches = Shape::join((0..count).map(|i| {
        let a = 360.0 * i as f32 / count as f32;
        // Each stitch lies a little across the line and dives into its holes.
        let lean = 0.028 + 0.006 * rng.signed();
        let path: Vec<Vec3> = (0..=6)
            .map(|k| {
                let t = k as f32 / 6.0;
                let up = 0.034 * (1.0 - (2.0 * t - 1.0).powi(4)) - 0.022;
                Vec3::new((t - 0.5) * 0.37, high + up, line + (t - 0.5) * lean)
            })
            .collect();
        Shape::hair(&path, 6, 0.036, 0.036, rng.unit()).turned_y(a)
    }))
    .bent(soft);
    [side, top, stitches]
}

/// Four weights: two of cast iron and two with a leather cover.
///
/// They stand on the bench. The origin is the middle of the group, at the lower face.
pub fn pattern_weights() -> ToolModel {
    let iron = Surface::paint(Color::srgb(0.10, 0.105, 0.115))
        .roughness(0.5)
        .relief(1.3)
        .gloss(0.15)
        .age(0.5);
    let brass = Surface::brass().around(Vec3::Y).age(0.45);
    let felt =
        Surface::leather(Color::srgb(0.56, 0.36, 0.20), Color::srgb(0.30, 0.17, 0.09)).scale(0.6);
    let thread = Surface::fibre(Color::srgb(0.86, 0.79, 0.64)).relief(0.8);
    let hide = |r: f32, g: f32, b: f32| {
        Surface::leather(Color::srgb(r, g, b), Color::srgb(r * 0.5, g * 0.42, b * 0.36))
            .scale(0.8)
            .age(0.4)
    };
    let mut model = ToolModel::default();
    for (at, size, name, turn, seed) in [
        (Vec3::new(-6.3, 0.0, 0.7), (3.1, 2.7), ("600", "G"), 12.0, 1.0),
        (Vec3::new(5.4, 0.0, 1.5), (2.3, 2.2), ("300", "G"), -20.0, 4.0),
    ] {
        let [body, knob, letters, sole] = cast_weight(size.0, size.1, name, turn);
        let to = |s: Shape| s.moved(at.x, at.y, at.z);
        model = model
            .part("iron", iron.seed(seed), to(body))
            .part("knob", brass.centred(at).seed(seed + 1.0), to(knob))
            .part("letters", iron.seed(seed + 2.0), to(letters))
            .part("sole", felt.seed(seed + 3.0), to(sole));
    }
    for (at, size, color, seed) in [
        (Vec3::new(0.1, 0.0, -1.6), (2.7, 2.5), hide(0.42, 0.24, 0.14), 3),
        (Vec3::new(1.4, 0.0, 3.6), (1.9, 2.0), hide(0.30, 0.16, 0.10), 8),
    ] {
        let [side, lid, stitches] = covered_weight(size.0, size.1, seed);
        let to = |s: Shape| s.moved(at.x, at.y, at.z);
        model = model
            .part("cover", color.seed(seed as f32), to(side))
            .part("lid", color.seed(seed as f32 + 0.5), to(lid))
            .part("stitches", thread.seed(seed as f32), to(stitches));
    }
    model
        .view("iron", Vec3::new(-6.3, 2.0, 0.7), Vec3::new(-0.1, 0.9, 1.0), 9.0)
        .view("cover", Vec3::new(0.5, 1.6, 0.6), Vec3::new(0.2, 0.75, 1.0), 9.5)
        .view("stitches", Vec3::new(1.4, 2.0, 4.8), Vec3::new(0.2, 0.7, 1.0), 3.4)
}

// ---------------------------------------------------------------- silver pen

/// A pen with silver ink. Its cap is on the rear end.
///
/// The origin is the writing tip.
pub fn silver_pen() -> ToolModel {
    const BARREL: f32 = 0.44;
    let tip = turned(
        &[
            (0.0, 0.0, 0.0),
            (0.028, 0.006, 0.015),
            (0.042, 0.05, 0.01),
            (0.05, 0.24, 0.0),
            (0.10, 0.27, 0.01),
            (0.125, 0.52, 0.0),
            (0.0, 0.52, 0.0),
        ],
        40,
    );
    let cone = turned(
        &[
            (0.0, 0.48, 0.0),
            (0.15, 0.48, 0.02),
            (0.30, 1.30, 0.15),
            (0.36, 1.62, 0.03),
            (0.36, 1.72, 0.0),
            (0.0, 1.72, 0.0),
        ],
        56,
    );
    // The soft grip has small rings.
    let mut rings =
        vec![(0.0, 1.70, 0.0), (0.37, 1.70, 0.02), (0.395, 1.76, 0.02), (0.395, 1.98, 0.02)];
    for i in 0..9 {
        let y = 2.0 + 0.24 * i as f32;
        rings.extend([
            (0.375, y, 0.0),
            (0.375, y + 0.05, 0.0),
            (0.395, y + 0.07, 0.0),
            (0.405, y + 0.10, 0.0),
            (0.405, y + 0.19, 0.0),
            (0.395, y + 0.22, 0.0),
        ]);
    }
    rings.extend([(0.385, 4.2, 0.02), (0.385, 4.42, 0.0), (0.0, 4.42, 0.0)]);
    let grip = turned(&rings, 48);
    let barrel = turned(
        &[
            (0.0, 4.36, 0.0),
            (0.42, 4.36, 0.02),
            (BARREL, 4.42, 0.02),
            (BARREL, 9.9, 0.03),
            (0.39, 9.95, 0.0),
            (0.37, 12.6, 0.0),
            (0.0, 12.6, 0.0),
        ],
        64,
    );
    let print = {
        // The letters follow the round barrel. They read from the tip to the cap.
        let line = text::raised("SILVER", 0.36, 0.045, 0.001).and(flat_marks(
            &[
                (Vec2::new(-1.75, 0.0), Vec2::new(0.35, 0.02), 0.0),
                (Vec2::new(1.75, 0.0), Vec2::new(0.35, 0.02), 0.0),
            ],
            0.001,
        ));
        printed(&line, 0.09).turned_z(90.0).moved(0.0, 7.1, 0.0).bent(|p| {
            let (a, r) = (p.x / BARREL, BARREL + 0.0012 + p.z);
            Vec3::new(r * a.sin(), p.y, r * a.cos())
        })
    };

    // The cap is open at its lower end and has a clip from one bent strip.
    let (low, high) = (10.05, 14.4);
    let cap = Shape::lathe(
        &round_each(
            &[
                (Vec2::new(0.40, low), 0.0),
                (Vec2::new(0.49, low), 0.02),
                (Vec2::new(0.505, low + 0.06), 0.02),
                (Vec2::new(0.505, low + 0.36), 0.02),
                (Vec2::new(0.485, low + 0.40), 0.01),
                (Vec2::new(0.47, high - 0.35), 0.1),
                (Vec2::new(0.42, high - 0.05), 0.08),
                (Vec2::new(0.30, high), 0.03),
                (Vec2::new(0.27, high - 0.05), 0.02),
                (Vec2::new(0.0, high - 0.05), 0.0),
                (Vec2::new(0.0, high - 0.5), 0.0),
                (Vec2::new(0.40, high - 0.5), 0.0),
            ],
            4,
        ),
        64,
    );
    let clip = {
        let path = smooth(
            &[
                (0.40, 13.62),
                (0.58, 13.72),
                (0.70, 13.60),
                (0.70, 13.2),
                (0.665, 12.2),
                (0.625, 11.3),
                (0.575, 10.95),
                (0.62, 10.72),
                (0.70, 10.60),
            ]
            .map(Vec2::from),
            6,
            false,
        );
        let path: Vec<Vec3> = path.iter().map(|p| Vec3::new(0.0, p.y, p.x)).collect();
        // The strip is wide across the pen, along X.
        Shape::bar(&path, |t| {
            let wide = 0.30 - 0.10 * ramp(0.3, 1.0, t);
            rounded_rect(Vec2::ZERO, Vec2::new(wide, 0.075), 0.03, 3)
        })
    };
    let silver = Surface::steel()
        .colors(Color::srgb(0.70, 0.71, 0.73), Color::srgb(0.42, 0.41, 0.40))
        .around(Vec3::Y)
        .roughness(0.34)
        .relief(0.2)
        .age(0.3);
    let dark = Surface::plastic(Color::srgb(0.10, 0.10, 0.115)).age(0.35);
    settled(
        ToolModel::default()
            .part("tip", Surface::polished_steel().around(Vec3::Y).age(0.2).seed(1.0), tip)
            .part("cone", Surface::chrome().around(Vec3::Y).roughness(0.18).seed(2.0), cone)
            .part("grip", Surface::rubber(Color::srgb(0.085, 0.085, 0.095)).seed(3.0), grip)
            .part("barrel", silver.seed(4.0), barrel)
            .part("print", Surface::ink().age(0.2), print)
            .part("cap", dark.gloss(0.3).roughness(0.35).seed(5.0), cap)
            .part("clip", Surface::chrome().along(Vec3::Y).roughness(0.16).age(0.3).seed(6.0), clip)
            .view("tip", Vec3::new(0.0, 1.6, 0.0), Vec3::new(0.35, 0.35, 1.0), 4.6)
            .view("print", Vec3::new(0.0, 7.0, 0.2), Vec3::new(-0.3, 0.2, 1.0), 5.5)
            .view("cap", Vec3::new(0.0, 12.3, 0.2), Vec3::new(0.7, 0.4, 0.8), 6.5),
        // The print looks up, and the clip does not touch the bench.
        crate::tools::striking::lying(0.0),
    )
}
