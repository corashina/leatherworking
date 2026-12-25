//! The room around the bench: a workshop with a stove, plants and two windows.
//!
//! No light of the game shines on it. `tools/room3d` calculates the light one time, and the files
//! in `assets` hold it. Thus the full room has one cheap shader, and it makes no shadows.

use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{
    Indices, MeshVertexAttribute, MeshVertexBufferLayoutRef, PrimitiveTopology,
    VertexAttributeValues,
};
use bevy::pbr::{MaterialPipeline, MaterialPipelineKey};
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, Extent3d, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
    TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension, VertexFormat,
};
use bevy::shader::ShaderRef;
use game_ui::Settings;
use game_ui::view::Stages;
use image::{ImageFormat, RgbImage};
use leather_core::ecs::WarmUp;
use miniz_oxide::inflate::decompress_to_vec_zlib;

use crate::split::split;
use crate::things::patch_sample;

/// The files of `tools/room3d`.
pub(crate) const MESH: &[u8] = include_bytes!("../assets/room.mesh");
const PAGES: [&[u8]; 2] =
    [include_bytes!("../assets/room-0.jpg"), include_bytes!("../assets/room-1.jpg")];
const GARDEN: &[u8] = include_bytes!("../assets/garden.jpg");
const DETAIL: &[u8] = include_bytes!("../assets/detail.png");

/// The value 1.0 in a picture is this much light. `finish.py` has the same number.
const BRIGHTEST: f32 = 4.0;
/// `detail.png` shows this much, in cm. Then it repeats.
const DETAIL_CM: f32 = 22.0;
/// One step of the detail place in the file, in cm.
const DETAIL_STEP: f32 = 100.0 / 4000.0;
/// A point with this page has its own light, for example a leaf or a bulb.
const NO_PAGE: u8 = 255;

/// The eye of the garden picture, and its sides in degrees: left, right, down, up. 0 is the back
/// wall. `bake.py` has the same numbers.
const GARDEN_EYE: Vec3 = Vec3::new(-35.0, 40.0, -20.0);
const GARDEN_SIDES: [f32; 4] = [-128.0, 52.0, -28.0, 38.0];
/// The picture is this far away, so it moves less than the window when the camera moves.
const GARDEN_FAR: f32 = 900.0;

/// Gloss, metal, kind of detail and strength of detail. Each is 0 to 1.
const FINISH: MeshVertexAttribute =
    MeshVertexAttribute::new("RoomFinish", 0x0600_1ea7, VertexFormat::Unorm8x4);

/// How bright the room is. 1.0 is a clear day. The photo mode changes it.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct RoomLight(pub f32);

impl Default for RoomLight {
    fn default() -> Self {
        Self(1.0)
    }
}

#[derive(Clone, Copy, Debug, ShaderType)]
pub(crate) struct RoomParams {
    /// The light of a picture value of 1.0.
    light: f32,
    /// The same number without the photo mode.
    usual: f32,
}

impl RoomParams {
    fn new(light: RoomLight) -> Self {
        Self { light: BRIGHTEST * light.0, usual: BRIGHTEST }
    }
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
#[bind_group_data(Layer)]
pub(crate) struct RoomMaterial {
    #[uniform(0)]
    params: RoomParams,
    #[texture(1, dimension = "2d_array")]
    #[sampler(2)]
    pages: Handle<Image>,
    #[texture(3)]
    #[sampler(4)]
    detail: Handle<Image>,
    layer: Layer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub(crate) enum Layer {
    Solid,
    /// The same without small detail and reflections. See `Settings::simple_room`.
    Simple,
    /// The shadow and the light of a thing, on the surface below it. See `things.rs`.
    Patch,
}

impl From<&RoomMaterial> for Layer {
    fn from(room: &RoomMaterial) -> Self {
        room.layer
    }
}

const SHADER: &str = "embedded://workshop/room.wesl";

impl Material for RoomMaterial {
    fn vertex_shader() -> ShaderRef {
        SHADER.into()
    }

    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn alpha_mode(&self) -> AlphaMode {
        match self.layer {
            Layer::Solid | Layer::Simple => AlphaMode::Opaque,
            Layer::Patch => AlphaMode::Premultiplied,
        }
    }

