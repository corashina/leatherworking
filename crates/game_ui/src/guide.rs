//! What the screens show about levels, tools and guidance. `app` fills it, `game_ui` draws it.
//!
//! A level is one item. The texts are ready for the player.

use bevy::platform::collections::HashMap;
use bevy::prelude::*;

use crate::view::{Face, Id};

pub struct GuidePlugin;

impl Plugin for GuidePlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Levels>()
            .init_resource::<Cutouts>()
            .init_resource::<GuideView>()
            .init_resource::<NextPlace>()
            .init_resource::<StepResult>()
            .init_resource::<LevelResult>()
            .init_resource::<CollectionView>()
            .init_resource::<ScoreView>()
            .init_resource::<ScoreResult>()
            .init_resource::<CustomerView>()
            .add_message::<CustomerSays>()
            .add_message::<ScorePop>();
    }
}

/// One goal of a level.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Star {
    /// For example `Quality 75 or more`.
    pub goal: String,
    pub earned: bool,
}

/// All levels, in the order of the path.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Levels {
    pub groups: Vec<LevelGroup>,
    /// The level that the player should make now.
    pub next: Option<Id>,
    /// The small things that stars bring into the workshop, from few stars to many.
    pub things: Vec<Thing>,
}

impl Levels {
    /// All stars of the player.
    pub fn earned(&self) -> usize {
        self.groups.iter().flat_map(|group| &group.levels).map(LevelView::earned).sum()
    }

    /// The first thing that the player does not have.
    pub fn next_thing(&self) -> Option<&Thing> {
        let earned = self.earned();
        self.things.iter().find(|thing| thing.stars > earned)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Thing {
    /// For example `a small plant`.
    pub name: String,
    /// The player gets it with this many stars.
    pub stars: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LevelGroup {
    /// Starts at 1.
    pub number: usize,
    pub levels: Vec<LevelView>,
    /// What opens this group. `None` when it is open.
    pub locked: Option<String>,
    /// How much of `locked` is done, for example 1 of 2 items.
    pub open_done: usize,
    pub open_all: usize,
}

/// `Catalog` has the picture, the skills and the minutes of the item with this id.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LevelView {
    /// The id of the item. Send `UiAction::Start` with it.
    pub id: Id,
    pub name: String,
    /// Its place on the path. Starts at 1.
    pub number: usize,
    pub stars: Vec<Star>,
    /// The best quality until now, 0..=100. `None` before the first time.
    pub best: Option<u8>,
    /// There is unfinished work on this item: the complete part of it, 0..=1.
    pub started: Option<f32>,
}

impl LevelView {
    pub fn earned(&self) -> usize {
        self.stars.iter().filter(|star| star.earned).count()
    }
}

/// The work on the bench. `StepView` has the name of the item and the buttons that work now.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct GuideView {
    /// What to do now, in one line. It does not tell the tool.
    pub job: String,
    pub steps: Vec<StepLine>,
    /// The amount of the current step, for example 14 of 22 `holes`. The unit can be `%`.
    pub done: usize,
    pub all: usize,
    pub unit: String,
    /// With `auto_tools`, only the tool in the hand.
    pub tools: Vec<ToolSlot>,
    /// The game gives the tools. Then `tools` is no choice. See `Settings::auto_tools`.
    pub auto_tools: bool,
    /// The ruler, when this step has a straight line. The key L takes it, and it stays beside the
    /// tool in the hand. It is `None` when `tools` has it.
    pub ruler: Option<ToolSlot>,
    /// The name of a tool shows only while the mouse is on it.
    pub names_on_mouse: bool,
    /// The player uses the fingers in this step. No tool is necessary.
    pub fingers: bool,
    /// One line after a wrong tool. It goes away with the correct tool.
    pub wrong: Option<String>,
    /// Help that opens by itself, only while the player learns.
    pub bubble: Option<Bubble>,
    /// The game shows the movement now.
    pub example: bool,
    /// What the hand does, beside the next place. Only with `Stages::quick`.
    pub sign: Option<Sign>,
    /// `UiAction::QuickFinish` works now. The key is F.
    pub can_finish: bool,
}

/// A movement of the mouse. The screen shows it as a small mouse with one or two words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    Click,
    /// Hold the left button, and follow the line.
    Trace,
    /// Hold the left button, then release it.
    Hit,
    /// Hold the left button, and pull away from the line.
    Pull,
    /// Hold the left button, and go over the full place.
    Rub,
    /// Hold the left button, and move slowly.
    Press,
    /// The key F does the rest.
    Finish,
    /// The patterns are placed, but one is on a flaw of the leather.
    Scar,
}

