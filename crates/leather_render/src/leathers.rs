//! The look of leathers 4 to 24. Change the numbers here to change one leather.
//! Colours are examples: most of these leathers are sold in many colours.

use bevy::prelude::*;

use crate::look::{Hair, LeatherLook, Surface};

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::srgb_u8(r, g, b)
}

/// The start for a leather with colour through all of it.
const CHROME: LeatherLook = LeatherLook {
    surface: Surface::Fine,
    pores: 0.5,
    uneven: 0.25,
    wet: 0.2,
    dye: 0.35,
    smoothest: 0.24,
    loose: 0.9,
    ..LeatherLook::VEG_TAN
};

/// The start for a dense leather that takes water and dye.
const VEGETABLE: LeatherLook = LeatherLook {
    surface: Surface::Fine,
    pores: 0.6,
    uneven: 0.7,
    wet: 0.8,
    dye: 0.8,
    smoothest: 0.24,
    loose: 0.85,
    ..LeatherLook::VEG_TAN
};

/// The look of a leather that is not in the first three.
pub fn later_look(id: &str) -> Option<LeatherLook> {
    Some(match id {
        // Round, deep bumps.
        "pebbled_cowhide" => LeatherLook {
            surface: Surface::Pebble,
            color: rgb(134, 114, 97),
            deep: rgb(98, 80, 66),
            core: rgb(158, 142, 126),
            grain_mm: 1.75,
            relief_mm: 0.18,
            crease_mm: 1.5,
            roughness: 0.50,
            ..CHROME
        },
        // Long loose fibres on the two sides.
        "suede_split" => LeatherLook {
            surface: Surface::Nap,
            color: rgb(116, 82, 58),
            deep: rgb(46, 29, 19),
            core: rgb(116, 84, 60),
            grain_mm: 0.95,
            relief_mm: 0.075,
            crease_mm: 0.0,
            roughness: 0.95,
            wet: 0.9,
            dye: 1.0,
            loose: 1.25,
            pores: 0.0,
            ..CHROME
        },
        // Very short fibres, like velvet.
        "nubuck" => LeatherLook {
            surface: Surface::Nap,
            color: rgb(172, 137, 97),
            deep: rgb(112, 82, 53),
            core: rgb(168, 138, 104),
            grain_mm: 0.32,
            relief_mm: 0.016,
            crease_mm: 0.0,
            roughness: 0.93,
            wet: 1.0,
            dye: 1.0,
            pores: 0.55,
            ..CHROME
        },
        // Small, deep and round grain with some shine.
        "goatskin" => LeatherLook {
            surface: Surface::Pebble,
            color: rgb(98, 26, 27),
            deep: rgb(56, 8, 10),
            core: rgb(136, 60, 54),
            grain_mm: 0.80,
            relief_mm: 0.075,
            crease_mm: 1.2,
            pores: 0.8,
            roughness: 0.40,
            wet: 0.45,
            dye: 0.5,
            ..CHROME
        },
        // Crocodile scales from a machine, with dark grooves.
        "embossed_cowhide" => LeatherLook {
            surface: Surface::Crocodile,
            color: rgb(84, 48, 30),
            deep: rgb(26, 13, 8),
            core: rgb(176, 134, 96),
            grain_mm: 9.5,
            relief_mm: 0.30,
            crease_mm: 1.0,
            roughness: 0.32,
            wet: 0.5,
            dye: 0.6,
            ..VEGETABLE
        },
        // Very fine and tight.
        "calfskin" => LeatherLook {
            color: rgb(130, 78, 45),
            deep: rgb(70, 36, 18),
            core: rgb(168, 118, 80),
            grain_mm: 0.22,
            relief_mm: 0.006,
            crease_mm: 0.9,
            pores: 0.9,
            roughness: 0.36,
            ..CHROME
        },
        // Large, bold grain with much oil.
        "water_buffalo" => LeatherLook {
            surface: Surface::Pebble,
            color: rgb(80, 54, 36),
            deep: rgb(38, 20, 11),
            core: rgb(140, 98, 64),
            grain_mm: 2.9,
            relief_mm: 0.20,
            crease_mm: 1.6,
            pores: 0.9,
            roughness: 0.44,
            wax: 0.55,
            uneven: 0.9,
            wet: 0.45,
            dye: 0.5,
            ..VEGETABLE
        },
        // Smooth, waxy and matte.
        "bridle" => LeatherLook {
            color: rgb(68, 41, 26),
            deep: rgb(32, 17, 10),
            core: rgb(148, 104, 68),
            grain_mm: 0.42,
            relief_mm: 0.0035,
            crease_mm: 0.7,
            pores: 0.55,
            roughness: 0.50,
            uneven: 0.4,
            wet: 0.5,
            dye: 0.5,
            loose: 0.7,
            ..VEGETABLE
        },
        // Tallow makes the colour change from place to place.
        "harness" => LeatherLook {
            color: rgb(134, 85, 50),
            deep: rgb(76, 41, 21),
            core: rgb(172, 118, 72),
            grain_mm: 0.48,
            relief_mm: 0.006,
            crease_mm: 0.8,
            pores: 0.7,
            roughness: 0.33,
            uneven: 1.7,
            wet: 0.5,
            dye: 0.6,
            loose: 0.65,
            ..VEGETABLE
        },
        // Tight grain, full of oil.
        "latigo" => LeatherLook {
            color: rgb(80, 30, 26),
            deep: rgb(48, 12, 11),
            core: rgb(146, 92, 74),
            grain_mm: 0.55,
            relief_mm: 0.009,
            crease_mm: 0.8,
            pores: 0.6,
            roughness: 0.38,
            wax: 0.35,
            uneven: 0.8,
            wet: 0.4,
            dye: 0.5,
            ..VEGETABLE
        },
        // Short hair that lies flat, brown and white.
        "hair_on_cowhide" => LeatherLook {
            surface: Surface::Hair,
            color: rgb(96, 60, 38),
            deep: rgb(36, 22, 14),
            core: rgb(170, 172, 168),
            grain_mm: 1.0,
            crease_mm: 0.0,
            roughness: 0.70,
            wet: 0.5,
            dye: 0.3,
            hair: Some(Hair {
                length_mm: 14.0,
                width_mm: 0.12,
                per_mm2: 9.0,
                fibres: 2.0,
                lie: 0.93,
                curl_mm: 0.0,
                lock_mm: 5.0,
                color: rgb(76, 46, 29),
                spots: rgb(232, 222, 205),
                spotted: 0.42,
            }),
            ..CHROME
        },
        // Pale, hard and a little clear.
        "rawhide" => LeatherLook {
            surface: Surface::Rawhide,
            color: rgb(208, 184, 142),
            deep: rgb(140, 98, 54),
            core: rgb(226, 196, 140),
            grain_mm: 1.0,
            relief_mm: 0.05,
            crease_mm: 0.0,
            pores: 0.45,
            roughness: 0.28,
            uneven: 0.7,
            wet: 0.55,
            dye: 0.7,
            loose: 0.35,
            ..VEGETABLE
        },
        // Thin, tight and natural.
        "kangaroo" => LeatherLook {
            color: rgb(148, 102, 62),
            deep: rgb(84, 50, 26),
            core: rgb(190, 142, 96),
            grain_mm: 0.36,
            relief_mm: 0.015,
            crease_mm: 0.8,
            pores: 0.75,
            roughness: 0.42,
            uneven: 1.1,
            ..VEGETABLE
        },
        // Soft and thick, with a loose grain.
        "deerskin" => LeatherLook {
            surface: Surface::Pebble,
            color: rgb(184, 148, 98),
            deep: rgb(150, 115, 70),
            core: rgb(218, 182, 124),
            grain_mm: 1.15,
            relief_mm: 0.085,
            crease_mm: 1.8,
            pores: 0.7,
            roughness: 0.66,
            uneven: 0.7,
            wet: 0.7,
            dye: 0.8,
            loose: 1.2,
            ..CHROME
        },
        // Sheepskin with its wool.
        "shearling" => LeatherLook {
            surface: Surface::Hair,
            color: rgb(214, 200, 172),
            deep: rgb(170, 148, 116),
            core: rgb(196, 152, 104),
            grain_mm: 1.0,
            crease_mm: 0.0,
            roughness: 0.95,
            wet: 0.4,
            dye: 0.6,
            loose: 1.2,
            hair: Some(Hair {
                length_mm: 13.0,
                width_mm: 0.17,
                per_mm2: 8.0,
                fibres: 3.0,
                lie: 0.05,
                curl_mm: 1.15,
                lock_mm: 3.0,
                color: rgb(242, 228, 198),
                spots: rgb(224, 206, 172),
                spotted: 0.3,
            }),
            ..CHROME
        },
        // A black mirror.
        "patent" => LeatherLook {
            surface: Surface::Patent,
            color: rgb(14, 13, 15),
            deep: rgb(6, 6, 7),
            core: rgb(128, 126, 122),
            grain_mm: 1.0,
            crease_mm: 1.1,
            roughness: 0.06,
            smoothest: 0.045,
            uneven: 0.0,
            wet: 0.0,
            dye: 0.0,
            ..CHROME
        },
        // Bumps where the feathers were.
        "ostrich" => LeatherLook {
            surface: Surface::Quill,
            color: rgb(142, 91, 54),
            deep: rgb(66, 35, 17),
            core: rgb(178, 128, 86),
            grain_mm: 7.6,
            relief_mm: 0.62,
            crease_mm: 1.0,
            pores: 0.88,
            roughness: 0.42,
            uneven: 0.6,
            ..CHROME
        },
        // No grain and a deep shine.
        "shell_cordovan" => LeatherLook {
            surface: Surface::Shell,
            color: rgb(60, 19, 19),
            deep: rgb(30, 7, 8),
            core: rgb(150, 92, 66),
            grain_mm: 1.0,
            crease_mm: 6.0,
            roughness: 0.17,
            smoothest: 0.10,
            uneven: 0.6,
            wet: 0.6,
            dye: 0.5,
            loose: 0.45,
            ..VEGETABLE
        },
        // Thin, silky and very soft. The pores are in rows.
        "lambskin_nappa" => LeatherLook {
            color: rgb(52, 72, 82),
            deep: rgb(24, 35, 41),
            core: rgb(92, 110, 118),
            grain_mm: 0.30,
            relief_mm: 0.005,
            crease_mm: 1.6,
            pores: 0.55,
            roughness: 0.40,
            loose: 1.1,
            ..CHROME
        },
        // Small flat pebbles, as on a black jacket.
        "garment_cowhide" => LeatherLook {
            surface: Surface::Pebble,
            color: rgb(36, 33, 33),
            deep: rgb(12, 11, 11),
            core: rgb(66, 64, 66),
            grain_mm: 1.05,
            relief_mm: 0.062,
            crease_mm: 1.6,
            pores: 0.6,
            roughness: 0.42,
            loose: 1.05,
            ..CHROME
        },
        // Thick, pale and pressed flat by rollers.
        "sole_leather" => LeatherLook {
            color: rgb(180, 143, 103),
            deep: rgb(120, 84, 50),
            core: rgb(206, 158, 108),
            grain_mm: 0.60,
            relief_mm: 0.006,
            crease_mm: 0.9,
            pores: 0.85,
            roughness: 0.38,
            uneven: 1.3,
            wet: 1.0,
            dye: 1.0,
            loose: 0.55,
            ..VEGETABLE
        },
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use leather_data::{Leather, Reaction, catalog};

    /// All leathers after the first three.
    fn later() -> Vec<(&'static Leather, LeatherLook)> {
        let first = ["veg_tan", "pull_up", "carpincho"];
        let later = catalog().leathers.iter().filter(|l| !first.contains(&l.id.as_str()));
        let look = |l: &Leather| later_look(&l.id).unwrap_or_else(|| panic!("no look: {}", l.id));
        later.map(|l| (l, look(l))).collect()
    }

    #[test]
    fn each_later_leather_has_its_own_look() {
        let looks = later();
        assert_eq!(looks.len(), 21);
        for (i, (leather, look)) in looks.iter().enumerate() {
            assert!(looks[..i].iter().all(|(_, other)| other != look), "{}", leather.id);
        }
    }

    #[test]
    fn the_look_agrees_with_the_facts() {
        for (leather, look) in later() {
            let id = &leather.id;
            let has = |reaction| leather.reactions.contains(&reaction);
            assert_eq!(has(Reaction::Hair), look.hair.is_some(), "{id}");
            assert_eq!(has(Reaction::Gloss), look.surface == Surface::Patent, "{id}");
            assert_eq!(has(Reaction::Rolls), look.surface == Surface::Shell, "{id}");
            assert!(!has(Reaction::PullUp) || look.wax > 0.0, "{id}");
            assert!(!has(Reaction::DarkensWet) || look.wet >= 0.5, "{id}");
        }
    }

    #[test]
    fn all_numbers_are_in_their_limits() {
        for (leather, look) in later() {
            let id = &leather.id;
            for part in [look.pores, look.wax, look.wet, look.dye] {
                assert!((0.0..=1.0).contains(&part), "{id}");
            }
            assert!(look.grain_mm > 0.1 && look.relief_mm < 1.0, "{id}");
            assert!(look.smoothest <= look.roughness, "{id}");
        }
    }
}
