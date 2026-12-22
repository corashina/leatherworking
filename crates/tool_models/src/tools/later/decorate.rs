//! Tools for pictures and patterns: swivel knife, stamps, modelling tool and foil tool.

use std::f32::consts::{PI, TAU};

use bevy::color::Color;
use bevy::math::{Quat, Vec2, Vec3};
use bevy::transform::components::Transform;

use crate::model::{Joint, Motion, ToolModel};
use crate::noise::noise;
use crate::outline::rounded_rect;
use crate::shape::{Mark, Shape, smooth_path};
use crate::surface::Surface;
use crate::tools::cutting::{part, slotted_head, soft_step};
use crate::tools::edge::{curve, hill, mix, turned_corners};
use crate::tools::later::kit::{ferrule, settled, turned_handle};
use crate::tools::striking::{battered, hammered, hit_face, hit_lip, lying, profile, turned};

/// The number of sides of a round part.
const SIDES: usize = 56;

/// A point around Y. The angle is 0 at +Z and goes to +X.
fn round_point(angle: f32, radius: f32, y: f32) -> Vec3 {
    Vec3::new(radius * angle.sin(), y, radius * angle.cos())
}

/// A fine diamond knurl around Y: one small pyramid for each diamond. `radius` is at the points.
fn pyramids(radius: f32, depth: f32, around: usize, low: f32, high: f32) -> Shape {
    let half = PI / around as f32;
    let rows = ((high - low) / (half * radius * 1.3)).round() as usize;
    let tall = (high - low) / rows as f32;
    let (mut points, mut triangles) = (Vec::new(), Vec::new());
    for row in 0..=rows {
        for i in 0..around {
            let centre = half * (2 * i + row % 2) as f32;
            let y = low + row as f32 * tall;
            let start = points.len() as u32;
            for (a, b) in [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0)] {
                let up = (y + b * tall).clamp(low, high);
                points.push(round_point(centre + a * half, radius - depth, up));
            }
            // The knurl gets flat at both ends.
            let end = if row == 0 || row == rows { depth } else { 0.0 };
            points.push(round_point(centre, radius - end, y));
            triangles.extend((0..4).map(|k| [start + k, start + (k + 1) % 4, start + 4]));
        }
    }
    Shape::from_triangles(&points, triangles)
}

// ---------------------------------------------------------------- swivel knife

/// The axis of the barrel is this far behind the front corner of the blade.
const SWIVEL_AXIS: f32 = -0.40;

/// The blade has a bevel on both sides. Its lower edge goes up to the back.
fn swivel_blade() -> Shape {
    const WIDE: f32 = 0.95;
    const TOP: f32 = 1.42;
    let ring = |back: f32, thin: f32| -> Vec<Vec3> {
        let low = back * 0.30;
        let half = 0.145 - thin;
        let grind = low + 0.52;
        [
            (0.0, low),
            (half * 0.5, mix(low, grind, 0.47)),
            (half, grind),
            (half, TOP - 0.03),
            (half - 0.03, TOP),
            (-half + 0.03, TOP),
            (-half, TOP - 0.03),
            (-half, grind),
            (-half * 0.5, mix(low, grind, 0.47)),
        ]
        .map(|(z, y)| Vec3::new(-back, y, z))
        .to_vec()
    };
    Shape::loft(&[
        ring(0.0, 0.025),
        ring(0.02, 0.0),
        ring(WIDE * 0.5, 0.0),
        ring(WIDE - 0.02, 0.0),
        ring(WIDE, 0.025),
    ])
}

/// The rest for the finger: a wide strip that is bent like a U.
fn swivel_yoke(bottom: f32) -> Shape {
    let arm = Vec3::new(1.28, bottom + 1.42, 0.0);
    let right = [
        Vec3::new(0.0, bottom, 0.0),
        Vec3::new(0.42, bottom + 0.07, 0.0),
        Vec3::new(0.82, bottom + 0.36, 0.0),
        Vec3::new(1.08, bottom + 0.82, 0.0),
        arm,
        Vec3::new(1.50, bottom + 1.78, 0.0),
    ];
    let mut line: Vec<Vec3> =
        right.iter().skip(1).rev().map(|p| Vec3::new(-p.x, p.y, p.z)).collect();
    line.extend(right);
    let path = smooth_path(&line, 6);
    Shape::bar(&path, |t| {
        // The ends are round, and the middle is thick.
        let side = (2.0 * t - 1.0).abs();
        let round = (1.0 - ((side - 0.80) / 0.205).clamp(0.0, 1.0).powi(2)).sqrt();
        let half = (0.78 - 0.10 * side) * round.max(0.10);
        let thick = 0.15 + 0.11 * hill(side, 0.35);
        // The strip is a little hollow, as a seat.
        rounded_rect(Vec2::ZERO, Vec2::new(half * 2.0, thick), thick * 0.499, 4)
    })
}

