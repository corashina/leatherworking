use std::time::Duration;

use bevy::camera::RenderTargetInfo;
use bevy::input::keyboard::{Key, KeyboardInput};
use bevy::input::mouse::{MouseButtonInput, MouseScrollUnit, MouseWheel};
use bevy::input::touch::TouchPhase;
use bevy::input::{ButtonState, InputPlugin};
use bevy::input_focus::InputFocus;
use bevy::time::TimeUpdateStrategy;
use bevy::window::{CursorLeft, CursorMoved, WindowEvent, WindowFocused, WindowResized};
use craft::ecs::{Bench, CraftInput, CraftOutput, CraftPlugin, HeldTool};
use craft::robot::{self, Player};
use craft::{Change, Gesture, HitTarget, ItemWork, Target, surface_reach_mm};
use game_ui::screen::{Place, Screens};
use game_ui::{FreeSpace, MouseOnUi, Settings};
use leather_core::ecs::*;
use leather_core::*;
use leather_data::{Laid, StepKind, find_design};

use super::*;
use crate::mark::NextMark;

mod clumsy;
mod quick;

const FRAME_S: f32 = 1.0 / 64.0;
const VIEW: Vec2 = Vec2::new(1600.0, 900.0);

#[derive(Resource, Default)]
struct Sent(Vec<Gesture>);

#[derive(Resource, Default)]
struct Changes(Vec<Change>);

/// Does the work of `app`, and keeps each gesture and each change.
fn record(
    mut inputs: MessageReader<CraftInput>,
    mut outputs: MessageWriter<CraftOutput>,
    bench: Option<ResMut<Bench>>,
    mut sent: ResMut<Sent>,
    mut changes: ResMut<Changes>,
) {
    let Some(mut bench) = bench else { return };
    for CraftInput(gesture) in inputs.read() {
        sent.0.push(gesture.clone());
        let result = bench.bypass_change_detection().0.apply(gesture.clone());
        if let Ok(change) = result {
            bench.set_changed();
            changes.0.push(change);
        }
        outputs.write(CraftOutput(result));
    }
}

struct Game(App);

