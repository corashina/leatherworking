//! Steel letter stamps and the block that holds the set.

use bevy::color::Color;
use bevy::math::{EulerRot, Quat, Vec2, Vec3};
use bevy::transform::components::Transform;

use super::striking::{battered, hammered, lying};
use crate::model::ToolModel;
use crate::noise::Rng;
use crate::outline::{Outline, circle, rounded_rect};
use crate::shape::{Mark, Shape};
use crate::surface::Surface;
use crate::text;

/// The length of a stamp, in cm.
const LENGTH: f32 = 6.5;
/// The thickness of the rod.
const THICK: f32 = 0.8;
/// How far the letter comes out of the lower face.
const RAISE: f32 = 0.10;
/// Half of the thickness at the letter on the side of the rod.
const HALF: f32 = THICK / 2.0;

/// The mirror-image letter. Its face is at y = 0 and its foot is at y = `RAISE`.
fn face_letter(c: char) -> Shape {
    // The line is wide at the foot and narrow at the face.
    let (height, line) = (0.64, 0.150);
    // The kit puts the middle of a narrow letter at the origin. A wide line needs a shift.
    let shift = (height / 6.0 - line / 6.0) * 2.0 + line / 2.0 - text::width("A", height) / 2.0;
    text::raised(&c.to_string(), height, line, RAISE + 0.01)
        .moved(-shift, 0.0, 0.0)
        // Sharp corners, as at the top of A, become flat at the height of the other letters.
        .bent(|p| {
            let limit = height / 2.0 - 0.028 * p.z / RAISE;
            Vec3::new(p.x, p.y.clamp(-limit, limit), p.z)
        })
        // The kit letter grows to +Z. Turn it over without a turn of the letter: a mirror image.
        .placed(Transform::from_scale(Vec3::new(1.0, 1.0, -1.0)))
        .turned_x(-90.0)
        .moved(0.0, RAISE + 0.01, 0.0)
}

/// The sides are not fully flat: the middle is a little higher. `across` is from -1 to 1.
fn crown(across: f32) -> f32 {
    0.012 * (1.0 - across * across).max(0.0)
}

/// The rod with a thin lower end and a used upper end, and its face for the hammer.
fn rod(seed: u64) -> (Shape, Shape) {
    // (height, half of the thickness, round of the long edges)
    let mut levels = vec![
        (RAISE, 0.0, 0.0),
        (RAISE, 0.30, 0.03),
        (RAISE, 0.352, 0.03),
        (RAISE + 0.006, 0.364, 0.04),
        (RAISE + 0.022, 0.370, 0.05),
        (0.55, 0.378, 0.06),
    ];
    levels.extend((0..=6).map(|i| {
        let t = i as f32 / 6.0;
        (0.62 + 0.38 * t, 0.379 + (HALF - 0.379) * t * t * (3.0 - 2.0 * t), 0.06 + 0.02 * t)
    }));
    let top = LENGTH;
    levels.extend([
        (top - 0.50, HALF, 0.08),
        (top - 0.30, HALF + 0.004, 0.09),
        (top - 0.17, HALF + 0.018, 0.10),
        (top - 0.10, HALF + 0.022, 0.11),
        (top - 0.055, HALF + 0.012, 0.12),
        (top - 0.025, HALF - 0.012, 0.12),
        (top - 0.008, HALF - 0.045, 0.11),
    ]);
    let side_levels = levels.len();
    levels.extend((0..=8).map(|i| {
        let t = 1.0 - i as f32 / 8.0;
        (top - 0.008 + 0.012 * (1.0 - t * t), (HALF - 0.045) * t, 0.11 * t)
    }));
    let rings: Vec<Vec<Vec3>> = levels
        .iter()
        .map(|&(y, half, round)| {
            let corners = [(1.0, 1.0), (-1.0, 1.0), (-1.0, -1.0), (1.0, -1.0)];
            let mut ring = Vec::new();
            for (k, (sx, sz)) in corners.into_iter().enumerate() {
                let centre = Vec2::new(sx, sz) * (half - round);
                let quarter = std::f32::consts::FRAC_PI_2;
                for i in 0..=5 {
                    let a = quarter * (k as f32 + i as f32 / 5.0);
                    let p = centre + Vec2::from_angle(a) * round;
                    ring.push(Vec3::new(p.x, y, p.y));
                }
                // Points along the side, for the dents.
                let next = Vec2::from(corners[(k + 1) % 4]) * (half - round);
                let out = Vec2::from_angle(quarter * (k as f32 + 1.0));
                for i in 1..6 {
                    let t = i as f32 / 6.0;
                    let high = crown(2.0 * t - 1.0) * (half / HALF).powi(2);
                    let p = centre.lerp(next, t) + out * (round + high);
                    ring.push(Vec3::new(p.x, y, p.y));
                }
            }
            // `skin` needs this direction for faces that look outward.
            ring.reverse();
            ring
        })
        .collect();
    let hit = |s| battered(s, HALF, top, seed, 0.30);
    (hit(Shape::skin(&rings[..side_levels])), hit(Shape::skin(&rings[side_levels..])))
}

