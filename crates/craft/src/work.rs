use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use leather_core::{MAX_TENSION, Point};
use leather_data::{
    Action, Color, ColorUse, Job, Sheet, Step, StepKind, Suits, catalog, find_design,
};
use serde::{Deserialize, Serialize};

use crate::follow::{LineChoice, Stroke, advance, smooth_old};
use crate::gesture::{Change, Gesture, Refused};
use crate::hide::Hide;
use crate::log::*;
use crate::parts::{Part, Work, parts};
use crate::plan::{HitTool, Plan, PullOn, Shape};
use crate::progress::{is_ready, last_piece, open_piece, progress, remove_last_piece};
use crate::robot;
use crate::score::{PartScores, hit_score, mean, open, pull_score, step_score};
use crate::target::Target;

/// The version of the saved text.
const VERSION: u32 = 1;
/// A hit farther from its target than this is ignored.
const HIT_REACH_MM: f32 = 10.0;
/// The free leather around the patterns on a simple sheet.
const SHEET_SPACE_MM: f32 = 12.0;
/// A pattern can be this far over the edge of a simple sheet.
const SHEET_TOUCH_MM: f32 = 0.5;
/// The player can finish a row after this many good holes or stitches.
const GOOD_IN_A_ROW: usize = 5;
const GOOD_SCORE: f32 = 70.0;
/// A line for the player.
pub const OFF_SHEET: &str = "A pattern is not fully on the leather.";

/// All work on one item. The pictures and the scores come from this.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ItemWork {
    version: u32,
    pub(crate) item: String,
    pub(crate) leather: String,
    pub(crate) initials: String,
    /// The sheet of the player. `None`: a new sheet that is just large enough.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) hide: Option<Hide>,
    /// False in a save from before the tools became steady. `from_text` corrects such a save.
    #[serde(default)]
    steady: bool,
    /// One record for each step until the current step. A step with parts has one for each part.
    pub(crate) log: Vec<StepLog>,
    /// The ids of the colours that the player selected.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) colors: BTreeMap<ColorUse, String>,
    /// It is not in the text: after a load, the tool is up.
    #[serde(skip)]
    pub(crate) hand: Hand,
}

/// What the player does with the tool now.
#[derive(Clone, Debug, Default)]
pub(crate) struct Hand {
    /// The piece below the tool, until the player lifts it.
    piece: Option<String>,
    /// The tool on a line, until the player lifts it.
    pub stroke: Option<Stroke>,
    /// The last place on a line, also after the lift.
    pub last: Option<Stroke>,
    /// The place that the player selected for the next hit or pull.
    pub chosen: Option<usize>,
    /// The line of a design, until the player lifts the tool.
    choice: Option<LineChoice>,
}

impl Hand {
    fn lift(&mut self) {
        *self = Self { last: self.last, ..Self::default() };
    }
}

