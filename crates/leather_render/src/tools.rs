//! The tool in the player's hand.

use std::collections::HashMap;
use std::f32::consts::FRAC_PI_4;

use bevy::light::{NotShadowCaster, NotShadowReceiver};
use bevy::prelude::*;
use craft::ecs::{Bench, HeldTool};
use craft::{ItemWork, Target};
use leather_core::Point;
use leather_core::ecs::{
    BenchSet, Example, Ruler, RulerPlace, ToolKick, ToolPose, to_world, world_rotation,
};
use leather_data::shape::bounds;
use tool_models::{
    CHISEL_3MM_PITCH_CM, CHISEL_3MM_TEETH, CHISEL_5MM_PITCH_CM, CHISEL_5MM_TEETH, Model,
    PRICKING_PITCH_CM, PRICKING_TEETH, SeeThrough, TOOTH_COUNT, TOOTH_PITCH_CM, TWO_TOOTH_PITCH_CM,
    TWO_TOOTH_TEETH, ToolKind, ToolMaterial, ToolPart,
};

use crate::arrange::Drawings;

pub struct ToolsPlugin;

impl Plugin for ToolsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(tool_models::ToolModelsPlugin)
            .add_systems(
                Update,
                (take_tool, hide_cable, take_example, fit_tool, draw_tool)
                    .chain()
                    .in_set(BenchSet::Draw),
            )
            .add_systems(
                Update,
                (clear_example, draw_example).chain().after(fit_tool).in_set(BenchSet::Draw),
            )
            .add_systems(
                Update,
                draw_ruler.in_set(BenchSet::Draw).run_if(resource_exists::<Drawings>),
            );
    }
}

/// The model in the hand. There is only one, because all tools together are too much to draw.
#[derive(Component)]
#[require(SeeThrough, Fit)]
struct InHand;

/// The size of the tool in the hand. 1 is its real size.
#[derive(Component, Clone, Copy, Debug, PartialEq)]
struct Fit(f32);

impl Default for Fit {
    fn default() -> Self {
        Self(1.0)
    }
}

/// A wide tool covers this part of the short side of the work.
const FIT_PART: f32 = 0.6;

/// The width of a tool that can hide small work, in mm, and its smallest size. A tool that makes a
/// mark of its own form, such as a chisel or a stamp, always has its real size.
fn wide(kind: ToolKind) -> Option<(f32, f32)> {
    Some(match kind {
        ToolKind::WaterSponge => (90.0, 0.15),
        ToolKind::SandingStick => (26.0, 0.4),
        ToolKind::BoneFolder => (22.0, 0.45),
        ToolKind::GlueBrush => (24.0, 0.4),
        ToolKind::WoolDauber => (26.0, 0.4),
        ToolKind::WoodBurnisher => (24.0, 0.5),
        ToolKind::Mallet => (90.0, 0.3),
        ToolKind::Splitter => (150.0, 0.2),
        ToolKind::RevolvingPunch => (60.0, 0.45),
        ToolKind::SkivingKnife => (45.0, 0.4),
        ToolKind::RoundKnife => (110.0, 0.45),
        ToolKind::StrapCutter => (80.0, 0.45),
        ToolKind::LastingPliers => (60.0, 0.5),
        _ => return None,
    })
}

/// The short side of the area or of the piece in work, in mm.
fn work_side(work: &ItemWork) -> Option<f32> {
    let side = |outline: &[Point]| {
        let (low, high) = bounds(outline);
        (high.x - low.x).min(high.y - low.y)
    };
    match work.target() {
        Target::Area { outline, .. } | Target::PressArea { outline, .. } => Some(side(&outline)),
        _ => {
            let job = work.job();
            Some(side(job.cut_outline(job.piece(work.active_piece()?)?)))
        }
    }
}

fn fit(model: Model, work: &ItemWork) -> Fit {
    let Model::Tool(kind) = model else { return Fit::default() };
    let size = wide(kind).zip(work_side(work));
    Fit(size.map_or(1.0, |((width, least), side)| (FIT_PART * side / width).clamp(least, 1.0)))
}

