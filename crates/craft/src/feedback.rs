//! Tells what was good and what to change after the work, in plain words and with the places.
//! It reads the same records as the scores. A topic is one thing to look at, for example the angle of
//! the holes. Each topic says how many points it cost.

use std::f32::consts::{FRAC_PI_4, PI, TAU};

use leather_core::{
    HOLE_ERROR_FOR_0_MM, Point, SLIT_SLANT_RAD, TENSION_ERROR_FOR_0, distance_to_path,
    nearest_on_path, polygon_contains,
};
use leather_data::{Job, StepKind, catalog};

use crate::log::{CoverLog, HitMark, PathLog, StepLog};
use crate::plan::{HitTool, Plan, PullOn, PullRow, Shape};
use crate::score::{LINE_ERROR_FOR_0_MM, Layout, PartScores, layout, mean, open, step_score};
use crate::target::{HitTarget, PathTarget};
use crate::view::stitch_ends;
use crate::work::ItemWork;

/// A topic that cost this many points is a thing to change. A step with less than 90 needs practice.
const TO_CHANGE: f32 = 10.0;
/// A place on a line with a larger error gets a mark.
const LINE_ERROR_MM: f32 = 0.5;
/// A part of a line with a smaller error is good.
const GOOD_LINE_MM: f32 = 0.25;
/// A wave of this size is easy to see.
const CLEAR_WAVE_MM: f32 = 0.7;
/// A shorter good part gets no mark.
const GOOD_PART_MM: f32 = 10.0;
/// A gap of this part of an edge or a surface is easy to see, in percent.
const CLEAR_GAP: f32 = 3.0;
/// More marks for one topic hide the leather.
const MOST_MARKS: usize = 5;

/// One topic of one step.
#[derive(Clone, Debug, PartialEq)]
pub struct Finding {
    pub kind: StepKind,
    /// The name of the step, for example `Cut`.
    pub step: &'static str,
    pub step_id: &'static str,
    /// The points that it cost, 0..=100.
    pub loss: f32,
    /// What the leather shows.
    pub text: String,
    /// What to do the next time. Empty when it is good.
    pub change: &'static str,
    pub marks: Vec<Mark>,
}

impl Finding {
    /// True when `part` reads the score that this step belongs to.
    pub fn is_in(&self, part: impl Fn(&PartScores) -> Option<u8>) -> bool {
        part(&PartScores::from_steps(&[(self.kind, 0)])).is_some()
    }
}

/// A place on the leather, in the space of its piece.
#[derive(Clone, Debug, PartialEq)]
pub struct Mark {
    pub piece: String,
    pub kind: MarkKind,
    pub line: Vec<Point>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkKind {
    Good,
    Change,
    /// Where the exact work is.
    Exact,
}

/// The feedback on all complete steps.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Feedback {
    /// The best topic is first.
    pub good: Vec<Finding>,
    /// The topic that cost most is first.
    pub change: Vec<Finding>,
}

impl Feedback {
    /// The most important changes. More of them at once do not help the player.
    pub fn first_changes(&self) -> &[Finding] {
        &self.change[..self.change.len().min(3)]
    }

    /// What the player did best. A topic of a step without changes comes first.
    pub fn best(&self) -> Option<&Finding> {
        let clean = |f: &&Finding| self.change.iter().all(|change| change.kind != f.kind);
        self.good.iter().find(clean).or(self.good.first())
    }
}

