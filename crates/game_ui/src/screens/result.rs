//! The finished item: its stars, its quality, what is new and what is near.
//! After a level, the parts come one after the other. See `reveal`.

use super::*;
use crate::action::UiAction;
use crate::combo::with_spaces;
use crate::enter::{Enter, Way};
use crate::follow::praise;
use crate::guide::{FindPicture, FindView, NearGoal, NewSwatch, Star};
use crate::reveal::{Act, CoinSource, PARCEL_SECONDS, Show, coins_text};
use crate::widgets::{bar, coin, coins, face, number, picture, rivet, star};

/// The width of the side with the numbers. The 3D item is in the middle of the space at its left.
pub const SIDE: f32 = 452.0;
/// The height of the row with the buttons.
const BUTTONS: f32 = 92.0;
/// The width of the paper with the new items.
const OPENED: f32 = 270.0;

pub(super) fn build(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let result = &v.result;
    let plan = &v.reveal.plan;
    // With large text, what the customer says needs the space of the less important things.
    let is_short = result.order.is_some() && v.grow() > 1.3;
    // Without a picture, the left side is open and shows the 3D item.
    if result.picture.is_some() {
        p.spawn((full_screen(), Skin::Wood));
    }
    if v.reveal.is_running() && plan.gift.is_none() {
        let color = BackgroundColor(theme.palette.shade.with_alpha(1.0));
        p.spawn((full_screen(), color, Show::new(Act::Veil, 0.3), Pickable::IGNORE));
    }
    p.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            top: px(0),
            bottom: px(0),
            right: px(SIDE),
            padding: UiRect {
                left: px(34),
                right: px(24),
                top: px(24),
                bottom: px(BUTTONS + 14.0),
            },
            justify_content: JustifyContent::SpaceBetween,
            ..column(theme.gap)
        },
        Pickable::IGNORE,
    ))
    .with_children(|p| {
        // A new thing grows from its own middle, and not from the middle of the row.
        let title = Node { align_items: AlignItems::FlexStart, ..column(6.0) };
        p.spawn((title, Pickable::IGNORE)).with_children(|p| {
            let title = match &result.exercise {
                Some(_) => result.item.clone(),
                None => finished(&result.item),
            };
            let (text, shadow) = theme.light_text(TextStyle::Title, title);
            let (text, mut font, color) = text;
            // Large text needs the space for the item.
            font.font_size = FontSize::Rem(if v.grow() > 1.3 { 1.6 } else { 2.6 });
            p.spawn((text, font, color, shadow, Show::new(Act::Pop, plan.title), Pickable::IGNORE));
            news(p, v);
            if let Some(line) = v.leather_used.0.as_ref().filter(|_| !is_short && v.more.0) {
                let text = theme.light_text(TextStyle::Body, line.clone());
                p.spawn((text, Show::new(Act::Appear, plan.goals), Pickable::IGNORE));
            }
        });
        if result.picture.is_some() && !is_short {
            let mut picture =
                p.spawn(picture(theme, result.picture.as_ref(), percent(100), px(440)));
            // With large text, the picture gives its space to the text.
            picture.entry::<Node>().and_modify(|mut node| {
                node.flex_shrink = 1.0;
                node.min_height = px(120);
            });
        }
        if result.exercise.is_none() {
            notes(p, v);
        }
    });
    if v.stages.shop && result.exercise.is_none() && !result.practice {
        let strap = Node {
            position_type: PositionType::Absolute,
            right: px(SIDE + 14.0),
            top: px(-8),
            padding: UiRect { left: px(6), right: px(20), top: px(22), bottom: px(12) },
            border_radius: BorderRadius::bottom(px(16)),
            ..default()
        };
        p.spawn((strap, Skin::sewn(Hide::Dark, 5), shadow(5.0), Pickable::IGNORE))
            .with_children(|p| coins(p, theme, &v.purse));
    }
    // The numbers of each part of the work come only when the player asks.
    let is_full = v.more.0 || result.exercise.is_some();
    let side = Node {
        position_type: PositionType::Absolute,
        right: px(EDGE),
        top: px(EDGE),
        bottom: if is_full { px(BUTTONS) } else { auto() },
        max_height: px(v.canvas.0.y - EDGE - BUTTONS),
        width: px(SIDE - EDGE),
        padding: UiRect::axes(px(34), px(28)),
        ..column(theme.gap)
    };
    p.spawn((dark_panel(side), Show::new(Act::FromRight, plan.panel))).with_children(|p| {
        scroll_column(p, theme, "result", 14.0, |p| {
            if !v.level_result.stars.is_empty() && result.exercise.is_none() {
                stars(p, &v.level_result.stars, &plan.stars);
            }
            quality(p, v);
            // An item from the shelf has no points.
            if is_full && v.level_result.id.is_some() && v.score_result.points > 0 {
                points(p, v);
            }
            match &result.exercise {
                Some(exercise) => {
                    let node = Node {
                        padding: UiRect::axes(px(20), px(18)),
                        flex_shrink: 0.0,
                        ..column(theme.gap)
                    };
                    p.spawn(paper_sheet(node)).with_children(|p| findings(p, theme, exercise));
                }
                None if is_full => {
                    parts(p, v);
                    goals(p, theme, &v.level_result.stars, &plan.stars);
                }
                None => {}
            }
        });
    });
    if v.reveal.is_running() {
        let place = Node {
            position_type: PositionType::Absolute,
            right: px(EDGE + 12.0),
            bottom: px(EDGE + 14.0),
            ..default()
        };
        p.spawn((place, Pickable::IGNORE))
            .with_child(theme.soft_light_text(TextStyle::Body, "Click to see all"));
    } else {
        buttons(p, v);
    }
}

