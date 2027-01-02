//! Combos and the live score. Exact work in a row makes the combo longer, and a long combo
//! multiplies the points. One mistake ends the combo. It never takes points away, and it does not
//! change the item.
//!
//! The work gives a `Beat` for each hit, each pull, and each short part of a line or a surface.
//! `Run::follow` finds the new beats after each gesture. It reads only the records of `ItemWork`.
//! The points are for fun. The quality of the item comes from `score.rs` alone.

use std::collections::{BTreeMap, BTreeSet};

use leather_core::{distance_to_path, path_length, point_along};
use leather_data::StepKind;
use serde::{Deserialize, Serialize};

use crate::cover::FULL;
use crate::follow::gaps;
use crate::gesture::{Change, Gesture};
use crate::log::{CoverLog, PathLog, State, StepLog};
use crate::plan::{CoverTarget, Plan};
use crate::score::{LINE_ERROR_FOR_0_MM, hit_score, mean, pull_score};
use crate::target::PathTarget;
use crate::work::{ItemWork, units};

/// The combo that starts each multiplier: from 5 in a row the points are doubled.
pub const MULTIPLIERS: [(u32, u32); 5] = [(0, 1), (5, 2), (15, 3), (30, 4), (60, 5)];
/// A complete step gives this many points for each point of its score.
const CLEAR_POINTS: u32 = 10;
/// A shorter step cannot be clean. It would be too easy.
const CLEAN_BEATS: u32 = 3;

/// A beat of a line has about this length. The lines of a large item have longer beats, or the
/// player would hear hundreds of them.
const BEAT_MM: f32 = 20.0;
const LONGEST_BEAT_MM: f32 = 80.0;
const MOST_LINE_BEATS: f32 = 60.0;
/// A surface has this many beats in each coat.
const SURFACE_BEATS: (usize, usize) = (4, 12);
/// One beat of a surface has about this many tested places.
const SURFACE_PLACES: usize = 12;

/// How exact one beat is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Grade {
    /// It ends the combo.
    Off,
    /// The combo stays, but it does not grow.
    Good,
    Great,
    Perfect,
}

impl Grade {
    pub const ALL: [Self; 4] = [Self::Off, Self::Good, Self::Great, Self::Perfect];

    /// `quality` is 0..=100, the same as a score.
    pub fn of(quality: f32) -> Self {
        // The records have steps of 0.01, so the limits have a little space.
        match quality + 0.01 {
            90.0.. => Self::Perfect,
            65.0.. => Self::Great,
            35.0.. => Self::Good,
            _ => Self::Off,
        }
    }

    /// The points before the multiplier.
    pub fn points(self) -> u32 {
        match self {
            Self::Off => 10,
            Self::Good => 30,
            Self::Great => 60,
            Self::Perfect => 100,
        }
    }

    /// The combo grows with this grade.
    pub fn grows(self) -> bool {
        self >= Self::Great
    }

    /// The word for the player.
    pub fn word(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::Good => "Good",
            Self::Great => "Great",
            Self::Perfect => "Perfect",
        }
    }
}

/// One short part of the work.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Beat {
    pub grade: Grade,
    /// 0..=100.
    pub quality: f32,
    /// With the multiplier. 0: the player did this work again after `Back`, so it is already paid.
    pub points: u32,
    /// The combo and the multiplier after this beat.
    pub combo: u32,
    pub multiplier: u32,
    /// The combo that ended with this beat. 0: no combo ended.
    pub ended: u32,
    /// Part of a line or a surface. More beats follow quickly, so show less for each one.
    pub flows: bool,
    /// The game made it for the player, for example with `FinishRow`.
    pub auto: bool,
}

/// A complete step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clear {
    /// The score of the step, 0..=100.
    pub score: u8,
    pub points: u32,
    /// Each beat of the step was great or perfect. It doubles the points.
    pub clean: bool,
}

/// What one gesture gave.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Gain {
    Beat(Beat),
    Clear(Clear),
}

/// The score of the work on one item, from its first step to its last one. `app` saves it with the
/// work.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Run {
    pub points: u32,
    pub combo: u32,
    pub best_combo: u32,
    /// The number of beats of each grade, in the order of `Grade::ALL`.
    pub grades: [u32; 4],
    /// The kinds of work with one or more clean steps.
    pub clean: BTreeSet<StepKind>,
    /// The beats of the current step, and how many of them were not great.
    step: [u32; 2],
    /// The number of paid beats in each part of a step. Work after `Back` is not paid again.
    paid: BTreeMap<usize, u32>,
    /// The steps with a paid end, by the number of their last part.
    cleared: BTreeSet<usize>,
    /// It is not in the text: `resume` finds it.
    #[serde(skip)]
    seen: Seen,
}

