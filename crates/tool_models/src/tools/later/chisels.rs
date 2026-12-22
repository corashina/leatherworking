//! Tools that make or mark stitch holes: chisels, pricking iron and diamond awl.

use std::f32::consts::FRAC_PI_2;

use bevy::color::Color;
use bevy::math::{Vec2, Vec3};

use crate::model::ToolModel;
use crate::outline::{round_each, rounded_rect};
use crate::shape::Shape;
use crate::surface::Surface;
use crate::text;
use crate::tools::edge::ramp;
use crate::tools::later::kit::{ferrule, settled, turned_handle};
use crate::tools::striking::{
    TOOTH_SLANT_DEG, battered, etch, hammered, hit_face, hit_lip, lying, milled, profile, rod,
    short_number, turned,
};

/// The number of teeth of the 3 mm chisel.
pub const CHISEL_3MM_TEETH: usize = 6;
/// From the tip of one tooth of the 3 mm chisel to the next, in cm.
pub const CHISEL_3MM_PITCH_CM: f32 = 0.3;
/// The number of teeth of the 5 mm chisel.
pub const CHISEL_5MM_TEETH: usize = 4;
/// From the tip of one tooth of the 5 mm chisel to the next, in cm.
pub const CHISEL_5MM_PITCH_CM: f32 = 0.5;
/// The number of teeth of the chisel for curves.
pub const TWO_TOOTH_TEETH: usize = 2;
/// From one tip of the chisel for curves to the other, in cm. It is equal to the 4 mm chisel.
pub const TWO_TOOTH_PITCH_CM: f32 = 0.4;
/// The number of teeth of the pricking iron.
pub const PRICKING_TEETH: usize = 10;
/// From the tip of one tooth of the pricking iron to the next, in cm.
pub const PRICKING_PITCH_CM: f32 = 0.338;

/// The number of sides of a shaft.
const SHAFT_SIDES: usize = 64;

// ---------------------------------------------------------------- teeth

/// A row of slanted teeth with its middle at x = 0 and its tips at y = 0.
struct Row {
    count: usize,
    pitch: f32,
    /// Half of the long and of the short side of a hole.
    half: Vec2,
    /// The height where the teeth go into the head.
    root: f32,
    /// Half of the thickness of the head at the teeth.
    root_half: f32,
    /// Half of the width of the head at the teeth.
    limit: f32,
    /// The length of the pointed end.
    point: f32,
    /// How much of the long side is left at the tip. 0.0 is a point. A larger value is a thin edge.
    blunt: f32,
}

impl Row {
    fn shape(&self) -> Shape {
        let first = -self.pitch * (self.count as f32 - 1.0) / 2.0;
        Shape::join((0..self.count).map(|i| {
            let x = first + self.pitch * i as f32;
            let half = self.pitch / 2.0;
            let left = if i == 0 { -self.limit - x } else { -half };
            let right = if i + 1 == self.count { self.limit - x } else { half };
            self.tooth(left, right).moved(x, 0.0, 0.0)
        }))
    }

