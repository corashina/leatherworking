//! What the player must do now: the tools to choose from, the amount of work, and an example.

use leather_core::Point;
use leather_data::{Job, Step, StepKind, catalog};

use crate::gesture::Gesture;
use crate::parts::{Work, parts};
use crate::plan::{HitTool, Plan, PullOn};
use crate::robot::{self, Player};
use crate::score::PartScores;
use crate::work::{ItemWork, units};

/// The largest number of tools on the bench. Each one has a number key.
pub const TRAY: usize = 9;
/// The example of a line or a surface stops after this distance.
const EXAMPLE_MM: f32 = 60.0;

/// How much of the current part of a step is complete.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Amount {
    pub done: usize,
    pub all: usize,
    pub unit: Unit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Patterns,
    Centimetres,
    Holes,
    Letters,
    /// Rivets, snaps, rings and laces.
    Fittings,
    Clips,
    Places,
    Stitches,
    Pulls,
    Percent,
    Designs,
}

impl Unit {
    /// For example `holes`, in "14 of 22 holes".
    pub fn word(self) -> &'static str {
        match self {
            Self::Patterns => "patterns",
            Self::Centimetres => "cm",
            Self::Holes => "holes",
            Self::Letters => "letters",
            Self::Fittings => "parts",
            Self::Clips => "clips",
            Self::Places => "places",
            Self::Stitches => "stitches",
            Self::Pulls => "pulls",
            Self::Percent => "%",
            Self::Designs => "designs",
        }
    }
}

/// How a tool fits the current part of a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    Correct,
    /// The step uses it, but the player does not hold it. For example, the mallet below a chisel.
    Helper,
    Wrong,
}

/// The parts that count in the quality of this item. A step that the player can skip is not in it.
pub fn used_parts(job: &Job) -> PartScores {
    let steps = job.steps().filter(|step| !step.optional);
    PartScores::from_steps(&steps.map(|step| (step.action.kind(), 0)).collect::<Vec<_>>())
}

impl ItemWork {
    /// `None` when the item is complete.
    pub fn amount(&self) -> Option<Amount> {
        let (step, part, plan) = (self.step()?, self.part()?, self.plan()?);
        let log = self.current();
        let count = |done, all, unit| Amount { done, all, unit };
        let share = |all: f32, unit| {
            // Only a complete step shows the full amount.
            let done = (self.progress() * all).floor() as usize;
            count(done, all.round().max(1.0) as usize, unit)
        };
        Some(match &*plan {
            Plan::Place(pieces) => count(log.places.len(), pieces.len(), Unit::Patterns),
            Plan::Follow(paths) => {
                let mm: f32 = paths.iter().map(|p| leather_core::path_length(&p.path)).sum();
                share((mm / 10.0).round(), Unit::Centimetres)
            }
            Plan::Hit { hits, tool, .. } => {
                let unit = match (tool, part.work) {
                    (HitTool::Slit | HitTool::Round, _) => Unit::Holes,
                    (HitTool::Letter, _) => Unit::Letters,
                    (_, Work::Clip) => Unit::Clips,
                    _ if step.action.kind() == StepKind::SetHardware => Unit::Fittings,
                    _ => Unit::Places,
                };
                count(log.hits.0.len(), hits.len(), unit)
            }
            Plan::Pull(rows) => {
                let sewn = rows.iter().all(|row| matches!(row.on, PullOn::Seam(_)));
                let unit = if sewn { Unit::Stitches } else { Unit::Pulls };
                count(log.pulls.len(), plan.rows().iter().sum(), unit)
            }
            Plan::Cover { .. } => share(100.0, Unit::Percent),
            Plan::Design { .. } => count(log.places.len(), 1, Unit::Designs),
        })
    }

    /// The stamp of a pattern comes from the design that the player selected.
    fn tool_of(&self, step: &'static Step, part: usize) -> Option<&'static str> {
        let part = parts(step)[part];
        if part.work == Work::Pattern { self.stamp_of(step) } else { part.tool }
    }

    /// All tools that the player takes for this item, each one time.
    pub fn all_tools(&self) -> Vec<&'static str> {
        let mut all: Vec<_> = units(&self.job())
            .filter(|(step, _)| !self.is_prepared(&step.id))
            .filter_map(|(step, part)| self.tool_of(step, part))
            .collect();
        all.sort_unstable();
        all.dedup();
        all
    }

    /// The tools to choose from now: the correct one, and other tools of this item.
    /// The list stays the same for many steps. It is in the order of the tool book.
    pub fn tray(&self) -> Vec<&'static str> {
        let job = self.job();
        let tool = |(step, part): (&'static Step, usize)| self.tool_of(step, part);
        // An exercise has only the tools of its own steps.
        let own = self.own_steps();
        let is_own = |step: &Step| own.iter().any(|s| s.id == step.id);
        let all: Vec<_> = units(&job).map(|u| tool(u).filter(|_| is_own(u.0))).collect();
        let now = self.current_unit();

        let mut tray: Vec<&'static str> = Vec::new();
        for (i, id) in all.iter().enumerate() {
            let Some(id) = id.filter(|id| !tray.contains(id)) else { continue };
            if tray.len() == TRAY {
                if i > now {
                    break;
                }
                tray.clear();
            }
            tray.push(id);
        }
        // The last tools of an item can be few. Tools from before make the choice real.
        for id in all.iter().flatten() {
            if tray.len() < TRAY && !tray.contains(id) {
                tray.push(id);
            }
        }
        tray.sort_by_key(|id| catalog().tools.iter().position(|tool| tool.id == *id));
        tray
    }

    /// When the player uses the fingers, no tool is correct.
    pub fn fit(&self, tool: &str) -> Fit {
        match self.step() {
            _ if self.tool() == Some(tool) => Fit::Correct,
            Some(step) if step.tools.iter().any(|id| id == tool) => Fit::Helper,
            _ => Fit::Wrong,
        }
    }

    /// The start of the correct work that is open now, for a tool that shows it. It changes nothing.
    /// It is empty when the item is complete.
    pub fn example(&self) -> Vec<Gesture> {
        let mut out = Vec::new();
        let (mut last, mut mm) = (None::<Point>, 0.0);
        // The test player starts at the first line. Lines that are complete do not change.
        let mut work = self.clone();
        for gesture in robot::gestures(self, &Player::PERFECT) {
            let before = work.progress();
            match gesture {
                // One of these shows all.
                Gesture::Hit { .. } | Gesture::Pull { .. } | Gesture::Design { .. } => {
                    return vec![gesture];
                }
                Gesture::Place { ref piece, .. } => {
                    if !self.current().places.iter().any(|place| place.piece == *piece) {
                        return vec![gesture];
                    }
                }
                Gesture::Follow { at } | Gesture::Cover { at, .. } | Gesture::Press { at, .. } => {
                    let used = work.apply(gesture.clone()).is_ok() && work.progress() > before;
                    if used || !out.is_empty() {
                        mm += last.map_or(0.0, |last| last.distance(at));
                        last = Some(at);
                        out.push(gesture);
                    }
                    if mm >= EXAMPLE_MM {
                        break;
                    }
                }
                Gesture::Lift if !out.is_empty() => break,
                other => drop(work.apply(other)),
            }
        }
        out
    }
}