/// A tool in the hand gets the size that fits the work. The tool of the example gets the same size.
fn fit_tool(bench: Option<Res<Bench>>, mut hand: Query<(Ref<Model>, &mut Fit)>) {
    let Some(bench) = bench else { return };
    for (model, mut size) in &mut hand {
        if bench.is_changed() || model.is_added() {
            size.set_if_neq(fit(*model, &bench.0));
        }
    }
}

/// `id` is a tool id of `leather_data`. Without a model, there is no tool to see.
fn model_of(id: &str, work: Option<&ItemWork>) -> Option<Model> {
    match ToolKind::from_id(id)? {
        ToolKind::HarnessNeedles => Some(Model::Needle),
        ToolKind::LetterStamps => Some(Model::Stamp(next_letter(work).unwrap_or('A'))),
        kind => Some(Model::Tool(kind)),
    }
}

/// The letter that the next hit makes.
fn next_letter(work: Option<&ItemWork>) -> Option<char> {
    let work = work?;
    let next = work.next_letter()?;
    work.initials().chars().nth(next).and_then(letter_model)
}

/// There is no model for Ñ. It is an N with a line above it.
fn letter_model(letter: char) -> Option<char> {
    Some(if letter == 'Ñ' { 'N' } else { letter }).filter(char::is_ascii_uppercase)
}

/// The models of all tools that the player takes for this item, and the ruler.
pub(crate) fn models_for(work: &ItemWork) -> Vec<Model> {
    let mut models = vec![RULER];
    for id in work.all_tools() {
        if id == ToolKind::LetterStamps.id() {
            models.extend(work.initials().chars().filter_map(letter_model).map(Model::Stamp));
        } else {
            models.extend(model_of(id, Some(work)));
        }
    }
    models
}

/// The place of the model when its working point is at the origin and the tool angle is 0.
fn hold(model: Model) -> Transform {
    // The front tooth makes the hole. The other teeth stand in the holes before it.
    // The tool angle has the slant of the slit, but the row of teeth has not.
    let teeth = |count: usize, pitch_cm: f32| {
        let turn = Quat::from_rotation_y(-leather_core::SLIT_SLANT_RAD);
        let front = pitch_cm * (count as f32 - 1.0) / 2.0;
        Transform::from_translation(turn * Vec3::NEG_X * front).with_rotation(turn)
    };
    // A needle leans back, so the player sees the hole in front of it.
    let lean = Transform::from_rotation(Quat::from_rotation_z(FRAC_PI_4 / 2.0));
    match model {
        Model::Needle => lean,
        Model::Tool(kind) => match kind {
            ToolKind::OneToothChisel => teeth(1, 0.0),
            ToolKind::TwoToothChisel => teeth(TWO_TOOTH_TEETH, TWO_TOOTH_PITCH_CM),
            ToolKind::StitchingChisel3mm => teeth(CHISEL_3MM_TEETH, CHISEL_3MM_PITCH_CM),
            ToolKind::StitchingChisel4mm => teeth(TOOTH_COUNT, TOOTH_PITCH_CM),
            ToolKind::StitchingChisel5mm => teeth(CHISEL_5MM_TEETH, CHISEL_5MM_PITCH_CM),
            ToolKind::PrickingIron => teeth(PRICKING_TEETH, PRICKING_PITCH_CM),
            ToolKind::GloversNeedle | ToolKind::LacingNeedle => lean,
            _ => Transform::IDENTITY,
        },
        _ => Transform::IDENTITY,
    }
}

/// The cable of the hot foil tool is stiff, so it is only on the tool that lies on the bench.
fn hide_cable(
    hand: Query<&Children, (With<InHand>, Changed<Children>)>,
    mut parts: Query<(&ToolPart, &mut Visibility)>,
) {
    for child in hand.iter().flatten() {
        if let Ok((part, mut visibility)) = parts.get_mut(*child)
            && ["cable", "tie", "plug", "plug_pin"].contains(&part.0)
        {
            *visibility = Visibility::Hidden;
        }
    }
}