    /// One tooth with its middle at x = 0. `left` and `right` are its limits at the root.
    fn tooth(&self, left: f32, right: f32) -> Shape {
        let slant = Vec2::from_angle(TOOTH_SLANT_DEG.to_radians());
        let gap = self.pitch / 2.0 - self.half.x * slant.x;
        let bend = (self.root * 0.45).min(0.42);
        let mut heights: Vec<f32> = [0.0, 0.08, 0.22, 0.42, 0.61, 0.78, 0.92, 1.06]
            .iter()
            .map(|t| t * self.point)
            .take_while(|y| *y < self.root - bend - 0.01)
            .collect();
        // The grinding wheel makes a round end. There the rings are close to each other.
        heights.extend(
            (0..=14).map(|i| self.root - bend * (1.0 - (FRAC_PI_2 * i as f32 / 14.0).sin())),
        );
        let part = |y: f32, length: f32| ((y - (self.root - length)) / length).clamp(0.0, 1.0);
        let deep_length = self.root * 0.52;
        let rings: Vec<Vec<Vec3>> = heights
            .iter()
            .map(|&y| {
                let near = (y / self.point).min(1.0);
                let size = 0.012 + (1.0 - (1.0 - near).powf(1.35)) * 0.90 + 0.10 * y / self.root;
                let long = self.half.x * (self.blunt + (1.0 - self.blunt) * size);
                let short = self.half.y * size;
                // The gap has a round end. The front and the back go to the head in a longer curve.
                let across = 1.0 - (1.0 - part(y, gap).powi(2)).max(0.0).sqrt();
                let deep = part(y, deep_length).powf(2.6);
                let diamond =
                    [slant * long, slant.perp() * short, -slant * long, -slant.perp() * short];
                let root = [(right, 1.0), (left, 1.0), (left, -1.0), (right, -1.0)];
                let rounds = [0.004, 0.010, 0.004, 0.010];
                let corners: Vec<(Vec2, f32)> = (0..4)
                    .map(|k| {
                        let (d, r) = (diamond[k], Vec2::new(root[k].0, root[k].1 * self.root_half));
                        let p = Vec2::new(d.x + (r.x - d.x) * across, d.y + (r.y - d.y) * deep);
                        (p, (rounds[k] * size.min(1.0) * (1.0 - across)).max(2e-4))
                    })
                    .collect();
                round_each(&corners, 2).iter().map(|p| Vec3::new(p.x, y, -p.y)).collect()
            })
            .collect();
        Shape::loft(&rings)
    }
}

// ---------------------------------------------------------------- chisels

/// Half of the thickness of the head of a chisel at the teeth.
const ROOT_HALF: f32 = 0.155;

/// What is different between the chisels with a round shaft.
struct Chisel {
    count: usize,
    pitch: f32,
    /// Half of the long and of the short side of a hole.
    half: Vec2,
    root: f32,
    /// The number on the head.
    size: char,
    seed: f32,
}

impl Chisel {
    fn model(&self) -> ToolModel {
        let root = self.root;
        // The outer sides of the head are a little inside the row, so a row can continue.
        let head_half = self.pitch * self.count as f32 / 2.0 - 0.02;
        let teeth = Row {
            count: self.count,
            pitch: self.pitch,
            half: self.half,
            root,
            root_half: ROOT_HALF,
            limit: (head_half * head_half - ROOT_HALF * ROOT_HALF).sqrt(),
            point: self.half.x * 2.7,
            blunt: 0.0,
        };

        // A round bar with two milled sides. The rings are close together where the mill came out.
        let mut heights = vec![root, root + 0.02, 1.4, 1.65, 1.9, 2.15, 2.7, 3.15];
        heights.extend((1..=24).map(|i| 3.2 + 1.36 * i as f32 / 24.0));
        let mut head = vec![Vec2::new(0.0, root)];
        head.extend(
            heights
                .iter()
                .map(|&y| Vec2::new(head_half + (0.49 - head_half) * ramp(3.1, 4.35, y), y)),
        );
        let head = rod(&head, 0.022, |y| {
            milled(y, 0.0, 3.35, ROOT_HALF + (0.205 - ROOT_HALF) * ramp(root, 2.1, y), 1.9)
        });

        let mut shaft = profile(&[
            (0.49, 4.56, 0.0),
            (0.452, 4.60, 0.02),
            (0.452, 4.67, 0.02),
            (0.50, 4.71, 0.02),
            (0.50, 4.93, 0.02),
            (0.460, 4.97, 0.02),
            (0.460, 5.03, 0.02),
            (0.50, 5.07, 0.02),
            (0.50, 9.0, 0.0),
        ]);
        let (radius, top, lip) = (0.505, 10.6, 0.06);
        shaft.extend(hit_lip(radius, top, lip));
        let hit = |s| battered(s, radius, top, 40 + (self.seed * 10.0) as u64, 0.15);
        let mark = short_number(self.size, '0', 0.30, 0.042)
            .moved(0.0, 3.0, 0.205)
            .and(text::raised("MM", 0.18, 0.025, 0.0012).moved(0.0, 2.67, 0.205));

        let wide = (head_half * 2.6).max(1.9);
        let s = self.seed;
        let model = ToolModel::default()
            .part("teeth", Surface::polished_steel().age(0.12).seed(s), teeth.shape())
            .part("head", Surface::steel().roughness(0.26).age(0.4).seed(s + 0.1), head)
            .part(
                "shaft",
                Surface::steel().around(Vec3::Y).age(0.5).seed(s + 0.2),
                hit(turned(&shaft, SHAFT_SIDES)),
            )
            .part("hit_face", hammered().seed(s + 0.3), hit(hit_face(radius, top, lip)))
            .part("mark", etch().seed(s + 0.4), mark)
            .view("teeth", Vec3::new(0.0, 0.7, 0.0), Vec3::new(0.45, 0.22, 1.0), wide + 0.9)
            .view("tips", Vec3::new(0.0, 0.3, 0.0), Vec3::new(-0.35, -0.75, 0.8), wide)
            .view("mark", Vec3::new(0.0, 3.0, 0.2), Vec3::new(-0.35, 0.25, 1.0), 3.8);
        settled(model, lying(0.0))
    }
}

