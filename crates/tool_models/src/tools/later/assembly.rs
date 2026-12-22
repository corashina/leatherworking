//! Tools for edges, snaps, lace and shoes.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::color::Color;
use bevy::math::{Quat, Vec2, Vec3};
use bevy::transform::components::Transform;

use crate::model::{Joint, Motion, ToolModel};
use crate::noise::noise;
use crate::outline::{Outline, round_each, smooth};
use crate::shape::{Mark, Shape, smooth_path};
use crate::surface::Surface;
use crate::text;
use crate::tools::cutting::{knurl, label, part, slotted_head};
use crate::tools::edge::{curve, dome, hill, ramp, rows};
use crate::tools::later::kit::{ferrule, settled, turned_handle};
use crate::tools::marking::plate;
use crate::tools::striking::{
    Milled, SIDES, battered, dish, hammered, hit_face, hit_lip, lying, profile, turned,
};

// ---------------------------------------------------------------- help functions

/// A closed ring between an ellipse (power 2) and a rectangle (a large power), with half size 1.
fn soft_square(power: f32, sides: usize) -> Vec<Vec2> {
    (0..sides)
        .map(|i| {
            let v = Vec2::from_angle(TAU * i as f32 / sides as f32);
            v * (v.x.abs().powf(power) + v.y.abs().powf(power)).powf(-1.0 / power)
        })
        .collect()
}

/// A solid turned part from (radius, height, round of this corner), with few triangles.
fn turned_light(points: &[(f32, f32, f32)], sides: usize) -> Shape {
    let corners: Vec<_> = points.iter().map(|p| (Vec2::new(p.0, p.1), p.2)).collect();
    Shape::lathe(&round_each(&corners, 2), sides)
}

/// The place of a tool that leans back to -X. Its working point stays at the origin.
fn leaning(degrees: f32) -> Transform {
    Transform::from_rotation(Quat::from_rotation_z(degrees.to_radians()))
}

/// The turn that puts such a tool along X.
fn lie_down(lean: f32) -> Quat {
    Quat::from_rotation_z(-(90.0 + lean).to_radians())
}

// ---------------------------------------------------------------- edge creaser

/// One steel prong around the y axis. `middle` gives its place in z.
fn prong(foot: f32, top: f32, middle: &[(f32, f32)]) -> Shape {
    let ring = soft_square(5.0, 32);
    let rings: Vec<Vec<Vec3>> = rows(foot, top, 24, &[(foot + 0.1, 0.1)])
        .iter()
        .map(|&y| {
            let d = y - foot;
            // The foot is a wide, round shoe. Behind it, the prong is narrow.
            let end = dome(d, 0.24).max(0.12);
            let wide = curve(&[(0.0, 0.30), (0.3, 0.31), (1.1, 0.19), (3.0, 0.24), (5.0, 0.27)], d);
            let thick = curve(&[(0.0, 0.032), (0.5, 0.045), (1.6, 0.075), (5.0, 0.082)], d);
            let z = curve(middle, y);
            ring.iter()
                .map(|p| Vec3::new(p.x * wide * end, y, z + p.y * thick * end.max(0.55)))
                .collect()
        })
        .collect();
    Shape::loft(&rings)
}

/// A creaser with two prongs. One prong presses the line, and the other one goes along the edge.
///
/// It moves to +X and leans back. The origin is the foot of the prong that presses.
/// The edge of the leather is on the +Z side.
/// Joint `guide`: it sets the distance from the edge. The distance is `0.15 + 4.4 * sin(value)` cm.
pub fn edge_creaser() -> ToolModel {
    const LEAN: f32 = 38.0;
    const HINGE: f32 = 4.4;
    const BOLT: f32 = 2.5;
    let place = leaning(LEAN);
    let axis = place.rotation * Vec3::Y;
    let press =
        prong(0.0, 4.9, &[(0.0, 0.0), (0.7, -0.02), (2.5, -0.15), (4.3, -0.09), (5.0, -0.09)]);
    let guide =
        prong(-0.14, 4.9, &[(-0.2, 0.15), (0.7, 0.17), (2.5, 0.25), (4.3, 0.09), (5.0, 0.09)]);

    let to_bolt = |s: Shape| s.turned_x(90.0).moved(0.0, BOLT, 0.0);
    let bolt = to_bolt(Shape::screw(0.085, 0.02, 0.07, 1.12, 18).moved(0.0, -0.2, 0.0));
    let head =
        to_bolt(slotted_head(0.17, 0.09, 0.045, 0.02).turned_x(180.0).moved(0.0, -0.225, 0.0));
    let nut_profile = profile(&[
        (0.09, 0.0, 0.0),
        (0.17, 0.0, 0.01),
        (0.17, 0.07, 0.01),
        (0.27, 0.08, 0.015),
        (0.27, 0.11, 0.0),
        (0.27, 0.24, 0.0),
        (0.27, 0.27, 0.02),
        (0.23, 0.30, 0.01),
        (0.09, 0.30, 0.0),
    ]);
    let nut = Shape::lathe_with(&nut_profile, 96, |a, y| {
        if y > 0.09 && y < 0.26 { -0.012 * (0.5 + 0.5 * (24.0 * a).cos()) } else { 0.0 }
    });
    let nut = to_bolt(nut.moved(0.0, 0.335, 0.0));

    let collar = turned_light(
        &[
            (0.0, 4.55, 0.0),
            (0.31, 4.55, 0.05),
            (0.36, 4.75, 0.03),
            (0.36, 4.98, 0.03),
            (0.27, 5.04, 0.02),
            (0.27, 5.4, 0.0),
            (0.0, 5.4, 0.0),
        ],
        56,
    );
    let form = [
        (0.44, 6.22),
        (0.49, 6.40),
        (0.47, 6.65),
        (0.50, 7.20),
        (0.66, 8.40),
        (0.80, 9.90),
        (0.84, 11.20),
        (0.80, 12.50),
        (0.68, 13.40),
        (0.42, 13.95),
        (0.16, 14.08),
    ];
    let wood = turned_handle(&form, &[(6.72, 0.03, 0.03), (12.6, 0.025, 0.025)], 60, 5.0);

    let steel = Surface::polished_steel().along(axis).age(0.3).roughness(0.2);
    let turn = Surface::steel().around(Vec3::Z).age(0.3);
    let model = ToolModel::default()
        .part("press", steel.seed(0.3), press.placed(place))
        .part("bolt", turn.seed(1.2), bolt.placed(place))
        .part("bolt_head", turn.along(axis).seed(1.7), head.placed(place))
        .part("collar", Surface::steel().around(axis).age(0.35).seed(2.2), collar.placed(place))
        .part(
            "ferrule",
            Surface::brass().around(axis).age(0.4).seed(3.1),
            ferrule((0.36, 5.06), (0.45, 6.26), 60).placed(place),
        )
        .part(
            "handle",
            Surface::rosewood().along(axis).gloss(0.5).age(0.4).seed(4.4),
            wood.placed(place),
        )
        .joint(Joint {
            name: "guide",
            origin: place.transform_point(Vec3::new(0.0, HINGE, 0.09)),
            axis: place.rotation * Vec3::NEG_X,
            motion: Motion::Turn,
            range: (0.0, 5.0),
            start: 2.0,
            parts: vec![
                part("guide", steel.seed(5.3), guide.placed(place)),
                part(
                    "nut",
                    Surface::brass()
                        .around(Vec3::Z)
                        .centred(place.transform_point(Vec3::new(0.0, BOLT, 0.0)))
                        .age(0.35)
                        .seed(6.0),
                    nut.placed(place),
                ),
            ],
        });
    let at = |y: f32| place.transform_point(Vec3::Y * y);
    settled(model, lie_down(LEAN))
        .view("feet", at(0.8), Vec3::new(1.0, 0.35, 0.7), 2.6)
        .view("screw", at(2.7), Vec3::new(0.5, 0.45, 1.0), 4.0)
        .view("handle", at(8.6), Vec3::new(-0.2, 0.5, 1.0), 9.0)
}

