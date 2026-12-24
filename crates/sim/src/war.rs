//! Soldiers in and around the town: who can be called, squads on the map, armies
//! that come and go, and what a battle leaves behind.

use crate::events::{News, Raid};
use crate::town::{Building, Cover, Refusal, Tile, Town, ahead, square};
use crate::{Dir, TILE};
use battle::{BEARS, Battle, Report, Work, field::Field};
use content::{Adventure, Force, Invasion, Mode, TICKS_PER_DAY, find};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::{BTreeMap, BinaryHeap};
use std::hash::{Hash, Hasher};

/// How far from its post a squad goes after an enemy.
const GUARDS: i32 = 6;
/// What a tile costs an army on its way, and one with a building it would have to
/// break. It goes around a wall that is shorter than that.
const STEP: u32 = 1;
const BREAK: u32 = 20;

/// Soldiers of one kind on the map. Position as for a [`Walker`].
///
/// [`Walker`]: crate::town::Walker
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Squad {
    pub id: u32,
    /// Position in the adventure's troops.
    pub troop: usize,
    pub count: i32,
    /// It came to attack the town.
    pub foe: bool,
    pub x: i32,
    pub y: i32,
    pub prev_x: i32,
    pub prev_y: i32,
    pub dir: Dir,
    /// Where the player wants it to stand. `None` goes after any enemy.
    pub post: Option<Tile>,
    /// It fights no more, and is on its way to `home`.
    pub leaving: bool,
    /// It struck at something in this tick.
    pub strikes: bool,
    home: Tile,
    /// Harm borne since the last one fell.
    hurt: i64,
}

impl Squad {
    pub fn tile(&self) -> Tile {
        (self.x / TILE, self.y / TILE)
    }

    fn fights(&self) -> bool {
        !self.leaving && self.count > 0
    }
}

/// By position in the adventure's invasions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Coming {
    invasion: usize,
    lands: u64,
}

/// Soldiers of the town on their way to another city, or back.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct March {
    pub city: usize,
    /// By troop.
    pub soldiers: Vec<i32>,
    pub arrives: u64,
    pub back: bool,
}

/// A battle on the map of the town.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Fight {
    invasion: usize,
    fallen_attackers: Vec<i32>,
    fallen_defenders: Vec<i32>,
    /// Not counting walls and towers.
    wrecked: i32,
}

/// What a battle on a battlefield is about.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Cause {
    /// By position in the adventure's invasions.
    Invasion(usize),
    March(March),
}

/// A battle in a scene of its own, while the town waits or goes on slowly.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Afield {
    pub cause: Cause,
    pub field: Field,
    /// How much of a moment has passed in the town since the last, of 100.
    owed: i32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct WarState {
    /// By invasion: how often it was beaten.
    repelled: Vec<i32>,
    /// By city: whether the town rules it.
    ruled: Vec<bool>,
    coming: Vec<Coming>,
    marches: Vec<March>,
    /// The player has called the soldiers up.
    mustered: bool,
    squads: Vec<Squad>,
    fight: Option<Fight>,
    /// By building, until the battle is over.
    damage: BTreeMap<u32, i64>,
    /// Towns saved before there were battlefields are on none.
    #[serde(default)]
    afield: Option<Box<Afield>>,
}

impl Hash for WarState {
    /// Nothing without a war, as for [`crate::world::World`].
    fn hash<H: Hasher>(&self, state: &mut H) {
        if *self != Self::default() {
            self.repelled.hash(state);
            self.ruled.hash(state);
            self.coming.hash(state);
            self.marches.hash(state);
            self.mustered.hash(state);
            self.squads.hash(state);
            self.fight.hash(state);
            self.damage.hash(state);
            if let Some(afield) = &self.afield {
                afield.hash(state);
            }
        }
    }
}

impl WarState {
    pub(crate) fn new(adventure: &Adventure) -> Self {
        // An adventure without battles keeps nothing.
        let cities = match adventure.war {
            Some(_) => adventure.cities.len(),
            None => 0,
        };
        Self {
            repelled: vec![0; adventure.invasions.len()],
            ruled: vec![false; cities],
            ..Self::default()
        }
    }

    pub(crate) fn forget(&mut self, building: u32) {
        self.damage.remove(&building);
    }

