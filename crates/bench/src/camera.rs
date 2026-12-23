//! The right button turns the camera. The wheel zooms to the pointer.
//! A new step or a new piece gets a new view that shows its work. On large work, the view shows the
//! next place. When the next place is not in the picture, the view goes to it.

use std::f32::consts::FRAC_PI_4;

use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::prelude::*;
use bevy::window::WindowEvent;
use craft::{HitTarget, Target};
use leather_core::Point;
use leather_core::ecs::{BenchCamera, MM_TO_WORLD, to_world};

use crate::goal::{CurrentGoal, Goal};
use crate::{Ui, ease, screen_to_leather};

/// The nearest view shows this much leather from left to right.
const NEAREST_WIDTH_CM: f32 = 5.0;
/// The farthest view, for a small piece. For a large piece, it is `FAR_PART` of the full view.
const FARTHEST_CM: f32 = 20.0;
const FAR_PART: f32 = 1.3;
/// The angle of a new view.
const NEW_PITCH: f32 = 0.98;
/// A new view shows this much leather around the work, and not less than `LEAST_HALF_MM`.
const SPACE_MM: f32 = 10.0;
const LEAST_HALF_MM: Vec2 = Vec2::new(40.0, 25.0);
/// A new view for exact work shows not more than this much leather from left to right.
const EXACT_WIDTH_CM: f32 = 40.0;
/// The next place must be in this part of the picture.
const SEEN_PART: f32 = 0.97;
/// How far the work can continue before it leaves the picture: a part of half the picture.
const AHEAD_PART: f32 = 0.5;
/// The lowest and highest angle above the bench. The lowest keeps the camera above the bench.
const PITCH: std::ops::RangeInclusive<f32> = 0.17..=1.55;
const TURN_RAD_PER_PIXEL: f32 = 0.005;
const ZOOM_PER_LINE: f32 = 0.15;
/// A browser gives about this many pixels for one line of the wheel.
const PIXELS_PER_LINE: f32 = 100.0;
const EASE_RATE: f32 = 12.0;
/// The panel with the designs hides this part of the picture's width, at the left.
const DESIGNS_PART: f32 = 0.4;

/// The camera looks at `focus` on the top of the leather.
#[derive(Clone, Copy)]
struct View {
    focus: Point,
    yaw: f32,
    pitch: f32,
    distance_cm: f32,
    /// The height of the leather's top.
    top_mm: f32,
}

impl View {
    /// The view that a camera has now, so the picture does not move at the start.
    fn of(camera: &Transform, top_mm: f32) -> Self {
        let forward = camera.forward();
        let top = top_mm * MM_TO_WORLD;
        let distance_cm = ((top - camera.translation.y) / forward.y).clamp(1.0, FARTHEST_CM);
        let (yaw, pitch, _) = camera.rotation.to_euler(EulerRot::YXZ);
        let focus = leather_core::ecs::from_world(camera.translation + *forward * distance_cm);
        Self { focus, yaw, pitch: -pitch, distance_cm, top_mm }
    }

    /// Shows all of an area. `lens` is from `lens`.
    fn show((low, high): (Vec2, Vec2), top_mm: f32, lens: Vec2) -> Self {
        let middle = (low + high) / 2.0;
        let half = ((high - low) / 2.0 + SPACE_MM).max(LEAST_HALF_MM) * MM_TO_WORLD;
        // The near side of the area is nearer to the camera than its centre.
        let nearer = half.y * NEW_PITCH.cos();
        let distance_cm = (half.x / lens.x).max(half.y * NEW_PITCH.sin() / lens.y) + nearer;
        let focus = Point { x: middle.x, y: middle.y };
        Self { focus, yaw: 0.0, pitch: NEW_PITCH, distance_cm, top_mm }
    }

    /// Puts the centre of a new view in the part of the picture that has no panel.
    fn go_beside_the_designs(&mut self, lens: Vec2) {
        self.distance_cm /= 1.0 - DESIGNS_PART;
        self.focus.x -= DESIGNS_PART * lens.x * self.distance_cm / MM_TO_WORLD;
    }

