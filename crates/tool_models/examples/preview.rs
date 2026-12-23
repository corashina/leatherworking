//! Takes pictures of the models without a window.
//!
//! `cargo run -p tool_models --example preview -- mallet craft_knife`
//!
//! Options: `--out <folder>`, `--size <width>x<height>`, `--only <view>,<view>`,
//! `--joints low` or `--joints high` (all moving parts at one end of their range).
//! Views: `rest` (on the bench), `flat` (the same from above), `work` (as in use) and all views of the model.
//! `--cutout`: no bench and no shadow on it. The background is transparent.
//! `all` as the model name takes all tools. `table` puts the tools of stage 1 together on the bench.
//! `later` does this with the tools of the later stages.

use std::f32::consts::PI;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

use bevy::app::ScheduleRunnerPlugin;
use bevy::asset::RenderAssetUsages;
use bevy::camera::{Hdr, RenderTarget};
use bevy::light::{
    CascadeShadowConfigBuilder, GeneratedEnvironmentMapLight, ShadowFilteringMethod,
};
use bevy::prelude::*;
use bevy::render::render_resource::{
    Extent3d, PipelineCache, TextureDimension, TextureFormat, TextureUsages, TextureViewDescriptor,
    TextureViewDimension,
};
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::render::{Render, RenderApp, RenderSystems};
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;
use tool_models::{Model, Surface, ToolJoint, ToolKind, ToolMaterial, ToolModelsPlugin, build};

struct Shot {
    models: Vec<(Model, Transform)>,
    file: PathBuf,
    at: Vec3,
    from: Vec3,
    width: f32,
}

#[derive(Resource)]
struct Plan {
    shots: Vec<Shot>,
    next: usize,
    wait: u32,
    taken: Arc<AtomicU32>,
    size: UVec2,
    cutout: bool,
}

#[derive(Resource)]
struct Target(Handle<Image>);

#[derive(Resource, Clone, Default)]
struct Compiling(Arc<AtomicBool>);

