//! An adventure: everything a creator decides, as plain data.
//!
//! The Studio writes it, the game runs it. The engine has no buildings, goods
//! or maps of its own, so anything in the game can be made in the Studio.

#![forbid(unsafe_code)]

mod dangers;
mod difficulty;
mod field;
pub mod limits;
mod map;
mod myth;
mod problems;
mod rng;
mod sayings;
mod sounds;
mod story;
mod war;
mod world;

pub use dangers::{Cause, Feeling, Hazard, HazardKind, Mood, Peril, Risk, Ruin};
pub use difficulty::Difficulty;
pub use field::{Battlefield, Fields, Formation};
pub use map::Map;
pub use myth::{God, Hero, Monster, Offering, Prayer};
pub use problems::{Place, Problem};
pub use rng::Rng;
pub use sayings::{Fits, Saying};
pub use sounds::{Cue, During, Moment, Music, Sound};
pub use story::{Campaign, Page, Scene, Speaker, Voice};
pub use war::{Army, Defence, Force, Invasion, Landing, Levy, Mode, Troop, War};
pub use world::{City, Deal, Founding};

use serde::{Deserialize, Serialize};

/// Raised when old files can no longer be read as they are.
pub const FORMAT: u32 = 1;
/// The largest file worth opening. Packages come from strangers.
pub const LARGEST_FILE: usize = 4 * 1024 * 1024;
/// How the ids of an adventure's own pictures begin. The game's pictures never
/// begin so, which keeps a new one from taking the place of a creator's.
pub const OWN_PICTURE: &str = "own-";
pub const TICKS_PER_DAY: i32 = 20;

pub type Colour = [u8; 3];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Adventure {
    pub format: u32,
    pub name: String,
    pub description: String,
    /// Who made it. Two adventures of one name by two people are two adventures.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub author: String,
    /// What others may do with it, such as "CC BY 4.0". Empty says nothing.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub licence: String,
    /// Counts up as it is published again. 0 was never published.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub version: i32,
    pub rules: Rules,
    /// The first is what an empty map is made of.
    pub terrain: Vec<Terrain>,
    pub goods: Vec<Good>,
    pub services: Vec<Service>,
    pub walkers: Vec<Walker>,
    pub buildings: Vec<Building>,
    /// All must be met at once to win. None makes it a sandbox.
    pub goals: Vec<Goal>,
    /// Shown one at a time, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hints: Vec<Hint>,
    /// What happens to the town, besides what the player does.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub events: Vec<Event>,
    /// What follows in the same town once the goals above are met, in order. Those
    /// goals and hints are the first chapter; these are the second and on.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub chapters: Vec<Chapter>,
    /// The name of the adventure to offer once this one is won. Empty is none.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub next: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub gods: Vec<God>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub heroes: Vec<Hero>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub monsters: Vec<Monster>,
    /// The others in the world.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cities: Vec<City>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hazards: Vec<Hazard>,
    /// None is a town where people do not mind anything.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mood: Option<Mood>,
    /// Ways to lose, besides running out of time.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ruins: Vec<Ruin>,
    /// None is a town that nobody fights over.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub war: Option<War>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub troops: Vec<Troop>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub invasions: Vec<Invasion>,
    /// Those that name no terrain are only for battles that name them. If nothing
    /// fits a battle, it is fought on the first.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub battlefields: Vec<Battlefield>,
    /// The first is how every squad begins a battle.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub formations: Vec<Formation>,
    /// The player chooses one of them as a town begins. None is the adventure as
    /// it is written.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub difficulties: Vec<Difficulty>,
    /// Those that come with the adventure, besides the game's.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pictures: Vec<Picture>,
    /// Shown beside the description, and behind the first words of the game.
    /// See [`Page::picture`].
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub picture: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub campaign: Option<Campaign>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub speakers: Vec<Speaker>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scenes: Vec<Scene>,
    /// The scene shown before the first word of the briefing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub opening: Option<String>,
    /// The scene shown once the last goals are met.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ending: Option<String>,
    /// Everything that can be heard, besides voices.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sounds: Vec<Sound>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub music: Vec<Music>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cues: Vec<Cue>,
    pub map: Map,
}

