//! Reads `assets/hair.bin` and puts the hair on the head. `tools/bake_hair.py` makes this file.

use std::collections::HashMap;

use bevy::math::{Vec2, Vec3};
use serde::Deserialize;

use crate::data::{Blob, BodyData};
use crate::look::Hair;

static FILE: &[u8] = include_bytes!("../assets/hair.bin");

/// The number of body points that each hair point follows.
const NEAR: usize = 6;

impl Hair {
    /// The name in `hair.bin`. `None` has no strips of hair.
    fn mesh(self) -> Option<&'static str> {
        Some(match self {
            Self::Bald | Self::Shaved | Self::Afro => return None,
            Self::CombedBack => "combed_back",
            Self::Quiff => "quiff",
            Self::Short => "short",
            Self::SidePart => "side_part",
            Self::SideBob => "bob",
            Self::LayeredBob => "layered_bob",
            Self::Bob => "inverted_bob",
            Self::FringeBob => "fringe_bob",
            Self::CurledBob => "curled_bob",
            Self::Waves => "waves",
            Self::Shoulder => "shoulder",
            Self::Long => "long",
            Self::Ponytail => "ponytail",
            Self::Braid => "braid",
        })
    }

    /// Light and cover of the strands, as a PNG file.
    pub(crate) fn picture(self) -> Option<&'static [u8]> {
        macro_rules! file {
            ($name:literal) => {
                include_bytes!(concat!("../assets/hair/", $name, ".png"))
            };
        }
        Some(match self {
            Self::Bald | Self::Shaved | Self::Afro => return None,
            Self::CombedBack => file!("combed_back"),
            Self::Quiff => file!("quiff"),
            Self::Short => file!("short"),
            Self::SidePart => file!("side_part"),
            Self::SideBob => file!("bob"),
            Self::LayeredBob => file!("layered_bob"),
            Self::Bob | Self::FringeBob | Self::CurledBob => file!("bob_strands"),
            Self::Shoulder | Self::Long | Self::Waves => file!("long"),
            Self::Ponytail => file!("ponytail"),
            Self::Braid => file!("braid"),
        })
    }
}

#[derive(Deserialize)]
struct Info {
    points: usize,
    position: usize,
    normal: usize,
    near: usize,
    share: usize,
    corners: usize,
    point: usize,
    uv: usize,
    triangles: usize,
    triangle: usize,
}

/// One hair style on the start shape of the body.
pub struct Strands {
    position: Vec<Vec3>,
    normal: Vec<Vec3>,
    near: Vec<([u16; NEAR], [f32; NEAR])>,
    /// The hair point of each mesh point.
    pub from: Vec<u16>,
    pub uvs: Vec<Vec2>,
    pub joints: Vec<([u16; 4], [f32; 4])>,
    pub triangles: Vec<u32>,
}

/// Points and directions of the skin and the clothes. The hair stays outside them.
pub struct Obstacle<'a> {
    pub points: &'a [Vec3],
    pub normals: &'a [Vec3],
    /// The smallest distance from the hair, in cm.
    pub gap: f32,
}

impl Strands {
    pub fn load(data: &BodyData, hair: Hair) -> Option<Self> {
        let name = hair.mesh()?;
        let length = u32::from_le_bytes(FILE[4..8].try_into().expect("4 bytes")) as usize;
        let mut header: HashMap<String, Info> =
            serde_json::from_slice(&FILE[8..8 + length]).expect("the header is correct");
        let info = header.remove(name).expect("the file has each style");
        let blob = Blob(&FILE[8 + length..]);
        let vectors = |start| {
            let list = blob.f32s(start, info.points * 3);
            list.as_chunks().0.iter().map(|&p| Vec3::from_array(p)).collect::<Vec<_>>()
        };
        let position = vectors(info.position);
        let shares =
            blob.read(info.share, info.points, |b: [u8; NEAR]| b.map(|v| f32::from(v) / 255.0));
        let near = blob
            .u16s(info.near, info.points * NEAR)
            .as_chunks()
            .0
            .iter()
            .zip(shares)
            .map(|(&i, share)| (i, share.map(|v| v / share.iter().sum::<f32>())))
            .collect();
        let from = blob.u16s(info.point, info.corners);
        let [head, chest] = ["head", "spine01"].map(|b| data.bone(b) as u16);
        let joints = from.iter().map(|&i| {
            // Long hair lies on the shoulders, so its lower part does not turn with the head.
            let t = ((60.0 - position[usize::from(i)].y) / 12.0).clamp(0.0, 1.0);
            let on_chest = t * t * (3.0 - 2.0 * t);
            ([head, chest, 0, 0], [1.0 - on_chest, on_chest, 0.0, 0.0])
        });
        Some(Self {
            joints: joints.collect(),
            normal: blob.read(info.normal, info.points, |b: [u8; 3]| {
                Vec3::from_array(b.map(|v| f32::from(v as i8))).normalize_or(Vec3::Y)
            }),
            near,
            uvs: blob
                .f32s(info.uv, info.corners * 2)
                .as_chunks()
                .0
                .iter()
                .map(|&p| Vec2::from_array(p))
                .collect(),
            triangles: blob
                .u16s(info.triangle, info.triangles * 3)
                .into_iter()
                .map(u32::from)
                .collect(),
            from,
            position,
        })
    }

