//! A part of a smooth surface with new edges, for clothes of leather. The cuts and the lines are
//! made one time in the start shape. After that, they follow each body.

use std::collections::HashMap;

use bevy::prelude::*;

use super::shell::{Joints, Shell};
use crate::surface::Surface;

/// A number for each place in the start shape. A cut keeps the places with 0 or more.
pub type Field<'a> = &'a dyn Fn(Vec3) -> f32;

#[derive(Clone)]
pub struct Sheet {
    /// How many points come from the surface. Each point after them is between two earlier points.
    first: usize,
    between: Vec<(u32, u32, f32)>,
    pub start: Vec<Vec3>,
    joints: Vec<Joints>,
    /// The points, and their places in the picture in mm.
    triangles: Vec<[(u32, Vec2); 3]>,
    /// The height above the surface in cm, for each point.
    raise: Vec<f32>,
}

/// A line on a sheet. A closed line does not have its first point two times.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub points: Vec<u32>,
    pub closed: bool,
}

/// The points of a sheet on one body.
pub struct Placed {
    pub at: Vec<Vec3>,
    pub out: Vec<Vec3>,
}

impl Sheet {
    /// `start` has the points of the surface in the start shape. The values of `uvs` are in cm.
    pub fn new(surface: &Surface, start: Vec<Vec3>, uvs: &[[Vec2; 4]]) -> Self {
        let quads = surface.quads.iter().zip(uvs);
        let triangles = quads
            .flat_map(|(q, uv)| {
                let c = [0, 1, 2, 3].map(|k| (q[k], uv[k] * 10.0));
                [[c[0], c[1], c[2]], [c[0], c[2], c[3]]]
            })
            .collect();
        Self {
            first: start.len(),
            between: vec![],
            raise: vec![0.0; start.len()],
            joints: surface.joints.clone(),
            start,
            triangles,
        }
    }

    fn add(&mut self, a: u32, b: u32, t: f32) -> u32 {
        let (i, j) = (a as usize, b as usize);
        self.between.push((a, b, t));
        self.start.push(self.start[i].lerp(self.start[j], t));
        self.joints.push(self.joints[if t < 0.5 { i } else { j }]);
        self.raise.push(self.raise[i] + (self.raise[j] - self.raise[i]) * t);
        self.start.len() as u32 - 1
    }

