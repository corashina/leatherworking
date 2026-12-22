//! Things for stitching by hand: horse, needles, wax and hammer. All sizes are in cm.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use bevy::color::Color;
use bevy::math::{Quat, Vec2, Vec3};
use bevy::transform::components::Transform;

use crate::iso::{line_distance, soft_cut};
use crate::model::{Joint, Motion, ToolModel};
use crate::noise::{fbm, noise};
use crate::outline::{Outline, arc, circle, round_each, rounded_rect, slot};
use crate::shape::{Mark, Shape, smooth_path};
use crate::surface::Surface;
use crate::text;
use crate::tools::cutting::{no_wear, part, points, soft_step, solid};
use crate::tools::edge::{curve, turned_corners};
use crate::tools::later::kit::settled;
use crate::tools::striking::lying;

// ---------------------------------------------------------------- stitching horse

/// The top of the seat board.
const SEAT: f32 = 50.0;
/// The top of the jaws, without the leather.
const JAW_TOP: f32 = 88.0;
/// The middle of the jaws. The person sits at the -X side of them.
const JAW_X: f32 = 25.0;
/// The strap goes through the jaws at this height.
const STRAP: f32 = 67.0;
/// The bolt of the moving jaw, as (y, z).
const JAW_BOLT: Vec2 = Vec2::new(54.0, 2.2);
/// The bolt of the treadle, as (x, y).
const TREADLE_BOLT: Vec2 = Vec2::new(-41.3, 8.0);
/// The strap goes down at this z.
const DROP: f32 = -7.65;

/// The inner face of the jaw on the +Z side. The jaws are far from each other below the leather,
/// so there is space for the work.
fn jaw_inner(y: f32) -> f32 {
    curve(
        &[
            (50.0, 0.9),
            (56.0, 1.1),
            (62.0, 2.5),
            (67.5, 3.5),
            (73.0, 2.8),
            (81.0, 0.42),
            (88.0, 0.42),
        ],
        y,
    )
}

fn jaw_outer(y: f32) -> f32 {
    jaw_inner(y) + 2.6 - 1.1 * soft_step(57.0, 81.0, y)
}

/// An outline of (z, y) points becomes a board across X. It gets narrower to the top.
fn across_jaw(outline: Vec<Vec2>, half: f32, bevel: f32) -> Shape {
    Shape::extrude_steps(&Outline::new(outline), 2.0 * half, bevel, 3)
        .turned_y(-90.0)
        .moved(half, 0.0, 0.0)
        .bent(|p| Vec3::new(p.x * (1.0 - 0.34 * (p.y - SEAT) / (JAW_TOP - SEAT)), p.y, p.z))
}

/// The jaw on the +Z side, its leather and the tacks of the leather. The middle is at x = 0.
fn horse_jaw(seed: f32) -> (Shape, Shape, Shape) {
    let low = SEAT + 0.35;
    let at = |i: usize| low + (JAW_TOP - low) * i as f32 / 40.0;
    let mut side: Vec<Vec2> = (0..=40).map(|i| Vec2::new(jaw_inner(at(i)), at(i))).collect();
    side.extend((0..=40).rev().map(|i| Vec2::new(jaw_outer(at(i)), at(i))));
    let wood = across_jaw(side, 7.15, 0.22)
        .bent(|p| p + Vec3::new(1.0, 0.0, 1.0) * 0.03 * fbm(p * 0.35 + seed, 2));

    // One piece of leather covers the inner face, goes over the top and ends on the outer face.
    let (inner, outer, thick) = (jaw_inner(JAW_TOP), jaw_outer(JAW_TOP), 0.34);
    let strip = [
        (inner - thick, 80.9, 0.06),
        (inner - thick, JAW_TOP + thick, 0.32),
        (outer + thick, JAW_TOP + thick, 0.32),
        (outer + thick, 85.3, 0.06),
        (outer - 0.05, 85.3, 0.0),
        (outer - 0.05, JAW_TOP - 0.05, 0.0),
        (inner + 0.05, JAW_TOP - 0.05, 0.0),
        (inner + 0.05, 80.9, 0.0),
    ]
    .map(|(z, y, r)| (Vec2::new(z, y), r));
    let leather = across_jaw(round_each(&strip, 5), 7.3, 0.07)
        .bent(|p| p + Vec3::new(0.05, 0.03, 0.0) * fbm(p * 0.9 + seed, 3));
    let tacks = Shape::join(
        (0..5).map(|i| tack().moved(-3.8 + 1.9 * i as f32, 86.0, outer + thick - 0.02)),
    );
    (wood, leather, tacks)
}

/// The head of a brass upholstery tack. It looks to +Z.
fn tack() -> Shape {
    Shape::lathe(&points([(0.0, 0.0), (0.42, 0.0), (0.37, 0.13), (0.21, 0.21), (0.0, 0.235)]), 14)
        .turned_x(90.0)
}

/// A flat strap along a path. Its wide side is along X.
fn strap(path: &[Vec3], half: f32) -> Shape {
    Shape::bar(path, |_| rounded_rect(Vec2::ZERO, Vec2::new(2.0 * half, 0.34), 0.08, 2))
}

/// A square leg from the floor to the seat board, for one corner: `x` and `z` are 1 or -1.
fn leg(x: f32, z: f32) -> Shape {
    let heights = [0.0, 0.25, 0.6, 12.0, 24.0, 36.0, 45.95];
    let rings: Vec<Vec<Vec3>> = heights
        .iter()
        .map(|&y| {
            let at = leg_middle(y) * Vec2::new(x, z);
            // The foot is thinner, and its lower edge is round.
            let size = 3.3 + 1.5 * y / 46.0 - 0.45 * (1.0 - y / 0.6).max(0.0).powi(2);
            rounded_rect(at, Vec2::splat(size), 0.45, 4)
                .iter()
                .map(|p| Vec3::new(p.x, y, p.y))
                .collect()
        })
        .collect();
    Shape::loft(&rings)
}

/// The middle of the leg at +X and +Z.
fn leg_middle(y: f32) -> Vec2 {
    Vec2::new(44.0, 15.0) - Vec2::new(6.0, 7.0) * y / 46.0
}

