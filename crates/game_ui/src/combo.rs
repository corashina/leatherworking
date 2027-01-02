//! The live score on the bench: a small leather plate with the points, the multiplier and the combo,
//! and short words at the tool, for example `Perfect +300`.
//!
//! These parts change many times in one second, so they do not build the screen again.

use bevy::prelude::*;
use bevy::ui::Val2;

use crate::FreeSpace;
use crate::enter::{Enter, Way, pop, slow_down};
use crate::follow::{EDGE, InStack, PATCH, PATCH_LEFT, on_canvas};
use crate::guide::{Praise, ScorePop, ScoreView};
use crate::rush::IsGain;
use crate::screen::{Panel, Place, Screens};
use crate::settings::Settings;
use crate::skin::{Ground, Hide, Skin};
use crate::theme::{BLACK, TextStyle, Theme, Weight};
use crate::widgets::{column, row, shadow};

/// The plate has this many stitches at most between two multipliers.
const STITCHES: usize = 15;
/// The diameter of the multiplier.
const DISC: f32 = 58.0;
/// The points count up in about this time.
const COUNT_SECONDS: f32 = 0.18;

/// A word stays this long.
const POP_SECONDS: f32 = 0.95;
const FADE_SECONDS: f32 = 0.35;
const RISE: f32 = 44.0;
/// The distance above the point of the tool. The place of the work stays free.
const ABOVE: f32 = 78.0;
/// A word goes to the left, and the next one to the right.
const BESIDE: f32 = 38.0;
const POP: Vec2 = Vec2::new(300.0, 96.0);
/// The words of a moving tool come this often at most.
const FLOW_SECONDS: f32 = 0.6;
/// A shorter combo ends without a word.
const LONG_COMBO: u32 = 5;

/// The leather plate.
#[derive(Component)]
pub(crate) struct ScorePlate;

/// The parts of the plate that change.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PlatePart {
    Points,
    Disc,
    Multiplier,
    Row,
    Combo,
}

type PlateText<'a> = (Entity, &'a PlatePart, &'a mut Text, &'a mut TextColor);
type PlateNode<'a> =
    (Entity, &'a PlatePart, &'a mut Node, Option<&'a mut Skin>, Option<&'a mut BackgroundColor>);

/// `12450` is `12 450`.
pub fn with_spaces(number: u32) -> String {
    let digits = number.to_string();
    let mut text = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            text.push(' ');
        }
        text.push(digit);
    }
    text
}

fn combo_line(view: &ScoreView) -> String {
    match (view.combo, view.best_combo) {
        (0, 0) => "Start a combo".into(),
        (0, best) => format!("Best: {best} in a row"),
        (combo, _) => format!("{combo} in a row"),
    }
}

/// The stitches to the next multiplier. At the highest multiplier the row is full.
fn combo_row(view: &ScoreView) -> Skin {
    match view.next {
        Some(next) => {
            let (done, all) = (view.combo - view.from, next - view.from);
            Skin::row(done as usize, all as usize, STITCHES, Ground::Dark)
        }
        None => Skin::row(1, 1, STITCHES, Ground::Dark),
    }
}

/// What the plate shows now.
#[derive(Default)]
pub(crate) struct Shown {
    view: ScoreView,
    points: f32,
}

