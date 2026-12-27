//! How an adventure is told: the campaign's first page, scenes, and who speaks.

use serde::{Deserialize, Serialize};

/// The page that opens a chain of adventures, each of which names the `next`.
/// It is written in the adventure that begins the chain.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Campaign {
    /// Library grouping only. Older campaigns may have no civilization.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub civilization: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub challenge: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub chart: String,
    pub name: String,
    pub text: String,
    /// See [`Page::picture`].
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub picture: String,
}

/// Somebody who speaks in scenes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Speaker {
    pub id: String,
    pub name: String,
    /// A picture of a walker, the game's or the adventure's own. Empty shows the
    /// name alone.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub portrait: String,
}

/// Pages shown one after the other while the town stands still.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Scene {
    pub id: String,
    pub name: String,
    pub pages: Vec<Page>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Page {
    pub text: String,
    /// None is a narrator.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speaker: Option<String>,
    /// One of the adventure's own pictures, or of the game's buildings or
    /// walkers. Empty shows the town.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub picture: String,
    /// The tile to look at. None leaves the view where it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look_at: Option<(i32, i32)>,
    /// Heard while the words are shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice: Option<Voice>,
}

/// A recording of somebody saying what is written.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Voice {
    /// It travels beside the adventure, in the same package.
    pub file: String,
    /// The words it was recorded from, to notice when they have changed since.
    pub says: String,
}
