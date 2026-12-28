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

use crate::{Change, Gain, Gesture, ItemWork, Refused, Run};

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

/// The tool that the player selected. `app` writes it.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct Picked {
    /// `false`: the game gives the correct tool in each step.
    pub on: bool,
    pub tool: Option<String>,
}

impl Picked {
    /// The tool in the hand, when a step needs `correct`. A step without a tool needs a free hand.
    pub fn in_hand<'a>(&'a self, correct: Option<&'a str>) -> Option<&'a str> {
        if self.on { correct.and(self.tool.as_deref()) } else { correct }
    }
}

/// The player pressed on the leather without the correct tool. `bench` sends it.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct WrongTool;

/// The game does the rest of a step quickly, at the quality of the player. `app` writes it. The
/// gestures go through `CraftInput` as always, many in each frame.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QuickFinish {
    pub on: bool,
    /// The game started it, for example for the second coat. It counts for the combo like the work
    /// of the player, or the player would lose points without a choice.
    pub keeps_combo: bool,
}

/// Rush mode: a press is a full hit immediately, and a thread that is long enough is a stitch. The
/// keys for the next step and for a full row do nothing. `app` writes it, `bench` reads it.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Quick(pub bool);

/// A colour over the leather of the piece on the bench, so the player knows a special piece of rush
/// mode immediately. Only the picture changes. `app` writes it, `leather_render` reads it.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Coat {
    #[default]
    None,
    /// Gold foil.
    Gold,
    Blue,
    Red,
}

/// The combo and the points of the work on the bench. `app` writes it in `BenchSet::Record`.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct LiveScore {
    pub run: Run,
    /// `true`: the next item on the bench continues the combo and the points, for example in rush
    /// mode. Then the score box of the levels stays away.
    pub chain: bool,
}

impl LiveScore {
    /// 1 without a combo.
    pub fn multiplier(&self) -> u32 {
        self.run.multiplier()
    }

    /// No points and no combo, for example at the start of a round.
    pub fn reset(&mut self) {
        self.run.reset();
    }
}

/// Points for exact work. `app` sends it in the same frame as `CraftOutput`.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct Gained(pub Gain);

/// Adds the messages, `HeldTool`, `Picked`, `Quick`, `Coat`, `LiveScore` and `QuickFinish`.
pub struct CraftPlugin;

impl Plugin for CraftPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<HeldTool>()
            .init_resource::<Picked>()
            .init_resource::<QuickFinish>()
            .init_resource::<Quick>()
            .init_resource::<Coat>()
            .init_resource::<LiveScore>()
            .add_message::<Gained>()
            .add_message::<CraftInput>()
            .add_message::<CraftOutput>()
            .add_message::<WrongTool>();
    }
}