    // The room is behind all other things, so a pass for its depth only costs time.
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
        let def = match key.bind_group_data {
            Layer::Solid => None,
            Layer::Simple => Some("SIMPLE"),
            Layer::Patch => Some("PATCH"),
        };
        if let (Some(def), Some(fragment)) = (def, &mut descriptor.fragment) {
            fragment.shader_defs.push(def.into());
        }
        descriptor.vertex.buffers = vec![layout.0.get_layout(&[
            Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
            Mesh::ATTRIBUTE_NORMAL.at_shader_location(1),
            Mesh::ATTRIBUTE_UV_0.at_shader_location(2),
            Mesh::ATTRIBUTE_UV_1.at_shader_location(3),
            Mesh::ATTRIBUTE_COLOR.at_shader_location(4),
            FINISH.at_shader_location(5),
        ])?];
        // A leaf has one layer of triangles, and it shows from the two sides.
        descriptor.primitive.cull_mode = None;
        Ok(())
    }
}

pub(crate) fn add_room(app: &mut App) {
    embedded_asset!(app, "room.wesl");
    app.add_plugins(MaterialPlugin::<RoomMaterial>::default());
}

/// The materials of the room. The things in the room use them too.
#[derive(Resource)]
pub(crate) struct RoomPaint {
    pub solid: Handle<RoomMaterial>,
    pub patch: Handle<RoomMaterial>,
}

#[derive(Component)]
pub(crate) struct Garden;

pub(crate) fn spawn(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut rooms: ResMut<Assets<RoomMaterial>>,
    mut plain: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let light = RoomLight::default();
    let room = RoomMaterial {
        params: RoomParams::new(light),
        pages: images.add(pages()),
        detail: images.add(detail()),
        layer: Layer::Solid,
    };
    let mesh = read_mesh(MESH);
    commands.insert_resource(Bulbs::find(&mesh));
    let patch = rooms.add(RoomMaterial { layer: Layer::Patch, ..room.clone() });
    let solid = rooms.add(room);
    if let Some(sample) = patch_sample() {
        let sample = (Mesh3d(meshes.add(sample)), MeshMaterial3d(patch.clone()));
        commands.spawn((WarmUp, sample, NotShadowCaster, NotShadowReceiver));
    }
    commands.insert_resource(RoomPaint { solid: solid.clone(), patch });
    for part in split(&mesh) {
        commands.spawn((
            Mesh3d(meshes.add(part)),
            MeshMaterial3d(solid.clone()),
            NotShadowCaster,
            NotShadowReceiver,
        ));
    }
    commands.spawn((
        Garden,
        Mesh3d(meshes.add(garden_mesh())),
        MeshMaterial3d(plain.add(StandardMaterial {
            base_color: garden_light(light),
            base_color_texture: Some(images.add(garden())),
            unlit: true,
            cull_mode: None,
            ..default()
        })),
        NotShadowCaster,
        NotShadowReceiver,
    ));
}

/// The garden is brighter than the room, so its picture has a larger limit.
fn garden_light(light: RoomLight) -> Color {
    LinearRgba::gray(2.0 * BRIGHTEST * light.0).into()
}

pub(crate) fn set_light(
    light: Res<RoomLight>,
    garden: Query<&MeshMaterial3d<StandardMaterial>, With<Garden>>,
    mut plain: ResMut<Assets<StandardMaterial>>,
    mut rooms: ResMut<Assets<RoomMaterial>>,
) {
    if light.is_changed() && !light.is_added() {
        for (_, room) in rooms.iter_mut() {
            room.params = RoomParams::new(*light);
        }
        for handle in &garden {
            if let Some(mut material) = plain.get_mut(&handle.0) {
                material.base_color = garden_light(*light);
            }
        }
    }
}

/// The setting makes the room cheaper for a slow graphics card. Then the room has no sun rays, no
/// dust, no small detail and no reflections, and the full screens lie on wood.
pub(crate) fn make_simple(
    settings: Option<Res<Settings>>,
    room: Res<RoomPaint>,
    mut rooms: ResMut<Assets<RoomMaterial>>,
    mut stages: ResMut<Stages>,
) {
    let Some(settings) = settings.filter(|s| s.is_changed()) else { return };
    let (layer, scene) = match settings.simple_room {
        true => (Layer::Simple, false),
        false => (Layer::Solid, true),
    };
    if rooms.get(&room.solid).is_some_and(|solid| solid.layer != layer)
        && let Some(mut solid) = rooms.get_mut(&room.solid)
    {
        solid.layer = layer;
    }
    if stages.room_scene != scene {
        stages.room_scene = scene;
    }
}

/// Reads the numbers of a mesh file. `write` in `finish.py` gives the layout.
struct File<'a>(&'a [u8]);

