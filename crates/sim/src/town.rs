//! The playable town. What can be built, and what it does, comes from the
//! adventure through [`Rules`].
//!
//! The only input is [`Town::apply`]. The same commands at the same ticks give
//! the same town on every platform, and undoing a command is the same as never
//! having sent it.

use crate::dangers::Dangers;
use crate::events::Happenings;
use crate::orders::Orders;
use crate::rules::{GoodId, Kind, KindId, Rules};
use crate::war::WarState;
use crate::world::{Errand, World};
use crate::{Dir, Rng};
use content::{Adventure, Goal, Hint, Problem, Roaming, Staffing};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use std::hash::{Hash, Hasher};
use std::ops::Deref;
use std::sync::Arc;

use crate::history::History;

mod save;

pub type Tile = (i32, i32);

/// Cost in ordinary road tiles for each new timber deck tile.
pub const BRIDGE_COST: i32 = 4;

pub(crate) const FAR: u16 = u16::MAX;

/// `x`, `y` is the corner nearest the map origin.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Building {
    pub kind: KindId,
    pub x: i32,
    pub y: i32,
    pub workers: i32,
    /// By good.
    pub stock: Vec<i32>,
    /// Homes only.
    pub level: usize,
    pub people: i32,
    /// Tiles of the terrain it works on.
    pub(crate) ground: i32,
    /// Towards the next batch, and the next round.
    pub(crate) made: i32,
    pub(crate) rested: i32,
    /// Homes, by good: towards the next one used up, and when someone who
    /// hands it out last came by.
    pub(crate) used: Vec<i32>,
    pub(crate) offered: Vec<Option<u64>>,
    /// Homes, by service: the last visit.
    pub(crate) served: Vec<Option<u64>>,
    /// Days in a row that said grow (positive) or shrink (negative).
    pub(crate) trend: i32,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Job {
    Settle {
        house: u32,
        people: i32,
    },
    /// Takes goods from `home` to `to`, which is `None` on the way back.
    Cart {
        home: u32,
        to: Option<u32>,
        good: GoodId,
        load: i32,
    },
    /// Brings goods from `from` to `home`. `from` is `None` on the way back.
    Fetch {
        home: u32,
        from: Option<u32>,
        good: GoodId,
        load: i32,
    },
    /// Serves houses on the way. `loads` is by good, and `trail` is where this
    /// trip has been, oldest first.
    Round {
        home: u32,
        loads: Vec<i32>,
        trail: Vec<Tile>,
        returning: bool,
    },
    /// Goes to its hall, or after a monster: the id of that walker.
    Hero {
        hero: usize,
        foe: Option<u32>,
    },
    Monster {
        monster: usize,
        /// The building it is after.
        prey: Option<u32>,
        /// Ticks spent on it, and spent fighting.
        spent: i32,
        wounds: i32,
        wrecked: i32,
    },
    /// Comes from this city to a trading post, which is `None` on the way back.
    Trader {
        city: usize,
        to: Option<u32>,
    },
    /// Out of town, from a home that has shrunk or is lost, with no room in any
    /// other.
    Leave {
        people: i32,
    },
    /// Water tiles in order from open sea to berth. Retrace the lane after unloading.
    Ship {
        city: usize,
        post: u32,
        lane: Vec<Tile>,
        returning: bool,
    },
    /// To a building that a hazard has struck, which is `None` on the way back.
    Rescue {
        home: u32,
        to: Option<u32>,
        service: usize,
    },
}

/// Position is in sub-tile units and measured to the walker's centre.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Walker {
    pub id: u32,
    /// Position in the adventure's walkers.
    pub looks: usize,
    pub x: i32,
    pub y: i32,
    pub prev_x: i32,
    pub prev_y: i32,
    pub dir: Dir,
    pub job: Job,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cover {
    Empty,
    Road,
    /// A road that walkers on a round will not go past.
    Roadblock,
    Building(u32),
    /// A building with a road through it, which only enemies cannot use.
    Gate(u32),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Road(Vec<Tile>),
    Roadblock(Tile),
    Build(KindId, Tile),
    Remove(Vec<Tile>),
    /// To what [`Town::news`] shows. Only a request cares which it is.
    Answer(bool),
    /// To do with gods, heroes and other cities.
    Errand(Errand),
    /// Many of a kind that takes up one tile, such as a wall.
    Row(KindId, Vec<Tile>),
    /// Decides when a kind of building gets workers.
    Staff(KindId, Staffing),
    /// Decides how much of its room for a good a store uses, in percent.
    Keep {
        store: u32,
        good: GoodId,
        share: i32,
    },
    /// To those on a battlefield.
    Battle(battle::field::Command),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    OffMap,
    Occupied,
    /// Nothing can be built on this terrain.
    BadGround,
    NeedsBanks,
    /// Buildings stand on one level.
    Uneven,
    /// The road would climb more than one can from a tile to the next.
    TooSteep,
    /// Must cover some of this terrain.
    NeedsTerrain(usize),
    NeedsEdge(usize),
    NoPassage,
    NeedsRoad,
    NoMoney,
    /// Less of this good in stores than was asked for.
    NotEnough(GoodId),
    /// Not before this chapter, counting from 0.
    NotYet(usize),
    NothingThere,
    /// The road settlers arrive by.
    Entrance,
    /// None of these is working.
    NeedsWorking(KindId),
    /// The god or the city does not think well enough of the town.
    OutOfFavour,
    /// The town has not reached all that it takes.
    NotReady,
    /// It is done already.
    Already,
    /// Nobody can be called to arms, or everyone is away.
    NoSoldiers,
}

/// All goods ever made are used, lost, or still somewhere in the town.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Totals {
    #[serde(default)]
    pub exported: i64,
    pub made: i64,
    pub used: i64,
    pub lost: i64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Outcome {
    #[default]
    Open,
    /// Every goal was met at once. The player may go on.
    Won,
    /// Time ran out first. The player may go on, but can no longer win.
    Lost,
}

