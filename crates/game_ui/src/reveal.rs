//! The reveal of a finished item: the stars land one by one, the numbers count up, and the surprises
//! open. One clock drives all of it, so a screen that is built again continues at the same place.
//!
//! One click shows everything at once. With "Less movement", everything is in its place immediately.
//! `RevealCue` tells other crates what happens, for example to play a sound.

use bevy::prelude::*;
use bevy::ui::{UiGlobalTransform, Val2};

use crate::combo::with_spaces;
use crate::guide::LevelResult;
use crate::screen::{Place, Screens};
use crate::settings::Settings;
use crate::skin::Skin;
use crate::view::{ResultView, ShopView};
use crate::widgets::shadow;

pub struct RevealPlugin;

impl Plugin for RevealPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Reveal>().init_resource::<Purse>().add_message::<RevealCue>();
    }
}

/// A moment of the reveal. Each comes one time for one finished item.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub enum RevealCue {
    /// The item shows.
    Start,
    /// A star lands. The first one has the number 0. `last`: it is the third star.
    Star { number: usize, last: bool },
    /// The quality is better than before.
    NewBest,
    /// A thing for the workshop, or a new leather for the collection.
    New,
    /// A new group of levels is open.
    Opened,
    /// The parcel with a surprise shakes.
    Parcel,
    /// It opens.
    Find,
    /// All is visible. `skipped`: the player did not wait.
    End { skipped: bool },
    /// The customer looks at one wish. `last`: it is the bonus goal.
    Wish { met: bool, last: bool },
}

/// When each part comes, in seconds after the start.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub title: f32,
    pub panel: f32,
    pub quality: f32,
    pub stars: Vec<f32>,
    pub best: Option<f32>,
    /// The new things under the title, one after the other.
    pub news: Vec<f32>,
    pub price: f32,
    /// The wishes of the customer, one after the other, then the bonus goal.
    pub wishes: Vec<f32>,
    /// The price counts up.
    pub pay: f32,
    pub goals: f32,
    pub opened: Option<f32>,
    pub finds: Vec<f32>,
    /// The parcel of a customer, after the delivery.
    pub gift: Option<f32>,
    pub end: f32,
    /// For each of `wishes`: the item meets it.
    met: Vec<bool>,
}

/// The parcel shakes for this time, then it opens.
pub const PARCEL_SECONDS: f32 = 0.75;
const VEIL_SECONDS: f32 = 0.7;

impl Plan {
    pub fn new(result: &LevelResult) -> Self {
        let mut plan = Self { title: 0.1, panel: 0.75, quality: 1.05, ..default() };
        let mut at = plan.quality + 0.65;
        let mut next = |wait: f32| {
            let now = at;
            at += wait;
            now
        };
        let earned = result.stars.iter().filter(|star| star.earned).count();
        // The last star needs a little more time, so the player waits for it.
        plan.stars = (0..earned).map(|i| next(if i == 1 { 0.5 } else { 0.38 })).collect();
        plan.best = result.is_new_best().then(|| next(0.3));
        plan.price = next(0.25);
        plan.met.clone_from(&result.order);
        let count = result.order.len();
        plan.wishes = (1..=count).map(|i| next(if i == count { 0.45 } else { 0.24 })).collect();
        plan.pay = if count == 0 { plan.price + 0.1 } else { next(0.7) };
        plan.news = (0..result.news_lines()).map(|_| next(0.3)).collect();
        plan.goals = next(0.35);
        plan.opened = (!result.opened.is_empty()).then(|| next(0.6));
        plan.finds = result.finds.iter().map(|_| next(PARCEL_SECONDS + 0.45)).collect();
        plan.end = next(0.0) + 0.2;
        plan
    }

    /// After a delivery, all is there and only the parcel of the customer comes.
    fn with_gift(result: &LevelResult) -> Self {
        const LONG_AGO: f32 = -60.0;
        let mut plan = Self::new(result);
        for time in
            [&mut plan.title, &mut plan.panel, &mut plan.quality, &mut plan.price, &mut plan.pay]
                .into_iter()
                .chain([&mut plan.goals])
                .chain(&mut plan.stars)
                .chain(&mut plan.best)
                .chain(&mut plan.news)
                .chain(&mut plan.wishes)
                .chain(&mut plan.opened)
                .chain(&mut plan.finds)
        {
            *time = LONG_AGO;
        }
        // The coins fly first.
        let gift = 1.0;
        plan.gift = Some(gift);
        plan.end = gift + PARCEL_SECONDS + 0.5;
        plan
    }

