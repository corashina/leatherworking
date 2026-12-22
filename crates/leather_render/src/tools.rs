//! The tool in the player's hand.

use std::f32::consts::FRAC_PI_4;

use bevy::prelude::*;
use craft::ItemWork;
use craft::ecs::{Bench, HeldTool};
use leather_core::ecs::{BenchSet, ToolPose, to_world, world_rotation};
use tool_models::{
    CHISEL_3MM_PITCH_CM, CHISEL_3MM_TEETH, CHISEL_5MM_PITCH_CM, CHISEL_5MM_TEETH, Model,
    PRICKING_PITCH_CM, PRICKING_TEETH, TOOTH_COUNT, TOOTH_PITCH_CM, TWO_TOOTH_PITCH_CM,
    TWO_TOOTH_TEETH, ToolKind, ToolPart,
};

use crate::arrange::Drawings;

pub struct ToolsPlugin;

impl Plugin for ToolsPlugin {
    fn build(&self, app: &mut App) {
        app.add_plugins(tool_models::ToolModelsPlugin)
            .add_systems(Update, (take_tool, hide_cable, draw_tool).chain().in_set(BenchSet::Draw));
    }
}

/// The model in the hand. There is only one, because all tools together are too much to draw.
#[derive(Component)]
struct InHand;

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
    let stamped = work.piece_view(work.active_piece()?).stamp.map_or(0, |s| s.0.chars().count());
    // There is no model for Ñ. It is an N with a line above it.
    let letter = work.initials().chars().nth(stamped).map(|c| if c == 'Ñ' { 'N' } else { c });
    letter.filter(char::is_ascii_uppercase)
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
    mut hand: Query<(&Model, &mut Transform, &mut Visibility), With<InHand>>,
) {
    let finite = pose.at.is_finite() && pose.lift_mm.is_finite() && pose.angle_rad.is_finite();
    let show = pose.visible && finite;
    for (model, mut place, mut visibility) in &mut hand {
        visibility.set_if_neq(if show { Visibility::Inherited } else { Visibility::Hidden });
        if show {
            // `craft` gives the place on the active piece, but another piece can lie on it.
            let at = to_world(pose.at, drawings.top_mm(pose.at) + pose.lift_mm);
            let turned =
                Transform::from_translation(at).with_rotation(world_rotation(pose.angle_rad));
            *place = turned * hold(*model);
        }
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
