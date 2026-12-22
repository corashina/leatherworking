//! The tool in the player's hand: the left button uses it, A and D turn it.

use std::borrow::Cow;

use bevy::prelude::*;
use bevy::window::WindowEvent;
use leather_core::ecs::{BenchCamera, BenchInput, ToolPose, Work};
use leather_core::{BenchEvent, PieceRecord, Point, Step};

use crate::cut::{Stroke, knife};
use crate::punch::{chisel_place, force, is_open};
use crate::stitch::{Pull, line_angle, needle_place};
use crate::{LEATHER_TOP_MM, ease, screen_to_leather};

const TURN_RAD_PER_S: f32 = 1.0;
/// Height of a tool that can work here, and of a tool that cannot.
const READY_MM: f32 = 1.5;
const WAIT_MM: f32 = 6.0;
const LIFT_RATE: f32 = 25.0;
/// The chisel stays in the leather for this time after a hit.
const HIT_S: f32 = 0.08;

#[derive(Resource, Default)]
pub struct Hand {
    cursor: Option<Vec2>,
    /// The window lost focus, and the player did not press a button after that.
    away: bool,
    camera_turns: bool,
    /// The turn from the normal angle of the tool.
    turn_rad: f32,
    action: Option<Action>,
    hit: Option<Hit>,
}

/// What the tool does while the player holds the left button.
enum Action {
    Cut(Stroke),
    Punch { at: Point, held_s: f32 },
    Stitch(Pull),
}

/// The last hit of the chisel, for the picture only.
struct Hit {
    at: Point,
    depth_mm: f32,
    left_s: f32,
}

/// The record as it will be after the events of this frame.
/// So a second click in one frame knows about the first.
pub struct Desk<'a> {
    pub record: Cow<'a, PieceRecord>,
    events: Vec<BenchEvent>,
}