/// A bolt head with a washer. It looks to +Y and stands on y = 0.
fn bolt_head(turn: f32) -> Shape {
    let washer = [(0.0, 0.0), (0.92, 0.0), (0.95, 0.03), (0.95, 0.13), (0.92, 0.16), (0.0, 0.16)];
    let hex = [(0.0, 0.14), (0.6, 0.14), (0.62, 0.17), (0.62, 0.48), (0.55, 0.56), (0.0, 0.58)];
    Shape::lathe(&points(washer), 48).and(Shape::lathe(&points(hex), 6).turned_y(turn))
}

/// The soft leather seat. It stands on y = 0.
fn seat_pad() -> Shape {
    let size = Vec2::new(41.0, 21.5);
    let levels = [
        (0.25, 0.0),
        (0.02, 0.15),
        (0.0, 0.8),
        (0.1, 1.3),
        (0.45, 1.8),
        (1.1, 2.3),
        (2.2, 2.75),
        (3.8, 3.1),
        (5.8, 3.32),
        (8.0, 3.42),
        (9.8, 3.45),
    ];
    let rings: Vec<Vec<Vec3>> = levels
        .iter()
        .map(|&(inward, y)| {
            let round = f32::max(2.6 - 0.24 * inward, 0.3);
            let corners = rounded_rect(Vec2::ZERO, size - 2.0 * inward, round, 5);
            // More points on the straight sides, for the folds.
            let n = corners.len();
            (0..n)
                .flat_map(|i| {
                    let (a, b) = (corners[i], corners[(i + 1) % n]);
                    let parts = if i % 6 == 5 { 12 } else { 1 };
                    (0..parts).map(move |k| a.lerp(b, k as f32 / parts as f32))
                })
                .map(|p| Vec3::new(p.x, y, p.y))
                .collect()
        })
        .collect();
    // A person sat here for years: the middle is lower.
    Shape::loft(&rings).bent(|p| {
        let used = (-((p.x + 3.0) / 11.0).powi(2) - (p.z / 7.0).powi(2)).exp();
        let up = soft_step(0.8, 2.6, p.y);
        Vec3::new(p.x, p.y - up * (0.75 * used - 0.12 * fbm(p * 0.25, 3)), p.z)
    })
}

