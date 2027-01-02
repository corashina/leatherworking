use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::catalog::{Catalog, Grade};
use crate::quality::PartScores;
use crate::state::{Details, Mode, Shop, ShopAction, ShopError, ShopEvent};

/// Change this number when an older save cannot be read. Then add a step that converts it.
pub const SAVE_VERSION: u32 = 1;
const FORMAT: &str = "leatherworking-save";
/// The storage key of the shop. A part has the key `part/<name>`.
const SHOP_KEY: &str = "shop";
const PART_KEY: &str = "part/";

/// The part with the work on the bench. `Mode::Shop` and `Mode::Practice` each have one.
pub fn work_part(mode: Mode) -> &'static str {
    match mode {
        Mode::Shop => "work",
        Mode::Practice => "practice",
    }
}

/// The part with the records of a made item. It is removed when the item is sold.
pub fn item_part(made: u32) -> String {
    format!("item/{made}")
}

/// The part with the photo of a made item. It stays after the sale.
pub fn photo_part(made: u32) -> String {
    format!("photo/{made}")
}

/// All that the game saves. A part is text from another crate, for example the bench records,
/// a photo or the character. This crate does not read the parts.
#[derive(Clone, Debug, PartialEq)]
pub struct SaveGame {
    shop: Shop,
    parts: BTreeMap<String, String>,
    /// The storage keys that changed after the last `take_changes`.
    changed: BTreeSet<String>,
    replaced: bool,
}

/// What the storage must do. The order is: clear, put, delete.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Changes {
    /// Remove all keys first.
    pub clear: bool,
    pub put: BTreeMap<String, String>,
    pub delete: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SaveError {
    NotASave,
    /// A newer game made this save.
    TooNew(u32),
    Broken(String),
}

impl std::fmt::Display for SaveError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotASave => f.write_str("This file is not a save of this game."),
            Self::TooNew(_) => f.write_str("A newer version of the game made this save."),
            Self::Broken(detail) => write!(f, "The save is damaged: {detail}"),
        }
    }
}

impl std::error::Error for SaveError {}

#[derive(Serialize, Deserialize)]
struct SaveFile {
    format: String,
    version: u32,
    shop: Shop,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    parts: BTreeMap<String, String>,
}

impl SaveGame {
    pub fn new(catalog: &Catalog, seed: u64) -> Self {
        Self::replacement(Shop::new(catalog, seed), BTreeMap::new())
    }

    /// A game that replaces all that is in the storage.
    fn replacement(shop: Shop, parts: BTreeMap<String, String>) -> Self {
        Self { shop, parts, changed: BTreeSet::new(), replaced: true }
    }

    pub fn shop(&self) -> &Shop {
        &self.shop
    }

    /// Does the action, and moves or removes the parts that belong to it.
    pub fn act(&mut self, catalog: &Catalog, action: ShopAction) -> Result<ShopEvent, ShopError> {
        let event = self.shop.act(catalog, action)?;
        self.changed.insert(SHOP_KEY.into());
        match &event {
            ShopEvent::Started { mode } | ShopEvent::GaveUp { mode } => {
                self.remove_part(work_part(*mode));
            }
            ShopEvent::OrderStarted { .. } => self.remove_part(work_part(Mode::Shop)),
            ShopEvent::PracticeFinished { .. } => self.remove_part(work_part(Mode::Practice)),
            ShopEvent::Finished { made, .. } => {
                if let Some(work) = self.parts.get(work_part(Mode::Shop)).cloned() {
                    self.set_part(&item_part(*made), work);
                }
                self.remove_part(work_part(Mode::Shop));
            }
            ShopEvent::Sold { made, .. } | ShopEvent::Delivered { made, .. } => {
                self.remove_part(&item_part(*made));
            }
            _ => {}
        }
        Ok(event)
    }