    fn cues(&self) -> impl Iterator<Item = (f32, RevealCue)> {
        let last = self.stars.len() == 3;
        let stars = self.stars.iter().enumerate();
        let stars = stars.map(move |(number, at)| {
            (at + LAND, RevealCue::Star { number, last: last && number == 2 })
        });
        let wishes = self.wishes.iter().zip(&self.met).enumerate();
        let wishes = wishes.map(|(i, (at, met))| {
            (*at, RevealCue::Wish { met: *met, last: i + 1 == self.met.len() })
        });
        let start = self.gift.is_none().then_some((0.0, RevealCue::Start));
        start
            .into_iter()
            .chain(stars)
            .chain(wishes)
            .chain(self.gift.map(|at| (at, RevealCue::Parcel)))
            .chain(self.gift.map(|at| (at + PARCEL_SECONDS, RevealCue::Find)))
            .chain(self.best.map(|at| (at, RevealCue::NewBest)))
            .chain(self.news.iter().map(|at| (*at, RevealCue::New)))
            .chain(self.opened.map(|at| (at, RevealCue::Opened)))
            .chain(self.finds.iter().map(|at| (*at, RevealCue::Parcel)))
            .chain(self.finds.iter().map(|at| (at + PARCEL_SECONDS, RevealCue::Find)))
    }
}

/// The clock of the reveal.
#[derive(Resource, Clone, Debug, Default, PartialEq)]
pub struct Reveal {
    /// `LevelResult::number` of the item.
    number: u32,
    age: f32,
    pub plan: Plan,
    is_running: bool,
    /// The parcel of the customer came for this item.
    gift_came: bool,
}

impl Reveal {
    /// The parts of the result still come. The buttons are not there yet.
    pub fn is_running(&self) -> bool {
        self.is_running
    }

    /// Seconds after the start. It is infinite when no reveal runs.
    pub fn age(&self) -> f32 {
        if self.is_running { self.age } else { f32::INFINITY }
    }

    /// Changes with each reveal.
    pub fn number(&self) -> u32 {
        self.number
    }

    /// The coins from a surprise count only when the parcel is open.
    fn holds_purse(&self) -> bool {
        self.plan.finds.iter().any(|at| self.age() < at + PARCEL_SECONDS)
    }
}

/// A click that finishes the item must not also end the reveal.
const FIRST_SKIP: f32 = 0.25;

/// Moves the clock. A new item starts it, and a click ends it.
#[expect(clippy::too_many_arguments, reason = "each kind of input can end the reveal")]
pub(crate) fn run(
    time: Res<Time<Real>>,
    settings: Res<Settings>,
    screens: Res<Screens>,
    (result, view): (Res<LevelResult>, Res<ResultView>),
    mouse: Res<ButtonInput<MouseButton>>,
    keyboard: Res<ButtonInput<KeyCode>>,
    mut reveal: ResMut<Reveal>,
    mut cues: MessageWriter<RevealCue>,
) {
    let is_here = screens.place() == Place::Result;
    let mut before = reveal.age;
    if is_here && result.id.is_some() && result.number != reveal.number {
        let plan = Plan::new(&result);
        *reveal = Reveal { number: result.number, plan, is_running: true, ..default() };
        before = -1.0;
    } else if is_here
        && !reveal.is_running
        && !reveal.gift_came
        && result.id.is_some()
        && view.sale.as_ref().is_some_and(|sale| sale.gift.is_some())
    {
        let (number, plan) = (reveal.number, Plan::with_gift(&result));
        *reveal = Reveal { number, age: 0.0, plan, is_running: true, gift_came: true };
        before = -1.0;
    } else if reveal.is_running {
        // The first picture of a new screen can take long. The movement must still be visible.
        reveal.age += time.delta_secs().min(0.05);
    } else {
        return;
    }
    let keys = [KeyCode::Space, KeyCode::Enter, KeyCode::Escape];
    // At the release, because the buttons come then. A press would start on nothing and end on a
    // button.
    let asks = mouse.just_released(MouseButton::Left) || keyboard.any_just_released(keys);
    let skipped = asks && reveal.age > FIRST_SKIP && screens.panels().is_empty();
    let (age, end) = (reveal.age, reveal.plan.end);
    if settings.less_motion || skipped || !is_here {
        reveal.is_running = false;
        cues.write(RevealCue::End { skipped: true });
        return;
    }
    cues.write_batch(reveal.plan.cues().filter(|(at, _)| before < *at && *at <= age).map(|c| c.1));
    if age >= end {
        reveal.is_running = false;
        cues.write(RevealCue::End { skipped: false });
    }
}