/// A bench with jaws for large work. It stands on the floor. The person sits on it and closes the
/// jaws with one foot. The origin is the middle between its feet. Its total height is 88.3 cm.
pub fn stitching_horse() -> ToolModel {
    let oak = Surface::oak().along(Vec3::X).gloss(0.2).age(0.6);
    let beech = Surface::beech().along(Vec3::Y).gloss(0.25).age(0.5);
    let steel = Surface::dark_steel().age(0.5);
    let brass = Surface::brass().age(0.5);
    let brown = Surface::leather(Color::srgb(0.36, 0.19, 0.10), Color::srgb(0.16, 0.08, 0.045))
        .roughness(0.42);
    let strap_leather =
        Surface::leather(Color::srgb(0.56, 0.35, 0.19), Color::srgb(0.30, 0.17, 0.09));

    // ---- seat board. The strap goes through its slot.
    let seat = Outline::new(rounded_rect(Vec2::ZERO, Vec2::new(100.0, 24.0), 3.0, 8))
        .with_hole(slot(Vec2::new(JAW_X - 1.4, -DROP), Vec2::new(JAW_X + 1.4, -DROP), 0.75, 8));
    let seat =
        Shape::extrude_steps(&seat, 4.0, 0.45, 5).turned_x(-90.0).moved(0.0, SEAT - 4.0, 0.0);

    let mut legs = Shape::default();
    let mut tenons = Shape::default();
    let mut wedges = Shape::default();
    for (i, (x, z)) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)].into_iter().enumerate()
    {
        legs.add(leg(x, z));
        // The round end of each leg comes through the seat. A wedge holds it.
        let at = leg_middle(SEAT) * Vec2::new(x, z);
        let turn = 90.0 + 7.0 * i as f32;
        let end = [(0.0, -1.0, 0.0), (1.55, -1.0, 0.0), (1.55, 0.07, 0.05), (0.0, 0.09, 0.0)];
        tenons.add(turned_corners(&end, 40).moved(at.x, SEAT, at.y));
        wedges.add(Shape::block(Vec3::new(3.0, 0.3, 0.26), 0.03).turned_y(turn).moved(
            at.x,
            SEAT - 0.03,
            at.y,
        ));
    }
    let battens = Shape::join(
        [38.0, -38.0]
            .map(|x| Shape::block(Vec3::new(7.0, 3.6, 22.0), 0.35).moved(x, SEAT - 5.75, 0.0)),
    );
    let corner = leg_middle(21.0);
    let ends =
        Shape::join([corner.x, -corner.x].map(|x| {
            Shape::block(Vec3::new(2.6, 4.4, 2.0 * corner.y - 1.5), 0.3).moved(x, 21.0, 0.0)
        }));
    let long = Shape::block(Vec3::new(2.0 * corner.x - 1.6, 3.6, 2.6), 0.3).moved(0.0, 21.0, 0.0);

    // ---- seat cover
    let pad_x = -12.5;
    let pad = seat_pad().moved(pad_x, SEAT, 0.0);
    let mut nails = Shape::default();
    for (count, along, side) in [(13, Vec3::X * 18.6, Vec3::Z), (6, Vec3::Z * 8.6, Vec3::X)] {
        for sign in [1.0, -1.0] {
            let out = side * sign;
            let far = if side == Vec3::Z { 10.73 } else { 20.48 };
            nails.add(Shape::join((0..count).map(|i| {
                let t = 2.0 * i as f32 / (count - 1) as f32 - 1.0;
                let at = Vec3::new(pad_x, SEAT + 0.5, 0.0) + along * t + out * far;
                tack().turned(Quat::from_rotation_arc(Vec3::Z, out)).moved(at.x, at.y, at.z)
            })));
        }
    }

    // ---- the two cheeks hold the jaws at their lower ends
    let cheek: Vec<_> = [
        (-6.2, SEAT, 0.0),
        (6.2, SEAT, 0.0),
        (6.2, SEAT + 5.5, 2.0),
        (4.4, SEAT + 9.0, 2.0),
        (-4.4, SEAT + 9.0, 2.0),
        (-6.2, SEAT + 5.5, 2.0),
    ]
    .map(|(z, y, r)| (Vec2::new(z, y), r))
    .to_vec();
    let cheek = Shape::extrude(&Outline::new(round_each(&cheek, 6)), 2.2, 0.25).turned_y(-90.0);
    let cheeks =
        cheek.clone().moved(JAW_X + 9.45, 0.0, 0.0).and(cheek.moved(JAW_X - 7.25, 0.0, 0.0));
    let mut bolts = Shape::default();
    for (i, (y, z)) in
        [(JAW_BOLT.x, JAW_BOLT.y), (52.6, -2.2), (56.4, -2.4)].into_iter().enumerate()
    {
        let head = bolt_head(17.0 * i as f32);
        bolts.add(head.clone().turned_z(-90.0).moved(JAW_X + 9.42, y, z));
        bolts.add(head.turned_z(90.0).moved(JAW_X - 9.42, y, z));
    }

    // ---- jaws
    let put = |s: Shape| s.moved(JAW_X, 0.0, 0.0);
    let back = |s: Shape| s.turned_y(180.0).moved(JAW_X, 0.0, 0.0);
    let (fixed_wood, fixed_leather, fixed_tacks) = horse_jaw(2.0);
    let (wood, leather, tacks) = horse_jaw(9.0);
    let face = jaw_outer(STRAP);
    // A brass plate protects the wood where the strap goes through.
    let plate = Outline::new(rounded_rect(Vec2::ZERO, Vec2::new(5.2, 2.0), 0.4, 5))
        .with_hole(rounded_rect(Vec2::ZERO, Vec2::new(3.3, 0.62), 0.2, 4));
    let screws = Shape::join([-2.1, 2.1].map(|x| {
        tack().placed(Transform {
            translation: Vec3::new(x, 0.0, 0.14),
            scale: Vec3::new(0.45, 0.45, 0.3),
            ..Default::default()
        })
    }));
    let plate = Shape::extrude(&plate, 0.16, 0.05).and(screws).moved(0.0, STRAP, face - 0.02);

    // ---- strap. The part in the moving jaw ends around a wooden pin.
    let pin_z = face + 0.95;
    let mut line = vec![Vec3::new(JAW_X, STRAP, -(face - 0.5))];
    line.extend([-0.5, 0.5].map(|k| Vec3::new(JAW_X, STRAP, k * jaw_inner(STRAP))));
    line.push(Vec3::new(JAW_X, STRAP, face + 0.1));
    let jaw_strap = strap(&loop_around(line, pin_z), 1.4);
    let toggle = turned_corners(
        &[(0.0, -3.1, 0.0), (0.62, -3.1, 0.2), (0.74, 0.0, 0.0), (0.62, 3.1, 0.2), (0.0, 3.1, 0.0)],
        32,
    )
    .turned_z(90.0)
    .moved(JAW_X, STRAP, pin_z);

    // The fixed part goes over a roller and down through the seat.
    let roller_z = DROP + 0.72;
    let roller_y = STRAP - 0.72;
    let mut line = vec![
        Vec3::new(JAW_X, STRAP, -(face - 1.6)),
        Vec3::new(JAW_X, STRAP, -(face - 0.4)),
        Vec3::new(JAW_X, STRAP, roller_z + 0.3),
    ];
    line.extend(
        arc(Vec2::new(roller_z, roller_y), 0.72, FRAC_PI_2, PI, 9)
            .iter()
            .map(|p| Vec3::new(JAW_X, p.y, p.x)),
    );
    line.extend([64.0, 60.0, 55.0, 50.0, 45.5, 41.0].map(|y| Vec3::new(JAW_X, y, DROP)));
    let top_strap = strap(&line, 1.4);
    let roller = turned_corners(
        &[(0.0, -1.75, 0.0), (0.54, -1.75, 0.04), (0.54, 1.75, 0.04), (0.0, 1.75, 0.0)],
        36,
    )
    .turned_z(90.0)
    .moved(JAW_X, roller_y, roller_z);
    let ear = Outline::new(slot(
        Vec2::new(roller_z, roller_y),
        Vec2::new(roller_z + 0.9, roller_y),
        0.62,
        10,
    ));
    let ear = Shape::extrude(&ear, 0.22, 0.04).turned_y(-90.0);
    let ears = ear.clone().moved(JAW_X + 2.05, 0.0, 0.0).and(ear.moved(JAW_X - 1.83, 0.0, 0.0));
    let ends_of_pin = Shape::join([1.0f32, -1.0].map(|s| {
        Shape::ball(Vec3::new(0.2, 0.32, 0.32), 16).moved(JAW_X + 2.06 * s, roller_y, roller_z)
    }));

    // ---- treadle
    let lever = Shape::block(Vec3::new(76.6, 3.2, 3.2), 0.35).moved(-5.2, TREADLE_BOLT.y, 0.0);
    let pedal = Outline::new(rounded_rect(Vec2::ZERO, Vec2::new(15.0, 25.0), 1.6, 6))
        .with_hole(slot(Vec2::new(-1.4, -DROP - 0.3), Vec2::new(1.4, -DROP - 0.3), 0.4, 6));
    let pedal_y = TREADLE_BOLT.y + 1.6;
    let pedal = Shape::extrude(&pedal, 1.8, 0.3).turned_x(-90.0).moved(JAW_X, pedal_y, 0.0).marked(
        // Shoes made the top dirty.
        |p, m| Mark { dirt: m.dirt.max(0.35 * f32::from(p.y > pedal_y + 1.7)), ..m },
    );
    let pedal_screws = Shape::join(
        [-5.0f32, 5.0].map(|x| tack().turned_x(-90.0).moved(JAW_X + x, pedal_y + 1.72, 0.0)),
    );
    let low_z = DROP + 0.35;
    let low_strap =
        strap(&[47.5, 40.0, 30.0, 20.0, 12.0, 8.9].map(|y| Vec3::new(JAW_X, y, low_z)), 1.25);
    let stop = turned_corners(
        &[(0.0, -2.3, 0.0), (0.34, -2.3, 0.08), (0.34, 2.3, 0.08), (0.0, 2.3, 0.0)],
        24,
    )
    .turned_z(90.0)
    .moved(JAW_X, pedal_y - 0.33, low_z);
    let hanger = Outline::new(slot(TREADLE_BOLT, Vec2::new(TREADLE_BOLT.x, 19.6), 1.15, 12));
    let hanger = Shape::extrude(&hanger, 0.3, 0.06);
    let hangers = hanger.clone().moved(0.0, 0.0, 1.62).and(hanger.moved(0.0, 0.0, -1.92));
    let mut hanger_bolts = Shape::default();
    for s in [1.0f32, -1.0] {
        let head = bolt_head(11.0).turned_x(90.0 * s);
        hanger_bolts.add(head.moved(TREADLE_BOLT.x, TREADLE_BOLT.y, 1.9 * s));
    }
    // The hanger plates are next to a small block below the end stretcher.
    let hanger_block =
        Shape::block(Vec3::new(2.4, 5.6, 3.24), 0.15).moved(TREADLE_BOLT.x, 16.4, 0.0);

    ToolModel::default()
        .part("seat", oak.seed(1.3), seat)
        .part("legs", oak.along(Vec3::Y).seed(2.1), legs)
        .part("tenons", oak.along(Vec3::Y).seed(3.4), tenons)
        .part("wedges", Surface::walnut().along(Vec3::X).seed(0.4), wedges)
        .part("battens", oak.along(Vec3::Z).seed(4.2), battens)
        .part("end_stretchers", oak.along(Vec3::Z).seed(5.7), ends)
        .part("long_stretcher", oak.seed(6.3), long)
        .part("pad", brown.seed(1.0), pad)
        .part("nails", brass.seed(2.0), nails)
        .part("cheeks", beech.seed(1.9), cheeks)
        .part("bolts", steel.seed(1.0), bolts)
        .part("fixed_jaw", beech.seed(2.8), back(fixed_wood))
        .part("fixed_leather", brown.seed(3.0), back(fixed_leather))
        .part("fixed_tacks", brass.seed(3.0), back(fixed_tacks))
        .part("fixed_plate", brass.seed(4.0), back(plate.clone()))
        .part("strap", strap_leather.seed(1.0), top_strap)
        .part("roller", Surface::steel().around(Vec3::X).seed(2.0), roller)
        .part("roller_holder", steel.seed(3.0), ears.and(ends_of_pin))
        .part("hangers", steel.seed(4.0), hangers.and(hanger_bolts))
        .part("hanger_block", oak.along(Vec3::Y).seed(8.0), hanger_block)
        .joint(Joint {
            name: "jaw",
            origin: Vec3::new(JAW_X, JAW_BOLT.x, JAW_BOLT.y),
            axis: Vec3::X,
            motion: Motion::Turn,
            range: (0.0, 8.0),
            start: 2.0,
            parts: vec![
                part("jaw", beech.seed(7.1), put(wood)),
                part("jaw_leather", brown.seed(5.0), put(leather)),
                part("jaw_tacks", brass.seed(5.0), put(tacks)),
                part("jaw_plate", brass.seed(6.0), put(plate)),
                part("jaw_strap", strap_leather.seed(2.0), jaw_strap),
                part("toggle", Surface::walnut().along(Vec3::X).seed(3.0), toggle),
            ],
        })
        .joint(Joint {
            name: "treadle",
            origin: TREADLE_BOLT.extend(0.0),
            axis: Vec3::NEG_Z,
            motion: Motion::Turn,
            range: (0.0, 4.0),
            start: 3.0,
            parts: vec![
                part("lever", oak.seed(7.7), lever),
                part("pedal", oak.along(Vec3::Z).seed(9.1).age(0.9), pedal),
                part("pedal_screws", Surface::steel().age(0.7), pedal_screws),
            ],
        })
        .joint(Joint {
            // It goes down with the treadle: 66.3 * sin(angle of the treadle).
            name: "strap",
            origin: Vec3::ZERO,
            axis: Vec3::NEG_Y,
            motion: Motion::Slide,
            range: (0.0, 4.7),
            start: 66.3 * 3f32.to_radians().sin(),
            parts: vec![
                part("low_strap", strap_leather.seed(3.0), low_strap),
                part("strap_pin", Surface::steel().around(Vec3::X), stop),
            ],
        })
        .view("jaws", Vec3::new(JAW_X, 78.0, 0.0), Vec3::new(-0.75, 0.35, 1.0), 40.0)
        .view("strap", Vec3::new(JAW_X, 62.0, -4.0), Vec3::new(-0.6, 0.35, -1.0), 38.0)
        .view("treadle", Vec3::new(18.0, 14.0, 0.0), Vec3::new(-0.5, 0.45, -1.0), 62.0)
        .view("seat", Vec3::new(-10.0, 50.0, 0.0), Vec3::new(-0.4, 0.8, 1.0), 66.0)
}

