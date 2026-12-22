//! Meshes of the leather, in world units.
//! `UV_0` is the place on the piece in mm. `UV_1` is the height in mm and the zone.

use std::f32::consts::FRAC_PI_4;

use bevy::asset::RenderAssetUsages;
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use leather_core::Point;
use leather_core::ecs::to_world;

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

    pub(crate) fn build(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.places)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, self.extra)
            .with_inserted_indices(Indices::U32(self.indices))
    }
}

/// The piece with top, side and bottom. The outline is counter-clockwise.
pub fn piece_mesh(outline: &[Point], thickness_mm: f32) -> Mesh {
    let mut mesh = Builder::default();
    let n = outline.len();
    if n < 3 {
        return mesh.build();
    }
    let v = |p: Point| Vec2::new(p.x, p.y);
    let out: Vec<Vec2> = (0..n)
        .map(|i| (v(outline[(i + 1) % n]) - v(outline[i])).normalize_or(Vec2::X))
        .map(|d| Vec2::new(d.y, -d.x))
        .collect();
    // The direction from the outline to the inside, longer at a corner.
    let miter: Vec<Vec2> = (0..n)
        .map(|i| {
            let (a, b) = (out[(i + n - 1) % n], out[i]);
            (a + b) / (1.0 + a.dot(b)).max(0.4)
        })
        .collect();
    // From the bottom to the top: inset, height, tilt of the normal.
    let round = ROUND_MM.min(thickness_mm / 2.0);
    let rows = [0.0, FRAC_PI_4, FRAC_PI_4 * 2.0]
        .map(|a: f32| (round * (1.0 - a.cos()), thickness_mm - round * (1.0 - a.sin()), a));
    let ring = |i: usize, inset: f32| v(outline[i]) - miter[i] * inset;

    for i in 0..n {
        let j = (i + 1) % n;
        // A small turn is smooth, a corner is sharp.
        let normal = |corner: usize, before: usize, after: usize| {
            if out[before].dot(out[after]) > 0.85 { miter[corner] } else { out[i] }
        };
        let ends = [(i, normal(i, (i + n - 1) % n, i)), (j, normal(j, i, j))];
        let mut last: Option<[u32; 2]> = None;
        for (inset, height, tilt) in std::iter::once((0.0, 0.0, 0.0)).chain(rows) {
            let row = ends.map(|(corner, flat)| {
                let p = ring(corner, inset);
                let world = Vec3::new(flat.x * tilt.cos(), tilt.sin(), -flat.y * tilt.cos());
                let at = to_world(Point { x: p.x, y: p.y }, height);
                mesh.add(at, world, p.to_array(), [height, SIDE])
            });
            if let Some(below) = last {
                mesh.quad(below[0], below[1], row[1], row[0]);
            }
            last = Some(row);
        }
    }

    let top: Vec<Vec2> = (0..n).map(|i| ring(i, round)).collect();
    let bottom: Vec<Vec2> = outline.iter().map(|p| v(*p)).collect();
    for (points, height, normal, zone) in
        [(top, thickness_mm, Vec3::Y, TOP), (bottom, 0.0, Vec3::NEG_Y, BOTTOM)]
    {
        let first = mesh.positions.len() as u32;
        for p in &points {
            let at = to_world(Point { x: p.x, y: p.y }, height);
            mesh.add(at, normal, p.to_array(), [height, zone]);
        }
        for [a, b, c] in triangles(&points) {
            let [a, b, c] = [a, b, c].map(|i| first + i as u32);
            if zone == TOP { mesh.triangle(a, b, c) } else { mesh.triangle(a, c, b) }
        }
    }
    mesh.build()
}

/// Divides a counter-clockwise polygon into triangles by cutting off its ears.
fn triangles(points: &[Vec2]) -> Vec<[usize; 3]> {
    let turn = |a: Vec2, b: Vec2, c: Vec2| (b - a).perp_dot(c - b);
    let mut left: Vec<usize> = (0..points.len()).collect();
    let mut result = Vec::with_capacity(points.len());
    while left.len() > 3 {
        let n = left.len();
        let corner = |i: usize| [left[(i + n - 1) % n], left[i], left[(i + 1) % n]];
        let is_ear = |i: &usize| {
            let [a, b, c] = corner(*i).map(|k| points[k]);
            turn(a, b, c) > 0.0
                && left.iter().filter(|k| !corner(*i).contains(k)).all(|k| {
                    let p = points[*k];
                    turn(a, b, p) < 0.0 || turn(b, c, p) < 0.0 || turn(c, a, p) < 0.0
                })
        };
        // A bad polygon has no ear. Then any corner is better than an endless loop.
        let i = (0..n).find(is_ear).unwrap_or(0);
        result.push(corner(i));
        left.remove(i);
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
    use bevy::platform::collections::HashMap;
    use leather_core::{BenchEvent, PieceRecord, PieceSpec, signed_area};

    fn positions(mesh: &Mesh) -> Vec<Vec3> {
        let values = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
        values.iter().map(|p| Vec3::from_array(*p)).collect()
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
            for k in 0..3 {
                *edges.entry((key(t[k]), key(t[(k + 1) % 3]))).or_default() += 1;
            }
        }
        for ((a, b), count) in &edges {
            assert_eq!(*count, 1, "edge {a} {b}");
            assert_eq!(edges.get(&(*b, *a)), Some(&1), "edge {a} {b} is open");
        }
    }

    #[test]
    fn the_mesh_is_closed_and_finite() {
        let r = cut_sample();
        for outline in [r.spec.outline.clone(), r.outline_after_cut(), r.waste_after_cut()] {
            let mesh = piece_mesh(&outline, 2.0);
            assert!(positions(&mesh).iter().all(|p| p.is_finite()));
            assert_closed(&mesh);
        }
    }

    #[test]
    fn the_top_area_is_the_outline_area() {
        for outline in [PieceSpec::sample().outline, cut_sample().outline_after_cut()] {
            let top: f32 = corners(&piece_mesh(&outline, 2.0))
                .iter()
                .filter(|t| t.iter().all(|p| p.y > 0.1999))
                .map(|t| (t[1] - t[0]).cross(t[2] - t[0]).y / 2.0 * 100.0)
                .sum();
            let expected = signed_area(&outline);
            assert!((top - expected).abs() < expected * 0.01, "{top} is not {expected}");
        }
    }

    #[test]
    fn the_cut_band_looks_up() {
        assert_eq!(cut_band_mesh(&[vec![]], 2.0).count_vertices(), 0);
        let mesh = cut_band_mesh(&[PieceSpec::sample().cut_line], 2.0);
        assert!(corners(&mesh).iter().all(|t| (t[1] - t[0]).cross(t[2] - t[0]).y > 0.0));
    }
}
