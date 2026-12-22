use leather_core::{MAX_TENSION, Point, path_length, point_along};
use leather_data::{Action, Job, Step, StepKind, catalog};
use serde::{Deserialize, Serialize};

use crate::cover::is_sufficient;
use crate::follow::START_REACH_MM;
use crate::gesture::{Change, Gesture, Refused};
use crate::log::*;
use crate::plan::{HitTool, Plan, Shape};
use crate::score::{PartScores, hit_score, mean, open, pull_score, step_score};
use crate::target::{HitTarget, Target};

/// The version of the saved text.
const VERSION: u32 = 1;
/// A hit farther from its target than this is ignored.
const HIT_REACH_MM: f32 = 10.0;
/// The player can finish a row after this many good holes or stitches.
const GOOD_IN_A_ROW: usize = 5;
const GOOD_SCORE: f32 = 70.0;

/// All work on one item. The pictures and the scores come from this.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemWork {
    version: u32,
    pub(crate) item: String,
    pub(crate) leather: String,
    pub(crate) initials: String,
    /// One record for each step until the current step.
    pub(crate) log: Vec<StepLog>,
    /// The piece below the tool, until the player lifts it. It is not in the text: after a load,
    /// the tool is up.
    #[serde(skip)]
    held: Option<String>,
}

impl ItemWork {
    /// The error is a line for the player.
    pub fn start(item: &str, leather: &str, initials: &str) -> Result<Self, String> {
        let initials = initials.trim().to_uppercase();
        if !(1..=3).contains(&initials.chars().count())
            || !initials.chars().all(char::is_alphabetic)
        {
            return Err("Select one to three letters.".into());
        }
        let job = catalog().job(item, leather)?;
        let possible = job.steps().all(|s| Plan::new(&job, s, &initials).is_some());
        let first = job.steps().next().filter(|_| possible);
        let first = first.ok_or("This version of the game cannot make this item yet.")?;
        let log = vec![StepLog { id: first.id.clone(), ..Default::default() }];
        let (item, leather) = (item.into(), leather.into());
        Ok(Self { version: VERSION, item, leather, initials, log, held: None })
    }

    pub fn item(&self) -> &str {
        &self.item
    }

    pub fn leather(&self) -> &str {
        &self.leather
    }

    pub fn initials(&self) -> &str {
        &self.initials
    }

