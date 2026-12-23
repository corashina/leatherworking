//! Measures the time of one frame, with 0 and with 150 holes and stitches.
//! `cargo run -p leather_render --example frame_time -- [leathers]`
//! `leathers` is a list with commas. Then only these are measured, on a piece without holes.

use std::time::Instant;

use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;
use craft::PieceView;
use craft::ecs::CraftPlugin;
use leather_core::ecs::{BenchCamera, ContractPlugin, SceneReady};
use leather_core::{BenchEvent, PieceRecord, PieceSpec};
use leather_data::catalog;
use leather_render::{Drawings, Extra, LeatherLook, LeatherRenderPlugin, PieceDrawing};

#[derive(Resource, Default)]
struct Saved(usize);

/// Seconds of all processor cores that this program used.
fn cpu() -> f64 {
    let stat = std::fs::read_to_string("/proc/self/stat").unwrap();
    let f: Vec<&str> = stat.rsplit_once(')').unwrap().1.split_whitespace().collect();
    (f[11].parse::<f64>().unwrap() + f[12].parse::<f64>().unwrap()) / 100.0
}

fn wait(app: &mut App, target: &Handle<Image>) {
    let before = app.world().resource::<Saved>().0;
    app.world_mut().spawn(Screenshot::image(target.clone()));
    while app.world().resource::<Saved>().0 == before {
        app.update();
    }
}

fn main() {
    let window =
        WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() };
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(window).disable::<WinitPlugin>())
        .add_plugins((ContractPlugin, CraftPlugin, LeatherRenderPlugin))
        .init_resource::<Saved>()
        .add_observer(|_: On<ScreenshotCaptured>, mut saved: ResMut<Saved>| saved.0 += 1);
    let target = app.world_mut().resource_mut::<Assets<Image>>().add(Image::new_target_texture(
        960,
        540,
        TextureFormat::Rgba8UnormSrgb,
        None,
    ));
    app.world_mut().spawn((
        Camera3d::default(),
        BenchCamera,
        RenderTarget::Image(target.clone().into()),
        Transform::from_xyz(0.0, 6.0, 1.5).looking_at(Vec3::new(0.0, 0.0, 0.2), Vec3::Y),
    ));
    app.finish();
    app.cleanup();
    let leathers = std::env::args().nth(1).unwrap_or_default();
    let leathers = leathers.split(',').filter_map(|id| catalog().leather(id));
    let later = leathers.map(|l| (l.id.as_str(), LeatherLook::for_leather(l), 0));
    let first = [0, 150, 0, 150].map(|count| ("veg_tan", LeatherLook::VEG_TAN, count));
    let later: Vec<_> = later.collect();
    for (name, look, count) in if later.is_empty() { first.to_vec() } else { later } {
        let mut r = PieceRecord::new(PieceSpec::sample());
        r.spec.spacing_mm = leather_core::path_length(&r.spec.stitch_line) / 149.5;
        for p in r.spec.cut_line.clone() {
            r.apply(BenchEvent::CutTo(p)).unwrap();
        }
        r.apply(BenchEvent::CutDone).unwrap();
        for i in 0..count {
            let (at, angle_rad) = (r.spec.hole_target(i), r.spec.hole_target_angle(i));
            r.apply(BenchEvent::Punch { at, angle_rad, force: 1.0 }).unwrap();
        }
        for _ in 1..count {
            r.apply(BenchEvent::Stitch { tension: 1.0 }).unwrap();
        }
        let at = |i: usize| r.holes[i].at;
        let view = PieceView {
            outline: r.outline_after_cut(),
            thickness_mm: 2.0,
            cut_free: true,
            holes: r.holes.clone(),
            stitches: r.stitches.iter().map(|s| (at(s.from), at(s.to), s.tension)).collect(),
            ..default()
        };
        app.world_mut().resource_mut::<Drawings>().pieces = vec![PieceDrawing {
            id: "sample".into(),
            view,
            extra: Extra::default(),
            look,
            place: Isometry3d::IDENTITY,
        }];
        while !app.world().resource::<SceneReady>().0 {
            app.update();
        }
        wait(&mut app, &target);
        wait(&mut app, &target);
        const FRAMES: usize = 5;
        let (wall, used) = (Instant::now(), cpu());
        for _ in 0..FRAMES {
            app.update();
        }
        wait(&mut app, &target);
        let n = FRAMES as f64 + 2.0;
        println!(
            "{name}, {count} holes: about {:.1} ms, processor {:.1} ms",
            wall.elapsed().as_secs_f64() * 1000.0 / n,
            (cpu() - used) * 1000.0 / n
        );
    }
}
