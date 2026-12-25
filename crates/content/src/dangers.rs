//! What can go wrong in a town, and what ends it.

use crate::Colour;
use serde::{Deserialize, Serialize};

/// What happens when nobody answers a call for help.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HazardKind {
    #[default]
    Fire,
    Collapse,
    Illness,
}
impl HazardKind {
    fn is_fire(&self) -> bool {
        *self == Self::Fire
    }
}

/// Strikes buildings, such as fire. Which ones, and how soon, is up to each
/// building: see [`Risk`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hazard {
    #[serde(default, skip_serializing_if = "HazardKind::is_fire")]
    pub kind: HazardKind,
    pub id: String,
    pub name: String,
    /// What the player is told as it strikes.
    pub text: String,
    /// Whoever brings this service keeps it away from the buildings they pass, and
    /// hurries to where it has struck to end it. None is nobody.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service: Option<String>,
    /// A building it has struck does no work, until rescued or the deadline passes.
    pub days: i32,
    /// Each day, this many times out of 100, it strikes a building close by too.
    #[serde(default, skip_serializing_if = "crate::is_zero")]
    pub spreads: i32,
    /// Of the flames, or the dust.
    pub colour: Colour,
    /// Heard over and over while a building it has struck is in view.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sound: Option<String>,
}

/// How fast a hazard builds up in one kind of building while nobody keeps it away.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Risk {
    pub hazard: String,
    /// In a month, on average. It strikes at 100.
    pub percent: i32,
}

/// What people think of the town, from 0 to 100.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mood {
    pub start: i32,
    /// Nobody moves here while it is below this.
    pub settlers_from: i32,
    pub causes: Vec<Cause>,
}

/// Changes the mood each month while it is so.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cause {
    /// What people say about it.
    pub text: String,
    pub when: Feeling,
    pub change: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Feeling {
    /// Whatever happens.
    Always,
    /// More than this many of 100 people who can work have no job.
    Idle { above: i32 },
    /// The town has less money than this, which may be below 0.
    Poor { below: i32 },
    /// More than this many of 100 homes are about to shrink.
    Wanting { above: i32 },
    /// A hazard destroyed a building in the month that ends.
    Struck,
}

/// A way to lose. It has to go on for some months, and the player is warned.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ruin {
    pub id: String,
    pub name: String,
    /// What the player is told once it is too late.
    pub text: String,
    pub when: Peril,
    /// How long it has to last. 0 is at once.
    pub months: i32,
    /// The scene shown once it is too late.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scene: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Peril {
    /// The town has less money than this, which may be below 0.
    Money { below: i32 },
    /// It has fewer people than this, once it has had as many.
    People { below: i32 },
    /// People think less of it than this.
    Mood { below: i32 },
}