/// Three large stars. The one in the middle is larger. `times`: when each earned star lands.
fn stars(p: &mut ChildSpawnerCommands, all: &[Star], times: &[f32]) {
    // The earned stars are first, so the row fills from the left.
    let earned = all.iter().filter(|star| star.earned).count();
    let node = Node {
        justify_content: JustifyContent::Center,
        align_items: AlignItems::FlexStart,
        column_gap: px(14),
        min_height: px(112),
        flex_shrink: 0.0,
        ..default()
    };
    p.spawn(node).with_children(|p| {
        let middle = (all.len() as f32 - 1.0) * 0.5;
        for i in 0..all.len() {
            let side = i as f32 - middle;
            let size = if side == 0.0 { 110.0 } else { 90.0 };
            let low = if side == 0.0 { 0.0 } else { 14.0 };
            let turn =
                UiTransform::from_rotation(Rot2::degrees(side.signum() * side.abs().ceil() * 9.0));
            let place = Node { width: px(size), height: px(size), ..default() };
            let place = Node { margin: UiRect::top(px(low)), ..place };
            p.spawn((place, turn)).with_children(|p| {
                p.spawn(star(size, false, Ground::Dark));
                if i < earned {
                    let at = times.get(i).copied().unwrap_or(0.0);
                    sparks(p, size, at + 0.14, if i == 2 { 22 } else { 11 });
                    let mut gold = p.spawn(star(size, true, Ground::Dark));
                    gold.insert(Show::new(Act::Land, at));
                    gold.entry::<Node>()
                        .and_modify(|mut node| node.position_type = PositionType::Absolute);
                }
            });
        }
    });
}

/// Small lights that fly away from the middle of a square with this size.
fn sparks(p: &mut ChildSpawnerCommands, size: f32, at: f32, count: usize) {
    for i in 0..count {
        let turn = i as f32 / count as f32 * std::f32::consts::TAU + 0.3;
        // Different ways and sizes, but the same each time.
        let far = size * (0.62 + 0.38 * ((i * 7 % 5) as f32 / 4.0));
        let width = 5.0 + (i * 3 % 4) as f32 * 2.0;
        let node = Node {
            position_type: PositionType::Absolute,
            left: px((size - width) * 0.5),
            top: px((size - width) * 0.5),
            width: px(width),
            height: px(width),
            border_radius: BorderRadius::MAX,
            ..default()
        };
        let way = Vec2::from_angle(turn) * far;
        let place = UiTransform { scale: Vec2::ZERO, ..default() };
        let color = BackgroundColor(crate::theme::GOLD);
        p.spawn((node, place, color, Show::new(Act::Spark(way), at), Pickable::IGNORE));
    }
}

