//! The stitching pony. All sizes are in cm.

use std::f32::consts::PI;

use bevy::color::Color;
use bevy::math::{Vec2, Vec3};
use bevy::transform::components::Transform;

use super::cutting::{label, part, points, slotted_head, soft_step, table};
use crate::model::{Joint, Motion, ToolModel};
use crate::noise::fbm;
use crate::outline::{Outline, arc, circle, round_each, rounded_rect, slot, smooth};
use crate::shape::{Shape, spiral};
use crate::surface::Surface;

const BASE_HIGH: f32 = 2.0;
/// The inner face of each jaw board.
const INNER: f32 = 1.25;
const JAW_LOW: f32 = 2.12;
const JAW_TOP: f32 = 29.6;
const BOLT: f32 = 15.0;
/// The middle of the hinge pin.
const HINGE: Vec2 = Vec2::new(2.33, INNER + 2.0 + 0.33);

fn outer_face(y: f32) -> f32 {
    // The upper part is thinner, so the hands have space.
    INNER + 2.0 - 0.75 * soft_step(19.0, 29.6, y)
}

fn half_width(y: f32) -> f32 {
    table(&[(2.0, 4.5), (9.0, 4.5)], y) - 0.95 * soft_step(8.0, 25.0, y)
}

/// A board along Y with round edges. A row is (y, half width, low z, high z).
fn board(rows: &[(f32, f32, f32, f32)], round: f32) -> Shape {
    const STEPS: usize = 5;
    let ring = |&(y, half, z0, z1): &(f32, f32, f32, f32), shrink: f32, y_more: f32| -> Vec<Vec3> {
        let r = (round - shrink).max(0.004);
        let corners = [
            (half - round, z1 - round, 0.0),
            (-half + round, z1 - round, 0.5),
            (-half + round, z0 + round, 1.0),
            (half - round, z0 + round, 1.5),
        ];
        corners
            .iter()
            .flat_map(|&(x, z, a)| arc(Vec2::new(x, z), r, PI * a, PI * (a + 0.5), STEPS))
            .map(|p| Vec3::new(p.x, y + y_more, p.y))
            .collect()
    };
    let mut rings = Vec::new();
    let (first, last) = (&rows[0], &rows[rows.len() - 1]);
    for i in 0..STEPS {
        let a = PI / 2.0 * i as f32 / STEPS as f32;
        rings.push(ring(first, round * (1.0 - a.sin()), round * (1.0 - a.cos())));
    }
    for row in rows {
        let y = row.0.clamp(first.0 + round, last.0 - round);
        rings.push(ring(row, 0.0, y - row.0));
    }
    for i in (0..STEPS).rev() {
        let a = PI / 2.0 * i as f32 / STEPS as f32;
        rings.push(ring(last, round * (1.0 - a.sin()), -round * (1.0 - a.cos())));
    }
    Shape::loft(&rings)
}

/// A jaw on the +Z side.
fn jaw(seed: f32, low: f32) -> Shape {
    let rows: Vec<_> = (0..=28)
        .map(|i| {
            let y = low + (JAW_TOP - low) * i as f32 / 28.0;
            (y, half_width(y), INNER, outer_face(y))
        })
        .collect();
    // Sandpaper in a hand does not make perfect edges.
    board(&rows, 0.17).bent(|p| p + Vec3::new(1.0, 0.0, 1.0) * 0.022 * fbm(p * 0.45 + seed, 2))
}

/// The glued block and the leather at the top of a jaw, on the +Z side.
struct Lip {
    block: Shape,
    glue: Shape,
    leather: Shape,
    leather_glue: Shape,
}

fn lip(seed: f32) -> Lip {
    let (low, high) = (25.6, JAW_TOP - 0.02);
    // The block gets thinner at its lower side.
    let front = |y: f32| 0.33 + 0.10 * (1.0 - soft_step(low, high, y));
    let body = |extra: f32, back: f32, front: &dyn Fn(f32) -> f32, round: f32, y0: f32, y1: f32| {
        let rows: Vec<_> = (0..=14)
            .map(|i| {
                let y = y0 + (y1 - y0) * i as f32 / 14.0;
                (y, half_width(y) + extra, front(y), back)
            })
            .collect();
        board(&rows, round)
    };
    let uneven = |p: Vec3| {
        let n = fbm(p * 1.3 + seed, 3);
        p + Vec3::new(0.03 * n, 0.02 * n, 0.0)
    };
    // The leather is a bit pressed where the work was.
    let face = |y: f32| 0.015 + 0.05 * (1.0 - soft_step(26.3, 28.9, y));
    Lip {
        block: body(-0.02, INNER + 0.02, &|y| front(y) + 0.012, 0.09, low, high),
        glue: Shape::block(
            Vec3::new(2.0 * half_width(27.6) + 0.015, high - low - 0.06, 0.03),
            0.012,
        )
        .moved(0.0, (low + high) / 2.0, INNER)
        .bent(uneven),
        leather: body(0.035, 0.345, &face, 0.05, low + 0.12, high + 0.05)
            .bent(|p| p + Vec3::Z * 0.018 * fbm(p * 1.1 + seed, 3) * f32::from(p.z < 0.2)),
        leather_glue: Shape::block(
            Vec3::new(2.0 * half_width(27.6) + 0.02, high - low - 0.26, 0.05),
            0.015,
        )
        .moved(0.0, (low + high) / 2.0 + 0.03, 0.355)
        .bent(uneven),
    }
}

