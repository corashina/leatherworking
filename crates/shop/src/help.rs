/// A tool gives this many quality points of help or less.
pub const MAX_HELP_POINTS: f32 = 15.0;

/// How much of an error stays when the tool helps, 0..=1.
///
/// Multiply the error by this number before it goes into the record. Then the mark, the picture
/// and the score agree. `error_for_0` is the error that gives a score of 0, for example
/// `leather_core::HOLE_ERROR_FOR_0_MM`. It must have the same unit as `error`.
///
/// The help removes up to `points` / 100 x `error_for_0` from each error. A score that falls in a
/// straight line from 100 to 0 thus rises by `points` or less.
pub fn help_factor(error: f32, error_for_0: f32, points: f32) -> f32 {
    let error = error.abs();
    let removed = error_for_0.abs() * points.clamp(0.0, MAX_HELP_POINTS) / 100.0;
    if error <= removed { 0.0 } else { (error - removed) / error }
}