// ---------------------------------------------------------------- heated edge iron

/// The steps on the dial, and the angle between two of them.
const HEAT_STEPS: usize = 5;
const HEAT_STEP_DEG: f32 = 52.0;

/// An electric iron for edges: brass tip, steel sleeve, grip with a heat dial, cable and plug.
///
/// It moves to +X and leans back. The origin is the lower edge of the part that presses the line.
/// The lip on the +Z side goes along the edge of the leather.
/// Joint `dial`: 0 is step 1, and each 52 degrees is one step more.
pub fn heated_edge_iron() -> ToolModel {
    const LEAN: f32 = 35.0;
    let place = leaning(LEAN);
    let axis = place.rotation * Vec3::Y;

    // The tip: a thin blade with a round foot, a lip next to it, and a block that holds both.
    let foot = |low: f32| {
        let half = 0.36;
        let mut outline: Vec<Vec2> = (0..=24)
            .map(|i| {
                let k = i as f32 / 12.0 - 1.0;
                Vec2::new(half * k, low + 0.10 * k * k + 0.10 * k.powi(12))
            })
            .collect();
        outline.extend([(half, 1.2), (-half, 1.2)].map(Vec2::from));
        Shape::extrude(&Outline::new(outline), 0.11, 0.035)
    };
    let tip = foot(0.0)
        .moved(0.0, 0.0, -0.055)
        .and(foot(-0.12).moved(0.0, 0.0, 0.155))
        .and(Shape::block(Vec3::new(0.74, 0.90, 0.36), 0.05).moved(0.0, 1.03, 0.105))
        .and(turned_light(
            &[
                (0.0, 1.3, 0.0),
                (0.21, 1.3, 0.0),
                (0.21, 1.46, 0.0),
                (0.30, 1.50, 0.02),
                (0.30, 1.62, 0.02),
                (0.25, 1.68, 0.03),
                (0.25, 2.2, 0.0),
                (0.0, 2.2, 0.0),
            ],
            48,
        ))
        // The heat makes the brass dark near the sleeve.
        .marked(|p, m| Mark { dirt: (m.dirt + 0.5 * ramp(0.9, 2.1, p.y)).min(1.0), ..m });

    let mut sleeve =
        vec![(0.0, 1.95, 0.0), (0.33, 1.95, 0.03), (0.38, 2.05, 0.02), (0.38, 2.5, 0.02)];
    // Rings that lose heat.
    for i in 0..4 {
        let y = 2.56 + 0.24 * i as f32;
        sleeve.extend([
            (0.31, y, 0.015),
            (0.31, y + 0.07, 0.015),
            (0.43, y + 0.08, 0.02),
            (0.43, y + 0.18, 0.02),
        ]);
    }
    sleeve.extend([(0.36, 3.6, 0.03), (0.36, 4.7, 0.0), (0.0, 4.7, 0.0)]);
    let sleeve = turned_light(&sleeve, 44);
    let screw = slotted_head(0.11, 0.07, 0.035, 0.015).turned_x(90.0).moved(0.0, 2.27, 0.37);

    // The grip: a stop for the fingers, a soft waist and a seat for the dial.
    let form = [
        (4.45, 0.52),
        (4.62, 0.82),
        (4.86, 0.86),
        (5.25, 0.66),
        (5.9, 0.60),
        (7.2, 0.66),
        (8.8, 0.74),
        (10.4, 0.76),
        (11.88, 0.80),
    ];
    // Fine rings below the fingers.
    let rings: Vec<(f32, f32)> = (0..5).map(|i| (5.75 + 0.4 * i as f32, 0.05)).collect();
    let mut grip = vec![Vec2::new(0.0, 4.45)];
    grip.extend(rows(4.45, 11.88, 24, &rings).iter().map(|&y| {
        let lines: f32 = rings.iter().map(|r| 0.03 * hill(y - r.0, 0.025)).sum();
        Vec2::new(curve(&form, y) - lines, y)
    }));
    grip.push(Vec2::new(0.0, 11.88));
    let grip = Shape::lathe(&grip, 48);
    let cap = turned_light(
        &[
            (0.0, 12.9, 0.0),
            (0.80, 12.9, 0.02),
            (0.80, 13.3, 0.1),
            (0.62, 14.6, 0.25),
            (0.36, 14.9, 0.05),
            (0.36, 15.0, 0.0),
            (0.0, 15.0, 0.0),
        ],
        64,
    );
    let core =
        turned_light(&[(0.0, 11.8, 0.0), (0.7, 11.8, 0.0), (0.7, 13.0, 0.0), (0.0, 13.0, 0.0)], 40);
    let dial_profile = profile(&[
        (0.0, 11.94, 0.0),
        (0.86, 11.94, 0.03),
        (0.93, 12.02, 0.03),
        (0.93, 12.09, 0.0),
        (0.93, 12.69, 0.0),
        (0.93, 12.76, 0.03),
        (0.86, 12.84, 0.03),
        (0.0, 12.84, 0.0),
    ]);
    let dial = Shape::lathe_with(&dial_profile, 120, |a, y| {
        if y > 12.05 && y < 12.73 { -0.035 * (0.5 + 0.5 * (24.0 * a).cos()).powi(3) } else { 0.0 }
    });
    // Angle 0 is at +Z. The middle step looks up when the iron lies on the bench.
    let first = -90.0 - HEAT_STEP_DEG * (HEAT_STEPS as f32 - 1.0) / 2.0;
    let pointer =
        Shape::block(Vec3::new(0.075, 0.80, 0.05), 0.015).moved(0.0, 12.39, 0.925).turned_y(first);
    let numbers = Shape::join((0..HEAT_STEPS).map(|i| {
        let number = char::from(b'1' + i as u8).to_string();
        text::raised(&number, 0.34, 0.05, 0.02)
            .moved(0.0, 11.30, 0.785)
            .and(Shape::block(Vec3::new(0.045, 0.16, 0.03), 0.01).moved(0.0, 11.66, 0.795))
            .turned_y(first + HEAT_STEP_DEG * i as f32)
    }));

    // The rubber sleeve that protects the cable, then the cable and its plug.
    let mut relief = vec![(0.0, 14.9, 0.0), (0.30, 14.9, 0.0)];
    for i in 0..5 {
        let (y, r) = (14.98 + 0.28 * i as f32, 0.31 - 0.02 * i as f32);
        relief.extend([
            (r, y, 0.02),
            (r, y + 0.17, 0.02),
            (r - 0.06, y + 0.18, 0.01),
            (r - 0.06, y + 0.27, 0.01),
        ]);
    }
    relief.extend([(0.2, 16.4, 0.03), (0.0, 16.4, 0.0)]);
    let relief = turned_light(&relief, 22);
    // +X of the upright iron is the lower side when it lies.
    let cable = smooth_path(
        &[
            Vec3::new(0.0, 16.3, 0.0),
            Vec3::new(0.08, 17.2, 0.05),
            Vec3::new(0.55, 18.9, 0.7),
            Vec3::new(0.77, 19.8, 2.5),
            Vec3::new(0.77, 19.2, 4.6),
            Vec3::new(0.77, 17.0, 5.7),
            Vec3::new(0.77, 14.0, 5.5),
            Vec3::new(0.72, 11.5, 5.2),
            Vec3::new(0.60, 9.8, 5.3),
            Vec3::new(0.60, 9.0, 5.35),
        ],
        9,
    );
    let cable = Shape::tube(&cable, 16, |_| 0.16);
    let plug = turned_light(
        &[
            (0.0, 0.0, 0.0),
            (0.20, 0.0, 0.03),
            (0.24, 0.7, 0.03),
            (0.35, 0.85, 0.06),
            (0.35, 2.3, 0.05),
            (0.0, 2.3, 0.0),
        ],
        40,
    )
    .turned_x(180.0)
    .moved(0.60, 9.4, 5.33);
    let pin = Shape::lathe(
        &profile(&[
            (0.12, 0.0, 0.0),
            (0.27, 0.0, 0.0),
            (0.27, 0.95, 0.03),
            (0.12, 0.95, 0.02),
            (0.12, 0.0, 0.0),
        ]),
        40,
    )
    .turned_x(180.0)
    .moved(0.60, 7.12, 5.33);

    let black = Surface::plastic(Color::srgb(0.055, 0.055, 0.06)).roughness(0.5).age(0.35);
    let rubber = Surface::rubber(Color::srgb(0.045, 0.045, 0.05));
    let white = Surface::plastic(Color::srgb(0.86, 0.84, 0.78)).relief(0.3).age(0.3);
    let round = |s: Surface| s.around(axis);
    let model = ToolModel::default()
        .part(
            "tip",
            Surface::brass().along(axis).roughness(0.22).age(0.45).seed(0.4),
            tip.placed(place),
        )
        .part(
            "sleeve",
            round(Surface::steel()).roughness(0.24).age(0.3).seed(1.3),
            sleeve.placed(place),
        )
        .part("screw", Surface::steel().age(0.3).seed(1.8), screw.placed(place))
        .part("grip", round(black).seed(2.1), grip.and(core).placed(place))
        .part("cap", round(black).seed(2.6), cap.placed(place))
        .part("numbers", white.seed(3.0), numbers.placed(place))
        .part("cable", rubber.seed(3.5), relief.and(cable).placed(place))
        .part("plug", black.along(axis).seed(4.0), plug.placed(place))
        .part("plug_pin", Surface::chrome().along(axis).seed(4.3), pin.placed(place))
        .joint(Joint {
            name: "dial",
            origin: place.transform_point(Vec3::Y * 12.4),
            axis,
            motion: Motion::Turn,
            range: (0.0, HEAT_STEP_DEG * (HEAT_STEPS as f32 - 1.0)),
            start: HEAT_STEP_DEG * 2.0,
            parts: vec![
                part(
                    "dial",
                    round(Surface::plastic(Color::srgb(0.50, 0.075, 0.05)))
                        .roughness(0.4)
                        .seed(5.0),
                    dial.placed(place),
                ),
                part("pointer", white.seed(5.5), pointer.placed(place)),
            ],
        });
    let at = |y: f32| place.transform_point(Vec3::Y * y);
    settled(model, lie_down(LEAN))
        .view("tip", at(0.9), Vec3::new(0.9, 0.4, 0.9), 3.2)
        .view("sleeve", at(3.4), Vec3::new(0.6, 0.7, -1.0), 6.0)
        .view("dial", at(12.0), Vec3::new(-1.0, 0.2, 0.5), 5.5)
}

