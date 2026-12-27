//! The workshop around the bench, the photo mode, and the shelf with the finished items.
//!
//! How to use it:
//! 1. Add `WorkshopPlugin` after `game_ui::GameUiPlugin` and `leather_render::LeatherRenderPlugin`.
//! 2. `Screens::go(Place::Photo)` opens the photo mode. `craft::ecs::Bench` must stay while it is
//!    open. It can start at the result, and it goes back to the result.
//! 3. For the shelf, fill `ShelfModels` with the items of `WantedItems`, and give the bench camera
//!    the layer `SHELF_LAYER` while `Place::Shelf` is open.
//! 4. `RoomTour` shows the full room behind the screens that have no 3D things, for example the
//!    choice of the item. The camera moves slowly. `RoomTour(false)` stops it.
//! 5. On the leather screen, fill `StandModel` with the finished item. The player can turn it.
//! 6. `leather_core::ecs::RoomThings` holds the ids of the things that the player has in the room.
//!
//! At the bench, this crate changes no light and does not move the camera. `picture` gives it its glow. The light of the room is in files, so
//! the room costs little time. `tools/room3d` makes these files.

mod air;
mod lamp;
mod notes;
mod orbit;
mod photo;
mod photo_screen;
mod picture;
mod room;
mod shelf;
mod shelf_screen;
mod small_photo;
mod split;
mod stand;
mod things;

use bevy::prelude::*;
use game_ui::{GameUiSet, Settings};
use game_ui::view::Stages;
use leather_core::ecs::BenchSet;
use tool_models::shape::Shape;

pub use orbit::RoomTour;
pub use photo::PhotoLook;
pub use room::RoomLight;
pub use shelf::{SHELF_LAYER, ShelfModels, WantedItems};
pub use small_photo::{ItemPhoto, NewSmallPhoto, SMALL_PHOTO};
pub use stand::StandModel;
pub use things::thing_ids;

/// The mesh of a shape for a usual material. The tool material reads its marks from the colours of
/// the points, but here they would change the colour.
fn plain_mesh(shape: &Shape) -> Mesh {
    let mut mesh = shape.finish().to_mesh();
    mesh.remove_attribute(Mesh::ATTRIBUTE_COLOR);
    mesh
}

pub struct WorkshopPlugin;

impl Plugin for WorkshopPlugin {
    fn build(&self, app: &mut App) {
        room::add_room(app);
        air::add_air(app);
        app.init_resource::<RoomLight>()
            .init_resource::<PhotoLook>()
            .init_resource::<orbit::Orbit>()
            .init_resource::<RoomTour>()
            .init_resource::<lamp::Away>()
            .init_resource::<ShelfModels>()
            .init_resource::<WantedItems>()
            .init_resource::<shelf::Page>()
            .init_resource::<shelf::Under>()
            .init_resource::<StandModel>()
            .init_resource::<stand::OnStand>()
            .init_resource::<ItemPhoto>()
            .add_message::<photo::SaveNow>()
            .add_message::<NewSmallPhoto>()
            .add_systems(Startup, ((room::spawn, air::spawn).chain(), lamp::spawn))
            // The first loading screen makes the shader programs of the glow too.
            .add_systems(PostStartup, picture::finish)
            .add_systems(Update, picture::finish.run_if(resource_exists_and_changed::<Settings>))
            .add_systems(
                Update,
                (
                    stand::show.after(BenchSet::Input).before(orbit::turn).before(BenchSet::Draw),
                    (
                        orbit::turn,
                        orbit::tour,
                        photo::focus,
                        photo::set_light,
                        lamp::move_away,
                        lamp::hide,
                        room::set_light,
                        room::make_simple,
                        air::set_light,
                        air::enter,
                        things::show,
                        small_photo::take,
                    )
                        .chain()
                        .after(BenchSet::Input),
                    (notes::build, notes::place).chain().after(GameUiSet).after(orbit::turn),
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
        let mut stages = app.world_mut().get_resource_or_init::<Stages>();
        (stages.shelf_scene, stages.room_scene) = (true, true);
    }
}
