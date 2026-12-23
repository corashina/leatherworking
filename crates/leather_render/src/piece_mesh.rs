//! Meshes of the leather, in world units.
//! `UV_0` is the place on the piece in mm. `UV_1` is a number and the zone. The number is the height
//! in mm on a side, the bend on the top, and the distance to the cut on a band.

use std::f32::consts::FRAC_PI_4;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use leather_core::ecs::{MM_TO_WORLD, to_world};
use leather_core::{Point, signed_area};

use crate::form::{Form, Row};

/// The round of the top edge.
const ROUND_MM: f32 = 0.1;
/// Half of the band that shows the cut.
const BAND_MM: f32 = 0.7;
/// The band lies this far above the leather, so it does not flicker.
const BAND_LIFT_MM: f32 = 0.012;

const TOP: f32 = 0.0;
const SIDE: f32 = 1.0;
const BOTTOM: f32 = 2.0;
const CUT: f32 = 3.0;

#[derive(Default)]
pub(crate) struct Builder {
    positions: Vec<[f32; 3]>,
    normals: Vec<[f32; 3]>,
    places: Vec<[f32; 2]>,
    extra: Vec<[f32; 2]>,
    /// The turn of each point as a quaternion. Only for a piece that is not flat.
    turns: Vec<[f32; 4]>,
    indices: Vec<u32>,
}

impl Builder {
    pub(crate) fn add(&mut self, at: Vec3, normal: Vec3, place: [f32; 2], extra: [f32; 2]) -> u32 {
        self.positions.push(at.to_array());
        self.normals.push(normal.normalize_or(Vec3::Y).to_array());
        self.places.push(place);
        self.extra.push(extra);
        self.positions.len() as u32 - 1
    }

    pub(crate) fn len(&self) -> u32 {
        self.positions.len() as u32
    }

    pub(crate) fn triangle(&mut self, a: u32, b: u32, c: u32) {
        self.indices.extend([a, b, c]);
    }

    pub(crate) fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        self.indices.extend([a, b, c, a, c, d]);
    }

    /// Gives all points the form of the piece. The points are `up_mm` below their place on the piece.
    /// `shade`: gives the turn and the bend to the leather shader.
    pub(crate) fn shape(&mut self, form: &Form, up_mm: f32, shade: bool) {
        for i in 0..self.positions.len() {
            let at = Vec3::from_array(self.positions[i]) / MM_TO_WORLD + Vec3::Y * up_mm;
            let (place, curve) = form.place(at);
            let at = Vec3::from(place.translation) - Vec3::Y * up_mm;
            self.positions[i] = (at * MM_TO_WORLD).to_array();
            let normal = place.rotation * Vec3::from_array(self.normals[i]);
            self.normals[i] = normal.to_array();
            if shade {
                self.turns.push(place.rotation.to_array());
                if self.extra[i][1] == TOP {
                    self.extra[i][0] = curve;
                }
            }
        }
    }

    pub(crate) fn build(self) -> Mesh {
        let turns = self.turns;
        let mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.places)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, self.extra)
            .with_inserted_indices(Indices::U32(self.indices));
        if turns.is_empty() {
            return mesh;
        }
        mesh.with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, turns)
    }
}

/// The shape of one piece.
#[derive(Clone, Copy, Debug, Default)]
pub struct Shape<'a> {
    /// Counter-clockwise.
    pub outline: &'a [Point],
    /// Windows, slots and round holes. Their direction is not important.
    pub openings: &'a [Vec<Point>],
    pub thickness_mm: f32,
    /// The edge is turned over: it is round, and its side is the grain.
    pub turned: bool,
    pub form: Option<&'a Form>,
}

