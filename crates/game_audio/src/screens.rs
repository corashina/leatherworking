//! The sounds of the screens and the shop: `Screens`, `UiAction`, `ShopOutput` and each button.

use bevy::prelude::*;
use bevy::ui_widgets::Activate;
use game_ui::goals::GoalShown;
use game_ui::guide::CustomerCame;
use game_ui::{Panel, Place, RevealCue, Screens, UiAction};
use shop::ecs::ShopOutput;
use shop::{ShopError, ShopEvent};

use crate::Sound;
use crate::play::Play;

/// The three stars are the notes of a chord: the first, a third and a fifth higher.
const STAR_TONES: [f32; 3] = [1.0, 1.26, 1.498];
/// The item goes on the shelf after the page turns.
const SHELF_S: f32 = 0.35;

pub fn button_sound(_: On<Activate>, mut play: Play) {
    play.once(Sound::UiPress);
}

/// What was open in the last frame.
#[derive(Default)]
pub struct Before(Option<(Place, Vec<Panel>)>);

pub fn screen_sounds(
    screens: Option<Res<Screens>>,
    mut actions: MessageReader<UiAction>,
    mut before: Local<Before>,
    mut play: Play,
) {
    for action in actions.read() {
        match action {
            UiAction::SavePhoto => play.once(Sound::Photo),
            UiAction::PutOnShelf => play.after(Sound::ShelfPlace, SHELF_S),
            _ => {}
        }
    }
    let Some(screens) = screens else { return };
    let now = (screens.place(), screens.panels());
    if let Some((place, panels)) = &before.0 {
        // A new full screen closes all panels, so it is one sound.
        if *place != now.0 {
            play.once(Sound::UiPage);
        } else if now.1.len() > panels.len() {
            play.once(Sound::UiOpen);
        } else if now.1.len() < panels.len() {
            play.once(Sound::UiClose);
        } else if panels == now.1 {
            return;
        }
    }
    before.0 = Some((now.0, now.1.to_vec()));
}

pub fn shop_sounds(mut outputs: MessageReader<ShopOutput>, mut play: Play) {
    for ShopOutput(result) in outputs.read() {
        match result {
            Ok(ShopEvent::ToolBought { .. }) => {
                play.once(Sound::CoinsOut);
                play.after(Sound::ToolDown, 0.6);
            }
            Ok(ShopEvent::SheetBought { .. }) => {
                play.once(Sound::CoinsOut);
                play.after(Sound::SheetUnroll, 0.6);
            }
            Ok(ShopEvent::NewFreeSheet { .. }) => play.once(Sound::SheetUnroll),
            Ok(ShopEvent::SheetDiscarded { .. } | ShopEvent::GaveUp { .. }) => {
                play.once(Sound::SheetAway);
            }
            // The coins of a customer come with `RevealCue::Paid`.
            Ok(ShopEvent::Sold { .. }) => play.once(Sound::CoinsIn),
            Err(ShopError::NotEnoughCoins { .. }) => play.once(Sound::CoinsNone),
            _ => {}
        }
    }
}

pub fn customer_sounds(mut came: MessageReader<CustomerCame>, mut play: Play) {
    if came.read().count() > 0 {
        play.once(Sound::DoorBell);
    }
}

/// The note of a goal waits for the end of the reveal, so its sound waits too.
pub fn goal_sounds(mut notes: MessageReader<GoalShown>, mut play: Play) {
    for note in notes.read() {
        play.tone(Sound::NewThing, 1.0, 0.0);
        if note.has_coins {
            play.after(Sound::CoinsIn, 0.25);
        }
    }
}

/// The result of a level. When the player skips it, the sounds that did not start do not come.
pub fn reveal_sounds(mut cues: MessageReader<RevealCue>, mut play: Play) {
    for cue in cues.read() {
        match cue {
            RevealCue::Star { number, last } => {
                play.tone(Sound::StarLand, STAR_TONES[(*number).min(2)], 0.0);
                if *last {
                    play.tone(Sound::NewThing, 1.0, 0.1);
                }
            }
            RevealCue::Paid => play.once(Sound::CoinsIn),
            RevealCue::NewBest => play.once(Sound::SnapSet),
            RevealCue::New => play.tone(Sound::NewThing, 1.0, 0.0),
            RevealCue::Opened => play.once(Sound::TierOpen),
            RevealCue::Parcel => play.once(Sound::ParcelShake),
            RevealCue::Find => play.tone(Sound::ParcelOpen, 1.0, 0.0),
            RevealCue::Wish { met: true, last: true } => play.tone(Sound::NewThing, 1.26, 0.1),
            RevealCue::Wish { met: true, last: false } => play.once(Sound::SnapSet),
            RevealCue::Wish { met: false, .. } => {}
            RevealCue::Start | RevealCue::End { .. } => {}
        }
    }
}
