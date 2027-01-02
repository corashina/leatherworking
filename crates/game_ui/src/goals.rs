//! Goals over the full game: what the player does, a badge for each step, and the note that comes when
//! a goal is reached. `app` fills `GoalsView` and sends `GoalReached`. `screens/goals.rs` builds the
//! panel.

use std::collections::VecDeque;

use bevy::ecs::hierarchy::ChildSpawnerCommands;
use bevy::prelude::*;
use bevy::ui::Val2;

use crate::cover::Cover;
use crate::enter::{Enter, Way};
use crate::follow::MouseGoesThrough;
use crate::guide::{FinishView, NearGoal};
use crate::reveal::Reveal;
use crate::rush::{OpenFor, RushView};
use crate::screen::{Place, Screens};
use crate::screens::small_tool;
use crate::settings::Settings;
use crate::theme::{GOLD, RED, TextStyle, Theme, Weight};
use crate::widgets::{coin, column, dark_panel, row, shadow};

/// Each goal has this many steps. Each step gives a badge.
pub const STEPS: usize = 4;

/// See `Panel::Goals`.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct GoalsView {
    pub groups: Vec<GoalGroup>,
    /// The next look for the tools, and the badges that it needs. `None`: the player has all.
    pub look: Option<(FinishView, usize)>,
    /// What is near after the last item or round. The nearest is first.
    pub near: Vec<NearGoal>,
    /// The nearest goal of rush mode.
    pub near_rush: Option<NearGoal>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GoalGroup {
    pub name: String,
    pub goals: Vec<GoalView>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct GoalView {
    /// The next step, or the last one when all are done. For example `Make a combo of 60`.
    pub text: String,
    pub value: u32,
    /// The value for the next badge.
    pub goal: u32,
    /// The badges that the player has, 0..=`STEPS`.
    pub badges: usize,
    /// What the next badge gives. 0 without a shop.
    pub coins: u32,
}

impl GoalsView {
    /// The badges of the player, and all badges.
    pub fn count(&self) -> (usize, usize) {
        let goals = self.groups.iter().flat_map(|group| &group.goals);
        goals.fold((0, 0), |(have, all), goal| (have + goal.badges, all + STEPS))
    }
}

/// The player reached a step of a goal.
#[derive(Message, Clone, Debug, Default, PartialEq)]
pub struct GoalReached {
    pub text: String,
    /// The number of the badge, from 1.
    pub badge: usize,
    pub coins: u32,
    /// This badge also brings a look for the tools.
    pub look: Option<FinishView>,
}

/// The note of a reached goal shows now. It can be many seconds after `GoalReached`. Other crates
/// use it, for example to play a sound.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct GoalShown {
    pub has_coins: bool,
}

const NOTE_SECONDS: f32 = 2.8;
const LOOK_SECONDS: f32 = 4.4;
/// More notes than this become one note. An old save can reach many goals at once.
const MOST_NOTES: usize = 3;
/// The note is below the tabs and below the clock.
const TOP: f32 = 64.0;
/// After a round, the stars are at that place. So the note is in front of the tabs.
const RUSH_TOP: f32 = 2.0;

/// The metal of a badge, from the first step to the last one.
pub fn badge_color(number: usize) -> Color {
    match number {
        1 => Color::srgb_u8(196, 118, 66),
        2 => Color::srgb_u8(196, 202, 210),
        3 => GOLD,
        _ => RED,
    }
}

/// A round badge of metal. A badge that the player does not have is an empty place.
pub(crate) fn badge(p: &mut ChildSpawnerCommands, number: usize, size: f32, owned: bool) {
    let node = Node {
        width: px(size),
        height: px(size),
        border: UiRect::all(px((size * 0.09).max(1.5))),
        border_radius: BorderRadius::MAX,
        align_items: AlignItems::Center,
        justify_content: JustifyContent::Center,
        flex_shrink: 0.0,
        ..default()
    };
    let color = badge_color(number);
    let dark = Color::BLACK.with_alpha(0.22);
    if !owned {
        let line = BorderColor::all(Color::BLACK.with_alpha(0.3));
        p.spawn((node, BackgroundColor(dark), line, Pickable::IGNORE));
        return;
    }
    // The last badge is red with a gold edge.
    let edge = if number >= STEPS { GOLD } else { color.darker(0.18) };
    let look = (BackgroundColor(color), BorderColor::all(edge), shadow(2.0), Pickable::IGNORE);
    p.spawn((node, look)).with_children(|p| {
        // Light on the upper left side.
        let light = Node {
            position_type: PositionType::Absolute,
            left: percent(16),
            top: percent(12),
            width: percent(42),
            height: percent(30),
            border_radius: BorderRadius::MAX,
            ..default()
        };
        p.spawn((light, BackgroundColor(Color::WHITE.with_alpha(0.42)), Pickable::IGNORE));
    });
}

/// A note at the top of the window. It goes away after some seconds.
#[derive(Component)]
pub(crate) struct Note {
    left_s: f32,
}

