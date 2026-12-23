//! The form of a piece that is not flat: folds, a wrap along a path, a cone, and pressed places.
//! All lengths are in mm. A place on the piece is x, height, -y: the grain is up.

use bevy::prelude::*;

use crate::bend::Bend;
use crate::shaped::Shaped;

/// Changes of shape, from the first to the last. Each one moves the result of the one before it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Form(Vec<(Isometry3d, Turn)>);

#[derive(Clone, Debug, PartialEq)]
enum Turn {
    Bend(Bend),
    Wrap(Wrap),
    Cone(Cone),
    Press(Press),
    Meet(Meet),
    Skin(Skin),
    Shaped(Shaped),
}

/// A line on the flat piece where the mesh needs points: `normal` · p = `at`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    pub normal: Vec2,
    pub at: f32,
}

/// One place of a wrap: the x on the piece, and where it goes. The turn gives the new directions of
/// x, of the grain and of -y.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stand {
    pub x: f32,
    pub at: Vec3,
    pub turn: Quat,
}

/// The x of the piece follows a path in space.
#[derive(Clone, Debug, PartialEq)]
pub struct Wrap(pub Vec<Stand>);

/// A part of a ring that closes to a cone. The axis of the cone is y, its small end is up. The grain
/// is outside.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cone {
    /// The centre of the ring on the flat piece.
    pub centre: Vec2,
    /// The angle of the middle of the ring part, from the centre, and half of its full angle.
    pub middle_rad: f32,
    pub half_rad: f32,
    /// How far it is closed, 0..=1.
    pub closed: f32,
}

/// The leather lies on a form below it. The form is a rounded bar along a line.
#[derive(Clone, Debug, PartialEq)]
pub struct Press {
    pub from: Vec2,
    pub to: Vec2,
    /// Half of the width at the two ends, and the height.
    pub half_mm: [f32; 2],
    pub high_mm: f32,
    /// The width of the slope beside the form.
    pub slope_mm: f32,
    /// Where the player pressed it down. Empty: it is pressed everywhere.
    pub pressed: Option<Vec<Vec2>>,
    pub reach_mm: f32,
}

/// The edge at a seam moves to the edge of the other piece. The leather near it follows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Meet {
    /// The two ends of the seam.
    pub line: [Vec2; 2],
    /// How far each end moves.
    pub by: [Vec3; 2],
    pub reach_mm: f32,
}

/// The leather lies on a surface in space. The surface has a grid of places.
#[derive(Clone, Debug, PartialEq)]
pub struct Skin {
    low: Vec2,
    step: Vec2,
    columns: usize,
    at: Vec<Vec3>,
}

const GRID_MM: f32 = 3.0;
const SKIN_GRID_MM: f32 = 5.0;
const CONE_STEP_RAD: f32 = 0.013;

impl Form {
    pub fn is_flat(&self) -> bool {
        self.0.is_empty()
    }

    /// True when the piece has a form that its edge does not show.
    pub fn is_shaped(&self) -> bool {
        self.0.iter().any(|(_, turn)| matches!(turn, Turn::Shaped(_)))
    }

    pub fn bend(&mut self, bend: Bend) {
        self.0.push((Isometry3d::IDENTITY, Turn::Bend(bend)));
    }

    /// `to`: from the piece to the piece that is wrapped. A layer on it moves with it.
    pub fn wrap(&mut self, to: Isometry3d, wrap: Wrap) {
        self.0.push((to, Turn::Wrap(wrap)));
    }

    pub fn cone(&mut self, to: Isometry3d, cone: Cone) {
        self.0.push((to, Turn::Cone(cone)));
    }

    pub fn press(&mut self, to: Isometry3d, press: Press) {
        self.0.push((to, Turn::Press(press)));
    }

    pub fn meet(&mut self, to: Isometry3d, meet: Meet) {
        self.0.push((to, Turn::Meet(meet)));
    }

    pub fn skin(&mut self, to: Isometry3d, skin: Skin) {
        self.0.push((to, Turn::Skin(skin)));
    }