/// Swivel knife. The finger presses on the yoke, and the fingers below turn the barrel.
/// The origin is the front corner of the blade. The knife moves to +X.
pub fn swivel_knife() -> ToolModel {
    let at = |s: Shape| s.moved(SWIVEL_AXIS, 0.0, 0.0);
    let axis = Vec3::new(SWIVEL_AXIS, 0.0, 0.0);
    let shank = turned_corners(
        &[
            (0.0, 1.30, 0.0),
            (0.20, 1.30, 0.02),
            (0.235, 1.46, 0.02),
            (0.235, 2.3, 0.0),
            (0.0, 2.3, 0.0),
        ],
        48,
    );
    let collet = turned_corners(
        &[
            (0.0, 1.78, 0.0),
            (0.30, 1.78, 0.02),
            (0.46, 1.96, 0.03),
            (0.46, 2.52, 0.03),
            (0.40, 2.57, 0.02),
            (0.40, 2.66, 0.02),
            (0.60, 2.72, 0.03),
            (0.60, 2.93, 0.03),
            (0.565, 2.96, 0.0),
            (0.0, 2.96, 0.0),
        ],
        SIDES,
    );
    let collar = turned_corners(
        &[
            (0.0, 5.74, 0.0),
            (0.565, 5.74, 0.0),
            (0.60, 5.77, 0.03),
            (0.60, 5.98, 0.03),
            (0.53, 6.04, 0.02),
            (0.53, 6.14, 0.02),
            (0.60, 6.19, 0.03),
            (0.60, 6.40, 0.06),
            (0.36, 6.52, 0.03),
            (0.0, 6.52, 0.0),
        ],
        SIDES,
    );
    let core = turned_corners(
        &[(0.0, 2.9, 0.0), (0.545, 2.9, 0.0), (0.545, 5.8, 0.0), (0.0, 5.8, 0.0)],
        SIDES,
    );
    let grip = pyramids(0.60, 0.045, 40, 2.95, 5.75);
    // The screw holds the blade.
    let screw = slotted_head(0.13, 0.07, 0.04, 0.015).turned_x(90.0).moved(0.0, 2.24, 0.45);

    let post = turned_corners(
        &[
            (0.0, 6.45, 0.0),
            (0.19, 6.45, 0.0),
            (0.19, 7.05, 0.0),
            (0.30, 7.09, 0.02),
            (0.30, 7.27, 0.02),
            (0.23, 7.31, 0.02),
            (0.23, 7.42, 0.02),
            (0.36, 7.60, 0.05),
            (0.36, 7.74, 0.0),
            (0.0, 7.74, 0.0),
        ],
        48,
    );
    let chrome = Surface::chrome().roughness(0.14).age(0.35);
    let brass = Surface::brass().around(Vec3::Y).age(0.45);
    let barrel = vec![
        part("blade", Surface::polished_steel().along(Vec3::Y).age(0.15), swivel_blade()),
        part("shank", Surface::steel().around(Vec3::Y).centred(Vec3::ZERO).seed(1.0), at(shank)),
        part("collet", chrome.around(Vec3::Y).seed(2.0), at(collet)),
        part("grip", brass.seed(3.0), at(core.and(grip))),
        part("collar", chrome.around(Vec3::Y).seed(4.0), at(collar)),
        part("screw", Surface::steel().along(Vec3::X).seed(5.0), at(screw)),
    ];
    let barrel = barrel
        .into_iter()
        .map(|mut p| {
            if p.surface.turned {
                p.surface = p.surface.centred(axis);
            }
            p
        })
        .collect();
    let model = ToolModel::default()
        .part("post", Surface::steel().around(Vec3::Y).centred(axis).seed(6.0), at(post))
        .part("yoke", chrome.along(Vec3::Z).relief(0.4).seed(7.0), at(swivel_yoke(7.80)))
        .joint(Joint {
            name: "barrel",
            origin: axis,
            axis: Vec3::Y,
            motion: Motion::Turn,
            range: (-180.0, 180.0),
            start: 0.0,
            parts: barrel,
        })
        .view("blade", Vec3::new(-0.42, 1.1, 0.0), Vec3::new(0.6, 0.15, 1.0), 4.0)
        .view("grip", Vec3::new(-0.4, 4.3, 0.0), Vec3::new(-0.3, 0.3, 1.0), 5.2)
        .view("yoke", Vec3::new(-0.4, 8.2, 0.0), Vec3::new(0.5, 0.6, 1.0), 6.0);
    settled(model, lying(0.0))
}

// ---------------------------------------------------------------- stamps

