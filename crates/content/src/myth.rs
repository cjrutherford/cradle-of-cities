//! Gods, heroes and monsters.

use crate::{Effect, Goal};
use serde::{Deserialize, Serialize};

/// Watches the town. Its favour goes from 0 to 100.
///
/// Its anger is an event (`When::Displeased`), and its walking among the people
/// is the round of its sanctuary: neither needs anything of its own.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct God {
    pub id: String,
    pub name: String,
    pub text: String,
    /// At the start.
    pub favour: i32,
    /// How it changes each month by itself. Mostly below 0.
    pub monthly: i32,
    /// The building for it. It must be working for offerings and prayers.
    pub sanctuary: String,
    /// What a working sanctuary adds to its favour each month.
    pub worship: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offering: Option<Offering>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prayers: Vec<Prayer>,
}

/// Goods that a god or a city is glad to be given.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Offering {
    pub good: String,
    /// Taken from the stores each time.
    pub amount: i32,
    /// Added each time.
    pub favour: i32,
}

/// Help that can be asked of a god.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Prayer {
    pub name: String,
    /// What the player is told as it is granted.
    pub text: String,
    /// It takes this much favour, and there must be that much.
    pub favour: i32,
    pub effects: Vec<Effect>,
}

/// Comes to the town when called, and then goes after the monsters it can beat.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hero {
    pub id: String,
    pub name: String,
    pub text: String,
    pub walker: String,
    /// The building it lives in. It must be working for the hero to come.
    pub hall: String,
    /// All must be met at once for the hero to come.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub needs: Vec<Goal>,
}

/// Comes in by the road when an effect brings it, and wrecks buildings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Monster {
    pub id: String,
    pub name: String,
    pub text: String,
    pub walker: String,
    /// Any one of these can beat it.
    pub heroes: Vec<String>,
    /// How long it takes to wreck a building, or for a hero to beat it.
    pub days: i32,
    /// It leaves after wrecking this many. None means that it never leaves.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wrecks: Option<i32>,
}