/// The place of the tool is not a part of the work.
impl PartialEq for Hand {
    fn eq(&self, other: &Self) -> bool {
        self.piece == other.piece
    }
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
        let possible =
            units(&job).all(|(s, part)| Plan::new(&job, s, part, &initials, None).is_some());
        let first = job.steps().next().filter(|_| possible);
        let first = first.ok_or("This version of the game cannot make this item yet.")?;
        let log = vec![StepLog { id: first.id.clone(), ..Default::default() }];
        let (item, leather) = (item.into(), leather.into());
        let mut work = Self {
            version: VERSION,
            item,
            leather,
            initials,
            hide: None,
            steady: true,
            log,
            colors: BTreeMap::new(),
            hand: Hand::default(),
        };
        while work.step().is_some_and(|step| work.is_prepared(&step.id)) {
            robot::play_step(&mut work, &robot::Player::PERFECT);
            work.apply(Gesture::NextStep).map_err(|_| "The game cannot prepare this exercise.")?;
        }
        Ok(work)
    }

    /// True for the steps of an exercise that the game does. A usual item has no such steps.
    pub(crate) fn is_prepared(&self, step_id: &str) -> bool {
        catalog().exercise(&self.item).is_some_and(|e| !e.practise.iter().any(|id| id == step_id))
    }

    /// The steps that the player does. An exercise prepares the other steps.
    pub fn own_steps(&self) -> Vec<&'static Step> {
        let mut steps: Vec<_> = self.job().steps().collect();
        steps.retain(|step| !self.is_prepared(&step.id));
        steps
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

    /// Changes the letters. It works only until the player stamps the first letter.
    pub fn set_initials(&mut self, initials: &str) -> Result<(), Refused> {
        let new = Self::start(&self.item, &self.leather, initials);
        let new = new.map_err(|_| Refused::WrongGesture)?.initials;
        if new != self.initials && self.stamp_logs().any(|log| !log.is_empty()) {
            return Err(Refused::WrongGesture);
        }
        self.initials = new;
        Ok(())
    }

    /// True in the step with the letters, until the first letter is on the leather.
    pub fn can_change_letters(&self) -> bool {
        self.current().is_empty() && self.step().is_some_and(|s| s.action.stamps_letters())
    }

    /// The letters on the item. `None` when the player did not stamp all of them.
    pub fn stamped_letters(&self) -> Option<&str> {
        let job = self.job();
        let mut stamps = job.steps().filter(|step| step.action.stamps_letters());
        stamps.any(|step| self.is_complete(&step.id)).then_some(&*self.initials)
    }

    /// The records of the steps that put the letters on the leather.
    fn stamp_logs(&self) -> impl Iterator<Item = &StepLog> {
        let units = units(&self.job()).zip(&self.log);
        units.filter(|((step, _), _)| step.action.stamps_letters()).map(|(_, log)| log)
    }

    /// The player starts on this sheet. It works only while the first step is empty.
    pub fn set_hide(&mut self, hide: Hide) -> Result<(), Refused> {
        if self.log.len() > 1 || !self.current().is_empty() || !hide.is_correct() {
            return Err(Refused::WrongGesture);
        }
        self.hide = Some(hide);
        Ok(())
    }

    pub fn hide(&self) -> Option<&Hide> {
        self.hide.as_ref()
    }

    /// The sheet of the layout step, with a good place for each pattern of the main leather.
    pub fn sheet(&self) -> Sheet {
        self.hide.as_ref().map_or_else(|| self.simple_sheet(), Hide::sheet)
    }

    fn simple_sheet(&self) -> Sheet {
        let mut sheet = self.job().sheet();
        sheet.width_mm += 2.0 * SHEET_SPACE_MM;
        sheet.height_mm += 2.0 * SHEET_SPACE_MM;
        for piece in &mut sheet.pieces {
            piece.at.x += SHEET_SPACE_MM;
            piece.at.y += SHEET_SPACE_MM;
        }
        sheet
    }

    /// The patterns of the layout step that are not fully on a simple sheet. On a sheet of the
    /// player, the shop looks at the places.
    pub fn off_sheet(&self) -> Vec<&str> {
        let places = &self.current().places;
        if self.hide.is_some() || places.is_empty() || self.step().is_none() {
            return Vec::new();
        }
        let (job, sheet) = (self.job(), self.simple_sheet());
        let inside = |p: Point| {
            (-SHEET_TOUCH_MM..=sheet.width_mm + SHEET_TOUCH_MM).contains(&p.x)
                && (-SHEET_TOUCH_MM..=sheet.height_mm + SHEET_TOUCH_MM).contains(&p.y)
        };
        let is_off = |place: &PlaceLog| {
            let Some(piece) = job.piece(&place.piece) else { return false };
            // A piece of another leather is not on this sheet.
            let of_sheet = sheet.pieces.iter().any(|p| p.piece == place.piece);
            of_sheet && !place.on_sheet(job.cut_outline(piece)).into_iter().all(inside)
        };
        places.iter().filter(|p| is_off(p)).map(|p| p.piece.as_str()).collect()
    }

    pub fn job(&self) -> Job<'static> {
        catalog().job(&self.item, &self.leather).expect("`start` and `from_text` check the item")
    }

    /// The colour that the player can select now: the current step uses it, and no work with it is
    /// done yet. All thread of an item has one colour. The same is true for dye, paint and metal.
    pub fn open_color(&self) -> Option<ColorUse> {
        let what = self.job().color_use(&self.step()?.action)?;
        (!self.has_color(what)).then_some(what)
    }

    /// True after the first work with this colour.
    fn has_color(&self, what: ColorUse) -> bool {
        let job = self.job();
        let mut worked = units(&job).zip(&self.log).filter(|(_, log)| !log.is_empty());
        worked.any(|((step, _), _)| job.color_use(&step.action) == Some(what))
    }

    /// The colour of this work, also before it starts. It is the usual colour until the player
    /// selects a different one.
    pub fn color_for(&self, what: ColorUse) -> &'static Color {
        let id = self.colors.get(&what).map(String::as_str);
        catalog().color(what, id).expect("`check` finds a use without colours")
    }

    /// The id of the colour on the item. `None`: the item has no such work yet, or the player
    /// skipped it.
    pub fn color(&self, what: ColorUse) -> Option<&'static str> {
        self.has_color(what).then(|| self.color_for(what).id.as_str())
    }

    /// The current step. `None` when the item is complete.
    pub fn step(&self) -> Option<&'static Step> {
        let current = self.log.last().filter(|log| log.state == State::Open)?;
        self.job().steps().find(|s| s.id == current.id)
    }

    /// The current part of the step: its number, its tool and a line for the player.
    pub fn part(&self) -> Option<Part> {
        let mut part = parts(self.step()?).get(self.current().part).copied()?;
        if part.work == Work::Pattern {
            part.tool = self.pattern_tool();
        }
        Some(part)
    }

    /// The id of the tool in use. `None`: the player uses the fingers.
    pub fn tool(&self) -> Option<&'static str> {
        self.part()?.tool
    }

    /// The targets of a step. Large items have thousands of holes and points, so a plan is made only
    /// one time.
    pub(crate) fn plan_of(&self, step: &'static Step, part: usize) -> Rc<Plan> {
        // A plan of a design is good only for one place of the design.
        type Plans = HashMap<(*const Step, usize), (Option<PlaceLog>, Rc<Plan>)>;
        thread_local! {
            /// The plans of the last item, its leather and the initials.
            static PLANS: RefCell<([String; 3], Plans)> = RefCell::default();
        }
        let is_design = step.action.kind() == StepKind::Decorate && part > 0;
        let laid = if is_design { self.design_log(&step.id) } else { None };
        PLANS.with_borrow_mut(|(item, plans)| {
            if [&self.item, &self.leather, &self.initials] != item.each_ref() {
                *item = [&self.item, &self.leather, &self.initials].map(String::clone);
                plans.clear();
            }
            let plan = || Plan::new(&self.job(), step, part, &self.initials, laid);
            let plan = || Rc::new(plan().expect("`start` checks each step"));
            let new = || (laid.cloned(), plan());
            let kept = plans.entry((std::ptr::from_ref(step), part)).or_insert_with(new);
            if kept.0.as_ref() != laid {
                *kept = new();
            }
            kept.1.clone()
        })
    }

    pub(crate) fn plan(&self) -> Option<Rc<Plan>> {
        self.step().map(|step| self.plan_of(step, self.current().part))
    }

    /// The complete steps of the player, with their targets and records.
    pub(crate) fn done(&self) -> impl Iterator<Item = (&'static Step, Rc<Plan>, &StepLog)> {
        self.worked().filter(|(s, _, log)| log.state == State::Done && !self.is_prepared(&s.id))
    }

    /// Each step or part of a step that has a record, with its targets.
    pub(crate) fn worked(&self) -> impl Iterator<Item = (&'static Step, Rc<Plan>, &StepLog)> {
        let units: Vec<_> = units(&self.job()).zip(&self.log).collect();
        let worked = units.into_iter().filter(|(_, log)| !log.is_empty());
        worked.map(|((step, part), log)| (step, self.plan_of(step, part), log))
    }

    pub(crate) fn current(&self) -> &StepLog {
        self.log.last().expect("the log is never empty")
    }

    /// The number of the current part of a step, from 0. See `units`.
    pub(crate) fn current_unit(&self) -> usize {
        self.log.len() - 1
    }

    fn current_mut(&mut self) -> &mut StepLog {
        self.log.last_mut().expect("the log is never empty")
    }

    /// The piece on the bench. It stays the same until the player lifts the tool.
    pub fn active_piece(&self) -> Option<&str> {
        let plan = self.plan()?;
        let id = match &self.hand.piece {
            Some(piece) => piece.clone(),
            None => open_piece(&plan, self.current()).or_else(|| last_piece(&plan))?,
        };
        // The name from the item data lives long enough.
        self.job().piece(&id).map(|p| p.id.as_str())
    }

    pub fn target(&self) -> Target {
        let Some(plan) = self.plan() else { return Target::Layout { pieces: Vec::new() } };
        match &*plan {
            Plan::Place(pieces) => Target::Layout { pieces: pieces.clone() },
            Plan::Follow(paths) => Target::Paths(paths.clone()),
            Plan::Hit { hits, .. } => Target::Hits(hits.clone()),
            Plan::Pull(rows) => {
                let row = self.next_index().and_then(|n| plan.row_of(n));
                let row = row.map_or(rows.len() - 1, |row| row.0);
                let (piece, count) = (rows[row].piece.clone(), rows[row].count);
                match &rows[row].on {
                    PullOn::Seam(seam) => Target::Stitches { seam: seam.clone(), line: 0, count },
                    PullOn::Places(places) => Target::Pulls { piece, places: places.clone() },
                }
            }
            Plan::Design { piece, space } => {
                let laid = self.current().places.first().map(|p| (p.piece.clone(), p.laid()));
                Target::Design { piece: piece.clone(), space: *space, laid }
            }
            Plan::Cover { targets, .. } => {
                let active = self.active_piece();
                let at = targets.iter().find(|t| Some(t.piece.as_str()) == active);
                let first = at.unwrap_or(&targets[0]);
                let piece = first.piece.clone();
                if let Some(ground) = &first.ground {
                    return Target::Ground { piece, ground: ground.clone() };
                }
                match (first.shape, &first.path[..]) {
                    (Shape::Form | Shape::Lining, outline) => {
                        Target::PressArea { piece, outline: outline.to_vec() }
                    }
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

    /// The number of pulls that the current row still needs.
    pub(crate) fn pulls_left(&self) -> usize {
        let row = self.plan().zip(self.next_index()).and_then(|(plan, n)| plan.row_of(n));
        row.map_or(0, |(_, start, count)| {
            count - self.current().targets().filter(|n| (start..start + count).contains(n)).count()
        })
    }

    /// The complete part of the current step, 0..=1. A step with parts starts at 0 for each part.
    pub fn progress(&self) -> f32 {
        self.plan().map_or(1.0, |plan| progress(&plan, self.current()))
    }

    /// True when `NextStep` works. This can be before `progress` is 1.0.
    pub fn can_go_next(&self) -> bool {
        self.plan().is_some_and(|plan| is_ready(&plan, self.current()))
            && self.off_sheet().is_empty()
    }

    /// Adds one action. A refused action changes nothing.
    pub fn apply(&mut self, g: Gesture) -> Result<Change, Refused> {
        if !g.is_finite() {
            return Err(Refused::NotFinite);
        }
        if g == Gesture::Lift {
            self.hand.lift();
            return Ok(Change::None);
        }
        let Some(step) = self.step() else {
            let back = g == Gesture::Back;
            return Err(if back { Refused::CannotGoBack } else { Refused::WrongGesture });
        };
        let plan = self.plan_of(step, self.current().part);
        match (g, &*plan) {
            (Gesture::NextStep, _) => self.next_step(&plan),
            (Gesture::Skip, _) => self.skip(step),
            (Gesture::Back, _) => self.back(&plan),
            (Gesture::FinishRow, _) => self.finish_row(&plan),
            (Gesture::Color { what, id }, _) => {
                let exists = catalog().colors_for(what).iter().any(|c| c.id == id);
                if self.open_color() != Some(what) || !exists {
                    return Err(Refused::WrongGesture);
                }
                self.colors.insert(what, id);
                Ok(Change::None)
            }
            (Gesture::Place { piece, at, turn_deg }, Plan::Place(pieces)) => {
                if !pieces.contains(&piece) {
                    return Err(Refused::WrongGesture);
                }
                let places = &mut self.current_mut().places;
                places.retain(|p| p.piece != piece);
                let turn_deg = exact(turn_deg.rem_euclid(360.0));
                places.push(PlaceLog { piece, at: exact_point(at), turn_deg, scale: 1.0 });
                Ok(Change::Marked)
            }
            (Gesture::GoTo { place }, Plan::Hit { .. } | Plan::Pull(_))
                if self.can_go_to(place) =>
            {
                self.hand.chosen = Some(place);
                Ok(Change::None)
            }
            (Gesture::Design { id, laid }, Plan::Design { space, .. }) => {
                let design = find_design(&id).filter(|design| design.fits(space));
                let laid = design.ok_or(Refused::WrongGesture)?.settle(space, laid);
                let (at, turn_deg) = (exact_point(laid.at), exact(laid.turn_deg));
                let place = PlaceLog { piece: id, at, turn_deg, scale: exact(laid.scale) };
                self.current_mut().places = vec![place];
                Ok(Change::Marked)
            }
            (Gesture::Follow { at }, Plan::Follow(_)) => Ok(self.follow(step, &plan, at)),
            (Gesture::Hit { at, angle_rad, force }, Plan::Hit { hits, tool, .. }) => {
                let next = self.next_index();
                let Some(next) = next.filter(|n| hits[*n].at.distance(at) <= HIT_REACH_MM) else {
                    return Ok(Change::None);
                };
                self.hand.chosen = None;
                let angle_rad = exact(angle_rad.rem_euclid(std::f32::consts::TAU));
                let force = exact(force.clamp(0.0, 1.0));
                let log = self.current_mut();
                log.next_is(next);
                log.hits.0.push(HitMark { at: exact_point(at), angle_rad, force });
                Ok(match tool {
                    HitTool::Slit | HitTool::Round => Change::HoleMade(open(force)),
                    HitTool::Letter | HitTool::Setter | HitTool::Pattern => Change::Marked,
                })
            }
            (Gesture::Pull { tension }, Plan::Pull(_)) => {
                let Some(next) = self.next_index() else { return Ok(Change::None) };
                self.hand.chosen = None;
                let tension = exact(tension.clamp(0.0, MAX_TENSION));
                let log = self.current_mut();
                log.next_is(next);
                log.pulls.push(tension);
                Ok(Change::StitchMade(tension))
            }
            (Gesture::Cover { at, pressure }, Plan::Cover { targets, .. })
                if !targets[0].shape.is_press() =>
            {
                Ok(self.cover(&plan, at, pressure))
            }
            (Gesture::Press { at, pressure }, Plan::Cover { targets, .. })
                if targets[0].shape.is_press() =>
            {
                Ok(self.cover(&plan, at, pressure))
            }
            _ => Err(Refused::WrongGesture),
        }
    }

    fn follow(&mut self, step: &Step, plan: &Plan, at: Point) -> Change {
        let Plan::Follow(paths) = plan else { return Change::None };
        let Some(piece) = self.active_piece().map(str::to_string) else { return Change::None };
        let lines: Vec<usize> = (0..paths.len()).filter(|i| paths[*i].piece == piece).collect();
        let mut stroke = self.hand.stroke;
        let is_design = step.action.kind() == StepKind::Decorate;
        let mut choice = self.hand.choice.take();
        let logs = &mut self.current_mut().paths;
        let marked = if is_design {
            let choice = choice.get_or_insert_with(|| LineChoice::new(logs));
            choice.advance(logs, &mut stroke, paths, &lines, at)
        } else {
            advance(logs, &mut stroke, paths, &lines, at)
        };
        self.hand.choice = choice;
        self.hand.stroke = stroke;
        if stroke.is_some() {
            self.hand.last = stroke;
            self.hand.piece = Some(piece);
        }
        if marked { Change::Marked } else { Change::None }
    }

    fn cover(&mut self, plan: &Plan, at: Point, pressure: f32) -> Change {
        let Plan::Cover { targets, coats } = plan else { return Change::None };
        let Some(piece) = self.active_piece().map(str::to_string) else { return Change::None };
        // A coat is full a little before its last place. The rest of the stroke still belongs to it.
        let strokes = self.hand.piece.is_some();
        let logs = &mut self.current_mut().covers;
        let is_last = |i: usize| {
            let same = |l: &&CoverLog| l.target == logs[i].target && l.full;
            logs.iter().filter(same).count() >= *coats
        };
        let gap = (0..logs.len()).find(|i| {
            let target = &targets[logs[*i].target];
            let is_near = target.piece == piece && target.distance(at) <= target.reach_mm();
            logs[*i].full && is_near && target.fills_gap(&logs[*i], at, strokes || is_last(*i))
        });
        if let Some(gap) = gap {
            targets[logs[gap].target].dab(&mut logs[gap], at, pressure);
            self.hand.piece = Some(piece);
            return Change::Marked;
        }
        let full = |i| logs.iter().filter(|l| l.target == i && l.full).count();
        let nearest = (0..targets.len())
            .filter(|i| targets[*i].piece == piece && full(*i) < *coats)
            .map(|i| (targets[i].distance(at), i))
            .filter(|(distance, i)| *distance <= targets[*i].reach_mm())
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((_, target)) = nearest else { return Change::None };
        let index = logs.iter().position(|l| l.target == target && !l.full).unwrap_or_else(|| {
            logs.push(CoverLog { target, full: false, dabs: Dabs::default() });
            logs.len() - 1
        });
        targets[target].dab(&mut logs[index], at, pressure);
        self.hand.piece = Some(piece);
        Change::Marked
    }

    fn next_step(&mut self, plan: &Plan) -> Result<Change, Refused> {
        if !self.off_sheet().is_empty() {
            return Err(Refused::TooEarly(OFF_SHEET));
        }
        if !is_ready(plan, self.current()) {
            return Err(Refused::TooEarly(self.too_early()));
        }
        let (id, unit) = (self.current().id.clone(), self.current_unit());
        self.current_mut().state = State::Done;
        // The scores of a large item take time, so only the necessary one is calculated.
        let part = |work: &Self| step_score(&work.job(), work.hide(), plan, &work.log[unit]);
        Ok(if !self.open_next() {
            Change::ItemDone
        } else if self.current().id == id {
            Change::PartDone(part(self))
        } else {
            Change::StepDone(self.step_score(&id).unwrap_or_else(|| part(self)))
        })
    }

    /// The help text of the next step, or a general text at the last step.
    fn too_early(&self) -> &'static str {
        let next = units(&self.job()).nth(self.log.len());
        if next.is_some_and(|(_, part)| part > 0) {
            return "Finish this part first.";
        }
        next.and_then(|(s, _)| catalog().help.get(&s.action.kind()))
            .map_or("Finish this step first.", |help| help.too_early.as_str())
    }

    fn skip(&mut self, step: &Step) -> Result<Change, Refused> {
        // The first part is already on the leather.
        if !step.optional || self.current().part > 0 {
            return Err(Refused::NotOptional);
        }
        let id = step.id.clone();
        *self.current_mut() = StepLog { id, state: State::Skipped, ..Default::default() };
        Ok(if self.open_next() { Change::None } else { Change::ItemDone })
    }

    /// Opens the next step that is necessary. False: there are no more steps.
    fn open_next(&mut self) -> bool {
        self.hand = Hand::default();
        for (step, part) in units(&self.job()).skip(self.log.len()) {
            let left_out = |need: &String| {
                let state = self.log.iter().find(|l| l.id == *need).map(|l| l.state);
                matches!(state, Some(State::Skipped | State::NotNeeded))
            };
            // Some designs do not need all tools.
            let by_design = part > 0 && step.action.kind() == StepKind::Decorate;
            let open = !step.needs.as_ref().is_some_and(left_out)
                && !(part > 0 && left_out(&step.id))
                && !(by_design && self.plan_of(step, part).is_empty());
            let state = if open { State::Open } else { State::NotNeeded };
            self.log.push(StepLog { id: step.id.clone(), part, state, ..Default::default() });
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
            let (step, part) = units(&self.job()).nth(index).ok_or(Refused::CannotGoBack)?;
            if self.is_prepared(&step.id)
                || is_final(&step.action, part) && self.log[index].state == State::Done
            {
                return Err(Refused::CannotGoBack);
            }
            let plan = self.plan_of(step, part);
            self.log.truncate(index + 1);
            let log = self.current_mut();
            log.state = State::Open;
            // The design stays, so the player can move it.
            if !matches!(*plan, Plan::Design { .. }) {
                remove_last_piece(&plan, log);
            }
        }
        self.hand = Hand::default();
        Ok(Change::None)
    }

    /// True after five good holes, hits or stitches in the current row, or after three good lines
    /// of a design.
    pub fn can_finish_row(&self) -> bool {
        self.plan().is_some_and(|plan| match &*plan {
            Plan::Follow(paths) => self.can_finish_lines(paths),
            _ => self.row_to_finish(&plan).is_some(),
        })
    }

    /// The last five holes or stitches when they are good, and the open places in their row.
    fn row_to_finish(&self, plan: &Plan) -> Option<([usize; GOOD_IN_A_ROW], Vec<usize>)> {
        let log = self.current();
        let score = |i: usize| match plan {
            Plan::Hit { hits, tool, .. }
                if *tool != HitTool::Letter && *tool != HitTool::Setter =>
            {
                Some(hit_score(*tool, &hits[log.target_of(i)], &log.hits.0[i]))
            }
            Plan::Pull(_) => Some(pull_score(log.pulls[i])),
            _ => None,
        };
        let (_, start, count) = plan.row_of(log.targets().next_back()?)?;
        let row = start..start + count;
        let in_row: Vec<usize> =
            (0..log.count()).filter(|i| row.contains(&log.target_of(*i))).collect();
        let last = *in_row.last_chunk::<GOOD_IN_A_ROW>()?;
        // 70 itself is good. The records have steps of 0.01.
        let good = last.iter().all(|i| score(*i).is_some_and(|s| s >= GOOD_SCORE - 0.01));
        let done = log.at_targets(plan.count());
        let open: Vec<usize> = row.filter(|n| done[*n].is_none()).collect();
        (good && !open.is_empty()).then_some((last, open))
    }

    /// Repeats the errors of the last five holes or stitches until the row is complete.
    fn finish_row(&mut self, plan: &Plan) -> Result<Change, Refused> {
        const TOO_EARLY: &str = "Make five good holes or stitches in a row first.";
        if let Plan::Follow(paths) = plan
            && self.can_finish_lines(paths)
        {
            self.hand.lift();
            self.current_mut().paths = self.rest_of_lines(paths);
            return Ok(Change::Marked);
        }
        let (good, open) = self.row_to_finish(plan).ok_or(Refused::TooEarly(TOO_EARLY))?;
        let mut change = Change::None;
        for (n, source) in open.into_iter().zip(good.into_iter().cycle()) {
            let log = self.current();
            let gesture = match plan {
                Plan::Hit { hits, .. } => {
                    let from = &hits[log.target_of(source)];
                    let (hit, to) = (log.hits.0[source], &hits[n]);
                    // The error turns with the line.
                    let turn = to.angle_rad - from.angle_rad;
                    let (x, y) = (hit.at.x - from.at.x, hit.at.y - from.at.y);
                    let (sin, cos) = turn.sin_cos();
                    let at =
                        Point { x: to.at.x + x * cos - y * sin, y: to.at.y + x * sin + y * cos };
                    Gesture::Hit { at, angle_rad: hit.angle_rad + turn, force: hit.force }
                }
                _ => Gesture::Pull { tension: log.pulls[source] },
            };
            self.hand.chosen = Some(n);
            change = self.apply(gesture)?;
        }
        Ok(change)
    }

    /// The scores of all complete steps. The score of a step is the mean of its parts.
    fn scores(&self) -> Vec<(&'static Step, u8)> {
        self.scores_of(|_| true)
    }

    fn scores_of(&self, wanted: impl Fn(&Step) -> bool) -> Vec<(&'static Step, u8)> {
        let job = self.job();
        let mut scores: Vec<(&'static Step, Vec<f32>)> = Vec::new();
        for ((step, part), log) in units(&job).zip(&self.log) {
            if log.state != State::Done || !wanted(step) || self.is_prepared(&step.id) {
                continue;
            }
            // The choice of a design has no score.
            if parts(step)[part].work == Work::Design {
                continue;
            }
            let score = f32::from(step_score(&job, self.hide(), &self.plan_of(step, part), log));
            match scores.last_mut().filter(|(last, _)| last.id == step.id) {
                Some((_, parts)) => parts.push(score),
                None => scores.push((step, vec![score])),
            }
        }
        let complete = scores.into_iter().filter(|(step, _)| self.is_complete(&step.id));
        let mean_of = |done: Vec<f32>| mean(done.into_iter()).unwrap_or(0.0).round() as u8;
        complete.map(|(step, done)| (step, mean_of(done))).collect()
    }

    /// True after the player completed all parts of the step. A skipped step is not complete.
    pub fn is_complete(&self, step_id: &str) -> bool {
        let units = units(&self.job()).zip(&self.log).filter(|((step, _), _)| step.id == step_id);
        let mut done = 0;
        for ((step, _), log) in units {
            // The first part tells if the player does this step.
            let left_out = log.part > 0 && log.state == State::NotNeeded;
            done += usize::from(log.state == State::Done || left_out);
            if done == parts(step).len() {
                return true;
            }
        }
        false
    }

    /// `None` until the step is complete, and when the player skipped it.
    pub fn step_score(&self, step_id: &str) -> Option<u8> {
        self.scores_of(|step| step.id == step_id).first().map(|(_, score)| *score)
    }

    /// The id and the score of each complete step, in order. A skipped step is not in it.
    pub fn step_scores(&self) -> Vec<(&'static str, u8)> {
        self.scores().into_iter().map(|(step, score)| (step.id.as_str(), score)).collect()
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

    /// An old save has no `decorate` step. The player did not do it, so it is a skipped step.
    fn add_new_steps(&mut self) {
        let job = self.job();
        let is_decorate = |step: &Step| step.action.kind() == StepKind::Decorate;
        let units: Vec<_> = units(&job).collect();
        if !units.iter().any(|(step, _)| is_decorate(step)) {
            return;
        }
        // An old dog collar has one hit of a pattern in a step that is now `decorate`.
        const OLD_ID: &str = "stamp";
        let has_old_id = units.iter().any(|(step, _)| step.id == OLD_ID);
        let mut old = std::mem::take(&mut self.log).into_iter().peekable();
        for (step, part) in units {
            let Some(next) = old.peek() else { break };
            let mut state = if part == 0 { State::Skipped } else { State::NotNeeded };
            if !is_decorate(step) || next.id == step.id {
                self.log.extend(old.next());
                continue;
            }
            if part == 0 && next.id == OLD_ID && !has_old_id {
                if next.state == State::Open {
                    state = State::Open;
                }
                old.next();
            }
            self.log.push(StepLog { id: step.id.clone(), part, state, ..Default::default() });
        }
        self.log.extend(old);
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
        let mut work: Self = serde_json::from_str(text).map_err(|e| damaged(&e))?;
        Self::start(&work.item, &work.leather, &work.initials)?;
        work.add_new_steps();
        work.check().map_err(|e| damaged(&e))?;
        if !work.steady {
            work.smooth_old_lines();
            work.steady = true;
        }
        Ok(work)
    }
}

impl ItemWork {
    /// See `smooth_old`.
    fn smooth_old_lines(&mut self) {
        let units: Vec<_> = units(&self.job()).collect();
        for (i, (step, part)) in units.into_iter().enumerate().take(self.log.len()) {
            if self.log[i].paths.is_empty() {
                continue;
            }
            if let Plan::Follow(paths) = &*self.plan_of(step, part) {
                smooth_old(&mut self.log[i].paths, paths);
            }
        }
    }
}

/// Each step with each of its parts, in the order of the work.
/// The data never changes, so each item is calculated only one time.
pub(crate) fn units(job: &Job<'static>) -> impl Iterator<Item = (&'static Step, usize)> + use<> {
    type Units = HashMap<*const Suits, Rc<Vec<(&'static Step, usize)>>>;
    thread_local! {
        static UNITS: RefCell<Units> = RefCell::default();
    }
    let new = || {
        let parts = |step| (0..parts(step).len()).map(move |part| (step, part));
        Rc::new(job.steps().flat_map(parts).collect())
    };
    let units = UNITS.with_borrow_mut(|units| {
        units.entry(std::ptr::from_ref(job.suits)).or_insert_with(new).clone()
    });
    (0..units.len()).map(move |i| units[i])
}

/// Work that nobody can undo: glue, a wet shape that is dry, and an item that is turned.
fn is_final(action: &Action, part: usize) -> bool {
    use StepKind::*;
    let kinds = [Glue, AddLining, SetZip, JoinPanel, WetForm, TurnOut, LastShape];
    // Damp leather that nobody pressed becomes flat again.
    let kind = action.kind();
    kinds.contains(&kind) && !(kind == WetForm && part == 0)
}
