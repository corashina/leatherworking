//! How far a step is, and which piece is next.

use leather_core::path_length;

use crate::cover::is_sufficient;
use crate::follow::is_line_done;
use crate::log::StepLog;
use crate::plan::Plan;

/// The number of complete coats on target `i`.
fn coats_on(plan: &Plan, log: &StepLog, i: usize) -> f32 {
    let Plan::Cover { targets, .. } = plan else { return 0.0 };
    targets[i].coats(log.covers.iter().filter(|l| l.target == i))
}

impl Plan {
    /// The complete part of target `i`, 0..=1. Only for `Follow` and `Cover`.
    pub(crate) fn part_done(&self, log: &StepLog, i: usize) -> f32 {
        match self {
            Self::Follow(paths) => {
                if is_line_done(&log.paths, paths, i) {
                    return 1.0;
                }
                worked_mm(log, i) / path_length(&paths[i].path)
            }
            Self::Cover { coats, .. } => coats_on(self, log, i) / *coats as f32,
            _ => 0.0,
        }
    }

    /// The same for equal parts of the line of target `i`. Only for `Cover`.
    pub(crate) fn parts_done(&self, log: &StepLog, i: usize) -> Vec<f32> {
        let Self::Cover { targets, coats } = self else { return Vec::new() };
        let logs = log.covers.iter().filter(|l| l.target == i);
        targets[i].parts(logs).into_iter().map(|n| (n / *coats as f32).min(1.0)).collect()
    }
}

/// The length of the work on line `path`.
fn worked_mm(log: &StepLog, path: usize) -> f32 {
    log.paths.iter().filter(|l| l.path == path).map(|l| l.mm - l.from).sum()
}

/// The first target without a hit or a pull.
fn first_open(log: &StepLog, all: usize) -> Option<usize> {
    if log.order.is_empty() {
        return Some(log.count()).filter(|n| *n < all);
    }
    log.at_targets(all).iter().position(Option::is_none)
}

pub fn progress(plan: &Plan, log: &StepLog) -> f32 {
    let part = |done: usize, all: usize| if all == 0 { 1.0 } else { done as f32 / all as f32 };
    let part = match plan {
        Plan::Place(pieces) => part(log.places.len(), pieces.len()),
        Plan::Design { .. } => part(log.places.len(), 1),
        Plan::Follow(paths) => {
            let (mut all, mut done, mut complete) = (0.0, 0.0, true);
            for (i, path) in paths.iter().enumerate() {
                let length = path_length(&path.path);
                let is_done = is_line_done(&log.paths, paths, i);
                all += length;
                done += if is_done { length } else { worked_mm(log, i) };
                complete &= is_done;
            }
            if complete { 1.0 } else { (done / all).min(0.999) }
        }
        Plan::Hit { hits, .. } => part(log.hits.0.len(), hits.len()),
        Plan::Pull(_) => part(log.pulls.len(), plan.count()),
        Plan::Cover { targets, coats } => {
            let done: f32 = (0..targets.len()).map(|i| coats_on(plan, log, i)).sum();
            done / (targets.len() * coats).max(1) as f32
        }
    };
    part.clamp(0.0, 1.0)
}

pub fn is_ready(plan: &Plan, log: &StepLog) -> bool {
    match plan {
        Plan::Cover { targets, coats } => {
            (0..targets.len()).all(|i| is_sufficient(coats_on(plan, log, i), *coats))
        }
        // Wrong indexes of a damaged text must not stop the game.
        Plan::Follow(paths) if log.paths.iter().any(|l| l.path >= paths.len()) => false,
        _ => progress(plan, log) >= 1.0,
    }
}

