//! The small things that fly: crumbs, curls, dust, sparks and light. This file only moves them.
//! `draw.rs` makes the meshes. All lengths are in cm.

use std::f32::consts::TAU;

use bevy::prelude::*;

use crate::dice::Dice;

/// Bits that are pieces of a material. They have their own mesh with light and shade.
pub const MOST_PIECES: usize = 220;
/// Bits that are soft or bright.
pub const MOST_LIGHTS: usize = 160;
/// New bits in one second, also when the game does a step for the player.
const MOST_IN_A_SECOND: f32 = 260.0;
/// Real gravity is 981. The player sees more with less of it.
const GRAVITY: f32 = 430.0;

/// Linear colours. More than 1 is bright.
pub const GOLD: [Vec3; 2] = [Vec3::new(2.6, 1.25, 0.3), Vec3::new(2.2, 1.7, 0.75)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A small piece without a clear form.
    Crumb,
    /// A thin strip that rolls up: from a beveler, a groover or a skiving knife.
    Curl,
    /// The round piece from a hole.
    Plug,
    /// A flat piece from beside the cut.
    Scrap,
    /// Dye, glue, paint or water.
    Drop,
    /// Soft dust.
    Puff,
    Spark,
    Glow,
    /// A circle on the leather that becomes larger.
    Ring,
}

impl Kind {
    pub fn is_piece(self) -> bool {
        matches!(self, Self::Crumb | Self::Curl | Self::Plug | Self::Scrap)
    }

    /// Air stops light bits. The part of the speed that is lost in one second is about this.
    fn drag(self) -> f32 {
        match self {
            Self::Puff => 5.0,
            Self::Spark => 2.4,
            Self::Curl => 2.0,
            Self::Crumb | Self::Scrap => 1.2,
            _ => 0.6,
        }
    }

