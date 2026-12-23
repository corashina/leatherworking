//! Hair and wool: each strand is a thin band that always faces the camera.
//!
//! `POSITION` is the centre of the strand, `NORMAL` is its direction. `UV_0` is the side, -1 or 1,
//! and the place from the root to the end. `UV_1` is half of the width in world units, and the
//! occlusion. `COLOR` is the colour of the strand, then
//! the number of fibres in it.

use std::f32::consts::TAU;

use bevy::asset::{RenderAssetUsages, embedded_asset};
use bevy::light::NotShadowCaster;
use bevy::mesh::{Indices, MeshVertexBufferLayoutRef, PrimitiveTopology};
use bevy::pbr::{
    ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline,
};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::render::render_resource::{
    AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError,
};
use bevy::shader::ShaderRef;
use leather_core::ecs::{BenchSet, MM_TO_WORLD, WarmUp};
use leather_core::{Point, polygon_contains};
use leather_data::catalog;

use crate::arrange::{Drawings, PieceDrawing};
use crate::fold::mm;
use crate::hardware::{Fitted, What, hangs_in_fold};
use crate::look::Hair;

/// All pieces together. Large pieces get fewer and wider strands, so the cost has a limit.
const MOST_POINTS: usize = 600_000;
/// The same limit for one finished item, for example on the shelf.
const STILL_POINTS: usize = 60_000;

/// A piece that is higher than this above the leather does not touch its hair.
const NEAR_MM: f32 = 12.0;
/// The distance of the points on the outline of a piece that is not flat.
const OUTLINE_STEP_MM: f32 = 3.0;

pub type HairMaterial = ExtendedMaterial<StandardMaterial, HairExt>;

#[derive(Asset, AsBindGroup, TypePath, Clone, Debug, Default)]
pub struct HairExt {}

impl MaterialExtension for HairExt {
    fn vertex_shader() -> ShaderRef {
        "embedded://leather_render/shaders/hair.wesl".into()
    }

    fn fragment_shader() -> ShaderRef {
        "embedded://leather_render/shaders/hair.wesl".into()
    }

    // The other passes do not know the width of the strands.
    fn enable_prepass() -> bool {
        false
    }

    fn enable_shadows() -> bool {
        false
    }

    // Many strands lie on one pixel. So each one reads the shadow one time and not nine times.
    // The strands are thin, so the eye does not see the difference.
    fn specialize(
        _: &MaterialExtensionPipeline,
        descriptor: &mut RenderPipelineDescriptor,
        _: &MeshVertexBufferLayoutRef,
        _: MaterialExtensionKey<Self>,
    ) -> Result<(), SpecializedMeshPipelineError> {
        let defs = descriptor.fragment.iter_mut().flat_map(|f| &mut f.shader_defs);
        for def in defs.filter(|def| **def == "SHADOW_FILTER_METHOD_GAUSSIAN".into()) {
            *def = "SHADOW_FILTER_METHOD_HARDWARE_2X2".into();
        }
        Ok(())
    }
}

pub struct HairPlugin;

impl Plugin for HairPlugin {
    fn build(&self, app: &mut App) {
        embedded_asset!(app, "shaders/hair.wesl");
        app.add_plugins(MaterialPlugin::<HairMaterial>::default())
            .init_resource::<DrawnHair>()
            .init_resource::<Strand>()
            .add_systems(Startup, spawn_sample)
            .add_systems(
                Update,
                draw_hair.run_if(resource_changed::<Drawings>).after(BenchSet::Draw),
            );
    }
}

/// The first hair can appear on the leather screen, without a loading screen in front.
fn spawn_sample(mut commands: Commands, strand: Res<Strand>, mut meshes: ResMut<Assets<Mesh>>) {
    let mut strands = Strands::default();
    let points = [Vec3::ZERO, Vec3::new(0.5, 1.0, 0.0), Vec3::new(1.0, 1.5, 0.0)];
    strands.add(&points, 0.2, Vec4::ONE, |_| 1.0, |t| t);
    let mesh = Mesh3d(meshes.add(strands.build()));
    commands.spawn((WarmUp, strand.hair(mesh, Transform::default()), Visibility::Hidden));
}

