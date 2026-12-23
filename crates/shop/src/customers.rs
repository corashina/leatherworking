use std::collections::BTreeMap;
use std::sync::OnceLock;

use serde::Deserialize;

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
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Customers {
    pub customers: Vec<Customer>,
    /// Why a customer wants an item. The key is the item.
    reasons: BTreeMap<String, Vec<String>>,
}

impl Customers {
    pub fn get(&self, id: &str) -> Option<&Customer> {
        self.customers.iter().find(|customer| customer.id == id)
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