    fn weight(self) -> f32 {
        match self {
            Self::Puff => -0.02,
            Self::Glow | Self::Ring => 0.0,
            Self::Spark => 0.35,
            Self::Curl => 0.7,
            _ => 1.0,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Bit {
    pub kind: Kind,
    pub at: Vec3,
    pub speed: Vec3,
    pub turn: Quat,
    spin: Vec3,
    /// Half the length, or the radius.
    pub size: f32,
    pub color: Vec3,
    age: f32,
    life: f32,
    floor: f32,
    /// 0 to 1. It gives each bit its own form.
    pub seed: f32,
}

impl Bit {
    /// The part of the life that is over, 0 to 1.
    pub fn part(&self) -> f32 {
        (self.age / self.life).clamp(0.0, 1.0)
    }

    /// The size now. A piece comes fast and becomes smaller at its end.
    pub fn size_now(&self) -> f32 {
        let part = self.part();
        let rest = 1.0 - part;
        self.size
            * match self.kind {
                Kind::Ring => 0.25 + 0.75 * (1.0 - rest.powi(3)),
                Kind::Glow => 0.55 + 0.45 * (1.0 - rest.powi(3)),
                Kind::Puff => 0.5 + 1.1 * (1.0 - rest * rest),
                Kind::Spark => rest.sqrt(),
                _ => (rest / 0.35).min(1.0),
            }
    }

    /// How much of its light or colour a bit has now, 0 to 1.
    pub fn strength(&self) -> f32 {
        let rest = 1.0 - self.part();
        match self.kind {
            Kind::Glow => rest * rest,
            Kind::Puff => 0.3 * rest,
            Kind::Ring => 0.7 * rest * rest,
            _ => rest.min(0.5) * 2.0,
        }
    }

    fn step(&mut self, seconds: f32) {
        self.age += seconds;
        self.speed.y -= GRAVITY * self.kind.weight() * seconds;
        self.speed *= (-self.kind.drag() * seconds).exp();
        self.at += self.speed * seconds;
        self.turn = (Quat::from_scaled_axis(self.spin * seconds) * self.turn).normalize();
        if self.at.y < self.floor && self.speed.y < 0.0 {
            // It jumps one or two times and then lies still.
            self.at.y = self.floor;
            self.speed = Vec3::new(0.45, -0.32, 0.45) * self.speed;
            self.spin *= 0.35;
        }
    }
}

/// How much larger bits are in a far view. Without it, the player does not see them on a bag.
pub fn scale(picture_height: f32) -> f32 {
    const NEAR_CM: f32 = 8.0;
    (picture_height / NEAR_CM).clamp(0.7, 4.0)
}

/// Some new bits of one kind.
#[derive(Clone, Copy, Debug)]
pub struct Spray {
    pub kind: Kind,
    /// The mean number. 0.5 is one bit in two sprays.
    pub count: f32,
    pub at: Vec3,
    /// They start this far from `at`.
    pub around: f32,
    /// The mean speed up, and the mean speed in the other directions.
    pub up: f32,
    pub way: Vec3,
    /// The random part of the speed.
    pub fan: f32,
    pub size: f32,
    /// Each bit has a colour between these two.
    pub colors: [Vec3; 2],
    pub life: f32,
    /// The bits fall to this height.
    pub floor: Option<f32>,
    /// See `scale`. It changes the sizes and the speeds.
    pub scale: f32,
}

impl Spray {
    pub fn new(kind: Kind) -> Self {
        let size = match kind {
            Kind::Crumb => 0.05,
            Kind::Curl => 0.2,
            Kind::Plug => 0.15,
            Kind::Scrap => 0.28,
            Kind::Drop => 0.05,
            Kind::Puff => 0.4,
            Kind::Spark => 0.035,
            Kind::Glow | Kind::Ring => 0.5,
        };
        Self {
            kind,
            count: 1.0,
            at: Vec3::ZERO,
            around: 0.0,
            up: 0.0,
            way: Vec3::ZERO,
            fan: 0.0,
            size,
            colors: [Vec3::ONE; 2],
            life: 0.6,
            floor: None,
            scale: 1.0,
        }
    }
}

#[derive(Resource)]
pub struct Bits {
    all: Vec<Bit>,
    dice: Dice,
    /// How many new bits are possible now.
    left: f32,
}

impl Default for Bits {
    fn default() -> Self {
        Self { all: Vec::new(), dice: Dice::default(), left: MOST_IN_A_SECOND }
    }
}

impl Bits {
    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Bit> {
        self.all.iter()
    }

    pub fn spray(&mut self, spray: Spray) {
        let Self { all, dice, left } = self;
        let most = if spray.kind.is_piece() { MOST_PIECES } else { MOST_LIGHTS };
        let now = all.iter().filter(|b| b.kind.is_piece() == spray.kind.is_piece()).count();
        let count = dice.count(spray.count).min(most - now.min(most)).min(*left as usize);
        *left -= count as f32;
        let grow = spray.scale;
        for _ in 0..count {
            let mut out = dice.in_ball();
            // The leather is below, so nothing flies down.
            out.y = out.y.abs();
            let around = dice.in_ball() * Vec3::new(1.0, 0.0, 1.0) * spray.around;
            let is_light = matches!(spray.kind, Kind::Glow | Kind::Ring);
            let size = if is_light { 1.0 } else { dice.between(0.6, 1.4) };
            let up = spray.up * dice.between(0.6, 1.25);
            // The square root keeps the paths short in a far view.
            let speed = (Vec3::Y * up + spray.way + out * spray.fan) * grow.sqrt();
            all.push(Bit {
                kind: spray.kind,
                at: spray.at + around,
                speed: if is_light { Vec3::ZERO } else { speed },
                turn: Quat::from_scaled_axis(dice.in_ball() * TAU / 2.0),
                spin: dice.in_ball() * 26.0,
                size: spray.size * size * grow,
                color: spray.colors[0].lerp(spray.colors[1], dice.part()),
                age: 0.0,
                life: spray.life * if is_light { 1.0 } else { dice.between(0.7, 1.2) },
                floor: spray.floor.unwrap_or(spray.at.y),
                seed: dice.part(),
            });
        }
    }

    pub fn step(&mut self, seconds: f32) {
        // After a pause of the browser, the bits do not jump.
        let seconds = seconds.min(0.05);
        self.rest(seconds);
        self.all.iter_mut().for_each(|bit| bit.step(seconds));
        self.all.retain(|bit| bit.age < bit.life);
    }

    /// Time without bits.
    pub fn rest(&mut self, seconds: f32) {
        self.left = (self.left + MOST_IN_A_SECOND * seconds).min(MOST_IN_A_SECOND);
    }
}
