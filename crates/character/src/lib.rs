//! The character: one adult with sliders, basic clothes, poses and places for worn leather items.
//!
//! Add `CharacterPlugin` and spawn a `Character`. Change its `Look`, and the picture follows.
//! `CharacterScreenPlugin` adds the screen where the player changes it.
//! 1 unit is 1 cm. The character stands on height 0 and looks to +z.

mod beard;
pub mod clothes;
pub mod data;
mod draw;
pub mod figure;
mod hair;
pub mod look;
mod pictures;
pub mod places;
pub mod pose;
pub mod screen;
pub mod shape;
mod stage;
mod surface;
pub mod worn;

pub use draw::{BodySize, Character, CharacterPlugin, WornPlace};
pub use look::{Look, SLIDERS, Slider};
pub use places::Place;
pub use screen::{CharacterScreenPlugin, PlayerLook};
pub use stage::STAGE_LAYER;
pub use worn::{OnShelf, Wardrobe};
