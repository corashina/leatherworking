//! The soft light and the reflections of the room on the leather, the metal and the bench.
//! `assets/reflections.bin` holds them. The example `reflections` makes this file.
//!
//! Bevy can make them in the game too, but not in each browser: it needs 6 storage textures in one
//! shader stage, and WebGPU promises only 4.

use bevy::asset::RenderAssetUsages;
use bevy::light::EnvironmentMapLight;
use bevy::prelude::*;
use bevy::render::render_resource::{
    Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
};

/// The file has the soft light first, then the reflections. Each cube has its 6 sides in sequence,
/// and each side has all its sizes, the largest first. A pixel has 4 half floats.
const FILE: &[u8] = include_bytes!("../assets/reflections.bin");
/// The width of a side in pixels, and the number of sizes.
const SOFT: (u32, u32) = (32, 1);
const SHARP: (u32, u32) = (64, 7);

pub fn reflections(images: &mut Assets<Image>) -> EnvironmentMapLight {
    let (soft, sharp) = FILE.split_at(bytes(SOFT));
    EnvironmentMapLight {
        diffuse_map: images.add(cube(SOFT, soft)),
        specular_map: images.add(cube(SHARP, sharp)),
        intensity: 420.0,
        ..default()
    }
}

fn bytes((width, sizes): (u32, u32)) -> usize {
    (0..sizes).map(|i| (width >> i).pow(2) as usize * 6 * 8).sum()
}

fn cube((width, sizes): (u32, u32), data: &[u8]) -> Image {
    let size = Extent3d { width, height: width, depth_or_array_layers: 6 };
    let mut image = Image::new_uninit(
        size,
        TextureDimension::D2,
        TextureFormat::Rgba16Float,
        RenderAssetUsages::RENDER_WORLD,
    );
    image.data = Some(data.to_vec());
    image.texture_descriptor.mip_level_count = sizes;
    image.texture_view_descriptor =
        Some(TextureViewDescriptor { dimension: Some(TextureViewDimension::Cube), ..default() });
    image
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_file_has_all_sizes_of_both_cubes() {
        assert_eq!(FILE.len(), bytes(SOFT) + bytes(SHARP));
    }

    #[test]
    fn the_window_side_is_brighter_than_the_floor() {
        // The mean of the exponent bits is enough to compare the light of two sides.
        let side = bytes(SOFT) / 6;
        let light = |i: usize| -> u32 {
            let (pixels, _) = FILE[i * side..(i + 1) * side].as_chunks::<8>();
            pixels.iter().map(|p| u32::from(u16::from_le_bytes([p[0], p[1]]))).sum()
        };
        // The sides are +x, -x, +y, -y, +z, -z. The window is at -x.
        assert!(light(1) > light(3), "{} {}", light(1), light(3));
    }
}
