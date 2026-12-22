//! Turns the short shape notation of the data files into points.
//! All lengths are in mm. An outline is closed and counter-clockwise. Its grain side is up.

use leather_core::{Point, nearest_on_path, path_length, point_along, signed_area};
use serde::Deserialize;

/// The largest distance between a curve and its points.
const CURVE_ERROR_MM: f32 = 0.02;
/// Points nearer than this are one point.
const SAME_MM: f32 = 1e-3;

/// One node of a path.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(untagged)]
enum Node {
    /// `[x, y]`: a sharp corner.
    Corner([f32; 2]),
    /// `[x, y, r]`: a corner with radius `r`.
    Round([f32; 3]),
    /// `[c1x, c1y, c2x, c2y, x, y]`: a cubic curve from the node before to `x, y`.
    Curve([f32; 6]),
}

impl Node {
    fn end(self) -> Point {
        match self {
            Node::Corner([x, y]) | Node::Round([x, y, _]) | Node::Curve([_, _, _, _, x, y]) => {
                Point { x, y }
            }
        }
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum OutlineDef {
    Path(Vec<Node>),
    Named(NamedShape),
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum NamedShape {
    /// `[width, height]` or `[width, height, radius]`, centred at 0,0.
    Rect(Vec<f32>),
    /// A diameter, centred at 0,0.
    Circle(f32),
    /// The right half of a symmetric shape, from the lowest point to the highest point at x = 0.
    Half(Vec<Node>),
}

/// A closed shape.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(try_from = "OutlineDef")]
pub struct Outline(pub Vec<Point>);

/// An open path.
#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(try_from = "Vec<Node>")]
pub struct Path(pub Vec<Point>);

impl TryFrom<Vec<Node>> for Path {
    type Error = String;
    fn try_from(nodes: Vec<Node>) -> Result<Self, String> {
        Ok(Self(flatten(&nodes, false)?))
    }
}

impl TryFrom<OutlineDef> for Outline {
    type Error = String;
    fn try_from(def: OutlineDef) -> Result<Self, String> {
        let nodes = match def {
            OutlineDef::Path(nodes) => nodes,
            OutlineDef::Named(NamedShape::Half(half)) => mirror(&half)?,
            OutlineDef::Named(NamedShape::Rect(v)) => {
                let (w, h, r) = match v[..] {
                    [w, h] => (w / 2.0, h / 2.0, 0.0),
                    [w, h, r] => (w / 2.0, h / 2.0, r),
                    _ => return Err("rect needs 2 or 3 numbers".into()),
                };
                [[-w, -h, r], [w, -h, r], [w, h, r], [-w, h, r]].map(Node::Round).to_vec()
            }
            OutlineDef::Named(NamedShape::Circle(d)) => {
                let r = d / 2.0;
                let count = arc_steps(r, std::f32::consts::TAU).max(16);
                let at = |i| std::f32::consts::TAU * i as f32 / count as f32;
                let points = (0..count).map(|i| Point { x: r * at(i).cos(), y: r * at(i).sin() });
                return Ok(Self(points.collect()));
            }
        };
        let points = flatten(&nodes, true)?;
        if signed_area(&points) <= 0.0 {
            return Err("an outline must be counter-clockwise".into());
        }
        Ok(Self(points))
    }
}

/// Adds the left half to the right half.
fn mirror(half: &[Node]) -> Result<Vec<Node>, String> {
    let (Some(first), Some(last)) = (half.first(), half.last()) else {
        return Err("half needs nodes".into());
    };
    if first.end().x != 0.0 || last.end().x != 0.0 {
        return Err("half must start and end at x = 0".into());
    }
    let mut nodes = half.to_vec();
    for i in (1..half.len()).rev() {
        let end = half[i - 1].end();
        match half[i] {
            Node::Curve([ax, ay, bx, by, _, _]) => {
                nodes.push(Node::Curve([-bx, by, -ax, ay, -end.x, end.y]));
            }
            _ if i == 1 => {}
            _ => nodes.push(match half[i - 1] {
                Node::Round([x, y, r]) => Node::Round([-x, y, r]),
                _ => Node::Corner([-end.x, end.y]),
            }),
        }
    }
    Ok(nodes)
}

fn flatten(nodes: &[Node], closed: bool) -> Result<Vec<Point>, String> {
    let n = nodes.len();
    if n < if closed { 3 } else { 2 } {
        return Err("too few nodes".into());
    }
    if matches!(nodes[0], Node::Curve(_)) {
        return Err("the first node cannot be a curve".into());
    }
    let mut points = Vec::new();
    // The length that the radius of each node takes from its two sides.
    let mut cuts = vec![0.0; n];
    for (i, node) in nodes.iter().enumerate() {
        let before = nodes[(i + n - 1) % n].end();
        match *node {
            Node::Corner([x, y]) => points.push(Point { x, y }),
            Node::Round([x, y, 0.0]) => points.push(Point { x, y }),
            Node::Round([x, y, r]) => {
                let is_end = !closed && (i == 0 || i == n - 1);
                if is_end || matches!(nodes[(i + 1) % n], Node::Curve(_)) {
                    return Err(format!("no radius is possible at {x}, {y}"));
                }
                let next = nodes[(i + 1) % n].end();
                cuts[i] = round_corner(before, Point { x, y }, next, r, &mut points);
            }
            Node::Curve([ax, ay, bx, by, x, y]) => {
                let [a, b, end] = [(ax, ay), (bx, by), (x, y)].map(|(x, y)| Point { x, y });
                let length = before.distance(a) + a.distance(b) + b.distance(end);
                let count = (length / 1.0).ceil().clamp(8.0, 200.0) as usize;
                points.extend((1..=count).map(|i| {
                    let t = i as f32 / count as f32;
                    let (ab, bc, cd) = (before.lerp(a, t), a.lerp(b, t), b.lerp(end, t));
                    ab.lerp(bc, t).lerp(bc.lerp(cd, t), t)
                }));
            }
        }
    }
    if points.iter().any(|p| !p.is_finite()) {
        return Err("a number is not finite".into());
    }
    for (i, cut) in cuts.iter().enumerate() {
        let (a, b) = (nodes[i].end(), nodes[(i + 1) % n].end());
        if cut + cuts[(i + 1) % n] > a.distance(b) + 0.01 {
            return Err(format!("a radius is too large between {a:?} and {b:?}"));
        }
    }
    points.dedup_by(|a, b| a.distance(*b) < SAME_MM);
    while closed && points.len() > 1 && points[0].distance(points[points.len() - 1]) < SAME_MM {
        points.pop();
    }
    Ok(points)
}

fn arc_steps(r: f32, angle: f32) -> usize {
    let step = 2.0 * (1.0 - CURVE_ERROR_MM / r.max(CURVE_ERROR_MM * 2.0)).acos();
    (angle / step).ceil() as usize
}

/// Adds an arc. Gives the length that it takes from each side.
fn round_corner(before: Point, corner: Point, next: Point, r: f32, points: &mut Vec<Point>) -> f32 {
    let unit = |to: Point| {
        let d = corner.distance(to);
        ((to.x - corner.x) / d, (to.y - corner.y) / d)
    };
    let (a, b) = (unit(before), unit(next));
    let between = (a.0 * b.0 + a.1 * b.1).clamp(-1.0, 1.0).acos();
    let cut = r / (between / 2.0).tan();
    let to_centre = r / (between / 2.0).sin();
    let middle = ((a.0 + b.0), (a.1 + b.1));
    let length = middle.0.hypot(middle.1);
    let centre =
        (corner.x + middle.0 / length * to_centre, corner.y + middle.1 / length * to_centre);
    let start = (corner.y + a.1 * cut - centre.1).atan2(corner.x + a.0 * cut - centre.0);
    let turn = std::f32::consts::PI - between;
    // A left turn goes counter-clockwise.
    let turn = if a.0 * b.1 - a.1 * b.0 < 0.0 { turn } else { -turn };
    let count = arc_steps(r, turn.abs()).max(4);
    points.extend((0..=count).map(|i| {
        let angle = start + turn * i as f32 / count as f32;
        Point { x: centre.0 + r * angle.cos(), y: centre.1 + r * angle.sin() }
    }));
    cut
}

/// The outline moved inward by `inset` mm. A negative value moves it outward. Corners stay sharp.
pub fn inset(outline: &[Point], inset: f32) -> Vec<Point> {
    if inset == 0.0 {
        return outline.to_vec();
    }
    struct Edge {
        a: [f64; 2],
        dir: [f64; 2],
    }
    let n = outline.len();
    let mut edges: Vec<Edge> = (0..n)
        .map(|i| {
            let (a, b) = (outline[i], outline[(i + 1) % n]);
            let d = [(b.x - a.x) as f64, (b.y - a.y) as f64];
            let length = d[0].hypot(d[1]);
            let dir = [d[0] / length, d[1] / length];
            let a = [a.x as f64 - dir[1] * inset as f64, a.y as f64 + dir[0] * inset as f64];
            Edge { a, dir }
        })
        .collect();
    // The point where the edge before `i` meets edge `i`.
    let meet = |edges: &[Edge], i: usize| {
        let (p, q) = (&edges[(i + edges.len() - 1) % edges.len()], &edges[i]);
        let cross = p.dir[0] * q.dir[1] - p.dir[1] * q.dir[0];
        if cross.abs() < 1e-6 {
            return q.a;
        }
        let d = [q.a[0] - p.a[0], q.a[1] - p.a[1]];
        let t = (d[0] * q.dir[1] - d[1] * q.dir[0]) / cross;
        [p.a[0] + p.dir[0] * t, p.a[1] + p.dir[1] * t]
    };
    loop {
        let points: Vec<[f64; 2]> = (0..edges.len()).map(|i| meet(&edges, i)).collect();
        // An edge that turned around is too short for this distance. Remove the worst one.
        let worst = (0..edges.len())
            .map(|i| {
                let (a, b, dir) = (points[i], points[(i + 1) % points.len()], edges[i].dir);
                (i, (b[0] - a[0]) * dir[0] + (b[1] - a[1]) * dir[1])
            })
            .filter(|(_, length)| *length < -1e-9)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        match worst {
            Some((i, _)) if edges.len() > 3 => drop(edges.remove(i)),
            _ => {
                let points = points.iter().map(|p| Point { x: p[0] as f32, y: p[1] as f32 });
                return points.collect();
            }
        }
    }
}

/// The part of a closed outline from the place nearest to `from` to the place nearest to `to`,
/// counter-clockwise. The same place gives the full outline.
pub fn span(outline: &[Point], from: Point, to: Point) -> Vec<Point> {
    let mut closed = outline.to_vec();
    closed.extend(outline.first());
    let total = path_length(&closed);
    let along = |p| nearest_on_path(p, &closed).map_or(0.0, |hit| hit.along_mm);
    let start = along(from);
    let mut end = along(to);
    if end <= start + SAME_MM {
        end += total;
    }
    let mut points = vec![point_along(&closed, start)];
    let mut at = 0.0;
    for lap in 0..2 {
        for pair in closed.windows(2) {
            if at > start + SAME_MM && at < end - SAME_MM {
                points.push(pair[0]);
            }
            at += pair[0].distance(pair[1]);
        }
        at = total * (lap + 1) as f32;
    }
    points.push(point_along(&closed, if end > total { end - total } else { end }));
    points
}

/// Splits a closed outline at its sharp corners. Each part is one pull of the knife.
/// An outline without a sharp corner gives one closed path.
pub fn strokes(outline: &[Point], sharp_deg: f32) -> Vec<Vec<Point>> {
    let n = outline.len();
    let sharp: Vec<usize> = (0..n)
        .filter(|&i| {
            let (a, b, c) = (outline[(i + n - 1) % n], outline[i], outline[(i + 1) % n]);
            let turn = (c.y - b.y).atan2(c.x - b.x) - (b.y - a.y).atan2(b.x - a.x);
            turn.sin().atan2(turn.cos()).abs() > sharp_deg.to_radians()
        })
        .collect();
    let starts = if sharp.is_empty() { vec![0] } else { sharp };
    (0..starts.len())
        .map(|k| {
            let (a, b) = (starts[k], starts[(k + 1) % starts.len()]);
            let count = if b > a { b - a } else { b + n - a };
            (0..=count).map(|i| outline[(a + i) % n]).collect()
        })
        .collect()
}

/// The lowest and the highest corner of the box around the points.
pub fn bounds(points: &[Point]) -> (Point, Point) {
    let start = Point { x: f32::INFINITY, y: f32::INFINITY };
    points.iter().fold((start, Point { x: -start.x, y: -start.y }), |(low, high), p| {
        (
            Point { x: low.x.min(p.x), y: low.y.min(p.y) },
            Point { x: high.x.max(p.x), y: high.y.max(p.y) },
        )
    })
}

/// True if two edges of the outline touch or cross.
pub fn crosses_itself(outline: &[Point]) -> bool {
    let n = outline.len();
    let side = |a: Point, b: Point, c: Point| {
        (b.x - a.x) as f64 * (c.y - a.y) as f64 - (b.y - a.y) as f64 * (c.x - a.x) as f64
    };
    (0..n).any(|i| {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        (i + 2..n).filter(|j| (j + 1) % n != i).any(|j| {
            let (c, d) = (outline[j], outline[(j + 1) % n]);
            let apart = |a: f32, b: f32, c: f32, d: f32| a.max(b) < c.min(d) || c.max(d) < a.min(b);
            !apart(a.x, b.x, c.x, d.x)
                && !apart(a.y, b.y, c.y, d.y)
                && side(a, b, c) * side(a, b, d) <= 0.0
                && side(c, d, a) * side(c, d, b) <= 0.0
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use leather_core::distance_to_path;

    fn outline(json: &str) -> Outline {
        serde_json::from_str(json).unwrap()
    }

    fn closed(points: &[Point]) -> Vec<Point> {
        points.iter().chain(points.first()).copied().collect()
    }

    #[test]
    fn rect_and_circle_have_the_correct_area() {
        assert_eq!(signed_area(&outline(r#"{"rect":[100,70]}"#).0), 7000.0);
        let round = signed_area(&outline(r#"{"rect":[100,70,10]}"#).0);
        assert!((round - (7000.0 - 400.0 + 314.16)).abs() < 1.0, "{round}");
        let circle = signed_area(&outline(r#"{"circle":20}"#).0);
        assert!((circle - 314.16).abs() < 1.0, "{circle}");
    }

    #[test]
    fn half_is_mirrored() {
        let half = outline(r#"{"half":[[0,-10],[20,-10,5],[20,0],[20,8,10,10,0,10]]}"#);
        for p in &half.0 {
            let mirrored = Point { x: -p.x, y: p.y };
            assert!(distance_to_path(mirrored, &closed(&half.0)) < 0.05, "{p:?}");
        }
        assert_eq!(bounds(&half.0).0, Point { x: -20.0, y: -10.0 });
        let curved_start = outline(r#"{"half":[[0,-10],[10,-10,20,-5,20,0],[0,10]]}"#);
        assert_eq!(bounds(&curved_start.0).0.x, -20.0);
        assert!(!crosses_itself(&curved_start.0));
    }

    #[test]
    fn bad_shapes_are_refused() {
        for json in [
            "[[0,0],[1,0]]",
            "[[0,0],[0,10],[10,10],[10,0]]",
            r#"{"rect":[10,10,6]}"#,
            r#"{"half":[[1,0],[5,5],[0,10]]}"#,
            r#"{"square":[1,1]}"#,
            "[[0,0],[10,0,2],[10,5,5,10,0,10]]",
        ] {
            assert!(serde_json::from_str::<Outline>(json).is_err(), "{json}");
        }
    }

    #[test]
    fn inset_keeps_its_distance_also_when_it_is_larger_than_the_radius() {
        for json in [r#"{"rect":[100,70,3]}"#, r#"{"rect":[100,70,12]}"#, r#"{"circle":60}"#] {
            let o = outline(json).0;
            for p in inset(&o, 4.0) {
                let d = distance_to_path(p, &closed(&o));
                assert!((3.9..5.7).contains(&d), "{json}: {d}");
            }
        }
        let o = inset(&outline(r#"{"rect":[100,70,3]}"#).0, 4.0);
        assert!((signed_area(&o) - 92.0 * 62.0).abs() < 1.0);
        let o = inset(&outline(r#"{"rect":[100,70]}"#).0, -8.0);
        assert!((signed_area(&o) - 116.0 * 86.0).abs() < 1.0);
    }

    #[test]
    fn span_goes_counter_clockwise() {
        let o = outline(r#"{"rect":[100,70]}"#).0;
        let (a, b) = (Point { x: -50.0, y: 35.0 }, Point { x: 50.0, y: 35.0 });
        assert_eq!(path_length(&span(&o, a, b)), 240.0);
        assert_eq!(path_length(&span(&o, b, a)), 100.0);
        assert_eq!(path_length(&span(&o, a, a)), 340.0);
        assert_eq!(span(&o, a, b).len(), 4);
    }

    #[test]
    fn strokes_split_at_sharp_corners_only() {
        assert_eq!(strokes(&outline(r#"{"rect":[100,70]}"#).0, 30.0).len(), 4);
        let one = strokes(&outline(r#"{"rect":[100,70,10]}"#).0, 30.0);
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].first(), one[0].last());
    }

    #[test]
    fn a_crossing_is_found() {
        assert!(!crosses_itself(&outline(r#"{"rect":[100,70,10]}"#).0));
        let p = |x, y| Point { x, y };
        // Two edges on one straight line, but apart.
        assert!(!crosses_itself(
            &outline("[[-5,-9],[5,-9],[5,0],[9,0],[9,9],[-9,9],[-9,0],[-5,0]]").0
        ));
        assert!(crosses_itself(&[p(0.0, 0.0), p(10.0, 10.0), p(10.0, 0.0), p(0.0, 10.0)]));
    }
}
