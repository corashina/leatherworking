//! Surprises after a finished item, and what the player collects: leathers and looks for the tools.
//!
//! A surprise is always extra. The player gets it for finished work and never pays for a chance.
//! The save has the part `finds`. An old save has no such part. The leathers come from the list of
//! finished items, so an old save already has its leathers.

use std::collections::BTreeSet;
use std::hash::{DefaultHasher, Hash, Hasher};

use bevy::prelude::*;
use game_ui::guide::{
    CollectionView, FindPicture, FindView, FinishView, LeatherSwatch, NearGoal, NewSwatch,
    SwatchSet,
};
use game_ui::view::Stages;
use leather_data::catalog as data;
use serde::{Deserialize, Serialize};
use shop::ecs::Save;
use shop::{Catalog, Gift, SaveGame, Shop, ShopAction};
use tool_models::{FINISHES, Finish, ToolFinish};

use crate::flow::FlowSet;
use crate::pictures::Pictures;
use crate::save::{self, Made};
use crate::views::LEATHERS;

pub struct FindsPlugin;

impl Plugin for FindsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Finds>().add_systems(
            Update,
            (use_finish, show_collection).after(FlowSet::Leave).after(crate::levels::finish),
        );
    }
}

/// Leathers that belong together. A full set gives a finish.
struct Set {
    name: &'static str,
    leathers: [&'static str; 6],
    finish: &'static str,
}

const SETS: [Set; 4] = [
    Set {
        name: "Bag leathers",
        leathers: [
            "veg_tan",
            "pull_up",
            "pebbled_cowhide",
            "embossed_cowhide",
            "suede_split",
            "nubuck",
        ],
        finish: "copper",
    },
    Set {
        name: "Soft skins",
        leathers: [
            "carpincho",
            "goatskin",
            "calfskin",
            "deerskin",
            "lambskin_nappa",
            "garment_cowhide",
        ],
        finish: "rose_gold",
    },
    Set {
        name: "Strap leathers",
        leathers: ["bridle", "harness", "latigo", "water_buffalo", "rawhide", "sole_leather"],
        finish: "night",
    },
    Set {
        name: "Rare leathers",
        leathers: [
            "kangaroo",
            "hair_on_cowhide",
            "shearling",
            "patent",
            "ostrich",
            "shell_cordovan",
        ],
        finish: "gold",
    },
];

/// Looks that are never a surprise, and how the player gets them. See `goals` and `daily`.
const EARNED: [(&str, &str); 4] = [
    ("ocean", "Get 6 badges for goals."),
    ("ruby", "Get 16 badges for goals."),
    ("sunset", "Get 30 badges for goals."),
    ("ice", "Fill a card with stamps in Today's challenge."),
];

/// Without a find in this number of items, the next item has one.
const MOST_WITHOUT: u32 = 3;
/// The chance of a find in percent, for the number of stars of the item.
const CHANCE: [u64; 4] = [0, 20, 35, 50];

/// The part `finds` of the save.
#[derive(Resource, Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Finds {
    /// The finishes that were a surprise or that the player earned. A full set gives the others.
    finishes: BTreeSet<String>,
    /// The tools have this finish.
    chosen: Option<String>,
    /// The finished items since the last find.
    without: u32,
    /// All finds.
    found: u32,
}

/// What the player finished.
pub struct Done<'a> {
    pub tier: u8,
    pub stars: usize,
    /// The offer of the shop. `None` without a shop.
    pub price: Option<u32>,
    /// The records. The same records always give the same find.
    pub records: &'a str,
}

#[derive(Clone, Debug, PartialEq)]
enum Find {
    Gift(Gift),
    Finish(&'static Finish),
}

/// The leathers of all finished items, also of the sold ones.
pub fn used_leathers(save: &SaveGame, made: &Made) -> BTreeSet<String> {
    let shelf = made.0.iter().map(|made| made.leather.clone());
    // Free mode has its own shelf.
    let sold = if save::is_free(save) { &[] } else { save.shop().made() };
    shelf.chain(sold.iter().map(|made| made.leather.clone())).collect()
}

/// How the player earns this finish. `None`: it comes from a set or as a surprise.
fn earned(finish: &Finish) -> Option<&'static str> {
    EARNED.iter().find(|(id, _)| *id == finish.id).map(|(_, how)| *how)
}

