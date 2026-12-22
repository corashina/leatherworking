//! The bench and the light.

use bevy::asset::RenderAssetUsages;
use bevy::camera::Hdr;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::{
    CascadeShadowConfigBuilder, DirectionalLightShadowMap, GeneratedEnvironmentMapLight,
    ShadowFilteringMethod,
};
use bevy::prelude::*;
use bevy::render::render_resource::{
    Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
};
use leather_core::ecs::{BenchCamera, BenchSet, SceneReady};
use tool_models::Model;

pub struct ScenePlugin;

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ClearColor(Color::srgb(0.17, 0.135, 0.105)))
            .insert_resource(DirectionalLightShadowMap { size: 4096 })
            .add_systems(Startup, (spawn_light, spawn_table))
            .add_systems(PostStartup, prepare_camera)
            .add_systems(Update, keep_reflections.in_set(BenchSet::Draw));
    }
}

/// The light from the window. The photo mode changes it.
#[derive(Component)]
pub struct WindowLight;

/// The warm lamp. The photo mode changes it.
#[derive(Component)]
pub struct LampLight;

/// The top of the bench. It goes down below a stack of pieces.
#[derive(Component)]
pub struct Table;

fn prepare_camera(
    mut commands: Commands,
    cameras: Query<Entity, With<BenchCamera>>,
    mut images: ResMut<Assets<Image>>,
) {
    let room = images.add(room_image());
    for camera in &cameras {
        commands.entity(camera).insert((
            Hdr,
            Msaa::Sample4,
            Tonemapping::TonyMcMapface,
            ShadowFilteringMethod::Gaussian,
            GeneratedEnvironmentMapLight {
                environment_map: room.clone(),
                intensity: 420.0,
                ..default()
            },
        ));
    }
}

/// The room does not change, so Bevy must calculate its reflections only one time, not in each frame.
/// The result stays on the camera.
fn keep_reflections(
    mut commands: Commands,
    ready: Res<SceneReady>,
    cameras: Query<Entity, (With<BenchCamera>, With<GeneratedEnvironmentMapLight>)>,
) {
    if ready.0 {
        for camera in &cameras {
            commands.entity(camera).remove::<GeneratedEnvironmentMapLight>();
        }
    }
}

fn spawn_light(mut commands: Commands) {
    // A low window on the left. Low light shows the grain.
    commands.spawn((
        WindowLight,
        DirectionalLight {
            color: Color::srgb(1.0, 0.965, 0.91),
            illuminance: 4_600.0,
            shadow_maps_enabled: true,
            shadow_depth_bias: 0.01,
            shadow_normal_bias: 0.8,
            ..default()
        },
        CascadeShadowConfigBuilder {
            num_cascades: 2,
            minimum_distance: 0.5,
            first_cascade_far_bound: 9.0,
            maximum_distance: 45.0,
            ..default()
        }
        .build(),
        Transform::from_xyz(-8.0, 6.0, -6.5).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    // A warm lamp on the right. 1 unit is 1 cm here, so the number of lumens is large.
    commands.spawn((
        LampLight,
        SpotLight {
            color: Color::srgb(1.0, 0.74, 0.47),
            intensity: 5_500_000.0,
            range: 90.0,
            radius: 1.5,
            shadow_maps_enabled: true,
            outer_angle: 0.62,
            inner_angle: 0.30,
            ..default()
        },
        Transform::from_xyz(19.0, 21.0, 9.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

fn spawn_table(mut commands: Commands) {
    commands.spawn((Table, Model::Bench));
}

/// A small picture of a room for the reflections: a window, a warm lamp, walls and a floor.
fn room_image() -> Image {
    const SIZE: u32 = 64;
    let window = Vec3::new(-0.78, 0.45, -0.45).normalize();
    let across = window.cross(Vec3::Y).normalize();
    let up = across.cross(window);
    let lamp = Vec3::new(19.0, 21.0, 9.0).normalize();
    let mut data = Vec::with_capacity((SIZE * SIZE * 6 * 8) as usize);
    for face in 0..6 {
        for y in 0..SIZE {
            for x in 0..SIZE {
                let u = (x as f32 + 0.5) / SIZE as f32 * 2.0 - 1.0;
                let v = (y as f32 + 0.5) / SIZE as f32 * 2.0 - 1.0;
                let d = match face {
                    0 => Vec3::new(1.0, -v, -u),
                    1 => Vec3::new(-1.0, -v, u),
                    2 => Vec3::new(u, 1.0, v),
                    3 => Vec3::new(u, -1.0, -v),
                    4 => Vec3::new(u, -v, 1.0),
                    _ => Vec3::new(-u, -v, -1.0),
                }
                .normalize();
                let wall = Vec3::new(0.30, 0.27, 0.235) * (0.75 + 0.35 * d.y);
                let floor = Vec3::new(0.10, 0.065, 0.04);
                let mut light = floor.lerp(wall, ((d.y + 0.15) / 0.3).clamp(0.0, 1.0));
                let facing = d.dot(window);
                if facing > 0.0 {
                    let (a, b) = (d.dot(across) / facing, d.dot(up) / facing);
                    let soft = |v: f32, half: f32| ((half - v.abs()) / 0.08).clamp(0.0, 1.0);
                    // The bar in the middle divides the window.
                    let bar = (a.abs() / 0.05).clamp(0.35, 1.0);
                    light += Vec3::new(7.0, 7.4, 8.0) * soft(a, 0.62) * soft(b, 0.45) * bar;
                }
                light += Vec3::new(9.0, 5.8, 3.0) * ((d.dot(lamp) - 0.95) / 0.03).clamp(0.0, 1.0);
                for value in [light.x, light.y, light.z, 1.0] {
                    data.extend(half(value).to_le_bytes());
                }
            }
        }
    }
    let size = Extent3d { width: SIZE, height: SIZE, depth_or_array_layers: 6 };
    let mut image = Image::new(
        size,
        TextureDimension::D2,
        data,
        TextureFormat::Rgba16Float,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_view_descriptor =
        Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..default() });
    image
}

/// A 16-bit float. Only for normal numbers of 0.0001 to 60000. Smaller numbers become 0.
fn half(value: f32) -> u16 {
    let bits = value.to_bits();
    let exponent = (bits >> 23) as i32 - 127 + 15;
    if exponent <= 0 { 0 } else { ((exponent as u16) << 10) | ((bits >> 13) & 0x3ff) as u16 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn half_floats_are_correct() {
        assert_eq!([0.0, 0.5, 1.0, 1.5, 8.0].map(half), [0, 0x3800, 0x3c00, 0x3e00, 0x4800]);
    }
}