fn take_tool(
    mut commands: Commands,
    held: Res<HeldTool>,
    bench: Option<Res<Bench>>,
    hand: Query<(Entity, &Model), With<InHand>>,
) {
    let stamps = held.0.as_deref() == Some(ToolKind::LetterStamps.id());
    let new_letter = stamps && bench.as_ref().is_some_and(|b| b.is_changed());
    if !held.is_changed() && !new_letter {
        return;
    }
    let work = bench.as_ref().map(|b| &b.0);
    let model = held.0.as_deref().and_then(|id| model_of(id, work));
    let now = hand.iter().next();
    if now.map(|(_, m)| *m) == model {
        return;
    }
    if let Some((old, _)) = now {
        commands.entity(old).despawn();
    }
    if let Some(model) = model {
        commands.spawn((InHand, model, Visibility::Hidden));
    }
}

fn draw_tool(
    drawings: Res<Drawings>,
    pose: Res<ToolPose>,
    kick: Res<ToolKick>,
    mut hand: Query<(&Model, &Fit, &mut Transform, &mut Visibility), With<InHand>>,
) {
    let pose = kick.stop.as_ref().filter(|_| pose.visible).unwrap_or(&pose);
    for (model, size, place, visibility) in &mut hand {
        put((*model, *size), pose, &kick, &drawings, place, visibility);
    }
}

fn put(
    (model, size): (Model, Fit),
    pose: &ToolPose,
    kick: &ToolKick,
    drawings: &Drawings,
    mut place: Mut<Transform>,
    mut visibility: Mut<Visibility>,
) {
    let finite = pose.at.is_finite() && pose.lift_mm.is_finite() && pose.angle_rad.is_finite();
    let show = pose.visible && finite;
    visibility.set_if_neq(if show { Visibility::Inherited } else { Visibility::Hidden });
    if show {
        // `craft` gives the place on the active piece, but another piece can lie on it.
        let at = to_world(pose.at, drawings.top_mm(pose.at) + pose.lift_mm + kick.lift_mm);
        let turn = world_rotation(pose.angle_rad) * Quat::from_rotation_z(kick.lean_rad);
        let wide = 1.0 + (1.0 - kick.length) / 2.0;
        let turned = Transform::from_translation(at).with_rotation(turn);
        *place = turned.with_scale(size.0 * Vec3::new(wide, kick.length, wide)) * hold(model);
    }
}

const RULER: Model = Model::Tool(ToolKind::SteelRuler);
/// Half the width of the ruler, in cm.
const RULER_HALF: f32 = 1.5;
/// The ruler is thinner than a real one, so its edge does not hide the line.
const RULER_FLAT: f32 = 0.5;
/// How fast the ruler goes to a new place.
const RULER_RATE: f32 = 18.0;
/// The ruler comes down from this height, in cm.
const RULER_DROP: f32 = 1.5;

#[derive(Component)]
struct OnLeather;

/// The model lies with its long edge at the place.
fn lay_ruler(place: RulerPlace, top_mm: f32) -> Transform {
    Transform::from_translation(to_world(place.at, top_mm))
        .with_rotation(world_rotation(place.angle_rad))
        .with_scale(Vec3::new(1.0, RULER_FLAT, 1.0))
        * Transform::from_xyz(0.0, 0.0, -RULER_HALF)
}

fn draw_ruler(
    mut commands: Commands,
    ruler: Res<Ruler>,
    drawings: Res<Drawings>,
    time: Res<Time>,
    mut models: Query<(&mut Transform, &mut Visibility), With<OnLeather>>,
) {
    let place = ruler.lies.map(|place| lay_ruler(place, drawings.top_mm(place.at)));
    let Ok((mut now, mut visibility)) = models.single_mut() else {
        if let Some(place) = place {
            commands.spawn((OnLeather, RULER, place, Visibility::Inherited));
        }
        return;
    };
    let Some(place) = place else {
        visibility.set_if_neq(Visibility::Hidden);
        return;
    };
    if *visibility == Visibility::Hidden {
        *visibility = Visibility::Inherited;
        *now = place.with_translation(place.translation + Vec3::Y * RULER_DROP);
    }
    let part = 1.0 - (-RULER_RATE * time.delta_secs()).exp();
    let is_there = now.translation.distance(place.translation) < 0.002
        && now.rotation.angle_between(place.rotation) < 0.002;
    let next = if is_there {
        place
    } else {
        Transform {
            translation: now.translation.lerp(place.translation, part),
            rotation: now.rotation.slerp(place.rotation, part),
            scale: place.scale,
        }
    };
    now.set_if_neq(next);
}

