//! Money, tools, leather stock, unlocks, practice and the saved game.
//!
//! - `Prices` holds each number that we can tune. It comes from `data/prices.json`.
//! - `Facts` tells what an item needs. It comes from the item data, not from this crate.
//! - `Catalog` joins them. It finds errors in the data.
//! - `Shop` is the state of the player. `Shop::act` is the only way to change it.
//! - `Order` is what a customer asks for. The shop always has some open orders.
//! - `Goal` is the bonus goal of an order. It makes the order a small mission.
//! - `SaveGame` holds the `Shop` and the text parts of the other crates.

pub mod catalog;
pub mod customers;
mod facts;
pub mod goals;
pub mod help;
pub mod orders;
pub mod quality;
pub mod save;
pub mod sheet;
pub mod state;
#[cfg(target_arch = "wasm32")]
pub mod web;

pub use catalog::*;
pub use customers::*;
pub use goals::*;
pub use help::*;
pub use orders::*;
pub use quality::*;
pub use save::*;
pub use sheet::*;
pub use state::*;

#[cfg(feature = "bevy")]
pub mod ecs;