    pub fn shape(&mut self, to: Isometry3d, shaped: Shaped) {
        self.0.push((to, Turn::Shaped(shaped)));
    }

    /// The form of the mirrored piece: -x in place of x. A cone, a press and a shape have no second
    /// piece.
    pub fn mirrored(&self) -> Self {
        let side = Vec3::new(-1.0, 1.0, 1.0);
        let turn = |(to, turn): &(Isometry3d, Turn)| {
            let turn = match turn {
                Turn::Bend(bend) => Turn::Bend(bend.mirrored()),
                Turn::Wrap(Wrap(stands)) => {
                    let stand = |s: &Stand| Stand {
                        x: -s.x,
                        at: s.at * side,
                        turn: mirrored(Isometry3d::from_rotation(s.turn)).rotation,
                    };
                    Turn::Wrap(Wrap(stands.iter().rev().map(stand).collect()))
                }
                Turn::Meet(meet) => Turn::Meet(meet.mirrored()),
                Turn::Skin(skin) => Turn::Skin(skin.mirrored()),
                Turn::Cone(_) | Turn::Press(_) | Turn::Shaped(_) => turn.clone(),
            };
            (mirrored(*to), turn)
        };
        Self(self.0.iter().map(turn).collect())
    }

    /// The new place and turn of a point, and how much the leather bends there, 0..=1.
    pub fn place(&self, p: Vec3) -> (Isometry3d, f32) {
        let mut place = Isometry3d::from_translation(p);
        let mut most = 0.0f32;
        for (to, turn) in &self.0 {
            let start = *to * place;
            let at = Vec3::from(start.translation);
            let (moved, curve) = match turn {
                Turn::Bend(bend) => bend.place(at),
                Turn::Wrap(wrap) => wrap.place(at),
                Turn::Cone(cone) => cone.place(at),
                Turn::Press(press) => press.place(at),
                Turn::Meet(meet) => meet.place(at),
                Turn::Skin(skin) => skin.place(at),
                Turn::Shaped(shaped) => shaped.place(at),
            };
            let there = Isometry3d::new(moved.translation, moved.rotation * start.rotation);
            place = to.inverse() * there;
            most = most.max(curve);
        }
        (place, most)
    }

    pub fn rows(&self) -> Vec<Row> {
        let mut rows = Vec::new();
        for (to, turn) in &self.0 {
            let flat = |p: Vec2| {
                let p = *to * Vec3::new(p.x, 0.0, -p.y);
                Vec2::new(p.x, -p.z)
            };
            // A line in the space of the wrap, as a line on this piece.
            let start = flat(Vec2::ZERO);
            let axes = [flat(Vec2::X) - start, flat(Vec2::Y) - start];
            rows.extend(turn.rows().into_iter().map(|row| Row {
                normal: Vec2::new(row.normal.dot(axes[0]), row.normal.dot(axes[1])),
                at: row.at - row.normal.dot(start),
            }));
        }
        rows
    }
}