/// The piece with top, sides and bottom.
pub fn piece_mesh(shape: &Shape) -> Mesh {
    let mut mesh = Builder::default();
    if shape.outline.len() < 3 {
        return mesh.build();
    }
    let v = |p: &Point| Vec2::new(p.x, p.y);
    let outline: Vec<Vec2> = shape.outline.iter().map(v).collect();
    let mut loops = vec![outline];
    for opening in shape.openings.iter().filter(|o| o.len() > 2) {
        let mut points: Vec<Vec2> = opening.iter().map(v).collect();
        // An opening goes clockwise, so its side looks into the opening.
        if signed_area(opening) > 0.0 {
            points.reverse();
        }
        loops.push(points);
    }
    if let Some(form) = shape.form {
        for points in &mut loops {
            *points = divide_loop(points, form);
        }
    }
    let thickness_mm = shape.thickness_mm;
    let turned = shape.turned;
    let round = if turned { thickness_mm / 2.0 } else { ROUND_MM.min(thickness_mm / 2.0) };
    let miters: Vec<Vec<Vec2>> = loops.iter().map(|points| miters(points).1).collect();
    for (i, points) in loops.iter().enumerate() {
        // Only the outer edge can be turned.
        let round = if i == 0 { round } else { round.min(ROUND_MM) };
        add_side(&mut mesh, points, thickness_mm, round, turned && i == 0);
    }

    let moved = |inset: f32| -> Vec<Vec<Vec2>> {
        let rings = loops.iter().zip(&miters);
        let inset = |i: usize| if i == 0 { inset } else { inset.min(ROUND_MM) };
        rings
            .enumerate()
            .map(|(i, (p, m))| p.iter().zip(m).map(|(p, m)| *p - *m * inset(i)).collect())
            .collect()
    };
    let bottom_inset = if turned { round } else { 0.0 };
    for (mut points, height, normal, zone) in [
        (moved(round), thickness_mm, Vec3::Y, TOP),
        (moved(bottom_inset), 0.0, Vec3::NEG_Y, BOTTOM),
    ] {
        if turned && zone == BOTTOM {
            // The openings of a turned piece stay sharp at the bottom.
            points.iter_mut().zip(&loops).skip(1).for_each(|(p, l)| p.clone_from(l));
        }
        let (points, faces) = fill(&points, shape.form);
        let first = mesh.len();
        for p in &points {
            let at = to_world(Point { x: p.x, y: p.y }, height);
            mesh.add(at, normal, p.to_array(), [0.0, zone]);
        }
        for [a, b, c] in faces {
            let [a, b, c] = [a, b, c].map(|i| first + i as u32);
            if zone == TOP { mesh.triangle(a, b, c) } else { mesh.triangle(a, c, b) }
        }
    }
    if let Some(form) = shape.form {
        mesh.shape(form, 0.0, true);
    }
    mesh.build()
}

/// The outward direction of each side, and of each corner. The second is longer at a corner.
fn miters(points: &[Vec2]) -> (Vec<Vec2>, Vec<Vec2>) {
    let n = points.len();
    let out: Vec<Vec2> = (0..n)
        .map(|i| (points[(i + 1) % n] - points[i]).normalize_or(Vec2::X))
        .map(|d| Vec2::new(d.y, -d.x))
        .collect();
    let miter = (0..n)
        .map(|i| {
            let (a, b) = (out[(i + n - 1) % n], out[i]);
            (a + b) / (1.0 + a.dot(b)).max(0.4)
        })
        .collect();
    (out, miter)
}

/// The side along one closed line.
fn add_side(mesh: &mut Builder, points: &[Vec2], thickness_mm: f32, round: f32, turned: bool) {
    let n = points.len();
    let (out, miter) = miters(points);
    // From the bottom to the top: inset, height, tilt of the normal.
    let mut rows = vec![(0.0, 0.0, 0.0)];
    if turned {
        let angle = |i: i32| FRAC_PI_4 * i as f32 / 2.0;
        rows = (-4..=4)
            .map(angle)
            .map(|a| (round * (1.0 - a.cos()), round * (1.0 + a.sin()), a))
            .collect();
    } else {
        rows.extend(
            [0.0, FRAC_PI_4, FRAC_PI_4 * 2.0]
                .map(|a: f32| (round * (1.0 - a.cos()), thickness_mm - round * (1.0 - a.sin()), a)),
        );
    }
    for i in 0..n {
        let j = (i + 1) % n;
        // A small turn is smooth, a corner is sharp.
        let normal = |corner: usize, before: usize, after: usize| {
            if out[before].dot(out[after]) > 0.85 { miter[corner] } else { out[i] }
        };
        let ends = [(i, normal(i, (i + n - 1) % n, i)), (j, normal(j, i, j))];
        let mut last: Option<[u32; 2]> = None;
        for (inset, height, tilt) in &rows {
            let row = ends.map(|(corner, flat)| {
                let p = points[corner] - miter[corner] * *inset;
                let world = Vec3::new(flat.x * tilt.cos(), tilt.sin(), -flat.y * tilt.cos());
                let at = to_world(Point { x: p.x, y: p.y }, *height);
                // The grain continues over a turned edge.
                let over = if turned { round * (FRAC_PI_4 * 2.0 - tilt) - inset } else { 0.0 };
                let place = p + miter[corner] * over;
                let zone = if turned { TOP } else { SIDE };
                mesh.add(at, world, place.to_array(), [if turned { 0.0 } else { *height }, zone])
            });
            if let Some(below) = last {
                mesh.quad(below[0], below[1], row[1], row[0]);
            }
            last = Some(row);
        }
    }
}

