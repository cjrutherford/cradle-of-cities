//! Soldiers, walls, those who attack the town, and those it can attack.

use crate::{Effect, Fields};
use serde::{Deserialize, Serialize};

/// How battles go in this adventure. Without it there are none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct War {
    /// Unless an invasion says otherwise.
    pub mode: Mode,
    /// Of a building that is not made for defence.
    pub toughness: i32,
    /// An army gives up once it has lost this many of every 100.
    pub rout: i32,
    /// For battles in a scene of their own.
    #[serde(default, skip_serializing_if = "Fields::is_plain")]
    pub field: Fields,
}

/// Where a battle for the town is fought. Each begins with the same description
/// of it and ends in the same report.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// Out of sight, from numbers alone.
    #[default]
    Abstract,
    /// On the map of the town.
    City,
    /// In a scene of its own, where the player leads the squads.
    Field,
}

/// A kind of soldier.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Troop {
    pub id: String,
    pub name: String,
    pub text: String,
    /// What they look like, and how fast they are.
    pub walker: String,
    /// The harm one does.
    pub strength: i32,
    /// The harm one bears.
    pub toughness: i32,
    /// In tiles. 1 is hand to hand.
    pub reach: i32,
    /// The most in one squad.
    pub squad: i32,
    /// Heard again and again while they fight.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sound: Option<String>,
}

/// The soldiers that a level of a home gives when they are called.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Levy {
    pub troop: String,
    /// Of every 100 people who live there.
    pub percent: i32,
}

/// A building made to stand in the way of an enemy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Defence {
    pub toughness: i32,
    /// The harm it does with everyone at work. 0 for a wall.
    pub strength: i32,
    /// In tiles.
    pub reach: i32,
    /// It is built on a road. The town's people pass, and its enemies do not.
    #[serde(default, skip_serializing_if = "crate::is_false")]
    pub gate: bool,
}

/// So many soldiers of one kind.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Force {
    pub troop: String,
    pub count: i32,
}

/// An army on its way to the town, once an effect sends it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Invasion {
    pub id: String,
    pub name: String,
    /// What the player is told when it is seen coming.
    pub text: String,
    /// Who sends it. Once the town rules that city, it sends no more.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub city: Option<String>,
    pub forces: Vec<Force>,
    /// The place on the map where it lands.
    pub landing: String,
    /// From the warning until it lands.
    pub days: i32,
    /// None is as the adventure's war says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<Mode>,
    /// None is the one for the terrain where it lands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    /// It has won once it has wrecked this many buildings.
    pub wrecks: i32,
    /// What it takes to send it home before it lands.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tribute: Option<i32>,
    /// What follows if the town beats it, besides who fell.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub won: Vec<Effect>,
    /// What follows if it beats the town.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lost: Vec<Effect>,
}

/// The army that guards another city. The town can march against it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Army {
    pub forces: Vec<Force>,
    /// The toughness of its walls.
    pub walls: i32,
    /// To march there. It takes as long to come back.
    pub days: i32,
    /// What the city pays each month once the town rules it.
    pub tribute: i32,
    /// None is as the adventure's war says. Nobody sees a battle on the map of
    /// another city, so it is fought out of sight.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mode: Option<Mode>,
    /// None is the first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub won: Vec<Effect>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub lost: Vec<Effect>,
}

/// A place on the map where an enemy can land.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Landing {
    pub id: String,
    pub name: String,
    pub at: (i32, i32),
}
