//! Puts the character on the screen.

use std::collections::HashMap;
use std::sync::LazyLock;

use bevy::asset::RenderAssetUsages;
use bevy::camera::visibility::{NoFrustumCulling, RenderLayers};
use bevy::mesh::skinning::{SkinnedMesh, SkinnedMeshInverseBindposes};
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;

use crate::clothes::Fabric;
use crate::figure::{Figure, Maker, Material as Matter, Part};
use crate::look::{Colors, FacialHair, Hair, Look, Rgb};
use crate::pictures::{self, HeadPaint};
use crate::places::{Anchor, Place, anchor};
use crate::pose::{Stance, rotations};
use crate::worn::Worn;
use crate::worn::draw::{Hangs, WornItems, WornStores, hang, spawn};

/// The character. Change the `Look` at any time.
#[derive(Component, Clone, Default)]
#[require(Transform, Visibility)]
pub struct Character(pub Look);

/// A place on the character for a worn item. Its entity moves with the body.
/// The crate adds one for each `Place`, as a child of a bone. Put the item below it as a child.
#[derive(Component, Clone, Copy, Debug)]
pub struct WornPlace {
    pub place: Place,
    /// Half of the width and half of the depth of the body part there, in cm.
    pub half_width: f32,
    pub half_depth: f32,
}

/// The size of the body, in cm. The crate adds it to the character and changes it with the `Look`.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
pub struct BodySize {
    pub height: f32,
    pub eye_height: f32,
}

/// The items follow a new body shape after this time, in seconds. So a slider moves smoothly.
const WEAR_WAIT: f32 = 0.15;

pub struct CharacterPlugin;

impl Plugin for CharacterPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Workshop>().add_systems(Update, (rebuild, wear_later, animate).chain());
    }
}

/// Data and pictures that all characters share. They need a second of work, so the first character
/// makes them. The start of the game does not wait for them.
#[derive(Resource)]
struct Workshop(LazyLock<Shared>);

impl Default for Workshop {
    fn default() -> Self {
        Self(LazyLock::new(Shared::new))
    }
}

struct Shared {
    maker: Maker,
    head_paint: HeadPaint,
    lashes: Option<Handle<Image>>,
    beard: Option<Handle<Image>>,
    curls: Option<Handle<Image>>,
    hairs: HashMap<Hair, Handle<Image>>,
    fabrics: HashMap<Fabric, FabricHandles>,
}

#[derive(Clone)]
struct FabricHandles {
    color: Handle<Image>,
    normal: Handle<Image>,
    size_cm: f32,
    roughness: f32,
}

impl Shared {
    fn new() -> Self {
        let maker = Maker::new();
        let head_paint = HeadPaint::new(maker.head_triangles());
        Self {
            maker,
            head_paint,
            lashes: None,
            beard: None,
            curls: None,
            hairs: HashMap::new(),
            fabrics: HashMap::new(),
        }
    }
}

/// The entities of one character.
#[derive(Component)]
struct Body {
    drawn: Look,
    /// The parts are on the same layers as the character.
    layers: RenderLayers,
    bones: Vec<Entity>,
    heads: Vec<Vec3>,
    hip_half_width: f32,
    turns: Vec<Quat>,
    bind: Handle<SkinnedMeshInverseBindposes>,
    items: WornItems,
    /// The new shape for the items, and the time until they get it.
    waits: Option<(Figure, f32)>,
    /// The entities of the leather items.
    worn: Vec<Entity>,
    parts: Vec<Entity>,
    /// The parts that are drawn now, with their meshes.
    last: Vec<(Part, Handle<Mesh>)>,
    places: Vec<Entity>,
    head_picture: Handle<Image>,
    eye_picture: Handle<Image>,
}

#[derive(bevy::ecs::system::SystemParam)]
struct Stores<'w> {
    meshes: ResMut<'w, Assets<Mesh>>,
    materials: ResMut<'w, Assets<StandardMaterial>>,
    images: ResMut<'w, Assets<Image>>,
    binds: ResMut<'w, Assets<SkinnedMeshInverseBindposes>>,
}

