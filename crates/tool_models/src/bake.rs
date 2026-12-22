//! Draws the wood of the bench into textures, one time, on the graphics card.
//!
//! The bench fills the picture, so its patterns are too slow to calculate for each frame.

use bevy::asset::{
    AssetServer, Assets, Handle, RenderAssetUsages, embedded_asset, load_embedded_asset,
};
use bevy::image::{Image, ImageAddressMode, ImageSampler, ImageSamplerDescriptor};
use bevy::math::Vec4;
use bevy::prelude::{App, Commands, IntoScheduleConfigs, Local, Res, ResMut, Resource};
use bevy::render::render_asset::RenderAssets;
use bevy::render::render_resource::binding_types::{
    storage_buffer_read_only_sized, texture_storage_2d, uniform_buffer,
};
use bevy::render::render_resource::{
    BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries, CachedComputePipelineId,
    ComputePassDescriptor, ComputePipelineDescriptor, Extent3d, PipelineCache, ShaderStages,
    ShaderType, StorageBuffer, StorageTextureAccess, TextureDescriptor, TextureDimension,
    TextureFormat, TextureUsages, UniformBuffer,
};
use bevy::render::renderer::{RenderContext, RenderDevice, RenderQueue};
use bevy::render::texture::GpuImage;
use bevy::render::{Extract, ExtractSchedule, Render, RenderApp, RenderStartup, RenderSystems};
use bevy::shader::load_shader_library;

use crate::surface::{SurfaceExt, SurfaceParams};
use crate::tools::bench;

/// The three textures: colour, slope and shine of the top, and the fine wood that repeats.
#[derive(Resource, Clone, Default)]
pub(crate) struct WoodMaps(Option<[Handle<Image>; 3]>);

/// Width, height and format of each texture. The fibres go along x, so they need fewer points there.
const MAPS: [(u32, u32, TextureFormat); 3] = [
    (2048, 2048, TextureFormat::Rgba8Unorm),
    (1024, 512, TextureFormat::Rgba16Float),
    (1024, 2048, TextureFormat::Rgba8Unorm),
];
const ENTRY_POINTS: [&str; 3] = ["bake_color", "bake_shape", "bake_fine"];
/// `workgroup_size` in `bake.wesl`.
const GROUP: u32 = 8;

impl WoodMaps {
    /// Gives the textures to this material. The first call makes them, and starts the drawing.
    pub(crate) fn put_into(&mut self, material: &mut SurfaceExt, images: &mut Assets<Image>) {
        let maps = self.0.get_or_insert_with(|| MAPS.map(|m| images.add(empty_map(m))));
        let [color, shape, fine] = maps.clone().map(Some);
        (material.top_color, material.top_shape, material.fine_wood) = (color, shape, fine);
    }
}

fn empty_map((width, height, format): (u32, u32, TextureFormat)) -> Image {
    Image {
        data: None,
        texture_descriptor: TextureDescriptor {
            label: Some("bench wood"),
            size: Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format,
            usage: TextureUsages::TEXTURE_BINDING | TextureUsages::STORAGE_BINDING,
            view_formats: &[],
        },
        sampler: ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_u: ImageAddressMode::Repeat,
            address_mode_v: ImageAddressMode::Repeat,
            ..ImageSamplerDescriptor::linear()
        }),
        asset_usage: RenderAssetUsages::RENDER_WORLD,
        ..Default::default()
    }
}

#[derive(Clone, Copy, Default, ShaderType)]
struct Board {
    params: SurfaceParams,
    area: Vec4,
}

#[derive(Resource)]
struct Baker {
    layout: BindGroupLayoutDescriptor,
    pipelines: [CachedComputePipelineId; 3],
}

pub(crate) fn add_bake(app: &mut App) {
    load_shader_library!(app, "pattern.wesl");
    load_shader_library!(app, "wood_maps.wesl");
    embedded_asset!(app, "bake.wesl");
    app.init_resource::<WoodMaps>();
    let Some(render_app) = app.get_sub_app_mut(RenderApp) else { return };
    render_app
        .init_resource::<WoodMaps>()
        .add_systems(RenderStartup, make_baker)
        .add_systems(ExtractSchedule, take_maps)
        .add_systems(
            Render,
            bake.after(RenderSystems::PrepareBindGroups).before(RenderSystems::Render),
        );
}

fn take_maps(from: Extract<Res<WoodMaps>>, mut to: ResMut<WoodMaps>) {
    if to.0.is_none() && from.0.is_some() {
        *to = from.clone();
    }
}

fn make_baker(mut commands: Commands, cache: Res<PipelineCache>, assets: Res<AssetServer>) {
    let [color, shape, fine] =
        MAPS.map(|(_, _, format)| texture_storage_2d(format, StorageTextureAccess::WriteOnly));
    let layout = BindGroupLayoutDescriptor::new(
        "bench wood",
        &BindGroupLayoutEntries::sequential(
            ShaderStages::COMPUTE,
            (
                uniform_buffer::<[Board; bench::TOP_BOARDS]>(false),
                storage_buffer_read_only_sized(false, None),
                color,
                shape,
                fine,
            ),
        ),
    );
    let shader = load_embedded_asset!(assets.as_ref(), "bake.wesl");
    let pipelines = ENTRY_POINTS.map(|entry| {
        cache.queue_compute_pipeline(ComputePipelineDescriptor {
            label: Some(entry.into()),
            layout: vec![layout.clone()],
            shader: shader.clone(),
            entry_point: Some(entry.into()),
            ..Default::default()
        })
    });
    commands.insert_resource(Baker { layout, pipelines });
}

/// Draws the textures when all parts are ready. It does this only once.
fn bake(
    mut done: Local<bool>,
    maps: Res<WoodMaps>,
    baker: Option<Res<Baker>>,
    images: Res<RenderAssets<GpuImage>>,
    cache: Res<PipelineCache>,
    (device, queue): (Res<RenderDevice>, Res<RenderQueue>),
    mut context: RenderContext,
) {
    if *done {
        return;
    }
    let (Some(maps), Some(baker)) = (&maps.0, baker) else { return };
    let [Some(color), Some(shape), Some(fine)] = maps.each_ref().map(|m| images.get(m)) else {
        return;
    };
    let pipelines = baker.pipelines.map(|id| cache.get_compute_pipeline(id));
    if pipelines.iter().any(Option::is_none) {
        return;
    }
    let boards = bench::top_boards()
        .map(|(surface, area)| Board { params: surface.into(), area: Vec4::from_array(area) });
    let mut boards = UniformBuffer::from(boards);
    boards.write_buffer(&device, &queue);
    let mut spots = StorageBuffer::from(bench::spots());
    spots.write_buffer(&device, &queue);
    let group = device.create_bind_group(
        "bench wood",
        &cache.get_bind_group_layout(&baker.layout),
        &BindGroupEntries::sequential((
            &boards,
            &spots,
            &color.texture_view,
            &shape.texture_view,
            &fine.texture_view,
        )),
    );
    let mut pass = context.command_encoder().begin_compute_pass(&ComputePassDescriptor {
        label: Some("bench wood"),
        timestamp_writes: None,
    });
    for (pipeline, (width, height, _)) in pipelines.into_iter().flatten().zip(MAPS) {
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(width / GROUP, height / GROUP, 1);
    }
    *done = true;
}
