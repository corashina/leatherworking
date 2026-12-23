//! The pictures of the items and leathers on the screens. They are in the program.
//! `crates/leather_render/examples/shots.rs` made them.

use std::collections::HashMap;

use bevy::asset::RenderAssetUsages;
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use bevy::prelude::*;

const FILES: [(&str, &[u8]); 64] = [
    ("key_fob", include_bytes!("../pictures/key_fob.png")),
    ("card_holder", include_bytes!("../pictures/card_holder.png")),
    ("folding_wallet", include_bytes!("../pictures/folding_wallet.png")),
    ("coaster", include_bytes!("../pictures/coaster.png")),
    ("polishing_mitt", include_bytes!("../pictures/polishing_mitt.png")),
    ("bookmark", include_bytes!("../pictures/bookmark.png")),
    ("coin_pouch", include_bytes!("../pictures/coin_pouch.png")),
    ("glasses_case", include_bytes!("../pictures/glasses_case.png")),
    ("passport_cover", include_bytes!("../pictures/passport_cover.png")),
    ("clutch", include_bytes!("../pictures/clutch.png")),
    ("zip_wallet", include_bytes!("../pictures/zip_wallet.png")),
    ("luggage_tag", include_bytes!("../pictures/luggage_tag.png")),
    ("cable_wrap", include_bytes!("../pictures/cable_wrap.png")),
    ("notebook_cover", include_bytes!("../pictures/notebook_cover.png")),
    ("mate_cup_cover", include_bytes!("../pictures/mate_cup_cover.png")),
    ("belt", include_bytes!("../pictures/belt.png")),
    ("watch_strap", include_bytes!("../pictures/watch_strap.png")),
    ("dog_collar", include_bytes!("../pictures/dog_collar.png")),
    ("knife_sheath", include_bytes!("../pictures/knife_sheath.png")),
    ("satchel", include_bytes!("../pictures/satchel.png")),
    ("backpack", include_bytes!("../pictures/backpack.png")),
    ("tote", include_bytes!("../pictures/tote.png")),
    ("shoulder_bag", include_bytes!("../pictures/shoulder_bag.png")),
    ("flap_purse", include_bytes!("../pictures/flap_purse.png")),
    ("travel_bag", include_bytes!("../pictures/travel_bag.png")),
    ("rawhide_key_ring", include_bytes!("../pictures/rawhide_key_ring.png")),
    ("gloves", include_bytes!("../pictures/gloves.png")),
    ("ankle_boots", include_bytes!("../pictures/ankle_boots.png")),
    ("vest", include_bytes!("../pictures/vest.png")),
    ("jacket", include_bytes!("../pictures/jacket.png")),
    ("tassel", include_bytes!("../pictures/tassel.png")),
    ("valet_tray", include_bytes!("../pictures/valet_tray.png")),
    ("drawstring_pouch", include_bytes!("../pictures/drawstring_pouch.png")),
    ("phone_sleeve", include_bytes!("../pictures/phone_sleeve.png")),
    ("braided_bracelet", include_bytes!("../pictures/braided_bracelet.png")),
    ("dog_lead", include_bytes!("../pictures/dog_lead.png")),
    ("tool_roll", include_bytes!("../pictures/tool_roll.png")),
    ("belt_pouch", include_bytes!("../pictures/belt_pouch.png")),
    ("apron", include_bytes!("../pictures/apron.png")),
    ("hat", include_bytes!("../pictures/hat.png")),
    ("veg_tan", include_bytes!("../pictures/veg_tan.png")),
    ("pull_up", include_bytes!("../pictures/pull_up.png")),
    ("carpincho", include_bytes!("../pictures/carpincho.png")),
    ("bridle", include_bytes!("../pictures/bridle.png")),
    ("latigo", include_bytes!("../pictures/latigo.png")),
    ("harness", include_bytes!("../pictures/harness.png")),
    ("calfskin", include_bytes!("../pictures/calfskin.png")),
    ("goatskin", include_bytes!("../pictures/goatskin.png")),
    ("kangaroo", include_bytes!("../pictures/kangaroo.png")),
    ("deerskin", include_bytes!("../pictures/deerskin.png")),
    ("pebbled_cowhide", include_bytes!("../pictures/pebbled_cowhide.png")),
    ("embossed_cowhide", include_bytes!("../pictures/embossed_cowhide.png")),
    ("garment_cowhide", include_bytes!("../pictures/garment_cowhide.png")),
    ("lambskin_nappa", include_bytes!("../pictures/lambskin_nappa.png")),
    ("nubuck", include_bytes!("../pictures/nubuck.png")),
    ("suede_split", include_bytes!("../pictures/suede_split.png")),
    ("water_buffalo", include_bytes!("../pictures/water_buffalo.png")),
    ("ostrich", include_bytes!("../pictures/ostrich.png")),
    ("shell_cordovan", include_bytes!("../pictures/shell_cordovan.png")),
    ("patent", include_bytes!("../pictures/patent.png")),
    ("hair_on_cowhide", include_bytes!("../pictures/hair_on_cowhide.png")),
    ("shearling", include_bytes!("../pictures/shearling.png")),
    ("sole_leather", include_bytes!("../pictures/sole_leather.png")),
    ("rawhide", include_bytes!("../pictures/rawhide.png")),
];

/// The pictures by the id of the item or leather.
#[derive(Resource)]
pub struct Pictures(HashMap<&'static str, Handle<Image>>);

impl Pictures {
    pub fn get(&self, id: &str) -> Option<Handle<Image>> {
        self.0.get(id).cloned()
    }
}

impl FromWorld for Pictures {
    fn from_world(world: &mut World) -> Self {
        let mut images = world.resource_mut::<Assets<Image>>();
        Self(FILES.iter().map(|(id, bytes)| (*id, images.add(read_png(bytes)))).collect())
    }
}

/// Only for the pictures in the program. The tests read all of them.
pub fn read_png(bytes: &[u8]) -> Image {
    Image::from_buffer(
        bytes,
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::linear(),
        RenderAssetUsages::RENDER_WORLD,
    )
    .expect("a correct picture")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_pictures_can_be_read() {
        for (id, bytes) in FILES {
            assert!(read_png(bytes).width() > 300, "{id}");
        }
        for tool in leather_data::catalog().tools.iter().filter(|t| t.stage == 1) {
            let png = tool_models::picture(&tool.id);
            assert!(png.is_some_and(|png| read_png(png).width() > 300), "{}", tool.id);
        }
    }
}
