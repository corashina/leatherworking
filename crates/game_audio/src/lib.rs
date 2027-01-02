//! Sounds of the tools, the shop and the screens, and quiet guitar music.
//!
//! This crate only listens. It reads the messages and resources of `craft::ecs` and `ToolPose`
//! after `app` made the record. It also reads `ShopOutput`, `UiAction`, `RevealCue`, `Screens` and each button. To use it, add `GameAudioPlugin` after `ContractPlugin`. To change the volume, write to `Volumes`.
//! Another crate can play a tool sound with a `PlaySound` message.
//!
//! The browser plays the files itself, not `bevy_audio`. `bevy_audio` fills its sound buffer between
//! two frames, so a slow frame would make a gap in the sound. A desktop build has no sound.

mod files;
mod impacts;
mod music;
mod pick;
mod play;
mod screens;
mod tools;
#[cfg(target_arch = "wasm32")]
mod web;

use bevy::input::ButtonState;
use bevy::prelude::*;
use bevy::window::WindowEvent;
use craft::ecs::CraftPlugin;
use game_ui::goals::GoalShown;
use game_ui::guide::CustomerCame;
use game_ui::{RevealCue, UiAction};
use leather_core::ecs::{BenchSet, ImpactSet};
use shop::ecs::ShopOutput;

pub use files::Sound;
pub use music::{PIECES, Piece, PlayMusic};
pub use play::{Level, Loop};

/// Needs `leather_core::ecs::ContractPlugin`. It adds `craft::ecs::CraftPlugin` if `app` did not.
pub struct GameAudioPlugin;

impl Plugin for GameAudioPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<CraftPlugin>() {
            app.add_plugins(CraftPlugin);
        }
        // The game has these five, but a test with `MinimalPlugins` does not.
        app.add_message::<WindowEvent>()
            .add_message::<UiAction>()
            .add_message::<ShopOutput>()
            .add_message::<RevealCue>()
            .add_message::<GoalShown>()
            .add_message::<CustomerCame>()
            .add_message::<PlaySound>()
            .add_message::<PlayMusic>()
            .init_resource::<Volumes>()
            .init_resource::<Loop>()
            .init_resource::<Started>()
            .init_resource::<pick::Pick>()
            .init_resource::<music::Quiet>()
            .add_observer(screens::button_sound)
            .add_systems(
                Update,
                (
                    start,
                    tools::item_sounds,
                    tools::ruler_sounds,
                    impacts::impact_sounds,
                    screens::screen_sounds,
                    screens::shop_sounds,
                    screens::reveal_sounds,
                    screens::customer_sounds,
                    screens::goal_sounds,
                    music::next_piece,
                    music::be_quiet,
                )
                    .chain()
                    .in_set(AudioSystems)
                    .after(BenchSet::Record)
                    .after(ImpactSet),
            );
        #[cfg(target_arch = "wasm32")]
        app.add_plugins(web::WebAudioPlugin);
    }
}

/// The systems that choose the sounds. The browser part runs after them.
#[derive(SystemSet, Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub struct AudioSystems;

/// The two volume controls. Each value is from 0.0 to 1.0.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Volumes {
    pub sound: f32,
    pub music: f32,
}

impl Default for Volumes {
    fn default() -> Self {
        Self { sound: 0.8, music: 0.5 }
    }
}

impl Volumes {
    /// The loudness for the tool sounds. The square makes the control feel even to the ear.
    pub fn sound_gain(self) -> f32 {
        clean(self.sound).powi(2)
    }

    pub fn music_gain(self) -> f32 {
        clean(self.music).powi(2)
    }
}

/// 0.0 to 1.0. A value that is not a number is silent.
fn clean(volume: f32) -> f32 {
    if volume.is_finite() { volume.clamp(0.0, 1.0) } else { 0.0 }
}

/// Plays a short sound one time.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct PlaySound {
    pub sound: Sound,
    /// Which of `sound.files()` to play.
    pub file: usize,
    /// 1.0 is normal. This changes the pitch too.
    pub speed: f32,
    pub delay_s: f32,
    /// 1.0 is the level of the file.
    pub volume: f32,
}

/// True after the first click or key. A browser permits no sound before that.
#[derive(Resource, Default)]
pub struct Started(pub bool);

fn start(mut events: MessageReader<WindowEvent>, mut started: ResMut<Started>) {
    let pressed = events.read().any(|event| match event {
        WindowEvent::MouseButtonInput(input) => input.state == ButtonState::Pressed,
        WindowEvent::KeyboardInput(input) => input.state == ButtonState::Pressed,
        _ => false,
    });
    if pressed && !started.0 {
        started.0 = true;
    }
}

#[cfg(test)]
mod tests;
