//! Leathers, tools, items, steps and help text. No graphics and no prices.
//! All lengths are in mm. The format is in `docs/leather-data.md`.

mod amount;
mod catalog;
pub mod check;
pub mod design;
mod model;
pub mod shape;

pub use amount::*;
pub use catalog::*;
pub use design::{
    Cut, DESIGNS, Design, DesignKind, Drawn, Ground, Laid, Space, StampPlace, find_design,
};
pub use model::*;