/// Adds a round loop around the pin at `z` to the end of a strap line.
fn loop_around(mut line: Vec<Vec3>, z: f32) -> Vec<Vec3> {
    line.extend((1..=20).map(|i| {
        // The strap comes in at the height of the pin, so it goes up first.
        let a = PI - 0.25 - (TAU - 0.5) * i as f32 / 20.0;
        let grow = 0.96 + 0.02 * i as f32 / 20.0;
        Vec3::new(JAW_X, STRAP + grow * a.sin(), z + grow * a.cos())
    }));
    line
}

// ---------------------------------------------------------------- needles

/// A round needle with an eye. The tip is at the origin, and the eye is at the top along Z.
struct Needle {
    length: f32,
    radius: f32,
    /// The length of the point with three sides.
    point: f32,
    /// The lower and the upper end of the eye, and half of its width.
    eye: (f32, f32, f32),
    /// The number of rings of the shank. A curve needs many.
    rows: usize,
    /// The size of the cells of the head.
    cell: f32,
}

impl Needle {
    fn shape(&self) -> Shape {
        let r = self.radius;
        let join = self.eye.0 - 5.0 * r;
        // ---- point and shank
        let mut heights: Vec<f32> =
            (0..=26).map(|i| self.point * 1.35 * (i as f32 / 26.0).powf(1.5)).collect();
        heights.extend((1..=self.rows).map(|i| {
            let from = self.point * 1.35;
            from + (join + 0.6 * r - from) * i as f32 / self.rows as f32
        }));
        let rings: Vec<Vec<Vec3>> = heights
            .iter()
            .map(|&y| {
                let t = (y / self.point).min(1.0);
                let size = r * (0.05 + 0.95 * (1.0 - (1.0 - t).powf(1.7)));
                let sharp = 1.0 - soft_step(0.75 * self.point, 1.35 * self.point, y);
                (0..48)
                    .map(|i| {
                        let a = TAU * i as f32 / 48.0;
                        // Three flat faces. Their edges cut the leather.
                        let side = (a.rem_euclid(TAU / 3.0) - PI / 3.0).cos();
                        let flat = 0.5 / side * 1.28;
                        let k = size * (1.0 + (flat - 1.0) * sharp);
                        Vec3::new(k * a.sin(), y, k * a.cos())
                    })
                    .collect()
            })
            .collect();

        // ---- head: pressed flat, with a round groove on each side of the eye
        let (low, high, half) = self.eye;
        let thin = |y: f32| r * (0.998 - 0.24 * soft_step(join + r, low, y));
        let head = solid(
            Vec3::new(-1.6 * r, join - r, -1.4 * r),
            Vec3::new(1.6 * r, self.length + r, 1.4 * r),
            self.cell,
            |p| {
                let wide = r * (0.998 + 0.26 * soft_step(join + r, low, p.y));
                let end = ((p.y - (self.length - 3.0 * r)) / (3.0 * r)).max(0.0);
                let thick = thin(p.y.min(self.length));
                let body = (Vec3::new(p.x / wide, p.z / thick, end).length() - 1.0) * thick;
                let body = body.max(join - p.y);
                let flat = Vec3::new(p.x, p.y, 0.0);
                let hole = line_distance(flat, Vec3::Y * low, Vec3::Y * high, half);
                let out = soft_step(join + r, low - r, p.y)
                    * (1.0 - soft_step(high + 0.5 * r, self.length - 0.2 * r, p.y));
                let groove =
                    Vec2::new(p.x, p.z.abs() - thick - r + 0.72 * r * out).length() - 0.62 * r;
                soft_cut(soft_cut(body, groove, 0.3 * r), hole, 0.3 * r)
            },
        );
        no_wear(Shape::loft(&rings).and(head)).marked(|p, mut m| {
            // Old polish stays in the grooves.
            let deep = thin(p.y) - p.z.abs();
            m.dirt = 0.45
                * soft_step(0.12 * r, 0.45 * r, deep)
                * soft_step(join + 2.0 * r, low, p.y)
                * (1.0 - soft_step(0.4 * r, 0.65 * r, p.x.abs()));
            m
        })
    }
}

