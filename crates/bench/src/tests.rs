use std::time::Duration;

use bevy::camera::RenderTargetInfo;
use bevy::input::mouse::{MouseButtonInput, MouseScrollUnit, MouseWheel};
use bevy::input::touch::TouchPhase;
use bevy::input::{ButtonState, InputPlugin};
use bevy::time::TimeUpdateStrategy;
use bevy::window::{CursorLeft, CursorMoved, WindowEvent, WindowFocused, WindowResized};
use leather_core::ecs::*;
use leather_core::*;

use super::*;
use crate::mark::NextMark;

const FRAME_S: f32 = 1.0 / 64.0;
const VIEW: Vec2 = Vec2::new(1600.0, 900.0);

#[derive(Resource, Default)]
struct Sent(Vec<BenchEvent>);

/// Does the work of `app`, and keeps each event.
fn record(mut inputs: MessageReader<BenchInput>, mut work: ResMut<Work>, mut sent: ResMut<Sent>) {
    for BenchInput(event) in inputs.read() {
        sent.0.push(*event);
        let _ = work.0.apply(*event);
    }
}

struct Bench(App);

impl Bench {
    fn new() -> Self {
        let mut projection = Projection::Perspective(PerspectiveProjection::default());
        projection.update(VIEW.x, VIEW.y);
        let mut camera = Camera::default();
        camera.computed.target_info =
            Some(RenderTargetInfo { physical_size: VIEW.as_uvec2(), scale_factor: 1.0 });
        camera.computed.clip_from_view = projection.get_clip_from_view();

        let mut app = App::new();
        app.add_plugins((MinimalPlugins, InputPlugin, ContractPlugin, BenchPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(FRAME_S)))
            .init_resource::<Sent>()
            .add_systems(Update, record.in_set(BenchSet::Record));
        app.world_mut().spawn((
            camera,
            projection,
            BenchCamera,
            Transform::from_xyz(0.0, 9.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y),
        ));
        app.update();
        Self(app)
    }

    /// The cut is ready.
    fn at_punch() -> Self {
        let mut bench = Self::new();
        let record = &mut bench.0.world_mut().resource_mut::<Work>().0;
        for p in record.spec.cut_line.clone() {
            record.apply(BenchEvent::CutTo(p)).unwrap();
        }
        record.apply(BenchEvent::CutDone).unwrap();
        bench
    }

    /// All holes are ready.
    fn at_stitch() -> Self {
        let mut bench = Self::at_punch();
        let record = &mut bench.0.world_mut().resource_mut::<Work>().0;
        while let Some(at) = record.next_hole() {
            let angle_rad = record.next_hole_angle();
            record.apply(BenchEvent::Punch { at, angle_rad, force: 1.0 }).unwrap();
        }
        bench
    }

    fn event(&mut self, event: impl Into<WindowEvent>) {
        self.0.world_mut().write_message::<WindowEvent>(event.into());
    }

    fn cursor(&mut self, position: Vec2) {
        self.event(CursorMoved { window: Entity::PLACEHOLDER, position, delta: None });
    }

    fn point(&mut self, p: Point) {
        let world = self.0.world_mut();
        let (camera, transform) =
            world.query::<(&Camera, &Transform)>().single(world).expect("one camera");
        let position =
            camera.world_to_viewport(&GlobalTransform::from(*transform), to_world(p, 2.0));
        self.cursor(position.unwrap());
    }

    fn button(&mut self, button: MouseButton, state: ButtonState) {
        self.event(MouseButtonInput { button, state, window: Entity::PLACEHOLDER });
    }

    fn press(&mut self) {
        self.button(MouseButton::Left, ButtonState::Pressed);
    }

    fn release(&mut self) {
        self.button(MouseButton::Left, ButtonState::Released);
    }

    fn wheel(&mut self, y: f32) {
        self.event(MouseWheel {
            unit: MouseScrollUnit::Line,
            x: 0.0,
            y,
            window: Entity::PLACEHOLDER,
            phase: TouchPhase::Moved,
        });
    }

    fn lose_focus(&mut self) {
        self.event(WindowFocused { window: Entity::PLACEHOLDER, focused: false });
    }

