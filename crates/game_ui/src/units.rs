//! Lengths, areas and thicknesses in words. All data is in mm. The player selects the units.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Units {
    /// Lengths in cm, areas in dm². Shops in Europe sell leather like this.
    #[default]
    Centimetres,
    /// Lengths in inches, areas in square feet, thicknesses in ounces.
    Inches,
}

const INCH: f32 = 25.4;
const DM2: f32 = 10_000.0;
const SQUARE_FOOT: f32 = 144.0 * INCH * INCH;
/// Leather with a weight of 1 ounce has this thickness.
const OUNCE: f32 = 0.4;

impl Units {
    pub const ALL: [Self; 2] = [Self::Centimetres, Self::Inches];

    pub fn name(self) -> &'static str {
        match self {
            Self::Centimetres => "Centimetres",
            Self::Inches => "Inches",
        }
    }

    /// For example `22.5 cm` or `8 7/8 in`.
    pub fn length(self, mm: f32) -> String {
        format!("{} {}", self.number(mm), self.sign())
    }

    /// For example `30 x 20 cm`. The longer side is first.
    pub fn size(self, [a, b]: [f32; 2]) -> String {
        format!("{} x {} {}", self.number(a.max(b)), self.number(a.min(b)), self.sign())
    }

    /// The size of a sheet to buy, in full centimetres or half inches. It is never too small.
    pub fn size_to_buy(self, size: [f32; 2]) -> String {
        let step = match self {
            Self::Centimetres => 10.0,
            Self::Inches => INCH / 2.0,
        };
        self.size(size.map(|mm| (mm / step - 0.01).ceil() * step))
    }

    /// For example `6.5 dm²` or `0.7 sq ft`.
    pub fn area(self, mm2: f32) -> String {
        match self {
            Self::Centimetres => format!("{} dm²", short(mm2 / DM2, 1)),
            Self::Inches => format!("{} sq ft", short(mm2 / SQUARE_FOOT, 2)),
        }
    }

    /// For example `1.2 mm` or `3 oz (1.2 mm)`.
    pub fn thickness(self, mm: f32) -> String {
        match self {
            Self::Centimetres => format!("{} mm", short(mm, 1)),
            Self::Inches => {
                let half = (mm / OUNCE * 2.0).round() / 2.0;
                format!("{} oz ({} mm)", short(half, 1), short(mm, 1))
            }
        }
    }

    /// What one unit of area is.
    pub fn area_help(self) -> &'static str {
        match self {
            Self::Centimetres => "1 dm² is a square of 10 x 10 cm.",
            Self::Inches => "1 sq ft is a square of 12 x 12 in.",
        }
    }

    /// The side of a small and of a large square of the grid on a picture to scale, in mm.
    /// The large one is one unit of area.
    pub fn grid_mm(self) -> [f32; 2] {
        match self {
            Self::Centimetres => [10.0, 100.0],
            Self::Inches => [INCH, 12.0 * INCH],
        }
    }

    fn sign(self) -> &'static str {
        match self {
            Self::Centimetres => "cm",
            Self::Inches => "in",
        }
    }

    fn number(self, mm: f32) -> String {
        match self {
            Self::Centimetres => short(mm / 10.0, 1),
            Self::Inches => eighths(mm / INCH),
        }
    }
}

/// Without zeros at the end.
fn short(value: f32, decimals: usize) -> String {
    let text = format!("{value:.decimals$}");
    if text.contains('.') { text.trim_end_matches('0').trim_end_matches('.').into() } else { text }
}

/// A ruler in inches has eight parts in each inch.
fn eighths(inches: f32) -> String {
    let all = (inches * 8.0).round() as u32;
    let (full, part) = (all / 8, all % 8);
    let fraction = match part {
        0 => return full.to_string(),
        4 => "1/2".into(),
        2 | 6 => format!("{}/4", part / 2),
        _ => format!("{part}/8"),
    };
    if full == 0 { fraction } else { format!("{full} {fraction}") }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CM: Units = Units::Centimetres;
    const IN: Units = Units::Inches;

    #[test]
    fn centimetres_have_no_zeros_at_the_end() {
        assert_eq!(CM.length(225.0), "22.5 cm");
        assert_eq!(CM.length(100.0), "10 cm");
        assert_eq!(CM.size([200.0, 300.0]), "30 x 20 cm");
        assert_eq!(CM.area(65_000.0), "6.5 dm²");
        assert_eq!(CM.area(2_100_000.0), "210 dm²");
        assert_eq!(CM.thickness(1.2), "1.2 mm");
    }

    #[test]
    fn inches_have_the_parts_of_a_ruler() {
        assert_eq!(IN.length(304.8), "12 in");
        assert_eq!(IN.length(225.0), "8 7/8 in");
        assert_eq!(IN.length(12.7), "1/2 in");
        assert_eq!(IN.length(31.75), "1 1/4 in");
        assert_eq!(IN.size([304.8, 609.6]), "24 x 12 in");
        assert_eq!(IN.area(92_903.0), "1 sq ft");
        assert_eq!(IN.thickness(1.2), "3 oz (1.2 mm)");
    }

    #[test]
    fn a_sheet_to_buy_is_never_too_small() {
        assert_eq!(CM.size_to_buy([254.0, 100.0]), "26 x 10 cm");
        assert_eq!(IN.size_to_buy([254.0, 101.0]), "10 x 4 in");
    }
}
