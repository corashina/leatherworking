//! Today's challenge: one round of rush mode with the same pieces for the full day, and two rules.
//! The rules of a round are in `craft::rush`. `rush` plays the round.
//!
//! The save has the part `daily`. The card with stamps never loses a stamp, and a day without a
//! round changes nothing. The challenge has its own best points, so it does not change `rush`.

use bevy::prelude::*;
use craft::rush::{Round, daily_twists, stars};
use game_ui::guide::{FindPicture, FindView};
use game_ui::reveal::coins_text;
use game_ui::rush::{DailyGain, DailyView, RushView};
use game_ui::view::Stages;
use leather_core::ecs::BenchSet;
use serde::{Deserialize, Serialize};
use shop::ecs::{Save, ShopCatalog};
use shop::{Gift, ShopAction};

use crate::finds::{self, Finds};
use crate::rush::{Best, twist_view};
use crate::save;

/// A full card has this many stamps.
const CARD: u32 = 5;
const STAMP_COINS: u32 = 10;
/// The first full card gives this look for the tools. Each later one gives coins.
const LOOK: &str = "ice";
const CARD_COINS: u32 = 60;

pub struct DailyPlugin;

impl Plugin for DailyPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Daily>()
            .insert_resource(Today(today()))
            // `rush` writes the other fields of `RushView` in this set too.
            .add_systems(Update, (change_day, show).chain().before(BenchSet::Input));
    }
}

/// The day of the player. It counts from 1970-01-01, in the time zone of the player.
#[derive(Resource, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Today(pub u32);

const DAY_MS: f64 = 86_400_000.0;

#[cfg(target_arch = "wasm32")]
fn today() -> u32 {
    let now = js_sys::Date::new_0();
    ((now.get_time() - now.get_timezone_offset() * 60_000.0) / DAY_MS) as u32
}

/// A desktop build is for tests and development. It does not know the time zone.
#[cfg(not(target_arch = "wasm32"))]
fn today() -> u32 {
    let now = std::time::UNIX_EPOCH.elapsed().unwrap_or_default();
    (now.as_secs_f64() * 1_000.0 / DAY_MS) as u32
}

/// The page can stay open at night. A test sets its own day.
fn change_day(time: Res<Time<Real>>, mut day: ResMut<Today>, mut wait_s: Local<f32>) {
    *wait_s += time.delta_secs();
    if cfg!(target_arch = "wasm32") && *wait_s > 1.0 {
        *wait_s = 0.0;
        day.set_if_neq(Today(today()));
    }
}

/// The part `daily` of the save.
#[derive(Resource, Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Daily {
    /// The day of the last full round. The next four are for this day.
    day: u32,
    points: u32,
    rounds: u32,
    /// The points of the best round after each piece.
    trace: Vec<u32>,
    /// All stamps until now.
    pub stamps: u32,
    /// The day of the last stamp.
    stamp_day: u32,
}

/// What a round changed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Added {
    best_before: Option<u32>,
    stamp: bool,
    /// The number of full cards, when this stamp filled one.
    full_cards: Option<u32>,
}

impl Daily {
    fn best(&self, day: u32) -> Option<u32> {
        (self.day == day && self.rounds > 0).then_some(self.points)
    }

    /// The points more than in the best round of this day, after this number of pieces.
    pub fn lead(&self, day: u32, pieces: u32, points: u32) -> Option<i32> {
        let best = self.best(day)?;
        // The best round can have fewer pieces. Then its final points count.
        let then = self.trace.get((pieces as usize).checked_sub(1)?).copied().unwrap_or(best);
        Some((i64::from(points) - i64::from(then)).clamp(-i64::from(i32::MAX), i32::MAX.into())
            as i32)
    }

    /// A full round. `trace` has its points after each piece.
    fn add(&mut self, day: u32, round: &Round, trace: &[u32]) -> Added {
        let mut added = Added { best_before: self.best(day), ..default() };
        if added.best_before.is_none() {
            (self.day, self.points, self.rounds) = (day, 0, 0);
            self.trace.clear();
        }
        self.rounds = self.rounds.saturating_add(1);
        if round.points >= self.points {
            self.points = round.points;
            self.trace = trace.to_vec();
        }
        // A clock that goes back gives no second stamp.
        if round.pieces > 0 && day > self.stamp_day {
            self.stamp_day = day;
            self.stamps += 1;
            added.stamp = true;
            added.full_cards = self.stamps.is_multiple_of(CARD).then_some(self.stamps / CARD);
        }
        added
    }

    /// The stamps on the card of this day. A full card stays until the next day.
    fn on_card(&self, day: u32) -> u32 {
        match self.stamps % CARD {
            0 if self.stamps > 0 && self.stamp_day == day => CARD,
            stamps => stamps,
        }
    }
}

/// Gives coins and looks that are not from a finished item.
#[derive(bevy::ecs::system::SystemParam)]
pub struct Prizes<'w> {
    pub save: ResMut<'w, Save>,
    pub finds: ResMut<'w, Finds>,
    shop: Res<'w, ShopCatalog>,
    stages: Res<'w, Stages>,
}

