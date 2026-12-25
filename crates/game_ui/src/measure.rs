//! The sizes on the bench: a line with two short ends, and its length on a small paper.

use bevy::prelude::*;

use crate::amount::{Measure, Measures};
use crate::screen::Screens;
use crate::theme::{TextStyle, Theme, Weight};

const LINE: f32 = 2.0;
/// The length of the short lines at the two ends.
const END: f32 = 14.0;
/// A shorter length has no space for its text.
const SHORTEST: f32 = 44.0;
/// The tools stand below the sheet, so the text of its width is above the line.
const ABOVE: f32 = 20.0;

#[derive(Component)]
pub(crate) struct Shown;

/// The lines move with the camera. They change only when a place moves.
pub(crate) fn show(
    mut commands: Commands,
    theme: Res<Theme>,
    screens: Res<Screens>,
    scale: Res<UiScale>,
    measures: Res<Measures>,
    shown: Query<Entity, With<Shown>>,
    mut last: Local<(Vec<Measure>, f32)>,
) {
    let wanted = if screens.bench_is_active() { measures.0.clone() } else { Vec::new() };
    if (&last.0, last.1) == (&wanted, scale.0) && !theme.is_changed() {
        return;
    }
    shown.iter().for_each(|entity| commands.entity(entity).despawn());
    // Below the screens, above the leather.
    let root = Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        ..default()
    };
    if !wanted.is_empty() {
        commands.spawn((Shown, root, GlobalZIndex(-2), Pickable::IGNORE)).with_children(|p| {
            for one in &wanted {
                let (from, to) = (one.from / scale.0, one.to / scale.0);
                if from.distance(to) >= SHORTEST {
                    measure(p, &theme, from, to, one);
                }
            }
        });
    }
    *last = (wanted, scale.0);
}

fn measure(p: &mut ChildSpawnerCommands, theme: &Theme, from: Vec2, to: Vec2, one: &Measure) {
    let way = to - from;
    let turn = way.y.atan2(way.x);
    let mut line = |middle: Vec2, length: f32, turn: f32| {
        let node = Node {
            position_type: PositionType::Absolute,
            left: px(middle.x - length * 0.5),
            top: px(middle.y - LINE * 0.5),
            width: px(length),
            height: px(LINE),
            ..default()
        };
        let turn = UiTransform::from_rotation(Rot2::radians(turn));
        p.spawn((node, turn, BackgroundColor(theme.palette.cream), Pickable::IGNORE));
    };
    if one.line {
        line(from.midpoint(to), way.length(), turn);
        for end in [from, to] {
            line(end, END, turn + std::f32::consts::FRAC_PI_2);
        }
    }
    // The paper has its middle on the line. Its size depends on the text.
    let is_flat = one.line && way.x.abs() > way.y.abs();
    let middle = from.midpoint(to) - Vec2::Y * if is_flat { ABOVE } else { 0.0 };
    let place = Node {
        position_type: PositionType::Absolute,
        left: px(middle.x - 100.0),
        top: px(middle.y - 20.0),
        width: px(200),
        height: px(40),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        ..default()
    };
    p.spawn((place, Pickable::IGNORE)).with_children(|p| {
        let paper = Node {
            padding: UiRect::axes(px(8), px(2)),
            border_radius: BorderRadius::all(px(5)),
            ..default()
        };
        let color = BackgroundColor(theme.palette.sheet);
        let ink = theme.palette.ink;
        let text = theme.text_in(TextStyle::Small, Weight::Bold, ink, one.text.clone());
        p.spawn((paper, color, Pickable::IGNORE)).with_child((text, Pickable::IGNORE));
    });
}
