//! Follows light through simple shapes. All surfaces are matt.

use std::ops::{Add, Mul, Sub};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct V {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

pub const fn v(x: f32, y: f32, z: f32) -> V {
    V { x, y, z }
}

impl From<[f32; 3]> for V {
    fn from([x, y, z]: [f32; 3]) -> Self {
        v(x, y, z)
    }
}

impl Add for V {
    type Output = V;
    fn add(self, o: V) -> V {
        v(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}

impl Sub for V {
    type Output = V;
    fn sub(self, o: V) -> V {
        v(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}

impl Mul<f32> for V {
    type Output = V;
    fn mul(self, k: f32) -> V {
        v(self.x * k, self.y * k, self.z * k)
    }
}

/// Each number with its partner, for colours.
impl Mul for V {
    type Output = V;
    fn mul(self, o: V) -> V {
        v(self.x * o.x, self.y * o.y, self.z * o.z)
    }
}

impl V {
    pub const ZERO: V = v(0.0, 0.0, 0.0);

    pub fn dot(self, o: V) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }

    fn cross(self, o: V) -> V {
        v(
            self.y * o.z - self.z * o.y,
            self.z * o.x - self.x * o.z,
            self.x * o.y - self.y * o.x,
        )
    }

    pub fn length(self) -> f32 {
        self.dot(self).sqrt()
    }

    pub fn unit(self) -> V {
        self * (1.0 / self.length())
    }

    /// Two directions across this one.
    pub fn across(self) -> (V, V) {
        let other = if self.y.abs() < 0.9 { v(0.0, 1.0, 0.0) } else { v(1.0, 0.0, 0.0) };
        let a = self.cross(other).unit();
        (a, self.cross(a))
    }

    fn array(self) -> [f32; 3] {
        [self.x, self.y, self.z]
    }
}

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1)
    }

    /// 0 to 1, without 1.
    pub fn unit(&mut self) -> f32 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_f491_4f6c_dd1d) >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn range(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }

    /// One of the values.
    pub fn pick<T: Copy>(&mut self, values: &[T]) -> T {
        values[(self.unit() * values.len() as f32) as usize]
    }
}

#[derive(Clone, Copy)]
pub enum Form {
    Box { low: V, high: V },
    /// `axis` is 0, 1 or 2 for x, y or z.
    Cylinder { middle: V, axis: usize, radius: f32, half: f32 },
    Ball { middle: V, half: V },
}

#[derive(Clone, Copy)]
pub enum Paint {
    Plain(V),
    /// Boards of wood. Across `axis`, a new board starts after each `wide` cm.
    Boards { color: V, axis: usize, wide: f32 },
    /// The light of the day behind a window.
    Outside,
}

#[derive(Clone, Copy)]
pub struct Thing {
    pub form: Form,
    pub paint: Paint,
    /// False: it stops light, but the picture does not show it, because the game draws it.
    pub shown: bool,
}

/// A window lights the room. `low` and `high` have one equal number.
pub struct Window {
    pub low: V,
    pub high: V,
    /// To the room.
    pub normal: V,
    pub light: V,
}

/// A small lamp in a shade.
pub struct Lamp {
    pub at: V,
    pub to: V,
    /// The light goes to places where the cosine of the angle is more than this.
    pub edge: f32,
    pub light: V,
}

pub struct Scene {
    things: Vec<Thing>,
    tree: Vec<Node>,
    pub windows: Vec<Window>,
    pub lamp: Lamp,
}

struct Node {
    low: V,
    high: V,
    /// Things from `first`, or the node `first` and the node after this one when `count` is 0.
    first: usize,
    count: usize,
}

struct Hit {
    far: f32,
    normal: V,
    thing: usize,
}

const NEAR: f32 = 0.02;

impl Form {
    fn bounds(&self) -> (V, V) {
        match *self {
            Form::Box { low, high } => (low, high),
            Form::Ball { middle, half } => (middle - half, middle + half),
            Form::Cylinder { middle, axis, radius, half } => {
                let mut size = [radius; 3];
                size[axis] = half;
                (middle - size.into(), middle + size.into())
            }
        }
    }