/// The beats of the current part that `Run` already knows.
#[derive(Clone, Debug, Default, PartialEq)]
struct Seen {
    unit: usize,
    /// The number of hits or pulls.
    count: usize,
    /// The lines and surfaces.
    parts: Vec<Part>,
}

/// The beats on one line or surface.
#[derive(Clone, Debug, Default, PartialEq)]
struct Part {
    /// The number of beats, for all coats.
    all: usize,
    done: BTreeSet<usize>,
    line: LineState,
    coat: Coat,
}

/// The number of records and their length at the last look.
type LineState = (usize, f32);

/// The coat that the player makes now. A long edge has thousands of places, so each dab is
/// compared with them only one time.
#[derive(Clone, Debug, Default, PartialEq)]
struct Coat {
    /// Starts at 1.
    number: usize,
    /// The number of dabs that `covered` has.
    dabs: usize,
    /// The first dab of the current beat.
    from: usize,
    covered: Vec<bool>,
    places: usize,
}

pub fn multiplier(combo: u32) -> u32 {
    MULTIPLIERS.iter().rev().find(|(from, _)| combo >= *from).map_or(1, |m| m.1)
}

/// The combo that starts the next multiplier. `None` at the highest one.
pub fn next_multiplier(combo: u32) -> Option<u32> {
    MULTIPLIERS.iter().map(|m| m.0).find(|from| combo < *from)
}

impl Run {
    /// A new score for this work. Work that is already done gives no points.
    pub fn start(work: &ItemWork) -> Self {
        let mut run = Self::default();
        run.resume(work);
        let count = run.seen.beats();
        run.paid.insert(run.seen.unit, count);
        run
    }

    /// The next item continues this combo and these points.
    pub fn go_on(&mut self, work: &ItemWork) {
        let new = Self::start(work);
        (self.step, self.paid, self.cleared, self.seen) =
            (new.step, new.paid, new.cleared, new.seen);
    }

    /// Removes the points and the combo. The work on the bench stays known.
    pub fn reset(&mut self) {
        (self.points, self.combo, self.best_combo, self.grades) = (0, 0, 0, [0; 4]);
        self.clean.clear();
    }

    /// Call it after a load, before the first gesture.
    pub fn resume(&mut self, work: &ItemWork) {
        self.seen = Seen::of(work);
    }

    /// `false` when the work changed without `follow`: it is a different item, or it was loaded.
    pub fn knows(&self, work: &ItemWork) -> bool {
        self.seen.unit == work.current_unit() && self.seen.count == work.current().count()
    }

    pub fn multiplier(&self) -> u32 {
        multiplier(self.combo)
    }

    /// The number of beats until now.
    pub fn beats(&self) -> u32 {
        self.grades.iter().sum()
    }

    /// Call it after each gesture that `ItemWork::apply` took. `work` is the work after it.
    /// `by_hand`: the player made the gesture. If not, it gives points but cannot help or end a
    /// combo. `FinishRow` is never by hand.
    pub fn follow(
        &mut self,
        work: &ItemWork,
        gesture: &Gesture,
        change: Change,
        by_hand: bool,
    ) -> Vec<Gain> {
        let unit = work.current_unit();
        if unit != self.seen.unit || matches!(change, Change::ItemDone) {
            let clear = self.clear(work, change);
            self.seen = Seen::of(work);
            if !matches!(change, Change::PartDone(_)) {
                self.step = [0, 0];
            }
            return clear.map(Gain::Clear).into_iter().collect();
        }
        if *gesture == Gesture::Back {
            self.seen = Seen::of(work);
            return Vec::new();
        }
        if change == Change::None {
            return Vec::new();
        }
        let Some(plan) = work.plan() else { return Vec::new() };
        let log = work.current();
        let flows = matches!(*plan, Plan::Follow(_) | Plan::Cover { .. });
        let qualities: Vec<f32> = match &*plan {
            Plan::Place(_) | Plan::Design { .. } => return Vec::new(),
            Plan::Hit { hits, tool, .. } => (self.seen.count..log.count())
                .map(|i| hit_score(*tool, &hits[log.target_of(i)], &log.hits.0[i]))
                .collect(),
            Plan::Pull(_) => {
                log.pulls.iter().skip(self.seen.count).map(|t| pull_score(*t)).collect()
            }
            Plan::Follow(_) | Plan::Cover { .. } => self.seen.look(&plan, log),
        };
        let beats = qualities.len() as u32;
        if !flows {
            self.seen.count = log.count();
        }
        let first = self.seen.beats() - beats;
        let auto = !by_hand || *gesture == Gesture::FinishRow;
        let beat = |(i, quality): (usize, f32)| {
            Gain::Beat(self.add(first + i as u32 + 1, quality, flows, auto))
        };
        qualities.into_iter().enumerate().map(beat).collect()
    }

