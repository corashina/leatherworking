//! Bags, a sheath and small items. They keep their shape. Their long straps follow the body.

use std::f32::consts::{FRAC_PI_2, PI};

use bevy::prelude::*;
use leather_core::ecs::MM_TO_WORLD;
use leather_data::{WornAt, catalog};
use leather_render::{Drawings, Finished, PieceDrawing, What};

use super::band::{Joined, WristPath, ends, keeper, wrist};
use super::path::{Cut, Path, Solid, section, solids};
use super::shell::{Joints, Shell};
use super::{Firm, Worn};
use crate::data::BodyData;
use crate::figure::{Figure, HAT_LEAN_RAD, Material, brim_height};

pub fn on(
    item: &str,
    closed: &Finished,
    data: &BodyData,
    figure: &Figure,
    over: &[&Shell],
) -> Option<Worn> {
    let bounds = closed.item.bounds()?;
    let body = On { data, figure, solids: solids(figure, over), arms: data.arm_bones() };
    match catalog().item(item)?.worn_at {
        WornAt::Shoulder if closed.strap_ends.len() == 2 && closed.loose.len() > 1 => {
            body.shoulder_bag(closed, bounds)
        }
        WornAt::Back if closed.strap_ends.len() == 4 => body.backpack(closed, bounds),
        WornAt::OnBelt => {
            // The belt goes through the slots, so the top of the item is above the belt.
            let mut cutouts = catalog().item(item)?.pieces.iter().flat_map(|p| &p.cutouts);
            Some(body.on_belt(closed, bounds, cutouts.any(|c| c.id.starts_with("slot"))))
        }
        WornAt::Shoulder => Some(body.hangs_in_hand(closed, bounds)),
        WornAt::InHand if bounds.1.y - bounds.0.y > 20.0 => {
            Some(body.hangs_in_hand(closed, bounds))
        }
        WornAt::InHand => Some(body.in_hand(closed, bounds)),
        WornAt::Wrist => body.on_wrist(closed, bounds),
        WornAt::Head => body.on_head(closed),
        _ => None,
    }
}

/// The inner radius of a bracelet of the usual size.
const BRACELET_CM: f32 = 2.85;

/// The centre of a path, and the largest distance from it.
fn round(path: &Path) -> (Vec3, f32) {
    let centre = path.points.iter().sum::<Vec3>() / path.points.len() as f32;
    (centre, path.points.iter().map(|p| p.distance(centre)).fold(0.0, f32::max))
}

struct On<'a> {
    data: &'a BodyData,
    figure: &'a Figure,
    solids: Vec<Solid<'a>>,
    arms: Vec<u16>,
}

/// One long strap of a bag, with all its layers as one thick layer.
struct Strap<'a> {
    piece: &'a PieceDrawing,
    thick: f32,
    parts: &'a Drawings,
}

impl Strap<'_> {
    fn hardware(&self, word: &str) -> Option<&str> {
        self.parts.fitted.iter().find_map(|f| match &f.what {
            What::Hardware(id) if id.contains(word) => Some(id.as_str()),
            _ => None,
        })
    }

    /// The middle of the rivets at the low or the high end. There the strap goes around a bar.
    fn fold(&self, high: bool) -> Option<f32> {
        let end = if high { ends(self.piece).1 } else { ends(self.piece).0 };
        let near = self.piece.view.round_holes.iter().map(|h| h.0.x);
        let near: Vec<f32> = near.filter(|x| (x - end).abs() < 90.0).collect();
        (near.len() > 1).then(|| near.iter().sum::<f32>() / near.len() as f32)
    }
}

fn strap<'a>(closed: &'a Finished, id: &str) -> Option<Strap<'a>> {
    closed.loose.iter().find_map(|parts| {
        let piece = parts.pieces.iter().find(|p| p.id == id)?;
        // A small loop around the strap is not a layer.
        let layers = parts.pieces.iter().filter(|p| !p.id.contains("keeper"));
        let thick = layers.map(|p| p.view.thickness_mm).sum();
        Some(Strap { piece, thick, parts })
    })
}

fn steady(bone: usize) -> Joints {
    ([bone as u16, 0, 0, 0], [1.0, 0.0, 0.0, 0.0])
}

