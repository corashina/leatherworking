//! Builds each screen again when its data changes.

mod bench;
mod choose;
mod collection;
mod exercises;
mod goals;
mod home;
mod leather;
mod menu;
mod plan;
mod question;
mod result;
mod rush;
mod settings;
mod shelf;
mod shop;
mod sold;
mod tool_book;

use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::ecs::system::EntityCommands;
use bevy::input_focus::tab_navigation::TabGroup;
use bevy::prelude::*;

use crate::enter::{Arrive, Way};
use crate::guide::{CollectionView, Cutout, Cutouts, GuideView, LevelResult, Levels, ScoreResult};
use crate::nav::Do;
use crate::reveal::{Purse, Reveal};
use crate::screen::{Panel, Place, Screens};
use crate::scroll::scroll_column;
use crate::settings::Settings;
use crate::skin::{Ground, Hide, Skin};
use crate::theme::{TextStyle, Theme, Weight};
use crate::view::*;
use crate::widgets::{
    ButtonLook, ButtonText, FocusKey, button, column, dark_panel, own_button, paper_sheet, row,
    shadow, wrapped_row,
};
pub(crate) use collection::small_tool;
pub use leather::model_space;
pub(crate) use leather::show_model_wait;
pub use result::SIDE;
pub use sold::sold_button;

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
    pub list: Res<'w, crate::nav::LeatherList>,
    pub question: Res<'w, crate::nav::Question>,
    pub notice: Res<'w, Notice>,
    pub exercises: Res<'w, Exercises>,
    pub orders: Res<'w, OrdersView>,
    pub open_order: Res<'w, crate::nav::OpenOrder>,
    pub plan: Res<'w, crate::amount::PlanView>,
    pub leather_used: Res<'w, crate::amount::LeatherUsed>,
    pub levels: Res<'w, Levels>,
    pub level_result: Res<'w, LevelResult>,
    pub score_result: Res<'w, ScoreResult>,
    pub guide: Res<'w, GuideView>,
    pub cutouts: Res<'w, Cutouts>,
    pub canvas: Res<'w, crate::Canvas>,
    pub shown_step: Res<'w, ShownStep>,
    pub collection: Res<'w, CollectionView>,
    pub goals: Res<'w, crate::goals::GoalsView>,
    pub reveal: Res<'w, Reveal>,
    pub purse: Res<'w, Purse>,
    pub revealed: Res<'w, Revealed>,
    pub rush: Res<'w, crate::rush::RushView>,
    pub rush_clock: Res<'w, crate::rush::RushClock>,
    pub shown_piece: Res<'w, crate::rush::ShownPiece>,
}

/// `true` when the result screen was built without its buttons, because the parts still came.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Revealed(bool);

pub(crate) fn remember_reveal(reveal: Res<Reveal>, mut last: ResMut<Revealed>) {
    last.set_if_neq(Revealed(reveal.is_running()));
}

/// The step that the bench screen showed last, and its item.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ShownStep(String, usize);

pub(crate) fn remember_step(
    screens: Res<Screens>,
    step: Res<StepView>,
    mut shown: ResMut<ShownStep>,
) {
    if screens.place() != Place::Bench {
        shown.set_if_neq(ShownStep::default());
    } else if shown.1 != step.number || shown.0 != step.item {
        *shown = ShownStep(step.item.clone(), step.number);
    }
}