fn nickel() -> Surface {
    Surface::chrome()
        .colors(Color::srgb(0.83, 0.815, 0.785), Color::srgb(0.30, 0.25, 0.20))
        .along(Vec3::Y)
        .roughness(0.12)
        .relief(0.2)
        .age(0.1)
}

/// The radius of the curve of the curved needle.
const CURVE: f32 = 3.0;

/// Curved needle, for places where a straight one cannot go. The tip is at the origin and looks
/// down. The needle turns around the point (3, 0, 0): then it follows its own curve.
pub fn curved_needle() -> ToolModel {
    let straight = Needle {
        length: 8.2,
        radius: 0.085,
        point: 1.1,
        eye: (7.55, 7.9, 0.042),
        rows: 46,
        cell: 0.012,
    };
    let curved = straight.shape().bent(|p| {
        let (r, a) = (CURVE - p.x, p.y / CURVE);
        Vec3::new(CURVE - r * a.cos(), r * a.sin(), p.z)
    });
    let end = |y: f32| {
        let a = y / CURVE;
        Vec3::new(CURVE - CURVE * a.cos(), CURVE * a.sin(), 0.0)
    };
    ToolModel::default()
        .part("needle", nickel().along(Vec3::X).seed(0.6), curved)
        .lies(Quat::from_rotation_x(-FRAC_PI_2))
        .view("eye", end(7.7), Vec3::new(0.3, 0.3, 1.0), 1.8)
        .view("tip", end(0.6), Vec3::new(-0.5, 0.2, 1.0), 2.2)
        .view("curve", Vec3::new(2.6, 1.6, 0.0), Vec3::new(0.25, 0.3, 1.0), 9.0)
}

/// Glover's needle: its point has three sides with sharp edges. The tip is at the origin.
pub fn glovers_needle() -> ToolModel {
    let needle = Needle {
        length: 4.8,
        radius: 0.048,
        point: 0.95,
        eye: (4.42, 4.64, 0.024),
        rows: 8,
        cell: 0.0068,
    };
    let model = ToolModel::default()
        .part("needle", nickel().seed(0.3), needle.shape())
        .view("point", Vec3::new(0.0, 0.5, 0.0), Vec3::new(0.7, 0.15, 1.0), 1.7)
        .view("eye", Vec3::new(0.0, 4.5, 0.0), Vec3::new(0.35, 0.25, 1.0), 1.1)
        .view("near", Vec3::new(0.0, 2.4, 0.0), Vec3::new(0.6, 0.2, 1.0), 8.0);
    settled(model, lying(0.0))
}