    /// True when a place is in the picture, and not at its edge.
    fn sees(&self, place: Point, lens: Vec2) -> bool {
        let camera = self.transform();
        let at = camera.rotation.inverse() * (to_world(place, self.top_mm) - camera.translation);
        at.z < 0.0 && (at.truncate() / -at.z / lens).abs().max_element() <= SEEN_PART
    }

    /// Goes to the next place. Most of the picture shows the leather after that place.
    fn go_to(&mut self, next: &HitTarget, lens: Vec2) {
        let half_mm = lens * self.distance_cm / Vec2::new(1.0, self.pitch.sin()) / MM_TO_WORLD;
        let (sin, cos) = (next.angle_rad - self.yaw).sin_cos();
        let ahead_mm = AHEAD_PART / (Vec2::new(cos, sin) / half_mm).abs().max_element();
        let (sin, cos) = next.angle_rad.sin_cos();
        self.focus = Point { x: next.at.x + cos * ahead_mm, y: next.at.y + sin * ahead_mm };
    }

    fn transform(&self) -> Transform {
        let rotation = Quat::from_euler(EulerRot::YXZ, self.yaw, -self.pitch, 0.0);
        let back = rotation * Vec3::Z * self.distance_cm;
        Transform::from_translation(to_world(self.focus, self.top_mm) + back)
            .with_rotation(rotation)
    }

    fn turn(&mut self, pixels: Vec2) {
        if pixels.is_finite() {
            self.yaw -= pixels.x * TURN_RAD_PER_PIXEL;
            self.pitch += pixels.y * TURN_RAD_PER_PIXEL;
        }
    }

    /// `below` is the place below the pointer. It stays there.
    fn zoom(&mut self, lines: f32, below: Option<Point>, limits: &Limits) {
        if !lines.is_finite() {
            return;
        }
        let before = self.distance_cm;
        self.distance_cm =
            (before * (-lines * ZOOM_PER_LINE).exp()).clamp(limits.nearest_cm, limits.farthest_cm);
        if let Some(below) = below {
            self.focus = below.lerp(self.focus, self.distance_cm / before);
        }
    }

    /// A far view shows the full piece in the centre.
    fn limit(&mut self, limits: &Limits) {
        self.distance_cm = self.distance_cm.clamp(limits.nearest_cm, limits.farthest_cm);
        self.pitch = self.pitch.clamp(*PITCH.start(), *PITCH.end());
        let reach = limits.half_size * (1.0 - self.distance_cm / limits.farthest_cm);
        self.focus.x = self.focus.x.clamp(-reach.x, reach.x);
        self.focus.y = self.focus.y.clamp(-reach.y, reach.y);
    }

    fn ease_to(&mut self, goal: &View, part: f32) {
        self.focus = self.focus.lerp(goal.focus, part);
        self.yaw += (goal.yaw - self.yaw) * part;
        self.pitch += (goal.pitch - self.pitch) * part;
        self.distance_cm += (goal.distance_cm - self.distance_cm) * part;
        self.top_mm += (goal.top_mm - self.top_mm) * part;
    }
}

/// How far the player can move the camera.
struct Limits {
    nearest_cm: f32,
    farthest_cm: f32,
    /// Half of the piece or the sheet, in mm.
    half_size: Vec2,
}

impl Limits {
    fn new(goal: &Goal, lens: Vec2) -> Self {
        let (low, high) = goal.full_area();
        let full_cm = View::show((low, high), goal.top_mm, lens).distance_cm;
        let farthest_cm = FARTHEST_CM.max(FAR_PART * full_cm);
        let nearest_cm = (NEAREST_WIDTH_CM / (2.0 * lens.x)).min(farthest_cm);
        Self { nearest_cm, farthest_cm, half_size: low.abs().max(high.abs()) }
    }
}

/// What the camera does and where it goes.
#[derive(Default)]
pub struct Rig {
    /// The view now and the view that the player wants.
    views: Option<(View, View)>,
    /// `Goal::view` of the last new view.
    shown: Option<(String, String, Option<String>)>,
    /// The next place of the work in the last frame.
    next: Option<HitTarget>,
    cursor: Option<Vec2>,
    turning: bool,
    tool_works: bool,
}

