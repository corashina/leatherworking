//! Rush mode: the clock and the points above the bench, and the screen between two rounds.

use super::*;
use crate::action::UiAction;
use crate::combo::with_spaces;
use crate::enter::{Enter, Way};
use crate::follow::{Covers, MouseGoesThrough};
use crate::goals::badge;
use crate::rush::{
    ClockFigure, ClockRow, DailyGain, LAST_SECONDS, PointsFigure, PowerRow, RushResult,
    RushSpecial, SpecialColor, clock_row, full_seconds, power_row,
};
use crate::widgets::star;

const BAR: f32 = 620.0;
/// The space for the figures of the clock. It does not change with the number.
const CLOCK: f32 = 150.0;
/// The plate with the combo is above this place.
const POWER_TOP: f32 = 146.0;
const POWER_LEFT: f32 = 20.0;
const CARD: f32 = 640.0;
/// The card with the challenge of today.
const TODAY: f32 = 372.0;
const FIRST_STAR: f32 = 0.45;
const NEXT_STAR: f32 = 0.22;

/// The bench in a round. The middle stays free for the work, and nothing here takes the mouse.
pub(super) fn build_bar(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let rush = &v.rush;
    let is_new = v.shown_piece.0 != rush.piece_number();
    if let Some(power) = &rush.power {
        show_power(p, v, power);
    }
    p.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: px(0),
            right: px(0),
            top: px(10),
            align_items: AlignItems::Center,
            ..column(0.0)
        },
        MouseGoesThrough,
        Pickable::IGNORE,
    ))
    .with_children(|p| {
        let bar = Node {
            width: px(BAR * v.grow().min(1.5)),
            padding: UiRect::axes(px(30), px(12)),
            ..column(2.0)
        };
        p.spawn(dark_panel(bar)).with_children(|p| {
            p.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..row(8.0) })
                .with_children(|p| {
                    let side = Node { flex_basis: px(0), flex_grow: 1.0, ..column(0.0) };
                    p.spawn(side.clone()).with_children(|p| {
                        p.spawn(theme.soft_light_text(TextStyle::Small, "Points"));
                        let (text, font, _) =
                            theme.text(TextStyle::Title, with_spaces(v.rush_clock.points));
                        let mut points =
                            p.spawn((PointsFigure, text, font, TextColor(theme.palette.gold)));
                        if is_new && rush.pieces > 0 {
                            points.insert(Enter::new(Way::Pop, 0.0));
                        }
                    });
                    let seconds = v.rush_clock.left_s;
                    let (text, mut font, _) =
                        theme.text(TextStyle::Figure, full_seconds(seconds).to_string());
                    font.font_size = FontSize::Rem(3.6);
                    let color = TextColor(theme.clock_color(seconds <= LAST_SECONDS));
                    let middle = TextLayout { justify: Justify::Center, ..default() };
                    let node = Node { min_width: px(CLOCK), ..default() };
                    p.spawn((ClockFigure, node, text, font, color, middle));
                    p.spawn(Node { align_items: AlignItems::FlexEnd, ..side }).with_children(|p| {
                        let level = if rush.is_final {
                            "Final piece".into()
                        } else {
                            format!("Level {}", rush.level)
                        };
                        p.spawn(theme.light_text(TextStyle::Heading, level));
                        let (done, all) = rush.in_level;
                        let node = Node { width: px(104), height: px(18), ..default() };
                        p.spawn((node, Skin::Row { all, done, on: Ground::Dark, weak: false }));
                    });
                });
            let node = Node { width: percent(100), height: px(18), ..default() };
            p.spawn((ClockRow, node, clock_row(v.rush_clock.left_s)));
        });
        if rush.verb.is_empty() {
            return;
        }
        let paper = Node {
            margin: UiRect::top(px(-6)),
            padding: UiRect { left: px(26), right: px(26), top: px(12), bottom: px(8) },
            border_radius: BorderRadius::bottom(px(18)),
            ..row(16.0)
        };
        let mut paper = p.spawn((paper_sheet(paper), Covers::Top, ZIndex(-1)));
        if is_new {
            paper.insert(Enter::new(Way::Drop, 0.0));
        }
        paper.with_children(|p| {
            if let Some(special) = &rush.special {
                show_special(p, v, special);
            }
            let mark = theme.palette.mark;
            p.spawn(theme.text_in(TextStyle::Title, Weight::Bold, mark, rush.verb.clone()));
            p.spawn(theme.text(TextStyle::Body, rush.hint.clone()));
        });
    });
}

