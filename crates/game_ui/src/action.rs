//! What the player asks for on a screen.

use bevy::prelude::*;

use crate::settings::Settings;
use crate::view::Id;

/// `game_ui` sends it, `app` does it. The change of screen is already done.
#[derive(Message, Clone, Debug, PartialEq)]
pub enum UiAction {
    /// Start an item. The bench is open now.
    Start {
        item: Id,
        leather: Id,
    },
    /// Leave out an optional step, such as dye.
    SkipStep,
    /// Go back to the step before.
    StepBack,
    /// Put the finished item on the shelf. The shelf is open now.
    PutOnShelf,
    /// Sell the finished item. The shop is open now.
    Sell,
    SavePhoto,
    /// Make the same item again in the same leather. The bench is open now.
    MakeAgain,
    /// Show an item from the shelf.
    ShowItem(Id),
    /// Save these settings and use them.
    ChangeSettings(Settings),
    ExportSave,
    ImportSave,
}
