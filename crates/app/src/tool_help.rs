//! A better tool removes a part of each error before the gesture goes into the record.
//! Thus the mark, the picture and the score agree. A gesture without an error does not change.
//!
//! The tools of a step share the work: each one gives its part of the help. So a better mallet
//! helps also when the chisel is basic. A step gets 15 points or less.

use std::f32::consts::{FRAC_PI_2, PI, TAU};

use craft::{Gesture, ItemWork, LINE_ERROR_FOR_0_MM, Target};
use leather_core::{
    FULL_PUNCH_FORCE, HOLE_ERROR_FOR_0_MM, Point, TENSION_ERROR_FOR_0, nearest_on_path,
};
use leather_data::StepKind;
use shop::{Catalog, Mode, Shop, ToolLevel, help_factor};

/// The distance from an edge or a fold that gives a score of 0.
const COVER_ERROR_FOR_0_MM: f32 = 5.0;
/// A good pressure on a fold. A difference changes two parts of the score, so its limit is small.
const GOOD_PRESSURE: f32 = 0.8;
const PRESSURE_ERROR_FOR_0: f32 = 0.25;

/// In free mode, the player has the best level of each tool.
pub fn best_points(work: &ItemWork, catalog: &Catalog) -> f32 {
    let best = catalog.prices().tool_levels.get(&ToolLevel::Master);
    mean(work, |_| best.map_or(0.0, |level| level.help_points))
}

/// The quality points of help in the current step.
pub fn points(work: &ItemWork, shop: &Shop, catalog: &Catalog, mode: Mode) -> f32 {
    mean(work, |tool| shop.help_points(catalog, mode, tool))
}

/// The mean of all tools of the current step.
fn mean(work: &ItemWork, points: impl Fn(&str) -> f32) -> f32 {
    let mut tools: Vec<&str> =
        work.step().map_or(&[][..], |step| &step.tools).iter().map(String::as_str).collect();
    // The tools of a design are not in the step.
    tools.extend(
        work.tool()
            .filter(|_| work.step().is_some_and(|step| step.action.kind() == StepKind::Decorate)),
    );
    tools.sort_unstable();
    tools.dedup();
    let sum: f32 = tools.iter().map(|tool| points(tool)).sum();
    sum / tools.len().max(1) as f32
}

/// The help that is left for this gesture. Its errors share the points, so the sum stays correct.
struct Help(f32);

impl Help {
    /// The part of the error that stays, 0..=1.
    fn factor(&mut self, error: f32, error_for_0: f32) -> f32 {
        let factor = help_factor(error, error_for_0, self.0);
        self.0 -= 100.0 * error.abs() * (1.0 - factor) / error_for_0;
        factor
    }

    fn toward(&mut self, from: Point, to: Point, error_for_0: f32) -> Point {
        to.lerp(from, self.factor(from.distance(to), error_for_0))
    }

    fn toward_path(&mut self, from: Point, work: &ItemWork, error_for_0: f32) -> Point {
        let to = match work.target() {
            Target::Paths(paths) | Target::Edge(paths) => {
                let active = work.active_piece();
                let paths = paths.iter().filter(|p| Some(p.piece.as_str()) == active);
                paths
                    .filter_map(|p| nearest_on_path(from, &p.path))
                    .min_by(|a, b| a.distance_mm.total_cmp(&b.distance_mm))
            }
            Target::Press { line, .. } => nearest_on_path(from, &line),
            _ => None,
        };
        to.map_or(from, |to| self.toward(from, to.at, error_for_0))
    }

    fn pressure(&mut self, pressure: f32) -> f32 {
        let error = pressure - GOOD_PRESSURE;
        GOOD_PRESSURE + error * self.factor(error, PRESSURE_ERROR_FOR_0)
    }
}

pub fn assist(work: &ItemWork, gesture: Gesture, points: f32) -> Gesture {
    if points <= 0.0 {
        return gesture;
    }
    let mut help = Help(points);
    match gesture {
        Gesture::Follow { at } => {
            Gesture::Follow { at: help.toward_path(at, work, LINE_ERROR_FOR_0_MM) }
        }
        Gesture::Hit { at, angle_rad, force } => {
            let Some(target) = work.next_hit() else {
                return Gesture::Hit { at, angle_rad, force };
            };
            let at = help.toward(at, target.at, HOLE_ERROR_FOR_0_MM);
            // A slit is the same after a half turn. The angle of a round tool is not important.
            let period = match work.step().map(|step| step.action.kind()) {
                Some(StepKind::PunchSeam) => Some(PI),
                Some(StepKind::Stamp | StepKind::Decorate) => Some(TAU),
                _ => None,
            };
            let angle_rad = period.map_or(angle_rad, |period| {
                let turn =
                    (angle_rad - target.angle_rad + period / 2.0).rem_euclid(period) - period / 2.0;
                target.angle_rad + turn * help.factor(turn, FRAC_PI_2)
            });
            // A hole that is half open loses a quarter of the score.
            let closed = (1.0 - force / FULL_PUNCH_FORCE).max(0.0);
            let force = force.max(FULL_PUNCH_FORCE * (1.0 - closed * help.factor(closed, 2.0)));
            Gesture::Hit { at, angle_rad, force }
        }
        Gesture::Pull { tension } => {
            let error = tension - 1.0;
            Gesture::Pull { tension: 1.0 + error * help.factor(error, TENSION_ERROR_FOR_0) }
        }
        Gesture::Cover { at, pressure } => {
            let at = help.toward_path(at, work, COVER_ERROR_FOR_0_MM);
            Gesture::Cover { at, pressure: help.pressure(pressure) }
        }
        Gesture::Press { at, pressure } => {
            let at = help.toward_path(at, work, COVER_ERROR_FOR_0_MM);
            Gesture::Press { at, pressure: help.pressure(pressure) }
        }
        Gesture::Place { .. }
        | Gesture::Lift
        | Gesture::FinishRow
        | Gesture::NextStep
        | Gesture::Skip
        | Gesture::Back
        | Gesture::Color { .. }
        | Gesture::GoTo { .. }
        | Gesture::Design { .. } => gesture,
    }
}

