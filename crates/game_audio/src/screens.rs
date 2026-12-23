//! The sounds of the screens and the shop: `Screens`, `UiAction`, `ShopOutput` and each button.

use bevy::prelude::*;
use bevy::ui_widgets::Activate;
use game_ui::{Panel, Place, Screens, UiAction};
use shop::ecs::ShopOutput;
use shop::{ShopError, ShopEvent};

use crate::Sound;
use crate::play::Play;

/// The guitar for a new tier comes after the guitar for the item.
const TIER_OPEN_S: f32 = 3.6;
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
            Ok(ShopEvent::Sold { .. } | ShopEvent::Delivered { .. }) => play.once(Sound::CoinsIn),
            Ok(ShopEvent::Finished { opened_tier: Some(_), .. }) => {
                play.after(Sound::TierOpen, TIER_OPEN_S);
            }
            Err(ShopError::NotEnoughCoins { .. }) => play.once(Sound::CoinsNone),
            _ => {}
        }
    }
}
