//! A line beside a target line. Each place on it has a position along the target and a distance to
//! its left. Such a line has clean corners, and it does not go back or cross itself.

use leather_core::Point;

use crate::target::PathTarget;

/// The largest error of a tool on a line.
pub const MAX_LINE_ERROR_MM: f32 = 1.5;
/// The largest change of the distance for each mm along the target.
const MAX_SLOPE: f32 = 0.15;
/// The part of a round corner that the distance can use. With 1.0 the inner line has a sharp corner.
const ROUND_PART: f32 = 0.7;
/// The longest point at a sharp corner.
const LONGEST_POINT_MM: f32 = 2.5;
/// A place this near to a corner is the corner.
const AT_CORNER_MM: f32 = 0.01;
/// Positions are kept in steps of 0.01 mm.
const SAME_MM: f32 = 0.02;

/// Two lines that face each other can come nearer by this part of the space between them, each.
const SPACE_PART: f32 = 0.3;
/// The distance between two measured spaces.
const SPACE_STEP_MM: f32 = 2.0;

pub struct Beside<'a> {
    sides: Vec<Side>,
    space: &'a [[f32; 2]],
    pub closed: bool,
    pub length: f32,
}

/// A side of the target.
#[derive(Clone, Copy)]
struct Side {
    at: Point,
    /// Its direction.
    x: f32,
    y: f32,
    /// Its start and its end along the target.
    from: f32,
    to: f32,
}

impl Side {
    /// The place at `mm` along the target, `side_mm` to its left.
    fn place(&self, mm: f32, side_mm: f32) -> Point {
        let along = mm - self.from;
        Point {
            x: self.at.x + self.x * along - self.y * side_mm,
            y: self.at.y + self.y * along + self.x * side_mm,
        }
    }

    /// The tangent of half of the turn to the next side. More than 0: to the left.
    fn half_turn(&self, next: &Side) -> f32 {
        let (cross, dot) = (self.x * next.y - self.y * next.x, self.x * next.x + self.y * next.y);
        // A turn back has no limit.
        (cross / (1.0 + dot).max(1e-3)).clamp(-20.0, 20.0)
    }
}

impl<'a> Beside<'a> {
    pub fn new(target: &'a PathTarget) -> Self {
        let mut length = 0.0;
        let mut sides = Vec::with_capacity(target.path.len());
        for pair in target.path.windows(2) {
            let (at, mm) = (pair[0], pair[0].distance(pair[1]));
            if mm > 0.0 {
                let (x, y) = ((pair[1].x - at.x) / mm, (pair[1].y - at.y) / mm);
                sides.push(Side { at, x, y, from: length, to: length + mm });
                length += mm;
            }
        }
        Self { sides, space: &target.space, closed: target.closed, length }
    }

    /// The position on a closed line, from 0 to its length.
    pub fn wrap(&self, mm: f32) -> f32 {
        if (0.0..=self.length).contains(&mm) { mm } else { mm.rem_euclid(self.length) }
    }

    /// True when two positions are the same place.
    pub fn is_same(&self, a: f32, b: f32) -> bool {
        let apart = (a - b).abs();
        apart <= SAME_MM || self.closed && (apart - self.length).abs() <= SAME_MM
    }

    fn index_at(&self, mm: f32) -> usize {
        self.sides.partition_point(|side| side.to < mm).min(self.sides.len().saturating_sub(1))
    }

    /// The turns at the start and at the end of a side. An open line has no turn at its ends.
    fn half_turns(&self, i: usize) -> [f32; 2] {
        let n = self.sides.len();
        let turn = |a: usize, b: usize| self.sides[a].half_turn(&self.sides[b]);
        let start = if i > 0 || self.closed { turn((i + n - 1) % n, i) } else { 0.0 };
        let end = if i + 1 < n || self.closed { turn(i, (i + 1) % n) } else { 0.0 };
        [start, end]
    }