    /// `number` is the number of complete beats in this part of the step, with this beat.
    fn add(&mut self, number: u32, quality: f32, flows: bool, auto: bool) -> Beat {
        let grade = Grade::of(quality);
        let paid = self.paid.entry(self.seen.unit).or_default();
        let is_new = number > *paid;
        *paid = number.max(*paid);
        let (mut ended, mut points) = (0, 0);
        if is_new {
            if !auto && grade.grows() {
                self.combo += 1;
                self.best_combo = self.best_combo.max(self.combo);
            } else if !auto && grade == Grade::Off {
                ended = std::mem::take(&mut self.combo);
            }
            points = grade.points() * self.multiplier();
            self.points = self.points.saturating_add(points);
            self.grades[grade as usize] += 1;
            self.step[0] += 1;
            self.step[1] += u32::from(!grade.grows());
        }
        let (combo, multiplier) = (self.combo, self.multiplier());
        Beat { grade, quality, points, combo, multiplier, ended, flows, auto }
    }

    /// The points for the step that is now complete. A skipped step has no score, so it gives none.
    fn clear(&mut self, work: &ItemWork, change: Change) -> Option<Clear> {
        if !matches!(change, Change::StepDone(_) | Change::ItemDone) {
            return None;
        }
        let score = match change {
            Change::StepDone(score) => score,
            _ => work.step_score(&units(&work.job()).nth(self.seen.unit)?.0.id)?,
        };
        if !self.cleared.insert(self.seen.unit) {
            return None;
        }
        let clean = self.step[0] >= CLEAN_BEATS && self.step[1] == 0;
        if clean && let Some((step, _)) = units(&work.job()).nth(self.seen.unit) {
            self.clean.insert(step.action.kind());
        }
        let points = clear_points(score, clean);
        self.points = self.points.saturating_add(points);
        Some(Clear { score, points, clean })
    }
}

fn clear_points(score: u8, clean: bool) -> u32 {
    u32::from(score) * CLEAR_POINTS * if clean { 2 } else { 1 }
}

impl Seen {
    fn of(work: &ItemWork) -> Self {
        let unit = work.current_unit();
        let Some(plan) = work.plan() else { return Self { unit, ..Self::default() } };
        let part = |all| Part { all, ..Part::default() };
        let parts = beats_on_parts(&plan).into_iter().map(part).collect();
        let mut seen = Self { unit, count: work.current().count(), parts };
        seen.look(&plan, work.current());
        seen
    }

    fn beats(&self) -> u32 {
        (self.count + self.parts.iter().map(|part| part.done.len()).sum::<usize>()) as u32
    }

    /// Finds the new beats on lines and surfaces, and gives their qualities.
    fn look(&mut self, plan: &Plan, log: &StepLog) -> Vec<f32> {
        let parts = self.parts.iter_mut().enumerate();
        match plan {
            Plan::Follow(paths) => {
                parts.flat_map(|(i, part)| part.look_at_line(&paths[i], &log.paths, i)).collect()
            }
            Plan::Cover { targets, coats } => parts
                .flat_map(|(i, p)| p.look_at_coats(&targets[i], *coats, &log.covers, i))
                .collect(),
            _ => Vec::new(),
        }
    }
}

impl Part {
    fn look_at_line(&mut self, target: &PathTarget, logs: &[PathLog], i: usize) -> Vec<f32> {
        let of_line = || logs.iter().filter(|l| l.path == i);
        let line = of_line().fold((0, 0.0), |(n, mm), l| (n + 1, mm + l.mm - l.from));
        if line == self.line {
            return Vec::new();
        }
        self.line = line;
        let length = path_length(&target.path);
        let open = gaps(logs, i, length);
        let size = length / self.all as f32;
        let is_done = |k: &usize| {
            let (from, to) = (*k as f32 * size, (*k + 1) as f32 * size);
            // The tool is always a little before the end of its record.
            const SAME_MM: f32 = 0.05;
            !open.iter().any(|gap| gap.0 < to - SAME_MM && gap.1 > from + SAME_MM)
        };
        let quality = |k: &usize| {
            const PLACES: usize = 5;
            let error = |n: usize| {
                let mm = (*k as f32 + (n as f32 + 0.5) / PLACES as f32) * size;
                let at = point_along(&target.path, mm);
                of_line().map(|l| distance_to_path(at, &l.points.0)).fold(f32::INFINITY, f32::min)
            };
            let error = mean((0..PLACES).map(error)).unwrap_or(0.0);
            (100.0 * (1.0 - error / LINE_ERROR_FOR_0_MM)).max(0.0)
        };
        let done: BTreeSet<usize> = if line.0 == 0 {
            BTreeSet::new()
        } else {
            (0..self.all).filter(|k| self.done.contains(k) || is_done(k)).collect()
        };
        let qualities = done.difference(&self.done).map(quality).collect();
        self.done = done;
        qualities
    }