// ---------------------------------------------------------------- snap setter

/// Setter for the socket side of a snap. A ring presses the metal, and the post in the middle
/// opens it. The body has black oxide, so it does not look like the rivet setter.
/// The origin is the middle of the working end.
pub fn snap_setter() -> ToolModel {
    let ring = 0.36;
    // The working end: a hollow with a small round post in it.
    let mut cup = vec![Vec2::new(0.0, -0.06)];
    cup.extend(
        [(0.05, -0.056), (0.09, -0.035), (0.11, 0.0), (0.125, 0.06), (0.15, 0.10)].map(Vec2::from),
    );
    let mut wall = dish(ring, 0.12, 14);
    wall.retain(|p| p.x > 0.16);
    cup.extend(wall);
    let cup =
        turned(&cup, 64).marked(|p, m| Mark { dirt: (0.8 * ramp(0.01, 0.11, p.y)).min(1.0), ..m });
    let nose = turned(
        &profile(&[
            (ring, 0.0, 0.0),
            (0.385, -0.004, 0.006),
            (0.42, 0.03, 0.02),
            (0.42, 1.25, 0.02),
            (0.45, 1.30, 0.02),
            (0.45, 1.42, 0.02),
            (0.42, 1.46, 0.0),
        ]),
        64,
    );
    let (radius, top, lip) = (0.55, 10.2, 0.07);
    let flat = Milled { radius, low: 6.7, high: 8.7, flat: 0.465, mill: 0.55 };
    let (low, high) = (2.9, 4.8);
    let lower = turned(
        &profile(&[
            (0.40, 1.44, 0.0),
            (0.44, 1.46, 0.02),
            (radius, 1.95, 0.05),
            (radius, 2.55, 0.02),
            (0.50, 2.60, 0.02),
            (0.50, 2.72, 0.02),
            (radius, 2.77, 0.02),
            (radius, low - 0.04, 0.02),
            (0.52, low, 0.0),
        ]),
        SIDES / 2,
    );
    let middle = turned(
        &profile(&[
            (0.52, high, 0.0),
            (radius, high + 0.04, 0.02),
            (radius, high + 0.13, 0.02),
            (0.50, high + 0.18, 0.02),
            (0.50, high + 0.30, 0.02),
            (radius, high + 0.35, 0.02),
            (radius, flat.ends().0, 0.0),
        ]),
        SIDES / 2,
    );
    let mut upper = vec![Vec2::new(radius, flat.ends().1)];
    upper.extend(hit_lip(radius, top, lip));
    let hit = |s| battered(s, radius, top, 17, 0.13);
    // Hits remove the black layer near the top.
    let upper = hit(turned(&upper, SIDES)).marked(|p, m| Mark {
        wear: (m.wear + 0.9 * ramp(top - 0.35, top - 0.1, p.y)).min(1.0),
        ..m
    });
    let grip = knurl(radius + 0.02, 0.05, 22, 0.235, low, high);
    let black = Surface::dark_steel().around(Vec3::Y).age(0.4);
    let mark = label("SNAP", "15", 0.30, 0.042, 0.004).turned_z(90.0).moved(0.0, 7.7, flat.flat);
    let bright = Surface::polished_steel().around(Vec3::Y);
    ToolModel::default()
        .part("cup", bright.roughness(0.12).age(0.3).seed(0.2), cup)
        .part("nose", bright.roughness(0.2).age(0.35).seed(0.5), nose)
        .part("body", black.seed(0.8), lower.and(middle).and(flat.shape()).and(upper))
        .part("grip", black.seed(1.1), grip)
        .part("hit_face", hammered().seed(1.4), hit(hit_face(radius, top, lip)))
        .part("mark", Surface::steel().along(Vec3::X).seed(1.7), mark)
        .lies(lying(-0.4))
        .view("cup", Vec3::new(0.0, 0.15, 0.0), Vec3::new(0.35, -0.6, 1.0), 2.0)
        .view("grip", Vec3::new(0.0, 3.6, 0.0), Vec3::new(-0.35, 0.3, 1.0), 4.6)
        .view("mark", Vec3::new(0.0, 8.0, 0.0), Vec3::new(0.3, 0.45, 1.0), 5.8)
}

