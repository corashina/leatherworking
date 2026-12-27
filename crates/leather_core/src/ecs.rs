//! The part of the contract that needs no item: the tool, the camera and the order of work.
//! `craft::ecs` has the other part: the messages, and the item on the bench.
//!
//! In each frame, in `Update`:
//! 1. `BenchSet::Input`: `bench` reads the mouse, moves the camera, and writes `ToolPose`.
//! 2. `BenchSet::Record`: `app` puts the actions of the player into the item.
//! 3. `BenchSet::Draw`: `leather_render` draws the item and `ToolPose`.
//!
//! Tests can use `ContractPlugin` with `MinimalPlugins`.
//!
//! World space: 1 unit = 1 cm. The leather lies flat in the x-z plane, with its centre at 0,0.
//! Piece +x is world +x. Piece +y is world -z. The bench top is at height 0.
//! The top of the leather is at the thickness of the piece.

use bevy::camera::visibility::NoFrustumCulling;
use bevy::prelude::*;

use crate::geom::Point;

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

/// Marks the one 3D camera. `app` spawns it in `Startup`, `bench` moves it.
/// `leather_render` adds effects to it in `PostStartup` or later.
#[derive(Component)]
pub struct BenchCamera;

/// The tool in the player's hand. `bench` writes it, `leather_render` draws it.
/// `craft::ecs::HeldTool` tells which tool it is.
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

/// A see-through tool that shows the player what to do. `app` writes it, `leather_render` draws it.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Example {
    /// A tool id of `leather_data`. `None`: there is no tool to draw.
    pub tool: Option<String>,
    pub pose: ToolPose,
}

/// The steel ruler. The tool goes along its edge.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Ruler {
    /// The player uses it. `app` writes it.
    pub on: bool,
    /// Where it lies. `None`: it is not on the leather. `bench` writes it, `leather_render` draws it.
    pub lies: Option<RulerPlace>,
    /// The tool works along it now. `bench` writes it.
    pub guides: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RulerPlace {
    /// The middle of the edge that guides the tool.
    pub at: Point,
    /// The direction of this edge, in radians. The ruler is to the left of it.
    pub angle_rad: f32,
}

/// The ids of the small things that the player earned for the workshop. `app` writes them,
/// `workshop` shows them.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct RoomThings(pub Vec<String>);

/// `leather_render` sets this to true when the scene is on the screen.
/// `app` shows it to tests as `data-ready`.
#[derive(Resource, Default)]
pub struct SceneReady(pub bool);

/// How many things for the scene are not ready, for example the tools of a new item.
/// `leather_render` writes it. `app` covers the window until it is 0.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Preparing(pub usize);

/// A small object with a mesh and a material that the player sees later. `leather_render` draws it
/// behind the first loading screen, and then removes it. So the browser makes the shader program of
/// this material at the start. Without this, the game stops when the material first appears.
#[derive(Component, Clone, Copy, Debug, Default)]
#[require(Transform, Visibility::Hidden, NoFrustumCulling)]
pub struct WarmUp;

/// How strong a moment feels. Most moments are small, so that a large one stays special.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tier {
    /// It comes many times in one minute: a stitch, a weak hit, a coin. No shake that a player sees.
    Small,
    /// A full hit, a finished row, a longer combo. A short shake, and the tool stops for a moment.
    Medium,
    /// A few times in one item: a piece is free, the item is ready, a rare find.
    Large,
}

/// What comes out of the place.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Burst {
    /// Only the shake, the stop and the sound.
    #[default]
    None,
    /// Dust and small pieces, in the colour of the leather on the bench.
    Leather,
    /// Warm sparks and a glow. For rewards, combos and metal.
    Gold,
}

/// A moment that the player must feel. Each crate can send it. `effects` answers with a shake of
/// the picture, a short stop of the tool, small pieces and light. `game_audio` adds the sound.
///
/// It changes only the picture and the sound: no record, no `ToolPose`, no `Time`. The settings of
/// the player make it weaker, so the sender does not read them. Some impacts in one frame are safe:
/// the strongest one wins.
///
/// `impacts.write(Impact::new(Tier::Medium).at(place).burst(Burst::Gold).note(combo));`
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct Impact {
    pub tier: Tier,
    /// The place in world space, see `to_world`. `None`: the centre of the view.
    pub at: Option<Vec3>,
    pub burst: Burst,
    /// A plucked string. 0 is the lowest tone and each number is one tone higher, so a row of
    /// 0, 1, 2 goes up. Above `HIGHEST_NOTE` it stays on the highest tone.
    pub note: Option<u8>,
}

/// The highest tone of `Impact::note`.
pub const HIGHEST_NOTE: u8 = 14;

impl Impact {
    pub fn new(tier: Tier) -> Self {
        Self { tier, at: None, burst: Burst::None, note: None }
    }

    pub fn at(self, place: Vec3) -> Self {
        Self { at: Some(place), ..self }
    }

    pub fn burst(self, burst: Burst) -> Self {
        Self { burst, ..self }
    }

    pub fn note(self, note: u8) -> Self {
        Self { note: Some(note), ..self }
    }
}

/// The systems that send an `Impact` for the work of the player. They run after `BenchSet::Record`
/// and before `BenchSet::Draw`. `game_audio` runs after them, so the sound comes in the same frame.
#[derive(SystemSet, Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub struct ImpactSet;

/// How the tool in the hand moves more than `ToolPose`, only in the picture. `effects` writes it,
/// `leather_render` uses it. The record of the work does not know it.
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct ToolKick {
    /// More height above the leather.
    pub lift_mm: f32,
    /// The top of the tool leans back.
    pub lean_rad: f32,
    /// 1 is the usual length. A shorter tool is a little wider.
    pub length: f32,
    /// The tool stays here for the time of a stop.
    pub stop: Option<ToolPose>,
}

impl Default for ToolKick {
    fn default() -> Self {
        Self { lift_mm: 0.0, lean_rad: 0.0, length: 1.0, stop: None }
    }
}

/// The order of work in `Update`.
#[derive(SystemSet, Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum BenchSet {
    Input,
    Record,
    Draw,
}

/// Adds the shared resources, `Impact` and the order of the sets.
pub struct ContractPlugin;

impl Plugin for ContractPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<ToolPose>()
            .init_resource::<Example>()
            .init_resource::<Ruler>()
            .init_resource::<RoomThings>()
            .init_resource::<SceneReady>()
            .init_resource::<Preparing>()
            .init_resource::<ToolKick>()
            .add_message::<Impact>()
            .configure_sets(
                Update,
                (BenchSet::Input, BenchSet::Record, ImpactSet, BenchSet::Draw).chain(),
            );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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
                (|mut o: ResMut<Order>| o.0.push("input")).in_set(BenchSet::Input),
            );
        app.update();
        assert_eq!(app.world().resource::<Order>().0, ["input", "record", "draw"]);
        assert!(!app.world().resource::<ToolPose>().visible);
        assert!(!app.world().resource::<SceneReady>().0);
        assert!(app.world().contains_resource::<Messages<Impact>>());
    }
}
