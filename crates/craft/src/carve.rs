//! Carve or stamp a design: select it, wet the leather, then work on its lines and marks.

use std::f32::consts::FRAC_PI_2;

use leather_core::{Point, angle_along, nearest_on_path, path_length, point_along};
use leather_data::shape::bounds;
use leather_data::{Action, Drawn, Job, Step, StepKind, find_design};

use crate::log::{PathLog, PlaceLog, exact};
use crate::parts::Work;
use crate::plan::{CoverTarget, HitTool, Plan, Shape};
use crate::score::{line_errors, mean};
use crate::target::{HitTarget, PathTarget};
use crate::work::ItemWork;

/// The radius of the background stamp.
pub const GROUND_REACH_MM: f32 = 3.0;
/// The water goes this far around a design.
const WET_MM: f32 = 3.0;
/// The player can finish the lines after this many good ones.
const GOOD_LINES: usize = 3;
/// The largest mean error of a good line.
const GOOD_LINE_MM: f32 = 0.9;

/// The marks of the tools on one piece.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Carving {
    /// The lines of the swivel knife.
    pub cuts: Vec<Vec<Point>>,
    /// The lines of the bevel stamp. The leather on the right of a line is pressed down.
    pub pressed: Vec<Vec<Point>>,
    /// The hits of the background stamp: centre and radius.
    pub ground: Vec<(Point, f32)>,
    /// The hits of a pattern stamp: centre, angle in radians and depth, 0..=1.
    pub stamps: Vec<(Point, f32, f32)>,
    /// The tool of `stamps`.
    pub stamp: Option<&'static str>,
}

/// The design at the place that the player selected. `None`: there is no design yet.
pub fn drawn(job: &Job<'static>, action: &Action, laid: Option<&PlaceLog>) -> Option<Drawn> {
    let (space, log) = (job.space(action)?, laid?);
    Some(find_design(&log.piece)?.lay(&space, &log.laid()))
}

/// A part that the design does not need gives an empty plan.
pub fn plan(job: &Job<'static>, step: &Step, work: Work, laid: Option<&PlaceLog>) -> Option<Plan> {
    let Action::Decorate { piece, .. } = &step.action else { return None };
    if work == Work::Design {
        return Some(Plan::Design { piece: piece.clone(), space: job.space(&step.action)? });
    }
    let drawn = drawn(job, &step.action, laid).unwrap_or_default();
    let cover = |target: Option<CoverTarget>| Plan::Cover {
        targets: target.into_iter().collect(),
        coats: 1,
    };
    let lines = |only_pressed: bool| {
        let cuts = drawn.cuts.iter().filter(|cut| cut.pressed || !only_pressed);
        Plan::Follow(cuts.map(|cut| PathTarget::new(piece, cut.path.clone())).collect())
    };
    Some(match work {
        Work::Wet => {
            let stamps = drawn.stamps.iter().map(|s| s.at);
            let points: Vec<Point> =
                drawn.cuts.iter().flat_map(|c| c.path.iter().copied()).chain(stamps).collect();
            cover((!points.is_empty()).then(|| {
                let (low, high) = bounds(&points);
                let (x0, y0, x1, y1) =
                    (low.x - WET_MM, low.y - WET_MM, high.x + WET_MM, high.y + WET_MM);
                let corners = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)];
                let path = corners.map(|(x, y)| Point { x, y }).to_vec();
                CoverTarget::new(piece, path, Shape::Area)
            }))
        }
        Work::CutLines => lines(false),
        Work::PressLines => lines(true),
        Work::Ground => cover(drawn.ground.map(|ground| CoverTarget::ground(piece, ground))),
        Work::Pattern => {
            let hit = |s: &leather_data::StampPlace| HitTarget {
                piece: piece.clone(),
                at: s.at,
                angle_rad: s.angle_rad,
            };
            let hits: Vec<_> = drawn.stamps.iter().map(hit).collect();
            Plan::Hit { rows: vec![hits.len()], hits, tool: HitTool::Pattern }
        }
        _ => return None,
    })
}

impl ItemWork {
    /// The design of this step, when the player selected one.
    pub(crate) fn design_log(&self, step_id: &str) -> Option<&PlaceLog> {
        self.log.iter().find(|l| l.id == step_id && l.part == 0)?.places.first()
    }

