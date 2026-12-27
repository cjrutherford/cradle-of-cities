//! Beyond bread and roads: building sites, gods, heroes, and other cities. What
//! they are comes from the adventure. This keeps how things stand with them, and
//! does what the player asks of them.

use crate::rules::{GoodId, KindId};
use crate::town::{Building, Job, Refusal, Tile, Town};
use content::{Adventure, Goal, Offering, find};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};

/// What gods and cities think of the town.
const MOST: i32 = 100;

/// Positions in the adventure's lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Errand {
    Offer {
        god: usize,
    },
    Pray {
        god: usize,
        prayer: usize,
    },
    Summon {
        hero: usize,
    },
    /// Opens the trade route, or founds the colony.
    Join {
        city: usize,
    },
    Gift {
        city: usize,
    },
    /// Whether to deal in this good. `sells` says that the city sells it.
    Deal {
        city: usize,
        sells: bool,
        deal: usize,
        on: bool,
    },
    /// Calls everyone who can fight to arms, or sends them home.
    Muster {
        on: bool,
    },
    /// Where a squad is to stand. `None` lets it go after the enemy.
    Post {
        squad: u32,
        to: Option<Tile>,
    },
    /// Sends this share of all soldiers, in percent, against a city.
    March {
        city: usize,
        share: i32,
    },
    /// Pays an invasion that is on its way to turn back.
    Tribute {
        invasion: usize,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Ties {
    pub standing: i32,
    /// When its trader comes next. `None` until the route is open.
    pub visit: Option<u64>,
    /// By position in what it buys and sells: whether the town wants that.
    pub buys: Vec<bool>,
    pub sells: Vec<bool>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct World {
    /// By building that is not finished: what it still needs, by good.
    pub sites: BTreeMap<u32, Vec<i32>>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    // Worker-days for crewed sites, elapsed work days for legacy sites.
    pub work_days: BTreeMap<u32, i32>,
    /// Only partners measured by delivery objectives.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub shipments: BTreeMap<usize, i32>,
    /// Net trade by partner in this chapter, only for measured routes.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub surplus: BTreeMap<usize, i32>,
    /// Only goods measured by production objectives. Gifts and imports never count.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub produced: BTreeMap<GoodId, i32>,
    /// By god.
    pub favour: Vec<i32>,
    /// By hero: the hall it has come to.
    pub halls: Vec<Option<u32>>,
    /// By monster: how often one was beaten.
    pub beaten: Vec<i32>,
    pub cities: Vec<Ties>,
}

impl Hash for World {
    /// Nothing at all in an adventure without any of this, so that the checksum
    /// of such a town stays what it was before there were any.
    fn hash<H: Hasher>(&self, state: &mut H) {
        if *self != Self::default() {
            self.sites.hash(state);
            if !self.work_days.is_empty() {
                self.work_days.hash(state);
            }
            if !self.produced.is_empty() {
                self.produced.hash(state);
            }
            if !self.shipments.is_empty() {
                self.shipments.hash(state);
            }
            if !self.surplus.is_empty() {
                self.surplus.hash(state);
            }
            self.favour.hash(state);
            self.halls.hash(state);
            self.beaten.hash(state);
            self.cities.hash(state);
        }
    }
}

impl World {
    pub(crate) fn new(adventure: &Adventure) -> Self {
        let ties = |city: &content::City| Ties {
            standing: city.standing,
            visit: None,
            buys: vec![false; city.buys.len()],
            // Nobody says no to what is free.
            sells: city.sells.iter().map(|d| d.price == 0).collect(),
        };
        let chapters = adventure.chapters.iter().flat_map(|c| {
            c.goals
                .iter()
                .chain(&c.mastery)
                .chain(c.hints.iter().map(|h| &h.until))
        });
        let triggers = adventure.events.iter().filter_map(|e| match &e.when {
            content::When::Reached { goal } => Some(goal),
            _ => None,
        });
        let goals = adventure
            .goals
            .iter()
            .chain(chapters)
            .chain(triggers)
            .chain(adventure.heroes.iter().flat_map(|h| &h.needs))
            .chain(
                adventure
                    .cities
                    .iter()
                    .filter_map(|c| c.founding.as_ref())
                    .flat_map(|f| &f.needs),
            )
            .chain(adventure.hints.iter().map(|h| &h.until));
        let shipments = goals
            .clone()
            .filter_map(|goal| match goal {
                Goal::Shipments { city, .. } => Some((find(&adventure.cities, city)?, 0)),
                _ => None,
            })
            .collect();
        let surplus = goals
            .clone()
            .filter_map(|goal| match goal {
                Goal::TradeSurplus { city, .. } => Some((find(&adventure.cities, city)?, 0)),
                _ => None,
            })
            .collect();
        let produced = goals
            .filter_map(|goal| match goal {
                Goal::Produced { good, .. } => Some((find(&adventure.goods, good)?, 0)),
                _ => None,
            })
            .collect();
        Self {
            shipments,
            surplus,
            produced,
            sites: BTreeMap::new(),
            work_days: BTreeMap::new(),
            favour: adventure.gods.iter().map(|g| g.favour).collect(),
            halls: vec![None; adventure.heroes.len()],
            beaten: vec![0; adventure.monsters.len()],
            cities: adventure.cities.iter().map(ties).collect(),
        }
    }

    /// Whether it fits the adventure and the buildings in the town.
    pub(crate) fn is_sound(&self, adventure: &Adventure, stands: impl Fn(u32) -> bool) -> bool {
        let goods = adventure.goods.len();
        let ties = |(ties, city): (&Ties, &content::City)| {
            ties.buys.len() == city.buys.len() && ties.sells.len() == city.sells.len()
        };
        self.favour.len() == adventure.gods.len()
            && self.halls.len() == adventure.heroes.len()
            && self.beaten.len() == adventure.monsters.len()
            && self.cities.len() == adventure.cities.len()
            && self.cities.iter().zip(&adventure.cities).all(ties)
            && self
                .shipments
                .iter()
                .all(|(&city, &count)| city < self.cities.len() && count >= 0)
            && self.surplus.keys().all(|&city| city < self.cities.len())
            && self.produced.iter().all(|(&g, &n)| g < goods && n >= 0)
            && self
                .work_days
                .iter()
                .all(|(id, days)| self.sites.contains_key(id) && *days > 0)
            && self.sites.iter().all(|(&id, missing)| {
                stands(id) && missing.len() == goods && missing.iter().all(|&m| m >= 0)
            })
    }
}

impl Town {
    // ---- How things stand ----

    /// What a building site still needs, by good. `None` if it is finished.
    pub fn site(&self, id: u32) -> Option<&[i32]> {
        self.world.sites.get(&id).map(Vec::as_slice)
    }

    /// Work completed and total work required at a phased building site.
    pub fn construction(&self, id: u32) -> Option<(i32, i32)> {
        self.site(id)?;
        let kind = self.building(id)?.kind;
        let days = self.rules.adventure.buildings[kind].site.as_ref()?.days;
        let crew = self.positions(id, self.building(id)?).max(1);
        (days > 0).then(|| {
            (
                self.world.work_days.get(&id).copied().unwrap_or(0) / crew,
                days,
            )
        })
    }

    // Each third of the supplied materials releases one phase of work.
    // Carts may stock the next phase while the masons are still working.
    pub(crate) fn advance_site(&mut self, id: u32) {
        let Some((_, days)) = self.construction(id) else {
            return;
        };
        let b = &self.buildings[&id];
        let crew = self.positions(id, b);
        let pace = if crew == 0 { 1 } else { b.workers.min(crew) };
        let done = self.world.work_days.get(&id).copied().unwrap_or(0);
        let days = days * crew.max(1);
        let total: i32 = self.kind(b).site.as_ref().unwrap().goods.iter().sum();
        let missing: i32 = self.world.sites[&id].iter().sum();
        let unlocked = (total - missing) * 3 / total;
        if pace <= 0
            || done * 3 >= days * unlocked
            || self.doors(b).is_empty()
            || self.struck(id).is_some()
        {
            return;
        }
        let next = (done + pace).min((days * unlocked + 2) / 3);
        if next >= days && missing == 0 {
            self.buildings.get_mut(&id).unwrap().workers = 0;
            self.world.sites.remove(&id);
            self.world.work_days.remove(&id);
        } else if next < days {
            self.world.work_days.insert(id, next);
        }
    }

    pub fn is_built(&self, id: u32) -> bool {
        !self.world.sites.contains_key(&id)
    }

    /// Whether one of these is finished, staffed and on a road.
    pub fn has_working(&self, kind: KindId) -> bool {
        let works = |(&id, b): (&u32, &Building)| {
            b.kind == kind && self.staffed(id) && (self.connected(b) || !self.kind(b).needs_road())
        };
        self.buildings.iter().any(works)
    }

    /// From 0 to 100.
    pub fn favour(&self, god: usize) -> i32 {
        self.world.favour[god]
    }

    /// Whether it has come, and its hall still stands.
    pub fn has_hero(&self, hero: usize) -> bool {
        let hall = self.world.halls[hero];
        hall.is_some_and(|id| self.buildings.contains_key(&id))
    }

    /// How many of these have been beaten.
    pub fn beaten(&self, monster: usize) -> i32 {
        self.world.beaten[monster]
    }

    /// Those in the town now, by position in the adventure's monsters.
    pub fn monsters(&self) -> impl Iterator<Item = usize> {
        self.walkers.iter().filter_map(|w| match w.job {
            Job::Monster { monster, .. } => Some(monster),
            _ => None,
        })
    }

    /// What the city thinks of the town, from 0 to 100.
    pub fn standing(&self, city: usize) -> i32 {
        self.world.cities[city].standing
    }

    /// Whether the trade route is open, or the colony founded.
    pub fn has_joined(&self, city: usize) -> bool {
        self.world.cities[city].visit.is_some()
    }

    /// Until its trader sets out again. `None` until the route is open.
    pub fn days_to_visit(&self, city: usize) -> Option<u64> {
        let visit = self.world.cities[city].visit?;
        let ticks = visit.saturating_sub(self.tick);
        Some(ticks.div_ceil(content::TICKS_PER_DAY as u64))
    }

    /// The buildings that traders come to.
    pub fn kinds_that_trade(&self) -> impl Iterator<Item = KindId> {
        let kinds = self.rules.kinds.iter().enumerate();
        kinds.filter(|(_, k)| k.trades).map(|(id, _)| id)
    }

    /// Whether the town deals in this with the city.
    pub fn deals_in(&self, city: usize, sells: bool, deal: usize) -> bool {
        let ties = &self.world.cities[city];
        let deals = if sells { &ties.sells } else { &ties.buys };
        deals.get(deal).copied().unwrap_or(false)
    }

    /// Whether some city is to buy this from the town.
    pub(crate) fn is_sold(&self, good: GoodId) -> bool {
        let adventure = &self.rules.adventure;
        let id = &adventure.goods[good].id;
        let buys = |(i, city): (usize, &content::City)| {
            let mut deals = city.buys.iter().enumerate();
            self.has_joined(i) && deals.any(|(at, d)| d.good == *id && self.deals_in(i, false, at))
        };
        adventure.cities.iter().enumerate().any(buys)
    }

    /// For each of these: how much there is, and how much it takes.
    pub fn measure(&self, goals: &[Goal]) -> Vec<(i32, i32)> {
        goals.iter().map(|g| self.progress(g)).collect()
    }

    fn all_met(&self, goals: &[Goal]) -> bool {
        self.measure(goals).iter().all(|(have, want)| have >= want)
    }

    // ---- What changes it ----

    pub(crate) fn please(&mut self, god: usize, change: i32) {
        let favour = &mut self.world.favour[god];
        *favour = favour.saturating_add(change).clamp(0, MOST);
    }

    pub(crate) fn befriend(&mut self, city: usize, change: i32) {
        let standing = &mut self.world.cities[city].standing;
        *standing = standing.saturating_add(change).clamp(0, MOST);
    }

    /// Gods grow tired of the town, and glad of their sanctuaries.
    pub(crate) fn pass_month(&mut self) {
        if !self.tick.is_multiple_of(self.rules.month as u64) {
            return;
        }
        let rules = self.rules.clone();
        for (i, god) in rules.adventure.gods.iter().enumerate() {
            let worship = match self.works(&god.sanctuary).is_ok() {
                true => god.worship,
                false => 0,
            };
            self.please(i, god.monthly + worship);
        }
        self.take_tribute();
        self.feel();
    }

    pub(crate) fn build_with(&mut self, id: u32, good: GoodId, load: i32) {
        let phased = self.construction(id).is_some();
        if let Some(missing) = self.world.sites.get_mut(&id) {
            missing[good] = (missing[good] - load).max(0);
            self.totals[good].used += i64::from(load);
            if !phased && missing.iter().all(|&m| m == 0) {
                self.world.sites.remove(&id);
            }
        }
    }

    // ---- What the player asks for ----

    fn works(&self, building: &str) -> Result<(), Refusal> {
        let kind = find(&self.rules.adventure.buildings, building);
        let kind = kind.ok_or(Refusal::NothingThere)?;
        match self.has_working(kind) {
            true => Ok(()),
            false => Err(Refusal::NeedsWorking(kind)),
        }
    }

    /// Whether the stores have all this.
    fn have(&self, amounts: &[(&str, i32)]) -> Result<(), Refusal> {
        let goods = &self.rules.adventure.goods;
        let mut taken = vec![0; goods.len()];
        for &(good, amount) in amounts {
            taken[find(goods, good).ok_or(Refusal::NothingThere)?] -= i64::from(amount);
        }
        self.can_spare(&taken)
    }

    fn give(&mut self, good: &str, amount: i32) {
        if let Some(good) = find(&self.rules.adventure.goods, good) {
            self.goods_change(good, -amount);
        }
    }

    fn check_offering(&self, offering: Option<&Offering>, now: i32) -> Result<(), Refusal> {
        let offering = offering.ok_or(Refusal::NothingThere)?;
        if now >= MOST {
            return Err(Refusal::Already);
        }
        self.have(&[(&offering.good, offering.amount)])
    }

    pub(crate) fn check_errand(&self, errand: &Errand) -> Result<i32, Refusal> {
        let adventure = &self.rules.adventure;
        let none = Refusal::NothingThere;
        match *errand {
            Errand::Offer { god } => {
                let about = adventure.gods.get(god).ok_or(none)?;
                self.works(&about.sanctuary)?;
                self.check_offering(about.offering.as_ref(), self.favour(god))?;
            }
            Errand::Pray { god, prayer } => {
                let about = adventure.gods.get(god).ok_or(none)?;
                let prayer = about.prayers.get(prayer).ok_or(none)?;
                self.works(&about.sanctuary)?;
                if self.favour(god) < prayer.favour {
                    return Err(Refusal::OutOfFavour);
                }
                self.can_give(&prayer.effects)?;
            }
            Errand::Summon { hero } => {
                let about = adventure.heroes.get(hero).ok_or(none)?;
                if self.has_hero(hero) {
                    return Err(Refusal::Already);
                }
                self.works(&about.hall)?;
                if !self.all_met(&about.needs) {
                    return Err(Refusal::NotReady);
                }
            }
            Errand::Join { city } => {
                let about = adventure.cities.get(city).ok_or(none)?;
                if self.has_joined(city) {
                    return Err(Refusal::Already);
                }
                if self.standing(city) < about.trades_from {
                    return Err(Refusal::OutOfFavour);
                }
                if let Some(founding) = &about.founding {
                    if !self.all_met(&founding.needs) {
                        return Err(Refusal::NotReady);
                    }
                    let goods = founding.goods.iter().map(|g| (g.good.as_str(), g.amount));
                    self.have(&goods.collect::<Vec<_>>())?;
                }
                return Ok(about.cost);
            }
            Errand::Gift { city } => {
                let about = adventure.cities.get(city).ok_or(none)?;
                if about.founding.is_some() && !self.has_joined(city) {
                    return Err(none);
                }
                self.check_offering(about.gift.as_ref(), self.standing(city))?;
            }
            Errand::Deal {
                city, sells, deal, ..
            } => {
                let about = adventure.cities.get(city).ok_or(none)?;
                let deals = if sells { &about.sells } else { &about.buys };
                deals.get(deal).ok_or(none)?;
            }
            Errand::Muster { on } => self.check_muster(on)?,
            Errand::Post { squad, to } => self.check_post(squad, to)?,
            Errand::March { city, share } => self.check_march(city, share)?,
            Errand::Tribute { invasion } => return self.check_tribute(invasion),
        }
        Ok(0)
    }

    /// Only after `check_errand`. What it costs has been paid.
    pub(crate) fn run_errand(&mut self, errand: &Errand) {
        let rules = self.rules.clone();
        let adventure = &rules.adventure;
        match *errand {
            Errand::Offer { god } => {
                if let Some(offering) = &adventure.gods[god].offering {
                    self.give(&offering.good, offering.amount);
                    self.please(god, offering.favour);
                }
            }
            Errand::Pray { god, prayer } => {
                let prayer = &adventure.gods[god].prayers[prayer];
                self.please(god, -prayer.favour);
                self.affect(&prayer.effects);
            }
            Errand::Summon { hero } => self.welcome_hero(hero),
            Errand::Join { city } => {
                if let Some(founding) = &adventure.cities[city].founding {
                    for part in &founding.goods {
                        self.give(&part.good, part.amount);
                    }
                }
                let month = rules.month as u64;
                self.world.cities[city].visit = Some(self.tick + month);
            }
            Errand::Gift { city } => {
                if let Some(gift) = &adventure.cities[city].gift {
                    self.give(&gift.good, gift.amount);
                    self.befriend(city, gift.favour);
                }
            }
            Errand::Deal {
                city,
                sells,
                deal,
                on,
            } => {
                let ties = &mut self.world.cities[city];
                let deals = if sells {
                    &mut ties.sells
                } else {
                    &mut ties.buys
                };
                deals[deal] = on;
            }
            Errand::Muster { on } => self.muster(on),
            Errand::Post { squad, to } => self.post(squad, to),
            Errand::March { city, share } => self.march(city, share),
            Errand::Tribute { invasion } => self.buy_off(invasion),
        }
    }
}

#[cfg(test)]
#[path = "world_tests.rs"]
mod tests;
