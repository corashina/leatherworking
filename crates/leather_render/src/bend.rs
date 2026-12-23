//! The bend of a piece around a fold line.
//!
//! The space of a fold: x goes across the fold line, y goes to the inside of the fold, z goes along
//! the line. The point 0,0,0 is on the line, in the middle of the leather. All lengths are in mm.

use std::f32::consts::FRAC_PI_2;

use bevy::prelude::*;

/// The leather turns by this angle at most from one row of points to the next.
const STEP_RAD: f32 = 0.12;
/// The radius where the two sides come together again, behind a loop.
pub const NECK_MM: f32 = 4.0;

/// A bend for one piece. Its points are in mm in the space of the piece: x right, y up.
#[derive(Clone, Debug, PartialEq)]
pub struct Bend {
    /// From the piece to the space of the fold.
    to_fold: Isometry3d,
    /// From the bent shape in the space of the fold, back to the piece.
    back: Isometry3d,
    /// The curve on each side of the line: length and turn. It is the same on the two sides.
    arcs: Vec<(f32, f32)>,
}

impl Bend {
    /// `keep`: this side of the fold stays in its place, -1.0 or 1.0 on x.
    /// `neck_mm`: the two sides touch behind a loop, for example at a rivet. This is the radius
    /// where they come together again.
    pub fn new(
        to_fold: Isometry3d,
        angle_rad: f32,
        radius_mm: f32,
        thickness_mm: f32,
        keep: f32,
        neck_mm: Option<f32>,
    ) -> Self {
        let half = thickness_mm / 2.0;
        let radius = radius_mm + half;
        let mut arcs = vec![(radius * angle_rad / 2.0, angle_rad / 2.0)];
        if let Some(neck_mm) = neck_mm.filter(|_| (angle_rad / 2.0 - FRAC_PI_2).abs() < 0.01) {
            let more = ((half + neck_mm) / (radius + neck_mm)).clamp(-1.0, 1.0).acos();
            arcs = vec![
                (radius * (angle_rad / 2.0 + more), angle_rad / 2.0 + more),
                (neck_mm * more, -more),
            ];
        }
        let mut bend = Self { to_fold, back: Isometry3d::IDENTITY, arcs };
        // The flat part of this side moves as one body. Move it back to its place.
        let far = Vec3::X * keep * 1000.0;
        let moved = bend.in_fold(far).0;
        let still = Isometry3d::from_translation(far);
        bend.back = to_fold.inverse() * still * moved.inverse();
        bend
    }

    /// The place across the fold line, in mm.
    pub fn across(&self, p: Vec2) -> f32 {
        (self.to_fold * Vec3::new(p.x, 0.0, -p.y)).x
    }

    /// The places across the line where the mesh needs a row of points.
    pub fn cuts(&self) -> Vec<f32> {
        let mut cuts = vec![0.0];
        let mut start = 0.0;
        for (length, turn) in &self.arcs {
            let count = (turn.abs() / STEP_RAD).ceil().max(1.0) as usize;
            for i in 1..=count {
                let s = start + length * i as f32 / count as f32;
                cuts.extend([s, -s]);
            }
            start += length;
        }
        cuts.sort_by(f32::total_cmp);
        cuts
    }

    /// The new place and turn of a point of the piece, and how much the leather bends there, 0..=1.
    pub fn place(&self, p: Vec3) -> (Isometry3d, f32) {
        let (moved, curve) = self.in_fold(self.to_fold * p);
        // The turn of the point is measured in the space of the piece.
        let place = self.back * moved * Isometry3d::from_rotation(self.to_fold.rotation);
        (place, curve)
    }

    /// Moves a place from the space of the fold, after the bend, to the piece.
    pub fn from_fold(&self, place: Isometry3d) -> Isometry3d {
        self.back * place
    }

