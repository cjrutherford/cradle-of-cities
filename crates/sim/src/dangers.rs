//! Hazards such as fire, what people think of the town, and ways to lose.

use crate::events::News;
use crate::town::{Building, Cover, Job, Outcome, Tile, Town, Walker, square};
use content::{Adventure, Feeling, Peril, find};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// How near a building has to be for a hazard to spread to it.
const CLOSE: i32 = 2;

/// Of one hazard, in one building.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
struct Threat {
    /// Out of 100 for every day of a month.
    built_up: i32,
    /// When someone who keeps it away last passed.
    kept: Option<u64>,
    /// Days until the building is lost, once it has been struck.
    struck: Option<i32>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Dangers {
    mood: i32,
    /// Buildings lost to hazards, in this month and in all.
    lost_lately: i32,
    lost: i32,
    /// By building, and then by hazard.
    threats: BTreeMap<u32, BTreeMap<usize, Threat>>,
    /// By way to lose: for how many days it has gone on.
    nearing: Vec<i32>,
    /// The most people there have ever been.
    most_people: i32,
    /// Which way to lose came true.
    ruin: Option<usize>,
}

impl Dangers {
    pub(crate) fn new(adventure: &Adventure) -> Self {
        Self {
            mood: adventure.mood.as_ref().map_or(0, |m| m.start),
            nearing: vec![0; adventure.ruins.len()],
            ..Self::default()
        }
    }

    pub(crate) fn forget(&mut self, building: u32) {
        self.threats.remove(&building);
    }

    /// Whether everything in it exists.
    pub(crate) fn is_sound(&self, adventure: &Adventure, stands: impl Fn(u32) -> bool) -> bool {
        let hazards = adventure.hazards.len();
        let known = |(&id, by): (&u32, &BTreeMap<usize, Threat>)| {
            stands(id) && by.keys().all(|&hazard| hazard < hazards)
        };
        (0..=100).contains(&self.mood)
            && self.nearing.len() == adventure.ruins.len()
            && self.ruin.is_none_or(|r| r < adventure.ruins.len())
            && self.threats.iter().all(known)
    }
}

impl Town {
    /// What people think of the town, if this adventure minds.
    pub fn mood(&self) -> Option<i32> {
        self.rules
            .adventure
            .mood
            .as_ref()
            .map(|_| self.dangers.mood)
    }

    pub(crate) fn cheer(&mut self, change: i32) {
        if self.rules.adventure.mood.is_some() {
            self.dangers.mood = self.dangers.mood.saturating_add(change).clamp(0, 100);
        }
    }

    /// Whether people still want to move here.
    pub fn draws_settlers(&self) -> bool {
        let mood = self.rules.adventure.mood.as_ref();
        mood.is_none_or(|m| self.dangers.mood >= m.settlers_from)
    }

    /// Positions in the mood's causes, of those that are so now.
    pub fn feelings(&self) -> Vec<usize> {
        let causes = self.rules.adventure.mood.iter().flat_map(|m| &m.causes);
        let so = |(i, cause): (usize, &content::Cause)| self.feels(&cause.when).then_some(i);
        causes.enumerate().filter_map(so).collect()
    }

    fn feels(&self, feeling: &Feeling) -> bool {
        let over = |some: i32, all: i32, above: i32| {
            i64::from(some) * 100 > i64::from(all) * i64::from(above)
        };
        match *feeling {
            Feeling::Always => true,
            Feeling::Idle { above } => {
                let (able, jobs) = self.labour();
                over(able - jobs, able, above)
            }
            Feeling::Poor { below } => self.money < below,
            Feeling::Wanting { above } => {
                let homes = self.buildings.values().filter(|b| b.people > 0).count();
                let wanting = self.homes_about_to_shrink().count();
                over(wanting as i32, homes as i32, above)
            }
            Feeling::Struck => self.dangers.lost_lately > 0,
        }
    }

    /// The active hazard and days left to intervene.
    pub fn struck(&self, id: u32) -> Option<(usize, i32)> {
        let threats = self.dangers.threats.get(&id)?;
        let struck = |(&hazard, t): (&usize, &Threat)| t.struck.map(|days| (hazard, days));
        threats.iter().find_map(struck)
    }