/// A finish that the player has now. `id` is in `EARNED`.
pub fn look(id: &str) -> Option<FinishView> {
    Finish::from_id(id).map(|finish| FinishView { owned: true, ..view_of(finish) })
}

/// How many finished items have this leather.
pub fn times_used(save: &SaveGame, made: &Made, leather: &str) -> usize {
    let sold = if save::is_free(save) { &[] } else { save.shop().made() };
    made.0.iter().filter(|made| made.leather == leather).count()
        + sold.iter().filter(|made| made.leather == leather).count()
}

fn count(set: &Set, used: &BTreeSet<String>) -> usize {
    set.leathers.iter().filter(|leather| used.contains(**leather)).count()
}

fn set_of(finish: &Finish) -> Option<&'static Set> {
    SETS.iter().find(|set| set.finish == finish.id)
}

fn leather_name(id: &str) -> String {
    data().leather(id).map_or_else(|| id.into(), |leather| leather.name.clone())
}

fn one<T: Copy>(list: &[T], random: u64) -> Option<T> {
    list.get((random % list.len().max(1) as u64) as usize).copied()
}

impl Finds {
    fn owns(&self, finish: &Finish, used: &BTreeSet<String>, free: bool) -> bool {
        free || match set_of(finish) {
            Some(set) => count(set, used) == set.leathers.len(),
            None => self.finishes.contains(finish.id),
        }
    }