/// How a part of the result comes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    /// A black cover that goes away.
    Veil,
    /// It comes from the right side.
    FromRight,
    /// It comes down from above, a little, while it becomes large.
    Appear,
    /// It falls from the player onto the leather, and springs.
    Land,
    /// It grows from nothing, a little too large at first.
    Pop,
    /// A small light flies away and goes out.
    Spark(Vec2),
    /// The parcel shakes, then it opens and goes away.
    Parcel,
    /// The number in the text counts to this one. The text can have words after it.
    Count(u32),
    /// The stitches of `Skin::Row` go from the first number to the second one.
    Sew(u32, u32),
}

/// Add it to a node of the result. `at` is a time of the `Plan`.
#[derive(Component, Clone, Copy, Debug)]
#[require(UiTransform)]
pub struct Show {
    pub act: Act,
    pub at: f32,
}

impl Show {
    pub fn new(act: Act, at: f32) -> Self {
        Self { act, at }
    }
}

/// The time from the start of `Act::Land` until the star touches the leather.
const LAND: f32 = 0.16;

fn slow_down(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

/// 0 at the start, a little more than 1 near the end, then 1.
fn pop(t: f32) -> f32 {
    let u = t - 1.0;
    1.0 + 2.7 * u.powi(3) + 1.7 * u.powi(2)
}

/// A star is large and near, then it lies flat for a moment, then it springs.
fn land(seconds: f32) -> Vec2 {
    if seconds <= 0.0 {
        return Vec2::ZERO;
    }
    if seconds < LAND {
        let t = seconds / LAND;
        return Vec2::splat(2.8 - 1.8 * t * t);
    }
    let after = seconds - LAND;
    let swing = 0.32 * (-9.0 * after).exp() * (after * 24.0).cos();
    if after > 0.6 { Vec2::ONE } else { Vec2::new(1.0 + swing, 1.0 - swing) }
}

/// The scale and the turn of the parcel. It shakes more and more.
fn parcel(seconds: f32) -> (f32, f32) {
    let open = seconds - PARCEL_SECONDS;
    if seconds <= 0.0 {
        (0.0, 0.0)
    } else if open < 0.0 {
        let t = seconds / PARCEL_SECONDS;
        (pop((seconds / 0.25).min(1.0)) + 0.1 * t, 0.16 * t * (seconds * 46.0).sin())
    } else {
        ((1.1 + open * 3.0) * (1.0 - open / 0.14).max(0.0), 0.0)
    }
}

type Moving<'a> = (
    &'a Show,
    &'a mut UiTransform,
    Option<&'a mut Text>,
    Option<&'a mut Skin>,
    Option<&'a mut BackgroundColor>,
);

/// Puts each part at its place for the time of the clock.
pub(crate) fn play(reveal: Res<Reveal>, mut parts: Query<Moving>) {
    let clock = reveal.age();
    for (show, mut place, text, skin, color) in &mut parts {
        let age = clock - show.at;
        let part = |seconds: f32| (age / seconds).clamp(0.0, 1.0);
        let mut new = *place;
        match show.act {
            Act::Veil => {
                let alpha = 1.0 - part(VEIL_SECONDS).powi(2);
                if let Some(mut color) = color {
                    color.set_if_neq(BackgroundColor(color.0.with_alpha(alpha)));
                }
            }
            Act::FromRight => {
                new.translation = Val2::px(520.0 * (1.0 - slow_down(part(0.45))), 0.0)
            }
            Act::Appear => {
                let t = slow_down(part(0.3));
                new.translation = Val2::px(0.0, -18.0 * (1.0 - t));
                new.scale = Vec2::splat(t);
            }
            Act::Land => new.scale = land(age.min(9.0)),
            Act::Pop => new.scale = Vec2::splat(pop(part(0.4)).max(0.0)),
            Act::Spark(way) => {
                let t = part(0.55);
                let goes = way * slow_down(t);
                new.translation = Val2::px(goes.x, goes.y + 26.0 * t * t);
                new.scale = Vec2::splat(if t > 0.0 { 1.0 - t } else { 0.0 });
            }
            Act::Parcel => {
                let (scale, turn) = parcel(age.min(9.0));
                new.scale = Vec2::splat(scale);
                new.rotation = Rot2::radians(turn);
            }
            Act::Count(to) => {
                if let Some(mut text) = text {
                    let now = (to as f32 * slow_down(part(0.8))).round() as u32;
                    let line = with_number(&text.0, now);
                    if text.0 != line {
                        text.0 = line;
                    }
                }
            }
            Act::Sew(from, to) => {
                if let Some(mut skin) = skin
                    && let Skin::Row { all, on, weak, .. } = *skin
                {
                    let more = to.saturating_sub(from) as f32 * slow_down(part(0.7));
                    let done = from.min(to) + more.round() as u32;
                    skin.set_if_neq(Skin::Row { all, done, on, weak });
                }
            }
        }
        place.set_if_neq(new);
    }
}

