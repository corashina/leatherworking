//! The bench and the light.

use bevy::camera::Hdr;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::{CascadeShadowConfigBuilder, DirectionalLightShadowMap, ShadowFilteringMethod};
use bevy::prelude::*;
use leather_core::ecs::BenchCamera;
use tool_models::Model;

use crate::reflections::reflections;

pub struct ScenePlugin;

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ClearColor(Color::srgb(0.17, 0.135, 0.105)))
            .insert_resource(DirectionalLightShadowMap { size: 4096 })
            .add_systems(Startup, (spawn_light, spawn_table))
            .add_systems(PostStartup, prepare_camera);
    }
}

/// The light from the window. The photo mode changes it.
#[derive(Component)]
pub struct WindowLight;

/// The warm lamp. The photo mode changes it.
#[derive(Component)]
pub struct LampLight;

/// The light is at least this far above the top of the item.
const ABOVE_CM: f32 = 14.0;

/// The place and the light of the lamp for an item with this top.
#[derive(Clone, Copy, Debug)]
pub struct LampPlace {
    pub at: Vec3,
    pub intensity: f32,
    pub range: f32,
}

impl LampPlace {
    pub fn of(light: &SpotLight, place: &Transform) -> Self {
        Self { at: place.translation, intensity: light.intensity, range: light.range }
    }

    /// The distance of the light. 1 is the usual distance. A tall item, for example a bag, needs more.
    pub fn distance(&self, top: f32) -> f32 {
        ((top + ABOVE_CM) / self.at.y).max(1.0)
    }

    /// Moves the light away from a tall item. The leather gets the same light.
    pub fn move_away(&self, top: f32, light: &mut SpotLight, place: &mut Transform) {
        let away = self.distance(top);
        // It looks at the middle of a tall item. A flat item is at 0.
        let middle = Vec3::Y * top / 2.0 * (away - 1.0).min(1.0);
        *place = Transform::from_translation(self.at * away).looking_at(middle, Vec3::Y);
        light.intensity = self.intensity * away * away;
        light.range = self.range * away;
    }
}

/// The top of the bench. It goes down below a stack of pieces.
#[derive(Component)]
pub struct Table;

fn prepare_camera(
    mut commands: Commands,
    cameras: Query<Entity, With<BenchCamera>>,
    mut images: ResMut<Assets<Image>>,
) {
    let light = reflections(&mut images);
    for camera in &cameras {
        commands.entity(camera).insert((
            Hdr,
            Msaa::Sample4,
            Tonemapping::TonyMcMapface,
            ShadowFilteringMethod::Gaussian,
            light.clone(),
        ));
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_light_is_above_a_tall_item() {
        let lamp = LampPlace { at: Vec3::new(19.0, 21.0, 9.0), intensity: 1.0, range: 90.0 };
        assert_eq!(lamp.distance(1.5), 1.0, "a wallet has the usual light");
        assert!(lamp.distance(39.0) * lamp.at.y >= 39.0 + ABOVE_CM - 1e-3);
    }
}