/// Never changes during a game, so it takes no part in the checksum.
#[derive(Clone)]
pub(crate) struct Shared(Arc<Rules>);

impl Hash for Shared {
    fn hash<H: Hasher>(&self, _: &mut H) {}
}

impl Deref for Shared {
    type Target = Rules;
    fn deref(&self) -> &Rules {
        &self.0
    }
}

#[derive(Clone, Hash)]
pub struct Town {
    pub(crate) rules: Shared,
    size: i32,
    entrance: Tile,
    /// Position in the adventure's terrain, by tile.
    terrain: Vec<u8>,
    cover: Vec<Cover>,
    /// Steps along roads from the entrance, or `FAR`.
    from_entrance: Vec<u16>,
    pub(crate) buildings: BTreeMap<u32, Building>,
    pub(crate) walkers: Vec<Walker>,
    pub(crate) money: i32,
    /// By good.
    pub(crate) totals: Vec<Totals>,
    next_id: u32,
    pub(crate) rng: Rng,
    pub(crate) tick: u64,
    outcome: Outcome,
    /// Counted from 0, and when it began.
    chapter: usize,
    chapter_began: u64,
    streak: i32,
    distinctions: Vec<usize>,
    // One frozen parent. Keep it in the same save slot as the outpost.
    voyage: Option<(usize, String)>,
    /// How many of the chapter's hints are behind the player.
    hints_done: usize,
    pub(crate) happenings: Happenings,
    pub(crate) world: World,
    pub(crate) orders: Orders,
    pub(crate) dangers: Dangers,
    pub(crate) war: WarState,
    pub(crate) history: History,
}

impl Town {
    /// The adventure as it is written.
    pub fn new(adventure: Adventure, seed: u64) -> Result<Self, Vec<Problem>> {
        Self::begin(Rules::new(adventure)?, seed)
    }

    /// At one of the adventure's levels of difficulty, by id. As it is written if
    /// it has no such level.
    pub fn at(adventure: &Adventure, difficulty: &str, seed: u64) -> Result<Self, Vec<Problem>> {
        let Some(harder) = adventure.at(difficulty) else {
            return Self::new(adventure.clone(), seed);
        };
        let mut rules = Rules::new(harder)?;
        rules.set_difficulty(difficulty);
        Self::begin(rules, seed)
    }

    fn begin(rules: Rules, seed: u64) -> Result<Self, Vec<Problem>> {
        let rules = Shared(Arc::new(rules));
        let map = &rules.adventure.map;
        let size = map.size();
        let tiles = || square((0, 0), size);
        let terrain = |(x, y): Tile| {
            let symbol = map.ground(x, y);
            let all = &rules.adventure.terrain;
            all.iter()
                .position(|t| Some(t.symbol) == symbol)
                .unwrap_or(0) as u8
        };
        let cover = |(x, y): Tile| match map.is_road(x, y) {
            true => Cover::Road,
            false => Cover::Empty,
        };
        let mut town = Self {
            size,
            entrance: map.entrance,
            terrain: tiles().map(terrain).collect(),
            cover: tiles().map(cover).collect(),
            from_entrance: Vec::new(),
            buildings: BTreeMap::new(),
            walkers: Vec::new(),
            money: rules.adventure.rules.money,
            totals: vec![Totals::default(); rules.adventure.goods.len()],
            next_id: 0,
            rng: Rng::new(seed),
            tick: 0,
            outcome: Outcome::Open,
            chapter: 0,
            chapter_began: 0,
            streak: 0,
            distinctions: Vec::new(),
            voyage: None,
            hints_done: 0,
            happenings: Happenings::new(rules.adventure.events.len()),
            orders: Orders::default(),
            dangers: Dangers::new(&rules.adventure),
            history: History::default(),
            world: World::new(&rules.adventure),
            war: WarState::new(&rules.adventure),
            rules,
        };
        town.roads_changed();
        Ok(town)
    }

    pub fn rules(&self) -> &Rules {
        &self.rules
    }

    /// The rules for this building.
    pub fn kind(&self, b: &Building) -> &Kind {
        &self.rules.kinds[b.kind]
    }

    pub fn size(&self) -> i32 {
        self.size
    }

    pub fn ticks(&self) -> u64 {
        self.tick
    }

    pub fn money(&self) -> i32 {
        self.money
    }

    pub fn totals(&self, good: GoodId) -> Totals {
        self.totals[good]
    }

    pub fn walkers(&self) -> &[Walker] {
        &self.walkers
    }

    pub fn buildings(&self) -> impl Iterator<Item = (u32, &Building)> {
        self.buildings.iter().map(|(&id, b)| (id, b))
    }

    pub fn building(&self, id: u32) -> Option<&Building> {
        self.buildings.get(&id)
    }

    pub fn people(&self) -> i32 {
        self.buildings.values().map(|b| b.people).sum()
    }

    /// People able to work, and the jobs open to them.
    pub fn labour(&self) -> (i32, i32) {
        let jobs = self.buildings.iter().map(|(&id, b)| self.jobs(id, b)).sum();
        let armed = self.under_arms();
        let work = |(id, b): (&u32, &Building)| {
            let people = b.people - armed.get(id).copied().unwrap_or(0);
            i64::from(people) * i64::from(self.kind(b).workers)
        };
        let work: i64 = self.buildings.iter().map(work).sum();
        ((work / 100) as i32, jobs)
    }

    pub fn positions(&self, id: u32, b: &Building) -> i32 {
        if self.is_built(id) {
            self.kind(b).jobs
        } else {
            self.rules.adventure.buildings[b.kind]
                .site
                .as_ref()
                .map_or(0, |s| s.crew)
        }
    }

    /// Open to people now. None without a road, or where
    /// the player wants no work done.
    pub(crate) fn jobs(&self, id: u32, b: &Building) -> i32 {
        let open = self.staffing(b.kind) != Staffing::Closed;
        match open && self.connected(b) {
            true => self.positions(id, b),
            false => 0,
        }
    }

