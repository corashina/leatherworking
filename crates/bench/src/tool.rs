//! The tool in the player's hand: the left button uses it, Q and E turn it.

use std::borrow::Cow;
use std::f32::consts::FRAC_PI_2;

use bevy::input_focus::InputFocus;
use bevy::prelude::*;
use bevy::window::WindowEvent;
use craft::ecs::{Bench, CraftInput, HeldTool, Picked, Quick, WrongTool};
use craft::{Change, Gesture, ItemWork, Target};
use leather_core::Point;
use leather_core::ecs::{BenchCamera, Ruler, ToolPose, from_world};
use leather_data::StepKind;

use crate::camera::wheel_lines;
use crate::easy::steady;
use crate::follow::{self, Stroke, on_line};
use crate::goal::{CurrentGoal, Goal};
use crate::hit::{FULL_FORCE_S, HitPlace, REACH_MM, force, hit_place};
use crate::place::{DesignDrag, Drag, put_others_aside};
use crate::pull::{Pull, needle_place};
use crate::rub::{Rub, can_start, edge_angle, is_near};
use crate::ruler::{Guide, corner};
use crate::{Ui, ease, screen_to_leather};

const TURN_RAD_PER_S: f32 = 1.0;
/// Height of a tool that can work here, and of a tool that cannot.
const READY_MM: f32 = 1.5;
const WAIT_MM: f32 = 6.0;
const LIFT_RATE: f32 = 25.0;
/// The tool stays in the leather for this time after a hit.
const HIT_S: f32 = 0.08;

#[derive(Resource, Default)]
pub struct Hand {
    cursor: Option<Vec2>,
    /// The window lost focus, and the player did not press a button after that.
    away: bool,
    camera_turns: bool,
    /// The turn from the normal angle of the tool.
    turn_rad: f32,
    /// The step of `turn_rad`.
    step: Option<String>,
    action: Option<Action>,
    hit: Option<Hit>,
    /// The place where a press works now. `None` when it is the same as the usual next place.
    pub here: Option<Point>,
    /// The tool worked on a line in the last frame.
    on_line: bool,
    /// How far the tool still is from its place, after a press or a release.
    aside: Vec2,
    /// The player holds the left button away from the work, so the mouse moves the leather.
    pub grabs: bool,
    /// The ruler. It does nothing when the player does not use it.
    guide: Guide,
}

/// True when a press at this place uses the tool. A press at a different place moves the leather.
pub fn can_work(pointer: Point, goal: &Goal, easy: bool) -> bool {
    let p = if easy { steady(pointer, goal) } else { pointer };
    match &goal.target {
        Target::Layout { .. } => true,
        Target::Design { laid, .. } => laid.is_some(),
        Target::Paths(_) => follow::is_near(p, goal),
        // Near a hole that is done, the press does nothing.
        Target::Hits(_) => {
            hit_place(p, goal).is_some() || goal.done.iter().any(|done| done.distance(p) < REACH_MM)
        }
        Target::Stitches { .. } | Target::Pulls { .. } => needle_place(p, goal).is_some(),
        Target::Edge(_)
        | Target::Area { .. }
        | Target::Ground { .. }
        | Target::Press { .. }
        | Target::PressArea { .. } => can_start(p, goal),
    }
}

/// What the tool does while the player holds the left button.
enum Action {
    Place(Drag),
    Design(DesignDrag),
    Follow(Stroke),
    Hit { place: HitPlace, held_s: f32 },
    Pull(Pull),
    Rub(Rub),
}

/// The last hit, for the picture only.
struct Hit {
    at: Point,
    depth_mm: f32,
    left_s: f32,
}

/// The item as it will be after the gestures of this frame.
/// So a second click in one frame knows about the first.
pub struct Desk<'a> {
    pub work: Cow<'a, ItemWork>,
    pub goal: Cow<'a, Option<Goal>>,
    gestures: Vec<Gesture>,
}

