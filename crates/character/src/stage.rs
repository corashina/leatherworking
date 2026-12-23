//! The turntable with the character, its light and its camera. They have their own layer,
//! so the bench does not show here and the character does not show at the bench.

use bevy::camera::visibility::RenderLayers;
use bevy::camera::{ClearColorConfig, RenderTarget, SubCameraView};
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit};
use bevy::light::CascadeShadowConfigBuilder;
use bevy::prelude::*;
use game_ui::{MouseOnUi, Place, Screens, Settings};

use crate::draw::{BodySize, Character};
use crate::screen::{Cover, PANEL_PX, PlayerLook};
use crate::worn::{Wardrobe, WornItems};

/// Put this layer on a worn item, so the camera of the character screen shows it.
pub const STAGE_LAYER: usize = 5;

const FOV: f32 = 0.42;
/// The space above and below the buttons at the top.
const MARGIN_PX: f32 = 44.0;
const TILT: (f32, f32) = (-0.2, 0.7);
const ZOOM: (f32, f32) = (0.45, 1.3);

/// The part of the body in the middle of the picture.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Focus {
    #[default]
    Body,
    Head,
}

/// How the player looks at the character.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct StageView {
    pub focus: Focus,
    /// Radians. The character turns, not the camera.
    pub turn: f32,
    tilt: f32,
    zoom: f32,
}

impl Default for StageView {
    fn default() -> Self {
        Self { focus: Focus::Body, turn: 0.0, tilt: 0.05, zoom: 1.0 }
    }
}

impl StageView {
    pub fn look_at(&mut self, focus: Focus) {
        if self.focus != focus {
            *self = Self { focus, turn: self.turn, ..default() };
        }
    }
}

/// The turntable. The character is its child.
#[derive(Component)]
pub(crate) struct Turntable;

#[derive(Component, Default)]
pub(crate) struct StageCamera {
    /// Height of the middle and distance, in cm. Zero before the first frame.
    height: f32,
    distance: f32,
}

/// A camera that stopped because this screen covers it.
#[derive(Component)]
pub(crate) struct Covered;

/// Stops the other cameras of the window while this screen is open. This saves work,
/// and two cameras can share one picture, so the bench could show behind the character.
pub(crate) fn stop_other_cameras(
    mut commands: Commands,
    screens: Res<Screens>,
    mut cameras: Query<(Entity, &mut Camera, &RenderTarget, Has<Covered>), Without<StageCamera>>,
) {
    let open = screens.place() == Place::Character;
    for (entity, mut camera, target, covered) in &mut cameras {
        if open && camera.is_active && matches!(target, RenderTarget::Window(_)) {
            camera.is_active = false;
            commands.entity(entity).insert(Covered);
        } else if !open && covered {
            camera.is_active = true;
            commands.entity(entity).remove::<Covered>();
        }
    }
}

pub(crate) fn open_and_close(
    mut commands: Commands,
    screens: Res<Screens>,
    table: Option<Single<(Entity, &mut Visibility), With<Turntable>>>,
    camera: Option<Single<Entity, With<StageCamera>>>,
    (look, wardrobe): (Res<PlayerLook>, Res<Wardrobe>),
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let open = screens.place() == Place::Character;
    match (open, camera) {
        (true, None) => {
            // The UI goes to the camera with the highest order. So this camera exists only here.
            commands.spawn((
                Camera3d::default(),
                Camera {
                    order: 1,
                    clear_color: ClearColorConfig::Custom(Color::srgb(0.32, 0.29, 0.26)),
                    ..default()
                },
                Projection::Perspective(PerspectiveProjection {
                    fov: FOV,
                    near: 5.0,
                    far: 2000.0,
                    ..default()
                }),
                AmbientLight {
                    brightness: 420.0,
                    color: Color::srgb(0.86, 0.90, 1.0),
                    ..default()
                },
                RenderLayers::layer(STAGE_LAYER),
                StageCamera::default(),
            ));
        }
        (false, Some(camera)) => commands.entity(*camera).despawn(),
        _ => {}
    }
    if let Some(mut table) = table {
        let wanted = if open { Visibility::Inherited } else { Visibility::Hidden };
        table.1.set_if_neq(wanted);
    } else if open {
        spawn_table(&mut commands, &look, &wardrobe, &mut meshes, &mut materials);
    }
}