impl Turn {
    fn rows(&self) -> Vec<Row> {
        match self {
            Turn::Bend(bend) => {
                let start = bend.across(Vec2::ZERO);
                let normal = Vec2::new(bend.across(Vec2::X), bend.across(Vec2::Y)) - start;
                bend.cuts().into_iter().map(|s| Row { normal, at: s - start }).collect()
            }
            Turn::Wrap(wrap) => wrap.0.iter().map(|s| Row { normal: Vec2::X, at: s.x }).collect(),
            Turn::Cone(cone) => {
                let count = (cone.half_rad / CONE_STEP_RAD).ceil().max(1.0) as i32;
                let angle = |i: i32| cone.middle_rad + cone.half_rad * i as f32 / count as f32;
                let row = |i: i32| {
                    let normal = Vec2::from_angle(angle(i)).perp();
                    Row { normal, at: normal.dot(cone.centre) }
                };
                (1 - count..count).map(row).collect()
            }
            Turn::Press(press) => {
                let wide = press.half_mm[0].max(press.half_mm[1]) + press.slope_mm;
                let low = press.from.min(press.to) - wide;
                let high = press.from.max(press.to) + wide;
                let rows = |normal: Vec2, low: f32, high: f32| {
                    let count = ((high - low) / GRID_MM).ceil().max(1.0) as usize;
                    let at = move |i| low + (high - low) * i as f32 / count as f32;
                    (0..=count).map(move |i| Row { normal, at: at(i) })
                };
                let x = rows(Vec2::X, low.x, high.x);
                x.chain(rows(Vec2::Y, low.y, high.y)).collect()
            }
            Turn::Meet(meet) => {
                let normal = (meet.line[1] - meet.line[0]).normalize_or(Vec2::X).perp();
                let middle = normal.dot(meet.line[0]);
                let row = |i: i32| Row { normal, at: middle + meet.reach_mm * i as f32 / 8.0 };
                (-8..=8).map(row).collect()
            }
            Turn::Shaped(shaped) => shaped.rows(),
            Turn::Skin(skin) => {
                let x = (0..skin.columns)
                    .map(|i| Row { normal: Vec2::X, at: skin.low.x + skin.step.x * i as f32 });
                let y = (0..skin.at.len() / skin.columns)
                    .map(|i| Row { normal: Vec2::Y, at: skin.low.y + skin.step.y * i as f32 });
                x.chain(y).collect()
            }
        }
    }
}

impl Wrap {
    pub fn place(&self, p: Vec3) -> (Isometry3d, f32) {
        let Some(last) = self.0.len().checked_sub(1) else {
            return (Isometry3d::from_translation(p), 0.0);
        };
        let on = |stand: &Stand, x: f32| {
            Isometry3d::new(stand.at + stand.turn * Vec3::new(x, p.y, p.z), stand.turn)
        };
        let next = self.0.iter().position(|s| s.x > p.x).unwrap_or(last + 1);
        // Before the first place and after the last place, the piece goes straight on.
        if next == 0 || next > last {
            let end = &self.0[next.min(last)];
            return (on(end, p.x - end.x), 0.0);
        }
        let (a, b) = (&self.0[next - 1], &self.0[next]);
        let part = (p.x - a.x) / (b.x - a.x).max(1e-4);
        let stand = Stand { x: p.x, at: a.at.lerp(b.at, part), turn: a.turn.slerp(b.turn, part) };
        // A bend with a radius of 5 mm is a strong bend.
        let turn = a.turn.angle_between(b.turn) / (b.x - a.x).max(0.1) * 5.0;
        (on(&stand, 0.0), turn.clamp(0.0, 1.0))
    }

    /// Follows a path. `out` gives the direction of the grain from the direction of the path.
    /// `xs`: the x of the piece at the start and at the end of the path.
    pub fn along(path: &[Vec3], xs: [f32; 2], out: impl Fn(Vec3) -> Vec3) -> Self {
        // The straight parts stay straight up to this distance from a corner.
        const CORNER_MM: f32 = 1.5;
        let total: f32 = path.windows(2).map(|p| p[0].distance(p[1])).sum();
        let turn = |ahead: Vec3| {
            // At the end of the piece that has the larger x, the path can go to the smaller x.
            let x = ahead * (xs[1] - xs[0]).signum();
            let up = out(ahead).normalize_or(Vec3::Y);
            Quat::from_mat3(&Mat3::from_cols(x, up, x.cross(up)))
        };
        let mut stands = Vec::new();
        let mut along = 0.0;
        for pair in path.windows(2) {
            let length = pair[0].distance(pair[1]);
            if length < 1e-3 {
                continue;
            }
            let turn = turn((pair[1] - pair[0]) / length);
            let near = CORNER_MM.min(length / 3.0);
            for mm in [near, length - near] {
                let x = xs[0] + (xs[1] - xs[0]) * (along + mm) / total;
                stands.push(Stand { x, at: pair[0].lerp(pair[1], mm / length), turn });
            }
            along += length;
        }
        stands.sort_by(|a, b| a.x.total_cmp(&b.x));
        Self(stands)
    }
}

