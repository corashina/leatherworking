//! A faint ring shows the place of the next hole.

use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use leather_core::ecs::{MM_TO_WORLD, Work, to_world};

use crate::LEATHER_TOP_MM;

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

pub fn move_mark(work: Res<Work>, mark: Single<(&mut Transform, &mut Visibility), With<NextMark>>) {
    let (mut transform, mut visibility) = mark.into_inner();
    let next = work.0.next_hole();
    if let Some(p) = next {
        transform.set_if_neq(Transform::from_translation(to_world(p, LEATHER_TOP_MM + ABOVE_MM)));
    }
    visibility.set_if_neq(if next.is_some() { Visibility::Inherited } else { Visibility::Hidden });
}
