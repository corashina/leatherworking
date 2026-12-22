//! Keeps the keyboard focus on a control that the player can use.

use bevy::input_focus::{FocusCause, InputFocus, InputFocusVisible};
use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use crate::screen::{Panel, Screens};
use crate::screens::ScreenRoot;
use crate::widgets::FocusKey;

/// Screens are built again when their data changes, so the control with the focus can disappear.
/// This finds the new control with the same key. When a panel opens, its first control gets
/// the focus. When it closes, the focus goes back to the control that opened it.
/// A player who uses only the mouse gets no focus.
#[allow(clippy::too_many_arguments)]
pub(crate) fn keep_focus(
    screens: Res<Screens>,
    roots: Query<(Entity, &ScreenRoot)>,
    parents: Query<&ChildOf>,
    children: Query<&Children>,
    keys: Query<&FocusKey>,
    visible: Res<InputFocusVisible>,
    mut focus: ResMut<InputFocus>,
    mut last_keys: Local<HashMap<ScreenRoot, String>>,
) {
    let place = ScreenRoot::Place(screens.place());
    let mut allowed: Vec<ScreenRoot> = match screens.blocking_panel() {
        Some(panel) => vec![ScreenRoot::Panel(panel)],
        None => vec![place, ScreenRoot::Panel(Panel::Help)],
    };
    allowed.push(ScreenRoot::Notice);
    if let Some(entity) = focus.get() {
        let root = parents.iter_ancestors(entity).find_map(|e| roots.get(e).ok());
        match (keys.get(entity), root) {
            (Ok(key), Some((_, root))) if allowed.contains(root) => {
                last_keys.insert(*root, key.0.clone());
                return;
            }
            // Not one of our controls, for example the game window.
            (Err(_), None) if parents.contains(entity) => return,
            _ => {}
        }
    }
    if !visible.0 {
        if focus.get().is_some() {
            focus.clear();
        }
        return;
    }
    let Some((root_entity, root)) = roots.iter().find(|(_, r)| **r == allowed[0]) else { return };
    let mut controls = children
        .iter_descendants_depth_first(root_entity)
        .filter_map(|e| keys.get(e).ok().map(|key| (e, key)))
        .collect::<Vec<_>>()
        .into_iter();
    let first = controls.clone().next();
    let last = last_keys.get(root).and_then(|last| controls.find(|(_, key)| key.0 == *last));
    if let Some((entity, _)) = last.or(first) {
        focus.set(entity, FocusCause::Navigated);
    }
}