/// Changes the number at the start of a text. The words after it stay: `39 040 points`.
fn with_number(text: &str, number: u32) -> String {
    let words = text.trim_start_matches(|c: char| c.is_ascii_digit() || c == ' ');
    let space = if words.is_empty() { "" } else { " " };
    format!("{}{space}{words}", with_spaces(number))
}

/// The coins that the screens show. They follow the coins of the player and count up or down.
#[derive(Resource, Clone, Copy, Debug, Default, PartialEq)]
pub struct Purse {
    from: u32,
    to: u32,
    shown: u32,
    age: f32,
    /// The game told the number of coins at least one time.
    is_known: bool,
}

impl Purse {
    pub fn shown(&self) -> u32 {
        self.shown
    }

    /// The first number, and the coins of a different game, do not count up.
    fn jump(&mut self, coins: u32) {
        *self = Self { from: coins, to: coins, shown: coins, age: COUNT, is_known: true };
    }
}

/// The seconds for the numbers of the purse.
const COUNT: f32 = 0.9;
/// The first coin needs this time from the item to the purse.
const FLIGHT: f32 = 0.55;

/// The text with the number of coins. `widgets::coins` adds it.
#[derive(Component)]
pub(crate) struct PurseText;

/// The coin beside the number. Coins fly to it.
#[derive(Component)]
pub(crate) struct PurseCoin;

/// Coins fly from here to the purse when the player gets them.
#[derive(Component)]
pub(crate) struct CoinSource;

/// One coin in the air.
#[derive(Component)]
pub(crate) struct Flying {
    from: Vec2,
    age: f32,
}

#[expect(
    clippy::too_many_arguments,
    reason = "the coins go from one place of the screen to another"
)]
pub(crate) fn count_purse(
    mut commands: Commands,
    time: Res<Time<Real>>,
    settings: Res<Settings>,
    screens: Res<Screens>,
    reveal: Res<Reveal>,
    shop: Res<ShopView>,
    result: Res<ResultView>,
    mut purse: ResMut<Purse>,
    mut texts: Query<&mut Text, With<PurseText>>,
    mut coins: Query<(Entity, &UiGlobalTransform, &mut UiTransform), With<PurseCoin>>,
    sources: Query<(&UiGlobalTransform, &ComputedNode), With<CoinSource>>,
) {
    let mut now = *purse;
    if now.to != shop.coins || !now.is_known {
        // The first screen comes after a load. Only there, the number can be from a different game.
        let is_load = !now.is_known || screens.place() == Place::Choose;
        if is_load || settings.less_motion {
            now.jump(shop.coins);
        } else if !reveal.holds_purse() {
            let more = shop.coins.saturating_sub(now.to);
            let source = sources.iter().next().filter(|_| more > 0);
            let wait = if source.is_some() { FLIGHT * 0.8 } else { 0.0 };
            now = Purse { from: now.shown, to: shop.coins, age: -wait, ..now };
            if let Some((source, node)) = source
                && let Some((purse, to, _)) = coins.iter().next()
            {
                let from = (source.translation - to.translation) * node.inverse_scale_factor();
                spray(&mut commands, purse, from, more, result.quality.into());
            }
        }
    }
    if now.age < COUNT {
        now.age += time.delta_secs().min(0.05);
        let t = slow_down((now.age / COUNT).clamp(0.0, 1.0));
        now.shown = (now.from as f32 + (now.to as f32 - now.from as f32) * t).round() as u32;
    }
    // The coin beats while the number changes.
    let beat =
        if now.age > 0.0 && now.age < COUNT { 0.16 * (now.age * 38.0).sin().abs() } else { 0.0 };
    for (_, _, mut place) in &mut coins {
        let scale = Vec2::splat(1.0 + beat);
        if place.scale != scale {
            place.scale = scale;
        }
    }
    purse.set_if_neq(now);
    let line = coins_text(now.shown);
    for mut text in &mut texts {
        if text.0 != line {
            text.0.clone_from(&line);
        }
    }
}