    fn in_fold(&self, p: Vec3) -> (Isometry3d, f32) {
        let side = if p.x < 0.0 { -1.0 } else { 1.0 };
        let (mut at, mut angle, mut left, mut curve) = (Vec2::ZERO, 0.0f32, p.x.abs(), 0.0);
        for (length, turn) in &self.arcs {
            if left <= 0.0 {
                break;
            }
            let part = left.min(*length);
            let next = angle + turn * part / length;
            let radius = length / turn;
            at += Vec2::new(next.sin() - angle.sin(), angle.cos() - next.cos()) * radius;
            angle = next;
            left -= length;
            // The bend is strong at the line and fades out at its end. The neck counts as flat.
            let inside = left < 0.0 && *turn > 0.0;
            curve = if inside { ((length - part) / 2.0).clamp(0.0, 1.0) } else { 0.0 };
        }
        at += Vec2::from_angle(angle) * left.max(0.0);
        let up = Vec2::new(-angle.sin(), angle.cos());
        at += up * p.y;
        let place =
            Isometry3d::new(Vec3::new(at.x * side, at.y, p.z), Quat::from_rotation_z(angle * side));
        (place, curve)
    }

    /// The same bend on the mirrored piece. A bend is the same in the two directions of its line.
    pub fn mirrored(&self) -> Self {
        let change = |place: Isometry3d, before: Vec3, after: Vec3| {
            let turn = Mat3::from_diagonal(after)
                * Mat3::from_quat(place.rotation)
                * Mat3::from_diagonal(before);
            let at = Vec3::from(place.translation) * after;
            Isometry3d::new(at, Quat::from_mat3(&turn))
        };
        let (side, line) = (Vec3::new(-1.0, 1.0, 1.0), Vec3::new(1.0, 1.0, -1.0));
        Self {
            to_fold: change(self.to_fold, side, line),
            back: change(self.back, line, side),
            arcs: self.arcs.clone(),
        }
    }

    #[cfg(test)]
    pub fn sample(closed: bool) -> Self {
        let over = Quat::from_rotation_x(std::f32::consts::PI);
        let to_fold = Isometry3d::new(Vec3::Y, over);
        Self::new(to_fold, std::f32::consts::PI, 3.0, 2.0, -1.0, closed.then_some(NECK_MM))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_side_that_stays_does_not_move() {
        let bend = Bend::sample(true);
        for p in [Vec3::new(-14.0, 2.0, 5.0), Vec3::new(-55.0, 0.0, -9.0)] {
            let (place, curve) = bend.place(p);
            assert!(Vec3::from(place.translation).distance(p) < 1e-3, "{place:?}");
            assert!(place.rotation.angle_between(Quat::IDENTITY) < 1e-3);
            assert_eq!(curve, 0.0);
        }
    }

    #[test]
    fn the_two_sides_touch_and_their_holes_meet() {
        let bend = Bend::sample(true);
        for x in [14.0, 55.0] {
            // The flesh side of the other half touches the flesh side of this half.
            let p = Vec3::from(bend.place(Vec3::new(x, 0.0, 3.0)).0.translation);
            assert!(p.distance(Vec3::new(-x, 0.0, 3.0)) < 0.02, "{p}");
        }
    }

    #[test]
    fn a_mirrored_bend_gives_the_mirrored_place() {
        let line = Quat::from_rotation_y(0.4) * Quat::from_rotation_x(std::f32::consts::PI);
        let bend = Bend::new(Isometry3d::new(Vec3::Y, line), 2.0, 3.0, 2.0, -1.0, None);
        let side = Vec3::new(-1.0, 1.0, 1.0);
        for p in [Vec3::new(2.0, 1.0, 5.0), Vec3::new(30.0, 0.0, -9.0)] {
            let first = Vec3::from(bend.place(p).0.translation);
            let second = Vec3::from(bend.mirrored().place(p * side).0.translation);
            assert!(second.distance(first * side) < 1e-3, "{first} {second}");
        }
    }

    #[test]
    fn the_length_stays_the_same() {
        let bend = Bend::sample(true);
        let at = |x: f32| Vec3::from(bend.place(Vec3::new(x, 1.0, 0.0)).0.translation);
        let length: f32 =
            (0..4000).map(|i| i as f32 / 100.0 - 20.0).map(|x| at(x).distance(at(x + 0.01))).sum();
        assert!((length - 40.0).abs() < 0.1, "{length}");
    }
}
