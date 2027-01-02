//! The live score of the work on the bench: combo, multiplier and points. The rules are in
//! `craft::Run`.
//!
//! The save has the part `score/<work>` for unfinished work. Without it, for example in an old save,
//! the score of this work starts at 0. The best points of a level are in the part `levels`.

use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use craft::ecs::{Bench, CraftInput, CraftOutput, Gained, LiveScore, QuickFinish};
use craft::{Beat, Change, Gain, Gesture, Grade, ItemWork, MULTIPLIERS, Run, next_multiplier};
use game_ui::guide::{Praise, ScorePop, ScoreResult, ScoreView};
use game_ui::view::Stages;
use leather_core::ecs::{
    BenchCamera, BenchSet, Burst, HIGHEST_NOTE, Impact, ImpactSet, Tier, ToolPose, to_world,
};
use shop::ecs::Save;

use crate::flow::FlowSet;
use crate::levels::{self, Progress, is_level};
use crate::save;
use crate::trade::{OnBench, Trade};

pub struct ScorePlugin;

impl Plugin for ScorePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(
            Update,
            (
                open.after(FlowSet::Act).before(BenchSet::Record),
                (store.before(FlowSet::Leave), show_view, show_gains.in_set(ImpactSet))
                    .after(BenchSet::Record),
                finish.after(levels::finish).after(BenchSet::Record),
            ),
        );
    }
}

/// `flow` calls it after each gesture.
#[derive(SystemParam)]
pub struct Score<'w> {
    live: ResMut<'w, LiveScore>,
    gained: MessageWriter<'w, Gained>,
    quick: Res<'w, QuickFinish>,
}

impl Score<'_> {
    pub fn run(&self) -> &Run {
        &self.live.run
    }

    pub fn follow(&mut self, work: &ItemWork, gesture: &Gesture, change: Change) {
        let by_hand = !self.quick.on || self.quick.keeps_combo;
        let live = self.live.bypass_change_detection();
        let gains = live.run.follow(work, gesture, change, by_hand);
        if !gains.is_empty() {
            self.live.set_changed();
        }
        self.gained.write_batch(gains.into_iter().map(Gained));
    }
}

/// The player starts this work, or starts it again.
fn is_new(work: &ItemWork) -> bool {
    let first = work.own_steps().first().map(|step| &step.id);
    first == work.step().map(|step| &step.id) && work.progress() == 0.0
}

/// Finds the score for work that comes to the bench.
fn open(
    bench: Option<Res<Bench>>,
    save: Res<Save>,
    trade: Trade,
    mut live: ResMut<LiveScore>,
    mut name: Local<Option<String>>,
) {
    let Some(work) = bench.as_ref().map(|bench| &bench.0) else {
        *name = None;
        return;
    };
    if name.is_some() && live.run.knows(work) {
        return;
    }
    let new = trade.work_name(work);
    if live.chain {
        live.run.go_on(work);
    } else {
        let text = save.0.part(&save::score_name(&new)).filter(|_| !is_new(work));
        let run = text.and_then(|text| serde_json::from_str::<Run>(text).ok());
        live.run = match run {
            Some(mut run) => {
                run.resume(work);
                run
            }
            None => Run::start(work),
        };
    }
    *name = Some(new);
}

/// Saves the score together with the work: after each complete action.
fn store(
    mut inputs: MessageReader<CraftInput>,
    bench: Option<Res<Bench>>,
    live: Res<LiveScore>,
    trade: Trade,
    mut save: ResMut<Save>,
    mut is_old: Local<bool>,
) {
    *is_old |= live.is_changed();
    let is_part = |g: &Gesture| {
        matches!(g, Gesture::Follow { .. } | Gesture::Cover { .. } | Gesture::Press { .. })
    };
    let complete = inputs.read().fold(false, |complete, input| complete | !is_part(&input.0));
    let Some(work) = bench.as_ref().map(|bench| &bench.0) else { return };
    if !complete || !*is_old || live.chain {
        return;
    }
    *is_old = false;
    let name = save::score_name(&trade.work_name(work));
    if work.step().is_some() {
        let text = serde_json::to_string(&live.run).expect("the score has only simple values");
        save.0.set_part(&name, text);
    } else {
        save.0.remove_part(&name);
    }
}