impl ItemWork {
    /// The steps that an exercise prepares are not in it.
    pub fn feedback(&self) -> Feedback {
        let job = self.job();
        let mut all = Feedback::default();
        for (step, plan, log) in self.done() {
            let kind = step.action.kind();
            let mut topics = match &*plan {
                Plan::Place(_) => patterns(&layout(&job, self.hide(), &log.places)),
                Plan::Design { .. } => Vec::new(),
                Plan::Follow(paths) => lines(&job, kind, paths, log),
                Plan::Hit { hits, rows, tool } => {
                    let made = log.at_targets(hits.len()).into_iter().flatten();
                    let made: Vec<HitMark> = made.map(|i| log.hits.0[i]).collect();
                    holes(kind, hits, rows, *tool, &made)
                }
                Plan::Pull(rows) => {
                    let made = log.at_targets(plan.count()).into_iter().flatten();
                    let made: Vec<f32> = made.map(|i| log.pulls[i]).collect();
                    pulls(self, kind, rows, &made)
                }
                Plan::Cover { .. } => covers(kind, &plan, log),
            };
            topics.sort_by(|a, b| b.loss.total_cmp(&a.loss));
            let weak = step_score(&job, self.hide(), &plan, log) < 90;
            let name = catalog().help.get(&kind).map_or("", |help| help.name.as_str());
            for (i, topic) in topics.into_iter().enumerate() {
                let change = topic.loss >= TO_CHANGE || topic.is_clear || weak && i == 0;
                let finding = Finding {
                    kind,
                    step: name,
                    step_id: &step.id,
                    loss: topic.loss,
                    text: if change { topic.bad } else { topic.good },
                    change: if change { topic.change } else { "" },
                    marks: if change { topic.places } else { topic.good_places },
                };
                if change { &mut all.change } else { &mut all.good }.push(finding);
            }
        }
        all.good.sort_by(|a, b| a.loss.total_cmp(&b.loss));
        all.change.sort_by(|a, b| b.loss.total_cmp(&a.loss));
        all
    }
}

/// The two possible texts of a topic. `ItemWork::feedback` selects one.
#[derive(Default)]
struct Topic {
    loss: f32,
    /// A mistake that is easy to see, also when it costs little.
    is_clear: bool,
    good: String,
    bad: String,
    change: &'static str,
    places: Vec<Mark>,
    good_places: Vec<Mark>,
}

fn mark(piece: &str, kind: MarkKind, line: Vec<Point>) -> Mark {
    Mark { piece: piece.into(), kind, line }
}

// ---------------------------------------------------------------- patterns

/// Good places are not a topic. They are easy, and the best topic must be about the hands.
fn patterns(layout: &Layout) -> Vec<Topic> {
    let loss = 100.0 - layout.score.max(0.0);
    if loss < TO_CHANGE {
        return Vec::new();
    }
    let (bad, change) = if layout.overlaps > 0 {
        ("Some patterns lie on each other.", "Leave a small gap between the patterns.")
    } else if layout.off > 0 {
        ("A pattern is not fully on free leather.", "Keep the patterns on the free part.")
    } else if layout.flaws > 0 {
        (
            "Some pieces have scars or holes.",
            "Put the patterns away from them, or buy a better grade.",
        )
    } else {
        ("Much leather is lost between the patterns.", "Put the patterns near each other.")
    };
    vec![Topic { loss, bad: bad.into(), change, ..Topic::default() }]
}

// ------------------------------------------------------------------- lines

/// A place on the line of the player.
#[derive(Clone, Copy)]
struct Sample {
    at: Point,
    /// More than 0: too far inside the piece. Less than 0: too far outside.
    error_mm: f32,
    /// The part of the target line before this place, 0..=1.
    along: f32,
}

/// How far a place is inside a closed outline. Less than 0: outside.
fn depth(p: Point, outline: &[Point]) -> f32 {
    let away = distance_to_path(p, outline);
    if polygon_contains(outline, p) { away } else { -away }
}

fn samples(target: &PathTarget, log: &PathLog, outline: &[Point]) -> Vec<Sample> {
    const STEP_MM: f32 = 0.5;
    let points = &log.points.0;
    let between = points.windows(2).flat_map(|pair| {
        let count = (pair[0].distance(pair[1]) / STEP_MM).ceil().max(1.0) as usize;
        (0..count).map(move |i| pair[0].lerp(pair[1], i as f32 / count as f32))
    });
    let length = leather_core::path_length(&target.path).max(0.1);
    let sample = |at: Point| {
        let hit = nearest_on_path(at, &target.path)?;
        let inside = depth(at, outline) >= depth(hit.at, outline);
        let error_mm = if inside { hit.distance_mm } else { -hit.distance_mm };
        Some(Sample { at, error_mm, along: hit.along_mm / length })
    };
    between.chain(points.last().copied()).filter_map(sample).collect()
}