impl Sign {
    pub fn words(self) -> &'static str {
        match self {
            Self::Click => "Click",
            Self::Trace => "Hold and trace",
            Self::Hit => "Hold, let go",
            Self::Pull => "Hold and pull",
            Self::Rub => "Hold and rub",
            Self::Press => "Hold, go slowly",
            Self::Finish => "Finish it",
            Self::Scar => "Drag it off the scar",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StepLine {
    pub name: String,
    pub state: StepState,
    /// 0..=100, only for a complete step.
    pub score: Option<u8>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum StepState {
    #[default]
    Open,
    Now,
    Done,
    Skipped,
}

/// The place where the work continues. It moves with the camera, so it is not in `GuideView`.
/// `None` when there is no such place, or when the step is complete.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct NextPlace(pub Option<ScreenPlace>);

/// In logical pixels from the top left of the window.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ScreenPlace {
    pub at: Vec2,
    /// `false`: the place is outside the window. Then show an arrow at the border.
    pub in_view: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ToolSlot {
    pub id: Id,
    pub name: String,
    /// The number key that takes it, 1..=9. The ruler has 0, because its key is L.
    pub key: u8,
    pub state: ToolState,
}

impl GuideView {
    /// The player can work: the game gives the tools, the tool is in the hand, or no tool is necessary.
    pub fn has_tool(&self) -> bool {
        self.auto_tools
            || self.fingers
            || self.tools.iter().any(|tool| tool.state == ToolState::InHand)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ToolState {
    #[default]
    Free,
    InHand,
    /// The player tried it in this step, and it is wrong.
    Wrong,
    /// "Show me" points at it.
    Shown,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bubble {
    pub title: String,
    pub text: String,
    /// The tool to take. The help stands above it. `None`: the help is on the paper of the job.
    pub tool: Option<Id>,
}

/// The last complete step. Show it for a short time after each change of `count`.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct StepResult {
    /// It becomes larger with each complete step. 0: no step is complete.
    pub count: u32,
    pub name: String,
    /// 0..=100
    pub score: u8,
    /// What was good, or what to change.
    pub line: String,
    /// A star that is not possible now, because of this step. The text of its goal.
    pub lost_star: Option<String>,
    /// The points of the live score for this step. 0: it was paid before.
    pub points: u32,
    /// All work of the step was great or perfect, so `points` are doubled.
    pub clean: bool,
}

/// The live score of the work on the bench. The rules are in `craft::Run`.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScoreView {
    /// `false`: there is no work on the bench.
    pub on: bool,
    pub points: u32,
    /// `false`: a different part of the screen shows the points, for example in rush mode.
    pub shows_points: bool,
    /// The good work in a row, and the longest row.
    pub combo: u32,
    pub best_combo: u32,
    pub multiplier: u32,
    /// The combo that started this multiplier, and the one that starts the next.
    pub from: u32,
    pub next: Option<u32>,
}

/// The customer who gets the item on the bench, and the bonus goal.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq)]
pub struct CustomerView {
    /// `false`: nobody ordered the item on the bench.
    pub on: bool,
    pub name: String,
    pub face: Option<Face>,
    /// The name and the text of the goal. See `view::BonusView`.
    pub goal: String,
    pub text: String,
    /// How near the goal is, for example 12 of 20. `all` is 0 for a goal without a number.
    pub done: u32,
    pub all: u32,
    /// The player reached the goal.
    pub met: bool,
}

/// The customer says one short line to the player.
#[derive(Message, Clone, Debug, PartialEq, Eq)]
pub struct CustomerSays {
    pub text: String,
    /// The customer smiles during the line.
    pub happy: bool,
}

/// A short word at the tool, for example `Perfect +300`.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct ScorePop {
    /// In logical pixels from the top left of the window.
    pub at: Vec2,
    pub praise: Praise,
    pub points: u32,
    /// The multiplier that starts now.
    pub new_multiplier: Option<u32>,
    /// The length of the combo that ended now. 0: no combo ended.
    pub ended: u32,
    /// More of these follow quickly, so the screen joins them.
    pub flows: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Praise {
    /// Only the points.
    #[default]
    None,
    Off,
    Good,
    Great,
    Perfect,
}

impl Praise {
    pub fn word(self) -> &'static str {
        match self {
            Self::None => "",
            Self::Off => "Off",
            Self::Good => "Good",
            Self::Great => "Great",
            Self::Perfect => "Perfect",
        }
    }
}

/// The live score of the finished item, for the result screen.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ScoreResult {
    pub points: u32,
    /// The best points of this level before. `None` for the first time, and for practice.
    pub best_before: Option<u32>,
    pub best_combo: u32,
    /// The perfect parts of the work, and all parts.
    pub perfect: u32,
    pub beats: u32,
    /// The part of the best possible points, 0..=100. It is fair for small and large items.
    pub share: u8,
}

/// The rewards of the finished item. `ResultView` has the quality and the parts.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct LevelResult {
    /// The level, or `None` for an exercise and for an item from the shelf.
    pub id: Option<Id>,
    /// The goals, with the stars of this time.
    pub stars: Vec<Star>,
    /// The number of stars that the player did not have before.
    pub new_stars: usize,
    /// `None` after the first time.
    pub best_before: Option<u8>,
    /// What is open now, for example `Folding wallet`.
    pub opened: Vec<String>,
    /// What else is new, in one line. For example that customers order items now.
    pub news: Option<String>,
    /// The things that are new in the workshop, for example `a small plant`.
    pub new_things: Vec<String>,
    /// The next level on the path.
    pub next: Option<Id>,
    /// It becomes larger with each finished item. A new number starts the reveal.
    pub number: u32,
    /// The quality is higher than `best_before`.
    pub is_best: bool,
    /// The ids of `opened`.
    pub opened_items: Vec<Id>,
    /// The name of the group that is open now.
    pub opened_group: Option<String>,
    /// The first item in this leather.
    pub swatch: Option<NewSwatch>,
    /// The surprises. They are extra: the player already has the stars and the item.
    pub finds: Vec<FindView>,
    /// What is near now. The nearest is first.
    pub goals: Vec<NearGoal>,
    /// For each wish of the customer, then for the bonus goal: the item meets it. Empty without an
    /// order.
    pub order: Vec<bool>,
}

impl LevelResult {
    /// The player was better than before. The first time is not a new best.
    pub fn is_new_best(&self) -> bool {
        self.is_best && self.best_before.is_some()
    }

