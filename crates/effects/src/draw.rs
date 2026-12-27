//! Two meshes: one for all pieces, and one for all soft and bright bits. Each has a constant size,
//! and unused parts have no area. So a burst makes no new objects, and an empty bench costs nothing.

use std::f32::consts::{FRAC_PI_2, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::NoFrustumCulling;
use bevy::image::Image;
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues as Values};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, Face, TextureDimension, TextureFormat};
use leather_core::ecs::{BenchCamera, WarmUp};

use crate::bits::{Bit, Bits, Kind, MOST_LIGHTS, MOST_PIECES};

/// A piece is a six-sided plate that can bend.
const SIDES: usize = 6;

#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum Sheet {
    Pieces,
    Lights,
}

/// The pictures of the lights, side by side.
const TILES: usize = 3;
const TILE: usize = 64;

#[derive(Clone, Copy)]
enum Tile {
    Soft,
    Circle,
    Disc,
}

/// All values are for premultiplied colours: with alpha 0, a light adds to the picture.
fn picture() -> Image {
    let mut data = vec![0; TILES * TILE * TILE * 4];
    for (i, pixel) in data.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let (x, y) = (i % (TILES * TILE), i / (TILES * TILE));
        let half = TILE as f32 / 2.0;
        let at = Vec2::new((x % TILE) as f32 + 0.5, y as f32 + 0.5) / half - 1.0;
        let far = at.length();
        let edge = |from: f32, to: f32| 1.0 - ((far - from) / (to - from)).clamp(0.0, 1.0);
        let light = match x / TILE {
            0 => edge(0.0, 0.96).powi(2),
            1 => (1.0 - ((far - 0.8) / 0.13).abs()).clamp(0.0, 1.0).powi(2),
            _ => edge(0.8, 0.95),
        };
        pixel.fill((light * 255.0) as u8);
    }
    let size =
        Extent3d { width: (TILES * TILE) as u32, height: TILE as u32, depth_or_array_layers: 1 };
    let format = TextureFormat::Rgba8Unorm;
    Image::new(size, TextureDimension::D2, data, format, RenderAssetUsages::RENDER_WORLD)
}

fn pieces_mesh() -> Mesh {
    let count = MOST_PIECES * SIDES;
    let fan =
        |i: usize| (1..SIDES - 1).flat_map(move |k| [0, k, k + 1].map(|n| (i * SIDES + n) as u32));
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0_f32; 3]; count])
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0_f32, 1.0, 0.0]; count])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1.0_f32; 4]; count])
        .with_inserted_indices(Indices::U32((0..MOST_PIECES).flat_map(fan).collect()))
}

fn lights_mesh() -> Mesh {
    let count = MOST_LIGHTS * 4;
    let order = (0..MOST_LIGHTS as u32).flat_map(|i| [0, 1, 2, 0, 2, 3].map(|k| 4 * i + k));
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::all())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0_f32; 3]; count])
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0_f32, 1.0, 0.0]; count])
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0_f32; 2]; count])
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.0_f32; 4]; count])
        .with_inserted_indices(Indices::U32(order.collect()))
}

pub fn spawn(
    mut commands: Commands,
    meshes: Option<ResMut<Assets<Mesh>>>,
    materials: Option<ResMut<Assets<StandardMaterial>>>,
    images: Option<ResMut<Assets<Image>>>,
) {
    // A test without graphics has no meshes.
    let (Some(mut meshes), Some(mut materials), Some(mut images)) = (meshes, materials, images)
    else {
        return;
    };
    let pieces = materials.add(StandardMaterial {
        perceptual_roughness: 0.75,
        double_sided: true,
        cull_mode: None::<Face>,
        ..default()
    });
    let lights = materials.add(StandardMaterial {
        base_color_texture: Some(images.add(picture())),
        alpha_mode: AlphaMode::Premultiplied,
        unlit: true,
        fog_enabled: false,
        cull_mode: None::<Face>,
        // In front of the leather and the thread, but not in front of a tool.
        depth_bias: 40.0,
        ..default()
    });
    for (sheet, mesh, material) in
        [(Sheet::Pieces, pieces_mesh(), pieces), (Sheet::Lights, lights_mesh(), lights)]
    {
        let mesh = Mesh3d(meshes.add(mesh));
        let material = MeshMaterial3d(material);
        let quiet = (NotShadowCaster, NoFrustumCulling);
        let mut bits =
            commands.spawn((sheet, mesh.clone(), material.clone(), quiet, Visibility::Hidden));
        if sheet == Sheet::Lights {
            bits.insert(NotShadowReceiver);
        }
        let mut sample = commands.spawn((WarmUp, mesh, material, NotShadowCaster));
        if sheet == Sheet::Lights {
            sample.insert(NotShadowReceiver);
        }
    }
}

/// The values of one mesh.
#[derive(Default)]
pub struct Points {
    at: Vec<[f32; 3]>,
    normal: Vec<[f32; 3]>,
    uv: Vec<[f32; 2]>,
    color: Vec<[f32; 4]>,
}

impl Points {
    fn clear(&mut self) {
        self.at.clear();
        self.normal.clear();
        self.uv.clear();
        self.color.clear();
    }