fn quality(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let result = &v.result;
    let node = Node { justify_content: JustifyContent::Center, flex_shrink: 0.0, ..row(16.0) };
    p.spawn(node).with_children(|p| {
        let gold = theme.palette.gold;
        let text = theme.light_text_in(TextStyle::Figure, Weight::Bold, gold, "0");
        let mut text = p.spawn(text);
        if result.exercise.is_some() {
            text.insert(Enter::new(Way::Count(result.quality.into()), 0.1));
        } else {
            text.insert(Show::new(Act::Count(result.quality.into()), v.reveal.plan.quality));
        }
        p.spawn(Node { flex_shrink: 1.0, ..column(0.0) }).with_children(|p| {
            p.spawn(theme.light_text(TextStyle::Body, "Quality"));
            p.spawn(theme.light_text(TextStyle::Heading, praise(result.quality)));
            let before = match &result.exercise {
                Some(exercise) => Some(exercise.best_before),
                // An item from the shelf is not new.
                None => v.level_result.id.as_ref().map(|_| v.level_result.best_before),
            };
            if let Some(before) = before.filter(|_| v.more.0 || result.exercise.is_some()) {
                let line = compared(result.quality, before);
                p.spawn(theme.light_text(TextStyle::Small, line));
            }
        });
        if let Some(at) = v.reveal.plan.best.filter(|_| v.level_result.is_new_best()) {
            badge(p, theme, "New best", at);
        }
    });
}

/// The points of the combos, and the longest combo.
fn points(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let score = &v.score_result;
    let gold = theme.palette.gold;
    let is_best = score.best_before.is_some_and(|best| best < score.points);
    let line = match score.best_before {
        _ if is_best => "Your new best score".into(),
        Some(best) => format!("Your best: {}", with_spaces(best)),
        None => format!("{} of {} perfect", score.perfect, score.beats),
    };
    let node =
        Node { justify_content: JustifyContent::SpaceBetween, flex_shrink: 0.0, ..row(16.0) };
    p.spawn(node).with_children(|p| {
        p.spawn(column(0.0)).with_children(|p| {
            let text = theme.light_text_in(TextStyle::Heading, Weight::Bold, gold, "0 points");
            p.spawn((text, Show::new(Act::Count(score.points), v.reveal.plan.quality)));
            p.spawn(if is_best {
                theme.light_text_in(TextStyle::Small, Weight::Strong, gold, line)
            } else {
                theme.light_text(TextStyle::Small, line)
            });
        });
        p.spawn(Node { align_items: AlignItems::FlexEnd, ..column(0.0) }).with_children(|p| {
            let combo = format!("{} in a row", score.best_combo);
            p.spawn(theme.light_text(TextStyle::Heading, combo));
            p.spawn(theme.light_text(TextStyle::Small, "Longest combo"));
        });
    });
}

/// A small red label that hits the leather a little turned.
fn badge(p: &mut ChildSpawnerCommands, theme: &Theme, text: &str, at: f32) {
    let node = Node {
        padding: UiRect::axes(px(12), px(6)),
        border_radius: BorderRadius::all(px(8)),
        flex_shrink: 0.0,
        ..default()
    };
    let turn = UiTransform::from_rotation(Rot2::degrees(-7.0));
    p.spawn((node, turn, Skin::sewn(Hide::Red, 3), shadow(4.0), Show::new(Act::Land, at)))
        .with_child(theme.light_text(TextStyle::Name, text));
}

fn compared(quality: u8, before: Option<u8>) -> String {
    match before {
        None => "This is your first time.".into(),
        Some(best) if best < quality => {
            format!("Your new best: {} better than before.", quality - best)
        }
        Some(best) => format!("Your best: {best}."),
    }
}

fn parts(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let (_, practise) = v.result.feedback();
    p.spawn(Node { flex_shrink: 0.0, ..column(5.0) }).with_children(|p| {
        for part in &v.result.parts {
            p.spawn(row(12.0)).with_children(|p| {
                let name = Node { width: percent(28), flex_shrink: 0.0, ..default() };
                let cream = theme.palette.cream;
                p.spawn(name).with_child(theme.light_text_in(
                    TextStyle::Body,
                    Weight::Strong,
                    cream,
                    part.name.clone(),
                ));
                bar(p, Ground::Dark, part.value, practise == Some(part));
                let value = Node {
                    width: percent(10),
                    justify_content: JustifyContent::End,
                    flex_shrink: 0.0,
                    ..default()
                };
                p.spawn(value)
                    .with_child(theme.light_text(TextStyle::Name, part.value.to_string()));
            });
        }
    });
}