/// An alternate settlement for one episode, with a reward for the frozen parent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Colony {
    pub name: String,
    pub text: String,
    pub map: Map,
    pub money: i32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub rewards: Vec<Effect>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chapter {
    /// Consecutive months with all required goals met, checked once a day.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sustain: Option<i32>,
    /// An optional distinction evaluated on the last day of this chapter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mastery: Option<Goal>,
    /// Choose a fresh settlement for this episode and return on completion.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub colonies: Vec<Colony>,
    pub id: String,
    pub name: String,
    pub text: String,
    /// All must be met at once for the next chapter to begin, or to win if this
    /// is the last. A last chapter without any never ends.
    pub goals: Vec<Goal>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hints: Vec<Hint>,
    /// The goals must be met within this many months of its beginning.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub months: Option<i32>,
    /// What happens as it begins.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<Effect>,
    /// These cannot be built before it begins.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub buildings: Vec<String>,
    /// The scene shown as it begins.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scene: Option<String>,
    /// Heard while the words are shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice: Option<Voice>,
}

/// A picture that a building, walker or terrain can name as its `sprite`. The image
/// files travel beside the adventure, in the same package.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Picture {
    pub id: String,
    pub name: String,
    /// One for all sides, or one for each quarter turn of the view. If it walks,
    /// all steps of the first side, then all of the next.
    pub files: Vec<String>,
    /// In percent. At 100 it is as wide as the building, or as tall as the
    /// plain walkers are. Ground has no size: its picture always covers the
    /// same number of tiles.
    pub size: i32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub walk: Option<Walk>,
    /// Only for telling the story: a whole image, not cut out, that is never
    /// drawn in the town.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub story: bool,
}

/// How a picture of a walker moves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Walk {
    /// Images for each side.
    pub steps: i32,
    /// How far one round of them carries it, in percent of a tile.
    pub stride: i32,
}

impl Picture {
    /// Images for each side.
    pub fn steps(&self) -> usize {
        self.walk
            .map_or(1, |w| usize::try_from(w.steps).unwrap_or(0).max(1))
    }

    /// Whether it looks different from each side.
    pub fn has_sides(&self) -> bool {
        self.files.len() == 4 * self.steps()
    }
}

/// Something that happens to the town. The player is told its name and text,
/// and what it does.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Event {
    pub id: String,
    pub name: String,
    pub text: String,
    pub when: When,
    /// Only while this chapter lasts, and with its months counted from the
    /// chapter's beginning. None is the whole game.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chapter: Option<String>,
    /// If the player is asked, these follow when they agree.
    pub effects: Vec<Effect>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ask: Option<Ask>,
    /// The scene shown before the player is told.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scene: Option<String>,
    /// Heard as the player is told.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sound: Option<String>,
}