/// A tag in the colour of the leather.
fn show_special(p: &mut ChildSpawnerCommands, v: &Views, special: &RushSpecial) {
    let theme = &v.theme;
    let (back, ink) = match special.color {
        SpecialColor::Gold => (theme.palette.gold, theme.palette.ink),
        SpecialColor::Blue => (Color::srgb_u8(32, 74, 130), theme.palette.cream),
        SpecialColor::Red => (theme.palette.mark, theme.palette.cream),
    };
    let node = Node {
        padding: UiRect::axes(px(14), px(4)),
        border_radius: BorderRadius::all(px(6)),
        ..row(8.0)
    };
    p.spawn((node, BackgroundColor(back))).with_children(|p| {
        p.spawn(theme.text_in(TextStyle::Heading, Weight::Bold, ink, special.name.clone()));
        p.spawn(theme.text_in(TextStyle::Heading, Weight::Bold, ink, special.gives.clone()));
    });
}

/// The open power, below the combo.
fn show_power(p: &mut ChildSpawnerCommands, v: &Views, power: &str) {
    let theme = &v.theme;
    let place = Node {
        position_type: PositionType::Absolute,
        left: px(POWER_LEFT),
        top: px(POWER_TOP),
        ..default()
    };
    p.spawn((place, MouseGoesThrough, Pickable::IGNORE)).with_children(|p| {
        let panel = Node {
            padding: UiRect::axes(px(24), px(16)),
            align_items: AlignItems::Center,
            ..column(4.0)
        };
        p.spawn(dark_panel(panel)).with_children(|p| {
            let gold = theme.palette.gold;
            p.spawn(theme.light_text_in(TextStyle::Heading, Weight::Bold, gold, power));
            let node = Node { width: px(150), height: px(18), ..default() };
            p.spawn((PowerRow, node, power_row(&v.rush_clock)));
        });
    });
}

/// The screen before the first round, and after each round.
pub(super) fn build(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    p.spawn((Node { width: percent(100), height: percent(100), ..column(12.0) }, Pickable::IGNORE))
        .with_children(|p| {
            place_buttons(p, theme, &v.stages, Place::Rush);
            let space = Node {
                flex_grow: 1.0,
                min_height: px(0),
                justify_content: JustifyContent::Center,
                padding: UiRect { left: px(EDGE), right: px(EDGE), bottom: px(EDGE), ..default() },
                ..row(EDGE)
            };
            p.spawn((space, Pickable::IGNORE)).with_children(|p| {
                let card = Node {
                    width: px(CARD * v.grow().min(1.3)),
                    flex_shrink: 1.0,
                    max_height: percent(100),
                    padding: UiRect::axes(px(44), px(30)),
                    ..column(theme.gap)
                };
                let mut card = p.spawn(dark_panel(card));
                if v.rush.result.is_some() {
                    card.insert(Enter::new(Way::Drop, 0.0));
                }
                card.with_children(|p| {
                    scroll_column(p, theme, "rush", 14.0, |p| match &v.rush.result {
                        Some(result) => show_result(p, v, result),
                        None => rules(p, v),
                    });
                    show_next(p, v);
                    let name = if v.rush.result.is_some() { "Again" } else { "Start" };
                    button(p, theme, ButtonLook::Main, name)
                        .insert((Do::Send(v.rush.again()), FocusKey("rush start".into())));
                    p.spawn(Node { justify_content: JustifyContent::Center, ..default() })
                        .with_child(theme.soft_light_text(TextStyle::Small, "or press Space"));
                });
                today(p, v);
            });
        });
}

/// The result in the other card is from the challenge of today.
fn shows_daily(v: &Views) -> bool {
    v.rush.result.as_ref().is_some_and(|result| result.daily.is_some())
}

