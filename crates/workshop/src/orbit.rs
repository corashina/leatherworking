//! At the result, in the photo mode and on the leather screen, the player can turn the view around
//! the finished item.
//! `bench` moves the camera only while there is a step to do, so the two never work together.

use std::f32::consts::{FRAC_PI_4, PI, TAU};

use bevy::camera::SubCameraView;
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit};
use bevy::prelude::*;
use game_ui::nav::{ModelSide, ModelView};
use game_ui::screens::model_space;
use game_ui::{Canvas, MouseOnUi, Place, Reveal, Screens, Settings};
use leather_core::ecs::BenchCamera;
use leather_render::Drawings;

use crate::stand::OnStand;

/// The lowest view is almost flat, so the player sees the room behind the item.
const PITCH: (f32, f32) = (0.06, 1.55);
const TURN_PER_PIXEL: f32 = 0.005;
const ZOOM_PER_LINE: f32 = 0.12;
/// The nearest and the farthest view, for an item with a radius of 1.
const ZOOM: (f32, f32) = (0.32, 2.4);
const NEAREST_CM: f32 = 3.5;
const RATE: f32 = 9.0;
/// A finished item turns to the player slowly.
const REVEAL_RATE: f32 = 2.4;
/// A press that moves less than this is a click.
const CLICK_PX: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct View {
    pub yaw: f32,
    pub pitch: f32,
    /// 1.0 shows the full item.
    pub zoom: f32,
}

/// Low enough to show the room behind the item.
const FIRST: View = View { yaw: 0.4, pitch: 0.3, zoom: 1.0 };
/// From here, the player sees all marks of an exercise.
const ABOVE: View = View { yaw: 0.0, pitch: 1.15, zoom: 1.0 };

/// The sides of the item on its stand. It turns slowly by itself until the player turns it.
const ON_STAND: View = View { yaw: 0.35, pitch: 0.2, zoom: 1.0 };
const TURN_PER_SECOND: f32 = 0.22;

fn side_view(side: ModelSide) -> View {
    match side {
        ModelSide::Full => ON_STAND,
        ModelSide::Near => View { yaw: 0.22, pitch: 0.12, zoom: 0.5 },
        ModelSide::Back => View { yaw: PI - 0.35, ..ON_STAND },
    }
}

/// The camera starts this far from its place: yaw, pitch and a part of the distance.
const REVEAL_FROM: Vec3 = Vec3::new(2.7, 0.35, 0.6);

#[derive(Resource)]
pub(crate) struct Orbit {
    wanted: View,
    /// The yaw, pitch and distance of the camera, and the place that it looks at.
    now: Option<(Vec3, Vec3)>,
    pub centre: Vec3,
    pub radius: f32,
    /// How far the pointer moved since the press. `None` when no button is down.
    dragged: Option<f32>,
    /// The player clicked here, in the window.
    pub clicked: Option<Vec2>,
    /// The item turns by itself.
    spins: bool,
    /// The last click on a side of the item, as in `ModelView`.
    side: Option<u32>,
    /// The reveal that the camera already showed. See `Reveal::number`.
    revealed: u32,
    /// The camera moves to a new item. It ends when the player turns the view.
    reveals: bool,
}

impl Default for Orbit {
    fn default() -> Self {
        Self {
            wanted: FIRST,
            now: None,
            centre: Vec3::ZERO,
            radius: 5.0,
            dragged: None,
            clicked: None,
            spins: false,
            side: None,
            revealed: 0,
            reveals: false,
        }
    }
}

impl View {
    fn turn(&mut self, pixels: Vec2) {
        if pixels.is_finite() {
            self.yaw = wrap(self.yaw - pixels.x * TURN_PER_PIXEL);
            self.pitch = (self.pitch + pixels.y * TURN_PER_PIXEL).clamp(PITCH.0, PITCH.1);
        }
    }

    fn zoom(&mut self, lines: f32) {
        if lines.is_finite() {
            self.zoom = (self.zoom * (-lines * ZOOM_PER_LINE).exp()).clamp(ZOOM.0, ZOOM.1);
        }
    }
}

/// The marks can come after the screen opens. A view that the player turned stays.
fn first_wanted(now: View, has_marks: bool) -> View {
    if has_marks && now == FIRST { ABOVE } else { now }
}

