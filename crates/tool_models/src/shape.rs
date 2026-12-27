//! Builds solid shapes from code. All sizes are in cm.
//!
//! `Shape` holds plain triangles. `finish` joins them, finds the normals and marks the worn edges.
//! Closed shapes turn their faces outward automatically.

use std::f32::consts::{PI, TAU};

use bevy::asset::RenderAssetUsages;
use bevy::math::{Quat, Vec2, Vec3};
use bevy::mesh::{Indices, Mesh, PrimitiveTopology};
use bevy::platform::collections::HashMap;
use bevy::transform::components::Transform;

use crate::noise::Rng;
use crate::outline::{Outline, area, triangulate};

/// What the surface shader knows about a point. Each value is from 0.0 to 1.0.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mark {
    /// A sharp outer edge. Steel gets bright here, paint and varnish go away.
    /// `finish` finds it. A value here adds to it.
    pub wear: f32,
    /// A deep place. Dirt stays here. `finish` finds it. A value here adds to it.
    pub dirt: f32,
    /// A free value for the surface, such as glue on a brush or ink on a face.
    pub mask: f32,
    /// A random number for a separate thing, such as one hair.
    pub id: f32,
}

#[derive(Clone, Copy, Debug, Default)]
struct Corner {
    at: Vec3,
    uv: Vec2,
    mark: Mark,
    /// Only thin round things have it. All others get a normal from `finish`.
    normal: Option<Vec3>,
}

/// A set of triangles.
#[derive(Clone, Debug, Default)]
pub struct Shape {
    corners: Vec<Corner>,
    triangles: Vec<[u32; 3]>,
}

/// A shape that is ready to draw.
#[derive(Clone, Debug, Default)]
pub struct Finished {
    pub positions: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub uvs: Vec<Vec2>,
    pub marks: Vec<Mark>,
    pub triangles: Vec<[u32; 3]>,
}

// ---------------------------------------------------------------- change and join

impl Shape {
    pub fn is_empty(&self) -> bool {
        self.triangles.is_empty()
    }

    pub fn triangle_count(&self) -> usize {
        self.triangles.len()
    }

    /// Adds another shape. The two do not have to touch.
    pub fn add(&mut self, other: Shape) -> &mut Self {
        let start = self.corners.len() as u32;
        self.corners.extend(other.corners);
        self.triangles.extend(other.triangles.iter().map(|t| t.map(|i| i + start)));
        self
    }

    pub fn and(mut self, other: Shape) -> Self {
        self.add(other);
        self
    }

    pub fn join(shapes: impl IntoIterator<Item = Shape>) -> Self {
        shapes.into_iter().fold(Self::default(), Shape::and)
    }

    pub fn moved(self, x: f32, y: f32, z: f32) -> Self {
        self.placed(Transform::from_xyz(x, y, z))
    }

    pub fn turned(self, rotation: Quat) -> Self {
        self.placed(Transform::from_rotation(rotation))
    }

    pub fn turned_x(self, degrees: f32) -> Self {
        self.turned(Quat::from_rotation_x(degrees.to_radians()))
    }

    pub fn turned_y(self, degrees: f32) -> Self {
        self.turned(Quat::from_rotation_y(degrees.to_radians()))
    }

    pub fn turned_z(self, degrees: f32) -> Self {
        self.turned(Quat::from_rotation_z(degrees.to_radians()))
    }

    /// Moves, turns and scales. A negative scale makes a mirror image.
    pub fn placed(mut self, t: Transform) -> Self {
        for c in &mut self.corners {
            c.at = t.transform_point(c.at);
            c.normal = c.normal.map(|n| (t.rotation * (n / t.scale)).normalize_or(Vec3::Y));
        }
        if t.scale.x * t.scale.y * t.scale.z < 0.0 {
            self.flip();
        }
        self
    }

    /// Moves each point with a function. Use it for bends, dents and hand-made unevenness.
    pub fn bent(mut self, f: impl Fn(Vec3) -> Vec3) -> Self {
        for c in &mut self.corners {
            if let Some(n) = c.normal {
                // The normal of a thin thing follows two nearby points on its surface.
                let a = n.any_orthonormal_vector();
                let b = n.cross(a);
                let (o, e) = (f(c.at), 1e-3);
                let turned = (f(c.at + a * e) - o).cross(f(c.at + b * e) - o);
                c.normal = Some(turned.normalize_or(n));
            }
            c.at = f(c.at);
        }
        self
    }

    /// Sets the marks. The function gets the position and the old mark.
    pub fn marked(mut self, f: impl Fn(Vec3, Mark) -> Mark) -> Self {
        for c in &mut self.corners {
            c.mark = f(c.at, c.mark);
        }
        self
    }

    pub fn masked(self, mask: f32) -> Self {
        self.marked(|_, m| Mark { mask, ..m })
    }

    pub fn with_id(self, id: f32) -> Self {
        self.marked(|_, m| Mark { id, ..m })
    }

