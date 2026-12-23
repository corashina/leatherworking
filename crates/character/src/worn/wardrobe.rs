//! The finished items that the player can wear. The game fills this from the shelf.

use std::collections::HashMap;
use std::sync::Arc;

use bevy::prelude::*;
use craft::ItemWork;
use leather_data::{WornAt, catalog};

use super::{MadeItem, WornItems};
use crate::look::Look;

/// An item on the shelf. The number is the same number as in the save.
#[derive(Clone, Debug, PartialEq)]
pub struct OnShelf {
    pub id: u32,
    /// The id of the item in the data, for example `belt`.
    pub item: String,
    /// The line for the player.
    pub label: String,
}

/// 1. Set the list with `set` when the shelf changes.
/// 2. While `wanted` gives a number, read the records of that item and call `give`.
#[derive(Resource, Clone, Debug, Default)]
pub struct Wardrobe {
    items: Vec<OnShelf>,
    ready: HashMap<u32, Option<Arc<MadeItem>>>,
}

impl Wardrobe {
    /// Only items that the character can wear stay in the list.
    pub fn set(&mut self, mut items: Vec<OnShelf>) {
        items.retain(|i| place_of(&i.item).is_some());
        self.ready.retain(|id, _| {
            let find = |list: &[OnShelf]| list.iter().find(|i| i.id == *id).map(|i| i.item.clone());
            find(&items).is_some_and(|item| find(&self.items) == Some(item))
        });
        self.items = items;
    }

    pub fn items(&self) -> &[OnShelf] {
        &self.items
    }

    /// The next item that the character wears and that is not ready.
    pub fn wanted(&self, look: &Look) -> Option<u32> {
        self.worn(look).map(|i| i.id).find(|id| !self.ready.contains_key(id))
    }

    /// The records of a wanted item. `None` when they are damaged. This is slow.
    pub fn give(&mut self, id: u32, work: Option<&ItemWork>) {
        self.ready.insert(id, work.map(|work| Arc::new(MadeItem::new(work))));
    }

    /// The items of the look that are still on the shelf.
    fn worn<'a>(&'a self, look: &'a Look) -> impl Iterator<Item = &'a OnShelf> {
        look.worn.iter().filter_map(|id| self.items.iter().find(|i| i.id == *id))
    }

    pub(crate) fn worn_items(&self, look: &Look) -> WornItems {
        let ready = |i: &OnShelf| self.ready.get(&i.id).cloned().flatten();
        WornItems(self.worn(look).filter_map(ready).collect())
    }

    /// Puts an item on. An item at the same place goes back to the shelf.
    pub fn put_on(&self, look: &mut Look, id: u32) {
        let Some(new) = self.items.iter().find(|i| i.id == id) else { return };
        self.take_off(look, place_of(&new.item));
        look.worn.push(id);
    }

    /// Takes off the items at this place.
    pub fn take_off(&self, look: &mut Look, place: Option<WornAt>) {
        // Items that are not on the shelf now, for example sold items, go too.
        look.worn.retain(|id| {
            let item = self.items.iter().find(|i| i.id == *id);
            item.is_some_and(|i| place_of(&i.item) != place)
        });
    }
}

/// Where the character wears an item. `None` when it does not wear it.
pub fn place_of(item: &str) -> Option<WornAt> {
    let place = catalog().item(item)?.worn_at;
    (place != WornAt::NotWorn).then_some(place)
}

/// The places in the order of the list for the player.
pub(crate) const PLACES: [(WornAt, &str); 10] = [
    (WornAt::UpperBody, "Upper body"),
    (WornAt::Waist, "Waist"),
    (WornAt::OnBelt, "On the belt"),
    (WornAt::Shoulder, "Shoulder"),
    (WornAt::Back, "Back"),
    (WornAt::Wrist, "Wrist"),
    (WornAt::Hands, "Hands"),
    (WornAt::InHand, "In the hand"),
    (WornAt::Feet, "Feet"),
    (WornAt::Head, "Head"),
];

#[cfg(test)]
mod tests {
    use super::*;

    fn shelf() -> Wardrobe {
        let mut wardrobe = Wardrobe::default();
        let item = |id, item: &str| OnShelf { id, item: item.into(), label: String::new() };
        wardrobe.set(vec![
            item(1, "belt"),
            item(2, "belt"),
            item(3, "vest"),
            item(4, "dog_collar"),
        ]);
        wardrobe
    }

    #[test]
    fn each_place_has_one_item() {
        let wardrobe = shelf();
        assert_eq!(wardrobe.items().len(), 3);
        let mut look = Look { worn: vec![9], ..default() };
        wardrobe.put_on(&mut look, 1);
        wardrobe.put_on(&mut look, 3);
        wardrobe.put_on(&mut look, 2);
        assert_eq!(look.worn, [3, 2]);
        wardrobe.put_on(&mut look, 4);
        wardrobe.take_off(&mut look, Some(WornAt::UpperBody));
        assert_eq!(look.worn, [2]);
    }

    #[test]
    fn a_damaged_item_is_wanted_only_once() {
        let mut wardrobe = shelf();
        let look = Look { worn: vec![3, 9], ..default() };
        assert_eq!(wardrobe.wanted(&look), Some(3));
        wardrobe.give(3, None);
        assert_eq!(wardrobe.wanted(&look), None);
        assert_eq!(wardrobe.worn_items(&look), WornItems::default());
    }

    #[test]
    fn each_worn_item_has_a_place_in_the_list() {
        for item in &catalog().items {
            if let Some(place) = place_of(&item.id) {
                assert!(PLACES.iter().any(|(p, _)| *p == place), "{}", item.id);
            }
        }
    }
}