impl<'a> File<'a> {
    fn bytes(&mut self, count: usize) -> &'a [u8] {
        let (first, rest) = self.0.split_at(count);
        self.0 = rest;
        first
    }

    fn numbers<const N: usize>(&mut self) -> [u32; N] {
        let bytes = self.bytes(4 * N).as_chunks::<4>().0;
        std::array::from_fn(|i| u32::from_le_bytes(bytes[i]))
    }

    /// Each value in the file is the step from the value before.
    fn small(&mut self, count: usize) -> Vec<u8> {
        let mut now = 0u8;
        self.bytes(count)
            .iter()
            .map(|step| {
                now = now.wrapping_add(*step);
                now
            })
            .collect()
    }

    /// The low bytes of all values are first, then the high bytes.
    fn large(&mut self, count: usize) -> Vec<u16> {
        let (low, high) = (self.bytes(count), self.bytes(count));
        let mut now = 0u16;
        low.iter()
            .zip(high)
            .map(|(low, high)| {
                now = now.wrapping_add(u16::from_le_bytes([*low, *high]));
                now
            })
            .collect()
    }

    fn order(&mut self, count: usize) -> Vec<u32> {
        let parts: [&[u8]; 4] = std::array::from_fn(|_| self.bytes(count));
        let mut now = 0i32;
        (0..count)
            .map(|i| {
                let step = u32::from_le_bytes(parts.map(|part| part[i]));
                now += (step >> 1) as i32 ^ -((step & 1) as i32);
                now as u32
            })
            .collect()
    }
}

/// A direction from two bytes. The eight sides of the ball lie flat in one square.
fn direction(x: u8, y: u8) -> Vec3 {
    let [x, y] = [x, y].map(|v| (f32::from(v) - 128.0) / 127.0);
    let z = 1.0 - x.abs() - y.abs();
    let back = (-z).max(0.0);
    Vec3::new(x - back.copysign(x), y - back.copysign(y), z).normalize_or(Vec3::Y)
}

/// The middle of each bulb and flame of the room. `air.rs` gives them a glow.
#[derive(Resource, Default)]
pub(crate) struct Bulbs(pub Vec<Vec3>);

impl Bulbs {
    /// The points of one bulb are near to each other.
    const SIZE: f32 = 4.5;
    const BRIGHT: f32 = 20.0;

    pub fn find(mesh: &Mesh) -> Self {
        let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION).and_then(|p| p.as_float3());
        let colors = mesh.attribute(Mesh::ATTRIBUTE_COLOR);
        let (Some(points), Some(VertexAttributeValues::Float32x4(colors))) = (points, colors)
        else {
            return Self::default();
        };
        let mut bulbs: Vec<(Vec3, Vec3)> = Vec::new();
        for (point, _) in points.iter().zip(colors).filter(|(_, c)| c[0] > Self::BRIGHT) {
            let p = Vec3::from(*point);
            let near =
                |(low, high): &&mut (Vec3, Vec3)| p.distance((*low + *high) / 2.0) < Self::SIZE;
            match bulbs.iter_mut().find(near) {
                Some((low, high)) => (*low, *high) = (low.min(p), high.max(p)),
                None => bulbs.push((p, p)),
            }
        }
        Self(bulbs.into_iter().map(|(low, high)| (low + high) / 2.0).collect())
    }
}

