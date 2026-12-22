//! Tools that make leather thinner or cut a groove: French skiver, splitter and V-gouge.

use std::f32::consts::FRAC_PI_2;

use bevy::color::Color;
use bevy::math::{Quat, Vec2, Vec3};
use bevy::transform::components::Transform;

use crate::model::{Joint, Motion, ToolModel};
use crate::noise::fbm;
use crate::outline::{Outline, circle, round_corners, slot, smooth};
use crate::shape::Shape;
use crate::surface::Surface;
use crate::tools::cutting::{knurl, no_wear, part, slotted_head, soft_step};
use crate::tools::edge::{curve, mix, rows, turned_corners};
use crate::tools::later::cut::{dusty, flat_ring};
use crate::tools::later::kit::{ferrule, settled, turned_handle};
use crate::tools::marking::plate;

// ---------------------------------------------------------------- shared helpers

/// Bends a tool that stands along +Y. The part below `start` keeps its place. After `end`, the
/// tool is straight again, and it leans to +X by `degrees`.
fn cranked(s: Shape, start: f32, end: f32, degrees: f32) -> Shape {
    let radius = (end - start) / degrees.to_radians();
    s.bent(|p| {
        if p.y <= start {
            return p;
        }
        let a = (p.y.min(end) - start) / radius;
        let rest = (p.y - end).max(0.0);
        let (way, side) = (Vec2::new(a.sin(), a.cos()), Vec2::new(a.cos(), -a.sin()));
        let middle = Vec2::new(radius * (1.0 - a.cos()), start + radius * a.sin());
        let at = middle + way * rest + side * p.x;
        Vec3::new(at.x, at.y, p.z)
    })
}

/// The wooden handle of a pushed tool, with its end at `low`. The end is wide for the palm.
fn palm_handle(low: f32, seed: f32) -> Shape {
    let form = [
        (0.46, 0.0),
        (0.58, 0.10),
        (0.60, 0.30),
        (0.53, 0.55),
        (0.56, 1.10),
        (0.72, 2.10),
        (0.90, 3.40),
        (0.98, 4.60),
        (0.98, 5.60),
        (1.12, 6.60),
        (1.23, 7.50),
        (1.29, 8.20),
        (1.13, 8.85),
        (0.74, 9.25),
        (0.28, 9.36),
    ]
    .map(|(r, y)| (r, y + low));
    let grooves =
        [(low + 0.62, 0.028, 0.028), (low + 5.55, 0.022, 0.02), (low + 5.68, 0.022, 0.02)];
    turned_handle(&form, &grooves, 72, seed)
}

/// Sets the working angle: the tool leans back to -X, and `degrees` is its angle to the leather.
fn working(s: Shape, degrees: f32) -> Shape {
    s.turned_z(90.0 - degrees)
}

// ---------------------------------------------------------------- french skiver

/// The steel of the French skiver before the bend. It has raised sides and a sharp front.
fn skiver_steel() -> Shape {
    let mut heights = vec![0.0, 0.03, 0.08, 0.16, 0.26, 0.36, 0.48, 0.62, 0.8, 1.0];
    heights.extend((1..=22).map(|i| 1.0 + 5.4 * i as f32 / 22.0));
    let rings: Vec<Vec<Vec3>> = heights
        .iter()
        .map(|&u| {
            let floor = curve(
                &[
                    (0.0, 0.003),
                    (0.36, 0.075),
                    (0.6, 0.085),
                    (2.2, 0.10),
                    (3.0, 0.22),
                    (4.0, 0.40),
                    (6.4, 0.44),
                ],
                u,
            );
            let side = curve(
                &[
                    (0.0, 0.0),
                    (0.4, 0.12),
                    (0.9, 0.29),
                    (1.5, 0.34),
                    (2.1, 0.30),
                    (3.0, 0.03),
                    (3.4, 0.0),
                    (6.4, 0.0),
                ],
                u,
            );
            let half = curve(
                &[(0.0, 0.56), (0.8, 0.58), (1.9, 0.56), (2.8, 0.34), (3.8, 0.225), (6.4, 0.225)],
                u,
            );
            let wall = 0.085 * soft_step(0.0, 0.4, u) + 0.004;
            // The channel has round lower corners. The bar behind it is almost round.
            let low = (0.16f32).min((floor + side) * 0.48).max(0.0015);
            let arc = |centre: Vec2, r: Vec2, from: f32| {
                (0..=6).map(move |i| {
                    let a = from + FRAC_PI_2 * i as f32 / 6.0;
                    centre + r * Vec2::from_angle(a)
                })
            };
            let top = floor + side;
            let mut right: Vec<Vec2> =
                arc(Vec2::new(half - low, low), Vec2::splat(low), -FRAC_PI_2).collect();
            let rim = (wall * 0.35).min(top * 0.3);
            let bar = soft_step(2.4, 3.6, u);
            let rim = mix(rim, 0.16, bar);
            right.extend(arc(Vec2::new(half - rim, top - rim), Vec2::splat(rim), 0.0));
            // The inner side, from the rim to the floor.
            let inner = mix(half - wall, half * 0.5, bar).max(0.01);
            let fillet = (side * 0.45).min(0.12);
            right.push(Vec2::new(inner, top - rim * 0.3 * (1.0 - bar)));
            right.extend((0..=5).map(|i| {
                let a = FRAC_PI_2 * i as f32 / 5.0;
                Vec2::new(inner - fillet + fillet * a.cos(), floor + fillet - fillet * a.sin())
            }));
            let left = right.iter().rev().map(|p| Vec2::new(-p.x, p.y));
            // x of the ring is across the tool (z), and y is up from the flat lower face (x).
            right.iter().copied().chain(left).map(|p| Vec3::new(p.y, u, p.x)).collect()
        })
        .collect();
    Shape::loft(&rings)
}