pub fn move_camera(
    mut events: MessageReader<WindowEvent>,
    mut rig: Local<Rig>,
    time: Res<Time>,
    goal: Res<CurrentGoal>,
    ui: Ui,
    camera: Single<(&Camera, &Projection, &mut Transform), With<BenchCamera>>,
) {
    let (camera, projection, mut transform) = camera.into_inner();
    let Some(step) = &goal.0 else {
        // The camera can move for other reasons now, so forget its view.
        events.clear();
        *rig = Rig { cursor: rig.cursor, ..default() };
        return;
    };
    let Rig { views, shown, next, cursor, turning, tool_works } = &mut *rig;
    let (now, goal) = views.get_or_insert_with(|| {
        let view = View::of(&transform, step.top_mm);
        (view, view)
    });
    let lens = lens(camera, projection);
    let limits = Limits::new(step, lens);

    for event in events.read() {
        match event {
            WindowEvent::CursorMoved(moved) => {
                if *turning && let Some(before) = *cursor {
                    goal.turn(moved.position - before);
                    goal.limit(&limits);
                }
                *cursor = moved.position.is_finite().then_some(moved.position);
            }
            WindowEvent::MouseWheel(wheel) if !*tool_works && ui.takes_mouse() => {
                let below =
                    cursor.and_then(|c| screen_to_leather(camera, &transform, c, step.top_mm));
                goal.zoom(wheel_lines(wheel), below, &limits);
                goal.limit(&limits);
            }
            WindowEvent::MouseButtonInput(input) => {
                let pressed = input.state.is_pressed() && ui.takes_mouse();
                match input.button {
                    MouseButton::Right => *turning = pressed && !*tool_works,
                    // The leather must not move below a tool that works.
                    MouseButton::Left => *tool_works = pressed && !*turning,
                    _ => {}
                }
            }
            WindowEvent::WindowFocused(focus) if !focus.focused => {
                (*turning, *tool_works) = (false, false);
            }
            _ => {}
        }
    }
    if *tool_works {
        return;
    }
    if shown.as_ref() != Some(&step.view) {
        *shown = Some(step.view.clone());
        *goal = View::show(step.work_area(), step.top_mm, lens);
        if matches!(step.target, Target::Design { .. }) {
            goal.go_beside_the_designs(lens);
        }
        next.clone_from(&step.next);
        // A brush and a press are wide, so they can work in a far view.
        let exact_cm = EXACT_WIDTH_CM / (2.0 * lens.x);
        if let Some(next) = next
            && goal.distance_cm > exact_cm
        {
            goal.distance_cm = exact_cm;
            goal.go_to(next, lens);
            goal.limit(&limits);
        }
    }
    // The player can look at other places. The view goes back only when the work continues.
    if *next != step.next {
        next.clone_from(&step.next);
        if let Some(next) = next
            && !goal.sees(next.at, lens)
        {
            goal.go_to(next, lens);
            goal.limit(&limits);
        }
    }
    // A new window size changes the nearest distance.
    goal.distance_cm = goal.distance_cm.max(limits.nearest_cm);
    let part = if ui.is_still() { 1.0 } else { ease(EASE_RATE, time.delta_secs()) };
    now.ease_to(goal, part);
    transform.set_if_neq(now.transform());
}

/// Half of the picture's width and height at a distance of 1.
fn lens(camera: &Camera, projection: &Projection) -> Vec2 {
    let fov = if let Projection::Perspective(p) = projection { p.fov } else { FRAC_PI_4 };
    let aspect = camera
        .logical_viewport_size()
        .filter(|size| size.min_element() > 0.0)
        .map_or(16.0 / 9.0, |size| size.x / size.y);
    let tan = (fov / 2.0).tan();
    Vec2::new(tan * aspect, tan)
}

pub fn wheel_lines(wheel: &MouseWheel) -> f32 {
    match wheel.unit {
        MouseScrollUnit::Line => wheel.y,
        MouseScrollUnit::Pixel => wheel.y / PIXELS_PER_LINE,
    }
}
