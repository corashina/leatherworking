//! The contract between the crates `app`, `bench`, `leather_render`, `game_audio` and `game_ui`.
//!
//! It uses the order of `leather_core::ecs::BenchSet`:
//! 1. `Input`: `bench` reads the mouse, writes `ToolPose` and `HeldTool`, and sends `CraftInput`.
//! 2. `Record`: `app` puts each `CraftInput` into `Bench` and sends `CraftOutput`.
//! 3. `Draw`: `leather_render` draws `Bench`, `ToolPose` and `HeldTool`.
//!
//! The active piece lies at the centre of the bench, with its grain side up.
//! Its space is the space of `leather_core::ecs::to_world`.
//! In the layout step, the sheet lies at the centre. The other pieces lie to the side.

use bevy::prelude::*;

use crate::{Change, Gesture, ItemWork, Refused};

/// An action of the player. `bench` and `app` send it, `app` puts it into `Bench`.
#[derive(Message, Clone, Debug)]
pub struct CraftInput(pub Gesture);

/// What an action did. `app` sends one for each `CraftInput`, in the same frame.
#[derive(Message, Clone, Debug)]
pub struct CraftOutput(pub Result<Change, Refused>);

/// The item on the bench. Only `app` changes it. It does not exist when the bench is empty,
/// so use `Option<Res<Bench>>` or `resource_exists::<Bench>`.
/// `is_changed()` is true only after the records really changed.
#[derive(Resource)]
pub struct Bench(pub ItemWork);

/// The id of the tool in the player's hand, for example `craft_knife`. `bench` writes it.
/// `ToolPose` gives its place.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct HeldTool(pub Option<String>);

/// Adds the messages and `HeldTool`.
pub struct CraftPlugin;

impl Plugin for CraftPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<HeldTool>()
            .add_message::<CraftInput>()
            .add_message::<CraftOutput>();
    }
}
