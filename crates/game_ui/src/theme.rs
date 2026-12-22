//! The colours, fonts and sizes of all screens. Other crates use these too.
//! Do not write a colour or a font size anywhere else.

use bevy::prelude::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    /// The background of screens and panels.
    pub sheet: Color,
    /// Text and strong lines.
    pub ink: Color,
    /// Text that is less important.
    pub soft_ink: Color,
    /// Thin lines between things.
    pub line: Color,
    /// Marks a mistake or the part to practise. Always use it with a word or a shape.
    pub mark: Color,
    /// The background of a button under the mouse.
    pub hover: Color,
    /// Covers the screen below a panel.
    pub shade: Color,
}

/// Text sizes in rem. 1 rem is 16 px at a text size of 100 %.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextStyle {
    /// A very large number.
    Figure,
    Title,
    Heading,
    Name,
    Body,
    Small,
}

impl TextStyle {
    pub fn rem(self) -> f32 {
        match self {
            Self::Figure => 6.0,
            Self::Title => 2.25,
            Self::Heading => 1.5,
            Self::Name => 1.25,
            Self::Body => 1.0625,
            Self::Small => 0.9375,
        }
    }

    fn weight(self) -> Weight {
        match self {
            Self::Body | Self::Small => Weight::Regular,
            _ => Weight::Bold,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
    Regular,
    Strong,
    Bold,
}

/// 1 rem at a text size of 100 %.
pub const REM_PX: f32 = 16.0;
/// The size that the screens are drawn for. Larger windows make everything larger.
pub const DESIGN_SIZE: Vec2 = Vec2::new(1280.0, 720.0);

#[derive(Resource, Clone, Debug)]
pub struct Theme {
    pub palette: Palette,
    pub regular: Handle<Font>,
    pub strong: Handle<Font>,
    pub bold: Handle<Font>,
    /// Corner radius of buttons and panels.
    pub radius: f32,
    /// Space between things. Use it, its half or its double.
    pub gap: f32,
    /// Thickness of strong lines.
    pub stroke: f32,
    /// The smallest height of a button.
    pub button_height: f32,
}

impl Theme {
    /// White pattern paper: white sheets, black lines and a red pencil.
    pub fn pattern_paper(fonts: &mut Assets<Font>) -> Self {
        let mut add = |bytes: &[u8]| fonts.add(Font::from_bytes(bytes.to_vec()));
        Self {
            palette: Palette {
                sheet: Color::srgb_u8(247, 248, 246),
                ink: Color::srgb_u8(27, 34, 38),
                soft_ink: Color::srgb_u8(78, 90, 98),
                line: Color::srgb_u8(172, 182, 188),
                mark: Color::srgb_u8(194, 42, 34),
                hover: Color::srgb_u8(217, 228, 234),
                shade: Color::srgba_u8(20, 24, 26, 150),
            },
            regular: add(include_bytes!("../assets/fonts/aileron-regular.ttf")),
            strong: add(include_bytes!("../assets/fonts/aileron-semibold.ttf")),
            bold: add(include_bytes!("../assets/fonts/aileron-bold.ttf")),
            radius: 2.0,
            gap: 16.0,
            stroke: 2.0,
            button_height: 44.0,
        }
    }

    pub fn font(&self, weight: Weight) -> Handle<Font> {
        match weight {
            Weight::Regular => self.regular.clone(),
            Weight::Strong => self.strong.clone(),
            Weight::Bold => self.bold.clone(),
        }
    }

    /// Text in the normal colour.
    pub fn text(&self, style: TextStyle, text: impl Into<String>) -> (Text, TextFont, TextColor) {
        self.text_in(style, style.weight(), self.palette.ink, text)
    }

    /// Text that is less important.
    pub fn soft_text(
        &self,
        style: TextStyle,
        text: impl Into<String>,
    ) -> (Text, TextFont, TextColor) {
        self.text_in(style, style.weight(), self.palette.soft_ink, text)
    }

    pub fn text_in(
        &self,
        style: TextStyle,
        weight: Weight,
        color: Color,
        text: impl Into<String>,
    ) -> (Text, TextFont, TextColor) {
        (
            Text::new(text),
            TextFont {
                font: self.font(weight).into(),
                font_size: FontSize::Rem(style.rem()),
                ..default()
            },
            TextColor(color),
        )
    }
}

/// How much larger than `DESIGN_SIZE` the screens must be.
pub fn scale_for(window: Vec2) -> f32 {
    (window / DESIGN_SIZE).min_element().clamp(0.75, 4.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contrast(a: Color, b: Color) -> f32 {
        let light = |c: Color| c.to_linear().luminance() + 0.05;
        let (a, b) = (light(a), light(b));
        a.max(b) / a.min(b)
    }

    #[test]
    fn text_has_enough_contrast() {
        let p = Theme::pattern_paper(&mut Assets::default()).palette;
        for (name, text, back) in [
            ("ink", p.ink, p.sheet),
            ("ink on hover", p.ink, p.hover),
            ("soft ink", p.soft_ink, p.sheet),
            ("soft ink on hover", p.soft_ink, p.hover),
            ("mark", p.mark, p.sheet),
            ("sheet on ink", p.sheet, p.ink),
        ] {
            assert!(contrast(text, back) >= 4.5, "{name}: {}", contrast(text, back));
        }
    }

    #[test]
    fn small_text_is_15_px_or_more() {
        assert!(TextStyle::Small.rem() * REM_PX >= 15.0);
    }

    #[test]
    fn the_scale_follows_the_smaller_side() {
        assert_eq!(scale_for(Vec2::new(2560.0, 1440.0)), 2.0);
        assert_eq!(scale_for(Vec2::new(2560.0, 720.0)), 1.0);
        assert_eq!(scale_for(Vec2::new(100.0, 100.0)), 0.75);
    }
}
