//! Hold and release to punch.

use leather_core::{PieceRecord, Point, clamp_to_path};

/// The chisel goes to the line, but this much of the player's error stays.
const KEPT_ERROR_MM: f32 = 1.0;
/// The pointer must be this near to the exact place of the next hole.
const REACH_MM: f32 = 6.0;
/// The chisel falls into a hole that is nearer than this, so it makes no new hole.
const SAME_HOLE_MM: f32 = 1.0;
const FULL_FORCE_S: f32 = 0.6;
/// A very short hold still makes a small mark.
const LEAST_FORCE: f32 = 0.2;

/// Where the chisel stands for the next hole. `None` when the pointer is too far away.
pub fn chisel_place(pointer: Point, record: &PieceRecord) -> Option<Point> {
    let next = record.next_hole()?;
    (pointer.distance(next) <= REACH_MM)
        .then(|| clamp_to_path(pointer, &record.spec.stitch_line, KEPT_ERROR_MM))
}

pub fn is_open(at: Point, record: &PieceRecord) -> bool {
    record.holes.iter().any(|hole| hole.at.distance(at) < SAME_HOLE_MM)
}

pub fn force(held_s: f32) -> f32 {
    (LEAST_FORCE + (1.0 - LEAST_FORCE) * held_s / FULL_FORCE_S).min(1.0)
}
