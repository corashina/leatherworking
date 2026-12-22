//! The photo mode: focus, blur and light. All values go back when the player leaves.

use bevy::light::EnvironmentMapLight;
use bevy::post_process::dof::{DepthOfField, DepthOfFieldMode};
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use game_ui::view::{Notice, ResultView};
use game_ui::{Place, Screens};
use leather_core::ecs::BenchCamera;
use leather_render::{LampLight, WindowLight};

use crate::orbit::{Orbit, sheet_px};
use crate::room::RoomLight;
use crate::small_photo::{ItemPhoto, NewSmallPhoto, small_png};

/// The height of the film of the camera, in cm. With this, the blur is the blur of a real lens.
const FILM_CM: f32 = 1.866;
/// A small and a large opening of the lens: the f-numbers for the least and the most blur.
const F_NUMBER: (f32, f32) = (22.0, 1.2);
/// The part of the reflections that comes from the window. The other part is from the lamp.
const WINDOW_SHARE: f32 = 0.85;

/// What the player set.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct PhotoLook {
    /// -1.0 is the near side of the item, 1.0 is the far side.
    pub focus: f32,
    /// 0.0: everything is sharp.
    pub blur: f32,
    /// 1.0 is the usual light.
    pub window: f32,
    pub lamp: f32,
    /// The window light turns around the item. In degrees.
    pub turn: f32,
}

impl Default for PhotoLook {
    fn default() -> Self {
        Self { focus: 0.0, blur: 0.3, window: 1.0, lamp: 1.0, turn: 0.0 }
    }
}

/// The light before the photo mode opened.
pub(crate) struct Before {
    window: (f32, Transform),
    lamp: f32,
    room: Option<(f32, Quat)>,
}

/// The player clicks the item to focus there.
pub(crate) fn focus(
    orbit: Res<Orbit>,
    screens: Res<Screens>,
    camera: Single<(&Camera, &Transform), With<BenchCamera>>,
    mut look: ResMut<PhotoLook>,
) {
    let Some(clicked) = orbit.clicked.filter(|_| screens.place() == Place::Photo) else { return };
    let (camera, transform) = *camera;
    let Ok(ray) = camera.viewport_to_world(&GlobalTransform::from(*transform), clicked) else {
        return;
    };
    // The item is low and wide, so its middle height is a good place.
    let Some(far) = ray.intersect_plane(orbit.centre, InfinitePlane3d::new(Vec3::Y)) else {
        return;
    };
    let away = ray.get_point(far) - orbit.centre;
    look.focus = (away.dot(*transform.forward()) / orbit.radius).clamp(-1.0, 1.0);
}

type Reflections = (Entity, &'static Transform, Option<&'static mut EnvironmentMapLight>);

#[expect(clippy::too_many_arguments, reason = "each light is a different part of the scene")]
pub(crate) fn set_light(
    mut commands: Commands,
    screens: Res<Screens>,
    look: Res<PhotoLook>,
    orbit: Res<Orbit>,
    mut room: ResMut<RoomLight>,
    camera: Single<Reflections, (With<BenchCamera>, Without<WindowLight>)>,
    window: Single<(&mut DirectionalLight, &mut Transform), With<WindowLight>>,
    mut lamp: Single<&mut SpotLight, With<LampLight>>,
    mut before: Local<Option<Before>>,
) {
    let (camera, view, mut reflections) = camera.into_inner();
    let (mut window, mut from) = window.into_inner();
    if screens.place() != Place::Photo {
        if let Some(old) = before.take() {
            (window.illuminance, *from) = old.window;
            lamp.intensity = old.lamp;
            if let (Some(light), Some(room)) = (&mut reflections, old.room) {
                (light.intensity, light.rotation) = room;
            }
            room.set_if_neq(RoomLight::default());
            commands.entity(camera).remove::<DepthOfField>();
        }
        return;
    }
    let before = before.get_or_insert_with(|| Before {
        window: (window.illuminance, *from),
        lamp: lamp.intensity,
        room: reflections.as_ref().map(|r| (r.intensity, r.rotation)),
    });
    let turn = Quat::from_rotation_y(look.turn.to_radians());
    window.illuminance = before.window.0 * look.window;
    from.rotation = turn * before.window.1.rotation;
    lamp.intensity = before.lamp * look.lamp;
    room.set_if_neq(RoomLight(look.window * WINDOW_SHARE + look.lamp * (1.0 - WINDOW_SHARE)));
    if let (Some(light), Some((intensity, rotation))) = (&mut reflections, before.room) {
        light.intensity = intensity * room.0;
        light.rotation = turn * rotation;
    }

    // The distance along the view, as the lens measures it.
    let middle = (orbit.centre - view.translation).dot(*view.forward());
    let focal_distance = (middle + look.focus * orbit.radius).max(1.0);
    if look.blur > 0.0 {
        commands.entity(camera).insert(DepthOfField {
            mode: DepthOfFieldMode::Bokeh,
            focal_distance,
            sensor_height: FILM_CM,
            aperture_f_stops: F_NUMBER.0 * (F_NUMBER.1 / F_NUMBER.0).powf(look.blur),
            max_circle_of_confusion_diameter: 64.0,
            max_depth: 400.0,
        });
    } else {
        commands.entity(camera).remove::<DepthOfField>();
    }
}