/// The player may agree or refuse. Saying nothing is refusing.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ask {
    /// Time to answer.
    pub days: i32,
    pub refused: Vec<Effect>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum When {
    /// As this month begins, counting from 1, and then every so many months.
    Month {
        month: i32,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        every: Option<i32>,
    },
    /// The first time this has been reached.
    Reached { goal: Goal },
    /// The first time the town has less money than this.
    Poor { below: i32 },
    /// Each month from this one on, this many times out of 100.
    Chance { percent: i32, from: i32 },
    /// Each month that a god's favour is below this, with this chance.
    Displeased {
        god: String,
        below: i32,
        percent: i32,
    },
    /// Each month that the mood is below this, with this chance.
    Unhappy { below: i32, percent: i32 },
    /// Each month that a city thinks less of the town than this, with this
    /// chance. Not once the town rules it.
    Hostile {
        city: String,
        below: i32,
        percent: i32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Effect {
    /// Below 0 it is taken.
    Money {
        amount: i32,
    },
    /// Into or, below 0, out of the buildings that store it.
    Goods {
        good: String,
        amount: i32,
    },
    /// These buildings make goods at this percentage of their usual speed.
    Output {
        buildings: Vec<String>,
        percent: i32,
        months: i32,
    },
    /// These buildings cost this percentage of their usual price.
    Price {
        buildings: Vec<String>,
        percent: i32,
        months: i32,
    },
    /// This many people come at once, as far as homes have room.
    Settlers {
        people: i32,
    },
    /// Of a god.
    Favour {
        god: String,
        change: i32,
    },
    /// Of the town with another city.
    Standing {
        city: String,
        change: i32,
    },
    /// It comes in by the road.
    Monster {
        monster: String,
    },
    Mood {
        change: i32,
    },
    /// Of the people in every home, this many of 100 move away.
    Leave {
        percent: i32,
    },
    /// Strikes this many buildings at random.
    Strike {
        hazard: String,
        buildings: i32,
    },
    /// It sets out for the town.
    Invasion {
        invasion: String,
    },
    /// Destroys this many buildings at random.
    Wreck {
        buildings: i32,
    },
}

/// What the player might do next.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hint {
    pub text: String,
    /// Shown until this has been reached once.
    pub until: Goal,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    pub money: i32,
    /// What the money is called, such as "dr".
    pub currency: String,
    pub road_cost: i32,
    pub roadblock_cost: i32,
    pub days_per_month: i32,
    /// Of every 100 people, this many work.
    pub workers_per_100: i32,
    /// What every 10 people at work are paid each month. The money may run out
    /// and go below 0, and then nothing can be bought until it is back.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub wages: i32,
    pub roaming: Roaming,
    /// The walker that settlers look like, and how many come at once.
    pub settler: String,
    pub settlers_at_once: i32,
    /// Days a house must deserve a change before it happens.
    pub days_to_grow: i32,
    pub days_to_shrink: i32,
    /// Houses pay tax only while they have this service. Without one, they
    /// pay by themselves.
    pub tax_service: Option<String>,
    /// The adventure's own goals must be met by the end of this month. None is no
    /// limit.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub months: Option<i32>,
    /// How many levels a road can climb from one tile to the next. Buildings
    /// can use a road that is at most this much higher or lower.
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub road_climb: i32,
    /// Pictures of roads, and of the steep side of a hill. Empty is plain paving,
    /// and the colour of the ground above.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub road_sprite: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub cliff_sprite: String,
}

fn one() -> i32 {
    1
}

fn is_zero(n: &i32) -> bool {
    *n == 0
}

fn is_false(b: &bool) -> bool {
    !*b
}

fn is_one(n: &i32) -> bool {
    *n == 1
}

/// How a walker on its round chooses at a junction.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Roaming {
    /// The exit it walked longest ago, so every trip takes the same route.
    Patrol,
    /// A seeded random exit.
    Classic,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Terrain {
    pub id: String,
    pub name: String,
    /// Stands for this terrain in the map's rows.
    pub symbol: char,
    pub buildable: bool,
    /// On the Studio's map, and in the game if it has no picture.
    pub colour: Colour,
    /// One of the game's or the adventure's pictures of ground, or empty.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sprite: String,
    /// Heard over and over while enough of it is in view.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sound: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Good {
    pub id: String,
    pub name: String,
    /// What 100 people use up in a month, once their house needs it.
    pub monthly_use: i32,
    /// Of the bundle over whoever carries it, and of the way it goes.
    #[serde(default = "undyed")]
    pub colour: Colour,
}

/// Goods had no colour at first.
fn undyed() -> Colour {
    [214, 190, 150]
}

/// Something a passing walker gives a house, such as water or a play.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Service {
    pub id: String,
    pub name: String,
    /// Days until the house needs another visit.
    pub days: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Walker {
    pub id: String,
    pub name: String,
    pub speed: Speed,
    /// One of the game's pictures or the adventure's. Without one, a figure in `colour`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sprite: String,
    pub colour: Colour,
    /// What it says when the player taps it.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sayings: Vec<Saying>,
    /// Heard when the player taps it and it has nothing to say aloud.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sound: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Speed {
    Slow,
    Normal,
    Fast,
}

impl Speed {
    /// Tiles walked in 100 days.
    pub fn tiles(self) -> i32 {
        match self {
            Speed::Slow => 62,
            Speed::Normal => 125,
            Speed::Fast => 250,
        }
    }
}

/// A square building. What it does is any mix of the optional parts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Building {
    pub id: String,
    pub name: String,
    pub description: String,
    /// Buildings with the same category share a button.
    pub category: String,
    /// Tiles along each side.
    pub size: i32,
    pub cost: i32,
    pub jobs: i32,
    /// Who gets workers first when there are too few, until the player decides
    /// otherwise.
    #[serde(default, skip_serializing_if = "Staffing::is_normal")]
    pub staffing: Staffing,
    /// How many tiles away a road may be. 1 means touching a side.
    pub road_reach: i32,
    pub look: Look,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub home: Option<Home>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub makes: Option<Makes>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stores: Option<Stores>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fetches: Option<Fetches>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub round: Option<Round>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appeal: Option<Appeal>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub site: Option<Site>,
    /// Traders from other cities come here, and deal with what it stores.
    #[serde(default, skip_serializing_if = "is_false")]
    pub trades: bool,
    /// One edge must touch this terrain, for example a harbour beside water.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub beside: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub risks: Vec<Risk>,
    /// It stands in the way of an enemy.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub defence: Option<Defence>,
    /// Heard when the player chooses it, and quietly from where it is at work.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sound: Option<String>,
}