    /// The hazards this building is at risk of, and how far each has built up, out
    /// of 100. `true` if someone keeps it away.
    pub fn risks(&self, id: u32) -> Vec<(usize, i32, bool)> {
        let Some(b) = self.buildings.get(&id) else {
            return Vec::new();
        };
        let threats = self.dangers.threats.get(&id);
        let one = |&(hazard, _): &(usize, i32)| {
            let threat = threats.and_then(|t| t.get(&hazard).copied());
            let threat = threat.unwrap_or_default();
            let full = self.rules.adventure.rules.days_per_month;
            let kept = self.keeps_away(hazard, threat);
            (hazard, (threat.built_up / full).min(100), kept)
        };
        self.kind(b).risks.iter().map(one).collect()
    }

    /// Buildings that hazards have destroyed.
    pub fn lost_buildings(&self) -> i32 {
        self.dangers.lost
    }

    /// Ways to lose that are going on, and in how many days it is too late.
    pub fn perils(&self) -> Vec<(usize, i32)> {
        if self.outcome() != Outcome::Open {
            return Vec::new();
        }
        let ruins = self.rules.adventure.ruins.iter().enumerate();
        let near = |(i, ruin): (usize, &content::Ruin)| {
            let days = ruin.months * self.rules.adventure.rules.days_per_month;
            self.is_perilous(&ruin.when)
                .then(|| (i, (days - self.dangers.nearing[i]).max(0)))
        };
        ruins.filter_map(near).collect()
    }

    /// The one that ended the town.
    pub fn ruin(&self) -> Option<&content::Ruin> {
        if self.outcome() != Outcome::Lost {
            return None;
        }
        self.rules.adventure.ruins.get(self.dangers.ruin?)
    }

    fn is_perilous(&self, peril: &Peril) -> bool {
        match *peril {
            Peril::Money { below } => self.money < below,
            Peril::People { below } => self.dangers.most_people >= below && self.people() < below,
            Peril::Mood { below } => self.mood().is_some_and(|mood| mood < below),
        }
    }

    fn keeps_away(&self, hazard: usize, threat: Threat) -> bool {
        let lasts = self.rules.hazards[hazard]
            .service
            .map(|s| self.rules.service_ticks[s]);
        let kept = lasts.zip(threat.kept);
        kept.is_some_and(|(lasts, kept)| self.tick - kept <= lasts)
    }

    /// Someone who gives this service passes these buildings.
    pub(crate) fn guard(&mut self, here: Tile, service: usize) {
        let tick = self.tick;
        for id in self.near(here, |kind| !kind.risks.is_empty()) {
            self.tend(id, service, tick);
        }
    }

    fn tend(&mut self, id: u32, service: usize, tick: u64) {
        let Some(b) = self.buildings.get(&id) else {
            return;
        };
        let rules = self.rules.clone();
        let against = |hazard: &usize| rules.hazards[*hazard].service == Some(service);
        let own = rules.kinds[b.kind].risks.iter().map(|&(hazard, _)| hazard);
        let threats = self.dangers.threats.entry(id).or_default();
        for hazard in own.filter(against) {
            threats.entry(hazard).or_default();
        }
        for (_, threat) in threats.iter_mut().filter(|(hazard, _)| against(hazard)) {
            *threat = Threat {
                built_up: 0,
                kept: Some(tick),
                struck: None,
            };
        }
        if threats.is_empty() {
            self.dangers.threats.remove(&id);
        }
    }

    /// Someone with this service has reached the building they were sent to.
    pub(crate) fn rescue(&mut self, id: u32, service: usize) {
        self.tend(id, service, self.tick);
    }

