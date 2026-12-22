use serde::{Deserialize, Serialize};

/// A point on the leather, in mm. The piece centre is 0,0 and +y is up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite()
    }

    pub fn distance(self, other: Point) -> f32 {
        (self.x - other.x).hypot(self.y - other.y)
    }

    /// `t` = 0 gives `self`, `t` = 1 gives `other`.
    pub fn lerp(self, other: Point, t: f32) -> Point {
        Point { x: self.x + (other.x - self.x) * t, y: self.y + (other.y - self.y) * t }
    }
}

/// The nearest place on a path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PathHit {
    pub at: Point,
    /// Distance from the start of the path to `at`, measured along the path.
    pub along_mm: f32,
    /// Distance from the tested point to `at`.
    pub distance_mm: f32,
    /// Index of the segment's first point.
    pub segment: usize,
}

/// Finds the place on `path` nearest to `p`. An empty path gives `None`.
pub fn nearest_on_path(p: Point, path: &[Point]) -> Option<PathHit> {
    let first = *path.first()?;
    let mut best = PathHit { at: first, along_mm: 0.0, distance_mm: p.distance(first), segment: 0 };
    let mut start = 0.0;
    for (segment, pair) in path.windows(2).enumerate() {
        let [a, b] = [pair[0], pair[1]];
        let t = segment_fraction(p, a, b);
        let at = a.lerp(b, t);
        let length = a.distance(b);
        let distance_mm = p.distance(at);
        if distance_mm < best.distance_mm {
            best = PathHit { at, along_mm: start + length * t, distance_mm, segment };
        }
        start += length;
    }
    Some(best)
}

/// Position on the segment a-b nearest to `p`, 0..=1. Uses f64, so large input does not overflow.
fn segment_fraction(p: Point, a: Point, b: Point) -> f32 {
    let (dx, dy) = ((b.x - a.x) as f64, (b.y - a.y) as f64);
    let length_squared = dx * dx + dy * dy;
    if length_squared == 0.0 {
        return 0.0;
    }
    let dot = (p.x as f64 - a.x as f64) * dx + (p.y as f64 - a.y as f64) * dy;
    (dot / length_squared).clamp(0.0, 1.0) as f32
}

/// An empty path gives infinity.
pub fn distance_to_path(p: Point, path: &[Point]) -> f32 {
    nearest_on_path(p, path).map_or(f32::INFINITY, |hit| hit.distance_mm)
}

/// Moves `raw` toward the path until it is `max_error_mm` away or less.
pub fn clamp_to_path(raw: Point, path: &[Point], max_error_mm: f32) -> Point {
    match nearest_on_path(raw, path) {
        Some(hit) if hit.distance_mm > max_error_mm => {
            let (dx, dy) = (raw.x as f64 - hit.at.x as f64, raw.y as f64 - hit.at.y as f64);
            let scale = max_error_mm as f64 / dx.hypot(dy);
            Point { x: hit.at.x + (dx * scale) as f32, y: hit.at.y + (dy * scale) as f32 }
        }
        _ => raw,
    }
}

/// The point at a distance from the start. The result stays between the two ends.
/// An empty path gives 0,0.
pub fn point_along(path: &[Point], distance_mm: f32) -> Point {
    match segment_along(path, distance_mm) {
        Some((a, b, t)) => a.lerp(b, t),
        None => path.first().copied().unwrap_or_default(),
    }
}

/// Direction of the path at a distance from the start: radians, counter-clockwise from +x.
pub fn angle_along(path: &[Point], distance_mm: f32) -> f32 {
    segment_along(path, distance_mm).map_or(0.0, |(a, b, _)| (b.y - a.y).atan2(b.x - a.x))
}

/// The segment at a distance from the start, and the position on it, 0..=1.
fn segment_along(path: &[Point], distance_mm: f32) -> Option<(Point, Point, f32)> {
    let mut rest = distance_mm.max(0.0);
    let mut last = None;
    for pair in path.windows(2) {
        let length = pair[0].distance(pair[1]);
        if length == 0.0 {
            continue;
        }
        if rest <= length {
            return Some((pair[0], pair[1], rest / length));
        }
        rest -= length;
        last = Some((pair[0], pair[1], 1.0));
    }
    last
}

