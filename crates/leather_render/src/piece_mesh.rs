//! Meshes of the leather, in world units.
//! `UV_0` is the place on the piece in mm. `UV_1` is a number and the zone. The number is the height
//! in mm on a side, the bend on the top, and the distance to the cut on a band.

use std::f32::consts::FRAC_PI_4;

use bevy::asset::RenderAssetUsages;
use bevy::math::{DMat2, DVec2};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use leather_core::ecs::{MM_TO_WORLD, to_world};
use leather_core::{Point, distance_to_path, polygon_contains, signed_area};

use crate::form::{Form, Row};

/// The round of the top edge.
const ROUND_MM: f32 = 0.1;
/// Half of the band that shows the cut.
const BAND_MM: f32 = 0.7;
/// The band lies this far above the leather, so it does not flicker.
const BAND_LIFT_MM: f32 = 0.012;

/// Two times the area of the smallest useful triangle, in mm².
const LEAST_AREA: f32 = 1e-3;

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

/// The edge of a piece that is turned over.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Turned {
    /// The outline before the turn. The part outside the finished outline lies below the piece now.
    pub cut: Vec<Point>,
    /// The inner strip that the edge goes around: its outline on this piece, and its thickness.
    pub core: Option<(Vec<Point>, f32)>,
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
    pub turned: Option<&'a Turned>,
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
    let strip = shape.turned.map(|turned| Strip::new(turned, &loops, shape));
    let round = if strip.is_some() { thickness_mm / 2.0 } else { ROUND_MM.min(thickness_mm / 2.0) };
    let miters: Vec<Vec<Vec2>> = loops.iter().map(|points| miters(points).1).collect();
    let (out, back_mm) = strip.as_ref().map_or((0.0, 0.0), |s| (s.out_mm, s.back_mm));
    for (i, points) in loops.iter().enumerate() {
        // Only the outer edge can be turned.
        match strip.as_ref().filter(|_| i == 0) {
            Some(strip) => add_turned_side(&mut mesh, points, thickness_mm, round, strip),
            None => {
                add_side(&mut mesh, points, [back_mm, thickness_mm], round.min(ROUND_MM));
            }
        }
    }

    let moved = |inset: f32| -> Vec<Vec<Vec2>> {
        let rings = loops.iter().zip(&miters);
        let inset = |i: usize| if i == 0 { inset } else { inset.clamp(0.0, ROUND_MM) };
        rings
            .enumerate()
            .map(|(i, (p, m))| p.iter().zip(m).map(|(p, m)| *p - *m * inset(i)).collect())
            .collect()
    };
    // The back lies a little inside the round of a turned edge.
    let back_inset = if strip.is_some() { round * 0.2 - out } else { 0.0 };
    for (mut points, height, normal, zone) in [
        (moved(round - out), thickness_mm, Vec3::Y, TOP),
        (moved(back_inset), back_mm, Vec3::NEG_Y, BOTTOM),
    ] {
        if zone == BOTTOM {
            // The openings stay sharp at the back.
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

/// The normal at the two ends of each side. A small turn is smooth, a corner is sharp.
fn side_normals(out: &[Vec2], miter: &[Vec2], i: usize) -> [Vec2; 2] {
    let n = out.len();
    let normal = |corner: usize, before: usize, after: usize| {
        if out[before].dot(out[after]) > 0.85 { miter[corner] } else { out[i] }
    };
    let j = (i + 1) % n;
    [normal(i, (i + n - 1) % n, i), normal(j, i, j)]
}

/// The side along one closed line, from the first height to the second height.
fn add_side(mesh: &mut Builder, points: &[Vec2], heights: [f32; 2], round: f32) {
    let (out, miter) = miters(points);
    let rows = plain_rows(heights, round, 0.0);
    for i in 0..points.len() {
        add_plain_side(mesh, points, &miter, side_normals(&out, &miter, i), i, &rows);
    }
}

/// From the bottom to the top: inset, height, tilt of the normal.
fn plain_rows([low, high]: [f32; 2], round: f32, out_mm: f32) -> Vec<[f32; 3]> {
    let top = [0.0, FRAC_PI_4, FRAC_PI_4 * 2.0]
        .map(|a: f32| [round * (1.0 - a.cos()) - out_mm, high - round * (1.0 - a.sin()), a]);
    [[-out_mm, low, 0.0]].into_iter().chain(top).collect()
}

fn add_plain_side(
    mesh: &mut Builder,
    points: &[Vec2],
    miter: &[Vec2],
    normals: [Vec2; 2],
    i: usize,
    rows: &[[f32; 3]],
) {
    let ends = [(i, normals[0]), ((i + 1) % points.len(), normals[1])];
    let mut last: Option<[u32; 2]> = None;
    for [inset, height, tilt] in rows {
        let row = ends.map(|(corner, flat)| {
            let p = points[corner] - miter[corner] * *inset;
            let at = to_world(Point { x: p.x, y: p.y }, *height);
            mesh.add(at, tilted(flat, *tilt), p.to_array(), [*height, SIDE])
        });
        if let Some(below) = last {
            mesh.quad(below[0], below[1], row[1], row[0]);
        }
        last = Some(row);
    }
}

fn tilted(flat: Vec2, tilt: f32) -> Vec3 {
    Vec3::new(flat.x * tilt.cos(), tilt.sin(), -flat.y * tilt.cos())
}

/// The part of the leather that lies below the piece, after the edge is turned over.
struct Strip {
    /// `true` for each side that is turned. The other sides are cut edges.
    sides: Vec<bool>,
    /// The direction from each point of the outline to the inner side of the strip.
    inward: Vec<Vec2>,
    /// How far the strip goes into the piece, for each point of the outline.
    wide_mm: Vec<f32>,
    /// The bottom of the strip, for each point of the outline.
    low_mm: Vec<f32>,
    /// The height of the back of the piece.
    back_mm: f32,
    /// The leather goes around the inner strip, so the item is a little larger.
    out_mm: f32,
}

impl Strip {
    fn new(turned: &Turned, loops: &[Vec<Vec2>], shape: &Shape) -> Self {
        /// Two outlines nearer than this are the same: this side is not turned.
        const LEAST_MM: f32 = 1.2;
        /// A round corner has less leather, but its strip has the same width.
        const NEAR_MM: f32 = 12.0;
        let points = &loops[0];
        let n = points.len();
        let point = |p: Vec2| Point { x: p.x, y: p.y };
        let away = |p: Vec2, line: &[Point]| match line {
            [first, .., last] => {
                distance_to_path(point(p), line).min(distance_to_path(point(p), &[*last, *first]))
            }
            _ => 0.0,
        };
        let middle: Vec<Vec2> = (0..n).map(|i| (points[i] + points[(i + 1) % n]) / 2.0).collect();
        let cut_away: Vec<f32> = middle.iter().map(|p| away(*p, &turned.cut)).collect();
        let sides: Vec<bool> = cut_away.iter().map(|mm| *mm > LEAST_MM).collect();
        let (out, miter) = miters(points);
        let inward: Vec<Vec2> = (0..n)
            .map(|i| match (sides[(i + n - 1) % n], sides[i]) {
                // At a cut edge, the end of the strip lies along this edge.
                (true, false) => -out[(i + n - 1) % n],
                (false, true) => -out[i],
                _ => -miter[i],
            })
            .collect();
        let turned_sides: Vec<[Point; 2]> = (0..n)
            .filter(|i| sides[*i])
            .map(|i| [points[i], points[(i + 1) % n]].map(point))
            .collect();
        // The strip has a corner where two sides come together, and it stops before an opening.
        let has_space = |i: usize, mm: f32| {
            let p = points[i] + inward[i] * mm;
            (polygon_contains(shape.outline, point(p)) || away(p, shape.outline) < 0.05)
                && turned_sides
                    .iter()
                    .all(|side| distance_to_path(point(p), side) > mm * 0.93 - 1e-3)
                && shape.openings.iter().all(|o| away(p, o) > 1.0 && !polygon_contains(o, point(p)))
        };
        let wide = |i: usize| {
            let near = |k: &usize| {
                middle[*k].distance(points[i]) < NEAR_MM || *k == i || (*k + 1) % n == i
            };
            let all = (0..n).filter(near).map(|k| cut_away[k]).fold(0.0, f32::max);
            (0..=16).map(|part| all * (1.0 - part as f32 / 16.0)).find(|mm| has_space(i, *mm))
        };
        let wide_mm = (0..n).map(|i| wide(i).unwrap_or(0.0)).collect();
        let thin = 0.3 * shape.thickness_mm.min(1.2);
        let low = |p: &Vec2| match &turned.core {
            None => 0.0,
            Some((line, mm)) if polygon_contains(line, point(*p)) || away(*p, line) < 3.0 => {
                -mm - thin
            }
            Some(_) => -thin,
        };
        Self {
            sides,
            inward,
            wide_mm,
            low_mm: points.iter().map(low).collect(),
            back_mm: if turned.core.is_some() { 0.0 } else { thin },
            out_mm: if turned.core.is_some() { 0.25 } else { 0.0 },
        }
    }
}

/// The round side of a turned edge, and the strip below the piece. All of it is the grain side.
fn add_turned_side(mesh: &mut Builder, points: &[Vec2], high: f32, round: f32, strip: &Strip) {
    let n = points.len();
    let (out, miter) = miters(points);
    let angle = |i: i32| FRAC_PI_4 * i as f32 / 2.0;
    let plain = plain_rows([strip.back_mm, high], round, strip.out_mm);
    for i in 0..n {
        let normals = side_normals(&out, &miter, i);
        if !strip.sides[i] {
            add_plain_side(mesh, points, &miter, normals, i, &plain);
            continue;
        }
        let ends = [(i, normals[0]), ((i + 1) % n, normals[1])];
        let mut last: Option<[u32; 2]> = None;
        // The lower round, and then the upper round.
        for (is_top, a) in
            (-4..=0).map(|k| (false, angle(k))).chain((0..=4).map(|k| (true, angle(k))))
        {
            let row = ends.map(|(corner, flat)| {
                let low = strip.low_mm[corner];
                let inset = round * (1.0 - a.cos()) - strip.out_mm;
                let height = if is_top {
                    high - round * (1.0 - a.sin())
                } else {
                    low + round * (1.0 + a.sin())
                };
                let p = points[corner] - miter[corner] * inset;
                let at = to_world(Point { x: p.x, y: p.y }, height);
                // The grain continues over the edge.
                let straight = if is_top { 0.0 } else { (high - low - 2.0 * round).max(0.0) };
                let along = round * (FRAC_PI_4 * 2.0 - a) + straight - round + strip.out_mm;
                let place = points[corner] + miter[corner] * along;
                mesh.add(at, tilted(flat, a), place.to_array(), [0.0, TOP])
            });
            if let Some(below) = last {
                mesh.quad(below[0], below[1], row[1], row[0]);
            }
            last = Some(row);
        }
        // The strip looks down. Its cut edge is thin.
        let mut add = |inset: fn(f32, f32) -> f32, is_low: bool, normal: Vec3, zone: f32| {
            ends.map(|(corner, _)| {
                let first = round - strip.out_mm;
                let mm = inset(first, strip.wide_mm[corner]);
                let way = if mm > first { strip.inward[corner] } else { -miter[corner] };
                let p = points[corner] + way * mm;
                let height = if is_low { strip.low_mm[corner] } else { strip.back_mm };
                let at = to_world(Point { x: p.x, y: p.y }, height);
                mesh.add(at, normal, p.to_array(), [0.0, zone])
            })
        };
        let inward = -out[i];
        let cut = Vec3::new(inward.x, 0.0, -inward.y);
        let near = add(|first, _| first, true, Vec3::NEG_Y, TOP);
        let far = add(f32::max, true, Vec3::NEG_Y, TOP);
        let edge = add(f32::max, true, cut, SIDE);
        let back = add(f32::max, false, cut, SIDE);
        mesh.quad(far[0], far[1], near[1], near[0]);
        mesh.quad(back[0], back[1], edge[1], edge[0]);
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
    let across = across_rows(&rows);
    let mut faces = triangles(&points, &join(&points, rings), across);
    if !rows.is_empty() {
        turn_across(&points, &mut faces, across);
    }
    // A cut makes no new triangles. If it did, the next row would cut them all again.
    let mut areas: Vec<Vec<usize>> = faces.iter().map(|f| f.to_vec()).collect();
    for rows in parallel(rows) {
        let mut new_points: HashMap<(usize, usize, usize), usize> = HashMap::default();
        let mut divided = Vec::with_capacity(areas.len());
        for mut area in areas {
            let along = |i: &usize| rows[0].normal.dot(points[*i]);
            let low = area.iter().map(along).fold(f32::INFINITY, f32::min);
            let high = area.iter().map(along).fold(f32::NEG_INFINITY, f32::max);
            let first = rows.partition_point(|row| row.at <= low);
            // Each row takes the lower part away.
            for (k, row) in rows.iter().enumerate().skip(first).take_while(|(_, r)| r.at < high) {
                // The round of the edge moves the points a little away from the line.
                let side = |p: Vec2| {
                    let away = row.normal.dot(p) - row.at;
                    if away.abs() < ROUND_MM * 1.5 { 0.0 } else { away.signum() }
                };
                let sides: Vec<f32> = area.iter().map(|i| side(points[*i])).collect();
                if sides.iter().all(|s| *s >= 0.0) || sides.iter().all(|s| *s <= 0.0) {
                    continue;
                }
                let [mut lower, mut upper] = [(); 2].map(|()| Vec::with_capacity(area.len() + 1));
                for i in 0..area.len() {
                    let j = (i + 1) % area.len();
                    if sides[i] <= 0.0 {
                        lower.push(area[i]);
                    }
                    if sides[i] >= 0.0 {
                        upper.push(area[i]);
                    }
                    if sides[i] * sides[j] < 0.0 {
                        let (a, b) = (area[i].min(area[j]), area[i].max(area[j]));
                        // The area on the other side of this line gets the same point.
                        let new = *new_points.entry((k, a, b)).or_insert_with(|| {
                            let away = [a, b].map(|p| row.normal.dot(points[p]) - row.at);
                            let part = away[0] / (away[0] - away[1]);
                            points.push(points[a].lerp(points[b], part));
                            points.len() - 1
                        });
                        lower.push(new);
                        upper.push(new);
                    }
                }
                divided.push(lower);
                area = upper;
            }
            divided.push(area);
        }
        areas = divided;
    }
    let fan = |a: &Vec<usize>| (2..a.len()).map(|k| [a[0], a[k - 1], a[k]]).collect::<Vec<_>>();
    let faces = areas.iter().flat_map(fan).collect();
    (points, faces)
}

/// Groups of rows with the same direction, each from the lowest to the highest.
fn parallel(rows: Vec<Row>) -> Vec<Vec<Row>> {
    let mut groups: Vec<Vec<Row>> = Vec::new();
    for row in rows {
        match groups.iter_mut().find(|g| g[0].normal.abs_diff_eq(row.normal, 1e-5)) {
            Some(group) => group.push(row),
            None => groups.push(vec![row]),
        }
    }
    groups.iter_mut().for_each(|g| g.sort_by(|a, b| a.at.total_cmp(&b.at)));
    groups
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
        // The test for a free cut needs time, so the nearest corner comes first.
        let mut to: Vec<usize> = (0..outer.len()).collect();
        to.sort_by(|a, b| near(a).total_cmp(&near(b)));
        let to = to.iter().copied().find(|k| is_free(*k)).or(to.first().copied());
        let Some(to) = to else { continue };
        let around = (0..=ring.len()).map(|i| ring[(start + i) % ring.len()]);
        let insert: Vec<usize> = around.chain([outer[to]]).collect();
        outer.splice(to + 1..to + 1, insert);
    }
    outer
}

/// Divides a counter-clockwise line into triangles by cutting off its ears. The ear with the
/// shortest new side comes first, so few triangles cross many rows. `across` measures this side.
fn triangles(points: &[Vec2], line: &[usize], across: DMat2) -> Vec<[usize; 3]> {
    /// A corner of the line that is left.
    #[derive(Clone, Copy)]
    struct Corner {
        point: usize,
        /// The length of the new side. Infinite: this corner is not an ear now.
        score: f64,
        /// This point is inside the triangle of the corner.
        inside: Option<usize>,
    }
    let turn = |a: Vec2, b: Vec2, c: Vec2| (b - a).perp_dot(c - b);
    let ear = |left: &[Corner], i: usize| {
        let n = left.len();
        [left[(i + n - 1) % n].point, left[i].point, left[(i + 1) % n].point]
    };
    let score = |left: &mut [Corner], i: usize, least: f32| {
        let [a, b, c] = ear(left, i).map(|k| points[k]);
        let new_side = (across * (c - a).as_dvec2()).length_squared();
        let score = if turn(a, b, c) > least { new_side } else { f64::INFINITY };
        left[i] = Corner { score, inside: None, ..left[i] };
    };
    let inside = |left: &[Corner], i: usize| {
        let [a, b, c] = ear(left, i).map(|k| points[k]);
        left.iter().map(|corner| corner.point).find(|k| {
            let p = points[*k];
            // A cut to an opening uses its points two times.
            ![a, b, c].contains(&p)
                && turn(a, b, p) >= 0.0
                && turn(b, c, p) >= 0.0
                && turn(c, a, p) >= 0.0
        })
    };
    let new = |point: &usize| Corner { point: *point, score: f64::INFINITY, inside: None };
    let mut left: Vec<Corner> = line.iter().map(new).collect();
    let mut result = Vec::with_capacity(left.len());
    (0..left.len()).for_each(|i| score(&mut left, i, LEAST_AREA));
    let mut with_no_area = false;
    while left.len() > 3 {
        let best =
            (0..left.len()).min_by(|a, b| left[*a].score.total_cmp(&left[*b].score)).unwrap_or(0);
        if left[best].score.is_finite() {
            left[best].inside = inside(&left, best);
            if left[best].inside.is_some() {
                left[best].score = f64::INFINITY;
                continue;
            }
        } else if !with_no_area {
            // An ear with no area comes last. It would stop `turn_across`.
            with_no_area = true;
            for i in (0..left.len()).filter(|i| left[*i].inside.is_none()).collect::<Vec<_>>() {
                score(&mut left, i, 0.0);
            }
            continue;
        }
        // A bad polygon has no ear. Then any corner is better than an endless loop.
        result.push(ear(&left, best));
        let gone = left.remove(best).point;
        let n = left.len();
        score(&mut left, (best + n - 1) % n, LEAST_AREA);
        score(&mut left, best % n, LEAST_AREA);
        if left.iter().all(|corner| corner.point != gone) {
            for i in 0..n {
                if left[i].inside == Some(gone) {
                    score(&mut left, i, LEAST_AREA);
                }
            }
        }
        with_no_area = false;
    }
    if let [a, b, c] = left[..] {
        result.push([a, b, c].map(|corner| corner.point));
    }
    result
}

/// Makes a line long when it crosses many rows. All other lengths become small.
fn across_rows(rows: &[Row]) -> DMat2 {
    const ALONG: f64 = 0.02;
    let mut sum = DMat2::ZERO;
    for row in rows {
        let n = row.normal.as_dvec2();
        sum += DMat2::from_cols(n * n.x, n * n.y);
    }
    sum * (1.0 / rows.len().max(1) as f64) + DMat2::IDENTITY * ALONG
}

/// Changes the triangles so that each one crosses few rows. A long triangle along a rolled strap
/// crosses hundreds of rows, and each row divides it. The points and the outer sides stay.
///
/// This is the method of Lawson: two triangles with a common side can use the other diagonal of their
/// four corners. `across` comes from `across_rows`.
fn turn_across(points: &[Vec2], faces: &mut [[usize; 3]], across: DMat2) {
    let points: Vec<DVec2> = points.iter().map(|p| p.as_dvec2()).collect();
    let area = |[a, b, c]: [usize; 3]| (points[b] - points[a]).perp_dot(points[c] - points[a]);
    // The sine and the cosine of the angle at `c`.
    let angle = |a: usize, b: usize, c: usize| {
        let (a, b) = (across * (points[a] - points[c]), across * (points[b] - points[c]));
        let size = (a.length() * b.length()).max(1e-12);
        (a.perp_dot(b) / size, a.dot(b) / size)
    };
    // The triangle on the left of each side.
    let mut left: HashMap<(usize, usize), usize> = HashMap::default();
    let sides = |[a, b, c]: [usize; 3]| [(a, b), (b, c), (c, a)];
    for (face, corners) in faces.iter().enumerate() {
        left.extend(sides(*corners).map(|side| (side, face)));
    }
    let mut open: Vec<(usize, usize)> =
        faces.iter().flat_map(|f| sides(*f)).filter(|(a, b)| a < b).collect();
    // The method ends by itself. The limit is for a bad polygon.
    for _ in 0..200 * faces.len() {
        let Some((a, b)) = open.pop() else { break };
        let (Some(&one), Some(&two)) = (left.get(&(a, b)), left.get(&(b, a))) else { continue };
        let apex = |face: [usize; 3]| face.into_iter().find(|p| *p != a && *p != b);
        let (Some(c), Some(d)) = (apex(faces[one]), apex(faces[two])) else { continue };
        let (new_one, new_two) = ([a, d, c], [d, b, c]);
        if c == d || area(new_one).min(area(new_two)) < f64::from(LEAST_AREA) {
            continue;
        }
        let ((sin_c, cos_c), (sin_d, cos_d)) = (angle(a, b, c), angle(b, a, d));
        if sin_c * cos_d + cos_c * sin_d > -1e-9 {
            continue;
        }
        left.remove(&(a, b));
        left.remove(&(b, a));
        for (face, corners) in [(one, new_one), (two, new_two)] {
            faces[face] = corners;
            left.extend(sides(corners).map(|side| (side, face)));
        }
        open.extend([(a, d), (d, b), (b, c), (c, a)]);
    }
}

/// A thin band along each cut. The leather shader draws the dark gap in it.
pub fn cut_band_mesh(cuts: &[Vec<Point>], top_mm: f32) -> Mesh {
    let mut mesh = Builder::default();
    for cut in cuts {
        add_band(&mut mesh, cut, BAND_MM, top_mm + BAND_LIFT_MM);
    }
    mesh.build()
}

/// Adds a flat area inside a closed line, for example a pattern on the leather.
pub(crate) fn add_area(mesh: &mut Builder, line: &[Point], height_mm: f32) {
    let mut points: Vec<Vec2> = line.iter().map(|p| Vec2::new(p.x, p.y)).collect();
    if points.len() > 1 && points.first() == points.last() {
        points.pop();
    }
    if points.len() < 3 {
        return;
    }
    let (points, faces) = fill(&[points], None);
    let first = mesh.len();
    for p in &points {
        let at = to_world(Point { x: p.x, y: p.y }, height_mm);
        mesh.add(at, Vec3::Y, p.to_array(), [0.0, 0.0]);
    }
    for [a, b, c] in faces {
        mesh.triangle(first + a as u32, first + b as u32, first + c as u32);
    }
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
    use crate::form::{Stand, Wrap};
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
            form.bend(Bend::new(to_fold, 3.0, 3.0, 1.5, -1.0, None));
        }
        let shape = Shape { outline: &outline, thickness_mm: 1.5, form: Some(&form), ..default() };
        let mesh = piece_mesh(&shape);
        assert_closed(&mesh);
        let count = mesh.count_vertices();
        assert!(form.rows().len() > 70, "{}", form.rows().len());
        assert!(count < 60_000, "{count} points");
    }

    #[test]
    fn a_rolled_strap_has_few_points() {
        // A strap with a hole at each end, as a belt. Its x follows a circle with many places.
        let outline = [(-300.0, -12.0), (300.0, -12.0), (300.0, 12.0), (-300.0, 12.0)]
            .map(|(x, y)| Point { x, y });
        let hole = |x: f32| -> Vec<Point> {
            (0..12)
                .map(|i| Vec2::from_angle(i as f32 * FRAC_PI_4 * 2.0 / 3.0) * 3.0)
                .map(|p| Point { x: x + p.x, y: p.y })
                .collect()
        };
        let openings = [hole(-280.0), hole(280.0)];
        let stand = |i: i32| {
            let x = -300.0 + 1.5 * i as f32;
            let turn = Quat::from_rotation_z(x / 100.0);
            Stand { x, at: turn * Vec3::NEG_Y * 100.0, turn }
        };
        let mut form = Form::default();
        form.wrap(Isometry3d::IDENTITY, Wrap((0..=400).map(stand).collect()));
        let shape = Shape {
            outline: &outline,
            openings: &openings,
            thickness_mm: 3.0,
            form: Some(&form),
            ..default()
        };
        let mesh = piece_mesh(&shape);
        assert_closed(&mesh);
        // The sides need 8 points for each part of the outline. The top and the back need about 2.
        let count = mesh.count_vertices();
        assert!(count < 12_000, "{count} points");
    }

    fn wider(outline: &[Point], mm: f32) -> Vec<Point> {
        let sign = |v: f32| if v < 0.0 { v - mm } else { v + mm };
        outline.iter().map(|p| Point { x: sign(p.x), y: sign(p.y) }).collect()
    }

    #[test]
    fn a_turned_edge_has_a_strip_below_the_piece() {
        let outline = [(-50.0, -20.0), (50.0, -20.0), (50.0, 20.0), (-50.0, 20.0)]
            .map(|(x, y)| Point { x, y });
        // The left side is a cut edge.
        let mut cut = wider(&outline, 8.0);
        cut.iter_mut().for_each(|p| p.x = p.x.max(-50.0));
        for (core, low) in [(None, 0.0), (Some((outline.to_vec(), 1.5)), -1.8)] {
            let turned = Turned { cut: cut.clone(), core };
            let mesh = piece_mesh(&Shape {
                outline: &outline,
                thickness_mm: 1.0,
                turned: Some(&turned),
                ..default()
            });
            let bottom = |t: &&[Vec3; 3]| t.iter().all(|p| (p.y * 10.0 - low).abs() < 1e-3);
            let faces = corners(&mesh);
            let mut sum = 0.0;
            for face in faces.iter().filter(bottom) {
                let area = (face[1] - face[0]).cross(face[2] - face[0]).y / 2.0 * 100.0;
                assert!(area < 0.0, "{area}: the strip looks up {face:?}");
                sum -= area;
            }
            // The round of the edge is not flat.
            let round = if turned.core.is_some() { 0.25 } else { 0.5 };
            let expected = (100.0 - round) * (40.0 - 2.0 * round) - 92.0 * 24.0;
            assert!((sum - expected).abs() < expected * 0.01, "{sum} is not {expected}");
        }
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
        let edge = Turned { cut: wider(&outline, 8.0), core: None };
        for form in [None, Some(&form)] {
            for turned in [false, true] {
                let shape = Shape {
                    outline: &outline,
                    openings: &openings,
                    thickness_mm: 2.0,
                    turned: turned.then_some(&edge),
                    form,
                };
                let mesh = piece_mesh(&shape);
                // The strip of a turned edge hides the edge of the back.
                if !turned {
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