impl Views<'_> {
    /// How much larger than usual the text is. Smaller text does not make a part smaller.
    fn grow(&self) -> f32 {
        (f32::from(self.settings.text_size) / 100.0).max(1.0)
    }

    fn step_is_new(&self) -> bool {
        self.shown_step.1 != self.step.number || self.shown_step.0 != self.step.item
    }

    fn changed(&self, root: ScreenRoot) -> bool {
        if self.theme.is_changed() {
            return true;
        }
        match root {
            ScreenRoot::Place(Place::Choose) if self.stages.orders => {
                self.orders.is_changed()
                    || self.stages.is_changed()
                    || self.settings.is_changed()
                    || self.canvas.is_changed()
            }
            ScreenRoot::Place(Place::Choose | Place::Items) => {
                self.catalog.is_changed()
                    || self.choice.is_changed()
                    || self.stages.is_changed()
                    || self.levels.is_changed()
                    || self.collection.is_changed()
                    || self.goals.is_changed()
                    // Large text and wide windows have a different layout.
                    || self.settings.is_changed()
                    || self.canvas.is_changed()
            }
            ScreenRoot::Place(Place::Leather) => {
                self.catalog.is_changed()
                    || self.choice.is_changed()
                    || self.list.is_changed()
                    || self.stages.is_changed()
                    || self.settings.is_changed()
                    || self.canvas.is_changed()
            }
            ScreenRoot::Place(Place::Bench) if self.rush.on => {
                self.rush.is_changed() || self.settings.is_changed()
            }
            ScreenRoot::Place(Place::Rush) => {
                self.rush.is_changed() || self.goals.is_changed() || self.stages.is_changed()
            }
            // The Help button changes when help opens.
            ScreenRoot::Place(Place::Bench) => {
                self.step.is_changed()
                    || self.rush.is_changed()
                    || self.guide.is_changed()
                    || self.settings.is_changed()
                    || self.screens.is_changed()
                    || self.canvas.is_changed()
            }
            ScreenRoot::Place(Place::Result) => {
                self.result.is_changed()
                    || self.leather_used.is_changed()
                    || self.level_result.is_changed()
                    || self.score_result.is_changed()
                    || self.settings.is_changed()
                    || self.stages.is_changed()
                    || self.collection.is_changed()
                    // The buttons come at the end.
                    || self.revealed.0 != self.reveal.is_running()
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
            ScreenRoot::Place(Place::Plan) => self.plan.is_changed() || self.stages.is_changed(),
            ScreenRoot::Panel(Panel::Question) => self.question.is_changed(),
            ScreenRoot::Panel(Panel::Order) => {
                self.orders.is_changed() || self.open_order.is_changed()
            }
            ScreenRoot::Notice => self.notice.is_changed(),
            ScreenRoot::Panel(Panel::Help) => self.help.is_changed(),
            ScreenRoot::Panel(Panel::Sold) => self.shelf.is_changed(),
            ScreenRoot::Panel(Panel::Collection) => self.collection.is_changed(),
            ScreenRoot::Panel(Panel::Goals) => self.goals.is_changed(),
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
        if has_wood(*root, &v.stages) {
            entity.insert((Skin::Wood, Pickable::default()));
        }
        entity.with_children(|p| match root {
            ScreenRoot::Place(Place::Choose) if v.stages.orders => home::build(p, &v),
            ScreenRoot::Place(here @ (Place::Choose | Place::Items)) => {
                choose::build(p, &v, *here);
            }
            ScreenRoot::Place(Place::Bench) if v.rush.on => rush::build_bar(p, &v),
            ScreenRoot::Place(Place::Bench) => bench::build(p, &v),
            ScreenRoot::Place(Place::Rush) => rush::build(p, &v),
            ScreenRoot::Place(Place::Leather) => leather::build(p, &v),
            ScreenRoot::Place(Place::Result) => result::build(p, &v),
            ScreenRoot::Place(Place::Shelf) if v.stages.shelf_scene => {}
            ScreenRoot::Place(Place::Shelf) => shelf::build(p, &v),
            ScreenRoot::Place(Place::Shop) => shop::build(p, &v),
            ScreenRoot::Place(Place::Exercises) => exercises::build(p, &v),
            ScreenRoot::Place(Place::Plan) => plan::build(p, &v),
            // A different crate builds this. It finds the root with `ScreenRoot`.
            ScreenRoot::Place(Place::Character | Place::Photo) => {}
            ScreenRoot::Panel(Panel::Question) => question::build(p, &v),
            ScreenRoot::Panel(Panel::Order) => home::build_order(p, &v),
            ScreenRoot::Notice => question::build_notice(p, &v),
            ScreenRoot::Panel(Panel::Help) => bench::build_help(p, &v),
            ScreenRoot::Panel(Panel::ToolBook) => tool_book::build(p, &v),
            ScreenRoot::Panel(Panel::Menu) => menu::build(p, &v),
            ScreenRoot::Panel(Panel::Settings) => settings::build(p, &v),
            ScreenRoot::Panel(Panel::Sold) => sold::build(p, &v),
            ScreenRoot::Panel(Panel::Collection) => collection::build(p, &v),
            ScreenRoot::Panel(Panel::Goals) => goals::build(p, &v),
        });
    }
}

/// These screens have no 3D scene behind them.
fn has_wood(root: ScreenRoot, stages: &Stages) -> bool {
    match root {
        ScreenRoot::Place(
            Place::Choose
            | Place::Exercises
            | Place::Items
            | Place::Shop
            | Place::Plan
            | Place::Rush,
        ) => !stages.room_scene,
        ScreenRoot::Place(Place::Shelf) => !stages.shelf_scene,
        _ => false,
    }
}

/// The distance between the leather and the edge of the window.
pub const EDGE: f32 = 18.0;

/// A panel in the middle of the window: dark leather with a title, and a sheet of paper on it.
fn panel(
    p: &mut ChildSpawnerCommands,
    v: &Views,
    title: &str,
    panel: Panel,
    size: (f32, Val),
    content: impl FnOnce(&mut ChildSpawnerCommands),
) {
    let theme = &v.theme;
    let node = Node {
        width: px(size.0),
        max_width: percent(96),
        height: size.1,
        max_height: percent(96),
        margin: UiRect::all(auto()),
        padding: UiRect::all(px(26)),
        ..column(14.0)
    };
    p.spawn((dark_panel(node), Arrive::new(Way::Grow, 0.0))).with_children(|p| {
        p.spawn(Node {
            justify_content: JustifyContent::SpaceBetween,
            align_items: AlignItems::Center,
            flex_shrink: 0.0,
            padding: UiRect::horizontal(px(8)),
            ..default()
        })
        .with_children(|p| {
            p.spawn(theme.light_text(TextStyle::Title, title));
            p.spawn(Node { flex_shrink: 0.0, ..default() }).with_children(|p| {
                button(p, theme, ButtonLook::Normal, "Close").insert(Do::Close(panel));
            });
        });
        let paper = Node {
            flex_grow: 1.0,
            min_height: px(0),
            padding: UiRect::axes(px(26), px(22)),
            ..column(theme.gap)
        };
        p.spawn(paper_sheet(paper)).with_children(content);
    });
}

/// A full screen: the tabs at the top, and a large piece of dark leather with a title.
/// `beside` gives the content beside the title.
fn page(
    p: &mut ChildSpawnerCommands,
    v: &Views,
    here: Place,
    title: &str,
    beside: impl FnOnce(&mut ChildSpawnerCommands),
    content: impl FnOnce(&mut ChildSpawnerCommands),
) {
    let theme = &v.theme;
    p.spawn(Node { width: percent(100), height: percent(100), ..column(12.0) }).with_children(
        |p| {
            place_buttons(p, theme, &v.stages, here);
            let node = Node {
                flex_grow: 1.0,
                min_height: px(0),
                margin: UiRect { left: px(EDGE), right: px(EDGE), top: px(0), bottom: px(EDGE) },
                padding: UiRect::axes(px(38), px(26)),
                ..column(theme.gap)
            };
            let rise = Arrive::from_below(90.0, 0.0);
            p.spawn((dark_panel(node), rise)).with_children(|p| {
                p.spawn(Node {
                    justify_content: JustifyContent::SpaceBetween,
                    flex_shrink: 0.0,
                    ..wrapped_row(theme.gap)
                })
                .with_children(|p| {
                    p.spawn(theme.light_text(TextStyle::Title, title));
                    beside(p);
                });
                content(p);
            });
        },
    );
}

/// The time between two tabs that fall.
const TAB_SECONDS: f32 = 0.035;

/// The tabs that go to the other full screens. Each full screen shows them at the top edge.
/// The parent must start at the top of the window.
pub fn place_buttons(p: &mut ChildSpawnerCommands, theme: &Theme, stages: &Stages, here: Place) {
    let places = [
        (if stages.orders { "Workshop" } else { "Items" }, Place::Choose, true),
        ("Rush", Place::Rush, true),
        ("Exercises", Place::Exercises, true),
        ("Shelf", Place::Shelf, true),
        ("Shop", Place::Shop, stages.shop),
        ("Character", Place::Character, stages.character),
    ];
    // These two are for one level.
    let is_level = matches!(here, Place::Leather | Place::Plan);
    let node = Node {
        flex_wrap: FlexWrap::Wrap,
        align_items: AlignItems::FlexStart,
        column_gap: px(8),
        row_gap: px(6),
        padding: UiRect::horizontal(px(EDGE + 10.0)),
        max_width: percent(100),
        flex_shrink: 0.0,
        ..default()
    };
    p.spawn((node, Pickable::IGNORE)).with_children(|p| {
        // They fall one after the other, like straps from a bar.
        let mut count = 0;
        let mut fall = || {
            count += 1;
            Arrive::from_above(64.0, TAB_SECONDS * count as f32)
        };
        for (name, place, exists) in places {
            if exists {
                let open = place == here || is_level && place == Place::Choose;
                let mut tab = tab(p, theme, name, open);
                tab.insert((Do::Go(place), fall()));
                if place == Place::Rush && stages.new_daily && !open {
                    tab.with_children(new_point);
                }
            }
        }
        tab(p, theme, "Tool book", false).insert((Do::Open(Panel::ToolBook), fall()));
        tab(p, theme, "Settings", false).insert((Do::Open(Panel::Settings), fall()));
    });
}

/// A gold point in the corner of a tab: something is new there.
fn new_point(p: &mut ChildSpawnerCommands) {
    let node = Node {
        position_type: PositionType::Absolute,
        right: px(5),
        bottom: px(5),
        width: px(13),
        height: px(13),
        border: UiRect::all(px(2)),
        border_radius: BorderRadius::MAX,
        ..default()
    };
    let color = (BackgroundColor(crate::theme::GOLD), BorderColor::all(crate::theme::RED));
    p.spawn((node, color, Pickable::IGNORE));
}

/// A strap that hangs from the top edge. The one of the open screen is longer and dark.
fn tab<'a>(
    p: &'a mut ChildSpawnerCommands,
    theme: &Theme,
    name: &str,
    open: bool,
) -> EntityCommands<'a> {
    let node = Node {
        min_height: px(if open { 58 } else { 50 }),
        // The upper end is above the window.
        margin: UiRect::top(px(-8)),
        padding: UiRect { left: px(18), right: px(18), top: px(14), bottom: px(8) },
        border_radius: BorderRadius::bottom(px(14)),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        flex_shrink: 0.0,
        ..default()
    };
    let look = if open { ButtonLook::Chosen } else { ButtonLook::Normal };
    own_button(p, look, name, false, node, |p| {
        let text = theme.text_in(TextStyle::Name, Weight::Bold, theme.palette.ink, name);
        p.spawn((text, ButtonText, Pickable::IGNORE));
    })
}

/// A cutout in the middle of a box, as large as the box permits.
fn cutout_in(cutout: &Cutout, space: Vec2) -> impl Bundle + use<> {
    let size = fit(cutout.size, space);
    let node = Node { width: px(size.x), height: px(size.y), flex_shrink: 0.0, ..default() };
    (node, ImageNode::new(cutout.image.clone()), Pickable::IGNORE)
}

fn fit(size: Vec2, space: Vec2) -> Vec2 {
    let size = size.max(Vec2::ONE);
    (size * (space / size).min_element()).round()
}