/// When a kind of building gets workers. Whatever comes earlier here has to
/// wait for what comes later.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Staffing {
    /// Never.
    Closed,
    Last,
    #[default]
    Normal,
    First,
}

impl Staffing {
    pub const ALL: [Self; 4] = [Self::First, Self::Normal, Self::Last, Self::Closed];

    fn is_normal(&self) -> bool {
        *self == Self::Normal
    }
}

/// Makes the places around it better to live in, or worse if below 0. All of
/// it counts beside the building, and less with every tile up to `reach`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Appeal {
    pub amount: i32,
    pub reach: i32,
}

impl Appeal {
    /// What is left of it this many tiles away. 1 is right beside it.
    pub fn at(self, tiles: i32) -> i32 {
        let near = (self.reach + 1 - tiles.max(1)).max(0);
        self.amount * near / self.reach.max(1)
    }
}

/// One of the game's or the adventure's pictures if `sprite` names one, drawn to fit the building,
/// and otherwise a plain block in these colours.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Look {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sprite: String,
    pub shape: Shape,
    pub walls: Colour,
    pub roof: Colour,
    /// Height of the walls, in tenths of a tile.
    pub height: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shape {
    /// Walls and a flat roof.
    Block,
    /// Open in the middle.
    Courtyard,
    /// Rows of crops or trees, with no walls.
    Field,
}

/// People live here. The first level is what settlers move into.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Home {
    pub levels: Vec<Level>,
    /// How many of 100 people here go to work, if not as many as elsewhere.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workers_per_100: Option<i32>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Level {
    pub name: String,
    /// People who can live here.
    pub room: i32,
    /// Monthly, from a full house.
    pub tax: i32,
    /// Needed on top of everything the levels below need.
    pub needs: Vec<Need>,
    pub look: Look,
    /// Who fights for the town.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub levy: Option<Levy>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Need {
    /// At least this percentage of a month's use, in the house.
    Good {
        good: String,
        percent: i32,
    },
    Service {
        service: String,
    },
    /// At least this much from the buildings around it, all added up.
    Appeal {
        amount: i32,
    },
}