/// The length of a stamp.
const STAMP_LONG: f32 = 11.0;
/// Half of the thickness of the rod.
const STAMP_RADIUS: f32 = 0.45;
/// The rod starts here. Below, the steel gets the form of the face.
const STAMP_NECK: f32 = 1.75;

/// The lower end of a stamp. Both functions get u (along X) and v (along Z), from -1 to 1.
struct Face<P: Fn(f32, f32) -> Vec2, H: Fn(f32, f32) -> f32> {
    /// The number of cells along u and v.
    cells: (usize, usize),
    /// The place (x, z) on the face.
    place: P,
    /// The height of the metal above the lowest point.
    height: H,
}

impl<P: Fn(f32, f32) -> Vec2, H: Fn(f32, f32) -> f32> Face<P, H> {
    fn point(&self, u: f32, v: f32) -> Vec3 {
        let p = (self.place)(u, v);
        Vec3::new(p.x, (self.height)(u, v), p.y)
    }

    /// The face, open at the edge. It looks down.
    fn face(&self) -> Shape {
        Shape::grid(self.cells.0, self.cells.1, |u, v| self.point(2.0 * u - 1.0, 2.0 * v - 1.0))
    }

    /// The metal from the edge of the face to the round rod.
    fn neck(&self) -> Shape {
        let (nu, nv) = self.cells;
        let at = |i: usize, n: usize| 2.0 * i as f32 / n as f32 - 1.0;
        // Around the edge, from the front to the right.
        let mut edge: Vec<(f32, f32)> = (0..nu).map(|i| (at(i, nu), 1.0)).collect();
        edge.extend((0..nv).map(|i| (1.0, -at(i, nv))));
        edge.extend((0..nu).map(|i| (-at(i, nu), -1.0)));
        edge.extend((0..nv).map(|i| (-1.0, at(i, nv))));
        let size = (self.place)(1.0, 0.0).x.abs()
            / (self.place)(0.0, 1.0).distance((self.place)(0.0, -1.0));
        let points: Vec<(Vec3, f32)> =
            edge.iter().map(|&(u, v)| (self.point(u, v), (u * size * 2.0).atan2(v))).collect();
        // (part of the way up, part of the way to the round form, more around the face)
        let mut levels = vec![(0.0, 0.0, 0.0), (0.012, 0.0, 0.010), (0.03, 0.0, 0.016)];
        levels.extend((0..=11).map(|i| {
            let t = i as f32 / 11.0;
            (0.14 + 0.86 * t, soft_step(0.0, 0.8, t), 0.016 * (1.0 - t))
        }));
        let middle = points.iter().map(|p| p.0).sum::<Vec3>() / points.len() as f32;
        let rings: Vec<Vec<Vec3>> = levels
            .iter()
            .map(|&(up, round, more)| {
                points
                    .iter()
                    .map(|&(p, angle)| {
                        let out = (p - middle).with_y(0.0).normalize_or_zero() * more;
                        let y = mix(p.y, STAMP_NECK, up);
                        // The neck is thin in the middle, then it gets the thickness of the rod.
                        let radius = 0.30 + 0.05 * soft_step(0.6, 1.0, up);
                        let end = round_point(angle, radius, y);
                        (p + out).with_y(y).lerp(end, round)
                    })
                    .collect()
            })
            .collect();
        Shape::skin(&rings)
    }
}

fn plated() -> Surface {
    Surface::chrome()
        .colors(Color::srgb(0.86, 0.87, 0.88), Color::srgb(0.40, 0.36, 0.31))
        .roughness(0.17)
        .relief(0.3)
        .age(0.4)
}

