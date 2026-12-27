//! What the screens are made of: leather, paper, brass and thread. A shader draws them, so they
//! are sharp in each window size.
//!
//! Add `Skin` to a node. Its `border_radius` gives the corners. `Skin` can change at any time.

use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::image::{
    CompressedImageFormats, ImageAddressMode, ImageSampler, ImageSamplerDescriptor, ImageType,
};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::render_resource::{AsBindGroup, ShaderType};
use bevy::shader::ShaderRef;

use crate::settings::Settings;
use crate::theme::{BLACK, CREAM, DARK, GOLD, INK, PAPER, RED, TAN, WOOD};

pub(crate) struct SkinPlugin;

impl Plugin for SkinPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "shaders/skin.wesl");
        app.add_plugins(UiMaterialPlugin::<SkinMaterial>::default()).init_resource::<Skins>();
    }
}

/// The colour of a piece of leather.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Hide {
    /// The large panels. Use light text on it.
    Dark,
    /// Straps, tabs and normal buttons. Use dark text on it.
    Tan,
    /// The one main action. Use light text on it.
    Red,
}

/// The state of a control.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Light {
    #[default]
    Rest,
    /// The mouse is on it.
    Lit,
    Pressed,
    /// It does not work now.
    Off,
}

/// The surface below a row of stitches, or below a star.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Ground {
    Paper,
    Dark,
    Tan,
}

#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[require(Node)]
pub enum Skin {
    /// A piece of leather. `seam` is the distance of the stitches from the edge. 0: no stitches.
    Leather {
        hide: Hide,
        light: Light,
        seam: u8,
        selected: bool,
    },
    Paper {
        light: Light,
        selected: bool,
    },
    /// A paper tag with cut corners and a brass eyelet at the top.
    Tag,
    Rivet,
    Coin,
    Star {
        earned: bool,
        on: Ground,
    },
    /// A row of stitches. `weak` marks the part to practise.
    Row {
        all: u32,
        done: u32,
        on: Ground,
        weak: bool,
    },
    /// A straight seam along the longer side of the node.
    Seam,
    /// The way between two levels. `sewn`: the player finished it.
    Thread {
        down: bool,
        sewn: bool,
    },
    /// The way at the end of a row of levels.
    Turn {
        right: bool,
        sewn: bool,
    },
    /// Shows the next place. `moves`: it becomes larger and smaller.
    Ring {
        moves: bool,
    },
    /// Points to the right. Turn it with `UiTransform`.
    Arrow,
    /// A place cut into leather or paper.
    Socket {
        on: Ground,
    },
    /// The bench behind a full screen.
    Wood,
    /// Nothing is visible.
    Bare,
}

impl Skin {
    pub fn leather(hide: Hide) -> Self {
        Self::Leather { hide, light: Light::Rest, seam: 0, selected: false }
    }

    pub fn sewn(hide: Hide, seam: u8) -> Self {
        Self::Leather { hide, light: Light::Rest, seam, selected: false }
    }

    /// The same material in a different light. Only leather and paper have a light.
    pub fn in_light(self, light: Light) -> Self {
        match self {
            Self::Leather { hide, seam, selected, .. } => {
                Self::Leather { hide, light, seam, selected }
            }
            Self::Paper { selected, .. } => Self::Paper { light, selected },
            other => other,
        }
    }

    pub fn select(self, selected: bool) -> Self {
        match self {
            Self::Leather { hide, light, seam, .. } => {
                Self::Leather { hide, light, seam, selected }
            }
            Self::Paper { light, .. } => Self::Paper { light, selected },
            other => other,
        }
    }

    pub const PAPER: Self = Self::Paper { light: Light::Rest, selected: false };

    /// A row for `done` of `all`. A long row shows `most` stitches, and each is a part of the work.
    pub fn row(done: usize, all: usize, most: usize, on: Ground) -> Self {
        let shown = all.clamp(1, most.max(1));
        let done = done.min(all);
        // The row is full only when all is done, and not empty when something is done.
        let sewn = match done * shown / all.max(1) {
            0 if done > 0 => 1,
            sewn => sewn,
        };
        Self::Row { all: shown as u32, done: sewn as u32, on, weak: false }
    }

