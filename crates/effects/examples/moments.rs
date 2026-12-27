//! Draws the moments after an action of the player, without a window.
//! `cargo run -p effects --example moments -- [folder] [width] item:leather:step:part[:action]...`
//! `part` is the part of the step that is done before, 0 to 1. `action`: `next` (default) does the
//! next gestures until one hit, stitch or 40 mm of a line, `end` does the rest of the step, and
//! `gold` sends a large gold `Impact`.
//! It saves one picture for each time in `TIMES_MS` (default `17,60,150,300,500`).
//! `NEAR=8` is the height of the picture in cm.

use std::path::Path;
use std::time::Duration;

use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use bevy::time::TimeUpdateStrategy;
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;
use craft::ecs::{Bench, CraftInput, CraftOutput, CraftPlugin, HeldTool};
use craft::robot::{Player, gestures, play_step};
use craft::{Gesture, ItemWork};
use effects::EffectsPlugin;
use leather_core::Point;
use leather_core::ecs::{
    BenchCamera, Burst, ContractPlugin, Impact, SceneReady, Tier, ToolPose, to_world,
};
use leather_render::LeatherRenderPlugin;

const FRAME_MS: u64 = 1000 / 60;

#[derive(Resource, Default)]
struct Saved(usize);

fn read_env(name: &str, usual: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| usual.into())
}

/// The work before the action.
fn prepare(item: &str, leather: &str, step: &str, part: f32) -> ItemWork {
    let mut work = ItemWork::start(item, leather, "AB").expect("the item and the leather exist");
    while work.step().expect("the step exists").id != step {
        play_step(&mut work, &Player::PERFECT);
        work.apply(Gesture::NextStep).expect("the step is complete");
    }
    while work.progress() < part {
        for gesture in gestures(&work, &Player::PERFECT) {
            if work.progress() >= part {
                break;
            }
            work.apply(gesture).expect("the target accepts its gesture");
        }
    }
    work
}

fn send(app: &mut App, gesture: Gesture) {
    let world = app.world_mut();
    let result = world.resource_mut::<Bench>().0.apply(gesture.clone());
    let pose = match gesture {
        Gesture::Hit { at, angle_rad, .. } => {
            ToolPose { visible: true, at, angle_rad, lift_mm: -1.0, effort: 0.0 }
        }
        Gesture::Follow { at } | Gesture::Cover { at, .. } | Gesture::Press { at, .. } => {
            ToolPose { visible: true, at, angle_rad: 0.0, lift_mm: 0.0, effort: 0.5 }
        }
        _ => ToolPose { effort: 0.0, ..world.resource::<ToolPose>().clone() },
    };
    world.insert_resource(pose);
    world.write_message(CraftInput(gesture));
    world.write_message(CraftOutput(result));
}

