//! Detailed 3D models of the leatherworking tools and of the bench. Code makes all of them, so there
//! are no model files and no picture files.
//!
//! ```ignore
//! app.add_plugins(ToolModelsPlugin);
//! commands.spawn((Model::Tool(ToolKind::Mallet), Transform::from_xyz(0.0, 3.0, 0.0)));
//! ```
//!
//! World space: 1 unit = 1 cm, as in `leather_core::ecs`. See `ToolModel` for the space of a tool.

mod bake;
pub mod finish;
pub mod iso;
pub mod model;
pub mod noise;
pub mod outline;
mod pictures;
pub mod shape;
pub mod surface;
pub mod text;
mod tools;

use std::collections::HashMap;
use std::collections::hash_map::Entry;

use bevy::camera::visibility::VisibilitySystems;
use bevy::light::NotShadowCaster;
use bevy::prelude::*;
use bevy::transform::TransformSystems;

use crate::bake::WoodMaps;
use crate::tools::bench;

pub use finish::{FINISHES, Finish, ToolFinish};
/// World units in one mm, as in the other crates.
pub use leather_core::ecs::MM_TO_WORLD;
pub use model::{Joint, Model, Motion, Part, ToolKind, ToolModel, View};
pub use pictures::picture;
pub use surface::{Surface, ToolMaterial};
pub use tools::{
    CHISEL_3MM_PITCH_CM, CHISEL_3MM_TEETH, CHISEL_5MM_PITCH_CM, CHISEL_5MM_TEETH,
    PRICKING_PITCH_CM, PRICKING_TEETH, TOOTH_COUNT, TOOTH_PITCH_CM, TOOTH_SLANT_DEG,
    TWO_TOOTH_PITCH_CM, TWO_TOOTH_TEETH, build,
};

/// Draws each entity that has a `Model`. Needs `DefaultPlugins`.
pub struct ToolModelsPlugin;

impl Plugin for ToolModelsPlugin {
    fn build(&self, app: &mut App) {
        surface::add_surface(app);
        app.init_resource::<ToolLibrary>()
            .init_resource::<ToolFinish>()
            .add_systems(
                PreUpdate,
                (add_parts, change_finish.run_if(resource_exists_and_changed::<ToolFinish>))
                    .chain(),
            )
            .add_systems(
                PostUpdate,
                (
                    move_joints.before(TransformSystems::Propagate),
                    hide_below_top
                        .after(TransformSystems::Propagate)
                        .before(VisibilitySystems::VisibilityPropagate),
                ),
            );
    }
}

/// Put it on a tool in the hand, together with its `Model`: the player sees the work through it.
#[derive(Component, Default)]
pub struct SeeThrough;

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
pub struct ToolLibrary {
    ready: HashMap<Model, Ready>,
    wanted: Vec<Model>,
}

impl ToolLibrary {
    /// Makes these models in the next frames, so they are ready before the player takes them.
    /// Models from an earlier call that are not ready are not made.
    pub fn prepare(&mut self, models: impl IntoIterator<Item = Model>) {
        self.wanted = models.into_iter().filter(|model| !self.ready.contains_key(model)).collect();
    }

    /// The number of models from `prepare` that are not ready.
    pub fn waiting(&self) -> usize {
        self.wanted.len()
    }
}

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
    /// The material for a tool that is `SeeThrough`.
    clear: Handle<ToolMaterial>,
    surface: Surface,
    /// The point of the tool in the space of the part.
    point: Vec3,
}

#[derive(Component)]
struct Built(Model);

/// A model that is new or has changed.
type ToBuild = Or<(Changed<Model>, Without<Built>)>;
type Asked<'a> = (Entity, &'a Model, Option<&'a Built>, Has<SeeThrough>);

fn add_parts(
    mut commands: Commands,
    mut library: ResMut<ToolLibrary>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ToolMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut wood: ResMut<WoodMaps>,
    finish: Res<ToolFinish>,
    models: Query<Asked, ToBuild>,
) {
    let library = library.bypass_change_detection();
    let mut make = |model: Model| {
        let add = |surface: Surface, point: Vec3| {
            let surface = finish.of(model, surface);
            let mut material = surface.to_material();
            if surface.baked {
                wood.put_into(&mut material.extension, &mut images);
            }
            [materials.add(material), materials.add(surface.to_clear_material(point))]
        };
        prepare(&build(model), &mut meshes, add)
    };
    let mut made_one = false;
    for (entity, &model, built, clear) in &models {
        if built.is_some_and(|b| b.0 == model) {
            continue;
        }
        let ready = match library.ready.entry(model) {
            Entry::Occupied(known) => known.into_mut(),
            // One new model in each frame. Then the game does not stop for a long time.
            Entry::Vacant(_) if made_one => continue,
            Entry::Vacant(free) => {
                made_one = true;
                free.insert(make(model))
            }
        };
        let mut tool = commands.entity(entity);
        tool.despawn_related::<Children>().insert((Built(model), RestPose(ready.rest)));
        tool.with_children(|children| {
            for part in &ready.parts {
                let mut child = children.spawn(bundle(part, clear));
                // The top hides the shadow of the bench, and a large shadow is slow to draw.
                if model == Model::Bench {
                    child.insert(NotShadowCaster);
                    if !bench::TOP_PARTS.contains(&part.name) {
                        child.insert(BelowTop);
                    }
                }
            }
            for (joint, parts) in &ready.joints {
                children.spawn((joint.clone(), joint.place())).with_children(|moving| {
                    for part in parts {
                        moving.spawn(bundle(part, clear));
                    }
                });
            }
        });
    }
    if !made_one && let Some(model) = library.wanted.pop() {
        library.ready.entry(model).or_insert_with(|| make(model));
    }
}

