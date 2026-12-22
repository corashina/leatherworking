//! Chooses the tool sounds from the work on the bench.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use leather_core::ecs::{BenchInput, ToolPose, Work};
use leather_core::{BenchEvent, FULL_PUNCH_FORCE, PieceRecord, Point, Step};
use std::f32::consts::{FRAC_PI_2, PI};

use crate::pick::Pick;
use crate::{PlaySound, Sound};

/// At this speed, a loop is at its loudest.
const FAST_CUT_MM_S: f32 = 120.0;
const FAST_THREAD_MM_S: f32 = 60.0;
/// A slower movement is silent.
const STILL_MM_S: f32 = 2.0;
/// The mouse does not move evenly, so the speed is an average over about this time.
const SPEED_TIME_S: f32 = 0.05;

const MEDIUM_FORCE: f32 = 0.5;
/// A larger angle error gives the dull sound.
const TILTED_RAD: f32 = 0.2;
/// The chisel is out of the leather above this height.
const OUT_MM: f32 = -0.2;

/// The tight sound comes a little before 1.0, so that the player has time to stop.
const TIGHT: f32 = 0.9;
const TOO_TIGHT: f32 = 1.25;
const SNIP_DELAY_S: f32 = 0.6;

/// How a loop sounds now. Volume 0.0 is silent, 1.0 is the level of the file.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    pub volume: f32,
    pub speed: f32,
}

impl Level {
    const SILENT: Self = Self { volume: 0.0, speed: 1.0 };

    fn moving(speed_mm_s: f32, fast_mm_s: f32) -> Self {
        if speed_mm_s < STILL_MM_S {
            return Self::SILENT;
        }
        let part = (speed_mm_s / fast_mm_s).min(1.0);
        Self { volume: 0.6 + part, speed: 0.85 + 0.35 * part }
    }
}

/// The sounds that continue while a tool moves.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Loops {
    pub cut: Level,
    pub thread: Level,
}

impl Default for Loops {
    fn default() -> Self {
        Self { cut: Level::SILENT, thread: Level::SILENT }
    }
}

impl Loops {
    pub fn all(&self) -> [(Sound, Level); 2] {
        [(Sound::KnifeCut, self.cut), (Sound::ThreadPull, self.thread)]
    }
}

#[derive(SystemParam)]
pub struct Play<'w> {
    pick: ResMut<'w, Pick>,
    out: MessageWriter<'w, PlaySound>,
}

impl Play<'_> {
    fn once(&mut self, sound: Sound) {
        self.after(sound, 0.0);
    }

    fn after(&mut self, sound: Sound, delay_s: f32) {
        let file = self.pick.file(sound);
        let speed = self.pick.between(0.96, 1.04);
        self.out.write(PlaySound { sound, file, speed, delay_s });
    }
}

/// What the tool did until the last frame.
#[derive(Default)]
pub struct Before {
    step: Option<Step>,
    effort: f32,
    at: Point,
    speed_mm_s: f32,
    chisel_in: bool,
    /// The last sound of this pull of the thread.
    pull: Option<Sound>,
}

pub fn tool_sounds(
    mut inputs: MessageReader<BenchInput>,
    work: Res<Work>,
    pose: Res<ToolPose>,
    time: Res<Time>,
    mut before: Local<Before>,
    mut loops: ResMut<Loops>,
    mut play: Play,
) {
    let record = &work.0;
    let before = &mut *before;
    let holds = pose.effort > 0.0;

    if holds && before.effort <= 0.0 {
        match record.step {
            Step::Cut => play.once(Sound::KnifeIn),
            Step::Punch => play.once(Sound::ChiselPlace),
            Step::Stitch => play.once(Sound::NeedleIn),
            Step::Done => {}
        }
    }

    if holds && record.step == Step::Stitch {
        pull_sound(pose.effort, before, &mut play);
    }
    for BenchInput(event) in inputs.read() {
        match *event {
            BenchEvent::CutTo(_) => {}
            BenchEvent::CutDone => play.once(Sound::KnifeOut),
            BenchEvent::Punch { at, angle_rad, force } => {
                // The record can ignore an event. Then there is no hole and no sound.
                if let Some(hole) = record.holes.iter().rposition(|hole| hole.at == at) {
                    play.once(hit_sound(force, tilt(record, hole, angle_rad)));
                    before.chisel_in = true;
                }
            }
            BenchEvent::Stitch { tension } => {
                pull_sound(tension, before, &mut play);
                before.pull = None;
            }
        }
    }
    if !holds {
        before.pull = None;
    }

    if before.chisel_in && pose.lift_mm > OUT_MM {
        before.chisel_in = false;
        play.once(Sound::ChiselPull);
    }
    if record.step == Step::Done && before.step == Some(Step::Stitch) {
        play.after(Sound::ThreadSnip, SNIP_DELAY_S);
    }

    let seconds = time.delta_secs();
    if !holds || before.effort <= 0.0 {
        before.speed_mm_s = 0.0;
    } else if seconds > 0.0 {
        let speed = pose.at.distance(before.at) / seconds;
        before.speed_mm_s += (speed - before.speed_mm_s) * (1.0 - (-seconds / SPEED_TIME_S).exp());
    }
    let mut next = Loops::default();
    match record.step {
        Step::Cut => next.cut = Level::moving(before.speed_mm_s, FAST_CUT_MM_S),
        // A tight thread does not run.
        Step::Stitch if pose.effort < 1.0 => {
            next.thread = Level::moving(before.speed_mm_s, FAST_THREAD_MM_S);
        }
        _ => {}
    }
    loops.set_if_neq(next);

    before.step = Some(record.step);
    before.effort = pose.effort;
    before.at = pose.at;
}

/// A hard hit makes a full hole.
fn hit_sound(force: f32, tilt_rad: f32) -> Sound {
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

/// The angle error of a hole. A slit looks the same after half a turn.
fn tilt(record: &PieceRecord, hole: usize, angle_rad: f32) -> f32 {
    let error = angle_rad - record.spec.hole_target_angle(hole);
    ((error + FRAC_PI_2).rem_euclid(PI) - FRAC_PI_2).abs()
}

/// Tells the player when the thread is tight, and when it is too tight. A loose thread is silent.
fn pull_sound(tension: f32, before: &mut Before, play: &mut Play) {
    let now = if tension >= TOO_TIGHT {
        Sound::ThreadTooTight
    } else if tension >= TIGHT {
        Sound::ThreadTight
    } else {
        return;
    };
    // `ThreadTooTight` is after `ThreadTight` in the list, so it is greater.
    if before.pull < Some(now) {
        before.pull = Some(now);
        play.once(now);
    }
}
