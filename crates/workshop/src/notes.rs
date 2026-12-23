//! The numbers on the leather after an exercise. The text of the result has the same numbers.

use bevy::prelude::*;
use game_ui::widgets::{NUMBER_PX, number};
use game_ui::{Place, ScreenRoot, Screens, Theme};
use leather_core::ecs::BenchCamera;
use leather_render::Drawings;

/// The place of a number in the 3D scene.
#[derive(Component)]
pub(crate) struct NumberAt(Vec3);

/// The numbers are below the sheets of the screen, and they go away with it.
pub(crate) fn build(
    mut commands: Commands,
    theme: Res<Theme>,
    drawings: Res<Drawings>,
    roots: Query<(Entity, Ref<ScreenRoot>)>,
    old: Query<Entity, With<NumberAt>>,
) {
    let here = |r: &ScreenRoot| *r == ScreenRoot::Place(Place::Result);
    let Some((root, state)) = roots.iter().find(|(_, r)| here(r)) else { return };
    if !state.is_added() && !drawings.is_changed() {
        return;
    }
    for entity in &old {
        commands.entity(entity).despawn();
    }
    let places = leather_render::number_places(&drawings.notes);
    commands.entity(root).with_children(|p| {
        for (value, at) in places {
            number(p, &theme, value)
                .insert((NumberAt(at), Visibility::Hidden, ZIndex(-1)))
                .entry::<Node>()
                .and_modify(|mut node| node.position_type = PositionType::Absolute);
        }
    });
}

pub(crate) fn place(
    ui_scale: Res<UiScale>,
    screens: Res<Screens>,
    camera: Single<(&Camera, &Transform), With<BenchCamera>>,
    mut numbers: Query<(&NumberAt, &mut Node, &mut Visibility)>,
) {
    if screens.place() != Place::Result {
        return;
    }
    let (camera, transform) = *camera;
    let view = GlobalTransform::from(*transform);
    for (at, mut node, mut visibility) in &mut numbers {
        let Ok(at) = camera.world_to_viewport(&view, at.0) else {
            visibility.set_if_neq(Visibility::Hidden);
            continue;
        };
        let corner = at / ui_scale.0 - NUMBER_PX / 2.0;
        // Whole pixels keep the text sharp.
        let (left, top) = (px(corner.x.round()), px(corner.y.round()));
        if node.left != left || node.top != top {
            (node.left, node.top) = (left, top);
        }
        visibility.set_if_neq(Visibility::Inherited);
    }
}
