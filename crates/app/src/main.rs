//! Joins the crates and starts the game.

mod flow;
mod probe;
mod save;
mod test_hook;
#[cfg(test)]
mod tests;
mod views;

use bevy::asset::AssetMetaCheck;
use bevy::prelude::*;
use bevy::winit::WinitSettings;
use leather_core::ecs::{BenchCamera, ContractPlugin};
use shop::ecs::ShopPlugin;

fn main() {
    let window = Window {
        title: "Leatherworking".into(),
        canvas: Some("#game".into()),
        fit_canvas_to_parent: true,
        // The page stops only the context menu and scrolling. Keys such as F5 continue to work.
        prevent_default_event_handling: false,
        ..default()
    };
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin { primary_window: Some(window), ..default() })
                // All files are in the program, so there are no meta files to load.
                .set(AssetPlugin { meta_check: AssetMetaCheck::Never, ..default() }),
        )
        // Draw at full speed also without focus. Then `data-fps` stays correct.
        .insert_resource(WinitSettings::continuous())
        .add_plugins(GamePlugin)
        .run();
}

/// The full game. It needs `DefaultPlugins`.
struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((ContractPlugin, craft::ecs::CraftPlugin))
            .add_plugins((
                bench::BenchPlugin,
                leather_render::LeatherRenderPlugin,
                game_audio::GameAudioPlugin,
                game_ui::GameUiPlugin,
                // This needs `GameUiPlugin`.
                character::CharacterScreenPlugin,
                shop_plugin(),
            ))
            .add_plugins((
                flow::FlowPlugin,
                save::SavePlugin,
                views::ViewsPlugin,
                probe::ProbePlugin,
                test_hook::TestHookPlugin,
            ))
            .add_systems(Startup, spawn_camera);
    }
}

/// Stage 1 uses only the save of the shop. The seed is for the flaws in stage 2.
fn shop_plugin() -> ShopPlugin {
    let facts = shop::Facts::from_data(leather_data::catalog());
    let catalog = shop::Catalog::new(shop::Prices::built_in(), facts);
    ShopPlugin { catalog: catalog.expect("the shop tests check the data"), seed: 1 }
}

/// The full piece is in view. `bench` moves the camera after this.
fn spawn_camera(mut commands: Commands) {
    commands.spawn((
        Camera3d::default(),
        BenchCamera,
        Transform::from_xyz(0.0, 9.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}