impl Desk<'_> {
    /// Sends only a gesture that the item accepts. `None`: the item did not accept it.
    pub fn send(&mut self, gesture: Gesture) -> Option<Change> {
        // A dab is slow to calculate, and no other gesture of this frame needs it.
        let dab = matches!(gesture, Gesture::Cover { .. } | Gesture::Press { .. });
        let change =
            if dab { Change::Marked } else { self.work.to_mut().apply(gesture.clone()).ok()? };
        // The place on a line comes from the pointer, not from the goal.
        if !dab && !matches!(gesture, Gesture::Follow { .. }) {
            let goal = Goal::read(&self.work, self.goal.as_ref().as_ref());
            self.goal = Cow::Owned(goal);
        }
        self.gestures.push(gesture);
        Some(change)
    }

    /// The next hit or pull is at this place. It sends nothing when the work goes on there anyway.
    fn go_to(&mut self, place: usize) {
        let is_next = |goal: &Goal| {
            let open = goal.open.iter().find(|open| open.place == place);
            open.is_some_and(|open| goal.next.as_ref() == Some(&open.target))
        };
        if !self.goal.as_ref().as_ref().is_some_and(is_next) {
            self.send(Gesture::GoTo { place });
        }
    }

    /// Sends a gesture also when it is too early. Then `app` tells the player why.
    fn ask(&mut self, gesture: Gesture) {
        if self.send(gesture.clone()).is_none() {
            self.gestures.push(gesture);
        }
    }
}

impl Hand {
    fn press(&mut self, pointer: Option<Point>, desk: &mut Desk) {
        self.stop(desk);
        self.away = false;
        if self.camera_turns {
            return;
        }
        put_others_aside(desk);
        let Some(goal) = desk.goal.as_ref().as_ref() else { return };
        self.action = match &goal.target {
            Target::Layout { .. } => pointer.and_then(|p| Drag::new(p, desk)).map(Action::Place),
            Target::Design { .. } => {
                pointer.and_then(|p| DesignDrag::new(p, goal)).map(Action::Design)
            }
            Target::Paths(_) => Some(Action::Follow(Stroke::default())),
            Target::Hits(_) => {
                let place = pointer.and_then(|p| hit_place(p, goal));
                place.map(|place| Action::Hit { place, held_s: 0.0 })
            }
            Target::Stitches { .. } | Target::Pulls { .. } => {
                pointer.and_then(|p| Pull::new(p, goal)).map(Action::Pull)
            }
            Target::Edge(_)
            | Target::Area { .. }
            | Target::Ground { .. }
            | Target::Press { .. }
            | Target::PressArea { .. } => Some(Action::Rub(Rub::default())),
        };
        if self.action.is_some() {
            self.hit = None;
        }
        self.move_to(pointer, desk);
    }

    fn move_to(&mut self, pointer: Option<Point>, desk: &mut Desk) {
        match (&mut self.action, pointer) {
            (Some(Action::Follow(stroke)), _) => stroke.move_to(pointer, desk),
            (Some(Action::Rub(rub)), _) => rub.move_to(pointer, desk),
            (Some(Action::Pull(pull)), Some(p)) => pull.move_to(p),
            (Some(Action::Place(drag)), Some(p)) => drag.move_to(p),
            (Some(Action::Design(drag)), Some(p)) => drag.move_to(p),
            _ => {}
        }
    }

    /// Moves the ruler and the tool. `p` is the place of the mouse. `to`: the tool goes there when it
    /// is not on the ruler.
    fn follow_ruler(&mut self, p: Option<Point>, to: Option<Point>, desk: &mut Desk, eye: Point) {
        let old = self.guide.line();
        let (mut way, mut to) = (Vec::new(), to);
        if let Some(goal) = desk.goal.as_ref() {
            self.guide.put(p, goal, true, eye);
            way = p.map_or(way, |p| corner(old, self.guide.line(), p, goal));
            to = p.and_then(|p| self.guide.on_line(p, goal)).or(to);
        }
        if let Some(Action::Follow(stroke)) = &mut self.action {
            for place in way {
                // The tool ends its way on the old side before it goes up.
                if place.is_none() {
                    stroke.finish(desk);
                }
                // On a complete piece, `Lift` opens the next piece below the tool.
                if place.is_none() && !desk.work.open_lines().is_empty() {
                    desk.send(Gesture::Lift);
                }
                stroke.move_to(place, desk);
            }
        }
        self.move_to(to, desk);
    }