// ---------------------------------------------------------------- braiding fid

/// A smooth steel spike that opens the space between strands. Its tip is round and a little flat.
/// The origin is the tip.
pub fn braiding_fid() -> ToolModel {
    let mut spike = vec![Vec2::ZERO];
    spike.extend((1..=5).map(|i| {
        let a = FRAC_PI_2 * i as f32 / 5.0;
        Vec2::new(0.085 * a.sin(), 0.085 * (1.0 - a.cos()))
    }));
    spike.extend((1..=22).map(|i| {
        let t = i as f32 / 22.0;
        Vec2::new(0.085 + 0.225 * (1.0 - (1.0 - t).powf(1.5)), 0.085 + 7.2 * t)
    }));
    spike.extend([(0.31, 7.9), (0.0, 7.9)].map(Vec2::from));
    // The first part is flat, so it goes easily below a strand.
    let spike = Shape::lathe(&spike, 56).bent(|p| {
        let flat = 1.0 - ramp(0.2, 4.2, p.y);
        Vec3::new(p.x * (1.0 + 0.28 * flat), p.y, p.z * (1.0 - 0.42 * flat))
    });
    let form = [
        (0.52, 8.44),
        (0.63, 8.62),
        (0.60, 8.85),
        (0.55, 9.20),
        (0.68, 10.1),
        (0.92, 11.4),
        (1.12, 12.7),
        (1.16, 13.6),
        (1.02, 14.5),
        (0.70, 15.1),
        (0.26, 15.36),
    ];
    let grooves =
        [(8.98, 0.028, 0.026), (12.35, 0.024, 0.024), (12.50, 0.034, 0.034), (12.65, 0.024, 0.024)];
    let wood = turned_handle(&form, &grooves, 72, 8.0);
    let model = ToolModel::default()
        .part("spike", Surface::polished_steel().along(Vec3::Y).age(0.2).seed(0.6), spike)
        .part(
            "ferrule",
            Surface::brass().around(Vec3::Y).age(0.4).seed(1.5),
            ferrule((0.39, 7.35), (0.52, 8.50), 64),
        )
        .part("handle", Surface::maple().along(Vec3::Y).gloss(0.45).age(0.45).seed(2.4), wood);
    settled(model, lying(0.0))
        .view("tip", Vec3::new(0.0, 1.1, 0.0), Vec3::new(0.5, 0.3, 1.0), 3.4)
        .view("ferrule", Vec3::new(0.0, 8.1, 0.0), Vec3::new(0.5, 0.3, 1.0), 4.4)
        .view("handle", Vec3::new(0.0, 11.8, 0.0), Vec3::new(0.3, 0.5, 1.0), 8.5)
}