    /// Once a day: hazards build up, strike, spread and destroy.
    pub(crate) fn threaten(&mut self) {
        let rules = self.rules.clone();
        if rules.hazards.is_empty() {
            return;
        }
        let full = 100 * rules.adventure.rules.days_per_month;
        let ids: Vec<u32> = self.buildings.keys().copied().collect();
        let mut spreads: Vec<(u32, usize)> = Vec::new();
        let mut strikes: Vec<(u32, usize)> = Vec::new();
        for id in ids {
            if !self.is_built(id) {
                continue;
            }
            if let Some((hazard, days)) = self.struck(id) {
                if days <= 1 {
                    if rules.adventure.hazards[hazard].kind == content::HazardKind::Illness {
                        self.threat(id, hazard).struck = None;
                        self.displace(id, 25);
                    } else {
                        self.destroy(id);
                    }
                } else {
                    self.threat(id, hazard).struck = Some(days - 1);
                    if self.rng.below(100) < rules.hazards[hazard].spreads as u32 {
                        spreads.push((id, hazard));
                    }
                }
                continue;
            }
            for &(hazard, percent) in &rules.kinds[self.buildings[&id].kind].risks {
                if rules.adventure.hazards[hazard].kind == content::HazardKind::Illness
                    && self.buildings[&id].people == 0
                {
                    continue;
                }
                let threat = *self.threat(id, hazard);
                if self.keeps_away(hazard, threat) {
                    continue;
                }
                // As much as this on average, or all that was built at once
                // would be struck at once.
                let more = self.rng.below(2 * percent as u32 + 1) as i32;
                let threat = self.threat(id, hazard);
                threat.built_up = threat.built_up.saturating_add(more);
                if threat.built_up >= full {
                    strikes.push((id, hazard));
                    break;
                }
            }
        }
        for (from, hazard) in spreads {
            let near = self.neighbours(from, hazard);
            if !near.is_empty() {
                let one = self.rng.below(near.len() as u32) as usize;
                strikes.push((near[one], hazard));
            }
        }
        for (id, hazard) in strikes {
            self.strike(id, hazard);
        }
    }

    fn threat(&mut self, id: u32, hazard: usize) -> &mut Threat {
        let threats = self.dangers.threats.entry(id).or_default();
        threats.entry(hazard).or_default()
    }

    /// Close enough for this hazard to spread to, and at risk of it.
    fn neighbours(&self, from: u32, hazard: usize) -> Vec<u32> {
        let Some(b) = self.buildings.get(&from) else {
            return Vec::new();
        };
        let around = square((b.x - CLOSE, b.y - CLOSE), self.kind(b).size + 2 * CLOSE);
        let mut found: Vec<u32> = around
            .filter_map(|tile| match self.cover(tile) {
                Some(Cover::Building(id)) => Some(id),
                _ => None,
            })
            .collect();
        found.sort_unstable();
        found.dedup();
        found.retain(|&id| {
            id != from
                && self.can_strike(id, hazard)
                && !self
                    .dangers
                    .threats
                    .get(&id)
                    .and_then(|ts| ts.get(&hazard))
                    .is_some_and(|t| self.keeps_away(hazard, *t))
        });
        found
    }

    fn can_strike(&self, id: u32, hazard: usize) -> bool {
        let at_risk = |b: &Building| self.kind(b).risks.iter().any(|&(h, _)| h == hazard);
        self.is_built(id)
            && (self.rules.adventure.hazards[hazard].kind != content::HazardKind::Illness
                || self.buildings[&id].people > 0)
            && self.struck(id).is_none()
            && self.buildings.get(&id).is_some_and(at_risk)
    }

    fn strike(&mut self, id: u32, hazard: usize) {
        if !self.can_strike(id, hazard) {
            return;
        }
        let days = self.rules.adventure.hazards[hazard].days;
        let threat = self.threat(id, hazard);
        threat.struck = Some(days);
        threat.built_up = 0;
        // The first is news. The player can see where it goes from there.
        let same = |id: &&u32| self.struck(**id).is_some_and(|(h, _)| h == hazard);
        if self.dangers.threats.keys().filter(same).count() == 1 {
            let kind = self.buildings[&id].kind;
            self.happenings.tell(News::Hazard { hazard, kind });
        }
    }

    /// At random, for an event.
    pub(crate) fn strike_some(&mut self, hazard: &str, count: i32) {
        let Some(hazard) = find(&self.rules.adventure.hazards, hazard) else {
            return;
        };
        for _ in 0..count {
            let all = self.buildings.keys().copied();
            let all: Vec<u32> = all.filter(|&id| self.can_strike(id, hazard)).collect();
            if all.is_empty() {
                return;
            }
            let one = self.rng.below(all.len() as u32) as usize;
            self.strike(all[one], hazard);
        }
    }

