//! The character: one adult with sliders, basic clothes, poses and places for worn leather items.
//!
//! Add `CharacterPlugin` and spawn a `Character`. Change its `Look`, and the picture follows.
//! 1 unit is 1 cm. The character stands on height 0 and looks to +z.

pub mod clothes;
pub mod data;
mod draw;
pub mod figure;
pub mod look;
mod pictures;
pub mod places;
pub mod pose;
pub mod shape;
mod surface;

pub use draw::{Character, CharacterPlugin, WornPlace};
pub use look::{Look, SLIDERS, Slider};
pub use places::Place;
