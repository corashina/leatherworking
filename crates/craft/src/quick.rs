//! When the game can finish a step for the player, and how well it works then.
//!
//! The player shows on a part of the work how good the hand is. The game does the rest with the same
//! error, so the quality stays the player's own.

use leather_core::{HOLE_ERROR_FOR_0_MM, Point, TENSION_ERROR_FOR_0, path_length};

use crate::hide::overlap;
use crate::plan::{CoverTarget, Plan};
use crate::robot::Player;
use crate::score::{LINE_ERROR_FOR_0_MM, mean, step_score};
use crate::work::ItemWork;

/// The game does not finish worse work than this.
const GOOD_SCORE: u8 = 70;
/// The highest value of `skill`.
pub const MOST_SKILL: u8 = 3;

/// The search for a better place of a pattern: this many steps to each side.
const NEAR_STEPS: i32 = 15;
const NEAR_STEP_MM: f32 = 4.0;

/// How much of a step the player does before the game can finish it. The smallest one counts.
struct Enough {
    /// 0..=1
    part: f32,
    mm: f32,
    /// Holes, hits or stitches.
    count: f32,
    /// The way of a brush or a stick.
    rub_mm: f32,
}

/// `skill` is the number of times that the player did this kind of step well.
fn enough(skill: u8) -> Enough {
    let new = |part, mm, count, rub_mm| Enough { part, mm, count, rub_mm };
    match skill {
        // A long new step, such as a full seam. A short one is for the hand of the player.
        0 => new(1.0, 900.0, 20.0, 1200.0),
        1 => new(0.5, 600.0, 12.0, 900.0),
        2 => new(0.3, 400.0, 8.0, 600.0),
        _ => new(0.15, 250.0, 5.0, 400.0),
    }
}

impl ItemWork {
    /// The score of the open part of the step until now, 0..=100. The work that is not done yet does
    /// not count. `None` before the first work.
    pub fn score_now(&self) -> Option<u8> {
        let (plan, log) = (self.plan()?, self.current());
        if log.is_empty() {
            return None;
        }
        let Plan::Cover { targets, .. } = &*plan else {
            return Some(step_score(&self.job(), self.hide(), &plan, log));
        };
        let scores = log.covers.iter().filter_map(|coat| {
            let target = &targets[coat.target];
            let covered = target.quality(coat).covered;
            (covered > 0.0).then(|| target.score(coat) / covered)
        });
        mean(scores).map(|score| score.clamp(0.0, 100.0).round() as u8)
    }

    pub fn has_flaw_under_pattern(&self) -> bool {
        let (job, Some(hide)) = (self.job(), self.hide()) else { return false };
        self.current().places.iter().any(|place| {
            let piece = job.piece(&place.piece);
            piece.is_some_and(|piece| hide.flaws_on(&place.on_sheet(job.cut_outline(piece))) > 0)
        })
    }

    /// A flaw under a pattern, when a better place is near. Without one, the player can do nothing
    /// about the flaw.
    pub fn flaw_to_avoid(&self) -> Option<Point> {
        let (job, hide) = (self.job(), self.hide()?);
        let outline = |piece: &str| Some(job.cut_outline(job.piece(piece)?));
        let places = &self.current().places;
        let all: Vec<Vec<Point>> = places
            .iter()
            .map(|place| Some(place.on_sheet(outline(&place.piece)?)))
            .collect::<Option<_>>()?;
        places.iter().enumerate().find_map(|(i, place)| {
            let flaw = hide.find_flaws(&all[i]).next()?.at;
            let own = outline(&place.piece)?;
            let steps = -NEAR_STEPS..=NEAR_STEPS;
            let near = steps.clone().flat_map(|x| steps.clone().map(move |y| (x, y)));
            let mut near = near.flat_map(|(x, y)| [0.0, 90.0].map(|turn| (x, y, turn)));
            let is_better = |(x, y, turn): (i32, i32, f32)| {
                let mut moved = place.clone();
                moved.at.x += x as f32 * NEAR_STEP_MM;
                moved.at.y += y as f32 * NEAR_STEP_MM;
                moved.turn_deg += turn;
                let new = moved.on_sheet(own);
                let is_on_other = || (0..all.len()).any(|n| n != i && overlap(&new, &all[n]));
                hide.flaws_on(&new) == 0 && !hide.is_off(&new) && !is_on_other()
            };
            near.any(is_better).then_some(flaw)
        })
    }

    /// The open piece, when each part of it has a good first coat and needs more coats.
    pub fn piece_for_next_coat(&self) -> Option<String> {
        let plan = self.plan()?;
        let Plan::Cover { targets, coats } = &*plan else { return None };
        let piece = self.active_piece()?;
        let log = self.current();
        let full =
            |i: usize| log.covers.iter().filter(|coat| coat.target == i && coat.full).count();
        let mut own = (0..targets.len()).filter(|i| targets[*i].piece == piece).map(full);
        let has_first = *coats > 1 && own.all(|count| count > 0);
        (has_first && self.score_now()? >= GOOD_SCORE).then(|| piece.into())
    }

    /// True when the game can do the rest of this part of the step.
    pub fn can_finish(&self, skill: u8) -> bool {
        let (Some(plan), enough) = (self.plan(), enough(skill)) else { return false };
        let done = self.progress();
        if done <= 0.0 || self.can_go_next() {
            return false;
        }
        let is_enough = match &*plan {
            // A click puts each pattern in its place. A design is a free choice.
            Plan::Place(_) | Plan::Design { .. } => false,
            Plan::Follow(paths) => {
                let all: f32 = paths.iter().map(|path| path_length(&path.path)).sum();
                done >= enough.part || done * all >= enough.mm
            }
            Plan::Hit { hits, .. } => {
                done >= enough.part || done * hits.len() as f32 >= enough.count
            }
            Plan::Pull(_) => done >= enough.part || done * plan.count() as f32 >= enough.count,
            Plan::Cover { targets, coats } => {
                let all: f32 = targets.iter().map(CoverTarget::way_mm).sum();
                done >= enough.part || done * all * *coats as f32 >= enough.rub_mm
            }
        };
        is_enough && self.score_now().is_some_and(|score| score >= GOOD_SCORE)
    }

    /// A robot with about the same score as the work until now.
    pub fn same_hand(&self) -> Player {
        let lost = 1.0 - f32::from(self.score_now().unwrap_or(100)) / 100.0;
        let error_mm = match self.plan().as_deref() {
            Some(Plan::Follow(_)) => lost * LINE_ERROR_FOR_0_MM,
            Some(Plan::Hit { .. }) => lost * HOLE_ERROR_FOR_0_MM,
            // The tool for an edge reaches 5 mm.
            Some(Plan::Cover { .. }) => lost * 5.0,
            _ => 0.0,
        };
        Player { error_mm, tension: 1.0 + lost * TENSION_ERROR_FOR_0 }
    }
}
