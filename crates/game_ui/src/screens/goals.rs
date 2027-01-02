//! The goals: what to do next, how near it is, and the badges.

use super::*;
use crate::combo::with_spaces;
use crate::goals::{GoalGroup, GoalView, GoalsView, STEPS, badge};
use crate::widgets::coin;

/// Opens the goals. The number on it grows.
pub(super) fn open_button(p: &mut ChildSpawnerCommands, v: &Views) {
    let (have, all) = v.goals.count();
    if all > 0 {
        let name = format!("Goals {have} of {all}");
        button(p, &v.theme, ButtonLook::Normal, &name)
            .insert((Do::Open(Panel::Goals), FocusKey("Goals".into())));
    }
}

pub(super) fn build(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    panel(p, v, "Goals", Panel::Goals, (1200.0, percent(92)), |p| {
        next_look(p, theme, &v.goals);
        if v.stages.free {
            let line = "In free mode, only Rush counts. Your badges come in the normal game.";
            p.spawn(theme.text(TextStyle::Body, line));
        }
        scroll_column(p, theme, "goals", 16.0, |p| {
            let node = Node {
                align_items: AlignItems::FlexStart,
                flex_shrink: 0.0,
                row_gap: px(22),
                ..wrapped_row(28.0)
            };
            p.spawn(node).with_children(|p| {
                for one in &v.goals.groups {
                    group(p, theme, one);
                }
            });
        });
    });
}

/// How many badges are missing for the next look of the tools.
fn next_look(p: &mut ChildSpawnerCommands, theme: &Theme, view: &GoalsView) {
    let (have, all) = view.count();
    p.spawn(Node { flex_shrink: 0.0, ..row(16.0) }).with_children(|p| match &view.look {
        Some((look, badges)) => {
            super::collection::small_tool(p, look, 54.0);
            p.spawn(column(4.0)).with_children(|p| {
                let more = match badges.saturating_sub(have) {
                    1 => "1 more badge".into(),
                    more => format!("{more} more badges"),
                };
                let line = format!("{more} for a new look of your tools: {}", look.name);
                p.spawn(theme.text(TextStyle::Name, line));
                let node = Node { width: px(360), height: px(18), ..default() };
                p.spawn((node, Skin::row(have, *badges, 30, Ground::Paper)));
            });
        }
        None => {
            let line = format!("You have {have} of {all} badges, and all looks for your tools.");
            p.spawn(theme.text(TextStyle::Name, line));
        }
    });
}

fn group(p: &mut ChildSpawnerCommands, theme: &Theme, group: &GoalGroup) {
    p.spawn(Node { width: px(344), flex_shrink: 0.0, ..column(12.0) }).with_children(|p| {
        p.spawn(theme.text(TextStyle::Heading, group.name.clone()));
        for one in &group.goals {
            goal(p, theme, one);
        }
    });
}

fn goal(p: &mut ChildSpawnerCommands, theme: &Theme, goal: &GoalView) {
    let node = Node {
        padding: UiRect::axes(px(16), px(11)),
        border_radius: BorderRadius::all(px(12)),
        ..column(6.0)
    };
    let between = || Node { justify_content: JustifyContent::SpaceBetween, ..row(10.0) };
    p.spawn((node, Skin::Socket { on: Ground::Paper })).with_children(|p| {
        p.spawn(theme.text(TextStyle::Name, goal.text.clone()));
        let is_done = goal.badges >= STEPS;
        p.spawn(between()).with_children(|p| {
            // The numbers of a large goal need the space. The bar gets what is left.
            let bar = Node {
                width: px(168),
                min_width: px(60),
                flex_shrink: 1.0,
                height: px(18),
                ..default()
            };
            let (done, all) = (goal.value.min(goal.goal) as usize, goal.goal as usize);
            p.spawn((bar, Skin::row(done, all, 14, Ground::Paper)));
            let line = if is_done {
                "Complete".into()
            } else {
                format!("{} of {}", with_spaces(goal.value), with_spaces(goal.goal))
            };
            p.spawn(theme.text(TextStyle::Small, line)).insert(TextLayout::no_wrap());
        });
        p.spawn(between()).with_children(|p| {
            p.spawn(row(7.0)).with_children(|p| {
                for number in 1..=STEPS {
                    badge(p, number, 25.0, number <= goal.badges);
                }
            });
            if !is_done && goal.coins > 0 {
                p.spawn(row(5.0)).with_children(|p| {
                    p.spawn(coin(18.0));
                    p.spawn(theme.text(TextStyle::Small, format!("+{}", goal.coins)));
                });
            }
        });
    });
}