fn wrap(angle: f32) -> f32 {
    (angle + PI).rem_euclid(TAU) - PI
}

#[expect(clippy::too_many_arguments, reason = "the mouse and the camera need many values")]
pub(crate) fn turn(
    time: Res<Time>,
    screens: Res<Screens>,
    settings: Option<Res<Settings>>,
    on_ui: Res<MouseOnUi>,
    drawings: Res<Drawings>,
    ui_scale: Res<UiScale>,
    buttons: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    windows: Query<&Window>,
    (on_stand, model, canvas, reveal): (Res<OnStand>, Res<ModelView>, Res<Canvas>, Res<Reveal>),
    mut orbit: ResMut<Orbit>,
    camera: Single<(&mut Camera, &Projection, &mut Transform), With<BenchCamera>>,
) {
    let (mut camera, projection, mut transform) = camera.into_inner();
    let is_stand = screens.place() == Place::Leather;
    if !is_stand && !matches!(screens.place(), Place::Result | Place::Photo) {
        if orbit.now.is_some() {
            *orbit = Orbit { revealed: orbit.revealed, ..default() };
            camera.sub_camera_view = None;
        }
        return;
    }
    let orbit = &mut *orbit;
    if is_stand {
        if let Some((low, high)) = on_stand.0 {
            orbit.centre = (low + high) / 2.0;
            orbit.radius = ((high - low).length() / 2.0).max(1.0);
        }
        if orbit.side.replace(model.clicks) != Some(model.clicks) {
            orbit.wanted = side_view(model.side);
            orbit.spins = model.side == ModelSide::Full;
        }
        let still = settings.as_ref().is_some_and(|s| s.less_motion);
        if orbit.spins && !still && orbit.dragged.is_none() {
            orbit.wanted.yaw = wrap(orbit.wanted.yaw - TURN_PER_SECOND * time.delta_secs());
        }
    } else if (drawings.is_changed() || orbit.now.is_none())
        && let Some((low, high)) = drawings.bounds()
    {
        orbit.centre = (low + high) / 2.0;
        orbit.radius = ((high - low).length() / 2.0).max(1.0);
        orbit.wanted = first_wanted(orbit.wanted, !drawings.notes.is_empty());
    }
    let either = [MouseButton::Left, MouseButton::Right];
    orbit.clicked = None;
    if screens.blocking_panel().is_some() {
        orbit.dragged = None;
    } else {
        if buttons.any_just_pressed(either) && !on_ui.0 {
            orbit.dragged = Some(0.0);
        }
        if let Some(dragged) = &mut orbit.dragged {
            *dragged += motion.delta.length();
            if *dragged > CLICK_PX {
                orbit.wanted.turn(motion.delta);
                orbit.spins = false;
                orbit.reveals = false;
            }
            if !buttons.any_pressed(either) {
                if *dragged <= CLICK_PX && buttons.just_released(MouseButton::Left) {
                    orbit.clicked = windows.iter().find_map(Window::cursor_position);
                }
                orbit.dragged = None;
            }
        }
        if !on_ui.0 {
            orbit.wanted.zoom(match scroll.unit {
                MouseScrollUnit::Line => scroll.delta.y,
                MouseScrollUnit::Pixel => scroll.delta.y / 100.0,
            });
        }
    }

    let Some(size) = camera.physical_target_size().filter(|s| s.min_element() > 0) else { return };
    // The sheet covers the right side. The item is in the middle of the free part.
    let scale = ui_scale.0 * camera.target_scaling_factor().unwrap_or(1.0);
    let free = if is_stand {
        let text_size = settings.as_ref().map_or(100, |s| s.text_size);
        let space = model_space(canvas.0, text_size);
        // The window can be a little larger than the canvas.
        Rect::from_corners(space.min * scale, space.max * scale)
    } else {
        Rect::new(0.0, 0.0, size.x as f32 - sheet_px(size, scale), size.y as f32)
    };
    let offset = (size.as_vec2() / 2.0 - free.center()).round();
    if camera.sub_camera_view.as_ref().is_none_or(|v| v.full_size != size || v.offset != offset) {
        camera.sub_camera_view = Some(SubCameraView { full_size: size, offset, size });
    }
    let fov = if let Projection::Perspective(p) = projection { p.fov } else { FRAC_PI_4 };
    let free = free.size() / size.y as f32;
    let tan = (fov / 2.0).tan();
    let full = match on_stand.0.filter(|_| is_stand) {
        Some((low, high)) => fill_distance(high - low, tan * free),
        None => orbit.radius * 1.12 / (tan * free.min_element()),
    };
    let distance = full * orbit.wanted.zoom;
    let wanted = Vec3::new(orbit.wanted.yaw, orbit.wanted.pitch, distance.max(NEAREST_CM));

    let (mut now, mut at) = orbit.now.unwrap_or_else(|| start(&transform, orbit.centre));
    let still = settings.is_some_and(|s| s.less_motion);
    if reveal.number() != orbit.revealed && screens.place() == Place::Result {
        orbit.revealed = reveal.number();
        orbit.reveals = true;
        let far = wanted.z * REVEAL_FROM.z;
        now = wanted + Vec3::new(REVEAL_FROM.x, REVEAL_FROM.y, far);
        at = orbit.centre;
    }
    orbit.reveals &= reveal.is_running();
    let rate = if orbit.reveals { REVEAL_RATE } else { RATE };
    let share = if still { 1.0 } else { 1.0 - (-rate * time.delta_secs()).exp() };
    // The short way around.
    now.x = wanted.x + wrap(now.x - wanted.x);
    now = now.lerp(wanted, share);
    at = at.lerp(orbit.centre, share);
    orbit.now = Some((now, at));
    let turn = Quat::from_euler(EulerRot::YXZ, now.x, -now.y, 0.0);
    let from = at + turn * Vec3::Z * now.z;
    transform.set_if_neq(Transform::from_translation(from).with_rotation(turn));
}