/// The hair on the screen now, for each piece.
#[derive(Resource, Default)]
struct DrawnHair(HashMap<String, (Entity, Coat)>);

/// The material of all strands.
#[derive(Resource)]
pub(crate) struct Strand(Handle<HairMaterial>);

impl FromWorld for Strand {
    fn from_world(world: &mut World) -> Self {
        let base = StandardMaterial {
            cull_mode: None,
            alpha_mode: AlphaMode::AlphaToCoverage,
            ..default()
        };
        let mut materials = world.resource_mut::<Assets<HairMaterial>>();
        Self(materials.add(HairMaterial { base, extension: HairExt {} }))
    }
}

impl Strand {
    /// The hair of one coat. Hair makes no shadow.
    fn hair(&self, mesh: Mesh3d, place: Transform) -> impl Bundle + use<> {
        (mesh, MeshMaterial3d(self.0.clone()), place, NotShadowCaster)
    }

    /// All the hair of a finished item.
    pub fn still(&self, item: &Drawings, meshes: &mut Assets<Mesh>) -> Vec<impl Bundle + use<>> {
        let coats = coats(item);
        let most = STILL_POINTS / coats.len().max(1);
        let hair = |coat: Coat| {
            let mesh = Mesh3d(meshes.add(hair_mesh(&coat, most)));
            self.hair(mesh, Transform::from_isometry(coat.piece.place))
        };
        coats.into_iter().map(hair).collect()
    }
}

/// All that changes the strands of one piece.
#[derive(Clone, PartialEq)]
struct Coat {
    piece: PieceDrawing,
    /// The outlines of the pieces above, in the space of this piece.
    covers: Vec<Vec<Point>>,
    /// The centre and the radius of the rivets and the snaps, in mm.
    parts: Vec<(Vec3, f32)>,
}

impl Coat {
    fn same_strands(&self, other: &Self) -> bool {
        let (a, b) = (&self.piece, &other.piece);
        self.covers == other.covers
            && self.parts == other.parts
            && a.look == b.look
            && a.view.outline == b.view.outline
            && a.view.thickness_mm == b.view.thickness_mm
            && a.view.round_holes == b.view.round_holes
            && a.extra.openings == b.extra.openings
            && a.extra.wet == b.extra.wet
            && a.extra.form == b.extra.form
            && (a.extra.form.is_flat() || a.place.rotation == b.place.rotation)
    }
}

/// The grain side does not look down to the bench. If it looks down, nobody sees the hair.
fn grain_up(turn: Quat) -> bool {
    (turn * Vec3::Y).y > -0.5
}

fn coats(drawings: &Drawings) -> Vec<Coat> {
    let up = |p: &PieceDrawing| !p.extra.form.is_flat() || grain_up(p.place.rotation);
    let pieces = drawings.pieces.iter();
    let hairy = pieces.filter(|p| p.look.hair.is_some() && up(p));
    let coat = |piece: &PieceDrawing| {
        // The parts of the other pieces that lie on this one hold the hair down.
        let on_it = |p: &PieceDrawing| {
            let change = mm(piece.place).inverse() * mm(p.place);
            let form = &p.extra.form;
            let step = if form.is_flat() { f32::INFINITY } else { OUTLINE_STEP_MM };
            let next = p.view.outline.iter().cycle().skip(1);
            let points = p.view.outline.iter().zip(next).flat_map(|(a, b)| {
                let count = (a.distance(*b) / step).ceil().max(1.0) as usize;
                (0..count).map(move |i| a.lerp(*b, i as f32 / count as f32))
            });
            let there = points.map(|at| {
                Vec3::from(change * form.place(Vec3::new(at.x, 0.0, -at.y)).0.translation)
            });
            let near = there.filter(|at| (1e-3..NEAR_MM).contains(&at.y));
            near.map(|at| Point { x: at.x, y: -at.z }).collect::<Vec<_>>()
        };
        let others = drawings.pieces.iter().filter(|p| p.id != piece.id);
        let covers = others.map(on_it).filter(|cover| cover.len() > 2).collect();
        let part = |part: &Fitted| match &part.what {
            What::Hardware(id) if !hangs_in_fold(id) => {
                let [x, _, y] = catalog().hardware(id)?.size_mm;
                let place = mm(piece.place).inverse() * mm(part.place);
                Some((Vec3::from(place.translation), x.max(y) / 2.0 + 0.5))
            }
            _ => None,
        };
        let parts = drawings.fitted.iter().filter_map(part).collect();
        Coat { piece: piece.clone(), covers, parts }
    };
    hairy.map(coat).collect()
}