/// The letter on the side of the rod, for the eyes of the user.
fn side_letter(c: char) -> Shape {
    text::raised(&c.to_string(), 0.42, 0.062, 0.0075)
        .marked(|_, m| Mark { dirt: -1.0, ..m })
        // The side is not fully flat. The foot of the letter goes a little into the steel.
        .moved(0.0, LENGTH - 0.95, HALF + 0.006)
}

fn plated() -> Surface {
    Surface::chrome()
        .colors(Color::srgb(0.87, 0.88, 0.89), Color::srgb(0.42, 0.38, 0.34))
        .roughness(0.19)
        .relief(0.3)
        .age(0.4)
}

fn paint_in_letter() -> Surface {
    Surface::ink().colors(Color::srgb(0.035, 0.035, 0.04), Color::srgb(0.30, 0.30, 0.30)).age(0.5)
}

/// One steel letter stamp. The origin is the middle of the letter face.
/// Seen from above, its print reads to +X, and the top of the letter is at -Z.
pub fn stamp(c: char) -> ToolModel {
    let seed = c as u64;
    let tone = (seed % 17) as f32 / 17.0;
    let (rod, top) = rod(seed);
    let rod = rod.marked(|p, m| {
        // Old dye stays between the letter and the edge of the lower face.
        let low = if p.y < RAISE + 0.01 { 0.85 } else { 0.0 };
        Mark { dirt: (m.dirt + low).min(1.0), ..m }
    });
    let face = face_letter(c).marked(|p, m| Mark {
        // The face is bright from use. A dirt below 0 keeps the joints clean.
        wear: if p.y < 1e-3 { 1.0 } else { m.wear },
        dirt: if p.y < 1e-3 { -1.0 } else { 0.9 },
        ..m
    });
    ToolModel::default()
        .part("rod", plated().seed(tone), rod)
        .part(
            "face",
            Surface::polished_steel().along(Vec3::X).relief(0.2).age(0.45).seed(tone),
            face,
        )
        .part("hit_face", hammered().seed(tone), top)
        .part("mark", paint_in_letter().seed(tone), side_letter(c))
        .lies(lying(0.0))
        .view("face", Vec3::new(0.0, 0.2, 0.0), Vec3::new(0.0, -1.0, 0.7), 1.7)
        .view("side", Vec3::new(0.0, 0.5, 0.0), Vec3::new(0.7, 0.1, 1.0), 2.4)
        .view("mark", Vec3::new(0.0, 5.7, 0.0), Vec3::new(0.45, 0.55, 1.0), 2.8)
}

/// From one hole of the block to the next: along X and along Z.
const STEP: Vec2 = Vec2::new(1.42, 1.72);
const BLOCK: Vec3 = Vec3::new(14.0, 3.3, 5.9);
const HOLE_FLOOR: f32 = 0.7;

/// The middle of the hole of each letter, seen from above. A is at the back left.
fn hole(index: usize) -> Vec2 {
    let row = index / 9;
    let in_row = if row == 2 { 8 } else { 9 };
    let x = (index % 9) as f32 - (in_row as f32 - 1.0) / 2.0;
    Vec2::new(x * STEP.x, (row as f32 - 1.0) * STEP.y - 0.16)
}

fn block() -> Shape {
    let size = Vec2::new(BLOCK.x, BLOCK.z);
    let outer = rounded_rect(Vec2::ZERO, size, 0.22, 10);
    let holes = Outline {
        outer: outer.clone(),
        // The outline is seen from above: its y side goes to -Z.
        holes: (0..26).map(|i| circle(hole(i) * Vec2::new(1.0, -1.0), 0.585, 44)).collect(),
    };
    // (distance inward, height)
    let top = BLOCK.y;
    let upper = [
        (0.0, HOLE_FLOOR),
        (0.0, top - 0.055),
        (0.009, top - 0.026),
        (0.027, top - 0.008),
        (0.055, top),
    ];
    let lower = [(0.05, 0.0), (0.015, 0.015), (0.0, 0.05), (0.0, HOLE_FLOOR)];
    Shape::extrude_levels(&holes, &upper)
        .and(Shape::extrude_levels(&Outline::new(outer), &lower))
        .turned_x(-90.0)
        .marked(|p, m| {
            // It is dark in the holes.
            let near =
                (0..26).map(|i| hole(i).distance(Vec2::new(p.x, p.z))).fold(f32::MAX, f32::min);
            let deep = if near < 0.60 { ((top - p.y) * 1.3).clamp(0.0, 1.0) } else { 0.0 };
            Mark { dirt: (m.dirt + deep).min(1.0), ..m }
        })
}

