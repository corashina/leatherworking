//! The parts above the bench that change without a new screen: the ring at the next place, its
//! arrow, the help bubble and the score of the last step.

use bevy::prelude::*;
use bevy::ui::Val2;

use crate::enter::{Enter, Way};
use crate::guide::{Anchor, GuideView, Levels, NextPlace, StepResult, ToolState};
use crate::nav::GoalsOf;
use crate::screen::{Panel, Place, Screens};
use crate::settings::Settings;
use crate::skin::{Ground, Skin};
use crate::theme::{TextStyle, Theme};
use crate::widgets::{column, dark_panel, row, star};
use crate::{Canvas, FreeSpace, MouseOnUi};

/// The side of the window that a part of the bench screen covers.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Covers {
    Left,
    Top,
    Right,
    Bottom,
}

/// The help panel of the bench. It stays between the other parts.
#[derive(Component)]
pub(crate) struct HelpPlace;

/// The paper with the help of the first play.
#[derive(Component)]
pub(crate) struct BubblePlace {
    pub at: Anchor,
    /// The place above a tool.
    pub left: Option<f32>,
}

#[derive(Component)]
pub(crate) struct NextMark;

#[derive(Component)]
pub(crate) struct ScorePatch {
    left: f32,
}

/// The distance from the border of the window for an arrow to a place outside it.
const BORDER: f32 = 46.0;
const RING: f32 = 64.0;
const ARROW: Vec2 = Vec2::new(54.0, 40.0);
/// The score of a step goes away after this many seconds.
const SCORE_SECONDS: f32 = 6.0;
const GOALS_SECONDS: f32 = 9.0;
const PATCH_TOP: f32 = 206.0;
const EDGE: f32 = 16.0;
/// The space for the arrow between the help paper and its tool.
const ABOVE_TOOL: f32 = 40.0;

type Part<'a> = (&'a Covers, &'a ComputedNode, &'a UiGlobalTransform);

pub(crate) fn find_free_space(
    screens: Res<Screens>,
    scale: Res<UiScale>,
    canvas: Res<Canvas>,
    parts: Query<Part>,
    mut free: ResMut<FreeSpace>,
) {
    let mut space = Rect::from_corners(Vec2::ZERO, canvas.0);
    if screens.place() == Place::Bench {
        for (side, node, place) in &parts {
            // A new part has no size before the layout. Keep the last answer.
            if node.size().x <= 0.0 {
                return;
            }
            let middle = place.translation * node.inverse_scale_factor;
            let half = node.size() * node.inverse_scale_factor * 0.5;
            let (low, high) = (middle - half, middle + half);
            match side {
                Covers::Left => space.min.x = space.min.x.max(high.x),
                Covers::Top => space.min.y = space.min.y.max(high.y),
                Covers::Right => space.max.x = space.max.x.min(low.x),
                Covers::Bottom => space.max.y = space.max.y.min(low.y),
            }
        }
    }
    let new = Rect { min: (space.min * scale.0).round(), max: (space.max * scale.0).round() };
    free.set_if_neq(FreeSpace(new));
}

/// The space in the pixels of the screens.
fn on_canvas(free: &FreeSpace, scale: &UiScale) -> Rect {
    Rect { min: free.0.min / scale.0, max: free.0.max / scale.0 }
}

/// The help stays above the tools, also with large text.
pub(crate) fn place_help(
    free: Res<FreeSpace>,
    scale: Res<UiScale>,
    canvas: Res<Canvas>,
    mut help: Query<&mut Node, With<HelpPlace>>,
) {
    let Ok(mut help) = help.single_mut() else { return };
    let bottom = px(canvas.0.y - on_canvas(&free, &scale).max.y + EDGE);
    if help.bottom != bottom {
        help.bottom = bottom;
    }
}

/// Where a mark goes: in place on the leather, or at the border with the direction in radians.
fn mark_at(at: Vec2, in_view: bool, space: Rect) -> (Vec2, Option<f32>) {
    let inside = space.inflate(-BORDER);
    if in_view && space.contains(at) || inside.is_empty() {
        return (at, None);
    }
    let border = at.clamp(inside.min, inside.max);
    let way = at - space.center();
    (border, Some(way.y.atan2(way.x)))
}

/// The mouse goes through this part and all parts in it to the leather.
#[derive(Component)]
pub(crate) struct MouseGoesThrough;

pub(crate) fn let_mouse_through(
    mut commands: Commands,
    roots: Query<Entity, With<MouseGoesThrough>>,
    children: Query<&Children>,
    parts: Query<(), (With<Node>, Without<Pickable>)>,
) {
    for part in roots.iter().flat_map(|root| children.iter_descendants(root)) {
        if parts.contains(part) {
            commands.entity(part).insert(Pickable::IGNORE);
        }
    }
}

/// The help paper comes back after the mouse button is free for this many seconds.
const HELP_AGAIN: f32 = 1.2;

type IsMark = (With<NextMark>, Without<BubblePlace>);

