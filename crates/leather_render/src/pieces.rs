//! Draws `Drawings`: one entity for each piece, with its cuts and stitches as children.

use bevy::light::NotShadowCaster;
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::storage::ShaderBuffer;
use craft::Gesture;
use craft::ecs::{Bench, CraftInput, HeldTool};
use leather_core::ecs::{BenchCamera, BenchSet};
use leather_data::{ColorUse, StepKind, catalog};

use crate::arrange::{Drawings, PieceDrawing, arrange};
use crate::form::Form;
use crate::hardware::draw_hardware;
use crate::marks::{marks, stitch_ends};
use crate::material::*;
use crate::piece_mesh::{Shape, cut_band_mesh, piece_mesh};
use crate::scene::Table;
use crate::targets::target_mesh;
use crate::thread::{COARSE, Detail, bent_stitch_mesh, stitch_mesh, stitch_place, stitches_mesh};
use crate::tint::{Tint, srgb};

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
                    (draw_pieces, draw_hardware, move_table).run_if(resource_changed::<Drawings>),
                    draw_targets.run_if(resource_exists::<Drawings>),
                )
                    .chain()
                    .in_set(BenchSet::Draw),
            );
    }
}

/// The materials and meshes that do not change.
#[derive(Resource)]
pub(crate) struct Shared {
    threads: HashMap<[u8; 3], Handle<ThreadMaterial>>,
}

impl Shared {
    /// The material of the selected thread.
    pub fn thread(&self, tint: &Tint) -> Handle<ThreadMaterial> {
        self.threads.get(&tint.thread).cloned().unwrap_or_default()
    }
}

/// What is on the screen now, for each piece.
#[derive(Resource, Default)]
struct Drawn(HashMap<String, DrawnPiece>);

struct DrawnPiece {
    entity: Entity,
    band: Entity,
    stitches: Vec<Entity>,
    /// All stitches are one mesh with less detail.
    is_simple: bool,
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
    for strong in [false, true] {
        commands.spawn((
            TargetDrawing { strong },
            NotShadowCaster,
            Visibility::Hidden,
            Mesh3d::default(),
            MeshMaterial3d(plain.add(StandardMaterial {
                alpha_mode: AlphaMode::Blend,
                perceptual_roughness: 1.0,
                reflectance: 0.0,
                ..default()
            })),
        ));
    }
    let colors = catalog().colors_for(ColorUse::Thread).iter().filter_map(|c| c.rgb);
    let threads = colors.map(|rgb| (rgb, threads.add(thread_material(rgb)))).collect();
    commands.insert_resource(Shared { threads });
}

fn clear(mut drawings: ResMut<Drawings>) {
    *drawings = Drawings::default();
}

/// The active piece can also change when the tool goes up. That does not change the records.
pub(crate) fn read_bench(
    bench: Res<Bench>,
    mut inputs: MessageReader<CraftInput>,
    mut drawings: ResMut<Drawings>,
) {
    let lifted = inputs.read().filter(|i| i.0 == Gesture::Lift).count() > 0;
    if bench.is_changed() || lifted {
        drawings.set_if_neq(arrange(&bench.0));
    }
}