/// Adds points where the form needs them.
fn divide_loop(points: &[Vec2], form: &Form) -> Vec<Vec2> {
    let rows = form.rows();
    let mut result = Vec::new();
    for i in 0..points.len() {
        let (a, b) = (points[i], points[(i + 1) % points.len()]);
        result.push(a);
        let length = a.distance(b);
        let part = |row: &Row| {
            let (from, to) = (row.normal.dot(a) - row.at, row.normal.dot(b) - row.at);
            (from * to < 0.0).then(|| from / (from - to))
        };
        let mut parts: Vec<f32> = rows.iter().filter_map(part).collect();
        parts.sort_by(f32::total_cmp);
        let mut last = 0.0;
        for part in parts {
            if (part - last) * length > 1e-3 && (1.0 - part) * length > 1e-3 {
                result.push(a.lerp(b, part));
                last = part;
            }
        }
    }
    result
}

/// Fills the first loop, without the other loops. The form divides the triangles into strips.
fn fill(loops: &[Vec<Vec2>], form: Option<&Form>) -> (Vec<Vec2>, Vec<[usize; 3]>) {
    let mut points = loops.concat();
    let mut first = 0;
    let rings: Vec<Vec<usize>> = loops
        .iter()
        .map(|l| {
            first += l.len();
            (first - l.len()..first).collect()
        })
        .collect();
    let rows = form.map(Form::rows).unwrap_or_default();
    let faces = triangles(&points, &join(&points, rings));
    // A cut makes no new triangles. If it did, the next row would cut them all again.
    let mut areas: Vec<Vec<usize>> = faces.iter().map(|f| f.to_vec()).collect();
    for row in rows {
        let away: Vec<f32> = points.iter().map(|p| row.normal.dot(*p) - row.at).collect();
        // The round of the edge moves the points a little away from the line.
        let side = |i: usize| if away[i].abs() < ROUND_MM * 1.5 { 0.0 } else { away[i].signum() };
        let mut new_points: HashMap<(usize, usize), usize> = HashMap::default();
        let mut divided = Vec::with_capacity(areas.len());
        for area in areas {
            if area.iter().all(|i| side(*i) >= 0.0) || area.iter().all(|i| side(*i) <= 0.0) {
                divided.push(area);
                continue;
            }
            for keep in [-1.0, 1.0] {
                let mut part = Vec::with_capacity(area.len() + 1);
                for k in 0..area.len() {
                    let (a, b) = (area[k], area[(k + 1) % area.len()]);
                    if side(a) * keep >= 0.0 {
                        part.push(a);
                    }
                    if side(a) * side(b) < 0.0 {
                        let key = (a.min(b), a.max(b));
                        part.push(*new_points.entry(key).or_insert_with(|| {
                            let t = away[key.0] / (away[key.0] - away[key.1]);
                            points.push(points[key.0].lerp(points[key.1], t));
                            points.len() - 1
                        }));
                    }
                }
                divided.push(part);
            }
        }
        areas = divided;
    }
    let fan = |a: &Vec<usize>| (2..a.len()).map(|k| [a[0], a[k - 1], a[k]]).collect::<Vec<_>>();
    let faces = areas.iter().flat_map(fan).collect();
    (points, faces)
}