/// French skiver, also called French edger. The player pushes it to +X.
/// The origin is the middle of the cutting edge. The flat lower side looks to the leather.
pub fn french_skiver() -> ToolModel {
    let (start, end, bend) = (3.0, 6.2, 16.0);
    // The bar is not in the middle of the channel, so the handle moves to the bar.
    let off = 0.22;
    let set = |s: Shape| working(cranked(s, start, end, bend), 20.0);
    let axis = {
        let a = (90.0f32 - 20.0 - bend).to_radians();
        Vec3::new(-a.sin(), a.cos(), 0.0)
    };
    let on_axis = set(Shape::block(Vec3::splat(0.01), 0.001).moved(off, 7.0, 0.0)).bounds().0;
    let steel = Surface::steel().along(axis).roughness(0.22).age(0.35);
    let model = ToolModel::default()
        .part("steel", steel.seed(0.3), set(skiver_steel()))
        .part(
            "ferrule",
            Surface::brass().around(axis).centred(on_axis).age(0.4).seed(0.7),
            set(ferrule((0.37, 6.1), (0.50, 7.35), 64).moved(off, 0.0, 0.0)),
        )
        .part(
            "handle",
            Surface::rosewood()
                .colors(Color::srgb(0.62, 0.36, 0.17), Color::srgb(0.33, 0.16, 0.07))
                .along(axis)
                .age(0.45)
                .seed(1.9),
            set(palm_handle(7.3, 2.0).moved(off, 0.0, 0.0)),
        )
        .view("edge", Vec3::new(-0.7, 0.4, 0.0), Vec3::new(0.8, 0.8, 0.7), 3.6)
        .view("side", Vec3::new(-2.6, 1.1, 0.0), Vec3::new(0.15, 0.25, 1.0), 7.5)
        .view("handle", axis * 11.5, Vec3::new(0.3, 0.8, 1.0), 11.0);
    // The channel looks up.
    settled(model, Quat::from_rotation_z((20.0 + bend).to_radians()))
}

// ---------------------------------------------------------------- v-gouge

/// The steel of the gouge before the bend: a sharp V channel that goes over into a square bar.
fn gouge_steel() -> Shape {
    let mut heights = vec![0.0, 0.02, 0.06, 0.12, 0.20, 0.30, 0.45, 0.7];
    heights.extend((1..=22).map(|i| 0.7 + 5.6 * i as f32 / 22.0));
    let rings: Vec<Vec<Vec3>> = heights
        .iter()
        .map(|&u| {
            // The front is ground at an angle, so the upper corners are a little behind.
            let bar = soft_step(1.7, 3.0, u);
            let high = mix(0.34, 0.40, bar);
            let half = mix(0.34, 0.20, bar);
            let wall = mix(0.075, 0.30, bar) * soft_step(-0.02, 0.24, u) + 0.004;
            let lowest = mix(0.012, 0.20, bar);
            let corners = [
                Vec2::new(lowest * 0.7, 0.0),
                Vec2::new(half, high - lowest * bar),
                Vec2::new(
                    (half - wall * 0.75).max(half * 0.5 * bar),
                    high + wall * 0.25 * (1.0 - bar),
                ),
                Vec2::new(0.012, mix(wall * 1.25, high + 0.02, bar)),
            ];
            let left = corners.iter().rev().map(|p| Vec2::new(-p.x, p.y));
            let ring: Vec<Vec2> = corners.iter().copied().chain(left).collect();
            round_corners(&ring, mix(0.006, 0.05, bar), 2)
                .iter()
                .map(|p| Vec3::new(p.y, u + 0.25 * p.y * (1.0 - bar), p.x))
                .collect()
        })
        .collect();
    Shape::loft(&rings)
}