    /// What the buildings around this one add to it, and take from it.
    pub fn appeal(&self, b: &Building) -> i32 {
        self.appeal_at((b.x, b.y), self.kind(b).size)
    }

    /// The same for one of this size that is, or would be, here.
    pub fn appeal_at(&self, at: Tile, size: i32) -> i32 {
        let others = self.buildings.iter().filter(|(_, o)| (o.x, o.y) != at);
        let others = others.filter(|&(&id, _)| self.is_built(id));
        others.map(|(_, o)| self.appeal_to(o, at, size)).sum()
    }

    /// The same for every tile of the map, as [`Self::index`] orders them.
    /// Inside a building it is what this one gives too.
    pub fn appeal_map(&self) -> Vec<i32> {
        let mut all = vec![0; (self.size * self.size) as usize];
        for (&id, b) in &self.buildings {
            if !self.is_built(id) {
                continue;
            }
            let kind = self.kind(b);
            let Some(appeal) = kind.appeal else { continue };
            let corner = (b.x - appeal.reach, b.y - appeal.reach);
            for tile in square(corner, kind.size + 2 * appeal.reach) {
                if self.inside(tile) {
                    all[self.index(tile)] += self.appeal_to(b, tile, 1);
                }
            }
        }
        all
    }

    /// What `b` gives to a square with this corner.
    fn appeal_to(&self, b: &Building, (x, y): Tile, size: i32) -> i32 {
        let kind = self.kind(b);
        let between = |from: i32, to: i32| (to - from - kind.size).max(from - to - size) + 1;
        let tiles = between(b.x, x).max(between(b.y, y));
        kind.appeal.map_or(0, |a| a.at(tiles))
    }

    /// In all buildings that store it.
    pub fn stored(&self, good: GoodId) -> i32 {
        let stores = self
            .buildings
            .values()
            .filter(|b| self.kind(b).stores[good]);
        stores.map(|b| b.stock[good]).sum()
    }

    /// Counted from 0.
    pub fn chapter(&self) -> usize {
        self.chapter
    }

    /// `None` in the first, which is the adventure's own beginning.
    pub fn later_chapter(&self) -> Option<&content::Chapter> {
        let at = self.chapter.checked_sub(1)?;
        self.rules.adventure.chapters.get(at)
    }

    /// What this chapter asks of the player.
    pub fn goals(&self) -> &[Goal] {
        let first = &self.rules.adventure.goals;
        self.later_chapter().map_or(first, |c| &c.goals)
    }

    /// For each of these goals: how much there is, and how much it takes.
    pub fn reached(&self) -> Vec<(i32, i32)> {
        self.goals().iter().map(|g| self.progress(g)).collect()
    }

    /// The help this chapter has for the player.
    pub fn hints(&self) -> &[Hint] {
        let first = &self.rules.adventure.hints;
        self.later_chapter().map_or(first, |c| &c.hints)
    }

    /// Whether the story has come far enough for this kind of building.
    pub fn is_known(&self, kind: KindId) -> bool {
        self.rules.kinds[kind].chapter <= self.chapter
    }

    pub(crate) fn progress(&self, goal: &Goal) -> (i32, i32) {
        let adventure = &self.rules.adventure;
        match goal {
            Goal::People { count } => (self.people(), *count),
            Goal::Served { service, count } => {
                let people = content::find(&adventure.services, service).map_or(0, |s| {
                    self.buildings
                        .values()
                        .filter(|b| b.people > 0 && self.has_service(b, s))
                        .map(|b| b.people)
                        .sum()
                });
                (people, *count)
            }
            Goal::Money { amount } => (self.money, *amount),
            Goal::Residents {
                building,
                level,
                count,
            } => {
                let kind = content::find(&adventure.buildings, building);
                let people = self
                    .buildings
                    .values()
                    .filter(|b| Some(b.kind) == kind && b.level >= *level)
                    .map(|b| b.people)
                    .sum();
                (people, *count)
            }
            Goal::Homes {
                building,
                level,
                count,
            } => {
                let kind = content::find(&adventure.buildings, building);
                let good = |b: &&Building| Some(b.kind) == kind && b.level >= *level;
                (self.buildings.values().filter(good).count() as i32, *count)
            }
            Goal::Exported { good, amount } => {
                let n =
                    content::find(&adventure.goods, good).map_or(0, |g| self.totals[g].exported);
                (n.min(i64::from(i32::MAX)) as i32, *amount)
            }
            Goal::Produced { good, amount } => {
                let n = content::find(&adventure.goods, good)
                    .and_then(|g| self.world.produced.get(&g))
                    .copied()
                    .unwrap_or(0);
                (n, *amount)
            }
            Goal::Stored { good, amount } => {
                let good = content::find(&adventure.goods, good);
                (good.map_or(0, |g| self.stored(g)), *amount)
            }
            Goal::Working { building, count } | Goal::Buildings { building, count } => {
                let kind = content::find(&adventure.buildings, building);
                let good = |&(&id, b): &(&u32, &Building)| {
                    Some(b.kind) == kind
                        && self.is_built(id)
                        && (self.connected(b) || !self.kind(b).needs_road())
                        && (!matches!(goal, Goal::Working { .. })
                            || (self.staffed(id)
                                && self.staffing(b.kind) != Staffing::Closed
                                && b.workers >= self.kind(b).jobs))
                };
                (self.buildings.iter().filter(good).count() as i32, *count)
            }
            Goal::Favour { god, amount } => {
                let god = content::find(&adventure.gods, god);
                (god.map_or(0, |g| self.favour(g)), *amount)
            }
            Goal::Hero { hero } => {
                let hero = content::find(&adventure.heroes, hero);
                (hero.is_some_and(|h| self.has_hero(h)).into(), 1)
            }
            Goal::Beaten { monster, count } => {
                let monster = content::find(&adventure.monsters, monster);
                (monster.map_or(0, |m| self.beaten(m)), *count)
            }
            Goal::Shipments { city, count } => {
                let visits = content::find(&adventure.cities, city)
                    .and_then(|c| self.world.shipments.get(&c))
                    .copied()
                    .unwrap_or_default();
                (visits, *count)
            }
            Goal::TradeSurplus { city, amount } => {
                let net = content::find(&adventure.cities, city)
                    .and_then(|c| self.world.surplus.get(&c))
                    .copied()
                    .unwrap_or_default();
                (net, *amount)
            }
            Goal::Joined { city } => {
                let city = content::find(&adventure.cities, city);
                (city.is_some_and(|c| self.has_joined(c)).into(), 1)
            }
            Goal::Soldiers { troop, count } => {
                let troop = content::find(&adventure.troops, troop);
                (troop.map_or(0, |t| self.soldiers()[t]), *count)
            }
            Goal::Repelled { invasion, count } => {
                let invasion = content::find(&adventure.invasions, invasion);
                (invasion.map_or(0, |i| self.repelled(i)), *count)
            }
            Goal::Ruled { city } => {
                let city = content::find(&adventure.cities, city);
                (city.is_some_and(|c| self.rules_city(c)).into(), 1)
            }
        }
    }

