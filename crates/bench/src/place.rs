//! Drag a pattern on the sheet. The wheel or R turns it.

use craft::{Gesture, Target};
use leather_core::{Point, polygon_contains};
use leather_data::Laid;

use crate::goal::Goal;
use crate::tool::Desk;

const TURN_DEG_PER_LINE: f32 = 15.0;
/// The centre of a pattern can be this far from the sheet.
const ASIDE_MM: f32 = 60.0;

/// One movement of a pattern, from press to release.
pub struct Drag {
    piece: String,
    /// The place in the pattern that the player holds.
    grip: Point,
    turn_deg: f32,
    pointer: Point,
    /// The last place that was sent.
    sent: Option<(Point, f32)>,
}

impl Drag {
    /// Takes the pattern below the pointer, or the next pattern that is not on the sheet.
    pub fn new(pointer: Point, desk: &Desk) -> Option<Self> {
        let goal = desk.goal.as_ref().as_ref()?;
        let Target::Layout { pieces } = &goal.target else { return None };
        let job = desk.work.job();
        let half = goal.half_sheet();
        let on_sheet = Point { x: pointer.x + half.x, y: pointer.y + half.y };
        let placed = desk.work.placed();
        // The last pattern is on top.
        for (piece, at, turn_deg) in placed.iter().rev() {
            let from = Point { x: on_sheet.x - at.x, y: on_sheet.y - at.y };
            let grip = turned(from, -turn_deg);
            if job.piece(piece).is_some_and(|p| polygon_contains(job.cut_outline(p), grip)) {
                let sent = Some((*at, *turn_deg));
                return Some(Self {
                    piece: piece.clone(),
                    grip,
                    turn_deg: *turn_deg,
                    pointer,
                    sent,
                });
            }
        }
        let next = pieces.iter().find(|p| !placed.iter().any(|(id, ..)| id == *p))?;
        let grip = Point::default();
        Some(Self { piece: next.clone(), grip, turn_deg: 0.0, pointer, sent: None })
    }

    pub fn move_to(&mut self, pointer: Point) {
        self.pointer = pointer;
    }

    pub fn turn_lines(&mut self, lines: f32) {
        if lines.is_finite() {
            self.turn(lines * TURN_DEG_PER_LINE);
        }
    }

    pub fn turn(&mut self, degrees: f32) {
        self.turn_deg = (self.turn_deg + degrees).rem_euclid(360.0);
    }

    /// Sends the new place, so the player sees the pattern move. It sends nothing without movement.
    pub fn send(&mut self, desk: &mut Desk) {
        let Some(goal) = desk.goal.as_ref() else { return };
        let half = goal.half_sheet();
        let grip = turned(self.grip, self.turn_deg);
        let at = Point {
            x: (self.pointer.x - grip.x + half.x).clamp(-ASIDE_MM, 2.0 * half.x + ASIDE_MM),
            y: (self.pointer.y - grip.y + half.y).clamp(-ASIDE_MM, 2.0 * half.y + ASIDE_MM),
        };
        let same = |(p, turn): (Point, f32)| p.distance(at) < 0.1 && turn == self.turn_deg;
        if !self.sent.is_some_and(same) {
            self.sent = Some((at, self.turn_deg));
            desk.send(Gesture::Place { piece: self.piece.clone(), at, turn_deg: self.turn_deg });
        }
    }

    pub fn turn_rad(&self) -> f32 {
        self.turn_deg.to_radians()
    }
}

/// One movement of a design on the leather. `craft` keeps it in its space.
pub struct DesignDrag {
    id: String,
    /// The place of the design when the pointer is at 0,0.
    grip: Point,
    laid: Laid,
    sent: Laid,
}

impl DesignDrag {
    /// The player can press at each place of the leather. `None`: there is no design yet.
    pub fn new(pointer: Point, goal: &Goal) -> Option<Self> {
        let Target::Design { laid: Some((id, laid)), .. } = &goal.target else { return None };
        let grip = Point { x: laid.at.x - pointer.x, y: laid.at.y - pointer.y };
        Some(Self { id: id.clone(), grip, laid: *laid, sent: *laid })
    }

    pub fn move_to(&mut self, pointer: Point) {
        self.laid.at = Point { x: pointer.x + self.grip.x, y: pointer.y + self.grip.y };
    }

    pub fn turn_lines(&mut self, lines: f32) {
        if lines.is_finite() {
            let turn_deg = self.laid.turn_deg + lines * TURN_DEG_PER_LINE;
            self.laid.turn_deg = turn_deg.rem_euclid(360.0);
        }
    }

    /// It sends nothing without movement.
    pub fn send(&mut self, desk: &mut Desk) {
        let is_near = self.sent.at.distance(self.laid.at) < 0.1;
        if !is_near || self.sent.turn_deg != self.laid.turn_deg {
            self.sent = self.laid;
            desk.send(Gesture::Design { id: self.id.clone(), laid: self.laid });
        }
    }
}

fn turned(p: Point, degrees: f32) -> Point {
    let (sin, cos) = degrees.to_radians().sin_cos();
    Point { x: p.x * cos - p.y * sin, y: p.x * sin + p.y * cos }
}
