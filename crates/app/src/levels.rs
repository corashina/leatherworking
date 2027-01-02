//! Levels: each item is a level with three stars, and the tiers are groups that open one by one.
//!
//! The save has the part `levels`. An old save has no such part, so its finished items give the best
//! quality.

use std::collections::{BTreeMap, BTreeSet};

use bevy::prelude::*;
use craft::ecs::{Bench, CraftOutput};
use craft::{Change, ItemWork, PartScores};
use game_ui::guide::{LevelGroup, LevelResult, LevelView, Levels, NearGoal, Star, group_name};
use game_ui::view::{Catalog, Stages};
use game_ui::{Place, Screens};
use leather_core::ecs::RoomThings;
use leather_data::{StepKind, catalog};
use serde::{Deserialize, Serialize};
use shop::ecs::{Save, ShopCatalog};
use shop::{Mode, SaveGame};

use crate::exercises::is_exercise;
use crate::finds::{self, Finds};
use crate::flow::FlowSet;
use crate::orders::order_marks;
use crate::pictures::Pictures;
use crate::save::{self, Made};
use crate::things;
use crate::trade::{self, OnBench, orders_line};
use crate::views::{ITEMS, LEATHERS};

/// A level has this many stars.
pub const STARS: usize = 3;
const GOOD_QUALITY: u8 = 75;
const GOOD_PART: u8 = 85;
/// A step with this score makes the player faster in this kind of step.
const GOOD_STEP: u8 = 75;

pub struct LevelsPlugin;

impl Plugin for LevelsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Progress>().init_resource::<RoomThings>().add_systems(
            Update,
            (finish, (show_levels, things::show), lock_items)
                .chain()
                .after(FlowSet::Leave)
                .run_if(|stages: Res<Stages>| stages.levels),
        );
    }
}

/// What the player reached. It is the part `levels` of the save.
#[derive(Resource, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Progress {
    items: BTreeMap<String, Record>,
    /// The steps of unfinished work in which the first tool was wrong. The key is the work.
    wrong: BTreeMap<String, BTreeSet<String>>,
    /// The kinds of step that the player completed. The first time, help opens by itself.
    learned: BTreeSet<StepKind>,
    /// How often the player did each kind of step well. `craft::MOST_SKILL` or less.
    skill: BTreeMap<StepKind, u8>,
    /// The player finished an item in the other mode. See `Stages::free`.
    #[serde(skip)]
    has_other_items: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Record {
    best: u8,
    stars: [bool; STARS],
    /// The most points of the live score. 0: the item is from an older version of the game.
    points: u32,
}

impl Progress {
    /// Adds the items that an old save has on its shelf.
    pub fn add_old_items(&mut self, made: impl IntoIterator<Item = (String, u8)>) {
        for (item, quality) in made {
            let record = self.items.entry(item).or_default();
            record.best = record.best.max(quality);
            record.stars[0] = true;
            record.stars[1] |= quality >= GOOD_QUALITY;
        }
    }

    pub fn store(&self, save: &mut SaveGame) {
        save::store_levels(save, self);
    }

    /// The player took a wrong tool in this step. `true`: it is the first time in this work.
    pub fn add_wrong_tool(&mut self, work: &ItemWork, step: &str) -> bool {
        let steps = self.wrong.entry(save::old_work_name(work)).or_default();
        let first = steps.is_empty();
        steps.insert(step.into());
        first
    }

    /// New work has no wrong tools.
    pub fn start(&mut self, work: &ItemWork) {
        self.wrong.remove(&save::old_work_name(work));
    }

    /// `true`: help opens by itself. It does in the full first item, and later in each new kind of
    /// step.
    pub fn is_learning(&self, kind: StepKind) -> bool {
        self.is_first_item() || !self.learned.contains(&kind)
    }

    /// `true`: no item is finished.
    pub fn is_first_item(&self) -> bool {
        self.items.is_empty() && !self.has_other_items
    }

    /// `other` is the progress in the other mode. Stars and quality do not go across.
    pub fn learn_from(&mut self, other: &Self) {
        self.learned.extend(&other.learned);
        for (kind, skill) in &other.skill {
            let own = self.skill.entry(*kind).or_default();
            *own = (*own).max(*skill);
        }
        self.has_other_items = !other.items.is_empty();
    }

