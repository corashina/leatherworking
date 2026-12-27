//! A short shake of the picture. It changes only what the camera draws: the `Transform` stays, and
//! `bench` reads the mouse with it. So a shake never moves a cut.

use bevy::prelude::*;
use craft::ecs::Bench;
use game_ui::Settings;
use leather_core::ecs::{BenchCamera, Tier, ToolPose};

/// The strength lost in one second.
const DECAY: f32 = 2.4;
/// The largest movement, as a part of half the picture's height, and the largest turn.
const MOVE: Vec2 = Vec2::new(0.022, 0.034);
const TURN_RAD: f32 = 0.011;
/// The camera goes nearer by this part of the distance, and back.
const NEARER: f32 = 0.03;
/// The shake goes away this fast when the player starts to use a tool.
const CALM_RATE: f32 = 30.0;

#[derive(Resource, Default)]
pub struct Shake {
    /// 0 to 1. The movement is its square, so that small impacts stay small.
    strength: f32,
    seconds: f32,
    /// 1: the tool does not work. 0: it works, so the picture is still.
    free: f32,
    is_shaken: bool,
}

impl Shake {
    /// The strongest impact wins. Many impacts together do not add up.
    pub fn add(&mut self, tier: Tier) {
        let new = match tier {
            Tier::Small => 0.12,
            Tier::Medium => 0.52,
            Tier::Large => 0.95,
        };
        if new > self.strength {
            // A new shake starts with a movement down, the way of the hit.
            (self.strength, self.seconds) = (new, 0.0);
        }
    }

    fn step(&mut self, works: bool, seconds: f32) {
        self.strength = (self.strength - DECAY * seconds).max(0.0);
        self.seconds += seconds;
        let goal = if works { 0.0 } else { 1.0 };
        self.free += (goal - self.free) * (1.0 - (-CALM_RATE * seconds).exp());
    }

    /// The movement in the space of the camera. `focus_cm` is the distance of the leather, and
    /// `half_cm` half the height of the picture there. `None`: the picture is still.
    fn movement(&self, permitted: f32, focus_cm: f32, half_cm: f32) -> Option<Transform> {
        const LEAST: f32 = 0.002;
        let now = self.strength * self.strength * self.free * permitted;
        if now < LEAST {
            return None;
        }
        // Three waves that do not fit together do not look like a machine.
        let t = self.seconds;
        let wave = Vec2::new((t * 71.0).sin(), (t * 63.0).cos()) * MOVE * half_cm * now;
        let turn = (t * 47.0).sin() * TURN_RAD * now;
        Some(
            Transform::from_translation(wave.extend(-NEARER * focus_cm * now))
                .with_rotation(Quat::from_rotation_z(turn)),
        )
    }
}

pub fn shake_camera(
    mut shake: ResMut<Shake>,
    pose: Res<ToolPose>,
    bench: Option<Res<Bench>>,
    settings: Option<Res<Settings>>,
    time: Res<Time>,
    camera: Option<Single<(&Transform, &Projection, &mut GlobalTransform), With<BenchCamera>>>,
) {
    // The player often still holds the button after the last cut. Then no cut is left to disturb.
    let works = pose.effort > 0.0
        && (shake.strength == 0.0 || bench.is_none_or(|bench| bench.0.progress() < 1.0));
    shake.step(works, time.delta_secs());
    let Some(camera) = camera else { return };
    let (place, projection, mut shown) = camera.into_inner();
    let permitted = settings.map_or(1.0, |s| s.shake());
    let down = -place.translation.y / place.forward().y;
    let focus_cm = if down > 0.0 { down.min(60.0) } else { 30.0 };
    let fov = if let Projection::Perspective(lens) = projection { lens.fov } else { 0.8 };
    let half_cm = focus_cm * (fov / 2.0).tan();
    if let Some(movement) = shake.movement(permitted, focus_cm, half_cm) {
        *shown = GlobalTransform::from(*place * movement);
        shake.is_shaken = true;
    } else if shake.is_shaken {
        // The usual system writes this only when the camera moves.
        *shown = GlobalTransform::from(*place);
        shake.is_shaken = false;
    }
}

#[cfg(test)]
impl Shake {
    pub fn is_over(&self) -> bool {
        self.strength == 0.0 && !self.is_shaken
    }
}
