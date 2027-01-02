//! What the player reached with each item: the best quality and three stars. The finished item also
//! fills the level of the workshop. The rules of that level are in `shop`.
//!
//! The save has the part `levels`. An old save has no such part, so its finished items give the best
//! quality.

use std::collections::{BTreeMap, BTreeSet};

use bevy::prelude::*;
use craft::ecs::{Bench, CraftOutput};
use craft::{Change, ItemWork};
use game_ui::guide::{
    FindView, LevelGroup, LevelResult, LevelView, Levels, NearGoal, NewLevel, Star,
};
use game_ui::view::Stages;
use game_ui::{Place, Screens};
use leather_core::ecs::RoomThings;
use leather_data::{StepKind, catalog};
use serde::{Deserialize, Serialize};
use shop::ecs::{Save, ShopCatalog};
use shop::{Mode, SaveGame, customers};

use crate::exercises::is_exercise;
use crate::finds::{self, Finds};
use crate::flow::FlowSet;
use crate::missions::Faces;
use crate::orders::Delivered;
use crate::pictures::Pictures;
use crate::save::{self, Made};
use crate::things;
use crate::trade::{OnBench, item_name};
use crate::views::ITEMS;

/// The player can get this many stars for an item.
pub const STARS: usize = 3;
/// A step with this score makes the player faster in this kind of step.
const GOOD_STEP: u8 = 75;

pub struct LevelsPlugin;

impl Plugin for LevelsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Progress>().init_resource::<RoomThings>().add_systems(
            Update,
            (finish, (show_levels, things::show))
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
    /// The kinds of step that the player completed. The first time, help opens by itself.
    learned: BTreeSet<StepKind>,
    /// How often the player did each kind of step well. `craft::MOST_SKILL` or less.
    skill: BTreeMap<StepKind, u8>,
    /// The stars from before the workshop had levels. They gave some things to the workshop.
    old_stars: Option<usize>,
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
    pub fn add_old_items(
        &mut self,
        made: impl IntoIterator<Item = (String, u8)>,
        stars: impl Fn(u8) -> u8,
    ) {
        for (item, quality) in made {
            let record = self.items.entry(item).or_default();
            record.best = record.best.max(quality);
            record.add(stars(quality));
        }
        if self.old_stars.is_none() {
            self.old_stars = Some(self.stars());
        }
    }

    /// The stars of an old save. 0 for a new player.
    pub fn old_stars(&self) -> usize {
        self.old_stars.unwrap_or(0)
    }

    pub fn store(&self, save: &mut SaveGame) {
        save::store_levels(save, self);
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
}

impl Record {
    /// The first stars of the row are always the earned ones. Gives the number of new stars.
    fn add(&mut self, stars: u8) -> usize {
        let new = (0..STARS).filter(|i| *i < stars.into() && !self.stars[*i]).count();
        (0..STARS).for_each(|i| self.stars[i] |= i < stars.into());
        new
    }
}

/// The goals in words. A wish of a customer that is missing takes one star away.
fn star_views(prices: &shop::OrderPrices, earned: [bool; STARS]) -> Vec<Star> {
    let quality = |need: u8| format!("Quality {need} or more");
    let goals = ["Finish the item".into(), quality(prices.stars[0]), quality(prices.stars[1])];
    goals.into_iter().zip(earned).map(|(goal, earned)| Star { goal, earned }).collect()
}

pub fn tier(item: &str) -> u8 {
    catalog().item(item).map_or(1, |item| item.tier)
}

/// All items, the easy ones first. A group is a tier.
fn path() -> Vec<&'static str> {
    let mut path = ITEMS.to_vec();
    path.sort_by_key(|item| tier(item));
    path
}