    fn flip(&mut self) {
        for t in &mut self.triangles {
            t.swap(1, 2);
        }
    }

    /// Turns the faces of a closed shape outward.
    fn outward(mut self) -> Self {
        if self.volume() < 0.0 {
            self.flip();
        }
        self
    }

    /// The volume in cubic cm. It is correct only for a closed shape.
    pub fn volume(&self) -> f32 {
        let at = |i: u32| self.corners[i as usize].at;
        self.triangles.iter().map(|&[a, b, c]| at(a).dot(at(b).cross(at(c)))).sum::<f32>() / 6.0
    }

    /// The lowest and the highest corner.
    pub fn bounds(&self) -> (Vec3, Vec3) {
        self.corners
            .iter()
            .fold((Vec3::MAX, Vec3::MIN), |(low, high), c| (low.min(c.at), high.max(c.at)))
    }

    fn point(&mut self, at: Vec3, uv: Vec2) -> u32 {
        self.corners.push(Corner { at, uv, ..Default::default() });
        self.corners.len() as u32 - 1
    }

    fn quad(&mut self, a: u32, b: u32, c: u32, d: u32) {
        // Cut the four corners along the shorter line. This gives better light on bent faces.
        let at = |i: u32| self.corners[i as usize].at;
        if at(a).distance_squared(at(c)) <= at(b).distance_squared(at(d)) {
            self.triangles.extend([[a, b, c], [a, c, d]]);
        } else {
            self.triangles.extend([[a, b, d], [b, c, d]]);
        }
    }
}

// ---------------------------------------------------------------- make shapes

impl Shape {
    /// An open or closed surface from raw triangles. The faces must already point outward.
    pub fn from_triangles(points: &[Vec3], triangles: Vec<[u32; 3]>) -> Self {
        let corners = points.iter().map(|&at| Corner { at, ..Default::default() }).collect();
        Self { corners, triangles }
    }

    /// A skin over closed rings. Each ring needs the same number of points.
    /// This makes blades, handles and all other long things. Both ends get a flat cap.
    pub fn loft(rings: &[Vec<Vec3>]) -> Self {
        let mut s = Self::skin(rings);
        for (ring, first) in [(&rings[0], true), (&rings[rings.len() - 1], false)] {
            let centre = ring.iter().sum::<Vec3>() / ring.len() as f32;
            if ring.iter().all(|p| p.distance_squared(centre) < 1e-10) {
                continue;
            }
            let start = s.corners.len() as u32;
            let n = ring.len() as u32;
            for p in ring {
                s.point(*p, Vec2::ZERO);
            }
            let middle = s.point(centre, Vec2::ZERO);
            for i in 0..n {
                let (a, b) = (start + i, start + (i + 1) % n);
                s.triangles.push(if first { [b, a, middle] } else { [a, b, middle] });
            }
        }
        s.outward()
    }

    /// The same as `loft`, but the ends stay open. Then the first ring decides the outward side.
    pub fn skin(rings: &[Vec<Vec3>]) -> Self {
        let mut s = Self::default();
        let n = rings[0].len();
        let mut along = 0.0;
        for (r, ring) in rings.iter().enumerate() {
            assert_eq!(ring.len(), n, "each ring needs the same number of points");
            if r > 0 {
                along += ring[0].distance(rings[r - 1][0]);
            }
            let mut around = 0.0;
            for i in 0..=n {
                if i > 0 {
                    around += ring[i % n].distance(ring[i - 1]);
                }
                s.point(ring[i % n], Vec2::new(along, around));
            }
        }
        let row = n as u32 + 1;
        for r in 0..rings.len() as u32 - 1 {
            for i in 0..n as u32 {
                let a = r * row + i;
                s.quad(a, a + 1, a + 1 + row, a + row);
            }
        }
        s
    }

    /// Joins the last ring to the first, for rings, frames and hollow tubes.
    pub fn closed_loft(rings: &[Vec<Vec3>]) -> Self {
        let mut all = rings.to_vec();
        all.push(rings[0].clone());
        Self::skin(&all).outward()
    }

    /// Turns a profile around the Y axis, as on a lathe. Each point is (radius, height).
    /// A profile that starts and ends at radius 0 is solid. Any other profile must be closed:
    /// then it makes a hollow body.
    pub fn lathe(profile: &[Vec2], sides: usize) -> Self {
        Self::lathe_with(profile, sides, |_, _| 0.0)
    }

    /// The same, and `more(angle, height)` adds to the radius. Use it for flutes and grip cuts.
    pub fn lathe_with(profile: &[Vec2], sides: usize, more: impl Fn(f32, f32) -> f32) -> Self {
        let ring = |p: &Vec2| -> Vec<Vec3> {
            (0..sides)
                .map(|i| {
                    let angle = TAU * i as f32 / sides as f32;
                    let r = if p.x <= 1e-6 { 0.0 } else { p.x + more(angle, p.y) };
                    Vec3::new(r * angle.cos(), p.y, r * angle.sin())
                })
                .collect()
        };
        let rings: Vec<_> = profile.iter().map(ring).collect();
        let (first, last) = (profile[0], profile[profile.len() - 1]);
        if first.x <= 1e-6 && last.x <= 1e-6 {
            Self::skin(&rings).outward()
        } else {
            Self::closed_loft(&rings)
        }
    }

