//! Tells a browser test what the player sees: the buttons with their places, and the texts.
//!
//! The command `screen` writes `data-screen` one time:
//! `{"buttons": [[label, x, y, enabled], ...], "texts": [...]}`. A place is the middle of the part
//! that shows, in pixels of the page. Hidden parts and parts outside the window are not in the list.

use bevy::prelude::*;
use bevy::ui::{CalculatedClip, InteractionDisabled, UiGlobalTransform};
use bevy::ui_widgets::Button;
use bevy::window::PrimaryWindow;

type Place<'a> =
    (&'a ComputedNode, &'a UiGlobalTransform, Option<&'a CalculatedClip>, &'a InheritedVisibility);

/// The part that shows, in pixels of the screen.
fn shown((node, transform, clip, visible): Place, window: Rect) -> Option<Rect> {
    let rect = Rect::from_center_size(transform.translation, node.size());
    let clips = clip.map_or(Some(&[][..]), |clip| clip.rects())?;
    let rect = clips.iter().fold(rect.intersect(window), |rect, clip| {
        // The screens do not turn or scale their parts.
        let to_window = -clip.world_to_clip_local.translation;
        let Rect { min, max } = clip.rect;
        rect.intersect(Rect::from_corners(min + to_window, max + to_window))
    });
    (visible.get() && rect.width() > 1.0 && rect.height() > 1.0).then_some(rect)
}

/// The text for `data-screen`.
pub fn read_screen(
    window: Single<&Window, With<PrimaryWindow>>,
    buttons: Query<(Place, &AccessibleLabel, Has<InteractionDisabled>), With<Button>>,
    texts: Query<(Place, &Text)>,
) -> String {
    let all = Rect::from_corners(Vec2::ZERO, window.physical_size().as_vec2());
    let scale = window.scale_factor();
    let buttons: Vec<_> = buttons
        .iter()
        .filter_map(|(place, label, disabled)| {
            let at = shown(place, all)?.center() / scale;
            Some((label.0.to_string(), at.x.round(), at.y.round(), !disabled))
        })
        .collect();
    let texts: Vec<&str> = texts
        .iter()
        .filter_map(|(place, text)| shown(place, all).map(|_| text.0.as_str()))
        .collect();
    serde_json::json!({ "buttons": buttons, "texts": texts }).to_string()
}
