//! Detailed 3D models of the leatherworking tools and of the bench. Code makes all of them, so there
//! are no model files and no picture files.
//!
//! ```ignore
//! app.add_plugins(ToolModelsPlugin);
//! commands.spawn((Model::Tool(ToolKind::Mallet), Transform::from_xyz(0.0, 3.0, 0.0)));
//! ```
//!
//! World space: 1 unit = 1 cm, as in `leather_core::ecs`. See `ToolModel` for the space of a tool.

pub mod iso;
pub mod model;
pub mod noise;
pub mod outline;
pub mod shape;
pub mod surface;
pub mod text;
mod tools;

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use bevy::prelude::*;

/// World units in one mm, as in the other crates.
pub use leather_core::ecs::MM_TO_WORLD;
pub use model::{Joint, Model, Motion, Part, ToolKind, ToolModel, View};
pub use surface::{Surface, ToolMaterial};
pub use tools::{TOOTH_COUNT, TOOTH_PITCH_CM, TOOTH_SLANT_DEG, build};

/// Draws each entity that has a `Model`. Needs `DefaultPlugins`.
pub struct ToolModelsPlugin;

impl Plugin for ToolModelsPlugin {
    fn build(&self, app: &mut App) {
        surface::add_surface(app);
        app.init_resource::<ToolLibrary>()
            .add_systems(PreUpdate, add_parts)
            .add_systems(PostUpdate, move_joints.before(TransformSystems::Propagate));
    }
}

/// A moving part of a tool. It is on a child of the tool. Change `value`, and the part moves.
#[derive(Component, Clone, Debug)]
#[require(Transform, Visibility)]
pub struct ToolJoint {
    pub name: &'static str,
    /// Degrees or cm. The model keeps it in `range`.
    pub value: f32,
    pub range: (f32, f32),
    origin: Vec3,
    axis: Vec3,
    motion: Motion,
}

/// The name of a part, such as `blade`.
#[derive(Component, Clone, Copy, Debug)]
pub struct ToolPart(pub &'static str);

/// How to put a tool on the bench. The plugin adds it to the entity after it made the parts.
#[derive(Component, Clone, Copy, Debug)]
pub struct RestPose(pub Transform);

/// The finished meshes. Each model is made only once.
#[derive(Resource, Default)]
pub struct ToolLibrary(HashMap<Model, Ready>);

struct Ready {
    parts: Vec<Drawn>,
    joints: Vec<(ToolJoint, Vec<Drawn>)>,
    rest: Transform,
}

#[derive(Clone)]
struct Drawn {
    name: &'static str,
    mesh: Handle<Mesh>,
    material: Handle<ToolMaterial>,
}

#[derive(Component)]
struct Built(Model);

/// A model that is new or has changed.
type ToBuild = Or<(Changed<Model>, Without<Built>)>;

fn add_parts(
    mut commands: Commands,
    mut library: ResMut<ToolLibrary>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ToolMaterial>>,
    models: Query<(Entity, &Model, Option<&Built>), ToBuild>,
) {
    let mut made_one = false;
    for (entity, &model, built) in &models {
        if built.is_some_and(|b| b.0 == model) {
            continue;
        }
        let ready = match library.0.entry(model) {
            Entry::Occupied(known) => known.into_mut(),
            // One new model in each frame. Then the game does not stop for a long time.
            Entry::Vacant(_) if made_one => continue,
            Entry::Vacant(free) => {
                made_one = true;
                free.insert(prepare(&build(model), &mut meshes, &mut materials))
            }
        };
        let mut tool = commands.entity(entity);
        tool.despawn_related::<Children>().insert((Built(model), RestPose(ready.rest)));
        tool.with_children(|children| {
            for part in &ready.parts {
                children.spawn(bundle(part));
            }
            for (joint, parts) in &ready.joints {
                children.spawn((joint.clone(), joint.place())).with_children(|moving| {
                    for part in parts {
                        moving.spawn(bundle(part));
                    }
                });
            }
        });
    }
}

fn bundle(part: &Drawn) -> impl Bundle {
    (ToolPart(part.name), Mesh3d(part.mesh.clone()), MeshMaterial3d(part.material.clone()))
}

fn prepare(
    model: &ToolModel,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<ToolMaterial>,
) -> Ready {
    let mut draw = |part: &Part, offset: Vec3| Drawn {
        name: part.name,
        mesh: meshes
            .add(part.shape.clone().placed(Transform::from_translation(offset)).finish().to_mesh()),
        material: materials.add(
            Surface { centre: part.surface.centre.map(|c| c + offset), ..part.surface }
                .to_material(),
        ),
    };
    Ready {
        parts: model.parts.iter().map(|p| draw(p, Vec3::ZERO)).collect(),
        joints: model
            .joints
            .iter()
            .map(|j| {
                let joint = ToolJoint {
                    name: j.name,
                    value: j.start,
                    range: j.range,
                    origin: j.origin,
                    axis: j.axis,
                    motion: j.motion,
                };
                (joint, j.parts.iter().map(|p| draw(p, -j.origin)).collect())
            })
            .collect(),
        rest: model.rest(),
    }
}

impl ToolJoint {
    fn place(&self) -> Transform {
        let value = self.value.clamp(self.range.0, self.range.1);
        self.motion.place(self.origin, self.axis, value)
    }
}

fn move_joints(mut joints: Query<(&ToolJoint, &mut Transform), Changed<ToolJoint>>) {
    for (joint, mut transform) in &mut joints {
        *transform = joint.place();
    }
}
