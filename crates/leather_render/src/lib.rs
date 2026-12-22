//! Draws the leather, the bench and the tools.

mod material;
mod piece_mesh;
mod ready;
mod scene;
mod thread;
mod tools;

use bevy::prelude::*;

pub use material::{LeatherExt, LeatherMaterial, LeatherParams, ThreadMaterial, WoodMaterial};
pub use piece_mesh::{cut_band_mesh, piece_mesh};
pub use thread::stitch_mesh;

/// Needs `leather_core::ecs::ContractPlugin` and `DefaultPlugins`.
pub struct LeatherRenderPlugin;

impl Plugin for LeatherRenderPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            material::MaterialsPlugin,
            scene::ScenePlugin,
            tools::ToolsPlugin,
            ready::ReadyPlugin,
        ));
    }
}
