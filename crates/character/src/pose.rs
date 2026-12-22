//! Poses and slow idle movement. Each bone starts without rotation, so all angles use the axes of the body:
//! x is the left side of the character, y is up, z is forward.

use bevy::math::{EulerRot, Mat3, Quat, Vec3};

use crate::data::BodyData;
use crate::look::Pose;

/// Degrees around x, y and z for one bone.
type Turn = (&'static str, [f32; 3]);

/// The body in its start pose. The hands use it to find the hips.
pub struct Stance<'a> {
    pub data: &'a BodyData,
    /// The head of each bone.
    pub heads: &'a [Vec3],
    /// The distance from the middle of the body to the outside of the clothes, at the hips.
    pub hip_half_width: f32,
}

/// Where a hand goes. For the right hand, x changes its sign.
struct Hand {
    /// The wrist.
    at: Vec3,
    /// The elbow points to here.
    elbow: Vec3,
    /// The direction of the fingers, and the direction that the palm looks to.
    fingers: Vec3,
    palm: Vec3,
    /// Degrees for each finger joint.
    curl: f32,
}

#[derive(Clone, Copy, PartialEq)]
enum Arm {
    Down,
    Hip,
    Front,
}

fn arms(pose: Pose) -> [Arm; 2] {
    match pose {
        Pose::Relaxed | Pose::Turn => [Arm::Down, Arm::Down],
        Pose::Hip => [Arm::Hip, Arm::Down],
        Pose::Confident => [Arm::Hip, Arm::Hip],
        Pose::Show => [Arm::Front, Arm::Front],
    }
}

fn trunk(pose: Pose) -> &'static [Turn] {
    match pose {
        Pose::Relaxed => &[("neck01", [2.0, 0.0, 0.0])],
        Pose::Hip => &[
            ("spine04", [0.0, 0.0, -2.0]),
            ("spine02", [0.0, -4.0, -1.5]),
            ("head", [0.0, 8.0, 3.0]),
        ],
        Pose::Confident => &[("head", [-2.0, 0.0, 0.0])],
        Pose::Show => &[("neck02", [4.0, 0.0, 0.0]), ("head", [5.0, 0.0, 0.0])],
        Pose::Turn => &[
            ("spine03", [0.0, 5.0, 0.0]),
            ("spine02", [0.0, 6.0, 0.0]),
            ("neck01", [0.0, 12.0, 0.0]),
            ("head", [0.0, 20.0, -2.0]),
        ],
    }
}

/// The rotation of each bone, relative to its parent, `seconds` after the start.
pub fn rotations(stance: &Stance, pose: Pose, seconds: f32) -> Vec<Quat> {
    let data = stance.data;
    let mut angles = vec![Vec3::ZERO; data.bones.len()];
    let mut add = |name: &str, turn: [f32; 3]| angles[data.bone(name)] += Vec3::from_array(turn);
    trunk(pose).iter().for_each(|(name, turn)| add(name, *turn));

    // Slow movement: the breath, a small shift of the weight and small turns of the head.
    let wave = |period: f32, start: f32| ((seconds / period + start) * std::f32::consts::TAU).sin();
    let breath = wave(4.2, 0.0);
    add("spine02", [-0.7 * breath, 0.0, 0.0]);
    add("neck01", [0.6 * breath, 0.0, 0.0]);
    add("spine04", [0.0, 0.5 * wave(9.0, 0.3), 0.4 * wave(7.0, 0.0)]);
    add("head", [0.8 * wave(11.0, 0.1), 1.8 * wave(13.0, 0.0), 0.0]);
    // The upper eyelids close for a moment. When they are open, they cover the top of the iris.
    let blink = 1.0 - ((seconds + 1.0).rem_euclid(4.6) / 0.09 - 1.0).abs().min(1.0);
    for (side, sign, arm) in [("L", 1.0, arms(pose)[0]), ("R", -1.0, arms(pose)[1])] {
        add(&format!("orbicularis03.{side}"), [4.0 + 20.0 * blink, 0.0, 0.0]);
        let down = if arm == Arm::Down { -8.0 } else { 0.0 };
        add(&format!("clavicle.{side}"), [0.0, 0.0, sign * (down + 0.8 * breath)]);
        // The legs come together a little. The feet stay flat.
        add(&format!("upperleg01.{side}"), [0.0, 0.0, sign * -4.0]);
        add(&format!("foot.{side}"), [0.0, 0.0, sign * 4.0]);
    }
    let mut turns: Vec<Quat> = angles
        .into_iter()
        .map(|a| {
            Quat::from_euler(EulerRot::ZYX, a.z.to_radians(), a.y.to_radians(), a.x.to_radians())
        })
        .collect();
    for (side, sign, arm) in [("L", 1.0, arms(pose)[0]), ("R", -1.0, arms(pose)[1])] {
        reach(stance, &mut turns, side, sign, arm);
    }
    turns
}