/// The gestures of the action, in one list for each frame.
fn actions(work: &ItemWork, action: &str) -> Vec<Gesture> {
    let all = gestures(work, &Player::PERFECT);
    if action == "end" {
        return all;
    }
    // The robot works the lines from the start, so the done part of them comes first.
    let from = match work.next_place() {
        Some(next) => {
            let near =
                |g: &Gesture| matches!(g, Gesture::Follow { at } if at.distance(next.at) < 2.0);
            all.iter().position(near).unwrap_or(0)
        }
        None => all.len() / 3,
    };
    let is_one = |g: &Gesture| matches!(g, Gesture::Hit { .. } | Gesture::Pull { .. });
    match all.iter().position(is_one) {
        Some(end) => all[..=end].to_vec(),
        None => all.into_iter().skip(from).take(40).collect(),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [folder, width, shots @ ..] = &args[..] else {
        panic!("give a folder, a width and one or more item:leather:step:part");
    };
    let width: u32 = width.parse().expect("the width is a number");
    let times: Vec<u64> = read_env("TIMES_MS", "17,60,150,300,500")
        .split(',')
        .map(|ms| ms.parse().expect("each time is a number"))
        .collect();
    let near: f32 = read_env("NEAR", "8").parse().expect("NEAR is a number");
    std::fs::create_dir_all(folder).expect("the folder for the pictures");

    let window =
        WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() };
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(window).disable::<WinitPlugin>())
        .add_plugins((ContractPlugin, CraftPlugin, LeatherRenderPlugin, EffectsPlugin))
        .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(FRAME_MS)))
        .init_resource::<Saved>()
        .add_observer(|_: On<ScreenshotCaptured>, mut saved: ResMut<Saved>| saved.0 += 1);
    let target = app.world_mut().resource_mut::<Assets<Image>>().add(Image::new_target_texture(
        width,
        width * 9 / 16,
        TextureFormat::Rgba8UnormSrgb,
        None,
    ));
    let camera = app
        .world_mut()
        .spawn((Camera3d::default(), BenchCamera, RenderTarget::Image(target.clone().into())))
        .id();
    app.finish();
    app.cleanup();

    for (number, shot) in shots.iter().enumerate() {
        let words: Vec<&str> = shot.split(':').collect();
        let [item, leather, step, part, action @ ..] = &words[..] else {
            panic!("{shot}: give item:leather:step:part");
        };
        let action = action.first().copied().unwrap_or("next");
        let work = prepare(item, leather, step, part.parse().expect("the part is a number"));
        let list = actions(&work, action);
        let place = |g: &Gesture| match g {
            Gesture::Hit { at, .. } | Gesture::Follow { at } => Some(*at),
            Gesture::Cover { at, .. } | Gesture::Press { at, .. } => Some(*at),
            _ => None,
        };
        let next = work.next_place().map(|next| next.at);
        let at = list.iter().rev().find_map(place).or(next).unwrap_or(Point { x: 0.0, y: 0.0 });
        let focus = to_world(at, 2.0);
        let tool = work.tool().map(Into::into);
        app.world_mut().insert_resource(HeldTool(tool));
        app.world_mut().insert_resource(Bench(work));
        let distance = near / 2.0 / (std::f32::consts::FRAC_PI_8).tan();
        let back = Vec3::new(0.0, 0.98_f32.sin(), 0.98_f32.cos()) * distance;
        *app.world_mut().get_mut::<Transform>(camera).unwrap() =
            Transform::from_translation(focus + back).looking_at(focus, Vec3::Y);
        for _ in 0..600 {
            app.update();
            if app.world().resource::<SceneReady>().0 {
                break;
            }
        }
        for _ in 0..8 {
            app.update();
            std::thread::sleep(Duration::from_millis(20));
        }

        if action == "gold" {
            let gold = Impact::new(Tier::Large).at(focus).burst(Burst::Gold);
            app.world_mut().write_message(gold);
        } else {
            // Only the last gestures need a picture. The others would take minutes.
            const DRAWN: usize = 12;
            let count = list.len();
            for (i, gesture) in list.into_iter().enumerate() {
                if i + DRAWN < count {
                    app.world_mut().resource_mut::<Bench>().0.apply(gesture).ok();
                    continue;
                }
                send(&mut app, gesture);
                if i + 1 < count {
                    app.update();
                }
            }
        }
        // The time stops for each picture, because it needs some frames.
        let mut now = 0;
        for time in &times {
            while now < *time {
                app.update();
                now += FRAME_MS;
            }
            app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
            let name = format!("{number}-{item}-{leather}-{step}-{action}-{time:03}.png");
            let path = Path::new(folder).join(name);
            let before = app.world().resource::<Saved>().0;
            app.world_mut().spawn(Screenshot::image(target.clone())).observe(save_to_disk(path));
            while app.world().resource::<Saved>().0 == before {
                app.update();
            }
            let frame = Duration::from_millis(FRAME_MS);
            app.insert_resource(TimeUpdateStrategy::ManualDuration(frame));
        }
        println!("{shot}");
    }
}