    /// Whether everything in it exists.
    pub(crate) fn is_sound(
        &self,
        adventure: &Adventure,
        inside: impl Fn(Tile) -> bool,
        stands: impl Fn(u32) -> bool,
    ) -> bool {
        let fresh = Self::new(adventure);
        let (troops, invasions) = (adventure.troops.len(), adventure.invasions.len());
        let counts = |c: &Vec<i32>| c.len() == troops && c.iter().all(|&c| c >= 0);
        let on_map = |x: i32, y: i32| inside((x.div_euclid(TILE), y.div_euclid(TILE)));
        let squad = |s: &Squad| {
            s.troop < troops
                && s.count > 0
                && s.hurt >= 0
                && on_map(s.x, s.y)
                && on_map(s.prev_x, s.prev_y)
                && inside(s.home)
                && s.post.is_none_or(&inside)
        };
        let fight = |f: &Fight| {
            f.invasion < invasions && counts(&f.fallen_attackers) && counts(&f.fallen_defenders)
        };
        let march = |m: &March| {
            counts(&m.soldiers)
                && adventure
                    .cities
                    .get(m.city)
                    .is_some_and(|c| c.army.is_some())
        };
        let afield = |a: &Afield| {
            let cause = match &a.cause {
                Cause::Invasion(i) => *i < invasions,
                Cause::March(m) => march(m),
            };
            cause && a.field.is_sound(adventure)
        };
        self.repelled.len() == fresh.repelled.len()
            && self.ruled.len() == fresh.ruled.len()
            && self.coming.iter().all(|c| c.invasion < invasions)
            && self.marches.iter().all(march)
            && self.squads.iter().all(squad)
            && self.fight.iter().all(fight)
            && self.damage.keys().all(|&id| stands(id))
            && self.afield.iter().all(|a| afield(a))
    }
}

fn apart(a: Tile, b: Tile) -> i32 {
    (a.0 - b.0).abs().max((a.1 - b.1).abs())
}

fn centre((x, y): Tile) -> (i32, i32) {
    (x * TILE + TILE / 2, y * TILE + TILE / 2)
}

impl Town {
    // ---- Who there is ----

    /// By home that gives soldiers: which kind, and how many now.
    fn levies(&self) -> impl Iterator<Item = (u32, usize, i32)> {
        self.buildings.iter().filter_map(|(&id, b)| {
            let (troop, percent) = self.kind(b).levels.get(b.level)?.levy?;
            Some((id, troop, b.people * percent / 100))
        })
    }

    /// By troop.
    fn by_troop(&self, some: impl Iterator<Item = (usize, i32)>) -> Vec<i32> {
        let mut all = vec![0; self.rules.adventure.troops.len()];
        some.for_each(|(troop, count)| all[troop] += count);
        all
    }

    /// Everyone who can be called, by position in the adventure's troops, those
    /// who are away included.
    pub fn soldiers(&self) -> Vec<i32> {
        self.by_troop(self.levies().map(|(_, troop, count)| (troop, count)))
    }

    /// Those marching against other cities.
    pub fn soldiers_away(&self) -> Vec<i32> {
        let away = self.war.marches.iter().chain(self.stormers());
        self.by_troop(away.flat_map(|m| m.soldiers.iter().copied().enumerate()))
    }

    /// Those who fight at another city right now.
    fn stormers(&self) -> Option<&March> {
        match &self.war.afield.as_ref()?.cause {
            Cause::March(march) => Some(march),
            Cause::Invasion(_) => None,
        }
    }

    /// Those in the squads on the map, or on the battlefield for the town. Everyone
    /// at home is there then.
    pub fn soldiers_afield(&self) -> Vec<i32> {
        if let Some(afield) = &self.war.afield
            && let Cause::Invasion(_) = afield.cause
        {
            return afield.field.sent(false).to_vec();
        }
        let own = self.war.squads.iter().filter(|s| !s.foe);
        self.by_troop(own.map(|s| (s.troop, s.count)))
    }

    fn at_home(&self) -> Vec<i32> {
        let mut all = self.soldiers();
        for (all, away) in all.iter_mut().zip(self.soldiers_away()) {
            *all = (*all - away).max(0);
        }
        all
    }

    /// Those who can still be sent somewhere.
    pub fn soldiers_free(&self) -> Vec<i32> {
        let mut all = self.at_home();
        for (all, afield) in all.iter_mut().zip(self.soldiers_afield()) {
            *all = (*all - afield).max(0);
        }
        all
    }

    /// Whoever bears arms does no other work: how many, by home.
    pub(crate) fn under_arms(&self) -> BTreeMap<u32, i32> {
        let mut out = self.soldiers_away();
        for (out, afield) in out.iter_mut().zip(self.soldiers_afield()) {
            *out += afield;
        }
        if out.iter().all(|&o| o == 0) {
            return BTreeMap::new();
        }
        let part = |(id, troop, count): (u32, usize, i32)| {
            let here = count.min(out[troop]);
            out[troop] -= here;
            (id, here)
        };
        self.levies().map(part).collect()
    }

    // ---- How it stands ----

    pub fn squads(&self) -> &[Squad] {
        &self.war.squads
    }

    pub fn marches(&self) -> &[March] {
        &self.war.marches
    }

