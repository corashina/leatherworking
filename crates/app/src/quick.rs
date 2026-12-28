//! Less waiting in the work, only with `Stages::quick`:
//! - A complete step goes to the next one by itself.
//! - Patterns that the player knows go to their places by themselves, and known lines draw
//!   themselves.
//! - After the first coat, the other coats of the piece come by themselves.
//! - The key F does the rest of a step that the player knows, at the player's own quality.
//!
//! The rules are in `ItemWork::can_finish`. The skill of the player is in `levels::Progress`.

use std::collections::VecDeque;

use bevy::prelude::*;
use craft::ecs::{Bench, CraftInput, LiveScore, QuickFinish};
use craft::robot::{self, Player};
use craft::{Gesture, ItemWork, MULTIPLIERS, Target};
use game_ui::view::Stages;
use game_ui::{Screens, Settings, UiAction};
use leather_core::Point;
use leather_core::ecs::BenchSet;
use leather_data::StepKind;

use crate::exercises::is_exercise;
use crate::flow::FlowSet;
use crate::levels::Progress;
use crate::rush::Rush;

/// The player sees the complete work for this time.
const DONE_S: f32 = 0.5;
/// The game did this work, so the player saw all of it.
const DONE_BY_GAME_S: f32 = 0.15;
/// The player can still move a pattern.
const PATTERNS_S: f32 = 0.6;
/// The step is good enough, but the player can still make it better.
const ENOUGH_S: f32 = 1.5;
/// With a lower score, a pattern on a flaw waits for the player.
const GOOD_LAYOUT: u8 = 90;
/// The time for all work on one piece. A large item has many pieces, so each one is faster.
const PASS_S: f32 = 0.45;
const SHORT_PASS_S: f32 = 0.12;
/// A line that draws itself, and a coat that comes by itself. The player sees and hears it.
const SHOW_S: f32 = 0.6;
/// A line that draws itself makes the combo at most about this long. The rest is for the player.
const HEAD_START: u32 = MULTIPLIERS[2].0;
/// A step that needs more passes than this has an error.
const MOST_PASSES: usize = 200;

pub struct QuickPlugin;

impl Plugin for QuickPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Rest>()
            .init_resource::<Scar>()
            .init_resource::<ByGame>()
            .add_systems(
                Update,
                (start, start_known_step, start_next_coat, do_rest, go_on)
                    .chain()
                    .after(FlowSet::Act)
                    .before(BenchSet::Input)
                    .run_if(is_on),
            )
            .add_systems(Update, stop.before(BenchSet::Input).run_if(not(is_on)));
    }
}

/// Rush mode has its own pieces, and the player does all of the work.
pub fn is_on(stages: Res<Stages>, rush: Res<Rush>) -> bool {
    stages.quick && !rush.is_on()
}

fn stop(mut rest: ResMut<Rest>, mut scar: ResMut<Scar>, mut quick: ResMut<QuickFinish>) {
    if rest.0.is_some() {
        rest.0 = None;
    }
    scar.set_if_neq(Scar(None));
    quick.set_if_neq(QuickFinish::default());
}

/// The step that the game finishes now.
#[derive(Resource, Default)]
pub struct Rest(Option<Running>);

/// The flaw that stops a complete layout, because a better place is near. The player can move the
/// pattern, or go on.
#[derive(Resource, Default, PartialEq)]
pub struct Scar(pub Option<Point>);

/// The id of the open step, when the game does all of it. Its score is not a reward for the player.
#[derive(Resource, Default, PartialEq)]
pub struct ByGame(pub Option<String>);

struct Running {
    player: Player,
    /// The step and its part. The game stops when they change.
    at: PartOfStep,
    /// The game started it, not the key F. Then the player loses no combo.
    by_itself: bool,
    /// Only the other coats of this piece.
    piece: Option<String>,
    gestures: VecDeque<Gesture>,
    passes: usize,
    /// The time that this pass still has.
    left_s: f32,
    /// The tool and its place, for the picture.
    tool: Option<String>,
    place: Option<Point>,
}

type PartOfStep = (String, usize);

fn part_of_step(work: &ItemWork) -> Option<PartOfStep> {
    Some((work.step()?.id.clone(), work.part()?.index))
}

impl Rest {
    /// The tool that works now, and its place.
    pub fn tool(&self) -> Option<(Option<String>, Point)> {
        let running = self.0.as_ref()?;
        Some((running.tool.clone(), running.place?))
    }

    /// The player pressed the key F.
    fn start(&mut self, work: &ItemWork, player: Player) {
        self.run(work, player, false, None);
    }

