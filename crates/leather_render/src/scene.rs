//! The bench, the light, the leather and the thread.

use bevy::asset::RenderAssetUsages;
use bevy::camera::Hdr;
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::{
    CascadeShadowConfigBuilder, DirectionalLightShadowMap, GeneratedEnvironmentMapLight,
    NotShadowCaster, ShadowFilteringMethod,
};
use bevy::pbr::ContactShadows;
use bevy::prelude::*;
use bevy::render::render_resource::{
    Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
};
use bevy::render::storage::ShaderBuffer;
use leather_core::ecs::{BenchCamera, BenchSet, MM_TO_WORLD, Work};
use leather_core::{PieceRecord, Step};

use crate::material::*;
use crate::piece_mesh::{cut_band_mesh, piece_mesh};
use crate::thread::{slit_end, stitch_mesh, stitch_place};

/// The waste moves this far from the piece after the cut.
const WASTE_GAP_MM: f32 = 15.0;
/// How fast the waste moves, per second.
const WASTE_SPEED: f32 = 5.0;
/// The thread uses this distance from the centre of a slit.
const SLIT_END_MM: f32 = 0.45;

pub struct ScenePlugin;

impl Plugin for ScenePlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(ClearColor(Color::srgb(0.035, 0.028, 0.022)))
            .insert_resource(DirectionalLightShadowMap { size: 4096 })
            .add_systems(Startup, (spawn_light, spawn_scene))
            .add_systems(PostStartup, prepare_camera)
            .add_systems(
                Update,
                (
                    (draw_leather, draw_cut, draw_marks, draw_stitches)
                        .run_if(resource_exists_and_changed::<Work>),
                    move_waste,
                )
                    .in_set(BenchSet::Draw),
            );
    }
}

#[derive(Component)]
struct Leather;

#[derive(Component)]
struct Waste;

#[derive(Component)]
struct CutBand;

/// One stitch of the record.
#[derive(Component)]
struct StitchDrawing;

#[derive(Resource)]
struct Look {
    leather: Handle<LeatherMaterial>,
    thread: Handle<ThreadMaterial>,
    marks: Handle<ShaderBuffer>,
}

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
            ContactShadows { linear_steps: 12, thickness: 0.06, length: 0.12 },
            GeneratedEnvironmentMapLight {
                environment_map: room.clone(),
                intensity: 420.0,
                ..default()
            },
        ));
    }
}

fn spawn_light(mut commands: Commands) {
    // A low window on the left. Low light shows the grain.
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(1.0, 0.965, 0.91),
            illuminance: 4_600.0,
            shadow_maps_enabled: true,
            contact_shadows_enabled: true,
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

fn spawn_scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    mut leathers: ResMut<Assets<LeatherMaterial>>,
    mut woods: ResMut<Assets<WoodMaterial>>,
    mut threads: ResMut<Assets<ThreadMaterial>>,
    work: Res<Work>,
) {
    let marks = buffers.add(ShaderBuffer::from(marks(&work.0)));
    let look = Look {
        leather: leathers.add(LeatherMaterial {
            base: StandardMaterial::default(),
            extension: LeatherExt {
                params: LeatherParams::undyed(work.0.spec.thickness_mm),
                holes: marks.clone(),
            },
        }),
        thread: threads.add(ThreadMaterial {
            base: StandardMaterial {
                base_color: Color::srgb(0.86, 0.80, 0.68),
                reflectance: 0.45,
                ..default()
            },
            extension: ThreadExt {},
        }),
        marks,
    };
    commands.spawn((Leather, Mesh3d::default(), MeshMaterial3d(look.leather.clone())));
    commands.spawn((
        Waste,
        Visibility::Hidden,
        Mesh3d::default(),
        MeshMaterial3d(look.leather.clone()),
    ));
    commands.spawn((
        CutBand,
        NotShadowCaster,
        Visibility::Hidden,
        Mesh3d::default(),
        MeshMaterial3d(look.leather.clone()),
    ));
    commands.insert_resource(look);
    commands.spawn((
        Mesh3d(meshes.add(Plane3d::default().mesh().size(90.0, 90.0))),
        MeshMaterial3d(woods.add(WoodMaterial::default())),
    ));
}

