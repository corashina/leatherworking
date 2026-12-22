//! The workshop around the bench, the photo mode, and the shelf with the finished items.
//!
//! How to use it:
//! 1. Add `WorkshopPlugin` after `game_ui::GameUiPlugin` and `leather_render::LeatherRenderPlugin`.
//! 2. `Screens::go(Place::Photo)` opens the photo mode. `craft::ecs::Bench` must stay while it is
//!    open. It can start at the result, and it goes back to the result.
//! 3. For the shelf, fill `ShelfModels` with the items of `WantedItems`, and give the bench camera
//!    the layer `SHELF_LAYER` while `Place::Shelf` is open.
//!
//! At the bench, this crate changes no light and no camera. The room is a picture that is already
//! out of focus, so it costs almost no time. `tools/room` makes this picture.

mod lamp;
mod orbit;
mod photo;
mod photo_screen;
mod room;
mod shelf;
mod shelf_screen;
mod walls;

use bevy::prelude::*;
use game_ui::GameUiSet;
use game_ui::view::Stages;
use leather_core::ecs::BenchSet;

pub use photo::PhotoLook;
pub use room::RoomLight;
pub use shelf::{SHELF_LAYER, ShelfModels, WantedItems};

pub struct WorkshopPlugin;

impl Plugin for WorkshopPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<RoomLight>()
            .init_resource::<PhotoLook>()
            .init_resource::<orbit::Orbit>()
            .init_resource::<ShelfModels>()
            .init_resource::<WantedItems>()
            .init_resource::<shelf::Page>()
            .init_resource::<shelf::Under>()
            .add_message::<photo::SaveNow>()
            .add_systems(Startup, (room::spawn, lamp::spawn))
            .add_systems(
                Update,
                (
                    (orbit::turn, photo::focus, photo::set_light, lamp::hide, room::set_light)
                        .chain()
                        .after(BenchSet::Input),
                    (photo_screen::build, photo_screen::show_values, photo::save)
                        .chain()
                        .after(GameUiSet),
                    (
                        shelf::open_and_close,
                        shelf::want,
                        shelf::put,
                        shelf::place_camera,
                        shelf::lift,
                        shelf_screen::build,
                        shelf_screen::place,
                    )
                        .chain()
                        .after(GameUiSet)
                        .after(BenchSet::Input),
                ),
            );
        app.world_mut().get_resource_or_init::<Stages>().shelf_scene = true;
    }
}