    /// The finish of the tools now.
    fn finish(&self, used: &BTreeSet<String>, free: bool) -> Option<&'static Finish> {
        let finish = Finish::from_id(self.chosen.as_ref()?)?;
        self.owns(finish, used, free).then_some(finish)
    }

    pub fn choose(&mut self, save: &mut SaveGame, id: Option<&str>) {
        self.chosen = id.map(String::from);
        save::store_finds(save, self);
    }

    /// Gives a finish from `EARNED`. `None`: the player had it before.
    pub fn earn(&mut self, save: &mut SaveGame, id: &str) -> Option<FinishView> {
        let view = look(id).filter(|_| self.finishes.insert(id.into()))?;
        // The player can already have a look that they like more.
        if self.chosen.is_none() {
            self.chosen = Some(id.into());
        }
        save::store_finds(save, self);
        Some(view)
    }

    pub fn has_earned(&self, id: &str) -> bool {
        self.finishes.contains(id)
    }

    /// What the finished item brings. It puts a gift into the shop and changes the save.
    pub fn add(
        &mut self,
        save: &mut SaveGame,
        catalog: &Catalog,
        done: &Done,
        used: &BTreeSet<String>,
        pictures: &Pictures,
    ) -> Option<FindView> {
        let random = |n: u32| {
            let mut hasher = DefaultHasher::new();
            (done.records, self.found, self.without, n).hash(&mut hasher);
            hasher.finish()
        };
        let is_sure = self.found == 0 || self.without >= MOST_WITHOUT;
        let find = (is_sure || random(0) % 100 < CHANCE[done.stars.min(3)])
            .then(|| self.select(save.shop(), catalog, done, used, random))
            .flatten();
        let Some(find) = find else {
            self.without += 1;
            save::store_finds(save, self);
            return None;
        };
        let view = self.take(find, save, catalog, pictures)?;
        (self.without, self.found) = (0, self.found + 1);
        save::store_finds(save, self);
        Some(view)
    }

    /// The parcel of a customer who is happy for the first time. It does not change when the next
    /// surprise comes. `made`: the item that the customer got.
    pub fn add_gift(
        &mut self,
        save: &mut SaveGame,
        catalog: &Catalog,
        made: u32,
        used: &BTreeSet<String>,
        pictures: &Pictures,
    ) -> Option<FindView> {
        let shop = save.shop();
        let item = shop.made().iter().find(|item| item.id == made)?;
        let random = |n: u32| {
            let mut hasher = DefaultHasher::new();
            (made, &item.customer, n).hash(&mut hasher);
            hasher.finish()
        };
        let tier = shop.open_tier(catalog);
        let sheet = || self.sheet(shop, catalog, tier, used, random(0));
        // Each fourth customer has a look for the tools, while there are new ones.
        let finish = || self.new_finish(random(1));
        let find = if shop.happy_customers().len().is_multiple_of(4) {
            finish().or_else(sheet)
        } else {
            sheet().or_else(finish)
        };
        let view = self.take(find?, save, catalog, pictures)?;
        save::store_finds(save, self);
        Some(view)
    }

    /// Puts the find into the shop or the collection.
    fn take(
        &mut self,
        find: Find,
        save: &mut SaveGame,
        catalog: &Catalog,
        pictures: &Pictures,
    ) -> Option<FindView> {
        Some(match find {
            Find::Finish(finish) => {
                self.finishes.insert(finish.id.into());
                // The first one shows the player what a finish is.
                if self.chosen.is_none() && self.finishes.len() == 1 {
                    self.chosen = Some(finish.id.into());
                }
                finish_view(finish)
            }
            Find::Gift(gift) => {
                save.act(catalog, ShopAction::TakeGift(gift.clone())).ok()?;
                match gift {
                    Gift::Coins(coins) => FindView {
                        title: format!("You found {}", game_ui::reveal::coins_text(coins)),
                        text: "They were below the leather scraps.".into(),
                        picture: FindPicture::Coins,
                    },
                    Gift::Sheet { leather, .. } => FindView {
                        title: "A free prime sheet".into(),
                        text: format!("{}. It is in your stock.", leather_name(&leather)),
                        picture: FindPicture::Leather(pictures.get(&leather)),
                    },
                }
            }
        })
    }

    fn new_finish(&self, random: u64) -> Option<Find> {
        let new = |finish: &&Finish| {
            set_of(finish).is_none()
                && earned(finish).is_none()
                && !self.finishes.contains(finish.id)
        };
        let finishes: Vec<&'static Finish> = FINISHES.iter().filter(new).collect();
        one(&finishes, random).map(Find::Finish)
    }

    /// A prime sheet of a leather of this tier or a lower one.
    fn sheet(
        &self,
        shop: &Shop,
        catalog: &Catalog,
        tier: u8,
        used: &BTreeSet<String>,
        random: u64,
    ) -> Option<Find> {
        let fits = |leather: &&str| {
            catalog.facts().leathers.get(*leather).is_some_and(|needs| *needs <= tier)
                && shop.gift_size(catalog, leather).is_some()
        };
        let (new, old): (Vec<&str>, Vec<&str>) =
            LEATHERS.into_iter().filter(fits).partition(|leather| !used.contains(*leather));
        // A leather that the collection does not have is more fun.
        let leather = one(if new.is_empty() { &old } else { &new }, random)?;
        let size = shop.gift_size(catalog, leather)?.into();
        Some(Find::Gift(Gift::Sheet { leather: leather.into(), size }))
    }

    fn select(
        &self,
        shop: &Shop,
        catalog: &Catalog,
        done: &Done,
        used: &BTreeSet<String>,
        random: impl Fn(u32) -> u64,
    ) -> Option<Find> {
        let finish = self.new_finish(random(1));
        let Some(price) = done.price else { return finish };
        let coins = || {
            let part = 10 + random(2) % 21;
            Find::Gift(Gift::Coins(((u64::from(price) * part).div_ceil(100) as u32).max(5)))
        };
        let sheet = || self.sheet(shop, catalog, done.tier, used, random(3));
        if self.found == 0 && finish.is_some() {
            return finish;
        }
        match random(4) % 100 {
            0..40 => sheet().or_else(|| Some(coins())),
            40..75 => Some(coins()),
            _ => finish.or_else(sheet).or_else(|| Some(coins())),
        }
    }
}

