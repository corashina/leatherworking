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
pub mod amount;
mod combo;
pub mod cover;
mod customer;
pub mod enter;
mod focus;
pub mod follow;
pub mod goals;
pub mod guide;
pub mod lively;
mod measure;
pub mod nav;
pub mod reveal;
pub mod rush;
pub mod screen;
pub mod screens;
pub mod scroll;
pub mod settings;
pub mod skin;
pub mod theme;
pub mod units;
pub mod view;
pub mod widgets;

use bevy::input_focus::tab_navigation::TabNavigationPlugin;
use bevy::picking::hover::HoverMap;
use bevy::prelude::*;
use bevy::window::PrimaryWindow;

pub use action::UiAction;
pub use combo::with_spaces;
pub use cover::Cover;
pub use nav::Do;
pub use reveal::{Reveal, RevealCue};
pub use screen::{Panel, Place, Screens};
pub use screens::ScreenRoot;
pub use settings::Settings;
pub use skin::Skin;
pub use theme::{TextStyle, Theme};
pub use units::Units;

/// True when the mouse is on a sheet or a button. The bench must ignore the mouse then.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MouseOnUi(pub bool);

/// The part of the window that no screen covers, on the bench. In logical pixels of the window, the
/// same as `Window::size`. A camera shows the work here.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct FreeSpace(pub Rect);

/// The size of the window in the pixels of the screens. `Theme` sizes use these pixels.
#[derive(Resource, Clone, Copy, Debug, PartialEq)]
pub struct Canvas(pub Vec2);

impl Default for Canvas {
    fn default() -> Self {
        Self(theme::DESIGN_SIZE)
    }
}

/// The screens are built in this set, in `Update`.
#[derive(SystemSet, Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub struct GameUiSet;

pub struct GameUiPlugin;

impl Plugin for GameUiPlugin {
    fn build(&self, app: &mut App) {
        if !app.is_plugin_added::<TabNavigationPlugin>() {
            app.add_plugins(TabNavigationPlugin);
        }
        let theme = Theme::leather_and_brass(&mut app.world_mut().resource_mut::<Assets<Font>>());
        app.insert_resource(theme)
            .init_resource::<Screens>()
            .init_resource::<Settings>()
            .init_resource::<MouseOnUi>()
            .init_resource::<FreeSpace>()
            .init_resource::<Canvas>()
            .init_resource::<cover::Cover>()
            .init_resource::<screens::ShownStep>()
            .init_resource::<enter::OpenFor>()
            .init_resource::<nav::Liked>()
            .init_resource::<nav::GoalsOf>()
            .init_resource::<nav::OpenPage>()
            .init_resource::<nav::OpenOrder>()
            .init_resource::<nav::ShopPage>()
            .init_resource::<nav::LeatherList>()
            .init_resource::<nav::ModelView>()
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
            .init_resource::<amount::PlanView>()
            .init_resource::<amount::SheetPick>()
            .init_resource::<amount::LeatherUsed>()
            .init_resource::<amount::Measures>()
            .init_resource::<rush::RushView>()
            .init_resource::<rush::RushClock>()
            .init_resource::<rush::ShownPiece>()
            .init_resource::<rush::OpenFor>()
            .init_resource::<screens::Revealed>()
            .init_resource::<goals::GoalsView>()
            .add_message::<goals::GoalReached>()
            .add_message::<goals::GoalShown>()
            .add_plugins((guide::GuidePlugin, skin::SkinPlugin, reveal::RevealPlugin))
            .add_message::<UiAction>()
            .add_observer(nav::on_activate)
            .add_systems(PreUpdate, find_mouse.after(bevy::picking::PickingSystems::Hover))
            .add_systems(
                PreUpdate,
                nav::finish_fast_clicks.after(bevy::picking::PickingSystems::Last),
            )
            // Before `Update`, the levels and the catalog are from the same save.
            .add_systems(PreUpdate, nav::choose_next_level)
            .add_systems(
                Update,
                (
                    (
                        cover::play,
                        (nav::keys, rush::start_with_keys).chain().run_if(cover::is_away),
                    )
                        .chain(),
                    (nav::close_old_notice, nav::look_at_level).chain(),
                    set_sizes,
                    reveal::run,
                    (
                        enter::count_open,
                        screens::build_screens,
                        screens::show_model_wait,
                        enter::arrive,
                    )
                        .chain(),
                    (screens::remember_step, screens::remember_reveal, rush::remember_piece),
                    (rush::move_clock, rush::show_words, rush::fade, goals::show_reached).chain(),
                    focus::keep_focus,
                    follow::find_free_space,
                    follow::place_help,
                    (
                        follow::show_next_place,
                        follow::show_sign,
                        follow::call_for_a_tool,
                        measure::show,
                    )
                        .chain(),
                    (
                        follow::show_goals.run_if(cover::is_away),
                        follow::show_score,
                        combo::show_plate,
                        combo::show_pops,
                        combo::move_pops,
                        (customer::show_lines, customer::show_card).chain(),
                        customer::show_visitor,
                        follow::place_stack,
                        follow::let_mouse_through,
                    )
                        .chain(),
                    (scroll::keep_scroll, scroll::show_scroll_bars).chain(),
                    (scroll::follow_focus, scroll::show_first).chain(),
                    widgets::move_slider_parts,
                    (widgets::paint_buttons, widgets::show_on_mouse, lively::move_buttons),
                    (widgets::paint_focus, widgets::show_hand).chain(),
                    enter::play.run_if(cover::is_away),
                    (reveal::play, reveal::count_purse, reveal::fly).chain(),
                    (skin::keep_still, skin::dress).chain(),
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
    mut canvas: ResMut<Canvas>,
) {
    rem.set_if_neq(RemSize(theme::REM_PX * f32::from(settings.text_size) / 100.0));
    if let Ok(window) = windows.single() {
        let new = theme::scale_for(window.size());
        if scale.0 != new {
            scale.0 = new;
        }
        canvas.set_if_neq(Canvas((window.size() / new).round()));
    }
}

/// Only nodes of the screens count. A mesh in the 3D scene does not.
fn find_mouse(hover: Res<HoverMap>, nodes: Query<(), With<Node>>, mut on_ui: ResMut<MouseOnUi>) {
    let on = hover.values().flat_map(|hits| hits.keys()).any(|entity| nodes.contains(*entity));
    on_ui.set_if_neq(MouseOnUi(on));
}