fn draw_hair(
    mut commands: Commands,
    drawings: Res<Drawings>,
    mut drawn: ResMut<DrawnHair>,
    mut meshes: ResMut<Assets<Mesh>>,
    strand: Res<Strand>,
) {
    let new = coats(&drawings);
    drawn.0.retain(|id, (entity, _)| {
        let stays = new.iter().any(|c| c.piece.id == *id);
        if !stays {
            commands.entity(*entity).despawn();
        }
        stays
    });
    if new.is_empty() {
        return;
    }
    let most = MOST_POINTS / new.len();
    for coat in new {
        let place = Transform::from_isometry(coat.piece.place);
        let old = drawn.0.get(&coat.piece.id);
        if let Some((entity, old)) = old
            && old.same_strands(&coat)
        {
            commands.entity(*entity).insert(place);
            continue;
        }
        let mesh = Mesh3d(meshes.add(hair_mesh(&coat, most)));
        let entity = match old {
            Some((entity, _)) => {
                commands.entity(*entity).insert((mesh, place));
                *entity
            }
            None => commands.spawn(strand.hair(mesh, place)).id(),
        };
        drawn.0.insert(coat.piece.id.clone(), (entity, coat));
    }
}

/// Random numbers, 0 to 1. The same place always gives the same number.
fn random(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9e37_79b1)
        ^ (y as u32).wrapping_mul(0x85eb_ca77)
        ^ seed.wrapping_mul(0xc2b2_ae3d);
    h = (h ^ (h >> 15)).wrapping_mul(0x2c1b_3c6d);
    h = (h ^ (h >> 12)).wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    (h & 0xff_ffff) as f32 / 16_777_216.0
}

/// Smooth noise, 0 to 1.
fn noise(p: Vec2, seed: u32) -> f32 {
    let c = p.floor();
    let f = p - c;
    let u = f * f * (3.0 - 2.0 * f);
    let (x, y) = (c.x as i32, c.y as i32);
    let row = |y: i32| random(x, y, seed).lerp(random(x + 1, y, seed), u.x);
    row(y).lerp(row(y + 1), u.y)
}

/// The centre of the nearest lock and its random numbers.
fn lock(at: Vec2, size: f32) -> (Vec2, [f32; 3]) {
    let c = (at / size).floor();
    let mut best = (f32::MAX, Vec2::ZERO, [0.0; 3]);
    for (i, j) in (-1..=1).flat_map(|i| (-1..=1).map(move |j| (i, j))) {
        let (x, y) = (c.x as i32 + i, c.y as i32 + j);
        let numbers = [2, 3, 4].map(|seed| random(x, y, seed));
        let inside = Vec2::new(random(x, y, 5), random(x, y, 6)) * 0.8 + 0.1;
        let centre = (Vec2::new(x as f32, y as f32) + inside) * size;
        let away = centre.distance_squared(at);
        if away < best.0 {
            best = (away, centre, numbers);
        }
    }
    (best.1, best.2)
}

const LAYERS: usize = 10;

#[derive(Default)]
struct Strands {
    positions: Vec<[f32; 3]>,
    directions: Vec<[f32; 3]>,
    places: Vec<[f32; 2]>,
    extra: Vec<[f32; 2]>,
    colors: Vec<[f32; 4]>,
    /// The triangles from the top layer to the lowest one. The top hides the others, so the graphics
    /// card does not calculate the light on them.
    layers: [Vec<u32>; LAYERS],
}