    pub fn is_mustered(&self) -> bool {
        self.war.mustered
    }

    /// The invasion being fought on the map.
    pub fn under_attack(&self) -> Option<usize> {
        self.war.fight.as_ref().map(|f| f.invasion)
    }

    /// Invasions on their way, and in how many days they land.
    pub fn threats(&self) -> impl Iterator<Item = (usize, u64)> {
        let day = TICKS_PER_DAY as u64;
        let days = move |lands: u64| lands.saturating_sub(self.tick).div_ceil(day);
        self.war
            .coming
            .iter()
            .map(move |c| (c.invasion, days(c.lands)))
    }

    /// How often it was beaten.
    pub fn repelled(&self, invasion: usize) -> i32 {
        self.war.repelled[invasion]
    }

    pub fn rules_city(&self, city: usize) -> bool {
        self.war.ruled.get(city).copied().unwrap_or(false)
    }

    /// How much of 100 this building can still bear.
    pub fn soundness(&self, id: u32) -> i32 {
        let Some(b) = self.buildings.get(&id) else {
            return 0;
        };
        let whole = self.bears(b);
        let hurt = self.war.damage.get(&id).copied().unwrap_or(0);
        ((whole - hurt).max(0) * 100 / whole) as i32
    }

    fn bears(&self, b: &Building) -> i64 {
        let plain = self.rules.adventure.war.as_ref().map_or(1, |w| w.toughness);
        let own = self.kind(b).defence.map(|d| d.toughness);
        i64::from(own.unwrap_or(plain)) * BEARS
    }

    pub fn mode_of(&self, invasion: &Invasion) -> Mode {
        let usual = self.rules.adventure.war.as_ref().map(|w| w.mode);
        invasion.mode.or(usual).unwrap_or_default()
    }

    /// The battle in a scene of its own, if there is one.
    pub fn afield(&self) -> Option<&Afield> {
        self.war.afield.as_deref()
    }

    /// How far the town is on its way to its next moment, of 100. `None` if it goes
    /// on as ever.
    pub fn lull(&self) -> Option<i32> {
        self.afield().map(|a| a.owed)
    }

    // ---- What the player asks for ----

    pub(crate) fn check_battle(&self, command: &battle::field::Command) -> Result<(), Refusal> {
        let adventure = &self.rules.adventure;
        let sense = |a: &Afield| a.field.check(adventure, command);
        match self.afield().is_some_and(sense) {
            true => Ok(()),
            false => Err(Refusal::NothingThere),
        }
    }

    pub(crate) fn command_battle(&mut self, command: &battle::field::Command) {
        let rules = self.rules.clone();
        if let Some(afield) = &mut self.war.afield {
            afield.field.command(&rules.adventure, command);
        }
    }

    fn has_war(&self) -> Result<(), Refusal> {
        let war = self.rules.adventure.war.as_ref();
        war.map(|_| ()).ok_or(Refusal::NothingThere)
    }

    pub(crate) fn check_muster(&self, on: bool) -> Result<(), Refusal> {
        self.has_war()?;
        if on == self.war.mustered {
            return Err(Refusal::Already);
        }
        match on && self.at_home().iter().all(|&s| s == 0) {
            true => Err(Refusal::NoSoldiers),
            false => Ok(()),
        }
    }

    pub(crate) fn muster(&mut self, on: bool) {
        self.war.mustered = on;
        match on {
            true => self.gather(),
            // Nobody goes home in the middle of a battle.
            false if self.war.fight.is_none() => self.dismiss(),
            false => {}
        }
    }

    pub(crate) fn check_post(&self, squad: u32, to: Option<Tile>) -> Result<(), Refusal> {
        let own = |s: &&Squad| s.id == squad && !s.foe && !s.leaving;
        self.war
            .squads
            .iter()
            .find(own)
            .ok_or(Refusal::NothingThere)?;
        match to {
            Some(to) if self.cover(to).is_none() => Err(Refusal::OffMap),
            Some(to) if self.toll(to, false).is_none() => Err(Refusal::BadGround),
            _ => Ok(()),
        }
    }

    pub(crate) fn post(&mut self, squad: u32, to: Option<Tile>) {
        if let Some(squad) = self.war.squads.iter_mut().find(|s| s.id == squad) {
            squad.post = to;
        }
    }

    /// This share of those who are free, but someone if there is anyone.
    fn share_of_free(&self, share: i32) -> Vec<i32> {
        let part = |all: i32| (all * share + 99) / 100;
        self.soldiers_free().into_iter().map(part).collect()
    }