fn spawn_table(
    commands: &mut Commands,
    look: &PlayerLook,
    wardrobe: &Wardrobe,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
) {
    let layer = RenderLayers::layer(STAGE_LAYER);
    let wood = StandardMaterial {
        base_color: Color::srgb(0.36, 0.25, 0.17),
        perceptual_roughness: 0.7,
        ..default()
    };
    commands.spawn((Turntable, Transform::default(), Visibility::default())).with_children(|p| {
        p.spawn((Character(look.0.clone()), wardrobe.worn_items(&look.0), layer.clone()));
        p.spawn((
            Mesh3d(meshes.add(Cylinder::new(48.0, 3.0))),
            MeshMaterial3d(materials.add(wood)),
            Transform::from_xyz(0.0, -1.5, 0.0),
            layer.clone(),
        ));
    });
    let mut light = |illuminance, color, from: Vec3, shadow_maps_enabled| {
        commands.spawn((
            DirectionalLight { illuminance, color, shadow_maps_enabled, ..default() },
            Transform::from_translation(from).looking_at(Vec3::ZERO, Vec3::Y),
            CascadeShadowConfigBuilder {
                num_cascades: 2,
                maximum_distance: 800.0,
                first_cascade_far_bound: 180.0,
                ..default()
            }
            .build(),
            layer.clone(),
        ));
    };
    light(7_500.0, Color::srgb(1.0, 0.95, 0.88), Vec3::new(-3.0, 4.0, 5.0), true);
    light(2_200.0, Color::srgb(0.80, 0.88, 1.0), Vec3::new(5.0, 2.0, 2.0), false);
    light(3_000.0, Color::srgb(1.0, 0.86, 0.70), Vec3::new(2.0, 4.0, -6.0), false);
}

pub(crate) fn follow_look(
    mut commands: Commands,
    look: Res<PlayerLook>,
    wardrobe: Res<Wardrobe>,
    mut characters: Query<(Entity, &mut Character, Option<&WornItems>)>,
) {
    if !look.is_changed() && !wardrobe.is_changed() {
        return;
    }
    let items = wardrobe.worn_items(&look.0);
    for (entity, mut character, worn) in &mut characters {
        if character.0 != look.0 {
            character.0 = look.0.clone();
        }
        if worn != Some(&items) {
            commands.entity(entity).insert(items.clone());
        }
    }
}

/// The left button turns the character, and the wheel changes the distance.
pub(crate) fn mouse(
    screens: Res<Screens>,
    on_ui: Res<MouseOnUi>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    mut view: ResMut<StageView>,
    mut dragging: Local<bool>,
) {
    if screens.place() != Place::Character || screens.blocking_panel().is_some() {
        *dragging = false;
        return;
    }
    if buttons.just_pressed(MouseButton::Left) {
        *dragging = !on_ui.0;
    }
    *dragging &= buttons.pressed(MouseButton::Left);
    let mut new = *view;
    if *dragging {
        new.turn = wrap(new.turn + motion.delta.x * 0.008);
        new.tilt = (new.tilt + motion.delta.y * 0.004).clamp(TILT.0, TILT.1);
    }
    if !on_ui.0 {
        let lines = match scroll.unit {
            MouseScrollUnit::Line => scroll.delta.y,
            MouseScrollUnit::Pixel => scroll.delta.y / 100.0,
        };
        new.zoom = (new.zoom * (-0.12 * lines).exp()).clamp(ZOOM.0, ZOOM.1);
    }
    view.set_if_neq(new);
}