/// The full set, A to Z, in a dark wooden block. The origin is the middle of the lower face.
pub fn letter_stamps() -> ToolModel {
    let mut rng = Rng::new(42);
    let [mut rods, mut tops, mut marks, mut names] = std::array::from_fn(|_| Shape::default());
    for (i, c) in ('A'..='Z').enumerate() {
        let at = hole(i);
        // Two stamps stand higher, because a hand pushed them back too fast.
        let up = match c {
            'F' => 0.75,
            'S' => 0.42,
            _ => 0.03 * rng.unit(),
        };
        let lean = if up > 0.1 { 2.2 } else { 0.9 };
        let turn = Quat::from_euler(
            EulerRot::YXZ,
            (rng.signed() * 9.0).to_radians(),
            (rng.signed() * lean).to_radians(),
            (rng.signed() * lean).to_radians(),
        );
        let place = Transform::from_xyz(
            at.x + 0.02 * rng.signed(),
            HOLE_FLOOR - RAISE + up,
            at.y + 0.02 * rng.signed(),
        )
        .with_rotation(turn);
        let (side, top) = rod(c as u64);
        rods.add(side.placed(place));
        tops.add(top.placed(place));
        marks.add(side_letter(c).placed(place));
        // The same letter is burnt into the wood in front of the hole.
        names.add(text::raised(&c.to_string(), 0.30, 0.045, 0.0015).turned_x(-90.0).moved(
            at.x,
            BLOCK.y,
            at.y + 0.80,
        ));
    }
    ToolModel::default()
        .part(
            "block",
            Surface::walnut()
                .along(Vec3::X)
                .colors(Color::srgb(0.34, 0.205, 0.125), Color::srgb(0.17, 0.09, 0.052))
                .gloss(0.35)
                .age(0.5)
                .seed(0.33),
            block(),
        )
        .part("stamps", plated().seed(0.2), rods)
        .part("hit_faces", hammered().seed(0.4), tops)
        .part("marks", paint_in_letter().seed(0.6), marks)
        .part(
            "names",
            Surface::ink()
                .colors(Color::srgb(0.012, 0.007, 0.005), Color::srgb(0.03, 0.016, 0.01))
                .roughness(1.0),
            names,
        )
        .view("letters", Vec3::new(-1.6, 5.6, 0.6), Vec3::new(-0.25, 0.75, 1.0), 6.0)
        .view("tops", Vec3::new(2.4, 7.0, -0.5), Vec3::new(0.45, 1.0, 0.6), 4.5)
        .view("wood", Vec3::new(5.2, 3.2, 2.2), Vec3::new(0.5, 0.75, 1.0), 5.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The area of the letter face (at y = 0) at a place of the print, seen from above.
    /// `right` goes to +X and `up` goes to -Z.
    fn touches(c: char, right: f32, up: f32) -> bool {
        let done = face_letter(c).finish();
        let at = Vec2::new(right, -up);
        done.triangles.iter().any(|t| {
            let p = t.map(|i| done.positions[i as usize]);
            if p.iter().any(|q| q.y.abs() > 1e-4) {
                return false;
            }
            let q = p.map(|v| Vec2::new(v.x, v.z));
            let side = |a: Vec2, b: Vec2| (b - a).perp_dot(at - a);
            let s = [side(q[0], q[1]), side(q[1], q[2]), side(q[2], q[0])];
            s.iter().all(|v| *v >= 0.0) || s.iter().all(|v| *v <= 0.0)
        })
    }

    #[test]
    fn the_print_reads_correctly_from_above() {
        // L has its corner at the lower left.
        assert!(touches('L', -0.16, -0.1) && touches('L', 0.05, -0.25));
        assert!(!touches('L', 0.16, 0.1) && !touches('L', 0.05, 0.25));
        // F has its arms at the upper right.
        assert!(touches('F', -0.16, -0.2) && touches('F', 0.05, 0.25));
        assert!(!touches('F', 0.16, -0.2) && !touches('F', 0.05, -0.25));
    }

    #[test]
    fn faces_point_outward_and_down() {
        for c in ('A'..='Z').chain(['Ñ']) {
            let s = face_letter(c);
            assert!(s.volume() > 0.0, "{c}");
            let done = s.finish();
            let down = done.positions.iter().zip(&done.normals).filter(|(p, _)| p.y < 1e-4);
            assert!(down.clone().count() > 0 && down.clone().any(|(_, n)| n.y < -0.9), "{c}");
            let tool = stamp(c);
            let (low, high) = tool.bounds(Quat::IDENTITY);
            assert!(low.y.abs() < 1e-4 && (high.y - LENGTH).abs() < 0.05, "{c}: {low} {high}");
            // The letter does not go over the edge of the lower face.
            let (low, high) = tool.parts[1].shape.bounds();
            assert!(low.x.min(low.z) > -0.37 && high.x.max(high.z) < 0.37, "{c}: {low} {high}");
        }
    }

    #[test]
    fn the_set_is_not_too_heavy() {
        let n = letter_stamps().triangle_count();
        assert!(n < 150_000, "{n}");
    }
}