/// V-gouge with a depth sole. The player pushes it to +X.
/// The origin is the lowest point of the V. The sole slides on the leather at y = `depth`.
pub fn v_gouge() -> ToolModel {
    let (start, end, bend, low) = (3.4, 6.0, 12.0, 30.0);
    let off = 0.20;
    let set = |s: Shape| working(cranked(s, start, end, bend), low);
    let axis = {
        let a = (90.0 - low - bend).to_radians();
        Vec3::new(-a.sin(), a.cos(), 0.0)
    };
    let on_axis = set(Shape::block(Vec3::splat(0.01), 0.001).moved(off, 7.0, 0.0)).bounds().0;

    // The sole: a small plate with an open slot for the V, and a post with a clamp screw.
    let opening = [
        (0.42, 0.62),
        (0.42, 0.40),
        (-0.95, 0.40),
        (-1.20, 0.22),
        (-1.20, -0.22),
        (-0.95, -0.40),
        (0.42, -0.40),
        (0.42, -0.62),
        (0.25, -0.75),
        (-2.35, -0.75),
        (-2.55, -0.55),
        (-2.55, 0.55),
        (-2.35, 0.75),
        (0.25, 0.75),
    ]
    .map(Vec2::from);
    let sole =
        plate(&Outline::new(round_corners(&opening, 0.09, 3)), 0.16, 0.035, 0.02).turned_x(-90.0);
    let hole = slot(Vec2::new(-2.0, 1.30), Vec2::new(-2.0, 1.62), 0.23, 10);
    let post = Outline::new(round_corners(
        &[(-2.42, 0.1), (-1.52, 0.1), (-1.60, 0.9), (-1.60, 2.15), (-2.36, 2.15), (-2.42, 0.9)]
            .map(Vec2::from),
        0.12,
        4,
    ));
    let cheek = plate(&post.with_hole(hole), 0.15, 0.03, 0.02);
    let post = cheek.clone().moved(0.0, 0.0, 0.225).and(cheek.moved(0.0, 0.0, -0.375));
    let screw_at = Vec3::new(-2.0, 1.42, 0.0);
    let grip = knurl(0.34, 0.026, 26, 0.105, 0.0, 0.30)
        .and(turned_corners(
            &[(0.0, -0.05, 0.0), (0.33, -0.05, 0.02), (0.33, 0.35, 0.03), (0.0, 0.35, 0.0)],
            56,
        ))
        .turned_x(90.0)
        .moved(screw_at.x, screw_at.y, 0.44);
    let end_nut = turned_corners(
        &[
            (0.0, 0.0, 0.0),
            (0.30, 0.0, 0.02),
            (0.30, 0.13, 0.03),
            (0.13, 0.14, 0.0),
            (0.13, 0.24, 0.02),
            (0.0, 0.24, 0.0),
        ],
        40,
    )
    .turned_x(-90.0)
    .moved(screw_at.x, screw_at.y, -0.375);

    let steel = Surface::steel().roughness(0.24).age(0.35);
    let sliding = Joint {
        name: "sole",
        origin: Vec3::ZERO,
        axis: Vec3::Y,
        motion: Motion::Slide,
        range: (0.05, 0.28),
        start: 0.15,
        parts: vec![
            part("sole", steel.along(Vec3::X).age(0.45).seed(0.5), sole),
            part("post", steel.along(Vec3::Y).seed(0.8), post),
            part("screw", Surface::brass().around(Vec3::Z).centred(screw_at).seed(0.2), grip),
            part("nut", Surface::brass().around(Vec3::Z).centred(screw_at).seed(0.4), end_nut),
        ],
    };
    let model = ToolModel::default()
        .part("steel", steel.along(axis).roughness(0.2).seed(0.3), set(gouge_steel()))
        .part(
            "ferrule",
            Surface::brass().around(axis).centred(on_axis).age(0.4).seed(1.7),
            set(ferrule((0.37, 5.9), (0.50, 7.15), 64).moved(off, 0.0, 0.0)),
        )
        .part(
            "handle",
            Surface::walnut().along(axis).age(0.45).gloss(0.45).seed(3.3),
            set(palm_handle(7.1, 6.0).moved(off, 0.0, 0.0)),
        )
        .joint(sliding)
        .view("edge", Vec3::new(-0.4, 0.35, 0.0), Vec3::new(1.0, 0.45, 0.6), 2.8)
        .view("sole", Vec3::new(-1.4, 0.9, 0.0), Vec3::new(0.35, 0.45, 1.0), 6.0)
        .view("handle", axis * 11.0, Vec3::new(0.3, 0.8, 1.0), 11.0);
    // The tool lies on its side, so the sole does not touch the bench with its edge.
    settled(
        model,
        Quat::from_rotation_x(-FRAC_PI_2) * Quat::from_rotation_z((low + bend).to_radians()),
    )
}