#[expect(clippy::too_many_arguments, reason = "each part of the plate changes by itself")]
pub(crate) fn show_plate(
    mut commands: Commands,
    time: Res<Time<Real>>,
    theme: Res<Theme>,
    screens: Res<Screens>,
    settings: Res<Settings>,
    view: Res<ScoreView>,
    mut shown: Local<Shown>,
    mut plates: Query<(Entity, &mut Node), (With<ScorePlate>, Without<PlatePart>)>,
    mut texts: Query<PlateText>,
    mut nodes: Query<PlateNode, Without<ScorePlate>>,
) {
    let here = view.on && screens.place() == Place::Bench;
    let Some((_, mut plate)) = plates.iter_mut().next() else {
        if here {
            *shown = Shown { points: view.points as f32, view: *view };
            spawn_plate(&mut commands, &theme, &view);
        }
        return;
    };
    if !here {
        plates.iter().for_each(|(plate, _)| commands.entity(plate).despawn());
        return;
    }
    // The help has the same place.
    let display = if screens.is_open(Panel::Help) { Display::None } else { Display::Flex };
    if plate.display != display {
        plate.display = display;
    }

    let target = view.points as f32;
    let points = if settings.less_motion || target < shown.points || target - shown.points < 1.0 {
        target
    } else {
        let part = 1.0 - (-time.delta_secs().min(0.1) / COUNT_SECONDS).exp();
        shown.points + (target - shown.points) * part
    };
    let points_change = points.round() != shown.points.round();
    shown.points = points;
    let changed = *view != shown.view;
    if !points_change && !changed {
        return;
    }
    let (grew, faster) = (view.combo > shown.view.combo, view.multiplier > shown.view.multiplier);
    shown.view = *view;

    for (entity, part, mut text, mut color) in &mut texts {
        let new = match part {
            PlatePart::Points => with_spaces(points.round() as u32),
            PlatePart::Multiplier => format!("×{}", view.multiplier),
            PlatePart::Combo => combo_line(&view),
            PlatePart::Disc | PlatePart::Row => continue,
        };
        if text.0 != new {
            text.0 = new;
        }
        if *part == PlatePart::Combo {
            let new = combo_color(&theme, &view);
            if color.0 != new {
                color.0 = new;
            }
            if grew && view.combo.is_multiple_of(10) {
                commands.entity(entity).insert(Enter::new(Way::Hop, 0.0));
            }
        }
    }
    for (entity, part, mut node, skin, back) in &mut nodes {
        match part {
            PlatePart::Disc => {
                if let Some(mut back) = back {
                    back.set_if_neq(BackgroundColor(disc_color(&theme, view.multiplier)));
                }
                if faster {
                    commands.entity(entity).insert(Enter::new(Way::Pop, 0.0));
                }
            }
            PlatePart::Row => {
                if let Some(mut skin) = skin {
                    skin.set_if_neq(combo_row(&view));
                }
            }
            PlatePart::Points => {
                let display = if view.shows_points { Display::Flex } else { Display::None };
                if node.display != display {
                    node.display = display;
                }
            }
            PlatePart::Multiplier | PlatePart::Combo => {}
        }
    }
}

fn combo_color(theme: &Theme, view: &ScoreView) -> Color {
    if view.combo > 0 { theme.palette.cream } else { theme.palette.soft_cream }
}

/// Without a multiplier the disc is only a dark place in the leather.
fn disc_color(theme: &Theme, multiplier: u32) -> Color {
    if multiplier > 1 { theme.palette.mark } else { BLACK.with_alpha(0.45) }
}

fn spawn_plate(commands: &mut Commands, theme: &Theme, view: &ScoreView) {
    let node = Node {
        position_type: PositionType::Absolute,
        left: px(PATCH_LEFT),
        top: px(EDGE),
        width: px(PATCH),
        padding: UiRect::axes(px(22), px(16)),
        border_radius: BorderRadius::all(px(16)),
        ..column(4.0)
    };
    let plate = (node, Skin::sewn(Hide::Dark, 8), shadow(8.0), GlobalZIndex(1), Pickable::IGNORE);
    commands.spawn((plate, ScorePlate, InStack::Score)).with_children(|p| {
        let top = Node { justify_content: JustifyContent::SpaceBetween, ..row(10.0) };
        p.spawn((top, Pickable::IGNORE)).with_children(|p| {
            p.spawn((column(0.0), Pickable::IGNORE)).with_children(|p| {
                let gold = theme.palette.gold;
                let number = with_spaces(view.points);
                let ((text, mut font, color), shadow) =
                    theme.light_text_in(TextStyle::Title, Weight::Bold, gold, number);
                font.font_size = FontSize::Rem(2.1);
                let display = if view.shows_points { Display::Flex } else { Display::None };
                let node = Node { display, ..default() };
                p.spawn((text, font, color, shadow, node, PlatePart::Points, Pickable::IGNORE));
                let color = combo_color(theme, view);
                let line = combo_line(view);
                p.spawn((
                    theme.light_text_in(TextStyle::Name, Weight::Strong, color, line),
                    PlatePart::Combo,
                    Pickable::IGNORE,
                ));
            });
            let disc = Node {
                width: px(DISC),
                height: px(DISC),
                border: UiRect::all(px(2.5)),
                border_radius: BorderRadius::MAX,
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                flex_shrink: 0.0,
                ..default()
            };
            let look = (
                BackgroundColor(disc_color(theme, view.multiplier)),
                BorderColor::all(theme.palette.gold),
                shadow(2.0),
            );
            p.spawn((disc, look, PlatePart::Disc, Pickable::IGNORE)).with_children(|p| {
                let number = format!("×{}", view.multiplier);
                let (text, mut font, color) =
                    theme.text_in(TextStyle::Title, Weight::Bold, theme.palette.cream, number);
                // The disc does not grow with the text size.
                font.font_size = FontSize::Px(28.0);
                p.spawn((text, font, color, PlatePart::Multiplier, Pickable::IGNORE));
            });
        });
        let node = Node { width: percent(100), height: px(18), ..default() };
        p.spawn((node, combo_row(view), PlatePart::Row, Pickable::IGNORE));
    });
}

