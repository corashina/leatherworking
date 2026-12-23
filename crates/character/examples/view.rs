//! Shows the character for tests. This is not the screen of the game.
//!
//! `cargo run -p character --example view -- <pictures.json>` writes pictures and stops.
//! The file has a list of {file, look, worn, from, to, size}. `from` and `to` are camera places in cm.
//! `worn` is a list of [item, leather]. `leather+dye=black` also selects a colour.

use std::collections::HashMap;
use std::sync::Arc;

use bevy::camera::RenderTarget;
use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;
use character::worn::{MadeItem, WornItems};
use character::{Character, CharacterPlugin, Look};
use craft::robot::{Player, Style, play_step};
use craft::{Gesture, ItemWork};
use serde::Deserialize;

#[derive(Deserialize, Clone)]
struct Picture {
    file: String,
    #[serde(default)]
    look: Look,
    #[serde(default)]
    worn: Vec<(String, String)>,
    from: [f32; 3],
    to: [f32; 3],
    size: [u32; 2],
    #[serde(default)]
    turn: f32,
}

#[derive(Resource)]
struct Jobs {
    list: Vec<Picture>,
    /// Frames since the last change.
    wait: u32,
    busy: bool,
    target: Handle<Image>,
    made: HashMap<(String, String), Arc<MadeItem>>,
}

/// Not the layer of the bench, so the table is not in the pictures.
const LAYER: RenderLayers = RenderLayers::layer(5);

fn make((item, leather): &(String, String)) -> Arc<MadeItem> {
    let (leather, style) = leather.split_once('+').unwrap_or((leather, ""));
    let style = Style::parse(style).expect("the style is `use=color`");
    let mut work = ItemWork::start(item, leather, "AB").expect("the item and the leather exist");
    while work.step().is_some() {
        style.select(&mut work);
        play_step(&mut work, &Player::PERFECT);
        work.apply(Gesture::NextStep).expect("the step is complete");
    }
    Arc::new(MadeItem::new(&work))
}

fn main() {
    let path = std::env::args().nth(1).expect("give the file with the list of pictures");
    let text = std::fs::read_to_string(path).expect("the file can be read");
    let mut list: Vec<Picture> = serde_json::from_str(&text).expect("the list is correct");
    list.reverse();
    App::new()
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: None,
                    exit_condition: ExitCondition::DontExit,
                    ..default()
                })
                .disable::<WinitPlugin>(),
        )
        .add_plugins(bevy::app::ScheduleRunnerPlugin::default())
        .add_plugins((leather_core::ecs::ContractPlugin, craft::ecs::CraftPlugin))
        .add_plugins((leather_render::LeatherRenderPlugin, CharacterPlugin))
        .insert_resource(ClearColor(Color::srgb(0.32, 0.29, 0.26)))
        .insert_resource(GlobalAmbientLight {
            brightness: 420.0,
            color: Color::srgb(0.86, 0.90, 1.0),
            ..default()
        })
        .insert_resource(Jobs { list, wait: 0, busy: false, target: default(), made: default() })
        .add_systems(Startup, scene)
        .add_systems(Update, work)
        .run();
}

fn scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((Character::default(), LAYER));
    commands.spawn((
        Mesh3d(meshes.add(Cylinder::new(48.0, 3.0))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.36, 0.25, 0.17),
            perceptual_roughness: 0.7,
            ..default()
        })),
        Transform::from_xyz(0.0, -1.5, 0.0),
        LAYER,
    ));
    let light = |illuminance, color, from: Vec3, shadow| {
        (
            DirectionalLight { illuminance, color, shadow_maps_enabled: shadow, ..default() },
            Transform::from_translation(from).looking_at(Vec3::ZERO, Vec3::Y),
            bevy::light::CascadeShadowConfigBuilder {
                maximum_distance: 700.0,
                first_cascade_far_bound: 180.0,
                ..default()
            }
            .build(),
            LAYER,
        )
    };
    commands.spawn(light(7_500.0, Color::srgb(1.0, 0.95, 0.88), Vec3::new(-3.0, 4.0, 5.0), true));
    commands.spawn(light(2_200.0, Color::srgb(0.80, 0.88, 1.0), Vec3::new(5.0, 2.0, 2.0), false));
    commands.spawn(light(3_000.0, Color::srgb(1.0, 0.86, 0.70), Vec3::new(2.0, 4.0, -6.0), false));
}

fn work(
    mut commands: Commands,
    time: Res<Time>,
    mut jobs: ResMut<Jobs>,
    mut images: ResMut<Assets<Image>>,
    mut character: Single<(Entity, &mut Character, &mut Transform)>,
    camera: Query<Entity, With<Camera3d>>,
    mut exit: MessageWriter<AppExit>,
) {
    if jobs.busy {
        return;
    }
    let Some(job) = jobs.list.last().cloned() else {
        exit.write(AppExit::Success);
        return;
    };
    if jobs.wait == 0 {
        character.1.0 = job.look.clone();
        let made = job
            .worn
            .iter()
            .map(|w| jobs.made.entry(w.clone()).or_insert_with(|| make(w)).clone())
            .collect();
        commands.entity(character.0).insert(WornItems(made));
        *character.2 = Transform::from_rotation(Quat::from_rotation_y(job.turn.to_radians()));
        camera.iter().for_each(|c| commands.entity(c).despawn());
        let target = Image::new_target_texture(
            job.size[0],
            job.size[1],
            TextureFormat::Rgba8UnormSrgb,
            None,
        );
        jobs.target = images.add(target);
        commands.spawn((
            Camera3d::default(),
            LAYER,
            RenderTarget::Image(jobs.target.clone().into()),
            Projection::Perspective(PerspectiveProjection {
                fov: 0.42,
                near: 5.0,
                far: 2000.0,
                ..default()
            }),
            Transform::from_translation(job.from.into()).looking_at(job.to.into(), Vec3::Y),
        ));
    }
    if jobs.wait < 11 || time.elapsed_secs() > 6.0 {
        jobs.wait +=
            if time.elapsed_secs() > 6.0 && jobs.wait > 5 { 12 - jobs.wait.min(11) } else { 1 };
    }
    // The shaders and the pose need some frames.
    if jobs.wait == 12 {
        jobs.busy = true;
        commands
            .spawn(Screenshot::image(jobs.target.clone()))
            .observe(save_to_disk(job.file))
            .observe(|_: On<ScreenshotCaptured>, mut jobs: ResMut<Jobs>| {
                jobs.list.pop();
                jobs.wait = 0;
                jobs.busy = false;
            });
    }
}
