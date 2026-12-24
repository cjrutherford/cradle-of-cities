//! The other cities.

use crate::{Amount, Army, Goal, Offering};
use serde::{Deserialize, Serialize};

/// Another city on the map of the world. What it thinks of the town goes from
/// 0 to 100.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct City {
    pub id: String,
    pub name: String,
    pub text: String,
    /// On the map of the world, in percent of its width from the left.
    pub x: i32,
    /// In percent of its height from the top.
    pub y: i32,
    /// What it thinks of the town at the start.
    pub standing: i32,
    /// It only trades while it thinks at least this well of the town.
    pub trades_from: i32,
    /// Of opening the trade route, or of founding it.
    pub cost: i32,
    /// Who brings its goods.
    pub walker: String,
    /// Months between the visits of its trader.
    pub months: i32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub buys: Vec<Deal>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sells: Vec<Deal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub gift: Option<Offering>,
    /// It is a colony: it is not there until the town founds it. What it then
    /// sends for nothing is what it sells at no price.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub founding: Option<Founding>,
    /// The town can march against a city that has one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub army: Option<Army>,
}

/// A good that a city buys or sells.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Deal {
    pub good: String,
    /// The most on one visit.
    pub amount: i32,
    /// For 10 of it.
    pub price: i32,
}

impl Deal {
    /// For so much of it.
    pub fn price_of(&self, amount: i32) -> i32 {
        let price = i64::from(self.price) * i64::from(amount) / 10;
        i32::try_from(price).unwrap_or(i32::MAX)
    }
}

/// What founding a colony takes, besides money.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Founding {
    /// All must be met at once.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub needs: Vec<Goal>,
    /// The settlers take these with them.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub goods: Vec<Amount>,
}