/// Flat needle for lace. Two thin leaves hold the lace, and two small teeth go into it.
/// The tip is at the origin. The wide side is along X.
pub fn lacing_needle() -> ToolModel {
    const SPLIT: f32 = 3.5;
    const END: f32 = 6.0;
    let half_wide = |y: f32| {
        curve(
            &[(0.0, 0.012), (0.08, 0.052), (0.35, 0.10), (1.6, 0.17), (3.0, 0.205), (END, 0.205)],
            y,
        )
    };
    // A flat bar from ring to ring. A row is (y, low z, high z).
    let flat = |rows: &[(f32, f32, f32)], wide: f32, round: f32| {
        let rings: Vec<Vec<Vec3>> = rows
            .iter()
            .map(|&(y, low, high)| {
                let size = Vec2::new(2.0 * half_wide(y) * wide, high - low);
                rounded_rect(Vec2::new(0.0, (low + high) / 2.0), size, round.min(size.y * 0.45), 4)
                    .iter()
                    .map(|p| Vec3::new(p.x, y, p.y))
                    .collect()
            })
            .collect();
        Shape::loft(&rings)
    };
    let steps = |a: f32, b: f32, n: usize| (0..=n).map(move |i| a + (b - a) * i as f32 / n as f32);
    let thick = |y: f32| curve(&[(0.0, 0.018), (0.5, 0.045), (2.0, 0.075), (SPLIT, 0.085)], y);
    let body: Vec<_> = std::iter::once((0.0, -0.012, 0.012))
        .chain(steps(0.02, 0.4, 8).map(|y| {
            let k = (y / 0.12).min(1.0).sqrt();
            (y, -thick(y) * k, thick(y) * k)
        }))
        .chain(steps(0.5, SPLIT, 14).map(|y| (y, -thick(y), thick(y))))
        .collect();
    // The leaves are springs. The upper one is shorter, and its end bends up.
    let lower: Vec<_> = steps(SPLIT - 0.02, END, 12).map(|y| (y, -0.085, -0.045)).collect();
    let upper: Vec<_> = steps(SPLIT - 0.02, END - 0.3, 18)
        .map(|y| {
            let up = 0.055 * soft_step(END - 0.75, END - 0.3, y).powi(2);
            (y, 0.045 + up, 0.085 + up)
        })
        .collect();
    let metal = flat(&body, 1.0, 0.05).and(flat(&lower, 1.0, 0.016)).and(flat(&upper, 0.98, 0.016));
    // The teeth are pushed out of the upper leaf, so each one leaves a hole.
    let mut holes = Shape::default();
    let mut teeth = Shape::default();
    for y in [4.35, 5.0] {
        let hole =
            [(-0.055, 0.0), (0.055, 0.0), (0.0, 0.17)].map(|(x, y)| (Vec2::new(x, y), 0.012));
        let hole = Outline::new(round_each(&hole, 3));
        holes.add(Shape::extrude(&hole, 0.004, 0.001).moved(0.0, y, 0.0825));
        let row = |t: f32| {
            let half = 0.05 * (1.0 - t) + 0.003;
            rounded_rect(Vec2::new(0.0, 0.0), Vec2::new(2.0 * half, 0.02), 0.004, 2)
                .iter()
                .map(|p| Vec3::new(p.x, y - 0.012 + p.y, 0.088 - 0.14 * t))
                .collect::<Vec<_>>()
        };
        teeth.add(Shape::loft(&[row(0.0), row(0.5), row(1.0)]));
    }

    // Flat lace: it is in the clip and then lies in a soft curve.
    let line = [
        (0.0, SPLIT + 0.12),
        (0.0, 4.6),
        (0.0, 5.7),
        (0.03, 6.6),
        (0.28, 8.2),
        (0.75, 9.9),
        (0.85, 11.6),
        (0.35, 13.2),
        (-0.35, 14.4),
    ];
    let lace_z = |y: f32| -0.002 - 0.038 * soft_step(END, END + 1.2, y);
    let line = line.map(|(x, y)| Vec3::new(x, y, lace_z(y)));
    let lace = Shape::bar(&smooth_path(&line, 7), |t| {
        // Cut with a knife: one side is a bit wider than the other.
        let half = 0.155 + 0.006 * (t * 41.0).sin();
        rounded_rect(Vec2::ZERO, Vec2::new(2.0 * half, 0.088), 0.028, 3)
    });
    let lace_surface =
        Surface::leather(Color::srgb(0.42, 0.21, 0.10), Color::srgb(0.19, 0.09, 0.045))
            .scale(0.45)
            .roughness(0.45)
            .gloss(0.15);
    let model = ToolModel::default()
        .part("needle", nickel().roughness(0.17).relief(0.4).age(0.25).seed(0.8), metal)
        .part("holes", Surface::ink(), holes)
        .part("teeth", nickel().seed(0.9), teeth)
        .part("lace", lace_surface.seed(0.4), lace)
        .view("clip", Vec3::new(0.0, 4.9, 0.0), Vec3::new(0.7, 0.35, 0.9), 3.4)
        .view("tip", Vec3::new(0.0, 0.9, 0.0), Vec3::new(0.5, 0.25, 1.0), 3.0)
        .view("holes", Vec3::new(0.0, 4.7, 0.0), Vec3::new(0.15, 0.1, 1.0), 2.6);
    settled(model, lying(0.0))
}

// ---------------------------------------------------------------- thread wax

/// A cut that the thread made at the edge of the wax: angle, depth, half width, and where it
/// starts as a part of the radius.
const CUTS: [(f32, f32, f32, f32); 12] = [
    (0.3, 0.34, 0.034, 0.45),
    (0.66, 0.12, 0.022, 0.7),
    (1.18, 0.4, 0.036, 0.3),
    (1.4, 0.2, 0.026, 0.62),
    (1.62, 0.1, 0.02, 0.75),
    (2.35, 0.24, 0.028, 0.55),
    (2.95, 0.09, 0.02, 0.78),
    (3.55, 0.36, 0.034, 0.38),
    (3.82, 0.15, 0.024, 0.66),
    (4.6, 0.28, 0.03, 0.5),
    (4.78, 0.11, 0.02, 0.74),
    (5.62, 0.18, 0.026, 0.6),
];
const CAKE_RADIUS: f32 = 2.55;

fn wax_cake(low: f32, high: f32) -> Shape {
    // More points at each cut.
    let mut angles: Vec<f32> = (0..56).map(|i| TAU * i as f32 / 56.0).collect();
    for (a, _, half, _) in CUTS {
        let w = half / CAKE_RADIUS;
        angles.retain(|b| (b - a).abs() > 1.6 * w);
        angles.extend([-1.4, -1.0, -0.5, 0.0, 0.5, 1.0, 1.4].map(|k| a + k * w));
    }
    angles.sort_by(f32::total_cmp);
    let r = CAKE_RADIUS;
    let mut outline = points([(0.0, low), (r - 0.12, low), (r - 0.03, low + 0.05), (r, low + 0.2)]);
    outline.extend([0.35, 0.55, 0.7, 0.82].map(|t| Vec2::new(r, low + (high - low) * t)));
    outline.extend(arc(Vec2::new(r - 0.22, high - 0.22), 0.22, 0.0, FRAC_PI_2, 6));
    outline.extend([0.85, 0.77, 0.69, 0.6, 0.5, 0.38, 0.22, 0.0].map(|t| Vec2::new(r * t, high)));
    let cut = |angle: f32, p: Vec2| -> f32 {
        // The thread goes over the edge, so the cut is deepest there.
        let down = soft_step(low + 0.5, high - 0.1, p.y);
        CUTS.iter()
            .map(|(a, depth, half, start)| {
                let across = ((angle - a) * r / (1.2 * half)).abs().min(1.0);
                depth * (1.0 - across.powf(1.6)) * down * soft_step(start * r, 0.95 * r, p.x)
            })
            .fold(0.0, f32::max)
    };
    let skew = |a: f32, x: f32| 0.32 * (2.0 * a + 1.0).sin() * (1.0 - (x / r).min(1.0));
    let rings: Vec<Vec<Vec3>> = outline
        .iter()
        .map(|&p| {
            angles
                .iter()
                .map(|&a| {
                    let d = cut(a, p);
                    // The hand did not pull each thread to the middle.
                    let a = a + skew(a, p.x);
                    let side = soft_step(0.80 * r, r, p.x);
                    let hand = 1.0 + 0.012 * noise(Vec3::new(a.cos(), p.y, a.sin()) * 1.6);
                    let radius = (p.x - 0.75 * d * side).max(0.0) * hand;
                    let y = p.y - d * (1.0 - 0.3 * side)
                        + 0.03
                            * soft_step(low, high, p.y)
                            * noise(Vec3::new(a.cos(), 7.0, a.sin()) * p.x);
                    Vec3::new(radius * a.sin(), y, radius * a.cos())
                })
                .collect()
        })
        .collect();
    Shape::loft(&rings).marked(|p, m| {
        // Dark dust of the thread stays in the cuts.
        let a = p.x.atan2(p.z).rem_euclid(TAU);
        let a = a - skew(a, p.x.hypot(p.z));
        let deep = cut(a, Vec2::new(p.x.hypot(p.z) + 0.1, p.y + 0.15)) * 2.6;
        Mark { dirt: m.dirt.max(deep.min(0.8)), wear: 0.0, ..m }
    })
}

