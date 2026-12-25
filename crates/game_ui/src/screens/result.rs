//! The finished item: its stars, its quality and one thing to practise.

use super::*;
use crate::action::UiAction;
use crate::enter::{Enter, Way};
use crate::follow::praise;
use crate::guide::Star;
use crate::widgets::{bar, number, picture, rivet, star};

/// The width of the side with the numbers. The 3D item is in the middle of the space at its left.
pub const SIDE: f32 = 452.0;
/// The height of the row with the buttons.
const BUTTONS: f32 = 92.0;
/// The stars start after this many seconds, one after the other.
const FIRST_STAR: f32 = 0.35;
const NEXT_STAR: f32 = 0.28;

pub(super) fn build(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let result = &v.result;
    // Without a picture, the left side is open and shows the 3D item.
    if result.picture.is_some() {
        p.spawn((full_screen(), Skin::Wood));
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
        // The new thing grows from its own middle, and not from the middle of the row.
        let title = Node { align_items: AlignItems::FlexStart, ..column(4.0) };
        p.spawn((title, Pickable::IGNORE)).with_children(|p| {
            let title = match &result.exercise {
                Some(_) => result.item.clone(),
                None => finished(&result.item),
            };
            let (text, shadow) = theme.light_text(TextStyle::Title, title);
            let (text, mut font, color) = text;
            // Large text needs the space for the item.
            font.font_size = FontSize::Rem(if v.grow() > 1.3 { 1.6 } else { 2.6 });
            p.spawn((text, font, color, shadow, Pickable::IGNORE));
            things(p, v);
            if let Some(line) = &v.leather_used.0 {
                p.spawn((theme.light_text(TextStyle::Body, line.clone()), Pickable::IGNORE));
            }
        });
        if result.picture.is_some() {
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
    let side = Node {
        position_type: PositionType::Absolute,
        right: px(EDGE),
        top: px(EDGE),
        bottom: px(BUTTONS),
        width: px(SIDE - EDGE),
        padding: UiRect::axes(px(34), px(28)),
        ..column(theme.gap)
    };
    p.spawn(dark_panel(side)).with_children(|p| {
        scroll_column(p, theme, "result", 14.0, |p| {
            if !v.level_result.stars.is_empty() && result.exercise.is_none() {
                stars(p, &v.level_result.stars);
            }
            quality(p, v);
            match &result.exercise {
                Some(exercise) => {
                    let node = Node {
                        padding: UiRect::axes(px(20), px(18)),
                        flex_shrink: 0.0,
                        ..column(theme.gap)
                    };
                    p.spawn(paper_sheet(node)).with_children(|p| findings(p, theme, exercise));
                }
                None => {
                    parts(p, v);
                    goals(p, theme, &v.level_result.stars);
                }
            }
        });
    });
    buttons(p, v);
}

/// Three large stars. The one in the middle is larger.
fn stars(p: &mut ChildSpawnerCommands, all: &[Star]) {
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
                    let mut gold = p.spawn(star(size, true, Ground::Dark));
                    gold.insert(Enter::new(Way::Pop, FIRST_STAR + NEXT_STAR * i as f32));
                    gold.entry::<Node>()
                        .and_modify(|mut node| node.position_type = PositionType::Absolute);
                }
            });
        }
    });
}