impl Cone {
    fn place(&self, p: Vec3) -> (Isometry3d, f32) {
        let from = Vec2::new(p.x, -p.z) - self.centre;
        let radius = from.length();
        let middle = Vec2::from_angle(self.middle_rad);
        let angle = middle.perp_dot(from).atan2(middle.dot(from));
        // The ring part becomes a full circle. Its radius on the cone is smaller.
        let full = (std::f32::consts::PI / self.half_rad).max(1.0);
        let wide = 1.0 + (full - 1.0) * self.closed;
        let lean = (1.0 / wide).clamp(0.0, 1.0);
        let (sin, cos) = (angle * wide).sin_cos();
        // The leather stands up while it closes: at the start it is flat.
        let up = (1.0 - lean * lean).sqrt();
        // The front of the cone looks to the player.
        let out = Vec3::new(sin, 0.0, cos);
        let along = out * lean - Vec3::Y * up;
        let around = Vec3::new(cos, 0.0, -sin);
        let grain = around.cross(-along).normalize_or(Vec3::Y);
        // The directions of the flat piece at this point.
        let flat_along = Vec3::new(from.x, 0.0, -from.y) / radius.max(1e-3);
        let flat_around = Vec3::Y.cross(flat_along);
        let from_flat = Mat3::from_cols(flat_around, Vec3::Y, flat_along);
        let (y, z) = (grain, along);
        let to_cone = Mat3::from_cols(y.cross(z), y, z);
        let turn = Quat::from_mat3(&(to_cone * from_flat.transpose()));
        let at = along * radius + grain * p.y;
        (Isometry3d::new(at, turn), 0.0)
    }
}

/// The place on the other side: -x in place of x.
pub fn mirrored(place: Isometry3d) -> Isometry3d {
    let (at, turn) = (place.translation, place.rotation);
    Isometry3d::new(Vec3::new(-at.x, at.y, at.z), Quat::from_xyzw(turn.x, -turn.y, -turn.z, turn.w))
}

fn smooth(x: f32) -> f32 {
    x * x * (3.0 - 2.0 * x)
}

impl Meet {
    pub fn mirrored(&self) -> Self {
        Self {
            line: self.line.map(|p| p * Vec2::new(-1.0, 1.0)),
            by: self.by.map(|by| by * Vec3::new(-1.0, 1.0, 1.0)),
            ..*self
        }
    }

    fn place(&self, p: Vec3) -> (Isometry3d, f32) {
        let at = Vec2::new(p.x, -p.z);
        let [from, to] = self.line;
        let line = to - from;
        let part = ((at - from).dot(line) / line.length_squared().max(1e-3)).clamp(0.0, 1.0);
        let away = at.distance(from + line * part) / self.reach_mm;
        let near = 1.0 - smooth(away.min(1.0));
        (Isometry3d::from_translation(p + self.by[0].lerp(self.by[1], part) * near), 0.0)
    }
}

impl Skin {
    /// `on`: where a place of the piece is in space. `row` gives what all places with one y need.
    pub fn new<R>(
        low: Vec2,
        high: Vec2,
        row: impl Fn(f32) -> R,
        on: impl Fn(&R, Vec2) -> Vec3,
    ) -> Self {
        let count = ((high - low) / SKIN_GRID_MM).ceil().max(Vec2::ONE);
        let step = (high - low) / count;
        let columns = count.x as usize + 1;
        let mut at = Vec::with_capacity(columns * (count.y as usize + 1));
        for k in 0..=count.y as usize {
            let y = low.y + k as f32 * step.y;
            let row = row(y);
            at.extend((0..columns).map(|i| on(&row, Vec2::new(low.x + i as f32 * step.x, y))));
        }
        Self { low, step, columns, at }
    }

