//! Chooses the sounds from the work on an item: `CraftInput`, `CraftOutput`, `Bench` and `HeldTool`.

use bevy::prelude::*;
use craft::ecs::{Bench, CraftInput, CraftOutput, HeldTool};
use craft::{Change, Gesture, HitTarget, ItemWork, Target};
use leather_core::ecs::ToolPose;
use leather_core::{FULL_PUNCH_FORCE, Point, distance_to_path, polygon_contains};
use leather_data::{Action, Edge, Step, StepKind};

use crate::Sound;
use crate::play::{Loop, OUT_MM, Play, Pull, Speed, TILTED_RAD, chisel_sound, tilt};

/// A rivet bends when the hit is farther from its centre than this.
const RIVET_OFF_MM: f32 = 1.0;
/// A pattern that slides makes a sound again after this time.
const SLIDE_S: f32 = 0.6;
/// The sound of a new step comes after the sound of the old one.
const NEW_STEP_DELAY_S: f32 = 0.5;
const TOOL_UP_DELAY_S: f32 = 0.25;
/// `FinishRow` makes many holes or stitches. The player hears this many.
const ROW_SOUNDS: u8 = 3;
const ROW_DELAY_S: f32 = 0.3;

/// What the tool did until the last frame.
#[derive(Default)]
pub struct Before {
    step: Option<&'static Step>,
    effort: f32,
    at: Point,
    speed: Speed,
    /// The last place that the tool changed, until the player lifts it.
    stroke: Option<Point>,
    punch_in: bool,
    pull: Pull,
    tool: Option<String>,
    pattern: Option<String>,
    slide_s: f32,
}