    fn hit(&self, from: V, to: V, most: f32) -> Option<(f32, V)> {
        match *self {
            Form::Box { low, high } => {
                let (o, d) = (from.array(), to.array());
                let (low, high) = (low.array(), high.array());
                let (mut enter, mut leave) = (f32::NEG_INFINITY, f32::INFINITY);
                let (mut enter_axis, mut leave_axis) = (0, 0);
                for k in 0..3 {
                    let (a, b) = ((low[k] - o[k]) / d[k], (high[k] - o[k]) / d[k]);
                    let (a, b) = if a < b { (a, b) } else { (b, a) };
                    if a > enter {
                        (enter, enter_axis) = (a, k);
                    }
                    if b < leave {
                        (leave, leave_axis) = (b, k);
                    }
                }
                if enter > leave || leave < NEAR {
                    return None;
                }
                // From inside, the far side counts. The room itself is such a box.
                let (t, axis) = if enter > NEAR { (enter, enter_axis) } else { (leave, leave_axis) };
                let mut normal = [0.0; 3];
                normal[axis] = -d[axis].signum();
                (t < most).then(|| (t, normal.into()))
            }
            Form::Ball { middle, half } => {
                let scale = v(1.0 / half.x, 1.0 / half.y, 1.0 / half.z);
                let (o, d) = ((from - middle) * scale, to * scale);
                let (a, b, c) = (d.dot(d), o.dot(d), o.dot(o) - 1.0);
                let root = b * b - a * c;
                let t = (-b - root.max(0.0).sqrt()) / a;
                (root > 0.0 && t > NEAR && t < most).then(|| (t, ((o + d * t) * scale).unit()))
            }
            Form::Cylinder { middle, axis, radius, half } => {
                let (o, d) = ((from - middle).array(), to.array());
                let (p, q) = ((axis + 1) % 3, (axis + 2) % 3);
                let a = d[p] * d[p] + d[q] * d[q];
                let b = o[p] * d[p] + o[q] * d[q];
                let root = b * b - a * (o[p] * o[p] + o[q] * o[q] - radius * radius);
                let mut best: Option<(f32, V)> = None;
                let side = (-b - root.max(0.0).sqrt()) / a;
                if root > 0.0 && side > NEAR && (o[axis] + d[axis] * side).abs() < half {
                    let mut normal = [0.0; 3];
                    normal[p] = (o[p] + d[p] * side) / radius;
                    normal[q] = (o[q] + d[q] * side) / radius;
                    best = Some((side, normal.into()));
                }
                let end = (-half * d[axis].signum() - o[axis]) / d[axis];
                let at = |k: usize| o[k] + d[k] * end;
                if end > NEAR && at(p) * at(p) + at(q) * at(q) < radius * radius {
                    let mut normal = [0.0; 3];
                    normal[axis] = -d[axis].signum();
                    if best.is_none_or(|b| end < b.0) {
                        best = Some((end, normal.into()));
                    }
                }
                best.filter(|b| b.0 < most)
            }
        }
    }
}

impl Scene {
    pub fn new(mut things: Vec<Thing>, windows: Vec<Window>, lamp: Lamp) -> Self {
        let mut tree = Vec::new();
        let count = things.len();
        build(&mut things, 0, count, &mut tree);
        Self { things, tree, windows, lamp }
    }

    fn hit(&self, from: V, to: V, most: f32, picture: bool) -> Option<Hit> {
        let mut best: Option<Hit> = None;
        let mut far = most;
        let mut open = [0usize; 48];
        let mut count = 1;
        let inverse = v(1.0 / to.x, 1.0 / to.y, 1.0 / to.z);
        while count > 0 {
            count -= 1;
            let node = &self.tree[open[count]];
            let (a, b) = ((node.low - from) * inverse, (node.high - from) * inverse);
            let enter = a.x.min(b.x).max(a.y.min(b.y)).max(a.z.min(b.z));
            let leave = a.x.max(b.x).min(a.y.max(b.y)).min(a.z.max(b.z));
            if enter > leave || leave < 0.0 || enter > far {
                continue;
            }
            if node.count == 0 {
                (open[count], open[count + 1]) = (node.first, open[count] + 1);
                count += 2;
                continue;
            }
            for i in node.first..node.first + node.count {
                let thing = &self.things[i];
                if picture && !thing.shown {
                    continue;
                }
                if let Some((t, normal)) = thing.form.hit(from, to, far) {
                    far = t;
                    best = Some(Hit { far: t, normal, thing: i });
                }
            }
        }
        best
    }

    fn sees(&self, from: V, to: V) -> bool {
        let way = to - from;
        let far = way.length();
        self.hit(from, way * (1.0 / far), far - 0.3, false).is_none()
    }

