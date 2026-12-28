//! Cover an edge, a surface or a fold line: glue, dye, sand, finish, press.

use leather_core::{Point, distance_to_path, path_length, point_along, polygon_contains};
use leather_data::Ground;
use leather_data::shape::bounds;

use crate::carve::GROUND_REACH_MM;
use crate::log::{CoverLog, Dab, exact, exact_point};
use crate::plan::{CoverTarget, Shape, surface_reach_mm};

/// A coat is complete when this part is covered.
pub const FULL: f32 = 0.95;
/// The player can go to the next step when this part of the last coat is covered.
const SUFFICIENT: f32 = 0.8;
/// Less pressure does not cover.
const MIN_PRESSURE: f32 = 0.2;
/// Less mean pressure gives a lower score.
const GOOD_PRESSURE: f32 = 0.5;
/// Air below a lining cannot take more than this part of the score.
const MAX_BUBBLE_LOSS: f32 = 0.6;

/// The quality of one coat.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Quality {
    /// 0..=1. 1.0 is sufficient.
    pub covered: f32,
    /// The mean difference of the pressure.
    pub uneven: f32,
    /// The mean distance of the tool from the target.
    pub off_mm: f32,
    /// 0..=1. 1.0 is sufficient pressure.
    pub firm: f32,
    /// The part of the score that air below a lining costs.
    pub air: f32,
}

impl CoverTarget {
    /// The radius of the tool.
    pub fn reach_mm(&self) -> f32 {
        match self.shape {
            Shape::Ground => GROUND_REACH_MM,
            _ if self.shape.is_surface() => surface_reach_mm(&self.path),
            _ => 5.0,
        }
    }

    /// The distance between two tested places.
    fn sample_mm(&self) -> f32 {
        if self.shape.is_surface() { self.reach_mm() / 2.0 } else { 2.0 }
    }

    /// About how far the tool goes for one coat.
    pub fn way_mm(&self) -> f32 {
        if !self.shape.is_surface() {
            return path_length(&self.path);
        }
        // Strokes side by side, each as wide as the reach of the tool.
        self.samples().len() as f32 * self.sample_mm().powi(2) / self.reach_mm()
    }

