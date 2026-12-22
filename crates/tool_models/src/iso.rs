//! Makes a shape from a distance function: less than 0 is inside. Use it for soft and joined forms,
//! such as a sponge, a cast part or a bone folder. Sizes are in cm.

use bevy::math::{IVec3, Vec3};
use std::collections::HashMap;

use crate::shape::Shape;

/// The surface where `f` is 0, between the corners `low` and `high`, with cells of `cell` cm.
/// The surface must not touch the limits.
pub fn surface(low: Vec3, high: Vec3, cell: f32, f: impl Fn(Vec3) -> f32) -> Shape {
    let n = ((high - low) / cell).ceil().as_ivec3() + IVec3::ONE;
    let at = |i: IVec3| low + i.as_vec3() * cell;
    let index = |i: IVec3| (i.x + n.x * (i.y + n.y * i.z)) as usize;
    let mut value = vec![0.0f32; (n.x * n.y * n.z) as usize];
    for z in 0..n.z {
        for y in 0..n.y {
            for x in 0..n.x {
                let i = IVec3::new(x, y, z);
                value[index(i)] = f(at(i));
            }
        }
    }
    let corners: [IVec3; 8] = std::array::from_fn(|k| {
        let k = k as i32;
        IVec3::new(k & 1, (k >> 1) & 1, k >> 2)
    });
    const EDGES: [(usize, usize); 12] = [
        (0, 1),
        (2, 3),
        (4, 5),
        (6, 7),
        (0, 2),
        (1, 3),
        (4, 6),
        (5, 7),
        (0, 4),
        (1, 5),
        (2, 6),
        (3, 7),
    ];
    let mut points = Vec::new();
    let mut point_of: HashMap<usize, u32> = HashMap::new();
    for z in 0..n.z - 1 {
        for y in 0..n.y - 1 {
            for x in 0..n.x - 1 {
                let i = IVec3::new(x, y, z);
                let v = corners.map(|c| value[index(i + c)]);
                let inside = v.iter().filter(|v| **v < 0.0).count();
                if inside == 0 || inside == 8 {
                    continue;
                }
                let (mut sum, mut count) = (Vec3::ZERO, 0.0);
                for (a, b) in EDGES {
                    if (v[a] < 0.0) != (v[b] < 0.0) {
                        let t = v[a] / (v[a] - v[b]);
                        sum += corners[a].as_vec3().lerp(corners[b].as_vec3(), t);
                        count += 1.0;
                    }
                }
                point_of.insert(index(i), points.len() as u32);
                points.push(at(i) + sum / count * cell);
            }
        }
    }
    let mut triangles = Vec::new();
    let axes = [IVec3::X, IVec3::Y, IVec3::Z];
    for z in 0..n.z - 1 {
        for y in 0..n.y - 1 {
            for x in 0..n.x - 1 {
                let i = IVec3::new(x, y, z);
                let here = value[index(i)] < 0.0;
                for k in 0..3 {
                    let (a, b, c) = (axes[k], axes[(k + 1) % 3], axes[(k + 2) % 3]);
                    if i.dot(b) == 0 || i.dot(c) == 0 || here == (value[index(i + a)] < 0.0) {
                        continue;
                    }
                    let q = [i - b - c, i - c, i, i - b].map(|j| point_of[&index(j)]);
                    let q = if here { q } else { [q[3], q[2], q[1], q[0]] };
                    triangles.extend([[q[0], q[1], q[2]], [q[0], q[2], q[3]]]);
                }
            }
        }
    }
    Shape::from_triangles(&points, triangles)
}

/// Joins two distances with a soft fillet of about `k` cm.
pub fn soft_min(a: f32, b: f32, k: f32) -> f32 {
    let h = (k - (a - b).abs()).max(0.0) / k;
    a.min(b) - h * h * k * 0.25
}

/// Cuts the second shape out of the first with a soft edge: `soft_cut(body, tool, k)`.
pub fn soft_cut(body: f32, cut: f32, k: f32) -> f32 {
    -soft_min(-body, cut, k)
}

/// The distance to a box around the origin with round edges.
pub fn box_distance(p: Vec3, half: Vec3, round: f32) -> f32 {
    let q = p.abs() - half + round;
    q.max(Vec3::ZERO).length() + q.max_element().min(0.0) - round
}

/// The distance to a line from `a` to `b` with a radius.
pub fn line_distance(p: Vec3, a: Vec3, b: Vec3, radius: f32) -> f32 {
    let (pa, ba) = (p - a, b - a);
    (pa - ba * (pa.dot(ba) / ba.length_squared()).clamp(0.0, 1.0)).length() - radius
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::PI;

    #[test]
    fn a_ball_has_the_correct_volume_and_points_outward() {
        let s = surface(Vec3::splat(-1.2), Vec3::splat(1.2), 0.06, |p| p.length() - 1.0);
        assert!((s.volume() - 4.0 / 3.0 * PI).abs() < 0.05, "{}", s.volume());
    }

    #[test]
    fn a_cut_removes_material() {
        let body = |p: Vec3| box_distance(p, Vec3::splat(0.8), 0.1);
        let whole = surface(Vec3::splat(-1.0), Vec3::splat(1.0), 0.05, body).volume();
        let cut = surface(Vec3::splat(-1.0), Vec3::splat(1.0), 0.05, |p| {
            soft_cut(body(p), p.truncate().length() - 0.3, 0.05)
        })
        .volume();
        assert!(cut < whole - 0.3);
    }
}
