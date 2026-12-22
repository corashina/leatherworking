//! The browser storage and the save files of the player.

use std::collections::BTreeMap;

use js_sys::Array;
use wasm_bindgen::prelude::*;

use crate::save::Changes;

#[wasm_bindgen(module = "/src/save.js")]
extern "C" {
    #[wasm_bindgen(catch)]
    async fn load_all() -> Result<JsValue, JsValue>;
    #[wasm_bindgen(catch)]
    async fn write_changes(
        revision: f64,
        clear: bool,
        put_keys: Vec<String>,
        put_values: Vec<String>,
        delete_keys: Vec<String>,
    ) -> Result<JsValue, JsValue>;
    fn download_text(name: &str, text: &str);
    #[wasm_bindgen(catch)]
    async fn pick_text() -> Result<JsValue, JsValue>;
}

/// The number of the last write. It finds a write from a different tab.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Revision(f64);

/// Reads the full storage. Give the entries to `SaveGame::from_storage`.
pub async fn load() -> Result<(Revision, BTreeMap<String, String>), String> {
    let result = Array::from(&load_all().await.map_err(text)?);
    let list = |i| -> Vec<String> {
        let list = Array::from(&result.get(i));
        list.iter().map(|v| v.as_string().unwrap_or_default()).collect()
    };
    let entries = list(1).into_iter().zip(list(2)).collect();
    Ok((Revision(result.get(0).as_f64().unwrap_or(0.0)), entries))
}

/// Writes all changes, or none. Wait for the end before the next write.
pub async fn write(revision: Revision, changes: Changes) -> Result<Revision, String> {
    let (keys, values) = changes.put.into_iter().unzip();
    let next = write_changes(revision.0, changes.clear, keys, values, changes.delete).await;
    Ok(Revision(next.map_err(text)?.as_f64().unwrap_or(0.0)))
}

/// Gives the player a save file.
pub fn download(name: &str, content: &str) {
    download_text(name, content);
}

/// The player selects a save file. `None` when the player selects no file.
/// The browser permits this only just after a click or a key.
pub async fn pick_file() -> Result<Option<String>, String> {
    Ok(pick_text().await.map_err(text)?.as_string())
}

fn text(error: JsValue) -> String {
    match error.dyn_ref::<js_sys::Error>() {
        Some(error) => String::from(error.message()),
        None => format!("{error:?}"),
    }
}
