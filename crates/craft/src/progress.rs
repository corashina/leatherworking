//! How far a step is, and which piece is next.

use leather_core::path_length;

use crate::cover::is_sufficient;
use crate::log::{PathLog, StepLog};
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
                let part = |l: &PathLog| {
                    if l.is_done(&paths[i]) { 1.0 } else { l.mm / path_length(&paths[i].path) }
                };
                log.paths.iter().find(|l| l.path == i).map_or(0.0, part)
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

pub fn progress(plan: &Plan, log: &StepLog) -> f32 {
    let part = |done: usize, all: usize| if all == 0 { 1.0 } else { done as f32 / all as f32 };
    let part = match plan {
        Plan::Place(pieces) => part(log.places.len(), pieces.len()),
        Plan::Design { .. } => part(log.places.len(), 1),
        Plan::Follow(paths) => {
            let all: f32 = paths.iter().map(|p| path_length(&p.path)).sum();
            let done = |l: &PathLog| {
                if l.is_done(&paths[l.path]) { path_length(&paths[l.path].path) } else { l.mm }
            };
            let complete = |i| log.paths.iter().any(|l| l.path == i && l.is_done(&paths[i]));
            if (0..paths.len()).all(complete) {
                1.0
            } else {
                (log.paths.iter().map(done).sum::<f32>() / all).min(0.999)
            }
        }
        Plan::Hit { hits, .. } => part(log.hits.0.len(), hits.len()),
        Plan::Pull(_) => part(log.pulls.len(), plan.rows().iter().sum()),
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

/// The piece of the first target that is not complete.
pub fn first_open_piece(plan: &Plan, log: &StepLog) -> Option<String> {
    match plan {
        Plan::Place(pieces) => {
            pieces.iter().find(|p| !log.places.iter().any(|l| l.piece == **p)).cloned()
        }
        Plan::Follow(paths) => {
            let open = |i: &usize| !log.paths.iter().any(|l| l.path == *i && l.is_done(&paths[*i]));
            (0..paths.len()).find(open).map(|i| paths[i].piece.clone())
        }
        Plan::Hit { hits, .. } => hits.get(log.hits.0.len()).map(|h| h.piece.clone()),
        Plan::Design { piece, .. } => log.places.is_empty().then(|| piece.clone()),
        Plan::Pull(rows) => plan.row_of(log.pulls.len()).map(|row| rows[row.0].piece.clone()),
        Plan::Cover { targets, coats } => {
            let full = |i| log.covers.iter().filter(|l| l.target == i && l.full).count();
            (0..targets.len()).find(|i| full(*i) < *coats).map(|i| targets[i].piece.clone())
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
        Plan::Hit { hits, .. } => {
            if let Some(piece) = log.hits.0.len().checked_sub(1).map(|n| &hits[n].piece) {
                let keep = hits[..log.hits.0.len()].iter().rposition(|h| h.piece != *piece);
                log.hits.0.truncate(keep.map_or(0, |i| i + 1));
            }
        }
        Plan::Pull(rows) => {
            let piece_of = |n| plan.row_of(n).map(|row| &rows[row.0].piece);
            if let Some(piece) = log.pulls.len().checked_sub(1).and_then(piece_of) {
                let keep = (0..log.pulls.len()).rposition(|n| piece_of(n) != Some(piece));
                log.pulls.truncate(keep.map_or(0, |i| i + 1));
            }
        }
        Plan::Cover { targets, .. } => {
            if let Some(piece) = log.covers.last().map(|l| targets[l.target].piece.clone()) {
                log.covers.retain(|l| targets[l.target].piece != piece);
            }
        }
    }
}