    pub(crate) fn check_march(&self, city: usize, share: i32) -> Result<(), Refusal> {
        self.has_war()?;
        let about = self.rules.adventure.cities.get(city);
        let army = about.and_then(|c| c.army.as_ref());
        army.ok_or(Refusal::NothingThere)?;
        let mut away = self.war.marches.iter().chain(self.stormers());
        if self.rules_city(city) || away.any(|m| m.city == city) {
            return Err(Refusal::Already);
        }
        if !(1..=100).contains(&share) {
            return Err(Refusal::NothingThere);
        }
        match self.share_of_free(share).iter().all(|&s| s == 0) {
            true => Err(Refusal::NoSoldiers),
            false => Ok(()),
        }
    }

    pub(crate) fn march(&mut self, city: usize, share: i32) {
        let army = self.rules.adventure.cities[city].army.as_ref();
        let days = army.map_or(0, |a| a.days);
        let march = March {
            city,
            soldiers: self.share_of_free(share),
            arrives: self.tick + (days * TICKS_PER_DAY) as u64,
            back: false,
        };
        self.war.marches.push(march);
    }

    /// What it takes to send this invasion home.
    pub(crate) fn check_tribute(&self, invasion: usize) -> Result<i32, Refusal> {
        let coming = self.war.coming.iter().any(|c| c.invasion == invasion);
        let about = self.rules.adventure.invasions.get(invasion);
        let tribute = about.filter(|_| coming).and_then(|i| i.tribute);
        tribute.ok_or(Refusal::NothingThere)
    }

    pub(crate) fn buy_off(&mut self, invasion: usize) {
        let coming = &mut self.war.coming;
        if let Some(at) = coming.iter().position(|c| c.invasion == invasion) {
            coming.remove(at);
        }
    }

    // ---- As days pass ----

    pub(crate) fn send_invasion(&mut self, id: &str) {
        let rules = self.rules.clone();
        let adventure = &rules.adventure;
        let Some(invasion) = find(&adventure.invasions, id) else {
            return;
        };
        let about = &adventure.invasions[invasion];
        let from = about.city.as_ref();
        let from = from.and_then(|city| find(&adventure.cities, city));
        if from.is_some_and(|city| self.rules_city(city)) {
            return;
        }
        let lands = self.tick + (about.days * TICKS_PER_DAY) as u64;
        self.war.coming.push(Coming { invasion, lands });
        let does = Raid::Comes;
        self.happenings.tell(News::Invasion { invasion, does });
    }

    /// A moment of the battle on a battlefield. Says whether one passes in the town.
    pub(crate) fn fight_afield(&mut self) -> bool {
        let rules = self.rules.clone();
        let Some(mut afield) = self.war.afield.take() else {
            return true;
        };
        let war = rules.adventure.war.as_ref();
        let owed = afield.owed + war.map_or(0, |w| w.field.town);
        afield.owed = owed % 100;
        match (afield.field.step(&rules.adventure), afield.cause.clone()) {
            (None, _) => self.war.afield = Some(afield),
            (Some(report), Cause::Invasion(invasion)) => self.conclude(invasion, &report),
            (Some(report), Cause::March(march)) => self.stormed(march, &report),
        }
        owed >= 100
    }

    /// Takes a battle to a battlefield. `false` if there is none, or if the player
    /// has nobody to lead.
    fn take_afield(&mut self, cause: Cause, battle: &Battle, field: Option<usize>) -> bool {
        let attacking = matches!(cause, Cause::March(_));
        let own = match attacking {
            true => &battle.attackers,
            false => &battle.defenders,
        };
        let Some(place) = field.filter(|_| own.iter().any(|&s| s > 0)) else {
            return false;
        };
        let seed = u64::from(self.rng.next_u32());
        let rules = self.rules.clone();
        let field = Field::new(&rules.adventure, place, battle.clone(), attacking, seed);
        let owed = 0;
        let afield = field.map(|field| Afield { cause, field, owed });
        self.war.afield = afield.map(Box::new);
        if !attacking {
            // Whoever stood guard in the town goes there too.
            self.dismiss();
        }
        self.war.afield.is_some()
    }

    /// Once a day: armies arrive.
    pub(crate) fn wage_war(&mut self) {
        // One battle at a time.
        if self.war.afield.is_some() {
            return;
        }
        let tick = self.tick;
        if let Some(at) = self.war.marches.iter().position(|m| m.arrives <= tick) {
            let march = self.war.marches.remove(at);
            if !march.back {
                self.storm(march);
            }
        }
        if self.war.fight.is_none() {
            self.stand_down();
        }
        // One battle for the town at a time. The others wait at sea.
        if self.war.fight.is_none()
            && self.war.afield.is_none()
            && let Some(at) = self.war.coming.iter().position(|c| c.lands <= tick)
        {
            let Coming { invasion, .. } = self.war.coming.remove(at);
            let rules = self.rules.clone();
            let about = &rules.adventure.invasions[invasion];
            let mode = self.mode_of(about);
            if mode == Mode::City {
                return self.land(invasion);
            }
            let battle = self.describe(about);
            let field = self.field_for(about).filter(|_| mode == Mode::Field);
            if !self.take_afield(Cause::Invasion(invasion), &battle, field) {
                let report = self.reckon(&battle);
                self.conclude(invasion, &report);
            }
        }
    }

