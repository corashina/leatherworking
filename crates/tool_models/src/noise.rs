//! Small random functions for shapes. The same seed always gives the same shape.

use bevy::math::{Vec2, Vec3};
use std::f32::consts::TAU;

/// Random numbers from a seed.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x2545_F491_4F6C_DD1D)
    }

    /// From 0.0 to 1.0.
    pub fn unit(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn range(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }

    /// From -1.0 to 1.0.
    pub fn signed(&mut self) -> f32 {
        self.range(-1.0, 1.0)
    }

    /// An even place in a disc with radius 1.
    pub fn disc(&mut self) -> Vec2 {
        Vec2::from_angle(self.unit() * TAU) * self.unit().sqrt()
    }
}

fn corner(x: i32, y: i32, z: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x8DA6_B343)
        ^ (y as u32).wrapping_mul(0xD816_3841)
        ^ (z as u32).wrapping_mul(0xCB1A_B31F);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    ((h ^ (h >> 15)) >> 8) as f32 / (1u32 << 23) as f32 - 1.0
}

/// Smooth noise from -1.0 to 1.0. One wave is about 2 units long.
pub fn noise(p: Vec3) -> f32 {
    let cell = p.floor();
    let f = p - cell;
    let w = f * f * (Vec3::splat(3.0) - 2.0 * f);
    let (x, y, z) = (cell.x as i32, cell.y as i32, cell.z as i32);
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let row = |dy, dz| mix(corner(x, y + dy, z + dz), corner(x + 1, y + dy, z + dz), w.x);
    mix(mix(row(0, 0), row(1, 0), w.y), mix(row(0, 1), row(1, 1), w.y), w.z)
}

/// Noise with finer and finer parts.
pub fn fbm(p: Vec3, parts: u32) -> f32 {
    let (mut sum, mut size, mut q) = (0.0, 0.5, p);
    for _ in 0..parts {
        sum += size * noise(q);
        size *= 0.5;
        q = q * 2.03 + Vec3::new(17.1, 9.2, 5.7);
    }
    sum
}