    /// Gives a flat outline a thickness. The outline is in the x-y plane, and z goes from 0 to
    /// `depth`. All edges, also around holes, get a round of `bevel`.
    pub fn extrude(outline: &Outline, depth: f32, bevel: f32) -> Self {
        Self::extrude_steps(outline, depth, bevel, 3)
    }

    pub fn extrude_steps(outline: &Outline, depth: f32, bevel: f32, steps: usize) -> Self {
        let bevel = bevel.min(depth * 0.499);
        // (distance inward, height) from the bottom to the top.
        let mut levels = Vec::new();
        if bevel <= 0.0 {
            levels.extend([(0.0, 0.0), (0.0, depth)]);
        } else {
            for i in 0..=steps {
                let a = PI / 2.0 * i as f32 / steps as f32;
                levels.push((bevel * (1.0 - a.sin()), bevel * (1.0 - a.cos())));
            }
            for i in (0..=steps).rev() {
                let (inward, z) = levels[i];
                levels.push((inward, depth - z));
            }
        }
        Self::extrude_levels(outline, &levels)
    }

    /// The general form: each level is (distance inward, height). Use it for steps and wide chamfers.
    pub fn extrude_levels(outline: &Outline, levels: &[(f32, f32)]) -> Self {
        let mut s = Self::default();
        let mut outer = clean(&outline.outer);
        if area(&outer) < 0.0 {
            outer.reverse();
        }
        let mut holes: Vec<_> = outline.holes.iter().map(|h| clean(h)).collect();
        for h in &mut holes {
            if area(h) > 0.0 {
                h.reverse();
            }
        }
        for ring in std::iter::once(&outer).chain(&holes) {
            let rings: Vec<Vec<Vec3>> = levels
                .iter()
                .map(|&(inward, z)| inset(ring, inward).iter().map(|p| p.extend(z)).collect())
                .collect();
            s.add(Self::skin(&rings));
        }
        for (level, up) in [(levels[levels.len() - 1], true), (levels[0], false)] {
            let o = inset(&outer, level.0);
            let hs: Vec<_> = holes.iter().map(|h| inset(h, level.0)).collect();
            let mut cap = Self::default();
            for p in o.iter().chain(hs.iter().flatten()) {
                cap.point(p.extend(level.1), *p);
            }
            cap.triangles = triangulate(&o, &hs);
            if !up {
                cap.flip();
            }
            s.add(cap);
        }
        s
    }

    /// A box around the origin with round edges.
    pub fn block(size: Vec3, round: f32) -> Self {
        let steps = 4;
        let round = round.min(size.min_element() * 0.499);
        let h = size / 2.0;
        let mut rings = Vec::new();
        for (sign, order) in [(-1.0, false), (1.0, true)] {
            for i in 0..=steps {
                let k = if order { i } else { steps - i };
                let a = PI / 2.0 * k as f32 / steps as f32;
                let (r, y) = (round * a.cos(), h.y - round + round * a.sin());
                let ring = (0..4 * (steps + 1)).map(|j| {
                    let quarter = j / (steps + 1);
                    let b = PI / 2.0 * (quarter as f32 + (j % (steps + 1)) as f32 / steps as f32);
                    let sx = if quarter == 0 || quarter == 3 { 1.0 } else { -1.0 };
                    let sz = if quarter < 2 { 1.0 } else { -1.0 };
                    let corner = Vec2::new(sx * (h.x - round), sz * (h.z - round));
                    let p = corner + Vec2::from_angle(b) * r.max(1e-4);
                    Vec3::new(p.x, sign * y, p.y)
                });
                rings.push(ring.collect());
            }
        }
        Self::loft(&rings)
    }

    /// A ball, or an egg with three different half sizes.
    pub fn ball(half: Vec3, sides: usize) -> Self {
        let profile: Vec<Vec2> = (0..=sides / 2)
            .map(|i| {
                let a = PI * i as f32 / (sides / 2) as f32;
                Vec2::new(a.sin().max(0.0), -a.cos())
            })
            .map(|p| if p.x < 1e-5 { Vec2::new(0.0, p.y) } else { p })
            .collect();
        Self::lathe(&profile, sides).placed(Transform::from_scale(half))
    }

    /// A round bar through all points. `radius(t)` gives the radius, with t from 0 to 1.
    pub fn tube(path: &[Vec3], sides: usize, radius: impl Fn(f32) -> f32) -> Self {
        Self::bar(path, |t| {
            let r = radius(t);
            (0..sides).map(|i| Vec2::from_angle(TAU * i as f32 / sides as f32) * r).collect()
        })
    }