    /// The battlefield this invasion names, or the one for where it lands.
    fn field_for(&self, invasion: &Invasion) -> Option<usize> {
        let adventure = &self.rules.adventure;
        let landings = &adventure.map.landings;
        let at = find(landings, &invasion.landing).map(|l| landings[l].at);
        let terrain = at.and_then(|at| self.terrain(at));
        let terrain = terrain.map(|t| adventure.terrain[t].id.as_str());
        adventure.battlefield(invasion.field.as_deref(), terrain)
    }

    pub(crate) fn take_tribute(&mut self) {
        let rules = self.rules.clone();
        for (i, city) in rules.adventure.cities.iter().enumerate() {
            if let Some(army) = city.army.as_ref().filter(|_| self.rules_city(i)) {
                self.money = self.money.saturating_add(army.tribute);
            }
        }
    }

    fn count(&self, forces: &[Force]) -> Vec<i32> {
        let troops = &self.rules.adventure.troops;
        let forces = forces.iter().filter_map(|f| {
            let troop = find(troops, &f.troop)?;
            Some((troop, f.count))
        });
        self.by_troop(forces)
    }

    fn targets(&self) -> Vec<u32> {
        let all = self.buildings.iter();
        let all = all.filter(|(_, b)| self.kind(b).defence.is_none());
        all.map(|(&id, _)| id).collect()
    }

    /// The same for every mode.
    fn describe(&self, invasion: &Invasion) -> Battle {
        let works = self.buildings.iter().filter(|&(&id, _)| self.is_built(id));
        let work = |(&id, b): (&u32, &Building)| {
            let defence = self.kind(b).defence?;
            Some(Work {
                id: Some(id),
                toughness: defence.toughness,
                strength: self.shot(id, b),
                reach: defence.reach,
            })
        };
        Battle {
            attackers: self.count(&invasion.forces),
            defenders: self.at_home(),
            works: works.filter_map(work).collect(),
            targets: self.targets(),
            wrecks: invasion.wrecks,
        }
    }

    fn reckon(&mut self, battle: &Battle) -> Report {
        let rules = self.rules.clone();
        let rout = rules.adventure.war.as_ref().map_or(100, |w| w.rout);
        battle::reckon(battle, &rules.adventure.troops, rout, &mut self.rng)
    }

    /// What follows from a battle for the town, whichever way it was fought.
    fn conclude(&mut self, invasion: usize, report: &Report) {
        let rules = self.rules.clone();
        let about = &rules.adventure.invasions[invasion];
        self.bury(&report.fallen_defenders);
        for &id in &report.wrecked {
            self.destroy(id);
        }
        let ours = report.fallen_defenders.iter().sum();
        let theirs = report.fallen_attackers.iter().sum();
        let (does, effects) = match report.held {
            true => (Raid::Beaten { ours, theirs }, &about.won),
            false => (Raid::Wins { ours, theirs }, &about.lost),
        };
        if report.held {
            let repelled = &mut self.war.repelled[invasion];
            *repelled = repelled.saturating_add(1);
        }
        self.happenings.tell(News::Invasion { invasion, does });
        self.affect(effects);
    }

    /// The fallen are missing from the homes they came from.
    fn bury(&mut self, fallen: &[i32]) {
        for (troop, &fell) in fallen.iter().enumerate() {
            let mut left = fell;
            while left > 0 {
                let homes = self
                    .levies()
                    .filter(|&(_, t, count)| t == troop && count > 0);
                let homes: Vec<u32> = homes.map(|(id, ..)| id).collect();
                if homes.is_empty() {
                    break;
                }
                for id in homes.into_iter().take(left as usize) {
                    if let Some(b) = self.buildings.get_mut(&id) {
                        b.people -= 1;
                        left -= 1;
                    }
                }
            }
        }
    }

    /// The town's soldiers have reached the other city.
    fn storm(&mut self, march: March) {
        let rules = self.rules.clone();
        let about = &rules.adventure.cities[march.city];
        let Some(army) = &about.army else { return };
        let walls = Work {
            id: None,
            toughness: army.walls,
            strength: 0,
            reach: 0,
        };
        let battle = Battle {
            attackers: march.soldiers.clone(),
            defenders: self.count(&army.forces),
            works: Some(walls)
                .filter(|w| w.toughness > 0)
                .into_iter()
                .collect(),
            targets: Vec::new(),
            wrecks: 0,
        };
        let usual = rules.adventure.war.as_ref().map(|w| w.mode);
        let afield = army.mode.or(usual) == Some(Mode::Field);
        let field = rules.adventure.battlefield(army.field.as_deref(), None);
        let cause = Cause::March(march.clone());
        if !self.take_afield(cause, &battle, field.filter(|_| afield)) {
            let report = self.reckon(&battle);
            self.stormed(march, &report);
        }
    }