type Drawn<'a> =
    (Entity, &'a Character, Option<&'a WornItems>, Option<&'a RenderLayers>, Option<&'a mut Body>);

type NewLook = Or<(Changed<Character>, Changed<WornItems>)>;

fn rebuild(
    mut commands: Commands,
    mut shop: ResMut<Workshop>,
    mut stores: Stores,
    mut worn_stores: WornStores,
    mut characters: Query<Drawn, NewLook>,
) {
    for (entity, Character(look), items, layers, body) in &mut characters {
        let shop = &mut *shop.0;
        let items = items.cloned().unwrap_or_default();
        let Some(mut body) = body else {
            let (figure, worn) = shop.maker.dressed(look, &items.list());
            let mut body =
                first_build(&mut commands, entity, look, layers, &figure, shop, &mut stores);
            wear(&mut commands, entity, &worn, &mut stores, &mut worn_stores, &mut body);
            body.items = items;
            commands.entity(entity).insert(body);
            continue;
        };
        if body.drawn == *look && body.items == items {
            continue;
        }
        let figure = shop.maker.below(look, &items.list());
        if head_colors(&body.drawn) != head_colors(look) {
            body.head_picture = stores.images.add(shop.head_paint.image(look));
            body.eye_picture = stores.images.add(pictures::eye(look.colors.eyes));
        }
        dress(&mut commands, entity, look, &figure, shop, &mut stores, &mut body);
        if body.items != items {
            body.waits = Some((figure, 0.0));
        } else if body.drawn.values != look.values || body.drawn.outfit != look.outfit {
            body.waits = Some((figure, WEAR_WAIT));
        }
        body.drawn = look.clone();
        body.items = items;
    }
}

/// Puts the items on a new body shape.
fn wear_later(
    mut commands: Commands,
    time: Res<Time>,
    mut shop: ResMut<Workshop>,
    mut stores: Stores,
    mut worn_stores: WornStores,
    mut bodies: Query<(Entity, &mut Body)>,
) {
    for (entity, mut body) in &mut bodies {
        let Some((_, wait)) = &mut body.bypass_change_detection().waits else { continue };
        if *wait > 0.0 {
            *wait -= time.delta_secs();
            continue;
        }
        let Some((figure, _)) = body.waits.take() else { continue };
        let worn = shop.0.maker.worn(&figure, &body.items.list());
        wear(&mut commands, entity, &worn, &mut stores, &mut worn_stores, &mut body);
    }
}

/// Shows the leather items.
fn wear(
    commands: &mut Commands,
    entity: Entity,
    worn: &[Worn],
    stores: &mut Stores,
    worn_stores: &mut WornStores,
    body: &mut Body,
) {
    for old in body.worn.drain(..) {
        commands.entity(old).despawn();
    }
    let skin = SkinnedMesh { inverse_bindposes: body.bind.clone(), joints: body.bones.clone() };
    let Stores { meshes, materials, .. } = stores;
    body.worn = spawn(
        commands,
        entity,
        worn,
        &skin,
        &body.heads,
        &body.layers,
        meshes,
        materials,
        worn_stores,
    );
}

fn first_build(
    commands: &mut Commands,
    entity: Entity,
    look: &Look,
    layers: Option<&RenderLayers>,
    figure: &Figure,
    shop: &mut Shared,
    stores: &mut Stores,
) -> Body {
    let mut bones: Vec<Entity> = Vec::new();
    for bone in &shop.maker.data.bones {
        let parent = usize::try_from(bone.parent).map_or(entity, |p| bones[p]);
        let name = Name::new(bone.name.clone());
        bones.push(
            commands
                .spawn((name, Transform::default(), Visibility::default(), ChildOf(parent)))
                .id(),
        );
    }
    let places = Place::ALL.map(|place| {
        let bone = bones[anchor(&shop.maker.data, figure, place).bone];
        commands
            .spawn((
                WornPlace { place, half_width: 0.0, half_depth: 0.0 },
                Transform::default(),
                Visibility::default(),
                ChildOf(bone),
            ))
            .id()
    });
    let mut body = Body {
        drawn: look.clone(),
        layers: layers.cloned().unwrap_or_default(),
        turns: vec![Quat::IDENTITY; bones.len()],
        bones,
        heads: Vec::new(),
        hip_half_width: 0.0,
        bind: stores.binds.add(Vec::<Mat4>::new()),
        items: WornItems::default(),
        waits: None,
        worn: Vec::new(),
        parts: Vec::new(),
        last: Vec::new(),
        places: places.to_vec(),
        head_picture: stores.images.add(shop.head_paint.image(look)),
        eye_picture: stores.images.add(pictures::eye(look.colors.eyes)),
    };
    dress(commands, entity, look, figure, shop, stores, &mut body);
    body
}