impl Strands {
    /// Adds one strand. The points are in mm. `layer` gives the layer of a part of the strand.
    fn add(
        &mut self,
        points: &[Vec3],
        width_mm: f32,
        color: Vec4,
        dark: impl Fn(f32) -> f32,
        layer: impl Fn(f32) -> f32,
    ) {
        let first = self.positions.len() as u32;
        let last = points.len() - 1;
        for (i, point) in points.iter().enumerate() {
            let direction = points[(i + 1).min(last)] - points[i.saturating_sub(1)];
            let t = i as f32 / last as f32;
            // The strand becomes thin at its end.
            let half = width_mm / 2.0 * (1.0 - 0.75 * t.powi(3)) * MM_TO_WORLD;
            for side in [-1.0, 1.0] {
                self.positions.push((*point * MM_TO_WORLD).to_array());
                self.directions.push(direction.normalize_or(Vec3::X).to_array());
                self.places.push([side, t]);
                self.extra.push([half, dark(t)]);
                self.colors.push(color.to_array());
            }
            if i < last {
                let a = first + 2 * i as u32;
                let layer = (layer(t) * LAYERS as f32) as usize;
                self.layers[layer.min(LAYERS - 1)].extend([a, a + 1, a + 3, a, a + 3, a + 2]);
            }
        }
    }

    fn build(self) -> Mesh {
        Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
            .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, self.positions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, self.directions)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, self.places)
            .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, self.extra)
            .with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, self.colors)
            .with_inserted_indices(Indices::U32(self.layers.concat()))
    }
}

fn wetness(wet: &[(Point, f32)], at: Point) -> f32 {
    let inside = |(centre, r): &(Point, f32)| ((r - centre.distance(at)) / 3.0).clamp(0.0, 1.0);
    wet.iter().map(inside).fold(0.0, f32::max)
}

/// A strand that lies on the hide.
fn straight(hair: &Hair, root: Vec2, r: [f32; 4], wet: f32, count: usize) -> Vec<Vec3> {
    let (centre, l) = lock(root, hair.lock_mm);
    let slow = noise(root * 0.035, 11) - 0.5;
    let angle = slow * 1.5 + (l[0] - 0.5) * 0.30 + (r[0] - 0.5) * 0.34 * (1.0 - 0.6 * wet);
    let sideways = (r[1] - 0.5) * 0.10 + (l[1] - 0.5) * 0.12;
    let length = hair.length_mm * (0.65 + 0.5 * r[2]);
    // The strands lie in layers. `rise` is the height of this one.
    let stand = (1.0 - hair.lie) * hair.length_mm;
    let rise = (0.25 + 1.5 * r[3] + stand * l[2]) * (1.0 - 0.55 * wet);
    let mut at = root;
    let mut points = Vec::with_capacity(count);
    for i in 0..count {
        let t = i as f32 / (count - 1) as f32;
        let up = rise * (1.0 - (-7.0 * t).exp()) * (1.0 - 0.35 * t * t);
        points.push(Vec3::new(at.x, up, -at.y));
        let turn = angle + sideways * 6.0 * t;
        at += Vec2::from_angle(turn) * length / (count - 1) as f32;
        // Wet strands stick together.
        let side = Vec2::from_angle(turn).perp();
        at -= side * side.dot(at - centre) * 0.16 * wet;
    }
    points
}