/// A plated stamp: the face, a thin neck, a knurled grip and a used upper end.
/// `extra` is more metal on the face. The metal above `deep` cm on the face is dark from old dye.
fn face_stamp<P, H>(face: &Face<P, H>, extra: Shape, deep: f32, seed: u64) -> ToolModel
where
    P: Fn(f32, f32) -> Vec2,
    H: Fn(f32, f32) -> f32,
{
    let (radius, top, lip) = (STAMP_RADIUS, STAMP_LONG, 0.045);
    let mut rod = profile(&[
        (0.30, STAMP_NECK - 0.02, 0.0),
        (0.42, STAMP_NECK - 0.02, 0.03),
        (0.45, STAMP_NECK + 0.04, 0.02),
        (0.45, 2.70, 0.0),
        (0.40, 2.75, 0.0),
        (0.40, 2.84, 0.0),
        (0.45, 2.89, 0.02),
        (0.45, 3.04, 0.02),
        (0.41, 3.07, 0.0),
        (0.41, 5.93, 0.0),
        (0.45, 5.96, 0.02),
        (0.45, 6.11, 0.02),
        (0.40, 6.16, 0.0),
        (0.40, 6.25, 0.0),
        (0.45, 6.30, 0.0),
        (0.45, 10.2, 0.0),
    ]);
    rod.extend(hit_lip(radius, top, lip));
    let hit = |s| battered(s, radius, top, seed, 0.16);
    let tone = seed as f32 * 0.37;
    let worn = move |p: Vec3, m: Mark| {
        let dirt = 0.9 * soft_step(0.15 * deep, deep, p.y);
        let bright = 1.0 - soft_step(0.0, 0.3 * deep, p.y);
        Mark { dirt: dirt - 0.5 * bright, wear: 0.5 * bright, ..m }
    };
    let model = ToolModel::default()
        .part("neck", plated().along(Vec3::Y).seed(tone), face.neck())
        .part(
            "face",
            Surface::polished_steel().along(Vec3::X).relief(0.25).age(0.4).seed(tone + 0.1),
            face.face().and(extra).marked(worn),
        )
        .part("rod", plated().around(Vec3::Y).seed(tone + 0.2), hit(turned(&rod, SIDES)))
        .part(
            "grip",
            plated().roughness(0.24).seed(tone + 0.3),
            pyramids(0.455, 0.035, 36, 3.06, 5.94),
        )
        .part("hit_face", hammered().seed(tone + 0.4), hit(hit_face(radius, top, lip)));
    settled(model, lying(0.0))
        .view("face", Vec3::new(0.0, 0.1, 0.0), Vec3::new(0.25, -1.0, 0.8), 2.4)
        .view("end", Vec3::new(0.0, 0.9, 0.0), Vec3::new(0.8, 0.12, 1.0), 3.4)
        .view("grip", Vec3::new(0.0, 4.5, 0.0), Vec3::new(-0.3, 0.3, 1.0), 4.4)
        .view("hit_end", Vec3::new(0.0, 10.4, 0.0), Vec3::new(0.3, 0.7, 0.8), 2.8)
}

/// Bevel stamp: a smooth face that is not level. It presses down one side of a cut line.
/// The deep edge is at +Z, and the face goes up to -Z. The origin is on the axis of the rod.
pub fn bevel_stamp() -> ToolModel {
    let face = Face {
        cells: (28, 16),
        // The deep edge is a little round, and the back is narrow.
        place: |u: f32, v: f32| {
            let wide = mix(0.42, 0.56, 0.5 + 0.5 * v);
            let x = u * wide * (1.0 - 0.10 * v * v * u.abs().powi(4));
            Vec2::new(x, 0.34 * v - 0.05 * u * u * (0.5 + 0.5 * v) + 0.05 * u * u * (0.5 - 0.5 * v))
        },
        height: |u: f32, v: f32| {
            let back = 0.5 - 0.5 * v;
            0.006 + 0.17 * back + 0.05 * back * back + 0.018 * u.powi(4) - 0.006 * hill(back, 0.12)
        },
    };
    face_stamp(&face, Shape::default(), 0.45, 31)
}

/// Basketweave stamp: one strand goes over two others. Many hits make a basket.
/// The strand is parallel to X.
pub fn basketweave_stamp() -> ToolModel {
    let half = Vec2::new(0.62, 0.40);
    let face = Face {
        cells: (56, 36),
        place: move |u: f32, v: f32| {
            // Small round corners.
            let round = 1.0 - 0.055 * (u * v).abs().powi(12);
            Vec2::new(u, v) * half * round
        },
        height: |u: f32, v: f32| {
            let (a, b) = (u.abs(), v.abs());
            // The hollow for the strand is deep in the middle, and it ends before the two bars.
            let along = (1.0 - (u / 0.74).powi(2)).max(0.0).powf(0.55);
            let across = 1.0 - soft_step(0.66, 0.80, b);
            let lines = 0.026 * (0.5 + 0.5 * (v * PI * 5.0 / 0.72).cos());
            let strand = (0.105 * along - lines * soft_step(0.0, 0.3, along)) * across;
            // A cut in the middle of each bar shows the end of the next strand.
            let bars = 0.045 * soft_step(0.80, 0.85, a) * (1.0 - soft_step(0.30, 0.42, b));
            let edge = 0.012 * soft_step(0.93, 1.0, a.max(b));
            strand + bars + edge
        },
    };
    face_stamp(&face, Shape::default(), 0.10, 47)
}