    /// Moves a section along a path. `section(t)` gives the outline around the path.
    /// The section's x side starts near the direction in `frames`.
    pub fn bar(path: &[Vec3], section: impl Fn(f32) -> Vec<Vec2>) -> Self {
        let last = (path.len() - 1) as f32;
        let rings: Vec<Vec<Vec3>> = frames(path)
            .iter()
            .enumerate()
            .map(|(i, (at, x, y))| {
                section(i as f32 / last).iter().map(|p| *at + *x * p.x + *y * p.y).collect()
            })
            .collect();
        Self::loft(&rings)
    }

    /// One hair, bristle or fibre. It has few triangles, because a tool has thousands of them.
    /// `id` gives each hair its own colour. The uv x goes from 0 at the root to 1 at the tip.
    pub fn hair(path: &[Vec3], sides: usize, root: f32, tip: f32, id: f32) -> Self {
        let mut s = Self::default();
        let last = path.len() - 1;
        for (i, (at, x, y)) in frames(path).iter().enumerate() {
            let t = i as f32 / last as f32;
            let r = root + (tip - root) * t;
            for k in 0..sides {
                let around = TAU * k as f32 / sides as f32;
                let n = *x * around.cos() + *y * around.sin();
                s.corners.push(Corner {
                    at: *at + n * r,
                    uv: Vec2::new(t, k as f32 / sides as f32),
                    mark: Mark { id, ..Default::default() },
                    normal: Some(n),
                });
            }
        }
        let n = sides as u32;
        for i in 0..last as u32 {
            for k in 0..n {
                let (a, b) = (i * n + k, i * n + (k + 1) % n);
                s.triangles.extend([[a, b, b + n], [a, b + n, a + n]]);
            }
        }
        for k in 1..n - 1 {
            s.triangles.push([0, k + 1, k]);
            s.triangles.push([last as u32 * n, last as u32 * n + k, last as u32 * n + k + 1]);
        }
        s
    }

    /// Twisted thread along a path: `strands` round strands, one full turn in each `pitch` cm.
    /// Each strand gets its own id. The path is cut into short parts automatically.
    pub fn rope(path: &[Vec3], radius: f32, strands: usize, pitch: f32, sides: usize) -> Self {
        let fine = even_path(path, pitch / 10.0);
        let mut along = vec![0.0f32];
        for pair in fine.windows(2) {
            along.push(along[along.len() - 1] + pair[0].distance(pair[1]));
        }
        let frames = frames(&fine);
        // The strands touch each other and the outer circle.
        let part = (PI / strands as f32).sin();
        let strand = if strands == 1 { radius } else { radius * part / (1.0 + part) };
        let out = if strands == 1 { 0.0 } else { radius - strand };
        Self::join((0..strands).map(|k| {
            let points: Vec<Vec3> = frames
                .iter()
                .zip(&along)
                .map(|((at, x, y), d)| {
                    let a = TAU * (d / pitch + k as f32 / strands as f32);
                    *at + (*x * a.cos() + *y * a.sin()) * out
                })
                .collect();
            Self::hair(&points, sides, strand * 1.12, strand * 1.12, k as f32 / strands as f32)
        }))
    }

    /// A surface from a function of two values from 0 to 1. The surface is open.
    pub fn grid(nu: usize, nv: usize, f: impl Fn(f32, f32) -> Vec3) -> Self {
        let mut s = Self::default();
        for i in 0..=nu {
            for j in 0..=nv {
                let (u, v) = (i as f32 / nu as f32, j as f32 / nv as f32);
                s.point(f(u, v), Vec2::new(u, v));
            }
        }
        let row = nv as u32 + 1;
        for i in 0..nu as u32 {
            for j in 0..nv as u32 {
                let a = i * row + j;
                s.quad(a, a + row, a + row + 1, a + 1);
            }
        }
        s
    }

    /// An outside screw thread around the Y axis, from height 0 to `length`, with closed ends.
    pub fn screw(radius: f32, depth: f32, pitch: f32, length: f32, sides: usize) -> Self {
        let rows = (length / pitch * 8.0).ceil() as usize;
        let ring = |j: usize| -> Vec<Vec3> {
            let y = length * j as f32 / rows as f32;
            // The thread gets less deep at both ends.
            let end = (y.min(length - y) / (pitch * 0.7)).clamp(0.0, 1.0);
            (0..sides)
                .map(|i| {
                    let a = TAU * i as f32 / sides as f32;
                    let phase = (y / pitch - a / TAU).rem_euclid(1.0);
                    let wave = ((phase * 2.0 - 1.0).abs() * 1.4 - 0.2).clamp(0.0, 1.0);
                    let r = radius - depth * (1.0 - (1.0 - wave) * end);
                    Vec3::new(r * a.cos(), y, r * a.sin())
                })
                .collect()
        };
        Self::loft(&(0..=rows).map(ring).collect::<Vec<_>>())
    }
}