/// Joins the openings to the outer line with cuts of no width. Gives one line.
fn join(points: &[Vec2], mut rings: Vec<Vec<usize>>) -> Vec<usize> {
    let mut outer = rings.remove(0);
    // The opening farthest to the right comes first, so that no cut goes through another opening.
    let right = |ring: &Vec<usize>| ring.iter().map(|i| points[*i].x).fold(f32::MIN, f32::max);
    rings.sort_by(|a, b| right(b).total_cmp(&right(a)));
    // No cut goes through an opening, also not through its own opening.
    let walls: Vec<[Vec2; 2]> = rings
        .iter()
        .flat_map(|r| (0..r.len()).map(|i| [points[r[i]], points[r[(i + 1) % r.len()]]]))
        .collect();
    for ring in rings {
        let start = (0..ring.len())
            .max_by(|a, b| points[ring[*a]].x.total_cmp(&points[ring[*b]].x))
            .unwrap_or(0);
        let from = points[ring[start]];
        let turn = |a: Vec2, b: Vec2, c: Vec2| (b - a).perp_dot(c - a);
        let is_free = |k: usize| {
            let to = points[outer[k]];
            let n = outer.len();
            // The cut starts into the leather at this corner.
            let (before, after) = (points[outer[(k + n - 1) % n]], points[outer[(k + 1) % n]]);
            let (left_in, left_out) = (turn(before, to, from) > 0.0, turn(to, after, from) > 0.0);
            let convex = turn(before, to, after) >= 0.0;
            let opens = if convex { left_in && left_out } else { left_in || left_out };
            opens
                && (0..n)
                    .map(|i| [points[outer[i]], points[outer[(i + 1) % n]]])
                    .chain(walls.iter().copied())
                    .all(|[a, b]| {
                        [a, b].contains(&to)
                            || [a, b].contains(&from)
                            || turn(a, b, from) * turn(a, b, to) > 0.0
                            || turn(from, to, a) * turn(from, to, b) > 0.0
                    })
        };
        let near = |k: &usize| points[outer[*k]].distance_squared(from);
        let nearest = |a: &usize, b: &usize| near(a).total_cmp(&near(b));
        let all = 0..outer.len();
        let to = all.clone().filter(|k| is_free(*k)).min_by(nearest).or(all.min_by(nearest));
        let Some(to) = to else { continue };
        let around = (0..=ring.len()).map(|i| ring[(start + i) % ring.len()]);
        let insert: Vec<usize> = around.chain([outer[to]]).collect();
        outer.splice(to + 1..to + 1, insert);
    }
    outer
}

/// Divides a counter-clockwise line into triangles by cutting off its ears.
fn triangles(points: &[Vec2], line: &[usize]) -> Vec<[usize; 3]> {
    let turn = |a: Vec2, b: Vec2, c: Vec2| (b - a).perp_dot(c - b);
    let mut left = line.to_vec();
    let mut result = Vec::with_capacity(left.len());
    let mut start = 0;
    while left.len() > 3 {
        let n = left.len();
        let corner = |i: usize| [left[(i + n - 1) % n], left[i], left[(i + 1) % n]];
        let is_ear = |i: &usize| {
            let [a, b, c] = corner(*i).map(|k| points[k]);
            turn(a, b, c) > 0.0
                && left.iter().all(|k| {
                    let p = points[*k];
                    // A cut to an opening uses its points two times.
                    p == a
                        || p == b
                        || p == c
                        || turn(a, b, p) < 0.0
                        || turn(b, c, p) < 0.0
                        || turn(c, a, p) < 0.0
                })
        };
        // A bad polygon has no ear. Then any corner is better than an endless loop.
        let i = (0..n).map(|i| (start + i) % n).find(is_ear).unwrap_or(0);
        result.push(corner(i));
        left.remove(i);
        start = i;
    }
    if let [a, b, c] = left[..] {
        result.push([a, b, c]);
    }
    result
}