/// The list of the items that the player can make without a customer.
fn view(
    progress: &Progress,
    prices: &shop::OrderPrices,
    is_shown: impl Fn(&str) -> bool,
    started: &BTreeMap<String, f32>,
) -> Levels {
    let mut groups: Vec<LevelGroup> = Vec::new();
    for (i, id) in path().into_iter().filter(|id| is_shown(id)).enumerate() {
        let number = usize::from(tier(id));
        if groups.last().is_none_or(|group| group.number != number) {
            groups.push(LevelGroup { number, levels: Vec::new() });
        }
        let record = progress.items.get(id);
        let level = LevelView {
            id: id.into(),
            name: item_name(id),
            number: i + 1,
            stars: star_views(prices, record.map_or([false; STARS], |record| record.stars)),
            best: record.map(|record| record.best),
            started: started.get(id).copied(),
        };
        groups.last_mut().expect("a group was added").levels.push(level);
    }
    Levels { groups, next: None }
}

/// The next item without customers. `after` is the item that the player finished now.
fn next_item(progress: &Progress, after: Option<&str>) -> Option<String> {
    let mut items = path();
    let last = items.iter().position(|id| Some(*id) == after);
    items.rotate_left(last.map_or(0, |last| last + 1));
    let stars = |id: &str| progress.items.get(id).map_or([false; STARS], |record| record.stars);
    // First an item that is not finished, then an item without all stars.
    let new = items.iter().find(|id| !stars(id)[0]);
    new.or_else(|| items.iter().find(|id| stars(id).contains(&false))).map(|id| (*id).into())
}

/// The complete part of the work, 0..=1. `None` when it is finished.
pub fn part_done(work: &ItemWork) -> Option<f32> {
    let steps = work.own_steps();
    let now = work.step()?;
    let now = steps.iter().position(|step| step.id == now.id)?;
    Some(now as f32 / steps.len() as f32)
}

/// The complete part of the unfinished items.
pub fn started(save: &SaveGame, with_shop: bool) -> BTreeMap<String, f32> {
    let mut started = BTreeMap::new();
    for work in save::unfinished(save, with_shop) {
        let Some(part) = part_done(&work) else { continue };
        let best = started.entry(work.item().to_string()).or_insert(part);
        *best = best.max(part);
    }
    started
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
    faces: Res<'w, Faces>,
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
    let Saved { mut save, mut progress, mut finds, made, pictures, faces } = saved;
    let finished = outputs.read().any(|output| matches!(output.0, Ok(Change::ItemDone)));
    let is_level = |work: &&ItemWork| finished && is_level(work, &stages, &on_bench);
    let Some(work) = bench.as_ref().map(|b| &b.0).filter(is_level) else {
        // An item from the shelf has no new stars.
        if screens.is_changed() && !matches!(screens.place(), Place::Result | Place::Photo) {
            result.set_if_neq(LevelResult::default());
        }
        return;
    };
    let quality = shop.0.prices().part_weights.quality(&work.part_scores());
    let prices = &shop.0.prices().orders;
    let item = work.item();
    let delivered = on_bench.delivered.as_ref();
    let earned = delivered.map_or_else(|| prices.stars(quality, 0), |done| done.stars);

    let old = progress.items.get(item).copied();
    let record = progress.items.entry(item.into()).or_default();
    record.best = record.best.max(quality);
    let new_stars = record.add(earned);
    progress.store(&mut save.0);

    // The item is already in the list, so the leathers without it need a count.
    let used = finds::used_leathers(&save.0, &made);
    let leather = work.leather();
    let mut used_before = used.clone();
    if finds::times_used(&save.0, &made, leather) <= 1 {
        used_before.remove(leather);
    }
    let mut found: Vec<FindView> = Vec::new();
    if !stages.free {
        let price = on_bench.made.filter(|_| stages.shop && delivered.is_none());
        let price = price.and_then(|made| save.0.shop().offer(&shop.0, made).ok());
        let done = finds::Done {
            tier: tier(item),
            stars: earned.into(),
            price: price.or_else(|| delivered.map(|done| done.price)),
            records: &work.to_text(),
        };
        let parcel = delivered.zip(on_bench.made).filter(|(done, _)| done.is_first);
        // A parcel of the customer takes the place of the surprise.
        if let Some((done, made)) = parcel {
            let gift = finds.add_gift(&mut save.0, &shop.0, made, &used, &pictures);
            let name = done.order.customer().map_or("", |customer| &customer.name);
            found.extend(gift.map(|gift| FindView {
                title: format!("From {name}"),
                text: gift.line(),
                picture: gift.picture,
            }));
        }
        if found.is_empty() {
            found.extend(finds.add(&mut save.0, &shop.0, &done, &used, &pictures));
        }
    }
    let swatch = finds::new_swatch(leather, &used_before, &pictures);
    let (swatch, reward) = swatch.map_or((None, None), |(swatch, reward)| (Some(swatch), reward));
    // In free mode the player has all finishes.
    found.extend(reward.filter(|_| !stages.free));

    let near = delivered.and_then(|done| near_level(done, save.0.shop(), &shop.0));
    let mut goals: Vec<NearGoal> = near
        .into_iter()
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

    let new_level = delivered.and_then(|done| done.new_level);
    *number += 1;
    *result = LevelResult {
        id: Some(item.into()),
        stars: star_views(prices, std::array::from_fn(|i| i < earned.into())),
        new_stars,
        best_before: old.map(|old| old.best),
        new_level: new_level.map(|level| new_level_view(level, &shop.0, &progress, &faces)),
        next: if stages.orders { None } else { next_item(&progress, Some(item)) },
        number: *number,
        is_best: old.is_none_or(|old| quality > old.best),
        swatch,
        finds: found,
        goals,
        order: delivered.map(|done| done.met.clone()).unwrap_or_default(),
        is_paid: delivered.is_some(),
    };
}

