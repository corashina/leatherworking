//! Hold the left button and move along a line: mark, cut, skive, bevel. The player can start at any
//! place on the line and go in the two directions.
//!
//! The mouse moves in jumps. The tool goes after it on the same way, without jumps: each frame it
//! goes a part of the way that is left. At the release it goes to the end of the way.

use std::collections::VecDeque;

use craft::{Gesture, LINE_REACH_MM};
use leather_core::{Point, angle_along, distance_to_path, nearest_on_path};

use crate::ease;
use crate::goal::Goal;
use crate::tool::Desk;

/// A fast movement is divided into parts of this length, so it cannot miss a line.
const PART_MM: f32 = 2.0;
/// A smaller movement sends nothing, except at the end of the way.
const LEAST_MM: f32 = 0.15;
/// How fast the tool comes to the mouse. The tool is 1 / 28 s behind it.
const RATE: f32 = 28.0;

/// One movement of the tool, from press to release.
#[derive(Default)]
pub struct Stroke {
    /// The place of the tool. `None` when the pointer was too far away.
    at: Option<Point>,
    /// The way of the pointer that the tool did not make yet.
    way: VecDeque<Point>,
}

impl Stroke {
    /// The pointer is here now. `glide` moves the tool.
    pub fn move_to(&mut self, pointer: Option<Point>, desk: &mut Desk) {
        let near = |p: &Point| desk.goal.iter().any(|goal| is_near(*p, goal));
        let Some(p) = pointer.filter(near) else {
            self.finish(desk);
            self.at = None;
            return;
        };
        if self.at.is_none() {
            self.at = Some(p);
            desk.send(Gesture::Follow { at: p });
        } else if self.way.back().or(self.at.as_ref()) != Some(&p) {
            self.way.push_back(p);
        }
    }

    /// Moves the tool for one frame.
    pub fn glide(&mut self, seconds: f32, desk: &mut Desk) {
        let left = self.left_mm();
        let part = left * ease(RATE, seconds);
        if part >= LEAST_MM {
            self.go(part, desk);
        } else if left >= LEAST_MM {
            self.go(LEAST_MM, desk);
        }
    }

    /// Moves the tool to the pointer.
    pub fn finish(&mut self, desk: &mut Desk) {
        self.go(f32::INFINITY, desk);
    }

    fn left_mm(&self) -> f32 {
        let from = self.at.iter().chain(&self.way);
        from.zip(&self.way).map(|(a, b)| a.distance(*b)).sum()
    }

    fn go(&mut self, mut mm: f32, desk: &mut Desk) {
        let Some(mut at) = self.at else { return };
        let mut sent = at;
        while mm > 0.0
            && let Some(next) = self.way.front().copied()
        {
            let far = at.distance(next);
            let part = mm.min(PART_MM);
            if far <= part {
                self.way.pop_front();
                (at, mm) = (next, mm - far);
            } else {
                (at, mm) = (at.lerp(next, part / far), mm - part);
            }
            // The mouse can give many places that are very near to each other.
            if sent.distance(at) >= LEAST_MM {
                desk.send(Gesture::Follow { at });
                sent = at;
            }
        }
        if sent != at {
            desk.send(Gesture::Follow { at });
        }
        self.at = Some(at);
    }
}

/// True when the tool can work on a line here.
pub fn is_near(p: Point, goal: &Goal) -> bool {
    goal.paths().any(|path| distance_to_path(p, &path.path) <= LINE_REACH_MM)
}

/// The nearest place on a line, and the direction of the line there.
pub fn on_line(p: Point, goal: &Goal) -> Option<(Point, f32)> {
    let nearest = goal
        .paths()
        .filter_map(|path| Some((nearest_on_path(p, &path.path)?, &path.path)))
        .min_by(|a, b| a.0.distance_mm.total_cmp(&b.0.distance_mm))?;
    let (hit, path) = nearest;
    (hit.distance_mm <= LINE_REACH_MM).then(|| (hit.at, angle_along(path, hit.along_mm)))
}
