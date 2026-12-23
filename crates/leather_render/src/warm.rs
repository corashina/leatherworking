//! One small object of each kind that appears later: leather, threads, metal, marks and tools.
//! See `leather_core::ecs::WarmUp`.

use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::render::storage::ShaderBuffer;
use craft::ItemWork;
use leather_core::Point;
use leather_core::ecs::WarmUp;
use tool_models::{Surface, ToolMaterial, shape::Shape};

use crate::arrange::arrange;
use crate::material::{LeatherMaterial, ThreadMaterial};
use crate::pieces::{leather_material, shape, thread_material};
use crate::thread::stitch_mesh;
use crate::tint::Tint;
use crate::tools::example_material;

/// Tools are made of these three kinds: metal, a surface with a clear layer, and a dull surface.
const TOOLS: [Surface; 3] = [Surface::steel(), Surface::beech(), Surface::sponge()];

pub(crate) fn spawn_samples(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    mut leathers: ResMut<Assets<LeatherMaterial>>,
    mut threads: ResMut<Assets<ThreadMaterial>>,
    mut tools: ResMut<Assets<ToolMaterial>>,
    mut plain: ResMut<Assets<StandardMaterial>>,
) {
    let work = ItemWork::start("key_fob", "veg_tan", "AB").expect("the tests make this item");
    let drawings = arrange(&work);
    let piece = &drawings.pieces[0];
    let leather = leathers.add(leather_material(piece, Quat::IDENTITY, &mut buffers));
    let thread = threads.add(thread_material(Tint::default().thread));
    let metal = plain.add(StandardMaterial { metallic: 1.0, ..default() });
    let stitch = stitch_mesh(Point { x: 0.0, y: 0.0 }, Point { x: 4.0, y: 0.0 }, 1.0);
    // The lines on the leather, and the see-through tool of an example.
    commands.spawn((
        WarmUp,
        Mesh3d(meshes.add(stitch.clone())),
        MeshMaterial3d(plain.add(example_material())),
        NotShadowCaster,
    ));
    commands.spawn((WarmUp, Mesh3d(meshes.add(stitch.clone())), MeshMaterial3d(metal)));
    // A piece that is not flat has one more value at each point.
    for (piece, stitch) in
        [(shape(piece), stitch.clone()), (with_turns(shape(piece)), with_turns(stitch.clone()))]
    {
        commands.spawn((WarmUp, Mesh3d(meshes.add(piece)), MeshMaterial3d(leather.clone())));
        commands.spawn((WarmUp, Mesh3d(meshes.add(stitch)), MeshMaterial3d(thread.clone())));
    }

    let block = Shape::block(Vec3::splat(0.2), 0.02).finish().to_mesh();
    let block = meshes.add(block);
    for surface in TOOLS {
        // The player sees the work through a tool in the hand, but not through other tools.
        for material in [surface.to_clear_material(Vec3::ZERO), surface.to_material()] {
            commands.spawn((WarmUp, Mesh3d(block.clone()), MeshMaterial3d(tools.add(material))));
        }
    }
}

fn with_turns(mesh: Mesh) -> Mesh {
    let points = mesh.count_vertices();
    mesh.with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.0_f32; 4]; points])
}

#[cfg(test)]
mod tests {
    use super::*;
    use tool_models::{Model, ToolKind, build};

    /// The values of a surface that need their own shader program.
    fn kind(surface: Surface) -> [bool; 2] {
        let material = surface.to_material().base;
        [material.clearcoat > 0.0, material.anisotropy_strength > 0.0]
    }

    #[test]
    fn the_samples_have_each_kind_of_tool() {
        let samples = TOOLS.map(kind);
        for tool in ToolKind::ALL {
            for (part, _) in build(Model::Tool(tool)).placed_parts() {
                assert!(samples.contains(&kind(part.surface)), "{tool:?}: {}", part.name);
            }
        }
    }
}
