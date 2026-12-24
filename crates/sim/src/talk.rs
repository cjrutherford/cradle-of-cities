//! What people in the streets have to say about the town.

use crate::rules::GoodId;
use crate::town::Town;
use content::{Fits, Saying};

impl Town {
    /// What a walker of this kind would say now. Turns through all that fit.
    pub fn saying(&self, walker: usize, turn: usize) -> Option<&Saying> {
        let all = &self.rules.adventure.walkers.get(walker)?.sayings;
        let whens = all.iter().filter_map(|s| s.when.as_ref());
        let when = whens.into_iter().find(|when| self.fits(when));
        let mut fit = all.iter().filter(|s| s.when.as_ref() == when);
        let count = fit.clone().count().max(1);
        fit.nth(turn % count)
    }

    /// Homes use more than is made, and less than a month of it is in store.
    pub fn runs_short(&self, good: GoodId) -> bool {
        let used = self.eaten(good);
        used > self.harvest(good) && used > self.stored(good)
    }

    fn fits(&self, when: &Fits) -> bool {
        let adventure = &self.rules.adventure;
        let part = |some: i32, all: i32| i64::from(some) * 100 / i64::from(all.max(1));
        match when {
            Fits::Attack => self.under_attack().is_some() || self.threats().next().is_some(),
            Fits::Monster => self.monsters().next().is_some(),
            Fits::Struck => self.buildings().any(|(id, _)| self.struck(id).is_some()),
            Fits::Shrinking => self.homes_about_to_shrink().next().is_some(),
            Fits::Short { good } => {
                content::find(&adventure.goods, good).is_some_and(|g| self.runs_short(g))
            }
            Fits::Debt => self.money() <= 0,
            Fits::Displeased { god, below } => {
                content::find(&adventure.gods, god).is_some_and(|g| self.favour(g) < *below)
            }
            Fits::Unhappy { below } => self.mood().is_some_and(|mood| mood < *below),
            Fits::Idle { above } => {
                let (able, jobs) = self.labour();
                part(able - jobs, able) > i64::from(*above)
            }
            Fits::Unfilled { below } => {
                let (able, jobs) = self.labour();
                jobs > 0 && part(able, jobs) < i64::from(*below)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn town(change: impl FnOnce(&mut content::Adventure)) -> Town {
        let text = include_str!("../../../adventures/first-city.json");
        let mut adventure = content::Adventure::read(text).unwrap();
        change(&mut adventure);
        Town::new(adventure, 1).unwrap()
    }

    fn say(when: Option<Fits>, text: &str) -> Saying {
        let text = text.into();
        Saying {
            when,
            text,
            voice: None,
        }
    }

    #[test]
    fn the_first_that_fits_is_said() {
        let sayings = vec![
            say(None, "A fine day."),
            say(Some(Fits::Attack), "They come!"),
            say(Some(Fits::Debt), "We are broke."),
            say(Some(Fits::Debt), "Not a coin left."),
            say(None, "Lovely."),
        ];
        let said = |money: i32| {
            let mut town = town(|a| a.walkers[0].sayings = sayings.clone());
            town.money = money;
            let before = town.checksum();
            let all = (0..3).map(|turn| town.saying(0, turn).unwrap().text.clone());
            let all: Vec<String> = all.collect();
            assert_eq!(town.checksum(), before);
            assert!(
                town.saying(1, 0).is_none()
                    || !town.rules().adventure.walkers[1].sayings.is_empty()
            );
            all
        };
        assert_eq!(said(500), ["A fine day.", "Lovely.", "A fine day."]);
        assert_eq!(
            said(0),
            ["We are broke.", "Not a coin left.", "We are broke."]
        );
    }

    #[test]
    fn a_town_without_people_lacks_nothing_but_hands() {
        let town = town(|_| {});
        let good = town.rules().adventure.goods[0].id.clone();
        for when in [
            Fits::Attack,
            Fits::Monster,
            Fits::Struck,
            Fits::Shrinking,
            Fits::Short { good },
            Fits::Debt,
            Fits::Idle { above: 0 },
            Fits::Unfilled { below: 100 },
        ] {
            assert!(!town.fits(&when), "{when:?}");
        }
    }
}
