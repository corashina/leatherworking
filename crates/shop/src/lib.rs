//! Money, tools, leather stock, unlocks, practice and the saved game.
//!
//! - `Prices` holds each number that we can tune. It comes from `data/prices.json`.
//! - `Facts` tells what an item needs. It comes from the item data, not from this crate.
//! - `Catalog` joins them. It finds errors in the data.
//! - `Shop` is the state of the player. `Shop::act` is the only way to change it.
//! - `SaveGame` holds the `Shop` and the text parts of the other crates.

pub mod catalog;
mod facts;
pub mod help;
pub mod quality;
pub mod save;
pub mod sheet;
pub mod state;
#[cfg(target_arch = "wasm32")]
pub mod web;

pub use catalog::*;
pub use help::*;
pub use quality::*;
pub use save::*;
pub use sheet::*;
pub use state::*;

#[cfg(feature = "bevy")]
pub mod ecs;
