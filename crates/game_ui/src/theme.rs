//! The colours, fonts and sizes of all screens. Other crates use these too.
//! Do not write a colour or a font size anywhere else.

use bevy::prelude::*;

/// The colours of the materials. `Skin` uses them.
pub const DARK: Color = Color::srgb(0.310, 0.176, 0.110);
pub const TAN: Color = Color::srgb(0.800, 0.565, 0.345);
pub const RED: Color = Color::srgb(0.580, 0.176, 0.098);
/// The clock with little time, on dark leather. `RED` is too dark there.
const CLOCK_RED: Color = Color::srgb(1.0, 0.45, 0.32);
pub const PAPER: Color = Color::srgb(0.937, 0.871, 0.725);
pub const INK: Color = Color::srgb(0.165, 0.094, 0.055);
pub const CREAM: Color = Color::srgb(0.965, 0.914, 0.808);
pub const GOLD: Color = Color::srgb(1.0, 0.851, 0.541);
pub const WOOD: Color = Color::srgb(0.420, 0.290, 0.205);
pub const BLACK: Color = Color::srgb(0.055, 0.027, 0.016);

/// The font of the titles. The page needs it for the loading screen.
pub const TITLE_FONT: &[u8] = include_bytes!("../assets/fonts/bree-serif.ttf");

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    /// The colour of paper.
    pub sheet: Color,
    /// Text on paper and on tan leather.
    pub ink: Color,
    /// Text on paper that is less important.
    pub soft_ink: Color,
    /// Thin lines between things on paper.
    pub line: Color,
    /// Marks a mistake or the part to practise. Always use it with a word or a shape.
    pub mark: Color,
    /// An empty picture, and the way of a scroll bar.
    pub hover: Color,
    /// Covers the screen below a panel.
    pub shade: Color,
    /// Text on dark or red leather.
    pub cream: Color,
    /// Text on dark leather that is less important.
    pub soft_cream: Color,
    /// A number that the player earned, on dark leather.
    pub gold: Color,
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
            Self::Figure => 5.0,
            Self::Title => 2.0,
            Self::Heading => 1.4,
            Self::Name => 1.125,
            Self::Body => 1.125,
            Self::Small => 1.0,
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
    /// Stitched leather, paper tags and brass.
    pub fn leather_and_brass(fonts: &mut Assets<Font>) -> Self {
        let mut add = |bytes: &[u8]| fonts.add(Font::from_bytes(bytes.to_vec()));
        Self {
            palette: Palette {
                sheet: PAPER,
                ink: INK,
                soft_ink: Color::srgb_u8(92, 62, 40),
                line: Color::srgb_u8(186, 156, 112),
                mark: RED,
                hover: Color::srgb_u8(214, 190, 146),
                shade: Color::srgba_u8(16, 8, 4, 165),
                cream: CREAM,
                soft_cream: Color::srgb_u8(214, 190, 156),
                gold: GOLD,
            },
            regular: add(include_bytes!("../assets/fonts/alegreya-sans-medium.ttf")),
            strong: add(include_bytes!("../assets/fonts/alegreya-sans-bold.ttf")),
            bold: add(TITLE_FONT),
            radius: 8.0,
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

    /// The figures of the clock in rush mode. `is_last`: there is little time.
    pub(crate) fn clock_color(&self, is_last: bool) -> Color {
        if is_last { CLOCK_RED } else { self.palette.cream }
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

    /// Text on dark or red leather, or on the 3D scene.
    pub fn light_text(&self, style: TextStyle, text: impl Into<String>) -> LightText {
        self.light_text_in(style, style.weight(), self.palette.cream, text)
    }

    /// Text on dark leather that is less important.
    pub fn soft_light_text(&self, style: TextStyle, text: impl Into<String>) -> LightText {
        self.light_text_in(style, style.weight(), self.palette.soft_cream, text)
    }

    pub fn light_text_in(
        &self,
        style: TextStyle,
        weight: Weight,
        color: Color,
        text: impl Into<String>,
    ) -> LightText {
        let shadow = TextShadow { offset: Vec2::new(0.0, 1.5), color: BLACK.with_alpha(0.8) };
        (self.text_in(style, weight, color, text), shadow)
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

pub type LightText = ((Text, TextFont, TextColor), TextShadow);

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
        let p = Theme::leather_and_brass(&mut Assets::default()).palette;
        for (name, text, back) in [
            ("ink on paper", p.ink, p.sheet),
            ("soft ink on paper", p.soft_ink, p.sheet),
            ("mark on paper", p.mark, p.sheet),
            ("ink on tan", p.ink, TAN),
            ("cream on dark", p.cream, DARK),
            ("soft cream on dark", p.soft_cream, DARK),
            ("gold on dark", p.gold, DARK),
            ("cream on red", p.cream, RED),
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
