//! Rush mode: short rounds against the clock. The rules are in `craft::rush`, the screens in
//! `game_ui::rush`.
//!
//! The pieces of a round are on the bench like an exercise, but the save never has them. The game
//! gives the correct tool and opens the next piece by itself. The save part `rush` has the best round.
//! The normal levels have no clock.

use bevy::prelude::*;
use craft::ecs::{Bench, Gained, LiveScore, Picked, Quick};
use craft::rush::{PIECES_IN_LEVEL, Piece, Round, STARS, par_s, stars, word};
use craft::{Gain, Gesture, ItemWork};
use game_audio::{PlaySound, Sound};
use game_ui::guide::{GuideView, NextPlace};
use game_ui::rush::{RushBest, RushClock, RushGain, RushResult, RushView};
use game_ui::{Cover, Place, Screens, UiAction};
use leather_core::ecs::{BenchSet, Burst, Impact, Tier};
use leather_data::{StepKind, catalog};
use serde::{Deserialize, Serialize};
use shop::ecs::Save;
use tool_models::ToolLibrary;

use crate::flow::FlowSet;
use crate::save;

const READY_S: f32 = 1.0;
/// The complete piece stays on the bench for this time. The clock stands still.
const LOOK_S: f32 = 0.3;
const TIME_UP_S: f32 = 1.1;
/// The game knocks in each of the last seconds.
const KNOCKS: f32 = 5.0;

pub struct RushPlugin;

impl Plugin for RushPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Rush>()
            .init_resource::<Best>()
            .init_resource::<LastResult>()
            .add_systems(Startup, |mut view: ResMut<RushView>| view.goals = STARS)
            .add_systems(
                Update,
                (
                    (start, stop, prepare_tools, run, give_tool)
                        .chain()
                        .after(FlowSet::Act)
                        .before(BenchSet::Input),
                    (count_beats, complete, show)
                        .chain()
                        .after(BenchSet::Record)
                        .before(FlowSet::Leave)
                        .before(BenchSet::Draw),
                ),
            );
    }
}

/// The best round of the player. The normal game and free mode share it.
#[derive(Resource, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Best {
    pub points: u32,
    pub pieces: u32,
    pub rounds: u32,
}

#[derive(Resource, Clone, Debug, Default)]
struct LastResult(Option<RushResult>);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum Phase {
    /// No round is open.
    #[default]
    Off,
    /// The player looks at the first piece.
    Ready(f32),
    Go,
    /// The piece is complete.
    Look(f32),
    TimeUp(f32),
}

/// The open round.
#[derive(Resource, Default)]
pub struct Rush {
    phase: Phase,
    round: Option<Round>,
    par_s: f32,
    verb: &'static str,
    hint: &'static str,
    word: (u32, String),
    gain: (u32, RushGain),
    /// In this many frames, the game asks for the models of all tools.
    tools_in: Option<u8>,
    is_loaded: bool,
}

impl Rush {
    pub fn is_on(&self) -> bool {
        self.phase != Phase::Off
    }

    fn say(&mut self, word: impl Into<String>) {
        self.word = (self.word.0 + 1, word.into());
    }

    /// Puts the next piece on the bench.
    fn next_piece(&mut self) -> Option<ItemWork> {
        let piece = self.round.as_mut()?.next_piece();
        let work = start_piece(&piece)?;
        self.par_s = par_s(&work);
        let step = work.step()?;
        self.verb = verb(step.action.kind());
        self.hint = &catalog().exercise(piece.item)?.goal;
        Some(work)
    }
}

fn start_piece(piece: &Piece) -> Option<ItemWork> {
    piece.start().inspect_err(|reason| error!("{}: {reason}", piece.item)).ok()
}

fn verb(kind: StepKind) -> &'static str {
    match kind {
        StepKind::Cut => "Cut!",
        StepKind::PunchSeam | StepKind::PunchRound => "Punch!",
        StepKind::Stitch => "Sew!",
        StepKind::Stamp => "Stamp!",
        StepKind::Dye => "Colour!",
        _ => "Go!",
    }
}

fn start(
    mut commands: Commands,
    mut actions: MessageReader<UiAction>,
    time: Res<Time<Real>>,
    mut rush: ResMut<Rush>,
    mut live: ResMut<LiveScore>,
    mut screens: ResMut<Screens>,
) {
    if !actions.read().any(|action| *action == UiAction::StartRush) {
        return;
    }
    let is_loaded = rush.is_loaded;
    // The time of the click is different in each round.
    let round = Round::new(time.elapsed().as_nanos() as u64);
    *rush = Rush {
        phase: Phase::Ready(READY_S),
        round: Some(round),
        // The bench asks for the tools of the first piece before this.
        tools_in: (!is_loaded).then_some(1),
        is_loaded,
        // A new number shows the word again.
        word: rush.word.clone(),
        gain: rush.gain.clone(),
        ..default()
    };
    rush.say("Ready?");
    match rush.next_piece() {
        Some(work) => {
            live.chain = true;
            live.reset();
            live.run.go_on(&work);
            commands.insert_resource(Bench(work));
            // This also closes the menu of the round before.
            screens.go(Place::Bench);
        }
        None => {
            rush.phase = Phase::Off;
            screens.go(Place::Rush);
        }
    }
}

