//! Makes a smooth surface from a coarse one, with the method of Catmull and Clark.
//! The result keeps, for each new point, its mix of old points. Thus a slider needs only one fast sum.

use std::collections::HashMap;

use bevy::math::{Vec2, Vec3};

use crate::data::{BodyData, Polygons};

/// For each new point: some old points and their shares.
#[derive(Clone, Default)]
pub struct Mix {
    /// Where each new point starts in `parts`, and then the end of the last one.
    start: Vec<u32>,
    parts: Vec<(u32, f32)>,
}

impl Mix {
    fn from_rows(rows: Vec<Vec<(u32, f32)>>) -> Self {
        let mut mix = Self { start: vec![0], parts: Vec::new() };
        for row in rows {
            mix.parts.extend(row);
            mix.start.push(mix.parts.len() as u32);
        }
        mix
    }

    pub fn len(&self) -> usize {
        self.start.len() - 1
    }

    fn row(&self, i: usize) -> &[(u32, f32)] {
        &self.parts[self.start[i] as usize..self.start[i + 1] as usize]
    }

    pub fn apply(&self, old: &[Vec3]) -> Vec<Vec3> {
        (0..self.len())
            .map(|i| self.row(i).iter().map(|&(j, w)| old[j as usize] * w).sum())
            .collect()
    }
}

/// A smooth surface over a list of points.
pub struct Surface {
    /// The points of `BodyData` that this surface uses.
    pub points: Vec<u16>,
    /// The coarse faces, as places in `points`.
    pub cage: Vec<Vec<u32>>,
    pub mix: Mix,
    /// Smooth faces, as places in the result of `mix`.
    pub quads: Vec<[u32; 4]>,
    pub quad_uvs: Vec<[Vec2; 4]>,
    /// The coarse face that each smooth face comes from.
    pub origin: Vec<u32>,
    pub joints: Vec<([u16; 4], [f32; 4])>,
}

struct Level {
    faces: Vec<Vec<u32>>,
    uvs: Vec<Vec<Vec2>>,
    origin: Vec<u32>,
    rows: Vec<Vec<(u32, f32)>>,
}

impl Surface {
    pub fn new(data: &BodyData, polygons: &Polygons, levels: usize) -> Self {
        let mut points = Vec::new();
        let mut place = HashMap::new();
        let mut cage = Vec::with_capacity(polygons.sides.len());
        let mut uvs = Vec::with_capacity(polygons.sides.len());
        let mut at = 0;
        for &sides in &polygons.sides {
            let corners = at..at + sides as usize;
            at = corners.end;
            let face = polygons.corner[corners.clone()].iter().map(|&p| {
                *place.entry(p).or_insert_with(|| {
                    points.push(p);
                    points.len() as u32 - 1
                })
            });
            cage.push(face.collect::<Vec<_>>());
            uvs.push(polygons.corner_uv[corners].iter().map(|&i| data.uvs[i as usize]).collect());
        }
        let mut level = Level {
            faces: cage.clone(),
            uvs,
            origin: (0..cage.len() as u32).collect(),
            rows: (0..points.len() as u32).map(|i| vec![(i, 1.0)]).collect(),
        };
        for _ in 0..levels {
            level = level.divide();
        }
        let joints = level.rows.iter().map(|row| mix_joints(data, &points, row)).collect();
        let four = "each face has four corners after one step";
        Self {
            quads: level.faces.iter().map(|f| f[..].try_into().expect(four)).collect(),
            quad_uvs: level.uvs.iter().map(|f| f[..].try_into().expect(four)).collect(),
            points,
            cage,
            mix: Mix::from_rows(level.rows),
            origin: level.origin,
            joints,
        }
    }

    /// The coarse points of this surface, from the points of the full body.
    pub fn gather(&self, all: &[Vec3]) -> Vec<Vec3> {
        self.points.iter().map(|&i| all[i as usize]).collect()
    }
}

