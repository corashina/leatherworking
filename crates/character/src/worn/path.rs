//! The way of a strap around the body. A strap is tight, so it is the outer line of a cut through
//! the body and the clothes.

use bevy::prelude::*;

use super::shell::{Frame, Joints, Shell};
use crate::clothes::BASE;
use crate::figure::{Figure, Material};

/// The distance between two samples, in cm.
const STEP: f32 = 0.35;
/// The places across a wide strap that have their own bones.
const COLUMNS: usize = 9;

/// A flat cut through the body. The strap goes around `up`.
#[derive(Clone, Copy, Debug)]
pub struct Cut {
    pub at: Vec3,
    pub up: Vec3,
    pub half_width: f32,
}

/// A line on the body in equal steps. Lengths are in cm.
#[derive(Clone, Debug, Default)]
pub struct Path {
    pub points: Vec<Vec3>,
    pub outs: Vec<Vec3>,
    pub joints: Vec<Joints>,
    /// The bones across a wide strap. Empty: the strap does not change its shape across.
    columns: Vec<[Joints; COLUMNS]>,
    half_width: f32,
    pub length: f32,
    pub closed: bool,
}

/// The outer line of the points, counter-clockwise.
pub fn hull(mut points: Vec<Vec2>) -> Vec<Vec2> {
    points.sort_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    let half = |points: &mut dyn Iterator<Item = Vec2>| {
        let mut line: Vec<Vec2> = Vec::new();
        for p in points {
            while let [.., a, b] = line[..] {
                if (b - a).perp_dot(p - b) > 0.0 {
                    break;
                }
                line.pop();
            }
            line.push(p);
        }
        line.pop();
        line
    };
    let mut line = half(&mut points.iter().copied());
    line.extend(half(&mut points.iter().rev().copied()));
    line
}

/// The parts of the character that a strap lies on.
pub fn solids<'a>(figure: &'a Figure, over: &'a [&'a Shell]) -> Vec<Solid<'a>> {
    let solid = |m: Material| matches!(m, Material::Skin | Material::Cloth(_));
    let parts = figure.parts.iter().filter(|p| solid(p.material));
    let parts = parts.map(|p| Solid {
        positions: &p.positions,
        normals: &p.normals,
        joints: &p.joints,
        triangles: &p.triangles,
        outside: matches!(p.material, Material::Cloth(c) if !BASE.iter().any(|b| b.mesh == c.mesh)),
    });
    // The clothes below a leather garment are not outside.
    let is_garment = |s: &&Shell| s.positions.iter().any(|p| p.x.abs() < 6.0);
    let covered = over.iter().copied().any(|s| is_garment(&s));
    let parts = parts.map(move |p| Solid { outside: p.outside && !covered, ..p });
    let over = over.iter().map(|s| Solid {
        positions: &s.positions,
        normals: &s.normals,
        joints: &s.joints,
        triangles: &s.triangles,
        outside: true,
    });
    parts.chain(over).collect()
}

pub struct Solid<'a> {
    pub positions: &'a [Vec3],
    pub normals: &'a [Vec3],
    pub joints: &'a [Joints],
    triangles: &'a [u32],
    /// Nothing covers this part.
    pub outside: bool,
}

/// All places where the solids cross three planes of the cut: its middle and its two edges.
/// `keep` selects points by their place and bones.
pub fn section(
    solids: &[Solid],
    cut: &Cut,
    keep: impl Fn(Vec3, &Joints) -> bool,
) -> Vec<(Vec3, Joints)> {
    let mut found = Vec::new();
    for part in solids {
        let height: Vec<f32> = part.positions.iter().map(|p| (*p - cut.at).dot(cut.up)).collect();
        for t in part.triangles.as_chunks::<3>().0 {
            let t = t.map(|i| i as usize);
            if t.iter().all(|&i| height[i].abs() > cut.half_width + 3.0) {
                continue;
            }
            for level in [-cut.half_width, 0.0, cut.half_width] {
                for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                    let (x, y) = (height[a] - level, height[b] - level);
                    if (x > 0.0) == (y > 0.0) {
                        continue;
                    }
                    let p = part.positions[a].lerp(part.positions[b], x / (x - y));
                    if keep(p, &part.joints[a]) {
                        found.push((p, part.joints[a]));
                    }
                }
            }
        }
    }
    found
}