    /// The light that comes to `from` from the direction `to`.
    pub fn light(&self, mut from: V, to: V, rng: &mut Rng) -> V {
        let mut to = to.unit();
        let mut sum = V::ZERO;
        let mut part = v(1.0, 1.0, 1.0);
        // Light that comes from other surfaces. A few very bright paths make spots, so it has a limit.
        let mut direct = None;
        for bounce in 0..7 {
            if bounce == 1 {
                direct = Some(sum);
            }
            let Some(hit) = self.hit(from, to, f32::INFINITY, bounce == 0) else { break };
            let at = from + to * hit.far;
            let color = match self.things[hit.thing].paint {
                Paint::Outside => {
                    // The windows are already counted at each surface.
                    if bounce == 0 {
                        sum = sum + part * outside(at);
                    }
                    break;
                }
                Paint::Plain(color) => color,
                Paint::Boards { color, axis, wide } => boards(at, color, axis, wide),
            };
            part = part * color;
            let near = at + hit.normal * 0.05;
            for window in &self.windows {
                let size = window.high - window.low;
                let on = window.low + size * v(rng.unit(), rng.unit(), rng.unit());
                let way = on - near;
                let far = way.length();
                let way = way * (1.0 / far);
                let (a, b) = (way.dot(hit.normal), -way.dot(window.normal));
                if a > 0.0 && b > 0.0 && self.sees(near, on) {
                    let area = (size.x.max(0.01) * size.y.max(0.01) * size.z.max(0.01)) / 0.01;
                    // Very near to the window, one point of it is not a good average.
                    let share = (a * b * area / (std::f32::consts::PI * far * far)).min(1.5);
                    sum = sum + part * window.light * share;
                }
            }
            let way = self.lamp.at - near;
            let far = way.length();
            let a = way.dot(hit.normal) / far;
            let cone = -way.dot(self.lamp.to) / far;
            if a > 0.0 && cone > self.lamp.edge && self.sees(near, self.lamp.at) {
                let soft = ((cone - self.lamp.edge) / 0.1).min(1.0);
                sum = sum + part * self.lamp.light * (soft * a / (far * far));
            }
            // A new direction, more often near the normal.
            let (r, turn) = (rng.unit(), rng.unit() * std::f32::consts::TAU);
            let (p, q) = hit.normal.across();
            let r_root = r.sqrt();
            to = (p * (r_root * turn.cos()) + q * (r_root * turn.sin()))
                + hit.normal * (1.0 - r).sqrt();
            from = near;
            if bounce > 2 {
                let keep = part.x.max(part.y).max(part.z).min(0.95);
                if rng.unit() > keep {
                    break;
                }
                part = part * (1.0 / keep);
            }
        }
        let Some(direct) = direct else { return sum };
        let more = sum - direct;
        direct + v(more.x.min(1.2), more.y.min(1.2), more.z.min(1.2))
    }
}

fn build(things: &mut [Thing], first: usize, count: usize, tree: &mut Vec<Node>) -> usize {
    let part = &mut things[first..first + count];
    let bounds = part.iter().map(|t| t.form.bounds());
    let (low, high) = bounds.fold((v(1e9, 1e9, 1e9), v(-1e9, -1e9, -1e9)), |(a, b), (c, d)| {
        (v(a.x.min(c.x), a.y.min(c.y), a.z.min(c.z)), v(b.x.max(d.x), b.y.max(d.y), b.z.max(d.z)))
    });
    let here = tree.len();
    tree.push(Node { low, high, first, count });
    if count > 3 {
        let size = (high - low).array();
        let axis = (0..3).max_by(|a, b| size[*a].total_cmp(&size[*b])).unwrap_or(0);
        let middle = |t: &Thing| {
            let (a, b) = t.form.bounds();
            (a + b).array()[axis]
        };
        part.sort_by(|a, b| middle(a).total_cmp(&middle(b)));
        build(things, first, count / 2, tree);
        let second = build(things, first + count / 2, count - count / 2, tree);
        tree[here] = Node { low, high, first: second, count: 0 };
    }
    here
}

fn boards(at: V, color: V, axis: usize, wide: f32) -> V {
    let across = at.array()[axis] / wide;
    let number = across.floor();
    let tone = ((number * 12.9898).sin() * 43_758.547).rem_euclid(1.0);
    let gap = (across - number).min(1.0 - (across - number)) * wide;
    color * (0.72 + 0.5 * tone) * if gap < 0.35 { 0.35 } else { 1.0 }
}

/// Sky, far trees and a light wall of a house. The windows are 200 cm above the ground or more.
fn outside(at: V) -> V {
    let along = at.x - at.z;
    let wave = |f: f32, p: f32| (along * f + p).sin();
    let trees = 62.0 + 14.0 * wave(0.055, 0.4) + 7.0 * wave(0.16, 2.0) + 3.0 * wave(0.43, 1.0);
    if at.y > trees {
        let k = ((at.y - 40.0) / 120.0).clamp(0.0, 1.0);
        return v(6.6, 6.5, 6.2) * (1.0 - k) + v(4.6, 5.3, 6.2) * k;
    }
    let up = at.y * 0.37 + 2.5 * wave(0.17, 0.0);
    let leaf = 0.5 + 0.5 * wave(0.31, 2.0 * (at.y * 0.21).sin()) * up.sin();
    v(0.8, 1.15, 0.36) * (0.45 + 1.7 * leaf * leaf) + v(0.3, 0.36, 0.33)
}
