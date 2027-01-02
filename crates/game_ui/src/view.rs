//! The data that the screens show. `app` fills these resources.
//! `game_ui` does not know the records or the rules.
//!
//! An `Id` is the name of a thing in the data files, for example `card_holder`.
//! A picture is optional. Without one, the screen shows an empty frame with the name.

use bevy::prelude::*;

pub type Id = String;

/// The tools and the leather that the player must buy before the work can start.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ToBuy {
    /// The list in words, and the coins that are missing.
    pub text: String,
    pub price: u32,
    /// For `UiAction::BuyAll`.
    pub offers: Vec<Id>,
    pub can_pay: bool,
    /// Leather is missing. The player selects its size on the page `Place::Plan`.
    pub needs_leather: bool,
}

/// The items and leathers that the player can select.
#[derive(Resource, Clone, Debug, Default)]
pub struct Catalog {
    pub items: Vec<ItemView>,
    pub leathers: Vec<LeatherView>,
    /// The item and the leather that the player started. The player can continue this work.
    pub on_bench: Option<(Id, Id)>,
    /// What the selected item still needs from the shop.
    pub to_buy: Option<ToBuy>,
    /// How much of the selected leather the selected item needs, in one short line.
    pub amount: Option<String>,
}

#[derive(Clone, Debug, Default)]
pub struct ItemView {
    pub id: Id,
    pub name: String,
    pub minutes: u16,
    /// Short, for example `Glue, punch, stitch`.
    pub skills: String,
    pub steps: usize,
    pub tools: usize,
    pub picture: Option<Handle<Image>>,
    /// Why the player cannot make this item yet. `None` when it is available.
    pub locked: Option<String>,
    /// The leathers that are not suitable, each with its reason in one line.
    pub not_suitable: Vec<(Id, String)>,
    /// With the shop: the leathers that can start now, the best one first. The locks of the
    /// catalog are only for the selected item, but a click can start another one.
    pub ready: Vec<Id>,
    /// With the shop: the leathers that the player can buy for this item, the cheapest one first.
    pub can_buy: Vec<Id>,
    /// The thickness of the outer pieces in the selected leather.
    pub outer_mm: Option<f32>,
}

#[derive(Clone, Debug, Default)]
pub struct LeatherView {
    pub id: Id,
    pub name: String,
    pub picture: Option<Handle<Image>>,
    /// Why the player cannot use this leather yet. `None` when it is available.
    pub locked: Option<String>,
    /// The player has no sheet that is large enough, but the shop sells it.
    pub for_sale: bool,
    pub about: LeatherAbout,
}

/// All that the screen with the leathers tells about one of them. A fact without a source is `None`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LeatherAbout {
    /// The name without the grade, and the grade.
    pub kind: String,
    pub grade: Option<String>,
    /// For example `Vegetable tanned.`
    pub tan: Option<String>,
    pub look: Option<String>,
    pub used_for: String,
    pub tip: String,
    /// 0.0 is very soft, 1.0 is stiff.
    pub firmness: f32,
    /// The lowest and the highest thickness.
    pub thickness_mm: Option<[f32; 2]>,
    /// How it reacts to water, oil and bends. One sentence for each.
    pub habits: Vec<String>,
    /// If letters and pictures show.
    pub letters: Option<String>,
    pub edges: Option<String>,
    /// How the grade changes the price of the item.
    pub price: Option<String>,
}

/// What the player selected on the first screen. `game_ui` changes it.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Choice {
    pub item: Option<Id>,
    pub leather: Option<Id>,
}

