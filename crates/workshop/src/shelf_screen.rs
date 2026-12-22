//! The paper parts of the shelf: the title, a label for each item, and the pages.

use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::picking::events::PointerClick;
use bevy::picking::hover::Hovered;
use bevy::picking::pointer::PointerButton;
use bevy::prelude::*;
use bevy::ui_widgets::Activate;
use game_ui::screens::place_buttons;
use game_ui::view::{Shelf, ShelfItem, Stages};
use game_ui::widgets::{ButtonLook, FocusKey, button, card, column, picture, row};
use game_ui::{Do, Place, ScreenRoot, TextStyle, Theme, UiAction};
use leather_core::ecs::BenchCamera;

use crate::shelf::{ON_PAGE, Page, ShelfModels, Under, pages, place_of};

const EDGE: f32 = 24.0;
/// The paper of a photo. The picture on it has the shape of `SMALL_PHOTO`.
const PRINT: Vec2 = Vec2::new(188.0, 132.0);
const LABEL: f32 = 216.0;
/// The space above a board that belongs to the item, in cm.
const TALL: f32 = 13.5;

/// The label of the item at this place.
#[derive(Component)]
pub(crate) struct Label(usize);

/// The free space above the label. A click there also opens the item.
#[derive(Component)]
pub(crate) struct Area(usize);

#[expect(
    clippy::too_many_arguments,
    reason = "the screen follows the items, the page and the look"
)]
pub(crate) fn build(
    mut commands: Commands,
    theme: Res<Theme>,
    stages: Res<Stages>,
    shelf: Res<Shelf>,
    models: Res<ShelfModels>,
    mut page: ResMut<Page>,
    roots: Query<(Entity, Ref<ScreenRoot>)>,
    mut unreadable: Local<usize>,
) {
    let here = |r: &ScreenRoot| *r == ScreenRoot::Place(Place::Shelf);
    let Some((root, state)) = roots.iter().find(|(_, r)| here(r)) else { return };
    let last = pages(shelf.items.len()) - 1;
    if page.0 > last {
        page.0 = last;
    }
    let bad = models.0.values().filter(|m| m.pieces.is_empty()).count();
    if !(state.is_added() || page.is_changed() || shelf.is_changed() || bad != *unreadable) {
        return;
    }
    *unreadable = bad;
    let theme = &*theme;
    let sheet = BackgroundColor(theme.palette.sheet);
    commands.entity(root).despawn_children().with_children(|p| {
        p.spawn((
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                right: px(0),
                top: px(0),
                padding: UiRect::axes(px(EDGE), px(14)),
                border: UiRect::bottom(px(theme.stroke)),
                justify_content: JustifyContent::SpaceBetween,
                flex_wrap: FlexWrap::Wrap,
                ..row(theme.gap)
            },
            BorderColor::all(theme.palette.ink),
            sheet,
        ))
        .with_children(|p| {
            p.spawn(theme.text(TextStyle::Title, "Your shelf"));
            if last > 0 {
                page_buttons(p, theme, page.0, shelf.items.len());
            }
            place_buttons(p, theme, &stages, Place::Shelf);
        });
        if shelf.items.is_empty() {
            empty(p, theme);
            return;
        }
        let items = shelf.items.iter().skip(page.0 * ON_PAGE).take(ON_PAGE);
        for (place, item) in items.enumerate() {
            label(
                p,
                theme,
                place,
                item,
                models.0.get(&item.id).is_some_and(|m| m.pieces.is_empty()),
            );
        }
    });
}

fn empty(p: &mut ChildSpawnerCommands, theme: &Theme) {
    p.spawn((
        Node {
            margin: UiRect::all(auto()),
            padding: UiRect::axes(px(34), px(28)),
            align_items: AlignItems::Center,
            ..column(theme.gap)
        },
        BackgroundColor(theme.palette.sheet),
    ))
    .with_children(|p| {
        p.spawn(theme.text(TextStyle::Heading, "The shelf is empty"));
        p.spawn(theme.soft_text(TextStyle::Body, "Your finished items go here."));
        button(p, theme, ButtonLook::Main, "Make an item").insert(Do::Go(Place::Choose));
    });
}

