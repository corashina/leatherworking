//! A mesh of a worn item. It has the values that the leather material needs.

use std::collections::{HashMap, HashSet};

use bevy::mesh::{Indices, VertexAttributeValues};
use bevy::prelude::*;

/// The zone of the side of the leather, as in `leather_render`.
const ZONE_SIDE: f32 = 1.0;

/// The bones that move a point, and their shares.
pub type Joints = ([u16; 4], [f32; 4]);

/// One mesh. A flat piece is in mm in the space of the piece: x right, y up, piece +y is -z.
/// A worn item is in cm in the start pose of the character.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shell {
    pub positions: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    /// The place on the piece, in mm.
    pub places: Vec<[f32; 2]>,
    /// A number and the zone, as in `leather_render`.
    pub extra: Vec<[f32; 2]>,
    /// The turn from the piece to the body, as a quaternion.
    pub turns: Vec<[f32; 4]>,
    pub joints: Vec<Joints>,
    pub triangles: Vec<u32>,
}

/// Where a point of a flat piece is on the body.
#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub at: Vec3,
    pub turn: Quat,
    pub joints: Joints,
}

impl Shell {
    /// A flat mesh of `leather_render`. `up_mm` is the height of its zero above the piece.
    pub fn flat(mesh: &Mesh, up_mm: f32) -> Self {
        let threes = |name| match mesh.attribute(name) {
            Some(VertexAttributeValues::Float32x3(v)) => {
                v.iter().map(|p| Vec3::from_array(*p)).collect()
            }
            _ => Vec::new(),
        };
        let twos = |name| match mesh.attribute(name) {
            Some(VertexAttributeValues::Float32x2(v)) => v.clone(),
            _ => Vec::new(),
        };
        let mut positions: Vec<Vec3> = threes(Mesh::ATTRIBUTE_POSITION);
        for p in &mut positions {
            *p = *p / leather_core::ecs::MM_TO_WORLD + Vec3::Y * up_mm;
        }
        Self {
            positions,
            normals: threes(Mesh::ATTRIBUTE_NORMAL),
            places: twos(Mesh::ATTRIBUTE_UV_0),
            extra: twos(Mesh::ATTRIBUTE_UV_1),
            triangles: match mesh.indices() {
                Some(Indices::U32(list)) => list.clone(),
                Some(Indices::U16(list)) => list.iter().map(|&i| i.into()).collect(),
                None => Vec::new(),
            },
            ..default()
        }
    }

    /// Adds points on the lines x = `cuts`, so the mesh can bend there. `cuts` goes up.
    pub fn divide(&mut self, cuts: &[f32]) {
        let mut made: HashMap<(u32, u32, usize), u32> = HashMap::new();
        let mut open: Vec<([u32; 3], usize)> =
            self.triangles.as_chunks::<3>().0.iter().map(|t| (*t, 0)).collect();
        self.triangles.clear();
        while let Some((t, first)) = open.pop() {
            let x = t.map(|i| self.positions[i as usize].x);
            let (low, high) = (x[0].min(x[1]).min(x[2]), x[0].max(x[1]).max(x[2]));
            let cut = first + cuts[first..].partition_point(|c| *c <= low + 1e-3);
            if cut == cuts.len() || cuts[cut] >= high - 1e-3 {
                self.triangles.extend(t);
                continue;
            }
            let at = cuts[cut];
            // Start at the point that is alone on its side of the line.
            let side = x.map(|x| x > at);
            let alone =
                (0..3).find(|&k| side[k] != side[(k + 1) % 3] && side[k] != side[(k + 2) % 3]);
            let k = alone.unwrap_or(0);
            let [a, b, c] = [t[k], t[(k + 1) % 3], t[(k + 2) % 3]];
            let mut middle = |p: u32, q: u32| {
                *made.entry((p.min(q), p.max(q), cut)).or_insert_with(|| {
                    let (p, q) = (p.min(q), p.max(q));
                    let from = self.positions[p as usize].x;
                    self.between(p, q, (at - from) / (self.positions[q as usize].x - from))
                })
            };
            let (ab, ac) = (middle(a, b), middle(a, c));
            // A part on the low side is complete. A part on the high side can have more cuts.
            let next = |high: bool| if high { cut + 1 } else { cut };
            open.push(([a, ab, ac], next(side[k])));
            open.push(([ab, b, c], next(!side[k])));
            open.push(([ab, c, ac], next(!side[k])));
        }
    }

