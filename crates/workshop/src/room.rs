//! The room around the bench: one box with a picture that is already out of focus.

use bevy::asset::RenderAssetUsages;
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::mesh::{Indices, PrimitiveTopology};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use half::f16;

use crate::walls::{BORDER, PICTURE, WALLS, to_light};

/// How bright the room is. 1.0 is a clear day. The photo mode changes it.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct RoomLight(pub f32);

impl Default for RoomLight {
    fn default() -> Self {
        Self(1.0)
    }
}

#[derive(Component)]
pub(crate) struct Room;

pub(crate) fn spawn(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    commands.spawn((
        Room,
        NotShadowCaster,
        NotShadowReceiver,
        Mesh3d(meshes.add(room_mesh())),
        // The picture has its light. No lamp and no window changes it.
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color_texture: Some(images.add(picture())),
            unlit: true,
            ..default()
        })),
    ));
}

pub(crate) fn set_light(
    light: Res<RoomLight>,
    room: Query<&MeshMaterial3d<StandardMaterial>, With<Room>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    if light.is_changed() && !light.is_added() {
        for handle in &room {
            if let Some(mut material) = materials.get_mut(&handle.0) {
                material.base_color = LinearRgba::gray(light.0).into();
            }
        }
    }
}

fn room_mesh() -> Mesh {
    let (mut positions, mut normals, mut uvs, mut indices) = (vec![], vec![], vec![], vec![]);
    for wall in WALLS {
        let [wide, high] = wall.size.map(|n| n as f32);
        let first = positions.len() as u32;
        for (x, y) in [(0.0, 0.0), (wide, 0.0), (wide, high), (0.0, high)] {
            positions.push(wall.place(x, y));
            let mut normal = [0.0; 3];
            normal[wall.axis] = if wall.high { -1.0 } else { 1.0 };
            normals.push(normal);
            uvs.push([
                (wall.at[0] as f32 + x) / PICTURE[0] as f32,
                (wall.at[1] as f32 + y) / PICTURE[1] as f32,
            ]);
        }
        let corner = |i: u32| Vec3::from(positions[(first + i) as usize]);
        let faces = (corner(1) - corner(0)).cross(corner(2) - corner(0));
        let inside = faces.dot(Vec3::from(normals[first as usize])) > 0.0;
        let order = if inside { [0, 1, 2, 0, 2, 3] } else { [0, 2, 1, 0, 3, 2] };
        indices.extend(order.map(|i| first + i));
    }
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, positions)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_indices(Indices::U32(indices))
}