/// Background stamp: small round points on a face like a drop. It presses the area around a
/// picture down. The narrow end is at +X.
pub fn background_stamp() -> ToolModel {
    const POINT: f32 = 0.042;
    // A square of points becomes a round form.
    let drop = |u: f32, v: f32| {
        let x = u * (1.0 - 0.5 * v * v).sqrt();
        let z = v * (1.0 - 0.5 * u * u).sqrt();
        Vec2::new(0.36 * x, 0.25 * z * (1.0 - 0.38 * x))
    };
    let inside = |p: Vec2, more: f32| {
        let x = p.x / (0.36 - more);
        x.abs() < 1.0 && p.y.abs() < (0.25 * (1.0 - 0.38 * x) - more) * (1.0 - x * x).sqrt()
    };
    let face = Face {
        cells: (18, 18),
        place: drop,
        height: |u: f32, v: f32| 0.06 + 0.012 * soft_step(0.9, 1.0, u.abs().max(v.abs())),
    };
    let step = 0.086;
    let mut points = Shape::default();
    for row in -4i32..=4 {
        for i in -6i32..=6 {
            let x = (i as f32 + 0.5 * (row.rem_euclid(2)) as f32) * step;
            let p = Vec2::new(x, row as f32 * step * 0.866);
            if inside(p, 0.030) {
                points.add(Shape::ball(Vec3::new(0.036, POINT, 0.036), 10).moved(p.x, POINT, p.y));
            }
        }
    }
    face_stamp(&face, points, 0.062, 59)
}

/// Veiner: a bent face with ribs. It presses the lines of a leaf.
/// The outer side of the bend is at +Z. The middle is lower than both ends.
pub fn veiner() -> ToolModel {
    const BEND: f32 = 0.80;
    let face = Face {
        cells: (88, 12),
        place: |u: f32, v: f32| {
            let half = 0.20 * (1.0 - 0.62 * u * u);
            let r = BEND + half * v;
            let a = 0.92 * u;
            Vec2::new(r * a.sin(), r * a.cos() - BEND + 0.16)
        },
        height: |u: f32, v: f32| {
            // The ribs start at the outer edge and end before the inner one.
            let ribs = 0.5 - 0.5 * (u * PI * 11.0).cos();
            let end = 1.0 - soft_step(0.90, 1.0, u.abs());
            let inner = 0.5 - 0.5 * v;
            0.060 * ribs * end * (1.0 - 0.55 * inner) + 0.050 * inner * inner + 0.045 * u * u
        },
    };
    face_stamp(&face, Shape::default(), 0.09, 73)
}

// ---------------------------------------------------------------- modelling tool