/// Parts of the line where `wanted` is true.
fn runs(line: &[Sample], wanted: impl Fn(&Sample) -> bool) -> Vec<&[Sample]> {
    line.chunk_by(|a, b| wanted(a) == wanted(b)).filter(|run| wanted(&run[0])).collect()
}

fn lines(job: &Job, kind: StepKind, paths: &[PathTarget], log: &StepLog) -> Vec<Topic> {
    let lines: Vec<(&PathTarget, Vec<Sample>)> = log
        .paths
        .iter()
        .filter_map(|l| {
            let target = &paths[l.path];
            let mut outline = job.cut_outline(job.piece(&target.piece)?).to_vec();
            outline.extend(outline.first().copied());
            Some((target, samples(target, l, &outline)))
        })
        .collect();
    let all = || lines.iter().flat_map(|(_, line)| line);
    let Some(offset) = mean(all().map(|s| s.error_mm)) else { return Vec::new() };
    let average = mean(all().map(|s| s.error_mm.abs())).unwrap_or(0.0);
    let sway = mean(all().map(|s| (s.error_mm - offset).abs())).unwrap_or(0.0);
    let most = all().map(|s| s.error_mm.abs()).fold(0.0, f32::max);
    let points = |mm: f32| (100.0 * mm / LINE_ERROR_FOR_0_MM).min(100.0);

    let limit = if most > LINE_ERROR_MM { LINE_ERROR_MM } else { most * 0.6 };
    let mut found: Vec<(f32, Mark)> = Vec::new();
    let mut best: Option<(f32, Mark)> = None;
    for (target, line) in &lines {
        let to_mark =
            |run: &[Sample], kind| mark(&target.piece, kind, run.iter().map(|s| s.at).collect());
        for run in runs(line, |s| s.error_mm.abs() > limit) {
            let size = run.iter().map(|s| s.error_mm.abs()).sum();
            // One place has no length.
            if run.len() > 2 {
                found.push((size, to_mark(run, MarkKind::Change)));
            }
        }
        for run in runs(line, |s| s.error_mm.abs() <= GOOD_LINE_MM) {
            let length: f32 = run.windows(2).map(|p| p[0].at.distance(p[1].at)).sum();
            if length > GOOD_PART_MM && best.as_ref().is_none_or(|b| length > b.0) {
                best = Some((length, to_mark(run, MarkKind::Good)));
            }
        }
    }
    let mut places = worst(found);
    if !places.is_empty() {
        let exact =
            lines.iter().filter(|(target, _)| places.iter().any(|p| p.piece == target.piece));
        let exact: Vec<_> =
            exact.map(|(t, _)| mark(&t.piece, MarkKind::Exact, t.path.clone())).collect();
        places.extend(exact);
    }

    let tool = match kind {
        StepKind::Cut => "cut",
        StepKind::Skive => "skiving knife",
        StepKind::Bevel => "beveler",
        StepKind::SetZip => "zip tape",
        _ => "line",
    };
    let on_edge = matches!(kind, StepKind::Skive | StepKind::Bevel | StepKind::SetZip);
    let away = offset.abs();
    let bad = match (kind, offset > 0.0) {
        (StepKind::MarkStitchLine, true) => {
            format!("On average, the line is {away:.1} mm too far from the edge.")
        }
        (StepKind::MarkStitchLine, false) => {
            format!("On average, the line is {away:.1} mm too near to the edge.")
        }
        (_, true) if on_edge => format!("The {tool} is {away:.1} mm inside the edge."),
        (_, false) if on_edge => format!("The {tool} is {away:.1} mm off the edge."),
        (StepKind::Decorate, _) => format!("The {tool} is {away:.1} mm beside the drawing."),
        (_, true) => format!("Most of the {tool} is inside the pattern, by {away:.1} mm."),
        (_, false) => format!("Most of the {tool} is outside the pattern, by {away:.1} mm."),
    };
    let good = if average < 0.05 {
        format!("The {tool} is exact.")
    } else {
        format!("On average, the {tool} is only {average:.1} mm from the exact line.")
    };
    let offset_topic = Topic {
        loss: points(away),
        good,
        bad,
        change: match kind {
            StepKind::Cut => "Put the blade on the line before you pull. Zoom in to see the line.",
            StepKind::MarkStitchLine => "Keep one leg of the divider on the edge all the time.",
            StepKind::Skive | StepKind::Bevel => "Keep the tool on the edge. Zoom in to see it.",
            _ => "Put the tool on the line before you pull. Zoom in to see the line.",
        },
        places: places.clone(),
        good_places: best.into_iter().map(|b| b.1).collect(),
        is_clear: false,
    };
    let wrong: Vec<f32> = all().filter(|s| s.error_mm.abs() > limit).map(|s| s.along).collect();
    let share = |part: fn(f32) -> bool| {
        wrong.iter().filter(|along| part(**along)).count() as f32 / wrong.len().max(1) as f32
    };
    let place = if share(|along| along < 0.2) > 0.6 {
        " Most of the error is near the start."
    } else if share(|along| along > 0.8) > 0.6 {
        " Most of the error is near the end."
    } else {
        ""
    };
    let sway_topic = Topic {
        loss: points(sway),
        is_clear: all().any(|s| (s.error_mm - offset).abs() > CLEAR_WAVE_MM),
        good: if sway < 0.1 {
            format!("The {tool} is even, without waves.")
        } else {
            format!("The {tool} has only small waves.")
        },
        bad: format!("The {tool} moves from side to side, by up to {most:.1} mm.{place}"),
        change: match kind {
            StepKind::Cut => "Pull the knife at one slow speed. You can stop and continue.",
            StepKind::Skive => "Use even strokes. Keep the blade almost flat.",
            StepKind::Bevel => "Push at one angle and one speed.",
            _ => "Pull the tool at one slow speed. You can stop and continue.",
        },
        places,
        good_places: offset_topic.good_places.clone(),
    };
    vec![offset_topic, sway_topic]
}

