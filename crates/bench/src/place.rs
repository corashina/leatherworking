//! Drag a pattern on the sheet. The wheel or R turns it. Near to its good place, it goes there.

use craft::{Gesture, Target};
use leather_core::{Point, polygon_contains};
use leather_data::{Laid, Placed};

use crate::goal::Goal;
use crate::tool::Desk;

const TURN_DEG_PER_LINE: f32 = 15.0;
/// The centre of a pattern can be this far from the sheet.
const ASIDE_MM: f32 = 60.0;
/// A pattern this near to its good place goes there.
const SNAP_MM: f32 = 4.0;

/// One movement of a pattern, from press to release.
pub struct Drag {
    piece: String,
    /// The place in the pattern that the player holds.
    grip: Point,
    turn_deg: f32,
    pointer: Point,
    /// The last place that was sent.
    sent: Option<(Point, f32)>,
    /// The place of the pattern at the press.
    from: Option<(Point, f32)>,
    /// The good place of the pattern: its centre and its turn in degrees.
    good: (Point, f32),
}

/// Pieces of another leather are not on this sheet, so the player does not place them.
pub fn put_others_aside(desk: &mut Desk) {
    let Some(goal) = desk.goal.as_ref() else { return };
    let (Target::Layout { pieces }, Some(sheet)) = (&goal.target, &goal.sheet) else { return };
    let placed = desk.work.placed();
    let other = |id: &String| {
        !sheet.pieces.iter().any(|p| p.piece == *id) && !placed.iter().any(|(p, ..)| p == id)
    };
    let aside = |(i, id): (usize, &String)| {
        let at = Point { x: -500.0, y: 500.0 * i as f32 };
        other(id).then(|| Gesture::Place { piece: id.clone(), at, turn_deg: 0.0 })
    };
    let gestures: Vec<Gesture> = pieces.iter().enumerate().filter_map(aside).collect();
    for gesture in gestures {
        desk.send(gesture);
    }
}

impl Drag {
    /// Takes the pattern below the pointer. A pattern that is not on the sheet yet waits at its
    /// good place, and so does one that is off the leather. Without a pattern here, the nearest one
    /// that waits comes to the pointer.
    pub fn new(pointer: Point, desk: &Desk) -> Option<Self> {
        let goal = desk.goal.as_ref().as_ref()?;
        let sheet = goal.sheet.as_ref()?;
        let job = desk.work.job();
        let half = goal.half_sheet();
        let on_sheet = Point { x: pointer.x + half.x, y: pointer.y + half.y };
        let placed = desk.work.placed();
        let good = |p: &Placed| (p.at, if p.turned { 90.0 } else { 0.0 });
        let grip = |piece: &str, (at, turn_deg): (Point, f32)| {
            let from = Point { x: on_sheet.x - at.x, y: on_sheet.y - at.y };
            let grip = turned(from, -turn_deg);
            job.piece(piece).filter(|p| polygon_contains(job.cut_outline(p), grip)).map(|_| grip)
        };
        // The last pattern is on top.
        for (piece, at, turn_deg) in placed.iter().rev() {
            let place = (*at, *turn_deg);
            if let Some(grip) = grip(piece, place) {
                let good = sheet.pieces.iter().find(|p| p.piece == *piece).map_or(place, good);
                let (piece, sent) = (piece.clone(), Some(place));
                let turn_deg = *turn_deg;
                return Some(Self { piece, grip, turn_deg, pointer, sent, from: sent, good });
            }
        }
        let off = desk.work.off_sheet();
        let lies = |p: &Placed| {
            placed.iter().any(|(id, ..)| *id == p.piece) && !off.contains(&p.piece.as_str())
        };
        let waits = |p: &&Placed| !p.mirrored && !lies(p);
        let distance = |p: &Placed| p.at.distance(on_sheet);
        let next = sheet.pieces.iter().filter(waits).map(|p| (p, grip(&p.piece, good(p))));
        // A pattern below the pointer is first.
        let (next, grip) = next.min_by(|(a, grip_a), (b, grip_b)| {
            let outside = grip_a.is_none().cmp(&grip_b.is_none());
            outside.then(distance(a).total_cmp(&distance(b)))
        })?;
        let (piece, good) = (next.piece.clone(), good(next));
        let grip = grip.unwrap_or_default();
        Some(Self { piece, grip, turn_deg: good.1, pointer, sent: None, from: None, good })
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
        let snaps = self.turn_deg == self.good.1 && at.distance(self.good.0) <= SNAP_MM;
        let at = if snaps { self.good.0 } else { at };
        let same = |(p, turn): (Point, f32)| p.distance(at) < 0.1 && turn == self.turn_deg;
        if !self.sent.is_some_and(same) {
            self.sent = Some((at, self.turn_deg));
            desk.send(Gesture::Place { piece: self.piece.clone(), at, turn_deg: self.turn_deg });
        }
    }

    /// The player releases the pattern. From beside the leather it goes back to its good place, so
    /// it is never lost. A click on a pattern that is in the way also sends it back.
    pub fn release(&mut self, desk: &mut Desk) {
        self.send(desk);
        let is_click = self.from.is_some() && self.from == self.sent;
        let sheet = desk.goal.as_ref().as_ref().and_then(|goal| goal.sheet.as_ref());
        let is_in_the_way = |sheet| desk.work.is_in_the_way(sheet, &self.piece);
        if desk.work.off_sheet().contains(&self.piece.as_str())
            || is_click && sheet.is_some_and(is_in_the_way)
        {
            let (at, turn_deg) = self.good;
            desk.send(Gesture::Place { piece: self.piece.clone(), at, turn_deg });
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