/// Moves each point of a loop to its left side, which is inward for a counter-clockwise loop.
pub fn inset(ring: &[Vec2], distance: f32) -> Vec<Vec2> {
    if distance == 0.0 {
        return ring.to_vec();
    }
    let n = ring.len();
    (0..n)
        .map(|i| {
            let (a, p, b) = (ring[(i + n - 1) % n], ring[i], ring[(i + 1) % n]);
            let (d0, d1) = ((p - a).normalize_or_zero(), (b - p).normalize_or_zero());
            let m = (d0.perp() + d1.perp()).normalize_or(d1.perp());
            p + m * (distance / m.dot(d1.perp()).max(0.35))
        })
        .collect()
}

/// Removes points that are at the same place as the one before.
fn clean(ring: &[Vec2]) -> Vec<Vec2> {
    let mut out: Vec<Vec2> = Vec::new();
    for p in ring {
        if out.last().is_none_or(|l| l.distance_squared(*p) > 1e-10) {
            out.push(*p);
        }
    }
    while out.len() > 1 && out[0].distance_squared(out[out.len() - 1]) <= 1e-10 {
        out.pop();
    }
    out
}

/// At each point of a path: the place and two directions across the path, without sudden turns.
pub fn frames(path: &[Vec3]) -> Vec<(Vec3, Vec3, Vec3)> {
    let last = path.len() - 1;
    let way =
        |i: usize| (path[(i + 1).min(last)] - path[i.saturating_sub(1)]).normalize_or(Vec3::Y);
    let first = way(0);
    // Prefer world directions, so a section has a known side.
    let mut x = if first.y.abs() > 0.9 { Vec3::X } else { Vec3::Y.cross(first) };
    x = (x - first * x.dot(first)).normalize();
    (0..=last)
        .map(|i| {
            let d = way(i);
            x = (x - d * x.dot(d)).normalize_or(d.any_orthonormal_vector());
            (path[i], x, d.cross(x))
        })
        .collect()
}

/// The same path with points at an even distance of about `step`.
pub fn even_path(path: &[Vec3], step: f32) -> Vec<Vec3> {
    let total: f32 = path.windows(2).map(|w| w[0].distance(w[1])).sum();
    let count = (total / step).ceil().max(1.0) as usize;
    let mut out = Vec::with_capacity(count + 1);
    let (mut part, mut before) = (0, 0.0);
    for i in 0..=count {
        let want = total * i as f32 / count as f32;
        loop {
            let len = path[part].distance(path[part + 1]);
            if want <= before + len || part + 2 >= path.len() {
                let t = if len > 0.0 { ((want - before) / len).clamp(0.0, 1.0) } else { 0.0 };
                out.push(path[part].lerp(path[part + 1], t));
                break;
            }
            before += len;
            part += 1;
        }
    }
    out
}

/// A soft curve through all points.
pub fn smooth_path(points: &[Vec3], steps: usize) -> Vec<Vec3> {
    let last = points.len() as isize - 1;
    let get = |i: isize| points[i.clamp(0, last) as usize];
    let mut out = Vec::new();
    for i in 0..last {
        let (a, b, c, d) = (get(i - 1), get(i), get(i + 1), get(i + 2));
        for s in 0..steps {
            let t = s as f32 / steps as f32;
            out.push(
                0.5 * (2.0 * b
                    + (c - a) * t
                    + (2.0 * a - 5.0 * b + 4.0 * c - d) * t * t
                    + (3.0 * b - a - 3.0 * c + d) * t * t * t),
            );
        }
    }
    out.push(points[last as usize]);
    out
}

/// A spiral around the Y axis, for springs and wound thread.
pub fn spiral(radius: impl Fn(f32) -> f32, turns: f32, length: f32, per_turn: usize) -> Vec<Vec3> {
    let count = (turns * per_turn as f32).ceil() as usize;
    (0..=count)
        .map(|i| {
            let t = i as f32 / count as f32;
            let a = TAU * turns * t;
            Vec3::new(radius(t) * a.cos(), length * t, radius(t) * a.sin())
        })
        .collect()
}

// ---------------------------------------------------------------- finish

/// Faces that meet at less than this angle look like one smooth surface.
const SMOOTH_DEGREES: f32 = 38.0;
/// Faces wider than this do not get worn edges. The narrow bevel next to them gets it.
const WIDE_CM: f32 = 0.16;
/// Faces that meet at less than this angle are one region.
const REGION_DEGREES: f32 = 14.0;
/// A triangle that is thinner than this is only a line. It has no useful direction.
const THIN_CM: f32 = 2e-5;

/// Place, normal, marks and uv. Corners with the same key are one point.
type PointKey = (u32, [i16; 3], [u8; 4], [i32; 2]);