    fn start_by_itself(&mut self, work: &ItemWork, player: Player, piece: Option<String>) {
        self.run(work, player, true, piece);
    }

    fn run(&mut self, work: &ItemWork, player: Player, by_itself: bool, piece: Option<String>) {
        let Some(at) = part_of_step(work) else { return };
        self.0 = Some(Running {
            player,
            at,
            by_itself,
            piece,
            gestures: VecDeque::new(),
            passes: 0,
            left_s: 0.0,
            tool: work.tool().map(Into::into),
            place: None,
        });
    }
}

/// The key F works now. An exercise trains the hand, so the player does all of it.
pub fn is_allowed(stages: &Stages, progress: &Progress, work: &ItemWork) -> bool {
    let Some(step) = work.step().filter(|_| stages.quick && !is_exercise(work)) else {
        return false;
    };
    work.can_finish(progress.skill_to_finish(step.action.kind()))
}

fn start(
    mut actions: MessageReader<UiAction>,
    keys: Res<ButtonInput<KeyCode>>,
    screens: Res<Screens>,
    stages: Res<Stages>,
    progress: Res<Progress>,
    bench: Option<Res<Bench>>,
    mut rest: ResMut<Rest>,
) {
    let button = actions.read().filter(|action| **action == UiAction::QuickFinish).count() > 0;
    let key = screens.bench_is_active() && keys.just_pressed(KeyCode::KeyF);
    if !(button || key) || rest.0.is_some() {
        return;
    }
    if let Some(work) = bench.map(|bench| bench.0.clone())
        && is_allowed(&stages, &progress, &work)
    {
        rest.start(&work, work.same_hand());
    }
}

/// After the first time, the patterns go to their good places one after the other, and the lines
/// for the next tool draw themselves. The player can go back and do it by hand.
#[expect(
    clippy::too_many_arguments,
    reason = "the start needs the step, the skill and the buttons"
)]
fn start_known_step(
    mut actions: MessageReader<UiAction>,
    screens: Res<Screens>,
    settings: Res<Settings>,
    progress: Res<Progress>,
    bench: Option<Res<Bench>>,
    mut rest: ResMut<Rest>,
    mut by_game: ResMut<ByGame>,
    // The step that already had its start.
    mut last: Local<Option<PartOfStep>>,
    mut went_back: Local<bool>,
) {
    let goes_back = actions.read().filter(|action| **action == UiAction::StepBack).count() > 0;
    let Some(work) = bench.as_ref().map(|bench| &bench.0) else {
        (*last, *went_back) = (None, false);
        return;
    };
    // The loading screen can still hide the bench.
    if !screens.bench_is_active() {
        return;
    }
    let at = part_of_step(work);
    // The step before opens one frame after the button.
    let by_hand = goes_back || *went_back;
    *went_back = goes_back;
    if *last == at {
        return;
    }
    *last = at;
    let Some(kind) = work.step().map(|step| step.action.kind()) else { return };
    let guides =
        matches!(kind, StepKind::ChooseLeather | StepKind::Mark | StepKind::MarkStitchLine);
    let knows = progress.skill(kind) > 0 && settings.quick_steps;
    let starts = guides && knows && !by_hand && work.progress() == 0.0 && !is_exercise(work);
    if starts {
        rest.start_by_itself(work, Player::PERFECT, None);
    }
    let step = work.step().filter(|_| starts);
    by_game.set_if_neq(ByGame(step.map(|step| step.id.clone())));
}

/// The player does the first coat. The other coats of this piece are the same work again, so the
/// game does them with the player's own error.
fn start_next_coat(
    settings: Res<Settings>,
    screens: Res<Screens>,
    bench: Option<Res<Bench>>,
    mut rest: ResMut<Rest>,
) {
    let Some(bench) = bench.filter(|bench| bench.is_changed()) else { return };
    let work = &bench.0;
    if rest.0.is_some() || !settings.quick_steps || !screens.bench_is_active() || is_exercise(work)
    {
        return;
    }
    if let Some(piece) = work.piece_for_next_coat() {
        rest.start_by_itself(work, work.same_hand(), Some(piece));
    }
}