/// The player left the round, or a save came. This round does not count.
fn stop(
    mut rush: ResMut<Rush>,
    screens: Res<Screens>,
    bench: Option<Res<Bench>>,
    mut view: ResMut<GuideView>,
    mut next: ResMut<NextPlace>,
    mut live: ResMut<LiveScore>,
    mut was_on: Local<bool>,
) {
    let item = bench.as_ref().map(|bench| bench.0.item());
    let is_piece = catalog().rush.iter().any(|rush| Some(&*rush.item.id) == item);
    if rush.is_on() && (screens.place() != Place::Bench || !is_piece) {
        rush.phase = Phase::Off;
    }
    if *was_on && !rush.is_on() {
        live.chain = false;
        live.reset();
        view.set_if_neq(GuideView::default());
        next.set_if_neq(NextPlace::default());
    }
    *was_on = rush.is_on();
}

/// The loading screen before the first round waits for all tools. A later round needs none.
fn prepare_tools(mut rush: ResMut<Rush>, mut library: ResMut<ToolLibrary>) {
    let Some(frames) = rush.tools_in.filter(|_| rush.is_on()) else { return };
    rush.bypass_change_detection().tools_in = frames.checked_sub(1);
    if frames > 0 {
        return;
    }
    let works = craft::rush::all_pieces().into_iter().filter_map(|piece| start_piece(&piece));
    library.prepare(works.flat_map(|work| leather_render::models_for(&work)));
}

/// Moves the clock. It stands still while a panel or the loading screen is open.
#[expect(clippy::too_many_arguments, reason = "the clock ends the round")]
fn run(
    time: Res<Time>,
    (cover, library): (Res<Cover>, Res<ToolLibrary>),
    mut rush: ResMut<Rush>,
    mut screens: ResMut<Screens>,
    (bench, mut live): (Option<ResMut<Bench>>, ResMut<LiveScore>),
    mut clock: ResMut<RushClock>,
    mut best: ResMut<Best>,
    mut last: ResMut<LastResult>,
    mut save: ResMut<Save>,
    mut sounds: MessageWriter<PlaySound>,
) {
    if !rush.is_on() || !screens.bench_is_active() || cover.is_on() {
        return;
    }
    // The phase changes in each frame, but the screens change only with the words.
    let rush = &mut *rush.bypass_change_detection();
    let seconds = time.delta_secs();
    match &mut rush.phase {
        Phase::Off => {}
        Phase::Ready(_) if library.waiting() > 0 || rush.tools_in.is_some() => {}
        Phase::Ready(left) => {
            *left -= seconds;
            if *left <= 0.0 {
                rush.phase = Phase::Go;
                rush.is_loaded = true;
                rush.say("Go!");
                sounds.write(knock(1.4));
            }
        }
        Phase::Look(left) => {
            *left -= seconds;
            if *left <= 0.0 {
                rush.phase = Phase::Go;
                let work = rush.next_piece();
                if let (Some(mut bench), Some(work)) = (bench, work) {
                    // The combo goes on.
                    live.run.go_on(&work);
                    bench.0 = work;
                }
            }
        }
        Phase::Go => {
            let Some(round) = &mut rush.round else { return };
            let before = round.left_s.ceil();
            let ends = round.tick(seconds);
            let now = round.left_s.ceil();
            if now < before && now <= KNOCKS && !ends {
                sounds.write(knock(1.0 + (KNOCKS - now) * 0.08));
            }
            if ends {
                rush.phase = Phase::TimeUp(TIME_UP_S);
                rush.say("Time!");
                sounds.write(sound(Sound::BigPunchHit, 0.7, 0.0));
            }
        }
        Phase::TimeUp(left) => {
            *left -= seconds;
            if *left <= 0.0 {
                rush.phase = Phase::Off;
                let Some(round) = rush.round.take() else { return };
                last.0 = Some(best.add(&round));
                save::store_rush(&mut save.0, &best);
                sounds.write(sound(Sound::ItemDone, 1.0, 0.2));
                screens.go(Place::Rush);
            }
        }
    }
    if let Some(round) = &rush.round {
        clock.set_if_neq(RushClock { left_s: round.left_s, points: round.points });
    }
}