impl Shape {
    /// Joins the triangles, finds the normals and marks the worn edges and the deep places.
    pub fn finish(&self) -> Finished {
        let mut out = Finished::default();
        let (soft, hard): (Vec<[u32; 3]>, Vec<[u32; 3]>) = self
            .triangles
            .iter()
            .copied()
            .partition(|t| t.iter().all(|&i| self.corners[i as usize].normal.is_some()));

        // Points at the same place share light and wear.
        let mut places: HashMap<[i32; 3], u32> = HashMap::default();
        let place: Vec<u32> = self
            .corners
            .iter()
            .map(|c| {
                let key = (c.at * 20_000.0).round().as_ivec3().to_array();
                let next = places.len() as u32;
                *places.entry(key).or_insert(next)
            })
            .collect();
        let at = |i: u32| self.corners[i as usize].at;

        struct Face {
            normal: Vec3,
            weight: [f32; 3],
            area: f32,
        }
        let mut around: Vec<Vec<(u32, u8)>> = vec![Vec::new(); places.len()];
        let mut edges: HashMap<(u32, u32), Vec<u32>> = HashMap::default();
        let mut faces = Vec::with_capacity(hard.len());
        for (f, t) in hard.iter().enumerate() {
            let p = t.map(at);
            let cross = (p[1] - p[0]).cross(p[2] - p[0]);
            let double_area = cross.length();
            let longest = (0..3).map(|k| p[k].distance(p[(k + 1) % 3])).fold(0.0, f32::max);
            let width = if longest > 0.0 { double_area / longest } else { 0.0 };
            let angle = |k: usize| {
                let (a, b) = (p[(k + 1) % 3] - p[k], p[(k + 2) % 3] - p[k]);
                if a == Vec3::ZERO || b == Vec3::ZERO { 0.0 } else { a.angle_between(b) }
            };
            faces.push(Face {
                normal: cross / double_area.max(1e-20),
                // Large faces win. Then a flat face stays flat next to a round edge.
                weight: [0, 1, 2].map(|k| angle(k) * double_area),
                area: if width < THIN_CM { 0.0 } else { double_area / 2.0 },
            });
            if width < THIN_CM {
                continue;
            }
            for k in 0..3 {
                around[place[t[k] as usize] as usize].push((f as u32, k as u8));
                let (a, b) = (place[t[k] as usize], place[t[(k + 1) % 3] as usize]);
                edges.entry((a.min(b), a.max(b))).or_default().push(f as u32);
            }
        }

        // Faces that continue each other almost flat are one region. A narrow region is a bevel.
        let mut region: Vec<usize> = (0..faces.len()).collect();
        fn root(region: &mut [usize], mut f: usize) -> usize {
            while region[f] != f {
                region[f] = region[region[f]];
                f = region[f];
            }
            f
        }
        let flat = REGION_DEGREES.to_radians().cos();
        for touching in edges.values() {
            if let &[f, g] = touching.as_slice()
                && faces[f as usize].normal.dot(faces[g as usize].normal) > flat
            {
                let (f, g) = (root(&mut region, f as usize), root(&mut region, g as usize));
                region[f] = g;
            }
        }
        // Area and length of the border of each region.
        let mut size = vec![(0.0f32, 0.0f32); faces.len()];
        for (f, face) in faces.iter().enumerate() {
            size[root(&mut region, f)].0 += face.area;
        }
        let mut spot = vec![Vec3::ZERO; places.len()];
        for (c, &p) in self.corners.iter().zip(&place) {
            spot[p as usize] = c.at;
        }
        for (&(a, b), touching) in &edges {
            let mut roots: Vec<usize> =
                touching.iter().map(|&f| root(&mut region, f as usize)).collect();
            roots.dedup();
            if roots.len() > 1 || touching.len() == 1 {
                let length = spot[a as usize].distance(spot[b as usize]);
                roots.iter().for_each(|&r| size[r].1 += length);
            }
        }
        let narrow: Vec<f32> = (0..faces.len())
            .map(|f| {
                let (area, border) = size[root(&mut region, f)];
                let width = if border > 0.0 { 2.0 * area / border } else { f32::MAX };
                1.0 - ((width - WIDE_CM * 0.5) / (WIDE_CM * 0.5)).clamp(0.0, 1.0)
            })
            .collect();

        // How sharp each place is, outward and inward.
        let mut sharp = vec![(0.0f32, 0.0f32); places.len()];
        for (&(a, b), touching) in &edges {
            let &[f, g] = touching.as_slice() else { continue };
            let (f, g) = (f as usize, g as usize);
            let bend = faces[f].normal.dot(faces[g].normal).clamp(-1.0, 1.0).acos();
            let middle = |t: [u32; 3]| (at(t[0]) + at(t[1]) + at(t[2])) / 3.0;
            let outward = faces[f].normal.dot(middle(hard[g]) - middle(hard[f])) < 0.0;
            for i in [a, b] {
                let s = &mut sharp[i as usize];
                if outward { s.0 = s.0.max(bend) } else { s.1 = s.1.max(bend) }
            }
        }
        let amount = |bend: f32| {
            let t = ((bend.to_degrees() - 9.0) / 26.0).clamp(0.0, 1.0);
            t * t * (3.0 - 2.0 * t)
        };

        let limit = SMOOTH_DEGREES.to_radians().cos();
        let mut known: HashMap<PointKey, u32> = HashMap::default();
        for (f, t) in hard.iter().enumerate() {
            if faces[f].area == 0.0 {
                continue;
            }
            let triangle = t.map(|i| {
                let c = &self.corners[i as usize];
                let spot = place[i as usize];
                let normal = around[spot as usize]
                    .iter()
                    .filter(|(g, _)| faces[*g as usize].normal.dot(faces[f].normal) >= limit)
                    .map(|&(g, k)| faces[g as usize].normal * faces[g as usize].weight[k as usize])
                    .sum::<Vec3>()
                    .normalize_or(faces[f].normal);
                let (wear, dirt) = sharp[spot as usize];
                let mark = Mark {
                    wear: (c.mark.wear + amount(wear) * narrow[f]).min(1.0),
                    dirt: (c.mark.dirt + amount(dirt) * narrow[f]).min(1.0),
                    ..c.mark
                };
                let key = (
                    spot,
                    (normal * 2000.0).round().as_i16vec3().to_array(),
                    [mark.wear, mark.dirt, mark.mask, mark.id].map(|v| (v * 255.0) as u8),
                    (c.uv * 1000.0).round().as_ivec2().to_array(),
                );
                *known.entry(key).or_insert_with(|| out.push(c.at, normal, c.uv, mark))
            });
            out.triangles.push(triangle);
        }

        let mut soft_index: HashMap<u32, u32> = HashMap::default();
        for t in soft {
            let triangle = t.map(|i| {
                *soft_index.entry(i).or_insert_with(|| {
                    let c = &self.corners[i as usize];
                    out.push(c.at, c.normal.unwrap_or(Vec3::Y), c.uv, c.mark)
                })
            });
            out.triangles.push(triangle);
        }
        out
    }
}

