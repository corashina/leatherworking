//! Takes close pictures of leathers without a window.
//! `cargo run -p leather_render --example swatches -- [folder] [leathers] [width] [views]`
//! `leathers` and `views` are lists with commas, or `all`: `/tmp/swatches suede_split 1600 near,edge`.
//! Views: `near` is 5 cm wide, `macro` is 2 cm wide, `far` is 50 cm wide, `edge`, `bent`, and
//! `work` with water and dye.

use std::path::Path;
use std::time::Duration;

use bevy::camera::RenderTarget;
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;
use craft::ecs::CraftPlugin;
use craft::{EdgeState, PieceView};
use leather_core::ecs::{BenchCamera, ContractPlugin, SceneReady};
use leather_core::{Hole, Point};
use leather_data::{Edge, Leather, StepKind, catalog};
use leather_render::{Bend, Drawings, Extra, LeatherLook, LeatherRenderPlugin, PieceDrawing};
use tool_models::Model;

#[derive(Resource, Default)]
struct Saved(usize);

/// Name, camera, target.
const VIEWS: [(&str, Vec3, Vec3); 6] = [
    ("near", Vec3::new(0.0, 2.9, 1.9), Vec3::new(0.0, 0.1, 0.0)),
    ("macro", Vec3::new(0.3, 1.15, 0.95), Vec3::new(0.3, 0.1, 0.1)),
    ("edge", Vec3::new(-1.0, 1.0, 4.2), Vec3::new(0.0, 0.05, 2.1)),
    ("bent", Vec3::new(-0.9, 5.6, 5.2), Vec3::new(0.0, 2.7, 0.4)),
    ("work", Vec3::new(0.0, 3.9, 3.3), Vec3::new(0.0, 0.1, 0.4)),
    ("far", Vec3::new(0.0, 48.0, 8.0), Vec3::new(0.0, 0.0, 0.0)),
];

fn p(x: f32, y: f32) -> Point {
    Point { x, y }
}

/// A sheet of 80 x 50 mm in the usual thickness. The `far` view has a large panel.
fn sheet(leather: &Leather, view: &str) -> PieceDrawing {
    let thickness_mm = (leather.thickness_mm[0] + leather.thickness_mm[1]) / 2.0;
    let (w, h) = if view == "far" { (260.0, 180.0) } else { (40.0, 25.0) };
    let mut piece = PieceView {
        outline: vec![p(-w, -h), p(w, -h), p(w, h), p(-w, h)],
        thickness_mm,
        cut_free: true,
        ..default()
    };
    let mut extra = Extra::default();
    let front = |from: f32, to: f32, method: Edge| EdgeState {
        path: vec![p(from, -h), p(to, -h)],
        sanded: 1.0,
        beveled: 0.0,
        finished: if method == Edge::Raw { 0.0 } else { 1.0 },
        method,
        sanded_parts: Vec::new(),
        finished_parts: Vec::new(),
    };
    if view == "edge" {
        // The left half is cut only. The right half has the usual finish.
        piece.edge_finish.push(front(0.0, w, leather.edges[0]));
    }
    if view == "bent" {
        // The line goes from the front to the back. The grain is outside.
        let to_fold = Isometry3d::new(
            Vec3::Y * thickness_mm / 2.0,
            Quat::from_rotation_x(std::f32::consts::PI),
        );
        let radius = 3.0 + 14.0 * leather.firmness;
        extra.form.bend(Bend::new(to_fold, 1.9, radius, thickness_mm, -1.0, None));
    }
    if view == "work" {
        extra.wet = vec![(p(-22.0, 2.0), 13.0)];
        for i in 0..12 {
            let at = p(14.0 + (i % 3) as f32 * 7.0, -8.0 + (i / 3) as f32 * 7.0);
            piece.dabs.push((StepKind::Dye, at, 1.0));
        }
        let hole = |i: usize| p(-34.0 + i as f32 * 4.0, -20.0);
        piece.holes = (0..18).map(|i| Hole { at: hole(i), angle_rad: 0.7, open: 1.0 }).collect();
        piece.stitches = (0..11).map(|i| (hole(i), hole(i + 1), 1.0)).collect();
    }
    PieceDrawing {
        id: format!("{}-{view}", leather.id),
        view: piece,
        extra,
        look: LeatherLook::for_leather(leather),
        // A bent sheet stands on two of its edges.
        place: if view == "bent" {
            Isometry3d::new(Vec3::Y * 3.1, Quat::from_rotation_z(0.95))
        } else {
            Isometry3d::IDENTITY
        },
    }
}

fn plain_table(
    mut commands: Commands,
    benches: Query<(Entity, &Model)>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    for (entity, _) in benches.iter().filter(|(_, model)| **model == Model::Bench) {
        commands.entity(entity).despawn();
    }
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::new(Vec3::Y, Vec2::splat(40.0)))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: Color::srgb(0.30, 0.27, 0.24),
            perceptual_roughness: 0.9,
            ..default()
        })),
    ));
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let folder = args.get(1).map_or("/tmp/swatches", |s| s).to_owned();
    let wanted = |place: usize, name: &str| {
        args.get(place).is_none_or(|list| list == "all" || list.split(',').any(|item| item == name))
    };
    let width: u32 = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(960);
    std::fs::create_dir_all(&folder).expect("the folder for the pictures");

    let window =
        WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() };
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(window).disable::<WinitPlugin>())
        .add_plugins((ContractPlugin, CraftPlugin, LeatherRenderPlugin))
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
    // A plain table instead of the wood bench, so that a picture is ready sooner.
    app.add_systems(PostStartup, plain_table);
    app.finish();
    app.cleanup();

    let mut seen = Vec::new();
    for leather in catalog().leathers.iter().filter(|l| wanted(2, &l.id)) {
        for (view, from, to) in VIEWS {
            if !wanted(4, view) {
                continue;
            }
            let world = app.world_mut();
            world.resource_mut::<Drawings>().pieces = vec![sheet(leather, view)];
            *world.get_mut::<Transform>(camera).unwrap() =
                Transform::from_translation(from).looking_at(to, Vec3::Y);
            for _ in 0..600 {
                app.update();
                if app.world().resource::<SceneReady>().0 {
                    break;
                }
            }
            // The new shapes need some frames, and the first ones also need new shader programs.
            let first = !seen.contains(&view);
            seen.push(view);
            for _ in 0..if first { 14 } else { 3 } {
                app.update();
                std::thread::sleep(Duration::from_millis(20));
            }
            let path = Path::new(&folder).join(format!("{}-{view}.png", leather.id));
            let before = app.world().resource::<Saved>().0;
            app.world_mut().spawn(Screenshot::image(target.clone())).observe(save_to_disk(path));
            while app.world().resource::<Saved>().0 == before {
                app.update();
            }
        }
    }
}
