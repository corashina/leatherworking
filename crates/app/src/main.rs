//! Joins the crates and starts the game.

mod aim;
mod cover;
mod cutouts;
mod daily;
mod designs;
mod exercises;
mod finds;
mod flow;
mod goals;
mod guide;
mod levels;
mod measure;
mod missions;
mod model;
mod orders;
mod own_sheet;
mod photos;
mod pictures;
mod plan;
mod probe;
mod quick;
mod rush;
mod save;
mod score;
mod screen;
mod shop_views;
mod show_me;
mod test_hook;
#[cfg(test)]
mod tests;
mod things;
mod tool_help;
mod trade;
mod views;
mod wear;

use bevy::asset::AssetMetaCheck;
use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;
use bevy::winit::WinitSettings;
use game_ui::view::Stages;
use game_ui::{Place, Screens};
use leather_core::ecs::{BenchCamera, BenchSet, ContractPlugin, SceneReady};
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
        .add_systems(Startup, open_stages)
        .run();
}

/// The parts of the game for the player. Most tests play the steps without the tool choice.
fn open_stages(mut stages: ResMut<Stages>) {
    (stages.levels, stages.things) = (true, true);
    // The page draws the loading screen. A desktop build has no page.
    stages.covers = probe::read_body_attribute("data-ready").is_some();
    // The browser tests make all items without coins. `?shop=1` opens the shop for them.
    let is_set = |name| probe::read_body_attribute(name).is_some();
    stages.shop = !is_set("data-test") || is_set("data-shop");
    stages.orders = stages.shop;
    // The browser tests go to each step themselves. `?quick=1` plays like the game of the player.
    stages.quick = !is_set("data-test") || is_set("data-quick");
}

/// The full game. It needs `DefaultPlugins`.
struct GamePlugin;

impl Plugin for GamePlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins((ContractPlugin, craft::ecs::CraftPlugin))
            .add_plugins((
                bench::BenchPlugin,
                leather_render::LeatherRenderPlugin,
                effects::EffectsPlugin,
                game_audio::GameAudioPlugin,
                game_ui::GameUiPlugin,
                // This needs `GameUiPlugin`.
                character::CharacterScreenPlugin,
                // This needs `GameUiPlugin` too.
                workshop::WorkshopPlugin,
                shop_plugin(),
            ))
            .add_plugins((
                exercises::ExercisesPlugin,
                (cover::CoverPlugin, flow::FlowPlugin),
                save::SavePlugin,
                views::ViewsPlugin,
                wear::WearPlugin,
                trade::TradePlugin,
                shop_views::ShopViewsPlugin,
                photos::PhotosPlugin,
                (guide::GuidePlugin, score::ScorePlugin),
                (show_me::ShowMePlugin, quick::QuickPlugin),
                (
                    levels::LevelsPlugin,
                    finds::FindsPlugin,
                    plan::PlanPlugin,
                    measure::MeasurePlugin,
                    (
                        rush::RushPlugin,
                        daily::DailyPlugin,
                        goals::GoalsPlugin,
                        missions::MissionsPlugin,
                        orders::OrdersPlugin,
                    ),
                ),
                model::ModelPlugin,
                probe::ProbePlugin,
                test_hook::TestHookPlugin,
            ))
            .add_systems(Startup, spawn_camera)
            .add_systems(Update, hide_scene.in_set(BenchSet::Draw));
    }
}

/// The game uses its save. The other parts of the shop wait for `Stages::shop`.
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
        RenderLayers::default(),
        Transform::from_xyz(0.0, 9.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

/// The room shows behind the full screens, if it is not simple. The character has its own scene.
/// The first picture must have all shader programs, so this waits for `SceneReady`.
fn hide_scene(
    screens: Res<Screens>,
    stages: Res<Stages>,
    ready: Res<SceneReady>,
    test: Res<test_hook::NoScene>,
    mut camera: Single<&mut RenderLayers, With<BenchCamera>>,
) {
    let layers = match screens.place() {
        _ if !ready.0 => RenderLayers::default(),
        _ if test.0 => RenderLayers::none(),
        Place::Shelf => RenderLayers::layer(workshop::SHELF_LAYER),
        Place::Character => RenderLayers::none(),
        Place::Choose
        | Place::Shop
        | Place::Exercises
        | Place::Items
        | Place::Plan
        | Place::Rush
            if !stages.room_scene =>
        {
            RenderLayers::none()
        }
        _ => RenderLayers::default(),
    };
    camera.set_if_neq(layers);
}