/// The goals of the level. A goal gets its star together with the large one, and not before.
fn goals(p: &mut ChildSpawnerCommands, theme: &Theme, stars: &[Star], times: &[f32]) {
    let mut times = times.iter().copied();
    p.spawn(Node { flex_shrink: 0.0, ..column(4.0) }).with_children(|p| {
        for one in stars {
            let text = if one.earned {
                theme.light_text(TextStyle::Body, one.goal.clone())
            } else {
                theme.soft_light_text(TextStyle::Body, one.goal.clone())
            };
            const SIZE: f32 = 23.0;
            p.spawn(Node { flex_shrink: 0.0, ..row(8.0) }).with_children(|p| {
                p.spawn(star(SIZE, false, Ground::Dark)).with_children(|p| {
                    if one.earned {
                        let mut gold = p.spawn(star(SIZE, true, Ground::Dark));
                        gold.insert(Show::new(Act::Pop, times.next().unwrap_or(0.0)));
                        gold.entry::<Node>().and_modify(|mut node| {
                            node.position_type = PositionType::Absolute;
                        });
                    }
                });
                p.spawn(Node { flex_shrink: 1.0, ..default() }).with_child(text);
            });
        }
    });
}

/// What is new, and the goals that are near.
fn news(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let result = &v.level_result;
    if result.id.is_none() {
        return;
    }
    let plan = &v.reveal.plan;
    let mut times = plan.news.iter().copied();
    let mut next = || times.next().unwrap_or(0.0);
    let line = || (row(10.0), Pickable::IGNORE);
    if !result.new_things.is_empty() {
        let text = format!("New in your workshop: {}", names(&result.new_things));
        let gold = theme.palette.gold;
        p.spawn((line(), Show::new(Act::Pop, next()))).with_children(|p| {
            p.spawn(star(28.0, true, Ground::Dark));
            p.spawn(theme.light_text_in(TextStyle::Heading, Weight::Bold, gold, text));
        });
    }
    if let Some(swatch) = &result.swatch {
        p.spawn((line(), Show::new(Act::Pop, next()))).with_children(|p| {
            p.spawn(round_picture(swatch.picture.as_ref(), 40.0));
            p.spawn(column(0.0)).with_children(|p| {
                let name = format!("New leather: {}", swatch.leather);
                p.spawn(theme.light_text(TextStyle::Name, name));
                p.spawn(theme.light_text(TextStyle::Small, set_line(swatch)));
            });
        });
    }
    // Two cards or more need the space of this line.
    let has_order = v.result.order.is_some();
    let cards =
        result.finds.len() + usize::from(!result.opened.is_empty()) + usize::from(has_order);
    let badge = v.goals.near.first().filter(|_| cards < 2);
    for goal in result.goals.iter().chain(badge).filter(|_| v.more.0) {
        p.spawn((line(), Show::new(Act::Appear, plan.goals)))
            .with_children(|p| near_goal(p, theme, goal, plan.goals + 0.2));
    }
}

fn set_line(swatch: &NewSwatch) -> String {
    let NewSwatch { set, done, all, .. } = swatch;
    if done == all { format!("{set}: complete") } else { format!("{set}: {done} of {all}") }
}

/// A row of stitches that grows by the part of this item.
fn near_goal(p: &mut ChildSpawnerCommands, theme: &Theme, goal: &NearGoal, at: f32) {
    const STITCHES: usize = 10;
    let bar = Node { width: px(118), height: px(18), flex_shrink: 0.0, ..default() };
    let row = |done| Skin::row(done, goal.all, STITCHES, Ground::Dark);
    let mut entity = p.spawn((bar, row(goal.done)));
    if let (Skin::Row { done: from, .. }, Skin::Row { done: to, .. }) =
        (row(goal.before), row(goal.done))
    {
        entity.insert(Show::new(Act::Sew(from, to), at));
    }
    p.spawn(Node { flex_shrink: 1.0, ..default() })
        .with_child(theme.light_text(TextStyle::Body, goal.text.clone()));
}

/// The square middle of the picture of a leather.
pub(super) const LEATHER_MIDDLE: Rect =
    Rect { min: Vec2::new(160.0, 0.0), max: Vec2::new(352.0, 192.0) };