    /// How far the tool is from the target.
    pub fn distance(&self, p: Point) -> f32 {
        if let Some(ground) = &self.ground {
            return if ground.contains(p) { 0.0 } else { ground.distance_to_lines(p) };
        }
        if !self.shape.is_surface() {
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
        let at = self.ground.as_ref().map_or(at, |ground| ground.guide(at));
        let apart = if self.shape == Shape::Ground { 0.75 } else { 0.5 } * self.reach_mm();
        let new = Dab { at: exact_point(at), pressure: exact(pressure.clamp(0.0, 1.0)) };
        match log.dabs.0.last_mut() {
            // The tool did not move much: keep the higher pressure.
            Some(last) if last.at.distance(new.at) < apart - 0.02 => {
                if new.pressure <= last.pressure {
                    return;
                }
                last.pressure = new.pressure;
            }
            _ => log.dabs.0.push(new),
        }
        log.full = self.is_full(log);
    }

    /// True when this coat needs a dab here. Only for a tool that rubs. With `even`, a place that
    /// only the side of the tool touched also needs one.
    pub fn fills_gap(&self, log: &CoverLog, at: Point, even: bool) -> bool {
        if self.shape.is_press() || self.shape == Shape::Ground {
            return false;
        }
        let reach = self.reach_mm();
        let dabs = || log.dabs.0.iter().filter(|d| d.pressure >= MIN_PRESSURE);
        if even && !dabs().any(|d| d.at.is_within(0.45 * reach, at)) {
            return true;
        }
        let is_open =
            |p: &Point| at.is_within(reach, *p) && !dabs().any(|d| d.at.is_within(reach, *p));
        self.samples().iter().any(is_open)
    }

    /// The same as `covered(log) >= FULL`, but it stops early. It runs for each dab.
    fn is_full(&self, log: &CoverLog) -> bool {
        let (samples, reach) = (self.samples(), self.reach_mm());
        let mut left = ((1.0 - FULL) * samples.len() as f32 + 1e-3) as usize;
        samples.iter().all(|p| {
            let good = |d: &Dab| d.pressure >= MIN_PRESSURE && d.at.is_within(reach, *p);
            if log.dabs.0.iter().any(good) {
                return true;
            }
            left = left.wrapping_sub(1);
            left != usize::MAX
        })
    }

    pub(crate) fn find_samples(&self) -> Vec<Point> {
        let step = self.sample_mm();
        if !self.shape.is_surface() {
            let length = path_length(&self.path);
            let count = (length / step).ceil().max(1.0) as usize;
            let at = |i| point_along(&self.path, length * i as f32 / count as f32);
            return (0..=count).map(at).collect();
        }
        let (low, high) = bounds(&self.path);
        let count = |from: f32, to: f32| ((to - from) / step).ceil().max(1.0) as usize;
        let (columns, rows) = (count(low.x, high.x), count(low.y, high.y));
        let mut samples = Vec::new();
        for i in 0..columns {
            for j in 0..rows {
                // Equal parts of the full size, so a very narrow strand also has places.
                let p = Point {
                    x: low.x + (high.x - low.x) * (i as f32 + 0.5) / columns as f32,
                    y: low.y + (high.y - low.y) * (j as f32 + 0.5) / rows as f32,
                };
                // The stamp cannot go into a very narrow place.
                const NARROW_MM: f32 = 0.7;
                let is_open =
                    |ground: &Ground| ground.contains(p) && ground.distance_to_lines(p) > NARROW_MM;
                let is_free = self.ground.as_ref().is_none_or(is_open);
                if is_free && polygon_contains(&self.path, p) {
                    samples.push(p);
                }
            }
        }
        samples
    }

    /// The highest pressure at each tested place.
    fn pressures(&self, log: &CoverLog) -> Vec<f32> {
        let reach = self.reach_mm();
        let near = |p: Point| {
            let dabs = log.dabs.0.iter().filter(move |d| d.at.is_within(reach, p));
            dabs.map(|d| d.pressure).fold(0.0, f32::max)
        };
        self.samples().iter().copied().map(near).collect()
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
            if log.full {
                parts.iter_mut().for_each(|part| *part += 1.0);
                continue;
            }
            for (part, pressure) in parts.iter_mut().zip(self.pressures(log)) {
                *part += if pressure >= MIN_PRESSURE { 1.0 } else { 0.0 };
            }
        }
        parts
    }

    /// The score of one coat, 0..=100: the covered part, the evenness and the distance from the line.
    pub fn score(&self, log: &CoverLog) -> f32 {
        let quality = self.quality(log);
        quality.covered * self.care_of(quality)
    }

    /// How careful a part of a coat is, 0..=100. It has the rules of `score`, but it uses only
    /// these dabs.
    pub fn care(&self, dabs: &[Dab]) -> f32 {
        let mean =
            |of: &dyn Fn(&Dab) -> f32| dabs.iter().map(of).sum::<f32>() / dabs.len().max(1) as f32;
        let pressure = mean(&|d| d.pressure);
        let uneven = mean(&|d| (d.pressure - pressure).abs());
        let off_mm = mean(&|d| (self.distance(d.at) - self.free_mm()).max(0.0));
        let firm = (pressure / GOOD_PRESSURE).min(1.0);
        self.care_of(Quality { uneven, off_mm, firm, ..Quality::default() })
    }

    fn care_of(&self, Quality { uneven, off_mm, firm, air, .. }: Quality) -> f32 {
        let near = 1.0 - off_mm / self.reach_mm();
        100.0 * (1.0 - 2.0 * uneven).max(0.0) * near.max(0.0) * firm * (1.0 - air)
    }

