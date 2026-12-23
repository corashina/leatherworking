//! Builds each screen again when its data changes.

mod bench;
mod choose;
mod exercises;
mod menu;
mod orders;
mod question;
mod result;
mod settings;
mod shelf;
mod shop;
mod tool_book;

use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::input_focus::tab_navigation::TabGroup;
use bevy::prelude::*;

use crate::nav::Do;
use crate::screen::{Panel, Place, Screens};
use crate::scroll::scroll_column;
use crate::settings::Settings;
use crate::theme::{TextStyle, Theme};
use crate::view::*;
use crate::widgets::{ButtonLook, button, wrapped_row};
pub(crate) use bench::place_help;
pub use result::SIDE;

/// The top of one built screen or panel.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ScreenRoot {
    Place(Place),
    Panel(Panel),
    /// The line of `Notice`. It is above all other parts.
    Notice,
}

/// Fills the window. Screens of other crates can use it, so they keep the same edges.
pub fn full_screen() -> Node {
    Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        ..default()
    }
}

/// Everything that a screen can show.
#[derive(bevy::ecs::system::SystemParam)]
pub(crate) struct Views<'w> {
    pub theme: Res<'w, Theme>,
    pub screens: Res<'w, Screens>,
    pub settings: Res<'w, Settings>,
    pub stages: Res<'w, Stages>,
    pub catalog: Res<'w, Catalog>,
    pub choice: Res<'w, Choice>,
    pub step: Res<'w, StepView>,
    pub help: Res<'w, HelpView>,
    pub book: Res<'w, ToolBook>,
    pub open_page: Res<'w, crate::nav::OpenPage>,
    pub result: Res<'w, ResultView>,
    pub shelf: Res<'w, Shelf>,
    pub shop: Res<'w, ShopView>,
    pub shop_page: Res<'w, crate::nav::ShopPage>,
    pub question: Res<'w, crate::nav::Question>,
    pub notice: Res<'w, Notice>,
    pub exercises: Res<'w, Exercises>,
    pub orders: Res<'w, OrdersView>,
}

impl Views<'_> {
    fn changed(&self, root: ScreenRoot) -> bool {
        if self.theme.is_changed() {
            return true;
        }
        match root {
            ScreenRoot::Place(Place::Choose) => {
                self.catalog.is_changed()
                    || self.choice.is_changed()
                    || self.stages.is_changed()
                    // Large text has a different layout.
                    || self.settings.is_changed()
            }
            // The Help button changes when help opens.
            ScreenRoot::Place(Place::Bench) => self.step.is_changed() || self.screens.is_changed(),
            ScreenRoot::Place(Place::Result) => {
                self.result.is_changed() || self.stages.is_changed()
            }
            ScreenRoot::Place(Place::Shelf) => {
                !self.stages.shelf_scene && self.shelf.is_changed() || self.stages.is_changed()
            }
            ScreenRoot::Place(Place::Shop) => {
                self.shop.is_changed()
                    || self.shop_page.is_changed()
                    || self.shelf.is_changed()
                    || self.stages.is_changed()
            }
            ScreenRoot::Place(Place::Exercises) => {
                self.exercises.is_changed() || self.stages.is_changed()
            }
            ScreenRoot::Place(Place::Orders) => {
                self.orders.is_changed() || self.stages.is_changed()
            }
            ScreenRoot::Panel(Panel::Question) => self.question.is_changed(),
            ScreenRoot::Notice => self.notice.is_changed(),
            ScreenRoot::Panel(Panel::Help) => self.help.is_changed(),
            ScreenRoot::Panel(Panel::ToolBook) => {
                self.book.is_changed() || self.open_page.is_changed()
            }
            // The sliders keep their own value while the player moves them.
            ScreenRoot::Panel(Panel::Settings) => {
                self.settings.is_changed() && !self.settings.is_added()
            }
            _ => false,
        }
    }
}