fn main() {
    let mut out = PathBuf::from("test-output/tools");
    let mut size = UVec2::new(1120, 700);
    let mut only: Option<Vec<String>> = None;
    let mut joints = JointEnds::Start;
    let mut models = Vec::new();
    let mut table = false;
    let mut later = false;
    let mut cutout = false;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        let mut value = || args.next().expect("this option needs a value");
        match arg.as_str() {
            "--out" => out = value().into(),
            "--only" => only = Some(value().split(',').map(String::from).collect()),
            "--joints" => {
                joints = match value().as_str() {
                    "low" => JointEnds::Low,
                    "high" => JointEnds::High,
                    other => panic!("use low or high, not {other}"),
                }
            }
            "--size" => {
                let text = value();
                let (w, h) = text.split_once('x').expect("use 1280x800");
                size = UVec2::new(w.parse().unwrap(), h.parse().unwrap());
            }
            "table" => table = true,
            "later" => later = true,
            "--cutout" => cutout = true,
            "all" => models.extend(ToolKind::ALL.map(Model::Tool)),
            id => models.push(Model::from_id(id).unwrap_or_else(|| panic!("no model {id}"))),
        }
    }
    std::fs::create_dir_all(&out).expect("cannot make the output folder");

    let aspect = size.x as f32 / size.y as f32;
    let mut shots = Vec::new();
    for model in models {
        let tool = build(model);
        println!("{}: {} triangles", model.id(), tool.triangle_count());
        let mut add = |name: &str, place: Transform, at: Vec3, from: Vec3, width: f32| {
            if only.as_ref().is_none_or(|o| o.iter().any(|n| n == name)) {
                let file = out.join(format!("{}-{name}.png", model.id()));
                shots.push(Shot { models: vec![(model, place)], file, at, from, width });
            }
        };
        let (low, high) = tool.bounds(tool.lies);
        let half = (high - low) / 2.0;
        let wide = (half.x * 2.1).max(half.z * 2.6 * aspect).max(half.y * 2.7 * aspect);
        let middle = Vec3::new(0.0, half.y, 0.0);
        add("rest", tool.rest(), middle, Vec3::new(-0.25, 1.0, 0.75), wide * 1.1);
        let wide = (half.x * 2.0).max(half.z * 2.0 * aspect) * 1.08;
        add("flat", tool.rest(), middle, Vec3::new(0.0, 1.0, 0.001), wide);
        let (low, high) = tool.bounds(Quat::IDENTITY);
        let work = Transform::from_xyz(0.0, -low.y, 0.0);
        let (half, middle) = ((high - low) / 2.0, (high + low) / 2.0);
        let wide = (half.x.hypot(half.z) * 2.2).max(half.y * 2.3 * aspect);
        add("work", work, middle + work.translation, Vec3::new(0.55, 0.45, 1.0), wide);
        for v in &tool.views {
            add(v.name, work, v.at + work.translation, v.from, v.width);
        }
    }
    if table {
        for (name, at, from, width) in [
            ("table", Vec3::new(0.0, 5.0, -2.0), Vec3::new(-0.1, 0.72, 1.0), 122.0),
            ("table-left", Vec3::new(-29.0, 2.0, 4.0), Vec3::new(-0.3, 0.75, 1.0), 50.0),
            ("table-right", Vec3::new(27.0, 2.0, 6.0), Vec3::new(0.3, 0.75, 1.0), 50.0),
            ("table-mat", Vec3::new(-2.0, 0.5, 9.0), Vec3::new(-0.35, 0.6, 1.0), 36.0),
        ] {
            let file = out.join(format!("{name}.png"));
            shots.push(Shot { models: full_table(), file, at, from, width });
        }
    }
    if later {
        for (name, at, from, width) in [
            ("later", Vec3::new(0.0, 2.0, 0.0), Vec3::new(0.0, 1.0, 0.75), 142.0),
            ("later-left", Vec3::new(-32.0, 1.0, 0.0), Vec3::new(-0.1, 1.0, 0.7), 78.0),
            ("later-right", Vec3::new(32.0, 1.0, 0.0), Vec3::new(0.1, 1.0, 0.7), 78.0),
        ] {
            let file = out.join(format!("{name}.png"));
            shots.push(Shot { models: later_table(), file, at, from, width });
        }
    }
    if shots.is_empty() {
        return;
    }

    let compiling = Compiling::default();
    let mut app = App::new();
    let background = if cutout { Color::NONE } else { Color::srgb(0.17, 0.135, 0.105) };
    app.insert_resource(ClearColor(background))
        .add_plugins(
            DefaultPlugins
                .set(WindowPlugin {
                    primary_window: None,
                    exit_condition: ExitCondition::DontExit,
                    ..default()
                })
                .disable::<WinitPlugin>(),
        )
        .add_plugins(ScheduleRunnerPlugin::default())
        .add_plugins(ToolModelsPlugin)
        .insert_resource(Plan { shots, next: 0, wait: 0, taken: Arc::default(), size, cutout })
        .insert_resource(joints)
        .insert_resource(compiling.clone())
        .add_systems(Startup, studio)
        .add_systems(Update, (move_joints, take_pictures));
    app.sub_app_mut(RenderApp)
        .insert_resource(compiling)
        .add_systems(Render, find_compiling.in_set(RenderSystems::Cleanup));
    app.run();
}

