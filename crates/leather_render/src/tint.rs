//! The colours that the player selected for the dye, the thread, the edge paint and the metal.

use bevy::prelude::*;
use craft::ItemWork;
use leather_data::{ColorUse, catalog};

/// sRGB, as in the data. The default has the usual colours.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tint {
    pub dye: [u8; 3],
    pub thread: [u8; 3],
    pub edge: [u8; 3],
    /// `None`: each part has its own metal.
    pub metal: Option<MetalTint>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MetalTint {
    pub rgb: [u8; 3],
    pub roughness: f32,
}

impl Default for Tint {
    fn default() -> Self {
        Self::new(|what| catalog().color(what, None))
    }
}

impl Tint {
    pub fn of(work: &ItemWork) -> Self {
        Self::new(|what| Some(work.color_for(what)))
    }

    fn new(color: impl Fn(ColorUse) -> Option<&'static leather_data::Color>) -> Self {
        let rgb = |what| color(what).and_then(|c| c.rgb).unwrap_or_default();
        Self {
            dye: rgb(ColorUse::Dye),
            thread: rgb(ColorUse::Thread),
            edge: rgb(ColorUse::Edge),
            metal: color(ColorUse::Metal).and_then(MetalTint::new),
        }
    }
}

impl MetalTint {
    pub fn new(color: &leather_data::Color) -> Option<Self> {
        let roughness = color.roughness.unwrap_or(0.3);
        color.rgb.map(|rgb| Self { rgb, roughness })
    }

    pub fn material(self) -> StandardMaterial {
        StandardMaterial {
            base_color: srgb(self.rgb),
            metallic: 1.0,
            perceptual_roughness: self.roughness,
            ..default()
        }
    }
}

pub(crate) fn srgb([r, g, b]: [u8; 3]) -> Color {
    Color::srgb_u8(r, g, b)
}