/// The distance from which an item fills the free part of the picture on each of its sides. `tan` is
/// half of the free size at a distance of 1.
fn fill_distance(size: Vec3, tan: Vec2) -> f32 {
    let half = Vec2::new(size.xz().length(), size.y) / 2.0;
    // The view is a little from above, so the depth also needs some height.
    let high = half.y * ON_STAND.pitch.cos() + half.x * ON_STAND.pitch.sin();
    // The nearest part looks larger.
    (half.x / tan.x).max(high / tan.y) * 1.12 + half.x * 0.5
}

/// The view of a new item, with the item in the middle.
pub(crate) fn first_view(centre: Vec3, distance: f32) -> Transform {
    let turn = Quat::from_euler(EulerRot::YXZ, FIRST.yaw, -FIRST.pitch, 0.0);
    Transform::from_translation(centre + turn * Vec3::Z * distance).with_rotation(turn)
}

/// Shows the full room while a screen without 3D things is open. The camera moves slowly.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct RoomTour(pub bool);

impl Default for RoomTour {
    fn default() -> Self {
        Self(true)
    }
}

/// The camera of the tour after this many seconds.
pub(crate) fn tour_view(seconds: f32) -> Transform {
    let wave = |rate: f32, start: f32| (seconds * rate + start).sin();
    let eye = Vec3::new(15.0 + 22.0 * wave(0.05, 0.0), 88.0 + 5.0 * wave(0.037, 1.0), 112.0);
    let to = Vec3::new(30.0 + 16.0 * wave(0.043, 2.0), -20.0, -205.0);
    Transform::from_translation(eye).looking_at(to, Vec3::Y)
}

/// The camera moves this far when the mouse goes from the middle to the border of the window. Near
/// things move more than far things, so the room looks deep.
const PARALLAX: Vec2 = Vec2::new(11.0, 5.0);

pub(crate) fn tour(
    tour: Res<RoomTour>,
    time: Res<Time>,
    windows: Query<&Window>,
    screens: Res<Screens>,
    settings: Option<Res<Settings>>,
    mut camera: Single<&mut Transform, With<BenchCamera>>,
    mut mouse: Local<Vec2>,
) {
    let has_view = matches!(
        screens.place(),
        Place::Bench
            | Place::Result
            | Place::Photo
            | Place::Shelf
            | Place::Character
            | Place::Leather
    );
    if tour.0 && !has_view {
        let still = settings.is_some_and(|s| s.less_motion);
        if still {
            camera.set_if_neq(tour_view(0.0));
            return;
        }
        let wanted = windows.iter().find_map(|window| {
            let at = window.cursor_position()? / window.size() * 2.0 - 1.0;
            Some(at.clamp(Vec2::NEG_ONE, Vec2::ONE))
        });
        let share = 1.0 - (-3.0 * time.delta_secs()).exp();
        *mouse = mouse.lerp(wanted.unwrap_or_default(), share);
        camera.set_if_neq(shifted(tour_view(time.elapsed_secs()), *mouse));
    }
}

