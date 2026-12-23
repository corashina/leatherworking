//! Gives the finished items to the wardrobe of the character.

use bevy::prelude::*;
use character::{OnShelf, PlayerLook, Wardrobe};
use craft::ItemWork;
use game_ui::view::Stages;
use game_ui::{Place, Screens};
use leather_data::catalog;
use shop::ecs::Save;

use crate::save::{Made, read_made};
use crate::trade::item_name;

pub struct WearPlugin;

impl Plugin for WearPlugin {
    fn build(&self, app: &mut App) {
        let open = |screens: Res<Screens>| screens.place() == Place::Character;
        app.add_systems(Update, (list_items, read_worn).chain().run_if(open));
    }
}

/// A sold item is not in the list, so the character does not wear it.
fn list_items(
    made: Res<Made>,
    save: Res<Save>,
    stages: Res<Stages>,
    mut wardrobe: ResMut<Wardrobe>,
) {
    if !(made.is_changed() || save.is_changed() || wardrobe.is_added()) {
        return;
    }
    let line = |id: u32, item: &str, leather: &str, quality: u8| {
        let leather =
            catalog().leather(leather).map_or_else(|| leather.into(), |l| l.name.to_lowercase());
        let label = format!("{}, {leather}, {quality}", item_name(item));
        OnShelf { id, item: item.into(), label }
    };
    let mut items: Vec<OnShelf> = if stages.shop {
        let shelf = save.0.shop().shelf();
        shelf.map(|m| line(m.id, &m.item, &m.leather, m.quality)).collect()
    } else {
        made.0.iter().map(|m| line(m.id, &m.item, &m.leather, m.quality)).collect()
    };
    // The newest item is first.
    items.reverse();
    if wardrobe.items() != items {
        wardrobe.set(items);
    }
}

/// Reads one worn item in each frame, because the shapes need time.
fn read_worn(
    look: Res<PlayerLook>,
    save: Res<Save>,
    stages: Res<Stages>,
    mut wardrobe: ResMut<Wardrobe>,
) {
    let Some(id) = wardrobe.wanted(&look.0) else { return };
    let work = if stages.shop {
        let records = save.0.part(&shop::item_part(id));
        records.ok_or_else(|| "it is not in the save".into()).and_then(ItemWork::from_text)
    } else {
        read_made(&save.0, &id.to_string())
    };
    if let Err(error) = &work {
        warn!("the character cannot wear item {id}: {error}");
    }
    wardrobe.give(id, work.as_ref().ok());
}