/// The largest marks.
fn worst(mut found: Vec<(f32, Mark)>) -> Vec<Mark> {
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    found.into_iter().take(MOST_MARKS).map(|f| f.1).collect()
}

// ------------------------------------------------------------------- hits

/// One hit against its target.
struct Error {
    /// In the direction of the row.
    along_mm: f32,
    across_mm: f32,
    turn_rad: f32,
    /// 1.0 is sufficient force.
    open: f32,
}

fn hit_error(tool: HitTool, target: &HitTarget, hit: &HitMark) -> Error {
    let row = target.angle_rad - if tool == HitTool::Slit { SLIT_SLANT_RAD } else { 0.0 };
    let (sin, cos) = row.sin_cos();
    let (x, y) = (hit.at.x - target.at.x, hit.at.y - target.at.y);
    let period = match tool {
        HitTool::Slit => PI,
        HitTool::Letter | HitTool::Pattern => TAU,
        HitTool::Round | HitTool::Setter => 0.0,
    };
    let turn_rad = if period > 0.0 {
        (hit.angle_rad - target.angle_rad + period / 2.0).rem_euclid(period) - period / 2.0
    } else {
        0.0
    };
    Error {
        along_mm: x * cos + y * sin,
        across_mm: y * cos - x * sin,
        turn_rad,
        open: open(hit.force),
    }
}

/// A ring around a place.
fn ring(at: Point, radius: f32) -> Vec<Point> {
    let place = |i: u8| {
        let (sin, cos) = (f32::from(i) * TAU / 24.0).sin_cos();
        Point { x: at.x + radius * cos, y: at.y + radius * sin }
    };
    (0..=24).map(place).collect()
}