    /// What follows from a battle at another city, whichever way it was fought.
    fn stormed(&mut self, mut march: March, report: &Report) {
        let rules = self.rules.clone();
        let Some(army) = &rules.adventure.cities[march.city].army else {
            return;
        };
        self.bury(&report.fallen_attackers);
        for (soldiers, fell) in march.soldiers.iter_mut().zip(&report.fallen_attackers) {
            *soldiers -= fell;
        }
        let (city, won) = (march.city, !report.held);
        let ours = report.fallen_attackers.iter().sum();
        let theirs = report.fallen_defenders.iter().sum();
        self.happenings.tell(News::March {
            city,
            won,
            ours,
            theirs,
        });
        if won {
            self.war.ruled[city] = true;
        }
        self.affect(if won { &army.won } else { &army.lost });
        if march.soldiers.iter().any(|&s| s > 0) {
            march.back = true;
            march.arrives = self.tick + (army.days * TICKS_PER_DAY) as u64;
            self.war.marches.push(march);
        }
    }

    // ---- On the map ----

    fn squad(&mut self, foe: bool, troop: usize, count: i32, at: Tile) {
        let (x, y) = centre(at);
        let id = self.new_id();
        self.war.squads.push(Squad {
            id,
            troop,
            count,
            foe,
            x,
            y,
            prev_x: x,
            prev_y: y,
            dir: Dir::South,
            post: None,
            leaving: false,
            strikes: false,
            home: at,
            hurt: 0,
        });
    }

    /// Everyone who is free comes out of their homes in squads.
    fn gather(&mut self) {
        for squad in self.war.squads.iter_mut().filter(|s| !s.foe) {
            squad.leaving = false;
        }
        let mut free = self.soldiers_free();
        let mut squads: Vec<(usize, i32, Tile)> = Vec::new();
        let levies: Vec<_> = self.levies().collect();
        for (id, troop, count) in levies {
            let Some(&door) = self.doors(&self.buildings[&id]).first() else {
                continue;
            };
            let most = self.rules.adventure.troops[troop].squad;
            let mut count = count.min(free[troop]);
            free[troop] -= count;
            while count > 0 {
                let open = |s: &&mut (usize, i32, Tile)| s.0 == troop && s.1 < most;
                match squads.iter_mut().find(open) {
                    Some(squad) => {
                        let more = count.min(most - squad.1);
                        squad.1 += more;
                        count -= more;
                    }
                    None => squads.push((troop, 0, door)),
                }
            }
        }
        for (troop, count, door) in squads {
            self.squad(false, troop, count, door);
        }
    }

    /// Squads lose whoever is no longer in the homes they came from.
    fn stand_down(&mut self) {
        let mut most = self.at_home();
        let own = self.war.squads.iter_mut().filter(|s| !s.foe);
        for squad in own {
            squad.count = squad.count.min(most[squad.troop]);
            most[squad.troop] -= squad.count;
        }
        self.war.squads.retain(|s| s.count > 0);
        self.war.mustered &= self.war.squads.iter().any(|s| !s.foe);
    }

    fn dismiss(&mut self) {
        for squad in self.war.squads.iter_mut().filter(|s| !s.foe) {
            squad.leaving = true;
        }
    }

    fn land(&mut self, invasion: usize) {
        let rules = self.rules.clone();
        let adventure = &rules.adventure;
        let about = &adventure.invasions[invasion];
        let landings = &adventure.map.landings;
        let Some(at) = find(landings, &about.landing).map(|l| landings[l].at) else {
            return;
        };
        // Side by side, as far as there is room.
        let mut around: Vec<Tile> = square((at.0 - 2, at.1 - 2), 5).collect();
        around.retain(|&t| self.toll(t, false).is_some());
        around.sort_by_key(|&t| (apart(t, at), t));
        let mut places = around.into_iter().chain(std::iter::repeat(at));
        for (troop, mut left) in self.count(&about.forces).into_iter().enumerate() {
            while left > 0 {
                let count = left.min(adventure.troops[troop].squad);
                left -= count;
                let place = places.next().unwrap_or(at);
                self.squad(true, troop, count, place);
            }
        }
        // Whoever was not called up yet comes now.
        self.gather();
        let none = vec![0; adventure.troops.len()];
        self.war.fight = Some(Fight {
            invasion,
            fallen_attackers: none.clone(),
            fallen_defenders: none,
            wrecked: 0,
        });
    }