    fn release(&mut self, desk: &mut Desk) {
        match &mut self.action {
            Some(Action::Hit { place, held_s }) => {
                let (HitPlace { place, at, angle_rad }, force) = (*place, force(*held_s));
                if let Some(goal) = desk.goal.as_ref() {
                    let depth_mm = force * hit_depth_mm(goal);
                    let angle_rad = angle_rad + self.turn_rad;
                    desk.go_to(place);
                    desk.send(Gesture::Hit { at, angle_rad, force });
                    self.hit = Some(Hit { at, depth_mm, left_s: HIT_S });
                }
            }
            Some(Action::Pull(pull)) => {
                let (place, tension) = (pull.needle.place, pull.tension());
                desk.go_to(place);
                desk.send(Gesture::Pull { tension });
            }
            _ => {}
        }
        self.stop(desk);
    }

    /// In rush mode, a hit is complete at the press, and a stitch when the thread is long enough.
    fn finish_fast(&mut self, desk: &mut Desk) {
        let is_done = match &mut self.action {
            Some(Action::Hit { held_s, .. }) => {
                *held_s = FULL_FORCE_S;
                true
            }
            Some(Action::Pull(pull)) => pull.stop_at_correct(),
            _ => false,
        };
        if is_done {
            self.release(desk);
        }
    }

    /// Lifts the tool without a hit or a stitch. All other work stays.
    fn stop(&mut self, desk: &mut Desk) {
        match &mut self.action {
            Some(Action::Place(drag)) => drag.release(desk),
            Some(Action::Design(drag)) => drag.send(desk),
            Some(Action::Follow(stroke)) => stroke.finish(desk),
            _ => {}
        }
        if self.action.take().is_some() {
            desk.send(Gesture::Lift);
        }
    }

    /// The new place of the pattern or the design that the player drags.
    fn send_place(&mut self, desk: &mut Desk) {
        match &mut self.action {
            Some(Action::Place(drag)) => drag.send(desk),
            Some(Action::Design(drag)) => drag.send(desk),
            _ => {}
        }
    }

    /// The tool on a line turns slowly. It also goes slowly from the mouse to the line at a press,
    /// and back at the release.
    fn slide(&mut self, next: &mut ToolPose, old: &ToolPose, seconds: f32) {
        const TURN_RATE: f32 = 16.0;
        const SLIDE_RATE: f32 = 25.0;
        const LONGEST_MM: f32 = 15.0;
        let works = matches!(self.action, Some(Action::Follow(_)));
        if !old.visible {
            (self.on_line, self.aside) = (works, Vec2::ZERO);
            return;
        }
        let turn = next.angle_rad - old.angle_rad;
        let turn = turn.sin().atan2(turn.cos());
        next.angle_rad -= turn * (1.0 - ease(TURN_RATE, seconds));
        if works != self.on_line {
            self.on_line = works;
            self.aside = Vec2::new(old.at.x - next.at.x, old.at.y - next.at.y);
            if self.aside.length() > LONGEST_MM {
                self.aside = Vec2::ZERO;
            }
        }
        self.aside *= 1.0 - ease(SLIDE_RATE, seconds);
        next.at.x += self.aside.x;
        next.at.y += self.aside.y;
    }