/// Fine chisel for watch straps and wallets: 6 teeth, 3 mm from tooth to tooth.
/// The origin is the middle of the row at the tips.
pub fn stitching_chisel_3mm() -> ToolModel {
    Chisel {
        count: CHISEL_3MM_TEETH,
        pitch: CHISEL_3MM_PITCH_CM,
        half: Vec2::new(0.100, 0.040),
        root: 1.02,
        size: '3',
        seed: 1.3,
    }
    .model()
}

/// Strong chisel for belts and bags: 4 teeth, 5 mm from tooth to tooth.
/// The origin is the middle of the row at the tips.
pub fn stitching_chisel_5mm() -> ToolModel {
    Chisel {
        count: CHISEL_5MM_TEETH,
        pitch: CHISEL_5MM_PITCH_CM,
        half: Vec2::new(0.165, 0.060),
        root: 1.30,
        size: '5',
        seed: 2.6,
    }
    .model()
}

/// Chisel for curves: 2 teeth, 4 mm from tooth to tooth.
/// The origin is the middle between the two tips.
pub fn two_tooth_chisel() -> ToolModel {
    Chisel {
        count: TWO_TOOTH_TEETH,
        pitch: TWO_TOOTH_PITCH_CM,
        half: Vec2::new(0.132, 0.050),
        root: 1.18,
        size: '4',
        seed: 3.9,
    }
    .model()
}

// ---------------------------------------------------------------- pricking iron

