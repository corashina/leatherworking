//! Draws `Drawings`: one entity for each piece, with its cuts and stitches as children.

use bevy::light::NotShadowCaster;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::storage::ShaderBuffer;
use craft::Gesture;
use craft::ecs::{Bench, CraftInput, HeldTool};
use leather_core::ecs::BenchSet;

use crate::arrange::{Drawings, PieceDrawing, arrange};
use crate::marks::{marks, stitch_ends};
use crate::material::*;
use crate::piece_mesh::{Shape, cut_band_mesh, piece_mesh};
use crate::ring::ring_mesh;
use crate::scene::Table;
use crate::targets::target_mesh;
use crate::thread::{bent_stitch_mesh, stitch_mesh, stitch_place};

pub struct PiecesPlugin;

impl Plugin for PiecesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Drawings>()
            .init_resource::<HeldTool>()
            .init_resource::<Drawn>()
            .add_message::<CraftInput>()
            .add_systems(Startup, prepare)
            .add_systems(
                Update,
                (
                    clear.run_if(resource_removed::<Bench>),
                    read_bench.run_if(resource_exists::<Bench>),
                    (draw_pieces, draw_targets, draw_fittings, move_table)
                        .run_if(resource_changed::<Drawings>),
                )
                    .chain()
                    .in_set(BenchSet::Draw),
            );
    }
}

/// The materials and meshes that do not change.
#[derive(Resource)]
pub(crate) struct Shared {
    pub thread: Handle<ThreadMaterial>,
    brass: Handle<StandardMaterial>,
    steel: Handle<StandardMaterial>,
    rivet: Handle<Mesh>,
    ring: Handle<Mesh>,
}

impl Shared {
    pub fn rivet(&self, cap: Isometry3d) -> impl Bundle + use<> {
        (
            Mesh3d(self.rivet.clone()),
            MeshMaterial3d(self.brass.clone()),
            Transform::from_isometry(cap).with_scale(Vec3::new(1.0, 0.32, 1.0)),
        )
    }

    pub fn ring(&self, place: Isometry3d) -> impl Bundle + use<> {
        (
            Mesh3d(self.ring.clone()),
            MeshMaterial3d(self.steel.clone()),
            Transform::from_isometry(place),
        )
    }
}

/// What is on the screen now, for each piece.
#[derive(Resource, Default)]
struct Drawn(HashMap<String, DrawnPiece>);

struct DrawnPiece {
    entity: Entity,
    band: Entity,
    stitches: Vec<Entity>,
    drawing: PieceDrawing,
}

#[derive(Component)]
struct TargetDrawing {
    strong: bool,
}

#[derive(Component)]
struct FittingDrawing;

fn prepare(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut threads: ResMut<Assets<ThreadMaterial>>,
    mut plain: ResMut<Assets<StandardMaterial>>,
) {
    for (strong, alpha) in [(false, 0.38), (true, 0.75)] {
        commands.spawn((
            TargetDrawing { strong },
            NotShadowCaster,
            Visibility::Hidden,
            Mesh3d::default(),
            MeshMaterial3d(plain.add(StandardMaterial {
                base_color: Color::srgba(0.93, 0.90, 0.82, alpha),
                alpha_mode: AlphaMode::Blend,
                perceptual_roughness: 1.0,
                reflectance: 0.0,
                ..default()
            })),
        ));
    }
    commands.insert_resource(Shared {
        thread: threads.add(thread_material()),
        brass: plain.add(StandardMaterial {
            base_color: Color::srgb(0.80, 0.62, 0.32),
            metallic: 1.0,
            perceptual_roughness: 0.32,
            ..default()
        }),
        steel: plain.add(StandardMaterial {
            base_color: Color::srgb(0.72, 0.72, 0.73),
            metallic: 1.0,
            perceptual_roughness: 0.22,
            ..default()
        }),
        ring: meshes.add(ring_mesh()),
        // A flat dome of 8 mm.
        rivet: meshes.add(Sphere::new(0.4).mesh().uv(32, 16)),
    });
}

fn clear(mut drawings: ResMut<Drawings>) {
    *drawings = Drawings::default();
}

/// The active piece can also change when the tool goes up. That does not change the records.
fn read_bench(
    bench: Res<Bench>,
    mut inputs: MessageReader<CraftInput>,
    mut drawings: ResMut<Drawings>,
) {
    let lifted = inputs.read().filter(|i| i.0 == Gesture::Lift).count() > 0;
    if bench.is_changed() || lifted {
        drawings.set_if_neq(arrange(&bench.0));
    }
}

/// The material of all threads.
pub fn thread_material() -> ThreadMaterial {
    ThreadMaterial {
        base: StandardMaterial {
            base_color: Color::srgb(0.86, 0.80, 0.68),
            reflectance: 0.45,
            ..default()
        },
        extension: ThreadExt {},
    }
}

/// The leather of a piece with all its marks. `turn` is the turn of the full item in the world.
/// It gives the direction of the marks in the light. Marks need the UV values of `piece_mesh`.
pub fn leather_material(
    piece: &PieceDrawing,
    turn: Quat,
    buffers: &mut Assets<ShaderBuffer>,
) -> LeatherMaterial {
    let holes = buffers.add(ShaderBuffer::from(marks(&piece.view, &piece.extra)));
    let turn = turn * piece.place.rotation;
    let params = LeatherParams::new(&piece.look, piece.view.thickness_mm, turn);
    LeatherMaterial { base: StandardMaterial::default(), extension: LeatherExt { params, holes } }
}