    /// `lift_mm` is the height that the tool goes to.
    fn pose(&self, pointer: Point, goal: &Goal, work: &ItemWork) -> ToolPose {
        let lift = |ready: bool| if ready { READY_MM } else { WAIT_MM };
        let next_angle = goal.next.as_ref().map_or(0.0, |n| n.angle_rad);
        let (at, angle_rad, lift_mm, effort) = match (&self.action, &goal.target) {
            (Some(Action::Hit { place, held_s }), _) => {
                (place.at, place.angle_rad, 0.0, force(*held_s))
            }
            (Some(Action::Pull(pull)), _) => {
                (pull.at(), pull.needle.line_angle + FRAC_PI_2, WAIT_MM, pull.tension())
            }
            (Some(Action::Follow(_)), _)
                if follow::is_near(pointer, goal) && work.on_line().is_some() =>
            {
                let (at, angle) = work.on_line().unwrap_or((pointer, 0.0));
                let depth_mm = if goal.kind == StepKind::Cut { goal.top_mm } else { 0.0 };
                (at, angle, -depth_mm, 1.0)
            }
            (Some(Action::Rub(rub)), _) if is_near(pointer, goal) => {
                (pointer, edge_angle(pointer, goal), 0.0, rub.pressure(goal))
            }
            (Some(Action::Place(drag)), _) => (pointer, drag.turn_rad(), READY_MM, 1.0),
            (_, Target::Layout { .. } | Target::Design { .. }) => (pointer, 0.0, READY_MM, 0.0),
            (_, Target::Paths(_)) => {
                let line = on_line(pointer, goal);
                (pointer, line.map_or(0.0, |line| line.1), lift(line.is_some()), 0.0)
            }
            (_, Target::Hits(_)) => {
                let place = hit_place(pointer, goal);
                let (at, angle) = place.map_or((pointer, next_angle), |p| (p.at, p.angle_rad));
                (at, angle, lift(place.is_some()), 0.0)
            }
            (_, Target::Stitches { .. } | Target::Pulls { .. }) => {
                let place = needle_place(pointer, goal);
                let (at, angle) = place.map_or((pointer, next_angle), |p| (p.hole, p.line_angle));
                (at, angle + FRAC_PI_2, lift(place.is_some()), 0.0)
            }
            (
                _,
                Target::Edge(_)
                | Target::Area { .. }
                | Target::Ground { .. }
                | Target::Press { .. }
                | Target::PressArea { .. },
            ) => (pointer, edge_angle(pointer, goal), lift(is_near(pointer, goal)), 0.0),
        };
        ToolPose { visible: true, at, angle_rad: angle_rad + self.turn_rad, lift_mm, effort }
    }
}

/// The place where a press works now, for the ring. `None` when the tool cannot work here.
fn place_here(pointer: Point, goal: &Goal) -> Option<Point> {
    match &goal.target {
        Target::Paths(_) => on_line(pointer, goal).map(|line| line.0),
        Target::Hits(_) => {
            let place = hit_place(pointer, goal)?.place;
            goal.open.iter().find(|open| open.place == place).map(|open| open.target.at)
        }
        Target::Stitches { .. } | Target::Pulls { .. } => {
            needle_place(pointer, goal).map(|needle| needle.hole)
        }
        _ => None,
    }
}

/// How deep the hardest hit goes. A stamp and a rivet setter stay on the leather.
fn hit_depth_mm(goal: &Goal) -> f32 {
    match goal.kind {
        StepKind::PunchSeam | StepKind::PunchRound => goal.top_mm,
        StepKind::Stamp | StepKind::Decorate => goal.top_mm * 0.3,
        _ => 0.0,
    }
}