    /// Cuts the sheet along the line where the field is 0.
    pub fn keep(&mut self, field: Field) {
        let value: Vec<f32> = self.start.iter().map(|p| field(*p)).collect();
        let mut made: HashMap<[u32; 2], (u32, f32)> = HashMap::new();
        let old = std::mem::take(&mut self.triangles);
        let mut kept = Vec::with_capacity(old.len());
        for t in old {
            let inside = t.map(|(i, _)| value[i as usize] >= 0.0);
            if inside == [true; 3] {
                kept.push(t);
                continue;
            }
            let mut shape: Vec<(u32, Vec2)> = Vec::with_capacity(4);
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                if inside[k] {
                    shape.push(a);
                }
                if inside[k] == inside[(k + 1) % 3] {
                    continue;
                }
                let (low, high) = if a.0 < b.0 { (a, b) } else { (b, a) };
                let (x, y) = (value[low.0 as usize], value[high.0 as usize]);
                let (id, part) = *made.entry([low.0, high.0]).or_insert_with(|| {
                    let part = x / (x - y);
                    (self.add(low.0, high.0, part), part)
                });
                shape.push((id, low.1.lerp(high.1, part)));
            }
            for k in 2..shape.len() {
                kept.push([shape[0], shape[k - 1], shape[k]]);
            }
        }
        self.triangles = kept;
    }

    /// Sets the height above the surface.
    pub fn raise(mut self, height: Field) -> Self {
        self.raise = self.start.iter().map(|p| height(*p)).collect();
        self
    }

    /// The open sides, in the direction of their triangles.
    fn open_sides(&self) -> Vec<[(u32, Vec2); 2]> {
        let sides = || {
            let each = self.triangles.iter();
            each.flat_map(|t| [[t[0], t[1]], [t[1], t[2]], [t[2], t[0]]])
        };
        let mut count: HashMap<[u32; 2], u32> = HashMap::new();
        let key = |s: &[(u32, Vec2); 2]| [s[0].0.min(s[1].0), s[0].0.max(s[1].0)];
        for side in sides() {
            *count.entry(key(&side)).or_default() += 1;
        }
        sides().filter(|s| count[&key(s)] == 1 && s[0].0 != s[1].0).collect()
    }

    pub fn borders(&self) -> Vec<Line> {
        chain(self.open_sides().iter().map(|s| [s[0].0, s[1].0]).collect())
    }

    /// The lines at a distance from the edges, where `region` is 0 or more. In cm.
    pub fn beside_edges(&mut self, away: f32, region: Field) -> Vec<Line> {
        let edges: Vec<[Vec3; 2]> = self
            .open_sides()
            .iter()
            .map(|s| [self.start[s[0].0 as usize], self.start[s[1].0 as usize]])
            .collect();
        let mut far = vec![f32::MAX; self.start.len()];
        for (i, _) in self.triangles.iter().flatten() {
            let far = &mut far[*i as usize];
            if *far < f32::MAX {
                continue;
            }
            let p = self.start[*i as usize];
            for [a, b] in &edges {
                let along = *b - *a;
                let t = ((p - *a).dot(along) / along.length_squared().max(1e-9)).clamp(0.0, 1.0);
                *far = far.min((*a + along * t).distance_squared(p));
            }
            *far = far.sqrt();
        }
        self.lines(&far, away, region)
    }

    /// The lines where the field is 0, and `region` is 0 or more.
    pub fn contour(&mut self, field: Field, region: Field) -> Vec<Line> {
        let value: Vec<f32> = self.start.iter().map(|p| field(*p)).collect();
        self.lines(&value, 0.0, region)
    }

    fn lines(&mut self, value: &[f32], level: f32, region: Field) -> Vec<Line> {
        let mut made: HashMap<[u32; 2], u32> = HashMap::new();
        let mut sides = Vec::new();
        for t in self.triangles.clone() {
            let t = t.map(|c| c.0);
            let above = t.map(|i| value[i as usize] >= level);
            let mut ends = Vec::with_capacity(2);
            for k in 0..3 {
                let n = (k + 1) % 3;
                if above[k] == above[n] {
                    continue;
                }
                let (a, b) = (t[k].min(t[n]), t[k].max(t[n]));
                let (x, y) = (value[a as usize], value[b as usize]);
                ends.push(
                    *made.entry([a, b]).or_insert_with(|| self.add(a, b, (level - x) / (y - x))),
                );
            }
            if let [a, b] = ends[..]
                && region((self.start[a as usize] + self.start[b as usize]) / 2.0) >= 0.0
            {
                sides.push([a, b]);
            }
        }
        chain(sides)
    }

    /// The nearest point of the sheet to a place in the start shape.
    pub fn nearest(&self, to: Vec3) -> usize {
        let all = self.triangles.iter().flatten().map(|c| c.0 as usize);
        all.min_by(|&a, &b| {
            self.start[a].distance_squared(to).total_cmp(&self.start[b].distance_squared(to))
        })
        .unwrap_or(0)
    }

    /// Follows the body. `points` and `normals` are of the surface.
    pub fn place(&self, points: &[Vec3], normals: &[Vec3]) -> Placed {
        let (mut at, mut out) = (points[..self.first].to_vec(), normals[..self.first].to_vec());
        for &(a, b, t) in &self.between {
            let (a, b) = (a as usize, b as usize);
            at.push(at[a].lerp(at[b], t));
            out.push(out[a].lerp(out[b], t).normalize_or(out[a]));
        }
        for ((at, out), raise) in at.iter_mut().zip(&out).zip(&self.raise) {
            *at += out * raise;
        }
        Placed { at, out }
    }

    /// The outside with its edges, and the inside. `thick` is in cm.
    pub fn shells(&self, placed: &Placed, thick: f32) -> [Shell; 2] {
        let mut outside = Shell::default();
        let mut made: HashMap<(u32, [u32; 2]), u32> = HashMap::new();
        let mut from = Vec::new();
        for t in &self.triangles {
            let t = t.map(|(i, uv)| {
                *made.entry((i, uv.to_array().map(f32::to_bits))).or_insert_with(|| {
                    outside.positions.push(placed.at[i as usize]);
                    outside.normals.push(placed.out[i as usize]);
                    outside.places.push(uv.to_array());
                    outside.joints.push(self.joints[i as usize]);
                    from.push(i as usize);
                    outside.positions.len() as u32 - 1
                })
            });
            if t[0] != t[1] && t[1] != t[2] && t[2] != t[0] {
                outside.triangles.extend(t);
            }
        }
        let mut inside = outside.clone();
        for (p, normal) in inside.positions.iter_mut().zip(&mut inside.normals) {
            *p -= *normal * thick;
            *normal = -*normal;
        }
        inside.triangles.as_chunks_mut::<3>().0.iter_mut().for_each(|t| t.swap(1, 2));
        inside.extra = vec![[0.0; 2]; inside.positions.len()];

        // Each open side gets a round edge.
        let mut away: HashMap<u32, Vec3> = HashMap::new();
        let sides = self.open_sides();
        for [a, b] in sides.iter().map(|s| s.map(|c| c.0)) {
            let along = placed.at[b as usize] - placed.at[a as usize];
            for i in [a, b] {
                *away.entry(i).or_default() += along.cross(placed.out[i as usize]);
            }
        }
        let mut edge: HashMap<(u32, [u32; 2]), u32> = HashMap::new();
        for side in &sides {
            let [a, b] = side.map(|(i, uv)| {
                *edge.entry((i, uv.to_array().map(f32::to_bits))).or_insert_with(|| {
                    let (p, out) = (placed.at[i as usize], placed.out[i as usize]);
                    let away = away[&i].normalize_or(out);
                    for (down, normal) in [(0.0, out), (0.0, out + away), (1.0, away - out)] {
                        outside.positions.push(p - out * thick * down);
                        outside.normals.push(normal.normalize_or(away));
                        outside.places.push([uv.x, uv.y]);
                        outside.joints.push(self.joints[i as usize]);
                    }
                    outside.positions.len() as u32 - 3
                })
            });
            for k in [1, 0] {
                let (a, b) = (a + k, b + k);
                outside.triangles.extend([b, a, a + 1, b, a + 1, b + 1]);
            }
        }
        outside.extra = vec![[0.0; 2]; outside.positions.len()];
        outside.find_turns();
        [outside, inside]
    }

    pub fn joints(&self, point: usize) -> Joints {
        self.joints[point]
    }

    /// The points of a line on the body, with the directions out of the leather and the bones.
    pub fn follow(&self, placed: &Placed, line: &Line) -> Vec<(Vec3, Vec3, Joints)> {
        let ends = line.points.iter().chain(line.closed.then(|| &line.points[0]));
        ends.map(|&i| i as usize).map(|i| (placed.at[i], placed.out[i], self.joints[i])).collect()
    }
}