    /// `true`: this kind of step is new.
    pub fn learn(&mut self, kind: StepKind) -> bool {
        self.learned.insert(kind)
    }

    /// `true`: nothing is in the save, not even one complete step.
    pub fn is_new_player(&self) -> bool {
        self.is_first_item() && self.learned.is_empty()
    }

    /// The player completed this kind of step with this score.
    pub fn train(&mut self, kind: StepKind, score: u8) {
        if score >= GOOD_STEP {
            let skill = self.skill.entry(kind).or_default();
            *skill = (*skill + 1).min(craft::MOST_SKILL);
        }
    }

    /// 0: this kind of step is new. The player of an old save already did some steps.
    pub fn skill(&self, kind: StepKind) -> u8 {
        let skill = self.skill.get(&kind).copied().unwrap_or(0);
        skill.max(u8::from(self.learned.contains(&kind)))
    }

    /// The skill for the key F. A line to mark is the same movement as a cut.
    pub fn skill_to_finish(&self, kind: StepKind) -> u8 {
        let same = if kind == StepKind::Mark { self.skill(StepKind::Cut).min(1) } else { 0 };
        self.skill(kind).max(same)
    }

    /// The number of different items that the player finished.
    pub fn finished(&self) -> usize {
        self.items.len()
    }

    pub fn full_levels(&self) -> usize {
        self.items.values().filter(|record| record.stars == [true; STARS]).count()
    }

    /// The most points of the live score with one item.
    pub fn most_points(&self) -> u32 {
        self.items.values().map(|record| record.points).max().unwrap_or(0)
    }

    /// All stars of the player.
    pub fn stars(&self) -> usize {
        self.items.values().flat_map(|record| record.stars).filter(|earned| *earned).count()
    }

    /// Adds the points of a finished item. Gives the best points before.
    pub fn add_points(&mut self, item: &str, points: u32) -> Option<u32> {
        let record = self.items.entry(item.into()).or_default();
        let before = record.points;
        record.points = before.max(points);
        (before > 0).then_some(before)
    }

    fn best(&self, item: &str) -> Option<u8> {
        self.items.get(item).map(|record| record.best)
    }
}

/// Reads the score of one part.
type ReadPart = fn(&PartScores) -> Option<u8>;

/// The third star. It is different from level to level.
#[derive(Clone, Copy)]
pub enum Special {
    /// Each tool was correct the first time.
    Tools,
    Part(&'static str, ReadPart),
}

impl Special {
    pub fn text(self) -> String {
        match self {
            Self::Tools => "Take each correct tool the first time".into(),
            Self::Part(name, _) => format!("{name} {GOOD_PART} or more"),
        }
    }
}

/// The special goal of a level. It uses only parts that the item always has.
pub fn special(item: &str) -> Special {
    let levels = path();
    let index = levels.iter().position(|id| *id == item).unwrap_or(0);
    let jobs = LEATHERS.iter().filter_map(|leather| catalog().job(item, leather).ok());
    let Some(job) = jobs.into_iter().next() else { return Special::Tools };
    let used = craft::used_parts(&job);
    let parts: [(&str, ReadPart); 4] = [
        ("Cuts", |s| s.cuts),
        ("Edges", |s| s.edges),
        ("Holes", |s| s.holes),
        ("Stitches", |s| s.stitches),
    ];
    let parts = parts.into_iter().filter(|(_, read)| read(&used).is_some());
    let goals: Vec<Special> =
        std::iter::once(Special::Tools).chain(parts.map(|(n, f)| Special::Part(n, f))).collect();
    goals[index % goals.len()]
}

fn goals(item: &str) -> [String; STARS] {
    ["Finish the item".into(), format!("Quality {GOOD_QUALITY} or more"), special(item).text()]
}

fn stars(item: &str, earned: [bool; STARS]) -> Vec<Star> {
    goals(item).into_iter().zip(earned).map(|(goal, earned)| Star { goal, earned }).collect()
}

pub fn tier(item: &str) -> u8 {
    catalog().item(item).map_or(1, |item| item.tier)
}

/// All levels in order. A group is a tier.
fn path() -> Vec<&'static str> {
    let mut path = ITEMS.to_vec();
    path.sort_by_key(|item| tier(item));
    path
}

