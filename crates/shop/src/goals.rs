//! The bonus goal of an order. It makes each order a small mission with its own twist.
//!
//! A goal is always extra: without it, the customer still takes the item and pays for the wishes.

use std::cell::RefCell;
use std::collections::HashMap;

use leather_data::{ColorUse, find_design};
use serde::{Deserialize, Serialize};

use crate::catalog::{LeatherNeeds, OrderPrices};
use crate::customers::customers;
use crate::state::Details;

/// Work that can be clean from its start to its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CleanWork {
    Cut,
    Stitches,
}

/// How the player made an item. The live score gives it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feats {
    /// The longest combo.
    pub row: u32,
    /// The number of perfect beats.
    pub perfect: u32,
    /// The work with one or more steps without a mistake.
    pub clean: Vec<CleanWork>,
}

/// What the customer hides in a riddle.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    /// A colour id of `leather_data::Catalog::colors_for`.
    Color(ColorUse, String),
    /// An id of `leather_data::DESIGNS`.
    Design(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Goal {
    /// A combo of this length.
    Row(u32),
    /// This number of perfect beats.
    Perfect(u32),
    /// One step of this work without a mistake.
    Clean(CleanWork),
    /// The player finds the colour or the design. The customer tells the answer at the end.
    Riddle(Answer),
    /// Any colour, but not the usual one.
    Surprise(ColorUse),
}

/// The kinds of goals that a customer likes. See `Customer::likes`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GoalKind {
    Row,
    Perfect,
    Clean,
    Riddle,
    Surprise,
}

impl GoalKind {
    pub const ALL: [Self; 5] =
        [Self::Row, Self::Perfect, Self::Clean, Self::Riddle, Self::Surprise];
}

impl Goal {
    pub fn kind(&self) -> GoalKind {
        match self {
            Self::Row(_) => GoalKind::Row,
            Self::Perfect(_) => GoalKind::Perfect,
            Self::Clean(_) => GoalKind::Clean,
            Self::Riddle(_) => GoalKind::Riddle,
            Self::Surprise(_) => GoalKind::Surprise,
        }
    }

    pub fn is_met(&self, details: &Details) -> bool {
        let Details { colors, designs, feats, .. } = details;
        match self {
            Self::Row(count) => feats.row >= *count,
            Self::Perfect(count) => feats.perfect >= *count,
            Self::Clean(work) => feats.clean.contains(work),
            Self::Riddle(Answer::Color(what, id)) => colors.get(what) == Some(id),
            Self::Riddle(Answer::Design(id)) => designs.contains(id),
            Self::Surprise(what) => colors.get(what).is_some_and(|id| !is_usual(*what, id)),
        }
    }

    /// The text of the riddle.
    pub fn riddle(&self) -> Option<&'static str> {
        match self {
            Self::Riddle(answer) => customers().riddle(answer),
            _ => None,
        }
    }

    /// False when newer data does not have the answer.
    pub(crate) fn is_known(&self) -> bool {
        match self {
            Self::Riddle(answer) => {
                let exists = match answer {
                    Answer::Color(what, id) => {
                        let colors = leather_data::catalog().colors_for(*what);
                        colors.iter().any(|color| color.id == *id)
                    }
                    Answer::Design(id) => find_design(id).is_some(),
                };
                exists && self.riddle().is_some()
            }
            _ => true,
        }
    }

    /// True when an item in this leather can reach the goal.
    pub(crate) fn is_possible(&self, needs: &LeatherNeeds) -> bool {
        match self {
            Self::Row(_) | Self::Perfect(_) => true,
            Self::Clean(work) => needs.clean.contains(work),
            Self::Surprise(what) | Self::Riddle(Answer::Color(what, _)) => {
                needs.colors.contains(what)
            }
            Self::Riddle(Answer::Design(id)) => needs.designs.contains(id),
        }
    }
}

/// The usual colour is the first one. Nobody must select it.
fn is_usual(what: ColorUse, id: &str) -> bool {
    leather_data::catalog().colors_for(what).first().is_none_or(|color| color.id == id)
}

/// The combo and the number of perfect beats that a customer asks for.
pub(crate) fn counts(prices: &OrderPrices, item: &str, leather: &str) -> (u32, u32) {
    thread_local! {
        static BEATS: RefCell<HashMap<String, u32>> = RefCell::default();
    }
    let beats = BEATS.with_borrow_mut(|known| {
        *known.entry(item.into()).or_insert_with(|| craft::beats_of(item, leather))
    });
    let count = |factor: f32| ((factor * (beats as f32).sqrt() / 5.0).round() as u32 * 5).max(5);
    (count(prices.goal_row).min(prices.goal_row_most), count(prices.goal_perfect))
}

/// The goals of this kind that can come with an item. `row` and `perfect`: see `counts`.
pub(crate) fn goals_of(kind: GoalKind, needs: &LeatherNeeds, row: u32, perfect: u32) -> Vec<Goal> {
    let colors = |what: &ColorUse| leather_data::catalog().colors_for(*what).iter().skip(1);
    match kind {
        GoalKind::Row => vec![Goal::Row(row)],
        GoalKind::Perfect => vec![Goal::Perfect(perfect)],
        GoalKind::Clean => needs.clean.iter().copied().map(Goal::Clean).collect(),
        GoalKind::Surprise => needs.colors.iter().copied().map(Goal::Surprise).collect(),
        GoalKind::Riddle => {
            let color = |what: &ColorUse| {
                let what = *what;
                colors(&what).map(move |color| Answer::Color(what, color.id.clone()))
            };
            let colors = needs.colors.iter().flat_map(color);
            let designs = needs.designs.iter().cloned().map(Answer::Design);
            let all = colors.chain(designs).map(Goal::Riddle);
            all.filter(|goal| goal.riddle().is_some()).collect()
        }
    }
}
