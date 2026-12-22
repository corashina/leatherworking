//! Leathers, tools, items, steps and help text. No graphics and no prices.
//! All lengths are in mm. The format is in `docs/leather-data.md`.

mod catalog;
pub mod check;
mod model;
pub mod shape;

pub use catalog::*;
pub use model::*;