    /// What it costs to cross this tile. `None` if nobody can.
    fn toll(&self, tile: Tile, breaks: bool) -> Option<u32> {
        match self.cover(tile)? {
            Cover::Road | Cover::Roadblock => Some(STEP),
            Cover::Gate(_) if !breaks => Some(STEP),
            Cover::Gate(_) => Some(BREAK),
            Cover::Building(_) => breaks.then_some(BREAK),
            Cover::Empty => {
                let terrain = self.terrain(tile)?;
                let open = self.rules.adventure.terrain[terrain].buildable;
                open.then_some(STEP)
            }
        }
    }

    /// The first step to the nearest tile that is a goal, or `None` if there is none.
    // ponytail: searched afresh at every tile. Keep the way with the squad if maps
    // or armies grow much larger.
    fn across(&self, from: Tile, breaks: bool, goal: impl Fn(Tile) -> bool) -> Option<Dir> {
        let size = self.size();
        let tile = |at: usize| (at as i32 % size, at as i32 / size);
        let mut best = vec![(u32::MAX, Dir::East); (size * size) as usize];
        let mut open = BinaryHeap::from([Reverse((0, self.index(from)))]);
        best[self.index(from)].0 = 0;
        while let Some(Reverse((cost, at))) = open.pop() {
            let here = tile(at);
            if cost > best[at].0 {
                continue;
            }
            if here != from && goal(here) {
                return Some(best[at].1);
            }
            for dir in Dir::ALL {
                let to = ahead(here, dir);
                let Some(toll) = self.toll(to, breaks).filter(|_| self.climbs(here, to)) else {
                    continue;
                };
                let first = if here == from { dir } else { best[at].1 };
                let next = &mut best[self.index(to)];
                if cost + toll < next.0 {
                    *next = (cost + toll, first);
                    open.push(Reverse((next.0, self.index(to))));
                }
            }
        }
        None
    }

    /// The harm a tower does now.
    fn shot(&self, id: u32, b: &Building) -> i32 {
        let kind = self.kind(b);
        let strength = kind.defence.map_or(0, |d| d.strength);
        match self.staffed(id) {
            false => 0,
            true if kind.jobs == 0 => strength,
            true => strength * b.workers / kind.jobs,
        }
    }

    /// A building an army would wreck, or has to break through.
    fn stands_at(&self, tile: Tile) -> Option<u32> {
        match self.cover(tile)? {
            Cover::Building(id) | Cover::Gate(id) => Some(id),
            _ => None,
        }
    }

    fn is_target(&self, tile: Tile) -> bool {
        let b = self.stands_at(tile).map(|id| &self.buildings[&id]);
        b.is_some_and(|b| self.kind(b).defence.is_none())
    }