    fn place(&self, p: Vec3) -> (Isometry3d, f32) {
        let rows = self.at.len() / self.columns;
        let last = Vec2::new(self.columns as f32 - 1.0, rows as f32 - 1.0);
        let on = |p: Vec2| {
            let cell = ((p - self.low) / self.step).clamp(Vec2::ZERO, last);
            let start = cell.floor().min(last - 1.0);
            let part = cell - start;
            let at = |x: usize, y: usize| {
                self.at[(start.y as usize + y) * self.columns + start.x as usize + x]
            };
            let (low, high) = (at(0, 0).lerp(at(1, 0), part.x), at(0, 1).lerp(at(1, 1), part.x));
            low.lerp(high, part.y)
        };
        let q = Vec2::new(p.x, -p.z);
        let (dx, dy) = (Vec2::X * self.step.x, Vec2::Y * self.step.y);
        let x = (on(q + dx) - on(q - dx)).normalize_or(Vec3::X);
        let down = on(q - dy) - on(q + dy);
        let up = down.cross(x).normalize_or(Vec3::Y);
        let turn = Quat::from_mat3(&Mat3::from_cols(x, up, x.cross(up)));
        (Isometry3d::new(on(q) + up * p.y, turn), 0.0)
    }

    fn mirrored(&self) -> Self {
        let width = self.step.x * (self.columns as f32 - 1.0);
        let row = |row: &[Vec3]| {
            row.iter().rev().map(|p| *p * Vec3::new(-1.0, 1.0, 1.0)).collect::<Vec<_>>()
        };
        Self {
            low: Vec2::new(-self.low.x - width, self.low.y),
            step: self.step,
            columns: self.columns,
            at: self.at.chunks(self.columns).flat_map(row).collect(),
        }
    }
}

impl Press {
    /// How far the leather is above the bench: 0.0 is flat on the bench.
    fn height(&self, p: Vec2) -> f32 {
        let line = self.to - self.from;
        let part = ((p - self.from).dot(line) / line.length_squared().max(1e-3)).clamp(0.0, 1.0);
        let half = self.half_mm[0] + (self.half_mm[1] - self.half_mm[0]) * part;
        let away = p.distance(self.from + line * part) - half;
        // Loose leather hangs over the form. The player presses it down beside the form.
        let tight = self.pressed.as_ref().map_or(1.0, |places| {
            let near = places.iter().map(|q| q.distance(p)).fold(f32::INFINITY, f32::min);
            (1.5 - near / self.reach_mm).clamp(0.0, 1.0)
        });
        let slope = self.slope_mm * (1.0 + 2.5 * (1.0 - tight));
        let down = (1.0 - away / slope).clamp(0.0, 1.0);
        let round = down * down * (3.0 - 2.0 * down);
        // The top of the form is a little round.
        let top = 1.0 - 0.25 * (1.0 + (away / half).clamp(-1.0, 0.0)).powi(2);
        self.high_mm * round * top
    }