// ---------------------------------------------------------------- splitter

/// The height of the blade when it touches the roller.
const BLADE_TOP: f32 = 5.1;
const ROLLER: f32 = 1.15;
/// The middle of the side frames is this far from the middle of the tool.
const FRAME: f32 = 8.6;

/// The left side frame, of cast iron. It stands on the base. Its inner face is at x = 0.
fn splitter_frame() -> Shape {
    let axle = BLADE_TOP + ROLLER;
    let form = smooth(
        &[
            (-4.6, 1.0),
            (0.0, 1.0),
            (5.2, 1.0),
            (5.5, 1.5),
            (5.0, 2.1),
            (4.6, 3.2),
            (4.2, 4.6),
            (3.0, 5.4),
            (1.9, axle + 0.3),
            (1.25, axle + 1.35),
            (0.0, axle + 1.85),
            (-1.25, axle + 1.35),
            (-1.85, axle),
            (-2.0, 4.6),
            (-2.7, 3.1),
            (-4.4, 2.2),
            (-5.0, 1.6),
        ]
        .map(Vec2::from),
        4,
        true,
    );
    let window = smooth(
        &[(-1.3, 2.1), (0.8, 1.95), (2.9, 2.2), (2.9, 3.1), (1.0, 3.3), (-0.6, 3.5)]
            .map(Vec2::from),
        6,
        true,
    );
    // Round edges and a raised border, as from a sand mould.
    let deep = 1.3;
    let mut levels: Vec<(f32, f32)> = (0..=4)
        .map(|i| {
            let a = FRAC_PI_2 * i as f32 / 4.0;
            (0.14 * (1.0 - a.sin()), 0.14 * (1.0 - a.cos()))
        })
        .collect();
    levels.extend(levels.clone().iter().rev().map(|&(d, z)| (d, deep - z)));
    levels.extend([(0.30, deep), (0.40, deep - 0.09), (0.46, deep - 0.10)]);
    let boss = turned_corners(
        &[
            (0.0, deep - 0.3, 0.0),
            (1.15, deep - 0.3, 0.0),
            (1.05, deep + 0.18, 0.06),
            (0.0, deep + 0.18, 0.0),
        ],
        64,
    )
    .turned_x(90.0)
    .moved(0.0, axle, 0.0);
    // The outline is in the z-y plane. Its depth goes to -X.
    Shape::extrude_levels(&Outline::new(form).with_hole(window), &levels)
        .and(boss)
        .turned_y(-90.0)
        .bent(|p| p + Vec3::new(1.0, 0.3, 0.3) * 0.02 * fbm(p * 1.1, 2))
}

