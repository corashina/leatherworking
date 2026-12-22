//! A finished item that does not change, for example on the shelf. It needs no `Bench`.

use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;
use bevy::render::storage::ShaderBuffer;
use leather_core::ecs::BenchSet;

use crate::arrange::Drawings;
use crate::hair::Strand;
use crate::marks::stitch_ends;
use crate::material::LeatherMaterial;
use crate::pieces::{Shared, leather_material, shape};
use crate::thread::{stitch_place, stitches_mesh};

pub struct StillPlugin;

impl Plugin for StillPlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, draw.in_set(BenchSet::Draw));
    }
}

/// Draws an item as children of this entity. Make the content with `arrange`, and use
/// `Drawings::bounds` to find its size. The threads have less detail than on the bench.
///
/// If the entity has `RenderLayers` when it is spawned, all its parts get the same layers.
/// The leather needs the turn of its `Transform`, so insert the item again after a new turn.
#[derive(Component, Clone, Debug)]
#[require(Transform, Visibility)]
pub struct StillItem(pub Drawings);

fn draw(
    mut commands: Commands,
    shared: Option<Res<Shared>>,
    strand: Res<Strand>,
    items: Query<(Entity, &StillItem, &Transform, Option<&RenderLayers>), Changed<StillItem>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    mut leathers: ResMut<Assets<LeatherMaterial>>,
) {
    let Some(shared) = shared else { return };
    for (item, StillItem(drawings), place, layers) in &items {
        let layers = layers.cloned().unwrap_or_default();
        commands.entity(item).despawn_children().with_children(|item| {
            for piece in &drawings.pieces {
                let view = &piece.view;
                let mut entity = item.spawn((
                    Mesh3d(meshes.add(shape(piece))),
                    MeshMaterial3d(leathers.add(leather_material(
                        piece,
                        place.rotation,
                        &mut buffers,
                    ))),
                    Transform::from_isometry(piece.place),
                    layers.clone(),
                ));
                if view.stitches.is_empty() {
                    continue;
                }
                let ends = view
                    .stitches
                    .iter()
                    .map(|(from, to, tension)| (stitch_ends(&view.holes, *from, *to), *tension));
                let mesh = stitches_mesh(ends, piece.extra.bend.as_ref(), view.thickness_mm);
                entity.with_child((
                    Mesh3d(meshes.add(mesh)),
                    MeshMaterial3d(shared.thread.clone()),
                    stitch_place(view.thickness_mm),
                    layers.clone(),
                ));
            }
            for hair in strand.still(drawings, &mut meshes) {
                item.spawn((hair, layers.clone()));
            }
            for cap in &drawings.rivets {
                item.spawn((shared.rivet(*cap), layers.clone()));
            }
            for ring in &drawings.rings {
                item.spawn((shared.ring(*ring), layers.clone()));
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use craft::ItemWork;
    use craft::robot::{Player, finish};

    use crate::arrange;

    #[test]
    fn a_finished_item_has_a_size() {
        for (item, longest) in [("key_fob", 5.0..14.0), ("card_holder", 8.0..13.0)] {
            let mut work = ItemWork::start(item, "veg_tan", "AB").unwrap();
            finish(&mut work, &Player::PERFECT);
            let (low, high) = arrange(&work).bounds().unwrap();
            let size = high - low;
            assert!(longest.contains(&size.max_element()), "{item}: {size}");
            assert!(size.min_element() > 0.1, "{item}: {size}");
        }
        assert_eq!(crate::Drawings::default().bounds(), None);
    }
}
