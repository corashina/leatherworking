//! Checks a loaded item. A wrong record must give an error, not stop the game.

use leather_core::{MAX_TENSION, path_length};
use leather_data::{StepKind, find_design};

use crate::log::*;
use crate::plan::Plan;
use crate::progress::is_ready;
use crate::work::{ItemWork, units};

impl ItemWork {
    /// Finds records that do not agree with the item data.
    pub(crate) fn check(&self) -> Result<(), &'static str> {
        if self.hide().is_some_and(|hide| !hide.is_correct()) {
            return Err("the sheet is wrong");
        }
        let steps: Vec<_> = units(&self.job()).collect();
        if self.log.is_empty() || self.log.len() > steps.len() {
            return Err("the number of steps is wrong");
        }
        for (i, ((step, part), log)) in steps.iter().zip(&self.log).enumerate() {
            if step.id != log.id || *part != log.part {
                return Err("the steps are different");
            }
            let last = i + 1 == self.log.len();
            let plan = self.plan_of(step, *part);
            // The design tells which parts it has.
            let by_design = step.action.kind() == StepKind::Decorate && *part > 0;
            let state = match log.state {
                _ if by_design && plan.is_empty() => log.state == State::NotNeeded,
                State::NotNeeded if by_design => false,
                State::Open => last,
                State::Done => is_ready(&plan, log),
                State::Skipped => step.optional && *part == 0 && log.is_empty(),
                State::NotNeeded => (step.needs.is_some() || *part > 0) && log.is_empty(),
            };
            if !state || (last && log.state != State::Open && i + 1 != steps.len()) {
                return Err("the state of a step is wrong");
            }
            if !fits(&plan, log) {
                return Err("a record does not fit its step");
            }
        }
        Ok(())
    }
}

/// True when each hit or pull has its own target.
fn order_fits(plan: &Plan, log: &StepLog) -> bool {
    let mut order = log.order.clone();
    order.sort_unstable();
    order.dedup();
    log.order.is_empty()
        || order.len() == log.count()
            && order.len() == log.order.len()
            && order.last().is_some_and(|n| *n < plan.count())
}

/// True when all records belong to the targets.
fn fits(plan: &Plan, log: &StepLog) -> bool {
    let empty =
        StepLog { id: log.id.clone(), part: log.part, state: log.state, ..Default::default() };
    match plan {
        Plan::Place(pieces) => {
            let good = |p: &PlaceLog| {
                pieces.contains(&p.piece) && p.at.is_finite() && p.turn_deg.is_finite()
            };
            let one = |p: &PlaceLog| log.places.iter().filter(|q| q.piece == p.piece).count() == 1;
            log.places.iter().all(|p| good(p) && one(p))
                && *log == StepLog { places: log.places.clone(), ..empty }
        }
        Plan::Design { space, .. } => {
            let good = |p: &PlaceLog| {
                let laid = p.laid();
                find_design(&p.piece).is_some_and(|design| {
                    design.fits(space)
                        && (0.0..=1.0).contains(&p.scale)
                        && design.settle(space, laid).at.distance(laid.at) < 0.1
                })
            };
            log.places.len() <= 1
                && log.places.iter().all(good)
                && *log == StepLog { places: log.places.clone(), ..empty }
        }
        Plan::Follow(paths) => {
            let good = |l: &PathLog| {
                let length = paths.get(l.path).map(|p| path_length(&p.path));
                let apart = |k: &PathLog| k.path != l.path || k.mm <= l.from || k.from >= l.mm;
                length.is_some_and(|length| (l.from..=length + 0.1).contains(&l.mm))
                    && l.from >= 0.0
                    && !l.points.0.is_empty()
                    // Two parts of one line cannot be at the same place.
                    && log.paths.iter().filter(|k| !apart(k) || std::ptr::eq(*k, l)).count() == 1
            };
            log.paths.iter().all(good) && *log == StepLog { paths: log.paths.clone(), ..empty }
        }
        Plan::Hit { hits, .. } => {
            log.hits.0.len() <= hits.len()
                && order_fits(plan, log)
                && *log == StepLog { hits: log.hits.clone(), order: log.order.clone(), ..empty }
        }
        Plan::Pull(_) => {
            log.pulls.len() <= plan.count()
                && order_fits(plan, log)
                && log.pulls.iter().all(|t| (0.0..=MAX_TENSION).contains(t))
                && *log == StepLog { pulls: log.pulls.clone(), order: log.order.clone(), ..empty }
        }
        Plan::Cover { targets, coats } => {
            let good = |l: &CoverLog| {
                l.target < targets.len()
                    && !l.dabs.0.is_empty()
                    && log.covers.iter().filter(|k| k.target == l.target).count() <= *coats
            };
            log.covers.iter().all(good) && *log == StepLog { covers: log.covers.clone(), ..empty }
        }
    }
}