fn knock(speed: f32) -> PlaySound {
    sound(Sound::HammerTap, speed, 0.0)
}

fn sound(sound: Sound, speed: f32, delay_s: f32) -> PlaySound {
    PlaySound { sound, file: 0, speed, delay_s, volume: 1.0 }
}

impl Best {
    fn add(&mut self, round: &Round) -> RushResult {
        let result = RushResult {
            points: round.points,
            stars: stars(round.points),
            pieces: round.pieces,
            perfect: round.perfect,
            best_combo: round.best_combo,
            level: round.level(),
            seconds: round.played_s,
            best_before: (self.rounds > 0).then_some(self.points),
        };
        self.rounds = self.rounds.saturating_add(1);
        if round.points > self.points {
            (self.points, self.pieces) = (round.points, round.pieces);
        }
        result
    }
}

/// The tool of each piece comes by itself. It works only while the clock runs.
fn give_tool(
    rush: Res<Rush>,
    mut picked: ResMut<Picked>,
    mut quick: ResMut<Quick>,
    mut view: ResMut<GuideView>,
) {
    quick.set_if_neq(Quick(rush.is_on()));
    if !rush.is_on() {
        return;
    }
    let works = rush.phase == Phase::Go;
    // A hand without a tool cannot work.
    picked.set_if_neq(Picked { on: !works, tool: None });
    // The ring at the next place shows only when the player can work.
    view.set_if_neq(GuideView { fingers: works, ..default() });
}

/// Each exact hit, pull or part of a line gives points immediately.
fn count_beats(mut gained: MessageReader<Gained>, mut rush: ResMut<Rush>) {
    // The points are in `RushClock`, so the screens do not change here.
    let round = &mut rush.bypass_change_detection().round;
    for Gained(gain) in gained.read() {
        if let (Some(round), Gain::Beat(beat)) = (round.as_mut(), gain) {
            round.beat(beat);
        }
    }
}

/// A complete piece gives points and time.
fn complete(
    mut rush: ResMut<Rush>,
    live: Res<LiveScore>,
    bench: Option<ResMut<Bench>>,
    mut impacts: MessageWriter<Impact>,
    mut sounds: MessageWriter<PlaySound>,
    mut did_run: Local<bool>,
) {
    let runs = rush.phase == Phase::Go;
    let is_start = !std::mem::replace(&mut *did_run, runs);
    if !runs {
        return;
    }
    let Some(mut bench) = bench.filter(|bench| is_start || bench.is_changed()) else { return };
    let is_complete = |work: &ItemWork| work.can_go_next() || work.step().is_none();
    if !is_complete(&bench.0) {
        return;
    }
    if bench.0.step().is_some() && bench.0.apply(Gesture::NextStep).is_err() {
        return;
    }
    let Some((_, quality)) = bench.0.step_scores().pop() else { return };
    let par_s = rush.par_s;
    let Some(round) = &mut rush.round else { return };
    let gain = round.complete(quality, par_s, live.multiplier());
    let in_level = (round.pieces - 1) % PIECES_IN_LEVEL;
    rush.gain = (
        rush.gain.0 + 1,
        RushGain {
            word: word(gain.grade).into(),
            points: gain.points,
            seconds: gain.seconds,
            is_fast: gain.is_fast,
        },
    );
    if let Some(level) = gain.new_level {
        rush.say(format!("Level {level}"));
    }
    rush.phase = Phase::Look(LOOK_S);
    // The bench and the combo send their own impacts, with the notes. This one is for the piece.
    let tier = if gain.new_level.is_some() { Tier::Medium } else { Tier::Small };
    impacts.write(Impact::new(tier).burst(Burst::Gold));
    let speed = 1.0 + in_level as f32 * 0.1;
    sounds.write(sound(Sound::SnapClose, speed, 0.0));
}

fn show(rush: Res<Rush>, best: Res<Best>, last: Res<LastResult>, mut view: ResMut<RushView>) {
    let round = rush.round.as_ref();
    let pieces = round.map_or(0, |round| round.pieces);
    // The last level has no end.
    let in_level = (pieces % PIECES_IN_LEVEL, PIECES_IN_LEVEL);
    view.set_if_neq(RushView {
        on: rush.is_on(),
        is_loaded: rush.is_loaded,
        verb: rush.verb.into(),
        hint: rush.hint.into(),
        level: round.map_or(1, Round::level),
        pieces,
        in_level,
        word: rush.word.clone(),
        gain: rush.gain.clone(),
        goals: STARS,
        best: (best.rounds > 0).then_some(RushBest { points: best.points, pieces: best.pieces }),
        result: last.0.clone(),
    });
}