    /// Every tick: squads move, strike and fall.
    pub(crate) fn fight(&mut self) {
        if self.war.squads.is_empty() && self.war.fight.is_none() {
            return;
        }
        let rules = self.rules.clone();
        let adventure = &rules.adventure;
        let mut squads = std::mem::take(&mut self.war.squads);
        let mut harm = vec![0i64; squads.len()];
        let mut blows: Vec<(u32, i64)> = Vec::new();
        let places: Vec<(Tile, bool, bool)> = squads
            .iter()
            .map(|s| (s.tile(), s.foe, s.fights()))
            .collect();
        // The nearest one that still fights, and how far away it is.
        let nearest = |from: Tile, foe: bool| {
            let all = places.iter().enumerate();
            let all = all.filter(|(_, (_, side, fights))| *side == foe && *fights);
            all.map(|(i, (at, ..))| (apart(from, *at), i)).min()
        };
        let mut gone = Vec::new();
        for squad in &mut squads {
            let moved = (squad.prev_x, squad.prev_y) != (squad.x, squad.y);
            (squad.prev_x, squad.prev_y) = (squad.x, squad.y);
            squad.strikes = false;
            let here = squad.tile();
            let troop = &adventure.troops[squad.troop];
            let strength = i64::from(troop.strength) * i64::from(squad.count);
            if centre(here) == (squad.x, squad.y) {
                if squad.fights()
                    && let Some((_, i)) = nearest(here, !squad.foe).filter(|n| n.0 <= troop.reach)
                {
                    harm[i] += strength;
                    squad.strikes = true;
                    continue;
                }
                // Whoever found nothing to do looks again now and then.
                let looks = moved || (self.tick + u64::from(squad.id)).is_multiple_of(5);
                let breaks = squad.foe && !squad.leaving;
                let to = match (squad.leaving, squad.foe, squad.post) {
                    (true, ..) if here == squad.home => {
                        gone.push(squad.id);
                        continue;
                    }
                    (true, ..) => Some(squad.home),
                    (false, true, _) => None,
                    (false, false, post) => {
                        let foe = nearest(post.unwrap_or(here), true);
                        let near = foe.filter(|f| post.is_none() || f.0 <= GUARDS);
                        let to = near.map(|(_, i)| places[i].0).or(post);
                        match to.filter(|&to| to != here) {
                            Some(to) => Some(to),
                            None => continue,
                        }
                    }
                };
                // Next to what it is breaking, it need not search again.
                let facing = ahead(here, squad.dir);
                let busy = |id: u32| self.war.damage.contains_key(&id);
                let at_it = breaks && self.stands_at(facing).is_some_and(busy);
                let dir = match (at_it, to) {
                    (true, _) => Some(squad.dir),
                    _ if !looks => continue,
                    (false, Some(to)) => self.across(here, false, |t| t == to),
                    (false, None) => self.across(here, true, |t| self.is_target(t)),
                };
                let Some(dir) = dir else {
                    match (squad.leaving, squad.foe) {
                        (true, _) => gone.push(squad.id),
                        // There is nothing for it here.
                        (false, true) => squad.leaving = true,
                        (false, false) => {}
                    }
                    continue;
                };
                squad.dir = dir;
                if breaks && let Some(id) = self.stands_at(ahead(here, dir)) {
                    blows.push((id, strength));
                    squad.strikes = true;
                    continue;
                }
            }
            let (dx, dy) = squad.dir.delta();
            let speed = rules.speeds[rules.troops[squad.troop]];
            squad.x += dx * speed;
            squad.y += dy * speed;
        }
        for (&id, b) in &self.buildings {
            let Some(defence) = self.kind(b).defence.filter(|d| d.strength > 0) else {
                continue;
            };
            let from = (b.x + self.kind(b).size / 2, b.y + self.kind(b).size / 2);
            let found = nearest(from, true).filter(|n| n.0 <= defence.reach);
            if let Some((_, i)) = found {
                harm[i] += i64::from(self.shot(id, b));
            }
        }
        for (squad, harm) in squads.iter_mut().zip(harm) {
            let one = i64::from(adventure.troops[squad.troop].toughness) * BEARS;
            squad.hurt += harm;
            let fell = (squad.hurt / one).min(i64::from(squad.count)) as i32;
            squad.hurt -= i64::from(fell) * one;
            squad.count -= fell;
            if let Some(fight) = &mut self.war.fight {
                let fallen = match squad.foe {
                    true => &mut fight.fallen_attackers,
                    false => &mut fight.fallen_defenders,
                };
                fallen[squad.troop] += fell;
            }
        }
        squads.retain(|s| s.count > 0 && !gone.contains(&s.id));
        self.war.squads = squads;
        for (id, harm) in blows {
            let Some(b) = self.buildings.get(&id) else {
                continue;
            };
            let (whole, target) = (self.bears(b), self.kind(b).defence.is_none());
            let damage = self.war.damage.entry(id).or_default();
            *damage += harm;
            if *damage >= whole {
                self.destroy(id);
                if let Some(fight) = self.war.fight.as_mut().filter(|_| target) {
                    fight.wrecked += 1;
                }
            }
        }
        self.settle_fight();
    }

    /// Whether the battle on the map is over.
    fn settle_fight(&mut self) {
        let Some(fight) = &self.war.fight else { return };
        let rules = self.rules.clone();
        let rout = rules.adventure.war.as_ref().map_or(100, |w| w.rout);
        let foes = self.war.squads.iter().filter(|s| s.foe && s.fights());
        let foes = foes.map(|s| i64::from(s.count)).sum();
        let enough = fight.wrecked >= rules.adventure.invasions[fight.invasion].wrecks;
        if !enough && !battle::is_routed(&fight.fallen_attackers, foes, rout) {
            return;
        }
        let Some(fight) = self.war.fight.take() else {
            return;
        };
        for squad in self.war.squads.iter_mut().filter(|s| s.foe) {
            squad.leaving = true;
        }
        self.war.damage.clear();
        let report = Report {
            held: !enough,
            fallen_attackers: fight.fallen_attackers,
            fallen_defenders: fight.fallen_defenders,
            wrecked: Vec::new(),
        };
        self.conclude(fight.invasion, &report);
        if !self.war.mustered {
            self.dismiss();
        }
    }

    pub(crate) fn wreck_some(&mut self, count: i32) {
        for _ in 0..count {
            let all = self.targets();
            if all.is_empty() {
                return;
            }
            let one = self.rng.below(all.len() as u32) as usize;
            self.destroy(all[one]);
        }
    }
}

#[cfg(test)]
#[path = "war_tests.rs"]
mod tests;