/// Keeps an angle from -π to π.
fn wrap(angle: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (angle + PI).rem_euclid(TAU) - PI
}

#[expect(clippy::too_many_arguments, reason = "the free part of the window needs many values")]
pub(crate) fn place_camera(
    time: Res<Time>,
    view: Res<StageView>,
    settings: Res<Settings>,
    ui_scale: Res<UiScale>,
    size: Query<&BodySize>,
    covers: Query<(&Cover, &ComputedNode)>,
    mut table: Query<&mut Transform, (With<Turntable>, Without<StageCamera>)>,
    mut cameras: Query<(&mut Camera, &mut Transform, &mut StageCamera)>,
) {
    let (Ok((mut camera, mut transform, mut now)), Ok(size)) =
        (cameras.single_mut(), size.single())
    else {
        return;
    };
    let Some(window) = camera.physical_target_size() else { return };
    // The sheets cover the right, the bottom and the top. The character is in the middle of the
    // free part. Large text makes the sheets higher, so this uses their real size.
    let scale = ui_scale.0 * camera.target_scaling_factor().unwrap_or(1.0);
    let height_px = |side| {
        covers
            .iter()
            .filter(|(c, _)| **c == side)
            .map(|(_, node)| node.size().y)
            .fold(0.0, f32::max)
    };
    let size_px = window.as_vec2();
    let top = (height_px(Cover::Top) + MARGIN_PX * scale).min(size_px.y * 0.3);
    let bottom = (height_px(Cover::Bottom) + MARGIN_PX * scale).min(size_px.y * 0.4);
    let right = (PANEL_PX * scale).min(size_px.x * 0.6);
    let free = size_px - Vec2::new(right, top + bottom);
    let offset = Vec2::new(right, bottom - top) / 2.0;
    let part = SubCameraView { full_size: window, offset, size: window };
    let old = camera.sub_camera_view.as_ref();
    if old.is_none_or(|v| v.full_size != part.full_size || v.offset != part.offset) {
        camera.sub_camera_view = Some(part);
    }

    let (height, tall, wide) = match view.focus {
        Focus::Body => (size.height * 0.49, size.height * 1.12, 100.0),
        Focus::Head => (size.eye_height - 2.0, 40.0, 36.0),
    };
    // The height of the full window at the character, in cm.
    let shown = (tall / free.y).max(wide / free.x) * window.y as f32;
    let distance = shown * view.zoom / (2.0 * (FOV / 2.0).tan());
    let share = if settings.less_motion || now.distance == 0.0 {
        1.0
    } else {
        1.0 - (-9.0 * time.delta_secs()).exp()
    };
    now.height += (height - now.height) * share;
    now.distance += (distance - now.distance) * share;
    let middle = Vec3::Y * now.height;
    let from = middle + Quat::from_rotation_x(-view.tilt) * Vec3::Z * now.distance;
    transform.set_if_neq(Transform::from_translation(from).looking_at(middle, Vec3::Y));
    for mut table in &mut table {
        table.set_if_neq(Transform::from_rotation(Quat::from_rotation_y(view.turn)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_turn_stays_in_the_slider() {
        let mut angle = 0.0;
        for _ in 0..100 {
            angle = wrap(angle + 0.7);
            assert!(angle.abs() <= std::f32::consts::PI + 1e-5);
        }
        assert!((wrap(3.2) - (3.2 - std::f32::consts::TAU)).abs() < 1e-5);
    }

    #[test]
    fn a_new_part_of_the_body_keeps_the_turn() {
        let mut view = StageView { turn: 1.0, zoom: 0.5, ..default() };
        view.look_at(Focus::Body);
        assert_eq!(view.zoom, 0.5);
        view.look_at(Focus::Head);
        assert_eq!((view.turn, view.zoom), (1.0, 1.0));
    }
}
