//! Waxed linen thread.

use std::f32::consts::{PI, TAU};

use bevy::prelude::*;
use leather_core::Point;
use leather_core::ecs::to_world;

use crate::form::Form;
use crate::piece_mesh::Builder;

const STRANDS: usize = 3;
/// Three strands with this radius make a thread of 0.6 mm.
const STRAND_MM: f32 = 0.155;
/// One full turn of the strands.
const PITCH_MM: f32 = 2.6;
const DEPTH_MM: f32 = 1.2;
const STEPS: usize = 56;
const SIDES: usize = 8;

/// The middle of the thread, in mm. y = 0 is the top of the leather. `u` is 0 to 1.
fn middle(a: Vec2, b: Vec2, tension: f32, u: f32) -> Vec3 {
    let loose = (1.0 - tension).clamp(0.0, 1.0);
    let high = 0.17 - 0.08 * (tension - 1.0).max(0.0) + 0.85 * loose;
    let arch = (PI * u).sin().max(0.0);
    let height = -DEPTH_MM + (high + DEPTH_MM) * arch.powf(0.34 + 0.15 * loose);
    let along = (1.0 - (PI * u).cos()) / 2.0;
    let side = (b - a).normalize_or(Vec2::X).perp() * loose * 0.45 * arch * (1.0 - 0.6 * along);
    let p = a.lerp(b, along) + side;
    Vec3::new(p.x, height, p.y)
}

/// A stitch from hole to hole. Its ends are inside the holes. Height 0 is the top of the leather.
pub fn stitch_mesh(a: Point, b: Point, tension: f32) -> Mesh {
    stitch(a, b, tension).build()
}

/// The same on a piece that is not flat.
pub fn bent_stitch_mesh(a: Point, b: Point, tension: f32, form: &Form, thickness_mm: f32) -> Mesh {
    let mut mesh = stitch(a, b, tension);
    mesh.shape(form, thickness_mm, false);
    mesh.build()
}

/// How many parts a thread has.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Detail {
    along: usize,
    around: usize,
    strands: usize,
}

const FINE: Detail = Detail { along: STEPS, around: SIDES, strands: STRANDS };
/// For an item that the camera does not see from near.
pub(crate) const COARSE: Detail = Detail { along: 20, around: 5, strands: STRANDS };
/// For a large item on the shelf. The thread is one or two pixels wide there.
pub(crate) const FAR: Detail = Detail { along: 8, around: 4, strands: 1 };

/// All stitches of a finished piece in one mesh. Each stitch has its two ends and its tension.
pub(crate) fn stitches_mesh(
    stitches: impl IntoIterator<Item = ([Point; 2], f32)>,
    form: Option<&Form>,
    thickness_mm: f32,
    detail: Detail,
) -> Mesh {
    let mut mesh = Builder::default();
    for ([a, b], tension) in stitches {
        add_stitch(&mut mesh, a, b, tension, detail);
    }
    if let Some(form) = form {
        mesh.shape(form, thickness_mm, false);
    }
    mesh.build()
}

fn stitch(a: Point, b: Point, tension: f32) -> Builder {
    let mut mesh = Builder::default();
    add_stitch(&mut mesh, a, b, tension, FINE);
    mesh
}