/// The step on the bench.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct StepView {
    pub item: String,
    pub leather: String,
    /// Starts at 1.
    pub number: usize,
    pub count: usize,
    /// The groups of steps in the correct order. Large items have up to 100 steps.
    /// If it is empty, the screen shows each step.
    pub groups: Vec<StepGroup>,
    /// For example `Punch the holes`.
    pub name: String,
    pub tool: String,
    /// What to do now with the mouse, in one line.
    pub task: String,
    pub can_skip: bool,
    pub can_go_back: bool,
    /// The step is complete.
    pub can_go_next: bool,
    pub can_finish_row: bool,
    /// The complete part of the step in tenths, 0..=10.
    pub tenths: u8,
    /// The letters that the player stamps in this step, until the first one is on the leather.
    pub letters: Option<String>,
    /// One line, for example why a tool does not work now.
    pub note: Option<String>,
    /// The colours that the player can select now. Empty when there is no choice.
    pub colors: ColorChoice,
    /// The designs that the player can carve or stamp now. Empty when there is no choice.
    pub designs: DesignChoice,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DesignChoice {
    pub designs: Vec<DesignView>,
    /// The `id` of the design on the leather. `None`: there is no design yet.
    pub selected: Option<Id>,
    pub can_be_smaller: bool,
    pub can_be_larger: bool,
    pub can_turn: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct DesignView {
    pub id: Id,
    pub name: String,
    pub picture: Option<Handle<Image>>,
}

/// One colour for the thread, the dye, the edge paint or the metal.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ColorChoice {
    /// For example `Thread colour`.
    pub title: String,
    pub colors: Vec<Swatch>,
    /// The `id` of the current colour.
    pub selected: Id,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Swatch {
    pub id: Id,
    pub name: String,
    /// `None`: there is no one colour to show, so the name is on the button.
    pub color: Option<[u8; 3]>,
}

/// Steps that follow each other and have one name, for example `Glue`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct StepGroup {
    pub name: String,
    /// The number of steps in this group.
    pub count: usize,
}

impl StepView {
    /// The group of this step and the number of the step in that group. The number starts at 1.
    pub fn group(&self) -> Option<(&StepGroup, usize)> {
        let mut before = 0;
        self.groups.iter().find_map(|group| {
            let number = self.number.checked_sub(before).filter(|n| (1..=group.count).contains(n));
            before += group.count;
            number.map(|number| (group, number))
        })
    }

    /// The steps before each long mark on the ruler, from 0 to all steps.
    pub fn marks(&self) -> Vec<usize> {
        if self.groups.is_empty() {
            return (0..=self.count).collect();
        }
        let ends = self.groups.iter().scan(0, |sum, group| {
            *sum += group.count;
            Some(*sum)
        });
        std::iter::once(0).chain(ends).collect()
    }
}

/// The help for the step on the bench.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct HelpView {
    pub what: String,
    pub why: String,
    /// What the player can see after a usual mistake.
    pub mistake: String,
    /// The movement example. `app` can draw a moving picture into this image.
    pub movement: Option<Handle<Image>>,
}

/// The tools and leathers in the tool book.
#[derive(Resource, Clone, Debug, Default)]
pub struct ToolBook {
    pub tools: Vec<BookEntry>,
    pub leathers: Vec<BookEntry>,
}

#[derive(Clone, Debug, Default)]
pub struct BookEntry {
    pub id: Id,
    pub name: String,
    /// The heading in the list, for example `Punch and join`.
    pub group: String,
    /// A title and a text for each part of the page, for example `What it is for`.
    pub texts: Vec<(String, String)>,
    pub picture: Option<Handle<Image>>,
}

/// The finished item.
#[derive(Resource, Clone, Debug, Default)]
pub struct ResultView {
    pub item: String,
    pub leather: String,
    /// 0..=100
    pub quality: u8,
    /// Only the parts that this item uses.
    pub parts: Vec<PartView>,
    /// The sale price in coins. `None` when there is no shop, or in practice mode.
    pub price: Option<u32>,
    /// The player cannot keep or sell a practice item.
    pub practice: bool,
    /// The customer who has the item now. `None` when the player made it without an order.
    pub order: Option<Delivery>,
    /// `None` when the 3D item itself is behind the screen.
    pub picture: Option<Handle<Image>>,
    /// Only after an exercise. Then the screen shows this and not the parts.
    pub exercise: Option<ExerciseResult>,
    /// The player sold it from this screen.
    pub sale: Option<Sale>,
}

/// A sale from the result screen.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Sale {
    pub price: u32,
}

/// What the customer thinks of the item.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Delivery {
    /// The name of the customer.
    pub name: String,
    pub face: Option<Face>,
    /// One to three.
    pub stars: u8,
    /// The coins that the customer paid.
    pub price: u32,
    pub words: String,
    /// Each one has `met`.
    pub wishes: Vec<WishView>,
}

impl Delivery {
    pub fn is_happy(&self) -> bool {
        self.stars == 3
    }
}

/// The face of a customer. One picture has all faces: each column is a customer, the calm face is
/// above the happy face.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Face {
    pub image: Handle<Image>,
    pub column: usize,
}

impl Face {
    /// The width and the height of one face in the picture.
    pub const SIZE: f32 = 160.0;

    pub fn rect(&self, happy: bool) -> Rect {
        let corner = Vec2::new(self.column as f32, if happy { 1.0 } else { 0.0 }) * Self::SIZE;
        Rect::from_corners(corner, corner + Self::SIZE)
    }
}