/// A word that goes up and away.
#[derive(Component)]
pub(crate) struct Pop {
    age: f32,
}

/// The words of a moving tool that are not on the screen yet.
#[derive(Default)]
pub(crate) struct Waiting {
    next: Option<ScorePop>,
    /// Seconds until the next word.
    pause: f32,
    /// The next word goes to the right.
    right: bool,
}

#[expect(clippy::too_many_arguments, reason = "a word needs its place, its look and its time")]
pub(crate) fn show_pops(
    mut commands: Commands,
    time: Res<Time<Real>>,
    theme: Res<Theme>,
    screens: Res<Screens>,
    free: Res<FreeSpace>,
    scale: Res<UiScale>,
    large: Query<&IsGain>,
    mut new: MessageReader<ScorePop>,
    mut waiting: Local<Waiting>,
) {
    waiting.pause -= time.delta_secs().min(0.1);
    if screens.place() != Place::Bench || has_large_word(&large) {
        new.clear();
        waiting.next = None;
        return;
    }
    let mut ready: Vec<ScorePop> = Vec::new();
    for pop in new.read() {
        let is_calm = pop.flows && pop.new_multiplier.is_none() && pop.praise != Praise::Off;
        let points = waiting.next.take().map_or(0, |old| old.points);
        let joined = ScorePop { points: pop.points + points, ..*pop };
        if is_calm {
            waiting.next = Some(joined);
        } else {
            ready.push(joined);
        }
    }
    if ready.is_empty() && waiting.pause <= 0.0 {
        ready.extend(waiting.next.take());
    }
    let space = on_canvas(&free, &scale);
    for pop in ready {
        waiting.pause = FLOW_SECONDS;
        waiting.right = !waiting.right;
        let side = if waiting.right { BESIDE } else { -BESIDE };
        let middle = pop.at / scale.0 + Vec2::new(side, -ABOVE);
        // With a small free space, the word is in the middle of it.
        let half = (POP * 0.5).min(space.size() * 0.5);
        let middle = middle.clamp(space.min + half, space.max - half);
        spawn_pop(&mut commands, &theme, &pop, middle);
    }
}

/// The large word of a round, for example "Level 2", is at the same place as the work. So the small
/// words wait until it goes away. The player could read neither of them.
fn has_large_word(words: &Query<&IsGain>) -> bool {
    words.iter().any(|word| !word.0)
}

/// The word, its colour and its size in rem.
fn word_of(theme: &Theme, pop: &ScorePop) -> (String, Color, f32) {
    let palette = &theme.palette;
    if let Some(new) = pop.new_multiplier {
        return (format!("×{new}!"), palette.gold, 3.4);
    }
    if pop.ended >= LONG_COMBO {
        return (format!("{} in a row!", pop.ended), palette.cream, 1.8);
    }
    let (color, size) = match pop.praise {
        Praise::Perfect => (palette.gold, 2.2),
        Praise::Great => (palette.cream, 1.8),
        Praise::Good => (palette.cream, 1.4),
        Praise::Off | Praise::None => (palette.soft_cream, 1.15),
    };
    (pop.praise.word().into(), color, size)
}