impl Path {
    /// A tight loop. It starts at the side `front`. Seen from the end of `up`, it goes
    /// counter-clockwise. `gap` is the distance from the clothes in cm.
    pub fn around(near: &[(Vec3, Joints)], cut: &Cut, front: Vec3, gap: f32) -> Self {
        let v = cut.up.cross(front).normalize_or(Vec3::X);
        let u = v.cross(cut.up);
        let flat = |p: Vec3| Vec2::new((p - cut.at).dot(u), (p - cut.at).dot(v));
        let line = hull(near.iter().map(|(p, _)| flat(*p)).collect());
        if line.len() < 3 {
            return Self::default();
        }
        let count = line.len();
        let line: Vec<Vec3> = (0..count)
            .map(|i| {
                let (a, b, c) = (line[(i + count - 1) % count], line[i], line[(i + 1) % count]);
                let out =
                    ((b - a).normalize_or_zero() + (c - b).normalize_or_zero()).normalize_or_zero();
                let p = b + Vec2::new(out.y, -out.x) * gap;
                cut.at + u * p.x + v * p.y
            })
            .collect();
        let mut path = Self::along(&line, true, near);
        // Start where the loop crosses the front.
        let front = |p: &Vec3| {
            let p = flat(*p);
            p.y.abs() + if p.x > 0.0 { 0.0 } else { 1000.0 }
        };
        let first = (0..path.points.len())
            .min_by(|&a, &b| front(&path.points[a]).total_cmp(&front(&path.points[b])))
            .unwrap_or(0);
        path.points.rotate_left(first);
        path.joints.rotate_left(first);
        let up = cut.up;
        path.find_outs(|_, along| along.cross(up));
        path.lean(near, cut, gap);
        path
    }

    /// Where the body becomes wider to one edge of the strap, the strap leans, as a cone.
    fn lean(&mut self, near: &[(Vec3, Joints)], cut: &Cut, gap: f32) {
        const MOST: f32 = 0.45;
        let wide = cut.half_width;
        let side = |p: &Vec3| ((*p - cut.at).dot(cut.up) / wide).round() as i32 + 1;
        let levels = [0, 1, 2]
            .map(|k| near.iter().map(|n| n.0).filter(|p| side(p) == k).collect::<Vec<_>>());
        if levels.iter().any(Vec::is_empty) {
            return;
        }
        let n = self.points.len();
        let raw: Vec<[f32; 2]> = (0..n)
            .map(|i| {
                let out = self.outs[i];
                let far = |level: &Vec<Vec3>| {
                    level.iter().map(|p| (*p - cut.at).dot(out)).fold(f32::MIN, f32::max)
                };
                let [low, middle, high] = [0, 1, 2].map(|k| far(&levels[k]));
                let slope = ((low - high) / (2.0 * wide)).clamp(-MOST, MOST);
                let place = middle.max(low - slope * wide).max(high + slope * wide) + gap;
                [slope, place - (self.points[i] - cut.at).dot(out)]
            })
            .collect();
        let outs = self.outs.clone();
        for i in 0..n {
            let [slope, more] = [0, 1]
                .map(|k| (-4..=4).map(|j| raw[self.index(i as isize + j)][k]).sum::<f32>() / 9.0);
            self.points[i] += outs[i] * more;
            self.outs[i] = (outs[i] + cut.up * slope).normalize();
        }
        self.length = (0..n).map(|i| self.points[i].distance(self.points[(i + 1) % n])).sum();
    }

    /// The distance along the line of its nearest sample to a place.
    pub fn nearest(&self, to: Vec3) -> f32 {
        let far = |i: &usize| self.points[*i].distance_squared(to);
        let best = (0..self.points.len()).min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(0);
        let steps = self.points.len() - usize::from(!self.closed);
        best as f32 / steps as f32 * self.length
    }

