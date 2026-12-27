//! Sun rays, dust in the sun, the glow of the lamps and the fire, and small things that live: steam,
//! leaves that fall in the garden, butterflies and gold dust above the bench. No other thing needs to
//! know about them.

use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, CompareFunction, Face, RenderPipelineDescriptor, ShaderType,
    SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;
use game_ui::Settings;
use leather_core::ecs::{BenchCamera, WarmUp};

use crate::room::{Bulbs, RoomLight};

/// The direction to the sun. It is the direction of the window light in `leather_render`, and
/// `room.py` has the same numbers.
const SUN: Vec3 = Vec3::new(-8.0, 6.0, -6.5);
const FLOOR: f32 = -86.0;

/// An opening in a wall. The numbers are from `room.py`.
struct Window {
    /// The left low corner on the outer side of the wall, as the sun sees it.
    corner: Vec3,
    along: Vec3,
    inward: Vec3,
    width: f32,
}

const WALL: f32 = 20.0;
const HEIGHT: f32 = 146.0;
const WINDOWS: [Window; 2] = [
    Window {
        corner: Vec3::new(-186.0, 12.0, -250.0),
        along: Vec3::X,
        inward: Vec3::Z,
        width: 164.0,
    },
    Window {
        corner: Vec3::new(-270.0, 12.0, -135.0),
        along: Vec3::Z,
        inward: Vec3::X,
        width: 130.0,
    },
];

impl Window {
    /// The part of the inner opening that the sun gets to.
    fn lit(&self) -> [Vec3; 4] {
        let sun = SUN.normalize();
        let shift = sun * (-WALL / -sun.dot(self.inward)) + self.inward * -WALL;
        let (side, down) = (shift.dot(self.along).abs(), shift.y.abs());
        let start = self.corner + self.inward * WALL;
        [(side, 0.0), (self.width, 0.0), (self.width, HEIGHT - down), (side, HEIGHT - down)]
            .map(|(a, up)| start + self.along * a + Vec3::Y * up)
    }

    /// The space that the sun fills, as 8 corners. The last 4 are far away.
    fn beam(&self) -> [Vec3; 8] {
        let near = self.lit();
        let sun = SUN.normalize();
        let long = (near[2].y - FLOOR) / sun.y;
        let far = near.map(|p| p - sun * long);
        std::array::from_fn(|i| if i < 4 { near[i] } else { far[i - 4] })
    }

    /// True when `p` is in the light, or nearer to it than `space`.
    fn has(&self, p: Vec3, space: f32) -> bool {
        let sun = SUN.normalize();
        let [low, _, high, _] = self.lit();
        let deep = (p - low).dot(self.inward);
        let at = p - low - sun * (deep / sun.dot(self.inward));
        let size = high - low;
        deep > -space
            && (-space..size.dot(self.along) + space).contains(&at.dot(self.along))
            && (-space..size.y + space).contains(&at.y)
    }
}

#[derive(Clone, Copy, Debug, ShaderType)]
struct WindowParams {
    corner: Vec4,
    along: Vec4,
    inward: Vec4,
}

#[derive(Clone, Copy, Debug, ShaderType)]
pub(crate) struct AirParams {
    sun: Vec4,
    windows: [WindowParams; 2],
}

