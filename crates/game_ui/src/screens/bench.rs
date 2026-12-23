//! The bench screen: the name of the step, the tool and the Help button. Also the help panel.

use super::*;
use crate::action::{DesignChange, UiAction};
use crate::view::{ColorChoice, DesignChoice};
use crate::widgets::{
    FocusKey, card, color_choice, column, list_choice, picture, row, wrapped_row,
};

/// The distance between the sheets and the edge of the window.
const EDGE: f32 = 24.0;
/// The distance between the help and the bar at the bottom.
const GAP: f32 = 16.0;

#[derive(Component)]
pub(crate) struct BenchBar;

#[derive(Component)]
pub(crate) struct HelpPlace;

pub(super) fn build(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let step = &v.step;
    p.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(EDGE),
            top: px(EDGE),
            min_width: px(300),
            max_width: px(480),
            padding: UiRect::axes(px(26), px(20)),
            ..column(6.0)
        },
        BackgroundColor(theme.palette.sheet),
    ))
    .with_children(|p| {
        p.spawn(theme.text(TextStyle::Title, step.name.clone()));
        if !step.tool.is_empty() {
            p.spawn(theme.soft_text(TextStyle::Body, step.tool.clone()));
        }
        if !step.task.is_empty() {
            p.spawn(theme.text(TextStyle::Body, step.task.clone()));
        }
        if let Some(note) = &step.note {
            p.spawn(theme.text(TextStyle::Body, note.clone()));
        }
        if let Some(letters) = &step.letters {
            p.spawn(Node { margin: UiRect::top(px(6)), ..row(14.0) }).with_children(|p| {
                p.spawn(theme.text(TextStyle::Body, format!("Your letters: {letters}")));
                button(p, theme, ButtonLook::Normal, "Change").insert(Do::Open(Panel::Settings));
            });
        }
        if !step.colors.colors.is_empty() {
            colors(p, theme, &step.colors);
        }
        if !step.designs.designs.is_empty() {
            designs(p, theme, &step.designs);
        }
    });
    p.spawn((
        BenchBar,
        Node {
            position_type: PositionType::Absolute,
            left: px(EDGE),
            right: px(EDGE),
            bottom: px(EDGE),
            min_height: px(68),
            padding: UiRect { left: px(26), right: px(12), top: px(10), bottom: px(10) },
            justify_content: JustifyContent::SpaceBetween,
            ..row(theme.gap * 1.5)
        },
        BackgroundColor(theme.palette.sheet),
    ))
    .with_children(|p| {
        p.spawn(Node { flex_grow: 1.0, max_width: px(600), ..column(6.0) }).with_children(|p| {
            ruler(p, theme, step);
            let place = match step.group() {
                Some((group, number)) => {
                    format!("{}, step {number} of {}", group.name, group.count)
                }
                None => format!("Step {} of {}", step.number, step.count),
            };
            let place = format!("{place}. {}, {}", step.item, step.leather);
            p.spawn(theme.soft_text(TextStyle::Small, place));
        });
        p.spawn(Node { flex_shrink: 0.0, ..row(10.0) }).with_children(|p| {
            let normal = ButtonLook::Normal;
            if step.can_go_back {
                button(p, theme, normal, "Go back").insert(Do::Send(UiAction::StepBack));
            }
            if step.can_skip {
                button(p, theme, normal, "Skip").insert(Do::Send(UiAction::SkipStep));
            }
            if step.can_finish_row {
                button(p, theme, normal, "Finish row").insert(Do::Send(UiAction::FinishRow));
            }
            if step.can_go_next {
                button(p, theme, ButtonLook::Main, "Next step")
                    .insert(Do::Send(UiAction::NextStep));
            }
            let help = if v.screens.is_open(Panel::Help) { "Close help" } else { "Help" };
            button(p, theme, ButtonLook::Main, help)
                .insert((Do::Toggle(Panel::Help), FocusKey("Help".into())));
            button(p, theme, normal, "Tool book").insert(Do::Open(Panel::ToolBook));
            button(p, theme, normal, "Menu").insert(Do::Open(Panel::Menu));
        });
    });
}

/// The colours, with the name of the current one.
fn colors(p: &mut ChildSpawnerCommands, theme: &Theme, choice: &ColorChoice) {
    let current = choice.colors.iter().find(|c| c.id == choice.selected);
    let name = current.map_or("", |c| c.name.as_str()).to_lowercase();
    p.spawn(Node { margin: UiRect::top(px(8)), ..column(8.0) }).with_children(|p| {
        p.spawn(theme.soft_text(TextStyle::Body, format!("{}: {name}", choice.title)));
        p.spawn(wrapped_row(8.0)).with_children(|p| {
            for swatch in &choice.colors {
                let current = swatch.id == choice.selected;
                let key = &choice.title;
                match swatch.color {
                    Some([r, g, b]) => {
                        let color = Color::srgb_u8(r, g, b);
                        color_choice(p, theme, key, &swatch.name, color, current)
                    }
                    None => list_choice(p, theme, key, &swatch.name, current),
                }
                .insert(Do::Send(UiAction::SelectColor(swatch.id.clone())));
            }
        });
    });
}