/// The middle of a picture in a round brass frame.
fn round_picture(image: Option<&Handle<Image>>, size: f32) -> impl Bundle {
    let node = Node {
        width: px(size),
        height: px(size),
        border: UiRect::all(px(2)),
        border_radius: BorderRadius::MAX,
        flex_shrink: 0.0,
        ..default()
    };
    let color = if image.is_some() { Color::WHITE } else { crate::theme::TAN };
    let image = ImageNode { image: image.cloned().unwrap_or_default(), color, ..default() };
    let image = image.with_rect(LEATHER_MIDDLE);
    (node, image, BorderColor::all(crate::theme::GOLD), Pickable::IGNORE)
}

/// A paper card below the item.
fn note<'a>(
    p: &'a mut ChildSpawnerCommands,
    theme: &Theme,
    width: f32,
    title: String,
    content: impl FnOnce(&mut ChildSpawnerCommands),
) -> EntityCommands<'a> {
    let node = Node {
        width: px(width),
        padding: UiRect { left: px(20), right: px(24), top: px(14), bottom: px(14) },
        border_radius: BorderRadius::new(px(6), px(24), px(6), px(6)),
        ..column(4.0)
    };
    let mut card = p.spawn(paper_sheet(node));
    card.with_children(|p| {
        p.spawn(rivet(auto(), px(10), px(10), auto()));
        p.spawn(theme.text(TextStyle::Heading, title));
        content(p);
    });
    card
}

/// Papers below the item: the surprises, what is open now, and what the item is worth.
fn notes(p: &mut ChildSpawnerCommands, v: &Views) {
    let level = &v.level_result;
    let plan = &v.reveal.plan;
    let node = Node { align_items: AlignItems::FlexEnd, flex_shrink: 0.0, ..wrapped_row(14.0) };
    p.spawn((node, Pickable::IGNORE)).with_children(|p| {
        // The parcel of a customer takes the place of the other papers.
        if let Some(gift) = v.result.sale.as_ref().and_then(|sale| sale.gift.as_ref()) {
            // The thanks stay where the price was.
            worth(p, v);
            return self::find(p, v, gift, plan.gift.unwrap_or(0.0));
        }
        // The customer is first, so the price is visible in a small window too.
        let has_order = v.result.order.is_some();
        if has_order {
            worth(p, v);
        }
        for (i, find) in level.finds.iter().enumerate() {
            self::find(p, v, find, plan.finds.get(i).copied().unwrap_or(0.0));
        }
        if !level.opened.is_empty() && (v.more.0 || has_space_for_opened(v)) {
            opened(p, v, plan.opened.unwrap_or(0.0));
        }
        if has_order {
            return;
        }
        if v.more.0 && level.finds.is_empty() && level.opened.is_empty() {
            practise(p, v);
        }
        worth(p, v);
    });
}

/// The papers stay in one row. The next screen shows the new items too, so this paper can go.
fn has_space_for_opened(v: &Views) -> bool {
    let finds = v.level_result.finds.len() as f32 * 254.0;
    let price = if v.result.order.is_some() { 314.0 } else { 214.0 };
    finds + price + OPENED <= v.canvas.0.x - SIDE - 58.0
}

fn practise(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let (title, text) = match v.result.feedback() {
        (_, Some(part)) => {
            (format!("Practise next: {}", part.name.to_lowercase()), part.practise.clone())
        }
        (Some(part), None) => ("You did this well".into(), part.good.clone()),
        (None, None) => return,
    };
    note(p, theme, 352.0, title, |p| {
        p.spawn(theme.text(TextStyle::Body, text));
    })
    .insert(Show::new(Act::Appear, v.reveal.plan.price));
}