/// The piece to work on: the last one when it has open targets, or the piece of the first open target.
pub fn open_piece(plan: &Plan, log: &StepLog) -> Option<String> {
    if let Some(piece) = worked_piece(plan, log)
        && has_open(plan, log, piece)
    {
        return Some(piece.into());
    }
    match plan {
        Plan::Place(pieces) => {
            pieces.iter().find(|p| !log.places.iter().any(|l| l.piece == **p)).cloned()
        }
        Plan::Follow(paths) => {
            let open = |i: &usize| !is_line_done(&log.paths, paths, *i);
            (0..paths.len()).find(open).map(|i| paths[i].piece.clone())
        }
        Plan::Hit { hits, .. } => first_open(log, hits.len()).map(|n| hits[n].piece.clone()),
        Plan::Design { piece, .. } => log.places.is_empty().then(|| piece.clone()),
        Plan::Pull(_) => {
            first_open(log, plan.count()).and_then(|n| plan.piece_of(n)).map(str::to_string)
        }
        Plan::Cover { targets, coats } => {
            let full = |i| log.covers.iter().filter(|l| l.target == i && l.full).count();
            (0..targets.len()).find(|i| full(*i) < *coats).map(|i| targets[i].piece.clone())
        }
    }
}

/// The piece that the player worked on last.
fn worked_piece<'a>(plan: &'a Plan, log: &StepLog) -> Option<&'a str> {
    match plan {
        Plan::Place(_) | Plan::Design { .. } => None,
        Plan::Follow(paths) => Some(&paths.get(log.paths.last()?.path)?.piece),
        Plan::Hit { .. } | Plan::Pull(_) => plan.piece_of(log.targets().next_back()?),
        Plan::Cover { targets, .. } => Some(&targets.get(log.covers.last()?.target)?.piece),
    }
}

fn has_open(plan: &Plan, log: &StepLog, piece: &str) -> bool {
    match plan {
        Plan::Place(_) | Plan::Design { .. } => false,
        Plan::Follow(paths) => {
            (0..paths.len()).any(|i| paths[i].piece == piece && !is_line_done(&log.paths, paths, i))
        }
        Plan::Hit { .. } | Plan::Pull(_) => {
            let done = log.at_targets(plan.count());
            (0..done.len()).any(|n| done[n].is_none() && plan.piece_of(n) == Some(piece))
        }
        Plan::Cover { targets, coats } => {
            let full = |i| log.covers.iter().filter(|l| l.target == i && l.full).count();
            (0..targets.len()).any(|i| targets[i].piece == piece && full(i) < *coats)
        }
    }
}

pub fn last_piece(plan: &Plan) -> Option<String> {
    match plan {
        Plan::Place(pieces) => pieces.last().cloned(),
        Plan::Design { piece, .. } => Some(piece.clone()),
        Plan::Follow(paths) => paths.last().map(|p| p.piece.clone()),
        Plan::Hit { hits, .. } => hits.last().map(|h| h.piece.clone()),
        Plan::Pull(rows) => rows.last().map(|r| r.piece.clone()),
        Plan::Cover { targets, .. } => targets.last().map(|t| t.piece.clone()),
    }
}

/// Removes all records of the piece that the player worked on last.
pub fn remove_last_piece(plan: &Plan, log: &mut StepLog) {
    log.places.pop();
    match plan {
        Plan::Place(_) | Plan::Design { .. } => {}
        Plan::Follow(paths) => {
            if let Some(piece) = log.paths.last().map(|l| paths[l.path].piece.clone()) {
                log.paths.retain(|l| paths[l.path].piece != piece);
            }
        }
        Plan::Hit { .. } | Plan::Pull(_) => {
            let last = log.targets().next_back();
            if let Some(last) = last {
                let piece = plan.piece_of(last);
                let keep = log.targets().collect::<Vec<_>>();
                let keep = keep.into_iter().rposition(|n| plan.piece_of(n) != piece);
                log.keep_first(keep.map_or(0, |i| i + 1));
            }
        }
        Plan::Cover { targets, .. } => {
            if let Some(piece) = log.covers.last().map(|l| targets[l.target].piece.clone()) {
                log.covers.retain(|l| targets[l.target].piece != piece);
            }
        }
    }
}