fn finish_view(finish: &'static Finish) -> FindView {
    FindView {
        title: finish.name.into(),
        text: "A new look for all your tools.".into(),
        picture: FindPicture::Finish(FinishView { owned: true, ..view_of(finish) }),
    }
}

fn view_of(finish: &Finish) -> FinishView {
    FinishView {
        id: finish.id.into(),
        name: finish.name.into(),
        metal: finish.metal,
        handle: finish.handle,
        how: match (set_of(finish), earned(finish)) {
            (Some(set), _) => format!("Complete the {}.", set.name.to_lowercase()),
            (None, Some(how)) => how.into(),
            (None, None) => "Find it after a finished item.".into(),
        },
        ..default()
    }
}

/// The leather is new in the collection. `before`: the leathers without this item.
pub fn new_swatch(
    leather: &str,
    before: &BTreeSet<String>,
    pictures: &Pictures,
) -> Option<(NewSwatch, Option<FindView>)> {
    if before.contains(leather) {
        return None;
    }
    let set = SETS.iter().find(|set| set.leathers.contains(&leather))?;
    let (done, all) = (count(set, before) + 1, set.leathers.len());
    let swatch = NewSwatch {
        leather: leather_name(leather),
        picture: pictures.get(leather),
        set: set.name.into(),
        done,
        all,
    };
    let reward = Finish::from_id(set.finish).filter(|_| done == all);
    Some((swatch, reward.map(finish_view)))
}

/// The set with the fewest missing leathers. `before`: the leathers without this item.
pub fn near_set(before: &BTreeSet<String>, used: &BTreeSet<String>) -> Option<NearGoal> {
    let open = SETS.iter().filter(|set| (1..set.leathers.len()).contains(&count(set, used)));
    let set = open.max_by_key(|set| count(set, used))?;
    let (done, all) = (count(set, used), set.leathers.len());
    let reward = Finish::from_id(set.finish)?.name;
    let more = match all - done {
        1 => "1 more leather".into(),
        n => format!("{n} more leathers"),
    };
    let name = set.name.to_lowercase();
    let text = format!("{more} for the set of {name}: {reward} tools");
    Some(NearGoal { text, before: count(set, before), done, all })
}

fn use_finish(
    finds: Res<Finds>,
    save: Res<Save>,
    made: Res<Made>,
    stages: Res<Stages>,
    mut finish: ResMut<ToolFinish>,
) {
    if finds.is_changed() || made.is_changed() || stages.is_changed() {
        let used = used_leathers(&save.0, &made);
        finish.set_if_neq(ToolFinish(finds.finish(&used, stages.free)));
    }
}