    fn place(&self, p: Vec3) -> (Isometry3d, f32) {
        const STEP: f32 = 0.5;
        let at = Vec2::new(p.x, -p.z);
        let height = self.height(at);
        let slope = Vec2::new(
            self.height(at + Vec2::X * STEP) - self.height(at - Vec2::X * STEP),
            self.height(at + Vec2::Y * STEP) - self.height(at - Vec2::Y * STEP),
        ) / (2.0 * STEP);
        let up = Vec3::new(-slope.x, 1.0, slope.y).normalize();
        let turn = Quat::from_rotation_arc(Vec3::Y, up);
        let bottom = Vec3::new(p.x, height, p.z);
        (Isometry3d::new(bottom + up * p.y, turn), 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(form: &Form, p: [f32; 3]) -> Vec3 {
        form.place(Vec3::from_array(p)).0.translation.into()
    }

    /// The distances on the leather stay the same, and its normal is correct.
    fn assert_same_size(form: &Form, points: impl Iterator<Item = Vec3>, most: f32) {
        for p in points {
            let place = |p: Vec3| Vec3::from(form.place(p).0.translation);
            let (turn, start) = (form.place(p).0.rotation, place(p));
            for axis in [Vec3::X, Vec3::Y, Vec3::Z] {
                let step = (place(p + axis * 0.02) - start) / 0.02;
                assert!((step.length() - 1.0).abs() < most, "{p}: {axis} is {step}");
                assert!(step.normalize().dot(turn * axis) > 0.98, "{p}: {axis} looks to {step}");
            }
        }
    }

    #[test]
    fn a_wrap_follows_its_path() {
        // Down at the left, then to the right. The grain looks out, thus to the left and down.
        let path =
            [Vec3::new(-50.0, 0.0, -40.0), Vec3::new(-50.0, 0.0, 40.0), Vec3::new(50.0, 0.0, 40.0)];
        let wrap = Wrap::along(&path, [-90.0, 90.0], |ahead| ahead.cross(Vec3::Y));
        let mut form = Form::default();
        form.wrap(Isometry3d::IDENTITY, wrap);
        assert!(at(&form, [-90.0, 0.0, 0.0]).distance(path[0]) < 0.01);
        assert!(at(&form, [90.0, 0.0, 0.0]).distance(path[2]) < 0.01);
        assert!(at(&form, [40.0, 2.0, 0.0]).distance(Vec3::new(0.0, 0.0, 42.0)) < 0.01);
        // The piece stands: its y goes up or down.
        assert!((at(&form, [40.0, 0.0, 10.0]).y.abs() - 10.0).abs() < 0.01);
        let straight = [-80.0, -30.0, 0.0, 60.0].map(|x| Vec3::new(x, 1.0, 5.0));
        assert_same_size(&form, straight.into_iter(), 0.02);
        // A long part of the path without corners needs no points.
        assert_eq!(form.rows().len(), 4);
    }

    #[test]
    fn a_cone_closes() {
        let half = 0.4;
        let cone = |closed| {
            let mut form = Form::default();
            let turn = Cone {
                centre: Vec2::new(0.0, -300.0),
                middle_rad: std::f32::consts::FRAC_PI_2,
                half_rad: half,
                closed,
            };
            form.cone(Isometry3d::IDENTITY, turn);
            form
        };
        let end = |angle: f32| [angle.sin() * 300.0, 0.0, 300.0 - angle.cos() * 300.0];
        let form = cone(1.0);
        assert!(at(&form, end(half)).distance(at(&form, end(-half))) < 0.1);
        let radius = at(&form, end(0.1)).xz().length();
        assert!((radius - 300.0 * half / std::f32::consts::PI).abs() < 0.1);
        for closed in [0.0, 0.5, 1.0] {
            let points = [-0.3, 0.0, 0.2].map(|a| Vec3::from_array(end(a)) + Vec3::Y * 0.1);
            assert_same_size(&cone(closed), points.into_iter(), 0.03);
        }
    }

    #[test]
    fn a_pressed_place_is_high_over_the_form_and_flat_beside_it() {
        let press = Press {
            from: Vec2::new(0.0, -50.0),
            to: Vec2::new(0.0, 40.0),
            half_mm: [8.0, 12.0],
            high_mm: 6.0,
            slope_mm: 6.0,
            pressed: None,
            reach_mm: 8.0,
        };
        assert!(press.height(Vec2::ZERO) > 5.0);
        assert_eq!(press.height(Vec2::new(30.0, 0.0)), 0.0);
        let loose = Press { pressed: Some(Vec::new()), ..press.clone() };
        assert!(loose.height(Vec2::new(18.0, 0.0)) > press.height(Vec2::new(18.0, 0.0)) + 0.5);
        let mut form = Form::default();
        form.press(Isometry3d::IDENTITY, press);
        assert!(at(&form, [30.0, 1.0, 0.0]).distance(Vec3::new(30.0, 1.0, 0.0)) < 1e-3);
    }
}