/// Sends a part of the gestures in each frame.
fn do_rest(
    time: Res<Time>,
    screens: Res<Screens>,
    bench: Option<Res<Bench>>,
    mut rest: ResMut<Rest>,
    live: Res<LiveScore>,
    mut quick: ResMut<QuickFinish>,
    mut inputs: MessageWriter<CraftInput>,
) {
    let work = bench.as_ref().map(|bench| &bench.0).filter(|_| screens.bench_is_active());
    let goes_on = |running: &Running| {
        let work = work.filter(|work| part_of_step(work).as_ref() == Some(&running.at));
        let is_done = |work: &ItemWork| {
            let is_other =
                running.piece.is_some() && work.active_piece() != running.piece.as_deref();
            running.gestures.is_empty() && (work.progress() >= 1.0 || is_other)
        };
        work.is_some_and(|work| !is_done(work)) && running.passes < MOST_PASSES
    };
    let was_on = QuickFinish {
        on: rest.0.is_some(),
        keeps_combo: rest.0.as_ref().is_some_and(|running| {
            running.by_itself && (running.piece.is_some() || live.run.combo < HEAD_START)
        }),
    };
    if rest.0.as_ref().is_some_and(|running| !goes_on(running)) {
        rest.0 = None;
        inputs.write(CraftInput(Gesture::Lift));
    }
    // The last gesture is also not the work of the player.
    quick.set_if_neq(was_on);
    let (Some(running), Some(work)) = (&mut rest.0, work) else { return };
    if running.gestures.is_empty() {
        running.gestures = robot::gestures(work, &running.player).into();
        let first_s = if running.by_itself { SHOW_S } else { PASS_S };
        running.left_s = (first_s / (1.0 + running.passes as f32 * 0.5)).max(SHORT_PASS_S);
        running.passes += 1;
    }
    // A long frame does not do all of the work at once.
    let seconds = time.delta_secs().min(0.1);
    let part = (seconds / running.left_s.max(1e-3)).min(1.0);
    running.left_s -= seconds;
    let count = (running.gestures.len() as f32 * part).ceil() as usize;
    for gesture in running.gestures.drain(..count.min(running.gestures.len())) {
        running.place = match gesture {
            Gesture::Follow { at }
            | Gesture::Hit { at, .. }
            | Gesture::Cover { at, .. }
            | Gesture::Press { at, .. } => Some(at),
            Gesture::Pull { .. } => work.next_place().map(|next| next.at),
            _ => running.place,
        };
        inputs.write(CraftInput(gesture));
    }
}

/// How long the complete work waits. `by_game`: the game did the last part. `None`: the player
/// decides when it is ready.
fn wait_s(work: &ItemWork, by_game: bool) -> Option<f32> {
    if !work.can_go_next() {
        return None;
    }
    match work.target() {
        // The player can still select a different design.
        Target::Design { .. } => None,
        Target::Layout { .. } => Some(PATTERNS_S),
        _ if by_game => Some(DONE_BY_GAME_S),
        _ if work.progress() >= 1.0 => Some(DONE_S),
        _ => Some(ENOUGH_S),
    }
}

/// Goes to the next step when the player does nothing for a short time.
#[expect(clippy::too_many_arguments, reason = "many things stop the step from going on")]
fn go_on(
    time: Res<Time>,
    settings: Res<Settings>,
    screens: Res<Screens>,
    rest: Res<Rest>,
    bench: Option<Res<Bench>>,
    mouse: Option<Res<ButtonInput<MouseButton>>>,
    mut scar: ResMut<Scar>,
    mut inputs: MessageWriter<CraftInput>,
    // The seconds without work. `None`: this step already had its try.
    mut quiet_s: Local<Option<f32>>,
    mut by_game: Local<bool>,
) {
    let works = mouse.is_some_and(|mouse| mouse.get_pressed().len() > 0);
    let Some(bench) = bench.filter(|_| screens.bench_is_active()) else {
        *quiet_s = Some(0.0);
        return;
    };
    if works || bench.is_changed() || rest.0.is_some() {
        *by_game = rest.0.is_some() || *by_game && !works;
        *quiet_s = Some(0.0);
        scar.set_if_neq(Scar(None));
        return;
    }
    let Some(quiet) = quiet_s.as_mut().filter(|_| settings.quick_steps) else { return };
    *quiet += time.delta_secs().min(0.1);
    if wait_s(&bench.0, *by_game).is_some_and(|wait| *quiet >= wait) {
        *quiet_s = None;
        let is_layout = matches!(bench.0.target(), Target::Layout { .. });
        let is_good = !is_layout || bench.0.score_now().is_some_and(|score| score >= GOOD_LAYOUT);
        if !is_good {
            scar.set_if_neq(Scar(bench.0.flaw_to_avoid()));
        }
        // Without a flaw, the patterns are on each other, and only the player can correct that.
        if is_good || (scar.0.is_none() && bench.0.has_flaw_under_pattern()) {
            inputs.write(CraftInput(Gesture::NextStep));
        }
    }
}