fn label(p: &mut ChildSpawnerCommands, theme: &Theme, place: usize, item: &ShelfItem, bad: bool) {
    // These are not visible until `place` knows where they are.
    let hidden = Node { position_type: PositionType::Absolute, left: percent(200), ..default() };
    let open = UiAction::ShowItem(item.id.clone());
    if item.sold && item.picture.is_some() {
        // The photo is a paper print. It stands on the board.
        let space = Node {
            align_items: AlignItems::End,
            justify_content: JustifyContent::Center,
            padding: UiRect::bottom(px(18)),
            ..hidden.clone()
        };
        let paper = Node {
            width: px(PRINT.x),
            height: px(PRINT.y),
            flex_shrink: 0.0,
            padding: UiRect { bottom: px(16), ..UiRect::all(px(6)) },
            ..default()
        };
        p.spawn((Area(place), space, Pickable::IGNORE, Hovered::default())).with_children(|p| {
            p.spawn((paper, BackgroundColor(theme.palette.sheet), Pickable::IGNORE))
                .with_child(picture(theme, item.picture.as_ref(), percent(100), percent(100)));
        });
    } else {
        let open = open.clone();
        p.spawn((Area(place), hidden.clone(), Pickable::default(), Hovered::default())).observe(
            move |click: On<PointerClick>, mut actions: MessageWriter<UiAction>| {
                if click.button == PointerButton::Primary {
                    actions.write(open.clone());
                }
            },
        );
    }
    let node = Node {
        width: px(LABEL),
        padding: UiRect::axes(px(12), px(5)),
        flex_direction: FlexDirection::Column,
        ..hidden
    };
    let mut card = card(p, theme, &item.name, false, node, |p| {
        p.spawn((theme.text(TextStyle::Name, item.name.clone()), Pickable::IGNORE));
        p.spawn((theme.soft_text(TextStyle::Small, item.leather.clone()), Pickable::IGNORE));
        let more = match (item.sold, bad) {
            (true, _) => " Sold.",
            (_, true) => " The game cannot show it.",
            _ => "",
        };
        let line = format!("Quality {}.{more}", item.quality);
        p.spawn((theme.text(TextStyle::Small, line), Pickable::IGNORE));
    });
    // Two items can have the same name.
    card.insert((Label(place), FocusKey(format!("shelf {}", item.id))));
    if !item.sold {
        card.insert(Do::Send(open));
    }
}

fn page_buttons(p: &mut ChildSpawnerCommands, theme: &Theme, page: usize, items: usize) {
    p.spawn(row(theme.gap)).with_children(|p| {
        let (first, last) = (page * ON_PAGE + 1, ((page + 1) * ON_PAGE).min(items));
        p.spawn(theme.text(TextStyle::Body, format!("{first} to {last} of {items}")));
        let mut turn = |name: &str, to: usize| {
            button(p, theme, ButtonLook::Normal, name)
                .observe(move |_: On<Activate>, mut page: ResMut<Page>| page.0 = to);
        };
        if page > 0 {
            turn("Newer", page - 1);
        }
        if page + 1 < pages(items) {
            turn("Older", page + 1);
        }
    });
}

type Part<'a> = (Option<&'a Label>, Option<&'a Area>, &'a Hovered, &'a mut Node);
type IsPart = Or<(With<Label>, With<Area>)>;

/// Moves each label below its item, and finds the item below the pointer.
pub(crate) fn place(
    ui_scale: Res<UiScale>,
    camera: Single<(&Camera, &Transform), With<BenchCamera>>,
    mut parts: Query<Part, IsPart>,
    mut under: ResMut<Under>,
) {
    let (camera, transform) = *camera;
    let view = GlobalTransform::from(*transform);
    let to_px = |p: Vec3| Some(camera.world_to_viewport(&view, p).ok()? / ui_scale.0);
    let mut hovered = None;
    for (label, area, hover, mut node) in &mut parts {
        let Some(place) = label.map(|l| l.0).or(area.map(|a| a.0)) else { continue };
        if hover.get() {
            hovered = Some(place);
        }
        let at = place_of(place);
        // The item leans on the wall, so its middle is not above the middle of the front.
        let item = Vec3::new(at.x, at.y, 1.0);
        let (Some(front), Some(top), Some(item)) =
            (to_px(at), to_px(at + Vec3::Y * TALL), to_px(item))
        else {
            continue;
        };
        let (left, new_top) = match area {
            // The label covers the front of the board.
            None => (item.x - LABEL / 2.0, front.y + 3.0),
            Some(_) => {
                let high = (front.y - top.y).max(1.0);
                if node.height != px(high) {
                    node.height = px(high);
                    node.width = px(LABEL);
                }
                (item.x - LABEL / 2.0, top.y)
            }
        };
        // Whole pixels keep the text sharp.
        let (left, new_top) = (px(left.round()), px(new_top.round()));
        if node.left != left || node.top != new_top {
            (node.left, node.top) = (left, new_top);
        }
    }
    under.set_if_neq(Under(hovered));
}