/// A customer behind the counter, without a background. One picture has all customers: 8 in a row,
/// and the happy ones are below the calm ones.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bust {
    pub image: Handle<Image>,
    /// The place in the list of customers.
    pub number: usize,
}

impl Bust {
    pub const SIZE: Vec2 = Vec2::new(320.0, 400.0);
    pub const COLUMNS: usize = 8;

    pub fn rect(&self, happy: bool) -> Rect {
        let row = self.number / Self::COLUMNS * 2 + usize::from(happy);
        let corner = Vec2::new((self.number % Self::COLUMNS) as f32, row as f32) * Self::SIZE;
        Rect::from_corners(corner, corner + Self::SIZE)
    }
}

/// What an exercise shows. The marks on the leather have the numbers of `changes`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ExerciseResult {
    /// What was good.
    pub good: Option<String>,
    /// The good part has a mark on the leather.
    pub good_is_marked: bool,
    /// The most important change is first.
    pub changes: Vec<ChangeView>,
    /// The best quality before this time. `None` after the first time.
    pub best_before: Option<u8>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ChangeView {
    /// What the leather shows.
    pub text: String,
    /// What to do the next time.
    pub change: String,
}

/// The exercises that the player can select.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Exercises(pub Vec<ExerciseView>);

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ExerciseView {
    pub id: Id,
    pub name: String,
    /// What a good result looks like.
    pub goal: String,
    pub picture: Option<Handle<Image>>,
    /// The best quality until now, 0..=100.
    pub best: Option<u8>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PartView {
    pub name: String,
    /// 0..=100
    pub value: u8,
    /// What to say when this part is the best one.
    pub good: String,
    /// What to say when the player must practise this part.
    pub practise: String,
}

impl ResultView {
    /// The best part, and the one thing to practise.
    /// With equal values, the first part wins. One part is never both.
    /// There is nothing to practise when all parts have the value 100.
    pub fn feedback(&self) -> (Option<&PartView>, Option<&PartView>) {
        let practise = self.parts.iter().min_by_key(|p| p.value).filter(|p| p.value < 100);
        let good = self
            .parts
            .iter()
            .filter(|p| practise.is_none_or(|worst| !std::ptr::eq(*p, worst)))
            .rev()
            .max_by_key(|p| p.value);
        (good, practise)
    }
}

/// The finished items.
#[derive(Resource, Clone, Debug, Default)]
pub struct Shelf {
    /// The items that the player still has.
    pub items: Vec<ShelfItem>,
    /// They are not on the shelf. A list shows them.
    pub sold: Vec<SoldItem>,
}

#[derive(Clone, Debug, Default)]
pub struct ShelfItem {
    pub id: Id,
    pub name: String,
    pub leather: String,
    pub quality: u8,
    pub picture: Option<Handle<Image>>,
    /// What the shop pays now. `None` when the player cannot sell the item.
    pub offer: Option<u32>,
}

#[derive(Clone, Debug, Default)]
pub struct SoldItem {
    pub name: String,
    pub leather: String,
    pub quality: u8,
    pub picture: Option<Handle<Image>>,
    /// The coins that the player got.
    pub price: u32,
    /// `the shop`, or the name of the customer.
    pub buyer: String,
}

/// What the shop sells. For the items that the player can sell, see `ShelfItem::offer`.
#[derive(Resource, Clone, Debug, Default)]
pub struct ShopView {
    pub coins: u32,
    /// `None` when all items are open.
    pub next: Option<NextTier>,
    pub tools: Vec<Goods>,
    pub leathers: Vec<Goods>,
    /// The free scrap that the player has now, in one line. `None` hides this part.
    pub scrap: Option<String>,
}

/// What the player must do to open more items.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct NextTier {
    /// For example `Make 2 items with quality 60 or more.`
    pub text: String,
    pub done: usize,
    pub needed: usize,
}

/// One tool or leather in the shop, with a table of prices.
#[derive(Clone, Debug, Default)]
pub struct Goods {
    pub id: Id,
    pub name: String,
    /// The heading in the list.
    pub group: String,
    /// What it is for.
    pub text: String,
    pub picture: Option<Handle<Image>>,
    /// Why the player cannot buy it yet.
    pub locked: Option<String>,
    /// What the player has, for example `You have 2 sheets.`
    pub stock: Option<String>,
    /// The names of the columns, for example `Basic`, `Good`, `Master`.
    pub columns: Vec<String>,
    pub rows: Vec<GoodsRow>,
}

