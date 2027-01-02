use std::collections::BTreeMap;
use std::sync::OnceLock;

use leather_data::ColorUse;
use serde::Deserialize;

use crate::goals::{Answer, GoalKind};

/// A person who orders items.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Customer {
    pub id: String,
    pub name: String,
    /// For example `baker`.
    pub work: String,
    /// One to three letters for the leather.
    pub letters: String,
    /// Most of their bonus goals are of these kinds.
    pub likes: Vec<GoalKind>,
    pub lines: Lines,
}

/// What a customer says. Each line is short, because the player works.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lines {
    /// When the work starts.
    pub hello: String,
    /// When a combo becomes long, or a step is clean.
    pub cheer: Vec<String>,
    /// When the player reaches the bonus goal, and when such an item goes to the customer.
    pub happy: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Customers {
    pub customers: Vec<Customer>,
    /// Why a customer wants an item. The key is the item.
    reasons: BTreeMap<String, Vec<String>>,
    color_riddles: BTreeMap<ColorUse, BTreeMap<String, String>>,
    design_riddles: BTreeMap<String, String>,
}

impl Customers {
    pub fn get(&self, id: &str) -> Option<&Customer> {
        self.customers.iter().find(|customer| customer.id == id)
    }

    /// The place in the list. The faces have the same order.
    pub fn index(&self, id: &str) -> Option<usize> {
        self.customers.iter().position(|customer| customer.id == id)
    }

    /// `None`: nobody asks for this colour or design in a riddle.
    pub fn riddle(&self, answer: &Answer) -> Option<&str> {
        let text = match answer {
            Answer::Color(what, id) => self.color_riddles.get(what)?.get(id)?,
            Answer::Design(id) => self.design_riddles.get(id)?,
        };
        Some(text)
    }

    /// `number` selects one of the reasons. A new item can be without a reason.
    pub fn reason(&self, item: &str, number: u32) -> &str {
        let reasons = self.reasons.get(item).filter(|reasons| !reasons.is_empty());
        reasons.map_or("I want one that a person made by hand.", |reasons| {
            &reasons[number as usize % reasons.len()]
        })
    }
}

/// All customers. They are inside the program.
pub fn customers() -> &'static Customers {
    static CUSTOMERS: OnceLock<Customers> = OnceLock::new();
    CUSTOMERS.get_or_init(|| {
        serde_json::from_str(include_str!("../data/customers.json"))
            .expect("a test reads this file, so it is correct")
    })
}
