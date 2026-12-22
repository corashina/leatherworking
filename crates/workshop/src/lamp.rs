//! The warm lamp that stands on the bench. `leather_render` makes its light.

use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use game_ui::{Place, Screens};
use leather_core::ecs::BenchCamera;
use leather_render::{Drawings, LampLight};
use tool_models::shape::Shape;
use tool_models::{Surface, ToolMaterial};

use crate::plain_mesh;

/// The light of the lamp starts nearer to the leather than this. Thus the shade is not in the way of
/// the camera, and the light has the same direction.
const HEAD: Vec3 = Vec3::new(30.0, 33.2, 14.2);
const ELBOW: Vec3 = Vec3::new(63.0, 43.0, -12.0);
const FOOT: Vec3 = Vec3::new(57.0, 0.0, -22.0);
/// The camera needs this much free space around its line to the leather.
const FREE_CM: f32 = 15.0;

/// The light is at least this far above the top of the item.
const ABOVE_CM: f32 = 14.0;
/// If the light goes farther away than this, the lamp does not fit on the bench.
const ON_BENCH: f32 = 1.3;

/// The distance of the light from the leather. 1 is the usual distance. A tall item needs more.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub(crate) struct Away(f32);

impl Default for Away {
    fn default() -> Self {
        Self(1.0)
    }
}

#[derive(Component)]
pub(crate) struct Lamp;

/// The part of the lamp that is bright.
#[derive(Component)]
pub(crate) struct Bulb;

pub(crate) const BULB: LinearRgba = LinearRgba::rgb(16.0, 9.0, 3.6);
const INSIDE: LinearRgba = LinearRgba::rgb(2.6, 1.35, 0.5);

pub(crate) fn spawn(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut paints: ResMut<Assets<ToolMaterial>>,
    mut plain: ResMut<Assets<StandardMaterial>>,
) {
    let bulb = Shape::ball(Vec3::new(2.4, 2.9, 2.4), 28).moved(0.0, 3.4, 0.0);
    let [lining, bulb] = [lining(), bulb].map(|shape| Mesh3d(meshes.add(plain_mesh(&shape))));
    let mut mesh = |shape: Shape| Mesh3d(meshes.add(shape.finish().to_mesh()));
    let enamel = paints.add(Surface::paint(Color::srgb(0.055, 0.14, 0.105)).to_material());
    let brass = paints.add(Surface::brass().to_material());
    let mut bright = |color: LinearRgba| {
        MeshMaterial3d(plain.add(StandardMaterial {
            base_color: color.into(),
            unlit: true,
            ..default()
        }))
    };
    // The opening of the shade looks along -y.
    let toward = Quat::from_rotation_arc(Vec3::NEG_Y, -HEAD.normalize());
    let head = Transform::from_translation(HEAD).with_rotation(toward);
    // The light comes from a point in front of the shade, so a shadow of the lamp would be wrong.
    commands.spawn((Lamp, Transform::default(), Visibility::default())).with_children(|lamp| {
        for (shape, paint, place) in [
            (shade(), &enamel, head),
            (joints(), &brass, Transform::IDENTITY),
            (foot(), &enamel, Transform::from_translation(FOOT)),
        ] {
            lamp.spawn((mesh(shape), MeshMaterial3d(paint.clone()), place, NotShadowCaster));
        }
        lamp.spawn((lining, bright(INSIDE), head, NotShadowCaster, Bulb));
        lamp.spawn((bulb, bright(BULB), head, NotShadowCaster, Bulb));
    });
}

/// Moves the light away from a tall item, for example a bag. The leather gets the same light.
pub(crate) fn move_away(
    drawings: Res<Drawings>,
    screens: Res<Screens>,
    mut away: ResMut<Away>,
    light: Single<(&mut SpotLight, &mut Transform), With<LampLight>>,
    mut lamp: Query<&mut Transform, (With<Lamp>, Without<LampLight>)>,
    mut usual: Local<Option<(Vec3, f32, f32)>>,
) {
    // The photo mode changes the same light, and puts it back when it closes.
    if screens.place() == Place::Photo {
        return;
    }
    let (mut light, mut place) = light.into_inner();
    let (at, intensity, range) =
        *usual.get_or_insert((place.translation, light.intensity, light.range));
    let bounds = drawings.bounds().unwrap_or_default();
    let new = distance(bounds.1.y, at.y);
    if away.0 == new {
        return;
    }
    away.0 = new;
    // It looks at the middle of a tall item. A flat item is at 0.
    let middle = Vec3::Y * bounds.1.y / 2.0 * (new - 1.0).min(1.0);
    *place = Transform::from_translation(at * new).looking_at(middle, Vec3::Y);
    light.intensity = intensity * new * new;
    light.range = range * new;
    for mut lamp in &mut lamp {
        lamp.scale = Vec3::splat(new.min(ON_BENCH));
    }
}

