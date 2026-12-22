//! Hold the left button and move to cut.

use leather_core::{
    BenchEvent, CUT_REACH_MM, CUT_START_REACH_MM, MAX_CUT_ERROR_MM, PieceRecord, Point,
    angle_along, clamp_to_path, nearest_on_path,
};

use crate::tool::Desk;

/// Distance between two `CutTo` events. The record needs 0.25 mm or more.
const SAMPLE_MM: f32 = 0.3;
/// The knife must be this near to the line to start.
const START_REACH_MM: f32 = 10.0;

/// One movement of the knife, from press to release.
#[derive(Default)]
pub struct Stroke {
    /// The last place that was used. `None` when the pointer was too far away.
    last: Option<Point>,
    /// False until the knife comes to the end of the cut.
    pub in_leather: bool,
}

impl Stroke {
    pub fn move_to(&mut self, pointer: Option<Point>, desk: &mut Desk) {
        let near = |p: &Point| {
            nearest_on_path(*p, &desk.record.spec.cut_line)
                .is_some_and(|hit| hit.distance_mm <= CUT_REACH_MM)
        };
        let Some(p) = pointer.filter(near) else {
            self.last = None;
            return;
        };
        let Some(start) = self.last else {
            self.sample(p, desk);
            return;
        };
        let distance = start.distance(p);
        for i in 1..=(distance / SAMPLE_MM) as usize {
            self.sample(start.lerp(p, i as f32 * SAMPLE_MM / distance), desk);
        }
    }

    fn sample(&mut self, p: Point, desk: &mut Desk) {
        self.last = Some(p);
        self.in_leather = self.in_leather || can_start(p, &desk.record);
        if self.in_leather {
            desk.send(BenchEvent::CutTo(p));
        }
    }

    pub fn end(self, desk: &mut Desk) {
        if self.in_leather {
            desk.send(BenchEvent::CutDone);
        }
    }
}

/// The knife can start at the end of the cut or behind it, but not in front of it.
fn can_start(p: Point, record: &PieceRecord) -> bool {
    nearest_on_path(p, &record.spec.cut_line).is_some_and(|hit| {
        hit.distance_mm <= START_REACH_MM
            && hit.along_mm <= record.cut_progress_mm() + CUT_START_REACH_MM
    })
}

/// The place and the angle of the knife. In the leather, it has the same limit as the cut.
pub fn knife(p: Point, in_leather: bool, record: &PieceRecord) -> (Point, f32) {
    let line = &record.spec.cut_line;
    let along_mm = nearest_on_path(p, line).map_or(0.0, |hit| hit.along_mm);
    let at = if in_leather { clamp_to_path(p, line, MAX_CUT_ERROR_MM) } else { p };
    (at, angle_along(line, along_mm))
}
