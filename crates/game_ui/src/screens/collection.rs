//! What the player collects: one swatch of each leather, and looks for the tools.

use super::*;
use crate::action::UiAction;
use crate::guide::{FinishView, SwatchSet};
use crate::widgets::card;

/// Opens the collection. The number on it grows.
pub fn open_button(p: &mut ChildSpawnerCommands, v: &Views) {
    let (have, all) = v.collection.count();
    if all > 0 {
        let name = format!("Collection {have} of {all}");
        button(p, &v.theme, ButtonLook::Normal, &name)
            .insert((Do::Open(Panel::Collection), FocusKey("Collection".into())));
    }
}

pub(super) fn build(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let view = &v.collection;
    panel(p, v, "Collection", Panel::Collection, (1080.0, percent(92)), |p| {
        scroll_column(p, theme, "collection", 16.0, |p| {
            let text = "Make an item in a new leather to get its swatch. \
                        A full set gives a new look for your tools.";
            p.spawn(theme.text(TextStyle::Body, text));
            p.spawn(Node { flex_shrink: 0.0, row_gap: px(14), ..wrapped_row(26.0) })
                .with_children(|p| view.sets.iter().for_each(|set| swatches(p, theme, set)));
            p.spawn(theme.text(TextStyle::Heading, "Looks for your tools"));
            p.spawn(Node { flex_shrink: 0.0, ..wrapped_row(12.0) }).with_children(|p| {
                for finish in &view.finishes {
                    self::finish(p, theme, finish);
                }
            });
        });
    });
}

fn swatches(p: &mut ChildSpawnerCommands, theme: &Theme, set: &SwatchSet) {
    const SIZE: f32 = 66.0;
    let done = set.swatches.iter().filter(|swatch| swatch.owned).count();
    let all = set.swatches.len();
    p.spawn(Node { width: px(472), flex_shrink: 0.0, ..column(5.0) }).with_children(|p| {
        let reward = if done == all {
            format!("You have the look {}.", set.reward)
        } else {
            format!("{done} of {all}. Reward: {}", set.reward)
        };
        p.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..row(10.0) }).with_children(
            |p| {
                p.spawn(theme.text(TextStyle::Name, set.name.clone()));
                p.spawn(theme.soft_text(TextStyle::Small, reward));
            },
        );
        p.spawn(Node { align_items: AlignItems::FlexStart, ..row(8.0) }).with_children(|p| {
            for swatch in &set.swatches {
                let node = Node { width: px(72), align_items: AlignItems::Center, ..column(2.0) };
                p.spawn(node).with_children(|p| {
                    let node = Node {
                        width: px(SIZE),
                        height: px(SIZE),
                        border_radius: BorderRadius::all(px(12)),
                        ..default()
                    };
                    match swatch.picture.as_ref().filter(|_| swatch.owned) {
                        Some(picture) => {
                            let image = ImageNode::new(picture.clone())
                                .with_rect(super::result::LEATHER_MIDDLE);
                            p.spawn((node, image, shadow(3.0), Pickable::IGNORE));
                        }
                        None if swatch.owned => {
                            p.spawn((node, Skin::sewn(Hide::Tan, 5), shadow(3.0)));
                        }
                        None => _ = p.spawn((node, Skin::Socket { on: Ground::Paper })),
                    }
                    let layout = TextLayout { justify: Justify::Center, ..default() };
                    let name = swatch.name.clone();
                    let text = if swatch.owned {
                        theme.text(TextStyle::Small, name)
                    } else {
                        theme.soft_text(TextStyle::Small, name)
                    };
                    p.spawn((text, layout));
                });
            }
        });
    });
}

fn finish(p: &mut ChildSpawnerCommands, theme: &Theme, finish: &FinishView) {
    let node = Node {
        width: px(236),
        min_height: px(96),
        padding: UiRect::all(px(10)),
        flex_shrink: 0.0,
        ..row(12.0)
    };
    let content = |p: &mut ChildSpawnerCommands| {
        small_tool(p, finish, 70.0);
        p.spawn(Node { flex_shrink: 1.0, ..column(1.0) }).with_children(|p| {
            p.spawn(theme.text(TextStyle::Name, finish.name.clone()));
            let line = match (finish.owned, finish.chosen) {
                (true, true) => "In use".into(),
                (true, false) => "Click to use it".into(),
                (false, _) => finish.how.clone(),
            };
            p.spawn(theme.soft_text(TextStyle::Small, line));
        });
    };
    if finish.owned {
        // A second click gives the tools their own look again.
        let id = Some(finish.id.clone()).filter(|_| !finish.chosen);
        card(p, theme, &finish.name, finish.chosen, node, content)
            .insert(Do::Send(UiAction::UseFinish(id)));
    } else {
        let node = Node { border_radius: BorderRadius::all(px(theme.radius)), ..node };
        p.spawn((node, Skin::Socket { on: Ground::Paper })).with_children(content);
    }
}

/// A chisel in the two colours of the finish. A finish that the player does not have is dark.
pub(crate) fn small_tool(p: &mut ChildSpawnerCommands, finish: &FinishView, size: f32) {
    let color = |color: Color, light: f32| {
        let c = color.to_linear();
        let light = if finish.owned { light } else { light * 0.16 };
        let part = |value: f32| (value * light).min(1.0);
        Color::linear_rgb(part(c.red), part(c.green), part(c.blue))
    };
    let node = Node { width: px(size), height: px(size), flex_shrink: 0.0, ..default() };
    let turn = UiTransform::from_rotation(Rot2::degrees(38.0));
    p.spawn((node, turn, Pickable::IGNORE)).with_children(|p| {
        let mut part = |width: f32, top: f32, height: f32, corners: BorderRadius, base: Color| {
            let node = Node {
                position_type: PositionType::Absolute,
                left: px(size * (0.5 - width * 0.5)),
                top: px(size * top),
                width: px(size * width),
                height: px(size * height),
                border_radius: corners,
                ..default()
            };
            p.spawn((node, BackgroundColor(color(base, 0.8)), Pickable::IGNORE)).with_children(
                |p| {
                    // Light from the left, as on a round bar.
                    for (left, width, light) in [(20.0, 22.0, 1.7), (72.0, 26.0, 0.42)] {
                        let node = Node {
                            position_type: PositionType::Absolute,
                            left: percent(left),
                            width: percent(width),
                            top: percent(9),
                            bottom: percent(9),
                            border_radius: corners,
                            ..default()
                        };
                        let color = BackgroundColor(color(base, light));
                        p.spawn((node, color, Pickable::IGNORE));
                    }
                },
            );
        };
        let all = |r: f32| BorderRadius::all(px(size * r));
        part(0.26, -0.02, 0.48, all(0.09), finish.handle);
        part(0.30, 0.42, 0.07, all(0.02), finish.metal);
        part(0.13, 0.48, 0.30, all(0.0), finish.metal);
        part(0.30, 0.74, 0.26, BorderRadius::top(px(size * 0.07)), finish.metal);
    });
}