    /// Divides a flat piece at the lines x = `cuts`. The top and the bottom get new triangles, with
    /// points only on their edges, because a piece stays flat between two cuts.
    pub fn divide_piece(&mut self, cuts: &[f32]) {
        let (mut sides, mut faces) = (Vec::new(), [Vec::new(), Vec::new()]);
        for t in self.triangles.as_chunks::<3>().0 {
            let is_side = self.extra[t[0] as usize][1] == ZONE_SIDE;
            let up = t.map(|i| self.normals[i as usize].y);
            if is_side || up.iter().any(|y| y.abs() < 0.999) {
                sides.extend(t);
            } else {
                faces[usize::from(up[0] < 0.0)].push(*t);
            }
        }
        self.triangles = sides;
        self.divide(cuts);
        for face in faces {
            self.fill(&face, cuts);
        }
        // Take away the points without a triangle.
        let mut new = vec![u32::MAX; self.positions.len()];
        let mut old = Vec::new();
        for i in &mut self.triangles {
            let k = *i as usize;
            if new[k] == u32::MAX {
                new[k] = old.len() as u32;
                old.push(k);
            }
            *i = new[k];
        }
        self.positions = old.iter().map(|&i| self.positions[i]).collect();
        self.normals = old.iter().map(|&i| self.normals[i]).collect();
        self.places = old.iter().map(|&i| self.places[i]).collect();
        self.extra = old.iter().map(|&i| self.extra[i]).collect();
    }

    /// Fills the area of these flat triangles with shapes that have two sides along z.
    fn fill(&mut self, face: &[[u32; 3]], cuts: &[f32]) {
        let Some(first) = face.first().map(|t| t[0] as usize) else { return };
        let (y, normal, extra) = (self.positions[first].y, self.normals[first], self.extra[first]);
        let mut edges: HashSet<(u32, u32)> = HashSet::new();
        for t in face {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                if !edges.remove(&(b, a)) {
                    edges.insert((a, b));
                }
            }
        }
        // Each edge from its low x to its high x.
        let mut lines: Vec<[Vec2; 2]> = edges
            .into_iter()
            .map(|(a, b)| [a, b].map(|i| self.positions[i as usize].xz()))
            .map(|[a, b]| if a.x < b.x { [a, b] } else { [b, a] })
            .collect();
        lines.sort_by(|a, b| a[0].x.total_cmp(&b[0].x));
        let mut stops: Vec<f32> = lines.iter().flatten().map(|p| p.x).collect();
        let (low, high) =
            stops.iter().fold((f32::MAX, f32::MIN), |(l, h), x| (l.min(*x), h.max(*x)));
        stops.extend(cuts.iter().filter(|c| **c > low && **c < high));
        stops.sort_by(f32::total_cmp);
        stops.dedup_by(|b, a| *b - *a < 1e-3);