/// Thin round sheet metal from (radius, height, round of this corner).
fn pressed(corners: &[(f32, f32, f32)]) -> Shape {
    let corners: Vec<_> = corners.iter().map(|c| (Vec2::new(c.0, c.1), c.2)).collect();
    Shape::lathe(&round_each(&corners, 2), 64)
}

/// A used cake of beeswax in its open tin. The lid is next to it.
/// The origin is the middle of the lower face of the tin.
pub fn thread_wax() -> ToolModel {
    let r = CAKE_RADIUS + 0.17;
    // A tin of thin sheet with a rolled edge.
    let tin = [
        (0.0, 0.04, 0.0),
        (r - 0.35, 0.04, 0.0),
        (r - 0.22, 0.0, 0.02),
        (r - 0.05, 0.0, 0.04),
        (r, 0.12, 0.05),
        (r, 0.84, 0.0),
        (r + 0.05, 0.90, 0.03),
        (r + 0.05, 0.98, 0.04),
        (r - 0.05, 0.98, 0.04),
        (r - 0.05, 0.86, 0.02),
        (r - 0.05, 0.10, 0.02),
        (0.0, 0.10, 0.0),
    ];
    let tin = pressed(&tin);
    let lid_r = r + 0.13;
    let lid = [
        (0.0, 0.86, 0.0),
        (lid_r - 0.12, 0.86, 0.06),
        (lid_r - 0.05, 0.78, 0.04),
        (lid_r - 0.05, 0.03, 0.02),
        (lid_r, 0.0, 0.02),
        (lid_r + 0.045, 0.03, 0.03),
        (lid_r + 0.03, 0.10, 0.02),
        (lid_r, 0.14, 0.03),
        (lid_r, 0.82, 0.10),
        (lid_r - 0.22, 0.96, 0.08),
        (lid_r - 0.36, 0.96, 0.03),
        (lid_r - 0.46, 0.91, 0.03),
        (0.0, 0.91, 0.0),
    ];
    let lid = pressed(&lid);
    let lid_at = |s: Shape| s.turned_y(-14.0).moved(6.35, 0.0, 0.9);
    let flat = |s: Shape, z: f32| s.turned_x(-90.0).moved(0.0, 0.9105, z);
    let ring = |r: f32| {
        Shape::extrude(
            &Outline::new(circle(Vec2::ZERO, r, 72)).with_hole(circle(Vec2::ZERO, r - 0.05, 72)),
            0.003,
            0.001,
        )
    };
    let print = flat(text::raised("BEESWAX", 0.50, 0.075, 0.003), -0.12)
        .and(flat(text::raised("FOR THREAD", 0.26, 0.036, 0.003), 0.52))
        .and(flat(ring(2.2), 0.0))
        .and(flat(ring(2.06), 0.0));
    let sheet = Surface::steel().around(Vec3::Y).roughness(0.24).relief(0.35).age(0.5);
    let paint = Surface::paint(Color::srgb(0.30, 0.36, 0.27)).age(0.65).roughness(0.42);
    let wax = Surface::plastic(Color::srgb(0.79, 0.62, 0.32))
        .colors(Color::srgb(0.79, 0.62, 0.32), Color::srgb(0.86, 0.75, 0.50))
        .roughness(0.36)
        .gloss(0.2)
        .age(0.4);
    let lid_centre = Vec3::new(6.35, 0.0, 0.9);
    ToolModel::default()
        .part("tin", sheet.seed(0.2), tin)
        .part("wax", wax.seed(0.5), wax_cake(0.09, 1.75))
        .part("lid", paint.around(Vec3::Y).centred(lid_centre).seed(0.7), lid_at(lid))
        .part(
            "print",
            Surface::ink().colors(Color::srgb(0.86, 0.80, 0.62), Color::srgb(0.6, 0.55, 0.42)),
            lid_at(print),
        )
        .view("wax", Vec3::new(0.0, 1.1, 0.0), Vec3::new(0.2, 0.8, 1.0), 7.2)
        .view("cuts", Vec3::new(1.6, 1.5, 1.6), Vec3::new(0.6, 0.6, 0.9), 3.4)
        .view("lid", lid_centre + Vec3::Y * 0.6, Vec3::new(-0.1, 1.0, 0.7), 7.6)
}

// ---------------------------------------------------------------- stitch hammer

/// The middle of the handle.
const HAMMER_EYE: f32 = 4.1;