    /// The number of lines about new things.
    pub fn news_lines(&self) -> usize {
        usize::from(!self.new_things.is_empty()) + usize::from(self.swatch.is_some())
    }
}

/// A new leather in the collection.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NewSwatch {
    pub leather: String,
    pub picture: Option<Handle<Image>>,
    /// The name of its set, and how many leathers of the set the player has.
    pub set: String,
    pub done: usize,
    pub all: usize,
}

/// A surprise after a finished item.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FindView {
    pub title: String,
    pub text: String,
    pub picture: FindPicture,
}

impl FindView {
    /// All of it in one line.
    pub fn line(&self) -> String {
        format!("{}. {}", self.title, self.text)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub enum FindPicture {
    #[default]
    Coins,
    /// A free sheet of this leather.
    Leather(Option<Handle<Image>>),
    /// A look for the tools.
    Finish(FinishView),
}

/// A goal that the player can reach soon.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NearGoal {
    /// For example `1 more good item opens Pouches and cases.`
    pub text: String,
    /// The value before this item, the value now and the value of the goal.
    pub before: usize,
    pub done: usize,
    pub all: usize,
}

/// A colour for the metal and the handles of all tools.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct FinishView {
    pub id: Id,
    pub name: String,
    pub metal: Color,
    pub handle: Color,
    pub owned: bool,
    /// How the player gets it.
    pub how: String,
    /// The tools have it now.
    pub chosen: bool,
}

/// What the player collects. See `Panel::Collection`.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct CollectionView {
    pub sets: Vec<SwatchSet>,
    pub finishes: Vec<FinishView>,
}

/// Leathers that belong together. A full set gives a finish.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SwatchSet {
    pub name: String,
    pub swatches: Vec<LeatherSwatch>,
    /// The name of the finish.
    pub reward: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LeatherSwatch {
    pub name: String,
    pub picture: Option<Handle<Image>>,
    pub owned: bool,
}

impl CollectionView {
    /// What the player has, and all that there is.
    pub fn count(&self) -> (usize, usize) {
        let swatches = self.sets.iter().flat_map(|set| &set.swatches).map(|swatch| swatch.owned);
        let all = swatches.chain(self.finishes.iter().map(|finish| finish.owned));
        all.fold((0, 0), |(have, all), owned| (have + usize::from(owned), all + 1))
    }
}

/// The name of a group of levels.
pub fn group_name(number: usize) -> String {
    match number {
        1 => "First pieces",
        2 => "Pouches and cases",
        3 => "Everyday things",
        4 => "Bags and sheaths",
        5 => "Large bags",
        6 => "Leather to wear",
        _ => return format!("Group {number}"),
    }
    .into()
}

/// A picture without a background, and its size in pixels.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cutout {
    pub image: Handle<Image>,
    pub size: Vec2,
}

/// The pictures that lie on the leather of the screens. `app` fills it when the game starts.
#[derive(Resource, Clone, Debug, Default)]
pub struct Cutouts {
    /// By the id of the tool. The working end is at the top.
    pub tools: HashMap<Id, Cutout>,
    /// By the id of the item.
    pub items: HashMap<Id, Cutout>,
}