    pub fn outcome(&self) -> Outcome {
        self.outcome
    }

    /// Counted from 0.
    pub fn month(&self) -> u64 {
        self.tick / self.rules.month as u64
    }

    /// Months left to meet the goals, this one included, if there is a limit.
    pub fn months_left(&self) -> Option<u64> {
        let first = self.rules.adventure.rules.months;
        let months = self.later_chapter().map_or(first, |c| c.months)?;
        Some((months as u64).saturating_sub(self.chapter_month()))
    }

    /// Since the chapter began, counted from 0.
    pub(crate) fn chapter_month(&self) -> u64 {
        (self.tick - self.chapter_began) / self.rules.month as u64
    }

    /// Position of the hint to show, in the chapter's hints.
    pub fn hint(&self) -> Option<usize> {
        Some(self.hints_done).filter(|&h| h < self.hints().len())
    }

    /// Moves past every hint already followed.
    fn follow_hints(&mut self) {
        while let Some(hint) = self.hints().get(self.hints_done) {
            let (have, want) = self.progress(&hint.until);
            if have < want {
                return;
            }
            self.hints_done += 1;
        }
    }

    pub fn streak(&self) -> Option<(i32, i32)> {
        let months = self.later_chapter()?.sustain?;
        Some((
            self.streak,
            months * self.rules.adventure.rules.days_per_month,
        ))
    }

    pub fn distinctions(&self) -> &[usize] {
        &self.distinctions
    }

    /// Once a day: has the player reached the next chapter, won, or run out of time?
    pub(crate) fn judge(&mut self) {
        self.follow_hints();
        let goals = self.reached();
        if self.outcome != Outcome::Open {
            return;
        }
        let ruined = self.is_ruined();
        let qualified = !goals.is_empty() && goals.iter().all(|(have, want)| have >= want);
        let days = self.streak().map_or(0, |(_, target)| target);
        self.streak = if qualified {
            (self.streak + 1).min(days)
        } else {
            0
        };
        if qualified && self.streak >= days {
            if let Some(goal) = self.later_chapter().and_then(|c| c.mastery.as_ref()) {
                let (have, want) = self.progress(goal);
                if have >= want {
                    self.distinctions.push(self.chapter);
                }
            }
            if self.voyage.is_none() && self.chapter < self.rules.adventure.chapters.len() {
                self.advance();
            } else {
                self.outcome = Outcome::Won;
            }
        } else if ruined || (!goals.is_empty() && self.months_left() == Some(0)) {
            self.outcome = Outcome::Lost;
        }
    }

    pub fn choosing_colony(&self) -> bool {
        self.voyage.is_none() && self.later_chapter().is_some_and(|c| !c.colonies.is_empty())
    }

    pub fn colony(&self) -> Option<&content::Colony> {
        self.later_chapter()?.colonies.get(self.voyage.as_ref()?.0)
    }

    pub fn embark(&self, index: usize) -> Result<Self, String> {
        if !self.choosing_colony() {
            return Err("No expedition is ready.".into());
        }
        let colony = self
            .later_chapter()
            .and_then(|c| c.colonies.get(index))
            .ok_or("Unknown island.")?;
        let mut a = self.rules.adventure.clone();
        a.map = colony.map.clone();
        let mut rules = Rules::new(a).map_err(|p| p[0].text.clone())?;
        if let Some(d) = self.rules.difficulty() {
            rules.set_difficulty(&d.id);
        }
        let mut child =
            Self::begin(rules, self.tick + index as u64).map_err(|p| p[0].text.clone())?;
        child.chapter = self.chapter;
        child.distinctions.clone_from(&self.distinctions);
        child.money = colony.money;
        child.voyage = Some((index, self.save()));
        Ok(child)
    }

    pub fn return_home(&self) -> Result<Self, String> {
        let (_, saved) = self.voyage.as_ref().ok_or("No capital to return to.")?;
        let mut home = Self::load_parent(saved)?;
        if self.outcome == Outcome::Won {
            let reward = &self.colony().ok_or("Missing settlement.")?.rewards;
            home.happenings.dismiss_chapters_through(home.chapter - 1);
            if self.distinctions.contains(&self.chapter) {
                home.distinctions.push(self.chapter);
            }
            home.affect(reward);
            home.advance();
        }
        Ok(home)
    }

    fn advance(&mut self) {
        self.chapter += 1;
        self.world.shipments.values_mut().for_each(|n| *n = 0);
        self.world.surplus.values_mut().for_each(|n| *n = 0);
        self.world.produced.values_mut().for_each(|n| *n = 0);
        self.streak = 0;
        self.chapter_began = self.tick;
        self.hints_done = 0;
        self.begin_chapter();
        self.follow_hints();
    }

    pub fn entrance(&self) -> Tile {
        self.entrance
    }

