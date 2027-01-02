//! The choice of the leather. The finished item stands in the middle, in the selected leather. The
//! `workshop` crate shows it, and the player can turn it. What the leather is like is on the left,
//! its measures are on the right, and all leathers are below.

use super::*;
use crate::UiAction;
use crate::lively::Calls;
use crate::nav::{LeatherList, ModelSide, ModelView};
use crate::reveal::coins_text;
use crate::view::CannotStart;
use crate::widgets::{Selected, card, picture, rivet};

/// The width of the papers beside the item.
const LEFT: f32 = 306.0;
const RIGHT: f32 = 322.0;
/// The height of the tabs.
const TABS: f32 = 62.0;
/// The row with the leathers.
const SWATCH: Vec2 = Vec2::new(120.0, 118.0);
/// The part of the picture that shows. The width of a picture is 2.7 times its height.
const SWATCH_PICTURE: f32 = 66.0;
const SWATCH_GAP: f32 = 10.0;
const LIST_SPACE: Vec2 = Vec2::new(28.0, 16.0);
const LIST_HEAD: f32 = 44.0;
/// The row with the buttons that turn the item.
const SIDES: f32 = 56.0;
/// The end of the scale for the thickness, in mm. The thickest leather is 6.4 mm.
const SCALE_MM: f32 = 6.5;

/// The dark colour behind a light text on a picture or on the room.
const SHADE: Color = Color::srgba(0.09, 0.05, 0.03, 0.72);

/// Tells the player that the game makes the model.
#[derive(Component)]
pub(crate) struct Waits;

/// The free space for the item, in the pixels of the screens.
pub fn model_space(canvas: Vec2, text_size: u16) -> Rect {
    let low = canvas.y - list_height(text_size) - EDGE - SIDES;
    Rect::new(EDGE + LEFT, TABS, canvas.x - EDGE - RIGHT, low.max(TABS + 100.0))
}

/// Large text needs a second line for the name of a leather.
fn swatch_height(text_size: u16) -> f32 {
    SWATCH.y + 38.0 * (f32::from(text_size) / 100.0 - 1.0).max(0.0)
}

fn list_height(text_size: u16) -> f32 {
    swatch_height(text_size) + LIST_HEAD + 2.0 * LIST_SPACE.y + 8.0
}

/// How many leathers one page of the list has.
fn on_page(canvas: Vec2) -> usize {
    let width = canvas.x - 2.0 * (EDGE + LIST_SPACE.x) + SWATCH_GAP;
    ((width / (SWATCH.x + SWATCH_GAP)) as usize).max(1)
}

pub(super) fn build(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let leather = v.choice.leather.as_deref().and_then(|id| v.catalog.leather(id));
    let item = v.choice.item.as_deref().and_then(|id| v.catalog.item(id));
    let full = Node { width: percent(100), height: percent(100), ..column(0.0) };
    p.spawn((full, Pickable::IGNORE)).with_children(|p| {
        let tabs = Node { height: px(TABS), flex_shrink: 0.0, ..default() };
        p.spawn((tabs, Pickable::IGNORE))
            .with_children(|p| place_buttons(p, theme, &v.stages, Place::Leather));
        let middle = Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            min_height: px(0),
            padding: UiRect { left: px(EDGE), right: px(EDGE), top: px(8), bottom: px(12) },
            justify_content: JustifyContent::SpaceBetween,
            ..default()
        };
        p.spawn((middle, Pickable::IGNORE)).with_children(|p| {
            let paper = |width| Node {
                width: px(width),
                flex_shrink: 0.0,
                padding: UiRect { left: px(24), right: px(24), top: px(22), bottom: px(18) },
                ..column(10.0)
            };
            let slide = |from| Arrive::new(Way::Slide(Vec2::new(from, 0.0)), 0.04);
            if v.more.0 {
                p.spawn((paper_sheet(paper(LEFT)), slide(-LEFT - EDGE))).with_children(|p| {
                    pins(p);
                    character(p, v, leather);
                });
            } else {
                // The item stays in the middle.
                p.spawn((Node { width: px(LEFT), ..default() }, Pickable::IGNORE));
            }
            turn_buttons(p, v, item);
            p.spawn((paper_sheet(paper(RIGHT)), slide(RIGHT + EDGE))).with_children(|p| {
                pins(p);
                if v.more.0 {
                    measures(p, v, item, leather);
                } else {
                    short(p, v, leather);
                }
                start(p, v, item, leather);
            });
        });
        list(p, v, item);
    });
}