/// The material of a thread. `Tint` has its colour.
pub fn thread_material(rgb: [u8; 3]) -> ThreadMaterial {
    ThreadMaterial {
        base: StandardMaterial { base_color: srgb(rgb), reflectance: 0.45, ..default() },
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
    let params = LeatherParams::new(&piece.look, &piece.extra.tint, piece.view.thickness_mm, turn);
    LeatherMaterial { base: StandardMaterial::default(), extension: LeatherExt { params, holes } }
}

/// All stitches of a piece in one mesh. Height 0 is the top of the flat leather.
pub(crate) fn all_stitches(piece: &PieceDrawing, detail: Detail) -> Mesh {
    let view = &piece.view;
    let ends = view
        .stitches
        .iter()
        .map(|(from, to, tension)| (stitch_ends(&view.holes, *from, *to), *tension));
    let form = Some(&piece.extra.form).filter(|f| !f.is_flat());
    stitches_mesh(ends, form, view.thickness_mm, detail)
}

/// The leather and the stitches of a piece without its 3D form. For the stitches, height 0 is the
/// top of the leather.
pub fn flat_meshes(piece: &PieceDrawing) -> [Mesh; 2] {
    let mut flat = piece.clone();
    flat.extra.form = Form::default();
    [shape(&flat), all_stitches(&flat, COARSE)]
}

/// The mesh of a piece without its stitches.
pub(crate) fn shape(piece: &PieceDrawing) -> Mesh {
    piece_mesh(&Shape {
        outline: &piece.view.outline,
        openings: &piece.extra.openings,
        thickness_mm: piece.view.thickness_mm,
        turned: piece.extra.turned.as_ref(),
        form: Some(&piece.extra.form).filter(|f| !f.is_flat()),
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
    for (i, new) in drawings.pieces.iter().enumerate() {
        // The player works on the first piece, so only this one needs all details.
        let is_simple = i > 0;
        let old = drawn.0.get(&new.id).map(|d| &d.drawing);
        if old == Some(new) && drawn.0.get(&new.id).is_some_and(|d| d.is_simple == is_simple) {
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
            let piece = DrawnPiece {
                entity,
                band,
                stitches: Vec::new(),
                is_simple: false,
                drawing: new.clone(),
            };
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
        let same_kind =
            piece.is_simple == is_simple && !(is_simple && *list != piece.drawing.view.stitches);
        let same = if piece.drawing.view.holes == new.view.holes
            && same_shape
            && same_kind
            && piece.drawing.extra.tint == new.extra.tint
        {
            same.count().min(piece.stitches.len())
        } else {
            0
        };
        for old in piece.stitches.drain(same..) {
            commands.entity(old).despawn();
        }
        piece.is_simple = is_simple;
        if is_simple {
            if piece.stitches.is_empty() && !list.is_empty() {
                let stitches = (
                    Mesh3d(meshes.add(all_stitches(new, COARSE))),
                    MeshMaterial3d(shared.thread(&new.extra.tint)),
                    stitch_place(top),
                    ChildOf(piece.entity),
                );
                piece.stitches.push(commands.spawn(stitches).id());
            }
            piece.drawing = new.clone();
            continue;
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
                MeshMaterial3d(shared.thread(&new.extra.tint)),
                stitch_place(top),
                ChildOf(piece.entity),
            );
            piece.stitches.push(commands.spawn(stitch).id());
        }
        piece.drawing = new.clone();
    }
}

/// Draws the marks again when the work changes, or when the camera is much nearer or farther.
fn draw_targets(
    drawings: Res<Drawings>,
    camera: Query<(&Camera, &Projection, &Transform), With<BenchCamera>>,
    mut drawn: Local<f32>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut plain: ResMut<Assets<StandardMaterial>>,
    mut targets: Query<(
        &TargetDrawing,
        &mut Mesh3d,
        &mut Visibility,
        &MeshMaterial3d<StandardMaterial>,
    )>,
) {
    let pixel_mm = camera.iter().next().and_then(pixel_mm).unwrap_or_default();
    // Equal steps of size, so a movement of the camera does not make a new mesh in each frame.
    let pixel_mm = 1.3_f32.powf(pixel_mm.max(0.01).log(1.3).ceil());
    if !drawings.is_changed() && *drawn == pixel_mm {
        return;
    }
    *drawn = pixel_mm;
    for (target, mut mesh, mut visibility, paint) in &mut targets {
        let any = drawings.targets.iter().any(|t| t.strong == target.strong);
        visibility.set_if_neq(if any { Visibility::Inherited } else { Visibility::Hidden });
        if any {
            mesh.0 = meshes.add(target_mesh(&drawings.targets, target.strong, pixel_mm));
            let color = target_color(&drawings, target.strong);
            if plain.get(paint).is_some_and(|paint| paint.base_color != color)
                && let Some(mut paint) = plain.get_mut(paint)
            {
                paint.base_color = color;
            }
        }
    }
}

/// The size of a pixel on the leather at the centre of the picture.
fn pixel_mm((camera, projection, at): (&Camera, &Projection, &Transform)) -> Option<f32> {
    let Projection::Perspective(lens) = projection else { return None };
    let pixels = camera.physical_viewport_size()?.y.max(1) as f32;
    let down = -at.forward().y;
    let distance = (down > 0.05).then(|| at.translation.y / down)?;
    Some(2.0 * distance * (lens.fov / 2.0).tan() / pixels / leather_core::ecs::MM_TO_WORLD)
}

/// Light lines on dark leather, and dark lines on light leather. A placed pattern is light card.
fn target_color(drawings: &Drawings, strong: bool) -> Color {
    /// Dye makes the leather darker by about this factor.
    const DYED: f32 = 0.35;
    const LIGHT: f32 = 0.18;
    let light_of = |piece: &PieceDrawing| {
        let dyed = piece.view.dabs.iter().any(|(kind, ..)| *kind == StepKind::Dye);
        piece.look.color.to_linear().luminance() * if dyed { DYED } else { 1.0 }
    };
    let pattern = drawings.targets.iter().any(|t| t.pattern);
    if pattern && strong {
        return Color::srgba(0.93, 0.90, 0.82, 0.85);
    }
    if drawings.pieces.first().is_some_and(|piece| light_of(piece) > LIGHT) {
        Color::srgba(0.16, 0.09, 0.05, if strong || pattern { 0.8 } else { 0.5 })
    } else {
        Color::srgba(0.93, 0.90, 0.82, if strong || pattern { 0.75 } else { 0.38 })
    }
}

fn move_table(drawings: Res<Drawings>, mut table: Single<&mut Transform, With<Table>>) {
    table.translation.y = drawings.table_mm * leather_core::ecs::MM_TO_WORLD;
}