/// Pricking iron: a wide flat head with 10 short, thin teeth. It marks the leather only.
/// The origin is the middle of the row at the tips.
pub fn pricking_iron() -> ToolModel {
    let head_half = PRICKING_PITCH_CM * PRICKING_TEETH as f32 / 2.0 - 0.01;
    let (root, root_half, ground) = (0.44, 0.125, 1.05);
    let teeth = Row {
        count: PRICKING_TEETH,
        pitch: PRICKING_PITCH_CM,
        half: Vec2::new(0.112, 0.026),
        root,
        root_half,
        limit: head_half,
        point: 0.20,
        blunt: 0.72,
    };

    // A flat bar: half of the width, half of the thickness and the round of the corners.
    let ring = |y: f32, half: Vec2, round: f32| -> Vec<Vec3> {
        rounded_rect(Vec2::ZERO, half * 2.0, round, 5)
            .iter()
            .map(|p| Vec3::new(p.x, y, p.y))
            .collect()
    };
    let thick = |y: f32| root_half + 0.155 * ramp(root - 0.2, 2.6, y) + 0.22 * ramp(2.6, 5.0, y);
    // The smith made the teeth and this narrow part bright again.
    let bright: Vec<_> = [root, root + 0.15, root + 0.35, ground]
        .iter()
        .map(|&y| ring(y, Vec2::new(head_half, thick(y)), 0.03))
        .collect();
    let mut rings = vec![
        ring(ground, Vec2::new(head_half - 0.02, thick(ground) - 0.01), 0.03),
        ring(ground, Vec2::new(head_half + 0.012, thick(ground) + 0.012), 0.03),
    ];
    rings.extend((1..=34).map(|i| {
        let y = ground + (6.3 - ground) * i as f32 / 34.0;
        // The shoulders are round, and then the bar gets narrow and becomes round.
        let narrow = ramp(1.55, 3.9, y).powf(0.8);
        let half = Vec2::new(head_half + 0.012 + (0.5 - head_half - 0.012) * narrow, thick(y));
        let half = Vec2::new(half.x, half.y + (0.5 - half.y) * ramp(4.6, 6.0, y));
        ring(y, half, 0.05 + 0.44 * ramp(3.6, 6.0, y))
    }));
    let head = Shape::loft(&rings);

    let mut shaft = profile(&[
        (0.42, 6.22, 0.0),
        (0.46, 6.22, 0.0),
        (0.53, 6.26, 0.03),
        (0.53, 6.46, 0.03),
        (0.475, 6.50, 0.02),
        (0.475, 6.58, 0.02),
        (0.53, 6.62, 0.03),
        (0.53, 6.82, 0.03),
        (0.50, 6.88, 0.03),
        (0.50, 8.0, 0.0),
    ]);
    let (radius, top, lip) = (0.505, 9.3, 0.05);
    shaft.extend(hit_lip(radius, top, lip));
    let hit = |s| battered(s, radius, top, 61, 0.15);
    let mark = short_number('3', '4', 0.34, 0.045)
        .and(text::raised("MM", 0.20, 0.028, 0.0012).moved(0.62, -0.06, 0.0))
        .moved(-0.2, 0.0, 0.0)
        .turned_x(5.4)
        .moved(0.0, 1.75, thick(1.75) + 0.015);

    let dark = Surface::dark_steel()
        .colors(Color::srgb(0.20, 0.20, 0.215), Color::srgb(0.60, 0.60, 0.61))
        .age(0.45);
    let model = ToolModel::default()
        .part("teeth", Surface::polished_steel().age(0.15).seed(0.6), teeth.shape())
        .part("ground_part", Surface::steel().roughness(0.24).age(0.3), Shape::loft(&bright))
        .part("head", dark.seed(0.7), head)
        .part("shaft", dark.around(Vec3::Y).seed(0.8), hit(turned(&shaft, SHAFT_SIDES)))
        .part("hit_face", hammered().seed(0.9), hit(hit_face(radius, top, lip)))
        .part("mark", Surface::steel().roughness(0.4).seed(0.3), mark)
        .view("teeth", Vec3::new(0.0, 0.7, 0.0), Vec3::new(0.4, 0.2, 1.0), 4.4)
        .view("tips", Vec3::new(0.0, 0.3, 0.0), Vec3::new(-0.3, -0.75, 0.8), 3.8)
        .view("head", Vec3::new(0.0, 2.6, 0.0), Vec3::new(-0.45, 0.3, 1.0), 7.5);
    settled(model, lying(0.0))
}

// ---------------------------------------------------------------- diamond awl

