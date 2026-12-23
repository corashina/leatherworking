//! The things that the player gets with stars, for example a plant or a record player.
//!
//! `tools/room3d/things.py` makes the files. `RoomThings` tells which things the player has.
//! A thing costs nothing before the player has it.

use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use leather_core::ecs::RoomThings;

use crate::air::{GlowPaint, glow_mesh};
use crate::room::{Bulbs, RoomPaint, read_mesh};

struct Thing {
    id: &'static str,
    mesh: &'static [u8],
    /// The shadow and the light on the surface below the thing.
    patch: Option<&'static [u8]>,
}

macro_rules! file {
    ($id:literal, $end:literal) => {
        include_bytes!(concat!("../assets/things/", $id, $end))
    };
}

macro_rules! thing {
    ($id:literal) => {
        Thing { id: $id, mesh: file!($id, ".mesh"), patch: Some(file!($id, ".patch")) }
    };
    ($id:literal, no patch) => {
        Thing { id: $id, mesh: file!($id, ".mesh"), patch: None }
    };
}

const THINGS: [Thing; 10] = [
    thing!("small_plant"),
    thing!("mug"),
    thing!("brass_lamp"),
    thing!("record_player"),
    thing!("teapot"),
    thing!("wall_picture"),
    thing!("wall_clock"),
    thing!("small_lights"),
    thing!("flowers", no patch),
    thing!("golden_star", no patch),
];

/// The ids that `RoomThings` can hold.
pub fn thing_ids() -> impl Iterator<Item = &'static str> {
    THINGS.iter().map(|thing| thing.id)
}

/// The first shadow or reflection of a thing in the room.
pub(crate) fn patch_sample() -> Option<Mesh> {
    THINGS.iter().find_map(|thing| thing.patch).map(read_mesh)
}

/// The number of the thing in `THINGS`.
#[derive(Component)]
pub(crate) struct ThingNumber(usize);

/// Makes the things that the player has, and removes the others.
pub(crate) fn show(
    mut commands: Commands,
    has: Res<RoomThings>,
    shown: Query<(Entity, &ThingNumber)>,
    mut meshes: ResMut<Assets<Mesh>>,
    room: Res<RoomPaint>,
    glow: Res<GlowPaint>,
) {
    if !has.is_changed() {
        return;
    }
    for (number, thing) in THINGS.iter().enumerate() {
        let wanted = has.0.iter().any(|id| id == thing.id);
        let now = shown.iter().find(|(_, n)| n.0 == number);
        match (wanted, now) {
            (false, Some((entity, _))) => commands.entity(entity).despawn(),
            (true, None) => {
                let mesh = read_mesh(thing.mesh);
                let bulbs = Bulbs::find(&mesh);
                let quiet = || (NotShadowCaster, NotShadowReceiver);
                let mut entity = commands.spawn((
                    ThingNumber(number),
                    Mesh3d(meshes.add(mesh)),
                    MeshMaterial3d(room.solid.clone()),
                    quiet(),
                ));
                entity.with_children(|parts| {
                    if let Some(patch) = thing.patch {
                        let mesh = Mesh3d(meshes.add(read_mesh(patch)));
                        parts.spawn((mesh, MeshMaterial3d(room.patch.clone()), quiet()));
                    }
                    if !bulbs.0.is_empty() {
                        let mesh = Mesh3d(meshes.add(glow_mesh(&bulbs)));
                        parts.spawn((mesh, MeshMaterial3d(glow.0.clone()), quiet()));
                    }
                });
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn points(file: &[u8]) -> Vec<Vec3> {
        let mesh = read_mesh(file);
        let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
        points.iter().copied().map(Vec3::from).collect()
    }

    #[test]
    fn each_thing_is_in_the_room_and_not_on_the_bench() {
        for thing in &THINGS {
            for p in
                points(thing.mesh).into_iter().chain(thing.patch.map(points).unwrap_or_default())
            {
                let in_room = (-255.0..=262.0).contains(&p.x)
                    && (-87.0..=197.0).contains(&p.y)
                    && (-256.0..=315.0).contains(&p.z);
                assert!(in_room, "{}: {p}", thing.id);
                assert!(p.x.abs() > 90.0 || p.z.abs() > 60.0, "{}: {p}", thing.id);
            }
        }
    }

    #[test]
    fn only_the_lamps_have_bulbs() {
        for thing in &THINGS {
            let bulbs = Bulbs::find(&read_mesh(thing.mesh)).0.len();
            let expected = match thing.id {
                "brass_lamp" => 1,
                "small_lights" => 40,
                _ => 0,
            };
            assert_eq!(bulbs, expected, "{}", thing.id);
        }
    }

    #[test]
    fn the_room_shows_the_things_that_the_player_has() {
        let mut app = App::new();
        app.init_resource::<RoomThings>()
            .init_resource::<Assets<Mesh>>()
            .insert_resource(RoomPaint { solid: default(), patch: default() })
            .insert_resource(GlowPaint(default()))
            .add_systems(Update, show);
        let mut shown = |ids: &[&str]| {
            app.world_mut().resource_mut::<RoomThings>().0 =
                ids.iter().map(|id| (*id).into()).collect();
            app.update();
            let world = app.world_mut();
            let mut found: Vec<_> =
                world.query::<&ThingNumber>().iter(world).map(|n| THINGS[n.0].id).collect();
            found.sort_unstable();
            found
        };
        assert!(shown(&[]).is_empty());
        assert_eq!(shown(&["mug", "not a thing"]), ["mug"]);
        assert_eq!(shown(&["mug", "brass_lamp"]), ["brass_lamp", "mug"]);
        assert_eq!(shown(&["brass_lamp"]), ["brass_lamp"]);
    }
}