    pub(crate) fn inside(&self, (x, y): Tile) -> bool {
        (0..self.size).contains(&x) && (0..self.size).contains(&y)
    }

    pub fn index(&self, (x, y): Tile) -> usize {
        (y * self.size + x) as usize
    }

    /// `None` off the map.
    pub fn cover(&self, tile: Tile) -> Option<Cover> {
        self.inside(tile).then(|| self.cover[self.index(tile)])
    }

    /// Position in the adventure's terrain. `None` off the map.
    pub fn terrain(&self, tile: Tile) -> Option<usize> {
        self.inside(tile)
            .then(|| usize::from(self.terrain[self.index(tile)]))
    }

    pub fn height(&self, (x, y): Tile) -> i32 {
        self.rules.adventure.map.height(x, y)
    }

    /// Whether the way between these two is gentle enough for a road.
    pub fn climbs(&self, from: Tile, to: Tile) -> bool {
        let steps = (self.height(from) - self.height(to)).abs();
        steps <= self.rules.adventure.rules.road_climb
    }

    pub fn is_road(&self, tile: Tile) -> bool {
        let cover = self.cover(tile);
        matches!(cover, Some(Cover::Road | Cover::Roadblock | Cover::Gate(_)))
    }

    pub fn water(&self, tile: Tile) -> bool {
        self.terrain(tile).is_some_and(|i| {
            let t = &self.rules.adventure.terrain[i];
            t.id == "water" && !t.buildable
        })
    }

    pub fn bridge(&self, tile: Tile) -> bool {
        self.is_road(tile) && self.water(tile)
    }

    /// A span runs straight from one road to another. The original terrain
    /// remains water for ships. Its two neighbours also encode its orientation.
    fn supported(&self, (x, y): Tile, road: impl Fn(Tile) -> bool) -> bool {
        matches!(
            [
                road((x - 1, y)),
                road((x + 1, y)),
                road((x, y - 1)),
                road((x, y + 1))
            ],
            [true, true, false, false] | [false, false, true, true]
        )
    }

