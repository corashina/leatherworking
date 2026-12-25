//! Scores, 0..=100. A mean line error of 2.5 mm, a mean hole error of 2 mm
//! or a mean tension difference of 0.5 gives 0.

use std::f32::consts::{FRAC_PI_4, PI};

use leather_core::{
    FULL_PUNCH_FORCE, HOLE_ERROR_FOR_0_MM, Point, TENSION_ERROR_FOR_0, distance_to_path,
};
use leather_data::shape::bounds;
use leather_data::{Job, StepKind};
use serde::{Deserialize, Serialize};

use crate::hide::Hide;
use crate::log::{HitMark, PathLog, PlaceLog, StepLog};
use crate::plan::{HitTool, Plan};
use crate::target::{HitTarget, PathTarget};

/// A mean line error of this size gives 0. The tool never goes so far away, see
/// `MAX_LINE_ERROR_MM`. So a clean cut at the wrong place still has some value.
pub const LINE_ERROR_FOR_0_MM: f32 = 2.5;

/// The score of each part, 0..=100. `None` when the item does not use the part.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PartScores {
    /// Stitches, thread ends and braids.
    pub stitches: Option<u8>,
    /// Marks, cuts and skiving.
    pub cuts: Option<u8>,
    pub edges: Option<u8>,
    pub holes: Option<u8>,
    /// Glue, folds, hardware, linings, zips, side panels and shapes.
    pub assembly: Option<u8>,
    /// Dye, stamp, designs and flaws.
    pub surface: Option<u8>,
}

impl PartScores {
    /// The mean of the step scores for each part.
    pub(crate) fn from_steps(steps: &[(StepKind, u8)]) -> Self {
        use StepKind::*;
        let part = |kinds: &[StepKind]| {
            mean(steps.iter().filter(|s| kinds.contains(&s.0)).map(|s| f32::from(s.1))).map(to_u8)
        };
        Self {
            stitches: part(&[Stitch, SecureThread, Braid]),
            cuts: part(&[Mark, Cut, Skive, MarkStitchLine]),
            edges: part(&[Bevel, Sand, FinishEdge]),
            holes: part(&[PunchSeam, PunchRound]),
            assembly: part(&[
                Glue,
                Fold,
                SetHardware,
                AddLining,
                SetZip,
                JoinPanel,
                WetForm,
                TurnOut,
                LastShape,
            ]),
            surface: part(&[ChooseLeather, Stamp, Dye, Decorate]),
        }
    }
}

pub fn mean(values: impl Iterator<Item = f32>) -> Option<f32> {
    let (sum, count) = values.fold((0.0, 0), |(sum, count), v| (sum + v, count + 1));
    (count > 0).then(|| sum / count as f32)
}

fn to_u8(score: f32) -> u8 {
    score.clamp(0.0, 100.0).round() as u8
}

/// The score of a complete step, or of one part of it.
pub fn step_score(job: &Job<'static>, hide: Option<&Hide>, plan: &Plan, log: &StepLog) -> u8 {
    let score = match plan {
        Plan::Place(_) => Some(layout(job, hide, &log.places).score),
        Plan::Follow(paths) => mean(log.paths.iter().flat_map(|l| line_errors(&paths[l.path], l)))
            .map(|error| 100.0 * (1.0 - error / LINE_ERROR_FOR_0_MM)),
        Plan::Hit { hits, tool, .. } => {
            let made = log.targets().zip(&log.hits.0);
            mean(made.map(|(n, hit)| hit_score(*tool, &hits[n], hit)))
        }
        Plan::Pull(_) => mean(log.pulls.iter().map(|t| pull_score(*t))),
        // A free choice has no score. `ItemWork::scores` does not use this value.
        Plan::Design { .. } => Some(100.0),
        Plan::Cover { targets, .. } => mean(log.covers.iter().map(|l| targets[l.target].score(l))),
    };
    to_u8(score.unwrap_or(0.0))
}

/// The distance from the line, at equal steps along the full record.
pub fn line_errors<'a>(target: &'a PathTarget, log: &'a PathLog) -> impl Iterator<Item = f32> + 'a {
    const SAMPLE_MM: f32 = 0.5;
    let between = log.points.0.windows(2).flat_map(|pair| {
        let count = (pair[0].distance(pair[1]) / SAMPLE_MM).ceil().max(1.0) as usize;
        (0..count).map(move |i| pair[0].lerp(pair[1], i as f32 / count as f32))
    });
    between.chain(log.points.0.last().copied()).map(|p| distance_to_path(p, &target.path))
}

