//! Puts worn items on the screen.

use std::sync::Arc;

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::{NoFrustumCulling, RenderLayers};
use bevy::math::Vec3A;
use bevy::mesh::skinning::SkinnedMesh;
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;
use bevy::render::storage::ShaderBuffer;
use leather_render::{
    LeatherMaterial, StillItem, ThreadMaterial, Tint, leather_material, thread_material,
};

use super::{MadeItem, Shell, Solid, Worn};

/// The leather items on a character. Put it on the entity of the `Character`.
#[derive(Component, Clone, Debug, Default)]
pub struct WornItems(pub Vec<Arc<MadeItem>>);

impl PartialEq for WornItems {
    fn eq(&self, other: &Self) -> bool {
        self.0.len() == other.0.len() && self.0.iter().zip(&other.0).all(|(a, b)| Arc::ptr_eq(a, b))
    }
}

impl WornItems {
    pub(crate) fn list(&self) -> Vec<&MadeItem> {
        self.0.iter().map(AsRef::as_ref).collect()
    }
}

#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct WornStores<'w> {
    leathers: Option<ResMut<'w, Assets<LeatherMaterial>>>,
    threads: Option<ResMut<'w, Assets<ThreadMaterial>>>,
    buffers: Option<ResMut<'w, Assets<ShaderBuffer>>>,
}

/// Draws the items below the character. Gives all new entities.
#[expect(clippy::too_many_arguments, reason = "it puts values from many stores together")]
pub(crate) fn spawn(
    commands: &mut Commands,
    character: Entity,
    worn: &[Worn],
    skin: &SkinnedMesh,
    heads: &[Vec3],
    layers: &RenderLayers,
    meshes: &mut Assets<Mesh>,
    plain: &mut Assets<StandardMaterial>,
    stores: &mut WornStores,
) -> Vec<Entity> {
    let WornStores { leathers: Some(leathers), threads: Some(threads), buffers: Some(buffers) } =
        stores
    else {
        return vec![];
    };
    let mut made = Vec::new();
    let mut add = |commands: &mut Commands, shell: &Shell, turns: bool| {
        let mut new = mesh(shell);
        // Only the leather reads a turn. In other materials, this value is a colour.
        if turns {
            new.insert_attribute(Mesh::ATTRIBUTE_COLOR, shell.turns.clone());
        }
        let part = (
            Mesh3d(meshes.add(new)),
            skin.clone(),
            // The bounds of the mesh do not follow the bones.
            NoFrustumCulling,
            layers.clone(),
            ChildOf(character),
        );
        let id = commands.spawn(part).id();
        made.push(id);
        id
    };
    for item in worn {
        for piece in &item.leather {
            let material = leathers.add(leather_material(&piece.drawing, Quat::IDENTITY, buffers));
            let id = add(commands, &piece.shell, true);
            commands.entity(id).insert(MeshMaterial3d(material));
        }
        if !item.thread.triangles.is_empty() {
            let id = add(commands, &item.thread, false);
            commands
                .entity(id)
                .insert(MeshMaterial3d(threads.add(thread_material(item.tint.thread))));
        }
        for (solid, shell) in &item.solid {
            let id = add(commands, shell, false);
            commands.entity(id).insert(MeshMaterial3d(plain.add(material(*solid, &item.tint))));
        }
    }
    for part in worn.iter().flat_map(|w| &w.firm) {
        let mut place = part.place;
        place.translation -= Vec3A::from(heads[part.bone]);
        let mut entity = commands.spawn((
            layers.clone(),
            StillItem(part.drawings.clone()),
            Transform::from_isometry(place).with_scale(part.scale),
            ChildOf(skin.joints[part.bone]),
        ));
        if let Some(from) = part.hangs_from {
            entity.insert(Hangs { from, grip: place * from, turn: part.place.rotation });
        }
        made.push(entity.id());
    }
    made
}

/// A bag in the hand. It stays vertical when the arm moves.
#[derive(Component)]
pub(crate) struct Hangs {
    /// The point of the bag that the hand holds.
    from: Vec3,
    /// The same point in the space of the bone.
    grip: Vec3,
    /// The turn of the bag in the space of the character.
    turn: Quat,
}

/// `bone` is the turn of the bone in the space of the character.
pub(crate) fn hang(hangs: &Hangs, bone: Quat, place: &mut Transform) {
    place.rotation = bone.inverse() * hangs.turn;
    place.translation = hangs.grip - place.rotation * hangs.from;
}

fn material(solid: Solid, tint: &Tint) -> StandardMaterial {
    // The case of a watch keeps its steel.
    if let (Solid::Brass, Some(metal)) = (solid, tint.metal) {
        return metal.material();
    }
    let (color, metallic, perceptual_roughness) = match solid {
        Solid::Steel => (Color::srgb(0.72, 0.72, 0.73), 1.0, 0.24),
        Solid::Dial => (Color::srgb(0.93, 0.91, 0.86), 0.0, 0.35),
        Solid::Dark => (Color::srgb(0.07, 0.06, 0.055), 0.0, 0.7),
        Solid::Brass => (Color::srgb(0.80, 0.62, 0.32), 1.0, 0.32),
        Solid::Sole => (Color::srgb(0.20, 0.115, 0.065), 0.0, 0.42),
        Solid::Horn => (Color::srgb(0.13, 0.085, 0.055), 0.0, 0.28),
        Solid::Lining => (Color::srgb(0.16, 0.13, 0.11), 0.0, 0.8),
    };
    StandardMaterial { base_color: color, metallic, perceptual_roughness, ..default() }
}

fn mesh(shell: &Shell) -> Mesh {
    let vectors = |list: &[Vec3]| list.iter().map(Vec3::to_array).collect::<Vec<_>>();
    Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vectors(&shell.positions))
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vectors(&shell.normals))
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, shell.places.clone())
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, shell.extra.clone())
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_JOINT_INDEX,
            VertexAttributeValues::Uint16x4(shell.joints.iter().map(|(j, _)| *j).collect()),
        )
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_JOINT_WEIGHT,
            shell.joints.iter().map(|(_, w)| *w).collect::<Vec<_>>(),
        )
        .with_inserted_indices(Indices::U32(shell.triangles.clone()))
}