    fn frames(&mut self, count: usize) {
        for _ in 0..count {
            self.0.update();
        }
    }

    fn work(&self) -> &PieceRecord {
        &self.0.world().resource::<Work>().0
    }

    fn sent(&self) -> &[BenchEvent] {
        &self.0.world().resource::<Sent>().0
    }

    fn cuts(&self) -> Vec<Point> {
        let cut = |e: &BenchEvent| if let BenchEvent::CutTo(p) = e { Some(*p) } else { None };
        self.sent().iter().filter_map(cut).collect()
    }

    fn pose(&self) -> &ToolPose {
        self.0.world().resource::<ToolPose>()
    }

    fn camera(&mut self) -> Transform {
        let world = self.0.world_mut();
        *world.query_filtered::<&Transform, With<BenchCamera>>().single(world).unwrap()
    }

    fn mark(&mut self) -> (Vec3, Visibility) {
        let world = self.0.world_mut();
        let (t, v) = world
            .query_filtered::<(&Transform, &Visibility), With<NextMark>>()
            .single(world)
            .unwrap();
        (t.translation, *v)
    }
}

fn cut_at(fraction: f32) -> Point {
    let line = PieceSpec::sample().cut_line;
    point_along(&line, path_length(&line) * fraction)
}

fn shifted(p: Point, x: f32, y: f32) -> Point {
    Point { x: p.x + x, y: p.y + y }
}

// The pointer

#[test]
fn a_ray_from_above_gives_the_point() {
    let ray = Ray3d::new(Vec3::new(1.0, 5.0, -2.0), Dir3::NEG_Y);
    let p = pointer_on_leather(ray).unwrap();
    assert!(p.distance(Point { x: 10.0, y: 20.0 }) < 1e-3, "{p:?}");
}

#[test]
fn a_slanted_ray_meets_the_top_of_the_leather() {
    let ray = Ray3d::new(Vec3::new(0.0, 1.2, 0.0), Dir3::new(Vec3::new(1.0, -1.0, 0.0)).unwrap());
    let p = pointer_on_leather(ray).unwrap();
    assert!(p.distance(Point { x: 10.0, y: 0.0 }) < 1e-3, "{p:?}");
}

#[test]
fn a_ray_that_does_not_meet_the_leather_gives_none() {
    for direction in [Dir3::X, Dir3::Y] {
        assert_eq!(pointer_on_leather(Ray3d::new(Vec3::Y, direction)), None);
    }
}

#[test]
fn tension_follows_the_pull() {
    for (pull_mm, tension) in
        [(0.0, 0.0), (7.5, 0.5), (15.0, 1.0), (60.0, 1.5), (-5.0, 0.0), (f32::NAN, 0.0)]
    {
        assert_eq!(stitch_tension(pull_mm), tension, "{pull_mm} mm");
    }
}

// The cut

#[test]
fn a_fast_cut_has_no_gap_and_no_extra_points() {
    let mut b = Bench::new();
    b.point(cut_at(0.0));
    b.press();
    b.frames(1);
    for i in 1..=5 {
        b.point(cut_at(i as f32 / 5.0));
        b.frames(1);
    }
    b.release();
    b.frames(1);
    let cuts = b.cuts();
    assert!(cuts.len() > 100, "{}", cuts.len());
    for pair in cuts.windows(2) {
        let gap = pair[0].distance(pair[1]);
        assert!((0.25..=0.5).contains(&gap), "{gap} mm");
    }
    assert_eq!(b.work().step, Step::Punch);
}

#[test]
fn a_still_knife_sends_nothing_more() {
    let mut b = Bench::new();
    b.point(cut_at(0.0));
    b.press();
    b.frames(20);
    assert_eq!(b.cuts().len(), 1);
}

#[test]
fn a_cut_can_stop_and_continue_from_its_end() {
    let mut b = Bench::new();
    b.point(cut_at(0.0));
    b.press();
    b.point(cut_at(0.5));
    b.release();
    b.frames(1);
    let half = b.work().cut_progress_mm();
    assert!((38.0..42.0).contains(&half), "{half}");

    b.point(cut_at(0.9));
    b.press();
    b.point(cut_at(1.0));
    b.release();
    b.frames(1);
    assert_eq!(b.work().cut_progress_mm(), half, "a start far from the end does nothing");

    b.point(cut_at(0.49));
    b.press();
    b.point(cut_at(1.0));
    b.release();
    b.frames(1);
    assert_eq!(b.work().step, Step::Punch);
}