fn pins(p: &mut ChildSpawnerCommands) {
    p.spawn(rivet(px(9), auto(), px(9), auto()));
    p.spawn(rivet(auto(), px(9), px(9), auto()));
}

/// A title with text below it.
fn fact(p: &mut ChildSpawnerCommands, theme: &Theme, title: &str, text: &str) {
    p.spawn(Node { flex_shrink: 0.0, ..column(1.0) }).with_children(|p| {
        p.spawn(theme.text(TextStyle::Name, title));
        p.spawn(theme.text(TextStyle::Body, text));
    });
}

/// The left paper: what this leather is like.
fn character(p: &mut ChildSpawnerCommands, v: &Views, leather: Option<&LeatherView>) {
    let theme = &v.theme;
    let Some(leather) = leather else {
        p.spawn(theme.text(TextStyle::Title, "Select a leather"));
        p.spawn(theme.text(TextStyle::Body, "Each piece below is a different leather."));
        return;
    };
    let about = &leather.about;
    let name = if about.kind.is_empty() { &leather.name } else { &about.kind };
    p.spawn(Node { flex_shrink: 0.0, ..column(2.0) }).with_children(|p| {
        let (text, mut font, color) = theme.text(TextStyle::Title, name.clone());
        font.font_size = FontSize::Rem(1.75);
        p.spawn((text, font, color));
        let grade = about.grade.iter().map(|grade| format!("Grade: {grade}."));
        let line: Vec<String> = about.tan.iter().cloned().chain(grade).collect();
        if !line.is_empty() {
            p.spawn(theme.soft_text(TextStyle::Body, line.join(" ")));
        }
    });
    p.spawn((Node { height: px(6), flex_shrink: 0.0, ..default() }, Skin::Seam));
    scroll_column(p, theme, &format!("leather {name}"), 12.0, |p| {
        if let Some(look) = &about.look {
            fact(p, theme, "How it looks", look);
        }
        if !about.habits.is_empty() {
            p.spawn(Node { flex_shrink: 0.0, ..column(3.0) }).with_children(|p| {
                p.spawn(theme.text(TextStyle::Name, "How it changes"));
                for habit in &about.habits {
                    p.spawn(theme.text(TextStyle::Body, habit.clone()));
                }
            });
        }
        if !about.used_for.is_empty() {
            fact(p, theme, "Good for", &about.used_for);
        }
        if !about.tip.is_empty() {
            fact(p, theme, "Tip", &about.tip);
        }
    });
}

/// The right paper: the measures.
fn measures(
    p: &mut ChildSpawnerCommands,
    v: &Views,
    item: Option<&ItemView>,
    leather: Option<&LeatherView>,
) {
    let theme = &v.theme;
    if let Some(item) = item {
        p.spawn(Node { flex_shrink: 0.0, ..column(0.0) }).with_children(|p| {
            p.spawn(theme.text(TextStyle::Heading, item.name.clone()));
            let line = format!("{} minutes, {} steps", item.minutes, item.steps);
            p.spawn(theme.soft_text(TextStyle::Body, line));
        });
        p.spawn((Node { height: px(6), flex_shrink: 0.0, ..default() }, Skin::Seam));
    }
    let key = leather.map_or("measures", |leather| &leather.id);
    scroll_column(p, theme, &format!("measures {key}"), 12.0, |p| {
        if let Some(leather) = leather {
            let about = &leather.about;
            // If leather is missing, the lines at the bottom have the amount and the button.
            let plans = v.catalog.to_buy.as_ref().is_some_and(|buy| buy.needs_leather);
            if let Some(amount) = v.catalog.amount.as_ref().filter(|_| !plans) {
                fact(p, theme, "Leather for this item", amount);
                button(p, theme, ButtonLook::Normal, "Cutting list").insert(Do::Go(Place::Plan));
            }
            firmness(p, theme, about.firmness);
            if let Some(range) = about.thickness_mm {
                thickness(p, theme, range, item.and_then(|item| item.outer_mm));
            }
            for (title, text) in [("Letters and pictures", &about.letters), ("Edges", &about.edges)]
            {
                if let Some(text) = text {
                    fact(p, theme, title, text);
                }
            }
            if let Some(price) = &about.price {
                fact(p, theme, "Price", price);
            }
        }
    });
}