impl Finished {
    fn push(&mut self, at: Vec3, normal: Vec3, uv: Vec2, mark: Mark) -> u32 {
        self.positions.push(at);
        self.normals.push(normal);
        self.uvs.push(uv);
        self.marks.push(mark);
        self.positions.len() as u32 - 1
    }

    /// Divides the triangles: first those that look up or are in a narrow gap of the top, then all
    /// others.
    pub(crate) fn split_up(&self) -> [Self; 2] {
        let mut halves = [Self::default(), Self::default()];
        let mut new: [HashMap<u32, u32>; 2] = Default::default();
        for triangle in &self.triangles {
            let up: f32 = triangle.iter().map(|&i| self.normals[i as usize].y).sum();
            // The top is at the height 0.
            let gap = -0.04..0.001;
            let in_gap = triangle.iter().all(|&i| gap.contains(&self.positions[i as usize].y));
            let half = usize::from(up < 0.7 * 3.0 && !in_gap);
            let moved = triangle.map(|i| {
                *new[half].entry(i).or_insert_with(|| {
                    let k = i as usize;
                    halves[half].push(
                        self.positions[k],
                        self.normals[k],
                        self.uvs[k],
                        self.marks[k],
                    )
                })
            });
            halves[half].triangles.push(moved);
        }
        halves
    }

    /// The marks go to the shader as the vertex colour.
    pub fn to_mesh(&self) -> Mesh {
        let marks: Vec<[f32; 4]> =
            self.marks.iter().map(|m| [m.wear, m.dirt, m.mask, m.id]).collect();
        let positions: Vec<[f32; 3]> = self.positions.iter().map(|p| p.to_array()).collect();
        let normals: Vec<[f32; 3]> = self.normals.iter().map(|n| n.to_array()).collect();
        let uvs: Vec<[f32; 2]> = self.uvs.iter().map(|u| u.to_array()).collect();
        // `leather_render` reads the shape again for the see-through tool.
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, marks)
            .with_inserted_indices(Indices::U32(self.triangles.iter().flatten().copied().collect()))
    }
}