    /// Takes an item that the player made before the game had a shop. The player can sell it.
    pub fn add_old_item(
        &mut self,
        catalog: &Catalog,
        item: &str,
        leather: &str,
        parts: PartScores,
        details: Details,
        records: String,
    ) -> u32 {
        let (item, leather) = (item.to_owned(), leather.to_owned());
        let grade = Grade::Standard;
        let id = self.shop.add_made(catalog, item, leather, grade, parts, details);
        self.changed.insert(SHOP_KEY.into());
        self.set_part(&item_part(id), records);
        id
    }

    pub fn part(&self, name: &str) -> Option<&str> {
        self.parts.get(name).map(String::as_str)
    }

    pub fn set_part(&mut self, name: &str, text: String) {
        if self.part(name) != Some(text.as_str()) {
            self.parts.insert(name.into(), text);
            self.changed.insert(format!("{PART_KEY}{name}"));
        }
    }

    pub fn remove_part(&mut self, name: &str) {
        if self.parts.remove(name).is_some() {
            self.changed.insert(format!("{PART_KEY}{name}"));
        }
    }

    pub fn has_changes(&self) -> bool {
        self.replaced || !self.changed.is_empty()
    }

    /// Gives what changed after the last call. `None` when nothing changed.
    pub fn take_changes(&mut self) -> Option<Changes> {
        if !self.has_changes() {
            return None;
        }
        let mut changes =
            Changes { clear: std::mem::take(&mut self.replaced), ..Changes::default() };
        let mut keys = std::mem::take(&mut self.changed);
        if changes.clear {
            keys = self.parts.keys().map(|name| format!("{PART_KEY}{name}")).collect();
            keys.insert(SHOP_KEY.into());
        }
        for key in keys {
            let text = match key.strip_prefix(PART_KEY) {
                Some(name) => self.parts.get(name).cloned(),
                None => Some(self.file_text(BTreeMap::new())),
            };
            match text {
                Some(text) => drop(changes.put.insert(key, text)),
                None => changes.delete.push(key),
            }
        }
        Some(changes)
    }

    /// Use this after a failed save. The next `take_changes` gives the full game again.
    pub fn save_all_again(&mut self) {
        self.replaced = true;
    }

    /// Reads all keys and values of the storage. `Ok(None)` when the storage is empty.
    pub fn from_storage(
        catalog: &Catalog,
        mut entries: BTreeMap<String, String>,
    ) -> Result<Option<Self>, SaveError> {
        if entries.is_empty() {
            return Ok(None);
        }
        let shop = entries.remove(SHOP_KEY).ok_or(SaveError::NotASave)?;
        let mut save = Self::read(catalog, &shop)?;
        let parts = entries.into_iter();
        save.parts = parts
            .filter_map(|(key, text)| Some((key.strip_prefix(PART_KEY)?.to_owned(), text)))
            .collect();
        save.replaced = false;
        Ok(Some(save))
    }

    /// The text of a save file for the player.
    pub fn export(&self) -> String {
        self.file_text(self.parts.clone())
    }

    /// Reads a save file. The result replaces the current game.
    pub fn import(catalog: &Catalog, text: &str) -> Result<Self, SaveError> {
        Self::read(catalog, text)
    }

    fn file_text(&self, parts: BTreeMap<String, String>) -> String {
        let shop = self.shop.clone();
        let file = SaveFile { format: FORMAT.into(), version: SAVE_VERSION, shop, parts };
        serde_json::to_string(&file).expect("the save has only text keys")
    }

    fn read(catalog: &Catalog, text: &str) -> Result<Self, SaveError> {
        let value: Value = serde_json::from_str(text).map_err(|_| SaveError::NotASave)?;
        if value.get("format").and_then(Value::as_str) != Some(FORMAT) {
            return Err(SaveError::NotASave);
        }
        let version = value.get("version").and_then(Value::as_u64).ok_or(SaveError::NotASave)?;
        if version > u64::from(SAVE_VERSION) {
            return Err(SaveError::TooNew(u32::try_from(version).unwrap_or(u32::MAX)));
        }
        let file: SaveFile =
            serde_json::from_value(value).map_err(|error| SaveError::Broken(error.to_string()))?;
        let mut shop = file.shop;
        shop.repair(catalog);
        Ok(Self::replacement(shop, file.parts))
    }
}
