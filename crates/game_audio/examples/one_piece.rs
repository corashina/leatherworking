//! Plays the sounds of one piece, without a picture: cut, punch, stitch.
//! It has some errors: soft hits, a tilted hit, and a thread that is too tight.
//! It has sound only in a browser.

use bevy::prelude::*;
use game_audio::{GameAudioPlugin, Started};
use leather_core::ecs::{BenchInput, BenchSet, ContractPlugin, ToolPose, Work};
use leather_core::{BenchEvent, Point, Step, point_along};

const START_S: f32 = 1.0;
const CUT_S: f32 = 2.5;
const HIT_EVERY_S: f32 = 0.9;
const STITCH_EVERY_S: f32 = 1.3;
const PULL_S: f32 = 0.7;

/// Force and turn of the first hits. All others are good.
const HITS: [(f32, f32); 5] = [(0.3, 0.0), (0.6, 0.0), (1.0, 0.0), (1.0, 0.4), (0.3, 0.4)];
/// Tension of the first stitches. All others are good.
const TENSIONS: [f32; 3] = [1.0, 1.5, 0.6];

fn main() {
    App::new()
        .add_plugins((MinimalPlugins, ContractPlugin, GameAudioPlugin))
        .insert_resource(Started(true))
        .add_systems(Update, work_alone.in_set(BenchSet::Input))
        .add_systems(Update, record.in_set(BenchSet::Record))
        .run();
}

fn record(mut inputs: MessageReader<BenchInput>, mut work: ResMut<Work>) {
    for BenchInput(event) in inputs.read() {
        if let Err(error) = work.0.apply(*event) {
            warn!("{event:?}: {error}");
        }
    }
}

/// Does the work of the player. `since_s` is the time of the current action.
fn work_alone(
    time: Res<Time>,
    work: Res<Work>,
    mut since_s: Local<f32>,
    mut pose: ResMut<ToolPose>,
    mut out: MessageWriter<BenchInput>,
) {
    if time.elapsed_secs() < START_S {
        return;
    }
    *since_s += time.delta_secs();
    let record = &work.0;
    let mut next = ToolPose { visible: true, lift_mm: 1.5, effort: 0.0, ..pose.clone() };
    match record.step {
        Step::Cut => {
            // Slow, fast, slow.
            let part = (*since_s / CUT_S).min(1.0);
            let part = part * part * (3.0 - 2.0 * part);
            next.at = point_along(&record.spec.cut_line, part * 81.0);
            (next.lift_mm, next.effort) = (-2.0, 1.0);
            out.write(BenchInput(BenchEvent::CutTo(next.at)));
            if *since_s >= CUT_S {
                next.effort = 0.0;
                out.write(BenchInput(BenchEvent::CutDone));
                *since_s = -0.8;
            }
        }
        Step::Punch => {
            let (force, turn) = HITS.get(record.holes.len()).copied().unwrap_or((1.0, 0.0));
            let hold_s = force * 0.6;
            next.at = record.spec.hole_target(record.holes.len());
            if *since_s >= hold_s {
                let angle_rad = record.next_hole_angle() + turn;
                next.lift_mm = -2.0 * force;
                out.write(BenchInput(BenchEvent::Punch { at: next.at, angle_rad, force }));
                *since_s = hold_s - HIT_EVERY_S;
            } else if *since_s > 0.0 {
                (next.lift_mm, next.effort) = (0.0, 0.2 + force * *since_s / hold_s * 0.8);
            }
        }
        Step::Stitch => {
            let tension = TENSIONS.get(record.stitches.len()).copied().unwrap_or(1.0);
            let hole = record.holes[record.stitches.len() + 1].at;
            let part = (*since_s / PULL_S).clamp(0.0, 1.0);
            next.at = Point { x: hole.x, y: hole.y + 15.0 * tension * part };
            if *since_s >= PULL_S + 0.15 {
                out.write(BenchInput(BenchEvent::Stitch { tension }));
                *since_s = PULL_S - STITCH_EVERY_S;
            } else {
                next.effort = tension * part;
            }
        }
        Step::Done => {}
    }
    pose.set_if_neq(next);
}