#[allow(clippy::too_many_arguments)]
pub fn item_sounds(
    mut inputs: MessageReader<CraftInput>,
    mut outputs: MessageReader<CraftOutput>,
    bench: Option<Res<Bench>>,
    held: Res<HeldTool>,
    pose: Res<ToolPose>,
    time: Res<Time>,
    mut before: Local<Before>,
    mut now: ResMut<Loop>,
    mut play: Play,
) {
    let before = &mut *before;
    let Some(bench) = bench else {
        inputs.clear();
        outputs.clear();
        if before.tool.is_some() {
            play.once(Sound::ToolDown);
        }
        if before.step.is_some() || before.tool.is_some() {
            *before = Before::default();
            now.set_if_neq(Loop(None));
        }
        return;
    };
    let work = &bench.0;
    // The actions of this frame belong to the step before them.
    let step = before.step.or_else(|| work.step());
    let kind = step.map(|step| step.action.kind());
    let holds = pose.effort > 0.0;
    let seconds = time.delta_secs();

    if holds && before.effort <= 0.0 {
        match kind {
            Some(StepKind::PunchSeam | StepKind::PunchRound) => play.once(Sound::ChiselPlace),
            Some(StepKind::Stitch | StepKind::SecureThread) => play.once(Sound::NeedleIn),
            _ => {}
        }
    }
    let stitches = matches!(kind, Some(StepKind::Stitch | StepKind::SecureThread));
    if holds && stitches {
        before.pull.tension(pose.effort, &mut play);
    }

    before.slide_s -= seconds;
    let mut moved_mm = 0.0;
    for (CraftInput(gesture), CraftOutput(result)) in inputs.read().zip(outputs.read()) {
        let change = result.unwrap_or(Change::None);
        match gesture {
            Gesture::Follow { at } | Gesture::Cover { at, .. } | Gesture::Press { at, .. }
                if change == Change::Marked || (result.is_ok() && rubs(work, gesture)) =>
            {
                match before.stroke {
                    Some(last) => moved_mm += at.distance(last),
                    None => start_sound(step).into_iter().for_each(|sound| play.once(sound)),
                }
                before.stroke = Some(*at);
            }
            Gesture::Lift => {
                if before.stroke.take().is_some() && kind == Some(StepKind::Cut) {
                    play.once(Sound::KnifeOut);
                }
            }
            Gesture::Place { piece, .. } if change == Change::Marked => {
                if before.pattern.as_ref() != Some(piece) {
                    before.pattern = Some(piece.clone());
                    before.slide_s = SLIDE_S;
                    play.once(Sound::LeatherPlace);
                } else if before.slide_s <= 0.0 {
                    before.slide_s = SLIDE_S;
                    play.once(Sound::LeatherSlide);
                }
            }
            Gesture::Hit { at, angle_rad, force } if change != Change::None => {
                if let Some(sound) = hit_sound(kind, work, *at, *angle_rad, *force) {
                    play.once(sound);
                }
                before.punch_in = matches!(change, Change::HoleMade(_));
            }
            Gesture::Pull { .. } => {
                if let Change::StitchMade(tension) = change {
                    before.pull.tension(tension, &mut play);
                }
                before.pull.end();
            }
            Gesture::FinishRow => finish_row(kind, change, &mut play),
            _ => {}
        }
        if matches!(change, Change::StepDone(_) | Change::ItemDone) {
            match kind {
                Some(StepKind::SecureThread) => play.once(Sound::ThreadSnip),
                Some(StepKind::Glue | StepKind::Fold) => play.once(Sound::LeatherPress),
                _ => {}
            }
        }
        if change == Change::ItemDone {
            play.after(Sound::LeatherPlace, NEW_STEP_DELAY_S);
        }
    }
    if !holds {
        before.pull.end();
    }

    if before.punch_in && pose.lift_mm > OUT_MM {
        before.punch_in = false;
        play.once(Sound::ChiselPull);
    }

    // The thread has no gesture while it moves, so its speed comes from the needle.
    let works = if stitches {
        moved_mm = pose.at.distance(before.at);
        holds && before.effort > 0.0
    } else {
        before.stroke.is_some()
    };
    if works {
        before.speed.add(moved_mm, seconds);
    } else {
        before.speed = Speed::default();
    }
    now.set_if_neq(if stitches {
        Loop::thread(before.speed.0, pose.effort)
    } else {
        step.and_then(loop_sound)
            .map_or(Loop(None), |(sound, fast)| Loop::moving(sound, before.speed.0, fast))
    });

    if bench.is_changed() {
        let next = work.step();
        if let (Some(old), Some(new)) = (before.step, next)
            && old.id != new.id
        {
            if let Some(sound) = new_step_sound(new.action.kind()) {
                play.after(sound, NEW_STEP_DELAY_S);
            }
            before.stroke = None;
            before.pattern = None;
        }
        before.step = next;
    }
    // The hand can be empty for a short time, for example when the pointer leaves the window.
    if held.0.is_some() && held.0 != before.tool {
        let put_down = before.tool.is_some();
        if put_down {
            play.once(Sound::ToolDown);
        }
        play.after(Sound::ToolUp, if put_down { TOOL_UP_DELAY_S } else { 0.0 });
        before.tool.clone_from(&held.0);
    }
    before.effort = pose.effort;
    before.at = pose.at;
}

/// The loop of a step, and the speed in mm/s that makes it loudest.
fn loop_sound(step: &Step) -> Option<(Sound, f32)> {
    Some(match &step.action {
        Action::Mark { .. } => (Sound::AwlScratch, 150.0),
        Action::Cut { .. } => (Sound::KnifeCut, 120.0),
        Action::Skive { .. } => (Sound::Skive, 100.0),
        Action::MarkStitchLine { .. } => (Sound::DividerLine, 120.0),
        Action::Dye { .. } => (Sound::Dauber, 200.0),
        Action::Glue { .. } => (Sound::GlueBrush, 200.0),
        Action::Fold { .. } => (Sound::BoneRub, 200.0),
        Action::Sand { .. } => (Sound::Sand, 250.0),
        Action::Bevel { .. } => (Sound::Bevel, 100.0),
        Action::FinishEdge { method, .. } => match method {
            Edge::Burnish => (Sound::Burnish, 250.0),
            Edge::Paint => (Sound::EdgePaint, 100.0),
            Edge::Fold => (Sound::BoneRub, 200.0),
            Edge::Bind => (Sound::GlueBrush, 200.0),
            Edge::Raw => return None,
        },
        _ => return None,
    })
}