/// The right paper, before the player asks for more: the name, the look and the feel.
fn short(p: &mut ChildSpawnerCommands, v: &Views, leather: Option<&LeatherView>) {
    let theme = &v.theme;
    let Some(leather) = leather else {
        p.spawn(theme.text(TextStyle::Title, "Select a leather"));
        return;
    };
    let about = &leather.about;
    scroll_column(p, theme, &format!("short {}", leather.id), 12.0, |p| {
        let name = if about.kind.is_empty() { &leather.name } else { &about.kind };
        p.spawn(theme.text(TextStyle::Title, name.clone()));
        if let Some(look) = &about.look {
            p.spawn(theme.text(TextStyle::Body, look.clone()));
        }
        firmness(p, theme, about.firmness);
    });
}

fn firmness(p: &mut ChildSpawnerCommands, theme: &Theme, value: f32) {
    let word = match value {
        ..0.15 => "Very soft",
        ..0.4 => "Soft",
        ..0.65 => "Medium",
        ..0.9 => "Firm",
        _ => "Very firm",
    };
    scale(p, theme, "Feel", word, ["Soft", "Firm"], |p| {
        let done = (value * 20.0).round().max(1.0) as usize;
        let node = Node { width: percent(100), height: px(18), ..default() };
        p.spawn((node, Skin::row(done, 20, 20, Ground::Paper)));
    });
}

/// The possible thickness as a strap on a scale, and the thickness of this item as a mark.
fn thickness(
    p: &mut ChildSpawnerCommands,
    theme: &Theme,
    [low, high]: [f32; 2],
    item: Option<f32>,
) {
    let word = format!("{low:.1} to {high:.1} mm");
    let place = |mm: f32| percent((mm / SCALE_MM * 100.0).clamp(0.0, 100.0));
    scale(p, theme, "Thickness", &word, ["Thin", "Thick"], |p| {
        let way = Node {
            width: percent(100),
            height: px(20),
            border_radius: BorderRadius::MAX,
            ..default()
        };
        p.spawn((way, Skin::Socket { on: Ground::Paper })).with_children(|p| {
            let strap = Node {
                position_type: PositionType::Absolute,
                left: place(low),
                width: place((high - low).max(0.25)),
                top: px(3),
                bottom: px(3),
                border_radius: BorderRadius::all(px(6)),
                ..default()
            };
            p.spawn((strap, Skin::leather(Hide::Tan)));
            if let Some(mm) = item {
                let mark = Node {
                    position_type: PositionType::Absolute,
                    left: place(mm),
                    margin: UiRect::left(px(-3)),
                    width: px(6),
                    top: px(-4),
                    bottom: px(-4),
                    border_radius: BorderRadius::all(px(3)),
                    ..default()
                };
                p.spawn((mark, BackgroundColor(theme.palette.mark)));
            }
        });
    });
    if let Some(mm) = item {
        let line = format!("The red mark is this item: {mm:.1} mm.");
        p.spawn(theme.soft_text(TextStyle::Small, line));
    }
}

/// A name with its value, a picture of the value, and the words at the two ends.
fn scale(
    p: &mut ChildSpawnerCommands,
    theme: &Theme,
    name: &str,
    value: &str,
    ends: [&str; 2],
    content: impl FnOnce(&mut ChildSpawnerCommands),
) {
    let between = || Node { justify_content: JustifyContent::SpaceBetween, ..wrapped_row(8.0) };
    p.spawn(Node { flex_shrink: 0.0, ..column(4.0) }).with_children(|p| {
        p.spawn(between()).with_children(|p| {
            p.spawn(theme.text(TextStyle::Name, name));
            p.spawn(theme.text_in(TextStyle::Body, Weight::Strong, theme.palette.ink, value));
        });
        content(p);
        p.spawn(between()).with_children(|p| {
            for end in ends {
                p.spawn(theme.soft_text(TextStyle::Small, end));
            }
        });
    });
}

