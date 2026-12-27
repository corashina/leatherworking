//! Draws the leather, the bench and the tools.

mod arrange;
mod assembly;
mod bend;
mod boot;
mod change;
mod closed;
mod dress;
mod fold;
mod form;
mod garment;
mod glove;
mod hair;
mod hardware;
mod kept;
mod leathers;
mod letters;
mod look;
mod marks;
mod material;
mod notes;
mod piece_mesh;
mod pieces;
mod programs;
mod ready;
mod reflections;
mod ring;
mod scene;
mod shaped;
mod still;
mod targets;
mod thread;
mod tint;
mod tools;
mod warm;
mod zip;

use bevy::prelude::*;

pub use arrange::{Drawings, Finished, PieceDrawing, arrange, finished};
pub use bend::Bend;
pub use change::SlowChange;
pub use form::Form;
pub use hardware::{Fitted, What};
pub use look::{Hair, LeatherLook, Surface};
pub use marks::Extra;
pub use material::{LeatherExt, LeatherMaterial, LeatherParams, ThreadMaterial};
pub use notes::{Note, number_places};
pub use piece_mesh::{Shape, cut_band_mesh, piece_mesh};
pub use pieces::{flat_meshes, leather_material, thread_material};
pub use scene::{LampLight, LampPlace, Table, WindowLight};
pub use still::StillItem;
pub use thread::stitch_mesh;
pub use tint::{MetalTint, Tint};
pub use tools::models_for;

/// Draws `craft::ecs::Bench`. Without it, only the table is there.
/// Needs `leather_core::ecs::ContractPlugin`, `craft::ecs::CraftPlugin` and `DefaultPlugins`.
pub struct LeatherRenderPlugin;

impl Plugin for LeatherRenderPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((
            material::MaterialsPlugin,
            scene::ScenePlugin,
            pieces::PiecesPlugin,
            notes::NotesPlugin,
            hair::HairPlugin,
            hardware::HardwarePlugin,
            still::StillPlugin,
            tools::ToolsPlugin,
            ready::ReadyPlugin,
        ));
    }
}
