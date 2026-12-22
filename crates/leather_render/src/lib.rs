//! Draws the leather, the bench and the tools.

mod arrange;
mod assembly;
mod bend;
mod fold;
mod form;
mod hardware;
mod letters;
mod look;
mod marks;
mod material;
mod piece_mesh;
mod pieces;
mod ready;
mod ring;
mod scene;
mod targets;
mod thread;
mod tools;
mod waste;
mod zip;

use bevy::prelude::*;

pub use arrange::{Drawings, PieceDrawing, arrange};
pub use bend::Bend;
pub use form::Form;
pub use hardware::{Fitted, What};
pub use look::LeatherLook;
pub use marks::Extra;
pub use material::{LeatherExt, LeatherMaterial, LeatherParams, ThreadMaterial};
pub use piece_mesh::{Shape, cut_band_mesh, piece_mesh};
pub use thread::stitch_mesh;

/// Draws `craft::ecs::Bench`. Without it, only the table is there.
/// Needs `leather_core::ecs::ContractPlugin`, `craft::ecs::CraftPlugin` and `DefaultPlugins`.
pub struct LeatherRenderPlugin;

impl Plugin for LeatherRenderPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            material::MaterialsPlugin,
            scene::ScenePlugin,
            pieces::PiecesPlugin,
            hardware::HardwarePlugin,
            tools::ToolsPlugin,
            ready::ReadyPlugin,
        ));
    }
}