/// Turns ingredients, if any, into a good, and sends it to whoever takes it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Makes {
    pub good: String,
    pub amount: i32,
    /// Days for one batch when fully staffed.
    pub days: i32,
    pub uses: Vec<Amount>,
    /// Must stand on this terrain, and works faster the more it covers.
    pub terrain: Option<String>,
    /// Batches of product and of ingredients there is room for.
    pub batches_kept: i32,
    /// Who carries the product away, and how much at once.
    pub walker: String,
    pub load: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Amount {
    pub good: String,
    pub amount: i32,
}

/// Takes in goods that carts bring.
/// It is a building site at first. It does nothing until its walker has brought
/// all of this from the stores.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Site {
    /// Temporary jobs. A full crew completes one work day per day.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub crew: i32,
    /// Work days across foundations, structure and finishing. Zero for delivery-only sites.
    #[serde(default, skip_serializing_if = "is_zero")]
    pub days: i32,
    pub goods: Vec<Amount>,
    pub walker: String,
    /// The most it carries at once.
    pub load: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stores {
    pub goods: Vec<String>,
    /// Room for each good.
    pub room: i32,
}

/// Sends someone to buildings that store these goods, to bring some back.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fetches {
    pub goods: Vec<String>,
    /// Room for each good.
    pub room: i32,
    pub walker: String,
    pub load: i32,
}

/// Sends a walker along the roads to serve the houses it passes.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Round {
    pub walker: String,
    /// Tiles it walks before taking the shortest way home.
    pub tiles: i32,
    /// Pause between rounds when fully staffed.
    pub rest_days: i32,
    /// Handed out from this building's stock.
    pub goods: Vec<String>,
    /// How much of each good it carries.
    pub load: i32,
    pub services: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Goal {
    People {
        count: i32,
    },
    Money {
        amount: i32,
    },
    /// People whose homes have current coverage from a service walker.
    Served {
        service: String,
        count: i32,
    },
    /// Count actual people living at or above this zero-based level.
    Residents {
        building: String,
        level: usize,
        count: i32,
    },
    Homes {
        building: String,
        level: usize,
        count: i32,
    },
    /// Visits that delivered one or more goods from this partner in this chapter.
    Shipments {
        city: String,
        count: i32,
    },
    /// Sales less purchases on this route since the chapter began.
    TradeSurplus {
        city: String,
        amount: i32,
    },
    /// Total traded away.
    Exported {
        good: String,
        amount: i32,
    },
    /// Local production since this chapter began, excluding imports and gifts.
    Produced {
        good: String,
        amount: i32,
    },
    Stored {
        good: String,
        amount: i32,
    },
    /// Finished, open, connected and fully staffed.
    Working {
        building: String,
        count: i32,
    },
    Buildings {
        building: String,
        count: i32,
    },
    /// A god's.
    Favour {
        god: String,
        amount: i32,
    },
    /// It is in the town.
    Hero {
        hero: String,
    },
    /// So many of them, since the start.
    Beaten {
        monster: String,
        count: i32,
    },
    /// The trade route is open, or the colony founded.
    Joined {
        city: String,
    },
    /// Who can be called to fight.
    Soldiers {
        troop: String,
        count: i32,
    },
    /// So many invasions of this kind, since the start.
    Repelled {
        invasion: String,
        count: i32,
    },
    /// The town rules it.
    Ruled {
        city: String,
    },
}

/// Things other parts of an adventure refer to by `id`.
pub trait Named {
    /// What it is called in messages, such as "good".
    const WHAT: &str;
    fn id(&self) -> &str;
    fn name(&self) -> &str;
}