    /// How far `p` is to the left of the line at `mm`.
    pub fn side_of(&self, p: Point, mm: f32) -> f32 {
        let side = self.sides.get(self.index_at(mm));
        side.map_or(0.0, |s| s.x * (p.y - s.at.y) - s.y * (p.x - s.at.x))
    }

    /// The part of a side where the line beside it lies between its two corners.
    fn free_part(&self, i: usize, side_mm: f32) -> (f32, f32) {
        let [start, end] = self.half_turns(i).map(|turn| (turn * side_mm).max(0.0));
        (self.sides[i].from + start, self.sides[i].to - end)
    }

    /// The place of the tool. Near a corner, it waits at the corner of the inner line.
    pub fn tool_at(&self, mm: f32, side_mm: f32) -> Point {
        if self.sides.is_empty() {
            return Point::default();
        }
        let i = self.index_at(mm);
        let (low, high) = self.free_part(i, side_mm);
        self.sides[i].place(if low <= high { mm.clamp(low, high) } else { mm }, side_mm)
    }

    /// The direction of the line around `mm`.
    pub fn direction(&self, mm: f32, ahead_mm: f32) -> f32 {
        let place = |mm: f32| {
            let mm = if self.closed { self.wrap(mm) } else { mm.clamp(0.0, self.length) };
            self.tool_at(mm, 0.0)
        };
        let (a, b) = (place(mm - ahead_mm), place(mm + ahead_mm));
        (b.y - a.y).atan2(b.x - a.x)
    }

    /// The nearest permitted distance from the target at `mm`. `ends` are the ends of the parts that
    /// are done: the new part must meet them.
    pub fn permitted(&self, mm: f32, side_mm: f32, ends: &[(f32, f32)]) -> f32 {
        let away = |from: f32, to: f32| {
            let away = |mm: f32| (from - mm).max(mm - to).max(0.0);
            if self.closed {
                away(mm).min(away(mm - self.length)).min(away(mm + self.length))
            } else {
                away(mm)
            }
        };
        let mut most = MAX_LINE_ERROR_MM;
        for (i, side) in self.sides.iter().enumerate() {
            let more = away(side.from, side.to) * MAX_SLOPE;
            if more < most {
                most = most.min(self.most_on(i) + more);
            }
        }
        let [right, left] = self.space_at(mm).map(|mm| mm.min(most));
        let mut side_mm = side_mm.clamp(-right, left);
        for (end, at_end) in ends {
            let far = away(*end, *end) * MAX_SLOPE;
            side_mm = side_mm.clamp(at_end - far, at_end + far);
        }
        side_mm
    }

    /// The largest distances to the right and to the left, because of other cuts.
    fn space_at(&self, mm: f32) -> [f32; 2] {
        if self.space.len() < 2 {
            return [MAX_LINE_ERROR_MM; 2];
        }
        let at = (mm / self.length).clamp(0.0, 1.0) * (self.space.len() - 1) as f32;
        let i = (at as usize).min(self.space.len() - 2);
        let (a, b, part) = (self.space[i], self.space[i + 1], at - i as f32);
        [0, 1].map(|side| a[side] + (b[side] - a[side]) * part)
    }

