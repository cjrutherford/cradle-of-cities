//! What the workshop tells about adventures, and what is told to it. The service
//! and the programs that talk to it share this, so that they cannot disagree.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Listing {
    pub id: i64,
    pub name: String,
    pub author: String,
    pub about: String,
    pub licence: String,
    pub version: i32,
    /// Of the file, in bytes.
    pub size: i64,
    pub downloads: i64,
    /// How many people rated it, and the sum of what they gave.
    pub ratings: i64,
    pub stars: i64,
}

impl Listing {
    /// Tenths of a star, from 10 to 50, once anybody has rated it.
    pub fn rating(&self) -> Option<i64> {
        (self.ratings > 0).then(|| self.stars * 10 / self.ratings)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Page {
    pub listings: Vec<Listing>,
    /// Whether there is another page after this one.
    pub more: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    /// A moderator has to look at it first.
    Waiting,
    Shown,
    /// A moderator took it down.
    Down,
}

/// One of the adventures of whoever asks.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mine {
    pub listing: Listing,
    pub state: State,
    pub why: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Me {
    pub name: String,
    pub mine: Vec<Mine>,
}

/// An app makes the secret and gives its hash to the browser. Whoever has the
/// secret gets the session, once somebody has signed in for that hash.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Claim {
    pub secret: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Session {
    pub token: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Report {
    pub why: String,
    pub words: String,
}

/// What can be wrong with an adventure, as a report says it.
pub const REASONS: [&str; 6] = [
    "Hateful or bullying",
    "Sexual",
    "Cruel or shocking",
    "Somebody else's work",
    "Somebody's private details",
    "Something else",
];
/// The longest that a report's own words can be.
pub const WORDS: usize = 1_000;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Refusal {
    pub problem: String,
}

/// What the browser and the app both show, so that a person can tell that the
/// one belongs to the other.
pub fn code(hash: &str) -> String {
    let code: String = hash.chars().take(8).collect::<String>().to_uppercase();
    let (a, b) = code.split_at(code.len() / 2);
    format!("{a}-{b}")
}
