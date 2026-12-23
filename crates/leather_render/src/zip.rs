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
    /// One line for each tape: the teeth, and the direction from the teeth to the leather.
    pub tapes: Vec<Vec<(Vec3, Vec3)>>,
    /// The slider is at the end of the first tape, when the zip is complete.
    pub slider: bool,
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
                (teeth, (place(v(i)) - teeth).normalize_or(Vec3::X))
            });
            tapes.push(tape.collect::<Vec<_>>());
        }
    }
    tapes.retain(|t| t.len() > 1);
    // Two tapes that are near to each other are the two halves of one zip.
    let apart = |a: &[(Vec3, Vec3)], b: &[(Vec3, Vec3)]| {
        let near = |p: &Vec3| b.iter().map(|q| q.0.distance(*p)).fold(f32::INFINITY, f32::min);
        near(&a[a.len() / 2].0).min(near(&a[0].0))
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
        let along = first[first.len() - 1].0 - first[0].0;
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
fn close(tapes: &mut [Vec<(Vec3, Vec3)>]) {
    /// The slider can pull edges together from this distance.
    const NEAR_MM: f32 = 40.0;
    let [first, second] = tapes else { return };
    let to_middle = |tape: &[(Vec3, Vec3)], other: &[(Vec3, Vec3)]| -> Vec<(Vec3, Vec3)> {
        let near = |p: Vec3| {
            let places = other.iter().map(|q| q.0);
            places.min_by(|a, b| a.distance(p).total_cmp(&b.distance(p))).unwrap_or(p)
        };
        let moved = |(teeth, out): &(Vec3, Vec3)| {
            let meets = near(*teeth);
            if meets.distance(*teeth) > NEAR_MM {
                return (*teeth, *out);
            }
            let middle = teeth.midpoint(meets);
            let leather = *teeth + *out * TEETH_MM;
            let out = (leather - middle).normalize_or(*out);
            (middle + out * 0.4, out)
        };
        tape.iter().map(moved).collect()
    };
    // Short parts, so that a long straight tape also has places near the other tape.
    let [a, b] = [&*first, &*second].map(|tape| {
        let mut parts = Vec::new();
        for pair in tape.windows(2) {
            let count = (pair[0].0.distance(pair[1].0) / 4.0).ceil().max(1.0) as usize;
            parts.extend((0..count).map(|i| {
                let part = i as f32 / count as f32;
                // At the end of a zip in a window, the two directions can be opposite.
                let out = pair[0].1.lerp(pair[1].1, part).normalize_or(pair[0].1);
                (pair[0].0.lerp(pair[1].0, part), out)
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
    if let (true, Some([.., (before, _), (end, out)])) =
        (zip.slider, zip.tapes.first().map(|t| &t[..]))
    {
        let ahead = (*end - *before).normalize_or(Vec3::X);
        let up = out.cross(ahead).normalize_or(Vec3::Y);
        let up = if up.y < 0.0 { -up } else { up };
        let turn = Quat::from_mat3(&Mat3::from_cols(ahead, up, ahead.cross(up)));
        let place = Isometry3d::new(*end - ahead * 8.0, turn);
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

fn add_tape(mesh: &mut Builder, line: &[(Vec3, Vec3)]) {
    let n = line.len();
    if n < 2 {
        return;
    }
    let ahead =
        |i: usize| (line[(i + 1).min(n - 1)].0 - line[i.saturating_sub(1)].0).normalize_or(Vec3::X);
    // The two faces of the cloth.
    for face in [1.0, -1.0] {
        let first = mesh.len();
        for (i, (at, out)) in line.iter().enumerate() {
            let up = out.cross(ahead(i)).normalize_or(Vec3::Y);
            let up = if up.y < 0.0 { -up } else { up } * face;
            for mm in [0.6, TAPE_MM] {
                mesh.add((*at + *out * mm + up * 0.3) * MM_TO_WORLD, up, [0.0; 2], [0.0; 2]);
            }
        }
        for i in 0..n as u32 - 1 {
            let k = first + 2 * i;
            let up = {
                let i = i as usize;
                line[i].1.cross(ahead(i)).y * face
            };
            if up > 0.0 {
                mesh.quad(k, k + 1, k + 3, k + 2);
            } else {
                mesh.quad(k, k + 2, k + 3, k + 1);
            }
        }
    }
}

/// `between`: the teeth stand between the teeth of the other tape.
fn add_teeth(mesh: &mut Builder, line: &[(Vec3, Vec3)], between: bool) {
    let mut next = if between { TOOTH_STEP_MM / 2.0 } else { 0.0 };
    let mut start = 0.0;
    for pair in line.windows(2) {
        let (a, b) = (pair[0].0, pair[1].0);
        let length = a.distance(b);
        let ahead = (b - a).normalize_or(Vec3::X);
        while next < start + length {
            let part = (next - start) / length.max(1e-3);
            let out = pair[0].1.lerp(pair[1].1, part).normalize_or(Vec3::Z);
            let up = out.cross(ahead).normalize_or(Vec3::Y);
            let turn = Quat::from_mat3(&Mat3::from_cols(up.cross(out), up, out));
            let place = Isometry3d::new(a.lerp(b, part) + out * 0.6, turn);
            block(mesh, place, Vec3::new(1.2, 2.0, 3.4));
            next += TOOTH_STEP_MM;
        }
        start += length;
    }
}