/// All tools on the bench: x and z in cm, the height below the tool, and the turn in degrees.
fn full_table() -> Vec<(Model, Transform)> {
    use ToolKind::*;
    const MAT: f32 = 0.3;
    [
        (CuttingMat, -2.0, 8.0, 0.0, 0.0),
        (SteelRuler, -3.0, 1.5, MAT, 3.0),
        (CraftKnife, -7.0, 9.5, MAT, 24.0),
        (WingDivider, 9.0, 10.5, MAT, -32.0),
        (ScratchAwl, 1.5, 15.5, MAT, 14.0),
        (HarnessNeedles, -15.0, 17.5, MAT, 6.0),
        (StoneSlab, -40.0, -14.0, 0.0, 4.0),
        (SkivingKnife, -39.5, -14.0, 3.35, 28.0),
        (LetterStamps, -19.0, -18.0, 0.0, -4.0),
        (WaterSponge, -31.0, -1.5, 0.0, 20.0),
        (PunchingBoard, 4.0, -19.0, 0.0, -3.0),
        (StitchingChisel4mm, 3.0, -22.0, 1.3, 12.0),
        (RoundHolePunch, 2.0, -18.0, 1.3, 9.0),
        (RivetSetter, 4.0, -14.5, 1.3, 14.0),
        (StitchingPony, 40.0, -19.0, 0.0, -14.0),
        (Mallet, 32.0, 1.0, 0.0, -20.0),
        (WoodBurnisher, 29.0, 10.5, 0.0, 12.0),
        (EdgeBeveler, 46.0, 11.0, 0.0, 16.0),
        (EdgePaintTool, 47.0, 14.5, 0.0, 10.0),
        (SandingStick, 32.0, 17.5, 0.0, 4.0),
        (ThreadScissors, -32.0, 21.0, 0.0, 35.0),
        (GlueBrush, -40.0, 7.0, 0.0, 14.0),
        (WoolDauber, -38.0, 12.0, 0.0, -12.0),
        (BoneFolder, -45.0, 18.5, 0.0, 48.0),
    ]
    .map(|(kind, x, z, y, turn): (_, f32, f32, f32, f32)| {
        let place = Transform::from_xyz(x, y, z)
            .with_rotation(Quat::from_rotation_y(turn.to_radians()))
            * build(Model::Tool(kind)).rest();
        (Model::Tool(kind), place)
    })
    .to_vec()
}

/// The tools of the later stages in rows on the bench. The stitching horse stands on the floor.
fn later_table() -> Vec<(Model, Transform)> {
    const WIDE: f32 = 132.0;
    const GAP: f32 = 1.6;
    let mut tools: Vec<_> = ToolKind::ALL[24..]
        .iter()
        .filter(|k| **k != ToolKind::StitchingHorse)
        .map(|&k| {
            let model = build(Model::Tool(k));
            let (low, high) = model.bounds(model.lies);
            (Model::Tool(k), model.rest(), high - low)
        })
        .collect();
    // Deep tools go to the back. Then no tool hides a small one.
    tools.sort_by(|a, b| b.2.z.total_cmp(&a.2.z));
    let mut rows: Vec<Vec<_>> = Vec::new();
    let mut left = 0.0;
    for tool in tools {
        if left < tool.2.x + GAP {
            rows.push(Vec::new());
            left = WIDE;
        }
        left -= tool.2.x + GAP;
        rows.last_mut().expect("the first tool makes a row").push(tool);
    }
    let deep = |row: &Vec<(Model, Transform, Vec3)>| row.iter().map(|t| t.2.z).fold(0.0, f32::max);
    let mut z = -(rows.iter().map(|r| deep(r) + GAP).sum::<f32>()) / 2.0;
    let mut placed = Vec::new();
    for row in &rows {
        let used: f32 = row.iter().map(|t| t.2.x).sum();
        let gap = (WIDE - used) / row.len() as f32;
        let mut x = -WIDE / 2.0;
        for (model, rest, size) in row {
            let at = Vec3::new(x + (gap + size.x) / 2.0, 0.0, z + deep(row) / 2.0);
            placed.push((*model, Transform::from_translation(at) * *rest));
            x += size.x + gap;
        }
        z += deep(row) + GAP;
    }
    placed
}

/// Where the moving parts are in the picture.
#[derive(Resource, Clone, Copy)]
enum JointEnds {
    Start,
    Low,
    High,
}

fn move_joints(ends: Res<JointEnds>, mut joints: Query<&mut ToolJoint, Added<ToolJoint>>) {
    for mut joint in &mut joints {
        joint.value = match *ends {
            JointEnds::Start => continue,
            JointEnds::Low => joint.range.0,
            JointEnds::High => joint.range.1,
        };
    }
}

fn find_compiling(cache: Res<PipelineCache>, compiling: Res<Compiling>) {
    compiling.0.store(cache.waiting_pipelines().next().is_some(), Ordering::Relaxed);
}