/// `file` is `room.mesh` or a file of a thing.
pub(crate) fn read_mesh(file: &[u8]) -> Mesh {
    let data = decompress_to_vec_zlib(file).expect("the mesh is part of the program");
    let mut file = File(&data);
    let [points, corners, finishes] = file.numbers().map(|n| n as usize);
    let sides = file.numbers::<6>().map(f32::from_bits);
    let (low, size) = (Vec3::from_slice(&sides[..3]), Vec3::from_slice(&sides[3..]));
    let table = file.bytes(4 * finishes).as_chunks::<4>().0;

    let place: [_; 3] = std::array::from_fn(|_| file.large(points));
    let flat: [_; 2] = std::array::from_fn(|_| file.large(points));
    let normal: [_; 2] = std::array::from_fn(|_| file.small(points));
    // The place in the picture. For a point with its own light: three colours and their power of 2.
    let four: [_; 4] = std::array::from_fn(|_| file.small(points));
    let page = file.small(points);
    let finish = file.small(points);
    let order = file.order(corners);

    let part = |value: u16| f32::from(value) / 65535.0;
    let positions: Vec<[f32; 3]> = (0..points)
        .map(|i| (low + size * Vec3::from(place.each_ref().map(|p| part(p[i])))).into())
        .collect();
    let normals: Vec<[f32; 3]> =
        (0..points).map(|i| direction(normal[0][i], normal[1][i]).into()).collect();
    let uvs: Vec<[f32; 2]> = (0..points)
        .map(|i| [0, 2].map(|k| part(u16::from_le_bytes([four[k][i], four[k + 1][i]]))))
        .collect();
    let details: Vec<[f32; 2]> = (0..points)
        .map(|i| flat.each_ref().map(|p| f32::from(p[i]) * DETAIL_STEP / DETAIL_CM))
        .collect();
    // The last value is the page. -1 is a point with its own light.
    let colors: Vec<[f32; 4]> = (0..points)
        .map(|i| {
            if page[i] == NO_PAGE {
                let power = 2f32.powi(i32::from(four[3][i]) - 128) / 255.0;
                let [r, g, b] = [0, 1, 2].map(|k: usize| f32::from(four[k][i]) * power);
                [r, g, b, -1.0]
            } else {
                [1.0, 1.0, 1.0, f32::from(page[i])]
            }
        })
        .collect();
    let finish = finish.iter().map(|i| table[usize::from(*i)]).collect();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, details)
        .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, colors)
        .with_inserted_attribute(FINISH, VertexAttributeValues::Unorm8x4(finish))
        .with_inserted_indices(Indices::U32(order))
}

/// A part of a ball around the room.
fn garden_mesh() -> Mesh {
    const STEPS: (u32, u32) = (48, 16);
    let [left, right, down, up] = GARDEN_SIDES.map(f32::to_radians);
    let (mut positions, mut uvs, mut order) = (vec![], vec![], vec![]);
    for row in 0..=STEPS.1 {
        for column in 0..=STEPS.0 {
            let (u, v) = (column as f32 / STEPS.0 as f32, row as f32 / STEPS.1 as f32);
            let (yaw, pitch) = (left.lerp(right, u), up.lerp(down, v));
            let way = Vec3::new(yaw.sin() * pitch.cos(), pitch.sin(), -yaw.cos() * pitch.cos());
            positions.push((GARDEN_EYE + way * GARDEN_FAR).to_array());
            uvs.push([u, v]);
            if row < STEPS.1 && column < STEPS.0 {
                let a = row * (STEPS.0 + 1) + column;
                let b = a + STEPS.0 + 1;
                order.extend([a, b, a + 1, a + 1, b, b + 1]);
            }
        }
    }
    let normals = vec![[0.0, 0.0, 1.0]; positions.len()];
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(order))
}