pub(crate) fn build_screens(mut commands: Commands, v: Views, roots: Query<(Entity, &ScreenRoot)>) {
    let wanted: Vec<ScreenRoot> = std::iter::once(ScreenRoot::Place(v.screens.place()))
        .chain(v.screens.panels().iter().map(|p| ScreenRoot::Panel(*p)))
        .chain(v.notice.0.is_some().then_some(ScreenRoot::Notice))
        .collect();
    let mut kept = Vec::new();
    for (entity, root) in &roots {
        if wanted.contains(root) && !v.changed(*root) {
            kept.push(*root);
        } else {
            commands.entity(entity).despawn();
        }
    }
    if kept.len() == wanted.len() {
        return;
    }
    for (level, root) in wanted.iter().enumerate().filter(|(_, r)| !kept.contains(r)) {
        let modal = matches!(root, ScreenRoot::Panel(p) if *p != Panel::Help);
        let mut entity = commands.spawn((
            *root,
            full_screen(),
            GlobalZIndex(level as i32),
            TabGroup { order: level as i32, modal },
            // Only the parts of a screen stop the mouse, so the bench below still gets it.
            Pickable::IGNORE,
        ));
        if modal {
            entity.insert((BackgroundColor(v.theme.palette.shade), Pickable::default()));
        }
        entity.with_children(|p| match root {
            ScreenRoot::Place(Place::Choose) => choose::build(p, &v),
            ScreenRoot::Place(Place::Bench) => bench::build(p, &v),
            ScreenRoot::Place(Place::Result) => result::build(p, &v),
            ScreenRoot::Place(Place::Shelf) if v.stages.shelf_scene => {}
            ScreenRoot::Place(Place::Shelf) => shelf::build(p, &v),
            ScreenRoot::Place(Place::Shop) => shop::build(p, &v),
            ScreenRoot::Place(Place::Exercises) => exercises::build(p, &v),
            ScreenRoot::Place(Place::Orders) => orders::build(p, &v),
            // A different crate builds this. It finds the root with `ScreenRoot`.
            ScreenRoot::Place(Place::Character | Place::Photo) => {}
            ScreenRoot::Panel(Panel::Question) => question::build(p, &v),
            ScreenRoot::Notice => question::build_notice(p, &v),
            ScreenRoot::Panel(Panel::Help) => bench::build_help(p, &v),
            ScreenRoot::Panel(Panel::ToolBook) => tool_book::build(p, &v),
            ScreenRoot::Panel(Panel::Menu) => menu::build(p, &v),
            ScreenRoot::Panel(Panel::Settings) => settings::build(p, &v),
        });
    }
}

/// A sheet in the middle of the window, for a panel.
fn sheet(theme: &Theme, width: f32, height: Val) -> impl Bundle + use<> {
    (
        Node {
            width: px(width),
            max_width: percent(94),
            height,
            max_height: percent(94),
            margin: UiRect::all(auto()),
            padding: UiRect::all(px(theme.gap * 2.0)),
            flex_direction: FlexDirection::Column,
            row_gap: px(theme.gap),
            border_radius: BorderRadius::all(px(theme.radius)),
            ..default()
        },
        BackgroundColor(theme.palette.sheet),
    )
}

/// A title with a Close button.
fn panel_top(p: &mut ChildSpawnerCommands, v: &Views, title: &str, panel: Panel) {
    p.spawn(Node {
        justify_content: JustifyContent::SpaceBetween,
        align_items: AlignItems::Center,
        flex_shrink: 0.0,
        ..default()
    })
    .with_children(|p| {
        p.spawn(v.theme.text(TextStyle::Title, title));
        p.spawn(Node { flex_shrink: 0.0, ..default() }).with_children(|p| {
            button(p, &v.theme, ButtonLook::Normal, "Close").insert(Do::Close(panel));
        });
    });
}

/// The buttons that go to the other full screens. Each full screen shows them at the top.
pub fn place_buttons(p: &mut ChildSpawnerCommands, theme: &Theme, stages: &Stages, here: Place) {
    let places = [
        ("Make", Place::Choose, true),
        ("Exercises", Place::Exercises, true),
        ("Shelf", Place::Shelf, true),
        ("Shop", Place::Shop, stages.shop),
        ("Character", Place::Character, stages.character),
        ("Orders", Place::Orders, stages.shop),
    ];
    p.spawn(wrapped_row(theme.gap * 0.5)).with_children(|p| {
        for (name, place, exists) in places {
            if exists && place != here {
                button(p, theme, ButtonLook::Normal, name).insert(Do::Go(place));
            }
        }
        button(p, theme, ButtonLook::Normal, "Tool book").insert(Do::Open(Panel::ToolBook));
        button(p, theme, ButtonLook::Normal, "Settings").insert(Do::Open(Panel::Settings));
    });
}