#[derive(Clone, Debug, Default)]
pub struct GoodsRow {
    /// For example `300 x 200 mm`. Empty when there is only one row.
    pub name: String,
    /// One for each column.
    pub offers: Vec<Offer>,
}

#[derive(Clone, Debug, Default)]
pub struct Offer {
    /// `app` selects this name. `UiAction::Buy` gives it back.
    pub id: Id,
    pub price: u32,
    /// The player has this level or a better one.
    pub owned: bool,
}

/// The customers in the workshop, and the level of the workshop.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct OrdersView {
    /// Starts at 1.
    pub level: usize,
    /// The stars of this level, and the stars that it needs. `None` at the last level.
    pub stars: Option<(usize, usize)>,
    /// The customers who wait. The order on the bench is also here.
    pub orders: Vec<OrderView>,
    /// The number of places for customers.
    pub places: usize,
}

impl OrdersView {
    pub fn order(&self, id: &str) -> Option<&OrderView> {
        self.orders.iter().find(|order| order.id == id)
    }
}

/// A customer and the item that the customer wants.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OrderView {
    pub id: Id,
    /// The id of the item, for `guide::Cutouts`.
    pub item: Id,
    pub item_name: String,
    pub picture: Option<Handle<Image>>,
    /// For example `Rosa`.
    pub name: String,
    /// For example `baker`.
    pub work: String,
    pub face: Option<Face>,
    pub bust: Option<Bust>,
    /// Why the customer wants the item, in the words of the customer.
    pub reason: String,
    /// The leather that the customer brings.
    pub leather: String,
    pub wishes: Vec<WishView>,
    /// The coins for three stars.
    pub price: u32,
    /// The stars of the workshop count this many times: 1 easy, 2 normal, 3 hard.
    pub effort: u8,
    /// The order is on the bench: the complete part of the work, 0..=1.
    pub started: Option<f32>,
    /// The tools that are missing. `UiAction::MakeOrder` buys them.
    pub to_buy: Option<ToBuy>,
    /// The other item on the bench. The player loses it when this order starts.
    pub replaces: Option<String>,
    /// The customer came since the player was here.
    pub is_new: bool,
}

/// What a customer wants to see on the item.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WishView {
    pub text: String,
    /// `None` before the customer has the item.
    pub met: Option<bool>,
}

/// One line for the player, for example when the save fails. `app` sets it.
/// It stays until the player closes it or `app` removes it.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct Notice(pub Option<String>);

/// The screens that this stage of the game has.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stages {
    pub shop: bool,
    pub character: bool,
    /// A different crate builds the shelf as a 3D scene. It finds the root with `ScreenRoot`.
    pub shelf_scene: bool,
    /// A different crate shows the 3D room behind the full screens. If not, they lie on wood.
    pub room_scene: bool,
    /// The player selects the tools, and the items are levels with stars. See `guide`.
    pub levels: bool,
    /// Customers wait in the workshop with orders. This needs the shop. Without it, the first screen
    /// shows all items.
    pub orders: bool,
    /// The levels bring small things into the workshop. This needs the shop, and a room that shows
    /// `RoomThings`.
    pub things: bool,
    /// A loading screen covers the change to a different scene. See `cover`.
    pub covers: bool,
    /// Free mode: all levels, leathers and tools are open. `shop` is off then.
    pub free: bool,
    /// Less waiting and less text: one click on a level starts it, and signs beside the work replace
    /// the sentences. `app` also goes to the next step by itself. See `app::quick`.
    pub quick: bool,
    /// The challenge of today is new. The tab of rush mode has a gold point.
    pub new_daily: bool,
}

impl Catalog {
    pub fn item(&self, id: &str) -> Option<&ItemView> {
        self.items.iter().find(|i| i.id == id)
    }

    pub fn leather(&self, id: &str) -> Option<&LeatherView> {
        self.leathers.iter().find(|l| l.id == id)
    }
}

/// Why the player cannot start.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CannotStart {
    NoItem,
    NoLeather,
    /// The reason from the data.
    Reason(String),
}

impl Choice {
    /// Checks the choice against the catalog.
    pub fn check(&self, catalog: &Catalog) -> Result<(Id, Id), CannotStart> {
        self.check_for(catalog, false)
    }

    /// The same check for practice, where nothing is locked.
    pub fn check_practice(&self, catalog: &Catalog) -> Result<(Id, Id), CannotStart> {
        self.check_for(catalog, true)
    }