impl Level {
    fn divide(&self) -> Level {
        let old = self.rows.len();
        // An edge: its number, its ends and its faces.
        let mut edge_of = HashMap::new();
        let mut edges: Vec<([u32; 2], Vec<u32>)> = Vec::new();
        for (f, face) in self.faces.iter().enumerate() {
            for (k, &a) in face.iter().enumerate() {
                let b = face[(k + 1) % face.len()];
                let number = *edge_of.entry([a.min(b), a.max(b)]).or_insert_with(|| {
                    edges.push(([a, b], Vec::new()));
                    edges.len() - 1
                });
                edges[number].1.push(f as u32);
            }
        }
        // New points as mixes of the points of this level: old points, then faces, then edges.
        let face_row = |f: u32| -> Vec<(u32, f32)> {
            let face = &self.faces[f as usize];
            face.iter().map(|&p| (p, 1.0 / face.len() as f32)).collect()
        };
        let mut point_faces = vec![Vec::new(); old];
        for (f, face) in self.faces.iter().enumerate() {
            face.iter().for_each(|&p| point_faces[p as usize].push(f as u32));
        }
        let mut near = vec![Vec::new(); old];
        let mut border = vec![Vec::new(); old];
        for ([a, b], faces) in &edges {
            for (p, q) in [(*a, *b), (*b, *a)] {
                near[p as usize].push(q);
                if faces.len() != 2 {
                    border[p as usize].push(q);
                }
            }
        }
        let mut local = Vec::with_capacity(old + self.faces.len() + edges.len());
        for p in 0..old {
            let n = near[p].len() as f32;
            local.push(match border[p][..] {
                [] => {
                    let mut row = vec![(p as u32, (n - 2.0) / n)];
                    row.extend(near[p].iter().map(|&q| (q, 1.0 / (n * n))));
                    for &f in &point_faces[p] {
                        row.extend(face_row(f).into_iter().map(|(q, w)| (q, w / (n * n))));
                    }
                    row
                }
                [a, b] => vec![(p as u32, 0.75), (a, 0.125), (b, 0.125)],
                _ => vec![(p as u32, 1.0)],
            });
        }
        local.extend((0..self.faces.len() as u32).map(face_row));
        for ([a, b], faces) in &edges {
            if let [f, g] = faces[..] {
                let mut row = vec![(*a, 0.25), (*b, 0.25)];
                row.extend(face_row(f).into_iter().chain(face_row(g)).map(|(q, w)| (q, w * 0.25)));
                local.push(row);
            } else {
                local.push(vec![(*a, 0.5), (*b, 0.5)]);
            }
        }

        let mut next = Level { faces: vec![], uvs: vec![], origin: vec![], rows: vec![] };
        next.rows = local.iter().map(|row| self.expand(row)).collect();
        let edge_point =
            |a: u32, b: u32| (old + self.faces.len() + edge_of[&[a.min(b), a.max(b)]]) as u32;
        for (f, (face, uvs)) in self.faces.iter().zip(&self.uvs).enumerate() {
            let n = face.len();
            let middle = uvs.iter().sum::<Vec2>() / n as f32;
            for k in 0..n {
                let (after, before) = ((k + 1) % n, (k + n - 1) % n);
                next.faces.push(vec![
                    face[k],
                    edge_point(face[k], face[after]),
                    (old + f) as u32,
                    edge_point(face[before], face[k]),
                ]);
                next.uvs.push(vec![
                    uvs[k],
                    uvs[k].midpoint(uvs[after]),
                    middle,
                    uvs[before].midpoint(uvs[k]),
                ]);
                next.origin.push(self.origin[f]);
            }
        }
        next
    }

    /// A mix of points of this level becomes a mix of the first points.
    fn expand(&self, row: &[(u32, f32)]) -> Vec<(u32, f32)> {
        let mut sum: Vec<(u32, f32)> = Vec::new();
        for &(p, w) in row {
            for &(q, v) in &self.rows[p as usize] {
                match sum.iter_mut().find(|(i, _)| *i == q) {
                    Some((_, total)) => *total += w * v,
                    None => sum.push((q, w * v)),
                }
            }
        }
        sum
    }
}

/// The four most important bones of a mix of points.
fn mix_joints(data: &BodyData, points: &[u16], row: &[(u32, f32)]) -> ([u16; 4], [f32; 4]) {
    let mut sum: Vec<(u16, f32)> = Vec::new();
    for &(p, w) in row {
        let (joints, weights) = &data.joints[points[p as usize] as usize];
        for (&j, &v) in joints.iter().zip(weights) {
            match sum.iter_mut().find(|(i, _)| *i == u16::from(j)) {
                Some((_, total)) => *total += w * v,
                None => sum.push((j.into(), w * v)),
            }
        }
    }
    sum.sort_by(|a, b| b.1.total_cmp(&a.1));
    sum.resize(4, (0, 0.0));
    let total: f32 = sum.iter().map(|(_, w)| w).sum();
    ([0, 1, 2, 3].map(|i| sum[i].0), [0, 1, 2, 3].map(|i| sum[i].1 / total))
}

/// The direction of the surface at each point.
pub fn normals<'a>(points: &[Vec3], faces: impl Iterator<Item = &'a [u32]>) -> Vec<Vec3> {
    let mut sum = vec![Vec3::ZERO; points.len()];
    for face in faces {
        // The sum over all corners also works for a face that is not flat.
        let first = points[face[0] as usize];
        let mut area = Vec3::ZERO;
        for k in 1..face.len() - 1 {
            area += (points[face[k] as usize] - first).cross(points[face[k + 1] as usize] - first);
        }
        face.iter().for_each(|&p| sum[p as usize] += area);
    }
    sum.into_iter().map(|n| n.normalize_or(Vec3::Y)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shares_of_each_point_have_a_sum_of_one() {
        let data = BodyData::load();
        for (name, polygons) in &data.meshes {
            let surface = Surface::new(&data, polygons, 1);
            for i in 0..surface.mix.len() {
                let sum: f32 = surface.mix.row(i).iter().map(|(_, w)| w).sum();
                assert!((sum - 1.0).abs() < 1e-3, "{name}, point {i}: {sum}");
            }
            for (_, w) in &surface.joints {
                assert!((w.iter().sum::<f32>() - 1.0).abs() < 1e-3);
            }
        }
    }

    #[test]
    fn a_smooth_surface_stays_near_the_coarse_one() {
        let data = BodyData::load();
        let surface = Surface::new(&data, &data.meshes["body"], 1);
        let smooth = surface.mix.apply(&surface.gather(&data.points));
        // Each old point keeps its place in the list.
        for (old, new) in surface.gather(&data.points).iter().zip(&smooth) {
            assert!(old.distance(*new) < 1.5, "{old} moved to {new}");
        }
    }

    #[test]
    fn faces_look_outward() {
        let data = BodyData::load();
        for name in ["body", "tee", "trousers", "skirt_long", "shoe"] {
            let surface = Surface::new(&data, &data.meshes[name], 1);
            let points = surface.mix.apply(&surface.gather(&data.points));
            let middle = points.iter().sum::<Vec3>() / points.len() as f32;
            let volume: f32 = surface
                .quads
                .iter()
                .map(|q| {
                    let [a, b, c, d] = q.map(|i| points[i as usize] - middle);
                    a.dot(b.cross(c)) + a.dot(c.cross(d))
                })
                .sum();
            assert!(volume > 0.0, "{name}: {volume}");
        }
    }
}
