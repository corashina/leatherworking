//! Goals over the full game: levels, combos and rush mode. Each goal has four steps. A step gives a
//! badge and coins, and some numbers of badges give a look for the tools.
//!
//! The save has the part `goals`. An old save has no such part, so its stars, items and best round
//! give their badges when it loads. A goal never goes back, and it has no time limit.
//!
//! Free mode does not change the normal game, so its items and combos do not count. Rush mode is the
//! same in both modes, so its rounds count. Their badges wait for the normal game.

use std::collections::BTreeMap;

use bevy::prelude::*;
use craft::ecs::{Bench, Gained};
use craft::{Gain, Grade};
use game_audio::{PlaySound, Sound};
use game_ui::goals::{GoalGroup, GoalReached, GoalView, GoalsView, STEPS};
use game_ui::guide::NearGoal;
use game_ui::view::Stages;
use game_ui::{Place, Screens, with_spaces};
use leather_core::ecs::BenchSet;
use serde::{Deserialize, Serialize};
use shop::ecs::Save;

use crate::daily::{Daily, Prizes};
use crate::finds::{self, Finds};
use crate::flow::FlowSet;
use crate::levels::{self, Progress};
use crate::rush::{Best, Rush};
use crate::save::{self, Made};
use crate::score;
use crate::trade::OnBench;

/// The coins of each step.
const COINS: [u32; STEPS] = [10, 20, 40, 80];
/// This many badges give this look. The texts are in `finds::EARNED`.
const LOOKS: [(usize, &str); 3] = [(6, "ocean"), (16, "ruby"), (30, "sunset")];

pub struct GoalsPlugin;

impl Plugin for GoalsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Goals>().add_systems(
            Update,
            (start_item, count_beats, count_levels, count_rush, award, show)
                .chain()
                .after(BenchSet::Record)
                .after(FlowSet::Leave)
                .after(levels::finish)
                .after(score::finish),
        );
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Group {
    Levels,
    Combos,
    Rush,
}

impl Group {
    const ALL: [Self; 3] = [Self::Levels, Self::Combos, Self::Rush];

    fn name(self) -> &'static str {
        match self {
            Self::Levels => "Levels",
            Self::Combos => "Combos",
            Self::Rush => "Rush",
        }
    }
}

/// Keep the ids: the save has them.
struct Goal {
    id: &'static str,
    group: Group,
    steps: [u32; STEPS],
    /// `#` is the value of the step.
    text: &'static str,
    /// The text for a value of 1.
    one: &'static str,
}

const fn goal(
    id: &'static str,
    group: Group,
    steps: [u32; STEPS],
    text: &'static str,
    one: &'static str,
) -> Goal {
    Goal { id, group, steps, text, one }
}

const ITEMS: &str = "items";
const STARS: &str = "stars";
const FULL_LEVELS: &str = "full_levels";
const LEATHERS: &str = "leathers";
const COMBO: &str = "combo";
const PERFECT: &str = "perfect";
const CLEAN: &str = "clean";
const ITEM_POINTS: &str = "item_points";
const RUSH_POINTS: &str = "rush_points";
const RUSH_PIECES: &str = "rush_pieces";
const RUSH_GOLD: &str = "rush_gold";
const DAYS: &str = "days";

const GOALS: [Goal; 12] = {
    use Group::*;
    [
        goal(ITEMS, Levels, [3, 8, 20, 40], "Finish # levels", ""),
        goal(STARS, Levels, [6, 25, 60, 120], "Earn # stars", ""),
        goal(FULL_LEVELS, Levels, [2, 6, 15, 40], "All 3 stars in # levels", ""),
        goal(LEATHERS, Levels, [3, 8, 16, 24], "Use # different leathers", ""),
        goal(COMBO, Combos, [30, 120, 400, 1_000], "Make a combo of #", ""),
        goal(PERFECT, Combos, [100, 1_000, 5_000, 20_000], "Do # perfect moves", ""),
        goal(CLEAN, Combos, [10, 40, 150, 400], "Complete # clean steps", ""),
        goal(
            ITEM_POINTS,
            Combos,
            [60_000, 250_000, 1_000_000, 3_000_000],
            "# points with one item",
            "",
        ),
        goal(RUSH_POINTS, Rush, [5_000, 50_000, 300_000, 1_000_000], "# points in one round", ""),
        goal(RUSH_PIECES, Rush, [20, 100, 400, 1_000], "Complete # pieces", ""),
        goal(RUSH_GOLD, Rush, [3, 20, 75, 200], "Complete # gold pieces", ""),
        goal(DAYS, Rush, [1, 5, 15, 40], "Play the challenge on # days", "Play today's challenge"),
    ]
};

