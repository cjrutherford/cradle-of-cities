//! What every battle begins with and ends in, however it is fought, and the way to
//! settle one out of sight.

#![forbid(unsafe_code)]
#![deny(clippy::float_arithmetic)]

pub mod field;

use content::{Rng, TICKS_PER_DAY, Troop};
use serde::{Deserialize, Serialize};

/// The harm, in one tick, that a toughness of 1 bears.
pub const BEARS: i64 = 100;
/// In days. Whoever only fights hand to hand has to get there first.
const APPROACH: i32 = 2;
/// Nobody besieges a town for longer.
const LONGEST: i32 = 1_000;

/// Something that stands in the attackers' way.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Work {
    /// `None` for the walls of another city.
    pub id: Option<u32>,
    pub toughness: i32,
    pub strength: i32,
    /// In tiles.
    pub reach: i32,
}

/// Soldiers are by position in the adventure's troops.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Battle {
    pub attackers: Vec<i32>,
    pub defenders: Vec<i32>,
    pub works: Vec<Work>,
    /// The buildings that are at stake, and how many of them the attackers wreck
    /// if they win.
    pub targets: Vec<u32>,
    pub wrecks: i32,
}

impl Battle {
    /// The buildings that are lost if the attackers win.
    fn spoils(&self, rng: &mut Rng) -> Vec<u32> {
        let mut targets = self.targets.clone();
        let mut lost = Vec::new();
        for _ in 0..self.wrecks {
            if targets.is_empty() {
                break;
            }
            let one = rng.below(targets.len() as u32) as usize;
            lost.push(targets.swap_remove(one));
        }
        lost
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Report {
    /// The defenders won.
    pub held: bool,
    pub fallen_attackers: Vec<i32>,
    pub fallen_defenders: Vec<i32>,
    /// Buildings that are lost, besides any that fell while it was fought.
    pub wrecked: Vec<u32>,
}

struct Host<'a> {
    troops: &'a [Troop],
    count: Vec<i32>,
    fallen: Vec<i32>,
    /// Harm borne since the last one fell.
    hurt: Vec<i64>,
}

impl<'a> Host<'a> {
    fn new(troops: &'a [Troop], count: &[i32]) -> Self {
        Self {
            troops,
            count: count.to_vec(),
            fallen: vec![0; count.len()],
            hurt: vec![0; count.len()],
        }
    }

    fn size(&self) -> i64 {
        self.count.iter().map(|&c| i64::from(c)).sum()
    }

    /// In a day.
    fn strikes(&self, day: i32, rng: &mut Rng) -> i64 {
        let bands = self.troops.iter().zip(&self.count);
        let near = bands.filter(|(t, _)| t.reach > 1 || day >= APPROACH);
        let harm: i64 = near
            .map(|(t, &c)| i64::from(t.strength) * i64::from(c))
            .sum();
        harm * i64::from(TICKS_PER_DAY) * i64::from(80 + rng.below(41)) / 100
    }

    /// Everyone gets an equal part.
    fn bear(&mut self, harm: i64) {
        let all = self.size().max(1);
        for (i, troop) in self.troops.iter().enumerate() {
            self.hurt[i] += harm * i64::from(self.count[i]) / all;
            let one = i64::from(troop.toughness) * BEARS;
            let fell = (self.hurt[i] / one).min(i64::from(self.count[i])) as i32;
            self.hurt[i] -= i64::from(fell) * one;
            self.count[i] -= fell;
            self.fallen[i] += fell;
        }
    }

    fn gives_up(&self, rout: i32) -> bool {
        is_routed(&self.fallen, self.size(), rout)
    }
}

/// Whether an army of which so many fell and so many are left has had enough.
pub fn is_routed(fallen: &[i32], left: i64, rout: i32) -> bool {
    let fell: i64 = fallen.iter().map(|&f| i64::from(f)).sum();
    left == 0 || fell * 100 >= (fell + left) * i64::from(rout)
}

/// Out of sight, day by day: whatever stands in the way bears the harm before the
/// defenders do.
pub fn reckon(battle: &Battle, troops: &[Troop], rout: i32, rng: &mut Rng) -> Report {
    let mut attackers = Host::new(troops, &battle.attackers);
    let mut defenders = Host::new(troops, &battle.defenders);
    let mut works: Vec<(&Work, i64)> = (battle.works.iter())
        .map(|w| (w, i64::from(w.toughness) * BEARS))
        .collect();
    let mut wrecked = Vec::new();
    let mut held = true;
    for day in 0..LONGEST {
        let beaten = defenders.size() == 0 || works.is_empty() && defenders.gives_up(rout);
        if attackers.gives_up(rout) {
            break;
        }
        if beaten && works.iter().all(|(w, _)| w.strength == 0) {
            held = false;
            break;
        }
        let mut harm = attackers.strikes(day, rng);
        let shots: i64 = works.iter().map(|(w, _)| i64::from(w.strength)).sum();
        let back = defenders.strikes(day, rng) + shots * i64::from(TICKS_PER_DAY);
        works.retain_mut(|(work, left)| {
            let borne = harm.min(*left);
            harm -= borne;
            *left -= borne;
            if *left == 0 {
                wrecked.extend(work.id);
            }
            *left > 0
        });
        defenders.bear(harm);
        attackers.bear(back);
    }
    if !held {
        wrecked.extend(battle.spoils(rng));
    }
    Report {
        held,
        fallen_attackers: attackers.fallen,
        fallen_defenders: defenders.fallen,
        wrecked,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn troop(strength: i32, toughness: i32, reach: i32) -> Troop {
        Troop {
            sound: None,
            id: String::new(),
            name: String::new(),
            text: String::new(),
            walker: String::new(),
            strength,
            toughness,
            reach,
            squad: 10,
        }
    }

    /// Out of 100, how often the defenders win.
    fn held(battle: &Battle, troops: &[Troop]) -> usize {
        let one = |seed: &u64| reckon(battle, troops, 60, &mut Rng::new(*seed)).held;
        (0..100).filter(one).count()
    }

    #[test]
    fn numbers_walls_and_bows_all_help() {
        let troops = [troop(10, 10, 1), troop(10, 10, 6)];
        let mut battle = Battle {
            attackers: vec![20, 0],
            defenders: vec![20, 0],
            ..Battle::default()
        };
        let even = held(&battle, &troops);
        assert!((20..=80).contains(&even), "{even}");
        battle.attackers[0] = 30;
        assert_eq!(held(&battle, &troops), 0);
        let wall = |id| Work {
            id: Some(id),
            toughness: 300,
            strength: 0,
            reach: 1,
        };
        battle.works = (0..4).map(wall).collect();
        assert_eq!(held(&battle, &troops), 100);
        battle.works.clear();
        battle.attackers[0] = 20;
        battle.defenders = vec![0, 20];
        assert!(held(&battle, &troops) > even);
    }

    #[test]
    fn nobody_at_home_loses_as_many_buildings_as_are_at_stake() {
        let battle = Battle {
            attackers: vec![5],
            defenders: vec![0],
            targets: vec![7, 8, 9],
            wrecks: 2,
            ..Battle::default()
        };
        let report = reckon(&battle, &[troop(10, 10, 1)], 60, &mut Rng::new(1));
        assert!(!report.held);
        assert_eq!((report.wrecked.len(), report.fallen_attackers[0]), (2, 0));
        let empty = Battle {
            attackers: vec![0],
            ..battle
        };
        assert!(reckon(&empty, &[troop(10, 10, 1)], 60, &mut Rng::new(1)).held);
    }
}