fn quality(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let result = &v.result;
    let node = Node { justify_content: JustifyContent::Center, flex_shrink: 0.0, ..row(16.0) };
    p.spawn(node).with_children(|p| {
        let gold = theme.palette.gold;
        let text = theme.light_text_in(TextStyle::Figure, Weight::Bold, gold, "0");
        p.spawn((text, Enter::new(Way::Count(result.quality.into()), 0.1)));
        p.spawn(Node { flex_shrink: 1.0, ..column(0.0) }).with_children(|p| {
            p.spawn(theme.light_text(TextStyle::Body, "Quality"));
            p.spawn(theme.light_text(TextStyle::Heading, praise(result.quality)));
            let before = match &result.exercise {
                Some(exercise) => Some(exercise.best_before),
                // An item from the shelf is not new.
                None => v.level_result.id.as_ref().map(|_| v.level_result.best_before),
            };
            if let Some(before) = before {
                let line = compared(result.quality, before);
                p.spawn(theme.light_text(TextStyle::Small, line));
            }
        });
    });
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

fn goals(p: &mut ChildSpawnerCommands, theme: &Theme, stars: &[Star]) {
    p.spawn(Node { flex_shrink: 0.0, ..column(4.0) }).with_children(|p| {
        for one in stars {
            let text = if one.earned {
                theme.light_text(TextStyle::Body, one.goal.clone())
            } else {
                theme.soft_light_text(TextStyle::Body, one.goal.clone())
            };
            super::choose::goal(p, one, Ground::Dark, text);
        }
    });
}

/// The new things of the workshop, or how many stars the next one needs.
fn things(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    if v.level_result.id.is_none() {
        return;
    }
    let new = &v.level_result.new_things;
    if !new.is_empty() {
        let line = format!("New in your workshop: {}", names(new));
        let gold = theme.palette.gold;
        p.spawn((
            theme.light_text_in(TextStyle::Heading, Weight::Bold, gold, line),
            Pickable::IGNORE,
            Enter::new(Way::Pop, FIRST_STAR + NEXT_STAR * 3.0),
        ));
    } else if let Some(thing) = v.levels.next_thing() {
        let line = super::choose::missing_stars(thing, v.levels.earned());
        p.spawn((theme.light_text(TextStyle::Body, line), Pickable::IGNORE));
    }
}

/// Papers below the item: what to practise, and what the player gets.
fn notes(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let result = &v.result;
    let (good, practise) = result.feedback();
    let node =
        Node { align_items: AlignItems::FlexEnd, flex_shrink: 0.0, ..wrapped_row(theme.gap) };
    p.spawn((node, Pickable::IGNORE)).with_children(|p| {
        let mut note = |title: String, content: &dyn Fn(&mut ChildSpawnerCommands)| {
            let node = Node {
                width: px(352),
                padding: UiRect { left: px(22), right: px(34), top: px(16), bottom: px(16) },
                border_radius: BorderRadius::new(px(6), px(24), px(6), px(6)),
                ..column(4.0)
            };
            p.spawn(paper_sheet(node)).with_children(|p| {
                p.spawn(rivet(auto(), px(12), px(12), auto()));
                p.spawn(theme.text(TextStyle::Heading, title));
                content(p);
            });
        };
        let body = |text: &str| theme.text(TextStyle::Body, text);
        match (good, practise) {
            (_, Some(part)) => note(format!("Practise next: {}", part.name.to_lowercase()), &|p| {
                p.spawn(body(&part.practise));
            }),
            (Some(part), None) => note("You did this well".into(), &|p| {
                p.spawn(body(&part.good));
            }),
            (None, None) => {}
        }
        if let Some(order) = &result.order {
            note(format!("{} pays {} coins", order.customer, order.price), &|p| {
                super::orders::wish_list(p, theme, &order.wishes);
                if let Some(price) = result.price {
                    p.spawn(body(&format!("The shop pays {price} coins.")));
                }
            });
            return;
        }
        let opened = &v.level_result.opened;
        let title = match (opened.is_empty(), result.price) {
            (_, Some(price)) => format!("It is worth {price} coins"),
            (false, None) => "New levels are open".into(),
            (true, None) => "You did this well".into(),
        };
        let good = good.filter(|_| practise.is_some());
        if opened.is_empty() && good.is_none() && result.price.is_none() {
            return;
        }
        note(title, &|p| {
            if !opened.is_empty() {
                p.spawn(body(&format!("You can now make: {}.", names(opened))));
                if let Some(news) = &v.level_result.news {
                    p.spawn(theme.text(TextStyle::Name, news.clone()));
                }
            } else if let Some(good) = good {
                p.spawn(body(&good.good));
            }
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
            normal("See your shelf", Do::Send(UiAction::PutOnShelf));
            if result.price.is_some() && v.stages.shop {
                normal("Sell", Do::Send(UiAction::Sell));
            }
            normal("Photo", Do::Send(UiAction::SavePhoto));
            normal("Make again", again);
            let next = v.level_result.next.as_deref().and_then(|id| v.catalog.item(id));
            let next = match next {
                Some(item) => (format!("Next: {}", item.name), Do::NextLevel(item.id.clone())),
                None => ("All levels".into(), Do::Go(Place::Choose)),
            };
            if let Some(order) = &result.order {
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
