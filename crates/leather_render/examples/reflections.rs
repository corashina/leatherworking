//! Makes `assets/reflections.bin`: the soft light and the reflections of a small room.
//! Bevy filters the room on the graphics card, and this program reads the result.
//! `cargo run -p leather_render --example reflections`

use bevy::asset::RenderAssetUsages;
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