// ---------------------------------------------------------------- boot last

/// The length of the last. The distances `t` below start at the back of the heel.
const LAST: f32 = 28.0;
/// The top of the last, and the thickness of the plate below its heel.
const LAST_TOP: f32 = 11.8;
const LAST_PLATE: f32 = 0.14;

/// From 0 to 1 over the distance `long`, with a steep start.
fn round_end(d: f32, long: f32, power: f32) -> f32 {
    let t = (1.0 - d / long).clamp(0.0, 1.0);
    (1.0 - t.powf(power)).max(0.0).powf(1.0 / power)
}

/// The middle and the half width of the sole.
fn last_sole(t: f32) -> (f32, f32) {
    let middle = curve(
        &[
            (0.0, 0.0),
            (6.0, 0.1),
            (10.5, 0.5),
            (14.5, 0.45),
            (18.5, -0.05),
            (22.0, -0.55),
            (LAST, -1.25),
        ],
        t,
    );
    let half = curve(
        &[
            (0.0, 2.75),
            (3.0, 2.8),
            (6.5, 2.65),
            (10.5, 2.3),
            (14.5, 3.05),
            (18.8, 4.2),
            (22.0, 4.05),
            (LAST, 3.15),
        ],
        t,
    );
    (middle, half * round_end(t, 2.9, 2.0) * round_end(LAST - t, 4.4, 2.1))
}

/// The lowest and the highest place of the last.
fn last_side(t: f32) -> (f32, f32) {
    let low = curve(
        &[
            (0.0, LAST_PLATE),
            (6.4, LAST_PLATE),
            (8.0, 0.4),
            (11.5, 1.15),
            (15.0, 0.55),
            (18.8, 0.0),
            (20.0, 0.02),
            (24.0, 0.65),
            (LAST, 1.9),
        ],
        t,
    );
    let high = curve(
        &[
            (0.0, LAST_TOP),
            (9.2, LAST_TOP),
            (10.6, 11.1),
            (12.5, 9.5),
            (15.0, 7.75),
            (18.0, 6.35),
            (21.0, 5.35),
            (24.0, 4.75),
            (26.5, 4.35),
            (LAST, 4.1),
        ],
        t,
    );
    // The heel and the toe close at a point between the two.
    let (heel, toe) = (3.0, 2.9);
    let low = heel + (low - heel) * round_end(t, 1.1, 2.6);
    let high = heel + (high - heel) * round_end(t, 1.7, 3.0);
    let low = toe + (low - toe) * round_end(LAST - t, 0.9, 2.2);
    let high = toe + (high - toe) * round_end(LAST - t, 1.9, 2.2);
    (low, high)
}

/// The number of points on the sole and on each side of a section.
const SOLE_POINTS: usize = 8;

/// A section across the last. It starts at the inner side of the sole.
/// This is a right last, so the inner side is -Z.
fn last_ring(t: f32) -> Vec<Vec2> {
    let (middle, sole) = last_sole(t);
    let (low, high) = last_side(t);
    let tall = high - low;
    let ends = round_end(t, 2.9, 2.0) * round_end(LAST - t, 4.4, 2.1);
    // 0 at the heel, 1 at the toes.
    let front = ramp(8.5, 16.0, t);
    let mix = |a: f32, b: f32| a + (b - a) * front;
    let side = |sign: f32| {
        // The ball of the foot is wide on the inner side, the small toe on the outer side.
        let swell = curve(&[(0.0, 0.32), (10.5, 0.55), (19.0, 0.42), (LAST, 0.22)], t) * ends;
        let wide = sole + swell;
        let top = 1.38 * ends;
        // The ridge of the foot is nearer to the inner side.
        let ridge = -0.55 * front * ends;
        let lean = |up: f32| middle * (1.0 - 0.75 * up * (1.0 - front)) + ridge * up;
        let points = [
            (sole, 0.0),
            (wide, 0.10 + 0.10 * (1.0 - front)),
            (wide * mix(0.86, 0.985), mix(0.45, 0.36)),
            (mix(top * 1.22, wide * 0.84), mix(0.76, 0.66)),
            (mix(top * 1.03, wide * 0.50), mix(0.95, 0.90)),
            (mix(top * 0.86, wide * 0.24), mix(1.0, 0.98)),
            (0.0, 1.0),
        ]
        .map(|(out, up)| Vec2::new(lean(up) + sign * out, low + up * tall));
        let mut points = smooth(&points, 5, false);
        // The top is flat.
        points.iter_mut().for_each(|p| p.y = p.y.min(high));
        points
    };
    let (outer, mut inner) = (side(1.0), side(-1.0));
    // The sole is a little round from side to side.
    let mut ring: Vec<Vec2> = (0..SOLE_POINTS)
        .map(|i| {
            let k = i as f32 / SOLE_POINTS as f32 * 2.0 - 1.0;
            let round = 0.16 * ends * ramp(8.0, 14.0, t) * (1.0 - k * k);
            Vec2::new(middle + sole * k, low + 0.16 * ends * ramp(8.0, 14.0, t) - round)
        })
        .collect();
    let lift = 0.16 * ends * ramp(8.0, 14.0, t);
    let raise = |p: &Vec2| Vec2::new(p.x, p.y + lift * (1.0 - (p.y - low) / tall.max(1e-3)));
    ring.extend(outer.iter().map(raise));
    inner.pop();
    ring.extend(inner[1..].iter().rev().map(raise));
    ring
}