/// Save the photo now.
#[derive(Message, Clone, Copy, Debug)]
pub(crate) struct SaveNow;

#[expect(clippy::too_many_arguments, reason = "the photo needs the item, the camera and the line")]
pub(crate) fn save(
    mut commands: Commands,
    mut wanted: MessageReader<SaveNow>,
    result: Res<ResultView>,
    keeps: Res<ItemPhoto>,
    ui_scale: Res<UiScale>,
    camera: Single<(&Camera, &bevy::camera::RenderTarget), With<BenchCamera>>,
    mut notice: ResMut<Notice>,
    mut wait: Local<Option<u8>>,
) {
    if wanted.read().count() > 0 {
        // An old line can be above the item. It goes away before the picture.
        notice.0 = None;
        *wait = Some(2);
        return;
    }
    match &mut *wait {
        None => return,
        Some(0) => *wait = None,
        Some(frames) => {
            *frames -= 1;
            return;
        }
    }
    let (camera, target) = *camera;
    let scale = ui_scale.0 * camera.target_scaling_factor().unwrap_or(1.0);
    let name = file_name(&result.item, result.quality);
    let item = keeps.item;
    commands.spawn(Screenshot(target.clone())).observe(
        move |taken: On<ScreenshotCaptured>,
              mut commands: Commands,
              mut notice: ResMut<Notice>,
              mut small: MessageWriter<NewSmallPhoto>| {
            let size = taken.image.size();
            // The white sheet is not a part of the photo.
            let Some(image) = left_part(&taken.image, size.x - sheet_px(size, scale) as u32) else {
                notice.0 = Some("The photo cannot be saved.".into());
                return;
            };
            // The shelf shows the photo of the player after the sale.
            if let Some((item, png)) = item.zip(small_png(&image)) {
                small.write(NewSmallPhoto { item, png });
            }
            let mut file = commands.spawn_empty();
            let entity = file.id();
            file.observe(save_to_disk(name.clone()))
                .trigger(|_| ScreenshotCaptured { entity, image })
                .despawn();
            notice.0 = Some(format!("The photo is in your downloads: {name}"));
        },
    );
}

/// For example `card-holder-quality-84.png`.
fn file_name(item: &str, quality: u8) -> String {
    let name: String =
        item.chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    format!("{}-quality-{quality}.png", name.to_lowercase())
}

/// The first `width` pixels of each row.
fn left_part(image: &Image, width: u32) -> Option<Image> {
    let size = image.size();
    let data = image.data.as_deref()?;
    let row = data.len() / size.y.max(1) as usize;
    let part = row / size.x.max(1) as usize * width.min(size.x) as usize;
    if part == 0 {
        return None;
    }
    let mut result = image.clone();
    result.data = Some(data.chunks_exact(row).flat_map(|r| &r[..part]).copied().collect());
    result.texture_descriptor.size.width = width.min(size.x);
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use bevy::asset::RenderAssetUsages;
    use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

    #[test]
    fn the_photo_has_no_sheet() {
        let size = Extent3d { width: 3, height: 2, depth_or_array_layers: 1 };
        let data: Vec<u8> = (0..24).collect();
        let format = TextureFormat::Rgba8UnormSrgb;
        let image =
            Image::new(size, TextureDimension::D2, data, format, RenderAssetUsages::default());
        let part = left_part(&image, 2).unwrap();
        assert_eq!(part.size(), UVec2::new(2, 2));
        let expected: Vec<u8> = (0..8).chain(12..20).collect();
        assert_eq!(part.data.unwrap(), expected);
        assert!(left_part(&image, 0).is_none());
    }

    #[test]
    fn a_file_name_has_only_simple_letters() {
        assert_eq!(file_name("Card holder", 84), "card-holder-quality-84.png");
        assert_eq!(file_name("Étui/1", 5), "-tui-1-quality-5.png");
    }
}