impl On<'_> {
    fn bone(&self, name: &str) -> Vec3 {
        self.figure.bones[self.data.bone(name)]
    }

    fn not_arm(&self, joints: &Joints) -> bool {
        !self.arms.contains(&joints.0[0])
    }

    /// How far the body and the clothes go in this direction, between two heights.
    fn far(&self, way: Vec3, heights: (f32, f32)) -> f32 {
        let points = self.solids.iter().flat_map(|s| s.positions.iter().zip(s.joints));
        points
            .filter(|(p, j)| p.y > heights.0 && p.y < heights.1 && self.not_arm(j))
            .map(|(p, _)| p.dot(way))
            .fold(0.0, f32::max)
    }

    fn firm(&self, closed: &Finished, place: Isometry3d, bone: &str) -> Worn {
        let part = Firm {
            drawings: closed.item.clone(),
            place,
            bone: self.data.bone(bone),
            hangs_from: None,
            scale: Vec3::ONE,
        };
        Worn { firm: vec![part], ..default() }
    }

    /// The bag is at the left hip. Its strap goes over the right shoulder.
    fn shoulder_bag(&self, closed: &Finished, (low, high): (Vec3, Vec3)) -> Option<Worn> {
        let hip = self.bone("upperleg01.L");
        let ring = closed.strap_ends[0].translation.y;
        let floor = hip.y + 5.0 - ring;
        // The bag is a little behind the arm.
        let way = Vec3::new(0.80, 0.0, -0.60);
        let far = self.far(way, (floor + low.y, floor + high.y.min(ring + 4.0)));
        let turn = Quat::from_rotation_y(way.x.atan2(way.z));
        let place = Isometry3d::new(way * (far + 0.4 - low.z) + Vec3::Y * floor, turn);
        let mut worn = self.firm(closed, place, "root");

        let rings = [0, 1].map(|k| Vec3::from((place * closed.strap_ends[k]).translation));
        let shoulder = self.bone("neck01").lerp(self.bone("upperarm01.R"), 0.55);
        let middle = (rings[0] + rings[1]) / 2.0;
        let up = (rings[1] - rings[0]).cross(shoulder - middle).normalize();
        let cut = Cut { at: shoulder, up, half_width: 1.2 };
        let mut near = section(&self.solids, &cut, |_, joints| self.not_arm(joints));
        let root = steady(self.data.bone("root"));
        for ring in rings {
            near.extend([-1.2, 0.0, 1.2].map(|level| (ring + up * level, root)));
        }
        let path = Path::around(&near, &cut, middle - shoulder, 0.12);
        if path.points.is_empty() {
            return None;
        }
        // The path starts between the rings.
        let mut at = rings.map(|r| path.nearest(r) / MM_TO_WORLD);
        at.sort_by(f32::total_cmp);

        let (free, fixed) = (strap(closed, "strap_long")?, strap(closed, "strap_short")?);
        let buckle = fixed
            .parts
            .fitted
            .iter()
            .find(|f| matches!(&f.what, What::Hardware(id) if id.contains("buckle")))?;
        let turned = buckle.place.translation.x > 0.0;
        let hook = |s: &Strap| {
            let id = s.hardware("hook")?;
            Some((id.to_string(), catalog().hardware(id)?.size_mm[1] - 6.0))
        };
        let (first, last) = (hook(&free), hook(&fixed));
        let ring = 8.0;
        let from = at[0] + ring + first.as_ref().map_or(0.0, |h| h.1);
        let to = at[1] - ring - last.as_ref().map_or(0.0, |h| h.1);
        for (hook, s, turn) in [(first, from, PI), (last, to, 0.0)] {
            let Some((id, _)) = hook else { continue };
            let frame = path.frame(s * MM_TO_WORLD);
            let up = frame.turn * Vec3::Y * 0.4;
            let place = Isometry3d::new(frame.at + up, frame.turn * Quat::from_rotation_y(turn));
            worn.add_hardware(&id, place, &frame.joints);
        }
        let joined = Joined {
            free: free.piece,
            free_thick: free.thick,
            free_fold: free.fold(false),
            fixed: fixed.piece,
            fixed_thick: fixed.thick,
            fixed_fold: fixed.fold(!turned),
            bar: fixed.fold(turned)?,
            buckle: fixed.hardware("buckle")?.to_string(),
            rivet: fixed.hardware("rivet").map(Into::into),
        };
        let bar = joined.wear(&path, from, to, &mut worn);
        let loop_piece = ["strap_keeper", "keeper"].iter().find_map(|id| strap(closed, id));
        self.keeper(loop_piece, &joined, &path, bar, &mut worn);
        Some(worn)
    }

    fn keeper(
        &self,
        piece: Option<Strap>,
        joined: &Joined,
        path: &Path,
        bar: f32,
        worn: &mut Worn,
    ) {
        let Some(piece) = piece else { return };
        let wide = joined.free.view.outline.iter().map(|p| p.y).fold(0.0, f32::max) * 2.0;
        let size = Vec2::new(2.0 * joined.fixed_thick + joined.free_thick + 1.0, wide + 1.0);
        worn.leather.push(keeper(piece.piece, path, bar + 30.0, size, &mut worn.thread));
    }

    fn backpack(&self, closed: &Finished, (low, high): (Vec3, Vec3)) -> Option<Worn> {
        let shoulder = self.bone("upperarm01.L").y;
        let top = closed.strap_ends.iter().map(|e| e.translation.y).fold(0.0, f32::max);
        let floor = shoulder + 0.5 - top;
        let far = self.far(Vec3::NEG_Z, (floor + low.y, floor + high.y.min(top + 2.0)));
        // The front of the bag looks to the back.
        let place =
            Isometry3d::new(Vec3::new(0.0, floor, -(far + 0.3 - low.z)), Quat::from_rotation_y(PI));
        let mut worn = self.firm(closed, place, "spine02");
        let back = steady(self.data.bone("spine02"));
        for (side, name) in [(1.0, "l"), (-1.0, "r")] {
            let mut own: Vec<Isometry3d> = closed.strap_ends.iter().map(|e| place * *e).collect();
            own.retain(|e| e.translation.x * side > 0.0);
            own.sort_by(|a, b| a.translation.y.total_cmp(&b.translation.y));
            let [lower, upper] = own[..] else { return None };
            let (free, fixed) = (
                strap(closed, &format!("lower_{name}"))?,
                strap(closed, &format!("upper_{name}"))?,
            );
            // The seams are at the ends of the straps, on the side of the bag near the body.
            let sewn = |seam: Isometry3d, way: Vec3, long: f32, thick: f32| {
                let at = Vec3::from(seam.translation) + Vec3::Z * (thick * MM_TO_WORLD + 0.05);
                [at - way * long, at + way * long]
            };
            let ends = [
                // The body pulls the lower strap to the side.
                sewn(lower, Vec3::X * side, 1.5, free.thick),
                sewn(upper, upper.rotation * Vec3::X, 2.0, fixed.thick),
            ];
            let path = self.shoulder_path(side, ends, &back)?;
            let joined = Joined {
                free: free.piece,
                free_thick: free.thick,
                free_fold: None,
                fixed: fixed.piece,
                fixed_thick: fixed.thick,
                fixed_fold: None,
                bar: fixed.fold(true)?,
                buckle: fixed.hardware("buckle")?.to_string(),
                rivet: fixed.hardware("rivet").map(Into::into),
            };
            let bar = joined.wear(&path, 0.0, path.length / MM_TO_WORLD, &mut worn);
            let loop_piece = strap(closed, &format!("keeper_{name}"));
            self.keeper(loop_piece, &joined, &path, bar, &mut worn);
        }
        Some(worn)
    }

    /// From the lower end of the bag, below the arm, to the chest and over the shoulder.
    /// `ends` has the sewn parts at the lower and the upper end.
    fn shoulder_path(&self, side: f32, ends: [[Vec3; 2]; 2], back: &Joints) -> Option<Path> {
        let [lower, upper] = ends.map(|end| end[1]);
        let shoulder = self.bone("upperarm01.L");
        let x = shoulder.x * 0.56 * side;
        let not_arm = |_: Vec3, joints: &Joints| self.not_arm(joints);
        let cut = Cut { at: Vec3::new(x, shoulder.y - 12.0, 0.0), up: Vec3::X, half_width: 1.8 };
        let mut near = section(&self.solids, &cut, not_arm);
        let start = Vec3::new(x, upper.y, upper.z);
        near.push((start, *back));
        let over = Path::around(&near, &cut, Vec3::NEG_Y, 0.15);
        // The chest is where the strap turns to the side.
        let chest = shoulder.y - 17.0;
        let on_front = |p: &Vec3| p.y > chest && (p.z > start.z + 0.5 || p.y > start.y);
        let mut front: Vec<Vec3> = over.points.iter().copied().filter(on_front).collect();
        // From the chest to the back.
        front.sort_by(|a, b| {
            let turn = |p: &Vec3| (p.z - cut.at.z).atan2(p.y - chest + 6.0);
            turn(b).total_cmp(&turn(a))
        });
        let first = *front.first()?;
        let up = (lower - first).cross(Vec3::X * side).normalize_or(Vec3::Y);
        let up = if up.y < 0.0 { -up } else { up };
        let cut = Cut { at: first, up, half_width: 1.2 };
        let mut beside = section(&self.solids, &cut, |p, j| self.not_arm(j) && p.x * side > 0.0);
        beside.extend([(first, *back), (lower, *back)]);
        let around = Path::around(&beside, &cut, Vec3::X * side, 0.15);
        let (a, b) = (around.nearest(lower), around.nearest(first));
        // The way with the side of the body in its middle is the correct one. Its s goes through 0.
        let length = around.length;
        let signed = |s: f32| if s > length / 2.0 { s - length } else { s };
        let (a, b) = (signed(a), signed(b));
        let steps = ((b - a).abs() / 0.8).ceil() as usize;
        let mut line: Vec<Vec3> =
            (0..steps).map(|i| around.frame(a + (b - a) * i as f32 / steps as f32).at).collect();
        line[0] = lower;
        line.extend(&front);
        line.push(upper);
        let mut path = Path::along(&line, false, &near);
        let outside = self.solids.iter().filter(|s| s.outside);
        let body = outside.flat_map(|s| s.positions.iter().zip(s.normals).zip(s.joints));
        let (body, bones): (Vec<_>, Vec<_>) = body
            .filter(|((p, _), j)| p.x * side > 1.0 && p.y > lower.y - 6.0 && self.not_arm(j))
            .map(|((p, out), joints)| ((*p, *out), (*p, *joints)))
            // The points are much nearer than the strap is wide.
            .step_by(3)
            .unzip();
        path.tighten(&body, 0.2, 2.3);
        path.sew_ends(ends, Vec3::NEG_Z);
        // The strap moves with the clothes below it, and its ends move with the bag.
        path.move_with(&bones, 2.4);
        path.move_ends_with(back);
        Some(path)
    }

    /// At the right hip. The belt goes through its loop.
    fn on_belt(&self, closed: &Finished, (low, high): (Vec3, Vec3), slots: bool) -> Worn {
        let top = self.figure.waist + if slots { 1.7 } else { -0.3 };
        let floor = top - high.y;
        let way = Vec3::new(-0.94, 0.0, -0.34);
        // An item on slots is tight on the body, so it must not go into the hip.
        let long = if slots { high.y - low.y } else { 4.0 };
        let far = self.far(way, (top - long, top));
        let turn = Quat::from_rotation_y(way.x.atan2(way.z));
        let middle = turn * Vec3::X * (low.x + high.x) / 2.0;
        let place = way * (far + 0.5 - low.z) + Vec3::Y * floor - middle;
        self.firm(closed, Isometry3d::new(place, turn), "root")
    }

    /// The right hand holds the handles.
    fn hangs_in_hand(&self, closed: &Finished, (low, high): (Vec3, Vec3)) -> Worn {
        let grip = (self.bone("finger3-2.R") + self.bone("finger4-2.R")) / 2.0;
        // With two handles, the hand holds the one at the back. Then the bag is not in the leg.
        let handles = closed.handles.iter().map(|h| Vec3::from(h.translation));
        let from = handles.min_by(|a, b| a.z.total_cmp(&b.z)).unwrap_or(Vec3::new(
            (low.x + high.x) / 2.0,
            high.y,
            (low.z + high.z) / 2.0,
        )) - Vec3::Y * 0.4;
        // The front looks away from the leg.
        let turn = Quat::from_rotation_y(-FRAC_PI_2);
        let mut worn = self.firm(closed, Isometry3d::new(grip - turn * from, turn), "wrist.R");
        worn.firm[0].hangs_from = Some(from);
        worn
    }

    /// Between the thumb and the fingers of the right hand.
    fn in_hand(&self, closed: &Finished, (low, high): (Vec3, Vec3)) -> Worn {
        let wrist = self.bone("wrist.R");
        let along = (self.bone("finger3-1.R") - wrist).normalize();
        let across = self.bone("finger2-1.R") - self.bone("finger5-1.R");
        let across = across.reject_from_normalized(along).normalize();
        // Out of the palm.
        let palm = across.cross(along);
        let palm = if palm.dot(self.bone("finger3-3.R") - self.bone("finger3-1.R")) < 0.0 {
            -palm
        } else {
            palm
        };
        let size = high - low;
        // The longest side goes along the fingers, and the top looks out of the hand.
        let turn = Quat::from_mat3(&Mat3::from_cols(along, palm, along.cross(palm)));
        let turn = if size.x < size.z { turn * Quat::from_rotation_y(FRAC_PI_2) } else { turn };
        let at = self.bone("finger2-2.R") + palm * 0.8 + along * 1.2 - across * 1.0;
        let from = Vec3::new((low.x + high.x) / 2.0, low.y, (low.z + high.z) / 2.0);
        self.firm(closed, Isometry3d::new(at - turn * from, turn), "wrist.R")
    }
    /// A ring around the left wrist. The snap is on the side of the palm.
    /// The hat is around the head, a little lower at the back.
    fn on_head(&self, closed: &Finished) -> Option<Worn> {
        /// The half sizes of the opening of the hat.
        const OPENING_CM: Vec2 = Vec2::new(8.0, 9.6);
        let brim = brim_height(&self.figure.parts);
        let head = self.figure.parts.iter().filter(|p| p.material == Material::Head);
        let inside = head.flat_map(|p| &p.positions).filter(|p| p.y > brim).map(|p| p.xz());
        let (low, high) = inside.map(|p| (p, p)).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))?;
        // The maker cuts a larger hat for a large head.
        let half = (high - low) / 2.0 + 0.65;
        let wide = (half / OPENING_CM).clamp(Vec2::splat(0.85), Vec2::splat(1.5));
        let middle = (low + high) / 2.0;
        let turn = Quat::from_rotation_x(-HAT_LEAN_RAD);
        let place =
            Isometry3d::new(Vec3::new(middle.x, brim + middle.y * HAT_LEAN_RAD, middle.y), turn);
        let mut worn = self.firm(closed, place, "head");
        worn.firm[0].scale = Vec3::new(wide.x, 1.0, wide.y);
        Some(worn)
    }

    fn on_wrist(&self, closed: &Finished, (low, high): (Vec3, Vec3)) -> Option<Worn> {
        let WristPath { path, up, back_of_hand } = wrist(self.data, self.figure, &self.solids)?;
        let (centre, far) = round(&path);
        let front = (-back_of_hand).reject_from(up).normalize_or(Vec3::Z);
        let turn = Quat::from_mat3(&Mat3::from_cols(up.cross(front), up, front));
        // The maker cuts a longer strap for a thick wrist.
        let wide = (far / BRACELET_CM).clamp(0.9, 1.6);
        let scale = Vec3::new(wide, 1.0, wide);
        let middle = (low + high) / 2.0 * scale;
        let mut worn =
            self.firm(closed, Isometry3d::new(centre - turn * middle, turn), "lowerarm02.L");
        worn.firm[0].scale = scale;
        Some(worn)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::figure::Maker;
    use crate::look::{Look, SLIDERS, Values};

    #[test]
    fn a_bracelet_goes_around_each_wrist() {
        let mut maker = Maker::new();
        for end in [-1.0, 0.0, 1.0] {
            let mut values = Values::default();
            SLIDERS.iter().for_each(|s| values.set(s.id, end));
            let look = Look { values, ..default() };
            let figure = maker.figure(&look);
            let path = wrist(&maker.data, &figure, &solids(&figure, &[])).unwrap().path;
            let far = round(&path).1;
            // The bracelet becomes up to 1.6 times wider.
            assert!(far < BRACELET_CM * 1.6, "all at {end}: {far}");
            assert!(end != 0.0 || far < BRACELET_CM, "the usual wrist: {far}");
        }
    }
}
