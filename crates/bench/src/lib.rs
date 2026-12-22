//! Turns mouse and keyboard input into bench events, and moves the camera.

mod camera;
mod cut;
mod mark;
mod punch;
mod stitch;
mod tool;

use bevy::prelude::*;
use bevy::window::WindowEvent;
use leather_core::Point;
use leather_core::ecs::{BenchSet, MM_TO_WORLD, from_world};

pub use stitch::stitch_tension;

/// The height of the leather's top, in mm. It is the same for all stage 0 pieces.
const LEATHER_TOP_MM: f32 = 2.0;

/// Needs `leather_core::ecs::ContractPlugin`.
pub struct BenchPlugin;

impl Plugin for BenchPlugin {
    fn build(&self, app: &mut App) {
        // These two are already there in the game, but not in a test with `MinimalPlugins`.
        app.add_message::<WindowEvent>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<tool::Hand>()
            .add_systems(Startup, mark::spawn_mark)
            .add_systems(
                Update,
                (camera::move_camera, tool::use_tool).chain().in_set(BenchSet::Input),
            )
            .add_systems(Update, mark::move_mark.in_set(BenchSet::Draw));
    }
}

/// The place where a ray meets the top of the leather. The place can be outside the piece.
pub fn pointer_on_leather(ray: Ray3d) -> Option<Point> {
    let distance = (LEATHER_TOP_MM * MM_TO_WORLD - ray.origin.y) / ray.direction.y;
    let point = from_world(ray.origin + *ray.direction * distance);
    (distance >= 0.0 && point.is_finite()).then_some(point)
}

/// The place on the leather at a screen position. The position can be outside the window.
fn screen_to_leather(camera: &Camera, transform: &Transform, position: Vec2) -> Option<Point> {
    camera
        .viewport_to_world(&GlobalTransform::from(*transform), position)
        .ok()
        .and_then(pointer_on_leather)
}

/// The part of a movement to do in this frame. The result does not depend on the frame rate.
fn ease(rate: f32, seconds: f32) -> f32 {
    1.0 - (-rate * seconds).exp()
}

#[cfg(test)]
mod tests;