/// A strand that stands up, with the curl of its lock.
fn curled(hair: &Hair, root: Vec2, r: [f32; 4], wet: f32, count: usize) -> Vec<Vec3> {
    let (centre, l) = lock(root, hair.lock_mm);
    let length = hair.length_mm * (0.86 + 0.16 * r[2]) * (1.0 - 0.35 * wet);
    let lean = Vec2::from_angle(l[0] * TAU) * (hair.lie + 0.22 * l[1]) * length;
    let turns = 1.2 + 0.7 * l[2];
    let phase = l[1] * TAU + (r[0] - 0.5) * 1.5;
    let hand = if l[0] > 0.5 { 1.0 } else { -1.0 };
    let radius = hair.curl_mm * (0.55 + 0.7 * r[1]);
    let together = 0.42 + 0.4 * wet;
    let point = |i: usize| {
        let t = i as f32 / (count - 1) as f32;
        let circle = Vec2::from_angle(phase + hand * t * turns * TAU) * radius * t.sqrt();
        let small = Vec2::new(
            noise(Vec2::new(t * 5.0, r[3] * 900.0), 21) - 0.5,
            noise(Vec2::new(t * 5.0, r[3] * 900.0), 22) - 0.5,
        );
        let at = root + (centre - root) * together * t + lean * t * t + circle + small * t * 0.9;
        // The top of a lock is round.
        let away = centre.distance(root) / hair.lock_mm;
        let up = length * t * (1.0 - 0.42 * away * away) + circle.x * 0.35;
        Vec3::new(at.x, up.max(0.0), -at.y)
    };
    (0..count).map(point).collect()
}