/// Shows a new figure on the entities of the character.
fn dress(
    commands: &mut Commands,
    entity: Entity,
    look: &Look,
    figure: &Figure,
    shop: &mut Shared,
    stores: &mut Stores,
    body: &mut Body,
) {
    // A change of these matrices moves the bones of each mesh to a different place on the graphics
    // card. Bevy sees this only for changed meshes, so the items must change too.
    if body.heads != figure.bones {
        let bind: Vec<Mat4> =
            figure.bones.iter().map(|&head| Mat4::from_translation(-head)).collect();
        let _ = stores.binds.insert(&body.bind, bind.into());
        for &item in &body.worn {
            commands.entity(item).entry::<Mesh3d>().and_modify(|mut mesh| mesh.set_changed());
        }
    }
    body.heads.clone_from(&figure.bones);
    body.hip_half_width = figure.hip_half_width;
    commands.entity(entity).insert(size(figure));

    for (&place, &at) in Place::ALL.iter().zip(&body.places) {
        let Anchor { bone, at: point, half_width, half_depth } =
            anchor(&shop.maker.data, figure, place);
        commands.entity(at).insert((
            WornPlace { place, half_width, half_depth },
            Transform::from_translation(point - figure.bones[bone]),
        ));
    }

    let last = std::mem::take(&mut body.last);
    for (i, part) in figure.parts.iter().enumerate() {
        let (material, tile) = material(part.material, look, shop, &mut stores.images, body);
        // A slider for the nose does not change the shoes. The upload of a mesh is slow.
        let same = last.get(i).filter(|(old, _)| same_mesh(old, part));
        let mesh = same.map_or_else(|| stores.meshes.add(mesh(part, tile)), |(_, m)| m.clone());
        body.last.push((part.clone(), mesh.clone()));
        let mesh = Mesh3d(mesh);
        let material = MeshMaterial3d(stores.materials.add(material));
        if let Some(&old) = body.parts.get(i) {
            commands.entity(old).insert((mesh, material, Visibility::Inherited));
        } else {
            let skin =
                SkinnedMesh { inverse_bindposes: body.bind.clone(), joints: body.bones.clone() };
            // The bounds of the mesh do not follow the bones.
            let part = (mesh, material, skin, NoFrustumCulling, body.layers.clone());
            let part = commands.spawn((part, ChildOf(entity))).id();
            body.parts.push(part);
        }
    }
    for &extra in &body.parts[figure.parts.len()..] {
        commands.entity(extra).insert(Visibility::Hidden);
    }
}

fn same_mesh(a: &Part, b: &Part) -> bool {
    let fabric = |p: &Part| match p.material {
        Matter::Cloth(piece) => Some(piece.fabric),
        _ => None,
    };
    a.positions == b.positions && a.triangles == b.triangles && fabric(a) == fabric(b)
}

fn size(figure: &Figure) -> BodySize {
    let heights = |material| {
        let parts = figure.parts.iter().filter(move |p| p.material == material);
        parts.flat_map(|p| p.positions.iter().map(|p| p.y))
    };
    let eyes = heights(Matter::Eye).fold((0.0, 0.0), |(sum, n), y| (sum + y, n + 1.0));
    BodySize { height: heights(Matter::Head).fold(0.0, f32::max), eye_height: eyes.0 / eyes.1 }
}

