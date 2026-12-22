//! Craft knife, skiving knife and thread scissors. All sizes are in cm.

use std::f32::consts::{FRAC_1_SQRT_2, PI, TAU};

use bevy::color::Color;
use bevy::math::{Quat, Vec2, Vec2Swizzles, Vec3};
use bevy::transform::components::Transform;

use crate::iso;
use crate::model::{Joint, Motion, Part, ToolModel};
use crate::noise::{fbm, noise};
use crate::outline::{Outline, arc, circle, round_corners, round_each};
use crate::shape::{Mark, Shape, smooth_path};
use crate::surface::Surface;
use crate::text;

// ---------------------------------------------------------------- shared helpers

pub(super) fn part(name: &'static str, surface: Surface, shape: Shape) -> Part {
    Part { name, shape, surface }
}

pub(super) fn points<const N: usize>(list: [(f32, f32); N]) -> Vec<Vec2> {
    list.map(Vec2::from).to_vec()
}

pub(super) fn soft_step(low: f32, high: f32, x: f32) -> f32 {
    let t = ((x - low) / (high - low)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// A value from a table of (place, value), with straight lines between the places.
pub(super) fn table(list: &[(f32, f32)], x: f32) -> f32 {
    let after = list.partition_point(|p| p.0 < x).clamp(1, list.len() - 1);
    let (a, b) = (list[after - 1], list[after]);
    a.1 + (b.1 - a.1) * ((x - a.0) / (b.0 - a.0)).clamp(0.0, 1.0)
}

/// `iso::surface`, then each point moves exactly onto the surface. Bright metal needs this.
pub(super) fn solid(low: Vec3, high: Vec3, cell: f32, f: impl Fn(Vec3) -> f32) -> Shape {
    iso::surface(low, high, cell, &f).bent(|start| {
        let mut p = start;
        for _ in 0..3 {
            let e = cell * 0.05;
            let side = |d: Vec3| (f(p + d * e) - f(p - d * e)) / (2.0 * e);
            let slope = Vec3::new(side(Vec3::X), side(Vec3::Y), side(Vec3::Z));
            let step = slope * (f(p) / slope.length_squared().max(1e-3));
            p = start + (p - step - start).clamp_length_max(cell * 0.7);
        }
        p
    })
}

/// Two short words with a normal space between them.
pub(super) fn label(first: &str, second: &str, height: f32, line: f32, raise: f32) -> Shape {
    let (a, b) = (text::width(first, height), text::width(second, height));
    let all = a + b + height * 0.72;
    text::raised(first, height, line, raise)
        .moved((a - all) / 2.0, 0.0, 0.0)
        .and(text::raised(second, height, line, raise).moved((all - b) / 2.0, 0.0, 0.0))
}

/// The head of a screw with a slot along X. It stands on y = 0, and its axis is Y.
pub(super) fn slotted_head(radius: f32, height: f32, slot: f32, round: f32) -> Shape {
    let deep = height * 0.55;
    let floor = height - deep;
    let low = (slot / 2.0 / radius).asin();
    let half = |turn: f32| {
        let outline = Outline::new(arc(Vec2::ZERO, radius, low, PI - low, 24));
        let step = |i: usize| {
            let a = PI / 2.0 * i as f32 / 4.0;
            (round * (1.0 - a.cos()), height - round + round * a.sin())
        };
        let mut levels = vec![(0.0, 0.0)];
        levels.extend((0..=4).map(step));
        levels.push((round * 1.6, height));
        Shape::extrude_levels(&outline, &levels).turned_x(-90.0).turned_y(turn)
    };
    let disc = points([(0.0, 0.0), (radius - 0.004, 0.0), (radius - 0.004, floor), (0.0, floor)]);
    no_wear(Shape::lathe(&disc, 48).and(half(0.0)).and(half(180.0))).marked(|p, m| {
        let r = Vec2::new(p.x, p.z).length();
        // The border is bright and the slot is dark.
        let border = r > radius - round * 0.8 && p.y > floor + 0.01;
        Mark { wear: f32::from(border) * 0.5, dirt: f32::from(p.y < floor + 0.005) * 0.6, ..m }
    })
}

// ---------------------------------------------------------------- craft knife

/// A diamond knurl around the Y axis between two heights. Each diamond is a flat-topped pyramid.
pub(super) fn knurl(radius: f32, depth: f32, around: usize, pitch: f32, y0: f32, y1: f32) -> Shape {
    let n = around as f32;
    let length = y1 - y0;
    // a and b count the grooves of the two directions.
    let at = |a: f32, b: f32, down: f32| {
        let y = (a - b) / 2.0 * pitch;
        let out = y <= 0.0 || y >= length;
        let end = (y.min(length - y) / (depth * 1.6)).clamp(0.0, 1.0);
        let r = radius - if out { depth } else { depth * (1.0 - (1.0 - down) * end) };
        let angle = (a + b) / 2.0 * TAU / n;
        Vec3::new(r * angle.cos(), y0 + y.clamp(0.0, length), r * angle.sin())
    };
    let mut all = Vec::new();
    let mut triangles = Vec::new();
    let rows = (2.0 * length / pitch).ceil() as i32 + 1;
    // (distance from the groove, depth)
    const LEVELS: [(f32, f32); 4] = [(0.0, 1.0), (0.27, 0.16), (0.32, 0.03), (0.38, 0.0)];
    for i in 0..around as i32 {
        for k in -1..=rows {
            let j = i - k;
            let (a0, b0) = (i as f32, j as f32);
            let y = (a0 - b0) / 2.0 * pitch;
            if y <= -pitch / 2.0 || y >= length + pitch / 2.0 {
                continue;
            }
            let start = all.len() as u32;
            for (m, down) in LEVELS {
                for (u, v) in [(m, m), (1.0 - m, m), (1.0 - m, 1.0 - m), (m, 1.0 - m)] {
                    all.push(at(a0 + u, b0 + v, down));
                }
            }
            for level in 0..LEVELS.len() as u32 - 1 {
                for s in 0..4 {
                    let (p, q) = (start + level * 4 + s, start + level * 4 + (s + 1) % 4);
                    triangles.extend([[p, q, q + 4], [p, q + 4, p + 4]]);
                }
            }
            let top = start + (LEVELS.len() as u32 - 1) * 4;
            triangles.extend([[top, top + 1, top + 2], [top, top + 2, top + 3]]);
        }
    }
    for t in &mut triangles {
        let [a, b, c] = t.map(|i| all[i as usize]);
        let way = (b - a).cross(c - a);
        if way.dot(Vec3::new(a.x, 0.0, a.z)) < 0.0 {
            t.swap(1, 2);
        }
    }
    Shape::from_triangles(&all, triangles)
}

/// One of the four jaws of the collet. The slots between the jaws are `gap` wide.
fn collet_jaw(quarter: usize, gap: Vec2) -> Shape {
    let rows =
        [(2.56, 0.215), (2.565, 0.232), (2.585, 0.245), (2.95, 0.275), (3.2, 0.33), (3.5, 0.33)];
    let rings: Vec<Vec<Vec3>> = rows
        .iter()
        .map(|&(y, r): &(f32, f32)| {
            let g = if quarter.is_multiple_of(2) { gap } else { gap.yx() } / 2.0;
            let (a, b) = ((g.y / r).asin(), PI / 2.0 - (g.x / r).asin());
            let mut each = vec![(g, 0.01)];
            let edge = arc(Vec2::ZERO, r, a, b, 14);
            each.extend(
                edge.iter()
                    .enumerate()
                    .map(|(i, p)| (*p, if i == 0 || i == edge.len() - 1 { 0.01 } else { 0.0 })),
            );
            round_each(&each, 3)
                .iter()
                .map(|p| Vec2::from_angle(PI / 2.0 * quarter as f32).rotate(*p))
                .map(|p| Vec3::new(p.x, y, p.y))
                .collect()
        })
        .collect();
    Shape::loft(&rings)
}

/// Slim precision knife with a knurled grip.
pub fn craft_knife() -> ToolModel {
    // First the knife stands upright: the tip is at the origin and the axis of the handle is at
    // x = AXIS. Then the handle leans to +X, which is the direction of the cut: you pull this
    // knife. The edge then goes along the leather at a low angle and cuts in front of the tip.
    const AXIS: f32 = 0.38;
    const WIDE: f32 = 0.76;
    const HALF: f32 = 0.025;
    let lean = Quat::from_rotation_z(-42f32.to_radians());
    let up = lean * Vec3::Y;

    // The blade: the edge goes from the tip to the full width.
    let edge_end = Vec2::new(WIDE, 1.78);
    let along = edge_end.normalize();
    let bevel_up = 0.12 / along.x;
    let (micro, micro_half) = (0.016, 0.0062);
    let micro_up = micro / along.x;
    let plate = round_each(
        &[
            (Vec2::new(0.0, bevel_up), 0.0),
            (edge_end + Vec2::Y * bevel_up, 0.0),
            (Vec2::new(WIDE, 2.3), 0.05),
            (Vec2::new(AXIS + 0.2, 2.47), 0.06),
            (Vec2::new(AXIS + 0.2, 3.2), 0.0),
            (Vec2::new(AXIS - 0.2, 3.2), 0.0),
            (Vec2::new(AXIS - 0.2, 2.47), 0.06),
            (Vec2::new(0.0, 2.3), 0.05),
        ],
        6,
    );
    // The narrow flat border keeps the large faces flat in the light.
    let border = [(0.012, 0.0), (0.004, 0.0), (0.001, 0.001), (0.0, 0.004)];
    let border: Vec<(f32, f32)> = border
        .into_iter()
        .chain(border.into_iter().rev().map(|(inward, z)| (inward, 2.0 * HALF - z)))
        .collect();
    let plate = Shape::extrude_levels(&Outline::new(plate), &border);
    // The bevel covers the border of the plate, so no gap is visible.
    let slope = |low: f32, low_half: f32, high: f32, high_half: f32| {
        let ring = |p: Vec2| {
            vec![
                (p + Vec2::Y * high).extend(high_half),
                (p + Vec2::Y * high).extend(-high_half),
                (p + Vec2::Y * low).extend(-low_half),
                (p + Vec2::Y * low).extend(low_half),
            ]
        };
        Shape::loft(&[ring(Vec2::ZERO), ring(edge_end)])
    };
    let mark = label("NO", "2", 0.17, 0.02, 0.0012);

    let collet = Shape::join((0..4).map(|q| collet_jaw(q, Vec2::new(0.05, 0.056))));

    let nose = Shape::lathe(
        &points([
            (0.335, 3.02),
            (0.355, 3.0),
            (0.372, 3.01),
            (0.38, 3.03),
            (0.432, 3.3),
            (0.44, 3.325),
            (0.443, 3.35),
            (0.443, 3.46),
            (0.436, 3.485),
            (0.42, 3.495),
            (0.405, 3.505),
            (0.4, 3.52),
            (0.4, 3.6),
            (0.3, 3.6),
            (0.3, 3.3),
        ]),
        96,
    );
    let grip = knurl(0.452, 0.034, 30, 0.158, 3.58, 6.9);
    // The hexagon stops the knife from rolling.
    let corners: Vec<Vec2> =
        (0..6).map(|i| Vec2::from_angle(PI / 3.0 * (i as f32 + 0.5)) * 0.513).collect();
    let outline = Outline::new(round_corners(&corners, 0.10, 8));
    let hex = [(0.075, 0.0), (0.02, 0.045), (0.006, 0.062), (0.0, 0.085)];
    let hex: Vec<(f32, f32)> =
        hex.into_iter().chain(hex.into_iter().rev().map(|(i, z)| (i, 0.84 - z))).collect();
    let hex = Shape::extrude_levels(&outline, &hex).turned_x(-90.0).moved(0.0, 13.28, 0.0);
    let body = Shape::lathe(
        &points([
            (0.0, 6.88),
            (0.4, 6.88),
            (0.4, 6.96),
            (0.406, 6.98),
            (0.43, 6.985),
            (0.445, 6.995),
            (0.45, 7.015),
            (0.45, 7.1),
            (0.445, 7.12),
            (0.43, 7.13),
            (0.42, 7.14),
            (0.417, 7.16),
            (0.415, 8.0),
            (0.408, 10.0),
            (0.41, 12.0),
            (0.415, 12.82),
            (0.412, 12.835),
            (0.398, 12.845),
            (0.398, 12.885),
            (0.412, 12.895),
            (0.416, 12.91),
            (0.416, 13.0),
            (0.412, 13.015),
            (0.398, 13.025),
            (0.398, 13.065),
            (0.412, 13.075),
            (0.417, 13.09),
            (0.42, 13.2),
            (0.425, 13.29),
            (0.0, 13.3),
        ]),
        96,
    )
    .and(hex)
    .and(Shape::lathe(
        &points([
            (0.0, 14.05),
            (0.42, 14.05),
            (0.42, 14.18),
            (0.414, 14.2),
            (0.36, 14.205),
            (0.36, 14.3),
            (0.0, 14.3),
        ]),
        96,
    ));
    // The end cap has a screw thread, so there is a small gap in front of it.
    let cap = Shape::lathe(
        &points([
            (0.0, 14.236),
            (0.4, 14.236),
            (0.422, 14.242),
            (0.432, 14.26),
            (0.434, 14.29),
            (0.434, 15.2),
            (0.43, 15.24),
            (0.415, 15.29),
            (0.385, 15.335),
            (0.33, 15.375),
            (0.24, 15.405),
            (0.12, 15.42),
            (0.0, 15.424),
        ]),
        96,
    );

    let metal = Surface::steel()
        .around(up)
        .colors(Color::srgb(0.80, 0.805, 0.815), Color::srgb(0.36, 0.33, 0.30))
        .roughness(0.27)
        .relief(0.6);
    let stand = |s: Shape| s.moved(AXIS, 0.0, 0.0).turned(lean);
    let handle = Joint {
        // To open the collet, turn the handle.
        name: "handle",
        origin: lean * Vec3::new(AXIS, 3.5, 0.0),
        axis: up,
        motion: Motion::Turn,
        range: (0.0, 360.0),
        start: 0.0,
        parts: vec![
            part("nose", metal.seed(1.0), stand(nose)),
            part("grip", metal.seed(2.0).age(0.45).relief(0.4), stand(grip)),
            part("handle", metal.seed(3.0), stand(body)),
            part("cap", metal.seed(4.0), stand(cap)),
        ],
    };
    let blade = Surface::polished_steel().along(up).seed(5.0).relief(0.7).roughness(0.24).age(0.3);
    let blade = blade.colors(Color::srgb(0.70, 0.71, 0.73), blade.second);
    let bright = blade.colors(Color::srgb(0.90, 0.905, 0.91), blade.second);
    let across = lean * Vec3::new(-along.y, along.x, 0.0);
    let lies = Quat::from_rotation_x(-PI / 2.0) * Quat::from_rotation_z(-PI / 2.0) * lean.inverse();
    let at = |x: f32, y: f32, z: f32| lean * Vec3::new(x, y, z);
    ToolModel::default()
        .part("blade", blade, plate.moved(0.0, 0.0, -HALF).turned(lean))
        .part(
            "blade_bevel",
            bright.along(across).relief(1.0).roughness(0.13).age(0.1),
            slope(micro_up, micro_half, bevel_up + 0.012, HALF + 0.0006).turned(lean),
        )
        .part(
            "blade_edge",
            bright.along(across).relief(0.3).roughness(0.08).age(0.0),
            slope(0.0, 0.0, micro_up, micro_half).turned(lean),
        )
        .part("mark", Surface::ink(), mark.moved(AXIS - 0.03, 2.14, HALF).turned(lean))
        .part(
            "collet",
            Surface::brass().along(up).seed(6.0),
            collet.moved(AXIS, 0.0, 0.0).turned(lean),
        )
        .joint(handle)
        .lies(lies)
        .view("blade", at(0.4, 1.5, 0.0), Vec3::new(0.35, 0.25, 1.0), 4.4)
        .view("collet", at(AXIS, 3.05, 0.0), Vec3::new(0.7, 0.2, 1.0), 2.4)
        .view("knurl", at(AXIS, 6.4, 0.3), Vec3::new(0.2, 0.5, 1.0), 2.6)
        .view("end", at(AXIS, 14.2, 0.0), Vec3::new(0.4, 0.7, 1.0), 4.0)
}

// ---------------------------------------------------------------- skiving knife

/// The outline of the grip core in the (y, z) plane, as points at an even distance.
struct GripLine {
    at: Vec<Vec2>,
    out: Vec<Vec2>,
}

impl GripLine {
    const COUNT: usize = 96;

    fn new(middle: f32, half: Vec2) -> Self {
        // x of these points is z of the knife.
        let dense: Vec<Vec2> = (0..4000)
            .map(|i| {
                let a = TAU * i as f32 / 4000.0;
                let (c, s) = (a.cos(), a.sin());
                let high = (1.0 - c.abs().powi(7)).max(0.0).sqrt();
                Vec2::new(half.x * c, half.y * high * s.signum())
            })
            .collect();
        let path: Vec<Vec3> = dense.iter().chain(&dense[..1]).map(|p| p.extend(0.0)).collect();
        // Round places get more points than flat places.
        let mut far = vec![0.0f32];
        for i in 1..path.len() {
            let next = path[(i + 1).min(path.len() - 1)] - path[i];
            let turn = (path[i] - path[i - 1]).truncate().angle_to(next.truncate()).abs();
            let turn = if turn.is_finite() { turn } else { 0.0 };
            far.push(far[i - 1] + path[i].distance(path[i - 1]) + 0.3 * turn);
        }
        let total = far[far.len() - 1];
        let mut at: Vec<Vec2> = (0..Self::COUNT)
            .map(|k| far.partition_point(|f| *f < total * k as f32 / Self::COUNT as f32))
            .map(|i| path[i].truncate())
            .collect();
        let n = at.len();
        let out =
            (0..n).map(|i| -(at[(i + 1) % n] - at[(i + n - 1) % n]).perp().normalize()).collect();
        for p in &mut at {
            p.y += middle;
        }
        Self { at, out }
    }

    /// The place `lift` above the core. `turn` counts full turns.
    fn place(&self, turn: f32, x: f32, lift: f32) -> Vec3 {
        let n = self.at.len();
        let t = turn.rem_euclid(1.0) * n as f32;
        let (i, f) = (t as usize % n, t.fract());
        let j = (i + 1) % n;
        let p =
            self.at[i].lerp(self.at[j], f) + self.out[i].lerp(self.out[j], f).normalize() * lift;
        Vec3::new(x, p.y, p.x)
    }
}

/// A leather strip that goes around the grip. Each turn lies partly on the turn before.
struct Wrap {
    front: f32,
    turns: f32,
    pitch: f32,
    width: f32,
    thick: f32,
}

impl Wrap {
    /// The front side of the strip. The first and the last turn go straight around.
    fn front_at(&self, turn: f32) -> f32 {
        let ease = |t: f32| {
            let t = (t - 1.0).max(0.0);
            if t < 0.8 { t * t / 1.6 } else { t - 0.4 }
        };
        let all = self.turns - 2.8;
        let done = if turn < self.turns / 2.0 { ease(turn) } else { all - ease(self.turns - turn) };
        self.front - self.pitch * done
    }

    /// The start of the strip is cut thin, so there is no step above it.
    fn thick_at(&self, turn: f32) -> f32 {
        self.thick * (0.08 + 0.92 * soft_step(0.0, 0.7, turn))
    }

    fn below(&self, turn: f32, x: f32) -> f32 {
        if turn < 1.0 {
            return 0.0;
        }
        let end = self.front_at(turn - 1.0) - self.width;
        let cover = soft_step(end - 0.13, end + 0.03, x);
        if cover <= 0.0 {
            0.0
        } else {
            cover * (self.thick_at(turn - 1.0) + self.below(turn - 1.0, x) * 0.9)
        }
    }

    fn top(&self, turn: f32, x: f32) -> f32 {
        let mut best = 0.0f32;
        let mut t = turn.rem_euclid(1.0);
        while t <= self.turns {
            let front = self.front_at(t);
            if x < front && x > front - self.width {
                best = best.max(self.below(t, x) + self.thick_at(t));
            }
            t += 1.0;
        }
        best
    }

    fn shape(&self, line: &GripLine) -> Shape {
        const ACROSS: usize = 12;
        const HIDDEN: usize = 4;
        let steps = (self.turns * 68.0) as usize;
        let rings: Vec<Vec<Vec3>> = (0..=steps)
            .map(|i| {
                let turn = self.turns * i as f32 / steps as f32;
                let front = self.front_at(turn);
                let t = self.thick_at(turn);
                let place = |u: f32, up: f32| {
                    let x = front - u;
                    let p = line.place(turn, x, 0.0);
                    let soft = 0.012 * fbm(p * Vec3::new(1.6, 3.0, 1.6) + turn.floor() * 9.0, 2);
                    let edge = 0.012 * noise(Vec3::new(turn * 5.0, u, 3.0));
                    line.place(
                        turn,
                        x + edge,
                        self.below(turn, x) + (up * (1.0 + soft * 8.0)).max(-0.01),
                    )
                };
                let w = self.width;
                let mut ring = Vec::new();
                for k in 0..=HIDDEN {
                    ring.push(place(w * k as f32 / HIDDEN as f32, 0.0));
                }
                ring.extend([place(w, t * 0.6), place(w - 0.015, t * 0.86), place(w - 0.05, t)]);
                for k in 1..ACROSS {
                    ring.push(place(w - w * k as f32 / ACROSS as f32, t));
                }
                ring.extend([place(0.055, t), place(0.02, t * 0.88), place(0.004, t * 0.6)]);
                ring
            })
            .collect();
        Shape::loft(&rings)
    }
}

/// Flat bar knife with a slanted edge and a leather-wrapped grip.
pub fn skiving_knife() -> ToolModel {
    // First the knife lies flat, and the lower face is at y = 0. The edge is the line x = -z.
    const THICK: f32 = 0.25;
    const HALF_WIDE: f32 = 1.5;
    // Distance along X. The bevel itself is shorter, because the edge is slanted.
    const BEVEL: f32 = 0.98;
    const MICRO: f32 = 0.075;
    const MICRO_HIGH: f32 = 0.027;
    let tilt =
        Quat::from_axis_angle(Vec3::new(FRAC_1_SQRT_2, 0.0, -FRAC_1_SQRT_2), 12f32.to_radians());

    let ring = |back: f32, high: f32| -> Vec<Vec3> {
        let r = 0.034f32.min(high * 0.4);
        let mut out = Vec::new();
        let corners = [
            (HALF_WIDE - r, high - r, 0.0),
            (-HALF_WIDE + r, high - r, 0.5),
            (-HALF_WIDE + r, r, 1.0),
            (HALF_WIDE - r, r, 1.5),
        ];
        for (z, y, start) in corners {
            for p in arc(Vec2::new(z, y), r.max(1e-4), PI * start, PI * (start + 0.5), 4) {
                // The corner at the point of the edge is a bit round.
                let nick = 0.03 * ((p.x.abs() - 1.42) / 0.08).clamp(0.0, 1.0).powi(2);
                out.push(Vec3::new(-p.x - back - nick, p.y.max(0.0), p.x));
            }
        }
        out
    };
    let bar = Shape::loft(&[ring(BEVEL, THICK), ring(4.0, THICK), ring(9.0, THICK)]);
    let bevel = Shape::loft(&[ring(MICRO, MICRO_HIGH), ring(BEVEL, THICK)]);
    let micro = Shape::loft(&[ring(0.0, 0.0006), ring(MICRO, MICRO_HIGH)]);
    let butt = round_each(
        &[
            (Vec2::new(-9.0, -HALF_WIDE), 0.0),
            (Vec2::new(-9.0, HALF_WIDE), 0.0),
            (Vec2::new(-15.6, HALF_WIDE), 0.55),
            (Vec2::new(-15.6, -HALF_WIDE), 0.55),
        ],
        16,
    );
    let butt = Outline::new(butt).with_hole(circle(Vec2::new(-14.95, 0.0), 0.27, 48));
    let butt = Shape::extrude_steps(&butt, THICK, 0.034, 5).turned_x(90.0).moved(0.0, THICK, 0.0);

    let line = GripLine::new(THICK / 2.0, Vec2::new(1.56, 0.235));
    let wrap = Wrap { front: -5.3, turns: 9.6, pitch: 1.03, width: 1.4, thick: 0.1 };
    let end = wrap.front_at(wrap.turns) - wrap.width;
    let core: Vec<Vec<Vec3>> = [
        (wrap.front + 0.09, -0.05),
        (wrap.front + 0.085, -0.015),
        (wrap.front + 0.06, 0.0),
        (end - 0.06, 0.0),
        (end - 0.085, -0.015),
        (end - 0.09, -0.05),
    ]
    .iter()
    .map(|&(x, lift)| {
        (0..GripLine::COUNT)
            .map(|i| line.place(i as f32 / GripLine::COUNT as f32, x, lift))
            .collect()
    })
    .collect();
    // Waxed thread holds both ends of the strip.
    let winding = |x0: f32, way: f32| {
        const R: f32 = 0.034;
        let turns = 4.0;
        let steps = (turns * 96.0) as usize;
        let path: Vec<Vec3> = (0..=steps)
            .map(|i| {
                let turn = turns * i as f32 / steps as f32;
                let x = x0 + way * turn * R * 1.95;
                // The thread cannot follow small steps of the leather.
                let lift =
                    (-2..=2).map(|k| wrap.top(turn + 0.6 + k as f32 * 0.012, x)).sum::<f32>() / 5.0;
                let sink = 0.03 * ((turn.min(turns - turn) / 0.05).min(1.0) - 1.0);
                line.place(turn + 0.6, x, lift + R * 0.55 + sink)
            })
            .collect();
        // Three strands with a twist.
        let long: f32 = path.windows(2).map(|w| w[0].distance(w[1])).sum();
        Shape::bar(&path, |t| {
            let twist = TAU * t * long / 0.36;
            (0..12)
                .map(|k| {
                    let a = TAU * k as f32 / 12.0;
                    Vec2::from_angle(a + twist) * R * (1.0 - 0.13 * (0.5 - 0.5 * (3.0 * a).cos()))
                })
                .collect()
        })
    };
    let winding = winding(wrap.front - 0.16, -1.0).and(winding(end + 0.16, 1.0));
    let mark = label("NO", "3", 0.36, 0.04, 0.0015).turned_x(-90.0).moved(-3.7, THICK, 0.0);

    let way = |d: Vec3| tilt * d;
    let steel = Surface::steel().along(way(Vec3::X)).age(0.4);
    let across = way(Vec3::new(FRAC_1_SQRT_2, -0.36, FRAC_1_SQRT_2).normalize());
    let put = |s: Shape| s.turned(tilt);
    let leather = Surface::leather(Color::srgb(0.40, 0.235, 0.135), Color::srgb(0.17, 0.09, 0.05));
    let at = |x: f32, y: f32, z: f32| tilt * Vec3::new(x, y, z);
    // The thick grip lifts the bar from the bench, so the knife leans on its front corner.
    let lies = Quat::from_rotation_z(-2.2f32.to_radians()) * tilt.inverse();
    ToolModel::default()
        .part("bar", steel.relief(0.9), put(bar.and(butt)))
        .part(
            "bevel",
            steel.along(across).relief(1.4).seed(2.0).age(0.25).roughness(0.24),
            put(bevel),
        )
        .part("edge", Surface::chrome().along(across).relief(0.25).seed(3.0), put(micro))
        .part("mark", Surface::ink(), put(mark))
        .part("liner", leather.seed(8.0).scale(0.32), put(Shape::loft(&core)))
        .part("wrap", leather.scale(0.32).relief(0.7).seed(4.0).age(0.6), put(wrap.shape(&line)))
        .part("winding", Surface::fibre(Color::srgb(0.80, 0.70, 0.52)).roughness(0.5), put(winding))
        .lies(lies)
        .view("bevel", at(-0.4, 0.1, 0.2), Vec3::new(0.5, 0.9, 0.7), 5.0)
        .view("edge", at(0.9, 0.1, -0.9), Vec3::new(0.9, 0.5, 0.35), 2.0)
        .view("wrap", at(-6.3, 0.4, 0.4), Vec3::new(0.3, 0.8, 0.8), 4.6)
        .view("butt", at(-14.2, 0.2, 0.0), Vec3::new(-0.6, 0.9, 0.7), 4.6)
}

// ---------------------------------------------------------------- thread scissors

/// A forged bar in the x-z plane. A row is (centre, half width, half height).
/// The section is an oval with a flatter top.
fn forged(rows: &[(Vec3, f32, f32)], closed: bool, sides: usize) -> Shape {
    let n = rows.len();
    let rings: Vec<Vec<Vec3>> = (0..n)
        .map(|i| {
            let (before, after) = if closed {
                (rows[(i + n - 1) % n].0, rows[(i + 1) % n].0)
            } else {
                (rows[i.saturating_sub(1)].0, rows[(i + 1).min(n - 1)].0)
            };
            let way = (after - before).with_y(0.0).normalize();
            let side = way.cross(Vec3::Y);
            let (at, wide, high) = rows[i];
            (0..sides)
                .map(|k| {
                    let v = Vec2::from_angle(TAU * k as f32 / sides as f32);
                    let round = (v.x.abs().powf(2.35) + v.y.abs().powf(2.35)).powf(-1.0 / 2.35);
                    at + side * (v.x * round * wide) + Vec3::Y * (v.y * round * high)
                })
                .collect()
        })
        .collect();
    if closed { Shape::closed_loft(&rings) } else { Shape::loft(&rings) }
}

/// `finish` does not find worn edges on this shape.
pub(super) fn no_wear(s: Shape) -> Shape {
    s.marked(|_, m| Mark { wear: -1.0, dirt: -1.0, ..m })
}

/// Embroidery scissors. The halves cross at the pivot.
pub fn thread_scissors() -> ToolModel {
    const PIVOT: f32 = -4.35;
    let pivot = Vec3::new(PIVOT, 0.0, 0.0);

    // The upper half: its blade is on the +Z side, and its finger ring is on the -Z side.
    let spine = smooth_path(
        &[
            Vec3::new(PIVOT + 0.1, 0.105, 0.02),
            Vec3::new(PIVOT - 0.45, 0.10, -0.16),
            Vec3::new(PIVOT - 0.95, 0.06, -0.33),
            Vec3::new(PIVOT - 1.7, 0.02, -0.40),
            Vec3::new(PIVOT - 2.5, 0.0, -0.40),
            Vec3::new(PIVOT - 3.2, 0.0, -0.45),
            Vec3::new(PIVOT - 3.75, 0.0, -0.62),
            Vec3::new(PIVOT - 4.0, 0.0, -0.80),
        ],
        8,
    );
    let last = spine.len() as f32 - 1.0;
    let along = |d: f32| {
        // The place on the spine at a distance `d` behind the pivot.
        let i = spine.partition_point(|p| PIVOT - p.x < d).clamp(1, spine.len() - 1);
        let (a, b) = (spine[i - 1], spine[i]);
        let t = ((PIVOT - a.x - d) / (b.x - a.x)).clamp(0.0, 1.0);
        (a.lerp(b, t), (b - a).normalize())
    };
    let shank: Vec<(Vec3, f32, f32)> = (0..=88)
        .map(|k| {
            let f = last * k as f32 / 88.0;
            let i = (f as usize).min(spine.len() - 2);
            let at = spine[i].lerp(spine[i + 1], f - i as f32);
            let d = PIVOT - at.x;
            // Both ends get wide, as steel does when it flows into the next part.
            let wide = 0.135
                + 0.20 * (1.0 - soft_step(-0.1, 1.5, d))
                + 0.17 * soft_step(3.25, 4.15, d).powi(2);
            let high = 0.095 + 0.035 * soft_step(0.5, 1.4, d) + 0.03 * soft_step(3.0, 4.1, d);
            (at, wide, high)
        })
        .collect();
    let mut handle = forged(&shank, false, 40);
    // A turned knob with two small rings decorates the middle of the shank.
    let bead = |d: f32, long: f32, wide: f32, high: f32| {
        let (at, way) = along(d);
        let profile: Vec<Vec2> = (0..=16)
            .map(|i| {
                let a = PI * i as f32 / 16.0;
                Vec2::new(if i % 16 == 0 { 0.0 } else { a.sin().powf(0.8) }, -a.cos())
            })
            .collect();
        Shape::lathe(&profile, 48)
            .placed(Transform::from_scale(Vec3::new(wide, long, high)))
            .turned(Quat::from_rotation_arc(Vec3::Y, way))
            .moved(at.x, at.y, at.z)
    };
    handle.add(bead(2.0, 0.21, 0.225, 0.205));
    for (d, wide) in [(1.725, 0.20), (2.275, 0.20), (1.64, 0.17), (2.36, 0.17)] {
        handle.add(bead(d, 0.042, wide, wide - 0.012));
    }
    let ring: Vec<(Vec3, f32, f32)> = (0..120)
        .map(|k| {
            let a = TAU * k as f32 / 120.0;
            // An egg: the front is narrower.
            let x = 1.30 * a.cos();
            let z = 0.965 * a.sin() * (1.0 - 0.13 * a.cos());
            let turn = Vec2::from_angle(-0.16).rotate(Vec2::new(x, z));
            let outer = 0.5 - 0.5 * a.sin();
            // The ring is thicker where the shank comes in.
            let root = (0.5 + 0.5 * (a - 0.42).cos()).powi(6);
            (
                Vec3::new(PIVOT - 5.2 + turn.x, 0.0, -1.12 + turn.y),
                0.130 + 0.03 * outer + 0.02 * root,
                0.160 + 0.015 * outer,
            )
        })
        .collect();
    handle.add(forged(&ring, true, 32));
    let handle = no_wear(handle);
    // The flat disc at the pivot. The two halves meet at y = 0.
    let disc = Shape::lathe(
        &points([
            (0.0, 0.004),
            (0.38, 0.004),
            (0.395, 0.007),
            (0.43, 0.034),
            (0.43, 0.05),
            (0.43, 0.15),
            (0.43, 0.176),
            (0.402, 0.204),
            (0.385, 0.204),
            (0.0, 0.204),
        ]),
        96,
    )
    // Oil and dust stay in the gap between the halves.
    .marked(|p, m| Mark { dirt: if p.y < 0.02 { 1.0 } else { m.dirt }, ..m })
    .moved(PIVOT, 0.0, 0.0);

    const ROWS: usize = 60;
    let blade: Vec<Vec<Vec3>> = (0..=ROWS)
        .map(|i| {
            let t = i as f32 / ROWS as f32;
            // Short steps near the tip.
            let t = 1.0 - (1.0 - t).powf(1.6);
            let x = (PIVOT + 0.12) * (1.0 - t);
            let tip = (x / -0.16).clamp(0.0, 1.0);
            let tip = (1.0 - (1.0 - tip) * (1.0 - tip)).sqrt();
            let back = (0.375 - 0.345 * t.powf(1.08)) * tip + 0.004;
            let edge = -(0.14 - 0.125 * t) * tip - 0.002;
            let thick = (0.185 - 0.115 * t) * (0.3 + 0.7 * tip);
            let wide = back - edge;
            let (ridge, low) = (back - 0.30 * wide, edge + 0.075 * wide + 0.012 * tip);
            let start = thick * 0.30;
            let mut each = vec![
                (Vec2::new(back, 0.003), 0.012),
                (Vec2::new(back, thick * 0.62), 0.03),
                (Vec2::new(ridge, thick), 0.0),
            ];
            for k in 1..10 {
                let s = k as f32 / 10.0;
                // Hollow ground: the wheel leaves a face that curves in.
                let sag = 0.20 * thick * (PI * s).sin();
                each.push((
                    Vec2::new(ridge + (low - ridge) * s, thick + (start - thick) * s - sag),
                    0.0,
                ));
            }
            each.push((Vec2::new(low, start), 0.0));
            each.push((Vec2::new(edge, 0.003), 0.0));
            for k in 1..4 {
                let s = k as f32 / 4.0;
                each.push((Vec2::new(edge + wide * s, 0.003 + 0.06 * thick * (PI * s).sin()), 0.0));
            }
            round_each(&each, 3).iter().map(|p| Vec3::new(x, p.y, p.x)).collect()
        })
        .collect();
    let blade = no_wear(Shape::loft(&blade));

    let screw = slotted_head(0.235, 0.075, 0.055, 0.022).turned_y(28.0).moved(PIVOT, 0.2, 0.0);
    let washer = Shape::lathe(
        &points([(0.0, 0.17), (0.285, 0.17), (0.285, 0.208), (0.278, 0.215), (0.0, 0.215)]),
        80,
    )
    .moved(PIVOT, 0.0, 0.0);
    let foot = Shape::lathe(
        &points([
            (0.0, -0.265),
            (0.09, -0.26),
            (0.14, -0.245),
            (0.165, -0.225),
            (0.17, -0.2),
            (0.17, 0.1),
            (0.0, 0.1),
        ]),
        64,
    )
    .moved(PIVOT, 0.0, 0.0);

    let ground = Surface::steel().along(Vec3::Z).roughness(0.2).relief(0.7).age(0.2);
    let bright = Surface::chrome().along(Vec3::X).roughness(0.12).age(0.25);
    let turned = Surface::steel().around(Vec3::Y).roughness(0.2).relief(0.5);
    let joint = |name, axis, parts| Joint {
        name,
        origin: pivot,
        axis,
        motion: Motion::Turn,
        range: (0.0, 20.0),
        start: 6.0,
        parts,
    };
    let upper = vec![
        part("handle", bright.seed(1.0), handle.clone()),
        part("disc", bright.around(Vec3::Y).relief(0.8).roughness(0.18).seed(8.0), disc.clone()),
        part("blade", ground.seed(2.0), blade.clone()),
        part("washer", turned.seed(5.0), washer),
        part("screw", turned.along(Vec3::X).seed(6.0), screw),
    ];
    let lower = vec![
        part("handle", bright.seed(3.0), handle.turned_x(180.0)),
        part(
            "disc",
            bright.around(Vec3::Y).relief(0.8).roughness(0.18).seed(9.0),
            disc.turned_x(180.0),
        ),
        part("blade", ground.seed(4.0), blade.turned_x(180.0)),
        part("screw_end", turned.seed(7.0), foot),
    ];
    ToolModel::default()
        .joint(joint("upper_half", -Vec3::Y, upper))
        .joint(joint("lower_half", Vec3::Y, lower))
        .view("pivot", pivot + Vec3::new(0.2, 0.1, 0.0), Vec3::new(0.3, 1.0, 0.6), 3.0)
        .view("tips", Vec3::new(-1.3, 0.0, 0.0), Vec3::new(0.3, 0.8, 0.6), 3.4)
        .view("rings", pivot + Vec3::new(-4.8, 0.0, 0.6), Vec3::new(-0.3, 0.9, 0.7), 5.5)
        .view("shank", pivot + Vec3::new(-1.8, 0.0, 0.2), Vec3::new(-0.2, 0.8, 0.8), 2.6)
}
