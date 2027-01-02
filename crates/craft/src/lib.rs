//! The craft engine: it follows the steps of a `leather_data::Job` and turns each gesture into a record.
//!
//! - `ItemWork` holds the records of one item. `ItemWork::apply` is the only way to change it.
//! - A step can have more parts, for example "glue" and "press". `ItemWork::part` tells the current one.
//! - `Target` tells what the current step wants. `PieceView` tells how a piece looks now.
//! - Scores and views are calculated from the records. Call them after a change, not in each frame.
//! - `robot` is a test player. It works from the public targets only. It also does the steps before an
//!   exercise.
//! - `rush` has the rules of the mode with the clock.
//! - `Run` is the live score: combos, multiplier and points. It does not change the quality.
//! - `Feedback` tells what was good and what to change, in words and with the places.
//!
//! All lengths are in mm. Gestures and targets are in the space of `ItemWork::active_piece`:
//! its centre is 0,0, +y is up and the grain side is up. Only `Place` uses the space of the hide.

mod beside;
mod carve;
mod check;
mod combo;
mod corner;
mod cover;
mod feedback;
mod follow;
mod gesture;
mod guide;
mod hide;
mod later;
mod log;
mod next;
mod parts;
mod plan;
mod progress;
mod quick;
pub mod robot;
pub mod rush;
mod score;
mod seam;
mod straight;
mod target;
mod view;
mod work;

pub use beside::MAX_LINE_ERROR_MM;
pub use carve::{Carving, GROUND_REACH_MM};
pub use combo::{
    Beat, Clear, Gain, Grade, MULTIPLIERS, Run, beats_of, multiplier, next_multiplier,
};
pub use feedback::{Feedback, Finding, Mark, MarkKind};
pub use follow::LINE_REACH_MM;
pub use gesture::*;
pub use guide::{Amount, Fit, TRAY, Unit, used_parts};
pub use hide::*;
pub use later::slits;
pub use parts::{Part, Work, parts as parts_of};
pub use plan::surface_reach_mm;
pub use quick::MOST_SKILL;
pub use score::{LINE_ERROR_FOR_0_MM, PartScores};
pub use straight::Straight;
pub use target::*;
pub use view::*;
pub use work::*;

#[cfg(feature = "bevy")]
pub mod ecs;