#[test]
fn loss_of_focus_stops_the_cut_and_hides_the_tool() {
    let mut b = Bench::new();
    b.point(cut_at(0.0));
    b.press();
    b.point(cut_at(0.3));
    b.frames(1);
    assert!(b.pose().visible && b.pose().effort > 0.0);
    let count = b.cuts().len();
    b.lose_focus();
    b.point(cut_at(0.6));
    b.frames(3);
    assert!(!b.pose().visible);
    assert_eq!(b.pose().effort, 0.0);
    assert_eq!(b.cuts().len(), count);
    // The player comes back with a new press.
    b.release();
    b.point(cut_at(0.3));
    b.press();
    b.point(cut_at(0.5));
    b.frames(1);
    assert!(b.pose().visible);
    assert!(b.cuts().len() > count);
}

#[test]
fn a_new_window_size_stops_the_tool() {
    let mut b = Bench::new();
    b.point(cut_at(0.0));
    b.press();
    b.frames(1);
    b.event(WindowResized { window: Entity::PLACEHOLDER, width: 800.0, height: 600.0 });
    b.point(cut_at(0.5));
    b.frames(1);
    assert_eq!(b.cuts().len(), 1);
}

#[test]
fn a_drag_outside_the_window_makes_no_jump() {
    let mut b = Bench::new();
    b.point(cut_at(0.0));
    b.press();
    b.point(cut_at(0.3));
    b.frames(1);
    b.event(CursorLeft { window: Entity::PLACEHOLDER });
    for position in [Vec2::new(-900.0, 2000.0), Vec2::splat(-1e7), Vec2::splat(1e7), Vec2::NAN] {
        b.cursor(position);
        b.frames(1);
    }
    b.point(cut_at(0.5));
    b.release();
    b.frames(1);
    for pair in b.work().cut.windows(2) {
        assert!(pair[0].distance(pair[1]) <= 3.0, "{pair:?}");
    }
    assert!(b.sent().len() < 2000, "{}", b.sent().len());
}

#[test]
fn the_tool_hides_when_the_pointer_leaves() {
    let mut b = Bench::new();
    b.point(cut_at(0.5));
    b.frames(1);
    assert!(b.pose().visible);
    assert!(b.pose().at.distance(cut_at(0.5)) < 0.01);
    b.event(CursorLeft { window: Entity::PLACEHOLDER });
    b.frames(1);
    assert!(!b.pose().visible);
}

// The punch

fn punches(b: &Bench) -> Vec<(Point, f32, f32)> {
    let punch = |e: &BenchEvent| match e {
        BenchEvent::Punch { at, angle_rad, force } => Some((*at, *angle_rad, *force)),
        _ => None,
    };
    b.sent().iter().filter_map(punch).collect()
}

#[test]
fn one_press_and_release_sends_one_punch() {
    let mut b = Bench::at_punch();
    let target = b.work().next_hole().unwrap();
    let angle = b.work().next_hole_angle();
    b.point(target);
    b.press();
    b.frames(45);
    assert!(b.sent().is_empty(), "the hit comes with the release");
    assert_eq!(b.pose().effort, 1.0);
    b.release();
    b.frames(30);
    let punches = punches(&b);
    assert_eq!((b.sent().len(), punches.len()), (1, 1));
    let (at, angle_rad, force) = punches[0];
    assert!(at.distance(target) < 0.01);
    assert!((angle_rad - angle).abs() < 0.01);
    assert_eq!(force, 1.0);
}

#[test]
fn a_shorter_hold_gives_less_force() {
    let mut forces = Vec::new();
    for frames in [1, 20] {
        let mut b = Bench::at_punch();
        b.point(b.work().next_hole().unwrap());
        b.press();
        b.frames(frames);
        b.release();
        b.frames(1);
        forces.push(punches(&b)[0].2);
    }
    assert!(0.1 < forces[0] && forces[0] < forces[1] && forces[1] < 0.8, "{forces:?}");
}

