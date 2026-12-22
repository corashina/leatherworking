//! Cover an edge, a surface or a fold line: glue, dye, sand, finish, press.

use leather_core::{Point, distance_to_path, path_length, point_along, polygon_contains};
use leather_data::shape::bounds;

use crate::log::{CoverLog, Dab, exact, exact_point};
use crate::plan::{CoverTarget, Shape};

/// A coat is complete when this part is covered.
const FULL: f32 = 0.95;
/// The player can go to the next step when this part of the last coat is covered.
const SUFFICIENT: f32 = 0.8;
/// Less pressure does not cover.
const MIN_PRESSURE: f32 = 0.2;
/// Less mean pressure gives a lower score.
const GOOD_PRESSURE: f32 = 0.5;

impl Shape {
    /// The radius of the tool.
    pub fn reach_mm(self) -> f32 {
        if self == Self::Area { 10.0 } else { 5.0 }
    }

    /// The distance between two tested places.
    fn sample_mm(self) -> f32 {
        if self == Self::Area { 5.0 } else { 2.0 }
    }
}

impl CoverTarget {
    /// How far the tool is from the target.
    pub fn distance(&self, p: Point) -> f32 {
        if self.shape != Shape::Area {
            return distance_to_path(p, &self.path);
        }
        if polygon_contains(&self.path, p) {
            return 0.0;
        }
        let closing = [self.path[self.path.len() - 1], self.path[0]];
        distance_to_path(p, &self.path).min(distance_to_path(p, &closing))
    }

    /// Adds one coat position to the record.
    pub fn dab(&self, log: &mut CoverLog, at: Point, pressure: f32) {
        let new = Dab { at: exact_point(at), pressure: exact(pressure.clamp(0.0, 1.0)) };
        match log.dabs.0.last_mut() {
            // The tool did not move much: keep the higher pressure.
            Some(last) if last.at.distance(new.at) < self.shape.reach_mm() / 2.0 - 0.02 => {
                if new.pressure <= last.pressure {
                    return;
                }
                last.pressure = new.pressure;
            }
            _ => log.dabs.0.push(new),
        }
        log.full = self.covered(log) >= FULL;
    }

    fn samples(&self) -> Vec<Point> {
        let step = self.shape.sample_mm();
        if self.shape != Shape::Area {
            let length = path_length(&self.path);
            let count = (length / step).ceil().max(1.0) as usize;
            let at = |i| point_along(&self.path, length * i as f32 / count as f32);
            return (0..=count).map(at).collect();
        }
        let (low, high) = bounds(&self.path);
        let count = |from: f32, to: f32| ((to - from) / step).ceil() as usize;
        let mut samples = Vec::new();
        for i in 0..count(low.x, high.x) {
            for j in 0..count(low.y, high.y) {
                let p = Point {
                    x: low.x + (i as f32 + 0.5) * step,
                    y: low.y + (j as f32 + 0.5) * step,
                };
                if polygon_contains(&self.path, p) {
                    samples.push(p);
                }
            }
        }
        samples
    }

    /// The highest pressure at each tested place.
    fn pressures(&self, log: &CoverLog) -> Vec<f32> {
        let reach = self.shape.reach_mm();
        let near = |p: Point| {
            let dabs = log.dabs.0.iter().filter(move |d| d.at.distance(p) <= reach);
            dabs.map(|d| d.pressure).fold(0.0, f32::max)
        };
        self.samples().into_iter().map(near).collect()
    }

    /// The covered part, 0..=1.
    pub fn covered(&self, log: &CoverLog) -> f32 {
        let pressures = self.pressures(log);
        let count = pressures.iter().filter(|p| **p >= MIN_PRESSURE).count();
        count as f32 / pressures.len().max(1) as f32
    }

    /// The number of complete coats, with the part of the last coat. The records are of this target.
    pub fn coats<'a>(&self, logs: impl Iterator<Item = &'a CoverLog>) -> f32 {
        logs.map(|l| if l.full { 1.0 } else { (self.covered(l) / FULL).min(0.99) }).sum()
    }

    /// The number of coats at each tested place. A complete coat is everywhere.
    pub fn parts<'a>(&self, logs: impl Iterator<Item = &'a CoverLog>) -> Vec<f32> {
        let mut parts = vec![0.0; self.samples().len()];
        for log in logs {
            for (part, pressure) in parts.iter_mut().zip(self.pressures(log)) {
                *part += if log.full || pressure >= MIN_PRESSURE { 1.0 } else { 0.0 };
            }
        }
        parts
    }

    /// The score of one coat, 0..=100: the covered part, the evenness and the distance from the line.
    pub fn score(&self, log: &CoverLog) -> f32 {
        let pressures = self.pressures(log);
        let good: Vec<f32> = pressures.iter().copied().filter(|p| *p >= MIN_PRESSURE).collect();
        if good.is_empty() {
            return 0.0;
        }
        let mean = good.iter().sum::<f32>() / good.len() as f32;
        let uneven = good.iter().map(|p| (p - mean).abs()).sum::<f32>() / good.len() as f32;
        let covered = (good.len() as f32 / pressures.len() as f32 / FULL).min(1.0);
        let off: f32 = log.dabs.0.iter().map(|d| self.distance(d.at)).sum();
        let near = 1.0 - off / log.dabs.0.len() as f32 / self.shape.reach_mm();
        let firm = (mean / GOOD_PRESSURE).min(1.0);
        100.0 * covered * (1.0 - 2.0 * uneven).max(0.0) * near.max(0.0) * firm
    }
}

/// True when the player can go to the next step.
pub fn is_sufficient(coats_done: f32, coats: usize) -> bool {
    coats_done >= coats as f32 - 1.0 + SUFFICIENT / FULL - 1e-4
}
