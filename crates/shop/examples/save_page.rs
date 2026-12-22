//! Lets `scripts/test-save.mjs` test the storage in a real browser.
#![cfg(target_arch = "wasm32")]

use shop::{Catalog, Facts, Mode, PartScores, Prices, SaveGame, ShopAction, web};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub struct Page {
    catalog: Catalog,
    save: SaveGame,
    revision: web::Revision,
}

#[wasm_bindgen]
impl Page {
    /// Loads the game from the browser, or starts a new game.
    pub async fn load() -> Result<Page, String> {
        let facts: Facts = serde_json::from_str(include_str!("../tests/facts.json"))
            .map_err(|error| error.to_string())?;
        let catalog = Catalog::new(Prices::built_in(), facts).map_err(|e| e.join("\n"))?;
        let (revision, entries) = web::load().await?;
        let loaded = SaveGame::from_storage(&catalog, entries).map_err(|e| e.to_string())?;
        let save = loaded.unwrap_or_else(|| SaveGame::new(&catalog, 1));
        Ok(Page { catalog, save, revision })
    }

    pub async fn write(&mut self) -> Result<(), String> {
        if let Some(changes) = self.save.take_changes() {
            self.revision = web::write(self.revision, changes).await?;
        }
        Ok(())
    }

    /// Makes a key fob and sells it.
    pub fn earn(&mut self) -> Result<(), String> {
        let mode = Mode::Shop;
        self.act(ShopAction::NewFreeSheet { mode })?;
        self.act(ShopAction::Start { item: "key_fob".into(), leather: "veg_tan".into() })?;
        let scrap = self.save.shop().scrap();
        let outlines = vec![scrap.find_room([120.0, 60.0]).ok_or("no room")?];
        self.act(ShopAction::UseLeather { mode, sheet: scrap.id, outlines })?;
        self.act(ShopAction::Finish {
            mode,
            parts: PartScores { cuts: Some(80), ..Default::default() },
        })?;
        let made = self.save.shop().made().last().ok_or("no item")?.id;
        self.act(ShopAction::Sell { made })
    }

    pub fn coins(&self) -> u32 {
        self.save.shop().coins()
    }

    pub fn set_part(&mut self, name: &str, text: String) {
        self.save.set_part(name, text);
    }

    pub fn part(&self, name: &str) -> Option<String> {
        self.save.part(name).map(String::from)
    }

    pub fn remove_part(&mut self, name: &str) {
        self.save.remove_part(name);
    }

    pub fn export(&self) {
        web::download("test-save.json", &self.save.export());
    }

    /// `false` when the player selects no file.
    pub async fn import(&mut self) -> Result<bool, String> {
        let Some(text) = web::pick_file().await? else { return Ok(false) };
        self.save = SaveGame::import(&self.catalog, &text).map_err(|e| e.to_string())?;
        Ok(true)
    }

    fn act(&mut self, action: ShopAction) -> Result<(), String> {
        self.save.act(&self.catalog, action).map(drop).map_err(|error| error.to_string())
    }
}