fn holes(
    kind: StepKind,
    targets: &[HitTarget],
    rows: &[usize],
    tool: HitTool,
    hits: &[HitMark],
) -> Vec<Topic> {
    let errors: Vec<Error> = hits.iter().zip(targets).map(|(h, t)| hit_error(tool, t, h)).collect();
    let count = errors.len();
    if count == 0 {
        return Vec::new();
    }
    let thing = match tool {
        HitTool::Slit | HitTool::Round => "holes",
        HitTool::Letter => "letters",
        HitTool::Pattern => "stamps",
        HitTool::Setter => "hits",
    };
    // The points that one hit loses, for one kind of error.
    let topic = |loss: &dyn Fn(&Error) -> f32| {
        let losses: Vec<f32> = errors.iter().map(loss).collect();
        let wrong = losses.iter().filter(|l| **l >= TO_CHANGE).count();
        let found =
            losses.iter().enumerate().filter(|(_, l)| **l >= TO_CHANGE).map(|(i, l)| {
                (*l, mark(&targets[i].piece, MarkKind::Change, ring(hits[i].at, 2.2)))
            });
        let mut places = worst(found.collect());
        if tool == HitTool::Slit || tool == HitTool::Round {
            let exact = losses.iter().zip(targets).filter(|(l, _)| **l >= TO_CHANGE);
            let exact = exact.take(MOST_MARKS).map(|(_, t)| {
                let (x, y) = (1.1 * t.angle_rad.cos(), 1.1 * t.angle_rad.sin());
                let line = [-1.0, 1.0].map(|s| Point { x: t.at.x + s * x, y: t.at.y + s * y });
                mark(&t.piece, MarkKind::Exact, line.into())
            });
            places.extend(exact.collect::<Vec<_>>());
        }
        let loss = mean(losses.into_iter()).unwrap_or(0.0);
        (Topic { loss, places, ..Default::default() }, wrong)
    };
    let most = |f: &dyn Fn(&Error) -> f32| errors.iter().map(f).fold(0.0, f32::max);
    let place = |mm: f32| 100.0 * (mm.abs() / HOLE_ERROR_FOR_0_MM).min(1.0);
    // A mean loss can come from many small errors.
    let of = |wrong: usize| if wrong == 0 { "Some".into() } else { format!("{wrong} of {count}") };
    let mut topics = Vec::new();

    if matches!(tool, HitTool::Slit | HitTool::Letter | HitTool::Pattern) {
        let (row, wrong) = topic(&|e| place(e.across_mm));
        let far = most(&|e| e.across_mm.abs());
        topics.push(Topic {
            good: format!("The {thing} are in one line."),
            bad: format!("{} {thing} are beside the line, by up to {far:.1} mm.", of(wrong)),
            change: match tool {
                HitTool::Letter | HitTool::Pattern => {
                    "Put the stamp on the line and hold it straight. Then hit it."
                }
                _ => "Put the chisel on the line and hold it straight. Then hit it.",
            },
            ..row
        });
        let (spacing, _) = topic(&|e| place(e.along_mm));
        // The first number of each row has no space before it.
        let mut spaces: Vec<f32> = Vec::new();
        let mut start = 0;
        for row in rows {
            let end = (start + row).min(count);
            spaces.extend(hits[start.min(end)..end].windows(2).map(|p| p[0].at.distance(p[1].at)));
            start = end;
        }
        let low = spaces.iter().copied().fold(f32::INFINITY, f32::min);
        let high = spaces.iter().copied().fold(0.0, f32::max);
        topics.push(Topic {
            good: format!("The spaces between the {thing} are equal."),
            // Two letters have only one space.
            bad: if high - low < 0.1 {
                format!("The {thing} are not on their marks.")
            } else {
                format!("The spaces are not equal. They go from {low:.1} to {high:.1} mm.")
            },
            change: match tool {
                HitTool::Slit => {
                    "At a real bench, put the first tooth in the last hole. Here, hit in the ring."
                }
                _ => "Put each stamp in the centre of its ring.",
            },
            ..spacing
        });
        let (turn, wrong) = topic(&|e| 50.0 * (e.turn_rad.abs() / FRAC_PI_4).min(1.0));
        let far = most(&|e| e.turn_rad.abs()).to_degrees();
        topics.push(Topic {
            good: format!("The {thing} have the same angle."),
            bad: format!("{} {thing} are turned, by up to {far:.0} degrees.", of(wrong)),
            change: "Keep the tool in the direction of the line. Here, Q and E turn it.",
            ..turn
        });
    } else {
        let (centre, wrong) = topic(&|e| place(e.along_mm.hypot(e.across_mm)));
        let far = most(&|e| e.along_mm.hypot(e.across_mm));
        topics.push(Topic {
            good: format!("The {thing} are on their marks."),
            bad: format!("{} {thing} are beside their marks, by up to {far:.1} mm.", of(wrong)),
            change: match kind {
                StepKind::PunchRound => "Put the punch on the mark and hold it straight.",
                _ => "Put the tool on the mark and hold it straight.",
            },
            ..centre
        });
    }
    let (force, wrong) = topic(&|e| 50.0 * (1.0 - e.open));
    topics.push(Topic {
        good: match tool {
            HitTool::Slit | HitTool::Round => "All holes are fully open.".into(),
            HitTool::Letter | HitTool::Pattern => format!("The {thing} are equally deep."),
            HitTool::Setter => "Each hit has sufficient force.".into(),
        },
        bad: match tool {
            HitTool::Slit | HitTool::Round => format!("{} holes are only part open.", of(wrong)),
            HitTool::Letter | HitTool::Pattern => format!("{} {thing} are weak.", of(wrong)),
            HitTool::Setter => format!("{} hits are too weak.", of(wrong)),
        },
        change: match tool {
            HitTool::Letter | HitTool::Pattern => {
                "Hit the stamp one time with more force. Here, hold the button for half a second."
            }
            _ => "Hit with more force. Here, hold the button for half a second or longer.",
        },
        ..force
    });
    topics
}