/// The price, and after the sale the thanks. The coins fly from here.
fn worth(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let result = &v.result;
    let plan = &v.reveal.plan;
    let price_row = |p: &mut ChildSpawnerCommands, price: u32| {
        p.spawn(row(9.0)).with_children(|p| {
            p.spawn(coin(30.0));
            let text = theme.text(TextStyle::Title, "0 coins");
            p.spawn((text, Show::new(Act::Count(price), plan.pay)));
        });
    };
    let mut card = if let Some(sale) = &result.sale {
        let width = if sale.thanks.is_some() { 340.0 } else { 200.0 };
        note(p, theme, width, "Sold".into(), |p| {
            price_row(p, sale.price);
            if let Some(thanks) = &sale.thanks {
                p.spawn(row(12.0)).with_children(|p| {
                    let mut face = p.spawn(face(sale.face.as_ref(), sale.happy, 72.0));
                    if sale.happy {
                        face.insert(Arrive::new(Way::Hop, 0.0));
                    }
                    p.spawn(Node { flex_shrink: 1.0, ..default() })
                        .with_child(theme.text(TextStyle::Name, thanks.clone()));
                });
            }
        })
    } else if let Some(order) = &result.order {
        let width = if v.grow() > 1.3 { 440.0 } else { 300.0 };
        note(p, theme, width, format!("{} pays", order.customer), |p| {
            p.spawn(row(14.0)).with_children(|p| {
                let happy = order.goal.as_ref().is_some_and(|goal| goal.met == Some(true));
                p.spawn(Node { width: px(72), height: px(72), ..default() }).with_children(|p| {
                    p.spawn(face(order.face.as_ref(), false, 72.0));
                    // The customer smiles when the bonus goal lands.
                    if let Some(at) = plan.wishes.last().filter(|_| happy) {
                        let mut smile = p.spawn(face(order.face.as_ref(), true, 72.0));
                        smile.insert(Show::new(Act::Pop, *at));
                        smile
                            .entry::<Node>()
                            .and_modify(|mut node| node.position_type = PositionType::Absolute);
                    }
                });
                p.spawn(column(0.0)).with_children(|p| {
                    price_row(p, order.price);
                    if let Some(price) = result.price.filter(|price| *price < order.price) {
                        p.spawn(theme.soft_text(TextStyle::Small, format!("The shop: {price}")));
                    }
                });
            });
            super::orders::wish_list(p, theme, &order.wishes, &plan.wishes);
            if let Some(goal) = &order.goal {
                let mut goal = super::orders::goal(p, theme, goal);
                if let Some(at) = plan.wishes.last() {
                    goal.insert(Show::new(Act::Land, *at));
                }
            }
        })
    } else if let Some(price) = result.price {
        note(p, theme, 200.0, "It is worth".into(), |p| price_row(p, price))
    } else {
        return;
    };
    card.insert((CoinSource, Show::new(Act::Appear, plan.price)));
}

/// The new levels, as patches that come one after the other.
fn opened(p: &mut ChildSpawnerCommands, v: &Views, at: f32) {
    const PATCH: f32 = 58.0;
    const MOST: usize = 8;
    let theme = &v.theme;
    let level = &v.level_result;
    let title = level.opened_group.as_ref().map_or_else(
        || "New levels are open".into(),
        |group| format!("Open now: {}", group.to_lowercase()),
    );
    let is_tight = v.result.order.is_some() && !level.finds.is_empty();
    note(p, theme, if is_tight { 200.0 } else { OPENED }, title, |p| {
        p.spawn(Node { padding: UiRect::vertical(px(4)), ..wrapped_row(8.0) }).with_children(|p| {
            for (i, id) in level.opened_items.iter().take(MOST).enumerate() {
                let node = Node {
                    width: px(PATCH),
                    height: px(PATCH),
                    border_radius: BorderRadius::MAX,
                    align_items: AlignItems::Center,
                    justify_content: JustifyContent::Center,
                    flex_shrink: 0.0,
                    ..default()
                };
                let show = Show::new(Act::Land, at + 0.2 + 0.07 * i as f32);
                p.spawn((node, Skin::sewn(Hide::Tan, 4), shadow(3.0), show)).with_children(|p| {
                    if let Some(cutout) = v.cutouts.items.get(id) {
                        p.spawn(cutout_in(cutout, Vec2::splat(PATCH * 1.1)));
                    }
                });
            }
        });
        if level.opened_items.is_empty() {
            p.spawn(theme.text(TextStyle::Body, format!("{}.", names(&level.opened))));
        }
        if let Some(news) = &level.news {
            p.spawn(theme.text(TextStyle::Name, news.clone()));
        }
    })
    .insert(Show::new(Act::Appear, at));
}