    pub fn job(&self) -> Job<'static> {
        catalog().job(&self.item, &self.leather).expect("`start` and `from_text` check the item")
    }

    /// The current step. `None` when the item is complete.
    pub fn step(&self) -> Option<&'static Step> {
        let current = self.log.last().filter(|log| log.state == State::Open)?;
        self.job().steps().find(|s| s.id == current.id)
    }

    fn plan_of(&self, step: &Step) -> Plan {
        Plan::new(&self.job(), step, &self.initials).expect("`start` checks each step")
    }

    fn plan(&self) -> Option<Plan> {
        self.step().map(|step| self.plan_of(step))
    }

    /// Each step that has a record, with its targets.
    pub(crate) fn worked(&self) -> impl Iterator<Item = (&'static Step, Plan, &StepLog)> {
        let steps: Vec<_> = self.job().steps().zip(&self.log).collect();
        let worked = steps.into_iter().filter(|(_, log)| !log.is_empty());
        worked.map(|(step, log)| (step, self.plan_of(step), log))
    }

    fn current(&self) -> &StepLog {
        self.log.last().expect("the log is never empty")
    }

    fn current_mut(&mut self) -> &mut StepLog {
        self.log.last_mut().expect("the log is never empty")
    }

    /// The piece on the bench. It stays the same until the player lifts the tool.
    pub fn active_piece(&self) -> Option<&str> {
        let plan = self.plan()?;
        let id = match &self.held {
            Some(piece) => piece.clone(),
            None => first_open_piece(&plan, self.current()).or_else(|| last_piece(&plan))?,
        };
        // The name from the item data lives long enough.
        self.job().piece(&id).map(|p| p.id.as_str())
    }

    pub fn target(&self) -> Target {
        let log = self.current();
        let Some(plan) = self.plan() else { return Target::Layout { pieces: Vec::new() } };
        match plan {
            Plan::Place(pieces) => Target::Layout { pieces },
            Plan::Follow(paths) => Target::Paths(paths),
            Plan::Hit { hits, .. } => Target::Hits(hits),
            Plan::Pull(ref rows) => {
                let row = plan.row_of(log.pulls.len()).map_or(rows.len() - 1, |row| row.0);
                Target::Stitches { seam: rows[row].seam.clone(), line: 0, count: rows[row].count }
            }
            Plan::Cover { targets, .. } => {
                let active = self.active_piece();
                let at = targets.iter().find(|t| Some(t.piece.as_str()) == active);
                let first = at.unwrap_or(&targets[0]);
                let piece = first.piece.clone();
                match (first.shape, &first.path[..]) {
                    (Shape::Area, outline) => Target::Area { piece, outline: outline.to_vec() },
                    (Shape::Fold, [a, .., b]) => Target::Press { piece, line: [*a, *b] },
                    _ => Target::Edge(
                        targets
                            .iter()
                            .map(|t| crate::PathTarget::new(&t.piece, t.path.clone()))
                            .collect(),
                    ),
                }
            }
        }
    }

    pub fn next_hit(&self) -> Option<HitTarget> {
        match self.plan()? {
            Plan::Hit { hits, .. } => hits.into_iter().nth(self.current().hits.0.len()),
            _ => None,
        }
    }

    /// The complete part of the current step, 0..=1.
    pub fn progress(&self) -> f32 {
        self.plan().map_or(1.0, |plan| progress(&plan, self.current()))
    }

    /// Adds one action. A refused action changes nothing.
    pub fn apply(&mut self, g: Gesture) -> Result<Change, Refused> {
        if !g.is_finite() {
            return Err(Refused::NotFinite);
        }
        if g == Gesture::Lift {
            self.held = None;
            return Ok(Change::None);
        }
        let Some(step) = self.step() else {
            let back = g == Gesture::Back;
            return Err(if back { Refused::CannotGoBack } else { Refused::WrongGesture });
        };
        let plan = self.plan_of(step);
        match (g, &plan) {
            (Gesture::NextStep, _) => self.next_step(&plan),
            (Gesture::Skip, _) => self.skip(step),
            (Gesture::Back, _) => self.back(&plan),
            (Gesture::FinishRow, _) => self.finish_row(&plan),
            (Gesture::Place { piece, at, turn_deg }, Plan::Place(pieces)) => {
                if !pieces.contains(&piece) {
                    return Err(Refused::WrongGesture);
                }
                let places = &mut self.current_mut().places;
                places.retain(|p| p.piece != piece);
                let turn_deg = exact(turn_deg.rem_euclid(360.0));
                places.push(PlaceLog { piece, at: exact_point(at), turn_deg });
                Ok(Change::Marked)
            }
            (Gesture::Follow { at }, Plan::Follow(_)) => Ok(self.follow(&plan, at)),
            (Gesture::Hit { at, angle_rad, force }, Plan::Hit { hits, tool, .. }) => {
                let log = &mut self.current_mut().hits.0;
                let near = hits.get(log.len()).is_some_and(|t| t.at.distance(at) <= HIT_REACH_MM);
                if !near {
                    return Ok(Change::None);
                }
                let angle_rad = exact(angle_rad.rem_euclid(std::f32::consts::TAU));
                let force = exact(force.clamp(0.0, 1.0));
                log.push(HitMark { at: exact_point(at), angle_rad, force });
                Ok(match tool {
                    HitTool::Slit | HitTool::Round => Change::HoleMade(open(force)),
                    HitTool::Letter | HitTool::Setter => Change::Marked,
                })
            }
            (Gesture::Pull { tension }, Plan::Pull(_)) => {
                let log = &mut self.current_mut().pulls;
                if plan.row_of(log.len()).is_none() {
                    return Ok(Change::None);
                }
                let tension = exact(tension.clamp(0.0, MAX_TENSION));
                log.push(tension);
                Ok(Change::StitchMade(tension))
            }
            (Gesture::Cover { at, pressure }, Plan::Cover { targets, .. })
                if targets[0].shape != Shape::Fold =>
            {
                Ok(self.cover(&plan, at, pressure))
            }
            (Gesture::Press { at, pressure }, Plan::Cover { targets, .. })
                if targets[0].shape == Shape::Fold =>
            {
                Ok(self.cover(&plan, at, pressure))
            }
            _ => Err(Refused::WrongGesture),
        }
    }

    fn follow(&mut self, plan: &Plan, at: Point) -> Change {
        let Plan::Follow(paths) = plan else { return Change::None };
        let Some(piece) = self.active_piece().map(str::to_string) else { return Change::None };
        let held = self.held.is_some();
        let logs = &mut self.current_mut().paths;
        let continues = held && logs.last().is_some_and(|l| !l.is_done(&paths[l.path]));
        if !continues {
            // The tool goes down: find the line that starts or continues here.
            let mm = |i| logs.iter().find(|l| l.path == i).map_or(0.0, |l| l.mm);
            let nearest = (0..paths.len())
                .filter(|i| paths[*i].piece == piece)
                .filter(|i| mm(*i) < path_length(&paths[*i].path) - 1.0)
                .map(|i| (point_along(&paths[i].path, mm(i)).distance(at), i))
                .filter(|(distance, _)| *distance <= START_REACH_MM)
                .min_by(|a, b| a.0.total_cmp(&b.0));
            let Some((_, path)) = nearest else { return Change::None };
            // The line in work is always the last one.
            let old = logs.iter().position(|l| l.path == path).map(|i| logs.remove(i));
            logs.push(old.unwrap_or_else(|| PathLog::new(path)));
        }
        let Some(log) = logs.last_mut() else { return Change::None };
        let before = log.mm;
        let first = log.points.0.is_empty();
        log.advance(&paths[log.path].path, at);
        let moved = first || log.mm > before;
        self.held = Some(piece);
        if moved { Change::Marked } else { Change::None }
    }

    fn cover(&mut self, plan: &Plan, at: Point, pressure: f32) -> Change {
        let Plan::Cover { targets, coats } = plan else { return Change::None };
        let Some(piece) = self.active_piece().map(str::to_string) else { return Change::None };
        let logs = &mut self.current_mut().covers;
        let full = |i| logs.iter().filter(|l| l.target == i && l.full).count();
        let nearest = (0..targets.len())
            .filter(|i| targets[*i].piece == piece && full(*i) < *coats)
            .map(|i| (targets[i].distance(at), i))
            .filter(|(distance, i)| *distance <= targets[*i].shape.reach_mm())
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((_, target)) = nearest else { return Change::None };
        let index = logs.iter().position(|l| l.target == target && !l.full).unwrap_or_else(|| {
            logs.push(CoverLog { target, full: false, dabs: Dabs::default() });
            logs.len() - 1
        });
        targets[target].dab(&mut logs[index], at, pressure);
        self.held = Some(piece);
        Change::Marked
    }

    fn next_step(&mut self, plan: &Plan) -> Result<Change, Refused> {
        if !is_ready(plan, self.current()) {
            return Err(Refused::TooEarly(self.too_early()));
        }
        let score = step_score(&self.job(), plan, self.current());
        self.current_mut().state = State::Done;
        let more = self.open_next();
        Ok(if more { Change::StepDone(score) } else { Change::ItemDone })
    }

    /// The help text of the next step, or a general text at the last step.
    fn too_early(&self) -> &'static str {
        let next = self.job().steps().nth(self.log.len());
        next.and_then(|s| catalog().help.get(&s.action.kind()))
            .map_or("Finish this step first.", |help| help.too_early.as_str())
    }

    fn skip(&mut self, step: &Step) -> Result<Change, Refused> {
        if !step.optional {
            return Err(Refused::NotOptional);
        }
        let id = step.id.clone();
        *self.current_mut() = StepLog { id, state: State::Skipped, ..Default::default() };
        Ok(if self.open_next() { Change::None } else { Change::ItemDone })
    }

    /// Opens the next step that is necessary. False: there are no more steps.
    fn open_next(&mut self) -> bool {
        self.held = None;
        for step in self.job().steps().skip(self.log.len()) {
            let left_out = |need: &String| {
                let state = self.log.iter().find(|l| l.id == *need).map(|l| l.state);
                matches!(state, Some(State::Skipped | State::NotNeeded))
            };
            let open = !step.needs.as_ref().is_some_and(left_out);
            let state = if open { State::Open } else { State::NotNeeded };
            self.log.push(StepLog { id: step.id.clone(), state, ..Default::default() });
            if open {
                return true;
            }
        }
        false
    }

    /// Removes the work on the last piece. An empty step opens the step before it again.
    fn back(&mut self, plan: &Plan) -> Result<Change, Refused> {
        if !self.current().is_empty() {
            remove_last_piece(plan, self.current_mut());
        } else {
            let before = &self.log[..self.log.len() - 1];
            let index = before.iter().rposition(|l| l.state != State::NotNeeded);
            let index = index.ok_or(Refused::CannotGoBack)?;
            let step = self.job().steps().nth(index).ok_or(Refused::CannotGoBack)?;
            let glued = matches!(step.action, Action::Glue { .. });
            if glued && self.log[index].state == State::Done {
                return Err(Refused::CannotGoBack);
            }
            let plan = self.plan_of(step);
            self.log.truncate(index + 1);
            let log = self.current_mut();
            log.state = State::Open;
            remove_last_piece(&plan, log);
        }
        self.held = None;
        Ok(Change::None)
    }

    /// True after five good holes or stitches in the current row.
    pub fn can_finish_row(&self) -> bool {
        self.plan().is_some_and(|plan| self.row_to_finish(&plan).is_some())
    }

    /// The first number that is not in the row.
    fn row_to_finish(&self, plan: &Plan) -> Option<usize> {
        let log = self.current();
        let scores: Vec<f32> = match plan {
            Plan::Hit { hits, tool: tool @ (HitTool::Slit | HitTool::Round), .. } => {
                log.hits.0.iter().zip(hits).map(|(h, t)| hit_score(*tool, t, h)).collect()
            }
            Plan::Pull(_) => log.pulls.iter().map(|t| pull_score(*t)).collect(),
            _ => return None,
        };
        let (_, start, count) = plan.row_of(scores.len())?;
        let last = scores[start..].last_chunk::<GOOD_IN_A_ROW>()?;
        // 70 itself is good. The records have steps of 0.01.
        last.iter().all(|s| *s >= GOOD_SCORE - 0.01).then_some(start + count)
    }

    /// Repeats the errors of the last five holes or stitches until the row is complete.
    fn finish_row(&mut self, plan: &Plan) -> Result<Change, Refused> {
        const TOO_EARLY: &str = "Make five good holes or stitches in a row first.";
        let end = self.row_to_finish(plan).ok_or(Refused::TooEarly(TOO_EARLY))?;
        let mut change = Change::None;
        for n in self.current().hits.0.len().max(self.current().pulls.len())..end {
            let source = n - GOOD_IN_A_ROW;
            let gesture = match plan {
                Plan::Hit { hits, .. } => {
                    let (hit, from, to) = (self.current().hits.0[source], &hits[source], &hits[n]);
                    // The error turns with the line.
                    let turn = to.angle_rad - from.angle_rad;
                    let (x, y) = (hit.at.x - from.at.x, hit.at.y - from.at.y);
                    let (sin, cos) = turn.sin_cos();
                    let at =
                        Point { x: to.at.x + x * cos - y * sin, y: to.at.y + x * sin + y * cos };
                    Gesture::Hit { at, angle_rad: hit.angle_rad + turn, force: hit.force }
                }
                _ => Gesture::Pull { tension: self.current().pulls[source] },
            };
            change = self.apply(gesture)?;
        }
        Ok(change)
    }

    /// The scores of all complete steps.
    fn scores(&self) -> Vec<(&'static Step, u8)> {
        let job = self.job();
        self.worked()
            .filter(|(_, _, log)| log.state == State::Done)
            .map(|(step, plan, log)| (step, step_score(&job, &plan, log)))
            .collect()
    }

    /// `None` until the step is complete, and when the player skipped it.
    pub fn step_score(&self, step_id: &str) -> Option<u8> {
        let (step, plan, log) = self.worked().find(|(step, _, _)| step.id == step_id)?;
        debug_assert_eq!(step.id, log.id);
        (log.state == State::Done).then(|| step_score(&self.job(), &plan, log))
    }

    /// `None` for a part that the item does not use, or that has no complete step yet.
    pub fn part_scores(&self) -> PartScores {
        let scores: Vec<_> = self.scores().iter().map(|(s, n)| (s.action.kind(), *n)).collect();
        PartScores::from_steps(&scores)
    }

    /// The best kind of step, and the kind that needs practice: its mean score is less than 90.
    pub fn advice(&self) -> (Option<StepKind>, Option<StepKind>) {
        let scores = self.scores();
        let mean_of = |kind: StepKind| {
            let of_kind = scores.iter().filter(|(s, _)| s.action.kind() == kind);
            Some((mean(of_kind.map(|(_, n)| f32::from(*n)))?, kind))
        };
        let kinds: Vec<_> = StepKind::ALL.into_iter().filter_map(mean_of).collect();
        let best = kinds.iter().max_by(|a, b| a.0.total_cmp(&b.0)).map(|k| k.1);
        let worst = kinds.iter().min_by(|a, b| a.0.total_cmp(&b.0));
        (best, worst.filter(|k| k.0 < 90.0 && Some(k.1) != best).map(|k| k.1))
    }

    pub fn to_text(&self) -> String {
        serde_json::to_string(self).expect("the records have only simple values")
    }

    /// Reads a saved item. The error is a line for the player.
    pub fn from_text(text: &str) -> Result<Self, String> {
        #[derive(Deserialize)]
        struct Version {
            version: u32,
        }
        let damaged = |e: &dyn std::fmt::Display| format!("The saved item is damaged: {e}.");
        let Version { version } = serde_json::from_str(text).map_err(|e| damaged(&e))?;
        if version != VERSION {
            return Err("The saved item is from another version of the game.".into());
        }
        let work: Self = serde_json::from_str(text).map_err(|e| damaged(&e))?;
        Self::start(&work.item, &work.leather, &work.initials)?;
        work.check().map_err(|e| damaged(&e))?;
        Ok(work)
    }

    /// Finds records that do not agree with the item data.
    fn check(&self) -> Result<(), &'static str> {
        let steps: Vec<_> = self.job().steps().collect();
        if self.log.is_empty() || self.log.len() > steps.len() {
            return Err("the number of steps is wrong");
        }
        for (i, (step, log)) in steps.iter().zip(&self.log).enumerate() {
            if step.id != log.id {
                return Err("the steps are different");
            }
            let last = i + 1 == self.log.len();
            let plan = self.plan_of(step);
            let state = match log.state {
                State::Open => last,
                State::Done => is_ready(&plan, log),
                State::Skipped => step.optional && log.is_empty(),
                State::NotNeeded => step.needs.is_some() && log.is_empty(),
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

/// True when all records belong to the targets.
fn fits(plan: &Plan, log: &StepLog) -> bool {
    let empty = StepLog { id: log.id.clone(), state: log.state, ..Default::default() };
    match plan {
        Plan::Place(pieces) => {
            let good = |p: &PlaceLog| {
                pieces.contains(&p.piece) && p.at.is_finite() && p.turn_deg.is_finite()
            };
            let one = |p: &PlaceLog| log.places.iter().filter(|q| q.piece == p.piece).count() == 1;
            log.places.iter().all(|p| good(p) && one(p))
                && *log == StepLog { places: log.places.clone(), ..empty }
        }
        Plan::Follow(paths) => {
            let good = |l: &PathLog| {
                let length = paths.get(l.path).map(|p| path_length(&p.path));
                length.is_some_and(|length| (0.0..=length + 0.1).contains(&l.mm))
                    && !l.points.0.is_empty()
                    && log.paths.iter().filter(|k| k.path == l.path).count() == 1
            };
            log.paths.iter().all(good) && *log == StepLog { paths: log.paths.clone(), ..empty }
        }
        Plan::Hit { hits, .. } => {
            log.hits.0.len() <= hits.len() && *log == StepLog { hits: log.hits.clone(), ..empty }
        }
        Plan::Pull(_) => {
            log.pulls.len() <= plan.rows().iter().sum()
                && log.pulls.iter().all(|t| (0.0..=MAX_TENSION).contains(t))
                && *log == StepLog { pulls: log.pulls.clone(), ..empty }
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
}

fn progress(plan: &Plan, log: &StepLog) -> f32 {
    let part = |done: usize, all: usize| if all == 0 { 1.0 } else { done as f32 / all as f32 };
    let part = match plan {
        Plan::Place(pieces) => part(log.places.len(), pieces.len()),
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

fn is_ready(plan: &Plan, log: &StepLog) -> bool {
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
fn first_open_piece(plan: &Plan, log: &StepLog) -> Option<String> {
    match plan {
        Plan::Place(pieces) => {
            pieces.iter().find(|p| !log.places.iter().any(|l| l.piece == **p)).cloned()
        }
        Plan::Follow(paths) => {
            let open = |i: &usize| !log.paths.iter().any(|l| l.path == *i && l.is_done(&paths[*i]));
            (0..paths.len()).find(open).map(|i| paths[i].piece.clone())
        }
        Plan::Hit { hits, .. } => hits.get(log.hits.0.len()).map(|h| h.piece.clone()),
        Plan::Pull(rows) => plan.row_of(log.pulls.len()).map(|row| rows[row.0].piece.clone()),
        Plan::Cover { targets, coats } => {
            let full = |i| log.covers.iter().filter(|l| l.target == i && l.full).count();
            (0..targets.len()).find(|i| full(*i) < *coats).map(|i| targets[i].piece.clone())
        }
    }
}

fn last_piece(plan: &Plan) -> Option<String> {
    match plan {
        Plan::Place(pieces) => pieces.last().cloned(),
        Plan::Follow(paths) => paths.last().map(|p| p.piece.clone()),
        Plan::Hit { hits, .. } => hits.last().map(|h| h.piece.clone()),
        Plan::Pull(rows) => rows.last().map(|r| r.piece.clone()),
        Plan::Cover { targets, .. } => targets.last().map(|t| t.piece.clone()),
    }
}

/// Removes all records of the piece that the player worked on last.
fn remove_last_piece(plan: &Plan, log: &mut StepLog) {
    log.places.pop();
    match plan {
        Plan::Place(_) => {}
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
