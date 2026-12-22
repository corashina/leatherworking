//! Places on the body where leather items are worn. The worn items themselves come later.

use bevy::math::Vec3;

use crate::data::BodyData;
use crate::figure::Figure;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Place {
    Head,
    Neck,
    Chest,
    Back,
    LeftShoulder,
    RightShoulder,
    LeftWrist,
    RightWrist,
    LeftHand,
    RightHand,
    Waist,
    LeftLeg,
    RightLeg,
    LeftFoot,
    RightFoot,
}

impl Place {
    pub const ALL: [Self; 15] = [
        Self::Head,
        Self::Neck,
        Self::Chest,
        Self::Back,
        Self::LeftShoulder,
        Self::RightShoulder,
        Self::LeftWrist,
        Self::RightWrist,
        Self::LeftHand,
        Self::RightHand,
        Self::Waist,
        Self::LeftLeg,
        Self::RightLeg,
        Self::LeftFoot,
        Self::RightFoot,
    ];

    /// The bone that moves the item, and the bone where the item is.
    fn bones(self) -> (&'static str, &'static str) {
        match self {
            Self::Head => ("head", "head"),
            Self::Neck => ("neck01", "neck02"),
            Self::Chest | Self::Back => ("spine02", "spine02"),
            Self::LeftShoulder => ("clavicle.L", "upperarm01.L"),
            Self::RightShoulder => ("clavicle.R", "upperarm01.R"),
            Self::LeftWrist => ("lowerarm02.L", "wrist.L"),
            Self::RightWrist => ("lowerarm02.R", "wrist.R"),
            Self::LeftHand => ("wrist.L", "finger3-1.L"),
            Self::RightHand => ("wrist.R", "finger3-1.R"),
            Self::Waist => ("spine05", "spine04"),
            Self::LeftLeg => ("upperleg01.L", "lowerleg01.L"),
            Self::RightLeg => ("upperleg01.R", "lowerleg01.R"),
            Self::LeftFoot => ("foot.L", "foot.L"),
            Self::RightFoot => ("foot.R", "foot.R"),
        }
    }
}

/// Where an item goes in the start pose.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anchor {
    /// The bone that moves the item.
    pub bone: usize,
    /// The middle of the body part. For the chest and the back, a point on the surface.
    pub at: Vec3,
    /// Half of the width (x) and half of the depth (z) of the body part there, in cm.
    pub half_width: f32,
    pub half_depth: f32,
}

pub fn anchor(data: &BodyData, figure: &Figure, place: Place) -> Anchor {
    let (mover, near) = place.bones();
    let near = data.bone(near);
    let at = figure.bones[near];
    // All points that this body part moves, near the height of the bone.
    let mut low = Vec3::MAX;
    let mut high = Vec3::MIN;
    let bone_points = data.joints.iter().zip(&figure.points).filter(|((joints, weights), p)| {
        let mover = data.bone(mover);
        let share = |b: usize| {
            joints
                .iter()
                .zip(weights)
                .filter(|(j, _)| usize::from(**j) == b)
                .map(|(_, w)| w)
                .sum::<f32>()
        };
        share(near) + share(mover) > 0.3 && (p.y - at.y).abs() < 6.0
    });
    for (_, p) in bone_points {
        low = low.min(*p);
        high = high.max(*p);
    }
    if low.x > high.x {
        (low, high) = (at, at);
    }
    let middle = (low + high) / 2.0;
    let at = match place {
        Place::Chest => Vec3::new(0.0, at.y, high.z),
        Place::Back => Vec3::new(0.0, at.y, low.z),
        Place::Head => Vec3::new(middle.x, high.y, middle.z),
        Place::Neck | Place::Waist => Vec3::new(0.0, at.y, middle.z),
        _ => at,
    };
    Anchor {
        bone: data.bone(mover),
        at,
        half_width: (high.x - low.x) / 2.0,
        half_depth: (high.z - low.z) / 2.0,
    }
}