    /// The hair points on this body, and their directions.
    pub fn hang(
        &self,
        data: &BodyData,
        body: &[Vec3],
        obstacles: &[Obstacle],
    ) -> (Vec<Vec3>, &[Vec3]) {
        let mut points: Vec<Vec3> = self
            .position
            .iter()
            .zip(&self.near)
            .map(|(p, (near, share))| {
                let moved = near.iter().zip(share).map(|(&i, w)| {
                    let i = usize::from(i);
                    (body[i] - data.points[i]) * w
                });
                *p + moved.sum::<Vec3>()
            })
            .collect();
        let mut moves: Vec<Vec3> = points
            .iter()
            .zip(&self.position)
            // Above the neck, the hair already has its place on the head.
            .map(|(p, start)| if start.y > 58.0 { Vec3::ZERO } else { way_out(*p, obstacles) })
            .collect();
        // The points beside a moved point come with it a little, so the hair has no step.
        for _ in 0..4 {
            let old = moves.clone();
            for t in self.triangles.as_chunks::<3>().0 {
                let t = t.map(|i| usize::from(self.from[i as usize]));
                for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0]), (t[1], t[0])] {
                    if old[b].length_squared() * 0.5 > moves[a].length_squared() {
                        moves[a] = old[b] * 0.7;
                    }
                }
            }
        }
        for (p, way) in points.iter_mut().zip(moves) {
            *p += way;
        }
        (points, &self.normal)
    }
}

/// How a point must move to be outside the skin and the clothes.
fn way_out(point: Vec3, obstacles: &[Obstacle]) -> Vec3 {
    let mut p = point;
    for o in obstacles {
        let near = o
            .points
            .iter()
            .zip(o.normals)
            .map(|(q, n)| (q.distance_squared(p), q, n))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((far, q, n)) = near {
            let depth = o.gap - (p - *q).dot(*n);
            if depth > 0.0 && far < 64.0 {
                p += *n * depth;
            }
        }
    }
    p - point
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_style_is_in_the_file_and_on_the_head() {
        let data = BodyData::load();
        for &hair in Hair::ALL {
            let Some(strands) = Strands::load(&data, hair) else { continue };
            assert_eq!(strands.uvs.len(), strands.from.len());
            assert!(strands.triangles.iter().all(|&i| (i as usize) < strands.from.len()));
            let (points, _) = strands.hang(&data, &data.points, &[]);
            let top = points.iter().map(|p| p.y).fold(f32::MIN, f32::max);
            assert!((83.0..90.0).contains(&top), "{hair:?}: the top is at {top}");
            assert!(hair.picture().is_some(), "{hair:?} has no picture");
        }
    }

    #[test]
    fn long_hair_moves_outside_an_obstacle() {
        let data = BodyData::load();
        let strands = Strands::load(&data, Hair::Long).expect("long hair has strips");
        // A wall behind the back. Only hair behind it is outside.
        let wall: Vec<Vec3> = (0..40)
            .flat_map(|i| (0..40).map(move |j| Vec3::new(i as f32 - 20.0, j as f32 + 10.0, -9.0)))
            .collect();
        let normals = vec![Vec3::NEG_Z; wall.len()];
        let wall = Obstacle { points: &wall, normals: &normals, gap: 0.5 };
        let (points, _) = strands.hang(&data, &data.points, &[wall]);
        let inside = |p: &&Vec3| (20.0..45.0).contains(&p.y) && p.z > -9.4;
        assert_eq!(points.iter().filter(inside).count(), 0);
    }
}
