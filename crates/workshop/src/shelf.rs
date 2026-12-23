//! The shelf: the finished items as they are, with all their marks. It has its own layer and its own
//! light, and it exists only while the shelf is open.

use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_4, PI};

use bevy::camera::visibility::RenderLayers;
use bevy::light::{CascadeShadowConfigBuilder, EnvironmentMapLight};
use bevy::prelude::*;
use game_ui::view::Shelf;
use game_ui::{Place, Screens, Settings};
use leather_core::ecs::BenchCamera;
use leather_render::{Drawings, StillItem};
use tool_models::shape::Shape;
use tool_models::{Surface, ToolMaterial};

use crate::plain_mesh;

/// The bench camera needs this layer while the shelf is open.
pub const SHELF_LAYER: usize = 6;

pub(crate) const COLUMNS: usize = 4;
pub(crate) const ROWS: usize = 2;
pub(crate) const ON_PAGE: usize = COLUMNS * ROWS;

/// The distance between two places on a board, and between the two boards, in cm.
const WIDE: f32 = 19.0;
const HIGH: f32 = 20.5;
/// The space for an item. A larger item is smaller here than on the bench.
const ROOM: Vec2 = Vec2::new(16.0, 12.0);
/// A small item is this much larger than on the bench, so the player can see it.
const LARGER: f32 = 1.35;
const DEEP: f32 = 13.0;
const BOARD: f32 = 2.2;
/// An item leans on the wall by this angle.
pub(crate) const LEAN: f32 = 0.24;
/// What the camera must show, from the lowest to the highest place and from left to right.
const SHOWN: Vec2 = Vec2::new(WIDE * COLUMNS as f32 + 5.0, 51.0);
/// The middle of the picture.
const MIDDLE: Vec3 = Vec3::new(0.0, -4.5, DEEP / 2.0);
/// The light from all sides is stronger than at the bench, so the shadows on the wall are soft.
const SOFT_LIGHT: f32 = 2.0;
/// The camera moves this far with the pointer, so the player sees the depth.
const SWAY: Vec2 = Vec2::new(5.0, 2.5);
/// The item below the pointer comes this near.
const LIFT: Vec3 = Vec3::new(0.0, 0.5, 2.2);

/// The items that the shelf can show, by the id of `game_ui::view::ShelfItem`. An empty drawing is
/// an item that the game cannot read.
#[derive(Resource, Default)]
pub struct ShelfModels(pub HashMap<String, Drawings>);

/// The ids of the items on the open page. `app` puts these into `ShelfModels`.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct WantedItems(pub Vec<String>);

#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Page(pub usize);

/// The place on the page that is below the pointer.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Under(pub Option<usize>);

#[derive(Component)]
pub(crate) struct Stage;

/// An item at a place on the page.
#[derive(Component)]
pub(crate) struct OnShelf {
    id: String,
    pub place: usize,
    home: Vec3,
}

/// The number of pages. An empty shelf has one page.
pub(crate) fn pages(items: usize) -> usize {
    items.div_ceil(ON_PAGE).max(1)
}

/// The middle of the front of a place, on the top of its board.
pub(crate) fn place_of(place: usize) -> Vec3 {
    let (row, column) = (place / COLUMNS, place % COLUMNS);
    Vec3::new((column as f32 - (COLUMNS as f32 - 1.0) / 2.0) * WIDE, -(row as f32) * HIGH, DEEP)
}

