//! Reads `assets/body.bin`. `tools/bake.py` makes this file.

use std::collections::HashMap;

use bevy::math::{Vec2, Vec3};
use serde::Deserialize;

static FILE: &[u8] = include_bytes!("../assets/body.bin");

/// The body in its start shape, and each way to change it. Lengths are in cm. Up is +y, the face looks to +z.
pub struct BodyData {
    /// Points of the body and of the clothes. The heads of the bones come next, then the tails.
    pub points: Vec<Vec3>,
    /// The number of points that are not bone ends.
    pub mesh_points: usize,
    pub uvs: Vec<Vec2>,
    /// Four bones and their shares for each mesh point.
    pub joints: Vec<([u8; 4], [f32; 4])>,
    pub bones: Vec<Bone>,
    pub meshes: HashMap<String, Polygons>,
    pub targets: HashMap<String, Target>,
    /// True for the faces of `body` that use the picture of the head.
    pub head_faces: Vec<bool>,
    pub head_picture: HeadPicture,
}

#[derive(Deserialize)]
pub struct Bone {
    pub name: String,
    /// The place of the parent in the list. -1 for the first bone.
    pub parent: i32,
}

/// The picture of the head is a cylinder around the line x = 0, z = `z`.
#[derive(Deserialize, Clone, Copy)]
pub struct HeadPicture {
    pub low: f32,
    pub high: f32,
    pub z: f32,
}

/// Faces with three or more corners.
#[derive(Default, Clone)]
pub struct Polygons {
    pub sides: Vec<u8>,
    pub corner: Vec<u16>,
    pub corner_uv: Vec<u16>,
    /// Faces of `body` that are below these clothes.
    pub hides: Vec<u16>,
}

/// A change of the shape. It moves only some points.
pub struct Target {
    index: Vec<u16>,
    offset: Vec<[i16; 3]>,
    scale: f32,
}

impl Target {
    pub fn add_to(&self, points: &mut [Vec3], amount: f32) {
        let scale = self.scale * amount;
        for (&i, &[x, y, z]) in self.index.iter().zip(&self.offset) {
            points[i as usize] += Vec3::new(x.into(), y.into(), z.into()) * scale;
        }
    }
}

#[derive(Deserialize)]
struct Header {
    points: usize,
    used: usize,
    uvs: usize,
    position: usize,
    uv: usize,
    joint_index: usize,
    joint_weight: usize,
    bones: Vec<Bone>,
    meshes: HashMap<String, MeshInfo>,
    targets: HashMap<String, TargetInfo>,
    head_faces: usize,
    head_picture: HeadPicture,
}

#[derive(Deserialize)]
struct MeshInfo {
    faces: usize,
    sides: usize,
    corners: usize,
    corner: usize,
    corner_uv: usize,
    hides: usize,
    hides_count: usize,
}

#[derive(Deserialize)]
struct TargetInfo {
    count: usize,
    scale: f32,
    index: usize,
    #[serde(rename = "move")]
    offset: usize,
}