/// The cut for the hinge is at this place on the sole. Higher up, it goes to the front.
const LAST_CUT: f32 = 10.3;

/// The back of the heel is round: it goes to the front at the top and near the sole.
fn last_back(t: f32, y: f32) -> f32 {
    let in_front = 0.95 * ramp(3.4, 12.5, y) + 0.35 * (1.0 - ramp(0.0, 3.0, y));
    in_front * (1.0 - ramp(0.0, 6.0, t))
}

/// How far a point moves to the front, so that the ends of the two parts follow the cut.
fn last_shear(t: f32, y: f32, front_part: bool) -> f32 {
    let near = (1.0 - (t - LAST_CUT).abs() / 5.5).clamp(0.0, 1.0);
    let near = near * near * (3.0 - 2.0 * near);
    // The cut is wider at the top. There the last closes when the hinge bends.
    let open = if front_part { 0.028 * (y - 1.0).max(0.0) } else { 0.0 };
    (0.10 * (y - 4.0) + open) * near + last_back(t, y)
}

/// The sections from `from` to `to`, as one closed body.
fn last_body(from: f32, to: f32, count: usize, front_part: bool) -> Shape {
    let rings: Vec<Vec<Vec3>> = (0..=count)
        .map(|i| {
            let k = i as f32 / count as f32;
            // Short steps at the heel and at the toe.
            let t = if front_part { 1.0 - (1.0 - k).powf(1.9) } else { k.powf(1.9) };
            let t = from + (to - from) * t;
            last_ring(t)
                .iter()
                .map(|p| Vec3::new(t + last_shear(t, p.y, front_part), p.y, p.x))
                .collect()
        })
        .collect();
    Shape::loft(&rings)
}

/// A right boot last of maple, about EU size 42, with a hinge, a steel heel plate and a hole for
/// the last pin. It stands on its heel and on the ball of the foot. The toe looks to +X.
/// The origin is on the bench, below the middle of the last.
pub fn boot_last() -> ToolModel {
    let gap = 0.05;
    let body = last_body(0.0, LAST_CUT - gap, 40, false)
        .and(last_body(LAST_CUT + gap, LAST, 48, true))
        .marked(|p, m| {
            // The cut is dark inside.
            let t = p.x - 0.10 * (p.y - 4.0);
            let inside = (1.0 - ((t - LAST_CUT).abs() - 0.05).max(0.0) / 0.12).clamp(0.0, 1.0);
            Mark { dirt: m.dirt.max(0.55 * inside), ..m }
        })
        .bent(|p| {
            let k = 0.02 * noise(p * 0.5 + 2.0);
            Vec3::new(p.x, p.y, p.z * (1.0 + k * ramp(0.4, 1.4, p.y)))
        });

    // The steel pins of the hinge go through the last from side to side.
    let pin = |t: f32, y: f32| {
        let ring = last_ring(t);
        // The place in z where the side of the last has this height.
        let near = |sign: f32| {
            ring.windows(2)
                .filter(|w| (w[0].y - y) * (w[1].y - y) < 0.0)
                .map(|w| w[0].x + (w[1].x - w[0].x) * (y - w[0].y) / (w[1].y - w[0].y))
                .find(|z| z * sign > 0.0)
                .unwrap_or(0.0)
        };
        let (low, high) = (near(-1.0) - 0.03, near(1.0) + 0.03);
        let shape =
            profile(&[(0.0, low, 0.0), (0.22, low, 0.03), (0.22, high, 0.03), (0.0, high, 0.0)]);
        Shape::lathe(&shape, 32).turned_x(90.0).moved(t + last_shear(t, y, t > LAST_CUT), y, 0.0)
    };
    let pins = pin(LAST_CUT - 1.3, 4.3).and(pin(LAST_CUT + 1.5, 4.3));

    // A steel tube in the top holds the last on a stand.
    let tube = Vec3::new(3.6, LAST_TOP, 0.0);
    let rim = Shape::lathe(
        &profile(&[
            (0.62, -0.3, 0.0),
            (0.84, -0.3, 0.0),
            (0.84, 0.03, 0.03),
            (0.80, 0.06, 0.02),
            (0.66, 0.06, 0.02),
            (0.62, 0.02, 0.02),
            (0.62, -0.3, 0.0),
        ]),
        56,
    )
    .moved(tube.x, tube.y, tube.z);
    let hole =
        Shape::lathe(&[(0.0, -0.1), (0.63, -0.1), (0.63, 0.012), (0.0, 0.012)].map(Vec2::from), 40)
            .moved(tube.x, tube.y, tube.z);
    let number =
        label("42", "R", 0.85, 0.11, 0.012).turned_x(-90.0).moved(6.6, LAST_TOP - 0.004, 0.03);

    // The plate below the heel, with four nails.
    let edges: Vec<(f32, f32, f32)> = (0..=24)
        .map(|i| 0.42 + 5.7 * (i as f32 / 24.0).powf(1.9))
        .map(|t| (t, last_sole(t)))
        .map(|(t, (middle, half))| {
            (t + last_back(t, 0.0), middle + half - 0.12, middle - half + 0.12)
        })
        .collect();
    let mut outline: Vec<Vec2> = edges.iter().map(|&(x, outer, _)| Vec2::new(x, outer)).collect();
    outline.extend(edges.iter().rev().map(|&(x, _, inner)| Vec2::new(x, inner)));
    let plate = plate(&Outline::new(outline), LAST_PLATE + 0.01, 0.03, 0.05).turned_x(90.0).moved(
        0.0,
        LAST_PLATE + 0.01,
        0.0,
    );
    let nails = Shape::join([(1.5, 0.0), (3.4, 1.7), (3.4, -1.6), (5.4, 0.1)].map(|(x, z)| {
        Shape::lathe(&[(0.0, 0.004), (0.17, 0.004), (0.17, 0.05), (0.0, 0.05)].map(Vec2::from), 20)
            .moved(x, -0.005, z)
    }));

    let to_middle = |s: Shape| s.moved(-LAST / 2.0, 0.0, 0.0);
    let wood = Surface::maple()
        .along(Vec3::X)
        .colors(Color::srgb(0.80, 0.60, 0.38), Color::srgb(0.62, 0.41, 0.23))
        .gloss(0.45)
        .age(0.55)
        .seed(0.7);
    ToolModel::default()
        .part("body", wood, to_middle(body))
        .part("pins", Surface::steel().along(Vec3::X).age(0.6).seed(1.1), to_middle(pins))
        .part(
            "rim",
            Surface::steel()
                .around(Vec3::Y)
                .centred(tube - Vec3::X * LAST / 2.0)
                .age(0.55)
                .seed(1.6),
            to_middle(rim),
        )
        .part("hole", Surface::ink().roughness(0.95).seed(2.0), to_middle(hole))
        .part("number", Surface::ink().age(0.5).seed(2.3), to_middle(number))
        .part("heel_plate", Surface::steel().along(Vec3::X).age(0.7).seed(2.9), to_middle(plate))
        .part("nails", Surface::steel().age(0.9).seed(3.2), to_middle(nails))
        .view("side", Vec3::new(0.0, 5.6, 0.0), Vec3::new(0.15, 0.2, 1.0), 33.0)
        .view("inner_side", Vec3::new(0.0, 5.6, 0.0), Vec3::new(0.5, 0.3, -1.0), 33.0)
        .view("top", Vec3::new(-7.5, LAST_TOP - 0.5, 0.0), Vec3::new(-0.4, 1.0, 0.8), 14.0)
        .view("toe", Vec3::new(5.0, 3.0, 0.0), Vec3::new(1.0, 0.9, 0.35), 24.0)
}