/// The buttons below the item. The space above them is free, so the player can turn the item.
fn turn_buttons(p: &mut ChildSpawnerCommands, v: &Views, item: Option<&ItemView>) {
    let theme = &v.theme;
    let node = Node {
        flex_grow: 1.0,
        flex_basis: px(0),
        min_width: px(0),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::End,
        ..column(8.0)
    };
    p.spawn((node, Pickable::IGNORE)).with_children(|p| {
        if item.is_none() {
            return;
        }
        let pill = |display| Node {
            display,
            padding: UiRect::axes(px(14), px(4)),
            border_radius: BorderRadius::MAX,
            ..default()
        };
        let waits = (pill(Display::None), BackgroundColor(SHADE), Waits, Pickable::IGNORE);
        p.spawn(waits).with_children(|p| {
            let text = theme.light_text(TextStyle::Name, "The item is almost ready...");
            p.spawn((text, Pickable::IGNORE));
        });
        let hint = (pill(Display::Flex), BackgroundColor(SHADE), Pickable::IGNORE);
        p.spawn(hint).with_children(|p| {
            let text = "Drag to turn it";
            p.spawn((theme.light_text(TextStyle::Body, text), Pickable::IGNORE));
        });
        if !v.more.0 {
            return;
        }
        let buttons = Node { justify_content: JustifyContent::Center, ..row(10.0) };
        p.spawn((buttons, Pickable::IGNORE)).with_children(|p| {
            for (name, side) in [
                ("Full item", ModelSide::Full),
                ("Close-up", ModelSide::Near),
                ("Back side", ModelSide::Back),
            ] {
                button(p, theme, ButtonLook::Normal, name).insert(Do::ShowSide(side));
            }
        });
    });
}

pub(crate) fn show_model_wait(model: Res<ModelView>, mut lines: Query<&mut Node, With<Waits>>) {
    let wanted = if model.waits { Display::Flex } else { Display::None };
    for mut node in &mut lines {
        if node.display != wanted {
            node.display = wanted;
        }
    }
}

/// Why the selected item cannot use this leather.
fn refusal<'a>(item: Option<&'a ItemView>, leather: &LeatherView) -> Option<&'a String> {
    item?.not_suitable.iter().find(|(id, _)| *id == leather.id).map(|(_, why)| why)
}

/// The row with all leathers. The ones that can start now come first.
fn list(p: &mut ChildSpawnerCommands, v: &Views, item: Option<&ItemView>) {
    let theme = &v.theme;
    let mut leathers: Vec<&LeatherView> = v.catalog.leathers.iter().collect();
    let total = leathers.len();
    let rank = |leather: &&LeatherView| match (refusal(item, leather), &leather.locked) {
        (Some(_), _) => 2,
        (_, Some(_)) => 1,
        _ => 0,
    };
    leathers.sort_by_key(rank);
    let good = leathers.iter().filter(|leather| rank(leather) < 2).count();
    let chosen = |leather: &LeatherView| v.choice.leather.as_ref() == Some(&leather.id);
    if !v.list.all {
        // The selected leather is always there, so the player can see why it is not suitable.
        leathers.retain(|leather| rank(leather) < 2 || chosen(leather));
    }
    let count = on_page(v.canvas.0);
    let pages = leathers.len().div_ceil(count).max(1);
    let of_chosen = leathers.iter().position(|leather| chosen(leather)).unwrap_or(0) / count;
    let page = v.list.page.unwrap_or(of_chosen).min(pages - 1);

    let node = Node {
        height: px(list_height(v.settings.text_size)),
        margin: UiRect { left: px(EDGE), right: px(EDGE), top: px(0), bottom: px(EDGE) },
        padding: UiRect::axes(px(LIST_SPACE.x), px(LIST_SPACE.y)),
        flex_shrink: 0.0,
        ..column(8.0)
    };
    p.spawn(dark_panel(node)).with_children(|p| {
        let head = Node { height: px(LIST_HEAD), flex_shrink: 0.0, ..row(10.0) };
        p.spawn(head).with_children(|p| {
            if v.more.0 {
                for (label, all) in [
                    (format!("Good for this item: {good}"), false),
                    (format!("All leathers: {total}"), true),
                ] {
                    let chosen = v.list.all == all;
                    let look = if chosen { ButtonLook::Chosen } else { ButtonLook::Normal };
                    let mut tab = button(p, theme, look, &label);
                    tab.insert(Do::ListLeathers(LeatherList { all, page: None }));
                    if chosen {
                        tab.insert(Selected);
                    }
                }
            } else {
                p.spawn(theme.light_text(TextStyle::Heading, "Choose the leather"));
            }
            p.spawn(Node { flex_grow: 1.0, ..default() });
            more_button(p, v);
            if pages > 1 {
                let turn = |page| Do::ListLeathers(LeatherList { page: Some(page), ..*v.list });
                for (name, to) in [
                    ("Before", page.checked_sub(1)),
                    ("Next", Some(page + 1).filter(|page| *page < pages)),
                ] {
                    let mut button = button(p, theme, ButtonLook::Normal, name);
                    match to {
                        Some(to) => button.insert(turn(to)),
                        None => button.insert(bevy::ui::InteractionDisabled),
                    };
                }
            }
        });
        let swatches = Node { align_items: AlignItems::Start, ..row(SWATCH_GAP) };
        p.spawn(swatches).with_children(|p| {
            let kinds: Vec<&String> = leathers.iter().map(|leather| &leather.about.kind).collect();
            for leather in leathers.iter().copied().skip(page * count).take(count) {
                let note = match rank(&leather) {
                    2 => Some("Not for this item"),
                    1 if leather.for_sale => Some("In the shop"),
                    1 => Some("Locked"),
                    _ => None,
                };
                // Two sheets of the same leather need their grade.
                let same = kinds.iter().filter(|kind| **kind == &leather.about.kind).count();
                let grade = leather.about.grade.as_deref().filter(|_| v.more.0 || same > 1);
                swatch(p, v, leather, chosen(leather), (note, grade));
            }
        });
    });
}

