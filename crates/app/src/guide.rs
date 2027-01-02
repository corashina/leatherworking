//! Guides the player on the bench: the tools to choose from, the job, the amount and the scores.
//!
//! The rules are in `craft::guide`. The screens show `game_ui::guide`.

use bevy::prelude::*;
use craft::ecs::{Bench, CraftOutput, Gained, Picked, WrongTool};
use craft::{Amount, Change, Fit, Gain, Gesture, ItemWork, Target, Unit};
use game_ui::guide::{
    Bubble, GuideView, NextPlace, ScreenPlace, Sign, StepLine, StepResult, StepState, ToolSlot,
    ToolState,
};
use game_ui::view::Stages;
use game_ui::{Screens, Settings, UiAction, Units};
use leather_core::Point;
use leather_core::ecs::{BenchCamera, BenchSet, Ruler, to_world};
use leather_data::{StepKind, catalog};
use shop::ecs::Save;

use crate::exercises::is_exercise;
use crate::flow::FlowSet;
use crate::levels::{Progress, Special, is_level, special, tier};
use crate::quick;
use crate::rush::Rush;
use crate::show_me::ShowMe;
use crate::trade::OnBench;
use crate::views::task;

const KEYS: [KeyCode; craft::TRAY] = [
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
];
/// The ruler is not in the hand. It lies beside the tool, so each step with a straight line has it.
const RULER: &str = "steel_ruler";
/// A smaller move of the next place is not visible, so the screen does not change.
const STILL_PX: f32 = 0.5;
/// With `Stages::quick`, a step with a lower score gets a line of advice.
const NEEDS_ADVICE: u8 = 60;
/// After this many wrong tools in one part of a step, the game points at the correct one.
const WRONG_TOOLS: usize = 2;
/// The sign stays until the player did this part of the step.
const SIGN_PART: f32 = 0.12;

pub struct GuidePlugin;

impl Plugin for GuidePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Tries>().add_systems(
            Update,
            (
                switch.before(FlowSet::Act),
                take_tool.after(FlowSet::Act).before(BenchSet::Input).run_if(is_on),
                (say_wrong, show_score, show_guide)
                    .chain()
                    .after(BenchSet::Record)
                    .before(FlowSet::Leave)
                    .run_if(is_on),
                show_next_place.in_set(BenchSet::Draw).run_if(has_ring),
            ),
        );
    }
}

/// Rush mode gives the tools by itself and has its own texts.
pub fn is_on(stages: Res<Stages>, rush: Res<Rush>) -> bool {
    stages.levels && !rush.is_on()
}

fn has_ring(stages: Res<Stages>, rush: Res<Rush>) -> bool {
    stages.levels || rush.is_on()
}

/// With `Settings::auto_tools`, the game gives the tools and the ruler. Else the player takes them.
fn switch(
    stages: Res<Stages>,
    rush: Res<Rush>,
    settings: Res<Settings>,
    bench: Option<Res<Bench>>,
    mut picked: ResMut<Picked>,
    mut ruler: ResMut<Ruler>,
    mut was_auto: Local<bool>,
) {
    if rush.is_on() {
        // A round is the same for all players.
        if ruler.on {
            ruler.on = false;
        }
        return;
    }
    let auto = stages.levels && settings.auto_tools;
    let work = bench.as_ref().map(|bench| &bench.0);
    if *was_auto != auto {
        *was_auto = auto;
        ruler.on = auto && work.is_none_or(|work| !is_exercise(work));
        // The player keeps the tool that the game gave.
        if !auto {
            picked.tool = work.and_then(|work| work.tool()).map(Into::into);
        }
    }
    let by_hand = stages.levels && !auto;
    if picked.on != by_hand {
        picked.on = by_hand;
    }
}

/// The work, the id of its step, and the part of the step.
type PlaceInWork = (String, String, usize);

/// The wrong tools in the current part of a step.
#[derive(Resource, Default)]
struct Tries {
    at: Option<PlaceInWork>,
    wrong: Vec<String>,
    line: Option<String>,
    /// The first wrong tool of this work was in this step.
    lost_star: bool,
}

fn place_in(work: &ItemWork) -> Option<PlaceInWork> {
    let item = format!("{} {}", work.item(), work.leather());
    Some((item, work.step()?.id.clone(), work.part()?.index))
}

