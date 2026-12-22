//! Facial hair and the afro. They are thin layers of the skin, one above the other, with small dots of hair.
//! The same areas also colour the skin below.

use bevy::math::{Vec2, Vec3};

use crate::look::FacialHair;
use crate::surface::Surface;

/// The number of layers. The picture has one row for each.
pub const LAYERS: usize = 10;
/// The picture repeats after this distance around the head.
pub const REPEAT_CM: f32 = 4.0;
/// The same for the picture of the curls of an afro.
pub const CURLS_CM: f32 = 6.0;
/// The part of the head that a row of the picture covers, in cm.
pub const ROW_CM: (f32, f32) = (57.0, 74.0);

fn step(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// How much hair is at a place of the start shape: moustache, chin, and jaw with cheeks.
pub fn areas(p: Vec3) -> [f32; 3] {
    let (x, y) = (p.x.abs(), p.y);
    let front = step(4.5, 7.0, p.z);
    let t = (x / 2.6).min(1.0);
    let lip_top = 66.85 + 0.95 * (1.0 - t.powf(1.7));
    let lip_bottom = 66.85 - 1.45 * (1.0 - t * t).powf(0.75);
    let below_lip = step(lip_bottom - 0.05, lip_bottom - 0.45, y);
    let beside = step(2.55, 2.95, x);

    let nose = 69.15 - 0.45 * (x / 2.0).powi(2);
    let moustache =
        step(lip_top + 0.02, lip_top + 0.25, y) * step(nose, nose - 0.35, y) * step(3.5, 2.7, x);
    // The lower end follows the jaw from the chin to the ear.
    let throat = 60.4 + (10.5 - p.z).max(0.0) * 0.72;
    let chin = (below_lip.max(beside) * step(3.6, 2.8, x) * step(67.6, 66.9, y)).min(step(
        throat - 0.6,
        throat + 0.9,
        y,
    )) * step(7.5, 9.5, p.z);
    let cheek = 67.4 + 4.6 * step(3.2, 7.6, x);
    let jaw = step(cheek + 0.5, cheek - 0.6, y)
        * step(throat - 0.6, throat + 0.9, y)
        * step(2.2, 3.4, p.z)
        * (1.0 - ear(p))
        * below_lip.max(beside)
        * step(2.0, 3.0, x).max(step(64.6, 63.8, y));
    [moustache * front, chin, jaw]
}

impl FacialHair {
    /// The share of each area.
    fn shares(self) -> [f32; 3] {
        match self {
            Self::None => [0.0, 0.0, 0.0],
            Self::Moustache => [1.0, 0.0, 0.0],
            Self::Goatee => [1.0, 1.0, 0.0],
            Self::Stubble | Self::ShortBeard | Self::FullBeard => [1.0, 1.0, 1.0],
        }
    }

    pub fn cover(self, areas: [f32; 3]) -> f32 {
        self.shares().iter().zip(areas).map(|(a, b)| a * b).fold(0.0, f32::max)
    }

    /// How strong the colour on the skin is.
    pub fn paint(self) -> f32 {
        if self == Self::Stubble { 0.42 } else { 0.8 }
    }

    /// Length in cm. Stubble is only colour.
    fn length(self) -> f32 {
        match self {
            Self::None | Self::Stubble => 0.0,
            Self::Moustache => 0.55,
            Self::Goatee => 0.7,
            Self::ShortBeard => 0.4,
            Self::FullBeard => 1.2,
        }
    }
}

/// The front, side and back end of the hair on the scalp, as a height for a place on the head.
pub fn hair_edge(p: Vec3) -> f32 {
    let around = p.x.abs().atan2(p.z - 4.5);
    if around < 0.75 {
        80.2 - 1.6 * (around / 0.75).powi(2)
    } else if around < 1.45 {
        78.6 - (around - 0.75) / 0.7 * 7.0
    } else {
        71.6 - 5.6 * step(1.7, 2.6, around)
    }
}

/// How much of a place is ear. No hair grows there.
pub fn ear(p: Vec3) -> f32 {
    step(7.2, 7.7, p.x.abs()) * step(77.0, 75.5, p.y)
}

/// Hair that grows out of the skin in layers.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
pub enum Growth {
    #[default]
    None,
    Beard(FacialHair),
    Afro,
}

impl Growth {
    fn length(self) -> f32 {
        match self {
            Self::None => 0.0,
            Self::Beard(style) => style.length(),
            Self::Afro => 4.6,
        }
    }

    fn cover(self, p: Vec3) -> f32 {
        match self {
            Self::None => 0.0,
            Self::Beard(style) => style.cover(areas(p)),
            Self::Afro => step(-0.4, 2.2, p.y - hair_edge(p)) * (1.0 - ear(p)),
        }
    }
}

/// The layers of one style on the start shape.
#[derive(Default)]
pub struct Layers {
    pub growth: Growth,
    /// The point of the surface for each mesh point.
    pub from: Vec<u32>,
    height: Vec<f32>,
    /// Added to the way out of the skin.
    lean: Vec<Vec3>,
    pub uvs: Vec<Vec2>,
    pub colors: Vec<[f32; 4]>,
    pub triangles: Vec<u32>,
}

impl Layers {
    /// `points` is the start shape of `surface`. `head` tells which faces are on the head.
    pub fn new(growth: Growth, surface: &Surface, points: &[Vec3], head: &[bool]) -> Self {
        let mut layers = Self { growth, ..Self::default() };
        if growth.length() == 0.0 {
            return layers;
        }
        let cover: Vec<f32> = points.iter().map(|p| growth.cover(*p)).collect();
        let mut place = vec![u32::MAX; points.len()];
        let mut base = Vec::new();
        let mut chosen = Vec::new();
        for (quad, _) in surface.quads.iter().zip(head).filter(|(_, head)| **head) {
            if quad.iter().all(|&i| cover[i as usize] < 0.02) {
                continue;
            }
            chosen.push(quad.map(|i| {
                let at = &mut place[i as usize];
                if *at == u32::MAX {
                    *at = base.len() as u32;
                    base.push(i);
                }
                *at
            }));
        }
        for layer in 0..LAYERS {
            for &i in &base {
                layers.point(layer, i, points[i as usize], cover[i as usize]);
            }
            let start = (layer * base.len()) as u32;
            for &[a, b, c, d] in &chosen {
                layers.triangles.extend([a, b, c, a, c, d].map(|i| i + start));
            }
        }
        layers
    }

    fn point(&mut self, layer: usize, i: u32, p: Vec3, cover: f32) {
        let share = (layer as f32 + 1.0) / LAYERS as f32;
        let (uv, color, height, lean);
        if self.growth == Growth::Afro {
            // The first layer has no holes. Each next layer shows only the higher curls.
            let share = 0.5 + 0.5 * layer as f32 / (LAYERS - 1) as f32;
            let out = (p - Vec3::new(0.0, 74.5, 3.5)).normalize_or(Vec3::Y);
            let flat = Vec2::new(out.x, out.z).normalize_or_zero();
            // Each layer moves a little to the side in a circle, so the hairs are not straight.
            let curl = Vec2::from_angle(share * 22.0) * 0.012;
            uv = flat * out.y.acos() * 10.0 / CURLS_CM + curl;
            let light = 0.35 + 0.65 * ((share - 0.5) * 2.0).sqrt();
            color = [light, light, light, 0.5 / share];
            height = share * cover.sqrt();
            lean = out * 2.0;
        } else {
            let row = ((ROW_CM.1 - p.y) / (ROW_CM.1 - ROW_CM.0)).clamp(0.01, 0.99);
            // Distance along the skin from the middle of the face.
            let around = p.x.atan2(p.z - 4.5) * 7.5;
            uv = Vec2::new(around / REPEAT_CM, (layer as f32 + row) / LAYERS as f32);
            color = [1.0, 1.0, 1.0, step(0.05, 0.5, cover)];
            // The beard is longer at the chin.
            let long = 1.0 + 0.6 * step(64.0, 61.0, p.y) * step(5.0, 9.0, p.z);
            height = share * long * cover.powf(0.6);
            lean = Vec3::NEG_Y * 0.7 * share;
        }
        self.from.push(i);
        self.uvs.push(uv);
        self.colors.push(color);
        self.height.push(height * self.growth.length() + 0.015 * share);
        self.lean.push(lean);
    }

    /// The place and the normal of a mesh point. `out` is the normal of the skin.
    pub fn place(&self, i: usize, skin: Vec3, out: Vec3) -> (Vec3, Vec3) {
        let way = (out + self.lean[i]).normalize_or(out);
        let normal = if self.growth == Growth::Afro { way } else { out };
        (skin + way * self.height[i], normal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lips_the_nose_and_the_forehead_have_no_hair() {
        for p in [
            Vec3::new(0.0, 66.8, 14.5),
            Vec3::new(1.5, 66.9, 14.0),
            Vec3::new(0.0, 70.5, 16.0),
            Vec3::new(0.0, 79.0, 13.0),
            Vec3::new(3.0, 73.3, 12.0),
        ] {
            assert!(areas(p).iter().all(|a| *a < 0.05), "{p}: {:?}", areas(p));
        }
        assert!(areas(Vec3::new(0.0, 62.5, 13.0))[1] > 0.9);
        assert!(areas(Vec3::new(0.8, 68.4, 14.0))[0] > 0.5);
        assert!(areas(Vec3::new(6.8, 67.0, 6.0))[2] > 0.9);
        let ear = Vec3::new(8.2, 72.0, 3.0);
        assert!(areas(ear)[2] < 0.05 && Growth::Afro.cover(ear) < 0.05);
    }
}
