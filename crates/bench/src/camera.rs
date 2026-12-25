//! W, A, S, D and the arrow keys move the view. The middle button moves it also, and so does the left
//! button away from the work. The right button turns it. The wheel zooms to the pointer.
//! A new step or a new piece gets a new view that shows its work. On large work, the view shows the
//! next place. When the next place is not in the picture, the view goes to it.
//! The work goes in the free part of the window. The parts of the bench screen do not cover it.

use std::f32::consts::FRAC_PI_4;

use bevy::input::mouse::{MouseScrollUnit, MouseWheel};
use bevy::input_focus::InputFocus;
use bevy::prelude::*;
use bevy::window::WindowEvent;
use craft::{HitTarget, Target};
use leather_core::Point;
use leather_core::ecs::{BenchCamera, MM_TO_WORLD, to_world};

use crate::goal::{CurrentGoal, Goal};
use crate::tool::Hand;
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
const SEEN_PART: f32 = 0.9;
/// How far the work can continue before it leaves the frame: a part of half the frame.
const AHEAD_PART: f32 = 0.5;
/// The lowest and highest angle above the bench. The lowest keeps the camera above the bench.
const PITCH: std::ops::RangeInclusive<f32> = 0.17..=1.55;
const TURN_RAD_PER_PIXEL: f32 = 0.005;
const ZOOM_PER_LINE: f32 = 0.15;
/// A browser gives about this many pixels for one line of the wheel.
const PIXELS_PER_LINE: f32 = 100.0;
const EASE_RATE: f32 = 12.0;
/// The keys move the view by this part of the picture's width in one second.
const KEY_MOVE: f32 = 0.7;
/// The same while the tool works, so the player can follow the line.
const KEY_MOVE_AT_WORK: f32 = 0.25;
const KEY_TURN_RAD: f32 = 1.4;
const KEY_ZOOM_LINES: f32 = 9.0;
/// The close-up of the key C shows this much leather from left to right, or half of a small piece.
const CLOSE_WIDTH_CM: f32 = 12.0;
/// The view is on the full piece when it is not nearer than this part of the full distance.
const FULL_PART: f32 = 0.8;
/// How far the centre of the view can go over the edge of the piece.
const BESIDE_MM: f32 = 10.0;
/// In a low view, the leather in a high frame is far away. Its depth is not more than this.
const DEEPEST: f32 = 3.0;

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

    /// Shows all of an area in the free frame. `lens` is from `lens`, and `free` from `free_frame`.
    fn show((low, high): (Vec2, Vec2), top_mm: f32, lens: Vec2, free: Rect) -> Self {
        let middle = (low + high) / 2.0;
        let half = ((high - low) / 2.0 + SPACE_MM).max(LEAST_HALF_MM) * MM_TO_WORLD;
        let focus = Point { x: middle.x, y: middle.y };
        let mut view = Self { focus, yaw: 0.0, pitch: NEW_PITCH, distance_cm: 1.0, top_mm };
        view.distance_cm = view.distance_for(half, free, lens);
        view.put(focus, free.center(), lens);
        view
    }

    /// The distance that shows an area in a frame, with the centre of the area in the centre of
    /// the frame. `half` is half of the area's size, in cm.
    fn distance_for(&self, half: Vec2, frame: Rect, lens: Vec2) -> f32 {
        let depth = self.depth(frame.center(), lens);
        let (sin, cos) = self.pitch.sin_cos();
        let corners = [(-1.0, -1.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 1.0)];
        let distances = corners.into_iter().map(|(right, up)| {
            // From the centre of the area to its corner, in the space of the camera.
            let (x, y) = (half.x * right, half.y * up);
            let (at, back) = (Vec2::new(x, y * sin), -y * cos);
            let high = at + frame.max * lens * back;
            let low = -at - frame.min * lens * back;
            (high.max(low) / (frame.half_size() * lens * depth)).max_element()
        });
        distances.fold(0.0, f32::max)
    }

    /// The distance of the leather at a place of the picture, for a view with the distance 1.
    fn depth(&self, at: Vec2, lens: Vec2) -> f32 {
        let depth = 1.0 / (1.0 - at.y * lens.y / self.pitch.tan());
        if depth > 0.0 { depth.min(DEEPEST) } else { DEEPEST }
    }

    /// From the focus to the leather at a place of the picture, in mm.
    fn offset(&self, at: Vec2, lens: Vec2) -> Vec2 {
        let depth = self.depth(at, lens);
        let right = at.x * lens.x * depth;
        // The leather is flat, so the depth also tells how far the place is.
        let up = (depth - 1.0) / self.pitch.cos();
        Vec2::from_angle(self.yaw).rotate(Vec2::new(right, up)) * self.distance_cm / MM_TO_WORLD
    }

    /// Moves the view until a place on the leather is at a place of the picture.
    fn put(&mut self, place: Point, at: Vec2, lens: Vec2) {
        let offset = self.offset(at, lens);
        self.focus = Point { x: place.x - offset.x, y: place.y - offset.y };
    }

    /// Where the picture shows a place. `None` behind the camera.
    fn on_picture(&self, place: Point, lens: Vec2) -> Option<Vec2> {
        let camera = self.transform();
        let at = camera.rotation.inverse() * (to_world(place, self.top_mm) - camera.translation);
        (at.z < 0.0).then(|| at.truncate() / -at.z / lens)
    }

    /// True when a place is in the picture, not at its edge and not behind a sheet.
    fn sees(&self, place: Point, lens: Vec2, free: Rect) -> bool {
        self.on_picture(place, lens)
            .is_some_and(|at| at.abs().max_element() <= SEEN_PART && free.contains(at))
    }

    /// True when the next place is in the picture, and also the start of the line after it.
    fn shows(&self, step: &Goal, next: &HitTarget, lens: Vec2, free: Rect) -> bool {
        /// The player must see this part of the line, and on large work this part of the picture.
        const LINE_MM: f32 = 12.0;
        const LINE_PART: f32 = 0.1;
        let line_mm = LINE_MM.max(LINE_PART * 2.0 * lens.x * self.distance_cm / MM_TO_WORLD);
        let ahead = || {
            let (sin, cos) = next.angle_rad.sin_cos();
            let (low, high) = step.work_area();
            let ahead = Vec2::new(next.at.x + cos * line_mm, next.at.y + sin * line_mm);
            let ahead = ahead.clamp(low, high);
            Point { x: ahead.x, y: ahead.y }
        };
        let is_line = matches!(step.target, Target::Paths(_));
        self.sees(next.at, lens, free) && (!is_line || self.sees(ahead(), lens, free))
    }

    /// True when a part of an area is not in the free frame.
    fn hides(&self, (low, high): (Vec2, Vec2), lens: Vec2, free: Rect) -> bool {
        const PARTS: u8 = 8;
        let part = |i: u8| f32::from(i) / f32::from(PARTS);
        (0..=PARTS).flat_map(|x| (0..=PARTS).map(move |y| Vec2::new(part(x), part(y)))).any(|p| {
            let place = low + (high - low) * p;
            self.on_picture(Point { x: place.x, y: place.y }, lens)
                .is_some_and(|at| !free.contains(at))
        })
    }

    /// Goes to the next place. Most of the free frame shows the leather after that place.
    fn go_to(&mut self, next: &HitTarget, lens: Vec2, free: Rect) {
        let half_mm = free.half_size() * lens * self.distance_cm
            / Vec2::new(1.0, self.pitch.sin())
            / MM_TO_WORLD;
        let (sin, cos) = (next.angle_rad - self.yaw).sin_cos();
        let ahead_mm = AHEAD_PART / (Vec2::new(cos, sin) / half_mm).abs().max_element();
        let (sin, cos) = next.angle_rad.sin_cos();
        let ahead = Point { x: next.at.x + cos * ahead_mm, y: next.at.y + sin * ahead_mm };
        self.put(ahead, free.center(), lens);
    }

    /// Moves a view of the next place until the free frame shows the work and not the table beside
    /// it. The next place stays in the frame.
    fn stay_on(&mut self, (low, high): (Vec2, Vec2), next: Point, lens: Vec2, free: Rect) {
        let mut best = *self;
        let centre = self.offset(free.center(), lens);
        let centre = Vec2::new(self.focus.x, self.focus.y) + centre;
        let half_mm = free.half_size() * lens * self.distance_cm
            / Vec2::new(1.0, self.pitch.sin())
            / MM_TO_WORLD;
        // A turned view shows more in one direction and less in the other.
        let (sin, cos) = self.yaw.sin_cos();
        let half_mm = Vec2::new(
            (half_mm.x * cos).abs() + (half_mm.y * sin).abs(),
            (half_mm.x * sin).abs() + (half_mm.y * cos).abs(),
        );
        let middle = (low + high) / 2.0;
        let reach = ((high - low) / 2.0 + SPACE_MM - half_mm).max(Vec2::ZERO);
        let on_work = centre.clamp(middle - reach, middle + reach);
        // The near part of the leather looks larger, so the calculated place can be too far away.
        for part in [1.0, 0.75, 0.5, 0.25] {
            let place = centre.lerp(on_work, part);
            best.put(Point { x: place.x, y: place.y }, free.center(), lens);
            if best.sees(next, lens, free) {
                *self = best;
                return;
            }
        }
    }

    fn transform(&self) -> Transform {
        let rotation = Quat::from_euler(EulerRot::YXZ, self.yaw, -self.pitch, 0.0);
        let back = rotation * Vec3::Z * self.distance_cm;
        Transform::from_translation(to_world(self.focus, self.top_mm) + back)
            .with_rotation(rotation)
    }

    /// Moves the view in the direction of the picture: `right` and `up` in cm.
    fn shift(&mut self, right: f32, up: f32) {
        let (sin, cos) = self.yaw.sin_cos();
        self.focus.x += (right * cos - up * sin) / MM_TO_WORLD;
        self.focus.y += (right * sin + up * cos) / MM_TO_WORLD;
    }

    /// The place below the mouse goes with the mouse.
    fn drag(&mut self, camera: &Camera, from: Vec2, to: Vec2) {
        let transform = self.transform();
        let below = |at| screen_to_leather(camera, &transform, at, self.top_mm);
        if let (Some(from), Some(to)) = (below(from), below(to)) {
            self.focus.x += from.x - to.x;
            self.focus.y += from.y - to.y;
        }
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

    /// The view can go to all edges of the piece, so the piece does not leave the picture.
    fn limit(&mut self, limits: &Limits) {
        self.distance_cm = self.distance_cm.clamp(limits.nearest_cm, limits.farthest_cm);
        self.pitch = self.pitch.clamp(*PITCH.start(), *PITCH.end());
        let reach = limits.half_size + BESIDE_MM;
        // The centre of the free frame can show the same places as the centre of the picture.
        let offset = self.offset(limits.free.center(), limits.lens);
        let (low, high) = ((-reach).min(-reach - offset), reach.max(reach - offset));
        self.focus.x = self.focus.x.clamp(low.x, high.x);
        self.focus.y = self.focus.y.clamp(low.y, high.y);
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
    /// This distance shows the full piece.
    full_cm: f32,
    /// Half of the piece or the sheet, in mm.
    half_size: Vec2,
    lens: Vec2,
    free: Rect,
}

impl Limits {
    fn new(goal: &Goal, lens: Vec2, free: Rect) -> Self {
        let (low, high) = goal.full_area();
        let full_cm = View::show((low, high), goal.top_mm, lens, free).distance_cm;
        let farthest_cm = FARTHEST_CM.max(FAR_PART * full_cm);
        let nearest_cm = (NEAREST_WIDTH_CM / (2.0 * lens.x)).min(farthest_cm);
        let half_size = low.abs().max(high.abs());
        Self { nearest_cm, farthest_cm, full_cm, half_size, lens, free }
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
    moving: bool,
    left_down: bool,
    /// The free frame of the last frame with an active bench.
    free: Option<Rect>,
    /// The player has not moved the new view and has not worked in it.
    is_new: bool,
    /// The free frame of the last new view.
    shown_free: Option<Rect>,
}

/// What the player wants from the view with the keys.
struct Keys {
    /// Right and up, -1..=1.
    way: Vec2,
    turns: bool,
    zoom: f32,
}

impl Keys {
    fn read(keys: &ButtonInput<KeyCode>) -> Self {
        use KeyCode::*;
        let on = |list: [KeyCode; 2]| f32::from(u8::from(keys.any_pressed(list)));
        let way = Vec2::new(
            on([KeyD, ArrowRight]) - on([KeyA, ArrowLeft]),
            on([KeyW, ArrowUp]) - on([KeyS, ArrowDown]),
        );
        Self {
            way: way.normalize_or_zero(),
            turns: keys.any_pressed([ShiftLeft, ShiftRight]),
            zoom: on([Equal, NumpadAdd]) - on([Minus, NumpadSubtract]),
        }
    }

    fn move_view(&self, view: &mut View, speed: f32, lens: Vec2, seconds: f32, limits: &Limits) {
        if self.turns {
            // The same as a mouse that goes in this direction.
            let pixels = Vec2::new(self.way.x, -self.way.y) * KEY_TURN_RAD / TURN_RAD_PER_PIXEL;
            view.turn(pixels * seconds);
        } else {
            let way = self.way * speed * seconds * 2.0 * lens.x * view.distance_cm;
            view.shift(way.x, way.y);
        }
        view.zoom(self.zoom * KEY_ZOOM_LINES * seconds, None, limits);
        view.limit(limits);
    }

    fn any(&self) -> bool {
        self.way != Vec2::ZERO || self.zoom != 0.0
    }
}

#[allow(clippy::too_many_arguments)]
pub fn move_camera(
    mut events: MessageReader<WindowEvent>,
    mut rig: Local<Rig>,
    time: Res<Time>,
    goal: Res<CurrentGoal>,
    ui: Ui,
    hand: Res<Hand>,
    keys: Res<ButtonInput<KeyCode>>,
    focus: Option<Res<InputFocus>>,
    windows: Query<(), With<Window>>,
    camera: Single<(&Camera, &Projection, &mut Transform), With<BenchCamera>>,
) {
    let (camera, projection, mut transform) = camera.into_inner();
    let Some(step) = &goal.0 else {
        // The camera can move for other reasons now, so forget its view.
        events.clear();
        *rig = Rig { cursor: rig.cursor, ..default() };
        return;
    };
    let Rig { views, shown, next, cursor, turning, moving, left_down, free, is_new, shown_free } =
        &mut *rig;
    let active = ui.bench_is_active();
    // A menu is in front of the bench only for a short time.
    if active || free.is_none() {
        *free = Some(free_frame(ui.free.as_ref().map(|free| free.0), camera));
    }
    let free = free.expect("it is there from the first frame");
    // The leather must not move with the mouse below a tool that works.
    let tool_works = *left_down && !hand.grabs;
    let (now, goal) = views.get_or_insert_with(|| {
        let view = View::of(&transform, step.top_mm);
        (view, view)
    });
    let lens = lens(camera, projection);
    let limits = Limits::new(step, lens, free);

    for event in events.read() {
        match event {
            WindowEvent::CursorMoved(moved) => {
                let at = moved.position.is_finite().then_some(moved.position);
                if let (Some(before), Some(at)) = (*cursor, at) {
                    if *turning {
                        goal.turn(at - before);
                    } else if *moving || *left_down && hand.grabs {
                        goal.drag(camera, before, at);
                    }
                    goal.limit(&limits);
                    *is_new &= !(*turning || *moving || *left_down);
                }
                *cursor = at;
            }
            WindowEvent::MouseWheel(wheel) if !tool_works && ui.takes_mouse() => {
                let below =
                    cursor.and_then(|c| screen_to_leather(camera, &transform, c, step.top_mm));
                goal.zoom(wheel_lines(wheel), below, &limits);
                goal.limit(&limits);
                *is_new = false;
            }
            WindowEvent::MouseButtonInput(input) => {
                let pressed = input.state.is_pressed() && ui.takes_mouse();
                match input.button {
                    MouseButton::Right => *turning = pressed && !tool_works,
                    MouseButton::Middle => *moving = pressed && !tool_works,
                    MouseButton::Left => *left_down = pressed && !*turning,
                    _ => {}
                }
            }
            WindowEvent::WindowFocused(focus) if !focus.focused => {
                (*turning, *moving, *left_down) = (false, false, false);
            }
            _ => {}
        }
    }
    let seconds = time.delta_secs();
    let wants = Keys::read(&keys);
    if *left_down && !hand.grabs {
        *is_new = false;
        // A line or an edge can be longer than the picture. The keys move the leather below the tool.
        let moves = matches!(
            step.target,
            Target::Paths(_)
                | Target::Edge(_)
                | Target::Area { .. }
                | Target::Ground { .. }
                | Target::PressArea { .. }
        );
        if active && moves && wants.way != Vec2::ZERO && !wants.turns {
            let slow = Keys { zoom: 0.0, ..wants };
            slow.move_view(now, KEY_MOVE_AT_WORK, lens, seconds, &limits);
            *goal = *now;
            transform.set_if_neq(now.transform());
        }
        return;
    }
    if active && wants.any() {
        wants.move_view(goal, KEY_MOVE, lens, seconds, &limits);
        *is_new = false;
    }
    // Space on a button of the interface is for that button.
    let on_button = focus.and_then(|f| f.get()).is_some_and(|entity| !windows.contains(entity));
    if active && !on_button && keys.just_pressed(KeyCode::Space) {
        match &step.place() {
            // The player keeps the distance. When the work is in the picture, the usual view comes.
            Some(next) if !goal.shows(step, next, lens, free) => {
                goal.go_to(next, lens, free);
                goal.stay_on(step.work_area(), next.at, lens, free);
            }
            _ => *shown = None,
        }
        goal.limit(&limits);
    }
    if active && keys.just_pressed(KeyCode::KeyC) {
        if goal.distance_cm < FULL_PART * limits.full_cm {
            *goal = View::show(step.full_area(), step.top_mm, lens, free);
        } else {
            let below = cursor.and_then(|c| screen_to_leather(camera, &transform, c, step.top_mm));
            // The mouse can be on the table or on a different piece.
            let below = below
                .filter(|p| Vec2::new(p.x, p.y).abs().cmple(limits.half_size + BESIDE_MM).all());
            let next = step.place().map(|next| next.at);
            goal.distance_cm = (CLOSE_WIDTH_CM / (2.0 * lens.x)).min(limits.full_cm / 2.0);
            if let Some(place) = below.or(next) {
                goal.put(place, free.center(), lens);
            }
        }
        goal.limit(&limits);
        *is_new = false;
    }
    // The sheets of a new step get their size after the step starts.
    let is_hidden = *is_new && goal.hides(step.work_area(), lens, free);
    if shown.as_ref() != Some(&step.view) || is_hidden && *shown_free != Some(free) {
        *shown = Some(step.view.clone());
        *is_new = true;
        *shown_free = Some(free);
        *goal = View::show(step.work_area(), step.top_mm, lens, free);
        *next = step.place();
        // A brush and a press are wide, so they can work in a far view.
        let exact_cm = EXACT_WIDTH_CM / (2.0 * lens.x);
        if let Some(next) = &step.next
            && goal.distance_cm > exact_cm
        {
            goal.distance_cm = exact_cm;
            goal.go_to(next, lens, free);
            goal.stay_on(step.work_area(), next.at, lens, free);
            goal.limit(&limits);
        }
    }
    // The player can look at other places. The view goes back only when the work continues.
    let place = step.place();
    if *next != place {
        *next = place;
        if let Some(next) = next
            && !goal.shows(step, next, lens, free)
        {
            goal.go_to(next, lens, free);
            goal.stay_on(step.work_area(), next.at, lens, free);
            goal.limit(&limits);
        }
    }
    // A new window size changes the nearest distance.
    goal.distance_cm = goal.distance_cm.max(limits.nearest_cm);
    let part = if ui.is_still() { 1.0 } else { ease(EASE_RATE, seconds) };
    now.ease_to(goal, part);
    transform.set_if_neq(now.transform());
}

/// The free part of the window. In the result, -1 is left and below, and 1 is right and above.
fn free_frame(free: Option<Rect>, camera: &Camera) -> Rect {
    /// A smaller part of the window is of no use.
    const LEAST_PART: f32 = 0.3;
    let all = Rect::from_center_half_size(Vec2::ZERO, Vec2::ONE);
    let (Some(free), Some(size)) = (free, camera.logical_viewport_size()) else { return all };
    let part = |p: Vec2| (p / size * 2.0 - 1.0) * Vec2::new(1.0, -1.0);
    let frame = Rect::from_corners(part(free.min), part(free.max)).intersect(all);
    if frame.half_size().min_element() >= LEAST_PART { frame } else { all }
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