// ---------------------------------------------------------------- lasting pliers

/// The height of the pivot, and its distance to the front of the line of the jaws.
const PLIERS_PIVOT: Vec3 = Vec3::new(1.0, 4.7, 0.0);
const PLIERS_TOP: f32 = 21.5;
/// The teeth are on the first part of the jaws. Each tooth is this high.
const TEETH_TOP: f32 = 1.25;
const TEETH_PITCH: f32 = 0.125;

/// The middle of the closed jaws. The nose of the pliers bends to -X.
fn pliers_line(y: f32) -> f32 {
    curve(&[(0.0, 0.0), (0.9, 0.12), (1.9, 0.48), (3.2, 0.90), (4.7, 1.0), (PLIERS_TOP, 1.0)], y)
}

/// One row across a half of the pliers.
struct PliersRow {
    /// From the middle line to the middle of the bar, and half of its width.
    out: f32,
    wide: f32,
    /// The middle and half of the depth (z).
    z: f32,
    deep: f32,
}

/// The half with its jaw on the +X side. Its handle is on the -X side.
fn pliers_row(y: f32) -> PliersRow {
    let out = [
        (0.0, 0.17),
        (0.9, 0.31),
        (2.0, 0.56),
        (3.0, 0.60),
        (3.9, 0.30),
        (4.7, 0.0),
        (5.5, -0.32),
        (6.6, -0.80),
        (9.0, -1.45),
        (13.0, -1.80),
        (17.5, -1.70),
        (20.0, -1.85),
        (PLIERS_TOP, -2.15),
    ];
    let wide = [
        (0.0, 0.16),
        (0.9, 0.30),
        (2.0, 0.42),
        (3.0, 0.46),
        (3.9, 0.58),
        (4.7, 0.70),
        (5.5, 0.58),
        (6.6, 0.42),
        (9.0, 0.34),
        (13.0, 0.32),
        (PLIERS_TOP, 0.34),
    ];
    let deep = [
        (0.0, 1.0),
        (0.6, 0.98),
        (1.6, 0.70),
        (2.6, 0.50),
        (3.4, 0.32),
        (6.0, 0.32),
        (7.4, 0.42),
        (13.0, 0.46),
        (PLIERS_TOP, 0.48),
    ];
    let lap = ramp(2.3, 3.4, y) * (1.0 - ramp(5.9, 7.4, y));
    PliersRow { out: curve(&out, y), wide: curve(&wide, y), z: 0.335 * lap, deep: curve(&deep, y) }
}

/// A bar along one half, from height `low` to `high`. `more` makes it thicker, for the grips.
fn pliers_bar(heights: &[f32], more: f32, power: impl Fn(f32) -> f32) -> Shape {
    let (low, high) = (heights[0], heights[heights.len() - 1]);
    let middle = |y: f32| {
        let r = pliers_row(y);
        Vec3::new(pliers_line(y) + r.out, y, r.z)
    };
    let rings: Vec<Vec<Vec3>> = heights
        .iter()
        .map(|&y| {
            let r = pliers_row(y);
            let way = (middle(y + 0.02) - middle(y - 0.02)).with_z(0.0).normalize();
            // The section stands flat at the nose and follows the bar higher up.
            let side =
                Vec3::new(way.y, -way.x, 0.0).lerp(Vec3::X, 1.0 - ramp(1.0, 5.0, y)).normalize();
            let end = (0.86 + 0.14 * dome(y - low, 0.05)) * dome(high - y, 0.42).max(0.05);
            let tooth = if y > 0.06 && y < TEETH_TOP {
                0.055 * ((y / TEETH_PITCH).rem_euclid(1.0) * 2.0 - 1.0).abs()
            } else {
                0.0
            };
            soft_square(power(y), 40)
                .iter()
                .map(|p| {
                    let x = p.x * (r.wide + more) * end;
                    // The teeth are only on the flat inner side.
                    let cut = if p.x < -0.93 { tooth } else { 0.0 };
                    middle(y) + side * (x + cut) + Vec3::Z * (p.y * (r.deep + more) * end)
                })
                .collect()
        })
        .collect();
    Shape::loft(&rings)
}