impl Goal {
    fn text(&self, step: usize) -> String {
        match self.steps[step] {
            1 if !self.one.is_empty() => self.one.into(),
            value => self.text.replace('#', &with_spaces(value)),
        }
    }

    /// The number of steps that this value reaches.
    fn reached(&self, value: u32) -> usize {
        self.steps.iter().filter(|step| value >= **step).count()
    }
}

/// The part `goals` of the save.
#[derive(Resource, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Goals {
    /// How far the player is, for each goal.
    values: BTreeMap<String, u32>,
    /// The steps that gave their badge and their coins.
    badges: BTreeMap<String, usize>,
    /// The values at the start of this item or round.
    #[serde(skip)]
    before: BTreeMap<String, u32>,
    /// A value is new, but it is not in the save.
    #[serde(skip)]
    is_open: bool,
}

impl Goals {
    fn value(&self, id: &str) -> u32 {
        self.values.get(id).copied().unwrap_or(0)
    }

    /// The badges of one goal. The save can be from a version with more steps.
    fn badges(&self, id: &str) -> usize {
        self.badges.get(id).map_or(0, |badges| (*badges).min(STEPS))
    }

    fn all_badges(&self) -> usize {
        GOALS.iter().map(|goal| self.badges(goal.id)).sum()
    }

    /// A value never goes back.
    fn reach(&mut self, id: &str, value: u32) {
        if value > self.value(id) {
            self.values.insert(id.into(), value);
            self.is_open = true;
        }
    }

    fn add(&mut self, id: &str, more: u32) {
        self.reach(id, self.value(id).saturating_add(more));
    }

    /// A step is ready that did not give its badge.
    fn has_new(&self) -> bool {
        GOALS.iter().any(|goal| goal.reached(self.value(goal.id)) > self.badges(goal.id))
    }

    /// Takes the next badge. Call it until it gives `None`.
    fn take_badge(&mut self) -> Option<(&'static Goal, usize)> {
        let ready = |goal: &&Goal| goal.reached(self.value(goal.id)) > self.badges(goal.id);
        let goal = GOALS.iter().find(ready)?;
        let step = self.badges(goal.id);
        self.badges.insert(goal.id.into(), step + 1);
        Some((goal, step))
    }

    fn near(&self, goal: &Goal) -> Option<NearGoal> {
        let step = self.badges(goal.id);
        let all = *goal.steps.get(step)?;
        let value = self.value(goal.id).min(all);
        let before = self.before.get(goal.id).copied().unwrap_or(0).min(value);
        let count = format!("{} of {}", with_spaces(value), with_spaces(all));
        let text = format!("{}: {count}", goal.text(step));
        let (before, done, all) = (before as usize, value as usize, all as usize);
        Some(NearGoal { text, before, done, all })
    }

    /// The goals that are near their next step, the nearest first.
    fn all_near(&self, is_in: impl Fn(Group) -> bool) -> Vec<NearGoal> {
        let goals = GOALS.iter().filter(|goal| is_in(goal.group));
        let mut near: Vec<_> = goals.filter_map(|goal| self.near(goal)).collect();
        near.sort_by_key(|goal| std::cmp::Reverse(goal.done * 1_000 / goal.all.max(1)));
        near
    }
}

/// Keeps the values at the start, so the result can show what this item or round changed.
fn start_item(screens: Res<Screens>, mut goals: ResMut<Goals>, mut was: Local<Option<Place>>) {
    let now = screens.place();
    if now == Place::Bench && was.replace(now) != Some(Place::Bench) {
        let goals = goals.bypass_change_detection();
        goals.before = goals.values.clone();
    }
    *was = Some(now);
}

