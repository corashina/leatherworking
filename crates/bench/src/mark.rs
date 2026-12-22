//! A faint ring shows the next hole, or the place where a line starts or continues.

use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use craft::ecs::Bench;
use leather_core::ecs::{MM_TO_WORLD, to_world};

const RADIUS_MM: f32 = 1.3;
const LINE_MM: f32 = 0.2;
/// The ring is a little above the leather, so the two do not mix.
const ABOVE_MM: f32 = 0.1;

#[derive(Component)]
pub struct NextMark;

pub fn spawn_mark(
    mut commands: Commands,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
) {
    let mut mark = commands.spawn((NextMark, Transform::default(), Visibility::Hidden));
    // A test without graphics has no meshes.
    let (Some(mut meshes), Some(mut materials)) = (meshes, materials) else { return };
    let ring = Annulus::new((RADIUS_MM - LINE_MM) * MM_TO_WORLD, RADIUS_MM * MM_TO_WORLD);
    let flat = Quat::from_rotation_x(-std::f32::consts::FRAC_PI_2);
    mark.insert((
        Mesh3d(meshes.add(Mesh::from(ring).rotated_by(flat))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgba(1.0, 0.97, 0.9, 0.35),
            alpha_mode: AlphaMode::Blend,
            unlit: true,
            ..default()
        })),
        NotShadowCaster,
        NotShadowReceiver,
    ));
}

pub fn move_mark(
    bench: Option<Res<Bench>>,
    mark: Single<(&mut Transform, &mut Visibility), With<NextMark>>,
) {
    if bench.as_ref().is_some_and(|bench| !bench.is_changed()) {
        return;
    }
    let (mut transform, mut visibility) = mark.into_inner();
    let next = bench.and_then(|bench| {
        let (work, next) = (&bench.0, bench.0.next_place()?);
        let job = work.job();
        let top_mm = job.thickness_mm(job.piece(&next.piece)?);
        Some(to_world(next.at, top_mm + ABOVE_MM))
    });
    if let Some(place) = next {
        transform.set_if_neq(Transform::from_translation(place));
    }
    visibility.set_if_neq(if next.is_some() { Visibility::Inherited } else { Visibility::Hidden });
}