    fn material(self, scale: f32, grain: Handle<Image>) -> SkinMaterial {
        const CLEAR: Color = Color::NONE;
        let mut m = SkinMaterial { grain, ..default() };
        let bright = |color: Color, by: f32| {
            let c = color.to_linear();
            Color::linear_rgba(c.red * by, c.green * by, c.blue * by, c.alpha)
        };
        let of_light = |light| match light {
            Light::Rest => 1.0,
            Light::Lit => 1.22,
            Light::Pressed => 0.78,
            Light::Off => 0.62,
        };
        let (color, other, seam, stitch, strength, kind) = match self {
            Self::Leather { hide, light, seam, selected } => {
                let (color, strength) = match hide {
                    Hide::Dark => (DARK, 0.62),
                    Hide::Tan => (TAN, 0.40),
                    Hide::Red => (RED, 0.42),
                };
                let thread = if light == Light::Off { CREAM.with_alpha(0.45) } else { CREAM };
                let stitch = if seam > 8 { 10.5 } else { 7.5 };
                let color = bright(color, of_light(light));
                // The light of the lamp moves across the main button from time to time.
                let glints = hide == Hide::Red && seam > 0 && light != Light::Off;
                let kind = [0, selected.into(), glints.into(), 0];
                (color, thread, f32::from(seam), stitch, strength, kind)
            }
            Self::Paper { light, selected } => {
                let by = match light {
                    Light::Lit => 1.10,
                    Light::Off => 0.80,
                    _ => 1.0,
                };
                (bright(PAPER, by), RED, 0.0, 0.0, 0.10, [1, selected.into(), 0, 0])
            }
            Self::Tag => (PAPER, RED, 0.0, 0.0, 0.10, [2, 0, 0, 0]),
            Self::Rivet => (GOLD, CLEAR, 0.0, 0.0, 0.0, [3, 0, 0, 0]),
            Self::Coin => (GOLD, CLEAR, 0.0, 0.0, 0.0, [3, 1, 0, 0]),
            Self::Star { earned, on } => {
                let (fill, line) = match on {
                    Ground::Paper => (INK.with_alpha(0.12), INK.with_alpha(0.62)),
                    _ => (BLACK.with_alpha(0.32), CREAM.with_alpha(0.50)),
                };
                (fill, line, 0.0, 0.0, 0.0, [4, earned.into(), 0, 0])
            }
            Self::Row { all, done, on, weak } => {
                let (color, rest) = match on {
                    Ground::Paper => (RED, INK.with_alpha(0.26)),
                    Ground::Dark if weak => (Color::srgb_u8(240, 160, 96), BLACK.with_alpha(0.55)),
                    Ground::Dark => (CREAM, BLACK.with_alpha(0.55)),
                    Ground::Tan => (CREAM, BLACK.with_alpha(0.75)),
                };
                (color, rest, 0.0, 0.0, 0.0, [5, all, done, (on == Ground::Tan).into()])
            }
            Self::Seam => (CREAM, CREAM, 0.0, 9.0, 0.0, [6, 0, 0, 0]),
            Self::Thread { down, sewn } => {
                (CREAM, CREAM, 0.0, 0.0, 0.0, [7, down.into(), sewn.into(), 0])
            }
            Self::Turn { right, sewn } => {
                (CREAM, CREAM, 0.0, 0.0, 0.0, [8, right.into(), sewn.into(), 0])
            }
            Self::Ring { moves } => (GOLD, CLEAR, 0.0, 0.0, 0.0, [9, moves.into(), 0, 0]),
            Self::Arrow => (GOLD, CLEAR, 0.0, 0.0, 0.0, [10, 0, 0, 0]),
            Self::Socket { on } => {
                let (fill, line) = match on {
                    Ground::Paper => (INK.with_alpha(0.16), Color::WHITE.with_alpha(0.5)),
                    _ => (BLACK.with_alpha(0.34), CREAM.with_alpha(0.16)),
                };
                (fill, line, 0.0, 0.0, 0.0, [11, 0, 0, 0])
            }
            Self::Wood => (WOOD, CLEAR, 0.0, 0.0, 0.0, [12, 0, 0, 0]),
            Self::Bare => (CLEAR, CLEAR, 0.0, 0.0, 0.0, [13, 0, 0, 0]),
        };
        m.params = SkinParams {
            color: color.to_linear(),
            other: other.to_linear(),
            size: Vec4::new(scale, seam, stitch, strength),
            kind: UVec4::from_array(kind),
            more: Vec4::ZERO,
        };
        m
    }
}

