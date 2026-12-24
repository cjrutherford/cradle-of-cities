//! What is heard besides voices. The simulation knows nothing of it.

use serde::{Deserialize, Serialize};

/// A recording that other parts of an adventure can name.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sound {
    pub id: String,
    pub name: String,
    /// It travels beside the adventure, in the same package.
    pub file: String,
}

/// Pieces for the same time are played in turn.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Music {
    pub sound: String,
    pub during: During,
    /// Only while this chapter lasts, and then instead of those that name none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chapter: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum During {
    #[default]
    Town,
    /// On a battlefield, and while enemies are in the town.
    Battle,
    /// The title, scenes, and whatever else fills the screen.
    Story,
}

impl During {
    pub const ALL: [Self; 3] = [Self::Town, Self::Battle, Self::Story];
}

/// The sound of something that happens.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Cue {
    pub on: Moment,
    pub sound: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Moment {
    /// The player presses a button.
    Press,
    Build,
    Clear,
    /// A home gets better, or worse.
    Better,
    Worse,
    /// An event without a sound of its own.
    Event,
    /// A hazard without a sound of its own strikes.
    Hazard,
    Monster,
    MonsterBeaten,
    Invasion,
    Victory,
    Defeat,
    Chapter,
    Won,
    Lost,
}

impl Moment {
    pub const ALL: [Self; 15] = [
        Self::Press,
        Self::Build,
        Self::Clear,
        Self::Better,
        Self::Worse,
        Self::Event,
        Self::Hazard,
        Self::Monster,
        Self::MonsterBeaten,
        Self::Invasion,
        Self::Victory,
        Self::Defeat,
        Self::Chapter,
        Self::Won,
        Self::Lost,
    ];
}