/// The mesh of a piece without its stitches.
pub(crate) fn shape(piece: &PieceDrawing) -> Mesh {
    piece_mesh(&Shape {
        outline: &piece.view.outline,
        openings: &piece.extra.openings,
        thickness_mm: piece.view.thickness_mm,
        turned: piece.extra.turned,
        bend: piece.extra.bend.as_ref(),
    })
}

#[allow(clippy::too_many_arguments)]
fn draw_pieces(
    mut commands: Commands,
    drawings: Res<Drawings>,
    shared: Res<Shared>,
    mut drawn: ResMut<Drawn>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut buffers: ResMut<Assets<ShaderBuffer>>,
    mut leathers: ResMut<Assets<LeatherMaterial>>,
    materials: Query<&MeshMaterial3d<LeatherMaterial>>,
) {
    drawn.0.retain(|id, old| {
        let stays = drawings.pieces.iter().any(|p| p.id == *id);
        if !stays {
            commands.entity(old.entity).despawn();
        }
        stays
    });
    for new in &drawings.pieces {
        let old = drawn.0.get(&new.id).map(|d| &d.drawing);
        if old == Some(new) {
            continue;
        }
        let top = new.view.thickness_mm;
        let same_shape = old.is_some_and(|o| {
            o.view.outline == new.view.outline
                && o.view.thickness_mm == top
                && o.extra.openings == new.extra.openings
                && o.extra.turned == new.extra.turned
                && o.extra.bend == new.extra.bend
        });
        let same_cut = old.is_some_and(|o| o.view.cut_so_far == new.view.cut_so_far && same_shape);
        let same_turn = old.is_some_and(|o| o.place.rotation == new.place.rotation);
        // The place of a piece changes often, but its marks do not.
        let same_marks = old.is_some_and(|o| {
            o.extra == new.extra && o.look == new.look && o.view == new.view && same_turn
        });
        let mut material = || leather_material(new, Quat::IDENTITY, &mut buffers);
        let place = Transform::from_isometry(new.place);
        if let Some(old) = drawn.0.get(&new.id) {
            commands.entity(old.entity).insert(place);
            if !same_marks
                && let Ok(handle) = materials.get(old.entity)
                && let Some(mut leather) = leathers.get_mut(&handle.0)
            {
                *leather = material();
            }
        } else {
            let material = MeshMaterial3d(leathers.add(material()));
            let piece = (Mesh3d::default(), material.clone(), place, Visibility::Inherited);
            let entity = commands.spawn(piece).id();
            let band = (NotShadowCaster, Visibility::Hidden, Mesh3d::default(), material);
            let band = commands.spawn((band, ChildOf(entity))).id();
            let piece = DrawnPiece { entity, band, stitches: Vec::new(), drawing: new.clone() };
            drawn.0.insert(new.id.clone(), piece);
        }
        let Some(piece) = drawn.0.get_mut(&new.id) else { continue };
        if !same_shape {
            commands.entity(piece.entity).insert(Mesh3d(meshes.add(shape(new))));
        }
        if !same_cut {
            let cuts = &new.view.cut_so_far;
            let visible = cuts.iter().any(|c| c.len() > 1);
            commands.entity(piece.band).insert(if visible {
                (Mesh3d(meshes.add(cut_band_mesh(cuts, top))), Visibility::Inherited)
            } else {
                (Mesh3d::default(), Visibility::Hidden)
            });
        }
        // Keep the stitches that did not change.
        let list = &new.view.stitches;
        let same = piece.drawing.view.stitches.iter().zip(list).take_while(|(a, b)| a == b);
        let same = if piece.drawing.view.holes == new.view.holes && same_shape {
            same.count().min(piece.stitches.len())
        } else {
            0
        };
        for old in piece.stitches.drain(same..) {
            commands.entity(old).despawn();
        }
        for (from, to, tension) in &list[same..] {
            let [a, b] = stitch_ends(&new.view.holes, *from, *to);
            let mesh = match &new.extra.bend {
                Some(bend) => bent_stitch_mesh(a, b, *tension, bend, top),
                None => stitch_mesh(a, b, *tension),
            };
            let stitch = (
                Mesh3d(meshes.add(mesh)),
                MeshMaterial3d(shared.thread.clone()),
                stitch_place(top),
                ChildOf(piece.entity),
            );
            piece.stitches.push(commands.spawn(stitch).id());
        }
        piece.drawing = new.clone();
    }
}

fn draw_targets(
    drawings: Res<Drawings>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut targets: Query<(&TargetDrawing, &mut Mesh3d, &mut Visibility)>,
) {
    for (target, mut mesh, mut visibility) in &mut targets {
        let any = drawings.targets.iter().any(|t| t.strong == target.strong);
        visibility.set_if_neq(if any { Visibility::Inherited } else { Visibility::Hidden });
        if any {
            mesh.0 = meshes.add(target_mesh(&drawings.targets, target.strong));
        }
    }
}

fn draw_fittings(
    mut commands: Commands,
    drawings: Res<Drawings>,
    shared: Res<Shared>,
    old: Query<Entity, With<FittingDrawing>>,
    mut last: Local<[Vec<Isometry3d>; 2]>,
) {
    let new = [drawings.rivets.clone(), drawings.rings.clone()];
    if *last == new {
        return;
    }
    old.iter().for_each(|fitting| commands.entity(fitting).despawn());
    for cap in &drawings.rivets {
        commands.spawn((FittingDrawing, shared.rivet(*cap)));
    }
    for ring in &drawings.rings {
        commands.spawn((FittingDrawing, shared.ring(*ring)));
    }
    *last = new;
}

fn move_table(drawings: Res<Drawings>, mut table: Single<&mut Transform, With<Table>>) {
    table.translation.y = drawings.table_mm * leather_core::ecs::MM_TO_WORLD;
}
