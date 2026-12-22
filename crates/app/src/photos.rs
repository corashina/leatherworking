//! Keeps a small photo of each item of the shop in the save. It stays after the sale.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};

use base64::prelude::{BASE64_STANDARD, Engine};
use bevy::asset::RenderAssetUsages;
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use bevy::prelude::*;
use game_ui::{Place, Screens};
use leather_core::ecs::SceneReady;
use shop::ecs::Save;
use shop::{SaveGame, photo_part};
use workshop::{ItemPhoto, NewSmallPhoto};

use crate::flow::FlowSet;
use crate::shop_views::is_open;
use crate::test_hook::NoScene;
use crate::trade::OnBench;

pub struct PhotosPlugin;

impl Plugin for PhotosPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Photos>()
            .add_systems(Update, (want, store).after(FlowSet::Leave).run_if(is_open));
    }
}

/// The photos that the screens use, by the number of the item. It changes with each new photo.
#[derive(Resource, Default)]
pub struct Photos(HashMap<u32, (u64, Handle<Image>)>);

impl Photos {
    pub fn get(
        &mut self,
        save: &SaveGame,
        made: u32,
        images: &mut Assets<Image>,
    ) -> Option<Handle<Image>> {
        let text = save.part(&photo_part(made))?;
        // After a new game, another item can have the same number.
        let mut hasher = DefaultHasher::new();
        text.hash(&mut hasher);
        let hash = hasher.finish();
        if let Some((_, photo)) = self.0.get(&made).filter(|(old, _)| *old == hash) {
            return Some(photo.clone());
        }
        let photo = images.add(read(text)?);
        self.0.insert(made, (hash, photo.clone()));
        Some(photo)
    }
}

fn read(text: &str) -> Option<Image> {
    let png = BASE64_STANDARD.decode(text).ok()?;
    Image::from_buffer(
        &png,
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        true,
        ImageSampler::linear(),
        RenderAssetUsages::RENDER_WORLD,
    )
    .ok()
}

/// An item in practice has no number, so it gets no photo.
fn want(
    screens: Res<Screens>,
    ready: Res<SceneReady>,
    no_scene: Res<NoScene>,
    on_bench: Res<OnBench>,
    save: Res<Save>,
    mut photo: ResMut<ItemPhoto>,
) {
    let is_shown = matches!(screens.place(), Place::Result | Place::Photo);
    let item = on_bench.made.filter(|_| is_shown && ready.0 && !no_scene.0);
    let is_missing = item.is_some_and(|made| save.0.part(&photo_part(made)).is_none());
    photo.set_if_neq(ItemPhoto { item, is_missing });
}

fn store(
    mut new: MessageReader<NewSmallPhoto>,
    mut save: ResMut<Save>,
    mut photos: ResMut<Photos>,
) {
    for photo in new.read() {
        // The player can start a new game before the photo is ready.
        if save.0.shop().made().iter().any(|made| made.id == photo.item) {
            save.0.set_part(&photo_part(photo.item), BASE64_STANDARD.encode(&photo.png));
            photos.set_changed();
        }
    }
}