/// Modelling tool with two ends: a spoon and a small ball. It smooths and shapes damp leather.
/// The origin is the lowest point of the spoon. The tool leans back to -X, and it moves to +X.
pub fn modelling_tool() -> ToolModel {
    const LEAN: f32 = 48.0;
    let turn = Quat::from_rotation_z(LEAN.to_radians());
    // The spoon goes into the rod here.
    let root = Vec3::new(-1.62, 0.98, 0.0);
    let axis = turn * Vec3::Y;
    let place = Transform::from_translation(root).with_rotation(turn);

    // The middle line of the spoon, from its tip to the rod.
    let line = smooth_path(
        &[
            Vec3::new(0.50, 0.200, 0.0),
            Vec3::new(0.36, 0.105, 0.0),
            Vec3::new(0.12, 0.050, 0.0),
            Vec3::new(-0.16, 0.052, 0.0),
            Vec3::new(-0.52, 0.160, 0.0),
            Vec3::new(-0.95, 0.420, 0.0),
            root,
            root + axis * 0.7,
        ],
        7,
    );
    let last = line.len() as f32 - 1.0;
    let spoon = Shape::bar(&line, |t| {
        let d = t * last / 7.0;
        let wide = curve(
            &[
                (0.0, 0.02),
                (0.18, 0.105),
                (0.5, 0.17),
                (1.2, 0.27),
                (2.3, 0.285),
                (3.5, 0.19),
                (4.6, 0.115),
                (6.0, 0.13),
                (7.0, 0.13),
            ],
            d,
        );
        let thick = curve(
            &[
                (0.0, 0.012),
                (0.5, 0.034),
                (1.5, 0.044),
                (3.0, 0.056),
                (4.6, 0.10),
                (6.0, 0.13),
                (7.0, 0.13),
            ],
            d,
        );
        (0..28).map(|i| Vec2::from_angle(TAU * i as f32 / 28.0) * Vec2::new(wide, thick)).collect()
    });

    // From here, all parts stand on the axis, and y = 0 is the root of the spoon.
    const GRIP: (f32, f32) = (1.45, 11.6);
    let rod = |low: f32, high: f32| {
        turned_corners(
            &[(0.0, low, 0.0), (0.13, low, 0.0), (0.13, high, 0.0), (0.0, high, 0.0)],
            32,
        )
    };
    let low_tube = ferrule((0.215, GRIP.0 - 0.55), (0.30, GRIP.0 + 0.3), 48);
    let high_tube =
        ferrule((0.215, 0.0), (0.30, 0.85), 48).turned_x(180.0).moved(0.0, GRIP.1 + 0.55, 0.0);
    let grip = turned_handle(
        &[
            (0.285, GRIP.0 + 0.2),
            (0.325, GRIP.0 + 0.45),
            (0.395, 2.8),
            (0.435, 4.2),
            (0.405, 6.5),
            (0.425, 8.9),
            (0.385, 10.4),
            (0.325, GRIP.1 - 0.45),
            (0.285, GRIP.1 - 0.2),
        ],
        &[(2.5, 0.022, 0.018), (2.66, 0.022, 0.018), (10.55, 0.022, 0.018), (10.71, 0.022, 0.018)],
        56,
        5.0,
    );
    // The stylus: a rod that gets thin, with a small bend and a ball.
    let end = GRIP.1 + 2.9;
    let ball_at = Vec3::new(0.22, end, 0.0);
    let bend = smooth_path(
        &[
            Vec3::new(0.0, GRIP.1 + 0.3, 0.0),
            Vec3::new(0.0, GRIP.1 + 1.1, 0.0),
            Vec3::new(0.0, GRIP.1 + 1.8, 0.0),
            Vec3::new(0.06, GRIP.1 + 2.35, 0.0),
            ball_at,
        ],
        8,
    );
    let stylus = Shape::tube(&bend, 28, |t| 0.13 - 0.075 * soft_step(0.25, 0.95, t));
    let ball = Shape::ball(Vec3::splat(0.125), 32).moved(ball_at.x, ball_at.y + 0.06, 0.0);

    let steel = Surface::polished_steel().age(0.25);
    let brass = Surface::brass().around(axis).centred(root).age(0.4);
    let model = ToolModel::default()
        .part("spoon", steel.along(Vec3::X).seed(1.0), spoon)
        .part("rod", steel.around(axis).centred(root).seed(2.0), rod(0.5, GRIP.0).placed(place))
        .part("lower_ferrule", brass.seed(3.0), low_tube.placed(place))
        .part("upper_ferrule", brass.seed(4.0), high_tube.placed(place))
        .part(
            "grip",
            Surface::walnut().along(axis).gloss(0.45).roughness(0.4).seed(5.0),
            grip.placed(place),
        )
        .part("stylus", steel.along(axis).seed(6.0), stylus.and(ball).placed(place))
        .view("spoon", Vec3::new(-0.5, 0.35, 0.0), Vec3::new(0.5, 0.7, 1.0), 3.2)
        .view(
            "ball",
            place.transform_point(Vec3::new(0.1, end - 0.8, 0.0)),
            Vec3::new(0.4, 0.3, 1.0),
            4.0,
        )
        .view("grip", place.transform_point(Vec3::Y * 2.6), Vec3::new(0.4, 0.5, 1.0), 5.0);
    settled(model, Quat::from_rotation_z((90.0 - LEAN).to_radians()))
}

// ---------------------------------------------------------------- hot foil tool

/// The cable: from the end of the pen into a tied coil, and then to the plug.
/// Returns the path and the direction at the plug.
fn foil_cable(start: f32) -> (Vec<Vec3>, Vec3, Vec3) {
    const TURNS: f32 = 2.62;
    let centre = Vec2::new(-0.4, start + 5.6);
    let mut line = vec![
        Vec3::new(0.0, start - 0.4, 0.0),
        Vec3::new(0.0, start + 0.5, 0.0),
        Vec3::new(0.12, start + 1.3, -0.12),
    ];
    let count = 40;
    line.extend((0..=count).map(|i| {
        let t = i as f32 / count as f32;
        let a = -1.05 + TAU * TURNS * t;
        // The turns do not lie exactly on each other.
        let r = 2.75 + 0.20 * noise(Vec3::new(t * 9.0, 2.0, 0.0)) - 0.12 * (a * 0.5).sin();
        let p = centre + Vec2::from_angle(a) * r * Vec2::new(1.12, 0.94);
        // The first turn lies on the bench. The next turns lie on it.
        Vec3::new(p.x, p.y, -0.40 + 0.72 * soft_step(0.12, 0.75, t))
    }));
    let end = line[line.len() - 1];
    let way = (end - line[line.len() - 2]).normalize();
    // The end goes away from the coil and down to the bench.
    let out = Vec3::new(way.x, way.y, 0.0).normalize();
    let side = Vec3::new(out.y, -out.x, 0.0);
    line.push(end + out * 1.1 + side * 0.25 - Vec3::Z * 0.2);
    line.push(end + out * 2.2 + side * 0.75 - Vec3::Z * 0.55);
    line.push(end + out * 3.2 + side * 1.3 - Vec3::Z * 0.70);
    let last = line[line.len() - 1];
    let way = (last - line[line.len() - 2]).with_z(0.0).normalize();
    (smooth_path(&line, 3), last, way)
}

