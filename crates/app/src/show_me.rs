//! "Show me": a see-through tool does the start of the work at its exact place.
//!
//! The movement comes from `ItemWork::example`. It stops when the player starts to work.

use std::f32::consts::FRAC_PI_2;

use bevy::prelude::*;
use craft::ecs::{Bench, CraftInput, Picked};
use craft::{Gesture, ItemWork, Target};
use game_ui::view::Stages;
use game_ui::{Screens, Settings, UiAction};
use leather_core::ecs::{BenchSet, Example, ToolPose, to_world};
use leather_core::{Point, angle_along, path_length, point_along};

use crate::flow::FlowSet;
use crate::levels::Progress;
use crate::quick::Rest;

/// The movement plays this many times.
const TIMES: f32 = 3.0;
const LINE_MM_PER_S: f32 = 30.0;
const RUB_MM_PER_S: f32 = 60.0;
/// The time to come down, to go up, and to wait before the next time.
const DOWN_S: f32 = 0.5;
const UP_S: f32 = 0.4;
const WAIT_S: f32 = 0.4;
/// A pull goes this far. See `bench::stitch_tension`.
const PULL_MM: f32 = 15.0;
const HIGH_MM: f32 = 18.0;
const RING_CM: f32 = 0.25;
const COLOR: Color = Color::srgb(1.0, 0.75, 0.35);

pub struct ShowMePlugin;

impl Plugin for ShowMePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ShowMe>().add_systems(
            Update,
            (
                (start, start_by_itself.run_if(|stages: Res<Stages>| stages.quick))
                    .chain()
                    .after(FlowSet::Act)
                    .before(BenchSet::Input),
                (play, draw.run_if(resource_exists::<GizmoConfigStore>))
                    .chain()
                    .after(BenchSet::Record)
                    .before(BenchSet::Draw),
            )
                .run_if(|stages: Res<Stages>| stages.levels),
        );
    }
}

/// The movement that plays now.
#[derive(Resource, Default)]
pub struct ShowMe(Option<Playing>);

struct Playing {
    /// The game shows a new kind of step. The buttons do not change for it.
    by_itself: bool,
    movement: Movement,
    tool: Option<String>,
    seconds: f32,
}

impl ShowMe {
    pub fn is_on(&self) -> bool {
        self.0.as_ref().is_some_and(|playing| !playing.by_itself)
    }
}

/// All places are on the active piece, or on the sheet with its centre at 0,0.
#[derive(Clone, Debug, PartialEq)]
enum Movement {
    Line {
        path: Vec<Point>,
        mm_per_s: f32,
        turns: bool,
    },
    Hit {
        at: Point,
        angle_rad: f32,
    },
    Pull {
        from: Point,
        angle_rad: f32,
    },
    /// The outline of a pattern goes to its place.
    Place {
        outline: Vec<Point>,
        from: Point,
        to: Point,
    },
}

impl Movement {
    fn new(work: &ItemWork) -> Option<Self> {
        let example = work.example();
        let place = |g: &Gesture| match g {
            Gesture::Follow { at } | Gesture::Cover { at, .. } | Gesture::Press { at, .. } => {
                Some(*at)
            }
            _ => None,
        };
        Some(match example.first()? {
            Gesture::Hit { at, angle_rad, .. } => Self::Hit { at: *at, angle_rad: *angle_rad },
            Gesture::Pull { .. } => {
                let next = work.next_place()?;
                Self::Pull { from: next.at, angle_rad: next.angle_rad }
            }
            Gesture::Place { piece, at, turn_deg } => {
                let (job, sheet) = (work.job(), work.sheet());
                let half = Point { x: sheet.width_mm / 2.0, y: sheet.height_mm / 2.0 };
                let (sin, cos) = turn_deg.to_radians().sin_cos();
                let turn = |p: &Point| Point { x: p.x * cos - p.y * sin, y: p.x * sin + p.y * cos };
                let outline = job.cut_outline(job.piece(piece)?).iter().map(turn).collect();
                let to = Point { x: at.x - half.x, y: at.y - half.y };
                // From the middle of the sheet, because the buttons cover its corners.
                let from = Point { x: to.x * 0.2, y: to.y * 0.2 - 40.0 };
                Self::Place { outline, from, to }
            }
            // The free space for the design comes from below. The player selects the picture.
            Gesture::Design { laid, .. } => {
                let Target::Design { space, .. } = work.target() else { return None };
                let [x, y] = space.size_mm.map(|mm| mm / 2.0);
                let outline = [(-x, -y), (x, -y), (x, y), (-x, y)];
                let outline = outline.map(|(x, y)| Point { x, y }).into();
                let from = Point { x: laid.at.x, y: laid.at.y - 2.0 * y - 40.0 };
                Self::Place { outline, from, to: laid.at }
            }
            first => {
                let is_line = matches!(first, Gesture::Follow { .. });
                let mm_per_s = if is_line { LINE_MM_PER_S } else { RUB_MM_PER_S };
                let path = example.iter().filter_map(place).collect();
                Self::Line { path, mm_per_s, turns: is_line }
            }
        })
    }