/// The rules for the next group: this many items with this quality.
#[derive(Clone, Copy)]
pub struct Unlock {
    pub items: usize,
    pub quality: u8,
    /// With the shop, this number of items at any quality is also sufficient.
    pub tries: Option<usize>,
}

/// The highest open tier. A group also stays open when the player already finished an item in it.
fn open_tier(progress: &Progress, unlock: Unlock) -> u8 {
    let last = last_tier();
    let reached = progress.items.keys().map(|item| tier(item)).max().unwrap_or(1);
    let good = |t: u8| good_items(progress, t, unlock.quality) >= unlock.items;
    (1..last).take_while(|t| good(*t)).last().map_or(1, |t| t + 1).max(reached)
}

fn last_tier() -> u8 {
    ITEMS.iter().map(|item| tier(item)).max().unwrap_or(1)
}

fn good_items(progress: &Progress, group: u8, quality: u8) -> usize {
    let is_good = |item: &&&str| tier(item) == group && progress.best(item) >= Some(quality);
    ITEMS.iter().filter(is_good).count()
}

/// `open` is the highest open tier, and the good items in it.
fn view(
    progress: &Progress,
    (open, good): (u8, usize),
    unlock: Unlock,
    started: &BTreeMap<String, f32>,
) -> Levels {
    let path = path();
    let mut groups: Vec<LevelGroup> = Vec::new();
    for (i, id) in path.iter().enumerate() {
        let number = usize::from(tier(id));
        if groups.last().is_none_or(|group| group.number != number) {
            let Unlock { items, quality, tries } = unlock;
            let before = number - 1;
            let done = if before == usize::from(open) { good } else { 0 }.min(items);
            let any = tries.map_or(String::new(), |tries| format!(", or {tries} with any quality"));
            let line = format!(
                "Make {items} items of group {before} with quality {quality} or more{any}."
            );
            let is_open = tier(id) <= open;
            groups.push(LevelGroup {
                number,
                levels: Vec::new(),
                locked: (!is_open).then_some(line),
                open_done: if is_open { items } else { done },
                open_all: items,
            });
        }
        let record = progress.items.get(*id).copied().unwrap_or_default();
        let level = LevelView {
            id: (*id).into(),
            name: catalog().item(id).map_or_else(String::new, |item| item.name.clone()),
            number: i + 1,
            stars: stars(id, record.stars),
            best: progress.best(id),
            started: started.get(*id).copied(),
        };
        groups.last_mut().expect("a group was added").levels.push(level);
    }
    Levels { groups, ..default() }
}

/// The next level on the path. `after` is the level that the player finished now.
/// `can_pay`: the player has the coins for the leather and the tools, so the way never stops there.
fn next_level(
    progress: &Progress,
    open: u8,
    free: bool,
    after: Option<&str>,
    can_pay: impl Fn(&str) -> bool,
) -> Option<String> {
    let mut levels = path();
    if free {
        // All groups are open, so the player goes on from this level.
        let last = levels.iter().position(|id| Some(*id) == after);
        levels.rotate_left(last.map_or(0, |last| last + 1));
    } else {
        // The last group is first, because the player goes forward.
        levels.retain(|id| tier(id) <= open);
        levels.sort_by_key(|id| std::cmp::Reverse(tier(id)));
    }
    let stars = |id: &str| progress.items.get(id).map_or([false; STARS], |record| record.stars);
    // First a level that is not finished, then a level without all stars.
    let new: Vec<&str> = levels.iter().copied().filter(|id| !stars(id)[0]).collect();
    let open: Vec<&str> = levels.into_iter().filter(|id| stars(id).contains(&false)).collect();
    let all = || new.iter().chain(&open).copied();
    all().find(|id| can_pay(id)).or_else(|| all().next()).map(String::from)
}

