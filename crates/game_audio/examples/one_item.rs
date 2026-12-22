//! Plays the sounds of one item, without a picture. The test player of `craft` does the work.
//! It has sound only in a browser. The end of the address selects the item, for example
//! `#card_holder,carpincho`. Without it, this is a key fob from veg-tan leather.

use std::collections::VecDeque;

use bevy::prelude::*;
use craft::ecs::{Bench, CraftInput, CraftOutput, CraftPlugin, HeldTool};
use craft::robot::{Player, gestures};
use craft::{Gesture, ItemWork};
use game_audio::{GameAudioPlugin, Started};
use leather_core::Point;
use leather_core::ecs::{BenchSet, ContractPlugin, ToolPose};

const START_S: f32 = 1.0;
const HAND_MM_S: f32 = 110.0;
const NEW_STEP_S: f32 = 1.4;
const LIFT_S: f32 = 0.4;
const PLACE_S: f32 = 0.6;
/// The time to hold the chisel, and the time to pull the thread.
const HOLD_S: f32 = 0.5;
const REST_S: f32 = 0.35;

#[derive(Resource)]
struct Hand {
    next: VecDeque<Gesture>,
    /// The hand waits for this time. Less than 0: it is late.
    wait_s: f32,
    /// The time that the hand holds the tool before a hit or a stitch.
    held_s: f32,
    last: Option<Point>,
}

fn main() {
    let (item, leather) = selected();
    let work = ItemWork::start(&item, &leather, "AB").expect("the item and the leather exist");
    App::new()
        .add_plugins((MinimalPlugins, ContractPlugin, CraftPlugin, GameAudioPlugin))
        .insert_resource(Started(true))
        .insert_resource(Bench(work))
        .insert_resource(Hand { next: VecDeque::new(), wait_s: START_S, held_s: 0.0, last: None })
        .add_systems(Update, work_alone.in_set(BenchSet::Input))
        .add_systems(Update, record.in_set(BenchSet::Record))
        .run();
}

fn selected() -> (String, String) {
    #[cfg(target_arch = "wasm32")]
    let text = web_sys::window().and_then(|w| w.location().hash().ok()).unwrap_or_default();
    #[cfg(not(target_arch = "wasm32"))]
    let text = std::env::args().nth(1).unwrap_or_default();
    match text.trim_start_matches('#').split_once(',') {
        Some((item, leather)) => (item.into(), leather.into()),
        None => ("key_fob".into(), "veg_tan".into()),
    }
}

fn record(
    mut inputs: MessageReader<CraftInput>,
    mut outputs: MessageWriter<CraftOutput>,
    mut bench: ResMut<Bench>,
) {
    for CraftInput(gesture) in inputs.read() {
        outputs.write(CraftOutput(bench.0.apply(gesture.clone())));
    }
}

fn work_alone(
    time: Res<Time>,
    bench: Res<Bench>,
    mut hand: ResMut<Hand>,
    mut held: ResMut<HeldTool>,
    mut pose: ResMut<ToolPose>,
    mut out: MessageWriter<CraftInput>,
) {
    let work = &bench.0;
    let Some(step) = work.step() else { return };
    hand.wait_s -= time.delta_secs();
    if hand.wait_s > 0.0 {
        pose.lift_mm = 2.0;
        return;
    }
    if hand.next.is_empty() {
        let ready = work.progress() >= 1.0;
        hand.next = if ready {
            [Gesture::NextStep].into()
        } else {
            gestures(work, &Player::PERFECT).into()
        };
    }
    if held.0.as_ref() != step.tools.first() {
        held.0 = step.tools.first().cloned();
    }
    while hand.wait_s <= 0.0
        && let Some(gesture) = hand.next.front().cloned()
    {
        // The hand holds the tool before these two.
        if let Gesture::Hit { .. } | Gesture::Pull { .. } = gesture {
            hand.held_s += time.delta_secs();
            let part = (hand.held_s / HOLD_S).min(1.0);
            pose.effort = part;
            if let Gesture::Pull { .. } = gesture {
                pose.at = Point { x: 0.0, y: 15.0 * part };
            }
            if part < 1.0 {
                return;
            }
            (hand.held_s, pose.effort, pose.lift_mm) = (0.0, 0.0, -2.0);
        }
        hand.wait_s = match &gesture {
            Gesture::Follow { at } | Gesture::Cover { at, .. } | Gesture::Press { at, .. } => {
                let last = hand.last.replace(*at).unwrap_or(*at);
                hand.wait_s + last.distance(*at) / HAND_MM_S
            }
            Gesture::Hit { .. } | Gesture::Pull { .. } => REST_S,
            Gesture::Place { .. } => PLACE_S,
            Gesture::NextStep => NEW_STEP_S,
            _ => {
                hand.last = None;
                LIFT_S
            }
        };
        hand.next.pop_front();
        out.write(CraftInput(gesture));
    }
}