    /// Equal steps along a line. The bones come from the nearest point of the body.
    pub fn along(line: &[Vec3], closed: bool, near: &[(Vec3, Joints)]) -> Self {
        let mut line = line.to_vec();
        if closed {
            line.push(line[0]);
        }
        let length: f32 = line.windows(2).map(|p| p[0].distance(p[1])).sum();
        let count = (length / STEP).ceil().max(2.0) as usize;
        let mut points = Vec::with_capacity(count + 1);
        let (mut i, mut done) = (0, 0.0);
        for k in 0..count + usize::from(!closed) {
            let want = length * k as f32 / count as f32;
            while i + 2 < line.len() && done + line[i].distance(line[i + 1]) < want {
                done += line[i].distance(line[i + 1]);
                i += 1;
            }
            let part = (want - done) / line[i].distance(line[i + 1]).max(1e-6);
            points.push(line[i].lerp(line[i + 1], part.clamp(0.0, 1.0)));
        }
        let joints = points
            .iter()
            .map(|p| {
                let near = near
                    .iter()
                    .min_by(|a, b| a.0.distance_squared(*p).total_cmp(&b.0.distance_squared(*p)));
                near.map_or(([0; 4], [1.0, 0.0, 0.0, 0.0]), |n| n.1)
            })
            .collect();
        Self { outs: vec![Vec3::Z; points.len()], points, joints, length, closed, ..default() }
    }

    /// Calculates the side of each sample that looks away from the body. `out` gets the place and
    /// the direction of the line. Then the sides become smooth.
    pub fn find_outs(&mut self, out: impl Fn(Vec3, Vec3) -> Vec3) {
        let n = self.points.len();
        let raw: Vec<Vec3> = (0..n).map(|i| out(self.points[i], self.direction(i))).collect();
        self.outs = (0..n)
            .map(|i| {
                let sum: Vec3 = (-3..=3).map(|k| raw[self.index(i as isize + k)]).sum();
                sum.normalize_or(raw[i])
            })
            .collect();
    }

    /// Takes the sides from the nearest points of a line on the leather.
    pub fn outs_from(&mut self, line: &[(Vec3, Vec3, Joints)]) {
        // Both go the same way, so the search only goes forward.
        let mut k = 0;
        for (p, out) in self.points.iter().zip(&mut self.outs) {
            let far = |k: usize| line[k].0.distance_squared(*p);
            while k + 1 < line.len() && far(k + 1) <= far(k) {
                k += 1;
            }
            *out = line[k].1;
        }
    }

    /// Makes the line smooth.
    pub fn soften(&mut self, times: usize) {
        for _ in 0..times {
            let old = self.points.clone();
            for i in 0..old.len() {
                let near = [-1, 1].map(|k| old[self.index(i as isize + k)]);
                self.points[i] = old[i] * 0.5 + (near[0] + near[1]) * 0.25;
            }
        }
        self.length = (1..=self.points.len())
            .filter(|&i| self.closed || i < self.points.len())
            .map(|i| self.points[i - 1].distance(self.points[self.index(i as isize)]))
            .sum();
    }

    /// A tight strap: the line becomes shorter, but it stays outside the body. The two ends stay.
    /// `body` has points with their normals. `half_width` is of the strap.
    pub fn tighten(&mut self, body: &[(Vec3, Vec3)], gap: f32, half_width: f32) {
        const ROUNDS: usize = 12;
        let last = self.points.len() - 1;
        let ends = [self.points[0], self.points[last]];
        // How far a place must go out, and the direction.
        let inside = |p: Vec3| {
            let near = |b: &&(Vec3, Vec3)| b.0.distance_squared(p);
            let (at, out) = body.iter().min_by(|a, b| near(a).total_cmp(&near(b)))?;
            let depth = gap - (p - *at).dot(*out);
            // Behind the back, the strap does not touch the body.
            Some((if depth < 6.0 { depth.max(0.0) } else { 0.0 }, *out))
        };
        for _ in 0..ROUNDS {
            self.soften(120);
            for i in 0..=last {
                let Some((depth, out)) = inside(self.points[i]) else { return };
                self.points[i] += out * depth;
                self.outs[i] = out;
            }
            [self.points[0], self.points[last]] = ends;
        }
        let mean = |list: &[Vec3], i: usize, reach: isize| -> Vec3 {
            (-reach..=reach).map(|k| list[(i as isize + k).clamp(0, last as isize) as usize]).sum()
        };
        let outs = self.outs.clone();
        for i in 0..=last {
            let out = mean(&outs, i, 22).reject_from_normalized(self.direction(i));
            self.outs[i] = out.normalize_or(outs[i]);
        }
        // The strap is wide and does not go into a hollow place.
        for _ in 0..2 {
            let push: Vec<Vec3> = (0..=last)
                .map(|i| {
                    let side = self.direction(i).cross(self.outs[i]) * half_width;
                    let depth = [-1.0, 0.0, 1.0].map(|k| {
                        let (depth, out) = inside(self.points[i] + side * k).unwrap_or_default();
                        depth / out.dot(self.outs[i]).max(0.4)
                    });
                    Vec3::X * depth.into_iter().fold(0.0, f32::max)
                })
                .collect();
            for i in 1..last {
                let near =
                    (-9..=9).map(|k| push[(i as isize + k).clamp(0, last as isize) as usize].x);
                // A wide place goes out together.
                let most = near.fold(0.0, f32::max);
                let ends = (i.min(last - i) as f32 / 14.0).min(1.0);
                self.points[i] += self.outs[i] * (most * 0.5 + mean(&push, i, 9).x / 38.0) * ends;
            }
        }
        self.soften(8);
        self.even_out();
    }

