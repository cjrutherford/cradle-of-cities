//! What the last months were like, for the player to look back on. Nothing in the
//! town depends on it.

use crate::rules::GoodId;
use crate::town::Town;
use serde::{Deserialize, Serialize};
use std::hash::{Hash, Hasher};

/// The months that are kept, and one before them to compare the first with.
const KEPT: usize = 13;

/// How the town stood as a month ended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct Moment {
    money: i32,
    people: i32,
    tax: i32,
    wages: i32,
    /// By good, since the town began.
    made: Vec<i64>,
    used: Vec<i64>,
}

/// It takes no part in the checksum, as it changes nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct History(Vec<Moment>);

impl Hash for History {
    fn hash<H: Hasher>(&self, _: &mut H) {}
}

impl History {
    /// Whether it could be of a town with so many goods.
    pub(crate) fn fits(&self, goods: usize) -> bool {
        let fits = |m: &Moment| m.made.len() == goods && m.used.len() == goods;
        self.0.len() <= KEPT && self.0.iter().all(fits)
    }
}

/// What went on in one month.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Month {
    /// Both as it ended.
    pub money: i32,
    pub people: i32,
    pub tax: i32,
    pub wages: i32,
    /// All other money that came in, less what was spent.
    pub other: i32,
    /// By good.
    pub made: Vec<i64>,
    pub used: Vec<i64>,
}

impl Town {
    pub(crate) fn remember(&mut self, tax: i32, wages: i32) {
        let by_good = |of: fn(&crate::town::Totals) -> i64| self.totals.iter().map(of).collect();
        let moment = Moment {
            money: self.money,
            people: self.people(),
            tax,
            wages,
            made: by_good(|t| t.made),
            used: by_good(|t| t.used),
        };
        self.history.0.push(moment);
        if self.history.0.len() > KEPT {
            self.history.0.remove(0);
        }
    }

    /// The last months, up to a year of them, oldest first.
    pub fn months(&self) -> Vec<Month> {
        let less = |now: &[i64], before: &[i64]| {
            now.iter()
                .zip(before)
                .map(|(n, b)| n.saturating_sub(*b))
                .collect()
        };
        let month = |two: &[Moment]| {
            let (before, now) = (&two[0], &two[1]);
            let change = i64::from(now.money) - i64::from(before.money);
            let other = change - i64::from(now.tax) + i64::from(now.wages);
            Month {
                money: now.money,
                people: now.people,
                tax: now.tax,
                wages: now.wages,
                other: other.clamp(i32::MIN.into(), i32::MAX.into()) as i32,
                made: less(&now.made, &before.made),
                used: less(&now.used, &before.used),
            }
        };
        self.history.0.windows(2).map(month).collect()
    }

    /// Of 100, how far along the next batch of what a building makes is.
    pub fn batch_done(&self, id: u32) -> Option<(GoodId, i32)> {
        let b = self.building(id)?;
        let kind = self.kind(b);
        let makes = kind.makes.as_ref()?;
        let batch = i64::from(kind.jobs.max(1) * kind.size * kind.size * makes.ticks);
        let done = i64::from(b.made) * 100 / batch.max(1);
        Some((makes.good, done.clamp(0, 100) as i32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::town::Command;

    #[test]
    fn a_town_looks_back_on_a_year() {
        let text = include_str!("../../../adventures/first-city.json");
        let adventure: content::Adventure = content::Adventure::read(text).unwrap();
        let month = adventure.rules.days_per_month as u64 * content::TICKS_PER_DAY as u64;
        let mut town = Town::new(adventure, 1).unwrap();
        assert!(town.months().is_empty());
        for _ in 0..month * 3 {
            town.step();
            while town.news().is_some() && town.apply(&Command::Answer(false)).is_ok() {}
        }
        let months = town.months();
        assert_eq!(months.len(), 3);
        assert_eq!(months[2].money, town.money());
        for two in months.windows(2) {
            let change = two[1].tax - two[1].wages + two[1].other;
            assert_eq!(two[1].money - two[0].money, change);
        }
        // It comes back with the town, and matters to nothing else.
        let again = Town::load(&town.save()).unwrap();
        assert_eq!(again.months(), months);
        for _ in 0..month * 20 {
            town.step();
        }
        assert_eq!(town.months().len(), KEPT - 1);
        let mut bare = town.clone();
        bare.history = History::default();
        assert_eq!(bare.checksum(), town.checksum());
    }
}
