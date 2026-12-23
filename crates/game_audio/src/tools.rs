//! Chooses the sounds from the work on an item: `CraftInput`, `CraftOutput`, `Bench` and `HeldTool`.

use bevy::prelude::*;
use craft::ecs::{Bench, CraftInput, CraftOutput, HeldTool};
use craft::{Change, Gesture, HitTarget, ItemWork, Target};
use leather_core::ecs::{Ruler, RulerPlace, ToolPose};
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
/// The player tests a new snap after this time.
const SNAP_TEST_S: f32 = 0.7;
/// The guitar comes after the item lies on the bench.
const ITEM_DONE_S: f32 = 1.0;
/// `FinishRow` makes many holes or stitches. The player hears this many.
const ROW_SOUNDS: u8 = 3;
const ROW_DELAY_S: f32 = 0.3;
const TAP_DELAY_S: f32 = 0.22;

/// What the tool did until the last frame.
#[derive(Default)]
pub struct Before {
    step: Option<&'static Step>,
    /// The tool of the current part of the step. `None`: the fingers.
    part_tool: Option<&'static str>,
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

/// The ruler makes a sound when the player takes it, and when the tool first works along it at a new
/// place. While the mouse only moves over the lines, the ruler is silent.
pub fn ruler_sounds(ruler: Res<Ruler>, mut before: Local<Option<RulerPlace>>, mut play: Play) {
    if !ruler.on {
        *before = None;
        return;
    }
    // On a long line the ruler slides with the tool.
    let is_new = |lies: &RulerPlace| before.is_none_or(|old| old.angle_rad != lies.angle_rad);
    if let Some(lies) = ruler.lies.filter(|lies| is_new(lies) && (before.is_none() || ruler.guides))
    {
        *before = Some(lies);
        play.once(Sound::RulerPlace);
    }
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
    // A step can have some parts, each with its tool. The hand is empty when the pointer is away.
    let part_tool = if before.step.is_some() { before.part_tool } else { work.tool() };
    let tool = held.0.clone().or_else(|| part_tool.map(Into::into));
    let tool = tool.as_deref().unwrap_or_default();
    let holds = pose.effort > 0.0;
    let seconds = time.delta_secs();

    let pulls = kind.and_then(|kind| pull_sounds(kind, tool));
    if holds && before.effort <= 0.0 {
        if let Some(pull) = &pulls {
            play.once(pull.start);
        } else if stays_in(kind, tool) {
            play.once(Sound::ChiselPlace);
        }
    }
    if let Some(pull) = &pulls
        && holds
    {
        before.pull.tension(pose.effort, pull.tight, &mut play);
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
                    None => {
                        start_sound(step, tool).into_iter().for_each(|sound| play.once(sound));
                    }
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
                if let Some(sound) = hit_sound(kind, tool, work, *at, *angle_rad, *force) {
                    play.once(sound);
                    if sound == Sound::SnapSet {
                        play.after(Sound::SnapClose, SNAP_TEST_S);
                    }
                }
                before.punch_in = matches!(change, Change::HoleMade(_)) && stays_in(kind, tool);
            }
            Gesture::Pull { .. } => {
                if let (Change::StitchMade(tension), Some(pull)) = (change, &pulls) {
                    before.pull.tension(tension, pull.tight, &mut play);
                }
                before.pull.end();
            }
            Gesture::FinishRow => {
                let sound = match change {
                    Change::HoleMade(open) => Some(hole_sound(kind, tool, open * FULL_PUNCH_FORCE)),
                    Change::StitchMade(_) => pulls.as_ref().map(|pull| pull.tight),
                    _ => None,
                };
                for i in 0..ROW_SOUNDS {
                    sound.into_iter().for_each(|s| play.after(s, f32::from(i) * ROW_DELAY_S));
                }
            }
            _ => {}
        }
        if let Change::PartDone(_) = change {
            before.stroke = None;
        }
        if matches!(change, Change::StepDone(_) | Change::ItemDone) {
            end_step(step, &mut play);
        }
        if change == Change::ItemDone {
            play.after(Sound::LeatherPlace, NEW_STEP_DELAY_S);
            play.after(Sound::ItemDone, ITEM_DONE_S);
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
    let works = if pulls.is_some() {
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
    now.set_if_neq(if let Some(pull) = pulls {
        Loop::thread(pull.moves, before.speed.0, pose.effort)
    } else {
        step.and_then(|step| loop_sound(step, tool))
            .map_or(Loop(None), |(sound, fast)| Loop::moving(sound, before.speed.0, fast))
    });

    if bench.is_changed() {
        let next = work.step();
        if let (Some(old), Some(new)) = (before.step, next)
            && old.id != new.id
        {
            new_step(new, &mut play);
            before.stroke = None;
            before.pattern = None;
        }
        before.step = next;
        before.part_tool = work.tool();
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

/// The sounds of a tool that the player pulls: thread, rawhide or the edge of a boot.
struct PullSounds {
    start: Sound,
    /// A loop.
    moves: Sound,
    tight: Sound,
}

fn pull_sounds(kind: StepKind, tool: &str) -> Option<PullSounds> {
    let (start, moves, tight) = match kind {
        StepKind::Stitch | StepKind::SecureThread => {
            (Sound::NeedleIn, Sound::ThreadPull, Sound::ThreadTight)
        }
        StepKind::Braid => (Sound::FidIn, Sound::StrandPull, Sound::StrandTight),
        StepKind::LastShape if tool == "lasting_pliers" => {
            (Sound::PliersGrip, Sound::LastStretch, Sound::FoldCreak)
        }
        _ => return None,
    };
    Some(PullSounds { start, moves, tight })
}

/// The loop of a step, and the speed in mm/s that makes it loudest.
fn loop_sound(step: &Step, tool: &str) -> Option<(Sound, f32)> {
    Some(match (&step.action, tool) {
        (_, "glue_brush") => (Sound::GlueBrush, 200.0),
        (_, "water_sponge") => (Sound::Dauber, 200.0),
        (Action::Mark { .. }, "silver_pen") => (Sound::PenLine, 150.0),
        (Action::Mark { .. }, _) => (Sound::AwlScratch, 150.0),
        (Action::Cut { .. }, "round_knife") => (Sound::RoundKnifeCut, 120.0),
        (Action::Cut { .. }, "rotary_cutter") => (Sound::RotaryCut, 160.0),
        (Action::Cut { .. }, "strap_cutter") => (Sound::StrapCut, 160.0),
        (Action::Cut { .. }, "leather_shears") => (Sound::ShearsCut, 100.0),
        (Action::Cut { .. }, _) => (Sound::KnifeCut, 120.0),
        (Action::Skive { .. }, "french_skiver") => (Sound::FrenchSkive, 100.0),
        (Action::Skive { .. }, "splitter") => (Sound::SplitPull, 100.0),
        (Action::Skive { .. }, _) => (Sound::Skive, 100.0),
        (Action::MarkStitchLine { .. }, "stitch_groover") => (Sound::Groove, 120.0),
        (Action::MarkStitchLine { .. }, "overstitch_wheel") => (Sound::WheelMarks, 120.0),
        (Action::MarkStitchLine { .. }, _) => (Sound::DividerLine, 120.0),
        (Action::Dye { .. }, _) => (Sound::Dauber, 200.0),
        (Action::Glue { .. }, _) => (Sound::GlueBrush, 200.0),
        (Action::Fold { .. }, _) => (Sound::BoneRub, 200.0),
        (Action::Sand { .. }, _) => (Sound::Sand, 250.0),
        (Action::Bevel { .. }, _) => (Sound::Bevel, 100.0),
        (Action::AddLining { .. } | Action::SetZip { .. }, _) => (Sound::LiningSmooth, 200.0),
        (Action::WetForm { .. }, "modelling_tool") => (Sound::ModelRub, 150.0),
        (Action::Decorate { .. }, "swivel_knife") => (Sound::KnifeCut, 100.0),
        (Action::Decorate { .. }, _) => (Sound::ModelRub, 150.0),
        (Action::LastShape { .. }, "bone_folder") => (Sound::WetPress, 200.0),
        (Action::WetForm { .. }, _) => (Sound::WetPress, 200.0),
        (Action::FinishEdge { method, .. }, _) => match method {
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
        // A strand is thinner than the sponge or the finger, so a place near its edge is good too.
        Target::Area { outline, .. } | Target::PressArea { outline, .. } => {
            let edge: Vec<_> = outline.iter().chain(outline.first()).copied().collect();
            polygon_contains(&outline, *at) || distance_to_path(*at, &edge) <= REACH_MM
        }
        Target::Ground { ground, .. } => ground.contains(*at),
        Target::Edge(paths) => paths
            .iter()
            .filter(|path| Some(path.piece.as_str()) == work.active_piece())
            .any(|path| distance_to_path(*at, &path.path) <= REACH_MM),
        Target::Press { line, .. } => distance_to_path(*at, &line) <= REACH_MM,
        _ => false,
    }
}

/// The first touch of a stroke.
fn start_sound(step: Option<&Step>, tool: &str) -> Option<Sound> {
    match step?.action {
        // The shears and the frame of the strap cutter do not go in with a point.
        Action::Cut { .. } if !matches!(tool, "leather_shears" | "strap_cutter") => {
            Some(Sound::KnifeIn)
        }
        Action::Fold { .. } => Some(Sound::FoldCreak),
        // The edge must be wet before the wood rubs it.
        Action::FinishEdge { method: Edge::Burnish, .. } => Some(Sound::SpongeWet),
        Action::Decorate { .. } if tool == "swivel_knife" => Some(Sound::KnifeIn),
        Action::WetForm { .. } | Action::Decorate { .. } if tool == "water_sponge" => {
            Some(Sound::SpongeWet)
        }
        _ => None,
    }
}

fn has(step: &Step, tool: &str) -> bool {
    step.tools.iter().any(|t| t == tool)
}

/// The preparation for a step.
fn new_step(step: &Step, play: &mut Play) {
    let sound = match step.action.kind() {
        StepKind::Mark if has(step, "pattern_weights") => Sound::WeightPlace,
        StepKind::Mark | StepKind::Cut => Sound::RulerPlace,
        StepKind::Stitch => {
            if has(step, "thread_wax") {
                play.after(Sound::WaxThread, NEW_STEP_DELAY_S + 0.5);
            }
            Sound::PonyClose
        }
        StepKind::WetForm => Sound::WetDip,
        StepKind::TurnOut => Sound::TurnOut,
        _ => return,
    };
    play.after(sound, NEW_STEP_DELAY_S);
}

fn end_step(step: Option<&Step>, play: &mut Play) {
    let Some(step) = step else { return };
    let mut taps_s = 0.0;
    match step.action.kind() {
        StepKind::SecureThread => {
            play.once(Sound::ThreadSnip);
            taps_s = 0.4;
        }
        StepKind::Glue if has(step, "stitch_hammer") => {}
        StepKind::Glue | StepKind::Fold => play.once(Sound::LeatherPress),
        StepKind::AddLining | StepKind::JoinPanel | StepKind::WetForm => {
            play.once(Sound::LeatherPress);
        }
        StepKind::SetZip => play.once(Sound::ZipRun),
        _ => {}
    }
    if has(step, "stitch_hammer") {
        for i in 0..ROW_SOUNDS {
            play.after(Sound::HammerTap, taps_s + f32::from(i) * TAP_DELAY_S);
        }
    }
}

/// True for a punch with a point or a tube that the mallet hits. The player must pull it out.
fn stays_in(kind: Option<StepKind>, tool: &str) -> bool {
    matches!(kind, Some(StepKind::PunchSeam | StepKind::PunchRound))
        && !matches!(tool, "revolving_punch" | "diamond_awl")
}

/// A hole with the correct place and angle.
fn hole_sound(kind: Option<StepKind>, tool: &str, force: f32) -> Sound {
    match tool {
        "pricking_iron" => Sound::PrickingHit,
        "diamond_awl" => Sound::AwlPush,
        "revolving_punch" => Sound::PunchSqueeze,
        // The punch did not go through.
        _ if kind == Some(StepKind::PunchSeam) || force < FULL_PUNCH_FORCE => {
            chisel_sound(force, 0.0)
        }
        "strap_end_punch" | "oblong_punch" => Sound::BigPunchHit,
        _ => Sound::HolePunchHit,
    }
}

fn hit_sound(
    kind: Option<StepKind>,
    tool: &str,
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
        StepKind::PunchSeam if error_rad > TILTED_RAD && tool != "diamond_awl" => {
            Sound::ChiselHitTilted
        }
        StepKind::PunchSeam | StepKind::PunchRound => hole_sound(kind, tool, force),
        StepKind::Stamp | StepKind::Decorate if error_rad > TILTED_RAD => Sound::StampHitTilted,
        StepKind::Stamp if tool == "letter_stamps" => Sound::StampHit,
        StepKind::Stamp | StepKind::Decorate => Sound::CarveHit,
        StepKind::SetHardware => match tool {
            "rivet_setter" | "snap_setter" if error_mm > RIVET_OFF_MM => Sound::RivetBent,
            "rivet_setter" | "snap_setter" if !full => Sound::RivetHit,
            "rivet_setter" => Sound::RivetSet,
            "snap_setter" => Sound::SnapSet,
            "mallet" => Sound::HammerTap,
            _ => Sound::ClipOn,
        },
        // The mallet makes the glued edge flat.
        StepKind::LastShape => Sound::HammerTap,
        // A weak press has no click, so the player hears that the clip or the corner is not ready.
        StepKind::JoinPanel | StepKind::TurnOut if !full => Sound::LeatherSlide,
        StepKind::JoinPanel => Sound::ClipOn,
        StepKind::TurnOut => Sound::FoldCreak,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use leather_data::catalog;

    use super::*;

    /// Each step of each item in the data, also when `craft` cannot do it yet.
    fn steps() -> impl Iterator<Item = &'static Step> {
        catalog().items.iter().flat_map(|item| &item.steps)
    }

    #[test]
    fn each_step_that_moves_has_a_loop() {
        for step in steps() {
            let tool = step.tools.first().map_or("", String::as_str);
            let kind = step.action.kind();
            let hits = matches!(
                kind,
                StepKind::ChooseLeather
                    | StepKind::PunchSeam
                    | StepKind::PunchRound
                    | StepKind::Stamp
                    | StepKind::SetHardware
                    | StepKind::TurnOut
            );
            // These two have some tools, one after the other.
            let parts = matches!(kind, StepKind::LastShape | StepKind::JoinPanel);
            let moves = loop_sound(step, tool).is_some() || pull_sounds(kind, tool).is_some();
            assert!(moves || hits || parts, "{} {tool}", step.id);
        }
    }

    #[test]
    fn the_parts_of_a_later_step_have_sounds() {
        let of = |kind| steps().find(|s| s.action.kind() == kind).unwrap();
        let looped = |kind, tool| loop_sound(of(kind), tool).map(|(sound, _)| sound);
        for kind in
            [StepKind::AddLining, StepKind::SetZip, StepKind::JoinPanel, StepKind::LastShape]
        {
            assert_eq!(looped(kind, "glue_brush"), Some(Sound::GlueBrush), "{kind:?}");
        }
        assert_eq!(looped(StepKind::AddLining, "bone_folder"), Some(Sound::LiningSmooth));
        assert_eq!(looped(StepKind::WetForm, "bone_folder"), Some(Sound::WetPress));
        assert_eq!(looped(StepKind::WetForm, ""), Some(Sound::WetPress), "the fingers");
        assert_eq!(looped(StepKind::LastShape, "bone_folder"), Some(Sound::WetPress));
        assert_eq!(looped(StepKind::WetForm, "modelling_tool"), Some(Sound::ModelRub));
        let pulls = |kind, tool| pull_sounds(kind, tool).map(|pull| pull.moves);
        assert_eq!(pulls(StepKind::Braid, "braiding_fid"), Some(Sound::StrandPull));
        assert_eq!(pulls(StepKind::LastShape, "lasting_pliers"), Some(Sound::LastStretch));
        assert_eq!(pulls(StepKind::LastShape, "mallet"), None);
    }
}
