//! A finished boot has the shape of its last. x goes to the outer side of the foot, y goes up, and
//! z goes to the toe. 0,0,0 is on the ground below the middle of the sole. All lengths are in mm.

use std::f32::consts::FRAC_PI_2;

use bevy::prelude::*;
use leather_core::{Point, nearest_on_path, path_length, point_along};
use leather_data::{Job, Piece, shape::bounds};

use crate::arrange::PieceDrawing;
use crate::assembly::line_piece;
use crate::fold::{mm, world};
use crate::form::{Skin, mirrored};
use crate::garment::{add_second, trim, v};
use crate::hardware::{Fitted, What};

/// The roundness of the last from the sole to its top. 2.0 is an ellipse.
const ROUND: f32 = 2.5;
/// The leather goes around the insole at this distance.
const AROUND_MM: f32 = 3.0;
const HALF_INSOLE_MM: i32 = 136;
/// The top line of the foot: z and height.
const TOP: [[f32; 2]; 12] = [
    [-160.0, 600.0],
    [-80.0, 260.0],
    [-50.0, 170.0],
    [-20.0, 114.0],
    [5.0, 88.0],
    [32.0, 70.0],
    [66.0, 56.0],
    [95.0, 47.0],
    [118.0, 40.0],
    [132.0, 31.0],
    [139.0, 18.0],
    [142.0, 0.0],
];
/// The back line of the foot: height and z.
const BACK: [[f32; 2]; 5] =
    [[0.0, -138.0], [25.0, -141.0], [55.0, -134.0], [80.0, -127.0], [115.0, -124.0]];
/// The top of the front piece, and the place on the piece that lies there.
const FRONT_TOP: f32 = 32.0;
const FRONT_AT: f32 = 52.0;
/// A length on the side piece gives this height.
const RISE: f32 = 0.9;
/// The space between the two lace edges.
const LACED_MM: f32 = 9.0;
const HEEL_FRONT: f32 = -68.0;
const FLAT_FROM: f32 = 25.0;
const EDGE_MM: f32 = 12.0;
/// A hole nearer to the seam than this is a hole of the seam.
const NEAR_SEAM_MM: f32 = 2.0;
/// Half of the distance between the two boots.
const ASIDE_MM: f32 = 72.0;
/// The part of the row for the shape.
const STEP_MM: f32 = 3.0;