/// Changes only after the step changed, because the outline is the same during a step.
fn draw_leather(
    work: Res<Work>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut drawn: Local<Option<bool>>,
    mut leather: Single<&mut Mesh3d, (With<Leather>, Without<Waste>)>,
    mut waste: Single<(&mut Mesh3d, &mut Transform, &mut Visibility), With<Waste>>,
) {
    let is_cut = work.0.step != Step::Cut;
    if *drawn == Some(is_cut) {
        return;
    }
    let thickness = work.0.spec.thickness_mm;
    leather.0 = meshes.add(piece_mesh(&work.0.outline_after_cut(), thickness));
    waste.0.0 = meshes.add(piece_mesh(&work.0.waste_after_cut(), thickness));
    *waste.1 = Transform::IDENTITY;
    *waste.2 = if is_cut { Visibility::Inherited } else { Visibility::Hidden };
    *drawn = Some(is_cut);
}

fn draw_cut(
    work: Res<Work>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut band: Single<(&mut Mesh3d, &mut Visibility), With<CutBand>>,
) {
    let visible = work.0.step == Step::Cut && work.0.cut.len() > 1;
    *band.1 = if visible { Visibility::Inherited } else { Visibility::Hidden };
    if visible {
        band.0.0 = meshes.add(cut_band_mesh(&work.0.cut, work.0.spec.thickness_mm));
    }
}

fn draw_marks(work: Res<Work>, look: Res<Look>, mut buffers: ResMut<Assets<ShaderBuffer>>) {
    if let Some(mut buffer) = buffers.get_mut(&look.marks) {
        *buffer = ShaderBuffer::from(marks(&work.0));
    }
}

fn draw_stitches(
    mut commands: Commands,
    work: Res<Work>,
    look: Res<Look>,
    mut meshes: ResMut<Assets<Mesh>>,
    drawn: Query<Entity, With<StitchDrawing>>,
) {
    let mut count = drawn.iter().count();
    // The record only grows. Fewer stitches means a new piece.
    if count > work.0.stitches.len() {
        drawn.iter().for_each(|e| commands.entity(e).despawn());
        count = 0;
    }
    for stitch in &work.0.stitches[count..] {
        let [a, b] = stitch_ends(&work.0, stitch.from, stitch.to);
        commands.spawn((
            StitchDrawing,
            Mesh3d(meshes.add(stitch_mesh(a, b, stitch.tension))),
            MeshMaterial3d(look.thread.clone()),
            stitch_place(work.0.spec.thickness_mm),
        ));
    }
}

fn stitch_ends(record: &PieceRecord, from: usize, to: usize) -> [leather_core::Point; 2] {
    let (a, b) = (record.holes[from], record.holes[to]);
    [
        slit_end(a.at, a.angle_rad, SLIT_END_MM * a.open),
        slit_end(b.at, b.angle_rad, -SLIT_END_MM * b.open),
    ]
}

/// The data for `leather.wesl`. The size is the same for all states of a piece.
fn marks(record: &PieceRecord) -> Vec<[f32; 4]> {
    let mut data = vec![[record.holes.len() as f32, record.stitches.len() as f32, 0.0, 0.0]];
    data.extend(record.holes.iter().map(|h| [h.at.x, h.at.y, h.angle_rad, h.open]));
    data.extend(record.stitches.iter().map(|s| {
        let [a, b] = stitch_ends(record, s.from, s.to);
        [a.x, a.y, b.x, b.y]
    }));
    data.resize(data.len().max(1 + 2 * record.spec.hole_count()), [0.0; 4]);
    data
}

fn move_waste(time: Res<Time>, mut waste: Single<(&mut Transform, &Visibility), With<Waste>>) {
    if *waste.1 == Visibility::Hidden {
        return;
    }
    let target = WASTE_GAP_MM * MM_TO_WORLD;
    let left = target - waste.0.translation.z;
    if left > 1e-4 {
        waste.0.translation.z += left * (1.0 - (-WASTE_SPEED * time.delta_secs()).exp());
    }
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
    use leather_core::PieceSpec;

    #[test]
    fn half_floats_are_correct() {
        assert_eq!([0.0, 0.5, 1.0, 1.5, 8.0].map(half), [0, 0x3800, 0x3c00, 0x3e00, 0x4800]);
    }

    #[test]
    fn the_marks_have_a_fixed_size() {
        let record = PieceRecord::new(PieceSpec::sample());
        assert_eq!(marks(&record).len(), 37);
        assert_eq!(marks(&record)[0], [0.0; 4]);
    }
}