pub(crate) struct Blob(pub &'static [u8]);

impl Blob {
    pub fn read<const N: usize, T>(
        &self,
        start: usize,
        count: usize,
        f: fn([u8; N]) -> T,
    ) -> Vec<T> {
        let bytes = &self.0[start..start + count * N];
        bytes.as_chunks::<N>().0.iter().map(|&c| f(c)).collect()
    }

    pub fn f32s(&self, start: usize, count: usize) -> Vec<f32> {
        self.read(start, count, f32::from_le_bytes)
    }

    pub fn u16s(&self, start: usize, count: usize) -> Vec<u16> {
        self.read(start, count, u16::from_le_bytes)
    }
}

impl BodyData {
    /// The file is in the program, so an error here is an error in the build.
    pub fn load() -> Self {
        assert_eq!(&FILE[..4], b"LWCH", "assets/body.bin is not a body file");
        let length = u32::from_le_bytes(FILE[4..8].try_into().expect("4 bytes")) as usize;
        let h: Header =
            serde_json::from_slice(&FILE[8..8 + length]).expect("the header is correct");
        let blob = Blob(&FILE[8 + length..]);

        let weights = blob.f32s(h.joint_weight, h.used * 4);
        let joints = blob
            .read(h.joint_index, h.used, |b: [u8; 4]| b)
            .into_iter()
            .zip(weights.as_chunks::<4>().0.iter().copied())
            .collect();
        let body_faces = h.meshes["body"].faces;
        let meshes = h.meshes.into_iter().map(|(name, m)| {
            let polygons = Polygons {
                sides: blob.read(m.sides, m.faces, |[n]| n),
                corner: blob.u16s(m.corner, m.corners),
                corner_uv: blob.u16s(m.corner_uv, m.corners),
                hides: blob.u16s(m.hides, m.hides_count),
            };
            (name, polygons)
        });
        let targets = h.targets.into_iter().map(|(name, t)| {
            let target = Target {
                index: blob.u16s(t.index, t.count),
                offset: blob.read(t.offset, t.count, |b: [u8; 6]| {
                    [0, 2, 4].map(|i| i16::from_le_bytes([b[i], b[i + 1]]))
                }),
                scale: t.scale,
            };
            (name, target)
        });
        let mut data = Self {
            points: blob
                .f32s(h.position, h.points * 3)
                .as_chunks()
                .0
                .iter()
                .map(|&p| Vec3::from_array(p))
                .collect(),
            mesh_points: h.used,
            uvs: blob
                .f32s(h.uv, h.uvs * 2)
                .as_chunks()
                .0
                .iter()
                .map(|&p| Vec2::from_array(p))
                .collect(),
            joints,
            head_faces: blob.read(h.head_faces, body_faces, |[b]| b != 0),
            bones: h.bones,
            meshes: meshes.collect(),
            targets: targets.collect(),
            head_picture: h.head_picture,
        };
        data.add_glove();
        data
    }

    /// A glove is the skin of the hands. Its mesh is not in the file.
    fn add_glove(&mut self) {
        let head = |name: &str| self.bone_head(&self.points, self.bone(name));
        let wrist = head("wrist.L");
        let arm = (wrist - head("lowerarm02.L")).normalize();
        let body = &self.meshes["body"];
        let mut glove =
            Polygons { sides: vec![], corner: vec![], corner_uv: vec![], hides: vec![] };
        let mut at = 0;
        for (face, &sides) in body.sides.iter().enumerate() {
            let corners = at..at + usize::from(sides);
            at = corners.end;
            // The distance from the wrist to the fingers. In the start shape, the arms are far
            // from the body.
            let far = body.corner[corners.clone()].iter().map(|&p| {
                let p = self.points[usize::from(p)];
                (Vec3::new(p.x.abs(), p.y, p.z) - wrist).dot(arm)
                    - if p.x.abs() < 36.0 { 1000.0 } else { 0.0 }
            });
            let far = far.fold(f32::MAX, f32::min);
            if far > -4.6 {
                glove.sides.push(sides);
                glove.corner.extend(&body.corner[corners.clone()]);
                glove.corner_uv.extend(&body.corner_uv[corners]);
            }
            if far > -3.6 {
                glove.hides.push(face as u16);
            }
        }
        self.meshes.insert("glove".into(), glove);
    }

    /// The head of a bone in `points`.
    pub fn bone_head(&self, points: &[Vec3], bone: usize) -> Vec3 {
        points[self.mesh_points + bone]
    }

    pub fn bone_tail(&self, points: &[Vec3], bone: usize) -> Vec3 {
        points[self.mesh_points + self.bones.len() + bone]
    }

    /// The bones of the arms and the hands.
    pub fn arm_bones(&self) -> Vec<u16> {
        let names = ["upperarm", "lowerarm", "wrist", "finger"];
        let on_arm = |name: &str| names.iter().any(|n| name.starts_with(n));
        (0..self.bones.len()).filter(|&b| on_arm(&self.bones[b].name)).map(|b| b as u16).collect()
    }

    pub fn bone(&self, name: &str) -> usize {
        let found = self.bones.iter().position(|b| b.name == name);
        found.unwrap_or_else(|| panic!("no bone has the name {name}"))
    }
}