fn swatch(
    p: &mut ChildSpawnerCommands,
    v: &Views,
    leather: &LeatherView,
    chosen: bool,
    (note, grade): (Option<&str>, Option<&str>),
) {
    let theme = &v.theme;
    let node = Node {
        width: px(SWATCH.x),
        height: px(swatch_height(v.settings.text_size)),
        padding: UiRect::all(px(6)),
        flex_shrink: 0.0,
        overflow: Overflow::clip(),
        ..column(3.0)
    };
    card(p, theme, &leather.name, chosen, node, |p| {
        let part = Node {
            width: percent(100),
            height: px(SWATCH_PICTURE),
            flex_shrink: 0.0,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::End,
            overflow: Overflow::clip(),
            border_radius: BorderRadius::all(px(theme.radius - 2.0)),
            ..default()
        };
        p.spawn((part, Pickable::IGNORE)).with_children(|p| {
            let size = (px(SWATCH_PICTURE * 512.0 / 192.0), px(SWATCH_PICTURE));
            let mut image = p.spawn(picture(theme, leather.picture.as_ref(), size.0, size.1));
            if note.is_some() {
                image
                    .entry::<ImageNode>()
                    .and_modify(|mut image| image.color = Color::srgb(0.68, 0.64, 0.60));
            }
            // The note is more important than the grade.
            if let Some(label) = note.or(grade) {
                swatch_label(p, theme, label);
            }
        });
        let kind = &leather.about.kind;
        let name = if kind.is_empty() { &leather.name } else { kind };
        let mut line = theme.text(TextStyle::Small, name.clone());
        line.1.font_size = FontSize::Rem(0.9375);
        p.spawn((line, Pickable::IGNORE));
    })
    .insert(Do::SelectLeather(leather.id.clone()));
}

/// A dark strip with a short text at the bottom of the picture.
fn swatch_label(p: &mut ChildSpawnerCommands, theme: &Theme, label: &str) {
    let strip = Node {
        position_type: PositionType::Absolute,
        left: px(0),
        right: px(0),
        bottom: px(0),
        padding: UiRect::vertical(px(1)),
        justify_content: JustifyContent::Center,
        ..default()
    };
    p.spawn((strip, BackgroundColor(SHADE), Pickable::IGNORE)).with_children(|p| {
        let mut line = theme.text_in(TextStyle::Small, Weight::Strong, theme.palette.cream, label);
        line.1.font_size = FontSize::Rem(0.875);
        p.spawn((line, Pickable::IGNORE));
    });
}

