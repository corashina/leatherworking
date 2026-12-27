//! Random numbers for the picture only.

use bevy::math::Vec3;

pub struct Dice(u32);

impl Default for Dice {
    fn default() -> Self {
        Self(0x9E37_79B9)
    }
}

impl Dice {
    /// 0 to 1. This is xorshift.
    pub fn part(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1 << 24) as f32
    }

    pub fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.part()
    }

    /// A place in a ball with the radius 1.
    pub fn in_ball(&mut self) -> Vec3 {
        loop {
            let p = Vec3::new(self.part(), self.part(), self.part()) * 2.0 - 1.0;
            if p.length_squared() <= 1.0 {
                return p;
            }
        }
    }

    /// Rounds up or down, so that the mean is correct: 0.3 gives 1 in three of ten times.
    pub fn count(&mut self, mean: f32) -> usize {
        (mean.max(0.0) + self.part()) as usize
    }
}
