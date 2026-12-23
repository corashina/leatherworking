//! The pictures of the items and leathers on the screens. They are in the program.
//! `crates/leather_render/examples/shots.rs` made them.

use std::collections::HashMap;

use bevy::asset::RenderAssetUsages;
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use bevy::prelude::*;

const FILES: [(&str, &[u8]); 20] = [
    ("key_fob", include_bytes!("../pictures/key_fob.png")),
    ("card_holder", include_bytes!("../pictures/card_holder.png")),
    ("folding_wallet", include_bytes!("../pictures/folding_wallet.png")),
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
    ("veg_tan", include_bytes!("../pictures/veg_tan.png")),
    ("pull_up", include_bytes!("../pictures/pull_up.png")),
    ("carpincho", include_bytes!("../pictures/carpincho.png")),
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