pub(crate) fn open_and_close(
    mut commands: Commands,
    screens: Res<Screens>,
    stage: Query<Entity, With<Stage>>,
    mut page: ResMut<Page>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut paints: ResMut<Assets<ToolMaterial>>,
    mut plain: ResMut<Assets<StandardMaterial>>,
) {
    let open = screens.place() == Place::Shelf;
    if !open {
        stage.iter().for_each(|entity| commands.entity(entity).despawn());
        page.set_if_neq(Page(0));
        return;
    }
    if !stage.is_empty() {
        return;
    }
    let layer = RenderLayers::layer(SHELF_LAYER);
    let boards = Mesh3d(meshes.add(plain_mesh(&wall_boards())));
    let mut mesh = |shape: Shape| Mesh3d(meshes.add(shape.finish().to_mesh()));
    let wood = paints.add(Surface::walnut().along(Vec3::X).scale(1.5).age(0.35).to_material());
    let steel = paints.add(Surface::dark_steel().to_material());
    let wall = plain.add(StandardMaterial {
        base_color: Color::srgb(0.165, 0.225, 0.18),
        perceptual_roughness: 0.75,
        ..default()
    });
    commands.spawn((Stage, Transform::default(), Visibility::default())).with_children(|p| {
        p.spawn((boards, MeshMaterial3d(wall), layer.clone()));
        for row in 0..ROWS {
            let at = Transform::from_xyz(0.0, -(row as f32) * HIGH, 0.0);
            p.spawn((mesh(board()), MeshMaterial3d(wood.clone()), at, layer.clone()));
            p.spawn((mesh(brackets()), MeshMaterial3d(steel.clone()), at, layer.clone()));
        }
        p.spawn((
            DirectionalLight {
                color: Color::srgb(1.0, 0.965, 0.91),
                illuminance: 3_600.0,
                shadow_maps_enabled: true,
                shadow_depth_bias: 0.02,
                shadow_normal_bias: 1.0,
                ..default()
            },
            CascadeShadowConfigBuilder {
                num_cascades: 1,
                minimum_distance: 20.0,
                maximum_distance: 170.0,
                ..default()
            }
            .build(),
            Transform::from_xyz(-7.0, 6.0, 8.0).looking_at(Vec3::ZERO, Vec3::Y),
            layer.clone(),
        ));
        p.spawn((
            SpotLight {
                color: Color::srgb(1.0, 0.74, 0.47),
                intensity: 24_000_000.0,
                range: 180.0,
                radius: 3.0,
                shadow_maps_enabled: false,
                outer_angle: 0.95,
                inner_angle: 0.2,
                ..default()
            },
            Transform::from_xyz(42.0, 44.0, 46.0).looking_at(MIDDLE, Vec3::Y),
            layer.clone(),
        ));
    });
}

/// Painted boards with a gap between them.
fn wall_boards() -> Shape {
    const BOARDS: i32 = 26;
    const EACH: f32 = 9.6;
    Shape::join((-BOARDS / 2..=BOARDS / 2).map(|i| {
        Shape::block(Vec3::new(EACH - 0.12, 150.0, 1.6), 0.28).moved(
            i as f32 * EACH + 2.3,
            MIDDLE.y,
            -0.8,
        )
    }))
}

fn board() -> Shape {
    let size = Vec3::new(WIDE * COLUMNS as f32 + 6.0, BOARD, DEEP);
    Shape::block(size, 0.3).moved(0.0, -BOARD / 2.0, DEEP / 2.0)
}

fn brackets() -> Shape {
    Shape::join([-1.0, 1.0].into_iter().flat_map(|side| {
        let x = side * WIDE * (COLUMNS as f32 / 2.0 - 0.5);
        [
            Shape::block(Vec3::new(2.2, 8.0, 0.5), 0.1).moved(x, -BOARD - 4.0, 0.25),
            Shape::block(Vec3::new(2.2, 0.5, DEEP - 2.0), 0.1).moved(
                x,
                -BOARD - 0.25,
                DEEP / 2.0 - 1.0,
            ),
        ]
    }))
}

/// Finds the items on the open page.
pub(crate) fn want(
    screens: Res<Screens>,
    shelf: Res<Shelf>,
    page: Res<Page>,
    mut wanted: ResMut<WantedItems>,
) {
    let mut ids = Vec::new();
    if screens.place() == Place::Shelf {
        let items = shelf.items.iter().skip(page.0 * ON_PAGE).take(ON_PAGE);
        ids.extend(items.map(|item| item.id.clone()));
    }
    wanted.set_if_neq(WantedItems(ids));
}

