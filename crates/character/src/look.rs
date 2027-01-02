//! The choices of the player: sliders, clothes and colours. A save file stores a `Look`.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// A colour as red, green and blue in sRGB.
pub type Rgb = [u8; 3];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Body,
    Head,
    Eyes,
    Nose,
    Mouth,
    Ears,
}

/// What a slider changes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Effect {
    /// 0 is female, 1 is male.
    BodyType,
    Height,
    Weight,
    Muscle,
    Bust,
    /// Below 0 the first target grows, above 0 the second.
    Two(&'static [(&'static str, &'static str)]),
    /// Only one target, from 0 to 1.
    One(&'static str),
}

/// One slider. The screen shows `label`. The save file uses `id`, so do not change an `id`.
#[derive(Clone, Copy, Debug)]
pub struct Slider {
    pub id: &'static str,
    pub label: &'static str,
    pub group: Group,
    pub low: f32,
    pub high: f32,
    pub start: f32,
    pub effect: Effect,
    /// The share of the full change at the end of the slider.
    pub strength: f32,
}

impl Slider {
    const fn from(mut self, start: f32) -> Self {
        self.start = start;
        self
    }
}

const fn slider(
    id: &'static str,
    label: &'static str,
    group: Group,
    effect: Effect,
    strength: f32,
) -> Slider {
    let one_side = matches!(effect, Effect::One(_) | Effect::BodyType);
    Slider {
        id,
        label,
        group,
        low: if one_side { 0.0 } else { -1.0 },
        high: 1.0,
        start: 0.0,
        effect,
        strength,
    }
}

use Effect::{One, Two};
use Group::{Body, Ears, Eyes, Head, Mouth, Nose};

pub static SLIDERS: &[Slider] = &[
    slider("body_type", "Body type", Body, Effect::BodyType, 1.0),
    slider("height", "Height", Body, Effect::Height, 0.36),
    slider("weight", "Weight", Body, Effect::Weight, 0.8),
    slider("muscle", "Muscle", Body, Effect::Muscle, 0.9).from(-0.2),
    slider(
        "shoulders",
        "Shoulders",
        Body,
        Two(&[("measure-shoulder-dist-decr", "measure-shoulder-dist-incr")]),
        0.6,
    )
    .from(-0.3),
    slider(
        "chest",
        "Chest",
        Body,
        Two(&[("measure-bust-circ-decr", "measure-bust-circ-incr")]),
        0.5,
    ),
    slider("bust", "Bust", Body, Effect::Bust, 0.7),
    slider(
        "waist",
        "Waist",
        Body,
        Two(&[("measure-waist-circ-decr", "measure-waist-circ-incr")]),
        0.6,
    ),
    slider("hips", "Hips", Body, Two(&[("measure-hips-circ-decr", "measure-hips-circ-incr")]), 0.6),
    slider("seat", "Seat", Body, Two(&[("buttocks-volume-decr", "buttocks-volume-incr")]), 0.6),
    slider(
        "leg_length",
        "Leg length",
        Body,
        Two(&[
            ("upperlegs-height-decr", "upperlegs-height-incr"),
            ("lowerlegs-height-decr", "lowerlegs-height-incr"),
        ]),
        0.5,
    ),
    slider(
        "thighs",
        "Thighs",
        Body,
        Two(&[("measure-thigh-circ-decr", "measure-thigh-circ-incr")]),
        0.5,
    ),
    slider(
        "calves",
        "Calves",
        Body,
        Two(&[("measure-calf-circ-decr", "measure-calf-circ-incr")]),
        0.5,
    ),
    slider(
        "arms",
        "Arms",
        Body,
        Two(&[("measure-upperarm-circ-decr", "measure-upperarm-circ-incr")]),
        0.5,
    )
    .from(-0.2),
    slider("neck", "Neck", Body, Two(&[("measure-neck-circ-decr", "measure-neck-circ-incr")]), 0.6),
    //
    slider("head_oval", "Oval", Head, One("head-oval"), 0.9),
    slider("head_round", "Round", Head, One("head-round"), 0.9),
    slider("head_long", "Long", Head, One("head-rectangular"), 0.9),
    slider("head_square", "Square", Head, One("head-square"), 0.9),
    slider("head_heart", "Heart", Head, One("head-invertedtriangular"), 0.9),
    slider("head_diamond", "Diamond", Head, One("head-diamond"), 0.9),
    slider(
        "head_width",
        "Width",
        Head,
        Two(&[("head-scale-horiz-decr", "head-scale-horiz-incr")]),
        0.6,
    ),
    slider("face_fullness", "Fullness", Head, Two(&[("head-fat-decr", "head-fat-incr")]), 0.8),
    slider(
        "forehead",
        "Forehead",
        Head,
        Two(&[("forehead-scale-vert-decr", "forehead-scale-vert-incr")]),
        0.7,
    ),
    slider("cheeks", "Cheeks", Head, Two(&[("cheek-volume-decr", "cheek-volume-incr")]), 0.8),
    slider("cheekbones", "Cheekbones", Head, Two(&[("cheek-bones-decr", "cheek-bones-incr")]), 0.8),
    slider("jaw", "Jaw", Head, Two(&[("chin-bones-decr", "chin-bones-incr")]), 0.8),
    slider(
        "jaw_drop",
        "Jaw height",
        Head,
        Two(&[("chin-jaw-drop-decr", "chin-jaw-drop-incr")]),
        0.7,
    ),
    slider("chin_width", "Chin width", Head, Two(&[("chin-width-decr", "chin-width-incr")]), 0.8),
    slider(
        "chin_height",
        "Chin height",
        Head,
        Two(&[("chin-height-decr", "chin-height-incr")]),
        0.7,
    ),
    slider(
        "chin_depth",
        "Chin depth",
        Head,
        Two(&[("chin-prominent-decr", "chin-prominent-incr")]),
        0.8,
    ),
    slider("chin_cleft", "Chin cleft", Head, Two(&[("chin-cleft-decr", "chin-cleft-incr")]), 0.8),
    //
    slider("eye_size", "Size", Eyes, Two(&[("eye-scale-decr", "eye-scale-incr")]), 0.6),
    slider("eye_open", "Opening", Eyes, Two(&[("eye-height2-decr", "eye-height2-incr")]), 0.6),
    slider("eye_distance", "Distance", Eyes, Two(&[("eye-trans-in", "eye-trans-out")]), 0.6),
    slider("eye_height", "Height", Eyes, Two(&[("eye-trans-down", "eye-trans-up")]), 0.5),
    slider("eye_inner", "Inner corner", Eyes, Two(&[("eye-corner1-down", "eye-corner1-up")]), 0.7),
    slider("eye_outer", "Outer corner", Eyes, Two(&[("eye-corner2-down", "eye-corner2-up")]), 0.7),
    slider("eye_fold", "Fold", Eyes, Two(&[("eye-eyefold-down", "eye-eyefold-up")]), 0.7),
    slider(
        "eye_inner_fold",
        "Inner fold",
        Eyes,
        Two(&[("eye-epicanthus-out", "eye-epicanthus-in")]),
        0.8,
    ),
    slider(
        "brow_height",
        "Brow height",
        Eyes,
        Two(&[("eyebrows-trans-down", "eyebrows-trans-up")]),
        0.7,
    ),
    slider(
        "brow_angle",
        "Brow angle",
        Eyes,
        Two(&[("eyebrows-angle-down", "eyebrows-angle-up")]),
        0.7,
    ),
    slider(
        "brow_depth",
        "Brow depth",
        Eyes,
        Two(&[("eyebrows-trans-backward", "eyebrows-trans-forward")]),
        0.7,
    ),
    //
    slider(
        "nose_width",
        "Width",
        Nose,
        Two(&[("nose-scale-horiz-decr", "nose-scale-horiz-incr")]),
        0.7,
    ),
    slider(
        "nose_length",
        "Length",
        Nose,
        Two(&[("nose-scale-vert-decr", "nose-scale-vert-incr")]),
        0.6,
    ),
    slider(
        "nose_depth",
        "Depth",
        Nose,
        Two(&[("nose-scale-depth-decr", "nose-scale-depth-incr")]),
        0.6,
    ),
    slider("nose_height", "Height", Nose, Two(&[("nose-trans-down", "nose-trans-up")]), 0.5),
    slider("nose_bridge", "Bridge", Nose, Two(&[("nose-hump-decr", "nose-hump-incr")]), 0.8),
    slider("nose_curve", "Curve", Nose, Two(&[("nose-curve-concave", "nose-curve-convex")]), 0.8),
    slider("nose_tip", "Tip", Nose, Two(&[("nose-point-down", "nose-point-up")]), 0.7),
    slider(
        "nose_tip_width",
        "Tip width",
        Nose,
        Two(&[("nose-point-width-decr", "nose-point-width-incr")]),
        0.8,
    ),
    slider(
        "nostrils",
        "Nostrils",
        Nose,
        Two(&[("nose-nostrils-width-decr", "nose-nostrils-width-incr")]),
        0.7,
    ),
    //
    slider(
        "mouth_width",
        "Width",
        Mouth,
        Two(&[("mouth-scale-horiz-decr", "mouth-scale-horiz-incr")]),
        0.6,
    ),
    slider("mouth_height", "Height", Mouth, Two(&[("mouth-trans-down", "mouth-trans-up")]), 0.5),
    slider(
        "mouth_corners",
        "Corners",
        Mouth,
        Two(&[("mouth-angles-down", "mouth-angles-up")]),
        0.7,
    )
    .from(0.3),
    slider(
        "upper_lip",
        "Upper lip",
        Mouth,
        Two(&[
            ("mouth-upperlip-volume-decr", "mouth-upperlip-volume-incr"),
            ("mouth-upperlip-height-decr", "mouth-upperlip-height-incr"),
        ]),
        0.6,
    ),
    slider(
        "lower_lip",
        "Lower lip",
        Mouth,
        Two(&[
            ("mouth-lowerlip-volume-decr", "mouth-lowerlip-volume-incr"),
            ("mouth-lowerlip-height-decr", "mouth-lowerlip-height-incr"),
        ]),
        0.6,
    ),
    slider(
        "lip_bow",
        "Lip bow",
        Mouth,
        Two(&[("mouth-cupidsbow-decr", "mouth-cupidsbow-incr")]),
        0.8,
    ),
    //
    slider("ear_size", "Size", Ears, Two(&[("ear-scale-decr", "ear-scale-incr")]), 0.6),
    slider("ear_wing", "Distance", Ears, Two(&[("ear-wing-decr", "ear-wing-incr")]), 0.7),
    slider("ear_lobe", "Lobe", Ears, Two(&[("ear-lobe-decr", "ear-lobe-incr")]), 0.8),
    slider("ear_shape", "Shape", Ears, Two(&[("ear-shape-pointed", "ear-shape-round")]), 0.4),
    slider("ear_turn", "Turn", Ears, Two(&[("ear-rot-backward", "ear-rot-forward")]), 0.6),
];

/// The value of each slider. A value that is not in the list is at its start.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Values(BTreeMap<String, f32>);

impl Values {
    pub fn get(&self, slider: &Slider) -> f32 {
        let value = self.0.get(slider.id).copied().unwrap_or(slider.start);
        // A save file can have an incorrect number.
        if value.is_finite() { value.clamp(slider.low, slider.high) } else { slider.start }
    }

    /// From 0 to 1. It is not a slider, because it is not a part of the face.
    pub fn smile(&self) -> f32 {
        self.0
            .get("smile")
            .copied()
            .filter(|smile| smile.is_finite())
            .unwrap_or(0.0)
            .clamp(0.0, 1.0)
    }

    /// Ignores an unknown `id`.
    pub fn set(&mut self, id: &str, value: f32) {
        if let Some(slider) = SLIDERS.iter().find(|s| s.id == id) {
            self.0.insert(id.into(), value);
            let value = self.get(slider);
            self.0.insert(id.into(), value);
        }
    }

    /// Puts all sliders of a group back to their start.
    pub fn reset(&mut self, group: Group) {
        for slider in SLIDERS.iter().filter(|s| s.group == group) {
            self.0.remove(slider.id);
        }
    }

    pub fn with(mut self, id: &str, value: f32) -> Self {
        self.set(id, value);
        self
    }
}

/// Declares a choice from a list, with a label for the screen.
macro_rules! choices {
    ($(#[$doc:meta])* $name:ident { $($item:ident = $label:literal),+ $(,)? }) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub enum $name { #[default] $($item),+ }

        impl $name {
            pub const ALL: &[Self] = &[$(Self::$item),+];

            pub fn label(self) -> &'static str {
                match self { $(Self::$item => $label),+ }
            }
        }
    };
}

choices!(Top { Tee = "T-shirt", Vest = "Vest", Scoop = "Round neck", LongSleeve = "Long sleeves", Sweater = "Sweater" });
choices!(Bottom {
    Trousers = "Trousers",
    SlimTrousers = "Slim trousers",
    WideTrousers = "Wide trousers",
    Shorts = "Shorts",
    ShortSkirt = "Short skirt",
    KneeSkirt = "Knee skirt",
    LongSkirt = "Long skirt",
});
choices!(Dress { Summer = "Summer dress", Short = "Short dress", Long = "Long dress", Sleeves = "Dress with sleeves" });
choices!(Shoes { Sneakers = "Sneakers", Flats = "Flat shoes", Boots = "Fabric boots", None = "No shoes" });
choices!(Hair {
    Bob = "Bob",
    SideBob = "Side bob",
    LayeredBob = "Layered bob",
    FringeBob = "Bob with fringe",
    CurledBob = "Curled bob",
    Shoulder = "Shoulder length",
    Long = "Long",
    Waves = "Long waves",
    Ponytail = "Ponytail",
    Braid = "Braid",
    Afro = "Afro",
    SidePart = "Side part",
    Short = "Short",
    Quiff = "Quiff",
    CombedBack = "Combed back",
    Shaved = "Shaved",
    Bald = "Bald",
});
choices!(FacialHair {
    None = "None",
    Stubble = "Stubble",
    Moustache = "Moustache",
    Goatee = "Goatee",
    ShortBeard = "Short beard",
    FullBeard = "Full beard",
});
choices!(
    /// How a character stands.
    Pose {
        Relaxed = "Relaxed",
        Hip = "Hand on hip",
        Show = "Show hands",
        Confident = "Hands on hips",
        Turn = "Look aside",
    }
);

/// The clothes on the body. There is always a base layer below: a vest and shorts.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub enum Wear {
    Parts { top: Top, bottom: Bottom },
    Dress(Dress),
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Outfit {
    pub wear: Wear,
    pub shoes: Shoes,
    /// Also the colour of a dress.
    pub top_color: Rgb,
    pub bottom_color: Rgb,
    pub shoe_color: Rgb,
}

impl Default for Outfit {
    fn default() -> Self {
        Self {
            wear: Wear::Parts { top: Top::Tee, bottom: Bottom::Trousers },
            shoes: Shoes::Sneakers,
            top_color: [222, 214, 198],
            bottom_color: [62, 78, 104],
            shoe_color: [232, 228, 218],
        }
    }
}

/// Colours of the face and the hair. Each amount is from 0 to 1.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Colors {
    pub skin: Rgb,
    pub eyes: Rgb,
    pub hair: Rgb,
    pub freckles: f32,
    pub blush: f32,
    pub lip_color: Rgb,
    /// 0 is the natural colour of the lips.
    pub lipstick: f32,
    pub eye_shadow_color: Rgb,
    pub eye_shadow: f32,
    pub eye_liner: f32,
}

impl Default for Colors {
    fn default() -> Self {
        Self {
            skin: [214, 164, 134],
            eyes: [104, 74, 46],
            hair: [58, 38, 28],
            freckles: 0.0,
            blush: 0.2,
            lip_color: [172, 62, 66],
            lipstick: 0.0,
            eye_shadow_color: [128, 84, 78],
            eye_shadow: 0.0,
            eye_liner: 0.0,
        }
    }
}

/// Everything that the player chooses.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub values: Values,
    pub outfit: Outfit,
    pub colors: Colors,
    pub hair: Hair,
    pub facial_hair: FacialHair,
    pub pose: Pose,
    /// The numbers of the worn leather items. `worn::Wardrobe` has the items.
    pub worn: Vec<u32>,
}
