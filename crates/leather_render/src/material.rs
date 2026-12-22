//! The materials. Their shaders are in the program.

use bevy::asset::embedded_asset;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::render::storage::ShaderBuffer;
use bevy::shader::{ShaderRef, load_shader_library};

use crate::look::LeatherLook;

pub type LeatherMaterial = ExtendedMaterial<StandardMaterial, LeatherExt>;
pub type WoodMaterial = ExtendedMaterial<StandardMaterial, WoodExt>;
pub type ThreadMaterial = ExtendedMaterial<StandardMaterial, ThreadExt>;

pub struct MaterialsPlugin;

impl Plugin for MaterialsPlugin {
    fn build(&self, app: &mut App) {
        load_shader_library!(app, "shaders/noise.wesl");
        load_shader_library!(app, "shaders/edge.wesl");
        embedded_asset!(app, "shaders/leather.wesl");
        embedded_asset!(app, "shaders/wood.wesl");
        embedded_asset!(app, "shaders/thread.wesl");
        app.add_plugins((
            MaterialPlugin::<LeatherMaterial>::default(),
            MaterialPlugin::<WoodMaterial>::default(),
            MaterialPlugin::<ThreadMaterial>::default(),
        ));
    }
}

#[derive(Clone, Copy, Debug, ShaderType)]
pub struct LeatherParams {
    pub color: LinearRgba,
    /// The usual size of the soft pebbles.
    pub grain_mm: f32,
    /// How many of the possible places have a pore. 0 to 1.
    pub pores: f32,
    pub roughness: f32,
    pub seed: u32,
    pub thickness_mm: f32,
    /// The world directions of piece +x and piece +y.
    pub x_axis: Vec4,
    pub y_axis: Vec4,
}

impl LeatherParams {
    pub fn new(look: &LeatherLook, thickness_mm: f32, turn: Quat) -> Self {
        Self {
            color: look.color.to_linear(),
            grain_mm: look.grain_mm,
            pores: look.pores,
            roughness: look.roughness,
            seed: 7,
            thickness_mm,
            x_axis: (turn * Vec3::X).extend(0.0),
            y_axis: (turn * Vec3::NEG_Z).extend(0.0),
        }
    }
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug)]
pub struct LeatherExt {
    #[uniform(100)]
    pub params: LeatherParams,
    /// All marks of the work. `marks.rs` gives the layout.
    #[storage(101, read_only)]
    pub holes: Handle<ShaderBuffer>,
}

impl MaterialExtension for LeatherExt {
    fn fragment_shader() -> ShaderRef {
        "embedded://leather_render/shaders/leather.wesl".into()
    }
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug, Default)]
pub struct WoodExt {}

impl MaterialExtension for WoodExt {
    fn fragment_shader() -> ShaderRef {
        "embedded://leather_render/shaders/wood.wesl".into()
    }
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug, Default)]
pub struct ThreadExt {}

impl MaterialExtension for ThreadExt {
    fn fragment_shader() -> ShaderRef {
        "embedded://leather_render/shaders/thread.wesl".into()
    }
}