/// The player can start this item with these coins, or it is already on the bench.
fn can_pay(shop: &ShopCatalog, stages: &Stages, save: &SaveGame, coins: u32, item: &str) -> bool {
    let with_shop = stages.shop && !stages.free;
    let is_open = || save.shop().job(Mode::Shop).is_some_and(|job| job.item == item);
    let cost = || trade::cost_to_start(save.shop(), &shop.0, item);
    !with_shop || is_open() || cost().is_some_and(|cost| cost <= coins)
}

/// The complete part of the unfinished items.
fn started(save: &SaveGame, with_shop: bool) -> BTreeMap<String, f32> {
    let mut started = BTreeMap::new();
    for work in save::unfinished(save, with_shop) {
        let steps = work.own_steps();
        let now = work.step().and_then(|now| steps.iter().position(|s| s.id == now.id));
        let Some(now) = now else { continue };
        let part = now as f32 / steps.len() as f32;
        let best = started.entry(work.item().to_string()).or_insert(part);
        *best = best.max(part);
    }
    started
}

fn unlock(shop: &ShopCatalog, stages: &Stages) -> Unlock {
    let prices = shop.0.prices();
    Unlock {
        items: prices.unlock_items,
        quality: prices.unlock_quality,
        tries: stages.shop.then_some(prices.unlock_tries),
    }
}

/// With the shop, the shop opens the tiers. In free mode all are open.
fn tier_now(progress: &Progress, unlock: Unlock, stages: &Stages, save: &SaveGame) -> u8 {
    if stages.free {
        last_tier()
    } else if stages.shop {
        save.shop().open_tier()
    } else {
        open_tier(progress, unlock)
    }
}

/// `false` for an exercise and for practice in the shop. They give no stars.
pub fn is_level(work: &ItemWork, stages: &Stages, on_bench: &OnBench) -> bool {
    !is_exercise(work) && !(stages.shop && on_bench.mode == Mode::Practice)
}

/// The saved parts that a finished item changes, and what the finds need.
#[derive(bevy::ecs::system::SystemParam)]
pub struct Saved<'w> {
    save: ResMut<'w, Save>,
    progress: ResMut<'w, Progress>,
    finds: ResMut<'w, Finds>,
    made: Res<'w, Made>,
    pictures: Res<'w, Pictures>,
}

