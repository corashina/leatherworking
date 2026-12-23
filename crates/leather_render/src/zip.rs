//! A zip: two cloth tapes, metal teeth and a slider.

use bevy::prelude::*;
use leather_core::ecs::MM_TO_WORLD;
use leather_core::{Point, polygon_contains};
use leather_data::{Job, StepKind};

use crate::arrange::PieceDrawing;
use crate::fold::mm;
use crate::garment::SECOND;
use crate::hardware::{Fitted, Metal, What, block, wire};
use crate::piece_mesh::Builder;

/// The tapes lie on the leather. All places are on the bench, in mm.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Zip {
    pub tapes: Vec<Vec<TapeAt>>,
    /// The slider is at the end of the first tape, when the zip is complete.
    pub slider: bool,
}

/// A place on the tape. It goes from the teeth to the edge of the leather, and then lies on the
/// inner side of the leather.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TapeAt {
    pub teeth: Vec3,
    /// The direction from the teeth to the leather.
    pub out: Vec3,
    pub edge: Vec3,
    /// The direction from the edge into the leather.
    pub inward: Vec3,
}

impl TapeAt {
    pub fn moved(&self, place: Isometry3d) -> Self {
        Self {
            teeth: place * self.teeth,
            out: place.rotation * self.out,
            edge: place * self.edge,
            inward: place.rotation * self.inward,
        }
    }
}

const TAPE_MM: f32 = 14.0;
const TOOTH_STEP_MM: f32 = 2.4;
/// The teeth are this far from the edge of the leather.
const TEETH_MM: f32 = 4.6;

/// The zip tapes that are on the pieces. The line of the player is on the edge of the leather.
pub fn zips(job: &Job, drawn: &[PieceDrawing]) -> Vec<Fitted> {
    let mut tapes = Vec::new();
    for drawing in drawn {
        // The second piece of a pair has the mirrored shape of the first.
        let (id, side) = match drawing.id.strip_suffix(SECOND) {
            Some(id) => (id, -1.0),
            None => (drawing.id.as_str(), 1.0),
        };
        let Some(piece) = job.piece(id) else { continue };
        let is_leather = |p: Vec2| {
            let p = Point { x: p.x * side, y: p.y };
            polygon_contains(&piece.outline.0, p)
                && !piece.cutouts.iter().any(|c| polygon_contains(&c.points(), p))
        };
        for (_, line) in drawing.view.lines.iter().filter(|l| l.0 == StepKind::SetZip) {
            let v = |i: usize| Vec2::new(line[i].x, line[i].y);
            let last = line.len().saturating_sub(1);
            let side = |i: usize| {
                (v((i + 1).min(last)) - v(i.saturating_sub(1))).normalize_or(Vec2::X).perp()
            };
            // The leather is on the left side when most places of the line say so.
            let left = (0..line.len()).filter(|i| is_leather(v(*i) + side(*i) * 3.0)).count();
            let sign = if left * 2 >= line.len() { 1.0 } else { -1.0 };
            let place = |p: Vec2| {
                let below = Vec3::new(p.x, -1.2, -p.y);
                Vec3::from((mm(drawing.place) * drawing.extra.form.place(below).0).translation)
            };
            let tape = (0..line.len()).map(|i| {
                let in_leather = side(i) * sign;
                let teeth = place(v(i) - in_leather * TEETH_MM);
                let edge = place(v(i));
                let inner = place(v(i) + in_leather * (TAPE_MM - TEETH_MM));
                let out = (edge - teeth).normalize_or(Vec3::X);
                TapeAt { teeth, out, edge, inward: (inner - edge).normalize_or(out) }
            });
            tapes.push(tape.collect::<Vec<_>>());
        }
    }
    tapes.retain(|t| t.len() > 1);
    // Two tapes that are near to each other are the two halves of one zip.
    let apart = |a: &[TapeAt], b: &[TapeAt]| {
        let near = |p: Vec3| b.iter().map(|q| q.teeth.distance(p)).fold(f32::INFINITY, f32::min);
        near(a[a.len() / 2].teeth).min(near(a[0].teeth))
    };
    let mut zips = Vec::new();
    while !tapes.is_empty() {
        let first = tapes.remove(0);
        let other = (0..tapes.len())
            .min_by(|a, b| apart(&first, &tapes[*a]).total_cmp(&apart(&first, &tapes[*b])));
        let mut pair = vec![first];
        pair.extend(other.map(|other| tapes.remove(other)));
        close(&mut pair);
        // A closed zip that goes away from the player has its slider at the far end.
        let first = &mut pair[0];
        let along = first[first.len() - 1].teeth - first[0].teeth;
        if along.z > 0.5 * along.length() {
            first.reverse();
        }
        let slider = pair.len() > 1;
        let what = What::Zip(Zip { tapes: pair, slider });
        zips.push(Fitted { what, place: Isometry3d::IDENTITY });
    }
    zips
}

