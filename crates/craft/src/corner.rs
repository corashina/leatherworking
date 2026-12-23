//! The corners of a piece: two strokes of the knife meet there.

use leather_core::{Point, signed_area};

/// Two ends this near to each other are one corner already.
const SAME_MM: f32 = 0.02;
/// The strokes cross, or their lines meet, this near to their ends.
const REACH_MM: f32 = 8.0;
/// The direction of an end is the direction of this length.
const END_MM: f32 = 2.0;
/// Lines at a smaller angle than this have no clear crossing: they are the two sides of a slit.
const LEAST_SINE: f32 = 0.2;

/// The outline from strokes that go around the piece. At each corner a stroke can be too long or too
/// short. The knife cuts off what is too long, and a short stroke goes on to the next one.
pub fn join_corners(strokes: &[Vec<Point>]) -> Vec<Point> {
    let mut strokes: Vec<Vec<Point>> = strokes.to_vec();
    let count = strokes.len();
    for i in 0..count {
        let next = (i + 1) % count;
        let end: Vec<Point> = strokes[i].iter().rev().copied().collect();
        let start = &strokes[next];
        if end.len() < 2 || start.len() < 2 {
            continue;
        }
        if end[0].distance(start[0]) <= SAME_MM {
            strokes[next][0] = end[0];
        } else if let Some((at, of_end, of_start)) = crossing(&end, start, i == next) {
            let keep = strokes[i].len() - of_end;
            // The start is first: one stroke can go around the full piece.
            let before = strokes[next].len();
            strokes[next].splice(..of_start, [at]);
            let keep = if i == next { keep + strokes[i].len() - before } else { keep };
            strokes[i].truncate(keep);
            strokes[i].push(at);
        }
    }
    strokes.concat()
}

/// The place where two lines cross near their starts, or where they meet before their starts. Also
/// the number of points of each line before this place.
fn crossing(a: &[Point], b: &[Point], is_one: bool) -> Option<(Point, usize, usize)> {
    let inner = |line: &[Point]| {
        let far = line.iter().copied().find(|p| p.distance(line[0]) >= END_MM);
        far.unwrap_or(line[line.len() - 1])
    };
    let (inner_a, inner_b) = (inner(a), inner(b));
    if lines_meet(a[0], inner_a, b[0], inner_b, LEAST_SINE).is_none() {
        return if is_one { None } else { last_crossing(a, b) };
    }
    // The sides near the start, after a side that goes on from it. Each has its distance.
    let sides = |line: &[Point], inner: Point| {
        let back = -REACH_MM / line[0].distance(inner).max(1e-3);
        let mut sides = vec![(line[0], line[0].lerp(inner, back), 0.0)];
        let mut away = 0.0;
        for pair in line.windows(2) {
            if away >= REACH_MM {
                break;
            }
            sides.push((pair[0], pair[1], away));
            away += pair[0].distance(pair[1]);
        }
        sides
    };
    let (sides_a, sides_b) = (sides(a, inner_a), sides(b, inner_b));
    let mut best: Option<(f32, (Point, usize, usize))> = None;
    for (i, (a, to_a, away_a)) in sides_a.iter().enumerate() {
        for (j, (b, to_b, away_b)) in sides_b.iter().enumerate() {
            let Some((at, t, u)) = lines_meet(*a, *to_a, *b, *to_b, LEAST_SINE) else { continue };
            let on = 0.0..=1.0;
            let away = away_a + a.distance(at) + away_b + b.distance(at);
            if on.contains(&t) && on.contains(&u) && best.is_none_or(|best| away < best.0) {
                best = Some((away, (at, i, j)));
            }
        }
    }
    best.map(|best| best.1)
}

/// The two sides of a narrow slit can cross near its end. The slit ends at the first crossing from
/// its open end.
fn last_crossing(a: &[Point], b: &[Point]) -> Option<(Point, usize, usize)> {
    let sides = (1..a.len()).rev().flat_map(|i| (1..b.len()).rev().map(move |j| (i, j)));
    let mut crossings = sides.filter_map(|(i, j)| {
        let (at, t, u) = lines_meet(a[i - 1], a[i], b[j - 1], b[j], 0.0)?;
        let on = 0.0..=1.0;
        if !on.contains(&t) || !on.contains(&u) {
            return None;
        }
        // The part that goes away must be only a very narrow end.
        let end: Vec<Point> = a[..i].iter().rev().chain(&b[..j]).chain([&at]).copied().collect();
        (signed_area(&end).abs() < 1.0).then_some((at, i, j))
    });
    crossings.next()
}

/// Where the lines a-b and c-d meet, and the part of each line before this place. `None` when the
/// sine of their angle is smaller than `least`.
fn lines_meet(a: Point, b: Point, c: Point, d: Point, least: f32) -> Option<(Point, f32, f32)> {
    let (ab, cd) = ((b.x - a.x, b.y - a.y), (d.x - c.x, d.y - c.y));
    let across = ab.0 * cd.1 - ab.1 * cd.0;
    if across.abs() < least * a.distance(b) * c.distance(d) || across == 0.0 {
        return None;
    }
    let ac = (c.x - a.x, c.y - a.y);
    let t = (ac.0 * cd.1 - ac.1 * cd.0) / across;
    let u = (ac.0 * ab.1 - ac.1 * ab.0) / across;
    Some((a.lerp(b, t), t, u))
}