pub fn coins_text(coins: u32) -> String {
    if coins == 1 { "1 coin".into() } else { format!("{} coins", with_spaces(coins)) }
}

/// Some coins that start at `from`, seen from the purse.
fn spray(commands: &mut Commands, purse: Entity, from: Vec2, coins: u32, seed: u32) {
    let count = (coins / 4).clamp(4, 14);
    commands.entity(purse).with_children(|p| {
        for i in 0..count {
            let turn = (i * 7 + seed) as f32 * 2.4;
            let start = from + Vec2::new(turn.cos() * 46.0, turn.sin() * 22.0);
            let node = Node {
                position_type: PositionType::Absolute,
                left: px(1),
                top: px(1),
                width: px(24),
                height: px(24),
                border_radius: BorderRadius::MAX,
                ..default()
            };
            let place = UiTransform { scale: Vec2::ZERO, ..default() };
            let flying = Flying { from: start, age: -0.045 * i as f32 };
            p.spawn((
                node,
                Skin::Coin,
                shadow(2.0),
                place,
                flying,
                GlobalZIndex(20),
                Pickable::IGNORE,
            ));
        }
    });
}

/// A coin jumps up first, then it goes to the purse faster and faster.
pub(crate) fn fly(
    mut commands: Commands,
    time: Res<Time<Real>>,
    mut coins: Query<(Entity, &mut Flying, &mut UiTransform)>,
) {
    for (entity, mut coin, mut place) in &mut coins {
        coin.age += time.delta_secs().min(0.05);
        let t = coin.age / FLIGHT;
        if t >= 1.0 {
            commands.entity(entity).try_despawn();
        } else if t > 0.0 {
            let at = coin.from * (1.0 - t * t) - Vec2::Y * 90.0 * (t * std::f32::consts::PI).sin();
            place.translation = Val2::px(at.x, at.y);
            place.scale = Vec2::splat(pop((t * 4.0).min(1.0)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guide::{FindView, Star};

    fn result(earned: usize) -> LevelResult {
        let star = |i| Star { goal: String::new(), earned: i < earned };
        LevelResult { stars: (0..3).map(star).collect(), best_before: Some(90), ..default() }
    }

    #[test]
    fn each_part_comes_after_the_one_before() {
        let full = LevelResult {
            best_before: None,
            opened: vec!["Belt".into()],
            new_things: vec!["a mug".into()],
            finds: vec![FindView::default(), FindView::default()],
            ..result(3)
        };
        let plan = Plan::new(&full);
        let times: Vec<f32> = [plan.panel, plan.quality]
            .into_iter()
            .chain(plan.stars.clone())
            .chain([plan.price])
            .chain(plan.news.clone())
            .chain([plan.goals])
            .chain(plan.opened)
            .chain(plan.finds.clone())
            .chain([plan.end])
            .collect();
        assert!(times.is_sorted_by(|a, b| a < b), "{times:?}");
        assert!(plan.finds[1] + PARCEL_SECONDS < plan.end);
        assert!(plan.end < 8.0, "{}", plan.end);
        assert!(Plan::new(&result(1)).end < 3.5, "a small result is short");
    }

    #[test]
    fn a_number_that_counts_keeps_its_words() {
        assert_eq!(with_number("0 points", 39_040), "39 040 points");
        assert_eq!(with_number("39 040 points", 7), "7 points");
        assert_eq!(with_number("0", 94), "94");
    }

    #[test]
    fn the_third_star_is_the_large_one() {
        let last = |earned| {
            let plan = Plan::new(&result(earned));
            let is_last = |cue: &RevealCue| matches!(cue, RevealCue::Star { last: true, .. });
            plan.cues().filter(|(_, cue)| is_last(cue)).count()
        };
        assert_eq!((last(2), last(3)), (0, 1));
    }

    #[test]
    fn each_movement_ends_in_its_place() {
        assert_eq!(land(9.0), Vec2::ONE);
        assert_eq!(land(0.0), Vec2::ZERO);
        assert!(land(0.01).x > 2.0, "the star comes from the player");
        assert!((pop(1.0) - 1.0).abs() < 1e-6);
        assert!(parcel(9.0).0.abs() < 1e-6 && parcel(PARCEL_SECONDS * 0.9).0 > 0.9);
    }
}