/// The challenge of today, and the nearest goal.
fn today(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    let daily = &v.rush.daily;
    if daily.rules.is_empty() {
        return;
    }
    let gold = theme.palette.gold;
    let card = Node {
        width: px(TODAY * v.grow().min(1.3)),
        max_height: percent(100),
        padding: UiRect::axes(px(30), px(26)),
        flex_shrink: 0.0,
        ..column(theme.gap)
    };
    p.spawn(dark_panel(card)).with_children(|p| {
        scroll_column(p, theme, "today", 12.0, |p| {
            p.spawn(Node { justify_content: JustifyContent::SpaceBetween, ..row(8.0) })
                .with_children(|p| {
                    p.spawn(theme.light_text(TextStyle::Heading, "Today's challenge"));
                    p.spawn(row(3.0)).with_children(|p| {
                        for i in 0..3 {
                            p.spawn(star(24.0, i < daily.stars, Ground::Dark));
                        }
                    });
                });
            let paper = Node { padding: UiRect::axes(px(18), px(12)), ..column(6.0) };
            p.spawn(paper_sheet(paper)).with_children(|p| {
                for rule in &daily.rules {
                    p.spawn(column(0.0)).with_children(|p| {
                        let mark = theme.palette.mark;
                        let name = rule.name.clone();
                        p.spawn(theme.text_in(TextStyle::Name, Weight::Bold, mark, name));
                        p.spawn(theme.text(TextStyle::Small, rule.rule.clone()));
                    });
                }
            });
            let best = match daily.best {
                Some(best) => format!("Best today: {}", with_spaces(best)),
                None => "The same pieces for the full day.".into(),
            };
            p.spawn(theme.light_text(TextStyle::Body, best));
            stamps(p, v);
        });
        let (name, action) = if shows_daily(v) {
            ("New Rush round", UiAction::StartRush)
        } else if daily.best.is_some() {
            ("Beat your best", UiAction::StartDaily)
        } else {
            ("Play it", UiAction::StartDaily)
        };
        button(p, theme, ButtonLook::Normal, name)
            .insert((Do::Send(action), FocusKey("rush daily".into())));
        let line = format!("Tomorrow: {}", daily.tomorrow);
        p.spawn(theme.soft_light_text(TextStyle::Small, line));
        if let Some(goal) = &v.goals.near_rush {
            let node = Node { padding: UiRect::top(px(6)), ..column(4.0) };
            p.spawn(node).with_children(|p| {
                p.spawn(theme.light_text_in(TextStyle::Small, Weight::Bold, gold, "Next goal"));
                p.spawn(theme.light_text(TextStyle::Small, goal.text.clone()));
                let bar = Node { width: percent(100), height: px(18), ..default() };
                p.spawn((bar, Skin::row(goal.done, goal.all, 20, Ground::Dark)));
            });
            super::goals::open_button(p, v);
        }
    });
}

/// The card with the stamps. A new stamp lands on its place.
fn stamps(p: &mut ChildSpawnerCommands, v: &Views) {
    const SIZE: f32 = 38.0;
    let theme = &v.theme;
    let daily = &v.rush.daily;
    let gain = v.rush.result.as_ref().and_then(|result| result.daily.as_ref());
    let is_new = gain.is_some_and(|gain| gain.stamp_coins.is_some());
    p.spawn(Node { flex_shrink: 0.0, ..column(5.0) }).with_children(|p| {
        p.spawn(row(9.0)).with_children(|p| {
            for i in 0..daily.stamps_all {
                let node = Node { width: px(SIZE), height: px(SIZE), ..default() };
                p.spawn((node, Skin::Socket { on: Ground::Dark })).with_children(|p| {
                    if i < daily.stamps {
                        let node = Node { width: percent(100), height: percent(100), ..default() };
                        let mut stamp = p.spawn(node);
                        stamp.with_children(|p| badge(p, 4, SIZE, true));
                        if is_new && i + 1 == daily.stamps {
                            stamp.insert(Enter::new(Way::Pop, 1.1));
                        }
                    }
                });
            }
        });
        let line = match gain {
            Some(DailyGain { reward: Some(reward), .. }) => reward.title.clone(),
            Some(DailyGain { stamp_coins: Some(coins), .. }) if *coins > 0 => {
                format!("New stamp: +{coins} coins")
            }
            _ => format!("One stamp each day you play. Full card: {}", daily.reward),
        };
        let is_reward = gain.is_some_and(|gain| gain.reward.is_some());
        p.spawn(if is_new || is_reward {
            theme.light_text_in(TextStyle::Name, Weight::Bold, theme.palette.gold, line)
        } else {
            theme.soft_light_text(TextStyle::Small, line)
        });
    });
}

fn rules(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    middle(p).with_children(|p| {
        p.spawn(theme.light_text(TextStyle::Title, "Rush"));
        p.spawn(
            theme.light_text(TextStyle::Heading, "Small pieces. One action each. Beat the clock."),
        );
    });
    // The stars of the best round.
    stars(p, v, v.rush.best.map_or(0, |best| stars_of(best.points, &v.rush.goals)));
    let paper = Node { padding: UiRect::axes(px(24), px(16)), flex_shrink: 0.0, ..column(6.0) };
    p.spawn(paper_sheet(paper)).with_children(|p| {
        for line in [
            "Each complete piece gives points and more time.",
            "Exact work in a row makes a combo, up to ×5.",
            "Look for gold pieces, clock pieces and gifts.",
            "A large final piece comes at the end.",
        ] {
            p.spawn(theme.text(TextStyle::Body, line));
        }
    });
    if let Some(best) = v.rush.best {
        middle(p).with_child(theme.light_text(TextStyle::Heading, best_line(best.points)));
    }
}