/// The pictures of the designs, with the name of the current one and its buttons.
fn designs(p: &mut ChildSpawnerCommands, theme: &Theme, choice: &DesignChoice) {
    let current = choice.designs.iter().find(|d| Some(&d.id) == choice.selected.as_ref());
    let name = current.map_or("no design yet".into(), |d| d.name.to_lowercase());
    p.spawn(Node { margin: UiRect::top(px(8)), ..column(8.0) }).with_children(|p| {
        p.spawn(theme.soft_text(TextStyle::Body, format!("Design: {name}")));
        p.spawn(wrapped_row(8.0)).with_children(|p| {
            for design in &choice.designs {
                let node = Node { padding: UiRect::all(px(4)), flex_shrink: 0.0, ..default() };
                let is_current = Some(&design.id) == choice.selected.as_ref();
                card(p, theme, &design.name, is_current, node, |p| {
                    p.spawn(picture(theme, design.picture.as_ref(), px(80), px(60)));
                })
                .insert((
                    FocusKey(format!("Design {}", design.name)),
                    Do::Send(UiAction::SelectDesign(design.id.clone())),
                ));
            }
        });
        p.spawn(wrapped_row(8.0)).with_children(|p| {
            use DesignChange::*;
            for (can, label, change) in [
                (choice.can_be_smaller, "Smaller", Smaller),
                (choice.can_be_larger, "Larger", Larger),
                (choice.can_turn, "Turn left", TurnLeft),
                (choice.can_turn, "Turn right", TurnRight),
            ] {
                if can {
                    button(p, theme, ButtonLook::Normal, label)
                        .insert(Do::Send(UiAction::ChangeDesign(change)));
                }
            }
        });
    });
}

/// A ruler with a long mark at each step or group of steps. The red part is complete.
fn ruler(p: &mut ChildSpawnerCommands, theme: &Theme, step: &StepView) {
    let count = step.count.max(1);
    let marks = step.marks();
    // A ruler with few long marks has space for small ones.
    let small = if step.groups.is_empty() && count <= 20 { 5 } else { 1 };
    p.spawn(Node { width: percent(100), height: px(18), ..default() }).with_children(|p| {
        for i in 0..=count * small {
            let long = i % small == 0 && marks.contains(&(i / small));
            p.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    left: percent(100.0 * i as f32 / (count * small) as f32),
                    width: px(if long { 1.6 } else { 1.0 }),
                    height: px(if long { 16 } else { 8 }),
                    ..default()
                },
                BackgroundColor(theme.palette.ink),
            ));
        }
        let part = f32::from(step.tenths.min(10)) / 10.0;
        let done = (step.number.saturating_sub(1) as f32 + part).min(count as f32);
        p.spawn((
            Node {
                position_type: PositionType::Absolute,
                width: percent(100.0 * done / count as f32),
                height: px(5),
                ..default()
            },
            BackgroundColor(theme.palette.mark),
        ));
    });
}

pub(super) fn build_help(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    p.spawn((
        HelpPlace,
        Node {
            position_type: PositionType::Absolute,
            right: px(EDGE),
            top: px(EDGE),
            bottom: px(EDGE + 68.0 + GAP),
            width: px(350),
            ..column(0.0)
        },
        Pickable::IGNORE,
    ))
    .with_children(|p| {
        p.spawn((
            Node { max_height: percent(100), padding: UiRect::axes(px(28), px(22)), ..column(0.0) },
            BackgroundColor(theme.palette.sheet),
        ))
        .with_children(|p| {
            let key = format!("help {}", v.step.number);
            scroll_column(p, theme, &key, theme.gap, |p| {
                if v.help.movement.is_some() {
                    p.spawn(picture(theme, v.help.movement.as_ref(), percent(100), px(190)));
                }
                for (title, text) in [
                    ("What to do", &v.help.what),
                    ("Why it matters", &v.help.why),
                    ("A usual mistake", &v.help.mistake),
                ] {
                    if text.is_empty() {
                        continue;
                    }
                    p.spawn(Node { flex_shrink: 0.0, ..column(4.0) }).with_children(|p| {
                        p.spawn(theme.text(TextStyle::Name, title));
                        p.spawn(theme.text(TextStyle::Body, text.clone()));
                    });
                }
            });
        });
    });
}

/// Large text makes the bar higher. The help stays above it.
pub(crate) fn place_help(
    bars: Query<&ComputedNode, With<BenchBar>>,
    mut help: Query<&mut Node, With<HelpPlace>>,
) {
    let (Ok(bar), Ok(mut help)) = (bars.single(), help.single_mut()) else { return };
    let height = bar.size().y * bar.inverse_scale_factor;
    let bottom = px(EDGE + height + GAP);
    // A new bar has no height before the layout.
    if height > 0.0 && help.bottom != bottom {
        help.bottom = bottom;
    }
}
