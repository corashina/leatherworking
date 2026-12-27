//! The parts that all tools share: loops, short sounds and the average speed.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use leather_core::FULL_PUNCH_FORCE;
use std::f32::consts::{FRAC_PI_2, PI};

use crate::pick::Pick;
use crate::{PlaySound, Sound};

/// A slower movement is silent.
const STILL_MM_S: f32 = 2.0;
/// The mouse does not move evenly, so the speed is an average over about this time.
const SPEED_TIME_S: f32 = 0.06;

const MEDIUM_FORCE: f32 = 0.5;
/// A larger angle error gives the dull sound.
pub const TILTED_RAD: f32 = 0.2;
/// The tool is out of the leather above this height.
pub const OUT_MM: f32 = -0.2;

/// The tight sound comes a little before 1.0, so that the player has time to stop.
const TIGHT: f32 = 0.9;
const TOO_TIGHT: f32 = 1.25;
/// At this speed, the thread is at its loudest.
const FAST_THREAD_MM_S: f32 = 60.0;

/// How a loop sounds now. Volume 1.0 is the level of the file.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    pub volume: f32,
    pub speed: f32,
}

/// The sound that continues while the tool moves. The player has one tool, so there is one loop.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Loop(pub Option<(Sound, Level)>);

impl Loop {
    /// `fast_mm_s` is the speed of the loudest sound.
    pub fn moving(sound: Sound, speed_mm_s: f32, fast_mm_s: f32) -> Self {
        if speed_mm_s < STILL_MM_S {
            return Self(None);
        }
        let part = (speed_mm_s / fast_mm_s).min(1.0);
        Self(Some((sound, Level { volume: 0.6 + part, speed: 0.85 + 0.35 * part })))
    }

    /// A tight thread does not run.
    pub fn thread(sound: Sound, speed_mm_s: f32, tension: f32) -> Self {
        if tension < 1.0 { Self::moving(sound, speed_mm_s, FAST_THREAD_MM_S) } else { Self(None) }
    }
}

/// The average speed of a tool.
#[derive(Default)]
pub struct Speed(pub f32);

impl Speed {
    pub fn add(&mut self, moved_mm: f32, seconds: f32) {
        if seconds > 0.0 {
            self.0 += (moved_mm / seconds - self.0) * (1.0 - (-seconds / SPEED_TIME_S).exp());
        }
    }
}

#[derive(SystemParam)]
pub struct Play<'w> {
    pick: ResMut<'w, Pick>,
    out: MessageWriter<'w, PlaySound>,
}

impl Play<'_> {
    pub fn once(&mut self, sound: Sound) {
        self.after(sound, 0.0);
    }

    pub fn after(&mut self, sound: Sound, delay_s: f32) {
        let speed = self.pick.between(0.96, 1.04);
        self.tone(sound, speed, delay_s);
    }

    /// A layer below or above the sound of a tool.
    pub fn layer(&mut self, sound: Sound, speed: f32, volume: f32) {
        let file = self.pick.file(sound);
        let speed = speed * self.pick.between(0.97, 1.03);
        self.out.write(PlaySound { sound, file, speed, delay_s: 0.0, volume });
    }

    /// One file at an exact speed.
    pub fn exact(&mut self, sound: Sound, file: usize, speed: f32) {
        self.out.write(PlaySound { sound, file, speed, delay_s: 0.0, volume: 1.0 });
    }

    /// With an exact speed, for a sound that is a note.
    pub fn tone(&mut self, sound: Sound, speed: f32, delay_s: f32) {
        let file = self.pick.file(sound);
        self.out.write(PlaySound { sound, file, speed, delay_s, volume: 1.0 });
    }
}

/// One pull of a thread, a strand or an edge. It tells the player when the pull is correct, and
/// when it is too strong.
#[derive(Default)]
pub struct Pull(Option<Tension>);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Tension {
    Tight,
    TooTight,
}

impl Pull {
    /// A loose thread is silent. `tight` is the sound of a correct pull.
    pub fn tension(&mut self, tension: f32, tight: Sound, play: &mut Play) {
        let (now, sound) = if tension >= TOO_TIGHT {
            (Tension::TooTight, Sound::ThreadTooTight)
        } else if tension >= TIGHT {
            (Tension::Tight, tight)
        } else {
            return;
        };
        if self.0 < Some(now) {
            self.0 = Some(now);
            play.once(sound);
        }
    }

    pub fn end(&mut self) {
        self.0 = None;
    }
}

/// The chisel. A hard hit makes a full hole.
pub fn chisel_sound(force: f32, tilt_rad: f32) -> Sound {
    if tilt_rad > TILTED_RAD {
        Sound::ChiselHitTilted
    } else if force >= FULL_PUNCH_FORCE {
        Sound::ChiselHitHard
    } else if force >= MEDIUM_FORCE {
        Sound::ChiselHitMedium
    } else {
        Sound::ChiselHitSoft
    }
}

/// The angle between a tool and its target. A slit looks the same after half a turn.
pub fn tilt(angle_rad: f32, target_rad: f32) -> f32 {
    ((angle_rad - target_rad + FRAC_PI_2).rem_euclid(PI) - FRAC_PI_2).abs()
}