fn smooth(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

/// A smooth line through places. The places are in order.
fn on_line(line: &[[f32; 2]], x: f32) -> f32 {
    let last = line.len() - 1;
    let i = line.iter().position(|p| p[0] > x).unwrap_or(last).clamp(1, last);
    let slope = |i: usize| {
        let (a, b) = (line[i.saturating_sub(1)], line[(i + 1).min(last)]);
        (b[1] - a[1]) / (b[0] - a[0])
    };
    let ([x0, y0], [x1, y1]) = (line[i - 1], line[i]);
    let wide = x1 - x0;
    let t = ((x - x0) / wide).clamp(0.0, 1.0);
    let (t2, t3) = (t * t, t * t * t);
    (2.0 * t3 - 3.0 * t2 + 1.0) * y0
        + (t3 - 2.0 * t2 + t) * wide * slope(i - 1)
        + (3.0 * t2 - 2.0 * t3) * y1
        + (t3 - t2) * wide * slope(i)
}

struct Last {
    /// The middle and half of the width of the insole, for each mm from its heel to its toe.
    insole: Vec<(f32, f32)>,
    /// The height of the heel, and of the sole.
    heel: f32,
    sole: f32,
}

impl Last {
    fn of(job: &Job) -> Option<Self> {
        let thick = |id: &str| job.piece(id).map(|p| job.thickness_mm(p));
        let heel = job.pieces().filter(|p| p.id.starts_with("heel_layer"));
        let outline = &job.piece("insole")?.outline.0;
        let across = |mm: i32| {
            let z = mm as f32;
            let n = outline.len();
            let cross = (0..n).filter_map(|i| {
                let (a, b) = (outline[i], outline[(i + 1) % n]);
                let part = (z - a.y) / (b.y - a.y);
                // The outer side is at -x on the insole.
                ((a.y > z) != (b.y > z)).then(|| -(a.x + (b.x - a.x) * part))
            });
            let ends = cross.fold((f32::MAX, f32::MIN), |(low, high), x| (low.min(x), high.max(x)));
            ((ends.0 + ends.1) / 2.0, (ends.1 - ends.0) / 2.0)
        };
        Some(Self {
            insole: (-HALF_INSOLE_MM..=HALF_INSOLE_MM).map(across).collect(),
            heel: heel.map(|p| job.thickness_mm(p)).sum(),
            sole: thick("outsole")?,
        })
    }

    /// The bottom of the sole. It goes down from the heel to the front.
    fn ground(&self, z: f32) -> f32 {
        let down = smooth((z - HEEL_FRONT) / (FLAT_FROM - HEEL_FRONT));
        self.heel * (1.0 - down) + 5.0 * smooth((z - 80.0) / 90.0)
    }

    /// The middle and half of the width of the foot on the sole.
    fn width(&self, z: f32) -> (f32, f32) {
        let end = HALF_INSOLE_MM as f32;
        // Near its ends, the foot is round.
        let (inside, round) = if z > end - 20.0 {
            (end - 20.0, ((z - end + 20.0) / (20.0 + AROUND_MM + 2.0)).clamp(0.0, 1.0))
        } else if z < 26.0 - end {
            (26.0 - end, ((26.0 - end - z) / (26.0 + AROUND_MM + 2.0)).clamp(0.0, 1.0))
        } else {
            (z, 0.0)
        };
        let i = (inside + end) as usize;
        let part = (inside + end).fract();
        let ((a, a_half), (b, b_half)) = (self.insole[i], self.insole[i + 1]);
        let half = a_half + (b_half - a_half) * part + AROUND_MM;
        (a + (b - a) * part, half * (1.0 - round * round).sqrt())
    }

    /// Half of the width at a height.
    fn half(&self, z: f32, height: f32) -> f32 {
        let back = on_line(&BACK, height);
        // The back of the shaft is not above the back of the heel.
        let on_sole = z - (back - BACK[0][1]) * (1.0 - smooth((z - back) / 90.0));
        let shaft = 1.0 + 0.2 * smooth(height / 90.0) * smooth((20.0 - z) / 60.0);
        let part = (height / on_line(&TOP, z).max(0.1)).clamp(0.0, 1.0);
        self.width(on_sole).1 * shaft * (1.0 - part.powf(ROUND)).powf(1.0 / ROUND)
    }

    /// The outer half of the foot at a height, from the back to the top line.
    fn ring(&self, height: f32) -> Vec<Point> {
        let back = on_line(&BACK, height) - 1.9;
        let mut ring = vec![Point { x: self.width(back + 4.0).0, y: back }];
        let mut z = back;
        loop {
            // Small steps where the back and the toe are round.
            let is_round = z < back + 16.0 || z > HALF_INSOLE_MM as f32 - 20.0;
            z += if is_round { 0.8 } else { STEP_MM };
            let half = self.half(z, height);
            if z > 142.0 || (half <= 0.1 && z > back + 30.0) {
                break;
            }
            ring.push(Point { x: half, y: z });
        }
        ring[0].x = 0.0;
        ring.push(Point { x: 0.0, y: z.min(142.0) });
        ring
    }

    fn place(&self, x: f32, height: f32, z: f32, side: f32) -> Vec3 {
        let up = height + self.ground(z) + self.sole;
        Vec3::new(self.width(z).0 + x * side, up, z)
    }

    /// The height of the front of the foot. `out`: the part of the way from its top to the sole.
    /// It is exactly 0.0 at the sole, also where the toe is round.
    fn front_height(&self, z: f32, out: f32) -> f32 {
        let down = |out: f32| (1.0 - out.powf(ROUND)).max(0.0).powf(1.0 / ROUND);
        // The top line has the same round end. Without it, the line stays high up to the toe.
        let toe = TOP[TOP.len() - 1][0];
        let z = z.min(toe - 3.0);
        let on_top = ((z - FRONT_TOP) / (toe - FRONT_TOP)).max(0.0);
        on_line(&TOP, z) / down(on_top) * down(out)
    }

    /// The side piece goes from the back seam to the laces. `side`: 1.0 for the outer side.
    fn quarter(&self, outline: &[Point], side: f32) -> Skin {
        let (low, high) = bounds(outline);
        let (low, high) = (v(low), v(high));
        let ends = |y: f32| {
            let n = outline.len();
            // Above the end of the back seam and of the lace edge, the ends stay.
            let y = y.clamp(low.y + 0.5, high.y - 8.0);
            let cross = (0..n).filter_map(|i| {
                let (a, b) = (outline[i], outline[(i + 1) % n]);
                let part = (y - a.y) / (b.y - a.y);
                ((a.y > y) != (b.y > y)).then_some((a.x + (b.x - a.x) * part) * side)
            });
            cross.fold((f32::MAX, f32::MIN), |(low, high), x| (low.min(x), high.max(x)))
        };
        let row = |y: f32| {
            let height = ((y - low.y) * RISE).max(0.0);
            let ring = self.ring(height);
            let long = path_length(&ring);
            (height, ring, long, ends(y))
        };
        Skin::new(low, high, row, |(height, ring, long, (front, back)), p| {
            let (height, long) = (*height, *long);
            let most = (long - LACED_MM / 2.0) / (back - front).max(1.0);
            let along = (back - p.x * side) * most.min(1.0);
            let at = point_along(ring, along.clamp(0.0, long));
            // The back seam closes the last. Beyond it, the leather goes straight on.
            let over = along.min(0.0);
            self.place(at.x + over, height, at.y, side)
        })
    }

    /// The front piece goes over the toe.
    fn vamp(&self, outline: &[Point]) -> Skin {
        let (low, high) = bounds(outline);
        // The lower edge of the piece, from +x around the toe to -x.
        let at_angle = |angle: f32| {
            let ahead = Vec2::new(angle.cos(), -angle.sin());
            let n = outline.len();
            let start = Vec2::Y * FRONT_AT;
            let hits = (0..n).filter_map(|i| {
                let (a, b) = (v(outline[i]) - start, v(outline[(i + 1) % n]) - start);
                let (s, t) = (ahead.perp_dot(a), ahead.perp_dot(b));
                ((s > 0.0) != (t > 0.0)).then(|| (a + (b - a) * (s / (s - t))).dot(ahead))
            });
            hits.fold(0.0, f32::max).max(1.0)
        };
        let count = 90;
        let angle = |i: usize| i as f32 / count as f32 * 2.0 * FRAC_PI_2;
        let edge: Vec<Vec2> = (0..=count)
            .map(|i| Vec2::new(angle(i).cos(), -angle(i).sin()) * at_angle(angle(i)))
            .collect();
        let mut along = vec![0.0];
        for pair in edge.windows(2) {
            along.push(along[along.len() - 1] + pair[0].distance(pair[1]));
        }
        // The edge of the sole from the outer side around the toe to the inner side.
        let outer: Vec<Point> = self.ring(0.0).into_iter().filter(|p| p.y > 4.0).collect();
        let inner = outer.iter().rev().skip(1).map(|p| Point { x: -p.x, y: p.y });
        let sole: Vec<Point> = outer.iter().copied().chain(inner).collect();
        let long = path_length(&sole);
        Skin::new(
            v(low),
            v(high),
            |_| (),
            |_, p| {
                let from = Vec2::new(p.x, p.y.min(FRONT_AT) - FRONT_AT);
                let angle = (-from.y).atan2(from.x).clamp(0.0, 2.0 * FRAC_PI_2);
                let k = angle / (2.0 * FRAC_PI_2) * count as f32;
                let i = (k as usize).min(count - 1);
                let part = (along[i] + (along[i + 1] - along[i]) * (k - i as f32)) / along[count];
                let to = point_along(&sole, part * long);
                // The edge goes a little below the foot. So no gap shows above the sole.
                let away = from.length() / at_angle(angle) * 1.02;
                let below = (away - 1.0).max(0.0) * at_angle(angle);
                let out = (away.min(1.0) * FRAC_PI_2).sin().powf(2.0 / ROUND);
                let (x, z) = (to.x * out, FRONT_TOP + (to.y - FRONT_TOP) * out);
                // The part behind the centre goes back below the tongue.
                let behind = (p.y - FRONT_AT).max(0.0);
                let z = z - behind * 0.8;
                self.place(x, self.front_height(z, out) - below, z, 1.0)
            },
        )
    }

    /// The tongue goes up below the laces.
    fn tongue(&self, outline: &[Point], start: f32) -> Skin {
        let (low, high) = bounds(outline);
        let row = |y: f32| {
            let height = on_line(&TOP, FRONT_TOP + 12.0) + (y - start) * 0.72;
            let height = height.clamp(20.0, 122.0);
            let mut ring = self.ring(height);
            ring.reverse();
            (height, ring)
        };
        Skin::new(v(low), v(high), row, |(height, ring), p| {
            let at = point_along(ring, p.x.abs());
            self.place(at.x, *height, at.y, p.x.signum())
        })
    }

    fn outsole(&self, outline: &[Point]) -> Skin {
        let (low, high) = bounds(outline);
        let row = |y: f32| self.ground(y) + self.sole;
        Skin::new(v(low), v(high), row, |height, p| Vec3::new(p.x, *height, p.y))
    }
}

/// The parts that nobody can see in the complete boot.
fn is_inside(id: &str) -> bool {
    ["counter", "toe_piece", "insole", "vamp_lining"].contains(&id)
}

/// Puts the pieces of a complete boot around the last.
pub fn close_boots(job: &Job, others: &mut Vec<Vec<&Piece>>, group: &mut Vec<PieceDrawing>) {
    let (Some(last), Some(_)) = (Last::of(job), job.piece("vamp")) else { return };
    others.retain(|other| !other.iter().all(|p| is_inside(&p.id)));
    group.retain(|d| !is_inside(&d.id));
    let joins: Vec<_> = ["back", "back_lining"]
        .iter()
        .filter_map(|id| job.seam(id))
        .flat_map(|seam| &seam.lines)
        .filter_map(|line| Some((vec![line_piece(line).into()], job.line(line)?)))
        .collect();
    group.iter_mut().for_each(|drawing| trim(drawing, &joins, EDGE_MM));

    // The side pieces show their seams with the front piece. The front piece does not show them
    // again, and it does not show the part behind them.
    let on_vamp = |seam: &str| -> Option<Vec<Point>> {
        let line = &job.seam(seam)?.lines[0];
        let find = |id: &str| group.iter().find(|d| d.id == id).map(|d| mm(d.place));
        let to_vamp = find("vamp")?.inverse() * find(line_piece(line))?;
        let moved = |p: &Point| {
            let at = to_vamp * Vec3::new(p.x, 0.0, -p.y);
            Point { x: at.x, y: -at.z }
        };
        Some(job.line(line)?.iter().map(moved).collect())
    };
    let joins: Vec<_> = ["join_out", "join_in"].iter().filter_map(|id| on_vamp(id)).collect();
    if let Some(vamp) = group.iter_mut().find(|d| d.id == "vamp") {
        let below_side = |p: &Point| {
            let on_side = joins.iter().filter(|line| line[0].x * p.x > 0.0);
            let near = on_side.filter_map(|line| nearest_on_path(*p, line));
            let near = near.min_by(|a, b| a.distance_mm.total_cmp(&b.distance_mm));
            near.is_some_and(|hit| hit.distance_mm < NEAR_SEAM_MM || p.y > hit.at.y)
                && p.x.abs() > 30.0
        };
        vamp.view.holes.retain(|hole| !below_side(&hole.at));
        vamp.view.stitches.retain(|(a, b, _)| !below_side(a) && !below_side(b));
        vamp.view.lines.retain(|(_, line)| !line.iter().any(below_side));
    }

    let skin = |id: &str| -> Option<(Isometry3d, Skin)> {
        let drawing = group.iter().find(|d| d.id == id)?;
        let outline = &drawing.view.outline;
        let skin = match id {
            "quarter_out" => last.quarter(outline, 1.0),
            "quarter_in" => last.quarter(outline, -1.0),
            "vamp" => last.vamp(outline),
            "tongue" => last.tongue(outline, bounds(outline).0.y),
            _ => last.outsole(outline),
        };
        Some((mm(drawing.place), skin))
    };
    let hosts = ["quarter_out", "quarter_in", "vamp", "tongue", "outsole"];
    let skins: Vec<_> = hosts.iter().filter_map(|id| Some((*id, skin(id)?))).collect();
    let layers = job.pieces().filter(|p| p.id.starts_with("heel_layer")).count();
    for drawing in group.iter_mut() {
        if let Some(n) = drawing.id.strip_prefix("heel_layer_") {
            // Layer 1 is below the sole, and the last layer is on the ground.
            let above = layers - n.parse::<usize>().unwrap_or(1).min(layers);
            let thick = drawing.view.thickness_mm;
            let over = Quat::from_rotation_x(std::f32::consts::PI);
            let at = Vec3::new(0.0, (above + 1) as f32 * thick, -107.0);
            drawing.place = world(Isometry3d::new(at, over));
            continue;
        }
        let host = drawing.id.strip_suffix("_lining").unwrap_or(&drawing.id);
        let Some((_, (place, skin))) = skins.iter().find(|s| s.0 == host) else { continue };
        let to_host = place.inverse() * mm(drawing.place);
        drawing.extra.form.skin(to_host, skin.clone());
        drawing.place = world(to_host);
    }
    let aside = world(Isometry3d::from_translation(Vec3::X * ASIDE_MM));
    group.iter_mut().for_each(|drawing| drawing.place = aside * drawing.place);
    add_second(job, group);
}

/// The other boot has the same eyelets. Each boot gets its lace.
pub fn lace_boots(job: &Job, fitted: &mut Vec<Fitted>) {
    if job.piece("vamp").is_none() || job.piece("outsole").is_none() {
        return;
    }
    let is_eyelet =
        |f: &&Fitted| f.is("lace_eyelet_5") && f.place.rotation.mul_vec3(Vec3::Y).y > 0.0;
    let eyelets: Vec<(Vec3, Vec3)> = (fitted.iter().filter(is_eyelet))
        .map(|f| (Vec3::from(mm(f.place).translation), f.place.rotation * Vec3::Y))
        .collect();
    fitted.retain(|f| !f.is("boot_lace_90"));
    let [outer, inner] = [1.0, -1.0].map(|side| {
        let on_side = |p: &&(Vec3, Vec3)| (p.0.x - ASIDE_MM) * side > 0.0;
        let mut row: Vec<(Vec3, Vec3)> = eyelets.iter().filter(on_side).copied().collect();
        row.sort_by(|a, b| a.0.y.total_cmp(&b.0.y));
        row.dedup_by(|a, b| a.0.distance(b.0) < 4.0);
        row
    });
    if outer.len() == inner.len() && outer.len() > 1 {
        let place = Isometry3d::IDENTITY;
        fitted.push(Fitted { what: What::Lace(lace(&outer, &inner)), place });
    }
    let more: Vec<Fitted> = (fitted.iter())
        .map(|f| match &f.what {
            What::Lace(lines) => {
                let line =
                    |l: &Vec<Vec3>| l.iter().map(|p| *p * Vec3::new(-1.0, 1.0, 1.0)).collect();
                Fitted { what: What::Lace(lines.iter().map(line).collect()), place: f.place }
            }
            what => Fitted { what: what.clone(), place: mirrored(f.place) },
        })
        .collect();
    fitted.extend(more);
}

/// A bar at the lowest eyelets, a cross between the others, and a bow at the top.
fn lace(outer: &[(Vec3, Vec3)], inner: &[(Vec3, Vec3)]) -> Vec<Vec<Vec3>> {
    let above = |p: &(Vec3, Vec3), by: f32| p.0 + p.1 * by;
    let over = |a: &(Vec3, Vec3), b: &(Vec3, Vec3), by: f32| -> Vec<Vec3> {
        let up = (a.1 + b.1).normalize_or(Vec3::Y);
        let place = |i: i32| {
            let part = i as f32 / 12.0;
            above(a, 0.6).lerp(above(b, 0.6), part) + up * by * (part * std::f32::consts::PI).sin()
        };
        (0..=12).map(place).collect()
    };
    let mut lines = vec![over(&outer[0], &inner[0], 2.0)];
    for i in 1..outer.len() {
        lines.push(over(&outer[i - 1], &inner[i], 2.2));
        lines.push(over(&inner[i - 1], &outer[i], 4.0));
    }
    let (a, b) = (&outer[outer.len() - 1], &inner[inner.len() - 1]);
    lines.push(over(a, b, 3.0));
    let up = (a.1 + b.1).normalize_or(Vec3::Y);
    let knot = a.0.midpoint(b.0) + up * 5.0;
    let x = (a.0 - b.0).normalize_or(Vec3::X);
    let down = x.cross(up).normalize_or(Vec3::Z);
    let down = if down.y > 0.0 { -down } else { down };
    let curve = |points: [Vec3; 4]| -> Vec<Vec3> {
        let at = |i: i32| {
            let (t, s) = (i as f32 / 20.0, 1.0 - i as f32 / 20.0);
            points[0] * s * s * s
                + points[1] * 3.0 * s * s * t
                + points[2] * 3.0 * s * t * t
                + points[3] * t * t * t
        };
        (0..=20).map(at).collect()
    };
    for side in [1.0, -1.0] {
        let x = x * side;
        // One loop and one end on each side.
        lines.push(curve([
            knot,
            knot + x * 46.0 + up * 8.0 - down * 10.0,
            knot + x * 46.0 + up * 2.0 + down * 26.0,
            knot,
        ]));
        lines.push(curve([
            knot,
            knot + x * 10.0 + up * 5.0 + down * 6.0,
            knot + x * 20.0 + up * 2.0 + down * 22.0,
            knot + x * 25.0 - up * 5.0 + down * 44.0,
        ]));
    }
    lines.push(vec![knot - x * 3.5, knot + x * 3.5]);
    lines
}

#[cfg(test)]
mod tests {
    use craft::ItemWork;
    use craft::robot::{Player, finish};
    use leather_core::ecs::MM_TO_WORLD;
    use leather_data::catalog;

    use super::*;
    use crate::finished;
    use crate::form::Form;

    #[test]
    fn the_front_piece_goes_down_to_the_sole_at_the_toe() {
        let job = catalog().job("ankle_boots", "pull_up").unwrap();
        let last = Last::of(&job).unwrap();
        let outline = &job.piece("vamp").unwrap().outline.0;
        let mut form = Form::default();
        form.skin(Isometry3d::IDENTITY, last.vamp(outline));
        // The part of the outline in front of the side pieces.
        for p in outline.iter().filter(|p| p.y < -20.0) {
            let at = form.place(Vec3::new(p.x, 0.0, -p.y)).0.translation;
            let above = at.y - last.ground(at.z) - last.sole;
            assert!((-6.0..3.0).contains(&above), "{above} mm above the sole at {p:?}");
        }
    }

    #[test]
    fn a_pair_of_boots_has_the_size_of_two_feet() {
        let leather = &catalog().item("ankle_boots").unwrap().leathers[0].leather;
        let mut work = ItemWork::start("ankle_boots", leather, "AB").unwrap();
        finish(&mut work, &Player::PERFECT);
        let done = finished(&work);
        assert!(done.loose.is_empty());
        let (low, high) = done.item.bounds().unwrap();
        let [wide, tall, long] = ((high - low) / MM_TO_WORLD).to_array();
        assert!((240.0..280.0).contains(&wide), "{wide} mm wide");
        assert!((125.0..160.0).contains(&tall), "{tall} mm tall");
        assert!((285.0..305.0).contains(&long), "{long} mm long");
    }
}