#[expect(clippy::too_many_arguments, reason = "the tool changes the work, the stars and the save")]
fn take_tool(
    mut actions: MessageReader<UiAction>,
    keys: Res<ButtonInput<KeyCode>>,
    screens: Res<Screens>,
    bench: Option<Res<Bench>>,
    (stages, on_bench, settings): (Res<Stages>, Res<OnBench>, Res<Settings>),
    mut picked: ResMut<Picked>,
    mut tries: ResMut<Tries>,
    mut progress: ResMut<Progress>,
    mut save: ResMut<Save>,
    mut ruler: ResMut<Ruler>,
) {
    let mut wanted = None;
    let mut use_ruler = screens.bench_is_active() && keys.just_pressed(KeyCode::KeyL);
    for action in actions.read() {
        match action {
            UiAction::TakeTool(id) => wanted = Some(id.clone()),
            UiAction::UseRuler => use_ruler = true,
            _ => {}
        }
    }
    let Some(work) = bench.as_ref().map(|bench| &bench.0) else {
        if tries.at.is_some() {
            *tries = Tries::default();
            picked.tool = None;
        }
        return;
    };
    let at = place_in(work);
    if tries.at != at {
        let is_new_work =
            tries.at.as_ref().map(|at| &at.0) != at.as_ref().map(|at| &at.0) && at.is_some();
        if is_new_work {
            picked.tool = None;
            if settings.auto_tools {
                // An exercise trains the hand.
                ruler.on = !is_exercise(work);
            }
            let steps = work.own_steps();
            let is_first = steps.first().map(|s| &s.id) == work.step().map(|s| &s.id);
            if is_first && work.progress() == 0.0 && is_level(work, &stages, &on_bench) {
                progress.bypass_change_detection().start(work);
            }
        }
        let lost_star = tries.lost_star && same_step(tries.at.as_ref(), at.as_ref());
        *tries = Tries { at, lost_star, ..default() };
    }
    if screens.bench_is_active()
        && let Some(key) = KEYS.iter().position(|key| keys.just_pressed(*key))
        && let Some(tool) = work.tray().get(key)
    {
        wanted = Some((*tool).into());
    }
    if use_ruler || wanted.as_ref().is_some_and(|tool| is_guide(tool, work)) {
        if work.has_straights() {
            ruler.on = !ruler.on;
        }
        return;
    }
    let Some(tool) = wanted.filter(|_| !settings.auto_tools) else { return };
    let fit = work.fit(&tool);
    // With the fingers, the player needs no tool, so nothing is wrong.
    let line = work.tool().and_then(|_| line_for(&tool, fit));
    if line.is_some() && fit == Fit::Wrong {
        if !tries.wrong.contains(&tool) {
            tries.wrong.push(tool.clone());
        }
        if let Some(step) = work.step().filter(|_| is_level(work, &stages, &on_bench)) {
            tries.lost_star |= progress.bypass_change_detection().add_wrong_tool(work, &step.id);
            progress.store(&mut save.0);
        }
    }
    tries.line = line;
    picked.set_if_neq(Picked { on: true, tool: Some(tool) });
}

/// True when this tool guides the tool in the hand. A zip can need the ruler itself.
fn is_guide(tool: &str, work: &ItemWork) -> bool {
    tool == RULER && work.fit(tool) != Fit::Correct && work.has_straights()
}

fn same_step(a: Option<&PlaceInWork>, b: Option<&PlaceInWork>) -> bool {
    matches!((a, b), (Some(a), Some(b)) if (&a.0, &a.1) == (&b.0, &b.1))
}

/// Why this tool does not work now. `None` for the correct tool.
fn line_for(tool: &str, fit: Fit) -> Option<String> {
    let tool = catalog().tool(tool)?;
    match fit {
        Fit::Correct => None,
        Fit::Helper => Some(format!("{} helps in this step. Take the main tool.", tool.name)),
        Fit::Wrong => {
            let purpose = &tool.purpose;
            Some(format!("{}: not for this job. {purpose}", tool.name))
        }
    }
}

/// The player pressed on the leather without the correct tool.
fn say_wrong(
    mut presses: MessageReader<WrongTool>,
    bench: Option<Res<Bench>>,
    picked: Res<Picked>,
    mut tries: ResMut<Tries>,
) {
    if presses.read().last().is_none() {
        return;
    }
    let Some(work) = bench.as_ref().map(|bench| &bench.0) else { return };
    tries.line = match &picked.tool {
        None => Some("Take a tool first. The button Show me helps you.".into()),
        Some(tool) => line_for(tool, work.fit(tool)),
    };
}