impl Prizes<'_> {
    /// The coins that the player got. 0 without a shop, so also in free mode.
    pub fn coins(&mut self, coins: u32) -> u32 {
        let gift = ShopAction::TakeGift(Gift::Coins(coins));
        if self.stages.shop && self.save.0.act(&self.shop.0, gift).is_ok() { coins } else { 0 }
    }

    /// Adds a full round of the challenge. Gives the best points before it and what it brings.
    pub fn add_daily(
        &mut self,
        daily: &mut Daily,
        day: u32,
        round: &Round,
        trace: &[u32],
    ) -> (Option<u32>, DailyGain) {
        let added = daily.add(day, round, trace);
        save::store_daily(&mut self.save.0, daily);
        let mut gain = DailyGain::default();
        if added.stamp {
            gain.stamp_coins = Some(self.coins(STAMP_COINS));
        }
        if added.full_cards.is_some() {
            gain.reward = Some(self.full_card());
        }
        (added.best_before, gain)
    }

    fn full_card(&mut self) -> FindView {
        if let Some(look) = self.finds.earn(&mut self.save.0, LOOK) {
            return FindView {
                title: format!("Full card! New look: {}", look.name),
                text: "A new look for all your tools.".into(),
                picture: FindPicture::Finish(look),
            };
        }
        let title = match self.coins(CARD_COINS) {
            0 => "Full card!".into(),
            coins => format!("Full card! +{}", coins_text(coins)),
        };
        FindView { title, ..default() }
    }
}

fn show(
    (today, best): (Res<Today>, Res<Best>),
    daily: Res<Daily>,
    finds: Res<Finds>,
    mut stages: ResMut<Stages>,
    mut view: ResMut<RushView>,
) {
    let day = today.0;
    let changed = today.is_changed() || daily.is_changed() || finds.is_changed();
    if changed {
        let rules = |day| daily_twists(day).into_iter().filter_map(twist_view);
        let names: Vec<_> = rules(day.saturating_add(1)).map(|rule| rule.name).collect();
        let best = daily.best(day);
        let look = finds::look(LOOK).filter(|_| !finds.has_earned(LOOK));
        let new = DailyView {
            rules: rules(day).collect(),
            tomorrow: names.join(" and "),
            best,
            stars: stars(best.unwrap_or(0)),
            stamps: daily.on_card(day),
            stamps_all: CARD,
            reward: look.map_or_else(|| coins_text(CARD_COINS), |look| look.name),
        };
        if view.daily != new {
            view.daily = new;
        }
    }
    // A player who does not know rush mode gets no sign.
    let is_new = best.rounds > 0 && daily.best(day).is_none();
    if stages.new_daily != is_new {
        stages.new_daily = is_new;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round(points: u32, pieces: u32) -> Round {
        let mut round = Round::daily(7);
        (round.points, round.pieces) = (points, pieces);
        round
    }

    #[test]
    fn a_day_gives_one_stamp_and_keeps_its_best_round() {
        let mut daily = Daily::default();
        let first = daily.add(7, &round(500, 2), &[100, 500]);
        assert_eq!(first, Added { best_before: None, stamp: true, full_cards: None });
        let second = daily.add(7, &round(400, 1), &[400]);
        assert_eq!(second, Added { best_before: Some(500), ..default() });
        assert_eq!((daily.best(7), daily.trace.as_slice()), (Some(500), &[100, 500][..]));
        daily.add(7, &round(900, 1), &[900]);
        assert_eq!((daily.best(7), daily.stamps), (Some(900), 1));
        assert_eq!(daily.best(8), None, "the next day starts again");
        assert!(daily.add(9, &round(10, 1), &[10]).stamp);
        assert_eq!((daily.best(9), daily.stamps), (Some(10), 2), "a missed day costs nothing");
    }

    #[test]
    fn a_round_without_a_piece_and_an_old_day_give_no_stamp() {
        let mut daily = Daily::default();
        assert!(!daily.add(7, &round(0, 0), &[]).stamp);
        assert!(daily.add(7, &round(10, 1), &[10]).stamp);
        assert!(!daily.add(6, &round(10, 1), &[10]).stamp);
    }

    #[test]
    fn the_fifth_stamp_fills_the_card() {
        let mut daily = Daily::default();
        let full: Vec<_> =
            (1..=10).map(|day| daily.add(day, &round(1, 1), &[1]).full_cards).collect();
        assert_eq!((full[4], full[9]), (Some(1), Some(2)));
        assert_eq!(full.iter().flatten().count(), 2);
        assert_eq!((daily.on_card(10), daily.on_card(11)), (5, 0));
        daily.add(12, &round(1, 1), &[1]);
        assert_eq!(daily.on_card(12), 1);
    }

    #[test]
    fn the_lead_compares_the_same_piece() {
        let mut daily = Daily::default();
        assert_eq!(daily.lead(7, 1, 300), None, "the first round has nothing to race");
        daily.add(7, &round(900, 2), &[200, 700]);
        assert_eq!(daily.lead(7, 1, 300), Some(100));
        assert_eq!(daily.lead(7, 2, 300), Some(-400));
        assert_eq!(daily.lead(7, 3, 1_000), Some(100), "the best round had two pieces");
        assert_eq!(daily.lead(8, 1, 300), None);
    }
}