fn add_stitch(mesh: &mut Builder, a: Point, b: Point, tension: f32, detail: Detail) {
    let Detail { along: steps, around: sides, strands } = detail;
    // One strand is as thick as the full thread.
    let (radius, away) = if strands == 1 { (0.3, 0.0) } else { (STRAND_MM * 1.04, STRAND_MM) };
    let (a, b) = (Vec2::new(a.x, a.y), Vec2::new(b.x, b.y));
    // Piece space to a right-handed space: y is up, piece +y is -z.
    let world = |p: Vec3| Vec3::new(p.x, p.y, -p.z);
    let points: Vec<Vec3> =
        (0..=steps).map(|i| world(middle(a, b, tension, i as f32 / steps as f32))).collect();
    let flat = world(Vec3::new(b.x - a.x, 0.0, b.y - a.y)).normalize_or(Vec3::X);
    let side = Vec3::Y.cross(flat);
    for strand in 0..strands {
        let phase = strand as f32 / strands as f32 * TAU + a.x * 0.7;
        let mut length = 0.0;
        // The strand's own path. Its direction gives the normals.
        let mut path = Vec::with_capacity(points.len());
        for (i, p) in points.iter().enumerate() {
            if i > 0 {
                length += p.distance(points[i - 1]);
            }
            let ahead =
                (points[(i + 1).min(steps)] - points[i.saturating_sub(1)]).normalize_or(flat);
            let up = side.cross(ahead) * -1.0;
            let turn = phase + length / PITCH_MM * TAU;
            path.push((*p + (side * turn.cos() + up * turn.sin()) * away, length));
        }
        let first = mesh.len();
        for (i, (p, along)) in path.iter().enumerate() {
            let ahead =
                (path[(i + 1).min(steps)].0 - path[i.saturating_sub(1)].0).normalize_or(flat);
            let x = (side - ahead * side.dot(ahead)).normalize_or(side);
            let y = ahead.cross(x);
            for s in 0..=sides {
                let turn = s as f32 / sides as f32;
                let normal = x * (turn * TAU).cos() + y * (turn * TAU).sin();
                let at = *p + normal * radius;
                // The thread is dark where it goes into the hole.
                let light = ((at.y + 0.35) / 0.45).clamp(0.0, 1.0);
                mesh.add(at * leather_core::ecs::MM_TO_WORLD, normal, [turn, *along], [light, 0.0]);
            }
        }
        let row = sides as u32 + 1;
        for i in 0..steps as u32 {
            for s in 0..sides as u32 {
                let k = first + i * row + s;
                mesh.quad(k, k + 1, k + row + 1, k + row);
            }
        }
    }
}

/// Where the thread leaves a slit: near one end of it.
pub fn slit_end(at: Point, angle_rad: f32, offset_mm: f32) -> Point {
    Point { x: at.x + angle_rad.cos() * offset_mm, y: at.y + angle_rad.sin() * offset_mm }
}

/// The position of a stitch entity.
pub fn stitch_place(thickness_mm: f32) -> Transform {
    Transform::from_translation(to_world(Point { x: 0.0, y: 0.0 }, thickness_mm))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn points(tension: f32) -> Vec<[f32; 3]> {
        let mesh = stitch_mesh(Point { x: 0.0, y: 0.0 }, Point { x: 4.0, y: 0.0 }, tension);
        mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap().to_vec()
    }

    #[test]
    fn both_ends_are_below_the_top() {
        for tension in [0.0, 1.0, 1.5] {
            let points = points(tension);
            assert!(points.iter().flatten().all(|v| v.is_finite()));
            for strand in points.chunks(points.len() / STRANDS) {
                let ends = strand[..=SIDES].iter().chain(&strand[strand.len() - SIDES - 1..]);
                assert!(ends.into_iter().all(|p| p[1] < 0.0));
            }
        }
    }

    #[test]
    fn a_loose_stitch_lies_higher() {
        let top = |tension| points(tension).iter().fold(f32::MIN, |high, p| high.max(p[1]));
        assert!(top(0.4) > top(1.0) + 0.02);
        assert!(top(1.0) > top(1.5));
    }

    #[test]
    fn the_faces_look_out() {
        let mesh = stitch_mesh(Point { x: 0.0, y: 0.0 }, Point { x: 4.0, y: 0.0 }, 1.0);
        let p = points(1.0);
        let n = mesh.attribute(Mesh::ATTRIBUTE_NORMAL).unwrap().as_float3().unwrap();
        let i: Vec<usize> = mesh.indices().unwrap().iter().collect();
        let good = i.chunks(3).filter(|t| {
            let [a, b, c] = [p[t[0]], p[t[1]], p[t[2]]].map(Vec3::from_array);
            (b - a).cross(c - a).dot(Vec3::from_array(n[t[0]])) > 0.0
        });
        assert!(good.count() * 100 > i.len() / 3 * 98);
    }

    #[test]
    fn a_far_stitch_has_the_same_size_and_few_points() {
        let ends = [Point { x: 0.0, y: 0.0 }, Point { x: 4.0, y: 0.0 }];
        let [near, far] = [COARSE, FAR].map(|detail| {
            let mesh = stitches_mesh([(ends, 1.0)], None, 2.0, detail);
            let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
            (points.len(), points.iter().fold(f32::MIN, |high, p| high.max(p[1])))
        });
        assert!(far.0 * 8 <= near.0, "{near:?} {far:?}");
        assert!((far.1 - near.1).abs() < 0.01, "{near:?} {far:?}");
    }
}
