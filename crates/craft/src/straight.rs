//! The straight parts of the lines and rows in a step. A ruler can lie along them.

use leather_core::Point;
use leather_data::StepKind;

use crate::target::Target;
use crate::work::ItemWork;

/// A shorter part needs no ruler.
const LEAST_MM: f32 = 20.0;
/// A larger change of direction is a corner or a curve.
const TURN_RAD: f32 = 0.005;
/// Two holes of one row are not farther apart than this.
const HOLE_GAP_MM: f32 = 12.0;
/// A place this near to the end of a straight part is on it.
const END_MM: f32 = 0.01;

/// A straight part of a line, or of a row of holes. It has a length.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Straight {
    pub from: Point,
    pub to: Point,
}

impl Straight {
    pub fn length_mm(&self) -> f32 {
        self.from.distance(self.to)
    }

    /// Radians, counter-clockwise from +x.
    pub fn angle_rad(&self) -> f32 {
        (self.to.y - self.from.y).atan2(self.to.x - self.from.x)
    }

    /// The position along the line and the distance to its left side. The position can be before the
    /// start or after the end.
    pub fn place_of(&self, p: Point) -> (f32, f32) {
        let (sin, cos) = self.angle_rad().sin_cos();
        let (x, y) = (p.x - self.from.x, p.y - self.from.y);
        (x * cos + y * sin, y * cos - x * sin)
    }

    /// The point at this position. It stays between the two ends.
    pub fn at(&self, along_mm: f32) -> Point {
        self.from.lerp(self.to, (along_mm / self.length_mm()).clamp(0.0, 1.0))
    }

    /// The nearest point.
    pub fn nearest(&self, p: Point) -> Point {
        self.at(self.place_of(p).0)
    }

    /// True for a point of the same line.
    pub fn holds(&self, p: Point) -> bool {
        self.nearest(p).distance(p) <= END_MM
    }
}

/// The straight parts of a line. A closed line can have one that goes over its start.
pub fn straights(path: &[Point], closed: bool) -> Vec<Straight> {
    let mut parts: Vec<Straight> = Vec::new();
    for pair in path.windows(2).filter(|pair| pair[0] != pair[1]) {
        let new = Straight { from: pair[0], to: pair[1] };
        match parts.last_mut() {
            Some(last) if goes_on(last, &new) => last.to = new.to,
            _ => parts.push(new),
        }
    }
    if closed
        && let [first, .., last] = parts[..]
        && goes_on(&last, &first)
    {
        parts[0].from = last.from;
        parts.pop();
    }
    parts.retain(|part| part.length_mm() >= LEAST_MM);
    parts
}

fn goes_on(a: &Straight, b: &Straight) -> bool {
    let turn = b.angle_rad() - a.angle_rad();
    turn.sin().abs() <= TURN_RAD && turn.cos() > 0.0
}

impl Target {
    /// The straight parts of the lines and rows on this piece. `kind` is the kind of the step.
    pub fn straights(&self, kind: StepKind, piece: &str) -> Vec<Straight> {
        match self {
            Self::Paths(paths) => {
                let paths = paths.iter().filter(|path| path.piece == piece);
                paths.flat_map(|path| straights(&path.path, path.closed)).collect()
            }
            Self::Hits(hits) if kind == StepKind::PunchSeam => {
                let holes: Vec<Point> =
                    hits.iter().filter(|hit| hit.piece == piece).map(|hit| hit.at).collect();
                let rows = holes.chunk_by(|a, b| a.distance(*b) <= HOLE_GAP_MM);
                rows.flat_map(|row| straights(row, false)).collect()
            }
            _ => Vec::new(),
        }
    }
}

impl ItemWork {
    /// True when a ruler helps now: the active piece has a straight line or a straight row of holes.
    pub fn has_straights(&self) -> bool {
        let (Some(step), Some(piece)) = (self.step(), self.active_piece()) else { return false };
        !self.target().straights(step.action.kind(), piece).is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f32, y: f32) -> Point {
        Point { x, y }
    }

    #[test]
    fn a_rectangle_has_four_sides_also_when_it_starts_in_the_middle_of_one() {
        let path = [
            p(20.0, 0.0),
            p(50.0, 0.0),
            p(50.0, 30.0),
            p(0.0, 30.0),
            p(0.0, 0.0),
            p(10.0, 0.0),
            p(20.0, 0.0),
        ];
        let sides = straights(&path, true);
        assert_eq!(sides.len(), 4);
        assert_eq!(sides[0], Straight { from: p(0.0, 0.0), to: p(50.0, 0.0) });
    }

    #[test]
    fn a_curve_and_a_short_side_get_no_ruler() {
        let arc: Vec<Point> = (0..=60)
            .map(|i| {
                let a = i as f32 * 0.05;
                p(40.0 * a.cos(), 40.0 * a.sin())
            })
            .collect();
        assert!(straights(&arc, false).is_empty());
        assert!(straights(&[p(0.0, 0.0), p(10.0, 0.0)], false).is_empty());
        assert!(straights(&[], false).is_empty());
        assert!(straights(&[p(1.0, 1.0), p(1.0, 1.0)], true).is_empty());
    }

    #[test]
    fn a_line_that_goes_back_is_two_parts() {
        assert_eq!(straights(&[p(0.0, 0.0), p(30.0, 0.0), p(0.0, 0.0)], false).len(), 2);
    }

    #[test]
    fn a_place_is_measured_along_and_beside_the_line() {
        let line = Straight { from: p(10.0, 0.0), to: p(10.0, 40.0) };
        let (along, left) = line.place_of(p(7.0, 50.0));
        assert!((along - 50.0).abs() < 1e-4 && (left - 3.0).abs() < 1e-4, "{along} {left}");
        assert_eq!(line.nearest(p(7.0, 50.0)), p(10.0, 40.0));
        assert!(line.holds(p(10.0, 20.0)) && !line.holds(p(10.1, 20.0)));
    }

    #[test]
    fn a_card_holder_has_straight_lines_and_rows_but_no_ruler_for_glue() {
        let mut work = ItemWork::start("card_holder", "veg_tan", "AB").unwrap();
        let mut with_ruler = Vec::new();
        while let Some(step) = work.step() {
            if work.has_straights() {
                with_ruler.push(step.action.kind());
            }
            crate::robot::play_step(&mut work, &crate::robot::Player::PERFECT);
            work.apply(crate::Gesture::NextStep).unwrap();
        }
        for kind in [StepKind::Mark, StepKind::Cut, StepKind::PunchSeam] {
            assert!(with_ruler.contains(&kind), "{kind:?}");
        }
        for kind in [StepKind::ChooseLeather, StepKind::Glue, StepKind::Stitch] {
            assert!(!with_ruler.contains(&kind), "{kind:?}");
        }
    }
}