/// The steel head: a round face down, a square part with the handle, and a thin cross peen up.
fn hammer_head() -> Shape {
    // (y, half along X, half along Z, how round: 2 is an oval, more is a square)
    let table = [
        (0.30, 1.36, 1.36, 2.0),
        (0.80, 1.36, 1.36, 2.0),
        (1.00, 1.33, 1.33, 2.0),
        (1.55, 1.04, 1.04, 2.0),
        (2.10, 0.94, 0.92, 2.1),
        (2.70, 0.98, 0.93, 2.6),
        (3.30, 1.12, 0.98, 4.0),
        (4.10, 1.18, 1.02, 5.0),
        (5.00, 1.12, 1.00, 4.8),
        (5.60, 0.92, 0.97, 4.5),
        (6.40, 0.62, 1.02, 4.5),
        (7.40, 0.32, 1.14, 5.0),
        (8.15, 0.15, 1.22, 5.0),
    ];
    let column = |k: usize, y: f32| {
        let list: Vec<(f32, f32)> = table.iter().map(|t| (t.0, [t.1, t.2, t.3][k])).collect();
        curve(&list, y)
    };
    let mut rows: Vec<[f32; 4]> = Vec::new();
    // The face is a very flat dome with a round edge.
    for i in 0..=8 {
        let t = i as f32 / 8.0;
        let r = 1.20 * t;
        rows.push([0.045 * t * t, r, r, 2.0]);
    }
    rows.extend((1..=5).map(|i| {
        let a = FRAC_PI_2 * i as f32 / 5.0;
        [0.045 + 0.16 * (1.0 - a.cos()), 1.20 + 0.16 * a.sin(), 1.20 + 0.16 * a.sin(), 2.0]
    }));
    rows.extend((0..=62).map(|i| {
        let y = 0.30 + (8.15 - 0.30) * i as f32 / 62.0;
        [y, column(0, y), column(1, y), column(2, y)]
    }));
    // The peen has a round end.
    rows.extend((1..=6).map(|i| {
        let a = FRAC_PI_2 * i as f32 / 6.0;
        let less = 1.0 - a.cos();
        [8.15 + 0.13 * a.sin(), 0.15 - 0.146 * less, 1.22 - 0.12 * less, 5.0]
    }));
    let rings: Vec<Vec<Vec3>> = rows
        .iter()
        .map(|&[y, x, z, power]| {
            (0..72)
                .map(|i| {
                    let d = Vec2::from_angle(TAU * i as f32 / 72.0);
                    let k = (d.x.abs().powf(power) + d.y.abs().powf(power)).powf(-1.0 / power);
                    Vec3::new(d.x * k * x, y, d.y * k * z)
                })
                .collect()
        })
        .collect();
    Shape::loft(&rings)
}

fn hammer_handle() -> Shape {
    // (x, half height, half width)
    let mut rows = vec![
        Vec3::new(1.40, 0.56, 0.36),
        Vec3::new(1.385, 0.60, 0.40),
        Vec3::new(1.34, 0.63, 0.43),
        Vec3::new(0.0, 0.64, 0.44),
        Vec3::new(-1.0, 0.64, 0.44),
        Vec3::new(-1.16, 0.65, 0.45),
        Vec3::new(-1.20, 0.76, 0.56),
        Vec3::new(-1.28, 0.80, 0.60),
    ];
    let long = [
        (-1.35, 0.80, 0.60),
        (-3.0, 0.78, 0.58),
        (-6.5, 0.69, 0.50),
        (-10.0, 0.74, 0.55),
        (-14.0, 1.02, 0.78),
        (-17.5, 1.18, 0.92),
        (-20.5, 1.10, 0.85),
        (-22.4, 1.12, 0.87),
        (-23.1, 1.12, 0.87),
    ]
    .map(Vec3::from);
    rows.extend(smooth_path(&long, 5));
    rows.extend((1..=8).map(|i| {
        let a = FRAC_PI_2 * i as f32 / 8.0;
        let less = 1.0 - 0.5 * (1.0 - a.cos());
        Vec3::new(-23.1 - 0.5 * a.sin(), 1.12 * less, 0.87 * less)
    }));
    rows.push(Vec3::new(-23.63, 0.28, 0.22));
    let rings: Vec<Vec<Vec3>> = rows
        .iter()
        .map(|s| {
            (0..56)
                .map(|i| {
                    let d = Vec2::from_angle(TAU * i as f32 / 56.0);
                    Vec3::new(s.x, HAMMER_EYE + d.x * s.y, d.y * s.z)
                })
                .collect()
        })
        .collect();
    Shape::loft(&rings).bent(|p| {
        let hand = soft_step(-3.0, -8.0, p.x);
        let k = 1.0 + 0.014 * hand * noise(p * Vec3::new(0.4, 0.9, 0.9) + 2.0);
        Vec3::new(p.x, HAMMER_EYE + (p.y - HAMMER_EYE) * k, p.z * k)
    })
}

/// Small hammer with a smooth round face for stitches, and a thin cross peen for folds.
/// It hits down (-Y). The origin is the middle of the round face. The handle goes to -X.
pub fn stitch_hammer() -> ToolModel {
    let y = HAMMER_EYE;
    let kerf = Shape::block(Vec3::new(0.4, 1.16, 0.12), 0.002).moved(1.2035, y, 0.0);
    let wedge = Shape::block(Vec3::new(0.4, 1.10, 0.09), 0.01).moved(1.215, y, 0.0);
    // The dark line where the wood goes into the steel.
    let seat = |x: f32| {
        let ring = slot(Vec2::new(0.0, -0.21), Vec2::new(0.0, 0.21), 0.468, 12);
        Shape::extrude(&Outline::new(ring), 0.02, 0.004).turned_y(90.0).moved(x, y, 0.0)
    };
    let model = ToolModel::default()
        .part(
            "head",
            Surface::polished_steel().along(Vec3::X).roughness(0.17).age(0.3).seed(0.4),
            hammer_head(),
        )
        .part(
            "handle",
            Surface::beech()
                .along(Vec3::X)
                .colors(Color::srgb(0.76, 0.56, 0.36), Color::srgb(0.55, 0.35, 0.20))
                .gloss(0.35)
                .age(0.5)
                .seed(0.62),
            hammer_handle(),
        )
        .part("gap", Surface::ink().roughness(0.9), kerf.and(seat(1.17)))
        .part("wedge", Surface::walnut().along(Vec3::X).seed(0.3), wedge)
        .view("head", Vec3::new(0.0, 4.1, 0.0), Vec3::new(0.8, 0.35, 1.0), 15.0)
        .view("face", Vec3::new(0.0, 0.6, 0.0), Vec3::new(0.5, -0.8, 0.8), 5.5)
        .view("peen", Vec3::new(0.0, 7.2, 0.0), Vec3::new(1.0, 0.5, 0.7), 5.5)
        .view("handle", Vec3::new(-17.0, y, 0.0), Vec3::new(-0.3, 0.6, 1.0), 15.0);
    settled(model, Quat::from_rotation_x(FRAC_PI_2))
}