/// Joins short lines to long lines.
fn chain(sides: Vec<[u32; 2]>) -> Vec<Line> {
    let mut near: HashMap<u32, Vec<usize>> = HashMap::new();
    for (k, side) in sides.iter().enumerate() {
        side.iter().for_each(|p| near.entry(*p).or_default().push(k));
    }
    let mut used = vec![false; sides.len()];
    let mut lines = Vec::new();
    // First the lines with ends, then the loops.
    let ends = (0..sides.len()).filter(|&k| sides[k].iter().any(|p| near[p].len() != 2));
    for k in ends.chain(0..sides.len()).collect::<Vec<_>>() {
        if used[k] {
            continue;
        }
        used[k] = true;
        let [a, b] = sides[k];
        let mut points = if near[&b].len() == 2 { vec![a, b] } else { vec![b, a] };
        let mut closed = false;
        while let Some(&next) = near[&points[points.len() - 1]].iter().find(|&&n| !used[n]) {
            used[next] = true;
            let last = points[points.len() - 1];
            let to = if sides[next][0] == last { sides[next][1] } else { sides[next][0] };
            if to == points[0] {
                closed = true;
                break;
            }
            points.push(to);
        }
        lines.push(Line { points, closed });
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A flat square of 10 cm, with 20 x 20 faces.
    fn square() -> Sheet {
        const N: u32 = 20;
        let at = |x: u32, z: u32| Vec3::new(x as f32 * 0.5, 0.0, z as f32 * 0.5);
        let start: Vec<Vec3> = (0..=N).flat_map(|z| (0..=N).map(move |x| at(x, z))).collect();
        let corner = |x: u32, z: u32| (z * (N + 1) + x, Vec2::new(x as f32 * 5.0, z as f32 * -5.0));
        let triangles = (0..N * N).flat_map(|i| {
            let (x, z) = (i % N, i / N);
            let c = [corner(x, z), corner(x, z + 1), corner(x + 1, z + 1), corner(x + 1, z)];
            [[c[0], c[1], c[2]], [c[0], c[2], c[3]]]
        });
        Sheet {
            first: start.len(),
            between: vec![],
            joints: vec![([0; 4], [1.0, 0.0, 0.0, 0.0]); start.len()],
            raise: vec![0.0; start.len()],
            triangles: triangles.collect(),
            start,
        }
    }

    fn placed(sheet: &Sheet) -> Placed {
        let up = vec![Vec3::Y; sheet.start.len()];
        sheet.place(&sheet.start.clone(), &up)
    }

    #[test]
    fn a_cut_has_the_correct_area_and_one_edge() {
        let mut sheet = square();
        sheet.keep(&|p| p.x + p.z - 5.0);
        let [outside, _] = sheet.shells(&placed(&sheet), 0.2);
        let mut area = 0.0;
        for t in outside.triangles.as_chunks::<3>().0 {
            let [a, b, c] = t.map(|i| outside.positions[i as usize]);
            let normal: Vec3 = t.iter().map(|&i| outside.normals[i as usize]).sum();
            let two = (b - a).cross(c - a);
            assert!(two.dot(normal) >= -1e-5, "{a} {b} {c}");
            area += two.y / 2.0;
        }
        assert!((area - 87.5).abs() < 0.01, "{area}");
        let borders = sheet.borders();
        assert!(borders.len() == 1 && borders[0].closed);
    }

    #[test]
    fn lines_are_complete() {
        let mut sheet = square();
        let lines = sheet.contour(&|p| p.x - 3.3, &|_| 1.0);
        assert_eq!(lines.len(), 1);
        assert!(!lines[0].closed);
        assert!(lines[0].points.iter().all(|&i| (sheet.start[i as usize].x - 3.3).abs() < 1e-3));
        let beside = sheet.beside_edges(0.8, &|_| 1.0);
        assert!(beside.len() == 1 && beside[0].closed);
    }
}