/// Bench splitter for straps up to 15 cm wide. The player pulls the leather to +Z, between the
/// roller and the blade. The origin is the middle of the lower face.
pub fn splitter() -> ToolModel {
    let axle = BLADE_TOP + ROLLER;
    let inner = FRAME - 0.65;
    let iron = Surface::paint(Color::srgb(0.075, 0.15, 0.125))
        .colors(Color::srgb(0.075, 0.15, 0.125), Color::srgb(0.36, 0.35, 0.34))
        .roughness(0.42)
        .relief(0.9)
        .age(0.5);
    let steel = Surface::steel().age(0.4);

    // The base with four holes for screws.
    let corner = Vec2::new(10.6, 4.5);
    let mut base = Outline::new(round_corners(
        &[(12.0, 6.0), (-12.0, 6.0), (-12.0, -6.0), (12.0, -6.0)].map(Vec2::from),
        1.0,
        8,
    ));
    let holes =
        [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)].map(|(x, y)| corner * Vec2::new(x, y));
    for at in holes {
        base = base.with_hole(circle(at, 0.32, 28));
    }
    let base = plate(&base, 1.05, 0.16, 0.06).turned_x(-90.0);
    let bolts = Shape::join(holes.iter().enumerate().map(|(i, at)| {
        slotted_head(0.55, 0.24, 0.1, 0.09).turned_y(33.0 + 50.0 * i as f32).moved(at.x, 1.05, at.y)
    }));

    let frame = splitter_frame();
    let mirror = Transform::from_scale(Vec3::new(-1.0, 1.0, 1.0));
    let frames =
        frame.clone().moved(-inner, 0.0, 0.0).and(frame.placed(mirror).moved(inner, 0.0, 0.0));
    // Two round rods hold the frames together.
    let along_x = |s: Shape, y: f32, z: f32| s.turned_z(-90.0).moved(0.0, y, z);
    let rod = |r: f32, half: f32| {
        turned_corners(
            &[(0.0, -half, 0.0), (r, -half, 0.05), (r, half, 0.05), (0.0, half, 0.0)],
            48,
        )
    };
    let out = inner + 1.3;
    let rods =
        along_x(rod(0.36, inner + 0.1), 1.9, 4.2).and(along_x(rod(0.36, inner + 0.1), 1.9, -3.4));
    let cap = |side: f32| {
        turned_corners(
            &[
                (0.0, 0.0, 0.0),
                (0.62, 0.0, 0.04),
                (0.62, 0.20, 0.06),
                (0.30, 0.24, 0.04),
                (0.30, 0.42, 0.05),
                (0.0, 0.42, 0.0),
            ],
            48,
        )
        .turned_z(-90.0 * side)
        .moved(side * (out + 0.16), axle, 0.0)
    };
    let caps = cap(1.0).and(cap(-1.0));

    // The roller. Fine lines on it hold the leather.
    let half = inner - 0.12;
    let roller = Shape::lathe_with(
        &[
            (0.0, -half),
            (0.62, -half),
            (0.62, -half + 0.25),
            (ROLLER - 0.05, -half + 0.25),
            (ROLLER, -half + 0.30),
            (ROLLER, half - 0.30),
            (ROLLER - 0.05, half - 0.25),
            (0.62, half - 0.25),
            (0.62, half),
            (0.0, half),
        ]
        .map(Vec2::from),
        108,
        |a, _| -0.012 * (0.5 + 0.5 * (a * 27.0).cos()).powi(2),
    );
    let axle_at = Vec3::new(0.0, axle, 0.0);

    // The blade is flat above and has a long bevel below. It goes down a little to +Z.
    let wide = 7.6;
    let section = [
        (0.0, 0.0),
        (0.012, 0.004),
        (4.6, 0.004),
        (4.64, -0.03),
        (4.64, -0.33),
        (4.6, -0.36),
        (1.45, -0.36),
        (0.03, -0.016),
    ];
    let blade = Shape::loft(
        &[-wide, -wide + 0.03, wide - 0.03, wide]
            .map(|x| section.map(|(z, y)| Vec3::new(x, y, z)).to_vec()),
    )
    .turned_x(11.0)
    .moved(0.0, BLADE_TOP, 0.0);
    // The bed below the blade, with a flat cap and three screws above.
    let bed_form = Outline::new(round_corners(
        &[(1.35, -0.36), (4.9, -0.36), (4.9, -1.35), (3.6, -1.75), (2.2, -1.75), (1.35, -0.9)]
            .map(Vec2::from),
        0.14,
        4,
    ));
    let lay = |s: Shape| {
        // From the x-y plane with depth z to the z-y plane with depth -x.
        s.turned_y(-90.0).moved(half - 0.05, 0.0, 0.0).turned_x(11.0).moved(0.0, BLADE_TOP, 0.0)
    };
    let bed = lay(plate(&bed_form, 2.0 * half - 0.1, 0.05, 0.04));
    let clamp_form = Outline::new(round_corners(
        &[(2.5, 0.004), (4.5, 0.004), (4.5, 0.30), (4.2, 0.42), (2.9, 0.34), (2.5, 0.14)]
            .map(Vec2::from),
        0.05,
        3,
    ));
    let clamp = lay(plate(&clamp_form, 2.0 * half - 0.8, 0.04, 0.03)).moved(-0.35, 0.0, 0.0);
    let screws = Shape::join([-5.2, 0.0, 5.2].map(|x| {
        slotted_head(0.42, 0.26, 0.09, 0.05)
            .turned_y(20.0 + x * 31.0)
            .moved(x, 0.36, 3.55)
            .turned_x(11.0)
            .moved(0.0, BLADE_TOP, 0.0)
    }));

    // The lever moves the blade. It is outside the right frame.
    let hinge = Vec3::new(out + 0.05, 3.9, 2.6);
    let arm: Vec<Vec<Vec3>> = rows(0.0, 7.4, 26, &[])
        .iter()
        .map(|&y| {
            let k = soft_step(0.4, 1.8, y);
            let side = 0.95 * soft_step(1.2, 4.6, y);
            flat_ring(Vec2::new(mix(0.22, 0.27, k), mix(0.62, 0.30, k)), 2.6, y, 32)
                .iter()
                .map(|p| *p + Vec3::new(0.34 + side, 0.0, 0.0))
                .collect()
        })
        .collect();
    let eye = turned_corners(
        &[
            (0.0, 0.0, 0.0),
            (0.86, 0.0, 0.04),
            (0.86, 0.56, 0.08),
            (0.44, 0.60, 0.04),
            (0.44, 0.80, 0.06),
            (0.0, 0.80, 0.0),
        ],
        56,
    )
    .turned_z(-90.0);
    let ball_at = Vec3::new(1.29, 7.8, 0.0);
    let ball = Shape::ball(Vec3::new(0.78, 0.86, 0.78), 40).moved(ball_at.x, ball_at.y, ball_at.z);
    let on_hinge = |s: Shape| s.turned_x(20.0).moved(hinge.x, hinge.y, hinge.z);

    let rolling = Joint {
        name: "roller",
        origin: axle_at,
        axis: Vec3::X,
        motion: Motion::Turn,
        range: (0.0, 360.0),
        start: 0.0,
        parts: vec![part(
            "roller",
            steel.around(Vec3::X).roughness(0.24).seed(0.6),
            along_x(roller, axle, 0.0),
        )],
    };
    let moving = Joint {
        name: "blade",
        origin: Vec3::ZERO,
        axis: -Vec3::Y,
        motion: Motion::Slide,
        range: (0.05, 0.6),
        start: 0.25,
        parts: vec![
            part(
                "blade",
                Surface::polished_steel().along(Vec3::Z).age(0.3).seed(0.2),
                no_wear(blade),
            ),
            part("bed", iron.seed(0.8), dusty(bed, |p| 0.4 * soft_step(3.9, 3.3, p.y))),
            part("clamp", steel.along(Vec3::X).seed(0.9), clamp),
            part("clamp_screws", steel.seed(0.4), screws),
        ],
    };
    let turning = Joint {
        name: "lever",
        origin: hinge,
        axis: Vec3::X,
        motion: Motion::Turn,
        range: (0.0, 60.0),
        start: 20.0,
        parts: vec![
            part(
                "lever",
                steel.along(Vec3::Y).roughness(0.26).seed(1.3),
                on_hinge(Shape::loft(&arm).and(eye)),
            ),
            part(
                "ball",
                Surface::plastic(Color::srgb(0.05, 0.05, 0.055))
                    .gloss(0.6)
                    .roughness(0.25)
                    .seed(0.3),
                on_hinge(ball),
            ),
        ],
    };
    ToolModel::default()
        .part("base", iron.seed(0.1), base)
        .part("frames", iron.seed(0.5), frames)
        .part("rods", steel.around(Vec3::X).centred(Vec3::new(0.0, 1.9, 4.2)).seed(0.7), rods)
        .part("caps", steel.around(Vec3::X).centred(axle_at).seed(0.2), caps)
        .part("bolts", steel.seed(1.1), bolts)
        .joint(rolling)
        .joint(moving)
        .joint(turning)
        .view("blade", Vec3::new(-3.0, 5.2, 0.0), Vec3::new(-0.45, 0.04, -1.0), 9.0)
        .view("bed", Vec3::new(0.0, 4.8, 2.0), Vec3::new(0.3, 0.9, 1.0), 17.0)
        .view("lever", Vec3::new(9.8, 6.6, 1.5), Vec3::new(1.0, 0.4, 0.8), 13.0)
}