/// Everything that changes the picture of the head. The picture is slow to make.
fn head_colors(look: &Look) -> (&Colors, [bool; 2], FacialHair) {
    (&look.colors, [Hair::Bald, Hair::Shaved].map(|h| h == look.hair), look.facial_hair)
}

/// The picture of the hair is grey, so the colour must be lighter.
fn lighter(c: Rgb, times: f32) -> Color {
    let c = color(c).to_linear();
    Color::linear_rgb(c.red * times, c.green * times, c.blue * times)
}

fn color(c: Rgb) -> Color {
    Color::srgb_u8(c[0], c[1], c[2])
}

/// The material of a part, and the size of its picture in UV units.
fn material(
    matter: Matter,
    look: &Look,
    shop: &mut Shared,
    images: &mut Assets<Image>,
    body: &Body,
) -> (StandardMaterial, f32) {
    let skin = StandardMaterial { perceptual_roughness: 0.52, reflectance: 0.38, ..default() };
    let made = match matter {
        Matter::Head => {
            StandardMaterial { base_color_texture: Some(body.head_picture.clone()), ..skin }
        }
        Matter::Skin => StandardMaterial { base_color: color(look.colors.skin), ..skin },
        Matter::Eye => StandardMaterial {
            base_color_texture: Some(body.eye_picture.clone()),
            perceptual_roughness: 0.08,
            reflectance: 0.5,
            ..default()
        },
        Matter::Lashes => StandardMaterial {
            base_color_texture: Some(
                shop.lashes.get_or_insert_with(|| images.add(pictures::lashes())).clone(),
            ),
            alpha_mode: AlphaMode::Blend,
            perceptual_roughness: 1.0,
            reflectance: 0.0,
            cull_mode: None,
            double_sided: true,
            ..default()
        },
        Matter::Hair(hair) => {
            let picture = shop.hairs.entry(hair).or_insert_with(|| {
                images.add(pictures::hair(hair.picture().expect("this style has a picture")))
            });
            StandardMaterial {
                base_color: lighter(look.colors.hair, 1.9),
                base_color_texture: Some(picture.clone()),
                alpha_mode: AlphaMode::AlphaToCoverage,
                perceptual_roughness: 0.5,
                reflectance: 0.25,
                cull_mode: None,
                ..default()
            }
        }
        Matter::Beard => StandardMaterial {
            base_color: lighter(look.colors.hair, 1.7),
            base_color_texture: Some(
                shop.beard.get_or_insert_with(|| images.add(pictures::beard())).clone(),
            ),
            alpha_mode: AlphaMode::AlphaToCoverage,
            perceptual_roughness: 0.8,
            reflectance: 0.15,
            ..default()
        },
        Matter::Afro => StandardMaterial {
            base_color: lighter(look.colors.hair, 1.8),
            base_color_texture: Some(
                shop.curls.get_or_insert_with(|| images.add(pictures::curls())).clone(),
            ),
            alpha_mode: AlphaMode::Mask(0.499),
            perceptual_roughness: 0.9,
            reflectance: 0.1,
            ..default()
        },
        Matter::Mouth => StandardMaterial {
            base_color: Color::srgb(0.30, 0.12, 0.11),
            reflectance: 0.0,
            perceptual_roughness: 1.0,
            ..default()
        },
        Matter::Sole => StandardMaterial {
            base_color: Color::srgb(0.86, 0.83, 0.77),
            perceptual_roughness: 0.8,
            ..default()
        },
        Matter::Cloth(piece) => {
            let fabric = shop.fabrics.entry(piece.fabric).or_insert_with(|| {
                let made = pictures::fabric(piece.fabric);
                FabricHandles {
                    color: images.add(made.color),
                    normal: images.add(made.normal),
                    size_cm: made.size_cm,
                    roughness: made.roughness,
                }
            });
            let made = StandardMaterial {
                base_color: color(piece.color),
                base_color_texture: Some(fabric.color.clone()),
                normal_map_texture: Some(fabric.normal.clone()),
                perceptual_roughness: fabric.roughness,
                reflectance: 0.2,
                cull_mode: None,
                double_sided: true,
                ..default()
            };
            return (made, fabric.size_cm);
        }
    };
    (made, 1.0)
}