    fn check_for(&self, catalog: &Catalog, practice: bool) -> Result<(Id, Id), CannotStart> {
        let item =
            self.item.as_deref().and_then(|id| catalog.item(id)).ok_or(CannotStart::NoItem)?;
        if let Some(leather) = self.leather.as_ref().filter(|id| item.ready.contains(id)) {
            return Ok((item.id.clone(), leather.clone()));
        }
        if let Some(reason) = item.locked.as_ref().filter(|_| !practice) {
            return Err(CannotStart::Reason(reason.clone()));
        }
        let leather = self
            .leather
            .as_deref()
            .and_then(|id| catalog.leather(id))
            .ok_or(CannotStart::NoLeather)?;
        if let Some(reason) = leather.locked.as_ref().filter(|_| !practice) {
            return Err(CannotStart::Reason(reason.clone()));
        }
        if let Some((_, reason)) = item.not_suitable.iter().find(|(id, _)| *id == leather.id) {
            return Err(CannotStart::Reason(reason.clone()));
        }
        Ok((item.id.clone(), leather.id.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(values: &[u8]) -> ResultView {
        let parts = values
            .iter()
            .enumerate()
            .map(|(i, v)| PartView { name: format!("p{i}"), value: *v, ..default() })
            .collect();
        ResultView { parts, ..default() }
    }

    fn names(r: &ResultView) -> (Option<&str>, Option<&str>) {
        let (good, practise) = r.feedback();
        (good.map(|p| p.name.as_str()), practise.map(|p| p.name.as_str()))
    }

    #[test]
    fn feedback_takes_the_best_and_the_worst_part() {
        assert_eq!(names(&parts(&[86, 88, 71, 84])), (Some("p1"), Some("p2")));
    }

    #[test]
    fn one_part_is_not_good_and_bad_at_once() {
        assert_eq!(names(&parts(&[60])), (None, Some("p0")));
        assert_eq!(names(&parts(&[70, 70, 70])), (Some("p1"), Some("p0")));
        assert_eq!(names(&parts(&[])), (None, None));
    }

    #[test]
    fn a_perfect_item_has_nothing_to_practise() {
        assert_eq!(names(&parts(&[100, 100])), (Some("p0"), None));
    }

    fn catalog() -> Catalog {
        let item = |id: &str| ItemView { id: id.into(), ..default() };
        let leather = |id: &str| LeatherView { id: id.into(), ..default() };
        Catalog {
            items: vec![
                ItemView {
                    not_suitable: vec![("soft".into(), "It is too soft for a belt.".into())],
                    ..item("belt")
                },
                ItemView { locked: Some("Make two card holders first.".into()), ..item("wallet") },
            ],
            leathers: vec![leather("veg"), leather("soft")],
            ..default()
        }
    }

    fn check(item: &str, leather: &str) -> Result<(Id, Id), CannotStart> {
        Choice { item: Some(item.into()), leather: Some(leather.into()) }.check(&catalog())
    }

    #[test]
    fn a_good_choice_can_start() {
        assert_eq!(check("belt", "veg"), Ok(("belt".into(), "veg".into())));
    }

    #[test]
    fn a_bad_choice_says_why() {
        assert_eq!(Choice::default().check(&catalog()), Err(CannotStart::NoItem));
        assert_eq!(check("belt", "gone"), Err(CannotStart::NoLeather));
        let reason = |r: &str| Err(CannotStart::Reason(r.into()));
        assert_eq!(check("belt", "soft"), reason("It is too soft for a belt."));
        assert_eq!(check("wallet", "veg"), reason("Make two card holders first."));
    }

    #[test]
    fn a_step_knows_its_group() {
        let group = |name: &str, count| StepGroup { name: name.into(), count };
        let mut step = StepView {
            number: 4,
            count: 6,
            groups: vec![group("Cut", 3), group("Glue", 2), group("Stitch", 1)],
            ..default()
        };
        let found = |step: &StepView| step.group().map(|(g, n)| (g.name.clone(), n));
        assert_eq!(found(&step), Some(("Glue".into(), 1)));
        assert_eq!(step.marks(), [0, 3, 5, 6]);
        step.number = 3;
        assert_eq!(found(&step), Some(("Cut".into(), 3)));
        step.number = 7;
        assert_eq!(found(&step), None);
        step.groups.clear();
        assert_eq!(step.marks().len(), 7);
    }
}