    /// Adds a flat part at each end, where the strap is sewn to a bag. Each line goes from the end of
    /// the strap to the place where it leaves the bag. `out` is the side away from the body there.
    pub fn sew_ends(&mut self, [start, end]: [[Vec3; 2]; 2], out: Vec3) {
        // The strap needs this space to bend away from the bag.
        let free = |p: &Vec3| p.distance(start[1]) > 2.0 && p.distance(end[1]) > 2.0;
        let line = |[a, b]: [Vec3; 2]| {
            let count = (a.distance(b) / STEP).ceil();
            (0..=count as usize).map(move |i| (a.lerp(b, i as f32 / count), out))
        };
        let own =
            self.points.iter().zip(&self.outs).filter(|(p, _)| free(p)).map(|(p, o)| (*p, *o));
        let all: Vec<_> = line(start).chain(own).chain(line(end).rev()).collect();
        let count = all.len();
        (self.points, self.outs) = all.into_iter().unzip();
        self.joints = vec![self.joints[0]; count];
        self.even_out();
        self.soften(12);
        self.even_out();
        let last = self.points.len() - 1;
        let old = self.outs.clone();
        for i in (0..=last).filter(|i| *i.min(&(last - i)) < 30) {
            let sum: Vec3 = (-5..=5).map(|k| old[self.index(i as isize + k)]).sum();
            self.outs[i] = sum.reject_from_normalized(self.direction(i)).normalize_or(old[i]);
        }
    }

    /// Each part of the strap moves with the clothes near it. `half_width` is of the strap.
    pub fn move_with(&mut self, near: &[(Vec3, Joints)], half_width: f32) {
        // The mean of all points near it, so the strap stays smooth.
        const REACH: f32 = 1.2;
        let bones = |p: Vec3| {
            let mut found: Vec<(u16, f32)> = Vec::new();
            let nearest = near.iter().map(|n| n.0.distance_squared(p)).fold(f32::MAX, f32::min);
            for (at, joints) in near {
                let far = (at.distance_squared(p) - nearest) / (REACH * REACH);
                if far < 6.0 {
                    add(&mut found, joints, (-far).exp());
                }
            }
            strongest(found)
        };
        self.half_width = half_width;
        self.columns = (0..self.points.len())
            .map(|i| {
                let side = self.direction(i).cross(self.outs[i]) * half_width;
                std::array::from_fn(|k| {
                    bones(self.points[i] + side * (k as f32 / (COLUMNS / 2) as f32 - 1.0))
                })
            })
            .collect();
        self.joints = self.columns.iter().map(|c| c[COLUMNS / 2]).collect();
    }

    /// Within 8 cm of its ends, more and more of the strap moves with this bone.
    pub fn move_ends_with(&mut self, end: &Joints) {
        let last = self.points.len() - 1;
        for i in 0..=last {
            let share = 1.0 - i.min(last - i) as f32 * STEP / 8.0;
            if share <= 0.0 {
                continue;
            }
            let columns = self.columns.get_mut(i).into_iter().flatten();
            for joints in columns.chain([&mut self.joints[i]]) {
                let mut found = Vec::new();
                add(&mut found, joints, 1.0 - share);
                add(&mut found, end, share);
                *joints = strongest(found);
            }
        }
    }

    /// The bones at `s` cm from the start and `z` cm beside the middle.
    pub fn joints_at(&self, s: f32, z: f32) -> Joints {
        let steps = self.points.len() - usize::from(!self.closed);
        let i = self.index((s / self.length * steps as f32).round() as isize);
        let Some(row) = self.columns.get(i) else { return self.joints[i] };
        let k = (z / self.half_width + 1.0) * (COLUMNS / 2) as f32;
        row[k.round().clamp(0.0, COLUMNS as f32 - 1.0) as usize]
    }

