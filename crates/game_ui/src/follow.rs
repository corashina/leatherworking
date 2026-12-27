//! The parts above the bench that change without a new screen: the ring at the next place, its
//! arrow, the help bubble and the score of the last step.

use bevy::prelude::*;
use bevy::ui::Val2;

use crate::combo::{ScorePlate, with_spaces};
use crate::enter::{Enter, Way};
use crate::guide::{GuideView, Levels, NextPlace, StepResult};
use crate::nav::GoalsOf;
use crate::screen::{Panel, Place, Screens};
use crate::settings::Settings;
use crate::skin::{Ground, Skin};
use crate::theme::{TextStyle, Theme, Weight};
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
    /// The place above the tool.
    pub left: f32,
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
/// The space for the arrow between the help paper and its tool.
const ABOVE_TOOLS: f32 = 40.0;
pub(crate) const EDGE: f32 = 16.0;
pub(crate) const PATCH: f32 = 262.0;
pub(crate) const PATCH_LEFT: f32 = 20.0;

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
pub(crate) fn on_canvas(free: &FreeSpace, scale: &UiScale) -> Rect {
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

/// The pictures of all tools in the tool roll.
#[derive(Component)]
pub(crate) struct ToolPictures;

/// The player presses on the leather without a tool, so the tools move.
pub(crate) fn call_for_a_tool(
    mut commands: Commands,
    screens: Res<Screens>,
    guide: Res<GuideView>,
    on_ui: Res<MouseOnUi>,
    mouse: Option<Res<ButtonInput<MouseButton>>>,
    tools: Query<Entity, With<ToolPictures>>,
) {
    let is_press = mouse.is_some_and(|mouse| mouse.just_pressed(MouseButton::Left));
    if is_press && !on_ui.0 && screens.bench_is_active() && !guide.has_tool() {
        for tools in &tools {
            commands.entity(tools).insert(Enter::new(Way::Hop, 0.0));
        }
    }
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
    mouse: Option<Res<ButtonInput<MouseButton>>>,
    mut marks: Query<(Entity, &mut Node, &mut Skin, &mut UiTransform), IsMark>,
    mut bubbles: Query<(&BubblePlace, &ComputedNode, &mut Node), Without<NextMark>>,
) {
    let space = on_canvas(&free, &scale);
    let place = next.0.map(|place| (place.at / scale.0, place.in_view));
    // Before the player takes a tool, the tool is the next thing, not the place.
    let has_tool = guide.has_tool();
    let is_working = mouse.is_some_and(|mouse| mouse.pressed(MouseButton::Left));
    for (bubble, size, mut node) in &mut bubbles {
        let size = size.size() * size.inverse_scale_factor;
        // The help panel tells the same. With large text, there can be too little space.
        let fits = size.y + EDGE < space.height() && !screens.is_open(Panel::Help);
        let left = if fits { bubble.left } else { -2.0 * size.x - 1000.0 };
        let top = (space.max.y - size.y - ABOVE_TOOLS).max(space.min.y + EDGE).round();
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

/// A dark leather patch at the left. It goes away after some seconds.
fn patch(seconds: f32) -> impl Bundle {
    let place = Node {
        position_type: PositionType::Absolute,
        left: px(PATCH_LEFT),
        top: px(EDGE),
        width: px(PATCH),
        padding: UiRect::axes(px(24), px(20)),
        border_radius: BorderRadius::all(px(16)),
        ..column(2.0)
    };
    let patch = ScorePatch { left: seconds };
    let mouse = (MouseGoesThrough, Pickable::IGNORE);
    (dark_panel(place), patch, Enter::new(Way::Pop, 0.0), GlobalZIndex(1), mouse)
}

type IsPatch = (With<ScorePatch>, Without<ScorePlate>);

/// The score is in the top left corner, beside the job, and the patch is below it. They stay below
/// the colours and the designs, and in a small window below the job.
pub(crate) fn place_patch(
    parts: Query<Part, (Without<ScorePatch>, Without<ScorePlate>)>,
    mut plates: Query<(&ComputedNode, &mut Node), With<ScorePlate>>,
    mut patches: Query<&mut Node, IsPatch>,
) {
    let mut low = 0.0_f32;
    for (side, node, place) in &parts {
        let middle = place.translation * node.inverse_scale_factor;
        let half = node.size() * node.inverse_scale_factor * 0.5;
        let is_above = match side {
            Covers::Left => true,
            Covers::Top => middle.x - half.x < PATCH_LEFT + PATCH,
            Covers::Right | Covers::Bottom => false,
        };
        if is_above {
            low = low.max(middle.y + half.y);
        }
    }
    let mut top = low + EDGE;
    for (size, mut plate) in &mut plates {
        if plate.top != px(top) {
            plate.top = px(top);
        }
        if plate.display != Display::None {
            top += size.size().y * size.inverse_scale_factor + EDGE;
        }
    }
    for mut patch in &mut patches {
        if patch.top != px(top) {
            patch.top = px(top);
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
        if result.points > 0 {
            let word = if result.clean { "Clean step! " } else { "" };
            let line = format!("{word}+{}", with_spaces(result.points));
            let gold = theme.palette.gold;
            p.spawn(theme.light_text_in(TextStyle::Name, Weight::Bold, gold, line));
        }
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
    fn each_quality_has_words() {
        assert_eq!((praise(100), praise(75), praise(0)), ("Master work", "Good work", "A start"));
    }
}