/// Diamond awl: a short blade with four sharp edges in a turned handle.
/// The origin is the tip. The long side of the diamond is along X.
pub fn diamond_awl() -> ToolModel {
    let mut heights = vec![0.0, 0.012, 0.04, 0.10, 0.2];
    heights.extend((1..=12).map(|i| 0.2 + 1.3 * i as f32 / 12.0));
    heights.extend([2.2, 3.0, 3.3]);
    let blade: Vec<Vec<Vec3>> = heights
        .iter()
        .map(|&y| {
            // The point is long and a little round. Behind it the blade gets wider very slowly.
            let t = (y / 1.5).min(1.0);
            let size = 0.01 + 0.89 * (1.0 - (1.0 - t).powf(1.7)) + 0.10 * y / 3.3;
            let (long, short) = (0.165 * size, 0.088 * size);
            let corners = [
                (Vec2::new(long, 0.0), 0.004 * size),
                (Vec2::new(0.0, short), 0.02 * size),
                (Vec2::new(-long, 0.0), 0.004 * size),
                (Vec2::new(0.0, -short), 0.02 * size),
            ];
            round_each(&corners, 3).iter().map(|p| Vec3::new(p.x, y, p.y)).collect()
        })
        .collect();
    // The round root of the blade goes into the ferrule.
    let root = Shape::lathe(
        &[(0.0, 3.05), (0.11, 3.05), (0.17, 3.2), (0.185, 3.3), (0.185, 3.7), (0.0, 3.7)]
            .map(Vec2::from),
        40,
    );
    let handle = turned_handle(
        &[
            (0.505, 4.60),
            (0.585, 4.72),
            (0.600, 4.90),
            (0.540, 5.10),
            (0.560, 5.60),
            (0.720, 6.50),
            (0.980, 7.50),
            (1.210, 8.60),
            (1.320, 9.60),
            (1.360, 10.40),
            (1.300, 11.10),
            (1.050, 11.62),
            (0.640, 11.86),
            (0.250, 11.93),
        ],
        &[(5.12, 0.03, 0.03), (8.30, 0.028, 0.026), (8.46, 0.028, 0.026)],
        72,
        5.0,
    );
    let wood = Surface::maple()
        .along(Vec3::Y)
        .colors(Color::srgb(0.80, 0.63, 0.36), Color::srgb(0.60, 0.42, 0.21));
    let model = ToolModel::default()
        .part(
            "blade",
            Surface::polished_steel().along(Vec3::X).age(0.12).seed(0.5),
            Shape::loft(&blade),
        )
        .part("root", Surface::steel().around(Vec3::Y).seed(0.6), root)
        .part(
            "ferrule",
            Surface::brass().around(Vec3::Y).age(0.4).seed(1.7),
            ferrule((0.38, 3.42), (0.50, 4.62), 64),
        )
        .part("handle", wood.gloss(0.5).roughness(0.4).age(0.5).seed(1.9), handle)
        .view("blade", Vec3::new(0.0, 1.5, 0.0), Vec3::new(0.5, 0.25, 1.0), 4.6)
        .view("tip", Vec3::new(0.0, 0.5, 0.0), Vec3::new(0.5, -0.5, 0.8), 1.8)
        .view("handle", Vec3::new(0.0, 8.0, 0.0), Vec3::new(0.3, 0.45, 1.0), 9.5);
    settled(model, lying(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_have_the_correct_width() {
        for (model, count, pitch) in [
            (stitching_chisel_3mm(), CHISEL_3MM_TEETH, CHISEL_3MM_PITCH_CM),
            (stitching_chisel_5mm(), CHISEL_5MM_TEETH, CHISEL_5MM_PITCH_CM),
            (two_tooth_chisel(), TWO_TOOTH_TEETH, TWO_TOOTH_PITCH_CM),
            (pricking_iron(), PRICKING_TEETH, PRICKING_PITCH_CM),
        ] {
            let (low, high) = model.parts[0].shape.bounds();
            assert!(low.y.abs() < 1e-4 && (high.x + low.x).abs() < 1e-3);
            // The end teeth must not go outside their part of the row.
            assert!((high.x - low.x) <= pitch * count as f32);
            assert!((high.x - low.x) > pitch * (count as f32 - 0.5));
        }
    }
}
