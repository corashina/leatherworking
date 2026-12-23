//! Shows if a tool hides the work: each tool on its smallest work, in the view of the player.
//! `cargo run -p leather_render --example tools -- [folder] [width] [tool]...`
//! Without the ids of tools, it makes a picture of each tool that the items use.

use std::collections::BTreeMap;
use std::path::Path;

use bench::BenchPlugin;
use bevy::camera::RenderTarget;
use bevy::ecs::entity::Entity;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use bevy::window::{CursorMoved, ExitCondition, WindowEvent};
use bevy::winit::WinitPlugin;
use craft::ecs::{Bench, CraftPlugin};
use craft::robot::{Player, gestures, play_step};
use craft::{Gesture, ItemWork, Target};
use leather_core::Point;
use leather_core::ecs::{BenchCamera, ContractPlugin, SceneReady, to_world};
use leather_data::{catalog, shape::bounds};
use leather_render::LeatherRenderPlugin;

#[derive(Resource, Default)]
struct Saved(usize);

/// The short side of the area or the piece in work, in mm.
fn size(work: &ItemWork) -> f32 {
    let side = |outline: &[Point]| {
        let (low, high) = bounds(outline);
        (high.x - low.x).min(high.y - low.y)
    };
    match work.target() {
        Target::Area { outline, .. } | Target::PressArea { outline, .. } => side(&outline),
        Target::Ground { ground, .. } => side(&ground.outline),
        _ => {
            let job = work.job();
            let piece = work.active_piece().and_then(|id| job.piece(id));
            piece.map_or(f32::MAX, |piece| side(job.cut_outline(piece)))
        }
    }
}

/// The smallest work of each tool.
fn smallest() -> BTreeMap<String, (f32, ItemWork)> {
    let mut found: BTreeMap<String, (f32, ItemWork)> = BTreeMap::new();
    for item in &catalog().items {
        for leather in ["veg_tan", "pull_up"] {
            let Ok(mut work) = ItemWork::start(&item.id, leather, "AB") else { continue };
            while work.step().is_some() {
                if let Some(tool) = work.tool() {
                    let (tool, size) = (tool.to_string(), size(&work));
                    if found.get(&tool).is_none_or(|(old, _)| size < *old) {
                        found.insert(tool, (size, work.clone()));
                    }
                }
                play_step(&mut work, &Player::PERFECT);
                work.apply(Gesture::NextStep).expect("the step is complete");
            }
        }
    }
    found
}

/// Does one third of the work. The result is the next place for the tool.
fn begin(work: &mut ItemWork) -> Point {
    let all = gestures(work, &Player::PERFECT);
    let next = all.len() / 3;
    let place = |gesture: &Gesture| match gesture {
        Gesture::Follow { at }
        | Gesture::Cover { at, .. }
        | Gesture::Press { at, .. }
        | Gesture::Hit { at, .. } => Some(*at),
        _ => None,
    };
    let at = all[next..].iter().find_map(place);
    for gesture in all.into_iter().take(next) {
        work.apply(gesture).expect("the target accepts its gesture");
    }
    work.next_place().map(|next| next.at).or(at).unwrap_or_default()
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [folder, width, tools @ ..] = &args[..] else { panic!("give a folder and a width") };
    let width: u32 = width.parse().expect("the width is a number");
    std::fs::create_dir_all(folder).expect("the folder for the pictures");

    let window =
        WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() };
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(window).disable::<WinitPlugin>())
        .add_plugins((ContractPlugin, CraftPlugin, BenchPlugin, LeatherRenderPlugin))
        .init_resource::<Saved>()
        .add_observer(|_: On<ScreenshotCaptured>, mut saved: ResMut<Saved>| saved.0 += 1);
    let target = app.world_mut().resource_mut::<Assets<Image>>().add(Image::new_target_texture(
        width,
        width * 9 / 16,
        TextureFormat::Rgba8UnormSrgb,
        None,
    ));
    let place = Transform::from_xyz(0.0, 9.0, 6.0).looking_at(Vec3::ZERO, Vec3::Y);
    let camera = (Camera3d::default(), BenchCamera, RenderTarget::Image(target.clone().into()));
    app.world_mut().spawn((camera, place));
    app.finish();
    app.cleanup();

    for (tool, (size, mut work)) in smallest() {
        if !tools.is_empty() && !tools.contains(&tool) {
            continue;
        }
        let at = begin(&mut work);
        let step = work.step().map_or("", |step| step.id.as_str());
        println!("{tool}: {} {step}, {size:.0} mm", work.item());
        let job = work.job();
        let piece = work.active_piece().and_then(|id| job.piece(id));
        let top_mm = piece.map_or(0.0, |piece| job.thickness_mm(piece));
        app.world_mut().insert_resource(Bench(work));
        let frames = |app: &mut App, count: usize| {
            for _ in 0..count {
                app.update();
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        };
        // The camera goes to the work, then the pointer goes to the place.
        frames(&mut app, 40);
        let world = app.world_mut();
        let (camera, transform) = world
            .query_filtered::<(&Camera, &Transform), With<BenchCamera>>()
            .single(world)
            .expect("one camera");
        let position = camera
            .world_to_viewport(&GlobalTransform::from(*transform), to_world(at, top_mm))
            .expect("the place is in front of the camera");
        let moved = CursorMoved { window: Entity::PLACEHOLDER, position, delta: None };
        world.write_message::<WindowEvent>(moved.into());
        frames(&mut app, 30);
        while !app.world().resource::<SceneReady>().0 {
            app.update();
        }
        let path = Path::new(folder).join(format!("{tool}.png"));
        let before = app.world().resource::<Saved>().0;
        app.world_mut().spawn(Screenshot::image(target.clone())).observe(save_to_disk(path));
        while app.world().resource::<Saved>().0 == before {
            app.update();
        }
    }
}
