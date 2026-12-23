//! The leather screen: the finished item in the middle of the workshop, on a round walnut board
//! with a brass rim. A flat item leans on a brass stand, so the player sees its front.
//!
//! `app` makes the item and puts it into `StandModel`.

use std::f32::consts::FRAC_PI_2;

use bevy::prelude::*;
use craft::ecs::Bench;
use game_ui::{Place, Screens};
use leather_render::{Drawings, SlowChange};
use tool_models::shape::Shape;
use tool_models::{Surface, ToolMaterial};

use crate::shelf::{LEAN, leans};

/// The finished item for the leather screen, as `leather_render::finished` gives it.
#[derive(Resource, Clone, Debug, Default)]
pub struct StandModel(pub Option<Drawings>);

/// A board that is larger than this does not fit on the bench. Then the item stands on the bench.
const LARGEST_BOARD: f32 = 27.0;

/// The size of the item on its stand, for the camera.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct OnStand(pub Option<(Vec3, Vec3)>);

#[derive(Component)]
pub(crate) struct Stand;

/// What the stand holds. All sizes are in cm, and the item is at its place.
#[derive(Clone, Debug, PartialEq)]
struct Placed {
    item: Drawings,
    bounds: (Vec3, Vec3),
    /// The top of the board, and its radius. `None`: the item is too large.
    board: Option<(f32, f32)>,
    /// The two sides of a flat item in its own space, and its place.
    leans: Option<((Vec3, Vec3), Isometry3d)>,
}

/// The board is thicker below a large item.
fn board_top(radius: f32) -> f32 {
    (radius * 0.11).clamp(0.7, 1.8)
}

fn wire(high: f32) -> f32 {
    (high * 0.014).clamp(0.11, 0.3)
}

fn place(mut item: Drawings) -> Option<Placed> {
    let own = item.bounds()?;
    let size = own.1 - own.0;
    let flat = leans(size);
    let turn = if flat { Quat::from_rotation_x(FRAC_PI_2 - LEAN) } else { Quat::IDENTITY };
    item.move_by(Isometry3d::from_rotation(turn));
    let (low, high) = item.bounds()?;
    let size = high - low;
    let foot = if flat { wire(size.y) * 2.0 } else { 0.0 };
    // The stand goes back by about a third of the height.
    let deep = if flat { size.z.max(size.y * 0.5) } else { size.z };
    let radius = Vec2::new(size.x, deep).length() / 2.0 + 0.7;
    let board = (radius < LARGEST_BOARD).then(|| (board_top(radius), radius));
    let up = foot + board.map_or(0.0, |(top, _)| top);
    let middle = (low + high) / 2.0;
    let to = Vec3::new(-middle.x, up - low.y, -middle.z);
    item.move_by(Isometry3d::from_translation(to));
    let bounds = (low + to, high + to);
    let leans = flat.then(|| (own, Isometry3d::new(to, turn)));
    Some(Placed { item, bounds, board, leans })
}

fn board(top: f32, radius: f32) -> Shape {
    let round = top * 0.3;
    let points = [
        (0.0, 0.0),
        (radius - round, 0.0),
        (radius, round),
        (radius, top - round),
        (radius - round * 0.3, top - round * 0.3),
        (radius - round, top),
        (0.0, top),
    ];
    Shape::lathe(&points.map(Vec2::from), 96)
}

/// A brass band in the side of the board.
fn rim(top: f32, radius: f32) -> Shape {
    let (low, high) = (top * 0.38, top * 0.62);
    let out = radius + 0.05;
    let points = [(radius - 0.1, low), (out, low), (out, high), (radius - 0.1, high)];
    Shape::lathe(&points.map(Vec2::from), 96)
}

/// Two bent wires. Each one holds the lower edge, goes up behind the item, and then down to the
/// board.
fn wires((low, high): (Vec3, Vec3), at: Isometry3d, floor: f32) -> Shape {
    let size = high - low;
    let r = wire(size.z);
    let back = low.y - r;
    let up = high.z - size.z * 0.62;
    let front = high.y + r;
    let middle = (low.x + high.x) / 2.0;
    let side = (size.x * 0.24).max(r * 3.0).min(size.x * 0.4);
    let wire = |x: f32| {
        let holds = [
            Vec3::new(x, front, high.z - (size.z * 0.05).clamp(0.3, 1.0)),
            Vec3::new(x, front, high.z + r),
            Vec3::new(x, back, high.z + r),
            Vec3::new(x, back, up),
        ]
        .map(|p| at * p);
        let end = holds[3];
        let leg = Vec3::new(end.x, floor + r, end.z - (end.y - floor) * 0.42);
        let ball = |p: Vec3| Shape::ball(Vec3::splat(r * 1.7), 16).moved(p.x, p.y, p.z);
        Shape::join([
            Shape::tube(&holds, 14, |_| r),
            Shape::tube(&[end, leg], 14, |_| r),
            ball(holds[0]),
            ball(end),
            ball(leg),
        ])
    };
    let (a, b) = (middle - side, middle + side);
    let bar = [a, b].map(|x| at * Vec3::new(x, back, up));
    Shape::join([wire(a), wire(b), Shape::tube(&bar, 14, |_| r)])
}