impl Game {
    fn empty() -> Self {
        let mut projection = Projection::Perspective(PerspectiveProjection::default());
        projection.update(VIEW.x, VIEW.y);
        let mut camera = Camera::default();
        camera.computed.target_info =
            Some(RenderTargetInfo { physical_size: VIEW.as_uvec2(), scale_factor: 1.0 });
        camera.computed.clip_from_view = projection.get_clip_from_view();

        let mut app = App::new();
        app.add_plugins((MinimalPlugins, InputPlugin, ContractPlugin, CraftPlugin, BenchPlugin))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(FRAME_S)))
            .init_resource::<Sent>()
            .init_resource::<Changes>()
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

    /// The item waits at its first step of this kind.
    fn at(item: &str, leather: &str, kind: StepKind) -> Self {
        let mut work = ItemWork::start(item, leather, "AB").unwrap();
        while work.step().expect("the item has this step").action.kind() != kind {
            robot::play_step(&mut work, &Player::PERFECT);
            work.apply(Gesture::NextStep).unwrap();
        }
        let mut game = Self::empty();
        game.0.insert_resource(Bench(work));
        game.settle();
        game
    }

    fn cut() -> Self {
        Self::at("card_holder", "veg_tan", StepKind::Cut)
    }

    fn punch() -> Self {
        Self::at("card_holder", "veg_tan", StepKind::PunchSeam)
    }

    fn stitch() -> Self {
        Self::at("card_holder", "veg_tan", StepKind::Stitch)
    }

    /// Waits until the camera is still.
    fn settle(&mut self) {
        for _ in 0..400 {
            let before = self.camera();
            self.0.update();
            if self.camera().translation.distance(before.translation) < 1e-6 {
                return;
            }
        }
        panic!("the camera does not stop");
    }

    fn event(&mut self, event: impl Into<WindowEvent>) {
        self.0.world_mut().write_message::<WindowEvent>(event.into());
    }

    fn cursor(&mut self, position: Vec2) {
        self.event(CursorMoved { window: Entity::PLACEHOLDER, position, delta: None });
    }

    /// The height of the leather's top.
    fn top_mm(&self) -> f32 {
        let work = self.work();
        let piece = work.active_piece().unwrap();
        work.job().thickness_mm(work.job().piece(piece).unwrap())
    }

    fn point(&mut self, p: Point) {
        let top = self.top_mm();
        let world = self.0.world_mut();
        let (camera, transform) =
            world.query::<(&Camera, &Transform)>().single(world).expect("one camera");
        let position =
            camera.world_to_viewport(&GlobalTransform::from(*transform), to_world(p, top));
        // A long piece can go behind the camera. The mouse cannot go there.
        if let Ok(position) = position {
            self.cursor(position);
        }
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

    /// Presses and releases a key.
    fn key(&mut self, key_code: KeyCode) {
        for state in [ButtonState::Pressed, ButtonState::Released] {
            self.0.world_mut().write_message(KeyboardInput {
                key_code,
                logical_key: Key::Dead(None),
                state,
                text: None,
                repeat: false,
                window: Entity::PLACEHOLDER,
            });
            self.frames(1);
        }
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

    fn work(&self) -> &ItemWork {
        &self.0.world().resource::<Bench>().0
    }

    fn sent(&self) -> &[Gesture] {
        &self.0.world().resource::<Sent>().0
    }

    /// The gestures without `Lift`.
    fn actions(&self) -> Vec<Gesture> {
        self.sent().iter().filter(|g| **g != Gesture::Lift).cloned().collect()
    }

    fn changes(&self) -> &[Change] {
        &self.0.world().resource::<Changes>().0
    }

    fn pose(&self) -> &ToolPose {
        self.0.world().resource::<ToolPose>()
    }

    fn tool(&self) -> Option<&str> {
        self.0.world().resource::<HeldTool>().0.as_deref()
    }

    fn camera(&mut self) -> Transform {
        let world = self.0.world_mut();
        *world.query_filtered::<&Transform, With<BenchCamera>>().single(world).unwrap()
    }

    fn mark(&mut self) -> (Vec3, Visibility) {
        let world = self.0.world_mut();
        let mut marks = world.query::<(&NextMark, &Transform, &Visibility)>();
        let ring = marks.iter(world).find(|(mark, ..)| matches!(mark, NextMark::Ring));
        let (_, t, v) = ring.unwrap();
        (t.translation, *v)
    }

    /// The first line of the active piece.
    fn line(&self) -> Vec<Point> {
        let Target::Paths(paths) = self.work().target() else { panic!() };
        let active = self.work().active_piece();
        paths.into_iter().find(|p| Some(&*p.piece) == active).unwrap().path
    }

    fn next(&self) -> HitTarget {
        self.work().next_hit().unwrap()
    }

    /// Drags along a path in steps of `step` mm, one for each frame.
    fn drag(&mut self, path: &[Point], step: f32) {
        self.point(path[0]);
        self.press();
        self.frames(1);
        let length = path_length(path);
        let count = (length / step).ceil().max(1.0) as usize;
        for i in 1..=count {
            self.point(point_along(path, length * i as f32 / count as f32));
            self.frames(1);
        }
        self.release();
        self.frames(1);
    }

    /// One pass of a careful player over the open work of the active piece.
    fn work_on_piece(&mut self) {
        let active = self.work().active_piece().unwrap().to_string();
        match self.work().target() {
            Target::Layout { .. } => {
                let sheet = self.work().sheet();
                let half = Point { x: sheet.width_mm / 2.0, y: sheet.height_mm / 2.0 };
                let placed = self.work().placed();
                let mut waiting =
                    sheet.pieces.iter().filter(|p| !placed.iter().any(|(id, ..)| *id == p.piece));
                let place = waiting.next().unwrap();
                // The pattern waits at its good place, so one click puts it there.
                self.point(Point { x: place.at.x - half.x, y: place.at.y - half.y });
                self.press();
                self.frames(1);
                self.release();
                self.frames(1);
            }
            Target::Design { space, .. } => {
                let design = leather_data::DESIGNS.iter().find(|d| d.fits(&space)).unwrap();
                let laid = design.first_place(&space);
                self.0
                    .world_mut()
                    .resource_mut::<Bench>()
                    .0
                    .apply(Gesture::Design { id: design.id.into(), laid })
                    .unwrap();
                self.frames(1);
            }
            Target::Ground { ground, .. } => {
                let low = ground.outline.iter().fold(Vec2::MAX, |m, p| m.min(Vec2::new(p.x, p.y)));
                let high = ground.outline.iter().fold(Vec2::MIN, |m, p| m.max(Vec2::new(p.x, p.y)));
                let mut path = Vec::new();
                let mut y = low.y;
                while y < high.y {
                    let ends = [Point { x: low.x, y }, Point { x: high.x, y }];
                    path.extend(if path.len() % 4 == 2 { [ends[1], ends[0]] } else { ends });
                    y += 1.6;
                }
                self.drag(&path, 1.5);
            }
            Target::Paths(paths) => {
                // The lines of a design have small curves.
                let is_design = self.work().step().unwrap().action.kind() == StepKind::Decorate;
                let step_mm = if is_design { 1.0 } else { 6.0 };
                for path in paths.iter().filter(|p| p.piece == active) {
                    // A press on a line without open work moves the view.
                    let is_active = self.work().active_piece() == Some(&active);
                    let open = self.work().open_lines();
                    if is_active && open.iter().any(|l| distance_to_path(l[0], &path.path) < 0.1) {
                        // The view goes to the line first.
                        self.frames(2);
                        self.settle();
                        self.drag(&path.path, step_mm);
                    }
                }
            }
            Target::Hits(_) => {
                self.point(self.next().at);
                self.press();
                self.frames(35);
                self.release();
                self.frames(1);
            }
            Target::Stitches { .. } | Target::Pulls { .. } => {
                let next = self.work().next_place().unwrap();
                self.point(next.at);
                self.press();
                self.frames(1);
                let (sin, cos) = next.angle_rad.sin_cos();
                self.point(shifted(next.at, -15.0 * sin, 15.0 * cos));
                self.release();
                self.frames(1);
            }
            Target::Edge(paths) => {
                for path in paths.iter().filter(|p| p.piece == active) {
                    self.drag(&path.path, 4.0);
                }
            }
            Target::Area { outline, .. } => {
                let low = outline.iter().fold(Vec2::MAX, |m, p| m.min(Vec2::new(p.x, p.y)));
                let high = outline.iter().fold(Vec2::MIN, |m, p| m.max(Vec2::new(p.x, p.y)));
                let mut path = Vec::new();
                let row = surface_reach_mm(&outline).min(10.0);
                let mut y = low.y + row / 2.0;
                while y < high.y + row / 2.0 {
                    let ends = [Point { x: low.x, y }, Point { x: high.x, y }];
                    let back = path.len() % 4 == 2;
                    path.extend(if back { [ends[1], ends[0]] } else { ends });
                    y += row;
                }
                // The corner of a bent piece is not on the leather.
                let length = path_length(&path);
                let start = (0..length as usize).map(|mm| mm as f32);
                let on_leather = |mm: &f32| {
                    let p = point_along(&path, *mm);
                    polygon_contains(&outline, p) || distance_to_path(p, &outline) < 6.0
                };
                self.point(point_along(&path, start.into_iter().find(on_leather).unwrap()));
                self.press();
                self.frames(1);
                // A longer step goes over the ends of the rows.
                let step_mm = (4.0 * row).min((high.x - low.x) / 5.0).min(40.0);
                let count = (length / step_mm).ceil() as usize;
                for i in 0..=count {
                    self.point(point_along(&path, length * i as f32 / count as f32));
                    self.frames(1);
                }
                self.release();
                self.frames(1);
            }
            Target::PressArea { outline, .. } => {
                // Around the centre, each time farther out.
                let low = outline.iter().fold(Vec2::MAX, |m, p| m.min(Vec2::new(p.x, p.y)));
                let high = outline.iter().fold(Vec2::MIN, |m, p| m.max(Vec2::new(p.x, p.y)));
                let (middle, half) = ((low + high) / 2.0, (high - low) / 2.0);
                let reach = surface_reach_mm(&outline);
                let mut path = vec![Point { x: middle.x, y: middle.y }];
                for i in 1..=(half.max_element() / reach).ceil() as usize + 1 {
                    let out = Vec2::splat(i as f32 * reach).min(half - half.min(Vec2::splat(4.0)));
                    for (x, y) in [(1.0, -1.0), (1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)]
                    {
                        path.push(Point { x: middle.x + x * out.x, y: middle.y + y * out.y });
                    }
                }
                path.dedup();
                let length = path_length(&path);
                let places = (0..=(length / 20.0).ceil() as usize)
                    .map(|i| point_along(&path, i as f32 * 20.0))
                    // The centre of a bent piece is not on the leather.
                    .skip_while(|p| !polygon_contains(&outline, *p));
                let places: Vec<Point> = places.collect();
                self.point(places[0]);
                self.press();
                self.frames(40);
                for place in places {
                    self.point(place);
                    self.frames(1);
                }
                self.release();
                self.frames(1);
            }
            Target::Press { line, .. } => {
                self.point(line[0]);
                self.press();
                self.frames(40);
                self.point(line[1]);
                self.frames(1);
                self.release();
                self.frames(1);
            }
        }
        self.settle();
    }

    fn work_on_step(&mut self) {
        for _ in 0..400 {
            if self.work().progress() >= 1.0 {
                return;
            }
            self.work_on_piece();
        }
        panic!("no progress: {:?} {}", self.work().part(), self.work().progress());
    }
}

fn shifted(p: Point, x: f32, y: f32) -> Point {
    Point { x: p.x + x, y: p.y + y }
}

// The full game

/// The mouse makes all items in all leathers. This has each kind of step.
fn play(item: &str) {
    let mut kinds = Vec::new();
    for leather in ["veg_tan", "pull_up", "carpincho"] {
        let mut g = Game::empty();
        g.0.insert_resource(Bench(ItemWork::start(item, leather, "AB").unwrap()));
        g.settle();
        while let Some(step) = g.work().step() {
            kinds.push(step.action.kind());
            if step.action.kind() == StepKind::Decorate {
                // This step has its own test.
                g.0.world_mut().resource_mut::<Bench>().0.apply(Gesture::Skip).unwrap();
                g.settle();
                continue;
            }
            assert_eq!(g.tool(), step.tools.first().map(String::as_str));
            g.work_on_step();
            let count = g.changes().len();
            g.key(KeyCode::Enter);
            g.settle();
            let change = g.changes()[count];
            let score = g.work().step_score(&step.id);
            assert!(matches!(change, Change::StepDone(_) | Change::ItemDone), "{change:?}");
            assert!(score.unwrap() >= 85, "{item} {leather} {}: {score:?}", step.id);
        }
        assert_eq!(g.changes().last(), Some(&Change::ItemDone));
        g.frames(2);
        assert!(!g.pose().visible);
        assert_eq!(g.tool(), None);
    }
    for kind in [StepKind::ChooseLeather, StepKind::Mark, StepKind::Cut, StepKind::Stamp] {
        assert!(kinds.contains(&kind), "{kind:?}");
    }
}

#[test]
fn the_mouse_makes_a_key_fob() {
    play("key_fob");
}

#[test]
fn the_mouse_makes_a_card_holder() {
    play("card_holder");
}

#[test]
fn the_mouse_makes_a_folding_wallet() {
    play("folding_wallet");
}

/// The mouse does one step of an item with all its parts.
fn play_step_of(item: &str, kind: StepKind) {
    let leather = &leather_data::catalog().item(item).unwrap().leathers[0].leather;
    let mut g = Game::at(item, leather, kind);
    let step = g.work().step().unwrap();
    while g.work().step() == Some(step) {
        assert_eq!(g.tool(), g.work().tool());
        g.work_on_step();
        let count = g.changes().len();
        g.key(KeyCode::Enter);
        g.settle();
        let change = g.changes()[count];
        assert!(!matches!(change, Change::None | Change::Marked), "{item} {}: {change:?}", step.id);
    }
    let score = g.work().step_score(&step.id);
    assert!(score.unwrap() >= 85, "{item} {}: {score:?}", step.id);
}

#[test]
fn the_mouse_carves_a_design() {
    play_step_of("coaster", StepKind::Decorate);
}

#[test]
fn the_mouse_moves_and_turns_a_design() {
    let mut g = Game::at("notebook_cover", "veg_tan", StepKind::Decorate);
    let laid = |g: &Game| match g.work().target() {
        Target::Design { laid, .. } => laid.map(|(_, laid)| laid),
        _ => panic!(),
    };
    // There is no design, so there is nothing to move.
    let Target::Design { space, .. } = g.work().target() else { panic!() };
    g.point(space.at);
    g.press();
    g.point(shifted(space.at, 8.0, 0.0));
    g.release();
    g.frames(1);
    assert_eq!((laid(&g), g.actions().len()), (None, 0));

    let start = Laid { scale: 0.5, ..find_design("star").unwrap().first_place(&space) };
    let design = Gesture::Design { id: "star".into(), laid: start };
    g.0.world_mut().resource_mut::<Bench>().0.apply(design).unwrap();
    g.settle();
    g.point(space.at);
    g.press();
    g.frames(1);
    g.point(shifted(space.at, 8.0, -5.0));
    g.wheel(1.0);
    g.frames(1);
    g.release();
    g.frames(1);
    let moved = laid(&g).unwrap();
    assert!(moved.at.distance(shifted(start.at, 8.0, -5.0)) < 0.3, "{moved:?}");
    assert_eq!((moved.turn_deg, moved.scale), (15.0, 0.5));
    // The design does not leave its space.
    g.press();
    g.point(shifted(space.at, 90.0, 0.0));
    g.release();
    g.frames(1);
    assert!(laid(&g).unwrap().at.x < space.at.x + space.size_mm[0] / 2.0);
}

#[test]
fn the_mouse_adds_a_lining() {
    play_step_of("flap_purse", StepKind::AddLining);
}

#[test]
fn the_mouse_sets_a_zip() {
    play_step_of("clutch", StepKind::SetZip);
    play_step_of("zip_wallet", StepKind::SetZip);
}

#[test]
fn the_mouse_joins_a_side_panel() {
    play_step_of("satchel", StepKind::JoinPanel);
}

#[test]
fn the_mouse_shapes_wet_leather() {
    play_step_of("mate_cup_cover", StepKind::WetForm);
}

#[test]
fn the_mouse_braids() {
    play_step_of("rawhide_key_ring", StepKind::Braid);
}

#[test]
fn the_mouse_turns_an_item() {
    play_step_of("gloves", StepKind::TurnOut);
}

#[test]
fn the_mouse_shapes_a_boot() {
    play_step_of("ankle_boots", StepKind::LastShape);
}

#[test]
fn the_mouse_joins_two_edges() {
    for kind in [StepKind::PunchSeam, StepKind::Stitch, StepKind::SetHardware] {
        play_step_of("belt", kind);
    }
}

/// A strand goes across the braid. A pull to the other side does not count.
#[test]
fn a_strand_needs_a_pull_across_the_braid() {
    for (side, correct) in [(1.0, 1.0), (-1.0, 0.0)] {
        let mut g = Game::at("rawhide_key_ring", "rawhide", StepKind::Braid);
        let next = g.work().next_place().unwrap();
        g.point(next.at);
        g.press();
        g.frames(1);
        g.point(shifted(next.at, 0.0, -15.0 * side * next.at.y.signum()));
        g.release();
        g.frames(1);
        let Some(Change::StitchMade(tension)) = g.changes().first() else { panic!() };
        assert!((tension - correct).abs() < 0.02, "{tension}");
    }
}

#[test]
fn an_empty_bench_does_nothing() {
    let mut g = Game::empty();
    let start = g.camera();
    g.cursor(VIEW / 2.0);
    g.press();
    g.wheel(2.0);
    g.frames(3);
    g.key(KeyCode::Enter);
    g.release();
    g.frames(3);
    assert!(g.sent().is_empty());
    assert_eq!(g.camera(), start);
    assert_eq!(g.mark().1, Visibility::Hidden);
    assert_eq!((g.pose().visible, g.tool()), (false, None));
}

// The pointer

#[test]
fn a_ray_from_above_gives_the_point() {
    let ray = Ray3d::new(Vec3::new(1.0, 5.0, -2.0), Dir3::NEG_Y);
    let p = pointer_on_leather(ray, 2.0).unwrap();
    assert!(p.distance(Point { x: 10.0, y: 20.0 }) < 1e-3, "{p:?}");
}

#[test]
fn a_slanted_ray_meets_the_top_of_the_leather() {
    let ray = Ray3d::new(Vec3::new(0.0, 1.2, 0.0), Dir3::new(Vec3::new(1.0, -1.0, 0.0)).unwrap());
    let p = pointer_on_leather(ray, 2.0).unwrap();
    assert!(p.distance(Point { x: 10.0, y: 0.0 }) < 1e-3, "{p:?}");
}

#[test]
fn a_ray_that_does_not_meet_the_leather_gives_none() {
    for direction in [Dir3::X, Dir3::Y] {
        assert_eq!(pointer_on_leather(Ray3d::new(Vec3::Y, direction), 2.0), None);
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

// The interface

#[test]
fn a_press_on_a_sheet_does_nothing_but_a_drag_continues_over_it() {
    let mut g = Game::cut();
    let line = g.line();
    g.0.insert_resource(MouseOnUi(true));
    let start = g.camera();
    g.wheel(3.0);
    g.point(line[0]);
    g.press();
    g.point(point_along(&line, 10.0));
    g.frames(5);
    g.release();
    g.frames(1);
    assert!(g.actions().is_empty(), "{:?}", g.sent());
    let moved = g.camera().translation.distance(start.translation);
    assert!(moved < 1e-4, "the wheel moves the sheet");

    g.0.insert_resource(MouseOnUi(false));
    g.point(line[0]);
    g.press();
    g.frames(1);
    g.0.insert_resource(MouseOnUi(true));
    let count = g.actions().len();
    g.point(point_along(&line, 10.0));
    g.frames(1);
    assert!(g.actions().len() > count && g.pose().visible);
    g.release();
    g.frames(1);
    assert!(!g.pose().visible, "no tool below a sheet after the drag");
    g.0.insert_resource(MouseOnUi(false));
    g.frames(1);
    assert!(g.pose().visible);
}

#[test]
fn an_open_menu_stops_the_tool() {
    let mut g = Game::cut();
    let line = g.line();
    let mut screens = Screens::default();
    screens.go(Place::Bench);
    g.0.insert_resource(screens);
    g.point(line[0]);
    g.press();
    g.frames(1);
    assert_eq!(g.actions().len(), 1);
    g.0.world_mut().resource_mut::<Screens>().go(Place::Choose);
    g.point(point_along(&line, 10.0));
    g.frames(2);
    g.key(KeyCode::Enter);
    assert_eq!(g.actions().len(), 1);
    assert_eq!(g.sent().last(), Some(&Gesture::Lift));
    assert!(!g.pose().visible);
}

#[test]
fn enter_goes_to_the_next_step_and_f_finishes_the_row() {
    let mut g = Game::stitch();
    g.key(KeyCode::KeyF);
    assert!(g.sent().is_empty(), "the row has no good stitches");
    for _ in 0..5 {
        g.work_on_piece();
    }
    assert!(g.work().can_finish_row());
    g.key(KeyCode::KeyF);
    assert_eq!(g.sent().last(), Some(&Gesture::FinishRow));
    assert_eq!(g.work().progress(), 1.0);
    g.key(KeyCode::Enter);
    assert_eq!(g.sent().last(), Some(&Gesture::NextStep));
    assert_eq!(g.work().step().unwrap().action.kind(), StepKind::SecureThread);
}

#[test]
fn enter_on_a_button_of_the_interface_is_for_that_button() {
    let mut g = Game::cut();
    let button = g.0.world_mut().spawn_empty().id();
    let window = g.0.world_mut().spawn(Window::default()).id();
    g.0.insert_resource(InputFocus::from_entity(button));
    g.key(KeyCode::Enter);
    assert!(g.sent().is_empty());
    g.0.insert_resource(InputFocus::from_entity(window));
    g.key(KeyCode::Enter);
    // It is too early, but `app` gets it and tells the player why.
    assert_eq!(g.sent(), [Gesture::NextStep]);
}

// Place

#[test]
fn a_pattern_follows_the_mouse_and_turns() {
    let mut g = Game::at("card_holder", "veg_tan", StepKind::ChooseLeather);
    let sheet = g.work().sheet();
    let (w, h) = (sheet.width_mm / 2.0, sheet.height_mm / 2.0);
    // No pattern waits here, so the nearest one comes with its centre.
    let free = Point { x: w + 20.0, y: 0.0 };
    let start = g.camera();
    g.point(free);
    g.press();
    g.frames(1);
    let (_, at, turn) = g.work().placed()[0].clone();
    assert!(at.distance(Point { x: free.x + w, y: h }) < 0.1, "{at:?}");
    g.wheel(1.0);
    g.frames(1);
    assert_eq!(g.work().placed()[0].2, turn + 15.0);
    g.key(KeyCode::KeyR);
    assert_eq!(g.work().placed()[0].2, turn + 105.0);
    g.release();
    g.settle();
    let moved = g.camera().translation.distance(start.translation);
    assert!(moved < 0.01, "the wheel turned the pattern, not the camera: {moved}");

    // It was beside the leather, so it went back. Pick it up again, not at its centre.
    let (piece, back, turn) = g.work().placed()[0].clone();
    assert_eq!(turn, if sheet.pieces[0].turned { 90.0 } else { 0.0 });
    let lies = Point { x: back.x - w, y: back.y - h };
    let count = g.actions().len();
    g.point(shifted(lies, 3.0, 0.0));
    g.press();
    g.frames(3);
    assert_eq!(g.actions().len(), count, "it did not move yet");
    g.point(shifted(lies, 9.0, 0.0));
    g.frames(1);
    g.release();
    g.frames(1);
    let (moved, at, now) = g.work().placed()[0].clone();
    assert_eq!((g.work().placed().len(), &moved, now), (1, &piece, turn));
    assert!(at.distance(shifted(back, 6.0, 0.0)) < 0.1, "{at:?}");
}

#[test]
fn a_click_in_each_outline_puts_all_patterns_in_their_good_places() {
    // The second leather needs an inner strap of veg-tan, which is not on this sheet.
    for (item, leather) in [("key_fob", "pull_up"), ("key_fob", "carpincho"), ("tote", "veg_tan")] {
        let mut g = Game::at(item, leather, StepKind::ChooseLeather);
        let sheet = g.work().sheet();
        assert!(item != "key_fob" || sheet.width_mm > sheet.height_mm, "a wide sheet");
        let half = Point { x: sheet.width_mm / 2.0, y: sheet.height_mm / 2.0 };
        for good in sheet.pieces.iter().filter(|p| !p.mirrored) {
            assert!(!g.work().can_go_next());
            // The hand is not exact.
            g.point(Point { x: good.at.x - half.x + 2.0, y: good.at.y - half.y - 1.0 });
            g.press();
            g.frames(2);
            g.release();
            g.frames(1);
            let placed = g.work().placed();
            let (_, at, turn) = placed.iter().find(|p| p.0 == good.piece).expect("it is there");
            assert!(at.distance(good.at) < 0.1, "{item} {}: {at:?}", good.piece);
            assert_eq!(*turn, if good.turned { 90.0 } else { 0.0 });
        }
        assert!(g.work().can_go_next(), "{item} in {leather}");
    }
}

#[test]
fn a_pattern_beside_the_leather_goes_back_to_its_good_place() {
    let mut g = Game::at("key_fob", "pull_up", StepKind::ChooseLeather);
    let good = g.work().sheet().pieces[0].clone();
    g.point(Point { x: 0.0, y: 0.0 });
    g.press();
    g.point(Point { x: 40.0, y: 0.0 });
    g.frames(1);
    assert!(!g.work().off_sheet().is_empty() && !g.work().can_go_next());
    g.release();
    g.frames(1);
    assert_eq!(g.work().placed()[0].1, good.at);
    assert!(g.work().off_sheet().is_empty() && g.work().can_go_next());
}

/// A pattern lies on the good place of a different pattern. Clicks at the places that the game shows
/// put all patterns in order.
#[test]
fn a_click_sends_back_a_pattern_that_is_in_the_way() {
    let mut g = Game::at("card_holder", "veg_tan", StepKind::ChooseLeather);
    let sheet = g.work().sheet();
    let (first, last) = (&sheet.pieces[0], sheet.pieces.last().unwrap());
    let wrong = Gesture::Place { piece: first.piece.clone(), at: last.at, turn_deg: 0.0 };
    g.0.world_mut().write_message(CraftInput(wrong));
    g.frames(2);
    assert!(g.work().is_in_the_way(&sheet, &first.piece));
    for _ in 0..2 * sheet.pieces.len() {
        let Some(at) = g.work().open_pattern(&sheet) else { break };
        g.point(at);
        g.press();
        g.frames(1);
        g.release();
        g.frames(1);
    }
    assert!(g.work().can_go_next());
    let placed = g.work().placed();
    assert_eq!(placed.iter().find(|(id, ..)| *id == first.piece).unwrap().1, first.at);
}

#[test]
fn a_click_gets_a_pattern_of_an_old_save_that_is_beside_the_leather() {
    let mut work = ItemWork::start("bookmark", "carpincho", "AB").unwrap();
    let good = work.sheet().pieces[0].clone();
    let (piece, at) = (good.piece.clone(), Point { x: good.at.x, y: -70.0 });
    work.apply(Gesture::Place { piece, at, turn_deg: 0.0 }).unwrap();
    let mut g = Game::empty();
    g.0.insert_resource(Bench(work));
    g.settle();
    g.key(KeyCode::Enter);
    assert_eq!(g.work().step().unwrap().action.kind(), StepKind::ChooseLeather);
    g.point(Point { x: 0.0, y: 0.0 });
    g.press();
    g.frames(1);
    g.release();
    g.frames(1);
    let placed = g.work().placed();
    let place = placed.iter().find(|(id, ..)| *id == good.piece).unwrap();
    assert_eq!(place.1, good.at);
    g.key(KeyCode::Enter);
    assert_ne!(g.work().step().unwrap().action.kind(), StepKind::ChooseLeather);
}

// Settings

#[test]
fn an_easy_mouse_makes_smaller_errors() {
    let error = |easy_mouse: bool| {
        let mut g = Game::cut();
        g.0.insert_resource(Settings { easy_mouse, ..default() });
        let line = g.line();
        let part: Vec<Point> = (0..=20)
            .map(|i| {
                let (mm, side) = (3.0 * i as f32, if i % 2 == 0 { 2.0 } else { -2.0 });
                let (at, angle) = (point_along(&line, mm), angle_along(&line, mm));
                shifted(at, -side * angle.sin(), side * angle.cos())
            })
            .collect();
        g.drag(&part, 2.0);
        let piece = g.work().active_piece().unwrap().to_string();
        let cut = g.work().piece_view(&piece).cut_so_far[0].clone();
        assert!(path_length(&cut) > 40.0);
        cut.iter().map(|p| distance_to_path(*p, &line)).sum::<f32>() / cut.len() as f32
    };
    let (normal, easy) = (error(false), error(true));
    assert!(easy < 0.6 * normal, "{easy} {normal}");
}

#[test]
fn an_easy_mouse_reaches_a_ring_from_farther_away() {
    let hits = |easy_mouse: bool| {
        let mut g = Game::punch();
        g.0.insert_resource(Settings { easy_mouse, ..default() });
        let next = g.next();
        let (sin, cos) = next.angle_rad.sin_cos();
        g.point(shifted(next.at, -10.0 * sin, 10.0 * cos));
        g.press();
        g.frames(35);
        g.release();
        g.frames(1);
        g.work().next_hit().unwrap() != next
    };
    assert!(!hits(false) && hits(true));
}

#[test]
fn with_less_movement_the_camera_goes_to_a_view_immediately() {
    let mut g = Game::cut();
    g.0.insert_resource(Settings { less_motion: true, ..default() });
    let work = &mut g.0.world_mut().resource_mut::<Bench>().0;
    robot::play_step(work, &Player::PERFECT);
    work.apply(Gesture::NextStep).unwrap();
    g.frames(2);
    let now = g.camera();
    g.frames(5);
    assert!(g.camera().translation.distance(now.translation) < 1e-4);
}

// Follow

#[test]
fn a_fast_cut_stays_on_the_line() {
    let mut g = Game::cut();
    let line = g.line();
    let piece = g.work().active_piece().unwrap().to_string();
    g.point(line[0]);
    g.press();
    // Slow in the round corner, then 50 mm in one frame on the straight side.
    for mm in (0..=12).chain([62]) {
        g.point(point_along(&line, mm as f32));
        g.frames(1);
    }
    g.release();
    g.frames(1);
    let cut = &g.work().piece_view(&piece).cut_so_far[0];
    assert!(path_length(cut) > 61.0, "{cut:?}");
    assert!(cut.iter().all(|p| distance_to_path(*p, &line) < 0.1));
}

#[test]
fn the_knife_moves_smoothly_when_the_mouse_jumps() {
    let mut g = Game::cut();
    let line = g.line();
    let mut far = 20.0;
    g.point(point_along(&line, far));
    g.press();
    g.frames(10);
    let mut places = vec![g.pose().at];
    // A slow mouse gives a place only in each third frame.
    for frame in 0..60 {
        if frame % 3 == 0 {
            far += 2.0;
            g.point(point_along(&line, far));
        }
        g.frames(1);
        places.push(g.pose().at);
    }
    let moves: Vec<f32> = places.windows(2).map(|p| p[0].distance(p[1])).collect();
    // The mean movement is 0.67 mm in each frame.
    assert!(moves[20..].iter().all(|mm| (0.3..1.1).contains(mm)), "{moves:?}");
    g.release();
    g.frames(30);
    assert!(g.pose().at.distance(point_along(&line, far)) < 0.1);
}

#[test]
fn a_trembling_hand_cuts_a_clean_line() {
    let mut g = Game::cut();
    let line = g.line();
    let piece = g.work().active_piece().unwrap().to_string();
    g.point(point_along(&line, 20.0));
    g.press();
    for i in 0..60 {
        let p = point_along(&line, 20.0 + i as f32 * 0.8);
        let side = if i % 2 == 0 { 0.8 } else { -0.8 };
        g.point(shifted(p, side, side));
        g.frames(1);
    }
    g.release();
    g.frames(1);
    let cut = g.work().piece_view(&piece).cut_so_far[0].clone();
    let away = |p: &Point| distance_to_path(*p, &line);
    assert!(path_length(&cut) > 40.0 && cut.iter().skip(3).all(|p| away(p) < 0.35), "{cut:?}");
}

#[test]
fn a_still_knife_sends_nothing_more() {
    let mut g = Game::cut();
    g.point(g.line()[0]);
    g.press();
    g.frames(20);
    assert_eq!(g.actions().len(), 1);
}

#[test]
fn a_cut_starts_anywhere_and_goes_in_the_two_directions() {
    let mut g = Game::cut();
    let line = g.line();
    let piece = g.work().active_piece().unwrap().to_string();
    let part = |from, to| [point_along(&line, from), point_along(&line, to)];
    let lengths = |g: &Game| -> Vec<f32> {
        g.work().piece_view(&piece).cut_so_far.iter().map(|cut| path_length(cut)).collect()
    };
    let is_about = |g: &Game, wanted: &[f32]| {
        let cuts = lengths(g);
        assert_eq!(cuts.len(), wanted.len(), "{cuts:?}");
        assert!(cuts.iter().zip(wanted).all(|(a, b)| (a - b).abs() < 0.7), "{cuts:?} {wanted:?}");
    };
    g.drag(&part(35.0, 45.0), 5.0);
    is_about(&g, &[10.0]);
    g.drag(&part(25.0, 15.0), 5.0);
    is_about(&g, &[10.0, 10.0]);
    // The ring is where the last cut stopped.
    let next = g.work().next_place().unwrap().at;
    assert!(next.distance(point_along(&line, 15.0)) < 0.5, "{next:?}");
    g.drag(&part(20.0, 40.0), 5.0);
    is_about(&g, &[30.0]);
}

#[test]
fn the_knife_points_in_the_direction_of_the_cut() {
    let line = Game::cut().line();
    let part = |from, to| [point_along(&line, from), point_along(&line, to)];
    for (part, turn) in [(part(20.0, 40.0), 0.0), (part(40.0, 20.0), std::f32::consts::PI)] {
        let mut g = Game::cut();
        g.point(part[0]);
        g.press();
        g.frames(1);
        g.point(part[1]);
        // The tool comes to the mouse without a jump.
        g.frames(60);
        let wanted = angle_along(&line, 30.0) + turn;
        assert!((g.pose().angle_rad - wanted).cos() > 0.99, "{} {wanted}", g.pose().angle_rad);
        assert!(g.pose().at.distance(part[1]) < 0.1);
    }
}

#[test]
fn the_next_piece_comes_only_after_the_release() {
    let mut g = Game::at("folding_wallet", "veg_tan", StepKind::MarkStitchLine);
    let first = g.work().active_piece().unwrap().to_string();
    let line = g.line();
    g.point(line[0]);
    g.press();
    for i in 1..=60 {
        g.point(point_along(&line, path_length(&line) * i as f32 / 60.0));
        g.frames(1);
    }
    assert_eq!(g.work().active_piece(), Some(&*first));
    g.release();
    g.frames(1);
    assert_eq!(g.sent().last(), Some(&Gesture::Lift));
}

#[test]
fn loss_of_focus_stops_the_cut_and_hides_the_tool() {
    let mut g = Game::cut();
    let line = g.line();
    g.point(line[0]);
    g.press();
    g.point(point_along(&line, 10.0));
    g.frames(60);
    assert!(g.pose().visible && g.pose().effort > 0.0);
    g.lose_focus();
    g.point(point_along(&line, 20.0));
    g.frames(3);
    assert!(!g.pose().visible);
    assert_eq!(g.pose().effort, 0.0);
    // The tool stops where the mouse was before.
    let count = g.actions().len();
    let Some(Gesture::Follow { at }) = g.actions().pop() else { panic!() };
    assert!(at.distance(point_along(&line, 10.0)) < 0.1);
    assert_eq!(g.sent().last(), Some(&Gesture::Lift));
    // The player comes back with a new press.
    g.release();
    g.point(point_along(&line, 10.0));
    g.press();
    g.point(point_along(&line, 20.0));
    g.frames(1);
    assert!(g.pose().visible && g.actions().len() > count);
}

#[test]
fn a_new_window_size_stops_the_tool() {
    let mut g = Game::cut();
    let line = g.line();
    g.point(line[0]);
    g.press();
    g.frames(1);
    g.event(WindowResized { window: Entity::PLACEHOLDER, width: 800.0, height: 600.0 });
    g.point(point_along(&line, 10.0));
    g.frames(1);
    assert_eq!(g.actions().len(), 1);
}

#[test]
fn a_drag_outside_the_window_is_safe_for_each_step() {
    for kind in [
        StepKind::ChooseLeather,
        StepKind::Cut,
        StepKind::Dye,
        StepKind::Glue,
        StepKind::PunchSeam,
        StepKind::Stitch,
        StepKind::Fold,
    ] {
        let mut g = Game::at("folding_wallet", "veg_tan", kind);
        g.point(Point::default());
        g.press();
        g.frames(1);
        g.event(CursorLeft { window: Entity::PLACEHOLDER });
        for position in [Vec2::new(-900.0, 2000.0), Vec2::splat(-1e7), Vec2::splat(1e7), Vec2::NAN]
        {
            g.cursor(position);
            g.frames(1);
        }
        g.point(Point { x: 10.0, y: 10.0 });
        g.release();
        g.frames(1);
        assert!(g.sent().len() < 500, "{kind:?}: {}", g.sent().len());
        assert!(ItemWork::from_text(&g.work().to_text()).is_ok());
    }
}

#[test]
fn the_tool_hides_when_the_pointer_leaves() {
    let mut g = Game::cut();
    let p = g.line()[0];
    g.point(p);
    g.frames(1);
    assert!(g.pose().visible);
    assert!(g.pose().at.distance(p) < 0.05);
    g.event(CursorLeft { window: Entity::PLACEHOLDER });
    g.frames(1);
    assert!(!g.pose().visible);
}

// Hit

fn hits(g: &Game) -> Vec<(Point, f32, f32)> {
    let hit = |e: &Gesture| match e {
        Gesture::Hit { at, angle_rad, force } => Some((*at, *angle_rad, *force)),
        _ => None,
    };
    g.sent().iter().filter_map(hit).collect()
}

#[test]
fn one_press_and_release_sends_one_hit() {
    let mut g = Game::punch();
    let target = g.next();
    g.point(target.at);
    g.press();
    g.frames(45);
    assert!(g.sent().is_empty(), "the hit comes with the release");
    assert_eq!(g.pose().effort, 1.0);
    g.release();
    g.frames(30);
    let [Gesture::Hit { at, angle_rad, force }, Gesture::Lift] = g.sent() else {
        panic!("{:?}", g.sent())
    };
    assert!(at.distance(target.at) < 0.05);
    assert!((angle_rad - target.angle_rad).abs() < 0.01);
    assert_eq!(*force, 1.0);
}

#[test]
fn a_shorter_hold_gives_less_force() {
    let mut forces = Vec::new();
    for frames in [1, 20] {
        let mut g = Game::punch();
        g.point(g.next().at);
        g.press();
        g.frames(frames);
        g.release();
        g.frames(1);
        forces.push(hits(&g)[0].2);
    }
    assert!(0.1 < forces[0] && forces[0] < forces[1] && forces[1] < 0.8, "{forces:?}");
}

#[test]
fn the_chisel_keeps_up_to_1_mm_of_error_across_the_line() {
    for (off, kept) in [(0.6, 0.6), (3.0, 1.0)] {
        let mut g = Game::punch();
        let target = g.next();
        let (sin, cos) = (target.angle_rad - SLIT_SLANT_RAD).sin_cos();
        g.point(shifted(target.at, -off * sin, off * cos));
        g.press();
        g.release();
        g.frames(1);
        let error = hits(&g)[0].0.distance(target.at);
        assert!((error - kept).abs() < 0.05, "{off} mm gives {error} mm");
    }
}

#[test]
fn fast_clicks_count_once_and_stop_at_the_last_hole() {
    let mut g = Game::at("card_holder", "veg_tan", StepKind::Stamp);
    let Target::Hits(targets) = g.work().target() else { panic!() };
    for i in 0..targets.len() + 5 {
        g.point(targets[i.min(targets.len() - 1)].at);
        g.press();
        g.release();
    }
    g.frames(2);
    assert_eq!(hits(&g).len(), targets.len());
    assert_eq!(g.work().progress(), 1.0);
}

#[test]
fn a_second_hit_in_the_same_hole_or_far_away_does_nothing() {
    let mut g = Game::punch();
    let target = g.next().at;
    for p in [target, target, shifted(target, 0.0, 20.0)] {
        g.point(p);
        g.press();
        g.release();
        g.frames(1);
    }
    assert_eq!(hits(&g).len(), 1);
}

#[test]
fn loss_of_focus_cancels_the_hit() {
    let mut g = Game::punch();
    g.point(g.next().at);
    g.press();
    g.frames(5);
    g.lose_focus();
    g.release();
    g.frames(2);
    assert!(g.actions().is_empty());
}

#[test]
fn q_and_e_turn_the_tool() {
    let mut g = Game::punch();
    g.point(g.next().at);
    g.frames(1);
    let start = g.pose().angle_rad;
    g.0.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::KeyQ);
    g.frames(10);
    let turned = g.pose().angle_rad;
    assert!(turned > start + 0.05, "Q turns counter-clockwise");
    let mut keys = g.0.world_mut().resource_mut::<ButtonInput<KeyCode>>();
    keys.release(KeyCode::KeyQ);
    keys.press(KeyCode::KeyE);
    g.frames(10);
    assert!((g.pose().angle_rad - start).abs() < 1e-4);
}

// Pull

#[test]
fn a_pull_of_15_mm_makes_a_correct_stitch() {
    for side in [1.0, -1.0] {
        let mut g = Game::stitch();
        let next = g.work().next_place().unwrap();
        let (sin, cos) = next.angle_rad.sin_cos();
        g.point(next.at);
        g.press();
        g.frames(1);
        g.point(shifted(next.at, -15.0 * side * sin, 15.0 * side * cos));
        g.frames(2);
        assert!(g.sent().is_empty());
        assert!((g.pose().effort - 1.0).abs() < 0.02, "{}", g.pose().effort);
        g.release();
        g.frames(5);
        let [Gesture::Pull { tension }, Gesture::Lift] = g.sent() else { panic!("{:?}", g.sent()) };
        assert!((tension - 1.0).abs() < 0.02, "{tension}");
    }
}

#[test]
fn loss_of_focus_cancels_the_stitch() {
    let mut g = Game::stitch();
    let hole = g.work().next_place().unwrap().at;
    g.point(hole);
    g.press();
    g.point(shifted(hole, 0.0, 15.0));
    g.lose_focus();
    g.release();
    g.frames(2);
    assert!(g.actions().is_empty());
}

// Cover and press

#[test]
fn a_rub_leaves_no_gap_and_a_still_brush_sends_nothing() {
    let mut g = Game::at("card_holder", "veg_tan", StepKind::Glue);
    let Target::Edge(paths) = g.work().target() else { panic!() };
    let line = &paths[0].path;
    g.point(line[0]);
    g.frames(5);
    assert!(g.sent().is_empty(), "the button is up");
    g.press();
    g.frames(10);
    assert_eq!(g.actions().len(), 1);
    assert!(g.pose().effort > 0.0);
    g.release();
    g.drag(&line[..2], 100.0);
    let places: Vec<Point> = g
        .actions()
        .iter()
        .map(|a| if let Gesture::Cover { at, .. } = a { *at } else { panic!("{a:?}") })
        .collect();
    assert!(places.len() > 5);
    assert!(places.windows(2).all(|p| p[0].distance(p[1]) < 3.0), "{places:?}");
}

#[test]
fn a_longer_hold_on_the_fold_line_presses_more() {
    let mut g = Game::at("key_fob", "veg_tan", StepKind::Fold);
    let Target::Press { line, .. } = g.work().target() else { panic!() };
    g.point(line[0].lerp(line[1], 0.5));
    g.press();
    g.frames(60);
    let presses: Vec<f32> = g
        .actions()
        .iter()
        .map(|a| if let Gesture::Press { pressure, .. } = a { *pressure } else { panic!("{a:?}") })
        .collect();
    assert!(presses[0] < 0.4 && presses.windows(2).all(|p| p[0] < p[1]), "{presses:?}");
    assert_eq!(presses.last(), Some(&1.0));
    assert_eq!(g.pose().effort, 1.0);
}

// The mark

#[test]
fn the_mark_shows_the_next_place() {
    let mut g = Game::at("card_holder", "veg_tan", StepKind::Glue);
    assert_eq!(g.mark().1, Visibility::Hidden);
    let mut g = Game::cut();
    assert!(from_world(g.mark().0).distance(g.line()[0]) < 0.01);
    let mut g = Game::punch();
    for _ in 0..2 {
        g.frames(1);
        let target = g.next().at;
        let (place, visibility) = g.mark();
        assert_ne!(visibility, Visibility::Hidden);
        assert!(from_world(place).distance(target) < 0.01);
        assert!(place.y > g.top_mm() * MM_TO_WORLD);
        g.point(target);
        g.press();
        g.release();
        g.frames(1);
    }
}

// The camera

/// What the screen shows from left to right, in cm, at the centre of the picture.
fn view_width(b: &mut Game) -> f32 {
    let transform = GlobalTransform::from(b.camera());
    let top = b.top_mm();
    let world = b.0.world_mut();
    let camera = world.query::<&Camera>().single(world).unwrap();
    let edge = |x| {
        let ray = camera.viewport_to_world(&transform, Vec2::new(x, VIEW.y / 2.0)).unwrap();
        pointer_on_leather(ray, top).unwrap()
    };
    edge(0.0).distance(edge(VIEW.x)) * MM_TO_WORLD
}

#[test]
fn the_camera_moves_only_at_a_new_step_or_piece() {
    let mut b = Game::cut();
    let first = b.camera();
    b.frames(60);
    assert!(b.camera().translation.distance(first.translation) < 1e-3);
    b.work_on_piece();
    let second = b.camera();
    assert!(second.translation.distance(first.translation) > 0.5, "a new piece");
    // The player can change the view immediately.
    b.cursor(VIEW / 2.0);
    b.wheel(3.0);
    b.settle();
    assert!(b.camera().translation.y < second.translation.y * 0.8);
}

fn is_seen(b: &mut Game, p: Point) -> bool {
    let transform = GlobalTransform::from(b.camera());
    let world = b.0.world_mut();
    let camera = world.query::<&Camera>().single(world).unwrap();
    let at = camera.world_to_viewport(&transform, to_world(p, 1.0)).unwrap();
    at.cmpge(Vec2::ZERO).all() && at.cmple(VIEW).all()
}

/// The parts of the bench screen are around this space.
fn free_space() -> FreeSpace {
    FreeSpace(Rect::from_corners(VIEW * Vec2::new(0.08, 0.16), VIEW * Vec2::new(0.88, 0.76)))
}

fn is_free(b: &mut Game, p: Point) -> bool {
    let transform = GlobalTransform::from(b.camera());
    let top = b.top_mm();
    let world = b.0.world_mut();
    let camera = world.query::<&Camera>().single(world).unwrap();
    // A place behind the camera has no place in the window.
    let at = camera.world_to_viewport(&transform, to_world(p, top));
    at.is_ok_and(|at| free_space().0.contains(at))
}

/// The next place of each step is in the part of the window without sheets.
#[test]
fn the_sheets_of_the_screen_do_not_hide_the_work() {
    let items = [
        ("key_fob", "veg_tan"),
        ("card_holder", "veg_tan"),
        ("card_holder", "carpincho"),
        ("folding_wallet", "pull_up"),
        ("belt", "veg_tan"),
        ("flap_purse", "veg_tan"),
        ("ankle_boots", "pull_up"),
    ];
    for (item, leather) in items {
        let mut b = Game::empty();
        b.0.insert_resource(Settings { less_motion: true, ..default() });
        b.0.insert_resource(free_space());
        b.0.insert_resource(Bench(ItemWork::start(item, leather, "AB").unwrap()));
        while let Some(step) = b.work().step() {
            b.frames(3);
            if let Some(next) = b.work().next_place() {
                assert!(is_free(&mut b, next.at), "{item} {leather} {}: {next:?}", step.id);
            }
            let whole = view_width(&mut b) < 39.0;
            if let Target::Paths(paths) = b.work().target()
                && whole
            {
                let active = b.work().active_piece().unwrap().to_string();
                for p in paths.iter().filter(|p| p.piece == active).flat_map(|p| &p.path) {
                    assert!(is_free(&mut b, *p), "{item} {leather} {}: {p:?}", step.id);
                }
            }
            let work = &mut b.0.world_mut().resource_mut::<Bench>().0;
            robot::play_step(work, &Player::PERFECT);
            work.apply(Gesture::NextStep).unwrap();
        }
    }
}

/// A sheet can get its size after the step starts.
#[test]
fn a_new_sheet_moves_only_a_new_view() {
    let mut b = Game::cut();
    let first = b.camera();
    b.0.insert_resource(free_space());
    b.settle();
    let second = b.camera();
    assert!(second.translation.distance(first.translation) > 0.1);
    b.cursor(VIEW / 2.0);
    b.wheel(1.0);
    b.settle();
    let third = b.camera();
    b.0.insert_resource(FreeSpace(Rect::new(800.0, 0.0, 1600.0, 900.0)));
    b.settle();
    assert!(b.camera().translation.distance(third.translation) < 1e-4);
}

/// The strap of a satchel is 1 m long.
#[test]
fn the_view_goes_with_the_work_on_a_long_strap() {
    for kind in [StepKind::PunchSeam, StepKind::Stitch] {
        let mut b = Game::at("satchel", "veg_tan", kind);
        let width = view_width(&mut b);
        assert!(width < 42.0, "{width} cm is too far away for exact work");
        let mut views = 1;
        while b.work().progress() < 1.0 {
            let next = b.work().next_place().unwrap().at;
            assert!(is_seen(&mut b, next), "{kind:?}: {next:?} is not in the picture");
            let before = b.camera();
            b.work_on_piece();
            let moved = b.camera().translation.distance(before.translation);
            views += usize::from(moved > 0.1);
        }
        assert!((8..=40).contains(&views), "{kind:?}: {views} views");
    }
}

/// The player looks at another place, and the view does not go back before the next hit.
#[test]
fn the_player_can_look_away_from_the_work() {
    let mut b = Game::at("belt", "veg_tan", StepKind::PunchSeam);
    let next = b.next().at;
    b.cursor(VIEW * Vec2::new(0.98, 0.5));
    b.wheel(12.0);
    b.settle();
    let away = b.camera();
    assert!(!is_seen(&mut b, next));
    b.frames(30);
    assert!(b.camera().translation.distance(away.translation) < 1e-3);
}

/// Each target is in the window. On large work, the next place is in the window.
#[test]
fn a_new_view_shows_all_the_work() {
    let first = |item| (item, "veg_tan");
    let small = ["key_fob", "card_holder", "folding_wallet"].map(first);
    let large = [("belt", "veg_tan"), ("flap_purse", "veg_tan"), ("ankle_boots", "pull_up")];
    for (item, leather) in small.into_iter().chain(large) {
        let mut b = Game::empty();
        b.0.insert_resource(Bench(ItemWork::start(item, leather, "AB").unwrap()));
        while let Some(step) = b.work().step() {
            b.settle();
            let active = b.work().active_piece().unwrap().to_string();
            let points: Vec<Point> = match b.work().target() {
                Target::Layout { .. } => {
                    let s = b.work().sheet();
                    let (x, y) = (s.width_mm / 2.0, s.height_mm / 2.0);
                    vec![Point { x, y }, Point { x: -x, y: -y }, Point { x: -x, y }]
                }
                Target::Paths(p) | Target::Edge(p) => {
                    p.into_iter().filter(|p| p.piece == active).flat_map(|p| p.path).collect()
                }
                Target::Hits(h) => {
                    h.into_iter().filter(|h| h.piece == active).map(|h| h.at).collect()
                }
                Target::Stitches { .. } => vec![b.work().next_place().unwrap().at],
                Target::Pulls { places, .. } => places.into_iter().map(|p| p.at).collect(),
                Target::Area { outline, .. } | Target::PressArea { outline, .. } => outline,
                Target::Press { line, .. } => line.to_vec(),
                Target::Design { space, .. } => <[Point; 2]>::from(space.corners()).to_vec(),
                Target::Ground { ground, .. } => ground.outline,
            };
            let points = match b.work().next_place() {
                Some(next) if view_width(&mut b) > 39.0 => vec![next.at],
                _ => points,
            };
            for p in points {
                assert!(is_seen(&mut b, p), "{item} {}: {p:?} is not in the picture", step.id);
            }
            let work = &mut b.0.world_mut().resource_mut::<Bench>().0;
            robot::play_step(work, &Player::PERFECT);
            work.apply(Gesture::NextStep).unwrap();
        }
    }
}

#[test]
fn the_nearest_view_shows_5_cm() {
    let mut b = Game::cut();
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
    let mut b = Game::cut();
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
            let mut b = Game::cut();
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
        let mut b = Game::cut();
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
    let mut b = Game::cut();
    let line = b.line();
    b.point(line[0]);
    b.wheel(2.0);
    b.frames(1);
    b.point(line[0]);
    b.press();
    b.frames(1);
    let start = b.camera();
    b.wheel(3.0);
    b.button(MouseButton::Right, ButtonState::Pressed);
    b.cursor(VIEW / 2.0);
    b.frames(10);
    assert_eq!(b.camera(), start);
}

/// Holds a key.
fn hold(b: &mut Game, key: KeyCode, frames: usize) {
    b.0.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(key);
    b.frames(frames);
    b.0.world_mut().resource_mut::<ButtonInput<KeyCode>>().release(key);
}

fn close_up() -> Game {
    let mut b = Game::cut();
    b.cursor(VIEW / 2.0);
    b.wheel(12.0);
    b.settle();
    b
}

#[test]
fn the_keys_move_the_view_also_in_the_close_up() {
    use KeyCode::*;
    for (keys, x, z) in [
        ([KeyD, ArrowRight], 1.0, 0.0),
        ([KeyA, ArrowLeft], -1.0, 0.0),
        ([KeyW, ArrowUp], 0.0, -1.0),
        ([KeyS, ArrowDown], 0.0, 1.0),
    ] {
        for key in keys {
            let mut b = close_up();
            let start = b.camera();
            hold(&mut b, key, 32);
            b.settle();
            let moved = b.camera().translation - start.translation;
            let width = view_width(&mut b);
            // Half a second moves the picture by about a third of its width.
            assert!(
                (moved - Vec3::new(x, 0.0, z) * 0.35 * width).length() < 0.05 * width,
                "{key:?} {moved}"
            );
            assert!(b.camera().rotation.angle_between(start.rotation) < 1e-3);
        }
    }
}

#[test]
fn the_keys_reach_each_edge_of_the_piece_in_the_close_up() {
    let mut b = close_up();
    let line = b.line();
    let corner = line.iter().fold(Vec2::MIN, |m, p| m.max(Vec2::new(p.x, p.y)));
    hold(&mut b, KeyCode::KeyD, 640);
    hold(&mut b, KeyCode::KeyW, 640);
    b.settle();
    assert!(is_seen(&mut b, Point { x: corner.x, y: corner.y }));
}

#[test]
fn shift_and_the_keys_turn_the_view() {
    let mut b = Game::cut();
    let start = b.camera();
    b.0.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::ShiftLeft);
    hold(&mut b, KeyCode::ArrowRight, 32);
    b.settle();
    assert!(b.camera().rotation.angle_between(start.rotation) > 0.3);
}

#[test]
fn a_press_away_from_the_work_moves_the_leather_and_the_place_stays_below_the_mouse() {
    for button in [MouseButton::Left, MouseButton::Middle] {
        let mut b = close_up();
        let place = |b: &mut Game, at: Vec2| {
            let (camera, top) = (GlobalTransform::from(b.camera()), b.top_mm());
            let world = b.0.world_mut();
            let lens = world.query::<&Camera>().single(world).unwrap();
            pointer_on_leather(lens.viewport_to_world(&camera, at).unwrap(), top).unwrap()
        };
        let (from, to) = (VIEW / 2.0, VIEW / 2.0 + Vec2::new(-250.0, 120.0));
        assert!(distance_to_path(place(&mut b, from), &b.line()) > 12.0);
        let held = place(&mut b, from);
        b.cursor(from);
        b.button(button, ButtonState::Pressed);
        b.frames(2);
        b.cursor(to);
        b.settle();
        let now = place(&mut b, to);
        assert!(now.distance(held) < 0.2, "{button:?}: {held:?} {now:?}");
        b.button(button, ButtonState::Released);
        b.frames(1);
        let still = b.camera();
        b.cursor(from);
        b.frames(5);
        assert!(b.camera().translation.distance(still.translation) < 1e-4);
        assert!(b.actions().is_empty(), "{:?}", b.sent());
    }
}

#[test]
fn space_goes_back_to_the_work_and_c_shows_the_full_piece() {
    let mut b = Game::at("belt", "veg_tan", StepKind::PunchSeam);
    let next = b.next().at;
    let usual = b.camera();
    b.cursor(VIEW * Vec2::new(0.98, 0.5));
    b.wheel(12.0);
    b.settle();
    assert!(!is_seen(&mut b, next));
    let width = view_width(&mut b);
    b.key(KeyCode::Space);
    b.settle();
    assert!(is_seen(&mut b, next));
    assert!((view_width(&mut b) - width).abs() < 0.1, "the distance stays");
    b.key(KeyCode::Space);
    b.settle();
    assert!(b.camera().translation.distance(usual.translation) < 0.01, "the usual view");

    b.wheel(12.0);
    b.settle();
    b.key(KeyCode::KeyC);
    b.settle();
    let Target::Hits(hits) = b.work().target() else { panic!() };
    let outline = b.work().piece_view(&hits[0].piece).outline;
    assert!(outline.iter().all(|p| is_seen(&mut b, *p)));
    b.cursor(VIEW / 2.0);
    b.key(KeyCode::KeyC);
    b.settle();
    assert!(view_width(&mut b) < 7.0, "half of the full piece");
}

/// The outline of the bookmark is long and goes away from the player.
#[test]
fn a_new_view_of_long_work_shows_the_work_and_not_the_table() {
    let mut b = Game::empty();
    let mut work = ItemWork::start("bookmark", "veg_tan", "AB").unwrap();
    robot::play_step(&mut work, &Player::PERFECT);
    work.apply(Gesture::NextStep).unwrap();
    b.0.insert_resource(free_space());
    b.0.insert_resource(Bench(work));
    b.settle();
    let piece = b.work().active_piece().unwrap().to_string();
    let outline = b.work().piece_view(&piece).outline;
    let (low, high) = leather_data::shape::bounds(&outline);
    let line = |i: u8| Point { x: 0.0, y: low.y + (high.y - low.y) * f32::from(i) / 20.0 };
    let seen = (0..=20).filter(|i| is_free(&mut b, line(*i))).count();
    assert!(seen >= 13, "{seen} of 21 places are in the free part");
}

/// The player follows a side of the bookmark until it goes below the sheet at the top.
#[test]
fn the_view_moves_when_the_line_goes_on_below_a_sheet() {
    let mut b = Game::at("bookmark", "veg_tan", StepKind::Mark);
    b.0.insert_resource(free_space());
    b.key(KeyCode::Space);
    b.settle();
    let Target::Paths(paths) = b.work().target() else { panic!() };
    let long = |a: &&craft::PathTarget, b: &&craft::PathTarget| {
        path_length(&a.path).total_cmp(&path_length(&b.path))
    };
    let line = paths.iter().max_by(long).unwrap().path.clone();
    let length = path_length(&line) as usize;
    // The line can come from below the sheet. Then the player follows it in the other direction.
    let ways = [line.clone(), line.into_iter().rev().collect::<Vec<_>>()];
    let found = ways.into_iter().find_map(|line| {
        let seen: Vec<bool> =
            (0..length).map(|i| is_free(&mut b, point_along(&line, i as f32))).collect();
        let end = (30..length - 10).find(|i| {
            let is_straight = angle_along(&line, (i - 30) as f32) - angle_along(&line, *i as f32);
            seen[i - 30..*i].iter().all(|seen| *seen) && !seen[*i] && is_straight.abs() < 0.01
        })?;
        Some((line, end))
    });
    let (line, end) = found.expect("a side goes below the sheet");
    let mm = |mm: usize| point_along(&line, mm as f32);
    b.drag(&[mm(end - 25), mm(end - 2)], 3.0);
    b.settle();
    assert!(is_free(&mut b, mm(end + 8)), "the player sees where the line goes");
}

/// The tool stays at the mouse, and the leather moves below it.
#[test]
fn the_keys_move_the_leather_below_a_knife_that_cuts() {
    let mut b = Game::cut();
    let line = b.line();
    let piece = b.work().active_piece().unwrap().to_string();
    // A straight side from left to right, or from right to left.
    let is_flat = |mm: f32| angle_along(&line, mm).sin().abs() < 0.01;
    let length = path_length(&line);
    let start = (0..length as i32 - 40).map(|mm| mm as f32);
    let start = start.into_iter().find(|mm| is_flat(*mm) && is_flat(mm + 40.0)).unwrap();
    let right = angle_along(&line, start).cos() > 0.0;
    b.point(point_along(&line, start + 5.0));
    b.press();
    b.frames(1);
    hold(&mut b, if right { KeyCode::KeyD } else { KeyCode::KeyA }, 32);
    b.release();
    b.frames(1);
    let cut: f32 = b.work().piece_view(&piece).cut_so_far.iter().map(|cut| path_length(cut)).sum();
    assert!(cut > 10.0, "{cut} mm");
}

#[test]
fn a_hole_and_a_stitch_can_be_anywhere() {
    let mut g = Game::punch();
    let open = g.work().open_places();
    for i in [7, 3, 8] {
        let at = open[i].target.at;
        g.point(at);
        g.press();
        g.frames(35);
        g.release();
        g.frames(1);
        assert!(!g.work().open_places().iter().any(|open| open.place == i));
    }
    assert_eq!(g.work().open_places().len(), open.len() - 3);

    let mut g = Game::stitch();
    let open = g.work().open_places();
    let n = open[6].target.clone();
    g.point(n.at);
    g.press();
    g.frames(1);
    let (sin, cos) = n.angle_rad.sin_cos();
    g.point(shifted(n.at, -15.0 * sin, 15.0 * cos));
    g.release();
    g.frames(2);
    assert!(!g.work().open_places().iter().any(|open| open.place == 6));
    // The thread is in the holes 6 and 7, so the player can go on in the two directions.
    let places = g.work().open_places();
    let at = |i: usize| places.iter().find(|open| open.place == i).unwrap().target.at;
    assert_eq!((at(5), at(7)), (open[4].target.at, open[7].target.at));
}

/// A mouse makes each item from start to end, and the sheets of the screen never hide the work.
/// It is slow. Run four parts at the same time, with `PART=0` to `PART=3`:
/// `cargo test -p bench every_item -- --ignored --nocapture`.
/// `ITEMS=flap_purse,vest` makes only these items. `SHIFT=5` uses different leathers. `RULER=1` uses
/// the ruler.
#[test]
#[ignore]
fn every_item_can_be_made_with_the_mouse() {
    let number = |name| std::env::var(name).ok().and_then(|text| text.parse::<usize>().ok());
    let only = std::env::var("ITEMS").unwrap_or_default();
    let catalog = leather_data::catalog();
    let mut faults = Vec::new();
    for (n, item) in catalog.items.iter().enumerate() {
        let is_in = if only.is_empty() {
            number("PART").is_none_or(|part| n % 4 == part)
        } else {
            only.split(',').any(|id| id == item.id)
        };
        if !is_in {
            continue;
        }
        let can_use = |leather: &str| ItemWork::start(&item.id, leather, "AB").is_ok();
        let leathers: Vec<_> = catalog.leathers.iter().filter(|l| can_use(&l.id)).collect();
        let leather = &leathers[(n + number("SHIFT").unwrap_or(0)) % leathers.len()].id;
        let new = make_with_mouse(&item.id, leather);
        println!("{} {leather}: {} faults {new:?}", item.id, new.len());
        faults.extend(new);
    }
    assert!(faults.is_empty(), "{faults:#?}");
}

fn make_with_mouse(item: &str, leather: &str) -> Vec<String> {
    let mut faults = Vec::new();
    let mut b = Game::empty();
    b.0.insert_resource(free_space());
    b.0.insert_resource(Bench(ItemWork::start(item, leather, "AB").unwrap()));
    b.0.world_mut().resource_mut::<Ruler>().on = std::env::var("RULER").is_ok();
    b.settle();
    while let Some(step) = b.work().step() {
        let id = step.id.clone();
        let mut passes = 0;
        while b.work().progress() < 1.0 {
            // The camera starts to move one frame after the work.
            b.frames(2);
            b.settle();
            if let Some(next) = b.work().next_place()
                && !is_free(&mut b, next.at)
            {
                faults.push(format!("{item} {leather} {id}: {next:?} is hidden, pass {passes}"));
            }
            b.work_on_piece();
            passes += 1;
            if passes > 4000 {
                faults.push(format!("{item} {leather} {id}: stops at {}", b.work().progress()));
                return faults;
            }
        }
        b.key(KeyCode::Enter);
        b.settle();
        if b.work().step().is_some_and(|step| step.id == id) {
            if b.work().progress() < 1.0 {
                // The step has a different part.
                continue;
            }
            faults.push(format!("{item} {leather} {id}: no next step"));
            return faults;
        }
        let score = b.work().step_score(&id);
        if score.is_none_or(|score| score < 85) {
            faults.push(format!("{item} {leather} {id}: score {score:?}"));
        }
    }
    faults
}

// The ruler

impl Game {
    fn use_ruler(&mut self) {
        self.0.world_mut().resource_mut::<Ruler>().on = true;
        self.frames(1);
    }

    fn ruler(&self) -> &Ruler {
        self.0.world().resource::<Ruler>()
    }

    fn straights(&self) -> Vec<craft::Straight> {
        let work = self.work();
        let kind = work.step().unwrap().action.kind();
        work.target().straights(kind, work.active_piece().unwrap())
    }
}

/// A hand that is not steady: up to 5 mm beside the way.
fn waves(path: &[Point]) -> Vec<Point> {
    let length = path_length(path);
    let place = |i: usize| {
        let mm = (i as f32 * 3.0).min(length);
        let (sin, cos) = angle_along(path, mm).sin_cos();
        let off = 5.0 * (mm * 0.2).sin();
        shifted(point_along(path, mm), -off * sin, off * cos)
    };
    (0..=(length / 3.0).ceil() as usize).map(place).collect()
}

/// The largest distance of the tool from the lines of the piece.
fn largest_error(g: &Game) -> f32 {
    let line = g.line();
    let away = |gesture: &Gesture| match gesture {
        Gesture::Follow { at } => distance_to_path(*at, &line),
        _ => 0.0,
    };
    g.sent().iter().map(away).fold(0.0, f32::max)
}

#[test]
fn a_shaky_hand_cuts_a_straight_line_along_the_ruler() {
    let error = |with_ruler: bool| {
        let mut g = Game::cut();
        if with_ruler {
            g.use_ruler();
        }
        let side = g.straights()[0];
        g.drag(&waves(&[side.from, side.to]), 2.0);
        assert!(!g.actions().is_empty());
        largest_error(&g)
    };
    assert!(error(false) > 2.0, "{}", error(false));
    assert!(error(true) < 0.01, "{}", error(true));
}

#[test]
fn one_stroke_goes_around_all_corners_with_the_ruler() {
    let mut g = Game::cut();
    g.use_ruler();
    let line = g.line();
    let sides = g.straights();
    g.drag(&waves(&line), 2.0);
    // On a curve, the hand makes the line.
    for gesture in g.actions() {
        let Gesture::Follow { at } = gesture else { continue };
        let on_side = sides.iter().any(|side| side.holds(at));
        let on_curve = !sides.iter().any(|side| {
            let along = side.place_of(nearest_on_path(at, &line).unwrap().at).0;
            side.holds(nearest_on_path(at, &line).unwrap().at)
                && (4.0..side.length_mm() - 4.0).contains(&along)
        });
        assert!(on_side || on_curve, "{at:?}");
    }
    assert!(g.work().progress() > 0.2);
}

#[test]
fn a_line_has_no_step_where_the_ruler_ends() {
    let mut g = Game::cut();
    g.use_ruler();
    let line = g.line();
    let ends: Vec<Point> = g.straights().iter().flat_map(|side| [side.from, side.to]).collect();
    // The hand is 4 mm beside the line.
    let length = path_length(&line);
    let beside = |mm: f32| {
        let (sin, cos) = angle_along(&line, mm).sin_cos();
        shifted(point_along(&line, mm), 4.0 * sin, -4.0 * cos)
    };
    let path: Vec<Point> = (0..=(length as usize)).map(|mm| beside(mm as f32)).collect();
    g.drag(&path, 1.0);
    let mut near_end = 0;
    for gesture in g.actions() {
        let Gesture::Follow { at } = gesture else { continue };
        if ends.iter().any(|end| end.distance(at) < 2.0) {
            near_end += 1;
            assert!(distance_to_path(at, &line) < 0.7, "{at:?}");
        }
    }
    assert!(near_end > 8, "{near_end}");
}

#[test]
fn the_ruler_lies_on_the_line_near_the_mouse_and_stays_there() {
    let mut g = Game::cut();
    assert_eq!(*g.ruler(), Ruler::default());
    g.use_ruler();
    let first = g.ruler().lies.expect("it lies at the next line");
    for side in g.straights() {
        let middle = side.from.lerp(side.to, 0.5);
        g.point(shifted(middle, 2.0, 2.0));
        g.frames(1);
        let lies = g.ruler().lies.unwrap();
        assert!(side.nearest(lies.at).distance(lies.at) < 1.0, "{lies:?} {side:?}");
        assert!((lies.angle_rad - side.angle_rad()).sin().abs() < 1e-3);
        assert!(!g.ruler().guides);
    }
    // Away from all lines, it does not move.
    let before = g.ruler().lies;
    g.point(Point { x: 0.0, y: 0.0 });
    g.frames(1);
    assert_eq!(g.ruler().lies, before);
    g.0.world_mut().resource_mut::<Ruler>().on = false;
    g.frames(1);
    assert_eq!(g.ruler().lies, None);
    assert!(first.at.is_finite());
}

#[test]
fn the_ruler_lies_behind_the_line() {
    let mut g = Game::cut();
    g.use_ruler();
    let camera = g.camera();
    let eye = from_world(camera.translation);
    for side in g.straights() {
        g.point(side.from.lerp(side.to, 0.5));
        g.frames(1);
        let lies = g.ruler().lies.unwrap();
        let body = shifted(lies.at, -15.0 * lies.angle_rad.sin(), 15.0 * lies.angle_rad.cos());
        assert!(side.place_of(body).1 * side.place_of(eye).1 < 0.0, "{side:?}");
    }
}

#[test]
fn the_ruler_slides_along_a_long_strap() {
    let mut g = Game::at("belt", "veg_tan", StepKind::Cut);
    g.use_ruler();
    let sides = g.straights();
    let side = sides.into_iter().max_by(|a, b| a.length_mm().total_cmp(&b.length_mm())).unwrap();
    assert!(side.length_mm() > 600.0);
    let part = |mm: f32| side.at(side.length_mm() / 2.0 + mm);
    g.drag(&[part(-60.0), part(60.0)], 3.0);
    let along = |g: &Game| side.place_of(g.ruler().lies.unwrap().at).0;
    let before = along(&g);
    g.point(part(60.0));
    g.settle();
    let far = part(100.0);
    g.drag(&[part(60.0), far], 3.0);
    let tool = side.place_of(far).0;
    assert!((along(&g) - tool).abs() < 151.0, "{before} {} {tool}", along(&g));
    assert!(largest_error(&g) < 0.01);
}

#[test]
fn the_ruler_keeps_the_chisel_on_the_line() {
    let across = |with_ruler: bool| {
        let mut g = Game::punch();
        if with_ruler {
            g.use_ruler();
        }
        let row = g.straights()[0];
        let open = g.work().open_places();
        let hole = open.iter().map(|open| open.target.at).filter(|at| row.holds(*at)).nth(2);
        let (sin, cos) = row.angle_rad().sin_cos();
        g.point(shifted(hole.unwrap(), -3.0 * sin, 3.0 * cos));
        g.press();
        g.frames(35);
        g.release();
        g.frames(1);
        let at = g.sent().iter().find_map(|gesture| match gesture {
            Gesture::Hit { at, .. } => Some(*at),
            _ => None,
        });
        row.place_of(at.expect("one hit")).1.abs()
    };
    assert!(across(false) > 0.9);
    assert!(across(true) < 0.01, "{}", across(true));
}

#[test]
fn a_short_open_line_beside_a_complete_one_can_be_drawn_with_the_ruler_on() {
    let mut g = Game::at("bookmark", "pull_up", StepKind::Mark);
    g.use_ruler();
    g.work_on_step();
    assert_eq!(g.work().open_lines().len(), 0);

    // One stroke goes around the short ends of a loop, and of a strand 2 mm wide.
    for (item, leather) in [("shoulder_bag", "bridle"), ("rawhide_key_ring", "rawhide")] {
        let mut g = Game::at(item, leather, StepKind::Bevel);
        g.use_ruler();
        g.work_on_step();
    }
}

#[test]
fn the_ruler_goes_away_when_the_lines_are_complete() {
    let mut g = Game::at("key_fob", "veg_tan", StepKind::Mark);
    g.use_ruler();
    assert!(g.ruler().lies.is_some());
    g.work_on_step();
    g.frames(1);
    assert_eq!(g.ruler().lies, None);
    assert!(g.ruler().on);
}

#[test]
fn the_player_must_take_the_correct_tool() {
    #[derive(Resource, Default)]
    struct Wrong(usize);
    let mut game = Game::at("key_fob", "veg_tan", StepKind::Mark);
    game.0.init_resource::<Wrong>().add_systems(
        Last,
        |mut new: MessageReader<craft::ecs::WrongTool>, mut wrong: ResMut<Wrong>| {
            wrong.0 += new.read().count();
        },
    );
    let take = |game: &mut Game, tool: Option<&str>| {
        *game.0.world_mut().resource_mut::<craft::ecs::Picked>() =
            craft::ecs::Picked { on: true, tool: tool.map(Into::into) };
        game.frames(1);
    };
    let line = game.line();
    let before = game.actions().len();
    for (n, tool) in [None, Some("craft_knife")].into_iter().enumerate() {
        take(&mut game, tool);
        assert_eq!(game.tool(), tool);
        game.drag(&line, 6.0);
        assert_eq!(game.actions().len(), before, "{tool:?}");
        assert_eq!(game.0.world().resource::<Wrong>().0, n + 1);
    }
    take(&mut game, Some("scratch_awl"));
    game.drag(&line, 6.0);
    assert!(game.work().progress() > 0.5);
    assert_eq!(game.0.world().resource::<Wrong>().0, 2);
}
