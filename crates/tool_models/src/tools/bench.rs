//! The wooden bench. All tools and the leather lie on it.

use std::f32::consts::PI;

use bevy::color::Color;
use bevy::math::{Vec2, Vec3};

use crate::model::ToolModel;
use crate::noise::{Rng, fbm, noise};
use crate::outline::{Outline, circle, rounded_rect};
use crate::shape::{Mark, Shape};
use crate::surface::Surface;

/// Size of the top, from left to right and from front to back.
const LONG: f32 = 140.0;
const DEEP: f32 = 66.0;
const THICK: f32 = 4.2;
/// The boards across the two ends stop the top from bending.
const END: f32 = 7.0;
const BOARDS: usize = 6;
const HIGH: f32 = 86.0;

/// Old stains of dye and oil: x, z and radius. The place for the leather, in the middle, is clean.
const STAINS: [(f32, f32, f32); 7] = [
    (31.0, -17.0, 2.6),
    (34.5, -15.2, 1.0),
    (-38.0, 14.0, 3.2),
    (-27.0, -23.0, 1.6),
    (-24.6, -24.4, 0.7),
    (44.0, 19.5, 1.9),
    (-49.0, -9.0, 1.3),
];

fn stain(p: Vec3) -> f32 {
    let mut most: f32 = 0.0;
    for (x, z, r) in STAINS {
        let d = Vec2::new(p.x - x, (p.z - z) * 1.25).length() / r;
        most = most.max((1.6 - d).clamp(0.0, 1.0));
    }
    // The ring of a wet dye bottle.
    let ring = (Vec2::new(p.x - 27.5, p.z - 16.0).length() - 2.6).abs();
    most.max((1.0 - ring / 0.95).clamp(0.0, 0.66))
}

/// Small dents from many years of work. They only go down, so the top stays at y = 0.
fn dent(p: Vec3, dents: &[(Vec2, f32, f32)]) -> f32 {
    let q = Vec2::new(p.x, p.z);
    dents
        .iter()
        .map(|&(at, r, deep)| {
            let t = (1.0 - q.distance_squared(at) / (r * r)).max(0.0);
            deep * t * t
        })
        .sum()
}

/// A board along X with many points in its upper face. `z` is from its back to its front.
/// `round` is the radius of the back and the front upper edge.
fn board(x: (f32, f32), z: (f32, f32), round: (f32, f32), dents: &[(Vec2, f32, f32)]) -> Shape {
    const STEP: f32 = 0.55;
    let corner = |r: f32, start: f32| {
        let steps = if r > 0.2 { 8 } else { 3 };
        (0..=steps).map(move |i| Vec2::from_angle(start + PI / 2.0 * i as f32 / steps as f32) * r)
    };
    // The section, as (z, y).
    let mut section: Vec<Vec2> = Vec::new();
    section.push(Vec2::new(z.1 - 0.03, -THICK));
    section.push(Vec2::new(z.1, -THICK + 0.03));
    section.extend(corner(round.1, 0.0).map(|p| p + Vec2::new(z.1 - round.1, -round.1)));
    let flat = (z.1 - round.1) - (z.0 + round.0);
    let count = (flat / STEP).ceil() as usize;
    section
        .extend((1..count).map(|i| Vec2::new(z.1 - round.1 - flat * i as f32 / count as f32, 0.0)));
    section.extend(corner(round.0, PI / 2.0).map(|p| p + Vec2::new(z.0 + round.0, -round.0)));
    section.push(Vec2::new(z.0, -THICK + 0.03));
    section.push(Vec2::new(z.0 + 0.03, -THICK));
    let count = ((x.1 - x.0) / STEP).ceil() as usize;
    let rings: Vec<Vec<Vec3>> = (0..=count)
        .map(|i| {
            let along = x.0 + (x.1 - x.0) * i as f32 / count as f32;
            section
                .iter()
                .map(|s| {
                    let p = Vec3::new(along, s.y, s.x);
                    // The front edge is a little uneven from use.
                    let soft = if round.1 > 0.2 && s.x > z.1 - round.1 {
                        0.035 * (noise(p * 0.35) + 0.5 * noise(p * 1.1)).max(0.0)
                    } else {
                        0.0
                    };
                    let down = if s.y > -0.5 { dent(p, dents) } else { 0.0 };
                    p - Vec3::new(0.0, down, soft)
                })
                .collect()
        })
        .collect();
    Shape::loft(&rings).marked(|p, m| Mark { mask: if p.y > -1.0 { stain(p) } else { 0.0 }, ..m })
}