/// The result, and the best points of the level.
pub fn finish(
    mut outputs: MessageReader<CraftOutput>,
    bench: Option<Res<Bench>>,
    live: Res<LiveScore>,
    (stages, on_bench): (Res<Stages>, Res<OnBench>),
    mut progress: ResMut<Progress>,
    mut save: ResMut<Save>,
    mut result: ResMut<ScoreResult>,
) {
    let finished = outputs.read().any(|output| matches!(output.0, Ok(Change::ItemDone)));
    let Some(work) = bench.as_ref().map(|bench| &bench.0).filter(|_| finished) else { return };
    let run = &live.run;
    let mut best_before = None;
    if stages.levels && !live.chain && is_level(work, &stages, &on_bench) {
        best_before = progress.bypass_change_detection().add_points(work.item(), run.points);
        progress.store(&mut save.0);
    }
    let best = work.perfect_points().max(1);
    *result = ScoreResult {
        points: run.points,
        best_before,
        best_combo: run.best_combo,
        perfect: run.grades[Grade::Perfect as usize],
        beats: run.beats(),
        share: (100.0 * run.points as f32 / best as f32).round().min(100.0) as u8,
    };
}

fn show_view(bench: Option<Res<Bench>>, live: Res<LiveScore>, mut view: ResMut<ScoreView>) {
    let run = &live.run;
    let from = MULTIPLIERS.iter().rev().find(|m| run.combo >= m.0).map_or(0, |m| m.0);
    let on = bench.is_some_and(|bench| bench.0.step().is_some());
    view.set_if_neq(ScoreView {
        on,
        points: run.points,
        shows_points: !live.chain,
        combo: run.combo,
        best_combo: run.best_combo,
        multiplier: run.multiplier(),
        from,
        next: next_multiplier(run.combo),
    });
}

/// The combo climbs to the highest tone. A longer combo repeats the upper part, so it always goes up.
fn note(combo: u32) -> u8 {
    const PART: u32 = 8;
    let top = u32::from(HIGHEST_NOTE);
    let step = combo.saturating_sub(1);
    let tone = if step <= top { step } else { top + 1 - PART + (step - top - 1) % PART };
    tone as u8
}

/// The multiplier that starts with this beat.
fn new_multiplier(beat: &Beat) -> Option<u32> {
    let starts = MULTIPLIERS.iter().any(|m| m.0 > 0 && m.0 == beat.combo);
    (starts && beat.points > 0 && beat.grade.grows() && !beat.auto).then_some(beat.multiplier)
}

/// Shows and plays each beat at the tool.
fn show_gains(
    mut gained: MessageReader<Gained>,
    bench: Option<Res<Bench>>,
    pose: Res<ToolPose>,
    camera: Single<(&Camera, &Transform), With<BenchCamera>>,
    mut pops: MessageWriter<ScorePop>,
    mut impacts: MessageWriter<Impact>,
) {
    let Some(work) = bench.as_ref().map(|bench| &bench.0) else {
        gained.clear();
        return;
    };
    if gained.is_empty() {
        return;
    }
    let job = work.job();
    let piece = work.active_piece().and_then(|piece| job.piece(piece));
    let place = to_world(pose.at, piece.map_or(0.0, |piece| job.thickness_mm(piece)));
    let (camera, transform) = *camera;
    let at = camera.world_to_viewport(&GlobalTransform::from(*transform), place).ok();
    let mut pop = |pop: ScorePop| {
        if pop.at.is_finite() {
            pops.write(pop);
        }
    };
    let at = at.unwrap_or(Vec2::NAN);
    let mut auto = 0;
    for Gained(gain) in gained.read() {
        // The patch with the score of the step shows its points.
        let Gain::Beat(beat) = gain else { continue };
        if beat.auto {
            auto += beat.points;
            continue;
        }
        let new_multiplier = new_multiplier(beat);
        if beat.points > 0 && beat.grade.grows() {
            let (tier, burst) = match new_multiplier {
                Some(_) => (Tier::Medium, Burst::Gold),
                None => (Tier::Small, Burst::None),
            };
            impacts.write(Impact::new(tier).at(place).burst(burst).note(note(beat.combo)));
        }
        pop(ScorePop {
            at,
            praise: match beat.grade {
                Grade::Off => Praise::Off,
                Grade::Good => Praise::Good,
                Grade::Great => Praise::Great,
                Grade::Perfect => Praise::Perfect,
            },
            points: beat.points,
            new_multiplier,
            ended: beat.ended,
            flows: beat.flows,
        });
    }
    if auto > 0 {
        let (praise, points) = (Praise::None, auto);
        pop(ScorePop { at, praise, points, new_multiplier: None, ended: 0, flows: false });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_notes_go_up_with_the_combo() {
        let notes: Vec<u8> = (1..=31).map(note).collect();
        assert_eq!(notes[..15], (0..=14).collect::<Vec<u8>>());
        assert_eq!(notes[15..23], (7..=14).collect::<Vec<u8>>());
        assert_eq!(notes[23], 7, "it starts again in the upper part");
    }
}
