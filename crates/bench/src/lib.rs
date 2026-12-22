//! Turns mouse and keyboard input into bench events, and moves the camera.

use bevy::prelude::*;

/// Needs `leather_core::ecs::ContractPlugin`.
pub struct BenchPlugin;

impl Plugin for BenchPlugin {
    fn build(&self, _app: &mut App) {}
}