impl Desk<'_> {
    /// Sends only an event that the record accepts.
    pub fn send(&mut self, event: BenchEvent) {
        if self.record.to_mut().apply(event).is_ok() {
            self.events.push(event);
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
        let record = &*desk.record;
        self.action = match record.step {
            Step::Cut => {
                let mut stroke = Stroke::default();
                stroke.move_to(pointer, desk);
                Some(Action::Cut(stroke))
            }
            Step::Punch => pointer
                .and_then(|p| chisel_place(p, record))
                .filter(|at| !is_open(*at, record))
                .map(|at| Action::Punch { at, held_s: 0.0 }),
            Step::Stitch => pointer.and_then(|p| {
                needle_place(p, record).map(|hole| Action::Stitch(Pull::new(p, hole, record)))
            }),
            Step::Done => None,
        };
        if self.action.is_some() {
            self.hit = None;
        }
    }

    fn move_to(&mut self, pointer: Option<Point>, desk: &mut Desk) {
        match (&mut self.action, pointer) {
            (Some(Action::Cut(stroke)), _) => stroke.move_to(pointer, desk),
            (Some(Action::Stitch(pull)), Some(p)) => pull.move_to(p),
            _ => {}
        }
    }

    fn release(&mut self, desk: &mut Desk) {
        match self.action.take() {
            Some(Action::Cut(stroke)) => stroke.end(desk),
            Some(Action::Punch { at, held_s }) => {
                let force = force(held_s);
                let angle_rad = desk.record.next_hole_angle() + self.turn_rad;
                desk.send(BenchEvent::Punch { at, angle_rad, force });
                self.hit = Some(Hit { at, depth_mm: force * LEATHER_TOP_MM, left_s: HIT_S });
            }
            Some(Action::Stitch(pull)) => {
                desk.send(BenchEvent::Stitch { tension: pull.tension() });
            }
            None => {}
        }
    }

    /// Stops without a hit or a stitch. A cut stays, and the player can continue it.
    fn stop(&mut self, desk: &mut Desk) {
        if let Some(Action::Cut(stroke)) = self.action.take() {
            stroke.end(desk);
        }
    }

    /// `lift_mm` is the height that the tool goes to.
    fn pose(&self, pointer: Point, record: &PieceRecord) -> ToolPose {
        let (at, angle_rad, lift_mm, effort) = match (&self.action, record.step) {
            (Some(Action::Punch { at, held_s }), _) => {
                (*at, record.next_hole_angle(), 0.0, force(*held_s))
            }
            (Some(Action::Stitch(pull)), _) => {
                let at = pull.needle();
                let tension = pull.tension();
                (at, line_angle(at, record) + std::f32::consts::FRAC_PI_2, WAIT_MM, tension)
            }
            (Some(Action::Cut(stroke)), _) if stroke.in_leather => {
                let (at, angle) = knife(pointer, true, record);
                (at, angle, -LEATHER_TOP_MM, 1.0)
            }
            (_, Step::Cut) => {
                let (at, angle) = knife(pointer, false, record);
                (at, angle, READY_MM, 0.0)
            }
            (_, Step::Punch) => {
                let place = chisel_place(pointer, record);
                let lift = if place.is_some() { READY_MM } else { WAIT_MM };
                (place.unwrap_or(pointer), record.next_hole_angle(), lift, 0.0)
            }
            (_, Step::Stitch | Step::Done) => {
                let place = needle_place(pointer, record);
                let lift = if place.is_some() { READY_MM } else { WAIT_MM };
                let at = place.unwrap_or(pointer);
                (at, line_angle(at, record) + std::f32::consts::FRAC_PI_2, lift, 0.0)
            }
        };
        ToolPose { visible: true, at, angle_rad: angle_rad + self.turn_rad, lift_mm, effort }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn use_tool(
    mut events: MessageReader<WindowEvent>,
    mut hand: ResMut<Hand>,
    mut pose: ResMut<ToolPose>,
    mut out: MessageWriter<BenchInput>,
    keys: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,
    work: Res<Work>,
    camera: Single<(&Camera, &Transform), With<BenchCamera>>,
) {
    let (camera, transform) = *camera;
    let hand = &mut *hand;
    let seconds = time.delta_secs();
    let mut desk = Desk { record: Cow::Borrowed(&work.0), events: Vec::new() };
    let on_leather =
        |cursor: Option<Vec2>| cursor.and_then(|c| screen_to_leather(camera, transform, c));

    let turn = f32::from(keys.pressed(KeyCode::KeyA)) - f32::from(keys.pressed(KeyCode::KeyD));
    hand.turn_rad += turn * TURN_RAD_PER_S * seconds;
    if let Some(Action::Punch { held_s, .. }) = &mut hand.action {
        *held_s += seconds;
    }

    for event in events.read() {
        match event {
            WindowEvent::CursorMoved(moved) => {
                hand.cursor = Some(moved.position);
                hand.move_to(on_leather(hand.cursor), &mut desk);
            }
            WindowEvent::CursorLeft(_) if hand.action.is_none() => hand.cursor = None,
            WindowEvent::MouseButtonInput(input) => {
                match (input.button, input.state.is_pressed()) {
                    (MouseButton::Left, true) => hand.press(on_leather(hand.cursor), &mut desk),
                    (MouseButton::Left, false) => hand.release(&mut desk),
                    (MouseButton::Right, pressed) => {
                        hand.camera_turns = pressed && hand.action.is_none();
                    }
                    _ => {}
                }
            }
            WindowEvent::WindowFocused(focus) => {
                hand.away = !focus.focused;
                if hand.away {
                    hand.camera_turns = false;
                    hand.stop(&mut desk);
                }
            }
            WindowEvent::WindowResized(_) => hand.stop(&mut desk),
            _ => {}
        }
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

    let pointer = on_leather(hand.cursor);
    let mut next = match pointer {
        Some(p) if !hand.away && desk.record.step != Step::Done => hand.pose(p, &desk.record),
        _ => ToolPose { visible: false, effort: 0.0, ..pose.clone() },
    };
    next.lift_mm = pose.lift_mm + (next.lift_mm - pose.lift_mm) * ease(LIFT_RATE, seconds);
    if let Some(hit) = &mut hand.hit {
        (next.at, next.lift_mm) = (hit.at, -hit.depth_mm);
        hit.left_s -= seconds;
        if hit.left_s <= 0.0 {
            hand.hit = None;
        }
    }
    pose.set_if_neq(next);
    out.write_batch(desk.events.into_iter().map(BenchInput));
}
