//! The contract between the crates `app`, `bench`, `leather_render` and `game_ui`.

use bevy::prelude::*;

use crate::{Gesture, ItemWork};

/// An action of the player. `bench` and `game_ui` send it, `app` puts it into `Bench`.
#[derive(Message, Clone, Debug)]
pub struct CraftInput(pub Gesture);

/// The item on the bench. Only `app` changes it.
#[derive(Resource)]
pub struct Bench(pub ItemWork);