#[allow(clippy::too_many_arguments)]
pub fn use_tool(
    mut events: MessageReader<WindowEvent>,
    mut hand: ResMut<Hand>,
    mut pose: ResMut<ToolPose>,
    mut held: ResMut<HeldTool>,
    mut out: MessageWriter<CraftInput>,
    (picked, quick): (Res<Picked>, Res<Quick>),
    mut wrong: MessageWriter<WrongTool>,
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    bench: Option<Res<Bench>>,
    goal: Res<CurrentGoal>,
    ui: Ui,
    focus: Option<Res<InputFocus>>,
    windows: Query<(), With<Window>>,
    mut ruler: ResMut<Ruler>,
    camera: Single<(&Camera, Ref<Transform>), With<BenchCamera>>,
) {
    let (camera, transform) = (camera.0, &camera.1);
    let view_moves = transform.is_changed();
    let hand = &mut *hand;
    let seconds = time.delta_secs();
    let correct = goal.0.as_ref().and_then(|g| g.tool.as_deref());
    let in_hand = picked.in_hand(correct);
    let is_correct = in_hand == correct;
    held.set_if_neq(HeldTool(in_hand.map(Into::into)));

    let (Some(bench), Some(top_mm)) = (bench, goal.0.as_ref().map(|g| g.top_mm)) else {
        // Nothing to work on. Only the place of the mouse is important.
        for event in events.read() {
            if let WindowEvent::CursorMoved(moved) = event {
                hand.cursor = Some(moved.position);
            }
        }
        *hand = Hand { cursor: hand.cursor, ..default() };
        ruler.set_if_neq(Ruler { on: ruler.on, ..default() });
        pose.set_if_neq(ToolPose { visible: false, effort: 0.0, ..pose.clone() });
        return;
    };
    let mut desk =
        Desk { work: Cow::Borrowed(&bench.0), goal: Cow::Borrowed(&goal.0), gestures: Vec::new() };
    let on_leather =
        |cursor: Option<Vec2>| cursor.and_then(|c| screen_to_leather(camera, transform, c, top_mm));
    let easy = ui.is_easy();
    // The length of a pull is the force, so it stays exact.
    let aim = |hand: &Hand, desk: &Desk| {
        let pointer = on_leather(hand.cursor)?;
        let pulls = matches!(hand.action, Some(Action::Pull(_)));
        let goal = desk.goal.as_ref().as_ref().filter(|_| easy && !pulls);
        Some(goal.map_or(pointer, |goal| steady(pointer, goal)))
    };
    let eye = from_world(transform.translation);
    if !ruler.on {
        hand.guide = Guide::default();
    }

    let active = ui.bench_is_active();
    if !active || !is_correct {
        hand.stop(&mut desk);
    }
    let step = goal.0.as_ref().map(|g| g.view.1.clone());
    if hand.step != step {
        // The new step can come while the button is down. Its tool waits for a new press.
        hand.stop(&mut desk);
        (hand.step, hand.turn_rad, hand.hit) = (step, 0.0, None);
    }
    let turn = f32::from(keys.pressed(KeyCode::KeyQ)) - f32::from(keys.pressed(KeyCode::KeyE));
    if active && !matches!(hand.action, Some(Action::Place(_) | Action::Design(_))) {
        hand.turn_rad += turn * TURN_RAD_PER_S * seconds;
    }
    match &mut hand.action {
        Some(Action::Hit { held_s, .. }) => *held_s += seconds,
        Some(Action::Rub(rub)) => rub.hold(seconds, &mut desk),
        Some(Action::Place(drag)) if keys.just_pressed(KeyCode::KeyR) => drag.turn(90.0),
        Some(Action::Design(drag)) if keys.just_pressed(KeyCode::KeyR) => drag.turn_lines(1.0),
        _ => {}
    }

    for event in events.read() {
        match event {
            WindowEvent::CursorMoved(moved) => {
                hand.cursor = Some(moved.position);
                let pointer = aim(hand, &desk);
                if ruler.on && matches!(hand.action, Some(Action::Follow(_))) {
                    hand.follow_ruler(on_leather(hand.cursor), pointer, &mut desk, eye);
                } else {
                    hand.move_to(pointer, &mut desk);
                }
                if quick.0 {
                    hand.finish_fast(&mut desk);
                }
            }
            WindowEvent::CursorLeft(_) if hand.action.is_none() => hand.cursor = None,
            WindowEvent::MouseWheel(wheel) => match &mut hand.action {
                Some(Action::Place(drag)) => drag.turn_lines(wheel_lines(wheel)),
                Some(Action::Design(drag)) => drag.turn_lines(wheel_lines(wheel)),
                _ => {}
            },
            WindowEvent::MouseButtonInput(input) => {
                match (input.button, input.state.is_pressed()) {
                    // A drag that started on the leather continues over a sheet.
                    (MouseButton::Left, true) if ui.takes_mouse() => {
                        // At a different place, `move_camera` moves the leather.
                        let raw = on_leather(hand.cursor);
                        let works = raw.zip(desk.goal.as_ref().as_ref());
                        let works = works.is_some_and(|(p, goal)| can_work(p, goal, easy));
                        if works && !is_correct {
                            if !hand.camera_turns {
                                wrong.write(WrongTool);
                            }
                        } else if works {
                            let mut pointer = aim(hand, &desk);
                            if let Some(goal) = desk.goal.as_ref().as_ref().filter(|_| ruler.on) {
                                hand.guide.put(raw, goal, false, eye);
                                pointer = raw.and_then(|p| hand.guide.on_line(p, goal)).or(pointer);
                            }
                            hand.press(pointer, &mut desk);
                            if quick.0 {
                                hand.finish_fast(&mut desk);
                            }
                        } else {
                            (hand.away, hand.grabs) = (false, !hand.camera_turns);
                        }
                    }
                    (MouseButton::Left, false) => {
                        hand.grabs = false;
                        hand.release(&mut desk);
                    }
                    (MouseButton::Right, pressed) => {
                        hand.camera_turns = pressed && hand.action.is_none() && ui.takes_mouse();
                    }
                    _ => {}
                }
            }
            WindowEvent::WindowFocused(focus) => {
                hand.away = !focus.focused;
                if hand.away {
                    (hand.camera_turns, hand.grabs) = (false, false);
                    hand.stop(&mut desk);
                }
            }
            WindowEvent::WindowResized(_) => hand.stop(&mut desk),
            _ => {}
        }
    }
    // The keys move the leather below a tool that works. The tool stays at the mouse.
    if view_moves && matches!(hand.action, Some(Action::Follow(_) | Action::Rub(_))) {
        let pointer = aim(hand, &desk);
        if ruler.on && matches!(hand.action, Some(Action::Follow(_))) {
            hand.follow_ruler(on_leather(hand.cursor), pointer, &mut desk, eye);
        } else {
            hand.move_to(pointer, &mut desk);
        }
    }
    if let Some(Action::Follow(stroke)) = &mut hand.action {
        stroke.glide(seconds, &mut desk);
    }
    // One place in each frame is sufficient for the picture.
    hand.send_place(&mut desk);

    // Enter on a button of the interface is for that button.
    let on_button = focus.and_then(|f| f.get()).is_some_and(|entity| !windows.contains(entity));
    if quick.0 {
        // `app` opens the next piece by itself.
    } else if active && !on_button && keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter])
    {
        hand.stop(&mut desk);
        desk.ask(Gesture::NextStep);
    } else if active && keys.just_pressed(KeyCode::KeyF) && desk.work.can_finish_row() {
        hand.stop(&mut desk);
        desk.send(Gesture::FinishRow);
    }

    let in_window = |c: &Vec2| {
        camera
            .logical_viewport_size()
            .is_some_and(|size| c.cmpge(Vec2::ZERO).all() && c.cmple(size).all())
    };
    // After a release outside the window, no `CursorLeft` comes.
    if hand.action.is_none() {
        hand.cursor = hand.cursor.filter(in_window);
    }

    let mut pointer = aim(hand, &desk);
    // On a button or a sheet, the tool hides unless a drag is still in progress.
    let shows = active && !hand.away && (hand.action.is_some() || ui.takes_mouse());
    let mut place = None;
    if let Some(goal) = desk.goal.as_ref().as_ref().filter(|_| ruler.on) {
        let raw = on_leather(hand.cursor).filter(|_| shows);
        if hand.action.is_none() {
            hand.guide.put(raw, goal, false, eye);
        }
        pointer = raw.and_then(|p| hand.guide.on_line(p, goal)).or(pointer);
        place = hand.guide.place(goal);
    }
    let guides = hand.action.is_some() && hand.guide.line().is_some();
    ruler.set_if_neq(Ruler { on: ruler.on, lies: place, guides });
    let mut next = match (pointer, desk.goal.as_ref()) {
        (Some(p), Some(goal)) if shows => hand.pose(p, goal, &desk.work),
        _ => ToolPose { visible: false, effort: 0.0, ..pose.clone() },
    };
    let here = pointer.zip(desk.goal.as_ref().as_ref()).filter(|_| shows);
    let here = here.filter(|_| hand.action.is_none()).and_then(|(p, goal)| {
        place_here(p, goal).filter(|at| goal.next.as_ref().is_none_or(|next| next.at != *at))
    });
    if hand.here != here {
        hand.here = here;
    }
    if next.visible && desk.goal.iter().any(|goal| matches!(goal.target, Target::Paths(_))) {
        hand.slide(&mut next, &pose, seconds);
    }
    next.lift_mm = pose.lift_mm + (next.lift_mm - pose.lift_mm) * ease(LIFT_RATE, seconds);
    if let Some(hit) = &mut hand.hit {
        (next.at, next.lift_mm) = (hit.at, -hit.depth_mm);
        hit.left_s -= seconds;
        if hit.left_s <= 0.0 {
            hand.hit = None;
        }
    }
    pose.set_if_neq(next);
    out.write_batch(desk.gestures.into_iter().map(CraftInput));
}