// ------------------------------------------------------------------- pulls

fn pulls(work: &ItemWork, kind: StepKind, rows: &[PullRow], pulls: &[f32]) -> Vec<Topic> {
    let Some(average) = mean(pulls.iter().copied()) else { return Vec::new() };
    let points = |difference: f32| 100.0 * (difference.abs() / TENSION_ERROR_FOR_0).min(1.0);
    let count = pulls.len();
    let loose = pulls.iter().filter(|t| points(**t - 1.0) >= TO_CHANGE && **t < 1.0).count();
    let tight = pulls.iter().filter(|t| points(**t - 1.0) >= TO_CHANGE && **t > 1.0).count();
    let places = pull_places(work, kind, rows, pulls, |t| points(t - 1.0));
    let thing = match kind {
        StepKind::Stitch | StepKind::SecureThread => "stitches",
        _ => "pulls",
    };
    let level = if average < 1.0 {
        Topic {
            bad: format!("{loose} of {count} {thing} are loose."),
            change: "Pull a little farther each time.",
            ..Default::default()
        }
    } else {
        Topic {
            bad: format!("{tight} of {count} {thing} are too tight."),
            change: "Stop each pull a little earlier.",
            ..Default::default()
        }
    };
    let spread = mean(pulls.iter().map(|t| (t - average).abs())).unwrap_or(0.0);
    vec![
        Topic {
            loss: points(average - 1.0),
            good: format!("On average, the tension of the {thing} is correct."),
            places: places.clone(),
            ..level
        },
        Topic {
            loss: points(spread),
            good: format!("The {thing} have the same tension."),
            bad: format!(
                "The tension changes: {loose} {thing} are loose and {tight} are too tight."
            ),
            change: "Pull with the same force each time.",
            places,
            ..Default::default()
        },
    ]
}

/// A mark around each wrong stitch.
fn pull_places(
    work: &ItemWork,
    kind: StepKind,
    rows: &[PullRow],
    pulls: &[f32],
    loss: impl Fn(f32) -> f32,
) -> Vec<Mark> {
    let mut found = Vec::new();
    let mut start = 0;
    for row in rows {
        let holes = match &row.on {
            PullOn::Seam(seam) => work.seam_holes(seam, 0),
            PullOn::Places(_) => Vec::new(),
        };
        for (i, tension) in pulls.iter().skip(start).take(row.count).enumerate() {
            let lost = loss(*tension);
            if lost < TO_CHANGE {
                continue;
            }
            let line = match &row.on {
                PullOn::Places(places) => ring(places[i].at, 2.2),
                PullOn::Seam(_) => {
                    let ends = stitch_ends(kind == StepKind::SecureThread, i, holes.len());
                    let Some((a, b)) = ends.and_then(|(a, b)| holes.get(a).zip(holes.get(b)))
                    else {
                        continue;
                    };
                    around(a.at, b.at, 1.4)
                }
            };
            found.push((lost, mark(&row.piece, MarkKind::Change, line)));
        }
        start += row.count;
    }
    worst(found)
}