    /// Removing either approach or any plank takes the whole span with it.
    pub fn bridge_removal(&self, tiles: &[Tile]) -> Vec<Tile> {
        let mut result = tiles.to_vec();
        for &(x, y) in tiles {
            if self.cover((x, y)) != Some(Cover::Road) || (x, y) == self.entrance() {
                continue;
            }
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let mut next = (x + dx, y + dy);
                while self.bridge(next) && !result.contains(&next) {
                    result.push(next);
                    next = (next.0 + dx, next.1 + dy);
                }
            }
        }
        result
    }

    fn check_ground(&self, tile: Tile) -> Result<(), Refusal> {
        let terrain = self.terrain(tile).ok_or(Refusal::OffMap)?;
        match self.rules.adventure.terrain[terrain].buildable {
            true => Ok(()),
            false => Err(Refusal::BadGround),
        }
    }

    // ---- Commands ----

    /// What the command would cost, or why it cannot be done.
    pub fn check(&self, command: &Command) -> Result<i32, Refusal> {
        let costs = &self.rules.adventure.rules;
        let cost = match command {
            Command::Road(tiles) => {
                let mut new = std::collections::BTreeSet::new();
                for &tile in tiles {
                    match self.cover(tile).ok_or(Refusal::OffMap)? {
                        Cover::Building(_) => return Err(Refusal::Occupied),
                        Cover::Empty => {
                            if !self.water(tile) {
                                self.check_ground(tile)?;
                            }
                            new.insert(tile);
                        }
                        _ => {}
                    }
                }
                let beside = |a: Tile, b: Tile| (a.0 - b.0).abs() + (a.1 - b.1).abs() == 1;
                let steep = |w: &[Tile]| beside(w[0], w[1]) && !self.climbs(w[0], w[1]);
                if tiles.windows(2).any(steep) {
                    return Err(Refusal::TooSteep);
                }
                let road = |t| self.is_road(t) || new.contains(&t);
                let mut cost = 0i32;
                for &(x, y) in &new {
                    let water = self.water((x, y));
                    if water && !self.supported((x, y), road) {
                        return Err(Refusal::NeedsBanks);
                    }
                    for next in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
                        if self.bridge(next) && !self.supported(next, road) {
                            return Err(Refusal::NeedsBanks);
                        }
                        if water && road(next) && !self.climbs((x, y), next) {
                            return Err(Refusal::TooSteep);
                        }
                    }
                    cost =
                        cost.saturating_add(costs.road_cost * if water { BRIDGE_COST } else { 1 });
                }
                cost
            }
            &Command::Roadblock(tile) => match self.cover(tile).ok_or(Refusal::OffMap)? {
                Cover::Road if self.water(tile) => return Err(Refusal::BadGround),
                Cover::Road => costs.roadblock_cost,
                Cover::Roadblock => return Err(Refusal::Occupied),
                _ => return Err(Refusal::NeedsRoad),
            },
            &Command::Build(id, at) => {
                let kind = self.rules.kinds.get(id).ok_or(Refusal::NothingThere)?;
                if !self.is_known(id) {
                    return Err(Refusal::NotYet(kind.chapter));
                }
                for tile in square(at, kind.size) {
                    match self.cover(tile).ok_or(Refusal::OffMap)? {
                        Cover::Road
                            if kind.is_gate() && tile != self.entrance() && !self.water(tile) => {}
                        Cover::Road | Cover::Empty if kind.is_gate() => {
                            return Err(Refusal::NeedsRoad);
                        }
                        Cover::Empty => self.check_ground(tile)?,
                        _ => return Err(Refusal::Occupied),
                    }
                }
                if square(at, kind.size).any(|t| self.height(t) != self.height(at)) {
                    return Err(Refusal::Uneven);
                }
                if let Some(terrain) = kind.makes.as_ref().and_then(|m| m.terrain)
                    && self.covered(at, kind.size, terrain) == 0
                {
                    return Err(Refusal::NeedsTerrain(terrain.into()));
                }
                if let Some(edge) = &self.rules.adventure.buildings[id].beside
                    && let Some(terrain) = content::find(&self.rules.adventure.terrain, edge)
                {
                    let (x, y) = at;
                    let n = kind.size;
                    if !(0..n).any(|i| {
                        [
                            (x - 1, y + i),
                            (x + n, y + i),
                            (x + i, y - 1),
                            (x + i, y + n),
                        ]
                        .into_iter()
                        .any(|t| self.terrain(t) == Some(terrain))
                    }) {
                        return Err(Refusal::NeedsEdge(terrain));
                    }
                    if kind.trades
                        && !self.rules.adventure.terrain[terrain].buildable
                        && self.sea_lane(at, n, terrain, 0).is_none()
                    {
                        return Err(Refusal::NoPassage);
                    }
                }
                self.price(id)
            }
            Command::Row(id, tiles) => {
                let kind = self.rules.kinds.get(*id).ok_or(Refusal::NothingThere)?;
                let twice = |(i, tile): (usize, &Tile)| tiles[..i].contains(tile);
                if tiles.is_empty() || kind.size != 1 {
                    return Err(Refusal::NothingThere);
                }
                if tiles.iter().enumerate().any(twice) {
                    return Err(Refusal::Occupied);
                }
                for &tile in tiles {
                    match self.check(&Command::Build(*id, tile)) {
                        Ok(_) | Err(Refusal::NoMoney) => {}
                        Err(refusal) => return Err(refusal),
                    }
                }
                self.price(*id).saturating_mul(tiles.len() as i32)
            }
            &Command::Answer(yes) => {
                self.check_answer(yes)?;
                0
            }
            Command::Errand(errand) => self.check_errand(errand)?,
            Command::Battle(command) => {
                self.check_battle(command)?;
                0
            }
            &Command::Staff(kind, _) => {
                self.check_staffing(kind)?;
                0
            }
            &Command::Keep { store, good, share } => {
                self.check_share(store, good, share)?;
                0
            }
            Command::Remove(tiles) => {
                let removable = |&&t: &&Tile| {
                    t != self.entrance() && !matches!(self.cover(t), None | Some(Cover::Empty))
                };
                match tiles.iter().find(removable) {
                    Some(_) => 0,
                    None if tiles.contains(&self.entrance()) => return Err(Refusal::Entrance),
                    None => return Err(Refusal::NothingThere),
                }
            }
        };
        match cost > 0 && cost > self.money {
            true => Err(Refusal::NoMoney),
            false => Ok(cost),
        }
    }

    /// Does the command and returns its cost, or changes nothing.
    pub fn apply(&mut self, command: &Command) -> Result<i32, Refusal> {
        let cost = self.check(command)?;
        if let Command::Row(kind, tiles) = command {
            for &tile in tiles {
                self.apply(&Command::Build(*kind, tile))?;
            }
            return Ok(cost);
        }
        self.money -= cost;
        match command {
            Command::Road(tiles) => {
                for &tile in tiles {
                    let at = self.index(tile);
                    if self.cover[at] == Cover::Empty {
                        self.cover[at] = Cover::Road;
                    }
                }
            }
            &Command::Roadblock(tile) => {
                let at = self.index(tile);
                self.cover[at] = Cover::Roadblock;
            }
            &Command::Build(kind, (x, y)) => {
                let id = self.new_id();
                let size = self.rules.kinds[kind].size;
                for tile in square((x, y), size) {
                    let at = self.index(tile);
                    self.cover[at] = match self.rules.kinds[kind].is_gate() {
                        true => Cover::Gate(id),
                        false => Cover::Building(id),
                    };
                }
                let rules = self.rules.clone();
                let terrain = rules.kinds[kind].makes.as_ref().and_then(|m| m.terrain);
                let by_good = rules.adventure.goods.len();
                let (goods, services) = match rules.kinds[kind].is_home() {
                    true => (by_good, rules.adventure.services.len()),
                    false => (0, 0),
                };
                let building = Building {
                    kind,
                    x,
                    y,
                    workers: 0,
                    stock: vec![0; by_good],
                    level: 0,
                    people: 0,
                    ground: terrain.map_or(size * size, |t| self.covered((x, y), size, t)),
                    made: 0,
                    rested: 0,
                    used: vec![0; goods],
                    offered: vec![None; goods],
                    served: vec![None; services],
                    trend: 0,
                };
                self.buildings.insert(id, building);
                if let Some(site) = &rules.kinds[kind].site {
                    self.world.sites.insert(id, site.goods.clone());
                }
            }
            // Done above, one by one.
            Command::Row(..) => {}
            &Command::Answer(yes) => {
                self.answer(yes);
                return Ok(0);
            }
            Command::Errand(errand) => {
                self.run_errand(errand);
                self.follow_hints();
                return Ok(cost);
            }
            Command::Battle(command) => {
                self.command_battle(command);
                return Ok(0);
            }
            &Command::Staff(kind, staffing) => {
                self.set_staffing(kind, staffing);
                return Ok(0);
            }
            &Command::Keep { store, good, share } => {
                self.set_share(store, good, share);
                return Ok(0);
            }
            Command::Remove(tiles) => {
                for tile in self.bridge_removal(tiles) {
                    self.remove(tile);
                }
            }
        }
        self.roads_changed();
        self.follow_hints();
        Ok(cost)
    }

    /// Clears a roadblock back to a road, a road to bare ground, or a whole building.
    pub(crate) fn remove(&mut self, tile: Tile) {
        let at = match self.cover(tile) {
            Some(_) if tile != self.entrance() => self.index(tile),
            _ => return,
        };
        match self.cover[at] {
            Cover::Empty => {}
            Cover::Road => self.cover[at] = Cover::Empty,
            Cover::Roadblock => self.cover[at] = Cover::Road,
            under @ (Cover::Building(id) | Cover::Gate(id)) => {
                self.world.sites.remove(&id);
                self.world.work_days.remove(&id);
                self.orders.forget(id);
                self.dangers.forget(id);
                self.war.forget(id);
                if let Some(b) = self.buildings.remove(&id) {
                    for (total, stock) in self.totals.iter_mut().zip(&b.stock) {
                        total.lost += i64::from(*stock);
                    }
                    let size = self.rules.kinds[b.kind].size;
                    for tile in square((b.x, b.y), size) {
                        let at = self.index(tile);
                        self.cover[at] = match under {
                            Cover::Gate(_) => Cover::Road,
                            _ => Cover::Empty,
                        };
                    }
                }
            }
        }
    }

    /// Tiles of this terrain under a building here.
    fn covered(&self, at: Tile, size: i32, terrain: u8) -> i32 {
        let on = |&t: &Tile| self.terrain(t) == Some(terrain.into());
        square(at, size).filter(on).count() as i32
    }

    pub(crate) fn new_id(&mut self) -> u32 {
        self.next_id += 1;
        self.next_id
    }

    // ---- Roads ----

    fn roads_changed(&mut self) {
        self.from_entrance = self.distances(&[self.entrance()], true);
    }

    /// Steps along roads from the nearest of `starts`, or `FAR`.
    // ponytail: searched afresh whenever a walker needs its way. Cache by
    // destination if towns grow to thousands of walkers.
    pub(crate) fn distances(&self, starts: &[Tile], past_roadblocks: bool) -> Vec<u16> {
        let mut steps = vec![FAR; self.cover.len()];
        let mut queue = VecDeque::new();
        for &start in starts {
            steps[self.index(start)] = 0;
            queue.push_back(start);
        }
        while let Some(tile) = queue.pop_front() {
            let next = steps[self.index(tile)] + 1;
            for dir in Dir::ALL {
                let to = ahead(tile, dir);
                let open = match self.cover(to) {
                    Some(Cover::Road | Cover::Gate(_)) => true,
                    Some(Cover::Roadblock) => past_roadblocks,
                    _ => false,
                };
                if open && self.climbs(tile, to) && steps[self.index(to)] == FAR {
                    steps[self.index(to)] = next;
                    queue.push_back(to);
                }
            }
        }
        steps
    }

    /// Whether this is a road that settlers can reach.
    pub fn is_joined(&self, tile: Tile) -> bool {
        self.is_road(tile) && self.from_entrance[self.index(tile)] != FAR
    }

    /// Where a road would serve a building of this kind that stands here.
    pub fn doorsteps(&self, kind: KindId, (left, top): Tile) -> Vec<Tile> {
        let (reach, size) = (self.rules.kinds[kind].reach, self.rules.kinds[kind].size);
        let around = square((left - reach, top - reach), size + 2 * reach);
        around
            .filter(|&(x, y)| {
                let beside_x = (left..left + size).contains(&x);
                let beside_y = (top..top + size).contains(&y);
                // Workplaces need a road along a side, not at a corner.
                (reach > 1 || beside_x || beside_y)
                    && !(beside_x && beside_y)
                    && self.inside((x, y))
                    && self.climbs((left, top), (x, y))
            })
            .collect()
    }

    /// Roads the building can use, all joined to the entrance.
    pub(crate) fn doors(&self, b: &Building) -> Vec<Tile> {
        let mut doors = self.doorsteps(b.kind, (b.x, b.y));
        doors.retain(|&tile| self.is_joined(tile));
        doors
    }

    pub(crate) fn connected(&self, b: &Building) -> bool {
        !self.doors(b).is_empty()
    }

    /// First step from `from` to building `to`: `Ok(None)` on arrival, `Err` if
    /// there is no way or no building.
    pub(crate) fn way(&self, from: Tile, to: u32) -> Result<Option<Dir>, ()> {
        self.way_to(from, &self.doors(self.buildings.get(&to).ok_or(())?))
    }

    /// The same to the nearest of these tiles.
    pub(crate) fn way_to(&self, from: Tile, to: &[Tile]) -> Result<Option<Dir>, ()> {
        let steps = self.distances(to, true);
        match steps[self.index(from)] {
            FAR => Err(()),
            0 => Ok(None),
            here => {
                let nearer = |&dir: &Dir| {
                    let to = ahead(from, dir);
                    self.inside(to) && steps[self.index(to)] == here - 1 && self.climbs(from, to)
                };
                Ok(Dir::ALL.into_iter().find(nearer))
            }
        }
    }

    // ---- Roaming ----

    /// Where a walker on its round goes next. It turns back only at a dead end or a
    /// roadblock. `None` if it is shut in.
    pub(crate) fn roam(&self, rng: &mut Rng, trail: &[Tile], heading: Dir) -> Option<Dir> {
        let here = *trail.last()?;
        let open = |dir: &Dir| {
            let to = ahead(here, *dir);
            matches!(self.cover(to), Some(Cover::Road | Cover::Gate(_))) && self.climbs(here, to)
        };
        // Straight on, right, left: the order that settles a tie.
        let ways = [0, 1, 3].map(|turn| Dir::ALL[(heading as usize + turn) % 4]);
        let exits: Vec<Dir> = ways.into_iter().filter(open).collect();
        if exits.is_empty() {
            return Some(heading.opposite()).filter(open);
        }
        match self.rules.roaming() {
            Roaming::Classic => Some(exits[rng.below(exits.len() as u32) as usize]),
            Roaming::Patrol => exits.into_iter().min_by_key(|&dir| {
                let to = ahead(here, dir);
                trail.iter().rposition(|&t| t == to).map_or(0, |i| i + 1)
            }),
        }
    }

    /// Roads that this building's walker serves, if it sends one on rounds: the exact route there and back for
    /// Patrol, or everywhere it could wander for Classic.
    pub fn reach(&self, id: u32) -> Vec<Tile> {
        let Some(b) = self.buildings.get(&id) else {
            return Vec::new();
        };
        let (Some(&door), Some(round)) = (self.doors(b).first(), &self.kind(b).round) else {
            return Vec::new();
        };
        if self.rules.roaming() == Roaming::Classic {
            let steps = self.distances(&[door], false);
            let near = |t: &Tile| usize::from(steps[self.index(*t)]) <= round.tiles;
            return square((0, 0), self.size).filter(near).collect();
        }
        let mut trail = vec![door];
        let mut heading = Dir::East;
        let mut unused = Rng::new(0);
        while trail.len() <= round.tiles
            && let Some(dir) = self.roam(&mut unused, &trail, heading)
        {
            heading = dir;
            trail.push(ahead(trail[trail.len() - 1], dir));
        }
        while let Ok(Some(dir)) = self.way(trail[trail.len() - 1], id) {
            trail.push(ahead(trail[trail.len() - 1], dir));
        }
        trail
    }

    /// Homes that a walker on `tile` can serve: those that could use the road.
    pub(crate) fn houses_near(&self, at: Tile) -> Vec<u32> {
        self.near(at, Kind::is_home)
    }

    /// Buildings such as these that use the road at this tile.
    pub(crate) fn near(&self, (x, y): Tile, such: impl Fn(&Kind) -> bool) -> Vec<u32> {
        let farthest = *content::limits::ROAD_REACH.end();
        let around = square((x - farthest, y - farthest), 2 * farthest + 1);
        let mut found = Vec::new();
        for tile in around {
            if let Some(Cover::Building(id)) = self.cover(tile)
                && such(self.kind(&self.buildings[&id]))
                && (tile.0 - x).abs().max((tile.1 - y).abs())
                    <= self.kind(&self.buildings[&id]).reach
                && self.climbs((x, y), (self.buildings[&id].x, self.buildings[&id].y))
                && !found.contains(&id)
            {
                found.push(id);
            }
        }
        found
    }

    /// Houses served from these roads.
    pub fn houses_along(&self, roads: &[Tile]) -> Vec<u32> {
        let mut all: Vec<u32> = roads.iter().flat_map(|&t| self.houses_near(t)).collect();
        all.sort_unstable();
        all.dedup();
        all
    }

    /// Covers the whole state, because every field takes part in `Hash`.
    pub fn checksum(&self) -> u64 {
        let mut hasher = Fnv(0xCBF2_9CE4_8422_2325);
        self.hash(&mut hasher);
        hasher.finish()
    }
}

