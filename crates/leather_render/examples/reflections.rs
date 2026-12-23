//! Makes `assets/reflections.bin`: the soft light and the reflections of the workshop.
//! Bevy filters the room on the graphics card, and this program reads the result.
//! `cargo run -p leather_render --example reflections`

use std::f32::consts::{PI, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use bevy::light::{EnvironmentMapLight, GeneratedEnvironmentMapLight};
use bevy::prelude::*;
use bevy::render::RenderApp;
use bevy::render::pipelined_rendering::PipelinedRenderingPlugin;
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::{
    BufferDescriptor, BufferUsages, CommandEncoderDescriptor, Extent3d, MapMode, Origin3d,
    PipelineCache, PollType, TexelCopyBufferInfo, TexelCopyBufferLayout, TextureDimension,
    TextureFormat, TextureUsages, TextureViewDescriptor, TextureViewDimension,
};
use bevy::render::renderer::{RenderDevice, RenderQueue};
use bevy::render::texture::GpuImage;
use bevy::window::ExitCondition;
use bevy::winit::WinitPlugin;

fn main() {
    let window =
        WindowPlugin { primary_window: None, exit_condition: ExitCondition::DontExit, ..default() };
    let mut app = App::new();
    app.add_plugins(
        DefaultPlugins
            .set(window)
            .disable::<WinitPlugin>()
            // Without it, this program can read the render world between two frames.
            .disable::<PipelinedRenderingPlugin>(),
    );
    app.finish();
    app.cleanup();
    let room = app.world_mut().resource_mut::<Assets<Image>>().add(room_image());
    let light = app
        .world_mut()
        .spawn(GeneratedEnvironmentMapLight { environment_map: room, ..default() })
        .id();
    app.update();

    let light = app.world().get::<EnvironmentMapLight>(light).expect("Bevy adds the light");
    let cubes = [light.diffuse_map.clone(), light.specular_map.clone()];
    let mut images = app.world_mut().resource_mut::<Assets<Image>>();
    for cube in &cubes {
        let mut image = images.get_mut(cube).expect("Bevy adds the images");
        image.texture_descriptor.usage |= TextureUsages::COPY_SRC;
    }
    // Bevy filters the room again in each frame.
    let mut steady = 0;
    while steady < 5 {
        app.update();
        let cache = app.sub_app(RenderApp).world().resource::<PipelineCache>();
        let ready =
            cache.pipelines().next().is_some() && cache.waiting_pipelines().next().is_none();
        steady = if ready { steady + 1 } else { 0 };
    }

    let world = app.sub_app(RenderApp).world();
    let images = world.resource::<RenderAssets<GpuImage>>();
    let mut file = Vec::new();
    for cube in &cubes {
        let image = images.get(cube).expect("the image is on the graphics card");
        let (width, sizes) =
            (image.texture_descriptor.size.width, image.texture_descriptor.mip_level_count);
        println!("a cube with {sizes} sizes, the largest is {width} pixels");
        for side in 0..6 {
            for size in 0..sizes {
                file.extend(read(world, image, side, size));
            }
        }
    }
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/assets/reflections.bin");
    std::fs::write(path, &file).expect("the file");
    println!("{path}: {} bytes", file.len());
}

/// The pixels of one side of a cube in one of its sizes.
fn read(world: &World, image: &GpuImage, side: u32, size: u32) -> Vec<u8> {
    let (device, queue) = (world.resource::<RenderDevice>(), world.resource::<RenderQueue>());
    let width = image.texture_descriptor.size.width >> size;
    let row = width as usize * 8;
    let wide_row = RenderDevice::align_copy_bytes_per_row(row);
    let buffer = device.create_buffer(&BufferDescriptor {
        label: None,
        size: (wide_row * width as usize) as u64,
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut from = image.texture.as_image_copy();
    from.mip_level = size;
    from.origin = Origin3d { x: 0, y: 0, z: side };
    let layout = TexelCopyBufferLayout {
        offset: 0,
        bytes_per_row: Some(wide_row as u32),
        rows_per_image: None,
    };
    let mut commands = device.create_command_encoder(&CommandEncoderDescriptor::default());
    commands.copy_texture_to_buffer(
        from,
        TexelCopyBufferInfo { buffer: &buffer, layout },
        Extent3d { width, height: width, depth_or_array_layers: 1 },
    );
    queue.submit([commands.finish()]);
    let slice = buffer.slice(..);
    slice.map_async(MapMode::Read, |result| result.expect("the graphics card gives the pixels"));
    device.poll(PollType::wait_indefinitely()).expect("the graphics card is ready");
    let data = slice.get_mapped_range().expect("the buffer is mapped");
    data.chunks_exact(wide_row).flat_map(|r| r[..row].to_vec()).collect()
}

/// The room as the leather sees it. `workshop/tools/room3d` makes this file: a full turn around the
/// middle of the bench. The middle of the picture is the back wall.
const ROOM: &[u8] = include_bytes!("room.hdr");
/// The mean light from above. The room in the file is darker and more yellow, but the leather must
/// keep its colours.
const FROM_ABOVE: Vec3 = Vec3::new(1.52, 1.25, 0.94);
/// A flame is very bright and very small. Without a limit it makes spots.
const BRIGHTEST: f32 = 40.0;

/// The light from each direction of the room.
struct Around {
    size: UVec2,
    light: Vec<Vec3>,
}

impl Around {
    fn read() -> Self {
        let file = Image::from_buffer(
            ROOM,
            ImageType::Extension("hdr"),
            CompressedImageFormats::NONE,
            false,
            ImageSampler::Default,
            RenderAssetUsages::MAIN_WORLD,
        )
        .expect("the file is a picture");
        let numbers = file.data.as_deref().unwrap_or_default().as_chunks::<4>().0;
        let numbers: Vec<f32> = numbers.iter().map(|n| f32::from_le_bytes(*n)).collect();
        let light = numbers
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| Vec3::from_slice(p).min(Vec3::splat(BRIGHTEST)));
        let mut around = Self { size: file.size(), light: light.collect() };
        let gain = FROM_ABOVE / around.light_above();
        for light in &mut around.light {
            *light *= gain;
        }
        around
    }

    /// The mean light on a flat piece of leather.
    fn light_above(&self) -> Vec3 {
        let (mut sum, mut parts) = (Vec3::ZERO, 0.0);
        for (i, light) in self.light.iter().enumerate() {
            let down = (i as u32 / self.size.x) as f32 + 0.5;
            let up = PI * (0.5 - down / self.size.y as f32);
            let part = up.cos() * up.sin().max(0.0);
            sum += *light * part;
            parts += part;
        }
        sum / parts
    }

    fn light(&self, d: Vec3) -> Vec3 {
        let size = self.size.as_vec2();
        let across = 0.5 + d.x.atan2(-d.z) / TAU;
        let down = 0.5 - d.y.asin() / PI;
        let at = Vec2::new(across, down) * size - 0.5;
        let (first, part) = (at.floor(), at - at.floor());
        let pixel = |x: f32, y: f32| {
            let x = (first.x + x).rem_euclid(size.x) as usize;
            let y = (first.y + y).clamp(0.0, size.y - 1.0) as usize;
            self.light[y * self.size.x as usize + x]
        };
        let row = |y: f32| pixel(0.0, y).lerp(pixel(1.0, y), part.x);
        row(0.0).lerp(row(1.0), part.y)
    }
}

fn room_image() -> Image {
    const SIZE: u32 = 64;
    let around = Around::read();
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
                };
                let light = around.light(d.normalize());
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