/// Says why the work cannot start, or starts it.
fn start(
    p: &mut ChildSpawnerCommands,
    v: &Views,
    item: Option<&ItemView>,
    leather: Option<&LeatherView>,
) {
    let theme = &v.theme;
    let check = v.choice.check(&v.catalog);
    let on_bench = check.is_ok() && check.as_ref().ok() == v.catalog.on_bench.as_ref();
    // Without the shop, the leather of the unfinished work is the first one.
    let started = item.filter(|_| !v.stages.shop).and_then(|item| item.ready.first());
    let continues = on_bench || check.is_ok() && started == v.choice.leather.as_ref();
    let line = match &check {
        _ if continues && !on_bench => Some("You started this item in this leather.".into()),
        _ if continues => Some("This item is on the bench. It is not finished.".into()),
        Ok(_) => None,
        Err(CannotStart::NoItem) => Some("Select a level first.".into()),
        Err(CannotStart::NoLeather) => Some("Select a leather.".into()),
        Err(CannotStart::Reason(reason)) => Some(reason.clone()),
    };
    let wrong = leather.and_then(|leather| refusal(item, leather));
    // The player cannot buy a way around a leather that is not suitable.
    let to_buy = v.catalog.to_buy.as_ref().filter(|_| check.is_err() && wrong.is_none());
    // The plan tells the tools and the price.
    let amount = v.catalog.amount.as_ref().map(|amount| format!("You need {amount}."));
    let line = to_buy
        .map(|buy| amount.filter(|_| buy.needs_leather).unwrap_or_else(|| buy.text.clone()))
        .or(wrong.cloned())
        .or(line);
    p.spawn(Node { flex_shrink: 0.0, ..column(6.0) }).with_children(|p| {
        if let Some(line) = line {
            p.spawn(theme.text_in(TextStyle::Body, Weight::Strong, theme.palette.mark, line));
        }
        let order = v.catalog.order.as_ref();
        if let Some((_, line)) = order.filter(|(id, _)| Some(id) == v.choice.item.as_ref()) {
            p.spawn(theme.text(TextStyle::Body, line.clone()));
        }
        p.spawn(wrapped_row(8.0)).with_children(|p| {
            // Without a shop nothing is locked, so practice is not different.
            if v.stages.shop && v.more.0 {
                let mut practice = button(p, theme, ButtonLook::Normal, "Practice");
                practice.insert(Do::Practice);
                practice.entry::<Node>().and_modify(|mut node| node.flex_grow = 1.0);
                if v.choice.check_practice(&v.catalog).is_err() {
                    practice.insert(bevy::ui::InteractionDisabled);
                }
            }
            // The cheapest sheet that is large enough, without the plan.
            let fast = to_buy.filter(|buy| v.stages.quick && buy.can_pay);
            let fast = fast.zip(v.choice.item.clone().zip(v.choice.leather.clone()));
            if v.more.0 && fast.as_ref().is_some_and(|(buy, _)| buy.needs_leather) {
                let mut plan = button(p, theme, ButtonLook::Normal, "Plan leather");
                plan.insert(Do::Go(Place::Plan));
                plan.entry::<Node>().and_modify(|mut node| node.flex_grow = 1.0);
            }
            let label = match to_buy {
                Some(buy) if fast.is_some() => format!("Buy for {} and make it", buy.price),
                Some(buy) if buy.needs_leather => "Plan leather".into(),
                Some(buy) => format!("Buy for {}", coins_text(buy.price)),
                None if continues => "Continue work".into(),
                None => "Start work".into(),
            };
            let mut start = button(p, theme, ButtonLook::Main, &label);
            start.insert(Calls).insert(match to_buy {
                Some(buy) if let Some((_, (item, leather))) = fast => {
                    let offers = buy.offers.clone();
                    Do::Send(UiAction::BuyAndStart { item, leather, offers })
                }
                Some(buy) if buy.needs_leather => Do::Go(Place::Plan),
                Some(buy) => Do::Send(UiAction::BuyAll(buy.offers.clone())),
                None => Do::Start,
            });
            start.entry::<Node>().and_modify(|mut node| {
                (node.min_height, node.flex_grow) = (px(56), 1.0);
            });
            if check.is_err() && !to_buy.is_some_and(|buy| buy.can_pay || buy.needs_leather) {
                start.insert(bevy::ui::InteractionDisabled);
            }
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_item_has_much_space_in_the_middle() {
        for (canvas, text_size) in
            [(Vec2::new(1280.0, 720.0), 100), (Vec2::new(1450.0, 720.0), 150)]
        {
            let space = model_space(canvas, text_size);
            assert!(space.width() > 580.0 && space.height() > 330.0, "{space:?}");
        }
    }

    #[test]
    fn a_wide_window_shows_more_leathers() {
        assert_eq!(on_page(Vec2::new(1280.0, 720.0)), 9);
        assert!(on_page(Vec2::new(1700.0, 720.0)) > 11);
    }
}