/// Many goals at once are one note.
fn join(all: &mut VecDeque<GoalReached>) {
    if all.len() <= MOST_NOTES {
        return;
    }
    let looks: Vec<_> = all.iter().filter_map(|one| one.look.clone()).collect();
    let note = GoalReached {
        text: format!("{} goals at once", all.len()),
        badge: all.iter().map(|one| one.badge).max().unwrap_or(1),
        coins: all.iter().map(|one| one.coins).sum(),
        look: looks.into_iter().next_back(),
    };
    *all = VecDeque::from([note]);
}

/// Shows one note after the other. They wait for a round and its stars, for the reveal and for the
/// loading screen.
#[expect(clippy::too_many_arguments, reason = "a note waits for other parts of the screen")]
pub(crate) fn show_reached(
    mut commands: Commands,
    time: Res<Time<Real>>,
    theme: Res<Theme>,
    settings: Res<Settings>,
    (cover, reveal, rush): (Res<Cover>, Res<Reveal>, Res<RushView>),
    (screens, open): (Res<Screens>, Res<OpenFor>),
    (mut new, mut shown): (MessageReader<GoalReached>, MessageWriter<GoalShown>),
    mut waiting: Local<VecDeque<GoalReached>>,
    mut notes: Query<(Entity, &mut Note, &mut UiTransform)>,
) {
    waiting.extend(new.read().cloned());
    for (entity, mut note, mut place) in &mut notes {
        note.left_s -= time.delta_secs().min(0.1);
        if note.left_s <= 0.0 {
            commands.entity(entity).despawn();
        } else if note.left_s < 0.25 && !settings.less_motion {
            place.translation = Val2::px(0.0, (note.left_s - 0.25) * 700.0);
        }
    }
    let at_rush = screens.place() == Place::Rush;
    let stars_fall = at_rush && !open.has_stars();
    if !notes.is_empty() || cover.is_on() || reveal.is_running() || rush.on || stars_fall {
        return;
    }
    join(&mut waiting);
    if let Some(note) = waiting.pop_front() {
        spawn_note(&mut commands, &theme, &note, if at_rush { RUSH_TOP } else { TOP });
        shown.write(GoalShown { has_coins: note.coins > 0 });
    }
}

fn spawn_note(commands: &mut Commands, theme: &Theme, reached: &GoalReached, top: f32) {
    let place = Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        top: px(top),
        justify_content: JustifyContent::Center,
        ..default()
    };
    let left_s = if reached.look.is_some() { LOOK_SECONDS } else { NOTE_SECONDS };
    let mouse = || (MouseGoesThrough, Pickable::IGNORE);
    commands
        .spawn((place, Note { left_s }, UiTransform::default(), GlobalZIndex(20), mouse()))
        .with_children(|p| {
            let node = Node {
                padding: UiRect::axes(px(26), px(16)),
                border_radius: BorderRadius::all(px(18)),
                ..row(18.0)
            };
            p.spawn((dark_panel(node), Enter::new(Way::Pop, 0.0), mouse())).with_children(|p| {
                badge(p, reached.badge, 50.0, true);
                p.spawn(column(0.0)).with_children(|p| {
                    let gold = theme.palette.gold;
                    let title = "Goal reached!";
                    p.spawn(theme.light_text_in(TextStyle::Small, Weight::Bold, gold, title));
                    p.spawn(theme.light_text(TextStyle::Heading, reached.text.clone()));
                    if let Some(look) = &reached.look {
                        let line = format!("New look for your tools: {}", look.name);
                        p.spawn(theme.light_text(TextStyle::Body, line));
                    }
                });
                if let Some(look) = &reached.look {
                    small_tool(p, look, 56.0);
                }
                if reached.coins > 0 {
                    p.spawn(row(7.0)).with_children(|p| {
                        p.spawn(coin(26.0));
                        let line = format!("+{}", reached.coins);
                        p.spawn(theme.light_text(TextStyle::Heading, line));
                    });
                }
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(text: &str, badge: usize, look: Option<&str>) -> GoalReached {
        let look = look.map(|name| FinishView { name: name.into(), ..default() });
        GoalReached { text: text.into(), badge, coins: 10, look }
    }

    #[test]
    fn many_goals_at_once_are_one_note() {
        let mut few: VecDeque<_> = (1..=3).map(|n| note("a", n, None)).collect();
        join(&mut few);
        assert_eq!(few.len(), 3);
        let mut many: VecDeque<_> = (1..=4).map(|n| note("a", n, None)).collect();
        many.push_back(note("b", 1, Some("Ruby")));
        join(&mut many);
        assert_eq!(many.len(), 1);
        assert_eq!((many[0].badge, many[0].coins), (4, 50));
        assert_eq!(many[0].look.as_ref().unwrap().name, "Ruby");
    }

    #[test]
    fn the_view_counts_all_badges() {
        let goal = |badges| GoalView { badges, ..default() };
        let group = |goals| GoalGroup { goals, ..default() };
        let groups = vec![group(vec![goal(1), goal(4)]), group(vec![goal(0)])];
        assert_eq!(GoalsView { groups, ..default() }.count(), (5, 12));
    }
}
