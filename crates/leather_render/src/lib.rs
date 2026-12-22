//! Draws the leather, the bench and the tools.

mod ready;
mod scene;

use bevy::prelude::*;

/// Needs `leather_core::ecs::ContractPlugin` and `DefaultPlugins`.
pub struct LeatherRenderPlugin;

impl Plugin for LeatherRenderPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((scene::ScenePlugin, ready::ReadyPlugin));
    }
}
