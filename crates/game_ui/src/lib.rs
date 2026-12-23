//! Screens and menus. This crate also owns the shared look of all screens.
//!
//! How to use it:
//! 1. Add `GameUiPlugin`. It needs `DefaultPlugins` and one camera.
//! 2. Fill the resources in `view`, such as `Catalog` and `StepView`. The screen follows each change.
//! 3. Read the message `UiAction` and do what it says.
//! 4. Let the tools move only when `Screens::bench_is_active()` is true and the mouse is not on
//!    a sheet. Use `MouseOnUi` for this.
//! 5. Go to the result with `Screens::go(Place::Result)` when the item is finished.
//!
//! How to make a screen in a different crate, such as the character:
//! 1. Set its field in `Stages` to true. Then the button that opens it appears.
//! 2. Find the new entity with `ScreenRoot::Place(Place::Character)` and add children to it.
//! 3. Use `Theme` for each colour and text, and `widgets` for each control.
//!    Add `Do` to a button, or observe `Activate`.
//!    `screens::place_buttons` goes to the other screens. `scroll::scroll_column` scrolls.
//! 4. `examples/preview.rs` has an example: `show_controls`.
//!
//! This crate does not read the records of `leather_core`.

pub mod action;
mod focus;
pub mod nav;
pub mod screen;
pub mod screens;
pub mod scroll;
pub mod settings;
pub mod theme;
pub mod view;
pub mod widgets;

use bevy::input_focus::tab_navigation::TabNavigationPlugin;
use bevy::picking::hover::HoverMap;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

pub use action::UiAction;
pub use nav::Do;
pub use screen::{Panel, Place, Screens};
pub use screens::ScreenRoot;
pub use settings::Settings;
pub use theme::{TextStyle, Theme};

/// True when the mouse is on a sheet or a button. The bench must ignore the mouse then.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MouseOnUi(pub bool);

/// The sheets and buttons that take the mouse, in pixels of the window. The bench keeps the work out
/// of them.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct UiCovers(pub Vec<Rect>);

/// The screens are built in this set, in `Update`.
#[derive(SystemSet, Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub struct GameUiSet;

pub struct GameUiPlugin;

impl Plugin for GameUiPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<TabNavigationPlugin>() {
            app.add_plugins(TabNavigationPlugin);
        }
        let theme = Theme::pattern_paper(&mut app.world_mut().resource_mut::<Assets<Font>>());
        app.insert_resource(theme)
            .init_resource::<Screens>()
            .init_resource::<Settings>()
            .init_resource::<MouseOnUi>()
            .init_resource::<UiCovers>()
            .init_resource::<nav::OpenPage>()
            .init_resource::<nav::ShopPage>()
            .init_resource::<nav::Question>()
            .init_resource::<view::ShopView>()
            .init_resource::<view::Notice>()
            .init_resource::<view::Stages>()
            .init_resource::<view::Catalog>()
            .init_resource::<view::Choice>()
            .init_resource::<view::StepView>()
            .init_resource::<view::HelpView>()
            .init_resource::<view::ToolBook>()
            .init_resource::<view::ResultView>()
            .init_resource::<view::Shelf>()
            .init_resource::<view::Exercises>()
            .init_resource::<view::OrdersView>()
            .add_message::<UiAction>()
            .add_observer(nav::on_activate)
            .add_systems(PreUpdate, find_mouse.after(bevy::picking::PickingSystems::Hover))
            .add_systems(PostUpdate, find_covers.after(bevy::ui::UiSystems::Layout))
            .add_systems(
                Update,
                (
                    nav::keys,
                    set_sizes,
                    screens::build_screens,
                    focus::keep_focus,
                    screens::place_help,
                    scroll::keep_scroll,
                    scroll::show_scroll_bars,
                    scroll::follow_focus,
                    widgets::move_slider_parts,
                    widgets::paint_buttons,
                    widgets::paint_focus,
                )
                    .chain()
                    .in_set(GameUiSet),
            );
    }
}

fn set_sizes(
    settings: Res<Settings>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut rem: ResMut<RemSize>,
    mut scale: ResMut<UiScale>,
) {
    rem.set_if_neq(RemSize(theme::REM_PX * f32::from(settings.text_size) / 100.0));
    if let Ok(window) = windows.single() {
        let new = theme::scale_for(window.size());
        if scale.0 != new {
            scale.0 = new;
        }
    }
}

/// Only nodes of the screens count. A mesh in the 3D scene does not.
fn find_mouse(hover: Res<HoverMap>, nodes: Query<(), With<Node>>, mut on_ui: ResMut<MouseOnUi>) {
    let on = hover.values().flat_map(|hits| hits.keys()).any(|entity| nodes.contains(*entity));
    on_ui.set_if_neq(MouseOnUi(on));
}

type Sheet<'a> = (&'a ComputedNode, &'a UiGlobalTransform, &'a InheritedVisibility);

/// A node that ignores the mouse can contain sheets. The parts of a sheet are not necessary.
fn find_covers(
    roots: Query<Entity, (With<Node>, Without<ChildOf>)>,
    nodes: Query<(Sheet, Option<&Pickable>, Option<&Children>)>,
    windows: Query<&Window, With<PrimaryWindow>>,
    mut covers: ResMut<UiCovers>,
) {
    let scale = windows.single().map_or(1.0, |window| window.scale_factor());
    let mut found = Vec::new();
    let mut left: Vec<Entity> = roots.iter().collect();
    while let Some(entity) = left.pop() {
        let Ok(((node, place, visible), pickable, children)) = nodes.get(entity) else { continue };
        if !visible.get() {
            continue;
        }
        if pickable.is_some_and(|p| !p.should_block_lower && !p.is_hoverable) {
            left.extend(children.into_iter().flatten());
        } else if node.size().min_element() > 0.0 {
            found.push(Rect::from_center_size(place.translation / scale, node.size() / scale));
        }
    }
    covers.set_if_neq(UiCovers(found));
}
