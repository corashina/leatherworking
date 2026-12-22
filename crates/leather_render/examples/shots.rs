//! Draws each state of the sample without a window and saves pictures.
//! `cargo run -p leather_render --example shots -- [folder] [states] [width] [views]`
//! `states` and `views` are lists with commas, or `all`: `/tmp/shots whole,stitched 1600 near,low`.

use std::path::Path;

use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;
use leather_core::ecs::{BenchCamera, ContractPlugin, SceneReady, ToolPose, Work};
use leather_core::{BenchEvent, PieceRecord, PieceSpec, Point, angle_along};
use leather_render::LeatherRenderPlugin;

#[derive(Resource, Default)]
struct Saved(usize);

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let folder = args.get(1).map_or("/tmp/shots", |s| s).to_owned();
    let wanted = |place: usize, name: &str| {
        args.get(place)
            .is_none_or(|list| list == "all" || list.split(',').any(|item| item == name))
    };
    let width: u32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(960);
    std::fs::create_dir_all(&folder).expect("the folder for the pictures");

    let window =
        WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() };
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(window).disable::<WinitPlugin>())
        .add_plugins((ContractPlugin, LeatherRenderPlugin))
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

    for state in ["whole", "cutting", "cut", "punched", "stitched"] {
        if !wanted(2, state) {
            continue;
        }
        let (record, pose) = prepare(state);
        app.world_mut().resource_mut::<Work>().0 = record;
        *app.world_mut().resource_mut::<ToolPose>() = pose;
        let near =
            if state == "whole" { Vec3::new(1.0, 0.2, 0.6) } else { Vec3::new(0.0, 0.2, 1.7) };
        for (view, from, to) in [
            ("full", Vec3::new(0.0, 9.0, 6.0), Vec3::ZERO),
            ("near", near + Vec3::new(0.0, 3.0, 2.0), near),
            ("low", Vec3::new(-2.6, 1.0, 4.6), Vec3::new(-0.4, 0.15, 1.4)),
        ] {
            if !wanted(4, view) {
                continue;
            }
            *app.world_mut().get_mut::<Transform>(camera).unwrap() =
                Transform::from_translation(from).looking_at(to, Vec3::Y);
            for _ in 0..600 {
                app.update();
                if app.world().resource::<SceneReady>().0 {
                    break;
                }
            }
            // The waste needs time to move.
            for _ in 0..4 {
                app.update();
                std::thread::sleep(std::time::Duration::from_millis(150));
            }
            let path = Path::new(&folder).join(format!("{state}-{view}.png"));
            let before = app.world().resource::<Saved>().0;
            app.world_mut().spawn(Screenshot::image(target.clone())).observe(save_to_disk(path));
            while app.world().resource::<Saved>().0 == before {
                app.update();
            }
        }
    }
}

fn prepare(state: &str) -> (PieceRecord, ToolPose) {
    let mut r = PieceRecord::new(PieceSpec::sample());
    let mut pose = ToolPose::default();
    if state == "whole" {
        return (r, pose);
    }
    let line = r.spec.cut_line.clone();
    let wave = |p: &Point| Point { x: p.x, y: p.y + 0.25 * (p.x * 0.21).sin() };
    let count = if state == "cutting" { 48 } else { line.len() };
    for p in &line[..count] {
        r.apply(BenchEvent::CutTo(wave(p))).unwrap();
    }
    if state == "cutting" {
        let angle_rad = angle_along(&line, 47.0);
        let at = *r.cut.last().unwrap();
        pose = ToolPose { visible: true, at, angle_rad, lift_mm: -1.8, effort: 1.0 };
        return (r, pose);
    }
    r.apply(BenchEvent::CutDone).unwrap();
    let holes = match state {
        "cut" => 0,
        "punched" => 11,
        _ => r.spec.hole_count(),
    };
    for i in 0..holes {
        let force = if i == 7 { 0.35 } else { 1.0 };
        let (at, angle_rad) = (r.spec.hole_target(i), r.spec.hole_target_angle(i));
        r.apply(BenchEvent::Punch { at, angle_rad, force }).unwrap();
    }
    if state == "punched" {
        let at = r.next_hole().unwrap();
        let angle_rad = r.next_hole_angle();
        pose = ToolPose { visible: true, at, angle_rad, lift_mm: 1.5, effort: 0.0 };
    }
    if state == "stitched" {
        for i in 0..12 {
            r.apply(BenchEvent::Stitch { tension: if i == 7 { 0.35 } else { 1.0 } }).unwrap();
        }
    }
    (r, pose)
}