/// The next place moves with the camera, so this does not build the screen again.
#[expect(clippy::too_many_arguments, reason = "the mark follows the camera, the work and the help")]
pub(crate) fn show_next_place(
    mut commands: Commands,
    screens: Res<Screens>,
    guide: Res<GuideView>,
    next: Res<NextPlace>,
    free: Res<FreeSpace>,
    scale: Res<UiScale>,
    settings: Res<Settings>,
    (mouse, on_ui): (Option<Res<ButtonInput<MouseButton>>>, Res<MouseOnUi>),
    (time, mut hidden): (Res<Time<Real>>, Local<f32>),
    mut marks: Query<(Entity, &mut Node, &mut Skin, &mut UiTransform), IsMark>,
    mut bubbles: Query<(&BubblePlace, &ComputedNode, &mut Node), Without<NextMark>>,
) {
    let space = on_canvas(&free, &scale);
    let place = next.0.map(|place| (place.at / scale.0, place.in_view));
    // Before the player takes a tool, the tool is the next thing, not the place.
    let has_tool = guide.fingers || guide.tools.iter().any(|tool| tool.state == ToolState::InHand);
    let is_working = mouse.is_some_and(|mouse| mouse.pressed(MouseButton::Left));
    // During the work, the paper must not lie on the line.
    *hidden = match is_working && has_tool && !on_ui.0 {
        true => HELP_AGAIN,
        false => *hidden - time.delta_secs(),
    };
    for (bubble, size, mut node) in &mut bubbles {
        let size = size.size() * size.inverse_scale_factor;
        // The help panel tells the same. With large text, there can be too little space.
        let fits =
            size.y + EDGE < space.height() && !screens.is_open(Panel::Help) && *hidden <= 0.0;
        let (left, top) = match fits {
            true => bubble_at(bubble.at, place.map(|p| p.0), size, space),
            false => (-2.0 * size.x - 1000.0, 0.0),
        };
        let left = bubble.left.filter(|_| fits).unwrap_or(left);
        if node.left != px(left) || node.top != px(top) {
            (node.left, node.top) = (px(left), px(top));
        }
    }
    let wanted = place
        .filter(|_| screens.bench_is_active() && has_tool && guide.wrong.is_none() && !is_working);
    let Some((at, in_view)) = wanted else {
        marks.iter().for_each(|(entity, ..)| commands.entity(entity).despawn());
        return;
    };
    let (at, way) = mark_at(at, in_view, space);
    let (size, skin) = match way {
        None => (Vec2::splat(RING), Skin::Ring { moves: !settings.less_motion }),
        Some(_) => (ARROW, Skin::Arrow),
    };
    let turn = UiTransform::from_rotation(Rot2::radians(way.unwrap_or(0.0)));
    let corner = at - size * 0.5;
    let new = Node {
        position_type: PositionType::Absolute,
        left: px(corner.x),
        top: px(corner.y),
        width: px(size.x),
        height: px(size.y),
        ..default()
    };
    if let Some((_, mut node, mut old_skin, mut old_turn)) = marks.iter_mut().next() {
        node.set_if_neq(new);
        old_skin.set_if_neq(skin);
        if *old_turn != turn {
            *old_turn = turn;
        }
    } else {
        // Below the screens, above the leather.
        commands.spawn((NextMark, new, skin, turn, GlobalZIndex(-1), Pickable::IGNORE));
    }
}

/// The left top corner of the help bubble.
fn bubble_at(anchor: Anchor, place: Option<Vec2>, size: Vec2, space: Rect) -> (f32, f32) {
    let middle = space.center().x - size.x * 0.5;
    let (left, top) = match (anchor, place) {
        (Anchor::Work, Some(at)) => {
            // Beside the place, on the side with more space.
            let left = if at.x > space.center().x { at.x - size.x - RING } else { at.x + RING };
            (left, at.y - size.y * 0.5)
        }
        (Anchor::NextStep, _) => (middle, space.min.y + EDGE),
        (Anchor::Tools | Anchor::Work, _) => (middle, space.max.y - size.y - ABOVE_TOOL),
    };
    let low = space.min + EDGE;
    let high = (space.max - size - EDGE).max(low);
    (left.clamp(low.x, high.x).round(), top.clamp(low.y, high.y).round())
}

/// A dark leather patch at the left. It goes away after some seconds.
fn patch(seconds: f32) -> impl Bundle {
    let place = Node {
        position_type: PositionType::Absolute,
        left: px(20),
        top: px(PATCH_TOP),
        width: px(262),
        padding: UiRect::axes(px(24), px(20)),
        border_radius: BorderRadius::all(px(16)),
        ..column(2.0)
    };
    let patch = ScorePatch { left: seconds };
    let mouse = (MouseGoesThrough, Pickable::IGNORE);
    (dark_panel(place), patch, Enter::new(Way::Pop, 0.0), GlobalZIndex(1), mouse)
}

/// The patch stays below the colours and the designs.
pub(crate) fn place_patch(
    parts: Query<Part, Without<ScorePatch>>,
    mut patches: Query<&mut Node, With<ScorePatch>>,
) {
    let left = parts.iter().filter(|(side, ..)| **side == Covers::Left);
    let low = left
        .map(|(_, node, place)| {
            (place.translation.y + node.size().y * 0.5) * node.inverse_scale_factor
        })
        .fold(0.0, f32::max);
    let top = px((low + EDGE).max(PATCH_TOP));
    for mut patch in &mut patches {
        if patch.top != top {
            patch.top = top;
        }
    }
}

