//! The free part of the window: the part without sheets and buttons in front of the bench.
//!
//! All places here are parts of the window: -1 is left and below, 1 is right and above.

use bevy::prelude::*;

/// A frame must have this part of the window's width and height. A smaller one is of no use.
const LEAST_PART: f32 = 0.3;
/// The distance between a sheet and the work.
const GAP: f32 = 0.02;

pub struct Free {
    covers: Vec<Rect>,
    /// The largest free rectangles. There is always one or more, and the largest is the first.
    frames: Vec<Rect>,
}

impl Default for Free {
    fn default() -> Self {
        Self::new(&[], Vec2::ONE)
    }
}

impl Free {
    /// `covers` and `window` are in pixels, with the zero point above and left.
    pub fn new(covers: &[Rect], window: Vec2) -> Self {
        let part = |p: Vec2| (p / window * 2.0 - 1.0) * Vec2::new(1.0, -1.0);
        let all = Rect::from_center_half_size(Vec2::ZERO, Vec2::ONE);
        let covers: Vec<Rect> = covers
            .iter()
            .map(|r| Rect::from_corners(part(r.min), part(r.max)).inflate(GAP).intersect(all))
            .filter(|r| !r.is_empty())
            .collect();
        let sides = |low: fn(&Rect) -> f32, high: fn(&Rect) -> f32| {
            let mut sides: Vec<f32> = covers.iter().flat_map(|r| [low(r), high(r)]).collect();
            sides.extend([-1.0, 1.0]);
            sides.sort_by(f32::total_cmp);
            sides.dedup();
            let pairs = sides.iter().enumerate().flat_map(|(i, a)| {
                sides[i + 1..].iter().filter(move |b| *b - a >= 2.0 * LEAST_PART).map(|b| (*a, *b))
            });
            pairs.collect::<Vec<_>>()
        };
        let rows = sides(|r| r.min.y, |r| r.max.y);
        let mut frames: Vec<Rect> = sides(|r| r.min.x, |r| r.max.x)
            .into_iter()
            .flat_map(|(left, right)| {
                rows.iter().map(move |(low, high)| Rect::new(left, *low, right, *high))
            })
            .filter(|frame| covers.iter().all(|cover| cover.intersect(*frame).is_empty()))
            .collect();
        let area = |r: &Rect| r.width() * r.height();
        frames.sort_by(|a, b| area(b).total_cmp(&area(a)));
        // A frame inside a larger frame is of no use.
        let mut largest: Vec<Rect> = Vec::new();
        for frame in frames {
            if !largest.iter().any(|r| r.contains(frame.min) && r.contains(frame.max)) {
                largest.push(frame);
            }
        }
        if largest.is_empty() {
            largest.push(all);
        }
        Self { covers, frames: largest }
    }

    pub fn frames(&self) -> &[Rect] {
        &self.frames
    }

    pub fn largest(&self) -> Rect {
        self.frames[0]
    }

    pub fn is_covered(&self, place: Vec2) -> bool {
        self.covers.iter().any(|cover| cover.contains(place))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: Vec2 = Vec2::new(1000.0, 500.0);

    #[test]
    fn a_window_without_sheets_is_free() {
        let free = Free::new(&[], WINDOW);
        assert_eq!(free.frames(), [Rect::new(-1.0, -1.0, 1.0, 1.0)]);
        assert!(!free.is_covered(Vec2::ZERO));
    }

    #[test]
    fn a_bar_and_a_box_leave_two_frames() {
        let bar = Rect::new(20.0, 400.0, 980.0, 480.0);
        let sheet = Rect::new(20.0, 20.0, 400.0, 150.0);
        let free = Free::new(&[bar, sheet], WINDOW);
        assert_eq!(free.frames().len(), 2);
        for frame in free.frames() {
            assert!((frame.min.y - (-0.6 + GAP)).abs() < 1e-5, "{frame:?} is above the bar");
        }
        // Below the box, or at the right of it.
        assert!(free.frames().iter().any(|r| r.width() == 2.0 && r.max.y < 0.4));
        assert!(free.frames().iter().any(|r| r.max.y == 1.0 && r.min.x > -0.2));
        assert!(free.is_covered(Vec2::new(0.0, -0.8)) && !free.is_covered(Vec2::ZERO));
    }

    #[test]
    fn a_full_sheet_leaves_the_window_as_it_is() {
        let free = Free::new(&[Rect::from_corners(Vec2::ZERO, WINDOW)], WINDOW);
        assert_eq!(free.largest(), Rect::new(-1.0, -1.0, 1.0, 1.0));
    }
}