macro_rules! named {
    ($($kind:ident $what:literal),*) => {$(
        impl Named for $kind {
            const WHAT: &str = $what;
            fn id(&self) -> &str {
                &self.id
            }
            fn name(&self) -> &str {
                &self.name
            }
        }
    )*};
}
named!(Terrain "terrain", Good "good", Service "service", Walker "walker", Building "building", Event "event", Chapter "chapter", Picture "picture", God "god", Hero "hero", Monster "monster", City "city", Hazard "hazard", Ruin "ruin", Difficulty "difficulty", Troop "kind of soldier", Invasion "invasion", Battlefield "battlefield", Formation "formation", Landing "landing", Speaker "speaker", Scene "scene", Sound "sound");

pub fn find<T: Named>(list: &[T], id: &str) -> Option<usize> {
    list.iter().position(|item| item.id() == id)
}

/// An unused id made from a name: "Olive press" becomes "olive-press".
pub fn new_id<T: Named>(list: &[T], name: &str) -> String {
    let mut slug = String::new();
    for c in name.chars() {
        match c.to_ascii_lowercase() {
            c if c.is_ascii_alphanumeric() => slug.push(c),
            _ if !slug.is_empty() && !slug.ends_with('-') => slug.push('-'),
            _ => {}
        }
    }
    slug.truncate(40);
    let slug = match slug.trim_end_matches('-') {
        "" => T::WHAT,
        slug => slug,
    };
    let mut ids = std::iter::once(slug.to_string()).chain((2..).map(|n| format!("{slug}-{n}")));
    ids.find(|id| find(list, id).is_none())
        .unwrap_or_else(|| slug.to_string())
}

impl Building {
    /// Every way it can look: one for each level of a home, or else just one.
    pub fn looks(&self) -> impl Iterator<Item = &Look> {
        let levels = self
            .home
            .iter()
            .flat_map(|h| h.levels.iter().map(|l| &l.look));
        let one = self.home.as_ref().is_none_or(|h| h.levels.is_empty());
        levels.chain(one.then_some(&self.look))
    }

    /// Goods that carts may bring.
    pub fn takes(&self) -> impl Iterator<Item = &str> {
        let stored = self.stores.iter().flat_map(|s| &s.goods);
        let used = self.makes.iter().flat_map(|m| m.uses.iter());
        stored
            .map(String::as_str)
            .chain(used.map(|u| u.good.as_str()))
    }

    /// Goods that can ever be in stock here.
    pub fn holds(&self) -> impl Iterator<Item = &str> {
        let made = self.makes.iter().map(|m| m.good.as_str());
        let fetched = self.fetches.iter().flat_map(|f| &f.goods);
        self.takes().chain(made).chain(fetched.map(String::as_str))
    }
}

impl Adventure {
    /// Reads a file whose shape is sound. It may still have [`problems`] that
    /// its creator has to fix.
    ///
    /// [`problems`]: Self::problems
    pub fn read(text: &str) -> Result<Self, String> {
        if text.len() > LARGEST_FILE {
            return Err("The file is too large to be an adventure.".into());
        }
        let adventure: Self =
            serde_json::from_str(text).map_err(|e| format!("Not a readable adventure: {e}"))?;
        adventure.check_shape()?;
        Ok(adventure)
    }

    /// For an adventure that came inside another file, such as a saved town.
    pub fn check_shape(&self) -> Result<(), String> {
        if self.format != FORMAT {
            return Err(format!(
                "Made for format {}, but this version reads format {FORMAT}.",
                self.format
            ));
        }
        for colony in self.chapters.iter().flat_map(|c| &c.colonies) {
            colony.map.check_shape()?;
        }
        self.map.check_shape()
    }

    pub fn write(&self) -> String {
        let text = serde_json::to_string_pretty(self);
        // Plain structs with string keys always convert.
        text.expect("an adventure is always valid JSON") + "\n"
    }

    pub fn month_ticks(&self) -> i32 {
        self.rules.days_per_month * TICKS_PER_DAY
    }
}

#[cfg(test)]
mod tests;