/// Puts the items on their places. A sold item is not here. Its place stays empty.
pub(crate) fn put(
    mut commands: Commands,
    wanted: Res<WantedItems>,
    shelf: Res<Shelf>,
    models: Res<ShelfModels>,
    stage: Query<Entity, With<Stage>>,
    here: Query<(Entity, &OnShelf)>,
) {
    if !(wanted.is_changed() || models.is_changed() || shelf.is_changed()) {
        return;
    }
    let Ok(stage) = stage.single() else { return };
    let sold = |id: &str| shelf.items.iter().any(|item| item.id == id && item.sold);
    let wants = |place: usize| wanted.0.get(place).filter(|id| !sold(id));
    for (entity, item) in &here {
        if wants(item.place) != Some(&item.id) || !models.0.contains_key(&item.id) {
            commands.entity(entity).despawn();
        }
    }
    for place in 0..ON_PAGE {
        let Some(id) = wants(place) else { continue };
        if here.iter().any(|(_, item)| item.place == place && item.id == *id) {
            continue;
        }
        let Some(model) = models.0.get(id) else { continue };
        let Some(bounds) = model.bounds() else { continue };
        let transform = stand(bounds, place_of(place));
        commands.spawn((
            OnShelf { id: id.clone(), place, home: transform.translation },
            StillItem(model.clone()),
            transform,
            RenderLayers::layer(SHELF_LAYER),
            ChildOf(stage),
        ));
    }
}

/// True for an item that shows more when it leans on the wall. The size is the size on the bench.
pub(crate) fn leans(size: Vec3) -> bool {
    let (short, long) = (size.x.min(size.z), size.x.max(size.z));
    let is_ring = long < 1.35 * short;
    let is_rod = long > 2.0 * short;
    if is_ring {
        // A rolled belt stands on its edge, and a coaster leans.
        size.y < 0.2 * long
    } else if is_rod {
        // A tassel or a strap. A bag is also long, but it is higher.
        size.y < 0.5 * long
    } else {
        size.y < 0.5 * short
    }
}

/// An item leans on the wall, or it stands as on the bench. See `leans`.
/// `at` is the middle of the front of its place.
fn stand((low, high): (Vec3, Vec3), at: Vec3) -> Transform {
    let flat = leans(high - low);
    let turn = if flat { Quat::from_rotation_x(PI / 2.0 - LEAN) } else { Quat::IDENTITY };
    let corners = (0..8).map(|i| {
        let pick = |bit: usize, a: f32, b: f32| if i & bit == 0 { a } else { b };
        turn * Vec3::new(pick(1, low.x, high.x), pick(2, low.y, high.y), pick(4, low.z, high.z))
    });
    let (low, high) =
        corners.map(|p| (p, p)).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1))).unwrap_or_default();
    let size = high - low;
    let scale = (ROOM / size.truncate()).min_element().min((DEEP - 1.0) / size.z).min(LARGER);
    // The top touches the wall. A thick item is in the middle of the board.
    let back = if flat { 0.15 - low.z * scale } else { (DEEP - (low.z + high.z) * scale) / 2.0 };
    let to = Vec3::new(at.x - (low.x + high.x) / 2.0 * scale, at.y - low.y * scale, back);
    Transform::from_translation(to).with_rotation(turn).with_scale(Vec3::splat(scale))
}

/// The reflections of the bench before the shelf opened, for the camera.
pub(crate) type Before = Option<(Quat, f32)>;

pub(crate) fn place_camera(
    time: Res<Time>,
    screens: Res<Screens>,
    settings: Option<Res<Settings>>,
    windows: Query<&Window>,
    camera: Single<
        (&Camera, &Projection, &mut Transform, Option<&mut EnvironmentMapLight>),
        With<BenchCamera>,
    >,
    mut before: Local<Before>,
    mut sway: Local<Vec2>,
) {
    let (camera, projection, mut transform, mut reflections) = camera.into_inner();
    if screens.place() != Place::Shelf {
        if let (Some(old), Some(light)) = (before.take(), &mut reflections) {
            (light.rotation, light.intensity) = old;
        }
        *sway = Vec2::ZERO;
        return;
    }
    if let (None, Some(light)) = (*before, &mut reflections) {
        *before = Some((light.rotation, light.intensity));
        // At the bench, the window is behind the item. Here it must be in front of it.
        light.rotation = Quat::from_rotation_y(1.75) * light.rotation;
        light.intensity *= SOFT_LIGHT;
    }
    let Some(size) = camera.logical_viewport_size().filter(|s| s.min_element() > 0.0) else {
        return;
    };
    let fov = if let Projection::Perspective(p) = projection { p.fov } else { FRAC_PI_4 };
    let distance = (SHOWN.y / size.y).max(SHOWN.x / size.x) * size.y / (2.0 * (fov / 2.0).tan());
    let pointer = windows.iter().find_map(|w| Some(w.cursor_position()? / w.size() * 2.0 - 1.0));
    if settings.is_some_and(|s| s.less_motion) {
        *sway = Vec2::ZERO;
    } else {
        let to = pointer.unwrap_or_default().clamp(Vec2::NEG_ONE, Vec2::ONE);
        *sway = sway.lerp(to, 1.0 - (-4.0 * time.delta_secs()).exp());
    }
    let from = MIDDLE + Vec3::new(sway.x * SWAY.x, 9.0 - sway.y * SWAY.y, distance);
    transform.set_if_neq(Transform::from_translation(from).looking_at(MIDDLE, Vec3::Y));
}