    /// The design of the current step at its place, before and during the work on it.
    pub fn drawing(&self) -> Option<Drawn> {
        let step = self.step()?;
        drawn(&self.job(), &step.action, self.design_log(&step.id))
    }

    /// The ids of the designs that are complete on this item.
    pub fn decorations(&self) -> Vec<&'static str> {
        let (job, decorate) = (self.job(), StepKind::Decorate);
        let done = job.steps().filter(|s| s.action.kind() == decorate && self.is_complete(&s.id));
        done.filter_map(|s| Some(find_design(&self.design_log(&s.id)?.piece)?.id)).collect()
    }

    /// The stamp of the current step. It is different for each pattern.
    pub(crate) fn pattern_tool(&self) -> Option<&'static str> {
        self.stamp_of(self.step()?)
    }

    pub(crate) fn stamp_of(&self, step: &Step) -> Option<&'static str> {
        drawn(&self.job(), &step.action, self.design_log(&step.id))?.stamp
    }

    /// True when the player made good lines in this design and some lines are open.
    pub(crate) fn can_finish_lines(&self, paths: &[PathTarget]) -> bool {
        if self.step().is_none_or(|s| s.action.kind() != StepKind::Decorate) {
            return false;
        }
        let errors = self.errors_of_lines(paths);
        errors.len() >= GOOD_LINES.min(paths.len().saturating_sub(1)).max(1)
            && errors.len() < paths.len()
            && errors.iter().rev().take(GOOD_LINES).all(|error| *error <= GOOD_LINE_MM)
    }

    /// The mean error of each complete line, in the order of the work.
    fn errors_of_lines(&self, paths: &[PathTarget]) -> Vec<f32> {
        let done = self.current().paths.iter().filter(|l| l.is_done(&paths[l.path]));
        done.map(|l| mean(line_errors(&paths[l.path], l)).unwrap_or(0.0)).collect()
    }

    /// Completes all open lines with the error of the last lines.
    pub(crate) fn rest_of_lines(&self, paths: &[PathTarget]) -> Vec<PathLog> {
        let errors = self.errors_of_lines(paths);
        let error = mean(errors.iter().rev().take(GOOD_LINES).copied()).unwrap_or(0.0);
        let mut lines = self.current().paths.clone();
        for (i, PathTarget { path, .. }) in paths.iter().enumerate() {
            let old = lines.iter().position(|l| l.path == i);
            if old.is_some_and(|n| lines[n].is_done(&paths[i])) {
                continue;
            }
            let mut line = old.map_or_else(|| PathLog::new(i), |n| lines.remove(n));
            let length = path_length(path);
            let from = line.mm;
            let count = (length - from).ceil().max(1.0) as usize;
            for n in 0..=count {
                let mm = from + (length - from) * n as f32 / count as f32;
                let (at, angle) = (point_along(path, mm), angle_along(path, mm));
                // The hand goes to the two sides. The mean of this wave is the error.
                let side = error * FRAC_PI_2 * (mm / 9.0 + i as f32).sin();
                let at = Point { x: at.x - side * angle.sin(), y: at.y + side * angle.cos() };
                line.advance(path, at);
            }
            // A point that is too near to the last one is not in the record.
            line.advance(path, point_along(path, length));
            line.mm = line.mm.max(exact(length));
            lines.push(line);
        }
        lines
    }
}

impl Carving {
    pub(crate) fn add_line(&mut self, work: Work, line: Vec<Point>) {
        if work == Work::CutLines {
            self.cuts.push(line);
            return;
        }
        // The bevel stamp has its sharp side in the cut, so it stays there after a small error.
        const HELD_MM: f32 = 2.0;
        let in_cut = |p: Point| {
            let near = self.cuts.iter().filter_map(|cut| nearest_on_path(p, cut));
            let near = near.min_by(|a, b| a.distance_mm.total_cmp(&b.distance_mm));
            near.filter(|n| n.distance_mm < HELD_MM).map_or(p, |n| n.at)
        };
        self.pressed.push(line.into_iter().map(in_cut).collect());
    }
}