    /// Whoever lived there has to find another home, or leave.
    pub(crate) fn destroy(&mut self, id: u32) {
        let Some(b) = self.buildings.get(&id) else {
            return;
        };
        let (at, mut people, door) = ((b.x, b.y), b.people, self.doors(b).first().copied());
        self.remove(at);
        self.dangers.lost_lately += 1;
        self.dangers.lost += 1;
        while let Some(door) = door.filter(|_| people > 0) {
            people -= self.send_away(door, people);
        }
    }

    /// Part of the people in every home.
    pub(crate) fn drive_out(&mut self, percent: i32) {
        let homes = self.buildings.iter().filter(|(_, b)| b.people > 0);
        let homes: Vec<u32> = homes.map(|(&id, _)| id).collect();
        for id in homes {
            self.displace(id, percent);
        }
    }

    fn displace(&mut self, id: u32, percent: i32) {
        let people = self.buildings[&id].people;
        let mut going = (people * percent + 99) / 100;
        self.buildings.get_mut(&id).unwrap().people -= going;
        let Some(&door) = self.doors(&self.buildings[&id]).first() else {
            return;
        };
        while going > 0 {
            let people = going.min(self.rules.adventure.rules.settlers_at_once);
            going -= people;
            self.send(door, self.rules.settler, Job::Leave { people });
        }
    }

    /// Everyone who guards against a hazard hurries to where it has struck, one
    /// from each building at a time.
    pub(crate) fn send_rescue(&mut self, home: u32) {
        let rules = self.rules.clone();
        let b = &self.buildings[&home];
        let (Some(round), Some(&door)) = (&rules.kinds[b.kind].round, self.doors(b).first()) else {
            return;
        };
        let out = |w: &Walker| matches!(w.job, Job::Rescue { home: h, .. } if h == home);
        if self.dangers.threats.is_empty() || self.walkers.iter().any(out) {
            return;
        }
        let mut struck: Vec<(u32, usize)> = Vec::new();
        for &id in self.dangers.threats.keys() {
            let Some((hazard, _)) = self.struck(id) else {
                continue;
            };
            let on_the_way =
                |w: &Walker| matches!(w.job, Job::Rescue { to: Some(t), .. } if t == id);
            if let Some(service) = rules.hazards[hazard].service
                && round.services.contains(&service)
                && !self.walkers.iter().any(on_the_way)
            {
                struck.push((id, service));
            }
        }
        let ids: Vec<u32> = struck.iter().map(|&(id, _)| id).collect();
        let Some(to) = self.nearest(door, &ids) else {
            return;
        };
        let service = struck.iter().find(|&&(id, _)| id == to);
        if let Some(&(_, service)) = service {
            let job = Job::Rescue {
                home,
                to: Some(to),
                service,
            };
            self.send(door, round.walker, job);
        }
    }

    /// Once a month.
    pub(crate) fn feel(&mut self) {
        let rules = self.rules.clone();
        if let Some(mood) = &rules.adventure.mood {
            let change = self.feelings().into_iter().map(|i| mood.causes[i].change);
            let change: i32 = change.sum();
            self.cheer(change);
        }
        self.dangers.lost_lately = 0;
    }

    /// Once a day. Whether some way to lose has gone on for too long.
    pub(crate) fn is_ruined(&mut self) -> bool {
        self.dangers.most_people = self.dangers.most_people.max(self.people());
        let rules = self.rules.clone();
        for (i, ruin) in rules.adventure.ruins.iter().enumerate() {
            if !self.is_perilous(&ruin.when) {
                self.dangers.nearing[i] = 0;
                continue;
            }
            self.dangers.nearing[i] += 1;
            let days = ruin.months * rules.adventure.rules.days_per_month;
            if self.dangers.nearing[i] > days {
                self.dangers.ruin = Some(i);
                return true;
            }
        }
        false
    }
}

#[cfg(test)]
#[path = "dangers_tests.rs"]
mod tests;