    /// Measures the space at equal steps along the line. `around` are all cuts of the piece.
    fn measure(&self, around: &[Beside]) -> Vec<[f32; 2]> {
        let far = MAX_LINE_ERROR_MM / SPACE_PART;
        let count = (self.length / SPACE_STEP_MM).ceil().max(1.0) as usize;
        let step = self.length / count as f32;
        let mut space: Vec<[f32; 2]> = (0..=count)
            .map(|i| {
                // A corner has no clear side.
                let mm = (i as f32 * step).clamp(0.05, (self.length - 0.05).max(0.05));
                let side = &self.sides[self.index_at(mm)];
                let from = side.place(mm, 0.0);
                let mut free = [far; 2];
                for other in around.iter().flat_map(|line| &line.sides) {
                    // The place of the other side, seen from here: ahead, and to the left.
                    let seen = |p: Point| {
                        let (x, y) = (p.x - from.x, p.y - from.y);
                        (x * side.x + y * side.y, y * side.x - x * side.y)
                    };
                    let (a, b) = (seen(other.at), seen(other.place(other.to, 0.0)));
                    if a.0.min(b.0) > 0.0 || a.0.max(b.0) < 0.0 || a.0 == b.0 {
                        continue;
                    }
                    let left = a.1 + (b.1 - a.1) * a.0 / (a.0 - b.0);
                    if left.abs() > 5e-4 {
                        let free = &mut free[usize::from(left > 0.0)];
                        *free = free.min(left.abs());
                    }
                }
                free.map(|mm| mm * SPACE_PART)
            })
            .collect();
        // It changes slowly along the line.
        let n = space.len();
        for i in (1..n).chain((0..n - 1).rev()).chain(1..n) {
            for next in [i.checked_sub(1), Some(i + 1).filter(|next| *next < n)] {
                let Some(next) = next else { continue };
                for side in 0..2 {
                    space[i][side] = space[i][side].min(space[next][side] + MAX_SLOPE * step);
                }
            }
        }
        space
    }

    /// The largest distance from a side that keeps the corners at its ends in their order.
    fn most_on(&self, i: usize) -> f32 {
        let [start, end] = self.half_turns(i).map(f32::abs);
        let length = self.sides[i].to - self.sides[i].from;
        let round = ROUND_PART * length / (start + end).max(1e-6);
        round.min(LONGEST_POINT_MM / 1f32.hypot(start.max(end)))
    }

    /// The points of the line from place `a` to a later place `b`. Each has its position along the
    /// target and its distance from it. The distance changes evenly.
    pub fn points(&self, a: (f32, f32), b: (f32, f32)) -> Vec<Point> {
        let mut out = Vec::new();
        let side_mm = |mm: f32| {
            let part = if b.0 > a.0 { ((mm - a.0) / (b.0 - a.0)).clamp(0.0, 1.0) } else { 0.0 };
            a.1 + (b.1 - a.1) * part
        };
        let ends = if b.0 > a.0 { vec![a.0, b.0] } else { vec![a.0] };
        let is_in = |mm: f32| (a.0 - AT_CORNER_MM..=b.0 + AT_CORNER_MM).contains(&mm);
        for (i, side) in self.sides.iter().enumerate() {
            let [start, end] = self.half_turns(i);
            if i == 0 && self.closed && is_in(0.0) {
                out.push(side.place(start * side_mm(0.0), side_mm(0.0)));
            }
            for mm in &ends {
                let near = |corner: f32| (mm - corner).abs() <= AT_CORNER_MM;
                let first = i == 0 && !self.closed;
                let last = i + 1 == self.sides.len() && !self.closed;
                let in_side = (side.from..=side.to).contains(mm)
                    && (first || !near(side.from))
                    && (last || !near(side.to));
                let (low, high) = self.free_part(i, side_mm(*mm));
                if in_side && (low..=high).contains(mm) {
                    out.push(side.place(*mm, side_mm(*mm)));
                }
            }
            if (i + 1 < self.sides.len() || self.closed) && is_in(side.to) {
                let side_mm = side_mm(side.to);
                out.push(side.place(side.to - end * side_mm, side_mm));
            }
        }
        out
    }
}

/// Measures the space beside each cut, so two cuts that are near each other do not cross.
pub fn measure_space(paths: &mut [PathTarget]) {
    let measure = |path: &PathTarget| {
        let around: Vec<Beside> =
            paths.iter().filter(|other| other.piece == path.piece).map(Beside::new).collect();
        Beside::new(path).measure(&around)
    };
    let spaces: Vec<_> = paths.iter().map(measure).collect();
    paths.iter_mut().zip(spaces).for_each(|(path, space)| path.space = space);
}
