//! The customer on the bench: the face, the wishes, and short lines while the player works. A new
//! customer who comes into the workshop has a small sign.
//!
//! A wish can change many times in one second, so it does not build the screen again.

use bevy::prelude::*;
use bevy::ui::Val2;

use crate::enter::{Enter, Way};
use crate::follow::{InStack, PATCH, PATCH_LEFT};
use crate::guide::{CustomerCame, CustomerSays, CustomerView};
use crate::screen::{Panel, Place, Screens};
use crate::skin::{Ground, Hide, Skin};
use crate::theme::{TextStyle, Theme, Weight};
use crate::widgets::{column, face, paper_sheet, row, shadow};

/// The diameter of the face.
const FACE: f32 = 66.0;
/// The row has this many stitches at most.
const STITCHES: usize = 15;
/// A line stays for this time, and longer when it has more letters.
const LINE_SECONDS: f32 = 2.2;
const LETTER_SECONDS: f32 = 0.045;
/// The line goes away to the left in this time.
const LEAVE_SECONDS: f32 = 0.2;

/// The leather plate with the face and the goal.
#[derive(Component)]
pub(crate) struct CustomerCard;

/// The parts of the card that change.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CardPart {
    Face,
    Goal,
    Row,
}

/// The paper with the line of the customer.
#[derive(Component)]
pub(crate) struct Line {
    left: f32,
    happy: bool,
}

/// The wish with a number. It has its own line, because it changes during the work.
fn goal_line(view: &CustomerView) -> String {
    match (view.met, view.all) {
        (true, _) => format!("{}: done!", view.goal),
        (false, 0) => view.goal.clone(),
        (false, all) => format!("{} of {}", view.done.min(all), view.goal),
    }
}

fn goal_row(view: &CustomerView) -> Skin {
    let (done, all) = if view.met { (1, 1) } else { (view.done.min(view.all), view.all.max(1)) };
    Skin::row(done as usize, all as usize, STITCHES, Ground::Dark)
}

fn goal_color(theme: &Theme, view: &CustomerView) -> Color {
    if view.met { theme.palette.gold } else { theme.palette.cream }
}

#[expect(clippy::too_many_arguments, reason = "each part of the card changes by itself")]
pub(crate) fn show_card(
    mut commands: Commands,
    theme: Res<Theme>,
    screens: Res<Screens>,
    view: Res<CustomerView>,
    lines: Query<&Line>,
    mut shown: Local<(CustomerView, bool)>,
    mut cards: Query<(Entity, &mut Node), With<CustomerCard>>,
    mut parts: Query<(
        Entity,
        &CardPart,
        Option<&mut Text>,
        Option<&mut TextColor>,
        Option<&mut Skin>,
        Option<&mut ImageNode>,
    )>,
) {
    let here = view.on && screens.place() == Place::Bench;
    let happy = view.met || lines.iter().any(|line| line.happy);
    let is_other =
        (&view.name, &view.goal, &view.wishes) != (&shown.0.name, &shown.0.goal, &shown.0.wishes);
    let Some((card, mut node)) = cards.iter_mut().next() else {
        if here {
            *shown = (view.clone(), happy);
            spawn_card(&mut commands, &theme, &view, happy);
        }
        return;
    };
    if !here || is_other {
        commands.entity(card).despawn();
        return;
    }
    // The help has the same place.
    let display = if screens.is_open(Panel::Help) { Display::None } else { Display::Flex };
    if node.display != display {
        node.display = display;
    }
    if *view == shown.0 && happy == shown.1 {
        return;
    }
    let now_met = view.met && !shown.0.met;
    let now_happy = happy && !shown.1;
    *shown = (view.clone(), happy);
    for (entity, part, text, color, skin, image) in &mut parts {
        match part {
            CardPart::Face => {
                let rect = view.face.as_ref().map(|face| face.rect(happy));
                if let Some(mut image) = image.filter(|image| image.rect != rect) {
                    image.rect = rect;
                }
                if now_happy || now_met {
                    commands.entity(entity).insert(Enter::new(Way::Hop, 0.0));
                }
            }
            CardPart::Goal => {
                let new = goal_line(&view);
                if let Some(mut text) = text.filter(|text| text.0 != new) {
                    text.0 = new;
                }
                color.into_iter().for_each(|mut color| color.0 = goal_color(&theme, &view));
                if now_met {
                    commands.entity(entity).insert(Enter::new(Way::Pop, 0.0));
                }
            }
            CardPart::Row => {
                if let Some(mut skin) = skin {
                    skin.set_if_neq(goal_row(&view));
                }
            }
        }
    }
}

