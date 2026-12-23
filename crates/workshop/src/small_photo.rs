//! A small photo of each finished item. `app` keeps it, so the list of sold items can show it.
//! A camera of its own takes it at the result screen. "Save photo" makes a new one.

use std::f32::consts::FRAC_PI_4;
use std::io::Cursor;

use bevy::camera::{Hdr, RenderTarget};
use bevy::core_pipeline::tonemapping::Tonemapping;
use bevy::light::{EnvironmentMapLight, ShadowFilteringMethod};
use bevy::prelude::*;
use bevy::render::render_resource::TextureFormat;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use game_ui::{Place, Screens};
use leather_core::ecs::BenchCamera;

use crate::orbit::{Orbit, first_view};

pub const SMALL_PHOTO: UVec2 = UVec2::new(320, 200);
/// The shadows and the shader programs of a new camera need some frames.
const FRAMES: u8 = 6;

/// The item that needs a small photo. `app` sets this while the item is on the result screen.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct ItemPhoto {
    /// The number of the item in the save. `None`: the game does not keep a photo of this item.
    pub item: Option<u32>,
    pub is_missing: bool,
}

/// A new small photo as a PNG file.
#[derive(Message, Clone, Debug)]
pub struct NewSmallPhoto {
    pub item: u32,
    pub png: Vec<u8>,
}

/// The camera for one photo.
#[derive(Component)]
pub(crate) struct SmallCamera {
    item: u32,
    target: Handle<Image>,
    /// The frames until the photo. `None`: the graphics card makes it now.
    wait: Option<u8>,
}

type Look<'a> = (&'a Msaa, &'a Tonemapping, Option<&'a EnvironmentMapLight>);

pub(crate) fn take(
    mut commands: Commands,
    screens: Res<Screens>,
    wanted: Res<ItemPhoto>,
    orbit: Res<Orbit>,
    mut images: ResMut<Assets<Image>>,
    usual: Single<Look, With<BenchCamera>>,
    mut cameras: Query<(Entity, &mut SmallCamera)>,
) {
    let item = wanted.item.filter(|_| wanted.is_missing && screens.place() == Place::Result);
    let mut is_busy = false;
    for (entity, mut camera) in &mut cameras {
        match camera.wait {
            // The picture is on its way, also when the player sells the item now.
            None => is_busy = true,
            _ if item != Some(camera.item) => commands.entity(entity).despawn(),
            Some(0) => {
                is_busy = true;
                camera.wait = None;
                let shot = Screenshot::image(camera.target.clone());
                commands.spawn(shot).observe(keep(entity, camera.item));
            }
            Some(frames) => {
                is_busy = true;
                camera.wait = Some(frames - 1);
            }
        }
    }
    let Some(item) = item.filter(|_| !is_busy) else { return };
    let (UVec2 { x, y }, format) = (SMALL_PHOTO, TextureFormat::Rgba8UnormSrgb);
    let target = images.add(Image::new_target_texture(x, y, format, None));
    let (msaa, tones, reflections) = *usual;
    let distance = orbit.radius * 1.12 / (FRAC_PI_4 / 2.0).tan();
    let mut camera = commands.spawn((
        SmallCamera { item, target: target.clone(), wait: Some(FRAMES) },
        Camera3d::default(),
        Camera { order: -1, ..default() },
        RenderTarget::Image(target.into()),
        Hdr,
        *msaa,
        *tones,
        ShadowFilteringMethod::Gaussian,
        first_view(orbit.centre, distance),
    ));
    if let Some(reflections) = reflections {
        camera.insert(reflections.clone());
    }
}

fn keep(
    camera: Entity,
    item: u32,
) -> impl FnMut(On<ScreenshotCaptured>, Commands, Query<&mut SmallCamera>, MessageWriter<NewSmallPhoto>)
{
    move |taken, mut commands, mut cameras, mut photos| match small_png(&taken.image) {
        Some(png) => {
            photos.write(NewSmallPhoto { item, png });
            commands.entity(camera).try_despawn();
        }
        // The shader programs are not ready. Try again.
        None => {
            if let Ok(mut camera) = cameras.get_mut(camera) {
                camera.wait = Some(FRAMES * 4);
            }
        }
    }
}

/// The middle of the picture in the small size. `None`: the picture has only one colour.
pub(crate) fn small_png(image: &Image) -> Option<Vec<u8>> {
    let full = image.clone().try_into_dynamic().ok()?;
    let (width, height) = (full.width(), full.height());
    let wide = width.min(height * SMALL_PHOTO.x / SMALL_PHOTO.y);
    let high = height.min(width * SMALL_PHOTO.y / SMALL_PHOTO.x);
    let middle = full.crop_imm((width - wide) / 2, (height - high) / 2, wide, high);
    let small = middle.thumbnail_exact(SMALL_PHOTO.x, SMALL_PHOTO.y).to_rgb8();
    let first = small.get_pixel(0, 0);
    if small.pixels().all(|pixel| pixel == first) {
        return None;
    }
    let mut file = Cursor::new(Vec::new());
    small.write_to(&mut file, image::ImageFormat::Png).ok()?;
    Some(file.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::asset::RenderAssetUsages;
    use bevy::render::render_resource::{Extent3d, TextureDimension};

    fn picture(width: u32, height: u32, color: impl Fn(u32) -> u8) -> Image {
        let size = Extent3d { width, height, depth_or_array_layers: 1 };
        let data = (0..width * height).flat_map(|i| [color(i % width), 80, 40, 255]).collect();
        let format = TextureFormat::Bgra8UnormSrgb;
        Image::new(size, TextureDimension::D2, data, format, RenderAssetUsages::default())
    }

    #[test]
    fn a_large_picture_becomes_small() {
        for (width, height) in [(1200, 720), (400, 900), (320, 200)] {
            let png = small_png(&picture(width, height, |x| x as u8)).unwrap();
            let small = image::load_from_memory(&png).unwrap();
            assert_eq!((small.width(), small.height()), (SMALL_PHOTO.x, SMALL_PHOTO.y));
        }
    }

    #[test]
    fn an_empty_picture_is_not_a_photo() {
        assert!(small_png(&picture(320, 200, |_| 9)).is_none());
    }
}
