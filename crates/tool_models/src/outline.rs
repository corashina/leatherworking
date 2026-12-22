//! Flat outlines, in cm. The shape functions turn them into solids.

use bevy::math::Vec2;
use std::f32::consts::{PI, TAU};

/// A closed outline with holes. The direction of the points does not matter.
#[derive(Clone, Debug, Default)]
pub struct Outline {
    pub outer: Vec<Vec2>,
    pub holes: Vec<Vec<Vec2>>,
}

impl Outline {
    pub fn new(outer: Vec<Vec2>) -> Self {
        Self { outer, holes: Vec::new() }
    }

    pub fn with_hole(mut self, hole: Vec<Vec2>) -> Self {
        self.holes.push(hole);
        self
    }
}

/// The signed area. It is more than 0 for a counter-clockwise loop.
pub fn area(points: &[Vec2]) -> f32 {
    let next = points.iter().cycle().skip(1);
    points.iter().zip(next).map(|(a, b)| a.perp_dot(*b)).sum::<f32>() / 2.0
}

pub fn circle(centre: Vec2, radius: f32, count: usize) -> Vec<Vec2> {
    ellipse(centre, Vec2::splat(radius), count)
}

pub fn ellipse(centre: Vec2, half: Vec2, count: usize) -> Vec<Vec2> {
    (0..count).map(|i| centre + half * Vec2::from_angle(TAU * i as f32 / count as f32)).collect()
}

/// Points on an arc from `start` to `end` (radians), with both ends.
pub fn arc(centre: Vec2, radius: f32, start: f32, end: f32, steps: usize) -> Vec<Vec2> {
    let at = |i: usize| start + (end - start) * i as f32 / steps as f32;
    (0..=steps).map(|i| centre + radius * Vec2::from_angle(at(i))).collect()
}

/// A rectangle around `centre`, with round corners.
pub fn rounded_rect(centre: Vec2, size: Vec2, radius: f32, steps: usize) -> Vec<Vec2> {
    let h = size / 2.0;
    let corners = [h, Vec2::new(-h.x, h.y), -h, Vec2::new(h.x, -h.y)].map(|c| centre + c);
    round_corners(&corners, radius, steps)
}

/// A straight slot with round ends.
pub fn slot(from: Vec2, to: Vec2, radius: f32, steps: usize) -> Vec<Vec2> {
    let angle = (to - from).to_angle();
    let mut points = arc(to, radius, angle - PI / 2.0, angle + PI / 2.0, steps);
    points.extend(arc(from, radius, angle + PI / 2.0, angle + PI * 1.5, steps));
    points
}

/// Rounds each corner of a closed loop. A short side gets a smaller radius.
pub fn round_corners(points: &[Vec2], radius: f32, steps: usize) -> Vec<Vec2> {
    let each: Vec<(Vec2, f32)> = points.iter().map(|p| (*p, radius)).collect();
    round_each(&each, steps)
}

/// The same, with one radius for each corner. A radius of 0 keeps the corner sharp.
pub fn round_each(points: &[(Vec2, f32)], steps: usize) -> Vec<Vec2> {
    let n = points.len();
    let mut out = Vec::new();
    for i in 0..n {
        let (p, radius) = points[i];
        let (a, b) = (points[(i + n - 1) % n].0 - p, points[(i + 1) % n].0 - p);
        let (la, lb) = (a.length(), b.length());
        let half = a.angle_to(b).abs() / 2.0;
        if radius <= 0.0 || la < 1e-6 || lb < 1e-6 || half > PI / 2.0 - 1e-3 || half < 1e-3 {
            out.push(p);
            continue;
        }
        let back = (radius / half.tan()).min(la.min(lb) * 0.499);
        let r = back * half.tan();
        let (a, b) = (a / la, b / lb);
        let centre = p + (a + b).normalize() * (r / half.sin());
        let start = (p + a * back - centre).to_angle();
        let turn = (p + a * back - centre).angle_to(p + b * back - centre);
        out.extend(arc(centre, r, start, start + turn, steps));
    }
    out
}

/// A soft curve through all points. `steps` is the number of parts between two points.
pub fn smooth(points: &[Vec2], steps: usize, closed: bool) -> Vec<Vec2> {
    let n = points.len() as isize;
    let get = |i: isize| {
        if closed { points[i.rem_euclid(n) as usize] } else { points[i.clamp(0, n - 1) as usize] }
    };
    let spans = if closed { n } else { n - 1 };
    let mut out = Vec::new();
    for i in 0..spans {
        let (a, b, c, d) = (get(i - 1), get(i), get(i + 1), get(i + 2));
        for s in 0..steps {
            let t = s as f32 / steps as f32;
            out.push(
                0.5 * (2.0 * b
                    + (c - a) * t
                    + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t
                    + (3.0 * b - a - 3.0 * c + d) * t * t * t),
            );
        }
    }
    if !closed {
        out.push(points[points.len() - 1]);
    }
    out
}