/// Each exact part of the work. Practice and exercises cost nothing and leave nothing, so they do not
/// count.
fn count_beats(
    mut gained: MessageReader<Gained>,
    (stages, rush): (Res<Stages>, Res<Rush>),
    bench: Option<Res<Bench>>,
    on_bench: Res<OnBench>,
    mut goals: ResMut<Goals>,
) {
    let is_level = || bench.is_some_and(|bench| levels::is_level(&bench.0, &stages, &on_bench));
    let counts = rush.is_on() || !stages.free && is_level();
    for Gained(gain) in gained.read().filter(|_| counts) {
        match gain {
            // Work that is done again gives no points.
            Gain::Beat(beat) if beat.points > 0 && !beat.auto => {
                goals.reach(COMBO, beat.combo);
                if beat.grade == Grade::Perfect {
                    goals.add(PERFECT, 1);
                }
            }
            Gain::Clear(clear) if clear.clean && clear.points > 0 => goals.add(CLEAN, 1),
            _ => {}
        }
    }
}

fn count_levels(
    progress: Res<Progress>,
    made: Res<Made>,
    finds: Res<Finds>,
    save: Res<Save>,
    stages: Res<Stages>,
    mut goals: ResMut<Goals>,
) {
    let changed = progress.is_changed() || made.is_changed() || finds.is_changed();
    if !changed || stages.free || !stages.levels {
        return;
    }
    let count = |number: usize| u32::try_from(number).unwrap_or(u32::MAX);
    goals.reach(ITEMS, count(progress.finished()));
    goals.reach(STARS, count(progress.stars()));
    goals.reach(FULL_LEVELS, count(progress.full_levels()));
    goals.reach(LEATHERS, count(finds::used_leathers(&save.0, &made).len()));
    goals.reach(ITEM_POINTS, progress.most_points());
}

/// The parts of the save know the best round of an old save.
fn count_rush(best: Res<Best>, daily: Res<Daily>, mut goals: ResMut<Goals>) {
    if best.is_changed() {
        goals.reach(RUSH_POINTS, best.points);
        goals.reach(RUSH_PIECES, best.pieces);
    }
    if daily.is_changed() {
        goals.reach(DAYS, daily.stamps);
    }
}

impl Goals {
    /// A full round, also of the challenge.
    pub fn add_round(&mut self, round: &craft::rush::Round) {
        self.reach(RUSH_POINTS, round.points);
        self.add(RUSH_PIECES, round.pieces);
        self.add(RUSH_GOLD, round.gold);
    }
}

/// Gives the badges. A round of rush mode has no free second, so its badges come after it.
fn award(
    (rush, stages): (Res<Rush>, Res<Stages>),
    screens: Res<Screens>,
    mut goals: ResMut<Goals>,
    mut prizes: Prizes,
    mut reached: MessageWriter<GoalReached>,
    mut sounds: MessageWriter<PlaySound>,
) {
    if rush.is_on() {
        return;
    }
    let mut is_new = false;
    while !stages.free && goals.has_new() {
        let Some((goal, step)) = goals.take_badge() else { break };
        let badges = goals.all_badges();
        let look = LOOKS.iter().find(|(needed, _)| *needed == badges);
        let note = GoalReached {
            text: goal.text(step),
            badge: step + 1,
            coins: prizes.coins(COINS[step]),
            look: look.and_then(|(_, id)| {
                let Prizes { save, finds, .. } = &mut prizes;
                finds.earn(&mut save.0, id)
            }),
        };
        reached.write(note);
        is_new = true;
    }
    if is_new {
        let sound = |sound, delay_s| PlaySound { sound, file: 0, speed: 1.0, delay_s, volume: 1.0 };
        sounds.write_batch([sound(Sound::NewThing, 0.0), sound(Sound::CoinsIn, 0.25)]);
    }
    // On the bench, the values change many times in each second.
    if is_new || goals.is_open && screens.place() != Place::Bench {
        goals.is_open = false;
        save::store_goals(&mut prizes.save.0, &goals);
    }
}