/// Gives the stars after the last step.
#[expect(clippy::too_many_arguments, reason = "the result needs the work, the save and the rules")]
pub fn finish(
    mut outputs: MessageReader<CraftOutput>,
    bench: Option<Res<Bench>>,
    shop: Res<ShopCatalog>,
    stages: Res<Stages>,
    on_bench: Res<OnBench>,
    screens: Res<Screens>,
    saved: Saved,
    mut result: ResMut<LevelResult>,
    mut number: Local<u32>,
) {
    let Saved { mut save, mut progress, mut finds, made, pictures } = saved;
    let finished = outputs.read().any(|output| matches!(output.0, Ok(Change::ItemDone)));
    let is_level = |work: &&ItemWork| finished && is_level(work, &stages, &on_bench);
    let Some(work) = bench.as_ref().map(|b| &b.0).filter(is_level) else {
        // An item from the shelf has no new stars.
        if screens.is_changed() && !matches!(screens.place(), Place::Result | Place::Photo) {
            result.set_if_neq(LevelResult::default());
        }
        return;
    };
    let unlock = unlock(&shop, &stages);
    let scores = work.part_scores();
    let quality = shop.0.prices().part_weights.quality(&scores);
    let item = work.item();
    let name = save::old_work_name(work);
    let special = match special(item) {
        Special::Tools => progress.wrong.get(&name).is_none_or(BTreeSet::is_empty),
        // Some leathers do not use each part. Then the full quality counts.
        Special::Part(_, read) => read(&scores).unwrap_or(quality) >= GOOD_PART,
    };
    let now = [true, quality >= GOOD_QUALITY, special];

    let before = open_tier(&progress, unlock);
    let good_before = good_items(&progress, before, unlock.quality);
    let old = progress.items.get(item).copied();
    let stars_before = progress.stars();
    let record = progress.items.entry(item.into()).or_default();
    record.best = record.best.max(quality);
    let new_stars = (0..STARS).filter(|i| now[*i] && !record.stars[*i]).count();
    (0..STARS).for_each(|i| record.stars[i] |= now[i]);
    progress.wrong.remove(&name);
    progress.store(&mut save.0);

    let open = tier_now(&progress, unlock, &stages, &save.0);
    // The tier of the shop is already new here.
    let before = if stages.free {
        open
    } else if stages.shop {
        on_bench.opened.map_or(open, |tier| tier - 1)
    } else {
        before
    };
    let is_new = |id: &&&str| (before + 1..=open).contains(&tier(id));
    let name = |id: &&str| catalog().item(id).map(|item| item.name.clone());
    let opened_items: Vec<&str> = ITEMS.iter().filter(is_new).copied().collect();

    // The item is already in the list, so the leathers without it need a count.
    let used = finds::used_leathers(&save.0, &made);
    let leather = work.leather();
    let mut used_before = used.clone();
    if finds::times_used(&save.0, &made, leather) <= 1 {
        used_before.remove(leather);
    }
    let mut found = Vec::new();
    if !stages.free {
        let price = on_bench.made.filter(|_| stages.shop);
        let done = finds::Done {
            tier: tier(item),
            stars: now.iter().filter(|earned| **earned).count(),
            price: price.and_then(|made| save.0.shop().offer(&shop.0, made).ok()),
            records: &work.to_text(),
        };
        found.extend(finds.add(&mut save.0, &shop.0, &done, &used, &pictures));
    }
    let swatch = finds::new_swatch(leather, &used_before, &pictures);
    let (swatch, reward) = swatch.map_or((None, None), |(swatch, reward)| (Some(swatch), reward));
    // In free mode the player has all finishes.
    found.extend(reward.filter(|_| !stages.free));

    let things_on = stages.things && !stages.free;
    let group = if stages.free || open > before {
        None
    } else if stages.shop {
        let done = save.0.shop().unlock_progress(&shop.0);
        let was = usize::from(tier(item) == open && quality >= unlock.quality);
        done.map(|(done, all)| (done.saturating_sub(was), done.min(all), all))
    } else {
        let done = good_items(&progress, open, unlock.quality);
        (open < last_tier()).then_some((good_before, done.min(unlock.items), unlock.items))
    };
    let group = group.and_then(|(before, done, all)| near_group(open, before, done, all));
    let mut goals: Vec<NearGoal> = group
        .into_iter()
        .chain(things_on.then(|| things::near(stars_before, progress.stars())).flatten())
        .chain(finds::near_set(&used_before, &used).filter(|_| !stages.free))
        .collect();
    // The nearest goals are first. The row with more stitches is nearer.
    goals.sort_by_key(|goal| std::cmp::Reverse(goal.done * 100 / goal.all.max(1)));
    // A row that did not grow is only there when no other one is near.
    if goals.iter().any(|goal| goal.done > goal.before) {
        goals.retain(|goal| goal.done > goal.before);
    } else {
        goals.truncate(1);
    }
    goals.truncate(2);

    // The player can sell this item first.
    let price = on_bench.made.filter(|_| stages.shop);
    let price = price.and_then(|made| save.0.shop().offer(&shop.0, made).ok()).unwrap_or(0);
    let coins = save.0.shop().coins() + price;
    let pays = |id: &str| can_pay(&shop, &stages, &save.0, coins, id);
    let next = next_level(&progress, open, stages.free, Some(item), pays);

    *number += 1;
    *result = LevelResult {
        id: Some(item.into()),
        stars: stars(item, now),
        new_stars,
        best_before: old.map(|old| old.best),
        opened: opened_items.iter().filter_map(name).collect(),
        news: on_bench.opened.and_then(orders_line).map(String::from),
        new_things: if things_on {
            things::new(stars_before, progress.stars())
        } else {
            Vec::new()
        },
        next,
        number: *number,
        is_best: old.is_none_or(|old| quality > old.best),
        opened_group: (!opened_items.is_empty()).then(|| group_name(open.into())),
        opened_items: opened_items.into_iter().map(String::from).collect(),
        swatch,
        finds: found,
        goals,
        order: on_bench
            .made
            .filter(|_| stages.orders)
            .map(|made| order_marks(save.0.shop(), &shop.0, made))
            .unwrap_or_default(),
    };
}