/// A long ring around a line.
fn around(a: Point, b: Point, radius: f32) -> Vec<Point> {
    let direction = (b.y - a.y).atan2(b.x - a.x);
    let half = |centre: Point, from: f32| {
        (0..=8u8).map(move |i| {
            let (sin, cos) = (from + PI * f32::from(i) / 8.0).sin_cos();
            Point { x: centre.x + radius * cos, y: centre.y + radius * sin }
        })
    };
    let mut line: Vec<Point> =
        half(b, direction - PI / 2.0).chain(half(a, direction + PI / 2.0)).collect();
    line.push(line[0]);
    line
}

// ------------------------------------------------------------------- covers

fn covers(kind: StepKind, plan: &Plan, log: &StepLog) -> Vec<Topic> {
    let Plan::Cover { targets, .. } = plan else { return Vec::new() };
    let logs: Vec<&CoverLog> = log.covers.iter().collect();
    let average = |f: &dyn Fn(&CoverLog) -> f32| mean(logs.iter().map(|l| f(l))).unwrap_or(0.0);
    let Some(first) = logs.first().map(|l| &targets[l.target]) else { return Vec::new() };
    let looks = |l: &CoverLog| targets[l.target].quality(l);
    let area = if first.shape.is_surface() { "surface" } else { "edge" };
    let area = if first.shape == Shape::Fold { "fold" } else { area };

    let mut gaps = Vec::new();
    for l in &logs {
        let target = &targets[l.target];
        let empty = target.gaps(l);
        if target.shape.is_surface() {
            let size = target.reach_mm() / 3.0;
            gaps.extend(
                empty
                    .concat()
                    .into_iter()
                    .map(|p| (1.0, mark(&target.piece, MarkKind::Change, ring(p, size)))),
            );
        } else {
            let long = empty.into_iter().filter(|gap| gap.len() > 1);
            gaps.extend(
                long.map(|gap| (gap.len() as f32, mark(&target.piece, MarkKind::Change, gap))),
            );
        }
    }
    let share = average(&|l| 100.0 * (1.0 - looks(l).covered));
    let mut topics = vec![Topic {
        loss: share,
        is_clear: share >= CLEAR_GAP,
        good: format!("You worked on the full {area}."),
        bad: format!("{share:.0} % of the {area} is not done."),
        change: match kind {
            StepKind::Dye => {
                "Move in small circles that meet. Look for places with the old colour."
            }
            StepKind::Sand => "Sand from one end to the other, until the full edge is level.",
            StepKind::FinishEdge => "Rub from one end to the other, until the full edge is done.",
            _ => "Go over all of it, from one end to the other.",
        },
        places: worst(gaps),
        ..Default::default()
    }];
    let off = average(&|l| looks(l).off_mm);
    topics.push(Topic {
        loss: average(&|l| 100.0 * looks(l).off_mm / targets[l.target].reach_mm()),
        good: format!("The tool stays on the {area}."),
        bad: format!("On average, the tool is {off:.1} mm beside the {area}."),
        change: "Keep the centre of the tool on it. Zoom in to see it.",
        ..Default::default()
    });
    if first.shape.is_press() {
        topics.push(Topic {
            loss: average(&|l| 100.0 * (1.0 - looks(l).firm)),
            good: "The pressure is sufficient.".into(),
            bad: "The pressure is too low.".into(),
            change: "Hold the button a little longer before you move.",
            ..Default::default()
        });
        topics.push(Topic {
            loss: average(&|l| 200.0 * looks(l).uneven).min(100.0),
            good: "The pressure is even.".into(),
            bad: "The pressure is not the same everywhere.".into(),
            change: "Move slowly, and press all parts with the same force.",
            ..Default::default()
        });
    }
    if first.shape == Shape::Lining {
        let air: Vec<Mark> = logs
            .iter()
            .flat_map(|l| {
                let target = &targets[l.target];
                let places = target.bubbles(l).into_iter();
                places.map(|p| mark(&target.piece, MarkKind::Change, ring(p, 4.0)))
            })
            .collect();
        topics.push(Topic {
            loss: average(&|l| 100.0 * looks(l).air),
            good: "No air stays below the lining.".into(),
            bad: format!("Air stays at {} places below the lining.", air.len()),
            change: "Press from the centre to the edges.",
            places: air.into_iter().take(MOST_MARKS).collect(),
            ..Default::default()
        });
    }
    topics
}