    /// The seconds of the work itself, without the way down and up.
    fn work_s(&self) -> f32 {
        match self {
            Self::Line { path, mm_per_s, .. } => (path_length(path) / mm_per_s).max(0.5),
            Self::Hit { .. } => 0.7,
            Self::Pull { .. } => 0.8,
            Self::Place { .. } => 1.4,
        }
    }

    fn seconds(&self) -> f32 {
        DOWN_S + self.work_s() + UP_S + WAIT_S
    }

    /// The tool at this time of one movement.
    fn pose(&self, seconds: f32) -> ToolPose {
        let smooth = |x: f32| {
            let x = x.clamp(0.0, 1.0);
            x * x * (3.0 - 2.0 * x)
        };
        let part = smooth((seconds - DOWN_S) / self.work_s());
        let after_s = seconds - DOWN_S - self.work_s();
        let height = (1.0 - smooth(seconds / DOWN_S)).max(smooth(after_s / UP_S));
        let works = part > 0.0 && after_s < 0.0;
        let (at, angle_rad, low_mm) = match self {
            Self::Line { path, turns, .. } => {
                let mm = path_length(path) * part;
                (point_along(path, mm), if *turns { angle_along(path, mm) } else { 0.0 }, 0.2)
            }
            // The tool waits above the place, and then the mallet hits it.
            Self::Hit { at, angle_rad } => (*at, *angle_rad, if part < 0.7 { 3.0 } else { 0.0 }),
            Self::Pull { from, angle_rad } => {
                let (sin, cos) = angle_rad.sin_cos();
                let mm = PULL_MM * part;
                let at = Point { x: from.x - mm * sin, y: from.y + mm * cos };
                (at, angle_rad + FRAC_PI_2, 1.0 + 5.0 * part)
            }
            Self::Place { from, to, .. } => (from.lerp(*to, part), 0.0, 1.0),
        };
        ToolPose {
            visible: after_s < UP_S,
            at,
            angle_rad,
            lift_mm: low_mm + HIGH_MM * height,
            effort: f32::from(u8::from(works)),
        }
    }
}

/// H or the button starts it. A second one stops it.
fn start(
    mut actions: MessageReader<UiAction>,
    keys: Res<ButtonInput<KeyCode>>,
    screens: Res<Screens>,
    bench: Option<Res<Bench>>,
    mut show: ResMut<ShowMe>,
) {
    let button = actions.read().filter(|action| **action == UiAction::ShowMe).count() > 0;
    let key = screens.bench_is_active() && keys.just_pressed(KeyCode::KeyH);
    if !(button || key) {
        return;
    }
    let movement = || {
        let work = &bench.as_ref()?.0;
        let movement = Movement::new(work).filter(|_| !work.can_go_next())?;
        let tool = work.tool().map(Into::into);
        Some(Playing { by_itself: false, movement, tool, seconds: 0.0 })
    };
    show.0 = if show.is_on() { None } else { movement() };
}

/// In a new kind of step, the see-through tool shows the movement one time, as soon as the correct
/// tool is in the hand. A press on the leather stops it.
fn start_by_itself(
    settings: Res<Settings>,
    progress: Res<Progress>,
    screens: Res<Screens>,
    picked: Res<Picked>,
    bench: Option<Res<Bench>>,
    mut show: ResMut<ShowMe>,
    // The work, the step and the part that had its example.
    mut shown: Local<Option<(String, String, usize)>>,
) {
    let Some(work) = bench.as_ref().map(|b| &b.0).filter(|_| screens.bench_is_active()) else {
        if bench.is_none() {
            *shown = None;
        }
        return;
    };
    let (Some(step), Some(part)) = (work.step(), work.part()) else { return };
    let at = (work.item().to_string(), step.id.clone(), part.index);
    let is_new = settings.first_help && progress.is_learning(step.action.kind());
    let has_tool = picked.in_hand(work.tool()) == work.tool();
    if !is_new || !has_tool || shown.as_ref() == Some(&at) || work.progress() > 0.0 {
        return;
    }
    *shown = Some(at);
    if show.0.is_none()
        && let Some(movement) = Movement::new(work)
    {
        let tool = work.tool().map(Into::into);
        show.0 = Some(Playing { by_itself: true, movement, tool, seconds: 0.0 });
    }
}