/// The see-through tool of `Example`.
#[derive(Component)]
#[require(Fit)]
struct InExample;

fn take_example(
    mut commands: Commands,
    example: Res<Example>,
    bench: Option<Res<Bench>>,
    old: Query<(Entity, &Model), With<InExample>>,
) {
    if !example.is_changed() {
        return;
    }
    let work = bench.as_ref().map(|b| &b.0);
    let model = example.tool.as_deref().and_then(|id| model_of(id, work));
    let now = old.iter().next();
    if now.map(|(_, m)| *m) == model {
        return;
    }
    if let Some((old, _)) = now {
        commands.entity(old).despawn();
    }
    if let Some(model) = model {
        commands.spawn((InExample, model, Visibility::Hidden));
    }
}

/// What the see-through tools use again.
#[derive(Default)]
struct Clear {
    material: Option<Handle<StandardMaterial>>,
    /// The meshes of the tools without their colours. The colours have no transparency: their last
    /// number is a different value.
    meshes: HashMap<AssetId<Mesh>, Handle<Mesh>>,
}

/// The same values at each point as the lines on the leather, so one shader program is for both.
fn without_colors(shape: Mesh) -> Mesh {
    let points = shape.count_vertices();
    shape
        .with_removed_attribute(Mesh::ATTRIBUTE_COLOR)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_1, vec![[0.0_f32; 2]; points])
}

pub(crate) fn example_material() -> StandardMaterial {
    StandardMaterial {
        base_color: Color::srgba(1.0, 0.72, 0.3, 0.38),
        emissive: LinearRgba::rgb(0.25, 0.13, 0.03),
        alpha_mode: AlphaMode::Blend,
        perceptual_roughness: 0.6,
        ..default()
    }
}

/// The parts of a new example get a clear material and no shadow.
fn clear_example(
    mut commands: Commands,
    examples: Query<Entity, With<InExample>>,
    children: Query<&Children>,
    parts: Query<&Mesh3d, With<MeshMaterial3d<ToolMaterial>>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut clear: Local<Clear>,
) {
    for example in &examples {
        for part in children.iter_descendants(example) {
            let Ok(mesh) = parts.get(part) else { continue };
            let shape = clear.meshes.entry(mesh.id()).or_insert_with(|| {
                let shape = meshes.get(mesh.id()).cloned().expect("the mesh exists");
                meshes.add(without_colors(shape))
            });
            let shape = Mesh3d(shape.clone());
            let material = clear.material.get_or_insert_with(|| materials.add(example_material()));
            commands.entity(part).remove::<MeshMaterial3d<ToolMaterial>>().insert((
                shape,
                MeshMaterial3d(material.clone()),
                NotShadowCaster,
                NotShadowReceiver,
            ));
        }
    }
}