/// A surprise. First it is a closed parcel.
fn find(p: &mut ChildSpawnerCommands, v: &Views, find: &FindView, at: f32) {
    let theme = &v.theme;
    const WIDTH: f32 = 240.0;
    let open = at + PARCEL_SECONDS;
    p.spawn((Node { width: px(WIDTH), ..default() }, Pickable::IGNORE)).with_children(|p| {
        note(p, theme, WIDTH, find.title.clone(), |p| {
            p.spawn(row(12.0)).with_children(|p| {
                match &find.picture {
                    FindPicture::Coins => _ = p.spawn(coin(52.0)),
                    FindPicture::Leather(image) => {
                        p.spawn(round_picture(image.as_ref(), 62.0));
                    }
                    FindPicture::Finish(finish) => super::collection::small_tool(p, finish, 62.0),
                }
                p.spawn(Node { flex_shrink: 1.0, ..default() })
                    .with_child(theme.text(TextStyle::Body, find.text.clone()));
            });
            if let FindPicture::Finish(finish) = &find.picture {
                if v.collection.finishes.iter().any(|one| one.id == finish.id && one.chosen) {
                    p.spawn(theme.soft_text(TextStyle::Body, "Your tools have it now."));
                } else {
                    let action = UiAction::UseFinish(Some(finish.id.clone()));
                    button(p, theme, ButtonLook::Normal, "Use it").insert(Do::Send(action));
                }
            }
        })
        .insert(Show::new(Act::Pop, open));
        let middle = Node {
            position_type: PositionType::Absolute,
            left: px(WIDTH * 0.5 - 55.0),
            bottom: px(4),
            width: px(110),
            height: px(110),
            ..default()
        };
        p.spawn((middle, Pickable::IGNORE)).with_children(|p| {
            sparks(p, 110.0, open, 18);
            parcel(p, at);
        });
    });
}

/// Brown paper with a red strap.
fn parcel(p: &mut ChildSpawnerCommands, at: f32) {
    let node = Node {
        width: percent(100),
        height: percent(88),
        margin: UiRect::top(auto()),
        border_radius: BorderRadius::all(px(12)),
        ..default()
    };
    let hidden = UiTransform { scale: Vec2::ZERO, ..default() };
    p.spawn((node, hidden, Skin::sewn(Hide::Tan, 6), shadow(8.0), Show::new(Act::Parcel, at)))
        .with_children(|p| {
            let strap = |left, top, width, height| Node {
                position_type: PositionType::Absolute,
                left,
                top,
                width,
                height,
                ..default()
            };
            let red = Skin::leather(Hide::Red);
            p.spawn((strap(px(46), px(0), px(18), percent(100)), red));
            p.spawn((strap(px(0), px(40), percent(100), px(18)), red));
            let mut buckle = p.spawn(coin(30.0));
            buckle.entry::<Node>().and_modify(|mut node| {
                node.position_type = PositionType::Absolute;
                (node.left, node.top) = (px(40), px(34));
            });
        });
}

/// The first names of a long list.
fn names(all: &[String]) -> String {
    const MOST: usize = 4;
    let first: Vec<String> = all.iter().take(MOST).map(|name| name.to_lowercase()).collect();
    match all.len().saturating_sub(MOST) {
        0 => first.join(", "),
        more => format!("{} and {more} more", first.join(", ")),
    }
}

fn buttons(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let result = &v.result;
    let node = Node {
        position_type: PositionType::Absolute,
        left: px(34),
        right: px(EDGE),
        bottom: px(EDGE),
        justify_content: JustifyContent::SpaceBetween,
        ..row(theme.gap)
    };
    p.spawn((node, Pickable::IGNORE)).with_children(|p| {
        // What the player does with the item is at the left. The way forward is at the right.
        let mut main: Vec<(String, Do)> = Vec::new();
        p.spawn((wrapped_row(12.0), Pickable::IGNORE)).with_children(|p| {
            let mut normal = |name: &str, control: Do| {
                button(p, theme, ButtonLook::Normal, name).insert(control);
            };
            let again = Do::Send(UiAction::MakeAgain);
            if result.exercise.is_some() {
                normal("Other exercises", Do::Go(Place::Exercises));
                return main.push(("Again".into(), again));
            }
            if result.practice {
                normal("Leave", Do::Go(Place::Choose));
                return main.push(("Again".into(), again));
            }
            // A sold item is not on the shelf.
            let is_here = result.sale.is_none();
            if let Some(price) = result.price.filter(|_| is_here && v.stages.shop) {
                normal(&format!("Sell for {}", coins_text(price)), Do::Send(UiAction::Sell));
            }
            if v.more.0 {
                if is_here {
                    normal("See your shelf", Do::Send(UiAction::PutOnShelf));
                    normal("Photo", Do::Send(UiAction::SavePhoto));
                }
                normal("Make again", again);
            }
            more_button(p, v);
            let mut normal = |name: &str, control: Do| {
                button(p, theme, ButtonLook::Normal, name).insert(control);
            };
            let next = v.level_result.next.as_deref().and_then(|id| v.catalog.item(id));
            let next = match next {
                Some(item) => (format!("Next: {}", item.name), Do::NextLevel(item.id.clone())),
                None => ("All levels".into(), Do::Go(Place::Choose)),
            };
            if result.sale.as_ref().is_some_and(|sale| sale.face.is_some()) {
                normal(&next.0, next.1);
                main.push(("Next order".into(), Do::Go(Place::Orders)));
            } else if let Some(order) = &result.order {
                normal(&next.0, next.1);
                main.push((format!("Give to {}", order.customer), Do::Send(order.action())));
            } else {
                main.push(next);
            }
        });
        for (name, control) in main {
            let mut entity = button(p, theme, ButtonLook::Main, &name);
            entity.insert(control);
            entity.entry::<Node>().and_modify(|mut node| {
                node.min_height = px(58);
                node.min_width = px(230);
            });
        }
    });
}