/// The other half: the same form on the other side of the middle line.
fn other_half(s: Shape) -> Shape {
    s.bent(|p| {
        let line = pliers_line(p.y);
        // Two mirrors make one turn, so the faces still point outward.
        Vec3::new(2.0 * line - p.x, p.y, -p.z)
    })
}

/// Lasting pliers. The wide jaws hold the edge of a shoe upper, and the lug is a small hammer.
///
/// The jaws point down, and the handles go up. The origin is the middle of the closed jaws.
/// Joints `upper_half` and `lower_half`: give both the same value. At 0 the jaws are closed.
pub fn lasting_pliers() -> ToolModel {
    let mut heights: Vec<f32> = vec![0.0, 0.004, 0.015];
    heights.extend(
        (1..=(TEETH_TOP / TEETH_PITCH * 4.0) as usize).map(|i| i as f32 * TEETH_PITCH / 4.0),
    );
    heights.extend((1..=70).map(|i| {
        let t = i as f32 / 70.0;
        TEETH_TOP + (14.0 - TEETH_TOP) * (0.45 * t + 0.55 * t * t)
    }));
    heights.dedup_by(|a, b| (*a - *b).abs() < 1e-3);
    let power = |y: f32| 7.0 - 3.6 * ramp(1.5, 5.0, y) - 0.8 * ramp(5.5, 8.0, y);
    let bar = pliers_bar(&heights, 0.0, power).marked(|p, m| {
        // Dirt stays between the teeth.
        let y = p.y / TEETH_PITCH;
        let deep = if p.y < TEETH_TOP { (y.rem_euclid(1.0) * 2.0 - 1.0).abs() } else { 0.0 };
        let inner = f32::from(p.x - pliers_line(p.y) < 0.09);
        Mark { dirt: m.dirt.max(0.7 * deep * inner), ..m }
    });
    let grips = pliers_bar(&rows(11.6, PLIERS_TOP, 44, &[]), 0.10, |_| 2.6);

    // The lug is on the -X side of the lower half.
    let lug_y = 2.75;
    let lug = {
        let ring = |out: f32, size: Vec2, power: f32| -> Vec<Vec3> {
            soft_square(power, 40)
                .iter()
                .map(|p| Vec3::new(-out, p.y * size.y, p.x * size.x))
                .collect()
        };
        let face = |i: usize| {
            let a = FRAC_PI_2 * i as f32 / 4.0;
            let s = 1.0 - 0.05 * (1.0 - a.cos());
            ring(1.46 + 0.05 * a.sin(), Vec2::new(0.60, 0.60) * s, 4.5)
        };
        let mut rings = vec![
            ring(0.0, Vec2::new(0.44, 0.52), 3.0),
            ring(0.35, Vec2::new(0.44, 0.50), 3.0),
            ring(0.62, Vec2::new(0.45, 0.46), 3.2),
            ring(0.95, Vec2::new(0.48, 0.48), 3.8),
            ring(1.25, Vec2::new(0.58, 0.58), 4.5),
        ];
        rings.extend((0..=4).map(face));
        Shape::loft(&rings).turned_z(-14.0).moved(pliers_line(lug_y) - 0.55, lug_y, 0.0)
    };

    // The pivot is a rivet with a low round head on each side.
    let rivet = {
        let mut half: Vec<Vec2> = (0..=8)
            .map(|i| {
                let a = FRAC_PI_2 * i as f32 / 8.0;
                Vec2::new(0.42 * a.sin(), 0.70 + 0.13 * a.cos())
            })
            .collect();
        half[0].x = 0.0;
        half.extend([Vec2::new(0.42, 0.62), Vec2::new(0.2, 0.62)]);
        let mut p: Vec<Vec2> = half.iter().map(|p| Vec2::new(p.x, -p.y)).collect();
        p.extend(half.iter().rev());
        Shape::lathe(&p, 48).turned_x(90.0).moved(PLIERS_PIVOT.x, PLIERS_PIVOT.y, 0.0)
    };

    let steel = Surface::steel()
        .along(Vec3::Y)
        .colors(Color::srgb(0.66, 0.66, 0.67), Color::srgb(0.30, 0.26, 0.22))
        .roughness(0.30)
        .age(0.5);
    let red = Surface::plastic(Color::srgb(0.36, 0.055, 0.045)).roughness(0.36).gloss(0.2).age(0.4);
    let joint = |name, axis, parts| Joint {
        name,
        origin: PLIERS_PIVOT,
        axis,
        motion: Motion::Turn,
        range: (0.0, 16.0),
        start: 5.0,
        parts,
    };
    let upper = vec![
        part("bar", steel.seed(1.0), bar.clone()),
        part("grip", red.seed(2.0), grips.clone()),
        part("rivet", Surface::steel().around(Vec3::Z).age(0.4).seed(3.0), rivet),
    ];
    let lower = vec![
        part("bar", steel.seed(4.0), other_half(bar)),
        part("lug", steel.along(Vec3::Z).seed(5.0), lug),
        part("grip", red.seed(6.0), other_half(grips)),
    ];
    let model = ToolModel::default().joint(joint("upper_half", Vec3::Z, upper)).joint(joint(
        "lower_half",
        Vec3::NEG_Z,
        lower,
    ));
    settled(model, lying(0.0))
        .view("jaws", Vec3::new(0.3, 1.6, 0.0), Vec3::new(0.7, 0.25, 1.0), 6.5)
        .view("teeth", Vec3::new(0.0, 0.6, 0.0), Vec3::new(0.35, -0.5, 1.0), 3.4)
        .view("pivot", PLIERS_PIVOT, Vec3::new(-0.5, 0.3, 1.0), 8.0)
}