/// The score of a step, immediately after the step.
fn show_score(
    mut outputs: MessageReader<CraftOutput>,
    mut gained: MessageReader<Gained>,
    bench: Option<Res<Bench>>,
    (tries, stages, by_game): (Res<Tries>, Res<Stages>, Res<quick::ByGame>),
    mut result: ResMut<StepResult>,
    mut progress: ResMut<Progress>,
    mut save: ResMut<Save>,
) {
    let Some(bench) = bench else {
        outputs.clear();
        gained.clear();
        result.set_if_neq(StepResult::default());
        return;
    };
    let clear = |gain: &Gained| if let Gain::Clear(clear) = gain.0 { Some(clear) } else { None };
    let clear = gained.read().filter_map(clear).last();
    let is_done = |o: &CraftOutput| matches!(o.0, Ok(Change::StepDone(_) | Change::ItemDone));
    if !outputs.read().any(is_done) {
        return;
    }
    let work = &bench.0;
    let Some((id, score)) = work.step_scores().pop() else { return };
    let Some(kind) = work.job().steps().find(|s| s.id == id).map(|s| s.action.kind()) else {
        return;
    };
    let learner = progress.bypass_change_detection();
    learner.learn(kind);
    learner.train(kind, score);
    progress.store(&mut save.0);
    if by_game.0.as_deref() == Some(id) {
        return;
    }
    let feedback = work.feedback();
    let change = feedback.change.iter().find(|f| f.step_id == id);
    let good = feedback.good.iter().find(|f| f.step_id == id);
    let line = change.map(|f| format!("{} {}", f.text, f.change));
    // The number is sufficient, and only bad work gets one short piece of advice.
    let quick_line = || change.filter(|_| score < NEEDS_ADVICE).map(|f| f.change.to_string());
    // In the first item, the player still learns the tools. The result tells it.
    let tells = tries.lost_star && !progress.is_first_item();
    let lost = tells && matches!(special(work.item()), Special::Tools);
    *result = StepResult {
        count: result.count + 1,
        name: name_of(kind),
        score,
        line: if stages.quick {
            quick_line().unwrap_or_default()
        } else {
            line.or_else(|| good.map(|f| f.text.clone())).unwrap_or_default()
        },
        lost_star: lost.then(|| Special::Tools.text()),
        points: clear.map_or(0, |clear| clear.points),
        clean: clear.is_some_and(|clear| clear.clean),
    };
}

fn name_of(kind: StepKind) -> String {
    catalog().help.get(&kind).map_or_else(String::new, |help| help.name.clone())
}

#[expect(clippy::too_many_arguments, reason = "the view joins all that the player must know")]
fn show_guide(
    bench: Option<Res<Bench>>,
    picked: Res<Picked>,
    tries: Res<Tries>,
    stages: Res<Stages>,
    show: Res<ShowMe>,
    progress: Res<Progress>,
    (settings, scar): (Res<Settings>, Res<quick::Scar>),
    ruler: Res<Ruler>,
    mut view: ResMut<GuideView>,
    mut lines: Local<(Option<PlaceInWork>, Vec<StepLine>)>,
) {
    let Some(bench) = bench else {
        view.set_if_neq(GuideView::default());
        return;
    };
    // The place of the ruler changes with the mouse, but the screen does not show it.
    let is_ruler_new = view.ruler.as_ref().is_some_and(|slot| slot.state != ruler_state(&ruler));
    let changed = bench.is_changed()
        || is_ruler_new
        || picked.is_changed()
        || tries.is_changed()
        || stages.is_changed()
        || scar.is_changed()
        || show.is_changed()
        || settings.is_changed();
    if !changed {
        return;
    }
    let work = &bench.0;
    let (Some(step), Some(amount)) = (work.step(), work.amount()) else {
        view.set_if_neq(GuideView::default());
        return;
    };
    // All scores of a wallet take 10 ms, and they change only with the step.
    let at = place_in(work);
    if lines.0 != at {
        *lines = (at, step_lines(work));
    }
    let hand = picked.in_hand(work.tool());
    let learns = settings.first_help && progress.is_learning(step.action.kind());
    let own_text = work.part().and_then(|part| part.text());
    let can_finish = quick::is_allowed(&stages, &progress, work);
    let is_ready = tool_to_take(work, hand).is_none() && work.progress() < SIGN_PART;
    let sign = || (learns && is_ready).then(|| sign_of(&work.target()))?;
    let (done, all, unit) = in_units(amount, settings.units);
    // The player does not have to try all tools.
    let points = show.is_on() || tries.wrong.len() >= WRONG_TOOLS;
    let auto = settings.auto_tools;
    // The game already gave the tool, so there is no choice to show.
    let tray = || work.tray().into_iter().enumerate();
    let slot = |(i, id): (usize, &'static str)| ToolSlot {
        id: id.into(),
        name: catalog().tool(id).map_or_else(String::new, |tool| tool.name.clone()),
        key: i as u8 + 1,
        state: match () {
            () if is_guide(id, work) => ruler_state(&ruler),
            () if hand == Some(id) => ToolState::InHand,
            () if points && work.tool() == Some(id) => ToolState::Shown,
            () if tries.wrong.iter().any(|wrong| wrong == id) => ToolState::Wrong,
            () => ToolState::Free,
        },
    };
    view.set_if_neq(GuideView {
        // The name of the step says the same in one word. A part of a step needs its own text.
        job: match own_text {
            Some(text) => text.into(),
            None if stages.quick => String::new(),
            None => job_of(step.action.kind()).into(),
        },
        steps: lines.1.clone(),
        done,
        all,
        unit: unit.into(),
        ruler: (!auto && work.has_straights() && !work.tray().contains(&RULER)).then(|| ToolSlot {
            id: RULER.into(),
            name: catalog().tool(RULER).map_or_else(String::new, |tool| tool.name.clone()),
            key: 0,
            state: ruler_state(&ruler),
        }),
        tools: tray().filter(|(_, id)| !auto || hand == Some(*id)).map(slot).collect(),
        auto_tools: auto,
        // The player knows the tools after the first group.
        names_on_mouse: tier(work.item()) > 1,
        fingers: work.tool().is_none(),
        wrong: tries.line.clone().filter(|_| !auto),
        bubble: if stages.quick {
            learns.then(|| tool_to_take(work, hand)).flatten()
        } else {
            learns.then(|| bubble(work, hand, ruler.on))
        },
        example: show.is_on(),
        sign: match stages.quick {
            false => None,
            true if can_finish => Some(Sign::Finish),
            true if scar.0.is_some() => Some(Sign::Scar),
            true => sign(),
        },
        can_finish,
    });
}

