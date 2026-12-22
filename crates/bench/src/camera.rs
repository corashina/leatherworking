//! The right button turns the camera. The wheel zooms to the pointer.

use std::f32::consts::FRAC_PI_4;

use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;
use bevy::window::WindowEvent;
use leather_core::Point;
use leather_core::ecs::{BenchCamera, MM_TO_WORLD, Work, to_world};

use crate::{LEATHER_TOP_MM, ease, screen_to_leather};

/// The nearest view shows this much leather from left to right.
const NEAREST_WIDTH_CM: f32 = 5.0;
const FARTHEST_CM: f32 = 20.0;
/// The lowest and highest angle above the bench. The lowest keeps the camera above the bench.
const PITCH: std::ops::RangeInclusive<f32> = 0.17..=1.55;
const TURN_RAD_PER_PIXEL: f32 = 0.005;
const ZOOM_PER_LINE: f32 = 0.15;
/// A browser gives about this many pixels for one line of the wheel.
const PIXELS_PER_LINE: f32 = 100.0;
const EASE_RATE: f32 = 12.0;

/// The camera looks at `focus` on the top of the leather.
#[derive(Clone, Copy)]
struct View {
    focus: Point,
    yaw: f32,
    pitch: f32,
    distance_cm: f32,
}

impl View {
    /// The view that a camera has now, so the picture does not move at the start.
    fn of(camera: &Transform) -> Self {
        let forward = camera.forward();
        let top = LEATHER_TOP_MM * MM_TO_WORLD;
        let distance_cm = ((top - camera.translation.y) / forward.y).clamp(1.0, FARTHEST_CM);
        let (yaw, pitch, _) = camera.rotation.to_euler(EulerRot::YXZ);
        let focus = leather_core::ecs::from_world(camera.translation + *forward * distance_cm);
        Self { focus, yaw, pitch: -pitch, distance_cm }
    }

    fn transform(&self) -> Transform {
        let rotation = Quat::from_euler(EulerRot::YXZ, self.yaw, -self.pitch, 0.0);
        let back = rotation * Vec3::Z * self.distance_cm;
        Transform::from_translation(to_world(self.focus, LEATHER_TOP_MM) + back)
            .with_rotation(rotation)
    }

    fn turn(&mut self, pixels: Vec2) {
        if pixels.is_finite() {
            self.yaw -= pixels.x * TURN_RAD_PER_PIXEL;
            self.pitch += pixels.y * TURN_RAD_PER_PIXEL;
        }
    }

    /// `below` is the place below the pointer. It stays there.
    fn zoom(&mut self, lines: f32, below: Option<Point>, nearest_cm: f32) {
        if !lines.is_finite() {
            return;
        }
        let before = self.distance_cm;
        self.distance_cm = (before * (-lines * ZOOM_PER_LINE).exp()).clamp(nearest_cm, FARTHEST_CM);
        if let Some(below) = below {
            self.focus = below.lerp(self.focus, self.distance_cm / before);
        }
    }

    /// `half_size` is half of the piece, in mm. A far view shows the full piece in the centre.
    fn limit(&mut self, nearest_cm: f32, half_size: Vec2) {
        self.distance_cm = self.distance_cm.clamp(nearest_cm, FARTHEST_CM);
        self.pitch = self.pitch.clamp(*PITCH.start(), *PITCH.end());
        let reach = half_size * (1.0 - self.distance_cm / FARTHEST_CM);
        self.focus.x = self.focus.x.clamp(-reach.x, reach.x);
        self.focus.y = self.focus.y.clamp(-reach.y, reach.y);
    }

    fn ease_to(&mut self, goal: &View, part: f32) {
        self.focus = self.focus.lerp(goal.focus, part);
        self.yaw += (goal.yaw - self.yaw) * part;
        self.pitch += (goal.pitch - self.pitch) * part;
        self.distance_cm += (goal.distance_cm - self.distance_cm) * part;
    }
}

/// What the camera does and where it goes.
#[derive(Default)]
pub struct Rig {
    /// The view now and the view that the player wants.
    views: Option<(View, View)>,
    cursor: Option<Vec2>,
    turning: bool,
    tool_works: bool,
}

pub fn move_camera(
    mut events: MessageReader<WindowEvent>,
    mut rig: Local<Rig>,
    time: Res<Time>,
    work: Res<Work>,
    camera: Single<(&Camera, &Projection, &mut Transform), With<BenchCamera>>,
) {
    let (camera, projection, mut transform) = camera.into_inner();
    let Rig { views, cursor, turning, tool_works } = &mut *rig;
    let (now, goal) = views.get_or_insert_with(|| (View::of(&transform), View::of(&transform)));
    let nearest_cm = nearest_distance(camera, projection);
    let half_size =
        work.0.spec.outline.iter().fold(Vec2::ZERO, |size, p| size.max(Vec2::new(p.x, p.y).abs()));

    for event in events.read() {
        match event {
            WindowEvent::CursorMoved(moved) => {
                if *turning && let Some(before) = *cursor {
                    goal.turn(moved.position - before);
                    goal.limit(nearest_cm, half_size);
                }
                *cursor = moved.position.is_finite().then_some(moved.position);
            }
            WindowEvent::MouseWheel(wheel) if !*tool_works => {
                let below = cursor.and_then(|c| screen_to_leather(camera, &transform, c));
                goal.zoom(wheel_lines(wheel), below, nearest_cm);
                goal.limit(nearest_cm, half_size);
            }
            WindowEvent::MouseButtonInput(input) => match input.button {
                MouseButton::Right => *turning = input.state.is_pressed() && !*tool_works,
                // The leather must not move below a tool that works.
                MouseButton::Left => {
                    *tool_works = input.state.is_pressed() && !*turning;
                    if *tool_works {
                        *goal = *now;
                    }
                }
                _ => {}
            },
            WindowEvent::WindowFocused(focus) if !focus.focused => {
                (*turning, *tool_works) = (false, false);
            }
            _ => {}
        }
    }
    // A new window size changes the nearest distance.
    goal.distance_cm = goal.distance_cm.max(nearest_cm);
    now.ease_to(goal, ease(EASE_RATE, time.delta_secs()));
    transform.set_if_neq(now.transform());
}

/// The distance at which the picture is `NEAREST_WIDTH_CM` wide.
fn nearest_distance(camera: &Camera, projection: &Projection) -> f32 {
    let fov = if let Projection::Perspective(p) = projection { p.fov } else { FRAC_PI_4 };
    let aspect = camera
        .logical_viewport_size()
        .filter(|size| size.min_element() > 0.0)
        .map_or(16.0 / 9.0, |size| size.x / size.y);
    (NEAREST_WIDTH_CM / (2.0 * (fov / 2.0).tan() * aspect)).min(FARTHEST_CM)
}

fn wheel_lines(wheel: &MouseWheel) -> f32 {
    match wheel.unit {
        MouseScrollUnit::Line => wheel.y,
        MouseScrollUnit::Pixel => wheel.y / PIXELS_PER_LINE,
    }
}
