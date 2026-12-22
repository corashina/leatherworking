//! The contract between the crates `app`, `bench` and `leather_render`.
//!
//! In each frame, in `Update`:
//! 1. `BenchSet::Input`: `bench` reads the mouse, moves the camera, writes `ToolPose` and sends `BenchInput`.
//! 2. `BenchSet::Record`: `app` puts each `BenchInput` into `Work`.
//! 3. `BenchSet::Draw`: `leather_render` draws `Work` and `ToolPose`.
//!
//! Tests can use `ContractPlugin` with `MinimalPlugins`. Set `Work` directly to test a later step.
//!
//! World space: 1 unit = 1 cm. The leather lies flat in the x-z plane, with its centre at 0,0.
//! Piece +x is world +x. Piece +y is world -z. The bench top is at height 0.
//! The top of the leather is at `spec.thickness_mm`, which is 2.0 mm for the sample.

use bevy::prelude::*;

use crate::geom::Point;
use crate::record::{BenchEvent, PieceRecord, PieceSpec};

/// World units (cm) in one mm.
pub const MM_TO_WORLD: f32 = 0.1;

/// A place on the piece, `height_mm` above the bench, in world space.
pub fn to_world(p: Point, height_mm: f32) -> Vec3 {
    Vec3::new(p.x, height_mm, -p.y) * MM_TO_WORLD
}

/// The place on the piece below or above a world position. The height is lost.
pub fn from_world(position: Vec3) -> Point {
    Point { x: position.x / MM_TO_WORLD, y: -position.z / MM_TO_WORLD }
}

/// The world rotation for a piece angle, such as `Hole::angle_rad` or `ToolPose::angle_rad`.
/// It turns world +x to the direction of the angle.
pub fn world_rotation(angle_rad: f32) -> Quat {
    Quat::from_rotation_y(angle_rad)
}

/// An action of the player. `bench` sends it, `app` puts it into `Work`.
#[derive(Message, Clone, Debug)]
pub struct BenchInput(pub BenchEvent);

/// The record of the piece on the bench. Only `app` changes it.
/// `is_changed()` is true only after the record really changed, so a mesh can be rebuilt then.
#[derive(Resource)]
pub struct Work(pub PieceRecord);

/// Marks the one 3D camera. `app` spawns it in `Startup`, `bench` moves it.
/// `leather_render` adds effects to it in `PostStartup` or later.
#[derive(Component)]
pub struct BenchCamera;

/// The tool in the player's hand. `bench` writes it, `leather_render` draws it.
/// `Work.0.step` gives the tool: `Cut` is the knife, `Punch` is the chisel, `Stitch` is the needle.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct ToolPose {
    pub visible: bool,
    /// The place of the tool's point.
    pub at: Point,
    /// Direction of the blade's long side: radians, counter-clockwise from +x.
    /// For the chisel, this is the angle of the slit and it includes the slant.
    pub angle_rad: f32,
    /// Height of the tool's point above the top of the leather. Less than 0 is in the leather.
    pub lift_mm: f32,
    /// How hard the player works now. For the chisel, the force. For a stitch, the tension.
    /// 0.0 when the player does not hold the button.
    pub effort: f32,
}

/// `leather_render` sets this to true when the scene is on the screen.
/// `app` shows it to tests as `data-ready`.
#[derive(Resource, Default)]
pub struct SceneReady(pub bool);

/// The order of work in `Update`.
#[derive(SystemSet, Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum BenchSet {
    Input,
    Record,
    Draw,
}

/// Adds the shared resources, the message and the order of the sets. It starts with the sample piece.
pub struct ContractPlugin;

impl Plugin for ContractPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(Work(PieceRecord::new(PieceSpec::sample())))
            .init_resource::<ToolPose>()
            .init_resource::<SceneReady>()
            .add_message::<BenchInput>()
            .configure_sets(Update, (BenchSet::Input, BenchSet::Record, BenchSet::Draw).chain());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{BenchEvent, Step};
    use std::f32::consts::FRAC_PI_2;

    #[test]
    fn to_world_lays_the_piece_flat() {
        assert_eq!(to_world(Point { x: 10.0, y: 20.0 }, 2.0), Vec3::new(1.0, 0.2, -2.0));
    }

    #[test]
    fn from_world_is_the_reverse() {
        let p = Point { x: -12.5, y: 7.25 };
        assert!(from_world(to_world(p, 2.0)).distance(p) < 1e-5);
    }

    #[test]
    fn world_rotation_turns_the_same_way_as_the_piece() {
        // The piece direction +y is the world direction -z.
        let turned = world_rotation(FRAC_PI_2) * Vec3::X;
        assert!(turned.distance(Vec3::NEG_Z) < 1e-6);
        assert!((world_rotation(0.3) * Vec3::Y).distance(Vec3::Y) < 1e-6);
    }

    #[test]
    fn contract_plugin_adds_everything_and_orders_the_sets() {
        #[derive(Resource, Default)]
        struct Order(Vec<&'static str>);
        let mut app = App::new();
        app.add_plugins(ContractPlugin)
            .init_resource::<Order>()
            .add_systems(Update, (|mut o: ResMut<Order>| o.0.push("draw")).in_set(BenchSet::Draw))
            .add_systems(
                Update,
                (|mut o: ResMut<Order>| o.0.push("record")).in_set(BenchSet::Record),
            )
            .add_systems(
                Update,
                (|mut o: ResMut<Order>, mut w: MessageWriter<BenchInput>| {
                    o.0.push("input");
                    w.write(BenchInput(BenchEvent::CutDone));
                })
                .in_set(BenchSet::Input),
            );
        app.update();
        assert_eq!(app.world().resource::<Order>().0, ["input", "record", "draw"]);
        assert_eq!(app.world().resource::<Work>().0.step, Step::Cut);
        assert!(!app.world().resource::<ToolPose>().visible);
        assert!(!app.world().resource::<SceneReady>().0);
    }
}
