//! The materials. Their shaders are in the program.

use bevy::asset::embedded_asset;
use bevy::pbr::{ExtendedMaterial, MaterialExtension};
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::render::storage::ShaderBuffer;
use bevy::shader::{ShaderRef, load_shader_library};

use crate::look::{LeatherLook, Surface};
use crate::tint::{Tint, srgb};

pub type LeatherMaterial = ExtendedMaterial<StandardMaterial, LeatherExt>;
pub type ThreadMaterial = ExtendedMaterial<StandardMaterial, ThreadExt>;

pub struct MaterialsPlugin;

impl Plugin for MaterialsPlugin {
    fn build(&self, app: &mut App) {
        load_shader_library!(app, "shaders/noise.wesl");
        load_shader_library!(app, "shaders/edge.wesl");
        load_shader_library!(app, "shaders/surfaces.wesl");
        embedded_asset!(app, "shaders/leather.wesl");
        embedded_asset!(app, "shaders/thread.wesl");
        app.add_plugins((
            MaterialPlugin::<LeatherMaterial>::default(),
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
    pub wax: f32,
    pub nap: f32,
    /// The world directions of piece +x and piece +y.
    pub x_axis: Vec4,
    pub y_axis: Vec4,
    /// The number of `Surface`.
    pub surface: u32,
    pub relief: f32,
    pub crease: f32,
    pub uneven: f32,
    pub wet: f32,
    pub dye: f32,
    pub smoothest: f32,
    pub loose: f32,
    pub deep: LinearRgba,
    pub core: LinearRgba,
    /// The dye takes this part of the light from undyed leather.
    pub dye_tint: LinearRgba,
    pub edge_paint: LinearRgba,
    /// How much gold foil covers the surface. 0 to 1.
    pub foil: f32,
}

/// The colours of the data are the colours of dye on this leather.
const UNDYED: [u8; 3] = [205, 171, 135];

fn dye_tint(rgb: [u8; 3]) -> LinearRgba {
    let (dyed, plain) = (srgb(rgb).to_linear(), srgb(UNDYED).to_linear());
    let part = |dyed: f32, plain: f32| (dyed / plain).min(1.0);
    LinearRgba::rgb(
        part(dyed.red, plain.red),
        part(dyed.green, plain.green),
        part(dyed.blue, plain.blue),
    )
}

/// Each of the later leathers has its marks at other places.
fn seed(look: &LeatherLook) -> u32 {
    match look.surface {
        Surface::Natural => 7,
        _ => 7 + ((look.grain_mm * 3100.0 + look.roughness * 9700.0) as u32 % 1000) * 200,
    }
}

impl LeatherParams {
    pub fn new(look: &LeatherLook, tint: &Tint, thickness_mm: f32, turn: Quat) -> Self {
        Self {
            color: look.color.to_linear(),
            grain_mm: look.grain_mm,
            pores: look.pores,
            roughness: look.roughness,
            seed: seed(look),
            thickness_mm,
            wax: look.wax,
            nap: look.nap,
            x_axis: (turn * Vec3::X).extend(0.0),
            y_axis: (turn * Vec3::NEG_Z).extend(0.0),
            surface: look.surface as u32,
            relief: look.relief_mm,
            crease: look.crease_mm,
            uneven: look.uneven,
            wet: look.wet,
            dye: look.dye,
            smoothest: look.smoothest,
            loose: look.loose,
            deep: look.deep.to_linear(),
            core: look.core.to_linear(),
            dye_tint: dye_tint(tint.dye),
            edge_paint: srgb(tint.edge).to_linear(),
            foil: look.foil,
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
pub struct ThreadExt {}

impl MaterialExtension for ThreadExt {
    fn fragment_shader() -> ShaderRef {
        "embedded://leather_render/shaders/thread.wesl".into()
    }
}
