//! The pictures of the items and leathers on the screens. They are in the program.
//! `crates/leather_render/examples/shots.rs` made them.

use std::collections::HashMap;

use bevy::asset::RenderAssetUsages;
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use bevy::prelude::*;

const FILES: [(&str, &[u8]); 6] = [
    ("key_fob", include_bytes!("../pictures/key_fob.png")),
    ("card_holder", include_bytes!("../pictures/card_holder.png")),
    ("folding_wallet", include_bytes!("../pictures/folding_wallet.png")),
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
        Self(FILES.iter().map(|(id, bytes)| (*id, images.add(read(bytes)))).collect())
    }
}

fn read(bytes: &[u8]) -> Image {
    Image::from_buffer(
        bytes,
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::linear(),
        RenderAssetUsages::RENDER_WORLD,
    )
    .expect("the test reads all pictures")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_pictures_can_be_read() {
        for (id, bytes) in FILES {
            assert!(read(bytes).width() > 300, "{id}");
        }
    }
}
