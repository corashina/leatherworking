//! Materials of the tools. The shader `pattern.wesl` calculates all detail from the position, so it
//! stays sharp at each distance and no picture files are necessary.

use bevy::asset::{Asset, Handle, embedded_asset};
use bevy::color::{Color, ColorToComponents, LinearRgba};
use bevy::image::Image;
use bevy::math::{Vec3, Vec4};
use bevy::mesh::MeshVertexBufferLayoutRef;
use bevy::pbr::{
    ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline,
    MaterialPlugin, StandardMaterial,
};
use bevy::prelude::{AlphaMode, App, default};
use bevy::reflect::Reflect;
use bevy::render::render_resource::{
    AsBindGroup, RenderPipelineDescriptor, ShaderType, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;

/// The material that Bevy draws.
pub type ToolMaterial = ExtendedMaterial<StandardMaterial, SurfaceExt>;

/// What a part is made of. Keep these numbers equal to the constants in `pattern.wesl`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Reflect)]
#[repr(u32)]
pub enum Kind {
    /// Bare metal with grinding lines and scratches. `second` is the colour of old, dirty places.
    Metal = 0,
    /// Solid wood with year rings. `second` is the dark part of a ring.
    Wood = 1,
    /// Plastic and rubber with a fine moulded surface. `second` is the colour of worn places.
    Plastic = 2,
    /// Metal or wood with a layer of paint. `second` is the material below, at worn edges.
    Paint = 3,
    /// Hair, wool, thread. `second` is the colour of glue or dye, where the mask is 1.
    Fibre = 4,
    /// Open foam. `second` is the colour in the holes.
    Sponge = 5,
    /// Bone and horn. `second` is the colour of the fine lines.
    Bone = 6,
    /// Sandpaper. `second` is the colour of the glue between the grains.
    Abrasive = 7,
    /// Granite. `second` is the colour of the dark grains.
    Stone = 8,
    /// Cutting mat with printed lines each cm. `second` is the ink.
    Mat = 9,
    /// Leather on a tool, such as a clamp pad. `second` is the colour of the grain valleys.
    Leather = 10,
}

/// The full description of one material. Start with a ready one, such as `Surface::steel()`,
/// and change what you need.
#[derive(Clone, Copy, Debug, PartialEq, Reflect)]
pub struct Surface {
    pub kind: Kind,
    pub color: Color,
    pub second: Color,
    /// The direction of the grain or of the grinding lines, in the space of the tool.
    pub grain: Vec3,
    /// The lines go around `grain`, as on a part from a lathe.
    pub turned: bool,
    pub roughness: f32,
    /// How deep the fine detail is. 1.0 is normal.
    pub relief: f32,
    /// The size of the detail. 1.0 is normal. 2.0 is two times as large.
    pub scale: f32,
    /// Used and old: 0.0 is new, 1.0 is very old. It controls scratches, stains and edge wear.
    pub age: f32,
    /// A hard clear layer, such as varnish or wax. From 0.0 to 1.0.
    pub gloss: f32,
    /// Changes the random pattern, so two parts are not equal.
    pub seed: f32,
    /// Half of the size of the printed area, only for `Kind::Mat`.
    pub half_size: Vec3,
    /// A point on the axis of a turned part, in the space of the tool. `None` is the origin of
    /// the tool, or the hinge for a part of a joint.
    pub centre: Option<Vec3>,
    /// How much the mask changes the shine: 1.0 for glue, 0.0 for dye. Only for `Kind::Fibre`.
    pub mask_shine: f32,
    /// Only for the top of the bench: the upper side reads its wood from textures.
    pub baked: bool,
}

const fn srgb(r: u8, g: u8, b: u8) -> Color {
    Color::srgb(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
}

impl Surface {
    const BASE: Self = Self {
        kind: Kind::Metal,
        color: srgb(196, 199, 202),
        second: srgb(92, 82, 72),
        grain: Vec3::Y,
        turned: false,
        roughness: 0.3,
        relief: 1.0,
        scale: 1.0,
        age: 0.35,
        gloss: 0.0,
        seed: 0.0,
        half_size: Vec3::ZERO,
        centre: None,
        mask_shine: 1.0,
        baked: false,
    };

    // ---- metal
    /// Ground tool steel: chisels, punches, setters.
    pub const fn steel() -> Self {
        Self::BASE
    }
    /// Bright steel with very fine lines: blades and needles.
    pub const fn polished_steel() -> Self {
        Self { roughness: 0.16, relief: 0.4, age: 0.2, color: srgb(212, 214, 217), ..Self::BASE }
    }
    /// Dark oxide steel. The edges become bright.
    pub const fn dark_steel() -> Self {
        Self {
            kind: Kind::Paint,
            color: srgb(44, 45, 48),
            second: srgb(150, 150, 152),
            roughness: 0.42,
            relief: 0.35,
            age: 0.3,
            ..Self::BASE
        }
    }
    /// Nickel or chrome plate.
    pub const fn chrome() -> Self {
        Self { roughness: 0.09, relief: 0.15, age: 0.15, color: srgb(208, 210, 212), ..Self::BASE }
    }
    pub const fn brass() -> Self {
        Self {
            color: srgb(214, 172, 96),
            second: srgb(104, 72, 34),
            roughness: 0.24,
            relief: 0.6,
            ..Self::BASE
        }
    }

    // ---- wood
    pub const fn beech() -> Self {
        Self {
            kind: Kind::Wood,
            color: srgb(205, 160, 114),
            second: srgb(164, 113, 72),
            roughness: 0.5,
            gloss: 0.25,
            ..Self::BASE
        }
    }
    pub const fn maple() -> Self {
        Self { color: srgb(222, 188, 146), second: srgb(188, 144, 100), ..Self::beech() }
    }
    pub const fn walnut() -> Self {
        Self { color: srgb(122, 82, 54), second: srgb(66, 40, 25), ..Self::beech() }
    }
    /// Red-brown hardwood: good handles and burnishers.
    pub const fn rosewood() -> Self {
        Self { color: srgb(126, 62, 38), second: srgb(52, 22, 16), gloss: 0.5, ..Self::beech() }
    }
    pub const fn oak() -> Self {
        Self { color: srgb(188, 145, 96), second: srgb(132, 90, 52), scale: 1.3, ..Self::beech() }
    }

    // ---- other
    pub const fn plastic(color: Color) -> Self {
        Self {
            kind: Kind::Plastic,
            color,
            second: srgb(150, 146, 140),
            roughness: 0.42,
            ..Self::BASE
        }
    }
    pub const fn rubber(color: Color) -> Self {
        Self { roughness: 0.75, relief: 1.6, ..Self::plastic(color) }
    }
    /// Flat black ink for numbers and marks.
    pub const fn ink() -> Self {
        Self { roughness: 0.6, relief: 0.3, age: 0.2, ..Self::plastic(srgb(20, 20, 22)) }
    }
    /// Paint on metal.
    pub const fn paint(color: Color) -> Self {
        Self {
            kind: Kind::Paint,
            color,
            second: srgb(176, 176, 178),
            roughness: 0.35,
            relief: 0.5,
            gloss: 0.4,
            ..Self::BASE
        }
    }
    pub const fn fibre(color: Color) -> Self {
        Self { kind: Kind::Fibre, color, second: srgb(214, 190, 140), roughness: 0.7, ..Self::BASE }
    }
    pub const fn sponge() -> Self {
        Self {
            kind: Kind::Sponge,
            color: srgb(226, 188, 104),
            second: srgb(138, 92, 38),
            roughness: 0.9,
            ..Self::BASE
        }
    }
    pub const fn bone() -> Self {
        Self {
            kind: Kind::Bone,
            color: srgb(238, 226, 200),
            second: srgb(186, 158, 118),
            roughness: 0.3,
            gloss: 0.35,
            ..Self::BASE
        }
    }
    /// Sandpaper. A `scale` of 1.0 is about grit 180.
    pub const fn sandpaper() -> Self {
        Self {
            kind: Kind::Abrasive,
            color: srgb(168, 108, 74),
            second: srgb(92, 52, 34),
            roughness: 0.8,
            ..Self::BASE
        }
    }
    pub const fn granite() -> Self {
        Self {
            kind: Kind::Stone,
            color: srgb(158, 154, 150),
            second: srgb(44, 43, 45),
            roughness: 0.14,
            ..Self::BASE
        }
    }
    pub const fn cutting_mat(half_size: Vec3) -> Self {
        Self {
            kind: Kind::Mat,
            color: srgb(28, 84, 66),
            second: srgb(214, 206, 150),
            roughness: 0.62,
            half_size,
            ..Self::BASE
        }
    }
    pub const fn leather(color: Color, second: Color) -> Self {
        Self { kind: Kind::Leather, color, second, roughness: 0.55, ..Self::BASE }
    }

    // ---- changes
    pub const fn along(mut self, grain: Vec3) -> Self {
        self.grain = grain;
        self
    }
    /// The lines go around this direction.
    pub const fn around(mut self, axis: Vec3) -> Self {
        self.grain = axis;
        self.turned = true;
        self
    }
    /// The axis of a turned part goes through this point.
    pub const fn centred(mut self, centre: Vec3) -> Self {
        self.centre = Some(centre);
        self
    }
    pub const fn seed(mut self, seed: f32) -> Self {
        self.seed = seed;
        self
    }
    pub const fn age(mut self, age: f32) -> Self {
        self.age = age;
        self
    }
    pub const fn roughness(mut self, roughness: f32) -> Self {
        self.roughness = roughness;
        self
    }
    pub const fn relief(mut self, relief: f32) -> Self {
        self.relief = relief;
        self
    }
    pub const fn scale(mut self, scale: f32) -> Self {
        self.scale = scale;
        self
    }
    pub const fn gloss(mut self, gloss: f32) -> Self {
        self.gloss = gloss;
        self
    }
    pub const fn colors(mut self, color: Color, second: Color) -> Self {
        self.color = color;
        self.second = second;
        self
    }

    pub(crate) const fn baked(mut self) -> Self {
        self.baked = true;
        self
    }

    pub fn to_material(self) -> ToolMaterial {
        let metal = self.kind == Kind::Metal;
        // The shader sets the values for each point. These only switch the shader parts on.
        let base = StandardMaterial {
            base_color: self.color,
            metallic: if metal { 1.0 } else { 0.0 },
            perceptual_roughness: self.roughness,
            clearcoat: if self.gloss > 0.0 { self.gloss } else { 0.0 },
            clearcoat_perceptual_roughness: 0.2,
            anisotropy_strength: if metal { 0.5 } else { 0.0 },
            ..default()
        };
        ExtendedMaterial { base, extension: SurfaceExt { params: self.into(), ..default() } }
    }

    /// The same for a tool in the hand: the player sees the work through it. `point` is the point
    /// of the tool in the space of the part.
    pub fn to_clear_material(self, point: Vec3) -> ToolMaterial {
        let mut material = self.to_material();
        // It needs no order of the parts, and the samples of a pixel make it even.
        material.base.alpha_mode = AlphaMode::AlphaToCoverage;
        material.extension.params.point = point.extend(1.0);
        material
    }
}

#[derive(Clone, Copy, Debug, Default, ShaderType, Reflect)]
pub struct SurfaceParams {
    color: Vec4,
    second: Vec4,
    /// xyz: direction. w: 1 when turned.
    grain: Vec4,
    /// xyz: half size. w: seed.
    size_seed: Vec4,
    /// xyz: a point on the axis. w: shine of the mask.
    centre: Vec4,
    roughness: f32,
    relief: f32,
    scale: f32,
    age: f32,
    gloss: f32,
    kind: u32,
    pad_a: u32,
    pad_b: u32,
    /// xyz: the point of the tool in the space of the part. w: 1 for a tool in the hand.
    point: Vec4,
}

impl From<Surface> for SurfaceParams {
    fn from(s: Surface) -> Self {
        let linear = |c: Color| LinearRgba::from(c).to_vec4();
        Self {
            color: linear(s.color),
            second: linear(s.second),
            grain: s.grain.normalize_or(Vec3::Y).extend(if s.turned { 1.0 } else { 0.0 }),
            size_seed: s.half_size.extend(s.seed),
            centre: s.centre.unwrap_or(Vec3::ZERO).extend(s.mask_shine),
            roughness: s.roughness,
            relief: s.relief,
            scale: s.scale.max(0.01),
            age: s.age,
            gloss: s.gloss,
            kind: s.kind as u32,
            pad_a: 0,
            pad_b: 0,
            point: Vec4::ZERO,
        }
    }
}

#[derive(Asset, AsBindGroup, Reflect, Clone, Debug, Default)]
#[bind_group_data(SurfaceKey)]
pub struct SurfaceExt {
    #[uniform(100)]
    pub params: SurfaceParams,
    #[texture(101)]
    #[sampler(104)]
    pub(crate) top_color: Option<Handle<Image>>,
    #[texture(102)]
    pub(crate) top_shape: Option<Handle<Image>>,
    #[texture(103)]
    pub(crate) fine_wood: Option<Handle<Image>>,
}

/// The top of the bench has its own small shader program.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(C)]
pub struct SurfaceKey {
    baked: bool,
}

impl From<&SurfaceExt> for SurfaceKey {
    fn from(surface: &SurfaceExt) -> Self {
        Self { baked: surface.top_color.is_some() }
    }
}

const SHADER: &str = "embedded://tool_models/surface.wesl";

impl MaterialExtension for SurfaceExt {
    fn fragment_shader() -> ShaderRef {
        SHADER.into()
    }

    fn specialize(
        _: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        key: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        if let Some(fragment) = &mut descriptor.fragment
            && key.bind_group_data.baked
        {
            fragment.shader_defs.push("BAKED_WOOD".into());
        }
        Ok(())
    }
}

pub(crate) fn add_surface(app: &mut App) {
    crate::bake::add_bake(app);
    embedded_asset!(app, "surface.wesl");
    app.add_plugins(MaterialPlugin::<ToolMaterial>::default());
}
