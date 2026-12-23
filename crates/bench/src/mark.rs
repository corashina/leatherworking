//! A faint ring shows the next hole, or the place where a line starts or continues. An arrow shows
//! where the tool goes from there. The player sees both through the tool.

use std::f32::consts::FRAC_PI_2;

use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use craft::Target;
use craft::ecs::Bench;
use leather_core::ecs::{MM_TO_WORLD, WarmUp, to_world, world_rotation};

use crate::goal::CurrentGoal;
use crate::mark::NextMark::Here;
use crate::tool::Hand;

const RADIUS_MM: f32 = 1.3;
/// The ring at the pointer.
const HERE_MM: f32 = 0.8;
const LINE_MM: f32 = 0.2;
/// A dark line around the marks. Without it, a player cannot see them on light leather.
const DARK_MM: f32 = 0.25;
/// From the centre of the ring to the back of the arrow, its length and half its width.
const ARROW_MM: [f32; 3] = [2.2, 2.0, 1.0];
/// In front of a tool that hides the place. This changes the depth of the picture only.
const IN_FRONT: f32 = 1.0e8;
/// The ring is a little above the leather, so the two do not mix.
const ABOVE_MM: f32 = 0.1;

/// The marks at the next place.
#[derive(Component)]
pub enum NextMark {
    Ring,
    Arrow,
    /// A smaller ring at the pointer: the tool can also work here.
    Here,
}

pub fn spawn_marks(
    mut commands: Commands,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let new = |commands: &mut Commands, mark| {
        commands.spawn((mark, Transform::default(), Visibility::Hidden)).id()
    };
    let (ring, arrow) = (new(&mut commands, NextMark::Ring), new(&mut commands, NextMark::Arrow));
    let here = new(&mut commands, NextMark::Here);
    // A test without graphics has no meshes.
    let (Some(mut meshes), Some(mut materials)) = (meshes, materials) else { return };
    let flat = Quat::from_rotation_x(-FRAC_PI_2);
    let annulus = |inner: f32, outer: f32| {
        Mesh::from(Annulus::new(inner * MM_TO_WORLD, outer * MM_TO_WORLD)).rotated_by(flat)
    };
    // The arrow points to +x. `more` makes it larger on all sides.
    let triangle = |more: f32| {
        let [back, length, half] = ARROW_MM;
        let point = |x: f32, y: f32| Vec2::new(x, y) * MM_TO_WORLD;
        let (back, front) = (back - more, back + length + 2.0 * more);
        let half = half + 1.6 * more;
        Mesh::from(Triangle2d::new(point(back, -half), point(front, 0.0), point(back, half)))
            .rotated_by(flat)
    };
    let mut paint = |color: Color, order: f32| {
        materials.add(StandardMaterial {
            base_color: color,
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            depth_bias: IN_FRONT + order,
            ..default()
        })
    };
    let dark = paint(Color::srgba(0.1, 0.07, 0.05, 0.6), 0.0);
    let light = paint(Color::srgba(1.0, 0.97, 0.9, 0.85), 1.0e6);
    let shapes = [
        (ring, annulus(RADIUS_MM - LINE_MM - DARK_MM, RADIUS_MM + DARK_MM), &dark),
        (ring, annulus(RADIUS_MM - LINE_MM, RADIUS_MM), &light),
        (arrow, triangle(DARK_MM), &dark),
        (arrow, triangle(0.0), &light),
        (here, annulus(HERE_MM - LINE_MM - DARK_MM, HERE_MM + DARK_MM), &dark),
        (here, annulus(HERE_MM - LINE_MM, HERE_MM), &light),
    ];
    let sample = Mesh3d(meshes.add(annulus(HERE_MM - LINE_MM, HERE_MM)));
    for paint in [&dark, &light] {
        let sample = (sample.clone(), MeshMaterial3d(paint.clone()));
        commands.spawn((WarmUp, sample, NotShadowCaster, NotShadowReceiver));
    }
    for (mark, mesh, paint) in shapes {
        commands.entity(mark).with_child((
            Mesh3d(meshes.add(mesh)),
            MeshMaterial3d(paint.clone()),
            NotShadowCaster,
            NotShadowReceiver,
        ));
    }
}

pub fn move_marks(
    bench: Option<Res<Bench>>,
    goal: Res<CurrentGoal>,
    hand: Res<Hand>,
    mut marks: Query<(&NextMark, &mut Transform, &mut Visibility)>,
) {
    for (_, mut transform, mut visibility) in marks.iter_mut().filter(|m| matches!(m.0, Here)) {
        let place = hand.here.zip(goal.0.as_ref());
        if let Some((at, goal)) = place {
            let at = to_world(at, goal.top_mm + ABOVE_MM);
            transform.set_if_neq(Transform::from_translation(at));
        }
        let shown = if place.is_some() { Visibility::Inherited } else { Visibility::Hidden };
        visibility.set_if_neq(shown);
    }
    if bench.as_ref().is_some_and(|bench| !bench.is_changed()) {
        return;
    }
    let next = bench.and_then(|bench| {
        let (work, next) = (&bench.0, bench.0.next_place()?);
        let job = work.job();
        let top_mm = job.thickness_mm(job.piece(&next.piece)?);
        // A line goes on in its direction. A thread goes away from its line, to the left.
        let arrow_rad = match work.target() {
            Target::Paths(_) => Some(next.angle_rad),
            Target::Stitches { .. } | Target::Pulls { .. } => Some(next.angle_rad + FRAC_PI_2),
            _ => None,
        };
        Some((to_world(next.at, top_mm + ABOVE_MM), arrow_rad))
    });
    for (mark, mut transform, mut visibility) in marks.iter_mut().filter(|m| !matches!(m.0, Here)) {
        let place = next.and_then(|(place, arrow_rad)| match mark {
            NextMark::Ring | Here => Some(Transform::from_translation(place)),
            NextMark::Arrow => {
                Some(Transform::from_translation(place).with_rotation(world_rotation(arrow_rad?)))
            }
        });
        if let Some(place) = place {
            transform.set_if_neq(place);
        }
        let shown = if place.is_some() { Visibility::Inherited } else { Visibility::Hidden };
        visibility.set_if_neq(shown);
    }
}