fn spawn_card(commands: &mut Commands, theme: &Theme, view: &CustomerView, happy: bool) {
    let node = Node {
        position_type: PositionType::Absolute,
        left: px(PATCH_LEFT),
        width: px(PATCH),
        padding: UiRect::axes(px(16), px(12)),
        border_radius: BorderRadius::all(px(16)),
        ..column(5.0)
    };
    let card = (node, Skin::sewn(Hide::Dark, 7), shadow(8.0), GlobalZIndex(1), Pickable::IGNORE);
    let place = (CustomerCard, InStack::Customer, Enter::new(Way::Pop, 0.0));
    commands.spawn((card, place)).with_children(|p| {
        p.spawn((row(12.0), Pickable::IGNORE)).with_children(|p| {
            p.spawn((face(view.face.as_ref(), happy, FACE), CardPart::Face));
            let side = Node { flex_shrink: 1.0, ..column(0.0) };
            p.spawn((side, Pickable::IGNORE)).with_children(|p| {
                p.spawn((theme.light_text(TextStyle::Name, view.name.clone()), Pickable::IGNORE));
                for wish in &view.wishes {
                    p.spawn((theme.light_text(TextStyle::Small, wish.clone()), Pickable::IGNORE));
                }
                if !view.goal.is_empty() {
                    let (style, color) = (TextStyle::Small, goal_color(theme, view));
                    let goal = theme.light_text_in(style, Weight::Strong, color, goal_line(view));
                    p.spawn((goal, CardPart::Goal, Pickable::IGNORE));
                }
            });
        });
        if view.all > 0 {
            let node = Node { width: percent(100), height: px(16), ..default() };
            p.spawn((node, goal_row(view), CardPart::Row, Pickable::IGNORE));
        }
    });
}

/// Shows the last line of the customer on a small paper below the card.
pub(crate) fn show_lines(
    mut commands: Commands,
    time: Res<Time<Real>>,
    theme: Res<Theme>,
    screens: Res<Screens>,
    view: Res<CustomerView>,
    mut new: MessageReader<CustomerSays>,
    mut lines: Query<(Entity, &mut Line, &mut UiTransform)>,
) {
    let here = view.on && screens.place() == Place::Bench && !screens.is_open(Panel::Help);
    let new = new.read().last().filter(|_| here);
    for (entity, mut line, mut place) in &mut lines {
        line.left -= time.delta_secs().min(0.1);
        if new.is_some() || line.left <= 0.0 || !here {
            commands.entity(entity).despawn();
        } else if line.left < LEAVE_SECONDS {
            place.translation = Val2::px((line.left - LEAVE_SECONDS) * 1600.0, 0.0);
        }
    }
    let Some(CustomerSays { text, happy }) = new else { return };
    let node = Node {
        position_type: PositionType::Absolute,
        left: px(PATCH_LEFT + 22.0),
        max_width: px(PATCH - 22.0),
        padding: UiRect::axes(px(16), px(10)),
        border_radius: BorderRadius::new(px(4), px(16), px(16), px(16)),
        ..default()
    };
    let left = LINE_SECONDS + LETTER_SECONDS * text.chars().count() as f32;
    let line = (Line { left, happy: *happy }, InStack::Line, Enter::new(Way::Pop, 0.0));
    commands
        .spawn((paper_sheet(node), line, GlobalZIndex(1), Pickable::IGNORE))
        .with_child((theme.text(TextStyle::Name, text.clone()), Pickable::IGNORE));
}

/// The sign of a customer who came during the work.
#[derive(Component)]
pub(crate) struct Visitor {
    left: f32,
}

/// The sign stays for this time.
const VISITOR_SECONDS: f32 = 4.5;

/// A small sign at the top: the face of the new customer, and that the customer waits.
pub(crate) fn show_visitor(
    mut commands: Commands,
    time: Res<Time<Real>>,
    theme: Res<Theme>,
    screens: Res<Screens>,
    mut new: MessageReader<CustomerCame>,
    mut signs: Query<(Entity, &mut Visitor, &mut UiTransform)>,
) {
    let here = screens.place() == Place::Bench;
    let new = new.read().last().filter(|_| here);
    for (entity, mut sign, mut place) in &mut signs {
        sign.left -= time.delta_secs().min(0.1);
        if new.is_some() || sign.left <= 0.0 || !here {
            commands.entity(entity).despawn();
        } else if sign.left < LEAVE_SECONDS {
            place.translation = Val2::px(0.0, (sign.left - LEAVE_SECONDS) * 1000.0);
        }
    }
    let Some(CustomerCame { name, face: picture }) = new else { return };
    let full = Node {
        position_type: PositionType::Absolute,
        top: px(74),
        width: percent(100),
        justify_content: JustifyContent::Center,
        ..default()
    };
    let node = Node {
        padding: UiRect { left: px(10), right: px(22), top: px(8), bottom: px(8) },
        border_radius: BorderRadius::MAX,
        ..row(12.0)
    };
    let sign = (Visitor { left: VISITOR_SECONDS }, UiTransform::default());
    commands.spawn((full, sign, GlobalZIndex(1), Pickable::IGNORE)).with_children(|p| {
        let look = (Skin::sewn(Hide::Red, 6), shadow(7.0), Enter::new(Way::Pop, 0.0));
        p.spawn((node, look, Pickable::IGNORE)).with_children(|p| {
            p.spawn(face(picture.as_ref(), false, 48.0));
            let text = theme.light_text(TextStyle::Name, format!("{name} waits for you"));
            p.spawn((text, Pickable::IGNORE));
        });
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(done: u32, met: bool) -> CustomerView {
        CustomerView { goal: "20 in a row".into(), done, all: 20, met, ..default() }
    }

    #[test]
    fn the_card_counts_to_the_goal() {
        assert_eq!(goal_line(&view(12, false)), "12 of 20 in a row");
        assert_eq!(goal_line(&view(31, true)), "20 in a row: done!");
        let riddle = CustomerView { all: 0, goal: "A crow.".into(), ..view(0, false) };
        assert_eq!(goal_line(&riddle), "A crow.");
    }
}