/// The amount in the units of the player. Only a complete step shows the full amount.
fn in_units(amount: Amount, units: Units) -> (usize, usize, &'static str) {
    let Amount { done, all, unit } = amount;
    if (unit, units) != (Unit::Centimetres, Units::Inches) {
        return (done, all, unit.word());
    }
    let inches = |cm: usize| cm as f32 / 2.54;
    let full = (inches(all).round() as usize).max(1);
    let part = if done >= all { full } else { (inches(done) as usize).min(full - 1) };
    (part, full, "in")
}

fn ruler_state(ruler: &Ruler) -> ToolState {
    if ruler.on { ToolState::InHand } else { ToolState::Free }
}

/// Only the name of the tool, with an arrow.
fn tool_to_take(work: &ItemWork, hand: Option<&str>) -> Option<Bubble> {
    let tool = work.tool().filter(|tool| hand != Some(*tool) && !work.can_go_next())?;
    let title = catalog().tool(tool)?.name.clone();
    Some(Bubble { title, text: String::new(), tool: Some(tool.into()) })
}

fn sign_of(target: &Target) -> Option<Sign> {
    Some(match target {
        Target::Layout { .. } => Sign::Click,
        Target::Paths(_) => Sign::Trace,
        Target::Hits(_) => Sign::Hit,
        Target::Stitches { .. } | Target::Pulls { .. } => Sign::Pull,
        Target::Edge(_) | Target::Area { .. } | Target::Ground { .. } => Sign::Rub,
        Target::Press { .. } | Target::PressArea { .. } => Sign::Press,
        // Its own text tells what to do.
        Target::Design { .. } => return None,
    })
}

/// Help that opens by itself: first the tool, then the work, then the next step.
fn bubble(work: &ItemWork, hand: Option<&str>, has_ruler: bool) -> Bubble {
    let tool = work.tool().filter(|tool| hand != Some(*tool) && !work.can_go_next());
    match tool.and_then(|id| catalog().tool(id)) {
        Some(tool) => Bubble {
            title: format!("Take the {}", tool.name.to_lowercase()),
            text: tool.purpose.clone(),
            tool: Some(tool.id.clone()),
        },
        None if !has_ruler && work.has_straights() && !work.can_go_next() => {
            let text = format!("{} For a straight line, take the ruler with L.", task(work));
            Bubble { text, ..default() }
        }
        None => Bubble { text: task(work).into(), ..default() },
    }
}