/// The teeth of the two tapes meet in the middle, where the edges are near to each other.
fn close(tapes: &mut [Vec<TapeAt>]) {
    /// The slider can pull edges together from this distance.
    const NEAR_MM: f32 = 40.0;
    let [first, second] = tapes else { return };
    let to_middle = |tape: &[TapeAt], other: &[TapeAt]| -> Vec<TapeAt> {
        let near = |p: Vec3| {
            let places = other.iter().map(|q| q.teeth);
            places.min_by(|a, b| a.distance(p).total_cmp(&b.distance(p))).unwrap_or(p)
        };
        let moved = |at: &TapeAt| {
            let meets = near(at.teeth);
            if meets.distance(at.teeth) > NEAR_MM {
                return *at;
            }
            let middle = at.teeth.midpoint(meets);
            let out = (at.edge - middle).normalize_or(at.out);
            TapeAt { teeth: middle + out * 0.4, out, ..*at }
        };
        tape.iter().map(moved).collect()
    };
    // Short parts, so that a long straight tape also has places near the other tape.
    let [a, b] = [&*first, &*second].map(|tape| {
        let mut parts = Vec::new();
        for pair in tape.windows(2) {
            let (from, to) = (pair[0], pair[1]);
            let count = (from.teeth.distance(to.teeth) / 4.0).ceil().max(1.0) as usize;
            parts.extend((0..count).map(|i| {
                let part = i as f32 / count as f32;
                // At the end of a zip in a window, the two directions can be opposite.
                let turn = |a: Vec3, b: Vec3| a.lerp(b, part).normalize_or(a);
                TapeAt {
                    teeth: from.teeth.lerp(to.teeth, part),
                    out: turn(from.out, to.out),
                    edge: from.edge.lerp(to.edge, part),
                    inward: turn(from.inward, to.inward),
                }
            }));
        }
        parts.extend(tape.last());
        parts
    });
    *first = to_middle(&a, &b);
    *second = to_middle(&b, &a);
}

pub fn zip_meshes(zip: &Zip) -> Vec<(Mesh, Metal)> {
    let (mut tape, mut teeth) = (Builder::default(), Builder::default());
    for (side, line) in zip.tapes.iter().enumerate() {
        add_tape(&mut tape, line);
        add_teeth(&mut teeth, line, side % 2 == 1);
    }
    if let (true, Some([.., before, end])) = (zip.slider, zip.tapes.first().map(|t| &t[..])) {
        let ahead = (end.teeth - before.teeth).normalize_or(Vec3::X);
        let up = end.out.cross(ahead).normalize_or(Vec3::Y);
        let up = if up.y < 0.0 { -up } else { up };
        let turn = Quat::from_mat3(&Mat3::from_cols(ahead, up, ahead.cross(up)));
        let place = Isometry3d::new(end.teeth - ahead * 8.0, turn);
        block(
            &mut teeth,
            place * Isometry3d::from_translation(Vec3::Y * 2.0),
            Vec3::new(11.0, 1.2, 9.0),
        );
        block(
            &mut teeth,
            place * Isometry3d::from_translation(Vec3::Y * -1.6),
            Vec3::new(11.0, 1.2, 9.0),
        );
        let bridge = Isometry3d::from_translation(Vec3::new(0.0, 3.4, 0.0));
        block(&mut teeth, place * bridge, Vec3::new(6.0, 1.8, 2.0));
        // The pull hangs back over the teeth.
        let pull: Vec<Vec3> = (0..24)
            .map(|i| (i as f32 / 24.0 * std::f32::consts::TAU).sin_cos())
            .map(|(s, c)| Vec3::new(-11.0 + 10.0 * c, 4.2 - 1.2 * c, 3.0 * s))
            .map(|p| place * p)
            .collect();
        wire(&mut teeth, &pull, |_| 0.8, true);
    }
    vec![(tape.build(), Metal::Cloth), (teeth.build(), Metal::Brass)]
}