#[derive(Clone, Copy, Debug, Default, ShaderType)]
struct SkinParams {
    color: LinearRgba,
    other: LinearRgba,
    size: Vec4,
    kind: UVec4,
    /// x is 1 when nothing must move. The other numbers are free.
    more: Vec4,
}

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug, Default)]
pub(crate) struct SkinMaterial {
    #[uniform(0)]
    params: SkinParams,
    #[texture(1)]
    #[sampler(2)]
    grain: Handle<Image>,
}

impl UiMaterial for SkinMaterial {
    fn fragment_shader() -> ShaderRef {
        "embedded://game_ui/shaders/skin.wesl".into()
    }
}

/// One material for each different skin. Equal skins share it.
#[derive(Resource)]
pub(crate) struct Skins {
    grain: Handle<Image>,
    scale: f32,
    still: bool,
    made: HashMap<Skin, Handle<SkinMaterial>>,
}

impl FromWorld for Skins {
    fn from_world(world: &mut World) -> Self {
        let sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_u: ImageAddressMode::Repeat,
            address_mode_v: ImageAddressMode::Repeat,
            ..ImageSamplerDescriptor::linear()
        });
        let grain = Image::from_buffer(
            include_bytes!("../assets/skin/grain.png"),
            ImageType::Extension("png"),
            CompressedImageFormats::NONE,
            // The numbers are heights, not colours.
            false,
            sampler,
            RenderAssetUsages::RENDER_WORLD,
        )
        .expect("a correct picture");
        let grain = world.resource_mut::<Assets<Image>>().add(grain);
        Self { grain, scale: 1.0, still: false, made: HashMap::default() }
    }
}

/// With "Less movement" in the settings, no light moves on the materials.
pub(crate) fn keep_still(
    settings: Res<Settings>,
    mut skins: ResMut<Skins>,
    mut materials: ResMut<Assets<SkinMaterial>>,
) {
    if skins.still == settings.less_motion {
        return;
    }
    skins.still = settings.less_motion;
    for handle in skins.made.values() {
        if let Some(mut material) = materials.get_mut(handle) {
            material.params.more.x = f32::from(u8::from(skins.still));
        }
    }
}

pub(crate) fn dress(
    mut commands: Commands,
    mut skins: ResMut<Skins>,
    mut materials: ResMut<Assets<SkinMaterial>>,
    changed: Query<(Entity, &Skin), Changed<Skin>>,
    sizes: Query<&ComputedNode, With<Skin>>,
) {
    let scale = sizes
        .iter()
        .find(|node| node.size().x > 0.0)
        .map(|node| 1.0 / node.inverse_scale_factor)
        .filter(|scale| scale.is_finite());
    let skins = skins.bypass_change_detection();
    if let Some(scale) = scale
        && scale != skins.scale
    {
        skins.scale = scale;
        for handle in skins.made.values() {
            if let Some(mut material) = materials.get_mut(handle) {
                material.params.size.x = scale;
            }
        }
    }
    let Skins { grain, scale, still, made } = skins;
    for (entity, skin) in &changed {
        let handle = made.entry(*skin).or_insert_with(|| {
            let mut material = skin.material(*scale, grain.clone());
            material.params.more.x = f32::from(u8::from(*still));
            materials.add(material)
        });
        commands.entity(entity).insert(MaterialNode(handle.clone()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sewn(done: usize, all: usize) -> (u32, u32) {
        match Skin::row(done, all, 40, Ground::Paper) {
            Skin::Row { all, done, .. } => (done, all),
            _ => unreachable!(),
        }
    }

    #[test]
    fn a_short_row_has_one_stitch_for_each_part() {
        assert_eq!(sewn(15, 36), (15, 36));
        assert_eq!(sewn(0, 0), (0, 1));
    }

    #[test]
    fn a_long_row_is_full_only_at_the_end() {
        assert_eq!(sewn(0, 200), (0, 40));
        assert_eq!(sewn(1, 200), (1, 40));
        assert_eq!(sewn(199, 200), (39, 40));
        assert_eq!(sewn(200, 200), (40, 40));
        assert_eq!(sewn(300, 200), (40, 40));
    }
}