/// The file has 8 bits for each value. The windows are 1000 times brighter than the dark corners,
/// so the graphics card gets 16-bit numbers.
fn picture() -> Image {
    let file = Image::from_buffer(
        include_bytes!("../assets/room.png"),
        ImageType::Extension("png"),
        CompressedImageFormats::NONE,
        false,
        ImageSampler::linear(),
        RenderAssetUsages::RENDER_WORLD,
    )
    .expect("the picture is part of the program");
    assert_eq!(file.size().to_array(), PICTURE.map(|n| n as u32), "make the picture again");
    let bytes = file.data.as_deref().unwrap_or_default();
    let light: Vec<f32> = (0..=255).map(|value| to_light(value as f32 / 255.0)).collect();
    let mut values = vec![[0.0f32; 3]; PICTURE[0] * PICTURE[1]];
    for (value, pixel) in values.iter_mut().zip(bytes.chunks_exact(4)) {
        *value = [light[pixel[0] as usize], light[pixel[1] as usize], light[pixel[2] as usize]];
    }
    for wall in WALLS {
        smooth(&mut values, wall.at.map(|n| n - BORDER), wall.size.map(|n| n + 2 * BORDER));
    }
    let one = f16::ONE.to_le_bytes();
    let data = values
        .iter()
        .flat_map(|p| p.iter().flat_map(|v| f16::from_f32(*v).to_le_bytes()).chain(one));
    let mut image = Image::new(
        Extent3d {
            width: PICTURE[0] as u32,
            height: PICTURE[1] as u32,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data.collect(),
        TextureFormat::Rgba16Float,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.sampler = ImageSampler::linear();
    image
}

/// Mixes near pixels in one part of the picture. This removes the noise and the steps of the file.
fn smooth(values: &mut [[f32; 3]], at: [usize; 2], size: [usize; 2]) {
    const SHARE: [f32; 5] = [1.0 / 16.0, 4.0 / 16.0, 6.0 / 16.0, 4.0 / 16.0, 1.0 / 16.0];
    for (step, count, other, lines) in
        [(1, size[0], PICTURE[0], size[1]), (PICTURE[0], size[1], 1, size[0])]
    {
        let start = at[1] * PICTURE[0] + at[0];
        let mut line = vec![[0.0f32; 3]; count];
        for i in 0..lines {
            let first = start + i * other;
            for (k, value) in line.iter_mut().enumerate() {
                *value = values[first + k * step];
            }
            for k in 0..count {
                let mut sum = [0.0; 3];
                for (j, share) in SHARE.iter().enumerate() {
                    let near = line[(k + j).saturating_sub(2).min(count - 1)];
                    for (sum, near) in sum.iter_mut().zip(near) {
                        *sum += near * share;
                    }
                }
                values[first + k * step] = sum;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::walls::{BRIGHTEST, EYE, HIGH, LOW, to_value};

    #[test]
    fn the_parts_of_the_picture_do_not_touch() {
        let mut used = vec![false; PICTURE[0] * PICTURE[1]];
        for wall in WALLS {
            for y in wall.at[1] - BORDER..wall.at[1] + wall.size[1] + BORDER {
                for x in wall.at[0] - BORDER..wall.at[0] + wall.size[0] + BORDER {
                    assert!(x < PICTURE[0], "{wall:?}");
                    let pixel = &mut used[y * PICTURE[0] + x];
                    assert!(!*pixel, "{wall:?} at {x}, {y}");
                    *pixel = true;
                }
            }
        }
    }

    #[test]
    fn each_wall_reaches_the_corners_of_the_room() {
        for wall in WALLS {
            let [wide, high] = wall.size.map(|n| n as f32);
            for (x, y) in [(0.0, 0.0), (wide, high)] {
                for (k, value) in wall.place(x, y).into_iter().enumerate() {
                    assert!((value - LOW[k]).abs() < 0.01 || (value - HIGH[k]).abs() < 0.01);
                }
            }
        }
    }

    #[test]
    fn the_walls_look_to_the_bench() {
        let mesh = room_mesh();
        let points = mesh.attribute(Mesh::ATTRIBUTE_POSITION).unwrap().as_float3().unwrap();
        let order: Vec<usize> = mesh.indices().unwrap().iter().collect();
        for face in order.chunks(3) {
            let [a, b, c] = [0, 1, 2].map(|i| Vec3::from(points[face[i]]));
            assert!((b - a).cross(c - a).dot(Vec3::from(EYE) - a) > 0.0);
        }
    }

    #[test]
    fn a_value_gives_the_light_back() {
        for light in [0.01, 0.2, 1.0, 6.0] {
            assert!((to_light(to_value(light)) / light - 1.0).abs() < 1e-3);
        }
        assert_eq!(to_value(0.0), 0.0);
        assert_eq!(to_value(2.0 * BRIGHTEST), 1.0);
    }

    #[test]
    fn the_picture_has_dark_corners_and_bright_windows() {
        let image = picture();
        let data = image.data.unwrap();
        let red = data.chunks_exact(8).map(|p| f16::from_le_bytes([p[0], p[1]]).to_f32());
        let (low, high) = red.fold((f32::MAX, 0.0f32), |(a, b), v| (a.min(v), b.max(v)));
        assert!(low < 0.02 && high > 3.0, "{low} {high}");
    }
}