/// `finds` changes after each finished item, so this also sees the items of the shop.
fn show_collection(
    finds: Res<Finds>,
    save: Res<Save>,
    made: Res<Made>,
    stages: Res<Stages>,
    pictures: Res<Pictures>,
    mut view: ResMut<CollectionView>,
) {
    if !(finds.is_changed() || made.is_changed() || stages.is_changed()) {
        return;
    }
    let used = used_leathers(&save.0, &made);
    let chosen = finds.finish(&used, stages.free);
    let swatch = |id: &&str| LeatherSwatch {
        name: leather_name(id),
        picture: pictures.get(id),
        owned: used.contains(*id),
    };
    let sets = SETS.iter().map(|set| SwatchSet {
        name: set.name.into(),
        swatches: set.leathers.iter().map(swatch).collect(),
        reward: Finish::from_id(set.finish).map_or("", |finish| finish.name).into(),
    });
    let finishes = FINISHES.iter().map(|finish| FinishView {
        owned: finds.owns(finish, &used, stages.free),
        chosen: chosen == Some(finish),
        ..view_of(finish)
    });
    view.set_if_neq(CollectionView { sets: sets.collect(), finishes: finishes.collect() });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shop_catalog() -> Catalog {
        Catalog::new(shop::Prices::built_in(), shop::Facts::from_data(data())).unwrap()
    }

    fn new_save() -> SaveGame {
        SaveGame::new(&shop_catalog(), 1)
    }

    fn done(records: &str) -> Done<'_> {
        Done { tier: 1, stars: 1, price: Some(40), records }
    }

    #[test]
    fn each_leather_is_in_one_set() {
        let mut all: Vec<&str> = SETS.iter().flat_map(|set| set.leathers).collect();
        all.sort_unstable();
        let mut leathers = LEATHERS.to_vec();
        leathers.sort_unstable();
        assert_eq!(all, leathers);
        assert!(SETS.iter().all(|set| Finish::from_id(set.finish).is_some()));
        let count = |is: fn(&&Finish) -> bool| FINISHES.iter().filter(is).count();
        assert_eq!(count(|f| set_of(f).is_none() && earned(f).is_none()), 4, "the surprises");
        assert_eq!(count(|f| set_of(f).is_none() && earned(f).is_some()), EARNED.len());
    }

    #[test]
    fn the_first_item_brings_a_finish_and_the_tools_have_it() {
        let (mut finds, mut save) = (Finds::default(), new_save());
        let used = BTreeSet::new();
        let view =
            finds.add(&mut save, &shop_catalog(), &done("a"), &used, &Pictures::none()).unwrap();
        assert!(matches!(view.picture, FindPicture::Finish(_)), "{view:?}");
        assert!(finds.finish(&used, false).is_some());
    }

    #[test]
    fn a_player_never_makes_more_than_four_items_for_a_find() {
        let catalog = shop_catalog();
        let (mut finds, mut save) = (Finds::default(), new_save());
        let (mut without, mut kinds) = (0, [0; 3]);
        for i in 0..200 {
            let records = format!("item {i}");
            match finds.add(
                &mut save,
                &catalog,
                &done(&records),
                &BTreeSet::new(),
                &Pictures::none(),
            ) {
                None => without += 1,
                Some(find) => {
                    without = 0;
                    kinds[match find.picture {
                        FindPicture::Coins => 0,
                        FindPicture::Leather(_) => 1,
                        FindPicture::Finish(_) => 2,
                    }] += 1;
                }
            }
            assert!(without <= MOST_WITHOUT, "item {i}");
        }
        assert_eq!(kinds[2], 4, "all finishes that are not in a set");
        assert!(kinds[0] > 20 && kinds[1] > 20, "{kinds:?}");
    }

    #[test]
    fn the_same_records_give_the_same_find() {
        let add = || {
            let (mut finds, mut save) = (Finds { found: 1, without: 3, ..default() }, new_save());
            finds.add(
                &mut save,
                &shop_catalog(),
                &done("same"),
                &BTreeSet::new(),
                &Pictures::none(),
            )
        };
        assert!(add().is_some());
        assert_eq!(add(), add());
    }

    #[test]
    fn without_a_shop_there_are_no_gifts() {
        let (mut finds, mut save) = (Finds::default(), new_save());
        let catalog = shop_catalog();
        for i in 0..60 {
            let records = format!("item {i}");
            let item = Done { price: None, ..done(&records) };
            finds.add(&mut save, &catalog, &item, &BTreeSet::new(), &Pictures::none());
        }
        assert_eq!(finds.finishes.len(), 4);
        assert_eq!(save.shop().coins(), new_save().shop().coins());
    }

    #[test]
    fn a_full_set_gives_its_finish() {
        let mut used: BTreeSet<String> =
            SETS[0].leathers[1..].iter().map(|l| (*l).into()).collect();
        let finds = Finds { chosen: Some("copper".into()), ..default() };
        assert_eq!(finds.finish(&used, false), None);
        assert_eq!(near_set(&used, &used).map(|goal| (goal.done, goal.all)), Some((5, 6)));
        used.insert("veg_tan".into());
        assert_eq!(finds.finish(&used, false).map(|finish| finish.id), Some("copper"));
        assert_eq!(near_set(&used, &used), None);
    }

    #[test]
    fn an_old_part_without_new_fields_can_be_read() {
        let finds: Finds = serde_json::from_str("{}").unwrap();
        assert_eq!(finds, Finds::default());
    }
}
