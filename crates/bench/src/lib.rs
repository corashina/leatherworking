//! Turns mouse and keyboard input into gestures, and moves the camera.
//!
//! The left button uses the tool. How it works depends on `craft::Target`:
//! - Layout: drag a pattern. The wheel or R turns it.
//! - Paths: hold and move along the line. It can start at any place, in the two directions.
//! - Hits: hold and release. A longer hold gives more force. Q and E turn the tool.
//! - Stitches and Pulls: hold at a hole or a place, pull away from the line, release.
//! - Edge and Area: hold and rub.
//! - PressArea: hold until the pressure is high, then move over the surface.
//! - Press: hold on the fold line until the pressure is high, then move along it.
//!
//! With `leather_core::ecs::Ruler`, the tool stays on the straight parts of a line or a row of holes.
//! See `ruler.rs`.
//!
//! Enter goes to the next step. F finishes the row.
//!
//! The view (see `camera.rs`):
//! - W, A, S, D or the arrow keys move it. With Shift, they turn it.
//! - The middle button moves it. The left button does the same away from the work.
//! - The right button turns it. The wheel or + and - zoom.
//! - A new view shows the work in the free part of the window, `game_ui::FreeSpace`.
//! - Space goes back to the work. C changes between the full piece and the close-up.

mod camera;
mod easy;
mod follow;
mod goal;
mod hit;
mod mark;
mod place;
mod pull;
mod rub;
mod ruler;
mod tool;

use bevy::prelude::*;
use bevy::window::WindowEvent;
use craft::ecs::QuickFinish;
use game_ui::screen::Screens;
use game_ui::{FreeSpace, MouseOnUi, Settings};
use leather_core::Point;
use leather_core::ecs::{BenchSet, MM_TO_WORLD, from_world};

pub use pull::stitch_tension;

/// Needs `leather_core::ecs::ContractPlugin` and `craft::ecs::CraftPlugin`.
/// It does nothing when `craft::ecs::Bench` does not exist.
pub struct BenchPlugin;

impl Plugin for BenchPlugin {
    fn build(&self, app: &mut App) {
        // These two are already there in the game, but not in a test with `MinimalPlugins`.
        app.add_message::<WindowEvent>()
            .init_resource::<ButtonInput<KeyCode>>()
            .init_resource::<tool::Hand>()
            .init_resource::<goal::CurrentGoal>()
            .add_systems(Startup, mark::spawn_marks)
            .add_systems(
                Update,
                (goal::read_goal, camera::move_camera, tool::use_tool)
                    .chain()
                    .in_set(BenchSet::Input),
            )
            .add_systems(Update, mark::move_marks.in_set(BenchSet::Draw));
    }
}

/// The place where a ray meets the top of the leather. The place can be outside the piece.
pub fn pointer_on_leather(ray: Ray3d, top_mm: f32) -> Option<Point> {
    let distance = (top_mm * MM_TO_WORLD - ray.origin.y) / ray.direction.y;
    let point = from_world(ray.origin + *ray.direction * distance);
    (distance >= 0.0 && point.is_finite()).then_some(point)
}

/// The place on the leather at a screen position. The position can be outside the window.
fn screen_to_leather(
    camera: &Camera,
    transform: &Transform,
    position: Vec2,
    top_mm: f32,
) -> Option<Point> {
    camera
        .viewport_to_world(&GlobalTransform::from(*transform), position)
        .ok()
        .and_then(|ray| pointer_on_leather(ray, top_mm))
}

/// The part of a movement to do in this frame. The result does not depend on the frame rate.
fn ease(rate: f32, seconds: f32) -> f32 {
    1.0 - (-rate * seconds).exp()
}

/// What the screens permit. A test can work without them.
#[derive(bevy::ecs::system::SystemParam)]
struct Ui<'w> {
    screens: Option<Res<'w, Screens>>,
    mouse: Option<Res<'w, MouseOnUi>>,
    settings: Option<Res<'w, Settings>>,
    free: Option<Res<'w, FreeSpace>>,
    quick: Option<Res<'w, QuickFinish>>,
}

impl Ui<'_> {
    /// The player waits while the game finishes a step.
    fn bench_is_active(&self) -> bool {
        let is_quick = self.quick.as_ref().is_some_and(|quick| quick.on);
        !is_quick && self.screens.as_ref().is_none_or(|s| s.bench_is_active())
    }

    /// The setting `Easy mouse`.
    fn is_easy(&self) -> bool {
        self.settings.as_ref().is_some_and(|s| s.easy_mouse)
    }

    /// The setting `Less movement`.
    fn is_still(&self) -> bool {
        self.settings.as_ref().is_some_and(|s| s.less_motion)
    }

    /// True when a new press or the wheel is for the bench.
    fn takes_mouse(&self) -> bool {
        self.bench_is_active() && !self.mouse.as_ref().is_some_and(|m| m.0)
    }
}

#[cfg(test)]
mod tests;