fn draw_example(
    drawings: Res<Drawings>,
    example: Res<Example>,
    mut tool: Query<(&Model, &Fit, &mut Transform, &mut Visibility), With<InExample>>,
) {
    for (model, size, place, visibility) in &mut tool {
        put((*model, *size), &example.pose, &ToolKick::default(), &drawings, place, visibility);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use craft::robot::{Player, play_step};
    use leather_core::SLIT_SLANT_RAD;

    #[test]
    fn each_tool_of_the_first_items_has_a_model() {
        for item in ["key_fob", "card_holder", "folding_wallet"] {
            for leather in ["veg_tan", "pull_up", "carpincho"] {
                let work = ItemWork::start(item, leather, "AB").unwrap();
                for id in work.job().steps().filter_map(|s| s.tools.first()) {
                    assert!(model_of(id, None).is_some(), "{id}");
                }
            }
        }
        assert_eq!(model_of("unknown", None), None);
    }

    #[test]
    fn a_wide_tool_fits_the_work_and_a_mark_keeps_its_size() {
        let at = |item: &str, step: &str| {
            let mut work = ItemWork::start(item, "veg_tan", "AB").unwrap();
            while work.step().unwrap().id != step {
                play_step(&mut work, &Player::PERFECT);
                work.apply(craft::Gesture::NextStep).unwrap();
            }
            work
        };
        // The part after the choice of the design has the sponge.
        let mut wet = at("coaster", "decorate");
        play_step(&mut wet, &Player::PERFECT);
        wet.apply(craft::Gesture::NextStep).unwrap();
        assert_eq!(wet.tool(), Some("water_sponge"));
        let sponge = fit(Model::Tool(ToolKind::WaterSponge), &wet).0;
        // The area is 30 mm high, and the real sponge is 90 mm long.
        assert!((0.15..0.3).contains(&sponge), "{sponge}");

        let dye = |item| fit(Model::Tool(ToolKind::WoolDauber), &at(item, "dye")).0;
        assert!(dye("key_fob") < 1.0);
        assert_eq!(dye("satchel"), 1.0, "a large piece needs the real size");
        for kind in [ToolKind::StitchingChisel4mm, ToolKind::RoundHolePunch, ToolKind::SwivelKnife]
        {
            assert_eq!(fit(Model::Tool(kind), &wet), Fit(1.0));
        }
        assert_eq!(fit(Model::Stamp('A'), &wet), Fit(1.0));
    }

    #[test]
    fn the_stamp_has_the_next_letter() {
        let mut work = ItemWork::start("key_fob", "veg_tan", "KM").unwrap();
        while work.step().unwrap().tools.first().is_none_or(|t| t != "letter_stamps") {
            play_step(&mut work, &Player::PERFECT);
            work.apply(craft::Gesture::NextStep).unwrap();
        }
        let letter = |work: &ItemWork| model_of("letter_stamps", Some(work));
        assert_eq!(letter(&work), Some(Model::Stamp('K')));
        let hit = craft::robot::gestures(&work, &Player::PERFECT)
            .into_iter()
            .find(|g| matches!(g, craft::Gesture::Hit { .. }));
        work.apply(hit.unwrap()).unwrap();
        assert_eq!(letter(&work), Some(Model::Stamp('M')));
    }

    #[test]
    fn the_edge_of_the_ruler_is_on_the_line_and_the_ruler_is_to_the_left() {
        let at = Point { x: 20.0, y: 10.0 };
        for angle_rad in [0.0, 1.0, 3.0] {
            let laid = lay_ruler(RulerPlace { at, angle_rad }, 2.0);
            // The edge of the model that is nearer to the viewer.
            for along in [-10.0, 0.0, 10.0] {
                let edge = laid.transform_point(Vec3::new(along, 0.0, RULER_HALF));
                let (sin, cos) = angle_rad.sin_cos();
                let mm = along * 10.0;
                let line = Point { x: at.x + mm * cos, y: at.y + mm * sin };
                assert!(edge.distance(to_world(line, 2.0)) < 1e-4, "{edge}");
            }
            let left = Point { x: at.x - 15.0 * angle_rad.sin(), y: at.y + 15.0 * angle_rad.cos() };
            assert!(laid.translation.distance(to_world(left, 2.0)) < 1e-4);
        }
    }

    #[test]
    fn the_front_tooth_of_the_chisel_is_at_the_hole() {
        let hold = hold(Model::Tool(ToolKind::StitchingChisel4mm));
        let turned = Transform::from_rotation(world_rotation(SLIT_SLANT_RAD)) * hold;
        let tooth = |i: usize| {
            let x = TOOTH_PITCH_CM * (i as f32 - (TOOTH_COUNT as f32 - 1.0) / 2.0);
            turned.transform_point(Vec3::X * x)
        };
        assert!(tooth(TOOTH_COUNT - 1).length() < 1e-5);
        assert!(tooth(0).distance(Vec3::NEG_X * 1.2) < 1e-5, "{}", tooth(0));
    }
}