    /// A brush goes a little over the edge of a surface. That is not an error.
    fn free_mm(&self) -> f32 {
        if self.shape.is_surface() { self.reach_mm() / 2.0 } else { 0.0 }
    }

    /// The tested places that these dabs cover. `covered` has one value for each place. Gives the
    /// number of new places.
    pub fn cover_places(&self, dabs: &[Dab], covered: &mut Vec<bool>) -> usize {
        let (samples, reach) = (self.samples(), self.reach_mm());
        covered.resize(samples.len(), false);
        let mut new = 0;
        for dab in dabs.iter().filter(|d| d.pressure >= MIN_PRESSURE) {
            for (place, covered) in samples.iter().zip(covered.iter_mut()) {
                if !*covered && dab.at.is_within(reach, *place) {
                    *covered = true;
                    new += 1;
                }
            }
        }
        new
    }

    /// What the score of one coat uses.
    pub fn quality(&self, log: &CoverLog) -> Quality {
        let pressures = self.pressures(log);
        let good: Vec<f32> = pressures.iter().copied().filter(|p| *p >= MIN_PRESSURE).collect();
        if good.is_empty() {
            return Quality::default();
        }
        let mean = good.iter().sum::<f32>() / good.len() as f32;
        let uneven = good.iter().map(|p| (p - mean).abs()).sum::<f32>() / good.len() as f32;
        let free = self.free_mm();
        let off: f32 = log.dabs.0.iter().map(|d| (self.distance(d.at) - free).max(0.0)).sum();
        let bubbles = self.bubbles(log).len() as f32 / pressures.len() as f32;
        Quality {
            covered: (good.len() as f32 / pressures.len() as f32 / FULL).min(1.0),
            uneven,
            off_mm: off / log.dabs.0.len() as f32,
            firm: (mean / GOOD_PRESSURE).min(1.0),
            air: (2.0 * bubbles).min(MAX_BUBBLE_LOSS),
        }
    }

    /// The tested places that are not covered. Places that follow each other are together.
    pub fn gaps(&self, log: &CoverLog) -> Vec<Vec<Point>> {
        let places: Vec<_> = self.samples().iter().copied().zip(self.pressures(log)).collect();
        let is_empty = |place: &(Point, f32)| place.1 < MIN_PRESSURE;
        let parts = places.chunk_by(|a, b| is_empty(a) == is_empty(b));
        let empty = parts.filter(|part| is_empty(&part[0]));
        empty.map(|part| part.iter().map(|place| place.0).collect()).collect()
    }

    /// The places where air stays below a lining: the player pressed them before the place that is
    /// nearer to the centre, so the air could not go out.
    pub fn bubbles(&self, log: &CoverLog) -> Vec<Point> {
        if self.shape != Shape::Lining {
            return Vec::new();
        }
        let reach = self.reach_mm();
        let first = |p: Point| {
            log.dabs.0.iter().position(|d| d.pressure >= MIN_PRESSURE && d.at.is_within(reach, p))
        };
        let (low, high) = bounds(&self.path);
        let centre = low.lerp(high, 0.5);
        let traps_air = |p: &Point| {
            let away = p.distance(centre);
            let inner = p.lerp(centre, (1.5 * reach / away.max(1e-3)).min(1.0));
            // A place outside of the piece holds no air.
            if away < reach || !polygon_contains(&self.path, inner) {
                return false;
            }
            match (first(*p), first(inner)) {
                (Some(outer), Some(inner)) => outer < inner,
                (Some(_), None) => true,
                (None, _) => false,
            }
        };
        self.samples().iter().copied().filter(traps_air).collect()
    }
}

/// True when the player can go to the next step.
pub fn is_sufficient(coats_done: f32, coats: usize) -> bool {
    coats_done >= coats as f32 - 1.0 + SUFFICIENT / FULL - 1e-4
}