/// True when a brush or another wide tool touches its target. The record does not change when that
/// place is already covered, but the player still hears the tool.
fn rubs(work: &ItemWork, gesture: &Gesture) -> bool {
    const REACH_MM: f32 = 5.0;
    let (Gesture::Cover { at, .. } | Gesture::Press { at, .. }) = gesture else { return false };
    match work.target() {
        Target::Area { outline, .. } => polygon_contains(&outline, *at),
        Target::Edge(paths) => paths
            .iter()
            .filter(|path| Some(path.piece.as_str()) == work.active_piece())
            .any(|path| distance_to_path(*at, &path.path) <= REACH_MM),
        Target::Press { line, .. } => distance_to_path(*at, &line) <= REACH_MM,
        _ => false,
    }
}

/// The first touch of a stroke.
fn start_sound(step: Option<&Step>) -> Option<Sound> {
    match step?.action {
        Action::Cut { .. } => Some(Sound::KnifeIn),
        Action::Fold { .. } => Some(Sound::FoldCreak),
        // The edge must be wet before the wood rubs it.
        Action::FinishEdge { method: Edge::Burnish, .. } => Some(Sound::SpongeWet),
        _ => None,
    }
}

/// The preparation for a step.
fn new_step_sound(kind: StepKind) -> Option<Sound> {
    match kind {
        StepKind::Mark | StepKind::Cut => Some(Sound::RulerPlace),
        StepKind::Stitch => Some(Sound::PonyClose),
        _ => None,
    }
}

fn hit_sound(
    kind: Option<StepKind>,
    work: &ItemWork,
    at: Point,
    angle_rad: f32,
    force: f32,
) -> Option<Sound> {
    // The nearest target is the one that the player hit.
    let target = match work.target() {
        Target::Hits(hits) => {
            hits.into_iter().min_by(|a, b| a.at.distance(at).total_cmp(&b.at.distance(at)))
        }
        _ => None,
    };
    let error_rad = target.as_ref().map_or(0.0, |target| tilt(angle_rad, target.angle_rad));
    let error_mm = target.map_or(0.0, |HitTarget { at: center, .. }| center.distance(at));
    let full = force >= FULL_PUNCH_FORCE;
    Some(match kind? {
        StepKind::PunchSeam => chisel_sound(force, error_rad),
        StepKind::PunchRound if full => Sound::HolePunchHit,
        // The punch did not go through.
        StepKind::PunchRound => chisel_sound(force, 0.0),
        StepKind::Stamp if error_rad > TILTED_RAD => Sound::StampHitTilted,
        StepKind::Stamp => Sound::StampHit,
        StepKind::SetHardware if error_mm > RIVET_OFF_MM => Sound::RivetBent,
        StepKind::SetHardware if full => Sound::RivetSet,
        StepKind::SetHardware => Sound::RivetHit,
        _ => return None,
    })
}

fn finish_row(kind: Option<StepKind>, change: Change, play: &mut Play) {
    let sound = match change {
        Change::HoleMade(open) if kind == Some(StepKind::PunchSeam) => {
            chisel_sound(open * FULL_PUNCH_FORCE, 0.0)
        }
        Change::HoleMade(_) => Sound::HolePunchHit,
        Change::StitchMade(_) => Sound::ThreadTight,
        _ => return,
    };
    for i in 0..ROW_SOUNDS {
        play.after(sound, f32::from(i) * ROW_DELAY_S);
    }
}