/// A room with one large window, a warm lamp and dark walls.
fn room(direction: Vec3) -> Vec3 {
    let d = direction.normalize();
    let mut light = Vec3::new(0.20, 0.18, 0.16).lerp(Vec3::new(0.42, 0.40, 0.38), d.y * 0.5 + 0.5);
    if d.y < 0.0 {
        light = light.lerp(Vec3::new(0.11, 0.075, 0.05), (-d.y * 3.0).min(1.0));
    }
    let soft = |x: f32, half: f32, edge: f32| 1.0 - ((x.abs() - half) / edge).clamp(0.0, 1.0);
    let window = Vec3::new(-0.75, 0.55, -0.35).normalize();
    let side = window.cross(Vec3::Y).normalize();
    let up = side.cross(window);
    let front = d.dot(window);
    if front > 0.0 {
        let (x, y) = (d.dot(side) / front, d.dot(up) / front);
        let bars = 1.0 - 0.8 * soft(x, 0.02, 0.02).max(soft(y, 0.02, 0.02));
        light += Vec3::new(7.5, 8.2, 9.2) * soft(x, 0.55, 0.06) * soft(y, 0.40, 0.06) * bars;
    }
    let lamp = Vec3::new(0.7, 0.75, 0.3).normalize();
    let near = ((d.dot(lamp) - 0.955) / 0.02).clamp(0.0, 1.0);
    light += Vec3::new(9.0, 6.0, 3.4) * near;
    let card = Vec3::new(0.35, 0.25, 0.9).normalize();
    light + Vec3::splat(0.9) * ((d.dot(card) - 0.86) / 0.08).clamp(0.0, 1.0)
}

fn room_image() -> Image {
    const N: u32 = 256;
    let mut data = Vec::with_capacity((N * N * 6 * 8) as usize);
    for face in 0..6 {
        for y in 0..N {
            for x in 0..N {
                let u = 2.0 * (x as f32 + 0.5) / N as f32 - 1.0;
                let v = 2.0 * (y as f32 + 0.5) / N as f32 - 1.0;
                let d = match face {
                    0 => Vec3::new(1.0, -v, -u),
                    1 => Vec3::new(-1.0, -v, u),
                    2 => Vec3::new(u, 1.0, v),
                    3 => Vec3::new(u, -1.0, -v),
                    4 => Vec3::new(u, -v, 1.0),
                    _ => Vec3::new(-u, -v, -1.0),
                };
                // Cube maps look from inside, so z is the other way.
                let c = room(Vec3::new(d.x, d.y, -d.z));
                for value in [c.x, c.y, c.z, 1.0] {
                    data.extend(half(value).to_le_bytes());
                }
            }
        }
    }
    let mut image = Image::new(
        Extent3d { width: N, height: N, depth_or_array_layers: 6 },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba16Float,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_view_descriptor =
        Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..default() });
    image
}

/// A positive number as a 16 bit float.
fn half(value: f32) -> u16 {
    let bits = value.max(6.2e-5).to_bits();
    ((((bits >> 23) as i32 - 112) as u16) << 10) | ((bits >> 13) & 0x3ff) as u16
}