    /// `frame` needs equal steps.
    fn even_out(&mut self) {
        let near = |k: usize| (self.points[k], self.joints[k]);
        let near: Vec<(Vec3, Joints)> = (0..self.points.len()).map(near).collect();
        let line: Vec<(Vec3, Vec3, Joints)> =
            near.iter().zip(&self.outs).map(|((p, joints), out)| (*p, *out, *joints)).collect();
        *self = Self::along(&self.points, self.closed, &near);
        self.outs_from(&line);
    }

    fn index(&self, i: isize) -> usize {
        let n = self.points.len() as isize;
        (if self.closed { i.rem_euclid(n) } else { i.clamp(0, n - 1) }) as usize
    }

    fn direction(&self, i: usize) -> Vec3 {
        let i = i as isize;
        (self.points[self.index(i + 1)] - self.points[self.index(i - 1)]).normalize_or(Vec3::X)
    }

    /// The place at `s` cm from the start: x goes along the line, y goes away from the body.
    pub fn frame(&self, s: f32) -> Frame {
        let n = self.points.len();
        let steps = if self.closed { n } else { n - 1 } as f32;
        let f = s / self.length * steps;
        let i = f.floor();
        // An open line goes straight on after its ends.
        let i = if self.closed { i } else { i.clamp(0.0, steps - 1.0) };
        let (a, b) = (self.index(i as isize), self.index(i as isize + 1));
        let t = f - i;
        let part = t.clamp(0.0, 1.0);
        let along = self.direction(a).lerp(self.direction(b), part).normalize_or(Vec3::X);
        let out = self.outs[a].lerp(self.outs[b], part).reject_from_normalized(along);
        let out = out.normalize_or(along.any_orthonormal_vector());
        let turn = Quat::from_mat3(&Mat3::from_cols(along, out, along.cross(out)));
        let at = self.points[a] + (self.points[b] - self.points[a]) * t;
        Frame { at, turn, joints: self.joints[if part < 0.5 { a } else { b }] }
    }
}

fn add(found: &mut Vec<(u16, f32)>, joints: &Joints, share: f32) {
    for (bone, weight) in joints.0.iter().zip(joints.1).filter(|(_, w)| *w > 0.0) {
        match found.iter_mut().find(|f| f.0 == *bone) {
            Some(old) => old.1 += weight * share,
            None => found.push((*bone, weight * share)),
        }
    }
}

/// The four bones with the largest shares. The sum of the shares becomes 1.
fn strongest(mut found: Vec<(u16, f32)>) -> Joints {
    found.sort_by(|a, b| b.1.total_cmp(&a.1));
    found.truncate(4);
    let sum: f32 = found.iter().map(|f| f.1).sum::<f32>().max(1e-6);
    let mut joints: Joints = ([0; 4], [0.0; 4]);
    for (k, (bone, weight)) in found.into_iter().enumerate() {
        joints.0[k] = bone;
        joints.1[k] = weight / sum;
    }
    joints
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loop_goes_around_all_points() {
        let near: Vec<(Vec3, Joints)> = (0..90)
            .map(|i| {
                let turn = i as f32 / 90.0 * std::f32::consts::TAU;
                (
                    Vec3::new(turn.cos() * 14.0, 5.0, turn.sin() * 10.0),
                    ([3, 0, 0, 0], [1.0, 0.0, 0.0, 0.0]),
                )
            })
            .collect();
        let cut = Cut { at: Vec3::Y * 5.0, up: Vec3::Y, half_width: 2.0 };
        let path = Path::around(&near, &cut, Vec3::Z, 0.5);
        assert!((path.length - 78.7).abs() < 1.0, "{}", path.length);
        let start = path.frame(0.0);
        assert!(start.at.distance(Vec3::new(0.0, 5.0, 10.5)) < 0.3, "{}", start.at);
        // At the front, the strap goes to the left side of the body.
        assert!((start.turn * Vec3::X).x > 0.99);
        assert!((start.turn * Vec3::Y).z > 0.99);
        assert!((start.turn * Vec3::NEG_Z).y > 0.99);
        let end = path.frame(path.length - 1.0).at;
        assert!(end.x < -0.8 && end.z > 10.0, "{end}");
        assert_eq!(start.joints.0[0], 3);
    }
}