/// The text of the marks on the leather: one good thing, and the changes with their numbers.
fn findings(p: &mut ChildSpawnerCommands, theme: &Theme, exercise: &ExerciseResult) {
    let part = || Node { flex_shrink: 0.0, ..column(8.0) };
    if let Some(good) = &exercise.good {
        p.spawn(part()).with_children(|p| {
            p.spawn(theme.text(TextStyle::Name, "You did this well"));
            finding(p, |p| {
                if exercise.good_is_marked {
                    number(p, theme, 0);
                }
                p.spawn(Node { flex_shrink: 1.0, ..default() })
                    .with_child(theme.text(TextStyle::Body, good.clone()));
            });
        });
    }
    if exercise.changes.is_empty() {
        p.spawn(part()).with_child(theme.text(TextStyle::Body, "There is nothing to change."));
        return;
    }
    p.spawn(part()).with_children(|p| {
        let title = if exercise.changes.len() == 1 { "Change this" } else { "Change this first" };
        for (i, change) in exercise.changes.iter().enumerate() {
            match i {
                0 => drop(p.spawn(theme.text(TextStyle::Name, title))),
                1 => drop(p.spawn(theme.text(TextStyle::Name, "Then change this"))),
                _ => {}
            }
            finding(p, |p| {
                number(p, theme, i + 1);
                p.spawn(Node { flex_shrink: 1.0, ..column(2.0) }).with_children(|p| {
                    p.spawn(theme.text(TextStyle::Body, change.text.clone()));
                    let next = theme.palette.ink;
                    let text = change.change.clone();
                    p.spawn(theme.text_in(TextStyle::Body, Weight::Strong, next, text));
                });
            });
        }
    });
}

/// A mark of the leather with its text.
fn finding(p: &mut ChildSpawnerCommands, content: impl FnOnce(&mut ChildSpawnerCommands)) {
    let node = Node {
        column_gap: px(12),
        align_items: AlignItems::FlexStart,
        flex_shrink: 0.0,
        ..default()
    };
    p.spawn(node).with_children(content);
}

/// The names of gloves and boots are plural.
fn finished(item: &str) -> String {
    let is = if item.ends_with('s') { "are" } else { "is" };
    format!("Your {} {is} finished", item.to_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_result_is_compared_with_the_best() {
        assert_eq!(compared(80, None), "This is your first time.");
        assert_eq!(compared(80, Some(73)), "Your new best: 7 better than before.");
        assert_eq!(compared(73, Some(80)), "Your best: 80.");
    }

    #[test]
    fn a_long_list_shows_the_first_names() {
        let all = ["Belt", "Tote", "Vest", "Clutch", "Gloves"].map(String::from);
        assert_eq!(names(&all[..2]), "belt, tote");
        assert_eq!(names(&all), "belt, tote, vest, clutch and 1 more");
    }

    #[test]
    fn the_title_fits_one_thing_and_two_things() {
        assert_eq!(finished("Satchel"), "Your satchel is finished");
        assert_eq!(finished("Ankle boots"), "Your ankle boots are finished");
    }
}