impl AirParams {
    fn new(light: RoomLight) -> Self {
        Self {
            sun: SUN.normalize().extend(light.0),
            windows: WINDOWS.map(|w| WindowParams {
                corner: w.corner.extend(WALL),
                along: w.along.extend(w.width),
                inward: w.inward.extend(HEIGHT),
            }),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub(crate) enum Kind {
    /// The camera sees the rays from the side.
    Rays,
    /// The camera is in the rays, so it sees the far sides only.
    InRays,
    Dust,
    Glow,
    /// Steam, leaves, butterflies and gold dust. See `Alive`.
    Life,
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
#[bind_group_data(Kind)]
pub(crate) struct AirMaterial {
    #[uniform(0)]
    params: AirParams,
    kind: Kind,
}

impl From<&AirMaterial> for Kind {
    fn from(air: &AirMaterial) -> Self {
        air.kind
    }
}

const SHADER: &str = "embedded://workshop/air.wesl";

impl Material for AirMaterial {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        AlphaMode::Add
    }

    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    fn specialize(
        _: &MaterialPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        layout: &MeshVertexBufferLayoutRef,
        key: MaterialPipelineKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let kind = key.bind_group_data;
        let def = match kind {
            Kind::Rays | Kind::InRays => "RAYS",
            Kind::Dust => "DUST",
            Kind::Glow => "GLOW",
            Kind::Life => "LIFE",
        };
        descriptor.vertex.shader_defs.push(def.into());
        if let Some(fragment) = &mut descriptor.fragment {
            fragment.shader_defs.push(def.into());
        }
        descriptor.vertex.buffers = vec![layout.0.get_layout(&[
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            Mesh::ATTRIBUTE_UV_0.at_shader_location(1),
            Mesh::ATTRIBUTE_COLOR.at_shader_location(2),
        ])?];
        descriptor.primitive.cull_mode = match kind {
            Kind::Rays => Some(Face::Back),
            Kind::InRays => Some(Face::Front),
            _ => None,
        };
        if kind == Kind::InRays
            && let Some(depth) = &mut descriptor.depth_stencil
        {
            depth.depth_compare = Some(CompareFunction::Always);
        }
        Ok(())
    }
}

pub(crate) fn add_air(app: &mut App) {
    embedded_asset!(app, "air.wesl");
    app.add_plugins(MaterialPlugin::<AirMaterial>::default());
}

/// The rays of one window. The camera is in them, or not.
#[derive(Component)]
pub(crate) struct Rays {
    window: usize,
    inside: bool,
}

pub(crate) fn spawn(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut airs: ResMut<Assets<AirMaterial>>,
    bulbs: Res<Bulbs>,
) {
    let params = AirParams::new(RoomLight::default());
    let mut paint = |kind| MeshMaterial3d(airs.add(AirMaterial { params, kind }));
    let (outside, inside) = (paint(Kind::Rays), paint(Kind::InRays));
    for (window, w) in WINDOWS.iter().enumerate() {
        let mesh = Mesh3d(meshes.add(beam_mesh(w, window)));
        for (is_inside, paint) in [(false, &outside), (true, &inside)] {
            commands.spawn((
                Rays { window, inside: is_inside },
                mesh.clone(),
                paint.clone(),
                if is_inside { Visibility::Hidden } else { Visibility::Inherited },
                NotShadowCaster,
                NotShadowReceiver,
            ));
        }
    }
    let glow = paint(Kind::Glow);
    commands.insert_resource(GlowPaint(glow.0.clone()));
    let quiet = || (NotShadowCaster, NotShadowReceiver);
    commands.spawn((Dust, Mesh3d(meshes.add(dust_mesh())), paint(Kind::Dust), quiet()));
    commands.spawn((Mesh3d(meshes.add(squares(&glows(&bulbs.0)))), glow, quiet()));
    let life = paint(Kind::Life);
    // The player sees the garden and the kettle later than the first picture.
    let sample = Mesh3d(meshes.add(squares(&[(Vec3::ZERO, Alive::Gold.data(0.5, 0.5, 0.1))])));
    commands.spawn((WarmUp, sample, life.clone(), quiet()));
    for group in alive() {
        commands.spawn((Dust, Mesh3d(meshes.add(squares(&group))), life.clone(), quiet()));
    }
}

pub(crate) fn set_light(light: Res<RoomLight>, mut airs: ResMut<Assets<AirMaterial>>) {
    if light.is_changed() && !light.is_added() {
        for (_, air) in airs.iter_mut() {
            air.params = AirParams::new(*light);
        }
    }
}

#[derive(Component)]
pub(crate) struct Dust;

/// Shows the correct sides of the rays for the place of the camera. A simple room has no rays.
pub(crate) fn enter(
    camera: Query<&Transform, With<BenchCamera>>,
    settings: Option<Res<Settings>>,
    mut rays: Query<(&Rays, &mut Visibility)>,
    mut dust: Query<&mut Visibility, (With<Dust>, Without<Rays>)>,
) {
    let Ok(camera) = camera.single() else { return };
    let simple = settings.is_some_and(|s| s.simple_room);
    let seen = |yes| if yes { Visibility::Inherited } else { Visibility::Hidden };
    for mut visibility in &mut dust {
        visibility.set_if_neq(seen(!simple));
    }
    for (rays, mut visibility) in &mut rays {
        // The first plane of the picture is in front of the camera, so the rays start earlier.
        let is_in = WINDOWS[rays.window].has(camera.translation, 2.0);
        visibility.set_if_neq(seen(!simple && is_in == rays.inside));
    }
}

fn beam_mesh(window: &Window, number: usize) -> Mesh {
    let corners = window.beam();
    let middle = corners.iter().sum::<Vec3>() / 8.0;
    let sides =
        [[0, 1, 2, 3], [4, 5, 6, 7], [0, 1, 5, 4], [1, 2, 6, 5], [2, 3, 7, 6], [3, 0, 4, 7]];
    let order = sides.into_iter().flat_map(|[a, b, c, d]| {
        let [p, q, r] = [a, b, c].map(|i: u32| corners[i as usize]);
        if (q - p).cross(r - p).dot(p - middle) > 0.0 {
            [a, b, c, a, c, d]
        } else {
            [a, c, b, a, d, c]
        }
    });
    mesh(
        corners.map(|p| p.to_array()).to_vec(),
        vec![[0.0; 2]; 8],
        vec![[0.0, 0.0, 0.0, number as f32]; 8],
        order.collect(),
    )
}

/// Random numbers from 0 to 1 that are the same each time.
fn random(seed: &mut u32) -> f32 {
    *seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    (*seed >> 8) as f32 / (1 << 24) as f32
}

fn dust_mesh() -> Mesh {
    const COUNT: usize = 420;
    let mut seed = 11;
    let mut dust = Vec::with_capacity(COUNT);
    for i in 0..COUNT {
        let window = &WINDOWS[i % 2];
        let [a, b, _, d] = window.lit();
        let sun = SUN.normalize();
        let [u, v, far] = [(); 3].map(|()| random(&mut seed));
        let start = a + (b - a) * u + (d - a) * v;
        let long = (start.y - FLOOR) / sun.y;
        let at = start - sun * long * far;
        dust.push((at, [(); 4].map(|()| random(&mut seed))));
    }
    squares(&dust)
}

/// The numbers are in `air.wesl` too.
#[derive(Clone, Copy)]
enum Alive {
    Steam,
    Leaf,
    Butterfly,
    /// Gold dust in the light of the lamp.
    Gold,
}

impl Alive {
    /// The kind, two numbers from 0 to 1 that make each one different, and the size in cm.
    fn data(self, a: f32, b: f32, size: f32) -> [f32; 4] {
        [self as u8 as f32, a, b, size]
    }
}

/// The end of the spout of the kettle on the stove. The numbers are from `room.py`.
const SPOUT: Vec3 = Vec3::new(163.0, 3.0, -138.0);

/// The living things in groups, so that the camera draws only the groups that it sees.
fn alive() -> [Vec<(Vec3, [f32; 4])>; 4] {
    let mut seed = 77;
    let mut random = || random(&mut seed);
    let steam = vec![(SPOUT, Alive::Steam.data(0.3, 0.0, 9.0))];
    let mut leaves = |count: usize, low: Vec3, high: Vec3| -> Vec<_> {
        (0..count)
            .map(|_| {
                let at = low + (high - low) * Vec3::new(random(), random(), random());
                (at, Alive::Leaf.data(random(), random(), 2.6 + 2.2 * random()))
            })
            .collect()
    };
    // The height changes with the time, so only the middle counts here.
    let mut back = leaves(26, Vec3::new(-330.0, 80.0, -470.0), Vec3::new(70.0, 80.0, -275.0));
    let left = leaves(14, Vec3::new(-470.0, 80.0, -190.0), Vec3::new(-290.0, 80.0, 30.0));
    back.extend([
        (Vec3::new(-96.0, 50.0, -276.0), Alive::Butterfly.data(0.1, 0.0, 4.2)),
        (Vec3::new(-60.0, 38.0, -214.0), Alive::Butterfly.data(0.65, 1.0, 3.4)),
    ]);
    let gold = (0..56)
        .map(|_| {
            let at = Vec3::new(random() - 0.5, random(), random() - 0.5);
            let size = 0.05 + 0.13 * random() * random();
            let at = at * Vec3::new(96.0, 30.0, 64.0) + Vec3::Y * 2.5;
            (at, Alive::Gold.data(random(), random(), size))
        })
        .collect();
    [steam, back, left, gold]
}

/// The place, the colour and the size of each glow. The places are from `room.py`.
fn glows(bulbs: &[Vec3]) -> Vec<(Vec3, [f32; 4])> {
    let mut glows = vec![
        // The two lamps, the lamp near the chair, and the fire.
        (Vec3::new(-95.0, 113.0, -155.0), warm(0.42, 34.0)),
        (Vec3::new(75.0, 113.0, -155.0), warm(0.42, 34.0)),
        (Vec3::new(235.0, 56.0, -95.0), warm(0.3, 48.0)),
        (Vec3::new(193.0, -39.0, -122.0), [0.5, 0.17, 0.035, 46.0]),
        // The windows.
        (Vec3::new(-104.0, 88.0, -238.0), [0.34, 0.24, 0.15, 150.0]),
        (Vec3::new(-258.0, 88.0, -70.0), [0.34, 0.24, 0.15, 130.0]),
    ];
    glows.extend(small_glows(bulbs));
    glows
}

fn warm(light: f32, size: f32) -> [f32; 4] {
    [light, light * 0.56, light * 0.22, size]
}

fn small_glows(bulbs: &[Vec3]) -> impl Iterator<Item = (Vec3, [f32; 4])> {
    bulbs.iter().map(|at| (*at, warm(0.42, 7.5)))
}

/// The glow of some more bulbs.
pub(crate) fn glow_mesh(bulbs: &Bulbs) -> Mesh {
    squares(&small_glows(&bulbs.0).collect::<Vec<_>>())
}

/// The material of the glows. The things in the room use it too.
#[derive(Resource)]
pub(crate) struct GlowPaint(pub Handle<AirMaterial>);

fn squares(all: &[(Vec3, [f32; 4])]) -> Mesh {
    const CORNERS: [[f32; 2]; 4] = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];
    let four = |f: &dyn Fn(usize) -> [f32; 3]| -> Vec<[f32; 3]> {
        (0..all.len()).flat_map(|i| [f(i); 4]).collect()
    };
    let order = (0..all.len() as u32).flat_map(|i| [0, 1, 2, 0, 2, 3].map(|k| 4 * i + k));
    mesh(
        four(&|i| all[i].0.to_array()),
        CORNERS.repeat(all.len()),
        all.iter().flat_map(|(_, data)| [*data; 4]).collect(),
        order.collect(),
    )
}

fn mesh(at: Vec<[f32; 3]>, corner: Vec<[f32; 2]>, data: Vec<[f32; 4]>, order: Vec<u32>) -> Mesh {
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, at)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, corner)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, data)
        .with_inserted_indices(Indices::U32(order))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sun_comes_through_each_window() {
        for window in &WINDOWS {
            let middle = window.beam().iter().sum::<Vec3>() / 8.0;
            assert!(window.has(middle, 0.0));
            // The garden and the ceiling have no rays.
            assert!(!window.has(window.corner - window.inward * 10.0, 0.0));
            assert!(!window.has(middle + Vec3::Y * 150.0, 0.0));
        }
    }

    #[test]
    fn the_rays_do_not_touch_the_leather() {
        for window in &WINDOWS {
            for (x, z) in [(0.0, 0.0), (-20.0, 10.0), (20.0, -10.0)] {
                assert!(!window.has(Vec3::new(x, 5.0, z), 0.0));
            }
        }
    }

    #[test]
    fn all_sides_of_a_beam_look_out() {
        let mesh = beam_mesh(&WINDOWS[0], 0);
        let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
        let middle = points.iter().copied().map(Vec3::from).sum::<Vec3>() / 8.0;
        let order: Vec<usize> = mesh.indices().unwrap().iter().collect();
        for side in order.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(points[side[i]]));
            assert!((b - a).cross(c - a).dot(a - middle) > 0.0);
        }
    }
}