/// The outline of an outline with holes, as triangles. The indices count the outer points first,
/// then the points of each hole.
pub fn triangulate(outer: &[Vec2], holes: &[Vec<Vec2>]) -> Vec<[u32; 3]> {
    let mut all: Vec<Vec2> = outer.to_vec();
    let mut ring: Vec<usize> = (0..outer.len()).collect();
    if area(outer) < 0.0 {
        ring.reverse();
    }
    let mut hole_rings = Vec::new();
    for hole in holes {
        let start = all.len();
        all.extend(hole);
        let mut r: Vec<usize> = (start..all.len()).collect();
        if area(hole) > 0.0 {
            r.reverse();
        }
        hole_rings.push(r);
    }
    // Join each hole to the ring with a bridge. Start with the hole that is the most to the right.
    let right = |r: &Vec<usize>| r.iter().map(|&i| all[i].x).fold(f32::MIN, f32::max);
    hole_rings.sort_by(|a, b| right(b).total_cmp(&right(a)));
    for index in 0..hole_rings.len() {
        let hole = hole_rings[index].clone();
        let mut best = (f32::MAX, 0, 0);
        for (h, &hi) in hole.iter().enumerate() {
            for (r, &ri) in ring.iter().enumerate() {
                let d = all[hi].distance_squared(all[ri]);
                if d < best.0 && can_see(&all, &ring, &hole_rings[index..], hi, ri) {
                    best = (d, h, r);
                }
            }
        }
        let (_, h, r) = best;
        let mut bridge = vec![];
        bridge.extend(hole[h..].iter().chain(&hole[..=h]));
        bridge.push(ring[r]);
        ring.splice(r + 1..r + 1, bridge);
    }
    clip_ears(&all, ring)
}

fn crosses(a: Vec2, b: Vec2, c: Vec2, d: Vec2) -> bool {
    let side = |p: Vec2, q: Vec2, r: Vec2| (q - p).perp_dot(r - p);
    side(a, b, c) * side(a, b, d) < 0.0 && side(c, d, a) * side(c, d, b) < 0.0
}

fn can_see(all: &[Vec2], ring: &[usize], holes: &[Vec<usize>], from: usize, to: usize) -> bool {
    let blocked = |loop_: &[usize]| {
        (0..loop_.len()).any(|i| {
            let (a, b) = (loop_[i], loop_[(i + 1) % loop_.len()]);
            a != from
                && b != from
                && a != to
                && b != to
                && crosses(all[from], all[to], all[a], all[b])
        })
    };
    !blocked(ring) && !holes.iter().any(|h| blocked(h))
}

fn clip_ears(all: &[Vec2], mut ring: Vec<usize>) -> Vec<[u32; 3]> {
    let mut out = Vec::new();
    let mut from = 0;
    while ring.len() > 3 {
        let n = ring.len();
        let mut found = None;
        let mut spare = (f32::MIN, 0);
        for step in 0..n {
            let i = (from + step) % n;
            let (a, b, c) = (all[ring[(i + n - 1) % n]], all[ring[i]], all[ring[(i + 1) % n]]);
            let turn = (b - a).perp_dot(c - b);
            if turn <= 0.0 {
                // A corner without area can go when there is no real ear.
                if turn > spare.0 {
                    spare = (turn, i);
                }
                continue;
            }
            let inside = |p: Vec2| {
                (b - a).perp_dot(p - a) >= 0.0
                    && (c - b).perp_dot(p - b) >= 0.0
                    && (a - c).perp_dot(p - c) >= 0.0
            };
            let free = ring.iter().all(|&k| {
                let p = all[k];
                p == a || p == b || p == c || !inside(p)
            });
            if free {
                found = Some(i);
                break;
            }
        }
        let i = found.unwrap_or(spare.1);
        let n = ring.len();
        out.push([ring[(i + n - 1) % n] as u32, ring[i] as u32, ring[(i + 1) % n] as u32]);
        ring.remove(i);
        // Go to another place, so the triangles do not all start at one corner.
        from = if ring.is_empty() { 0 } else { (i + 1) % ring.len() };
    }
    if ring.len() == 3 {
        out.push([ring[0] as u32, ring[1] as u32, ring[2] as u32]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn covered(outer: &[Vec2], holes: &[Vec<Vec2>]) -> f32 {
        let all: Vec<Vec2> = outer.iter().chain(holes.iter().flatten()).copied().collect();
        triangulate(outer, holes)
            .iter()
            .map(|t| area(&t.map(|i| all[i as usize])))
            .inspect(|a| assert!(*a > -1e-5))
            .sum()
    }

    #[test]
    fn triangles_cover_the_outline_without_the_holes() {
        let outer = rounded_rect(Vec2::ZERO, Vec2::new(8.0, 3.0), 0.4, 6);
        let holes: Vec<_> =
            [-3.0, -1.0, 1.0, 3.0].iter().map(|x| circle(Vec2::new(*x, 0.2), 0.5, 24)).collect();
        let expected = area(&outer) - holes.iter().map(|h| area(h)).sum::<f32>();
        assert!((covered(&outer, &holes) - expected).abs() < 1e-3);
    }

    #[test]
    fn a_bent_outline_works() {
        let points =
            [(0., 0.), (4., 0.), (4., 3.), (3., 3.), (3., 1.), (1., 1.), (1., 3.), (0., 3.)];
        let outer = points.map(Vec2::from);
        assert!((covered(&outer, &[]) - 8.0).abs() < 1e-4);
    }

    #[test]
    fn round_corners_keep_the_size() {
        let r = rounded_rect(Vec2::ZERO, Vec2::new(4.0, 2.0), 0.5, 16);
        assert!((area(&r) - (8.0 - (4.0 - PI) * 0.25)).abs() < 1e-2);
        assert!(r.iter().all(|p| p.x.abs() <= 2.0001 && p.y.abs() <= 1.0001));
    }

    #[test]
    fn a_slot_has_round_ends() {
        let s = slot(Vec2::ZERO, Vec2::new(2.0, 0.0), 0.5, 16);
        assert!((area(&s) - (2.0 + PI * 0.25)).abs() < 1e-2);
    }
}