/// The finished models get the colours of the new finish. Only numbers of the materials change, so
/// the graphics card needs no new program.
fn change_finish(
    finish: Res<ToolFinish>,
    library: Res<ToolLibrary>,
    mut materials: ResMut<Assets<ToolMaterial>>,
) {
    for (&model, ready) in library.ready.iter().filter(|(model, _)| finish::can_change(**model)) {
        for part in ready.parts.iter().chain(ready.joints.iter().flat_map(|(_, parts)| parts)) {
            let surface = finish.of(model, part.surface);
            let new = [
                (&part.material, surface.to_material()),
                (&part.clear, surface.to_clear_material(part.point)),
            ];
            for (handle, new) in new {
                if let Some(mut material) = materials.get_mut(handle) {
                    *material = new;
                }
            }
        }
    }
}

fn bundle(part: &Drawn, clear: bool) -> impl Bundle {
    let material = if clear { &part.clear } else { &part.material };
    (ToolPart(part.name), Mesh3d(part.mesh.clone()), MeshMaterial3d(material.clone()))
}

fn prepare(
    model: &ToolModel,
    meshes: &mut Assets<Mesh>,
    mut material: impl FnMut(Surface, Vec3) -> [Handle<ToolMaterial>; 2],
) -> Ready {
    let mut draw = |part: &Part, offset: Vec3| -> Vec<Drawn> {
        let shape = part.shape.clone().placed(Transform::from_translation(offset)).finish();
        let centre = part.surface.centre.map(|c| c + offset);
        let surface = Surface { centre, ..part.surface };
        // The textures are only correct for the upper side.
        let pieces = if surface.baked {
            let [up, rest] = shape.split_up();
            vec![(up, surface), (rest, Surface { baked: false, ..surface })]
        } else {
            vec![(shape, surface)]
        };
        pieces
            .into_iter()
            .map(|(shape, surface)| {
                let mesh = meshes.add(shape.to_mesh());
                let [material, clear] = material(surface, offset);
                Drawn { name: part.name, mesh, material, clear, surface, point: offset }
            })
            .collect()
    };
    Ready {
        parts: model.parts.iter().flat_map(|p| draw(p, Vec3::ZERO)).collect(),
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
                (joint, j.parts.iter().flat_map(|p| draw(p, -j.origin)).collect())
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

/// A part of the bench that the top can hide.
#[derive(Component)]
struct BelowTop;

/// Without this, the graphics card draws the shelf also when the top is in front of it.
fn hide_below_top(
    cameras: Query<(&Camera, &GlobalTransform), With<Camera3d>>,
    mut parts: Query<(&ChildOf, &mut Visibility), With<BelowTop>>,
    benches: Query<&GlobalTransform>,
) {
    for (bench, mut visibility) in &mut parts {
        let Ok(bench) = benches.get(bench.parent()) else { continue };
        let to_bench = bench.affine().inverse();
        let hidden =
            cameras.iter().filter(|(camera, _)| camera.is_active).all(|(camera, place)| {
                let Some(view) = camera.logical_viewport_rect() else { return false };
                let corners = [
                    view.min,
                    view.max,
                    Vec2::new(view.min.x, view.max.y),
                    Vec2::new(view.max.x, view.min.y),
                ];
                corners.into_iter().all(|corner| {
                    camera.viewport_to_world(place, corner).is_ok_and(|ray| {
                        let from = to_bench.transform_point3(ray.origin);
                        let way = to_bench.transform_vector3(*ray.direction);
                        looks_at_top(from, way)
                    })
                })
            });
        visibility.set_if_neq(if hidden { Visibility::Hidden } else { Visibility::Inherited });
    }
}

/// Goes this line through the top of the bench? The place is in the space of the bench.
fn looks_at_top(from: Vec3, way: Vec3) -> bool {
    from.y > 0.0
        && way.y < 0.0
        && (from - way * (from.y / way.y)).xz().abs().cmplt(bench::HALF_TOP).all()
}

fn move_joints(mut joints: Query<(&ToolJoint, &mut Transform), Changed<ToolJoint>>) {
    for (joint, mut transform) in &mut joints {
        *transform = joint.place();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_top_hides_only_what_is_behind_it() {
        assert!(looks_at_top(Vec3::new(0.0, 6.0, 1.5), Vec3::new(0.1, -1.0, 0.0)));
        assert!(
            !looks_at_top(Vec3::new(0.0, 6.0, 1.5), Vec3::new(0.0, 1.0, 0.0)),
            "to the ceiling"
        );
        assert!(
            !looks_at_top(Vec3::new(0.0, 60.0, 90.0), Vec3::new(0.0, -1.0, -0.2)),
            "to the legs"
        );
        assert!(!looks_at_top(Vec3::new(0.0, -6.0, 0.0), Vec3::new(0.0, -1.0, 0.0)), "from below");
    }
}
