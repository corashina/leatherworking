//! The sounds of the leather sample. They come from `Work` and `BenchInput`.
//! Delete this file and `src/tests/stage0.rs` when `app` no longer uses those two.

use bevy::prelude::*;
use leather_core::ecs::{BenchInput, ToolPose, Work};
use leather_core::{BenchEvent, Point, Step};

use crate::Sound;
use crate::play::{Loop, OUT_MM, Play, Pull, Speed, chisel_sound, tilt};

const FAST_CUT_MM_S: f32 = 120.0;
const SNIP_DELAY_S: f32 = 0.6;

/// What the tool did until the last frame.
#[derive(Default)]
pub struct Before {
    step: Option<Step>,
    effort: f32,
    at: Point,
    speed: Speed,
    chisel_in: bool,
    pull: Pull,
}

pub fn sample_sounds(
    mut inputs: MessageReader<BenchInput>,
    work: Res<Work>,
    pose: Res<ToolPose>,
    time: Res<Time>,
    mut before: Local<Before>,
    mut now: ResMut<Loop>,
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
        before.pull.tension(pose.effort, &mut play);
    }
    for BenchInput(event) in inputs.read() {
        match *event {
            BenchEvent::CutTo(_) => {}
            BenchEvent::CutDone => play.once(Sound::KnifeOut),
            BenchEvent::Punch { at, angle_rad, force } => {
                // The record can ignore an event. Then there is no hole and no sound.
                if let Some(hole) = record.holes.iter().rposition(|hole| hole.at == at) {
                    let error = tilt(angle_rad, record.spec.hole_target_angle(hole));
                    play.once(chisel_sound(force, error));
                    before.chisel_in = true;
                }
            }
            BenchEvent::Stitch { tension } => {
                before.pull.tension(tension, &mut play);
                before.pull.end();
            }
        }
    }
    if !holds {
        before.pull.end();
    }

    if before.chisel_in && pose.lift_mm > OUT_MM {
        before.chisel_in = false;
        play.once(Sound::ChiselPull);
    }
    if record.step == Step::Done && before.step == Some(Step::Stitch) {
        play.after(Sound::ThreadSnip, SNIP_DELAY_S);
    }

    if holds && before.effort > 0.0 {
        before.speed.add(pose.at.distance(before.at), time.delta_secs());
    } else {
        before.speed = Speed::default();
    }
    now.set_if_neq(match record.step {
        Step::Cut => Loop::moving(Sound::KnifeCut, before.speed.0, FAST_CUT_MM_S),
        Step::Stitch => Loop::thread(before.speed.0, pose.effort),
        _ => Loop(None),
    });

    before.step = Some(record.step);
    before.effort = pose.effort;
    before.at = pose.at;
}