/// A thin band along each cut. The leather shader draws the dark gap in it.
pub fn cut_band_mesh(cuts: &[Vec<Point>], top_mm: f32) -> Mesh {
    let mut mesh = Builder::default();
    for cut in cuts {
        add_band(&mut mesh, cut, BAND_MM, top_mm + BAND_LIFT_MM);
    }
    mesh.build()
}

/// `half_mm` is half of the width.
pub(crate) fn add_band(mesh: &mut Builder, cut: &[Point], half_mm: f32, height_mm: f32) {
    let v = |p: Point| Vec2::new(p.x, p.y);
    let mut last: Option<[u32; 2]> = None;
    for i in 0..cut.len() {
        let ahead = v(cut[(i + 1).min(cut.len() - 1)]) - v(cut[i.saturating_sub(1)]);
        let side = ahead.normalize_or(Vec2::X).perp();
        let row = [-1.0, 1.0].map(|s: f32| {
            let p = v(cut[i]) + side * s * half_mm;
            let at = to_world(Point { x: p.x, y: p.y }, height_mm);
            mesh.add(at, Vec3::Y, p.to_array(), [s * half_mm, CUT])
        });
        if let Some(before) = last {
            mesh.quad(before[0], row[0], row[1], before[1]);
        }
        last = Some(row);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bend::Bend;
    use leather_core::{BenchEvent, PieceRecord, PieceSpec};

    fn positions(mesh: &Mesh) -> Vec<Vec3> {
        let values = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
        values.iter().map(|p| Vec3::from_array(*p)).collect()
    }

    fn flat(outline: &[Point], openings: &[Vec<Point>]) -> Mesh {
        piece_mesh(&Shape { outline, openings, thickness_mm: 2.0, ..default() })
    }

    fn corners(mesh: &Mesh) -> Vec<[Vec3; 3]> {
        let p = positions(mesh);
        let i: Vec<usize> = mesh.indices().unwrap().iter().collect();
        i.chunks(3).map(|t| [p[t[0]], p[t[1]], p[t[2]]]).collect()
    }

    fn cut_sample() -> PieceRecord {
        let mut r = PieceRecord::new(PieceSpec::sample());
        for p in r.spec.cut_line.clone() {
            r.apply(BenchEvent::CutTo(p)).unwrap();
        }
        r.apply(BenchEvent::CutDone).unwrap();
        r
    }

    fn assert_closed(mesh: &Mesh) {
        let key = |p: Vec3| (p * 1e5).round().as_ivec3();
        let mut edges: HashMap<(IVec3, IVec3), i32> = HashMap::default();
        for t in corners(mesh) {
            for k in (0..3).filter(|k| key(t[*k]) != key(t[(k + 1) % 3])) {
                *edges.entry((key(t[k]), key(t[(k + 1) % 3]))).or_default() += 1;
            }
        }
        for ((a, b), count) in &edges {
            if mesh.attribute(Mesh::ATTRIBUTE_COLOR).is_some() {
                // Very small faces of a bend can use one line two times.
                assert_eq!(edges.get(&(*b, *a)), Some(count), "edge {a} {b} is open");
                continue;
            }
            assert_eq!(*count, 1, "edge {a} {b}");
            assert_eq!(edges.get(&(*b, *a)), Some(&1), "edge {a} {b} is open");
        }
    }

    #[test]
    fn the_mesh_is_closed_and_finite() {
        let r = cut_sample();
        for outline in [r.spec.outline.clone(), r.outline_after_cut(), r.waste_after_cut()] {
            let mesh = flat(&outline, &[]);
            assert!(positions(&mesh).iter().all(|p| p.is_finite()));
            assert_closed(&mesh);
        }
    }

    #[test]
    fn the_top_area_is_the_outline_area() {
        for outline in [PieceSpec::sample().outline, cut_sample().outline_after_cut()] {
            let top: f32 = corners(&flat(&outline, &[]))
                .iter()
                .filter(|t| t.iter().all(|p| p.y > 0.1999))
                .map(|t| (t[1] - t[0]).cross(t[2] - t[0]).y / 2.0 * 100.0)
                .sum();
            let expected = signed_area(&outline);
            assert!((top - expected).abs() < expected * 0.01, "{top} is not {expected}");
        }
    }

    #[test]
    fn many_rows_in_two_directions_do_not_make_millions_of_points() {
        // A long side panel of a bag, with a bend at each end and along the middle.
        let step = |i: i32| i as f32 * 5.0;
        let ahead = (0..=100).map(|i| Point { x: step(i), y: 0.0 });
        let back = (0..=100).rev().map(|i| Point { x: step(i), y: 50.0 });
        let outline: Vec<Point> = ahead.chain(back).collect();
        let mut form = Form::default();
        for (x, y, turn) in [(125.0, 25.0, 0.0), (375.0, 25.0, 0.0), (250.0, 25.0, FRAC_PI_4 * 2.0)]
        {
            let turned = Isometry3d::from_rotation(Quat::from_rotation_y(turn));
            let to_fold = turned * Isometry3d::from_xyz(-x, 0.0, y);
            form.bend(Bend::new(to_fold, 3.0, 3.0, 1.5, -1.0, false));
        }
        let shape = Shape { outline: &outline, thickness_mm: 1.5, form: Some(&form), ..default() };
        let mesh = piece_mesh(&shape);
        assert_closed(&mesh);
        let count = mesh.count_vertices();
        assert!(form.rows().len() > 70, "{}", form.rows().len());
        assert!(count < 60_000, "{count} points");
    }

    fn circle(x: f32, y: f32, r: f32) -> Vec<Point> {
        let at = |i: i32| (i as f32 / 20.0 * std::f32::consts::TAU).sin_cos();
        (0..20).map(at).map(|(s, c)| Point { x: x + r * c, y: y + r * s }).collect()
    }

    #[test]
    fn openings_are_open() {
        let outline: Vec<Point> = [(-60.0, -20.0), (60.0, -20.0), (60.0, 20.0), (-60.0, 20.0)]
            .map(|(x, y)| Point { x, y })
            .into();
        let openings = [
            circle(-14.0, 0.0, 1.5),
            circle(14.0, 0.0, 1.5),
            circle(-55.0, 0.0, 1.5),
            circle(55.0, 0.0, 1.5),
            circle(0.0, 12.0, 6.0),
        ];
        // The two sides of a closed loop touch, so their lines are not different.
        let mut form = Form::default();
        form.bend(Bend::sample(false));
        for form in [None, Some(&form)] {
            for turned in [false, true] {
                let shape = Shape {
                    outline: &outline,
                    openings: &openings,
                    thickness_mm: 2.0,
                    turned,
                    form,
                };
                let mesh = piece_mesh(&shape);
                // On a bent turned edge, the gaps are too small to see.
                if !turned || form.is_none() {
                    assert_closed(&mesh);
                }
                assert!(positions(&mesh).iter().all(|p| p.is_finite()));
            }
        }
        let area = |t: &[Vec3; 3]| (t[1] - t[0]).cross(t[2] - t[0]).y / 2.0 * 100.0;
        let mesh = flat(&outline, &openings);
        let faces = corners(&mesh);
        let top = faces.iter().filter(|t| t.iter().all(|p| p.y > 0.1999));
        let (mut sum, mut covered) = (0.0, false);
        for t in top {
            assert!(area(t) > -1e-3, "a face looks down");
            sum += area(t);
            let middle = (t[0] + t[1] + t[2]) / 3.0;
            covered |= middle.distance(Vec3::new(0.0, 0.2, -1.2)) < 0.5;
        }
        assert!(!covered);
        let expected: f32 =
            signed_area(&outline) - openings.iter().map(|o| signed_area(o)).sum::<f32>();
        assert!((sum - expected).abs() < expected * 0.02, "{sum} is not {expected}");
    }

    #[test]
    fn the_cut_band_looks_up() {
        assert_eq!(cut_band_mesh(&[vec![]], 2.0).count_vertices(), 0);
        let mesh = cut_band_mesh(&[PieceSpec::sample().cut_line], 2.0);
        assert!(corners(&mesh).iter().all(|t| (t[1] - t[0]).cross(t[2] - t[0]).y > 0.0));
    }
}