/// Fills a shape with hairs. `place(rng)` gives the path of one hair.
pub fn hairs(
    count: usize,
    seed: u64,
    (root, tip): (f32, f32),
    sides: usize,
    mut place: impl FnMut(&mut Rng) -> Vec<Vec3>,
) -> Shape {
    let mut rng = Rng::new(seed);
    let mut all = Shape::default();
    for _ in 0..count {
        let path = place(&mut rng);
        let size = rng.range(0.8, 1.2);
        all.add(Shape::hair(&path, sides, root * size, tip * size, rng.unit()));
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::outline::{circle, rounded_rect};

    /// Each edge of a closed shape has one triangle on each side.
    fn is_closed(s: &Shape) -> bool {
        let key = |i: u32| (s.corners[i as usize].at * 20_000.0).round().as_ivec3().to_array();
        let mut sides: HashMap<_, i32> = HashMap::default();
        for t in &s.triangles {
            let k = t.map(key);
            if k[0] == k[1] || k[1] == k[2] || k[2] == k[0] {
                continue;
            }
            for i in 0..3 {
                *sides.entry((k[i], k[(i + 1) % 3])).or_default() += 1;
                *sides.entry((k[(i + 1) % 3], k[i])).or_default() -= 1;
            }
        }
        sides.values().all(|n| *n == 0)
    }

    fn near(a: f32, b: f32, part: f32) -> bool {
        (a - b).abs() <= b.abs() * part
    }

    #[test]
    fn a_lathe_makes_a_closed_cylinder() {
        let p = [(0., 0.), (1., 0.), (1., 2.), (0., 2.)].map(Vec2::from);
        let s = Shape::lathe(&p, 96);
        assert!(is_closed(&s));
        assert!(near(s.volume(), PI * 2.0, 0.01), "{}", s.volume());
    }

    #[test]
    fn a_lathe_makes_a_hollow_tube() {
        let p = [(0.5, 0.), (1., 0.), (1., 2.), (0.5, 2.)].map(Vec2::from);
        let s = Shape::lathe(&p, 96);
        assert!(is_closed(&s));
        assert!(near(s.volume(), PI * 2.0 * 0.75, 0.01), "{}", s.volume());
    }

    #[test]
    fn an_extruded_plate_with_holes_is_closed() {
        let o = Outline::new(rounded_rect(Vec2::ZERO, Vec2::new(6.0, 2.0), 0.3, 6))
            .with_hole(circle(Vec2::new(-2.0, 0.0), 0.4, 32))
            .with_hole(circle(Vec2::new(2.0, 0.0), 0.4, 32));
        let s = Shape::extrude(&o, 0.5, 0.05);
        assert!(is_closed(&s));
        let flat = area(&o.outer) - 2.0 * PI * 0.16;
        assert!(near(s.volume(), flat * 0.5, 0.03), "{}", s.volume());
    }

    #[test]
    fn blocks_balls_tubes_and_screws_are_closed_and_point_outward() {
        let path = smooth_path(&[Vec3::ZERO, Vec3::new(1., 2., 0.), Vec3::new(3., 2., 1.)], 8);
        for s in [
            Shape::block(Vec3::new(4.0, 1.0, 2.0), 0.1),
            Shape::ball(Vec3::new(1.0, 2.0, 0.5), 32),
            Shape::tube(&path, 12, |_| 0.2),
            Shape::screw(0.3, 0.05, 0.1, 1.0, 32),
            Shape::hair(&path, 5, 0.01, 0.005, 0.5),
        ] {
            assert!(is_closed(&s));
            assert!(s.volume() > 0.0);
        }
        assert!(near(Shape::block(Vec3::new(4.0, 1.0, 2.0), 0.1).volume(), 8.0, 0.03));
    }

    #[test]
    fn a_mirror_image_still_points_outward() {
        let s = Shape::block(Vec3::ONE, 0.1).placed(Transform::from_scale(Vec3::new(-1., 1., 1.)));
        assert!(s.volume() > 0.0);
    }

    #[test]
    fn a_split_keeps_all_triangles() {
        let f = Shape::block(Vec3::new(2.0, 1.0, 3.0), 0.1).finish();
        let [up, rest] = f.split_up();
        assert!(up.normals.iter().all(|n| n.y > 0.4));
        assert!(!up.triangles.is_empty() && !rest.triangles.is_empty());
        assert_eq!(up.triangles.len() + rest.triangles.len(), f.triangles.len());
    }

    #[test]
    fn flat_faces_stay_flat_and_edges_get_wear() {
        let f = Shape::block(Vec3::new(4.0, 1.0, 2.0), 0.05).finish();
        let top: Vec<_> = (0..f.positions.len())
            .filter(|&i| (f.positions[i].y - 0.5).abs() < 1e-4 && f.normals[i].y > 0.9)
            .collect();
        assert!(top.iter().all(|&i| f.normals[i].y > 0.995));
        assert!(f.marks.iter().any(|m| m.wear > 0.3), "the round edge is worn");
        assert!(f.marks.iter().any(|m| m.wear == 0.0), "the flat face is not worn");
        assert!(f.marks.iter().all(|m| m.dirt < 0.1), "a block has no deep place");
    }

    #[test]
    fn a_rope_stays_inside_its_radius() {
        let s = Shape::rope(&[Vec3::ZERO, Vec3::new(0.0, 0.0, 3.0)], 0.03, 3, 0.2, 8);
        let (low, high) = s.bounds();
        assert!(high.x < 0.034 && low.x > -0.034 && near(high.z - low.z, 3.0, 0.02));
    }
}