/// The view when the mouse is at this place. It looks at the same thing in the room.
fn shifted(view: Transform, mouse: Vec2) -> Transform {
    const FAR: f32 = 300.0;
    let at = view.translation + view.forward() * FAR;
    let eye = view.translation + Vec3::new(mouse.x * PARALLAX.x, -mouse.y * PARALLAX.y, 0.0);
    Transform::from_translation(eye).looking_at(at, Vec3::Y)
}

/// The view that the camera has now, so the picture does not jump.
fn start(camera: &Transform, centre: Vec3) -> (Vec3, Vec3) {
    let (yaw, pitch, _) = camera.rotation.to_euler(EulerRot::YXZ);
    let distance = camera.translation.distance(centre).clamp(NEAREST_CM, 60.0);
    (Vec3::new(yaw, -pitch, distance), camera.translation + *camera.forward() * distance)
}

/// The width of the white sheet in the picture. It covers half of a small window at most.
pub(crate) fn sheet_px(size: UVec2, scale: f32) -> f32 {
    (game_ui::screens::SIDE * scale).min(size.x as f32 / 2.0).round()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_camera_stays_above_the_bench() {
        let mut view = FIRST;
        view.turn(Vec2::new(0.0, -9000.0));
        assert_eq!(view.pitch, PITCH.0);
        view.turn(Vec2::new(12_345.0, 9000.0));
        assert_eq!(view.pitch, PITCH.1);
        assert!(view.yaw.abs() <= PI);
        view.turn(Vec2::new(f32::NAN, 0.0));
        assert!(view.yaw.is_finite());
    }

    #[test]
    fn the_marks_show_from_above_until_the_player_turns_the_view() {
        assert_eq!(first_wanted(FIRST, false), FIRST);
        assert_eq!(first_wanted(FIRST, true), ABOVE);
        let mut turned = FIRST;
        turned.turn(Vec2::new(20.0, 0.0));
        assert_eq!(first_wanted(turned, true), turned);
    }

    #[test]
    fn the_tour_stays_where_the_room_has_all_its_parts() {
        // `SEES` in `tools/room3d/unwrap.py`, in cm.
        let (low, high) = (Vec3::new(-170.0, 3.0, -115.0), Vec3::new(170.0, 125.0, 175.0));
        for i in 0..500 {
            for mouse in [Vec2::NEG_ONE, Vec2::ZERO, Vec2::ONE] {
                let at = shifted(tour_view(i as f32), mouse).translation;
                assert_eq!(at, at.clamp(low, high));
            }
        }
    }

    #[test]
    fn a_low_or_high_item_fills_the_picture() {
        let tan = Vec2::new(0.35, 0.2);
        for size in [Vec3::new(9.0, 7.0, 2.0), Vec3::new(3.0, 14.0, 3.0), Vec3::splat(20.0)] {
            let distance = fill_distance(size, tan);
            let share = size.xy() / 2.0 / (distance * tan);
            assert!((0.5..0.95).contains(&share.max_element()), "{size}: {share}");
        }
    }

    #[test]
    fn the_zoom_has_limits() {
        let mut view = FIRST;
        view.zoom(1000.0);
        assert_eq!(view.zoom, ZOOM.0);
        view.zoom(-1000.0);
        assert_eq!(view.zoom, ZOOM.1);
    }

    #[test]
    fn the_first_picture_does_not_jump() {
        let camera = Transform::from_xyz(3.0, 12.0, 8.0).looking_at(Vec3::X, Vec3::Y);
        let (now, at) = start(&camera, Vec3::X);
        let turn = Quat::from_euler(EulerRot::YXZ, now.x, -now.y, 0.0);
        assert!((at + turn * Vec3::Z * now.z).distance(camera.translation) < 1e-3);
        assert!(turn.angle_between(camera.rotation) < 1e-3);
    }
}