/// Shows the goals of the level for some seconds when the work starts.
pub(crate) fn show_goals(
    mut commands: Commands,
    theme: Res<Theme>,
    levels: Res<Levels>,
    mut goals: ResMut<GoalsOf>,
) {
    let Some(id) = goals.0.take() else { return };
    let mut all = levels.groups.iter().flat_map(|group| &group.levels);
    let Some(level) = all.find(|level| level.id == id) else { return };
    commands.spawn(patch(GOALS_SECONDS)).with_children(|p| {
        p.spawn(theme.light_text(TextStyle::Name, format!("Level {}", level.number)));
        for goal in &level.stars {
            p.spawn(row(10.0)).with_children(|p| {
                p.spawn(star(24.0, goal.earned, Ground::Dark));
                p.spawn(Node { flex_shrink: 1.0, ..default() })
                    .with_child(theme.light_text(TextStyle::Small, goal.goal.clone()));
            });
        }
    });
}

/// Shows the score for some seconds after each step.
pub(crate) fn show_score(
    mut commands: Commands,
    time: Res<Time<Real>>,
    theme: Res<Theme>,
    screens: Res<Screens>,
    result: Res<StepResult>,
    mut seen: Local<u32>,
    mut patches: Query<(Entity, &mut ScorePatch, &mut UiTransform)>,
) {
    let is_new = result.count > *seen;
    *seen = result.count;
    let here = screens.place() == Place::Bench;
    for (entity, mut patch, mut place) in &mut patches {
        patch.left -= time.delta_secs().min(0.1);
        if is_new || patch.left <= 0.0 || !here {
            commands.entity(entity).despawn();
        } else if patch.left < 0.25 {
            place.translation = Val2::px((0.25 - patch.left) * 1400.0, 0.0);
        }
    }
    if !(is_new && here) || screens.is_open(Panel::Help) {
        return;
    }
    commands.spawn(patch(SCORE_SECONDS)).with_children(|p| {
        p.spawn(theme.light_text(TextStyle::Name, result.name.clone()));
        p.spawn(row(12.0)).with_children(|p| {
            let (text, mut font, _) = theme.text(TextStyle::Title, "0");
            font.font_size = FontSize::Rem(2.7);
            let gold = TextColor(theme.palette.gold);
            let count = Enter::new(Way::Count(result.score.into()), 0.15);
            p.spawn((text, font, gold, count));
            p.spawn(Node { flex_shrink: 1.0, ..default() })
                .with_child(theme.light_text(TextStyle::Small, praise(result.score)));
        });
        if !result.line.is_empty() {
            p.spawn(theme.light_text(TextStyle::Small, result.line.clone()));
        }
        if let Some(star) = &result.lost_star {
            let line = format!("This star is not possible now: {star}.");
            p.spawn(theme.soft_light_text(TextStyle::Small, line));
        }
    });
}

/// One or two words for a quality.
pub fn praise(quality: u8) -> &'static str {
    match quality {
        95.. => "Master work",
        85.. => "Fine work",
        75.. => "Good work",
        60.. => "Solid work",
        40.. => "It holds together",
        _ => "A start",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SPACE: Rect = Rect { min: Vec2::new(0.0, 150.0), max: Vec2::new(1100.0, 560.0) };

    #[test]
    fn a_visible_place_has_a_ring() {
        assert_eq!(mark_at(Vec2::new(400.0, 300.0), true, SPACE), (Vec2::new(400.0, 300.0), None));
    }

    #[test]
    fn a_place_outside_has_an_arrow_at_the_border() {
        let (at, way) = mark_at(Vec2::new(3000.0, 355.0), false, SPACE);
        assert_eq!(at, Vec2::new(1100.0 - BORDER, 355.0));
        assert!(way.unwrap().abs() < 1e-3, "it points to the right");
        // The tools at the bottom cover this place.
        let (at, way) = mark_at(Vec2::new(550.0, 700.0), true, SPACE);
        assert_eq!(at.y, 560.0 - BORDER);
        assert!((way.unwrap() - std::f32::consts::FRAC_PI_2).abs() < 1e-3, "it points down");
    }

    #[test]
    fn a_bubble_stays_in_the_free_space() {
        let size = Vec2::new(300.0, 120.0);
        for at in [Vec2::ZERO, Vec2::new(900.0, 500.0), Vec2::new(-90.0, 900.0)] {
            for anchor in [Anchor::Work, Anchor::Tools, Anchor::NextStep] {
                let (left, top) = bubble_at(anchor, Some(at), size, SPACE);
                let bubble = Rect::from_corners(vec2(left, top), vec2(left, top) + size);
                assert_eq!(SPACE.intersect(bubble), bubble, "{anchor:?} {at}");
            }
        }
    }

    #[test]
    fn each_quality_has_words() {
        assert_eq!((praise(100), praise(75), praise(0)), ("Master work", "Good work", "A start"));
    }
}