/// FNV-1a. Lengths and enum tags are widened, so 32-bit WASM agrees with 64-bit.
struct Fnv(u64);

impl Hasher for Fnv {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 = (self.0 ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01B3);
        }
    }

    fn write_usize(&mut self, n: usize) {
        self.write_u64(n as u64);
    }

    fn write_isize(&mut self, n: isize) {
        self.write_i64(n as i64);
    }
}

pub(crate) fn square((x, y): Tile, size: i32) -> impl Iterator<Item = Tile> {
    (0..size * size).map(move |i| (x + i % size, y + i / size))
}

pub(crate) fn ahead((x, y): Tile, dir: Dir) -> Tile {
    let (dx, dy) = dir.delta();
    (x + dx, y + dy)
}

/// A small working town, played the same way on every platform to prove they
/// agree. It has its own adventure, so that changing the game's does not
/// change what is expected here.
fn eventful_town(roaming: Roaming) -> Town {
    build_reference(roaming, |_| {})
}

/// The same without its events, to watch the economy by itself.
#[cfg(test)]
pub(crate) fn reference_town(roaming: Roaming) -> Town {
    build_reference(roaming, |a| a.events.clear())
}

pub(crate) fn build_reference(roaming: Roaming, change: impl FnOnce(&mut Adventure)) -> Town {
    let text = include_str!("../reference.json");
    let mut adventure = Adventure::read(text).expect("the reference adventure is readable");
    adventure.rules.roaming = roaming;
    change(&mut adventure);
    let kinds = adventure.buildings.clone();
    let kind = |id: &str| content::find(&kinds, id).expect("a kind in the reference adventure");
    let mut town = Town::new(adventure, 2026).expect("the reference adventure has no problems");
    let (_, y) = town.entrance();
    let line = |x0: i32, x1: i32, y: i32| (x0..=x1).map(move |x| (x, y));
    let mut roads: Vec<Tile> = line(0, 32, y).chain(line(12, 32, y + 7)).collect();
    roads.extend((y..=y + 7).flat_map(|y| [(12, y), (32, y)]));
    let mut orders = vec![Command::Road(roads)];
    for (id, x, dy) in [
        ("farm", 1, 1),
        ("farm", 4, 1),
        ("farm", 8, 1),
        ("farm", 9, -3),
        ("granary", 13, 1),
        ("grove", 1, -3),
        ("press", 4, -2),
        ("storehouse", 6, -3),
        ("market", 14, -2),
        ("market", 17, -2),
        ("fountain", 22, -1),
        ("tax-office", 24, -2),
    ] {
        orders.push(Command::Build(kind(id), (x, y + dy)));
    }
    let homes = (0..7).map(|i| (18 + i * 2, y + 1));
    let homes = homes.chain((0..7).map(|i| (13 + i * 2, y + 8)));
    orders.extend(homes.map(|at| Command::Build(kind("house"), at)));
    for order in &orders {
        let done = town.apply(order);
        assert!(done.is_ok(), "{order:?}: {done:?}");
    }
    town
}

pub fn reference_checksum() -> u64 {
    let sums = [Roaming::Patrol, Roaming::Classic].map(|roaming| {
        let mut town = eventful_town(roaming);
        (0..6_000).for_each(|_| town.step());
        town.checksum()
    });
    sums[0] ^ sums[1].rotate_left(1)
}

/// Expected value of [`reference_checksum`]. Changes whenever the rules do.
pub const REFERENCE_CHECKSUM: u64 = 0x77c5_22c2_38e5_a48a;

#[cfg(test)]
#[path = "town_tests.rs"]
mod tests;