fn read(file: &[u8]) -> RgbImage {
    image::load_from_memory_with_format(file, ImageFormat::Jpeg)
        .expect("the picture is part of the program")
        .into_rgb8()
}

/// Colour and light of the room together, one layer for each page.
fn pages() -> Image {
    // Each page needs much memory, so there is only one at a time.
    let mut data = Vec::new();
    let mut last = (UVec2::ZERO, 0);
    for page in PAGES {
        let page = read(page);
        last = (UVec2::from(page.dimensions()), add_page(&page, &mut data));
    }
    let mut image = stack(last, PAGES.len() as u32, data, TextureFormat::Rgba8UnormSrgb);
    image.texture_view_descriptor =
        Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::D2Array), ..default() });
    image.sampler = sampler(ImageAddressMode::ClampToEdge);
    image
}

fn garden() -> Image {
    let page = read(GARDEN);
    let mut data = Vec::new();
    let sizes = add_page(&page, &mut data);
    let mut image =
        stack((page.dimensions().into(), sizes), 1, data, TextureFormat::Rgba8UnormSrgb);
    image.sampler = sampler(ImageAddressMode::ClampToEdge);
    image
}

fn detail() -> Image {
    let page = image::load_from_memory_with_format(DETAIL, ImageFormat::Png)
        .expect("the picture is part of the program")
        .into_rgb8();
    let mut data = Vec::new();
    let sizes = add_page(&page, &mut data);
    let mut image = stack((page.dimensions().into(), sizes), 1, data, TextureFormat::Rgba8Unorm);
    image.sampler = sampler(ImageAddressMode::Repeat);
    image
}

fn stack((size, sizes): (UVec2, u32), layers: u32, data: Vec<u8>, format: TextureFormat) -> Image {
    let mut image = Image::new_uninit(
        Extent3d { width: size.x, height: size.y, depth_or_array_layers: layers },
        TextureDimension::D2,
        format,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.data = Some(data);
    image.texture_descriptor.mip_level_count = sizes;
    image
}

fn sampler(address: ImageAddressMode) -> ImageSampler {
    ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: address,
        address_mode_v: address,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        // The floor and the ceiling are far from square to the view.
        anisotropy_clamp: 8,
        ..default()
    })
}