fn swap_y_z(s: Shape) -> Shape {
    s.turned_x(90.0).placed(Transform::from_scale(Vec3::new(1.0, -1.0, 1.0)))
}

/// A hinge leaf that lies flat on y = 0. The pin is along X at z = 0, and the leaf goes to +Z.
/// It has three holes for flat screws.
fn leaf(width: f32, knuckles: &[usize]) -> (Shape, Shape) {
    const THICK: f32 = 0.15;
    const PIN_UP: f32 = 0.33;
    let deep = 2.05;
    let half = width / 2.0;
    let places = [Vec2::new(-half + 0.8, 1.42), Vec2::new(0.0, 0.98), Vec2::new(half - 0.8, 1.42)];
    let mut o = Outline::new(round_each(
        &[
            (Vec2::new(-half, 0.05), 0.0),
            (Vec2::new(half, 0.05), 0.0),
            (Vec2::new(half, deep), 0.12),
            (Vec2::new(-half, deep), 0.12),
        ],
        6,
    ));
    for p in places {
        o = o.with_hole(circle(p, 0.215, 28));
    }
    let levels = [
        (0.0, 0.0),
        (0.0, THICK - 0.03),
        (0.004, THICK - 0.015),
        (0.012, THICK - 0.004),
        (0.024, THICK),
        (0.04, THICK),
    ];
    // The outline is in x and z here. The upper side of the leaf is the visible side.
    let mut brass = swap_y_z(Shape::extrude_levels(&o, &levels));
    let each = width / 5.0;
    for &k in knuckles {
        let r = 0.27;
        let x0 = -half + each * k as f32 + 0.012;
        let long = each - 0.024;
        let roll = points([
            (0.0, 0.0),
            (r - 0.03, 0.0),
            (r - 0.009, 0.009),
            (r, 0.03),
            (r, long - 0.03),
            (r - 0.009, long - 0.009),
            (r - 0.03, long),
            (0.0, long),
        ]);
        brass.add(Shape::lathe(&roll, 36).turned_z(-90.0).moved(x0, PIN_UP, 0.0));
        // The leaf bends up into the roll.
        let bend = arc(Vec2::new(0.0, PIN_UP), r + 0.045, -PI / 2.0 - 0.5, -PI / 2.0 + 0.62, 10);
        let ring = |x: f32| -> Vec<Vec3> {
            let top = bend
                .iter()
                .rev()
                .map(|p| (*p - Vec2::new(0.0, PIN_UP)) * 0.8 + Vec2::new(0.0, PIN_UP));
            bend.iter()
                .copied()
                .map(|p| p.max(Vec2::new(-9.0, 0.0)))
                .chain([Vec2::new(0.6, 0.0), Vec2::new(0.6, THICK - 0.001)])
                .chain(top)
                .map(|p| Vec3::new(x, p.y, p.x))
                .collect()
        };
        brass.add(Shape::loft(&[ring(x0), ring(x0 + long)]));
    }
    let screws = Shape::join(places.iter().enumerate().map(|(i, p)| {
        slotted_head(0.232, 0.13, 0.055, 0.012)
            .turned_y(35.0 + 67.0 * i as f32 + 20.0 * width)
            .moved(p.x, THICK - 0.012 - 0.13, p.y)
    }));
    (brass, screws)
}

/// A wood plug over a sunk screw, and the glue line around it. It looks to +Y.
fn plug(turn: f32) -> (Shape, Shape) {
    let r = 0.48;
    let top = points([
        (0.0, -0.3),
        (r, -0.3),
        (r, 0.004),
        (r - 0.012, 0.012),
        (r - 0.03, 0.015),
        (0.0, 0.017),
    ]);
    let glue = points([(0.0, -0.3), (r + 0.02, -0.3), (r + 0.02, 0.002), (r, 0.004), (0.0, 0.004)]);
    (Shape::lathe(&top, 40).turned_y(turn), Shape::lathe(&glue, 40))
}