/// The item below the pointer comes a little nearer.
pub(crate) fn lift(
    time: Res<Time>,
    under: Res<Under>,
    settings: Option<Res<Settings>>,
    mut items: Query<(&OnShelf, &mut Transform)>,
) {
    let still = settings.is_some_and(|s| s.less_motion);
    let share = if still { 1.0 } else { 1.0 - (-12.0 * time.delta_secs()).exp() };
    for (item, mut transform) in &mut items {
        let up = if under.0 == Some(item.place) { LIFT } else { Vec3::ZERO };
        let to = item.home + up;
        if transform.translation.distance_squared(to) > 1e-6 {
            transform.translation = transform.translation.lerp(to, share);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn box_of(bounds: (Vec3, Vec3), t: Transform) -> (Vec3, Vec3) {
        let corner = |i: usize| {
            let pick = |k: usize| if i >> k & 1 == 0 { bounds.0[k] } else { bounds.1[k] };
            t.transform_point(Vec3::new(pick(0), pick(1), pick(2)))
        };
        (0..8).map(corner).fold((Vec3::MAX, Vec3::MIN), |(a, b), p| (a.min(p), b.max(p)))
    }

    #[test]
    fn each_item_stands_on_its_board_and_not_in_the_wall() {
        for (low, high) in [
            (Vec3::new(-5.0, 0.0, -1.5), Vec3::new(5.0, 0.6, 1.5)),
            (Vec3::new(-11.0, -0.2, -9.0), Vec3::new(13.0, 0.4, 9.5)),
            (Vec3::new(-20.0, 0.0, -8.0), Vec3::new(20.0, 30.0, 8.0)),
        ] {
            for place in 0..ON_PAGE {
                let at = place_of(place);
                let (a, b) = box_of((low, high), stand((low, high), at));
                assert!((a.y - at.y).abs() < 1e-3, "it touches the board: {a}");
                assert!(((a.x + b.x) / 2.0 - at.x).abs() < 1e-3);
                assert!(a.z > 0.0 && b.z < DEEP, "{a} {b}");
                assert!(b.x - a.x < ROOM.x + 0.01 && b.y - a.y < ROOM.y + 0.01);
            }
        }
    }

    #[test]
    fn a_small_item_is_larger_and_shows_its_front() {
        let t = stand((Vec3::new(-5.0, 0.0, -3.5), Vec3::new(5.0, 0.5, 3.5)), place_of(0));
        assert_eq!(t.scale, Vec3::splat(LARGER));
        assert!((t.rotation * Vec3::Y).z > 0.9);
        assert!((t.rotation * Vec3::NEG_Z).y > 0.9);
    }

    #[test]
    fn each_item_shows_its_best_side() {
        // The sizes on the bench, in cm.
        for (item, size, leaning) in [
            ("key fob", [11.0, 1.8, 3.2], true),
            ("tassel", [3.2, 2.8, 14.0], true),
            ("tool roll", [6.0, 6.0, 23.5], true),
            ("knife sheath", [4.7, 2.4, 16.0], true),
            ("coaster", [9.5, 0.6, 9.5], true),
            ("valet tray", [21.4, 3.6, 16.4], true),
            ("folding wallet", [11.0, 1.4, 9.2], true),
            ("rolled belt", [14.0, 3.8, 17.0], false),
            ("dog collar", [14.0, 3.3, 14.0], false),
            ("pair of boots", [27.0, 11.0, 29.0], false),
            ("satchel", [36.0, 26.5, 12.0], false),
            ("drawstring pouch", [8.6, 5.4, 8.6], false),
        ] {
            assert_eq!(leans(Vec3::from_array(size)), leaning, "{item}");
        }
    }

    #[test]
    fn the_shelf_has_pages() {
        assert_eq!([0, 1, 8, 9, 17].map(pages), [1, 1, 1, 2, 3]);
    }
}