/// The way to the next level of the workshop. `None` after the last one.
fn near_level(done: &Delivered, shop: &shop::Shop, catalog: &shop::Catalog) -> Option<NearGoal> {
    let (now, all) = shop.level_stars(catalog)?;
    let more = match all - now {
        1 => "1 more star".into(),
        more => format!("{more} more stars"),
    };
    Some(NearGoal {
        text: format!("{more} for workshop {}", shop.level() + 1),
        before: if done.new_level.is_some() { 0 } else { done.stars_before as usize },
        done: now as usize,
        all: all as usize,
    })
}

/// What this level of the workshop brings.
fn new_level_view(
    level: u8,
    catalog: &shop::Catalog,
    progress: &Progress,
    faces: &Faces,
) -> NewLevel {
    let prices = catalog.prices();
    let index = usize::from(level) - 1;
    let items = prices.levels.get(index).map_or(&[][..], |level| &level.items);
    let places = prices.orders.places(level);
    let customer = customers().customers.get(prices.orders.people + index - 1);
    NewLevel {
        level: level.into(),
        items: items.iter().map(|id| (id.clone(), item_name(id))).collect(),
        thing: things::new(level, progress.old_stars()),
        customer: customer.map(|one| (one.name.clone(), faces.get(&one.id))),
        places: (places > prices.orders.places(level - 1)).then_some(places),
    }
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
    let here = matches!(screens.place(), Place::Choose | Place::Items);
    let comes = here && *was_away;
    *was_away = !here;
    if comes || progress.is_changed() || stages.is_changed() {
        let started = if stages.orders {
            let own = crate::orders::own_job(save.0.shop()).is_some();
            if own { started(&save.0, true) } else { default() }
        } else {
            started(&save.0, stages.shop)
        };
        let is_shown = |id: &str| !stages.orders || progress.items.contains_key(id);
        let view = view(&progress, &shop.0.prices().orders, is_shown, &started);
        let next = if stages.orders { None } else { next_item(&progress, None) };
        levels.set_if_neq(Levels { next, ..view });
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
    use crate::views::LEATHERS;

    #[test]
    fn a_perfect_player_gets_each_star() {
        let prices = shop::Prices::built_in();
        for item in ITEMS {
            let leather = LEATHERS.iter().find(|leather| catalog().job(item, leather).is_ok());
            let mut work = ItemWork::start(item, leather.unwrap(), "AB").unwrap();
            while work.step().is_some() {
                play_step(&mut work, &Player::PERFECT);
                work.apply(craft::Gesture::NextStep).unwrap();
            }
            let scores = work.part_scores();
            let stars = prices.orders.stars(prices.part_weights.quality(&scores), 0);
            assert_eq!(stars, 3, "{item}: {scores:?}");
        }
    }
}