    fn look_at_coats(
        &mut self,
        target: &CoverTarget,
        coats: usize,
        logs: &[CoverLog],
        i: usize,
    ) -> Vec<f32> {
        let of_target = || logs.iter().filter(|l| l.target == i);
        let Some(last) = of_target().next_back() else { return Vec::new() };
        let number = of_target().count();
        let coat = &mut self.coat;
        if coat.number != number {
            *coat = Coat { number, ..Coat::default() };
        }
        // The last dab can get a higher pressure later.
        let dabs = &last.dabs.0;
        let new = &dabs[coat.dabs.saturating_sub(1).min(dabs.len())..];
        coat.places += target.cover_places(new, &mut coat.covered);
        coat.dabs = dabs.len();
        let covered = coat.places as f32 / coat.covered.len().max(1) as f32;
        let part = if last.full { 1.0 } else { (covered / FULL).min(0.99) };
        let done = (number - 1) as f32 + part;
        let done = ((done / coats as f32 * self.all as f32 + 1e-3) as usize).min(self.all);
        let count = done.saturating_sub(self.done.len());
        if count == 0 {
            return Vec::new();
        }
        let from = coat.from.min(dabs.len().saturating_sub(1));
        let quality = target.care(&dabs[from..]);
        coat.from = dabs.len();
        self.done = (0..done).collect();
        vec![quality; count]
    }
}

impl ItemWork {
    /// The points of a perfect player for the steps that are complete now. With `Run::points`, it
    /// gives a part of the best possible score that is fair for each item.
    pub fn perfect_points(&self) -> u32 {
        let (mut points, mut combo) = (0u32, 0);
        let mut in_step = 0;
        let done = |log: &StepLog| log.state == State::Done;
        let all: Vec<_> = units(&self.job()).zip(&self.log).collect();
        for (i, ((step, part), log)) in all.iter().enumerate() {
            if self.is_prepared(&step.id) || !done(log) {
                continue;
            }
            let beats = all_beats(&self.plan_of(step, *part));
            for _ in 0..beats {
                combo += 1;
                points += Grade::Perfect.points() * multiplier(combo);
            }
            in_step += beats;
            // The parts of a step that a design does not need come after the others.
            let is_last = !all[i + 1..].iter().any(|((s, _), l)| s.id == step.id && done(l));
            if is_last && self.is_complete(&step.id) {
                points += clear_points(100, in_step >= CLEAN_BEATS);
                in_step = 0;
            }
        }
        points
    }
}

/// The number of beats in an item without its optional steps and its design. 0: the item does not
/// exist in this leather. This makes all plans of the item, so keep the number.
pub fn beats_of(item: &str, leather: &str) -> u32 {
    let Ok(work) = ItemWork::start(item, leather, "AB") else { return 0 };
    let units = units(&work.job());
    let own = units.filter(|(step, _)| !step.optional && step.action.kind() != StepKind::Decorate);
    own.map(|(step, part)| all_beats(&work.plan_of(step, part))).sum()
}

/// The number of beats in a full part of a step.
fn all_beats(plan: &Plan) -> u32 {
    let beats = match plan {
        Plan::Hit { hits, .. } => hits.len(),
        Plan::Pull(_) => plan.count(),
        _ => beats_on_parts(plan).iter().sum(),
    };
    beats as u32
}

/// The number of beats on each line or surface.
fn beats_on_parts(plan: &Plan) -> Vec<usize> {
    match plan {
        Plan::Follow(paths) => {
            line_beats(&paths.iter().map(|p| path_length(&p.path)).collect::<Vec<_>>())
        }
        Plan::Cover { targets, coats } => {
            cover_beats(targets).into_iter().map(|beats| beats * coats).collect()
        }
        _ => Vec::new(),
    }
}

/// The number of beats on each line of a step.
fn line_beats(lengths: &[f32]) -> Vec<usize> {
    let all: f32 = lengths.iter().sum();
    let size = (all / MOST_LINE_BEATS).clamp(BEAT_MM, LONGEST_BEAT_MM);
    lengths.iter().map(|length| (length / size).round().max(1.0) as usize).collect()
}

/// The number of beats of one coat on each target.
fn cover_beats(targets: &[CoverTarget]) -> Vec<usize> {
    let lengths = targets.iter().filter(|t| !t.shape.is_surface()).map(|t| path_length(&t.path));
    let mut lines = line_beats(&lengths.collect::<Vec<_>>()).into_iter();
    let (least, most) = SURFACE_BEATS;
    let beats = |target: &CoverTarget| {
        if target.shape.is_surface() {
            return (target.samples().len() / SURFACE_PLACES).clamp(least, most);
        }
        lines.next().unwrap_or(1)
    };
    targets.iter().map(beats).collect()
}