/// The wing nut. Its axis is Y, and its flat side is at y = 0.
fn wing_nut() -> Shape {
    let hub = Shape::lathe(
        &points([
            (0.43, 0.03),
            (0.47, 0.0),
            (0.78, 0.0),
            (0.81, 0.03),
            (0.81, 0.17),
            (0.79, 0.21),
            (0.75, 0.24),
            (0.72, 0.29),
            (0.705, 0.36),
            (0.665, 1.05),
            (0.65, 1.12),
            (0.62, 1.17),
            (0.57, 1.2),
            (0.5, 1.2),
            (0.43, 1.13),
        ]),
        80,
    );
    let ear = smooth(
        &points([
            (0.42, 0.22),
            (0.85, 0.36),
            (1.35, 0.72),
            (1.95, 1.02),
            (2.4, 1.45),
            (2.5, 2.0),
            (2.2, 2.43),
            (1.7, 2.42),
            (1.3, 2.05),
            (1.05, 1.5),
            (0.75, 1.13),
            (0.42, 1.0),
        ]),
        5,
        true,
    );
    // Round edges, a raised border and a flat place for the thumb.
    let thick = 0.32;
    let mut levels: Vec<(f32, f32)> = (0..=5)
        .map(|i| {
            let a = PI / 2.0 * i as f32 / 5.0;
            (0.15 * (1.0 - a.sin()), 0.15 * (1.0 - a.cos()))
        })
        .collect();
    levels.splice(0..0, [(0.33, 0.05), (0.29, 0.047), (0.26, 0.035), (0.22, 0.012), (0.19, 0.002)]);
    let other: Vec<_> = levels.iter().rev().map(|&(inward, z)| (inward, thick - z)).collect();
    levels.extend(other);
    let ear = Shape::extrude_levels(&Outline::new(ear), &levels)
        .moved(0.0, 0.0, -thick / 2.0)
        // The sand mould leaves a soft uneven skin.
        .bent(|p| p + Vec3::new(0.3, 0.3, 1.0) * 0.012 * fbm(p * 1.7, 2));
    hub.and(ear.clone()).and(ear.turned_y(180.0))
}