#[expect(clippy::too_many_arguments, reason = "the example stops for many reasons")]
fn play(
    time: Res<Time>,
    screens: Res<Screens>,
    bench: Option<Res<Bench>>,
    mut inputs: MessageReader<CraftInput>,
    rest: Res<Rest>,
    mut show: ResMut<ShowMe>,
    mut example: ResMut<Example>,
) {
    let works = inputs.read().count() > 0 || bench.is_none() || !screens.bench_is_active();
    let next = show.0.as_ref().map(|playing| playing.seconds + time.delta_secs());
    let Some(seconds) = next else {
        // The tool that finishes a step for the player.
        let works = rest.tool().map(|(tool, at)| Example {
            tool,
            pose: ToolPose { visible: true, at, effort: 1.0, ..default() },
        });
        example.set_if_neq(works.unwrap_or_default());
        return;
    };
    let Some(playing) = &mut show.bypass_change_detection().0 else { return };
    let once = playing.movement.seconds();
    let times = if playing.by_itself { 1.0 } else { TIMES };
    if works || seconds > times * once {
        show.0 = None;
        example.set_if_neq(Example::default());
        return;
    }
    playing.seconds = seconds;
    let pose = playing.movement.pose(seconds % once);
    example.set_if_neq(Example { tool: playing.tool.clone(), pose });
}

/// The way of the tool, and the outline of a pattern. They also show the work of the fingers.
fn draw(show: Res<ShowMe>, example: Res<Example>, bench: Option<Res<Bench>>, mut gizmos: Gizmos) {
    let (Some(playing), Some(bench)) = (&show.0, bench) else { return };
    if !example.pose.visible {
        return;
    }
    let work = &bench.0;
    let job = work.job();
    let piece = work.active_piece().and_then(|id| job.piece(id));
    let above_mm = piece.map_or(0.0, |piece| job.thickness_mm(piece)) + 0.4;
    let at = example.pose.at;
    match &playing.movement {
        Movement::Line { path, .. } => {
            gizmos.linestrip(path.iter().map(|p| to_world(*p, above_mm)), COLOR);
        }
        Movement::Place { outline, .. } => {
            let moved = outline.iter().map(|p| Point { x: p.x + at.x, y: p.y + at.y });
            let closed: Vec<Vec3> = moved.map(|p| to_world(p, above_mm)).collect();
            gizmos.linestrip(closed.iter().chain(closed.first()).copied(), COLOR);
        }
        Movement::Hit { .. } | Movement::Pull { .. } => {
            let flat = Quat::from_rotation_x(-FRAC_PI_2);
            let ring = Isometry3d::new(to_world(at, above_mm), flat);
            gizmos.circle(ring, RING_CM, COLOR);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use craft::robot::{Player, play_step};
    use leather_data::catalog;

    #[test]
    fn each_step_of_each_item_has_a_movement() {
        for item in &catalog().items {
            let starts = catalog().leathers.iter();
            let mut starts = starts.filter_map(|l| ItemWork::start(&item.id, &l.id, "AB").ok());
            let mut work = starts.next().unwrap();
            while work.step().is_some() {
                let movement = Movement::new(&work).expect("a movement");
                let once = movement.seconds();
                assert!((1.0..8.0).contains(&once), "{}: {once} s", item.id);
                for i in 0..20 {
                    let pose = movement.pose(once * i as f32 / 20.0);
                    let numbers = [pose.at.x, pose.at.y, pose.angle_rad, pose.lift_mm];
                    assert!(numbers.iter().all(|x| x.is_finite()), "{}: {pose:?}", item.id);
                }
                play_step(&mut work, &Player::PERFECT);
                work.apply(Gesture::NextStep).unwrap();
            }
        }
    }

    #[test]
    fn a_line_goes_down_along_and_up() {
        let path = vec![Point { x: 0.0, y: 0.0 }, Point { x: 60.0, y: 0.0 }];
        let line = Movement::Line { path, mm_per_s: 30.0, turns: true };
        assert_eq!(line.seconds(), DOWN_S + 2.0 + UP_S + WAIT_S);
        assert!(line.pose(0.0).lift_mm > HIGH_MM);
        let middle = line.pose(DOWN_S + 1.0);
        assert!((middle.at.x - 30.0).abs() < 0.1 && middle.lift_mm < 0.5 && middle.effort == 1.0);
        assert!(!line.pose(line.seconds() - 0.1).visible);
    }
}
