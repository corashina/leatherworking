//! The pictures of the items and leathers on the screens. They are in the program.
//! `crates/leather_render/examples/shots.rs` made them.

use std::collections::HashMap;

use bevy::asset::RenderAssetUsages;
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use bevy::prelude::*;

const FILES: [(&str, &[u8]); 64] = [
    ("key_fob", include_bytes!("../pictures/key_fob.webp")),
    ("card_holder", include_bytes!("../pictures/card_holder.webp")),
    ("folding_wallet", include_bytes!("../pictures/folding_wallet.webp")),
    ("coaster", include_bytes!("../pictures/coaster.webp")),
    ("polishing_mitt", include_bytes!("../pictures/polishing_mitt.webp")),
    ("bookmark", include_bytes!("../pictures/bookmark.webp")),
    ("coin_pouch", include_bytes!("../pictures/coin_pouch.webp")),
    ("glasses_case", include_bytes!("../pictures/glasses_case.webp")),
    ("passport_cover", include_bytes!("../pictures/passport_cover.webp")),
    ("clutch", include_bytes!("../pictures/clutch.webp")),
    ("zip_wallet", include_bytes!("../pictures/zip_wallet.webp")),
    ("luggage_tag", include_bytes!("../pictures/luggage_tag.webp")),
    ("cable_wrap", include_bytes!("../pictures/cable_wrap.webp")),
    ("notebook_cover", include_bytes!("../pictures/notebook_cover.webp")),
    ("mate_cup_cover", include_bytes!("../pictures/mate_cup_cover.webp")),
    ("belt", include_bytes!("../pictures/belt.webp")),
    ("watch_strap", include_bytes!("../pictures/watch_strap.webp")),
    ("dog_collar", include_bytes!("../pictures/dog_collar.webp")),
    ("knife_sheath", include_bytes!("../pictures/knife_sheath.webp")),
    ("satchel", include_bytes!("../pictures/satchel.webp")),
    ("backpack", include_bytes!("../pictures/backpack.webp")),
    ("tote", include_bytes!("../pictures/tote.webp")),
    ("shoulder_bag", include_bytes!("../pictures/shoulder_bag.webp")),
    ("flap_purse", include_bytes!("../pictures/flap_purse.webp")),
    ("travel_bag", include_bytes!("../pictures/travel_bag.webp")),
    ("rawhide_key_ring", include_bytes!("../pictures/rawhide_key_ring.webp")),
    ("gloves", include_bytes!("../pictures/gloves.webp")),
    ("ankle_boots", include_bytes!("../pictures/ankle_boots.webp")),
    ("vest", include_bytes!("../pictures/vest.webp")),
    ("jacket", include_bytes!("../pictures/jacket.webp")),
    ("tassel", include_bytes!("../pictures/tassel.webp")),
    ("valet_tray", include_bytes!("../pictures/valet_tray.webp")),
    ("drawstring_pouch", include_bytes!("../pictures/drawstring_pouch.webp")),
    ("phone_sleeve", include_bytes!("../pictures/phone_sleeve.webp")),
    ("braided_bracelet", include_bytes!("../pictures/braided_bracelet.webp")),
    ("dog_lead", include_bytes!("../pictures/dog_lead.webp")),
    ("tool_roll", include_bytes!("../pictures/tool_roll.webp")),
    ("belt_pouch", include_bytes!("../pictures/belt_pouch.webp")),
    ("apron", include_bytes!("../pictures/apron.webp")),
    ("hat", include_bytes!("../pictures/hat.webp")),
    ("veg_tan", include_bytes!("../pictures/veg_tan.webp")),
    ("pull_up", include_bytes!("../pictures/pull_up.webp")),
    ("carpincho", include_bytes!("../pictures/carpincho.webp")),
    ("bridle", include_bytes!("../pictures/bridle.webp")),
    ("latigo", include_bytes!("../pictures/latigo.webp")),
    ("harness", include_bytes!("../pictures/harness.webp")),
    ("calfskin", include_bytes!("../pictures/calfskin.webp")),
    ("goatskin", include_bytes!("../pictures/goatskin.webp")),
    ("kangaroo", include_bytes!("../pictures/kangaroo.webp")),
    ("deerskin", include_bytes!("../pictures/deerskin.webp")),
    ("pebbled_cowhide", include_bytes!("../pictures/pebbled_cowhide.webp")),
    ("embossed_cowhide", include_bytes!("../pictures/embossed_cowhide.webp")),
    ("garment_cowhide", include_bytes!("../pictures/garment_cowhide.webp")),
    ("lambskin_nappa", include_bytes!("../pictures/lambskin_nappa.webp")),
    ("nubuck", include_bytes!("../pictures/nubuck.webp")),
    ("suede_split", include_bytes!("../pictures/suede_split.webp")),
    ("water_buffalo", include_bytes!("../pictures/water_buffalo.webp")),
    ("ostrich", include_bytes!("../pictures/ostrich.webp")),
    ("shell_cordovan", include_bytes!("../pictures/shell_cordovan.webp")),
    ("patent", include_bytes!("../pictures/patent.webp")),
    ("hair_on_cowhide", include_bytes!("../pictures/hair_on_cowhide.webp")),
    ("shearling", include_bytes!("../pictures/shearling.webp")),
    ("sole_leather", include_bytes!("../pictures/sole_leather.webp")),
    ("rawhide", include_bytes!("../pictures/rawhide.webp")),
];

/// The pictures by the id of the item or leather.
#[derive(Resource)]
pub struct Pictures(HashMap<&'static str, Handle<Image>>);

impl Pictures {
    #[cfg(test)]
    pub fn none() -> Self {
        Self(HashMap::new())
    }

    pub fn get(&self, id: &str) -> Option<Handle<Image>> {
        self.0.get(id).cloned()
    }
}

impl FromWorld for Pictures {
    fn from_world(world: &mut World) -> Self {
        let mut images = world.resource_mut::<Assets<Image>>();
        Self(FILES.iter().map(|(id, bytes)| (*id, images.add(read_picture(bytes)))).collect())
    }
}

/// Only for the pictures in the program. The tests read all of them.
pub fn read_picture(bytes: &[u8]) -> Image {
    Image::from_buffer(
        bytes,
        ImageType::Extension("webp"),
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
            assert!(read_picture(bytes).width() > 300, "{id}");
        }
    }
}
