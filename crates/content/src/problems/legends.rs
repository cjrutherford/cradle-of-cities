//! Gods, heroes, monsters, other cities and building sites.

use super::{Entry, Place, Report, called};
use crate::{Amount, Building, Deal, Effect, Goal, Offering, limits};

impl Report<'_> {
    /// A good that is given to the town, or taken from it.
    pub(super) fn stored(&mut self, at: Entry, good: &str) {
        let adventure = self.adventure;
        let stores = |b: &Building| {
            let stores = b.stores.as_ref();
            stores.is_some_and(|s| s.goods.iter().any(|g| g == good))
        };
        if self.known(at, &adventure.goods, good) && !adventure.buildings.iter().any(stores) {
            let name = called(&adventure.goods, good);
            self.hint(at, format!("no building stores {name}."));
        }
    }

    fn amounts(&mut self, at: Entry, what: &str, amounts: &[Amount]) {
        let goods: Vec<String> = amounts.iter().map(|a| a.good.clone()).collect();
        self.goods(at, what, &goods);
        for Amount { good, amount } in amounts {
            self.range(at, "The amount", *amount, limits::AMOUNT);
            self.stored(at, good);
        }
    }

    pub(super) fn site(&mut self, at: Entry, building: &Building) {
        if let Some(site) = &building.site {
            if !(1..=limits::MATERIALS).contains(&site.goods.len()) {
                let most = limits::MATERIALS;
                self.error(at, format!("is built of 1 to {most} goods."));
            }
            if building.home.is_some() {
                self.error(at, "people live here, so it cannot need goods to build.");
            }
            self.known(at, &self.adventure.walkers, &site.walker);
            self.range(
                at,
                "A load for the building site",
                site.load,
                limits::AMOUNT,
            );
            self.range(at, "Construction crew", site.crew, limits::CREW);
            if site.crew > 0 && site.days == 0 {
                self.error(at, "a crew needs at least one construction day.");
            }
            self.range(at, "Construction days", site.days, limits::REST_DAYS);
            self.amounts(at, "is built of", &site.goods);
        }
        if building.trades && building.stores.is_none() {
            self.error(at, "traders come here, so it must store something.");
        }
    }

    pub(super) fn words(&mut self, at: Entry, text: &str) {
        if text.chars().count() > limits::DESCRIPTION {
            self.error(at, "its text is too long.");
        }
    }

    fn offering(&mut self, at: Entry, offering: Option<&Offering>) {
        let Some(offering) = offering else { return };
        self.stored(at, &offering.good);
        self.range(at, "The amount given", offering.amount, limits::AMOUNT);
        self.range(at, "The favour it earns", offering.favour, limits::PERCENT);
    }

    fn needs(&mut self, at: Entry, needs: &[Goal]) {
        if needs.len() > limits::LIST {
            self.error(at, format!("asks for more than {} things.", limits::LIST));
        }
        for need in needs {
            self.goal(at, "What it asks for", need);
        }
    }

    fn deals(&mut self, at: Entry, what: &str, deals: &[Deal]) {
        let adventure = self.adventure;
        if deals.len() > limits::DEALS {
            self.error(at, format!("{what} more than {} goods.", limits::DEALS));
        }
        let goods: Vec<String> = deals.iter().map(|d| d.good.clone()).collect();
        self.goods(at, what, &goods);
        for deal in deals {
            self.range(at, "The most on one visit", deal.amount, limits::AMOUNT);
            self.range(at, "The price", deal.price, limits::PRICE);
            let trades = |b: &Building| {
                let stores = b.stores.as_ref();
                b.trades && stores.is_some_and(|s| s.goods.contains(&deal.good))
            };
            if !adventure.buildings.iter().any(trades) {
                let name = called(&adventure.goods, &deal.good);
                self.hint(at, format!("{what} {name}, but no trading post stores it."));
            }
        }
    }

    pub(super) fn legends(&mut self) {
        let adventure = self.adventure;
        self.list(&adventure.gods, Place::God);
        for (i, god) in adventure.gods.iter().enumerate() {
            let at = Entry(Place::God(i), &god.name);
            self.words(at, &god.text);
            self.range(at, "The favour", god.favour, limits::PERCENT);
            for (what, value) in [
                ("The monthly change", god.monthly),
                ("What its sanctuary adds", god.worship),
            ] {
                self.range(at, what, value, limits::FAVOUR_CHANGE);
            }
            self.known(at, &adventure.buildings, &god.sanctuary);
            self.offering(at, god.offering.as_ref());
            if god.prayers.len() > limits::DEALS {
                self.error(at, format!("has more than {} prayers.", limits::DEALS));
            }
            for prayer in &god.prayers {
                let length = prayer.name.chars().count();
                if !(1..=limits::NAME).contains(&length) {
                    let most = limits::NAME;
                    self.error(
                        at,
                        format!("a prayer needs a name of up to {most} letters."),
                    );
                }
                self.words(at, &prayer.text);
                self.range(
                    at,
                    "The favour a prayer takes",
                    prayer.favour,
                    limits::PERCENT,
                );
                self.effects(at, &prayer.effects);
                if prayer.effects.is_empty() {
                    self.hint(at, format!("the prayer {} does nothing.", prayer.name));
                }
            }
        }
        self.list(&adventure.heroes, Place::Hero);
        for (i, hero) in adventure.heroes.iter().enumerate() {
            let at = Entry(Place::Hero(i), &hero.name);
            self.words(at, &hero.text);
            self.known(at, &adventure.walkers, &hero.walker);
            self.known(at, &adventure.buildings, &hero.hall);
            self.needs(at, &hero.needs);
        }
        self.list(&adventure.monsters, Place::Monster);
        for (i, monster) in adventure.monsters.iter().enumerate() {
            let at = Entry(Place::Monster(i), &monster.name);
            self.words(at, &monster.text);
            self.known(at, &adventure.walkers, &monster.walker);
            self.range(at, "The days", monster.days, limits::DAYS);
            for hero in &monster.heroes {
                self.known(at, &adventure.heroes, hero);
            }
            if let Some(wrecks) = monster.wrecks {
                self.range(at, "The buildings it wrecks", wrecks, limits::COUNT);
            } else if monster.heroes.is_empty() {
                self.hint(at, "it never leaves, and no hero can beat it.");
            }
            let brings =
                |e: &Effect| matches!(e, Effect::Monster { monster: m } if *m == monster.id);
            if !adventure.all_effects().any(brings) {
                self.hint(at, "nothing brings it to the town.");
            }
        }
        self.list(&adventure.cities, Place::City);
        for (i, city) in adventure.cities.iter().enumerate() {
            let at = Entry(Place::City(i), &city.name);
            self.words(at, &city.text);
            for (what, value) in [
                ("Its place from the left", city.x),
                ("Its place from the top", city.y),
                ("What it thinks of the town", city.standing),
                ("What it must think of the town to trade", city.trades_from),
            ] {
                self.range(at, what, value, limits::PERCENT);
            }
            self.range(at, "The cost", city.cost, limits::MONEY);
            self.range(at, "Months between visits", city.months, limits::MONTHS);
            self.known(at, &adventure.walkers, &city.walker);
            self.deals(at, "buys", &city.buys);
            self.deals(at, "sells", &city.sells);
            self.offering(at, city.gift.as_ref());
            if let Some(founding) = &city.founding {
                self.needs(at, &founding.needs);
                self.amounts(at, "is founded with", &founding.goods);
            }
        }
    }
}

impl crate::Adventure {
    /// All that can happen, whatever brings it about.
    fn all_effects(&self) -> impl Iterator<Item = &Effect> {
        let events = self.events.iter().flat_map(|e| {
            let refused = e.ask.iter().flat_map(|a| &a.refused);
            e.effects.iter().chain(refused)
        });
        let chapters = self.chapters.iter().flat_map(|c| &c.effects);
        let prayers = self.gods.iter().flat_map(|g| &g.prayers);
        let prayers = prayers.flat_map(|p| &p.effects);
        events.chain(chapters).chain(prayers)
    }
}