/// Adds the picture with 4 bytes for each pixel, then its smaller sizes. Gives the number of sizes.
/// The parts of the picture have a border of some pixels, so very small sizes would mix them.
fn add_page(page: &RgbImage, data: &mut Vec<u8>) -> u32 {
    const SMALLEST: usize = 32;
    let (mut wide, mut high) = (page.width() as usize, page.height() as usize);
    data.reserve(wide * high * 4 * 4 / 3);
    let (mut start, mut sizes) = (data.len(), 1);
    for pixel in page.pixels() {
        data.extend([pixel[0], pixel[1], pixel[2], 255]);
    }
    while wide.min(high) >= 2 * SMALLEST && wide.is_multiple_of(2) && high.is_multiple_of(2) {
        let end = data.len();
        let mut next = Vec::with_capacity(end - start);
        for rows in data[start..end].chunks_exact(8 * wide) {
            let (up, down) = rows.split_at(4 * wide);
            for (a, b) in up.as_chunks::<8>().0.iter().zip(down.as_chunks::<8>().0) {
                for k in 0..4 {
                    let sum = [a[k], a[k + 4], b[k], b[k + 4]].map(u16::from).iter().sum::<u16>();
                    next.push(((sum + 2) / 4) as u8);
                }
            }
        }
        data.extend(next);
        start = end;
        (wide, high, sizes) = (wide / 2, high / 2, sizes + 1);
    }
    sizes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_holds_a_full_room() {
        let mesh = read_mesh(MESH);
        let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
        let (low, high) = points.iter().fold((Vec3::MAX, Vec3::MIN), |(low, high), p| {
            (low.min(Vec3::from(*p)), high.max(Vec3::from(*p)))
        });
        // The floor is below the bench, and the walls are around it.
        assert!((-94.0..=-86.0).contains(&low.y), "{low}");
        assert!(low.x < -200.0 && low.z < -200.0 && high.min_element() > 180.0, "{low} {high}");
        let most = mesh.indices().unwrap().iter().max().unwrap();
        assert_eq!(most, points.len() - 1);
    }

    #[test]
    fn each_point_has_a_place_in_a_picture_or_its_own_light() {
        let mesh = read_mesh(MESH);
        let Some(VertexAttributeValues::Float32x4(colors)) = mesh.attribute(Mesh::ATTRIBUTE_COLOR)
        else {
            panic!("four numbers for each point")
        };
        assert!(colors.iter().all(|c| [-1.0, 0.0, 1.0].contains(&c[3])));
        // The small lights, the lamps and the candles.
        let bulbs = Bulbs::find(&mesh).0;
        assert!((75..90).contains(&bulbs.len()), "{}", bulbs.len());
    }

    #[test]
    fn the_space_of_the_player_is_free() {
        let mesh = read_mesh(MESH);
        let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
        // The bench of the game stands here, and the player looks at it from all sides.
        let is_in_way =
            |p: &&[f32; 3]| p[0].abs() < 90.0 && p[1] > -5.0 && p[1] < 100.0 && p[2].abs() < 60.0;
        assert_eq!(points.iter().find(is_in_way), None);
    }

    #[test]
    fn the_setting_makes_the_room_simple_and_full_again() {
        let mut app = App::new();
        let mut rooms = Assets::<RoomMaterial>::default();
        let solid = rooms.add(RoomMaterial {
            params: RoomParams::new(RoomLight::default()),
            pages: default(),
            detail: default(),
            layer: Layer::Solid,
        });
        app.insert_resource(rooms)
            .insert_resource(RoomPaint { solid: solid.clone(), patch: default() })
            .init_resource::<Stages>()
            .init_resource::<Settings>()
            .add_systems(Update, make_simple);
        for (simple, layer) in [(false, Layer::Solid), (true, Layer::Simple), (false, Layer::Solid)]
        {
            app.world_mut().resource_mut::<Settings>().simple_room = simple;
            app.update();
            let rooms = app.world().resource::<Assets<RoomMaterial>>();
            assert_eq!(rooms.get(&solid).unwrap().layer, layer);
            assert_eq!(app.world().resource::<Stages>().room_scene, !simple);
        }
    }

    #[test]
    fn a_direction_needs_two_bytes() {
        for wanted in [Vec3::X, Vec3::NEG_Y, Vec3::Z, Vec3::NEG_Z] {
            let flat = Vec2::new(wanted.x, wanted.y);
            let flat = if wanted.z < 0.0 { Vec2::ONE } else { flat };
            let [x, y] = [flat.x, flat.y].map(|v| (v * 127.0 + 128.0) as u8);
            assert!(direction(x, y).dot(wanted) > 0.999, "{wanted}");
        }
    }

    #[test]
    fn a_smaller_picture_has_the_mean_colour() {
        let page =
            RgbImage::from_fn(128, 64, |x, _| image::Rgb([if x % 2 == 0 { 0 } else { 100 }; 3]));
        let mut data = vec![];
        assert_eq!(add_page(&page, &mut data), 2);
        assert_eq!(data.len(), 4 * (128 * 64 + 64 * 32));
        assert_eq!(&data[4 * 128 * 64..][..4], [50, 50, 50, 255]);
    }

    #[test]
    fn the_pictures_have_the_same_size() {
        for page in PAGES {
            let size =
                image::ImageReader::with_format(std::io::Cursor::new(page), ImageFormat::Jpeg);
            assert_eq!(size.into_dimensions().unwrap(), (4096, 4096));
        }
    }
}