/// The strands of one piece. No strand starts below one of the `covers`.
fn hair_mesh(coat: &Coat, most_points: usize) -> Mesh {
    let Coat { piece, covers, parts } = coat;
    let mut strands = Strands::default();
    let Some(hair) = &piece.look.hair else { return strands.build() };
    let outline = &piece.view.outline;
    let (low, high) = leather_data::shape::bounds(outline);
    if low.x >= high.x {
        return strands.build();
    }
    let curly = hair.curl_mm > 0.0;
    let count = if curly { 11 } else { 6 };
    let area = (high.x - low.x) * (high.y - low.y);
    let most = most_points as f32 / (2 * count) as f32 / area;
    let per_mm2 = hair.per_mm2.min(most);
    // Fewer strands are wider, so that they still cover the skin.
    let width_mm = hair.width_mm * (hair.per_mm2 / per_mm2).sqrt();
    let step = per_mm2.sqrt().recip();
    let size = ((high.x - low.x) / step, (high.y - low.y) / step);
    let top = piece.view.thickness_mm;
    let (color, spots) = (hair.color.to_linear().to_vec3(), hair.spots.to_linear().to_vec3());
    let (holes, form) = (&piece.view.round_holes, &piece.extra.form);
    let free = |at: Point| {
        polygon_contains(outline, at)
            && !piece.extra.openings.iter().chain(covers).any(|o| polygon_contains(o, at))
            && !holes.iter().any(|(centre, mm)| centre.distance(at) < mm / 2.0)
    };
    for (x, y) in (0..size.1 as i32).flat_map(|y| (0..size.0 as i32).map(move |x| (x, y))) {
        let r = [31, 32, 33, 34].map(|seed| random(x, y, seed));
        let inside = Vec2::new(random(x, y, 35), random(x, y, 36));
        let root = Vec2::new(low.x, low.y) + (Vec2::new(x as f32, y as f32) + inside) * step;
        let place = Point { x: root.x, y: root.y };
        if !free(place) {
            continue;
        }
        if !form.is_flat() {
            let turn = form.place(Vec3::new(place.x, top, -place.y)).0.rotation;
            if !grain_up(piece.place.rotation * turn) {
                continue;
            }
        }
        let wet = wetness(&piece.extra.wet, place);
        let mut points = if curly {
            curled(hair, root, r, wet, count)
        } else {
            straight(hair, root, r, wet, count)
        };
        for point in &mut points {
            point.y += top;
            if !form.is_flat() {
                *point = Vec3::from(form.place(*point).0.translation);
            }
        }
        if points.iter().any(|p| parts.iter().any(|(at, mm)| p.distance(*at) < *mm)) {
            continue;
        }
        // A spot has an edge that is not sharp, because the strands of the two colours mix.
        let field = noise(root * 0.045, 41) * 0.7 + noise(root * 0.13, 42) * 0.3;
        let limit = 0.5 + (hair.spotted - 0.5) * 0.7;
        let spot = if curly {
            hair.spotted * noise(root * 0.2, 43) * 2.0
        } else if field + (r[2] - 0.5) * 0.09 < limit {
            1.0
        } else {
            0.0
        };
        let own =
            if curly { 0.88 } else { 0.72 } + if curly { 0.2 } else { 0.5 } * random(x, y, 44);
        let color = color.lerp(spots, spot.min(1.0)) * own * (1.0 - 0.55 * wet);
        let shade = |t: f32| {
            if curly {
                0.22 + 0.78 * t
            } else {
                // A strand in a low layer is in the shadow of the others.
                (0.35 + 0.65 * r[3]) * (0.35 + 0.65 * (t * 4.0).min(1.0))
            }
        };
        // The end of the number is different for each strand.
        let fibres = hair.fibres + 0.49 * r[0];
        strands.add(&points, width_mm * (0.75 + 0.5 * r[1]), color.extend(fibres), shade, |t| {
            1.0 - if curly { t } else { r[3] }
        });
    }
    strands.build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bend::Bend;
    use crate::look::LeatherLook;
    use craft::PieceView;

    fn piece(id: &str, w: f32) -> PieceDrawing {
        let p = |x, y| Point { x, y };
        PieceDrawing {
            id: id.into(),
            view: PieceView {
                outline: vec![p(0.0, 0.0), p(w, 0.0), p(w, w), p(0.0, w)],
                thickness_mm: 1.5,
                ..default()
            },
            extra: Default::default(),
            look: LeatherLook::for_leather(catalog().leather(id).unwrap()),
            place: Isometry3d::IDENTITY,
        }
    }

    fn coat(piece: PieceDrawing) -> Coat {
        Coat { piece, covers: Vec::new(), parts: Vec::new() }
    }

    #[test]
    fn a_large_piece_does_not_cost_more_than_the_limit() {
        for id in ["hair_on_cowhide", "shearling"] {
            let small = hair_mesh(&coat(piece(id, 20.0)), MOST_POINTS).count_vertices();
            let large = hair_mesh(&coat(piece(id, 600.0)), MOST_POINTS).count_vertices();
            assert!(small > 10_000, "{small}");
            assert!((MOST_POINTS / 2..=MOST_POINTS).contains(&large), "{large}");
        }
    }

    #[test]
    fn a_piece_above_has_no_hair_through_it() {
        let low = piece("shearling", 20.0);
        let mut high = PieceDrawing { id: "high".into(), ..low.clone() };
        high.place.translation.y += 0.2;
        let coats = coats(&Drawings { pieces: vec![low, high], ..default() });
        let count = |i: usize| hair_mesh(&coats[i], MOST_POINTS).count_vertices();
        assert_eq!(count(0), 0);
        assert!(count(1) > 0);
    }

    #[test]
    fn a_folded_flap_holds_only_the_hair_below_it() {
        let low = piece("shearling", 40.0);
        let mut flap = piece("patent", 40.0);
        flap.id = "flap".into();
        flap.place.translation.y -= 0.2;
        // The half with the larger x goes up, over the half with the smaller x.
        let to_fold = Isometry3d::from_xyz(-20.0, 0.0, 0.0);
        flap.extra.form.bend(Bend::new(to_fold, TAU / 2.0, 3.0, 1.5, -1.0, None));
        let cover = &coats(&Drawings { pieces: vec![low, flap], ..default() })[0].covers[0];
        let covered = |x| polygon_contains(cover, Point { x, y: 20.0 });
        assert!(covered(10.0) != covered(30.0), "{cover:?}");
    }

    #[test]
    fn a_snap_has_no_hair_on_it() {
        let low = piece("shearling", 20.0);
        let place = Isometry3d::from_xyz(1.0, 0.15, -1.0);
        let fitted = vec![Fitted::hardware("snap_12", place)];
        let with = coats(&Drawings { pieces: vec![low.clone()], fitted, ..default() });
        let free = hair_mesh(&coat(low), MOST_POINTS).count_vertices();
        assert!(hair_mesh(&with[0], MOST_POINTS).count_vertices() < free);
    }

    #[test]
    fn leather_without_hair_has_no_coat() {
        let pieces = vec![piece("patent", 20.0)];
        assert!(coats(&Drawings { pieces, ..default() }).is_empty());
    }
}