#[cfg(test)]
mod tests {
    use craft::robot::{self, Player};

    use super::*;

    /// A player with errors of all kinds. The same `seed` gives the same errors.
    fn wrong(gesture: Gesture, size: f32, seed: &mut u32) -> Gesture {
        let mut random = |limit: f32| {
            *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            ((*seed >> 8) as f32 / (1 << 23) as f32 - 1.0) * limit * size
        };
        let mut near = |p: Point, mm| Point { x: p.x + random(mm), y: p.y + random(mm) };
        match gesture {
            Gesture::Follow { at } => Gesture::Follow { at: near(at, 1.5) },
            Gesture::Hit { at, angle_rad, force } => Gesture::Hit {
                at: near(at, 1.2),
                angle_rad: angle_rad + random(0.6),
                force: force - random(0.5).abs(),
            },
            Gesture::Pull { tension } => Gesture::Pull { tension: tension + random(0.4) },
            Gesture::Cover { at, pressure } => Gesture::Cover { at: near(at, 2.0), pressure },
            Gesture::Press { at, pressure } => {
                Gesture::Press { at: near(at, 2.0), pressure: pressure - random(0.4).abs() }
            }
            other => other,
        }
    }

    /// The score of each step that has tools.
    fn scores(item: &str, leather: &str, size: f32, points: f32) -> Vec<(String, f32)> {
        let mut work = ItemWork::start(item, leather, "AB").unwrap();
        let mut out = Vec::new();
        while let Some(step) = work.step() {
            // Each step has the same errors, also when an earlier step was shorter.
            let mut seed = out.len() as u32;
            for _ in 0..50 {
                if work.can_go_next() {
                    break;
                }
                for gesture in robot::gestures(&work, &Player::PERFECT) {
                    let gesture = assist(&work, wrong(gesture, size, &mut seed), points);
                    work.apply(gesture).unwrap();
                }
            }
            work.apply(Gesture::NextStep).unwrap_or_else(|e| panic!("{} {e:?}", step.id));
            if !step.tools.is_empty() {
                out.push((step.id.clone(), work.step_score(&step.id).unwrap().into()));
            }
        }
        out
    }

    #[test]
    fn a_better_tool_gives_a_better_score_and_15_points_or_less() {
        for (item, leather) in
            [("key_fob", "veg_tan"), ("card_holder", "carpincho"), ("folding_wallet", "pull_up")]
        {
            for size in [0.3, 1.0] {
                let basic = scores(item, leather, size, 0.0);
                for points in [7.0, 15.0] {
                    let better = scores(item, leather, size, points);
                    let mut sum = 0.0;
                    for ((step, before), (_, after)) in basic.iter().zip(&better) {
                        let gain = after - before;
                        let name = format!("{item} {step} {points}: {before} to {after}");
                        assert!((-1.0..=points + 1.0).contains(&gain), "{name}");
                        assert!(gain > 0.0 || *before >= 95.0, "{name}");
                        sum += gain;
                    }
                    assert!(sum / basic.len() as f32 > points * 0.3 * size, "{item} {points}");
                }
            }
        }
    }

    #[test]
    fn a_correct_gesture_does_not_change() {
        let mut work = ItemWork::start("card_holder", "veg_tan", "AB").unwrap();
        while work.step().is_some() {
            while !work.can_go_next() {
                for gesture in robot::gestures(&work, &Player::PERFECT) {
                    let helped = assist(&work, gesture.clone(), 15.0);
                    let same = match (&gesture, &helped) {
                        (Gesture::Follow { at: a }, Gesture::Follow { at: b })
                        | (Gesture::Cover { at: a, .. }, Gesture::Cover { at: b, .. })
                        | (Gesture::Press { at: a, .. }, Gesture::Press { at: b, .. })
                        | (Gesture::Hit { at: a, .. }, Gesture::Hit { at: b, .. }) => {
                            a.distance(*b) < 0.01
                        }
                        _ => gesture == helped,
                    };
                    assert!(same, "{gesture:?} {helped:?}");
                    work.apply(gesture).unwrap();
                }
            }
            work.apply(Gesture::NextStep).unwrap();
        }
    }
}
