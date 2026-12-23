use leather_core::Point;
use leather_data::{ColorUse, Laid};

/// One action of the player.
#[derive(Clone, Debug, PartialEq)]
pub enum Gesture {
    /// Put a pattern on the hide. A second `Place` moves it.
    Place {
        piece: String,
        at: Point,
        turn_deg: f32,
    },
    /// The tool moved to this point on a line.
    Follow {
        at: Point,
    },
    /// The player lifted the tool. The next piece becomes active only after this.
    Lift,
    /// `angle_rad` has the slant of the slit. `force`: 0..=1.
    Hit {
        at: Point,
        angle_rad: f32,
        force: f32,
    },
    /// 1.0 is correct.
    Pull {
        tension: f32,
    },
    /// `pressure`: 0..=1.
    Cover {
        at: Point,
        pressure: f32,
    },
    /// `pressure`: 0..=1.
    Press {
        at: Point,
        pressure: f32,
    },
    /// Finish the row with the quality of the last five holes or stitches.
    FinishRow,
    NextStep,
    Skip,
    Back,
    /// Select the colour of the dye, the thread, the edge paint or the metal. It works only before
    /// the first work with it.
    Color {
        what: ColorUse,
        /// An id of `Catalog::colors_for`.
        id: String,
    },
    /// Put a design on the leather. A second `Design` moves it or replaces it. The design always
    /// stays in the free space of the step.
    Design {
        /// An id of `leather_data::DESIGNS`.
        id: String,
        laid: Laid,
    },
    /// The next hit or pull is at this place. The number is from `ItemWork::open_places`. Without
    /// it, the work goes on beside the last place.
    GoTo {
        place: usize,
    },
}

/// What a gesture did.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Change {
    /// Nothing that the player can hear. A small move, a point out of reach, `Lift`, `Back` or `Skip`.
    None,
    Marked,
    /// How open the hole is, 0..=1.
    HoleMade(f32),
    /// The tension of the stitch, of the strand, or of the leather on a boot last. 1.0 is correct.
    StitchMade(f32),
    /// The score of one part of the step. The next part of the same step is open now.
    PartDone(u8),
    /// The score of the step.
    StepDone(u8),
    ItemDone,
}

/// The gesture changed nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refused {
    WrongGesture,
    NotFinite,
    /// A line for the player.
    TooEarly(&'static str),
    NotOptional,
    CannotGoBack,
}

impl Gesture {
    pub(crate) fn is_finite(&self) -> bool {
        match self {
            Self::Place { at, turn_deg, .. } => at.is_finite() && turn_deg.is_finite(),
            Self::Follow { at } => at.is_finite(),
            Self::Hit { at, angle_rad, force } => {
                at.is_finite() && angle_rad.is_finite() && force.is_finite()
            }
            Self::Pull { tension } => tension.is_finite(),
            Self::Cover { at, pressure } | Self::Press { at, pressure } => {
                at.is_finite() && pressure.is_finite()
            }
            Self::Lift
            | Self::FinishRow
            | Self::NextStep
            | Self::Skip
            | Self::Back
            | Self::Color { .. }
            | Self::GoTo { .. } => true,
            Self::Design { laid, .. } => {
                laid.at.is_finite() && laid.turn_deg.is_finite() && laid.scale.is_finite()
            }
        }
    }
}