        let mut open: Vec<[Vec2; 2]> = Vec::new();
        let mut next = 0;
        for x in stops.windows(2) {
            let middle = (x[0] + x[1]) / 2.0;
            while next < lines.len() && lines[next][0].x < middle {
                open.push(lines[next]);
                next += 1;
            }
            open.retain(|l| l[1].x > middle);
            let z = |l: &[Vec2; 2], x: f32| {
                l[0].lerp(l[1], ((x - l[0].x) / (l[1].x - l[0].x)).clamp(0.0, 1.0)).y
            };
            open.sort_by(|a, b| z(a, middle).total_cmp(&z(b, middle)));
            // The leather is between the first and the second line, the third and the fourth.
            for pair in open.as_chunks::<2>().0 {
                let k = self.positions.len() as u32;
                for (line, x) in [(0, x[0]), (1, x[0]), (1, x[1]), (0, x[1])] {
                    let z = z(&pair[line], x);
                    self.positions.push(Vec3::new(x, y, z));
                    self.normals.push(normal);
                    self.places.push([x, -z]);
                    self.extra.push(extra);
                }
                let turn = if normal.y > 0.0 { [0, 1, 2, 0, 2, 3] } else { [0, 2, 1, 0, 3, 2] };
                self.triangles.extend(turn.map(|i| k + i));
            }
        }
    }

    fn between(&mut self, a: u32, b: u32, t: f32) -> u32 {
        let (a, b) = (a as usize, b as usize);
        let two = |list: &[[f32; 2]]| [0, 1].map(|k| list[a][k] + (list[b][k] - list[a][k]) * t);
        self.positions.push(self.positions[a].lerp(self.positions[b], t));
        self.normals.push(self.normals[a].lerp(self.normals[b], t).normalize_or(Vec3::Y));
        self.places.push(two(&self.places));
        self.extra.push(two(&self.extra));
        self.positions.len() as u32 - 1
    }

    /// Puts each point of a flat piece on the body.
    pub fn wrap(mut self, frame: impl Fn(Vec3) -> Frame) -> Self {
        self.turns.clear();
        self.joints.clear();
        for i in 0..self.positions.len() {
            let to = frame(self.positions[i]);
            self.positions[i] = to.at;
            self.normals[i] = to.turn * self.normals[i];
            self.turns.push(to.turn.to_array());
            self.joints.push(to.joints);
        }
        self
    }

    /// Calculates the turns from the places in the picture. `places` can be a mirror image of the
    /// leather. Then it is corrected.
    pub fn find_turns(&mut self) {
        let mut sum = vec![Vec3::ZERO; self.positions.len()];
        let mut side = 0.0;
        for t in self.triangles.as_chunks::<3>().0 {
            let [p, q, r] = t.map(|i| self.positions[i as usize]);
            let [a, b, c] = t.map(|i| Vec2::from(self.places[i as usize]));
            let (e, f, g, h) = (q - p, r - p, b - a, c - a);
            let area = g.perp_dot(h);
            side += area;
            if area.abs() < 1e-9 {
                continue;
            }
            let x = (e * h.y - f * g.y) / area;
            t.iter().for_each(|&i| sum[i as usize] += x);
        }
        // Seen from the grain side, x goes right and y goes up.
        let side = if side < 0.0 { -1.0 } else { 1.0 };
        self.places.iter_mut().for_each(|p| p[1] *= side);
        self.turns = sum
            .iter()
            .zip(&self.normals)
            .map(|(x, n)| {
                let x = x.reject_from_normalized(*n).normalize_or(n.any_orthonormal_vector());
                Quat::from_mat3(&Mat3::from_cols(x, *n, x.cross(*n))).to_array()
            })
            .collect();
    }

    pub fn append(&mut self, other: &Self) {
        let start = self.positions.len() as u32;
        self.positions.extend(&other.positions);
        self.normals.extend(&other.normals);
        self.places.extend(&other.places);
        self.extra.extend(&other.extra);
        self.turns.extend(&other.turns);
        self.joints.extend(&other.joints);
        self.triangles.extend(other.triangles.iter().map(|i| i + start));
    }

    /// A round body around the y axis. The profile is a list of radius and height. It goes from
    /// the bottom at the axis, along the outside, to the top.
    pub fn lathe(profile: &[(f32, f32)]) -> Self {
        const SIDES: usize = 48;
        let mut shell = Self::default();
        for p in profile.windows(2) {
            let along = Vec2::new(p[1].0 - p[0].0, p[1].1 - p[0].1).normalize_or(Vec2::Y);
            let first = shell.positions.len() as u32;
            for s in 0..=SIDES {
                let turn = s as f32 / SIDES as f32 * std::f32::consts::TAU;
                let way = Vec3::new(turn.cos(), 0.0, turn.sin());
                for (r, h) in p {
                    shell.positions.push(way * *r + Vec3::Y * *h);
                    shell.normals.push(way * along.y - Vec3::Y * along.x);
                }
            }
            for s in 0..SIDES as u32 {
                let k = first + 2 * s;
                shell.triangles.extend([k, k + 1, k + 3, k, k + 3, k + 2]);
            }
        }
        shell.places = vec![[0.0; 2]; shell.positions.len()];
        shell.extra = shell.places.clone();
        shell
    }

    /// A round wire along `line`, in the space of a flat piece.
    pub fn wire(line: &[Vec3], radius: f32, closed: bool) -> Self {
        Self::tube::<12>(line, radius, closed)
    }

    /// The same, with fewer or more sides.
    pub fn tube<const SIDES: usize>(line: &[Vec3], radius: f32, closed: bool) -> Self {
        let mut shell = Self::default();
        let n = line.len();
        let end = |i: isize| {
            let i = if closed { i.rem_euclid(n as isize) } else { i.clamp(0, n as isize - 1) };
            line[i as usize]
        };
        let ahead = |i: usize| (end(i as isize + 1) - end(i as isize - 1)).normalize_or(Vec3::X);
        let mut side = ahead(0).any_orthonormal_vector();
        for (i, p) in line.iter().enumerate() {
            let along = ahead(i);
            side = side.reject_from_normalized(along).normalize_or(side);
            let up = along.cross(side);
            for s in 0..SIDES {
                let turn = s as f32 / SIDES as f32 * std::f32::consts::TAU;
                let normal = side * turn.cos() + up * turn.sin();
                shell.positions.push(*p + normal * radius);
                shell.normals.push(normal);
            }
        }
        let rows = if closed { n } else { n - 1 };
        for i in 0..rows {
            for s in 0..SIDES {
                let k = |i: usize, s: usize| (i % n * SIDES + s % SIDES) as u32;
                let [a, b, c, d] = [k(i, s), k(i, s + 1), k(i + 1, s + 1), k(i + 1, s)];
                shell.triangles.extend([a, b, c, a, c, d]);
            }
        }
        if !closed {
            for (i, normal) in [(0, -ahead(0)), (n - 1, ahead(n - 1))] {
                let first = shell.positions.len() as u32;
                for s in 0..SIDES {
                    shell.positions.push(shell.positions[i * SIDES + s]);
                    shell.normals.push(normal);
                }
                for s in 1..SIDES as u32 - 1 {
                    let [a, b] = if i == 0 { [s + 1, s] } else { [s, s + 1] };
                    shell.triangles.extend([first, first + a, first + b]);
                }
            }
        }
        shell.places = vec![[0.0; 2]; shell.positions.len()];
        shell.extra = shell.places.clone();
        shell
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(shell: &Shell) -> f32 {
        let corner = |i: u32| shell.positions[i as usize];
        let each = shell.triangles.as_chunks::<3>().0.iter();
        each.map(|t| (corner(t[1]) - corner(t[0])).cross(corner(t[2]) - corner(t[0])).y / 2.0).sum()
    }

    #[test]
    fn division_keeps_the_area_and_stops_at_each_cut() {
        let mut shell = Shell {
            positions: vec![
                Vec3::new(0.0, 0.0, 3.0),
                Vec3::new(50.0, 0.0, 0.0),
                Vec3::new(7.0, 0.0, -9.0),
            ],
            normals: vec![Vec3::Y; 3],
            places: vec![[0.0; 2]; 3],
            extra: vec![[0.0; 2]; 3],
            triangles: vec![0, 1, 2],
            ..default()
        };
        let before = area(&shell);
        let cuts: Vec<f32> = (-3..30).map(|i| i as f32 * 4.0).collect();
        shell.divide(&cuts);
        assert!((area(&shell) - before).abs() < 0.01);
        for t in shell.triangles.as_chunks::<3>().0 {
            let x = t.map(|i| shell.positions[i as usize].x);
            let wide = x.iter().fold(f32::MIN, |a, b| a.max(*b))
                - x.iter().fold(f32::MAX, |a, b| a.min(*b));
            assert!(wide < 4.01, "{x:?}");
        }
    }

    #[test]
    fn a_divided_piece_keeps_its_opening_and_its_places() {
        use leather_core::Point;
        use leather_render::{PieceDrawing, flat_meshes};
        let line = |points: &[(f32, f32)]| points.iter().map(|&(x, y)| Point { x, y }).collect();
        let mut piece = PieceDrawing {
            id: String::new(),
            view: Default::default(),
            extra: Default::default(),
            look: leather_render::LeatherLook::VEG_TAN,
            place: Isometry3d::IDENTITY,
        };
        piece.view.outline = line(&[(0.0, 0.0), (60.0, 0.0), (60.0, 20.0), (0.0, 20.0)]);
        piece.view.thickness_mm = 2.0;
        piece.extra.openings = vec![line(&[(20.0, 5.0), (31.0, 5.0), (31.0, 9.0), (20.0, 9.0)])];
        let mut shell = Shell::flat(&flat_meshes(&piece)[0], 0.0);
        let up = |shell: &Shell| {
            let mut top = shell.clone();
            let is_top = |t: &&[u32; 3]| {
                shell.positions[t[0] as usize].y > 1.99
                    && t.iter().all(|&i| shell.normals[i as usize].y > 0.999)
            };
            top.triangles = shell
                .triangles
                .as_chunks::<3>()
                .0
                .iter()
                .filter(is_top)
                .flatten()
                .copied()
                .collect();
            area(&top)
        };
        let before = (up(&shell), area(&shell));
        shell.divide_piece(&[7.0, 14.0, 21.0, 28.0, 35.0, 42.0, 49.0, 56.0]);
        assert!(before.0 > 1000.0, "{before:?}");
        assert!((up(&shell) - before.0).abs() < 0.1, "{before:?} {}", up(&shell));
        // The bottom looks down, so the sum of the two is near zero.
        assert!((area(&shell) - before.1).abs() < 0.1, "{before:?} {}", area(&shell));
        for (p, place) in shell.positions.iter().zip(&shell.places) {
            assert!((p.x - place[0]).abs() < 1.0 && (p.z + place[1]).abs() < 1.0);
        }
    }

    #[test]
    fn a_wire_and_a_round_body_look_out() {
        let line = [Vec3::ZERO, Vec3::X * 5.0, Vec3::new(9.0, 0.0, 4.0)];
        let wire = Shell::wire(&line, 1.0, false);
        let body = Shell::lathe(&[(0.0, 0.0), (5.0, 0.0), (5.0, 3.0), (0.0, 3.0)]);
        assert!(body.normals[0].y < -0.9 && body.normals.last().unwrap().y > 0.9);
        for shell in [wire, body] {
            for t in shell.triangles.as_chunks::<3>().0 {
                let [a, b, c] = t.map(|i| shell.positions[i as usize]);
                let normal = t.iter().map(|&i| shell.normals[i as usize]).sum::<Vec3>();
                assert!((b - a).cross(c - a).dot(normal) >= -1e-4);
            }
        }
    }
}