pub fn hit_score(tool: HitTool, target: &HitTarget, hit: &HitMark) -> f32 {
    let place = 1.0 - hit.at.distance(target.at) / HOLE_ERROR_FOR_0_MM;
    let turn = match tool {
        HitTool::Round | HitTool::Setter => 0.0,
        // A slit is the same after a half turn.
        HitTool::Slit => turn_between(hit.angle_rad, target.angle_rad, PI),
        HitTool::Letter | HitTool::Pattern => {
            turn_between(hit.angle_rad, target.angle_rad, 2.0 * PI)
        }
    };
    let angle = 1.0 - (turn / FRAC_PI_4).min(1.0) / 2.0;
    let force = 0.5 + open(hit.force) / 2.0;
    100.0 * place.max(0.0) * angle * force
}

/// The smallest turn between two angles that repeat after `period`.
fn turn_between(a: f32, b: f32, period: f32) -> f32 {
    let turn = (a - b).rem_euclid(period);
    turn.min(period - turn)
}

/// How open a hole is after a hit with this force, 0..=1.
pub fn open(force: f32) -> f32 {
    (force / FULL_PUNCH_FORCE).clamp(0.0, 1.0)
}

pub fn pull_score(tension: f32) -> f32 {
    100.0 * (1.0 - (tension - 1.0).abs() / TENSION_ERROR_FOR_0).max(0.0)
}

/// How the patterns lie on the leather.
pub(crate) struct Layout {
    pub score: f32,
    /// Pairs of patterns on each other.
    pub overlaps: usize,
    /// Patterns on a used part, or over the edge of the sheet.
    pub off: usize,
    pub flaws: usize,
}

/// Compares the used area with a good arrangement. Patterns on each other cost 25 for each pair.
/// On the sheet of the player, a pattern on a used part costs 25. For flaws, see `flaw_cost`.
/// Pieces of another leather are not on this hide.
pub(crate) fn layout(job: &Job<'static>, hide: Option<&Hide>, places: &[PlaceLog]) -> Layout {
    let sheet = hide.map_or_else(|| job.sheet(), Hide::sheet);
    let on_hide = places.iter().filter(|p| sheet.pieces.iter().any(|s| s.piece == p.piece));
    let outlines: Vec<Vec<Point>> = on_hide
        .filter_map(|place| {
            let outline = job.cut_outline(job.piece(&place.piece)?);
            Some(place.on_sheet(outline))
        })
        .collect();
    let boxes: Vec<(Point, Point)> = outlines.iter().map(|outline| bounds(outline)).collect();
    let corners: Vec<Point> = boxes.iter().flat_map(|b| [b.0, b.1]).collect();
    if corners.is_empty() {
        return Layout { score: 100.0, overlaps: 0, off: 0, flaws: 0 };
    }
    let (low, high) = bounds(&corners);
    let used = (high.x - low.x) * (high.y - low.y);
    let crossed = |a: &(Point, Point), b: &(Point, Point)| {
        const TOUCH_MM: f32 = 0.1;
        a.0.x < b.1.x - TOUCH_MM
            && b.0.x < a.1.x - TOUCH_MM
            && a.0.y < b.1.y - TOUCH_MM
            && b.0.y < a.1.y - TOUCH_MM
    };
    let pairs = (0..boxes.len()).flat_map(|i| (0..i).map(move |j| (i, j)));
    let overlaps = pairs.filter(|(i, j)| crossed(&boxes[*i], &boxes[*j])).count();
    if let Some(hide) = hide {
        // The rest of this sheet is not waste: the player keeps it.
        let off = outlines.iter().filter(|outline| hide.is_off(outline)).count();
        let flaws: usize = outlines.iter().map(|outline| hide.flaws_on(outline)).sum();
        let area_mm2 = boxes.iter().map(|(low, high)| (high.x - low.x) * (high.y - low.y)).sum();
        let score = 100.0 - 25.0 * (overlaps + off) as f32 - flaw_cost(area_mm2) * flaws as f32;
        return Layout { score, overlaps, off, flaws };
    }
    let area = (100.0 * sheet.width_mm * sheet.height_mm / used.max(1.0)).min(100.0);
    Layout { score: area - 25.0 * overlaps as f32, overlaps, off: 0, flaws: 0 }
}

/// The cost of each flaw. The player can keep a small item away from all flaws. The patterns of a
/// large item always lie on some, so there each one costs less.
fn flaw_cost(area_mm2: f32) -> f32 {
    const MOST: f32 = 15.0;
    /// With this area or less, each flaw has the full cost.
    const SMALL_MM2: f32 = 40_000.0;
    MOST * (SMALL_MM2 / area_mm2.max(SMALL_MM2))
}
