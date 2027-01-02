//! Looks for all tools: a colour for the metal and one for the wood. The player collects them.

use bevy::prelude::*;

use crate::model::{Model, ToolKind};
use crate::surface::{Kind, Surface};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Finish {
    pub id: &'static str,
    pub name: &'static str,
    pub metal: Color,
    /// The metal in old, dirty places.
    metal_second: Color,
    pub handle: Color,
    /// The dark part of a year ring.
    handle_second: Color,
}

/// The look of the tools now. `None`: each tool has its own colours.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct ToolFinish(pub Option<&'static Finish>);

const fn finish(
    id: &'static str,
    name: &'static str,
    [metal, metal_second]: [[u8; 3]; 2],
    [handle, handle_second]: [[u8; 3]; 2],
) -> Finish {
    const fn color([r, g, b]: [u8; 3]) -> Color {
        Color::srgb(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
    }
    Finish {
        id,
        name,
        metal: color(metal),
        metal_second: color(metal_second),
        handle: color(handle),
        handle_second: color(handle_second),
    }
}

/// Keep the ids: the save has them.
pub const FINISHES: [Finish; 12] = [
    finish(
        "brass",
        "Brass and walnut",
        [[226, 178, 88], [116, 78, 30]],
        [[116, 74, 46], [58, 34, 20]],
    ),
    finish(
        "copper",
        "Copper and oak",
        [[222, 128, 88], [110, 52, 34]],
        [[190, 146, 96], [130, 88, 50]],
    ),
    finish(
        "blue_steel",
        "Blue steel",
        [[74, 112, 186], [34, 44, 84]],
        [[206, 172, 128], [164, 122, 80]],
    ),
    finish("night", "Night black", [[62, 62, 70], [24, 24, 28]], [[134, 34, 28], [70, 14, 12]]),
    finish(
        "rose_gold",
        "Rose gold",
        [[238, 170, 150], [146, 86, 74]],
        [[226, 206, 180], [190, 160, 128]],
    ),
    finish("emerald", "Emerald", [[78, 164, 122], [26, 70, 52]], [[66, 40, 26], [30, 16, 10]]),
    finish("violet", "Violet steel", [[150, 104, 196], [66, 40, 98]], [[74, 66, 78], [36, 30, 40]]),
    finish("gold", "Pure gold", [[255, 204, 92], [168, 112, 32]], [[44, 30, 26], [18, 12, 10]]),
    finish(
        "ocean",
        "Ocean blue",
        [[58, 178, 190], [18, 74, 90]],
        [[224, 192, 142], [180, 142, 94]],
    ),
    finish("ruby", "Ruby red", [[204, 48, 66], [92, 16, 28]], [[56, 42, 38], [26, 18, 16]]),
    finish(
        "sunset",
        "Sunset orange",
        [[255, 140, 54], [150, 58, 20]],
        [[92, 42, 76], [48, 18, 40]],
    ),
    finish(
        "ice",
        "White ice",
        [[206, 230, 240], [110, 142, 162]],
        [[238, 236, 228], [196, 198, 196]],
    ),
];

impl Finish {
    pub fn from_id(id: &str) -> Option<&'static Self> {
        FINISHES.iter().find(|finish| finish.id == id)
    }
}

/// The bench and the cutting mat keep their colours.
pub(crate) fn can_change(model: Model) -> bool {
    !matches!(model, Model::Bench | Model::Tool(ToolKind::CuttingMat))
}

impl ToolFinish {
    pub(crate) fn of(self, model: Model, surface: Surface) -> Surface {
        let Some(finish) = self.0.filter(|_| can_change(model)) else { return surface };
        match surface.kind {
            Kind::Metal => surface.colors(finish.metal, finish.metal_second),
            Kind::Wood => surface.colors(finish.handle, finish.handle_second),
            _ => surface,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_finish_changes_metal_and_wood_but_not_the_bench() {
        let gold = Finish::from_id("gold").unwrap();
        let on = ToolFinish(Some(gold));
        let mallet = Model::Tool(ToolKind::Mallet);
        assert_eq!(on.of(mallet, Surface::steel()).color, gold.metal);
        assert_eq!(on.of(mallet, Surface::beech()).color, gold.handle);
        assert_eq!(on.of(Model::Bench, Surface::beech()), Surface::beech());
        assert_eq!(ToolFinish(None).of(mallet, Surface::steel()), Surface::steel());
    }

    #[test]
    fn each_finish_has_its_own_id() {
        for (i, finish) in FINISHES.iter().enumerate() {
            assert_eq!(Finish::from_id(finish.id).map(|f| f.name), Some(FINISHES[i].name));
        }
    }
}
