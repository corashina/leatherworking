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
    /// Start a practice item. All items, leathers and tools are open. The bench is open now.
    StartPractice {
        item: Id,
        leather: Id,
    },
    /// Stop the unfinished item on the bench, then start this one. The player said yes.
    Replace {
        item: Id,
        leather: Id,
    },
    /// Go to the next step. The current step is complete.
    NextStep,
    /// Finish the row with the quality of the last holes or stitches.
    FinishRow,
    /// Leave out an optional step, such as dye.
    SkipStep,
    /// Go back to the step before.
    StepBack,
    /// Put the finished item on the shelf. The shelf is open now.
    PutOnShelf,
    /// Sell the finished item. The shop is open now.
    Sell,
    /// Sell an item from the shelf.
    SellItem(Id),
    /// Buy a tool or a sheet. This is the `id` of an `Offer`.
    Buy(Id),
    /// Put a new free sheet in place of the scrap.
    NewScrap,
    SavePhoto,
    /// Make the same item again in the same leather. The bench is open now.
    MakeAgain,
    /// Show an item from the shelf.
    ShowItem(Id),
    /// Save these settings and use them.
    ChangeSettings(Settings),
    ExportSave,
    /// The player said yes: the file replaces the current game.
    ImportSave,
    /// The player said yes: the current game is lost.
    NewGame,
    /// Start an exercise on a scrap of leather. The bench is open now.
    StartExercise(Id),
    /// Make this order. The first screen is open now, or the bench when `OrderView::starts` is true.
    MakeOrder(Id),
    /// The player does not make the selected order now. It stays in the list.
    PutBackOrder,
    /// Close this order. A new one comes.
    RefuseOrder(Id),
    /// Give an item to the customer. The orders are open now.
    GiveOrder {
        order: Id,
        made: Id,
    },
    /// Use this colour in the current step. This is the `id` of a `Swatch`.
    SelectColor(Id),
    /// Take this tool in the hand. This is the `id` of a `ToolSlot`.
    TakeTool(Id),
    /// Show exactly what to do now: the tool, and its movement on the leather. A second one stops it.
    ShowMe,
    /// Put this design on the leather. This is the `id` of a `DesignView`.
    SelectDesign(Id),
    ChangeDesign(DesignChange),
    /// Buy all that the selected item needs. These are the `offers` of `ToBuy`.
    BuyAll(Vec<Id>),
    /// Go to free mode, or back to the normal game. Only the first screen sends it.
    SetFreeMode(bool),
    /// Stop the work on the bench and make the same item from the beginning. The player said yes.
    StartOver,
    /// Lay the ruler on the straight lines, or put it away.
    UseRuler,
    /// Give all tools this look. This is the `id` of a `FinishView`. `None`: their own look.
    UseFinish(Option<Id>),
    /// Start a new round of rush mode. The bench is open now.
    StartRush,
    /// The same for the challenge of today.
    StartDaily,
    /// The game does the rest of this step, at the quality of the player. See
    /// `GuideView::can_finish`.
    QuickFinish,
    /// Buys these offers for the item, then starts it in this leather.
    BuyAndStart {
        item: Id,
        leather: Id,
        offers: Vec<Id>,
    },
}

/// A change of the design on the leather. The player moves it with the mouse.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DesignChange {
    Smaller,
    Larger,
    TurnLeft,
    TurnRight,
}