fn show(
    goals: Res<Goals>,
    stages: Res<Stages>,
    screens: Res<Screens>,
    mut view: ResMut<GoalsView>,
    mut was_bench: Local<bool>,
) {
    let on_bench = screens.place() == Place::Bench;
    let leaves = std::mem::replace(&mut *was_bench, on_bench) && !on_bench;
    // The bench does not show the goals.
    if on_bench || !(leaves || goals.is_changed() || stages.is_changed()) {
        return;
    }
    let one = |goal: &Goal| {
        let badges = goals.badges(goal.id);
        let step = badges.min(STEPS - 1);
        GoalView {
            text: goal.text(step),
            value: goals.value(goal.id),
            goal: goal.steps[step],
            badges,
            coins: if stages.shop { COINS[step] } else { 0 },
        }
    };
    let group = |group: Group| GoalGroup {
        name: group.name().into(),
        goals: GOALS.iter().filter(|goal| goal.group == group).map(one).collect(),
    };
    let badges = goals.all_badges();
    let look = LOOKS.iter().find(|(needed, _)| *needed > badges);
    // After an item, only a goal that became nearer is interesting.
    let mut near = goals.all_near(|group| group != Group::Rush);
    near.retain(|goal| goal.done > goal.before);
    view.set_if_neq(GoalsView {
        groups: Group::ALL.map(group).into(),
        look: look.and_then(|(needed, id)| Some((finds::look(id)?, *needed))),
        near,
        near_rush: goals.all_near(|group| group == Group::Rush).into_iter().next(),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_badges(goals: &mut Goals) -> Vec<(&'static str, usize)> {
        std::iter::from_fn(|| goals.take_badge()).map(|(goal, step)| (goal.id, step)).collect()
    }

    #[test]
    fn each_step_gives_its_badge_one_time() {
        let mut goals = Goals::default();
        goals.add(RUSH_PIECES, 19);
        assert!(!goals.has_new());
        goals.add(RUSH_PIECES, 90);
        assert_eq!(all_badges(&mut goals), [(RUSH_PIECES, 0), (RUSH_PIECES, 1)]);
        goals.add(RUSH_PIECES, 1);
        assert_eq!(all_badges(&mut goals), []);
        assert_eq!(goals.all_badges(), 2);
    }

    #[test]
    fn a_value_never_goes_back() {
        let mut goals = Goals::default();
        goals.reach(COMBO, 40);
        goals.reach(COMBO, 12);
        assert_eq!(goals.value(COMBO), 40);
        goals.add(COMBO, u32::MAX);
        assert_eq!(goals.value(COMBO), u32::MAX);
    }

    #[test]
    fn the_goals_are_possible_and_become_harder() {
        for goal in &GOALS {
            assert!(goal.steps.is_sorted_by(|a, b| a < b), "{}", goal.id);
            assert!(goal.text.contains('#'), "{}", goal.id);
            assert!(goal.steps[0] > 1 || !goal.one.is_empty(), "{}", goal.id);
        }
        let last = |id| GOALS.iter().find(|goal| goal.id == id).unwrap().steps[STEPS - 1] as usize;
        let items = crate::views::ITEMS.len();
        assert_eq!((last(ITEMS), last(FULL_LEVELS)), (items, items));
        assert_eq!(last(STARS), items * levels::STARS);
        assert_eq!(last(LEATHERS), crate::views::LEATHERS.len());
        assert!(LOOKS.iter().all(|(needed, _)| *needed <= GOALS.len() * STEPS));
    }

    #[test]
    fn the_texts_of_the_looks_have_the_correct_numbers() {
        for (needed, id) in LOOKS {
            let how = finds::look(id).unwrap().how;
            assert_eq!(how, format!("Get {needed} badges for goals."));
        }
    }

    #[test]
    fn the_nearest_goal_is_first() {
        let mut goals = Goals::default();
        goals.reach(COMBO, 15);
        goals.reach(PERFECT, 90);
        goals.before = [(PERFECT.to_string(), 20)].into();
        let near = goals.all_near(|group| group == Group::Combos);
        assert_eq!(near[0].text, "Do 100 perfect moves: 90 of 100");
        assert_eq!((near[0].before, near[0].done, near[0].all), (20, 90, 100));
        goals.badges.insert(PERFECT.into(), STEPS);
        let near = goals.all_near(|group| group == Group::Combos);
        assert!(near[0].text.starts_with("Make a combo"), "a complete goal is not near");
    }

    #[test]
    fn a_damaged_number_of_badges_does_not_stop_the_game() {
        let text = r#"{"values":{"combo":9},"badges":{"combo":77,"old":3}}"#;
        let goals: Goals = serde_json::from_str(text).unwrap();
        assert_eq!((goals.badges(COMBO), goals.all_badges()), (STEPS, STEPS));
        assert_eq!(serde_json::from_str::<Goals>("{}").unwrap(), Goals::default());
    }
}