    fn piece(&mut self, bit: &Bit) {
        let size = bit.size_now();
        // Length, width and bend. A bend of 1 makes half a circle.
        let (long, wide, bend) = match bit.kind {
            Kind::Curl => (1.0, 0.16 + 0.12 * bit.seed, 1.5 + bit.seed),
            Kind::Plug => (1.0, 1.0, 0.12),
            Kind::Scrap => (1.0, 0.25 + 0.4 * bit.seed, 0.5 * bit.seed),
            _ => (1.0, 0.5 + 0.5 * bit.seed, 0.4),
        };
        let (long, wide) = (long * size, wide * size);
        for i in 0..SIDES {
            let angle = i as f32 / SIDES as f32 * TAU;
            // Each corner of a rough piece has its own distance.
            let rough = match bit.kind {
                Kind::Crumb | Kind::Scrap => {
                    0.7 + 0.5 * (bit.seed * 97.0 + i as f32 * 2.4).sin().abs()
                }
                _ => 1.0,
            };
            let (z, x) = angle.sin_cos();
            // The plate goes around a roll.
            let roll = x * rough * bend * FRAC_PI_2;
            let radius = long / (bend * FRAC_PI_2);
            let at = Vec3::new(roll.sin() * radius, (1.0 - roll.cos()) * radius, z * rough * wide);
            let normal = Vec3::new(-roll.sin(), roll.cos(), 0.0);
            self.at.push((bit.at + bit.turn * at).to_array());
            self.normal.push((bit.turn * normal).to_array());
            self.color.push(bit.color.extend(1.0).to_array());
        }
    }

    /// `eye` is the camera.
    fn light(&mut self, bit: &Bit, eye: &Transform) {
        let size = bit.size_now();
        let (right, up) = (*eye.right(), *eye.up());
        let (tile, along, across) = match bit.kind {
            Kind::Ring => (Tile::Circle, Vec3::X * size, Vec3::NEG_Z * size),
            // A line in the direction of its way, as the camera sees it.
            Kind::Spark => {
                let forward = *eye.forward();
                let way = bit.speed - forward * bit.speed.dot(forward);
                let along = way.normalize_or(up);
                let long = size + way.length() * 0.011;
                (Tile::Soft, along * long, along.cross(forward) * size)
            }
            Kind::Drop => (Tile::Disc, right * size, up * size),
            _ => (Tile::Soft, right * size, up * size),
        };
        let strength = bit.strength();
        // Light adds to the picture. Dust and drops cover it.
        let cover = if matches!(bit.kind, Kind::Puff | Kind::Drop) { strength } else { 0.0 };
        let color = (bit.color * strength).extend(cover).to_array();
        for [x, y] in [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0_f32]] {
            self.at.push((bit.at + along * x + across * y).to_array());
            self.normal.push([0.0, 1.0, 0.0]);
            self.uv.push([(tile as u8 as f32 + 0.5 + 0.5 * x) / TILES as f32, 0.5 - 0.5 * y]);
            self.color.push(color);
        }
    }

    /// Fills the mesh to its constant size.
    fn fill(&mut self, count: usize, has_uv: bool) {
        self.at.resize(count, [0.0; 3]);
        self.normal.resize(count, [0.0, 1.0, 0.0]);
        self.color.resize(count, [0.0; 4]);
        if has_uv {
            self.uv.resize(count, [0.0; 2]);
        }
    }

    /// The lists of the mesh keep their size, so this needs no new memory.
    fn write(&self, mesh: &mut Mesh) {
        if let Some(Values::Float32x3(old)) = mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION) {
            old.copy_from_slice(&self.at);
        }
        if let Some(Values::Float32x3(old)) = mesh.attribute_mut(Mesh::ATTRIBUTE_NORMAL) {
            old.copy_from_slice(&self.normal);
        }
        if let Some(Values::Float32x4(old)) = mesh.attribute_mut(Mesh::ATTRIBUTE_COLOR) {
            old.copy_from_slice(&self.color);
        }
        if let Some(Values::Float32x2(old)) = mesh.attribute_mut(Mesh::ATTRIBUTE_UV_0) {
            old.copy_from_slice(&self.uv);
        }
    }
}

pub fn draw(
    bits: Res<Bits>,
    eye: Query<&Transform, With<BenchCamera>>,
    mut sheets: Query<(&Sheet, &Mesh3d, &mut Visibility)>,
    meshes: Option<ResMut<Assets<Mesh>>>,
    mut points: Local<Points>,
) {
    let (Some(mut meshes), Ok(eye)) = (meshes, eye.single()) else { return };
    if !bits.is_changed() {
        return;
    }
    for (sheet, mesh, mut visibility) in &mut sheets {
        let pieces = *sheet == Sheet::Pieces;
        let mut own = bits.iter().filter(|bit| bit.kind.is_piece() == pieces).peekable();
        if own.peek().is_none() {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        }
        visibility.set_if_neq(Visibility::Inherited);
        points.clear();
        own.for_each(|bit| if pieces { points.piece(bit) } else { points.light(bit, eye) });
        points.fill(if pieces { MOST_PIECES * SIDES } else { MOST_LIGHTS * 4 }, !pieces);
        if let Some(mut mesh) = meshes.get_mut(&mesh.0) {
            points.write(&mut mesh);
        }
    }
}