pub fn path_length(path: &[Point]) -> f32 {
    path.windows(2).map(|pair| pair[0].distance(pair[1])).sum()
}

/// Positive for a counter-clockwise polygon. The last point joins the first.
pub fn signed_area(polygon: &[Point]) -> f32 {
    edges(polygon).map(|(a, b)| a.x * b.y - b.x * a.y).sum::<f32>() / 2.0
}

/// True inside the polygon and on its boundary (within 0.001 mm).
pub fn polygon_contains(polygon: &[Point], p: Point) -> bool {
    const ON_BOUNDARY_MM: f32 = 1e-3;
    let mut inside = false;
    for (a, b) in edges(polygon) {
        if p.distance(a.lerp(b, segment_fraction(p, a, b))) <= ON_BOUNDARY_MM {
            return true;
        }
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            inside = !inside;
        }
    }
    inside
}

fn edges(polygon: &[Point]) -> impl Iterator<Item = (Point, Point)> + '_ {
    (0..polygon.len()).map(|i| (polygon[i], polygon[(i + 1) % polygon.len()]))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(x: f32, y: f32) -> Point {
        Point { x, y }
    }

    fn corner() -> Vec<Point> {
        vec![p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0)]
    }

    #[test]
    fn distance_is_to_the_nearest_segment() {
        assert_eq!(distance_to_path(p(5.0, 3.0), &corner()), 3.0);
        assert_eq!(distance_to_path(p(-3.0, -4.0), &corner()), 5.0);
        assert_eq!(distance_to_path(p(10.0, 5.0), &corner()), 0.0);
    }

    #[test]
    fn length_is_the_sum_of_the_segments() {
        assert_eq!(path_length(&corner()), 20.0);
        assert_eq!(path_length(&[p(1.0, 1.0)]), 0.0);
    }

    #[test]
    fn point_along_stops_at_the_ends() {
        assert_eq!(point_along(&corner(), 15.0), p(10.0, 5.0));
        assert_eq!(point_along(&corner(), -1.0), p(0.0, 0.0));
        assert_eq!(point_along(&corner(), 99.0), p(10.0, 10.0));
    }

    #[test]
    fn angle_along_is_the_direction_of_the_segment() {
        assert_eq!(angle_along(&corner(), 5.0), 0.0);
        assert!((angle_along(&corner(), 15.0) - std::f32::consts::FRAC_PI_2).abs() < 1e-6);
    }

    #[test]
    fn clamp_keeps_near_points_and_limits_far_points() {
        assert_eq!(clamp_to_path(p(5.0, 2.0), &corner(), 3.0), p(5.0, 2.0));
        assert_eq!(clamp_to_path(p(5.0, -50.0), &corner(), 3.0), p(5.0, -3.0));
    }

    #[test]
    fn very_large_input_stays_finite() {
        let q = clamp_to_path(p(f32::MAX, f32::MIN), &corner(), 3.0);
        assert!(q.is_finite());
        assert!(distance_to_path(q, &corner()) <= 3.0 + 1e-3);
    }

    #[test]
    fn empty_and_repeated_points_do_not_panic() {
        assert_eq!(distance_to_path(p(1.0, 0.0), &[]), f32::INFINITY);
        assert_eq!(clamp_to_path(p(1.0, 2.0), &[], 3.0), p(1.0, 2.0));
        assert_eq!(point_along(&[], 1.0), p(0.0, 0.0));
        let same = [p(1.0, 1.0), p(1.0, 1.0)];
        assert_eq!(distance_to_path(p(1.0, 3.0), &same), 2.0);
        assert_eq!(point_along(&same, 1.0), p(1.0, 1.0));
        assert_eq!(angle_along(&same, 1.0), 0.0);
    }

    #[test]
    fn polygon_contains_inside_and_boundary() {
        let square = [p(0.0, 0.0), p(10.0, 0.0), p(10.0, 10.0), p(0.0, 10.0)];
        assert!(polygon_contains(&square, p(5.0, 5.0)));
        assert!(polygon_contains(&square, p(0.0, 5.0)));
        assert!(!polygon_contains(&square, p(-0.1, 5.0)));
        assert_eq!(signed_area(&square), 100.0);
    }
}