/// The rule of the next round, so the player knows before the round what is different.
fn show_next(p: &mut ChildSpawnerCommands, v: &Views) {
    let theme = &v.theme;
    if shows_daily(v) {
        let line = "Again: the same pieces. Can you beat it?";
        middle(p).with_child(theme.light_text(TextStyle::Body, line));
        return;
    }
    let Some(next) = &v.rush.next else { return };
    middle(p).with_children(|p| {
        let line = format!("Next round: {}", next.name);
        let gold = theme.palette.gold;
        p.spawn(theme.light_text_in(TextStyle::Heading, Weight::Bold, gold, line));
        p.spawn(theme.light_text(TextStyle::Body, next.rule.clone()));
    });
}

fn best_line(points: u32) -> String {
    format!("Your best: {}", with_spaces(points))
}

fn show_result(p: &mut ChildSpawnerCommands, v: &Views, result: &RushResult) {
    let theme = &v.theme;
    if result.daily.is_some() {
        middle(p).with_child(theme.light_text(TextStyle::Heading, "Today's challenge"));
    }
    stars(p, v, result.stars);
    middle(p).with_children(|p| {
        let (text, font, _) = theme.text(TextStyle::Figure, with_spaces(result.points));
        p.spawn((text, font, TextColor(theme.palette.gold), Enter::new(Way::Pop, 0.1)));
        let best = match &result.daily {
            Some(_) => v.rush.daily.best,
            None => v.rush.best.map(|best| best.points),
        };
        let best = best.unwrap_or(result.points);
        let line = match result.best_before {
            _ if result.is_new_best() => "New best!".into(),
            None if result.daily.is_some() => "Your first round today.".into(),
            None => "Your first round. Can you beat it?".into(),
            Some(_) if best > result.points => {
                format!("{} to your best", with_spaces(best - result.points))
            }
            Some(_) => best_line(best),
        };
        let mut line = p.spawn(theme.light_text(TextStyle::Heading, line));
        if result.is_new_best() {
            line.insert(Enter::new(Way::Hop, 0.7));
        }
    });
    let paper = Node {
        padding: UiRect::axes(px(26), px(14)),
        justify_content: JustifyContent::SpaceBetween,
        flex_shrink: 0.0,
        ..wrapped_row(18.0)
    };
    p.spawn(paper_sheet(paper)).with_children(|p| {
        let time = format!("{} s", result.seconds.round() as u32);
        let final_piece = result.did_final.then(|| ("Final piece", "Done".to_string()));
        let values = [
            ("Pieces", result.pieces.to_string()),
            ("Perfect", result.perfect.to_string()),
            ("Special", result.specials.to_string()),
            ("Best combo", result.best_combo.to_string()),
            ("Level", result.level.to_string()),
            ("Time", time),
        ];
        for (name, value) in values.into_iter().chain(final_piece) {
            p.spawn(Node { align_items: AlignItems::Center, ..column(0.0) }).with_children(|p| {
                p.spawn(theme.text(TextStyle::Title, value));
                p.spawn(theme.soft_text(TextStyle::Small, name));
            });
        }
    });
}

fn middle<'a>(p: &'a mut ChildSpawnerCommands) -> EntityCommands<'a> {
    p.spawn(Node { align_items: AlignItems::Center, flex_shrink: 0.0, ..column(4.0) })
}

/// The stars that these points give.
fn stars_of(points: u32, goals: &[u32]) -> u8 {
    goals.iter().filter(|goal| points >= **goal).count() as u8
}

/// The three stars with their points. The earned stars come one after the other.
fn stars(p: &mut ChildSpawnerCommands, v: &Views, earned: u8) {
    let theme = &v.theme;
    let node = Node {
        justify_content: JustifyContent::Center,
        column_gap: px(34),
        flex_shrink: 0.0,
        ..default()
    };
    p.spawn(node).with_children(|p| {
        for (i, goal) in v.rush.goals.iter().enumerate() {
            p.spawn(Node { align_items: AlignItems::Center, ..column(4.0) }).with_children(|p| {
                let place = Node { width: px(78), height: px(78), ..default() };
                p.spawn(place).with_children(|p| {
                    p.spawn(star(78.0, false, Ground::Dark));
                    if i < usize::from(earned) {
                        let mut gold = p.spawn(star(78.0, true, Ground::Dark));
                        gold.insert(Enter::new(Way::Pop, FIRST_STAR + NEXT_STAR * i as f32));
                        gold.entry::<Node>()
                            .and_modify(|mut node| node.position_type = PositionType::Absolute);
                    }
                });
                p.spawn(theme.soft_light_text(TextStyle::Small, with_spaces(*goal)));
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_best_round_keeps_its_stars() {
        let goals = [5_000, 50_000, 300_000];
        let stars = [0, 4_999, 5_000, 52_340, 300_000].map(|points| stars_of(points, &goals));
        assert_eq!(stars, [0, 0, 1, 2, 3]);
    }
}