fn add_tape(mesh: &mut Builder, line: &[TapeAt]) {
    /// Some cloth always lies on the leather, because the seam holds it.
    const ON_LEATHER_MM: f32 = 3.0;
    let n = line.len();
    if n < 2 {
        return;
    }
    let ahead = |i: usize| {
        let (from, to) = (line[i.saturating_sub(1)], line[(i + 1).min(n - 1)]);
        (to.edge - from.edge).normalize_or((to.teeth - from.teeth).normalize_or(Vec3::X))
    };
    // From the teeth to the edge, and from the edge into the leather.
    let free = |at: &TapeAt| (at.teeth + at.out * 0.6, at.edge);
    let held = |at: &TapeAt| {
        let rest = (TAPE_MM - at.teeth.distance(at.edge)).max(ON_LEATHER_MM);
        (at.edge, at.edge + at.inward * rest)
    };
    let mut strip = |ends: &dyn Fn(&TapeAt) -> (Vec3, Vec3), face: f32| {
        let first = mesh.len();
        for (i, at) in line.iter().enumerate() {
            let (from, to) = ends(at);
            let up = (to - from).cross(ahead(i)).normalize_or(Vec3::Y) * face;
            for p in [from, to] {
                mesh.add((p + up * 0.3) * MM_TO_WORLD, up, [0.0; 2], [0.0; 2]);
            }
        }
        for i in 0..n as u32 - 1 {
            let k = first + 2 * i;
            if face > 0.0 {
                mesh.quad(k, k + 1, k + 3, k + 2);
            } else {
                mesh.quad(k, k + 2, k + 3, k + 1);
            }
        }
    };
    // The two faces of the cloth.
    for face in [1.0, -1.0] {
        strip(&free, face);
        strip(&held, face);
    }
}

/// `between`: the teeth stand between the teeth of the other tape.
fn add_teeth(mesh: &mut Builder, line: &[TapeAt], between: bool) {
    let mut next = if between { TOOTH_STEP_MM / 2.0 } else { 0.0 };
    let mut start = 0.0;
    for pair in line.windows(2) {
        let (a, b) = (pair[0].teeth, pair[1].teeth);
        let length = a.distance(b);
        let ahead = (b - a).normalize_or(Vec3::X);
        while next < start + length {
            let part = (next - start) / length.max(1e-3);
            let out = pair[0].out.lerp(pair[1].out, part).normalize_or(Vec3::Z);
            let up = out.cross(ahead).normalize_or(Vec3::Y);
            let turn = Quat::from_mat3(&Mat3::from_cols(up.cross(out), up, out));
            let place = Isometry3d::new(a.lerp(b, part) + out * 0.6, turn);
            block(mesh, place, Vec3::new(1.2, 2.0, 3.4));
            next += TOOTH_STEP_MM;
        }
        start += length;
    }
}

#[cfg(test)]
mod tests {
    use craft::ItemWork;
    use craft::robot::{Player, finish};

    use super::*;
    use crate::finished;

    #[test]
    fn the_tape_of_a_closed_wallet_stays_below_the_leather() {
        let mut work = ItemWork::start("zip_wallet", "veg_tan", "AB").unwrap();
        finish(&mut work, &Player::PERFECT);
        let item = finished(&work).item;
        let (low, high) = item.bounds().unwrap();
        let (low, high) = (low.y / MM_TO_WORLD, high.y / MM_TO_WORLD);
        let zips = item.fitted.iter().filter_map(|part| match &part.what {
            What::Zip(zip) => Some(zip),
            _ => None,
        });
        let tapes: Vec<&TapeAt> = zips.flat_map(|zip| zip.tapes.iter().flatten()).collect();
        assert!(!tapes.is_empty());
        for at in tapes {
            // The leather is thicker than 0.5 mm.
            for p in [at.teeth, at.edge, at.edge + at.inward * (TAPE_MM - TEETH_MM)] {
                assert!((low + 0.5..high - 0.5).contains(&p.y), "{} of {low} to {high}", p.y);
            }
        }
    }
}
