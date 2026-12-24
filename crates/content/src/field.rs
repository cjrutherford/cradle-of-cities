//! Battles in a scene of their own: where they are fought, and how soldiers stand.

use crate::Map;
use serde::{Deserialize, Serialize};

/// A place to fight, apart from the town. Its map is drawn like the town's. The
/// defenders gather where people arrive, and the attackers come from the landings.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Battlefield {
    pub id: String,
    pub name: String,
    /// Where battles are fought that name no battlefield, if the enemy lands on one
    /// of these terrains.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub terrain: Vec<String>,
    /// Where the walls and towers of the defenders stand. With more of them than
    /// places, some stand behind others. Without any place they take no part.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub works: Vec<(i32, i32)>,
    pub map: Map,
}

/// A way for a squad to stand and move. All in percent of what its soldiers do
/// without one.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Formation {
    pub id: String,
    pub name: String,
    pub text: String,
    /// Side by side in the first row.
    pub wide: i32,
    /// The harm they do.
    pub strength: i32,
    /// The harm they bear from ahead.
    pub toughness: i32,
    /// The harm they bear from the sides and from behind.
    pub flanks: i32,
    pub speed: i32,
}

/// What holds on every battlefield.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fields {
    /// Of every 100 moments of a battle, so many pass in the town. At 0 the town
    /// stands still until it is over.
    pub town: i32,
    /// The harm done to someone one level lower is this many percent more, and
    /// to someone higher as much less.
    pub height: i32,
    /// The attackers win once they have held the place where the defenders gather
    /// for so many days. At 0 they have to beat them.
    pub capture: i32,
}

impl Fields {
    pub(crate) fn is_plain(&self) -> bool {
        *self == Self::default()
    }
}

impl crate::Adventure {
    /// Where a battle is fought: the one it names, or the first that is meant for
    /// this terrain, or the first of all.
    pub fn battlefield(&self, named: Option<&str>, terrain: Option<&str>) -> Option<usize> {
        let all = &self.battlefields;
        let fits = |f: &Battlefield| terrain.is_some_and(|t| f.terrain.iter().any(|f| f == t));
        named
            .and_then(|id| crate::find(all, id))
            .or_else(|| all.iter().position(fits))
            .or_else(|| (!all.is_empty()).then_some(0))
    }
}
