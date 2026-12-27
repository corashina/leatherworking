//! The tool in the hand goes up while the player holds the button, goes down hard at a hit, stops
//! for a moment and jumps back.

use bevy::prelude::*;
use craft::ecs::{Bench, HeldTool};
use game_ui::Settings;
use leather_core::ecs::{ToolKick, ToolPose};

/// The height and the angle of a tool before the hardest hit.
const HIGH_MM: f32 = 9.0;
const LEAN_RAD: f32 = 0.16;
/// The spring that brings the tool back. It goes a little too far one time.
const STIFF: f32 = 900.0;
const DAMP: f32 = 26.0;
/// The speed of the jump after a hit, in mm/s, and of the change in length.
const JUMP_MM_S: f32 = 130.0;
const SHORT: f32 = 0.1;

#[derive(Resource, Default)]
pub struct Kick {
    /// A value and its speed.
    lift: Vec2,
    length: Vec2,
    stop_s: f32,
    stop: Option<ToolPose>,
    /// The step has places to hit. It changes only with the item.
    hits: bool,
    /// The height before a hit.
    ready: f32,
}

impl Kick {
    pub fn is_stopped(&self) -> bool {
        self.stop_s > 0.0
    }

    /// The tool and the bits stop. A longer stop that is already there stays.
    pub fn stop(&mut self, seconds: f32, pose: &ToolPose) {
        if seconds > self.stop_s {
            self.stop_s = seconds;
            self.stop.get_or_insert_with(|| pose.clone());
        }
    }

    /// The tool hit the leather.
    pub fn hit(&mut self, force: f32) {
        self.ready = 0.0;
        self.lift = Vec2::new(0.0, JUMP_MM_S * force);
        self.length = Vec2::new(-SHORT * force, 0.0);
    }

    fn step(&mut self, seconds: f32) {
        // Small steps, because a slow frame makes a strong spring go wild.
        let count = (seconds / 0.004).ceil().clamp(1.0, 25.0);
        let part = (seconds / count).min(0.004);
        for _ in 0..count as usize {
            for value in [&mut self.lift, &mut self.length] {
                value.y += (-STIFF * value.x - DAMP * value.y) * part;
                value.x += value.y * part;
            }
        }
        for value in [&mut self.lift, &mut self.length] {
            if value.abs().max_element() < 0.001 {
                *value = Vec2::ZERO;
            }
        }
    }
}

/// True for a tool that a mallet drives in, or that the hand swings.
pub fn is_struck(tool: &str) -> bool {
    tool.contains("chisel")
        || tool.contains("stamp")
        || tool.ends_with("_setter")
        || matches!(
            tool,
            "pricking_iron"
                | "round_hole_punch"
                | "strap_end_punch"
                | "oblong_punch"
                | "mallet"
                | "v_gouge"
                | "veiner"
        )
}

pub fn move_tool(
    mut kick: ResMut<Kick>,
    mut out: ResMut<ToolKick>,
    pose: Res<ToolPose>,
    held: Res<HeldTool>,
    bench: Option<Res<Bench>>,
    settings: Option<Res<Settings>>,
    time: Res<Time>,
) {
    let seconds = time.delta_secs();
    if let Some(bench) = bench.as_ref().filter(|bench| bench.is_changed()) {
        kick.hits = bench.0.next_hit().is_some();
    }
    kick.stop_s -= seconds;
    if !kick.is_stopped() {
        kick.stop_s = 0.0;
    }
    if !kick.is_stopped() || !pose.visible {
        kick.stop = None;
    }
    if !kick.is_stopped() {
        kick.step(seconds);
    }
    let swings = bench.is_some() && kick.hits && held.0.as_deref().is_some_and(is_struck);
    let ready = if swings && !kick.is_stopped() { pose.effort } else { 0.0 };
    // It goes up softly. `hit` brings it down in one frame.
    let part = 1.0 - (-22.0 * seconds).exp();
    kick.ready += (ready - kick.ready) * part;
    if kick.ready < 0.001 {
        kick.ready = 0.0;
    }
    let still = settings.is_some_and(|s| s.less_motion);
    // At the full force, the hand shakes a little: the player knows that more time has no use.
    let full = if ready >= 1.0 && !still { 0.35 * (time.elapsed_secs() * 60.0).sin() } else { 0.0 };
    let new = ToolKick {
        lift_mm: (kick.ready * HIGH_MM + full + kick.lift.x).max(if swings { 0.0 } else { -1.0 }),
        lean_rad: kick.ready * LEAN_RAD,
        length: if still { 1.0 } else { 1.0 + kick.length.x },
        stop: kick.stop.clone(),
    };
    out.set_if_neq(new);
}