fn studio(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ToolMaterial>>,
    plan: Res<Plan>,
) {
    let mut target =
        Image::new_target_texture(plan.size.x, plan.size.y, TextureFormat::Rgba8UnormSrgb, None);
    target.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    let target = images.add(target);
    commands.insert_resource(Target(target.clone()));
    commands.spawn((
        Camera3d::default(),
        RenderTarget::Image(target.into()),
        Projection::Perspective(PerspectiveProjection { fov: FOV, near: 0.5, ..default() }),
        Hdr,
        Msaa::Sample4,
        ShadowFilteringMethod::Gaussian,
        GeneratedEnvironmentMapLight {
            environment_map: images.add(room_image()),
            intensity: 420.0,
            ..default()
        },
    ));
    commands.spawn((
        DirectionalLight {
            illuminance: 4_600.0,
            color: Color::srgb(1.0, 0.965, 0.91),
            shadow_maps_enabled: true,
            shadow_depth_bias: 0.01,
            shadow_normal_bias: 0.8,
            ..default()
        },
        Transform::from_xyz(-8.0, 6.0, -6.5).looking_at(Vec3::ZERO, Vec3::Y),
        Sun,
    ));
    // The warm lamp. It moves with the picture, so large and small tools get the same light.
    commands.spawn((
        DirectionalLight { illuminance: 1_900.0, color: Color::srgb(1.0, 0.74, 0.47), ..default() },
        Transform::from_xyz(19.0, 21.0, 9.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    if plan.shots.iter().all(|s| s.models[0].0 != Model::Bench) {
        commands.spawn((Model::Bench, Backdrop));
    }
    commands.spawn((
        Floor,
        Mesh3d(meshes.add(Plane3d::default().mesh().size(900.0, 900.0))),
        MeshMaterial3d(
            materials
                .add(Surface::plastic(Color::srgb(0.23, 0.20, 0.17)).roughness(0.9).to_material()),
        ),
    ));
}

/// The bench below the tools.
#[derive(Component)]
struct Backdrop;

/// The floor below a thing that does not stand on the bench.
#[derive(Component)]
struct Floor;

const FOV: f32 = 26.0 / 180.0 * PI;

#[derive(Component)]
struct Sun;

#[expect(clippy::too_many_arguments, reason = "each one is a different resource")]
fn take_pictures(
    mut commands: Commands,
    mut plan: ResMut<Plan>,
    target: Res<Target>,
    compiling: Res<Compiling>,
    models: Query<Entity, (With<Model>, Without<Backdrop>)>,
    mut camera: Single<&mut Transform, With<Camera3d>>,
    sun: Single<Entity, With<Sun>>,
    mut backdrop: Query<&mut Visibility, With<Backdrop>>,
    mut floor: Single<&mut Visibility, (With<Floor>, Without<Backdrop>)>,
    mut exit: MessageWriter<AppExit>,
) {
    if plan.next > 0 && plan.wait == 0 && plan.taken.load(Ordering::Relaxed) < plan.next as u32 {
        return;
    }
    let plan = &mut *plan;
    let Some(shot) = plan.shots.get(plan.next) else {
        exit.write(AppExit::Success);
        return;
    };
    if plan.wait == 0 {
        for entity in &models {
            commands.entity(entity).despawn();
        }
        commands.spawn_batch(shot.models.clone());
        let aspect = plan.size.x as f32 / plan.size.y as f32;
        let distance = shot.width / aspect / 2.0 / (FOV / 2.0).tan();
        let eye = shot.at + shot.from.normalize() * distance;
        **camera = Transform::from_translation(eye).looking_at(shot.at, Vec3::Y);
        // From below the top of the bench, the bench hides the tool.
        let see = |yes| if yes { Visibility::Inherited } else { Visibility::Hidden };
        let on_floor =
            [Model::Bench, Model::Tool(ToolKind::StitchingHorse)].contains(&shot.models[0].0);
        for mut seen in &mut backdrop {
            *seen = see(eye.y > 0.0 && !on_floor && !plan.cutout);
        }
        **floor = see(on_floor && !plan.cutout);
        commands.entity(*sun).insert(
            CascadeShadowConfigBuilder {
                num_cascades: 2,
                minimum_distance: distance * 0.3,
                maximum_distance: distance * 1.8 + 5.0,
                first_cascade_far_bound: distance * 1.05,
                ..default()
            }
            .build(),
        );
        plan.wait = 1;
        return;
    }
    // The first frames make the shader programs and the soft room light.
    // The plugin makes one new model in each frame.
    let enough = if plan.next == 0 { 12 + shot.models.len() as u32 } else { 4 };
    plan.wait += 1;
    if plan.wait < enough || compiling.0.load(Ordering::Relaxed) {
        return;
    }
    let (file, taken, cutout) = (shot.file.clone(), plan.taken.clone(), plan.cutout);
    commands.spawn(Screenshot::image(target.0.clone())).observe(
        move |captured: On<ScreenshotCaptured>| {
            match captured.image.clone().try_into_dynamic() {
                Ok(image) => {
                    let saved = if cutout {
                        image.to_rgba8().save(&file)
                    } else {
                        image.to_rgb8().save(&file)
                    };
                    match saved {
                        Ok(()) => println!("{}", file.display()),
                        Err(error) => eprintln!("cannot save {}: {error}", file.display()),
                    }
                }
                Err(error) => eprintln!("cannot read the picture: {error}"),
            }
            taken.fetch_add(1, Ordering::Relaxed);
        },
    );
    plan.next += 1;
    plan.wait = 0;
}
