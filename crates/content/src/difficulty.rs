//! How hard an adventure is, as the player chooses when a town begins.

use crate::{Adventure, Effect, limits};
use serde::{Deserialize, Serialize};

/// Changes the adventure's own numbers, all in percent of what they are.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Difficulty {
    pub id: String,
    pub name: String,
    pub text: String,
    /// What the town begins with.
    #[serde(default = "same", skip_serializing_if = "is_same")]
    pub money: i32,
    /// What buildings and roads cost.
    #[serde(default = "same", skip_serializing_if = "is_same")]
    pub prices: i32,
    #[serde(default = "same", skip_serializing_if = "is_same")]
    pub wages: i32,
    #[serde(default = "same", skip_serializing_if = "is_same")]
    pub tax: i32,
    /// What people use up.
    #[serde(default = "same", skip_serializing_if = "is_same")]
    pub needs: i32,
    /// How much goes wrong: what events take, how fast hazards build up, and what
    /// spoils the mood.
    #[serde(default = "same", skip_serializing_if = "is_same")]
    pub harm: i32,
    /// How many soldiers its enemies have.
    #[serde(default = "same", skip_serializing_if = "is_same")]
    pub foes: i32,
    /// The time there is for goals that have a limit.
    #[serde(default = "same", skip_serializing_if = "is_same")]
    pub time: i32,
}

fn same() -> i32 {
    100
}

fn is_same(percent: &i32) -> bool {
    *percent == 100
}

/// This percentage of it, to the nearest, but never outside what is allowed. What
/// is something stays something, so that no rule disappears.
fn part(value: &mut i32, percent: i32, allowed: limits::Range) {
    if *value == 0 || percent == 100 {
        return;
    }
    let exact = i64::from(*value) * i64::from(percent);
    let nearest = (exact.abs() + 50) / 100 * exact.signum();
    let least = match percent {
        0 => 0,
        _ => i64::from(value.signum()),
    };
    let some = match nearest {
        0 => least,
        _ => nearest,
    };
    *value = some.clamp(i64::from(*allowed.start()), i64::from(*allowed.end())) as i32;
}

impl Difficulty {
    pub fn normal(id: String, name: String) -> Self {
        Self {
            id,
            name,
            text: String::new(),
            money: 100,
            prices: 100,
            wages: 100,
            tax: 100,
            needs: 100,
            harm: 100,
            foes: 100,
            time: 100,
        }
    }

    /// The adventure as it is at this level.
    pub fn apply(&self, adventure: &mut Adventure) {
        let rules = &mut adventure.rules;
        part(&mut rules.money, self.money, limits::MONEY);
        part(&mut rules.road_cost, self.prices, limits::COST);
        part(&mut rules.roadblock_cost, self.prices, limits::COST);
        part(&mut rules.wages, self.wages, limits::WAGES);
        for good in &mut adventure.goods {
            part(&mut good.monthly_use, self.needs, limits::AMOUNT);
        }
        for building in &mut adventure.buildings {
            part(&mut building.cost, self.prices, limits::COST);
            for level in building.home.iter_mut().flat_map(|h| &mut h.levels) {
                part(&mut level.tax, self.tax, limits::TAX);
            }
            for risk in &mut building.risks {
                part(&mut risk.percent, self.harm, limits::RISK);
            }
        }
        for island in adventure.chapters.iter_mut().flat_map(|c| &mut c.colonies) {
            part(&mut island.money, self.money, limits::MONEY);
        }
        let times = adventure.chapters.iter_mut().map(|c| &mut c.months);
        for months in times.chain([&mut adventure.rules.months]).flatten() {
            part(months, self.time, limits::MONTHS);
        }
        // A shortened deadline must still allow a full consecutive streak.
        for chapter in &mut adventure.chapters {
            if let (Some(limit), Some(hold)) = (&mut chapter.months, chapter.sustain) {
                *limit = (*limit).max(hold);
            }
        }
        let chapters = adventure.chapters.iter_mut().flat_map(|c| &mut c.effects);
        let events = adventure.events.iter_mut().flat_map(|e| &mut e.effects);
        let lost = adventure.invasions.iter_mut().flat_map(|i| &mut i.lost);
        for effect in chapters.chain(events).chain(lost) {
            self.worsen(effect);
        }
        let armies = adventure.cities.iter_mut().flat_map(|c| &mut c.army);
        let marching = adventure.invasions.iter_mut().flat_map(|i| &mut i.forces);
        for force in marching.chain(armies.flat_map(|a| &mut a.forces)) {
            part(&mut force.count, self.foes, limits::SOLDIERS);
        }
        for cause in adventure.mood.iter_mut().flat_map(|m| &mut m.causes) {
            if cause.change < 0 {
                part(&mut cause.change, self.harm, limits::FAVOUR_CHANGE);
            }
        }
    }

    /// Only what does harm. What the player gives up when refusing is left alone,
    /// or else no one could weigh it against agreeing.
    fn worsen(&self, effect: &mut Effect) {
        match effect {
            Effect::Money { amount } if *amount < 0 => {
                part(amount, self.harm, limits::MONEY_CHANGE);
            }
            Effect::Goods { amount, .. } if *amount < 0 => {
                part(amount, self.harm, limits::GOODS_CHANGE);
            }
            Effect::Favour { change, .. }
            | Effect::Standing { change, .. }
            | Effect::Mood { change }
                if *change < 0 =>
            {
                part(change, self.harm, limits::FAVOUR_CHANGE);
            }
            Effect::Wreck { buildings } => part(buildings, self.harm, limits::STRUCK),
            Effect::Leave { percent } => part(percent, self.harm, limits::PERCENT),
            Effect::Output { percent, .. } if *percent < 100 => {
                let mut less = 100 - *percent;
                part(&mut less, self.harm, limits::PERCENT);
                *percent = 100 - less;
            }
            Effect::Price { percent, .. } if *percent > 100 => {
                let mut more = *percent - 100;
                part(&mut more, self.harm, 0..=*limits::CHANGE.end() - 100);
                *percent = 100 + more;
            }
            _ => {}
        }
    }
}

impl Adventure {
    /// At one of its own levels, by id. `None` if there is no such level.
    pub fn at(&self, difficulty: &str) -> Option<Self> {
        let level = self.difficulties.iter().find(|d| d.id == difficulty)?;
        let mut harder = self.clone();
        level.apply(&mut harder);
        Some(harder)
    }
}
