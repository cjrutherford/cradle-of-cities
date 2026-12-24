//! What people in the streets say when the player taps them.

use serde::{Deserialize, Serialize};

use crate::Voice;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Saying {
    /// Of a walker's sayings, the first of these that is so decides which are
    /// said. Those without one are for a town with nothing else to tell.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub when: Option<Fits>,
    pub text: String,
    /// Heard while the words are shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice: Option<Voice>,
}

/// How the town is at the moment.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Fits {
    /// Enemies are in the town or on the way.
    Attack,
    /// A monster is in the town.
    Monster,
    /// A hazard is destroying a building.
    Struck,
    /// Homes are about to shrink.
    Shrinking,
    /// More of the good is used than made, and little is in store.
    Short { good: String },
    /// There is no money.
    Debt,
    /// A god's favour is below this.
    Displeased { god: String, below: i32 },
    /// The mood is below this.
    Unhappy { below: i32 },
    /// More than this many of 100 workers have no job.
    Idle { above: i32 },
    /// Fewer than this many of 100 jobs are filled.
    Unfilled { below: i32 },
}