fn spawn_pop(commands: &mut Commands, theme: &Theme, pop: &ScorePop, middle: Vec2) {
    let corner = middle - POP * 0.5;
    let node = Node {
        position_type: PositionType::Absolute,
        left: px(corner.x.round()),
        top: px(corner.y.round()),
        width: px(POP.x),
        height: px(POP.y),
        align_items: AlignItems::Center,
        justify_content: JustifyContent::FlexEnd,
        ..column(-4.0)
    };
    let (word, color, size) = word_of(theme, pop);
    commands
        .spawn((node, Pop { age: 0.0 }, UiTransform::default(), Pickable::IGNORE))
        .with_children(|p| {
            let mut line = |text: String, color: Color, size: f32| {
                let ((text, mut font, color), _) =
                    theme.light_text_in(TextStyle::Title, Weight::Bold, color, text);
                font.font_size = FontSize::Rem(size);
                // Light leather can be below the word, so the shadow is strong.
                let shadow = TextShadow { offset: Vec2::splat(2.0), color: BLACK.with_alpha(0.9) };
                p.spawn((text, font, color, shadow, Pickable::IGNORE));
            };
            if !word.is_empty() {
                line(word, color, size);
            }
            if pop.points > 0 {
                line(format!("+{}", with_spaces(pop.points)), theme.palette.gold, 1.3);
            }
        });
}

/// The alpha of a word with this age.
fn alpha(age: f32) -> f32 {
    ((POP_SECONDS - age) / FADE_SECONDS).clamp(0.0, 1.0)
}

pub(crate) fn move_pops(
    mut commands: Commands,
    time: Res<Time<Real>>,
    screens: Res<Screens>,
    settings: Res<Settings>,
    large: Query<&IsGain>,
    mut pops: Query<(Entity, &mut Pop, &mut UiTransform, &Children)>,
    mut texts: Query<(&mut TextColor, &mut TextShadow)>,
) {
    let here = screens.place() == Place::Bench && !has_large_word(&large);
    for (entity, mut word, mut place, children) in &mut pops {
        word.age += time.delta_secs().min(0.1);
        if word.age >= POP_SECONDS || !here {
            commands.entity(entity).despawn();
            continue;
        }
        if !settings.less_motion {
            let up = RISE * slow_down(word.age / POP_SECONDS);
            place.translation = Val2::px(0.0, -up);
            place.scale = Vec2::splat(pop((word.age / 0.22).min(1.0)));
        }
        let alpha = alpha(word.age);
        for child in children {
            if let Ok((mut color, mut shadow)) = texts.get_mut(*child)
                && color.0.alpha() != alpha
            {
                color.0.set_alpha(alpha);
                shadow.color.set_alpha(0.9 * alpha);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_numbers_have_spaces() {
        let text = [0, 950, 1000, 12450, 3_588_900].map(with_spaces);
        assert_eq!(text, ["0", "950", "1 000", "12 450", "3 588 900"]);
    }

    #[test]
    fn the_row_fills_until_the_next_multiplier() {
        let view = ScoreView { combo: 10, from: 5, next: Some(15), ..default() };
        assert_eq!(combo_row(&view), Skin::row(5, 10, STITCHES, Ground::Dark));
        let most = ScoreView { combo: 90, from: 60, next: None, ..default() };
        let Skin::Row { all, done, .. } = combo_row(&most) else { panic!() };
        assert_eq!(all, done, "the row is full at the highest multiplier");
    }

    #[test]
    fn the_line_never_blames() {
        let line = |combo, best_combo| combo_line(&ScoreView { combo, best_combo, ..default() });
        assert_eq!(line(0, 0), "Start a combo");
        assert_eq!(line(0, 23), "Best: 23 in a row");
        assert_eq!(line(7, 23), "7 in a row");
    }

    #[test]
    fn a_word_goes_away_at_its_end() {
        assert_eq!((alpha(0.0), alpha(POP_SECONDS)), (1.0, 0.0));
    }
}