#[test]
fn the_chisel_keeps_up_to_1_mm_of_error() {
    for (off, kept) in [(0.6, 0.6), (3.0, 1.0)] {
        let mut b = Bench::at_punch();
        let target = b.work().next_hole().unwrap();
        b.point(shifted(target, 0.0, off));
        b.press();
        b.release();
        b.frames(1);
        let error = distance_to_path(punches(&b)[0].0, &b.work().spec.stitch_line);
        assert!((error - kept).abs() < 0.05, "{off} mm gives {error} mm");
    }
}

#[test]
fn fast_clicks_count_once_and_stop_at_the_last_hole() {
    let mut b = Bench::at_punch();
    let spec = b.work().spec.clone();
    for i in 0..spec.hole_count() + 5 {
        b.point(spec.hole_target(i));
        b.press();
        b.release();
    }
    b.frames(2);
    assert_eq!(punches(&b).len(), 18);
    assert_eq!((b.work().holes.len(), b.work().step), (18, Step::Stitch));
}

#[test]
fn a_second_hit_in_the_same_hole_or_far_away_does_nothing() {
    let mut b = Bench::at_punch();
    let target = b.work().next_hole().unwrap();
    for p in [target, target, shifted(target, 0.0, 20.0)] {
        b.point(p);
        b.press();
        b.release();
        b.frames(1);
    }
    assert_eq!(punches(&b).len(), 1);
}

#[test]
fn loss_of_focus_cancels_the_hit() {
    let mut b = Bench::at_punch();
    b.point(b.work().next_hole().unwrap());
    b.press();
    b.frames(5);
    b.lose_focus();
    b.release();
    b.frames(2);
    assert!(b.sent().is_empty());
}

#[test]
fn a_and_d_turn_the_tool() {
    let mut b = Bench::at_punch();
    b.point(b.work().next_hole().unwrap());
    b.frames(1);
    let start = b.pose().angle_rad;
    b.0.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyA);
    b.frames(10);
    let turned = b.pose().angle_rad;
    assert!(turned > start + 0.05, "A turns counter-clockwise");
    let mut keys = b.0.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.release(KeyCode::KeyA);
    keys.press(KeyCode::KeyD);
    b.frames(10);
    assert!((b.pose().angle_rad - start).abs() < 1e-4);
}

// The stitch

#[test]
fn a_pull_of_15_mm_makes_a_correct_stitch() {
    for side in [1.0, -1.0] {
        let mut b = Bench::at_stitch();
        let hole = b.work().holes[1].at;
        b.point(hole);
        b.press();
        b.frames(1);
        b.point(shifted(hole, 0.0, 15.0 * side));
        b.frames(2);
        assert!(b.sent().is_empty());
        assert!((b.pose().effort - 1.0).abs() < 0.02, "{}", b.pose().effort);
        b.release();
        b.frames(5);
        let [BenchEvent::Stitch { tension }] = b.sent() else { panic!("{:?}", b.sent()) };
        assert!((tension - 1.0).abs() < 0.02, "{tension}");
    }
}

#[test]
fn fast_stitches_count_once_and_stop_at_the_last_hole() {
    let mut b = Bench::at_stitch();
    let holes = b.work().holes.clone();
    for i in 1..holes.len() + 5 {
        let at = holes[i.min(holes.len() - 1)].at;
        b.point(at);
        b.press();
        b.point(shifted(at, 0.0, 15.0));
        b.release();
    }
    b.frames(2);
    assert_eq!(b.sent().len(), 17);
    assert_eq!(b.work().step, Step::Done);
    assert!(!b.pose().visible);
}

#[test]
fn loss_of_focus_cancels_the_stitch() {
    let mut b = Bench::at_stitch();
    let hole = b.work().holes[1].at;
    b.point(hole);
    b.press();
    b.point(shifted(hole, 0.0, 15.0));
    b.lose_focus();
    b.release();
    b.frames(2);
    assert!(b.sent().is_empty());
}

// The mark