/// A leg or a rail with small flat edges.
fn beam(size: Vec3, at: Vec3) -> Shape {
    Shape::block(size, 0.22).moved(at.x, at.y, at.z)
}

/// The end of a round wooden pin. It stands 0.02 cm out of the wood.
fn pin(radius: f32) -> Shape {
    let p = [(0.0, -0.3), (radius, -0.3), (radius, 0.0), (radius - 0.03, 0.02), (0.0, 0.025)];
    Shape::lathe(&p.map(Vec2::from), 40)
}

/// A dark, oiled bench of glued boards, with a drawer.
pub fn bench() -> ToolModel {
    let wood = Surface::oak()
        .along(Vec3::X)
        .colors(Color::srgb(0.37, 0.25, 0.165), Color::srgb(0.19, 0.115, 0.072))
        .scale(1.7)
        .roughness(0.55)
        .gloss(0.08)
        .age(0.62);
    // Each board comes from another part of the tree.
    let tone = |i: usize| {
        let mut rng = Rng::new(40 + i as u64);
        let k = rng.range(0.88, 1.10);
        let red = rng.range(0.98, 1.03);
        wood.colors(
            Color::srgb(0.37 * k * red, 0.25 * k, 0.165 * k),
            Color::srgb(0.19 * k * red, 0.115 * k, 0.072 * k),
        )
        .seed(1.7 * i as f32 + 0.6)
    };
    let mut rng = Rng::new(9);
    let dents: Vec<(Vec2, f32, f32)> = (0..150)
        .map(|_| {
            let at = Vec2::new(rng.signed() * LONG / 2.0, rng.signed() * DEEP / 2.0);
            // The middle is protected by the cutting mat, so it has only very small dents.
            let calm = ((at / Vec2::new(24.0, 17.0)).length() - 0.6).clamp(0.15, 1.0);
            (at, rng.range(0.8, 1.7), rng.range(0.006, 0.022) * calm)
        })
        .collect();

    let inner = LONG / 2.0 - END;
    let mut model = ToolModel::default();
    let wide = DEEP / BOARDS as f32;
    for i in 0..BOARDS {
        let z = (-DEEP / 2.0 + wide * i as f32, -DEEP / 2.0 + wide * (i + 1) as f32);
        let front = if i + 1 == BOARDS { 0.55 } else { 0.035 };
        let back = if i == 0 { 0.4 } else { 0.035 };
        model = model.part("board", tone(i), board((-inner, inner), z, (back, front), &dents));
    }
    // The end boards go from front to back. Three pins hold each one.
    for (k, side) in [-1.0f32, 1.0].into_iter().enumerate() {
        let shape = board((-DEEP / 2.0 - 0.15, DEEP / 2.0 + 0.15), (0.0, END), (0.05, 0.55), &[])
            .marked(|_, m| Mark { mask: 0.0, ..m })
            .bent(|p| p - Vec3::Y * 0.012 * (fbm(p * 0.4, 2) + 0.6).max(0.0))
            .turned_y(90.0 * side)
            .moved(side * (inner + 0.02), 0.0, 0.0);
        model = model.part("end board", tone(BOARDS + k).along(Vec3::Z), shape);
        let pins = Shape::join(
            [-0.36, 0.0, 0.36]
                .map(|z| pin(0.55).moved(side * (inner + END * 0.42), -0.012, z * DEEP)),
        );
        let light = tone(BOARDS + 2 + k).along(Vec3::Y).seed(20.0 + k as f32);
        model = model.part("pins", light, pins);
    }

    // Frame.
    let (leg, low) = (7.0, -THICK);
    let (lx, lz) = (LONG / 2.0 - 11.0, DEEP / 2.0 - 7.5);
    let mut legs = Shape::default();
    for (sx, sz) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
        let long = HIGH - THICK;
        legs.add(beam(Vec3::new(leg, long, leg), Vec3::new(sx * lx, low - long / 2.0, sz * lz)));
    }
    model = model.part("legs", tone(12).along(Vec3::Y), legs);
    let rail = 9.0;
    let across = 2.0 * lx - leg + 0.4;
    let deep = 2.0 * lz - leg + 0.4;
    let y = low - rail / 2.0;
    let back = beam(Vec3::new(across, rail, 2.4), Vec3::new(0.0, y, -lz - 1.2));
    model = model.part("back rail", tone(13), back);
    let sides = [-1.0, 1.0].map(|s| {
        beam(Vec3::new(2.4, rail, deep), Vec3::new(s * (lx + 1.2), y, 0.0))
            .and(beam(Vec3::new(2.8, 6.0, deep), Vec3::new(s * lx, -HIGH + 16.0, 0.0)))
    });
    model = model.part("side rails", tone(14).along(Vec3::Z), Shape::join(sides));

    // The front rail has an opening for the drawer.
    let drawer = Vec2::new(46.0, 6.4);
    let hole = rounded_rect(Vec2::ZERO, drawer + 0.25, 0.08, 3);
    let front =
        Outline::new(rounded_rect(Vec2::ZERO, Vec2::new(across, rail), 0.2, 4)).with_hole(hole);
    let front = Shape::extrude(&front, 2.4, 0.12).moved(0.0, y, lz);
    model = model.part("front rail", tone(15), front);
    let face = Shape::block(drawer.extend(2.0), 0.14).moved(0.0, y, lz + 1.25);
    model = model.part("drawer", tone(16), face);
    let inside = Shape::block(Vec3::new(drawer.x, drawer.y - 0.6, 30.0), 0.1);
    model = model.part("drawer box", tone(18), inside.moved(0.0, y, lz - 14.8));
    for (i, x) in [-12.0f32, 12.0].into_iter().enumerate() {
        let at = Vec3::new(x, y, lz + 2.25);
        let knob = [
            (0.0, -0.1),
            (1.05, -0.1),
            (1.08, 0.0),
            (1.05, 0.10),
            (0.95, 0.15),
            (0.55, 0.22),
            (0.46, 0.35),
            (0.44, 0.75),
            (0.50, 0.95),
            (0.80, 1.12),
            (1.10, 1.32),
            (1.22, 1.56),
            (1.20, 1.80),
            (1.06, 1.98),
            (0.80, 2.09),
            (0.45, 2.15),
            (0.0, 2.17),
        ];
        let knob = Shape::lathe(&crate::outline::smooth(&knob.map(Vec2::from), 3, false), 72);
        let brass = Surface::brass().around(Vec3::Z).centred(at).age(0.6).seed(i as f32);
        model = model.part("knob", brass, knob.turned_x(90.0).moved(at.x, at.y, at.z));
    }

    // The shelf below.
    let y = -HIGH + 19.5;
    let mut shelf = Shape::default();
    for i in 0..4 {
        let z = -deep / 2.0 + deep / 4.0 * (i as f32 + 0.5);
        shelf.add(beam(Vec3::new(2.0 * lx + 5.0, 1.8, deep / 4.0 - 0.3), Vec3::new(0.0, y, z)));
    }
    model = model.part("shelf", tone(17), shelf);

    // Screws hold the drawer rail. They are only visible from the side.
    let screws = Shape::join([-1.0, 1.0].map(|s| {
        let head = Outline::new(circle(Vec2::ZERO, 0.42, 40));
        Shape::extrude(&head, 0.12, 0.04).turned_y(90.0 * s).moved(s * (lx + 2.38), low - 4.5, lz)
    }));
    model
        .part("screws", Surface::dark_steel().along(Vec3::Y).seed(3.0), screws)
        .view("top", Vec3::new(4.0, 0.0, 2.0), Vec3::new(-0.2, 1.0, 0.8), 26.0)
        .view("near", Vec3::new(6.0, 0.0, 5.5), Vec3::new(0.3, 1.0, 0.8), 6.0)
        .view("corner", Vec3::new(60.0, -2.0, 31.0), Vec3::new(0.5, 0.55, 1.0), 24.0)
        .view("drawer", Vec3::new(0.0, -7.0, lz + 3.0), Vec3::new(0.35, 0.35, 1.0), 62.0)
        .view("stains", Vec3::new(29.0, 0.0, 4.0), Vec3::new(0.2, 1.0, 0.7), 52.0)
}