/// Beech clamp for hand stitching.
pub fn stitching_pony() -> ToolModel {
    let beech = Surface::beech().gloss(0.3);
    let glue = Surface::plastic(Color::srgb(0.58, 0.38, 0.20)).roughness(0.35).age(0.1);
    let steel = Surface::steel().age(0.35);
    let brass = Surface::brass().along(Vec3::X).age(0.45);
    let turn = |s: Shape| s.turned_y(180.0);

    // ---- base
    let base = Outline::new(rounded_rect(Vec2::ZERO, Vec2::new(30.0, 12.0), 1.1, 14))
        .with_hole(slot(Vec2::new(-12.9, -1.4), Vec2::new(-12.9, 1.4), 0.75, 20));
    let base = Shape::extrude_steps(&base, BASE_HIGH, 0.2, 6).turned_x(-90.0);
    let mark =
        label("NO", "2", 0.62, 0.085, 0.003).turned_x(-90.0).moved(9.6, BASE_HIGH - 0.0005, 3.9);

    // The block between the jaws, and a curved brace behind the fixed jaw.
    let spacer =
        board(&[(BASE_HIGH, 4.42, -INNER, INNER - 0.12), (7.6, 4.42, -INNER, INNER - 0.12)], 0.12);
    let mut side = smooth(
        &points([
            (-5.55, 2.0),
            (-5.45, 2.9),
            (-4.75, 4.1),
            (-3.95, 6.0),
            (-3.6, 8.3),
            (-3.22, 9.6),
        ]),
        8,
        false,
    );
    side.push(Vec2::new(-3.2, 2.0));
    let brace =
        Shape::extrude(&Outline::new(side), 2.2, 0.12).moved(0.0, 0.0, -1.1).turned_y(-90.0);
    let brace_glue = Shape::block(Vec3::new(2.24, 0.03, 2.3), 0.012)
        .moved(0.0, BASE_HIGH, -4.4)
        .and(Shape::block(Vec3::new(2.24, 7.4, 0.03), 0.012).moved(0.0, 5.8, -INNER - 2.0));
    let base_glue = Shape::block(Vec3::new(8.87, 0.035, 2.44), 0.015)
        .moved(0.0, BASE_HIGH, -0.06)
        .and(Shape::block(Vec3::new(8.98, 0.035, 1.98), 0.015).moved(0.0, BASE_HIGH, -INNER - 1.0))
        .and(Shape::block(Vec3::new(8.87, 5.4, 0.03), 0.012).moved(0.0, 4.85, -INNER));

    // Plugs hide the screws of the fixed jaw, of the block and of the brace.
    let mut plugs = Shape::default();
    let mut plug_glue = Shape::default();
    for (i, (x, y)) in [(-2.9, 3.7), (2.9, 3.7), (-2.9, 6.3), (2.9, 6.3)].into_iter().enumerate() {
        let (a, b) = plug(23.0 * i as f32);
        let put = |s: Shape| s.turned_x(-90.0).moved(x, y, -INNER - 2.0);
        plugs.add(put(a));
        plug_glue.add(put(b));
    }
    for (i, x) in [-1.0f32, 1.0].into_iter().enumerate() {
        let (a, b) = plug(50.0 * i as f32 + 9.0);
        let put =
            |s: Shape| s.turned_z(if x < 0.0 { 90.0 } else { -90.0 }).moved(x * 4.42, 4.9, -0.1);
        plugs.add(put(a));
        plug_glue.add(put(b));
    }

    // ---- jaws
    let fixed_lip = lip(3.0);
    let moving_lip = lip(8.0);
    let (base_leaf, base_screws) = leaf(6.0, &[0, 2, 4]);
    let base_leaf_put = |s: Shape| s.moved(0.0, BASE_HIGH, HINGE.y);
    let (jaw_leaf, jaw_screws) = leaf(6.0, &[1, 3]);
    // The second leaf stands on the outer face of the jaw.
    let jaw_leaf_put = |s: Shape| swap_y_z(s).moved(0.0, HINGE.x, INNER + 2.0);
    let pin = points([
        (0.0, 0.0),
        (0.12, 0.0),
        (0.155, 0.02),
        (0.16, 0.05),
        (0.16, 6.15),
        (0.155, 6.18),
        (0.12, 6.2),
        (0.0, 6.2),
    ]);
    let pin = Shape::lathe(&pin, 40).turned_z(-90.0).moved(-3.1, HINGE.x, HINGE.y);

    // ---- bolt, along +Z
    let along_z = |s: Shape, z: f32| s.turned_x(90.0).moved(0.0, BOLT, z);
    let back = -outer_face(BOLT);
    let mut dome = vec![
        Vec2::new(0.0, 0.02),
        Vec2::new(0.93, 0.02),
        Vec2::new(0.985, 0.035),
        Vec2::new(1.0, 0.07),
    ];
    dome.extend((1..=12).map(|i| {
        let a = PI / 2.0 * i as f32 / 12.0;
        Vec2::new(a.cos().max(0.0), 0.07 + 0.40 * a.sin())
    }));
    dome[15].x = 0.0;
    let bolt_end = 7.4;
    let bolt = along_z(Shape::lathe(&dome, 64).turned_x(180.0), back).and(along_z(
        Shape::lathe(&points([(0.0, 0.0), (0.4, 0.0), (0.4, 6.55), (0.35, 6.65), (0.0, 6.65)]), 48),
        back + 0.05,
    ));
    let thread_start = back + 6.6;
    let thread = along_z(Shape::screw(0.4, 0.055, 0.15, bolt_end - thread_start, 24), thread_start);
    let tip = points([(0.0, 0.0), (0.352, 0.0), (0.352, 0.05), (0.31, 0.085), (0.0, 0.09)]);
    let tip = along_z(Shape::lathe(&tip, 48), bolt_end - 0.01);
    let spring = spiral(|_| 0.68, 5.5, 2.34, 28);
    let spring = along_z(Shape::tube(&spring, 8, |_| 0.075), -1.17);

    // ---- washer and wing nut
    let front = outer_face(BOLT);
    let washer = Shape::lathe(
        &points([
            (0.43, 0.02),
            (0.45, 0.0),
            (1.17, 0.0),
            (1.2, 0.02),
            (1.2, 0.13),
            (1.19, 0.15),
            (1.165, 0.16),
            (0.46, 0.16),
            (0.43, 0.14),
        ]),
        96,
    );
    let lock = Shape::lathe(
        &points([
            (0.43, 0.16),
            (0.86, 0.16),
            (0.88, 0.18),
            (0.88, 0.29),
            (0.86, 0.31),
            (0.45, 0.31),
            (0.43, 0.29),
        ]),
        80,
    );
    let nut = Joint {
        // The nut moves along the bolt when the jaw opens: 13.9 * tan(angle of the jaw).
        name: "wing_nut",
        origin: Vec3::new(0.0, BOLT, front),
        axis: Vec3::Z,
        motion: Motion::Slide,
        range: (0.0, 2.5),
        start: 13.9 * 1f32.to_radians().tan(),
        parts: vec![
            part("washer", steel.around(Vec3::Z).seed(11.0), along_z(washer, front + 0.01)),
            part("small_washer", brass.around(Vec3::Z).seed(12.0), along_z(lock, front + 0.01)),
            part(
                "wing_nut",
                steel.along(Vec3::X).relief(1.1).roughness(0.33).seed(13.0).age(0.45),
                along_z(wing_nut().turned_y(24.0), front + 0.32),
            ),
        ],
    };

    let wood = |seed: f32| beech.along(Vec3::Y).seed(seed);
    let leather = Surface::leather(Color::srgb(0.70, 0.48, 0.29), Color::srgb(0.42, 0.25, 0.13))
        .scale(0.6)
        .age(0.6);
    let moving = Joint {
        name: "jaw",
        origin: Vec3::new(0.0, HINGE.x, HINGE.y),
        axis: Vec3::X,
        motion: Motion::Turn,
        range: (0.0, 10.0),
        start: 1.0,
        parts: vec![
            part("jaw", wood(3.0), jaw(5.0, JAW_LOW)),
            part("lip", wood(4.0), moving_lip.block),
            part("lip_glue", glue.seed(2.0), moving_lip.glue),
            part("pad", leather.seed(1.0), moving_lip.leather),
            part("pad_glue", glue.seed(3.0), moving_lip.leather_glue),
            part("hinge", brass.seed(2.0), jaw_leaf_put(jaw_leaf)),
            part("hinge_screws", brass.seed(3.0).age(0.6), jaw_leaf_put(jaw_screws)),
        ],
    };
    ToolModel::default()
        .part("base", beech.along(Vec3::X).seed(1.0), base)
        .part(
            "mark",
            Surface::ink().colors(Color::srgb(0.16, 0.08, 0.04), Color::srgb(0.3, 0.2, 0.1)),
            mark,
        )
        .part("spacer", beech.along(Vec3::X).seed(6.0), spacer)
        .part("brace", beech.along(Vec3::Y).seed(7.0), brace)
        .part("base_glue", glue, base_glue.and(brace_glue))
        .part("fixed_jaw", wood(2.0), turn(jaw(9.0, BASE_HIGH - 0.1)))
        .part("fixed_lip", wood(5.0), turn(fixed_lip.block))
        .part("fixed_lip_glue", glue.seed(4.0), turn(fixed_lip.glue))
        .part("fixed_pad", leather.seed(2.0), turn(fixed_lip.leather))
        .part("fixed_pad_glue", glue.seed(5.0), turn(fixed_lip.leather_glue))
        .part("plugs", Surface::walnut().along(Vec3::new(1.0, 1.0, 0.3)).seed(8.0), plugs)
        .part("plug_glue", glue.seed(6.0), plug_glue)
        .part("hinge", brass.seed(1.0), base_leaf_put(base_leaf).and(pin))
        .part("hinge_screws", brass.seed(4.0).age(0.6), base_leaf_put(base_screws))
        .part("bolt", steel.along(Vec3::Z).seed(9.0), bolt)
        .part("thread", steel.along(Vec3::X).relief(0.35).seed(14.0), thread)
        .part("bolt_end", steel.along(Vec3::X).seed(15.0), tip)
        .part("spring", steel.along(Vec3::Y).relief(0.4).seed(10.0), spring)
        .joint(moving)
        .joint(nut)
        .view("nut", Vec3::new(0.0, BOLT, front + 1.2), Vec3::new(0.55, 0.35, 1.0), 7.5)
        .view("top", Vec3::new(1.6, JAW_TOP - 0.6, 0.4), Vec3::new(0.7, 0.8, 0.9), 7.0)
        .view("hinge", Vec3::new(1.0, 2.9, HINGE.y + 0.2), Vec3::new(0.4, 0.7, 1.0), 6.5)
        .view("side", Vec3::new(4.4, 6.0, 0.0), Vec3::new(1.0, 0.35, 0.25), 13.0)
        .view("back", Vec3::new(0.0, 8.0, -3.0), Vec3::new(0.6, 0.4, -1.0), 22.0)
}
