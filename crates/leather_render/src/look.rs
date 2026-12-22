//! The base look of each leather.

use bevy::prelude::*;
use leather_data::Leather;

/// The colour and the surface of one leather, before all work on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LeatherLook {
    pub color: Color,
    /// The usual size of the soft pebbles.
    pub grain_mm: f32,
    /// How many of the possible places have a pore. 0 to 1.
    pub pores: f32,
    pub roughness: f32,
}

impl LeatherLook {
    /// Undyed vegetable-tanned leather.
    pub const VEG_TAN: Self =
        Self { color: Color::srgb_u8(205, 171, 135), grain_mm: 0.6, pores: 0.85, roughness: 0.56 };

    /// Other leathers look like vegetable-tanned leather until they get their own look.
    pub fn for_leather(leather: &Leather) -> Self {
        match leather.id.as_str() {
            // Dark brown with wax.
            "pull_up" => Self {
                color: Color::srgb_u8(92, 57, 37),
                grain_mm: 0.7,
                pores: 0.35,
                roughness: 0.46,
            },
            // Light brown and sanded.
            "carpincho" => Self {
                color: Color::srgb_u8(176, 128, 84),
                grain_mm: 0.35,
                pores: 0.5,
                roughness: 0.86,
            },
            _ => Self::VEG_TAN,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use leather_data::catalog;

    #[test]
    fn the_first_leathers_have_different_colors() {
        let look = |id| LeatherLook::for_leather(catalog().leather(id).unwrap());
        assert_eq!(look("veg_tan"), LeatherLook::VEG_TAN);
        assert_ne!(look("pull_up").color, look("carpincho").color);
        assert_ne!(look("pull_up").color, LeatherLook::VEG_TAN.color);
    }
}