/// Hot foil pen: the heated brass tip draws a line through the foil.
/// The origin is the point of the tip. The pen leans back to -X, and it moves to +X.
pub fn hot_foil_tool() -> ToolModel {
    const LEAN: f32 = 32.0;
    let turn = Quat::from_rotation_z(LEAN.to_radians());
    let axis = turn * Vec3::Y;
    let tip = turned_corners(
        &[
            (0.0, 0.0, 0.0),
            (0.052, 0.0, 0.045),
            (0.105, 0.42, 0.0),
            (0.215, 0.95, 0.10),
            (0.215, 1.30, 0.02),
            (0.275, 1.34, 0.02),
            (0.275, 1.62, 0.02),
            (0.225, 1.66, 0.0),
            (0.225, 1.80, 0.0),
            (0.0, 1.80, 0.0),
        ],
        48,
    )
    // Heat makes the brass dark. The point is bright from use.
    .marked(|p, m| Mark {
        dirt: (m.dirt + 0.65 * soft_step(0.15, 1.1, p.y)).min(1.0),
        wear: m.wear + 0.4 * (1.0 - soft_step(0.0, 0.2, p.y)),
        ..m
    });
    let tube = turned_corners(
        &[
            (0.0, 1.70, 0.0),
            (0.30, 1.70, 0.02),
            (0.335, 1.76, 0.02),
            (0.335, 3.75, 0.0),
            (0.0, 3.75, 0.0),
        ],
        56,
    );
    // Dark holes let the heat out.
    let hole = turned_corners(
        &[(0.0, 0.0, 0.0), (0.062, 0.0, 0.0), (0.062, 0.3375, 0.0), (0.0, 0.3375, 0.0)],
        12,
    )
    .turned_x(90.0);
    let holes = Shape::join((0..18).map(|i| {
        let (row, k) = (i / 6, i % 6);
        let angle = 60.0 * k as f32 + 30.0 * (row % 2) as f32;
        hole.clone().moved(0.0, 2.25 + 0.42 * row as f32, 0.0).turned_y(angle)
    }));
    // The wide ring keeps the fingers away from the heat.
    let guard = turned_corners(
        &[
            (0.0, 3.55, 0.0),
            (0.46, 3.55, 0.05),
            (0.60, 3.72, 0.10),
            (0.80, 3.80, 0.07),
            (0.80, 3.98, 0.07),
            (0.60, 4.08, 0.08),
            (0.55, 4.28, 0.0),
            (0.0, 4.28, 0.0),
        ],
        SIDES,
    );
    // Soft rings for the fingers.
    let mut soft = vec![(0.0, 4.20, 0.0), (0.56, 4.20, 0.03)];
    for i in 0..7 {
        let y = 4.24 + 0.463 * i as f32;
        let r = 0.625 - 0.035 * hill(i as f32 - 2.7, 2.0);
        soft.extend([(r, y + 0.02, 0.05), (r, y + 0.37, 0.05), (r - 0.05, y + 0.39, 0.0)]);
        soft.push((r - 0.05, y + 0.46, 0.0));
    }
    soft.extend([(0.58, 7.52, 0.02), (0.0, 7.52, 0.0)]);
    let soft = turned_corners(&soft, 40);
    let body = turned_corners(
        &[
            (0.0, 7.45, 0.0),
            (0.62, 7.45, 0.03),
            (0.655, 7.55, 0.03),
            (0.645, 10.5, 0.0),
            (0.60, 13.6, 0.4),
            (0.50, 14.35, 0.15),
            (0.30, 14.42, 0.03),
            (0.0, 14.42, 0.0),
        ],
        SIDES,
    );
    let seam = turned_corners(
        &[(0.0, 9.0, 0.0), (0.657, 9.0, 0.01), (0.657, 9.09, 0.01), (0.0, 9.09, 0.0)],
        SIDES,
    );
    // The switch, its raised frame and a small lamp are on the front.
    let frame = Shape::block(Vec3::new(0.56, 1.30, 0.16), 0.06).moved(0.0, 10.4, 0.60);
    let switch = Shape::block(Vec3::new(0.36, 0.98, 0.16), 0.05)
        .bent(|p| Vec3::new(p.x, p.y, p.z + 0.13 * p.y))
        .moved(0.0, 10.4, 0.66);
    let lamp = Shape::ball(Vec3::new(0.085, 0.085, 0.06), 20).moved(0.0, 11.55, 0.625);
    // The soft sleeve keeps the cable from a sharp bend.
    let mut sleeve = vec![(0.0, 14.35, 0.0), (0.34, 14.35, 0.02)];
    for i in 0..6 {
        let (y, r) = (14.42 + 0.27 * i as f32, 0.33 - 0.020 * i as f32);
        sleeve.extend([(r, y, 0.0), (r, y + 0.17, 0.0), (r - 0.07, y + 0.18, 0.0)]);
        sleeve.push((r - 0.07, y + 0.26, 0.0));
    }
    sleeve.extend([(0.205, 16.06, 0.02), (0.0, 16.06, 0.0)]);
    let sleeve = turned_corners(&sleeve, 28);

    let (path, end, way) = foil_cable(16.0);
    let cable = Shape::tube(&path, 10, |_| 0.155);
    // A soft tie around the coil.
    let tie_at = Vec3::new(-3.42, 21.6, -0.03);
    let tie = Shape::closed_loft(
        &(0..32)
            .map(|i| {
                let a = Vec2::from_angle(TAU * i as f32 / 32.0);
                let round = (a.x.abs().powf(2.6) + a.y.abs().powf(2.6)).powf(-1.0 / 2.6);
                let out = Vec3::new(a.x * round, 0.0, a.y * round);
                [(0.0, -0.22), (0.05, -0.20), (0.05, 0.20), (0.0, 0.22)]
                    .map(|(more, y)| {
                        tie_at + out * Vec3::new(0.50 + more, 0.0, 0.55 + more) + Vec3::Y * y
                    })
                    .to_vec()
            })
            .collect::<Vec<_>>(),
    );
    // The plug: a soft sleeve, a body and a metal tube.
    let onto =
        Transform::from_translation(end).with_rotation(Quat::from_rotation_arc(Vec3::Y, way));
    let plug = turned_corners(
        &[
            (0.0, -0.5, 0.0),
            (0.20, -0.5, 0.02),
            (0.27, 0.25, 0.02),
            (0.42, 0.32, 0.05),
            (0.45, 0.9, 0.0),
            (0.42, 1.65, 0.06),
            (0.0, 1.65, 0.0),
        ],
        36,
    )
    .placed(onto);
    let pin = turned_corners(
        &[
            (0.0, 1.6, 0.0),
            (0.275, 1.6, 0.0),
            (0.275, 2.55, 0.02),
            (0.125, 2.55, 0.01),
            (0.125, 2.2, 0.0),
            (0.0, 2.2, 0.0),
        ],
        36,
    )
    .placed(onto);

    let place = Transform::from_rotation(turn);
    let dark = Surface::plastic(Color::srgb(0.075, 0.078, 0.085)).along(axis);
    let cream = Surface::plastic(Color::srgb(0.80, 0.75, 0.64)).roughness(0.36).age(0.45);
    let at = |s: Shape| s.placed(place);
    let model = ToolModel::default()
        .part("tip", Surface::brass().around(axis).age(0.6).seed(1.0), at(tip))
        .part("tube", Surface::steel().around(axis).age(0.5).seed(2.0), at(tube))
        .part("holes", Surface::ink().roughness(0.9).seed(3.0), at(holes))
        .part("guard", dark.roughness(0.5).seed(4.0), at(guard))
        .part("soft_grip", Surface::rubber(Color::srgb(0.10, 0.10, 0.11)).seed(5.0), at(soft))
        .part("body", cream.along(axis).seed(6.0), at(body))
        .part("seam", dark.seed(6.5), at(seam))
        .part("switch_frame", dark.seed(7.0), at(frame))
        .part(
            "switch",
            Surface::plastic(Color::srgb(0.52, 0.10, 0.07)).roughness(0.35).seed(8.0),
            at(switch),
        )
        .part(
            "lamp",
            Surface::plastic(Color::srgb(0.90, 0.42, 0.10)).roughness(0.15).gloss(0.8).seed(9.0),
            at(lamp),
        )
        .part("cable_sleeve", dark.roughness(0.6).seed(10.0), at(sleeve))
        .part("cable", dark.roughness(0.55).seed(11.0), at(cable))
        .part(
            "tie",
            Surface::leather(Color::srgb(0.42, 0.24, 0.13), Color::srgb(0.22, 0.11, 0.06)),
            at(tie),
        )
        .part("plug", dark.seed(12.0), at(plug))
        .part("plug_pin", Surface::chrome().seed(13.0), at(pin))
        .view("tip", turn * Vec3::Y * 1.6, Vec3::new(0.5, 0.35, 1.0), 4.6)
        .view("switch", turn * Vec3::Y * 10.0, Vec3::new(0.3, 0.5, 1.0), 6.0)
        .view("cable", turn * Vec3::new(0.0, 21.0, 0.0), Vec3::new(0.0, 0.2, 1.0), 14.0);
    settled(model, lying(0.0) * turn.inverse())
}
