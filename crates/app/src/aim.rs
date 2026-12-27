//! Tells a browser test where the mouse must go, so that a test can play with a real mouse.
//!
//! The command `aim` writes `data-aim` one time: a list of strokes in JSON. A stroke is a list of
//! `[x, y]` in pixels of the page. The first point is the place for the press. A stitch has two
//! points: the hole and the end of the pull. A place can be outside the window.

use bevy::prelude::*;
use craft::ecs::Bench;
use craft::robot::{self, Player};
use craft::{Gesture, ItemWork, Target};
use leather_core::Point;
use leather_core::ecs::{BenchCamera, to_world};

/// A correct pull. See `bench::stitch_tension`.
const PULL_MM: f32 = 15.0;

/// The strokes of the active piece, in the space of the bench.
fn strokes(work: &ItemWork) -> Vec<Vec<Point>> {
    let sheet = work.sheet();
    let mut all = vec![Vec::new()];
    for gesture in robot::gestures(work, &Player::PERFECT) {
        match gesture {
            Gesture::Follow { at } | Gesture::Cover { at, .. } | Gesture::Press { at, .. } => {
                all.last_mut().expect("the list is not empty").push(at);
            }
            Gesture::Lift => all.push(Vec::new()),
            Gesture::Hit { at, .. } => all.push(vec![at]),
            Gesture::Place { piece, at, .. }
                if at.x >= 0.0 && !work.placed().iter().any(|(id, ..)| *id == piece) =>
            {
                let (x, y) = (at.x - sheet.width_mm / 2.0, at.y - sheet.height_mm / 2.0);
                all.push(vec![Point { x, y }]);
            }
            Gesture::Pull { .. } => {
                if let Some(next) = work.next_place() {
                    let (sin, cos) = next.angle_rad.sin_cos();
                    let (x, y) = (next.at.x - PULL_MM * sin, next.at.y + PULL_MM * cos);
                    all.push(vec![next.at, Point { x, y }]);
                }
                break;
            }
            _ => {}
        }
    }
    all.retain(|stroke| !stroke.is_empty());
    // A line that is not complete continues at the ring, and it is the first one.
    if let (Target::Paths(_), Some(next)) = (work.target(), work.next_place()) {
        let nearest = |stroke: &Vec<Point>| {
            let distances = stroke.iter().map(|p| p.distance(next.at)).enumerate();
            distances
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .filter(|(_, mm)| *mm < 1.0)
                // At the end of a stroke, the next one continues the line.
                .filter(|(i, _)| i + 1 < stroke.len())
        };
        let found = all.iter().enumerate().find_map(|(i, stroke)| Some((i, nearest(stroke)?.0)));
        if let Some((line, start)) = found {
            let mut stroke = all.swap_remove(line);
            let ahead = stroke[start + 1];
            let (sin, cos) = next.angle_rad.sin_cos();
            let goes_back = (ahead.x - next.at.x) * cos + (ahead.y - next.at.y) * sin < 0.0;
            if goes_back && start > 0 {
                // The line after the ring is already complete.
                stroke.truncate(start + 1);
                stroke.reverse();
            } else {
                stroke.drain(..start);
            }
            return vec![stroke];
        }
    }
    all
}

/// The text for `data-aim`.
pub fn aim(
    bench: Option<Res<Bench>>,
    camera: Single<(&Camera, &Transform), With<BenchCamera>>,
) -> String {
    let Some(work) = bench.as_ref().map(|b| &b.0).filter(|work| work.step().is_some()) else {
        return "[]".into();
    };
    let job = work.job();
    let piece = work.active_piece().and_then(|id| job.piece(id));
    let top_mm = piece.map_or(0.0, |piece| job.thickness_mm(piece));
    let (camera, transform) = *camera;
    let transform = GlobalTransform::from(*transform);
    let on_page = |p: &Point| {
        let at = camera.world_to_viewport(&transform, to_world(*p, top_mm)).ok()?;
        Some([at.x.round(), at.y.round()])
    };
    let strokes = strokes(work);
    let strokes: Vec<Vec<_>> =
        strokes.iter().map(|stroke| stroke.iter().filter_map(on_page).collect()).collect();
    serde_json::to_string(&strokes).expect("the places are numbers")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_strokes_complete_a_line_that_starts_in_the_middle() {
        let mut work = ItemWork::start("rush_tag", "veg_tan", "AB").unwrap();
        let follow = |work: &mut ItemWork, stroke: &[Point]| {
            for at in stroke {
                work.apply(Gesture::Follow { at: *at }).unwrap();
            }
            work.apply(Gesture::Lift).unwrap();
        };
        let first = strokes(&work).remove(0);
        follow(&mut work, &first[first.len() / 3..]);
        for _ in 0..8 {
            if work.progress() >= 1.0 {
                return;
            }
            let next = strokes(&work).remove(0);
            follow(&mut work, &next);
        }
        panic!("the line is not complete: {}", work.progress());
    }
}