/// The way of the new item to the screen.
#[derive(Default)]
pub(crate) struct Way {
    is_open: bool,
    change: Option<SlowChange>,
    /// The item in its own space, to see a change of the leather only.
    size: Option<(Vec3, Vec3)>,
}

#[expect(clippy::too_many_arguments, reason = "the stand needs its own meshes and the item")]
pub(crate) fn show(
    mut commands: Commands,
    screens: Res<Screens>,
    bench: Option<Res<Bench>>,
    model: Res<StandModel>,
    old: Query<Entity, With<Stand>>,
    mut drawings: ResMut<Drawings>,
    mut on_stand: ResMut<OnStand>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut paints: ResMut<Assets<ToolMaterial>>,
    mut way: Local<Way>,
) {
    if screens.place() != Place::Leather || bench.is_some() {
        if std::mem::take(&mut *way).is_open {
            old.iter().for_each(|entity| commands.entity(entity).despawn());
            on_stand.set_if_neq(OnStand(None));
            // The item on the bench draws itself.
            if bench.is_none() {
                *drawings = Drawings::default();
            }
        }
        return;
    }
    if model.is_changed() || !way.is_open {
        way.is_open = true;
        let Some(placed) = model.0.clone().and_then(place) else {
            way.change = None;
            on_stand.set_if_neq(OnStand(None));
            old.iter().for_each(|entity| commands.entity(entity).despawn());
            *drawings = Drawings::default();
            way.size = None;
            return;
        };
        let same = |(a, b): (Vec3, Vec3), (c, d): (Vec3, Vec3)| {
            a.distance(c) < 0.02 && b.distance(d) < 0.02
        };
        // The stand stays when only the leather is new.
        if !way.size.is_some_and(|size| same(size, placed.bounds)) {
            way.size = Some(placed.bounds);
            old.iter().for_each(|entity| commands.entity(entity).despawn());
            build(&mut commands, &placed, &mut meshes, &mut paints);
        }
        on_stand.set_if_neq(OnStand(Some(placed.bounds)));
        way.change = Some(SlowChange::new(placed.item));
    }
    if let Some(change) = &mut way.change
        && change.advance(&mut drawings)
    {
        way.change = None;
    }
}

fn build(
    commands: &mut Commands,
    placed: &Placed,
    meshes: &mut Assets<Mesh>,
    paints: &mut Assets<ToolMaterial>,
) {
    let brass = paints.add(Surface::brass().to_material());
    let mut part = |shape: Shape, paint: &Handle<ToolMaterial>| {
        let mesh = Mesh3d(meshes.add(shape.finish().to_mesh()));
        commands.spawn((Stand, mesh, MeshMaterial3d(paint.clone())));
    };
    let floor = placed.board.map_or(0.0, |(top, _)| top);
    if let Some((top, radius)) = placed.board {
        part(rim(top, radius), &brass);
    }
    if let Some((sides, at)) = placed.leans {
        part(wires(sides, at, floor), &brass);
    }
    if let Some((top, radius)) = placed.board {
        // The light from the window makes the wood pale, so its own colour is dark.
        let (color, line) = (Color::srgb_u8(84, 50, 30), Color::srgb_u8(40, 23, 14));
        let walnut = Surface::walnut().colors(color, line).along(Vec3::X).scale(1.2).gloss(0.12);
        let walnut = paints.add(walnut.to_material());
        let mesh = Mesh3d(meshes.add(board(top, radius).finish().to_mesh()));
        commands.spawn((Stand, mesh, MeshMaterial3d(walnut)));
    }
}

#[cfg(test)]
mod tests {
    use craft::ItemWork;
    use craft::robot::{Player, finish};
    use leather_render::finished;

    use super::*;

    fn made(item: &str) -> Placed {
        let mut work = ItemWork::start(item, "veg_tan", "AB").unwrap();
        finish(&mut work, &Player::PERFECT);
        place(finished(&work).item).unwrap()
    }

    #[test]
    fn a_flat_item_leans_on_the_stand_and_shows_its_front() {
        for item in ["key_fob", "card_holder", "luggage_tag"] {
            let placed = made(item);
            let (low, high) = placed.bounds;
            let (top, radius) = placed.board.unwrap();
            assert!(high.y - low.y > high.z - low.z, "{item}: {low} {high}");
            assert!(low.y > top, "{item} is above the board");
            assert!((low + high).with_y(0.0).length() < 0.1, "{item} is in the middle");
            let wires = wires(placed.leans.unwrap().0, placed.leans.unwrap().1, top).bounds();
            assert!(wires.0.y > top - 0.2, "{item}: {wires:?}");
            for corner in [low, high, wires.0, wires.1] {
                assert!(corner.with_y(0.0).length() < radius + 0.3, "{item}: {corner} {radius}");
            }
        }
    }

    #[test]
    fn a_bag_stands_on_its_bottom() {
        let placed = made("satchel");
        assert!(placed.leans.is_none());
        let floor = placed.board.map_or(0.0, |(top, _)| top);
        assert!((placed.bounds.0.y - floor).abs() < 0.1);
    }
}
