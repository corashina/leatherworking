//! Draws `Drawings`: one entity for each piece, with its cuts and stitches as children.

use bevy::light::NotShadowCaster;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::storage::ShaderBuffer;
use craft::Gesture;
use craft::ecs::{Bench, CraftInput, HeldTool};
use leather_core::ecs::BenchSet;

use crate::arrange::{Drawings, PieceDrawing, arrange};
use crate::hardware::draw_hardware;
use crate::marks::{marks, stitch_ends};
use crate::material::*;
use crate::piece_mesh::{Shape, cut_band_mesh, piece_mesh};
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
                    (draw_pieces, draw_targets, draw_hardware, move_table)
                        .run_if(resource_changed::<Drawings>),
                )
                    .chain()
                    .in_set(BenchSet::Draw),
            );
    }
}

/// The materials and meshes that do not change.
#[derive(Resource)]
struct Shared {
    thread: Handle<ThreadMaterial>,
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

fn prepare(
    mut commands: Commands,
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
        thread: threads.add(ThreadMaterial {
            base: StandardMaterial {
                base_color: Color::srgb(0.86, 0.80, 0.68),
                reflectance: 0.45,
                ..default()
            },
            extension: ThreadExt {},
        }),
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
                && o.extra.form == new.extra.form
        });
        let same_cut = old.is_some_and(|o| o.view.cut_so_far == new.view.cut_so_far && same_shape);
        let same_turn = old.is_some_and(|o| o.place.rotation == new.place.rotation);
        // The place of a piece changes often, but its marks do not.
        let same_marks = old.is_some_and(|o| {
            o.extra == new.extra && o.look == new.look && o.view == new.view && same_turn
        });
        let mut material = || {
            let data = marks(&new.view, &new.extra);
            LeatherMaterial {
                base: StandardMaterial::default(),
                extension: LeatherExt {
                    params: LeatherParams::new(&new.look, top, new.place.rotation),
                    holes: buffers.add(ShaderBuffer::from(data)),
                },
            }
        };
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
            let mesh = meshes.add(piece_mesh(&Shape {
                outline: &new.view.outline,
                openings: &new.extra.openings,
                thickness_mm: top,
                turned: new.extra.turned,
                form: Some(&new.extra.form).filter(|f| !f.is_flat()),
            }));
            commands.entity(piece.entity).insert(Mesh3d(mesh));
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
            let form = &new.extra.form;
            let mesh = if form.is_flat() {
                stitch_mesh(a, b, *tension)
            } else {
                bent_stitch_mesh(a, b, *tension, form, top)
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

fn move_table(drawings: Res<Drawings>, mut table: Single<&mut Transform, With<Table>>) {
    table.translation.y = drawings.table_mm * leather_core::ecs::MM_TO_WORLD;
}