/// The way to the next group. `None` when it is the last one.
fn near_group(open: u8, before: usize, done: usize, all: usize) -> Option<NearGoal> {
    if open >= last_tier() || done >= all {
        return None;
    }
    let more = match all - done {
        1 => "1 more good item opens".into(),
        n => format!("{n} more good items open"),
    };
    let text = format!("{more} {}", group_name(usize::from(open) + 1));
    Some(NearGoal { text, before, done, all })
}

/// The list changes only when the player can see it, because it reads all unfinished work.
fn show_levels(
    progress: Res<Progress>,
    screens: Res<Screens>,
    stages: Res<Stages>,
    shop: Res<ShopCatalog>,
    save: Res<Save>,
    mut levels: ResMut<Levels>,
    mut was_away: Local<bool>,
) {
    let here = screens.place() == Place::Choose;
    let comes = here && *was_away;
    *was_away = !here;
    if comes || progress.is_changed() || stages.is_changed() {
        let unlock = unlock(&shop, &stages);
        let open = tier_now(&progress, unlock, &stages, &save.0);
        // The shop also counts the same item twice.
        let in_shop = save.0.shop().unlock_progress(&shop.0).filter(|_| stages.shop);
        let done =
            in_shop.map_or_else(|| good_items(&progress, open, unlock.quality), |(done, _)| done);
        let started = started(&save.0, stages.shop);
        // In free mode the workshop has all things.
        let things = if stages.things && !stages.free { things::all() } else { Vec::new() };
        let coins = save.0.shop().coins();
        let pays = |id: &str| can_pay(&shop, &stages, &save.0, coins, id);
        let next = next_level(&progress, open, stages.free, None, pays);
        let view = view(&progress, (open, done), unlock, &started);
        levels.set_if_neq(Levels { things, next, ..view });
    }
}

/// The first screen reads the locks from the catalog. With the shop, the shop writes them.
fn lock_items(levels: Res<Levels>, stages: Res<Stages>, mut items: ResMut<Catalog>) {
    if stages.shop || !(levels.is_changed() || items.is_changed()) {
        return;
    }
    for group in &levels.groups {
        for level in &group.levels {
            let wrong = items.item(&level.id).is_some_and(|item| item.locked != group.locked);
            if wrong && let Some(item) = items.items.iter_mut().find(|item| item.id == level.id) {
                item.locked.clone_from(&group.locked);
            }
        }
    }
}

/// For `save`: the items of an old save.
pub fn old_items(made: &Made, save: &SaveGame) -> Vec<(String, u8)> {
    let shelf = made.0.iter().map(|m| (m.item.clone(), m.quality));
    // Free mode has its own shelf.
    let shop = if save::is_free(save) { &[] } else { save.shop().made() };
    shelf.chain(shop.iter().map(|m| (m.item.clone(), m.quality))).collect()
}

#[cfg(test)]
mod tests {
    use craft::robot::{Player, play_step};

    use super::*;

    /// The last thing of the workshop needs all stars, so each star must be possible.
    #[test]
    fn a_perfect_player_gets_each_star() {
        let weights = shop::Prices::built_in().part_weights;
        for item in ITEMS {
            let leather = LEATHERS.iter().find(|leather| catalog().job(item, leather).is_ok());
            let mut work = ItemWork::start(item, leather.unwrap(), "AB").unwrap();
            while work.step().is_some() {
                play_step(&mut work, &Player::PERFECT);
                work.apply(craft::Gesture::NextStep).unwrap();
            }
            let scores = work.part_scores();
            assert!(weights.quality(&scores) >= GOOD_QUALITY, "{item}: {scores:?}");
            if let Special::Part(name, read) = special(item) {
                assert!(read(&scores) >= Some(GOOD_PART), "{item} {name}: {scores:?}");
            }
        }
    }
}
