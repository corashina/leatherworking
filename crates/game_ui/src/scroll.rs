//! A column that scrolls when its content is too high for the window.

use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::input_focus::{InputFocus, InputFocusVisible};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;
use bevy::ui_widgets::{ControlOrientation, ScrollArea, ScrollIntoView, Scrollbar, ScrollbarThumb};

use crate::theme::{BLACK, Theme};

/// The space for the line around a control with the focus. Without it, the column cuts the line.
const FOCUS_SPACE: f32 = 6.0;
const BAR_WIDTH: f32 = 7.0;

/// The column keeps its place when a screen is built again. Each column has a different key.
#[derive(Component, Clone, Debug, PartialEq, Eq, Hash)]
pub struct ScrollKey(pub String);

/// Fills the free height of its parent, which must be a column or a row with a known height.
/// Leave 16 px free on the right for the scroll bar.
pub fn scroll_column(
    parent: &mut ChildSpawnerCommands,
    theme: &Theme,
    key: &str,
    gap: f32,
    content: impl FnOnce(&mut ChildSpawnerCommands),
) {
    parent
        .spawn(Node {
            flex_direction: FlexDirection::Column,
            flex_grow: 1.0,
            min_height: px(0),
            min_width: px(0),
            // The content stays in line with the parts above and below the column.
            margin: UiRect::horizontal(px(-FOCUS_SPACE)),
            ..default()
        })
        .with_children(|p| {
            let area = p
                .spawn((
                    Node {
                        flex_direction: FlexDirection::Column,
                        row_gap: px(gap),
                        overflow: Overflow::scroll_y(),
                        flex_grow: 1.0,
                        min_height: px(0),
                        padding: UiRect::all(px(FOCUS_SPACE)),
                        ..default()
                    },
                    ScrollArea,
                    ScrollKey(key.into()),
                ))
                .with_children(content)
                .id();
            p.spawn((
                Node {
                    position_type: PositionType::Absolute,
                    top: px(FOCUS_SPACE),
                    bottom: px(FOCUS_SPACE),
                    right: px(-BAR_WIDTH - 5.0),
                    width: px(BAR_WIDTH),
                    ..default()
                },
                BackgroundColor(BLACK.with_alpha(0.12)),
                Scrollbar::new(area, ControlOrientation::Vertical, 30.0),
                Visibility::Hidden,
            ))
            .with_child((
                ScrollbarThumb { border_radius: BorderRadius::MAX, ..default() },
                BackgroundColor(theme.palette.line.with_alpha(0.75)),
            ));
        });
}

/// When its column opens for the first time, the column scrolls to this control.
#[derive(Component)]
pub(crate) struct ShowFirst;

/// The columns that are open for the first time wait here for their layout.
pub(crate) fn show_first(
    mut commands: Commands,
    new: Query<Entity, With<ShowFirst>>,
    parents: Query<&ChildOf>,
    keys: Query<&ScrollKey>,
    sizes: Query<&ComputedNode>,
    mut shown: Local<Vec<ScrollKey>>,
) {
    for entity in &new {
        if sizes.get(entity).is_ok_and(|node| node.size().y <= 0.0) {
            continue;
        }
        commands.entity(entity).remove::<ShowFirst>();
        let key = parents.iter_ancestors(entity).find_map(|parent| keys.get(parent).ok());
        if let Some(key) = key.filter(|key| !shown.contains(key)) {
            shown.push(key.clone());
            commands.trigger(ScrollIntoView { entity });
        }
    }
}

pub(crate) fn keep_scroll(
    mut areas: Query<(Ref<ScrollKey>, &mut ScrollPosition)>,
    mut places: Local<HashMap<ScrollKey, Vec2>>,
) {
    for (key, mut position) in &mut areas {
        if key.is_added() {
            position.0 = places.get(&*key).copied().unwrap_or_default();
        } else {
            places.insert(ScrollKey(key.0.clone()), position.0);
        }
    }
}

/// The bar shows only when a part of the content is outside the column.
pub(crate) fn show_scroll_bars(
    mut bars: Query<(&Scrollbar, &mut Visibility)>,
    areas: Query<&ComputedNode, With<ScrollArea>>,
) {
    for (bar, mut visibility) in &mut bars {
        let Ok(area) = areas.get(bar.target) else { continue };
        let scrolls = area.content_size().y > area.size().y + 1.0;
        let wanted = if scrolls { Visibility::Inherited } else { Visibility::Hidden };
        visibility.set_if_neq(wanted);
    }
}

/// Shows the control that gets the focus from the keyboard.
/// It waits one frame, because a new control has no position before the layout.
pub(crate) fn follow_focus(
    mut commands: Commands,
    focus: Res<InputFocus>,
    visible: Res<InputFocusVisible>,
    mut seen: Local<Option<Entity>>,
    mut done: Local<Option<Entity>>,
) {
    let now = focus.get().filter(|_| visible.0);
    if now == *seen && now != *done {
        if let Some(entity) = now {
            commands.trigger(ScrollIntoView { entity });
        }
        *done = now;
    }
    *seen = now;
}