fn step_lines(work: &ItemWork) -> Vec<StepLine> {
    let scores = work.step_scores();
    let score = |id: &str| scores.iter().find(|(step, _)| *step == id).map(|(_, score)| *score);
    let steps = work.own_steps();
    let now = work.step().and_then(|now| steps.iter().position(|s| s.id == now.id));
    let now = now.unwrap_or(steps.len());
    let line = |(i, step): (usize, &&'static leather_data::Step)| {
        let score = score(&step.id).filter(|_| i < now);
        let state = match i.cmp(&now) {
            std::cmp::Ordering::Equal => StepState::Now,
            std::cmp::Ordering::Greater => StepState::Open,
            std::cmp::Ordering::Less if score.is_some() => StepState::Done,
            std::cmp::Ordering::Less => StepState::Skipped,
        };
        StepLine { name: name_of(step.action.kind()), state, score }
    };
    steps.iter().enumerate().map(line).collect()
}

/// What to do, without the name of the tool. The player finds the tool.
fn job_of(kind: StepKind) -> &'static str {
    match kind {
        StepKind::ChooseLeather => "Put the patterns on the leather.",
        StepKind::Mark => "Draw the outline of each piece on the leather.",
        StepKind::Cut => "Cut out each piece along its line.",
        StepKind::Skive => "Make the marked edges thin.",
        StepKind::Stamp => "Press the design into the damp leather.",
        StepKind::Dye => "Colour the surface in even strokes.",
        StepKind::Glue => "Put a thin layer of glue on the marked edges.",
        StepKind::AddLining => "Join the lining to the back.",
        StepKind::Fold => "Bend the leather on the line, and press the fold.",
        StepKind::MarkStitchLine => "Draw a line at the same distance from the edge.",
        StepKind::PunchSeam => "Make the row of holes for the stitches.",
        StepKind::PunchRound => "Make the round holes.",
        StepKind::Stitch => "Sew the pieces together through the holes.",
        StepKind::SecureThread => "Sew back, then cut the ends of the thread.",
        StepKind::Sand => "Make the layers of the edge level.",
        StepKind::Bevel => "Take off the sharp corner of the edge.",
        StepKind::FinishEdge => "Finish the edge, until it is clean and closed.",
        StepKind::SetHardware => "Put on the metal parts and close them.",
        StepKind::SetZip => "Join the zip to the edge.",
        StepKind::JoinPanel => "Join the side panel to the piece.",
        StepKind::WetForm => "Give the damp leather its shape.",
        StepKind::Braid => "Braid the strands with the same force.",
        StepKind::TurnOut => "Turn the item, and push out its corners.",
        StepKind::LastShape => "Give the leather the shape of the last.",
        StepKind::Decorate => "Select a design, and put it in the damp leather.",
    }
}

/// An edge or a surface has no fixed next place, but the player must see where to start.
fn first_place(work: &ItemWork) -> Option<(Point, Option<String>)> {
    if work.progress() > 0.0 {
        return None;
    }
    let Gesture::Cover { at, .. } = work.example().into_iter().next()? else { return None };
    Some((at, work.active_piece().map(String::from)))
}

/// Tells the screens where the work continues.
fn show_next_place(
    bench: Option<Res<Bench>>,
    scar: Res<quick::Scar>,
    camera: Single<(&Camera, &Transform), With<BenchCamera>>,
    mut shown: ResMut<NextPlace>,
    mut target: Local<Option<Vec3>>,
) {
    match &bench {
        None => *target = None,
        Some(bench) if bench.is_changed() || scar.is_changed() => {
            let (work, job) = (&bench.0, bench.0.job());
            let next = work.next_place().filter(|_| !work.can_go_next());
            let next = next.map(|next| (next.at, Some(next.piece)));
            let scar = scar.0.zip(work.patterns().next().map(|(piece, ..)| Some(piece.into())));
            *target = scar
                .or(next)
                .or_else(|| first_place(work))
                .or_else(|| {
                    let at = work.open_surface().or_else(|| work.open_pattern(&work.sheet()))?;
                    Some((at, work.active_piece().map(String::from)))
                })
                .and_then(|(at, piece)| Some(to_world(at, job.thickness_mm(job.piece(&piece?)?))));
        }
        Some(_) => {}
    }
    let (camera, transform) = *camera;
    let place = target.and_then(|target| {
        let size = camera.logical_viewport_size()?;
        let at = camera.world_to_viewport(&GlobalTransform::from(*transform), target).ok()?;
        let in_view = at.cmpge(Vec2::ZERO).all() && at.cmple(size).all();
        Some(ScreenPlace { at, in_view })
    });
    let is_still = match (place, shown.0) {
        (Some(a), Some(b)) => a.in_view == b.in_view && a.at.distance(b.at) < STILL_PX,
        (a, b) => a == b,
    };
    if !is_still {
        shown.0 = place;
    }
}
