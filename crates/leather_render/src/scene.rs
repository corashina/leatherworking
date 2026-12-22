//! A simple scene until the real leather is ready: a plate, a plane and one light.

use bevy::prelude::*;
use leather_core::ecs::{MM_TO_WORLD, Work};

pub struct ScenePlugin;

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ClearColor(Color::srgb(0.10, 0.09, 0.08)))
            .add_systems(Startup, spawn_scene);
    }
}

fn spawn_scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    work: Res<Work>,
) {
    let spec = &work.0.spec;
    let size = Rect::from_corners(
        spec.outline.iter().fold(Vec2::MAX, |low, p| low.min(Vec2::new(p.x, p.y))),
        spec.outline.iter().fold(Vec2::MIN, |high, p| high.max(Vec2::new(p.x, p.y))),
    )
    .size()
        * MM_TO_WORLD;
    let thickness = spec.thickness_mm * MM_TO_WORLD;

    commands.spawn((
        Mesh3d(meshes.add(Cuboid::new(size.x, thickness, size.y))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb_u8(201, 160, 118),
            perceptual_roughness: 0.55,
            ..default()
        })),
        Transform::from_xyz(0.0, thickness / 2.0, 0.0),
    ));
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(60.0, 60.0))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.25, 0.17, 0.11),
            perceptual_roughness: 0.8,
            ..default()
        })),
    ));
    commands.spawn((
        DirectionalLight { illuminance: 6_000.0, shadow_maps_enabled: true, ..default() },
        Transform::from_xyz(-6.0, 8.0, -3.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}