/// The rotation that turns the directions `from` into the directions `to`. The first direction is exact.
fn turn_between(from: (Vec3, Vec3), to: (Vec3, Vec3)) -> Quat {
    let frame = |(a, b): (Vec3, Vec3)| {
        let a = a.normalize();
        let c = a.cross(b).normalize_or(a.any_orthonormal_vector());
        Quat::from_mat3(&Mat3::from_cols(a, c.cross(a), c))
    };
    frame(to) * frame(from).inverse()
}

/// Bends the arm so that the hand is in its place.
fn reach(stance: &Stance, turns: &mut [Quat], side: &str, sign: f32, arm: Arm) {
    let data = stance.data;
    let bone = |name: &str| data.bone(&format!("{name}.{side}"));
    let (upper, lower, twist, wrist) =
        (bone("upperarm01"), bone("lowerarm01"), bone("lowerarm02"), bone("wrist"));
    let rest = |b: usize| stance.heads[b];
    let placed = place_bones(data, stance.heads, turns);
    let shoulder = placed[upper].0;
    let (long, short) = (rest(upper).distance(rest(lower)), rest(lower).distance(rest(wrist)));

    let hip = rest(data.bone(&format!("upperleg01.{side}")));
    let outside = stance.hip_half_width;
    let side_out = |v: Vec3| Vec3::new(v.x * sign, v.y, v.z);
    let hand = match arm {
        Arm::Down => Hand {
            at: Vec3::new(
                (outside + 4.5).max(shoulder.x.abs() + 3.0),
                shoulder.y - (long + short) * 0.96,
                shoulder.z + 3.0,
            ),
            elbow: Vec3::new(0.5, 0.0, -1.0),
            fingers: Vec3::new(-0.05, -1.0, 0.16),
            palm: Vec3::new(-1.0, 0.0, -0.35),
            curl: 17.0,
        },
        Arm::Hip => Hand {
            at: Vec3::new(outside + 1.5, hip.y + 11.0, hip.z - 4.0),
            elbow: Vec3::new(1.0, 0.0, -0.45),
            fingers: Vec3::new(-0.42, -0.42, 0.8),
            palm: Vec3::new(-0.9, -0.25, -0.5),
            curl: 14.0,
        },
        Arm::Front => Hand {
            at: Vec3::new(
                shoulder.x.abs() * 0.95,
                shoulder.y - long * 0.88,
                shoulder.z + short * 1.05,
            ),
            elbow: Vec3::new(0.35, -1.0, -0.3),
            fingers: Vec3::new(-0.22, 0.12, 1.0),
            palm: Vec3::new(-0.35, -1.0, 0.1),
            curl: 9.0,
        },
    };
    let target = side_out(hand.at);
    let (elbow_way, fingers, palm) =
        (side_out(hand.elbow), side_out(hand.fingers), side_out(hand.palm));

    let line = target - shoulder;
    let distance = line.length().clamp((long - short).abs() + 0.5, (long + short) * 0.997);
    let way = line.normalize();
    let along = (distance * distance + long * long - short * short) / (2.0 * distance);
    let bend = elbow_way.reject_from_normalized(way).normalize_or(Vec3::NEG_Z);
    let elbow = shoulder + way * along + bend * (long * long - along * along).max(0.0).sqrt();
    let target = shoulder + way * distance;

    // In the start pose, the elbow points back.
    let upper_turn =
        turn_between((rest(lower) - rest(upper), Vec3::NEG_Z), (elbow - shoulder, bend));
    let lower_turn = turn_between((rest(wrist) - rest(lower), Vec3::NEG_Z), (target - elbow, bend));

    let rest_fingers = rest(bone("finger3-1")) - rest(wrist);
    let across = rest(bone("finger2-1")) - rest(bone("finger5-1"));
    // The index finger is at the front. Thus the palm looks down in the start pose, on both sides.
    let rest_palm = rest_fingers.cross(across) * sign;
    let hand_turn = turn_between((rest_fingers, rest_palm), (fingers, palm));

    // The lower arm takes half of the turn of the hand around the arm.
    let axis = (rest(wrist) - rest(lower)).normalize();
    let relative = lower_turn.inverse() * hand_turn;
    let around = 2.0 * relative.xyz().dot(axis).atan2(relative.w);
    let around =
        (around + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    let half = lower_turn * Quat::from_axis_angle(axis, around * 0.5);

    let parent = placed[data.bones[upper].parent as usize].1;
    turns[upper] = parent.inverse() * upper_turn;
    turns[lower] = upper_turn.inverse() * lower_turn;
    turns[twist] = lower_turn.inverse() * half;
    turns[wrist] = half.inverse() * hand_turn;

    for finger in 2..=5 {
        // The little finger bends more.
        let more = 1.0 + 0.18 * (finger - 2) as f32;
        for joint in 1..=3 {
            let b = bone(&format!("finger{finger}-{joint}"));
            let next = if joint < 3 { bone(&format!("finger{finger}-{}", joint + 1)) } else { b };
            let before = if joint < 3 { b } else { bone(&format!("finger{finger}-2")) };
            let axis = (rest(next) - rest(before)).cross(rest_palm).normalize();
            let mut turn = Quat::from_axis_angle(axis, (hand.curl * more).to_radians());
            if joint == 1 {
                // The fingers come together.
                let close = [2.0, 0.0, -3.0, -7.0][finger - 2] * -sign;
                turn = Quat::from_axis_angle(rest_palm.normalize(), f32::to_radians(close)) * turn;
            }
            turns[b] = turn;
        }
    }
}

/// The place and the rotation of each bone in the character's space.
pub fn place_bones(data: &BodyData, heads: &[Vec3], rotations: &[Quat]) -> Vec<(Vec3, Quat)> {
    let mut placed: Vec<(Vec3, Quat)> = Vec::with_capacity(heads.len());
    for (b, bone) in data.bones.iter().enumerate() {
        // A parent is always before its children.
        placed.push(match usize::try_from(bone.parent) {
            Ok(parent) => {
                let (at, turn) = placed[parent];
                (at + turn * (heads[b] - heads[parent]), turn * rotations[b])
            }
            Err(_) => (heads[b], rotations[b]),
        });
    }
    placed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_parent_is_before_its_children() {
        let data = BodyData::load();
        for (b, bone) in data.bones.iter().enumerate() {
            assert!(bone.parent < b as i32, "{}", bone.name);
        }
    }

    #[test]
    fn hands_stay_beside_the_body_and_the_feet_on_the_ground() {
        let data = BodyData::load();
        let heads: Vec<_> =
            (0..data.bones.len()).map(|b| data.bone_head(&data.points, b)).collect();
        for &pose in Pose::ALL {
            for seconds in [0.0, 1.3, 50.0] {
                let stance = Stance { data: &data, heads: &heads, hip_half_width: 18.0 };
                let placed = place_bones(&data, &heads, &rotations(&stance, pose, seconds));
                let hand = placed[data.bone("wrist.L")].0;
                assert!(hand.x > 5.0 && hand.x < 48.0, "{pose:?}: {hand}");
                let foot = data.bone("foot.L");
                assert!((placed[foot].0.y - heads[foot].y).abs() < 2.0, "{pose:?}");
            }
        }
    }
}