#[test]
fn the_mark_shows_the_next_hole() {
    let mut b = Bench::new();
    b.frames(1);
    assert_eq!(b.mark().1, Visibility::Hidden);
    let mut b = Bench::at_punch();
    let spec = b.work().spec.clone();
    for i in 0..2 {
        b.frames(1);
        let (place, visibility) = b.mark();
        assert_ne!(visibility, Visibility::Hidden);
        assert!(from_world(place).distance(spec.hole_target(i)) < 0.01);
        assert!(place.y > 2.0 * MM_TO_WORLD);
        b.point(spec.hole_target(i));
        b.press();
        b.release();
        b.frames(1);
    }
}

// The camera

/// What the screen shows from left to right, in cm, at the centre of the picture.
fn view_width(b: &mut Bench) -> f32 {
    let transform = GlobalTransform::from(b.camera());
    let world = b.0.world_mut();
    let camera = world.query::<&Camera>().single(world).unwrap();
    let edge = |x| {
        let ray = camera.viewport_to_world(&transform, Vec2::new(x, VIEW.y / 2.0)).unwrap();
        pointer_on_leather(ray).unwrap()
    };
    edge(0.0).distance(edge(VIEW.x)) * MM_TO_WORLD
}

#[test]
fn the_camera_does_not_move_without_input() {
    let mut b = Bench::new();
    b.frames(60);
    let start = Transform::from_xyz(0.0, 9.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y);
    assert!(b.camera().translation.distance(start.translation) < 1e-3);
    assert!(b.camera().rotation.angle_between(start.rotation) < 1e-3);
}

#[test]
fn the_nearest_view_shows_5_cm() {
    let mut b = Bench::new();
    b.cursor(VIEW / 2.0);
    for _ in 0..100 {
        b.wheel(1.0);
    }
    b.frames(300);
    let width = view_width(&mut b);
    assert!((width - 5.0).abs() < 0.02, "{width} cm");
}

#[test]
fn zoom_keeps_the_point_below_the_pointer() {
    let mut b = Bench::new();
    let p = Point { x: -20.0, y: -15.0 };
    b.point(p);
    b.frames(1);
    b.wheel(4.0);
    b.frames(300);
    assert!(b.pose().at.distance(p) < 1.0, "{:?}", b.pose().at);
}

#[test]
fn the_camera_stays_above_the_bench() {
    for (x, y) in [(0.0, -1e5), (0.0, 1e5), (1e5, -1e5), (-1e5, -300.0), (f32::NAN, f32::INFINITY)]
    {
        for wheel in [1e6, -1e6, f32::NAN, 0.0] {
            let mut b = Bench::new();
            b.cursor(VIEW / 2.0);
            b.wheel(wheel);
            b.button(MouseButton::Right, ButtonState::Pressed);
            b.cursor(VIEW / 2.0 + Vec2::new(x, y));
            for _ in 0..200 {
                b.frames(1);
                let camera = b.camera();
                assert!(camera.is_finite(), "{camera:?}");
                assert!(camera.translation.y > 0.4, "{:?}", camera.translation);
            }
        }
    }
}

#[test]
fn camera_movement_does_not_depend_on_the_frame_rate() {
    let mut places = Vec::new();
    for (fps, frames) in [(30, 6), (150, 30)] {
        let mut b = Bench::new();
        b.0.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs(1) / fps));
        b.cursor(VIEW / 2.0);
        b.button(MouseButton::Right, ButtonState::Pressed);
        b.cursor(VIEW / 2.0 + Vec2::new(200.0, 80.0));
        b.wheel(3.0);
        b.frames(frames);
        places.push(b.camera().translation);
    }
    assert!(places[0].distance(places[1]) < 0.01, "{places:?}");
}

#[test]
fn the_camera_is_still_while_a_tool_works() {
    let mut b = Bench::new();
    b.point(cut_at(0.0));
    b.wheel(2.0);
    b.frames(1);
    b.press();
    b.frames(1);
    let start = b.camera();
    b.wheel(3.0);
    b.button(MouseButton::Right, ButtonState::Pressed);
    b.cursor(VIEW / 2.0);
    b.frames(10);
    assert_eq!(b.camera(), start);
}
