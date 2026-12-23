//! The choice of item and leather.

use super::*;
use crate::theme::Weight;
use crate::view::CannotStart;
use crate::widgets::{card, column, picture, row};

pub(super) fn build(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    p.spawn((full_screen(), BackgroundColor(theme.palette.sheet))).with_children(|p| {
        p.spawn(Node {
            flex_grow: 1.0,
            min_width: px(0),
            padding: UiRect::axes(px(48), px(32)),
            ..column(theme.gap)
        })
        .with_children(|p| {
            if !large_text(v) {
                top(p, v);
            }
            items(p, v);
            start(p, v);
        });
        p.spawn((
            Node {
                width: px(332),
                height: percent(100),
                flex_shrink: 0.0,
                border: UiRect::left(px(theme.stroke)),
                padding: UiRect::axes(px(22), px(32)),
                ..column(theme.gap * 0.5)
            },
            BorderColor::all(theme.palette.ink),
        ))
        .with_children(|p| {
            p.spawn(theme.text(TextStyle::Heading, "Leather"));
            leathers(p, v);
        });
    });
}

/// Large text needs much height. Then the top scrolls with the items.
fn large_text(v: &Views) -> bool {
    v.settings.text_size > 125
}

fn top(p: &mut ChildSpawnerCommands, v: &Views) {
    p.spawn(Node {
        justify_content: JustifyContent::SpaceBetween,
        flex_wrap: FlexWrap::Wrap,
        flex_shrink: 0.0,
        ..row(v.theme.gap)
    })
    .with_children(|p| {
        p.spawn(v.theme.text(TextStyle::Title, "Choose an item"));
        place_buttons(p, &v.theme, &v.stages, Place::Choose);
    });
}

fn items(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    scroll_column(p, theme, "items", theme.gap, |p| {
        if large_text(v) {
            top(p, v);
        }
        p.spawn(Node {
            flex_wrap: FlexWrap::Wrap,
            align_items: AlignItems::Stretch,
            ..row(theme.gap)
        })
        .with_children(|p| {
            for item in &v.catalog.items {
                let selected = v.choice.item.as_ref() == Some(&item.id);
                let node = Node { width: px(256), padding: UiRect::all(px(14)), ..column(6.0) };
                card(p, theme, &item.name, selected, node, |p| {
                    p.spawn(picture(theme, item.picture.as_ref(), percent(100), px(200)));
                    p.spawn(theme.text(TextStyle::Heading, item.name.clone()));
                    let line = match &item.locked {
                        Some(reason) => format!("Locked. {reason}"),
                        None => format!("{} min. {}", item.minutes, item.skills),
                    };
                    p.spawn(theme.soft_text(TextStyle::Body, line));
                })
                .insert(Do::SelectItem(item.id.clone()));
            }
        });
    });
}

fn leathers(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let item = v.choice.item.as_deref().and_then(|id| v.catalog.item(id));
    scroll_column(p, theme, "leathers", theme.gap * 0.75, |p| {
        // The leathers for the selected item come first.
        let suits = |id| item.is_none_or(|item| item.not_suitable.iter().all(|(no, _)| no != id));
        let (first, last): (Vec<_>, Vec<_>) =
            v.catalog.leathers.iter().partition(|leather| suits(&leather.id));
        for leather in first.into_iter().chain(last) {
            let selected = v.choice.leather.as_ref() == Some(&leather.id);
            let node =
                Node { padding: UiRect::axes(px(14), px(10)), flex_shrink: 0.0, ..column(4.0) };
            card(p, theme, &leather.name, selected, node, |p| {
                p.spawn(picture(theme, leather.picture.as_ref(), percent(100), px(96)));
                p.spawn(theme.text(TextStyle::Name, leather.name.clone()));
                let not_suitable = item.and_then(|item| {
                    item.not_suitable.iter().find(|(id, _)| *id == leather.id).map(|(_, why)| why)
                });
                let line = match (&leather.locked, not_suitable) {
                    (Some(reason), _) => format!("Locked. {reason}"),
                    (None, Some(reason)) => format!("Not for this item. {reason}"),
                    (None, None) => leather.facts.clone(),
                };
                p.spawn(theme.soft_text(TextStyle::Small, line));
            })
            .insert(Do::SelectLeather(leather.id.clone()));
        }
    });
}

/// Says what the player selected, or why the work cannot start.
fn start(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let check = v.choice.check(&v.catalog);
    let item = v.choice.item.as_deref().and_then(|id| v.catalog.item(id));
    let leather = v.choice.leather.as_deref().and_then(|id| v.catalog.leather(id));
    let title = match (item, leather) {
        (Some(item), Some(leather)) => format!("{} in {}", item.name, leather.name.to_lowercase()),
        (Some(item), None) => item.name.clone(),
        _ => "Your choice".into(),
    };
    let continues = check.is_ok() && check.as_ref().ok() == v.catalog.on_bench.as_ref();
    let line = match (&check, item) {
        _ if continues => "This item is on the bench. It is not finished.".into(),
        (Ok(_), Some(item)) => format!("{} steps. You use {} tools.", item.steps, item.tools),
        (Err(CannotStart::NoLeather), _) => "Select a leather.".into(),
        (Err(CannotStart::Reason(reason)), _) => reason.clone(),
        _ => "Select an item.".into(),
    };
    p.spawn((
        Node {
            border: UiRect::all(px(theme.stroke)),
            padding: UiRect::axes(px(24), px(18)),
            justify_content: JustifyContent::SpaceBetween,
            flex_shrink: 0.0,
            ..row(theme.gap * 1.5)
        },
        BorderColor::all(theme.palette.ink),
    ))
    .with_children(|p| {
        p.spawn(Node { flex_shrink: 1.0, ..column(4.0) }).with_children(|p| {
            p.spawn(theme.text_in(TextStyle::Name, Weight::Bold, theme.palette.ink, title));
            p.spawn(theme.soft_text(TextStyle::Body, line));
            let order = v.catalog.order.as_ref();
            if let Some((_, line)) = order.filter(|(id, _)| Some(id) == v.choice.item.as_ref()) {
                p.spawn(theme.text(TextStyle::Body, line.clone()));
            }
        });
        p.spawn(Node { flex_shrink: 0.0, ..row(10.0) }).with_children(|p| {
            // Without a shop nothing is locked, so practice is not different.
            if v.stages.shop {
                let mut practice = button(p, theme, ButtonLook::Normal, "Practice");
                practice.insert(Do::Practice);
                if v.choice.check_practice(&v.catalog).is_err() {
                    practice.insert(bevy::ui::InteractionDisabled);
                }
            }
            let label = if continues { "Continue work" } else { "Start work" };
            let mut start = button(p, theme, ButtonLook::Main, label);
            start.insert(Do::Start);
            if check.is_err() {
                start.insert(bevy::ui::InteractionDisabled);
            }
        });
    });
}