fn distance(top: f32, light: f32) -> f32 {
    ((top + ABOVE_CM) / light).max(1.0)
}

/// The lamp must not be between the camera and the leather.
pub(crate) fn hide(
    camera: Query<&Transform, With<BenchCamera>>,
    away: Res<Away>,
    light: Query<&SpotLight, With<LampLight>>,
    mut lamp: Query<&mut Visibility, With<Lamp>>,
    bulbs: Query<&MeshMaterial3d<StandardMaterial>, With<Bulb>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    // The full light, and the part of it that the bulb shows.
    mut memory: Local<(Option<f32>, f32)>,
) {
    let (full, shown) = &mut *memory;
    let Ok(camera) = camera.single() else { return };
    let from = camera.translation;
    let free = away.0 <= ON_BENCH
        && [HEAD, HEAD.lerp(ELBOW, 0.5)].into_iter().all(|p| is_free(p * away.0, from));
    for mut visibility in &mut lamp {
        visibility.set_if_neq(if free { Visibility::Inherited } else { Visibility::Hidden });
    }
    // The bulb follows the light.
    let Ok(light) = light.single() else { return };
    let intensity = light.intensity / (away.0 * away.0);
    let part = intensity / *full.get_or_insert(intensity.max(1.0));
    if (*shown - part).abs() > 1e-3 {
        *shown = part;
        for (bulb, color) in bulbs.iter().zip([INSIDE, BULB]) {
            if let Some(mut material) = materials.get_mut(&bulb.0) {
                material.base_color = (color * part.max(0.02)).with_alpha(1.0).into();
            }
        }
    }
}

/// The distance from `place` to the line from the camera to the leather is sufficient.
fn is_free(place: Vec3, camera: Vec3) -> bool {
    let along = (place.dot(camera) / camera.length_squared().max(0.01)).clamp(0.0, 1.0);
    place.distance(camera * along) > FREE_CM
}

fn turned(profile: &[(f32, f32)]) -> Shape {
    Shape::lathe(&profile.iter().copied().map(Vec2::from).collect::<Vec<_>>(), 64)
}

/// A deep shade with a rolled edge. Its opening is at y = 0.
fn shade() -> Shape {
    turned(&[
        (8.6, 0.0),
        (8.95, 0.05),
        (9.0, 0.35),
        (8.75, 0.6),
        (8.2, 2.6),
        (7.0, 5.4),
        (5.2, 7.8),
        (3.6, 9.0),
        (3.1, 9.4),
        (3.0, 12.6),
        (2.6, 13.1),
        (0.0, 13.2),
    ])
}

/// The bright inside of the shade.
fn lining() -> Shape {
    turned(&[(0.0, 8.0), (3.2, 7.9), (5.0, 7.0), (6.7, 5.0), (7.9, 2.4), (8.6, 0.02)])
}

fn joints() -> Shape {
    let back = HEAD + HEAD.normalize() * 11.0;
    let rod = |a: Vec3, b: Vec3| Shape::tube(&[a, b], 20, |_| 0.62);
    let knob = |at: Vec3| Shape::ball(Vec3::splat(1.35), 24).moved(at.x, at.y, at.z);
    let low = FOOT + Vec3::Y * 2.4;
    Shape::join([rod(low, ELBOW), rod(ELBOW, back), knob(ELBOW), knob(back), knob(low)])
}

fn foot() -> Shape {
    turned(&[(0.0, 0.0), (9.4, 0.0), (9.6, 0.25), (9.5, 0.9), (8.8, 1.4), (3.0, 1.9), (0.0, 2.1)])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lamp_goes_away_when_it_is_before_the_leather() {
        assert!(!is_free(HEAD, HEAD * 1.4), "the camera is behind the lamp");
        assert!(!is_free(HEAD, HEAD + Vec3::X * 5.0), "the camera is in the shade");
        assert!(is_free(HEAD, Vec3::new(0.0, 22.0, 15.0)), "the usual view");
        assert!(is_free(HEAD, Vec3::ZERO));
    }

    #[test]
    fn the_light_is_above_a_tall_item() {
        assert_eq!(distance(1.5, 21.0), 1.0, "a wallet has the usual light");
        assert!(distance(39.0, 21.0) * 21.0 >= 39.0 + ABOVE_CM);
    }

    #[test]
    fn the_lamp_shines_to_the_leather() {
        let turn = Quat::from_rotation_arc(Vec3::NEG_Y, -HEAD.normalize());
        assert!((turn * Vec3::NEG_Y).dot(-HEAD.normalize()) > 0.999);
    }
}