fn mesh(part: &Part, tile: f32) -> Mesh {
    let uvs: Vec<[f32; 2]> = part.uvs.iter().map(|uv| (*uv / tile).to_array()).collect();
    let vectors = |list: &[Vec3]| list.iter().map(Vec3::to_array).collect::<Vec<_>>();
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, vectors(&part.positions))
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, vectors(&part.normals))
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uvs)
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_JOINT_INDEX,
            VertexAttributeValues::Uint16x4(part.joints.iter().map(|(j, _)| *j).collect()),
        )
        .with_inserted_attribute(
            Mesh::ATTRIBUTE_JOINT_WEIGHT,
            part.joints.iter().map(|(_, w)| *w).collect::<Vec<_>>(),
        )
        .with_inserted_indices(Indices::U32(part.triangles.clone()));
    if !part.colors.is_empty() {
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, part.colors.clone());
    }
    if matches!(part.material, Matter::Cloth(_)) {
        mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT, tangents(part));
    }
    mesh
}

/// The direction of the picture's x on the surface, for the normal map.
fn tangents(part: &Part) -> Vec<[f32; 4]> {
    let mut sum = vec![(Vec3::ZERO, Vec3::ZERO); part.positions.len()];
    for t in part.triangles.as_chunks::<3>().0 {
        let [p, q, r] = [t[0], t[1], t[2]].map(|i| part.positions[i as usize]);
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| part.uvs[i as usize]);
        let (e, f, g, h) = (q - p, r - p, b - a, c - a);
        let area = g.perp_dot(h);
        if area.abs() < 1e-9 {
            continue;
        }
        let (x, y) = ((e * h.y - f * g.y) / area, (f * g.x - e * h.x) / area);
        for &i in t {
            sum[i as usize].0 += x;
            sum[i as usize].1 += y;
        }
    }
    sum.iter()
        .zip(&part.normals)
        .map(|((x, y), n)| {
            let t = x.reject_from_normalized(*n).normalize_or(n.any_orthonormal_vector());
            let side = if n.cross(t).dot(*y) < 0.0 { 1.0 } else { -1.0 };
            [t.x, t.y, t.z, side]
        })
        .collect()
}

/// Moves the bones to the pose, with slow idle movement.
fn animate(
    time: Res<Time>,
    shop: Res<Workshop>,
    mut characters: Query<(&Character, &mut Body)>,
    mut transforms: Query<&mut Transform>,
    hanging: Query<(&Hangs, &ChildOf)>,
) {
    for (Character(look), mut body) in &mut characters {
        let stance = Stance {
            data: &shop.0.maker.data,
            heads: &body.heads,
            hip_half_width: body.hip_half_width,
        };
        let want = rotations(&stance, look.pose, time.elapsed_secs());
        // A new pose needs about one second.
        let share = 1.0 - (-6.0 * time.delta_secs()).exp();
        for (b, want) in want.into_iter().enumerate() {
            body.turns[b] = body.turns[b].slerp(want, share);
            let parent = usize::try_from(shop.0.maker.data.bones[b].parent)
                .map_or(Vec3::ZERO, |p| body.heads[p]);
            if let Ok(mut transform) = transforms.get_mut(body.bones[b]) {
                *transform = Transform {
                    translation: body.heads[b] - parent,
                    rotation: body.turns[b],
                    ..default()
                };
            }
        }
        for &item in &body.worn {
            let Ok((hangs, parent)) = hanging.get(item) else { continue };
            let Some(bone) = body.bones.iter().position(|b| *b == parent.parent()) else {
                continue;
            };
            let mut turn = Quat::IDENTITY;
            let mut next = Some(bone);
            while let Some(b) = next {
                turn = body.turns[b] * turn;
                next = usize::try_from(shop.0.maker.data.bones[b].parent).ok();
            }
            if let Ok(mut place) = transforms.get_mut(item) {
                hang(hangs, turn, &mut place);
            }
        }
    }
}
