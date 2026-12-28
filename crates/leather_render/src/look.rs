//! The base look of each leather.

use bevy::prelude::*;
use craft::ecs::Coat;
use leather_data::Leather;

use crate::leathers::later_look;

/// The kind of surface. `surfaces.wesl` has the same numbers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Surface {
    /// The grain of the first three leathers. It is in `leather.wesl`.
    #[default]
    Natural = 0,
    /// Raised cells with creases between them.
    Pebble = 1,
    /// A fine net of skin lines, and small pores.
    Fine = 2,
    /// Loose fibres.
    Nap = 3,
    /// Pressed scales.
    Crocodile = 4,
    /// Skin with bumps from feathers.
    Quill = 5,
    /// No grain. Bends make rolls.
    Shell = 6,
    /// A thick coating.
    Patent = 7,
    /// Hard and a little clear.
    Rawhide = 8,
    /// Hair or wool. `hair.rs` makes the strands.
    Hair = 9,
}

/// Strands on the top of the leather. All lengths are in mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hair {
    pub length_mm: f32,
    pub width_mm: f32,
    pub per_mm2: f32,
    /// Each strand is a flat bundle of this many fibres.
    pub fibres: f32,
    /// 0 stands up, 1 lies flat along piece +x.
    pub lie: f32,
    /// The radius of the curls. 0 is straight hair.
    pub curl_mm: f32,
    /// Strands in groups of this size have the same direction and curl.
    pub lock_mm: f32,
    pub color: Color,
    /// The colour of spots, and how much of the hide has them, 0 to 1.
    pub spots: Color,
    pub spotted: f32,
}

/// The colour and the surface of one leather, before all work on it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LeatherLook {
    pub color: Color,
    /// The usual size of the soft pebbles.
    pub grain_mm: f32,
    /// How many of the possible places have a pore. 0 to 1.
    pub pores: f32,
    pub roughness: f32,
    /// Oil and wax: soft shine, and light areas where the leather bends. 0 to 1.
    pub wax: f32,
    /// A sanded surface with pores in groups of 5 or 6. 0 to 1.
    pub nap: f32,
    pub surface: Surface,
    /// The height of the main detail. Only for the later leathers.
    pub relief_mm: f32,
    /// The size of the wrinkles at a bend. 0 is none.
    pub crease_mm: f32,
    /// How uneven the colour is. 1 is undyed leather.
    pub uneven: f32,
    /// How much water makes it darker. Below 0.35, water stays on top as drops.
    pub wet: f32,
    /// How much dye it takes.
    pub dye: f32,
    /// The lowest roughness.
    pub smoothest: f32,
    /// Loose fibres on the cut edge. 0 is dense.
    pub loose: f32,
    /// The colour in creases and pores. Only for the later leathers.
    pub deep: Color,
    /// The colour of the cut edge and of the back. Only for the later leathers.
    pub core: Color,
    /// How much gold foil covers the surface. 0 to 1.
    pub foil: f32,
    pub hair: Option<Hair>,
}

impl LeatherLook {
    /// Undyed vegetable-tanned leather.
    pub const VEG_TAN: Self = Self {
        color: Color::srgb_u8(205, 171, 135),
        grain_mm: 0.6,
        pores: 0.85,
        roughness: 0.56,
        wax: 0.0,
        nap: 0.0,
        surface: Surface::Natural,
        relief_mm: 0.0,
        crease_mm: 0.0,
        uneven: 1.0,
        wet: 1.0,
        dye: 1.0,
        smoothest: 0.42,
        loose: 1.0,
        deep: Color::BLACK,
        core: Color::BLACK,
        foil: 0.0,
        hair: None,
    };

    /// The same leather with a colour over it. The grain and all marks stay.
    pub fn with_coat(self, coat: Coat) -> Self {
        let color = match coat {
            Coat::None => return self,
            Coat::Gold => Color::srgb_u8(222, 176, 78),
            Coat::Blue => Color::srgb_u8(44, 98, 168),
            Coat::Red => Color::srgb_u8(172, 38, 36),
        };
        let deep = color.darker(0.12);
        let foil = if coat == Coat::Gold { 0.9 } else { 0.0 };
        // Wax makes light areas, and uneven colour looks like undyed leather.
        Self { color, deep, foil, wax: 0.0, uneven: 0.2, ..self }
    }

    /// The later leathers are in `leathers.rs`. An unknown leather looks like vegetable-tanned leather.
    pub fn for_leather(leather: &Leather) -> Self {
        match leather.id.as_str() {
            // Dark brown with wax.
            "pull_up" => Self {
                color: Color::srgb_u8(62, 40, 29),
                grain_mm: 0.7,
                pores: 0.35,
                roughness: 0.46,
                wax: 1.0,
                ..Self::VEG_TAN
            },
            // Light brown and sanded.
            "carpincho" => Self {
                color: Color::srgb_u8(178, 134, 92),
                grain_mm: 0.35,
                pores: 0.5,
                roughness: 0.92,
                wax: 0.0,
                nap: 1.0,
                ..Self::VEG_TAN
            },
            id => later_look(id).unwrap_or(Self::VEG_TAN),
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

    #[test]
    fn a_coat_changes_only_the_colour() {
        let look = LeatherLook::VEG_TAN;
        assert_eq!(look.with_coat(Coat::None), look);
        for coat in [Coat::Gold, Coat::Blue, Coat::Red] {
            let new = look.with_coat(coat);
            assert!(new.color != look.color && new.grain_mm == look.grain_mm);
            assert_eq!(new.foil > 0.0, coat == Coat::Gold);
        }
    }
}
