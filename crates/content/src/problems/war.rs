//! Soldiers, defences, invasions and the armies of other cities.

use super::{Entry, Place, Report};
use crate::{Building, Force, Map, Mode, limits};

impl Report<'_> {
    /// Something that only makes sense where there are battles.
    pub(super) fn warlike(&mut self, at: Entry) {
        if self.adventure.war.is_none() {
            self.error(at, "needs battles, and this adventure has none.");
        }
    }

    pub(super) fn defence(&mut self, at: Entry, building: &Building) {
        let levels = building.home.iter().flat_map(|h| &h.levels);
        for levy in levels.filter_map(|l| l.levy.as_ref()) {
            self.known(at, &self.adventure.troops, &levy.troop);
            self.range(at, "The share who fight", levy.percent, limits::NEED);
        }
        let Some(defence) = building.defence else {
            return;
        };
        self.range(at, "The toughness", defence.toughness, limits::WALL);
        self.range(at, "The strength", defence.strength, limits::SHOT);
        self.range(at, "The reach", defence.reach, limits::REACH);
        if building.home.is_some() {
            self.error(at, "people live here, so it cannot also be a defence.");
        }
        if defence.gate && building.size != 1 {
            self.error(at, "a gate takes up one tile of a road.");
        }
        if defence.gate && (building.jobs > 0 || building.site.is_some()) {
            self.error(at, "a gate has no jobs and no building site.");
        }
    }

    fn forces(&mut self, at: Entry, forces: &[Force]) {
        if forces.len() > limits::DEALS {
            self.error(
                at,
                format!("has more than {} kinds of soldiers.", limits::DEALS),
            );
        }
        for (i, force) in forces.iter().enumerate() {
            self.known(at, &self.adventure.troops, &force.troop);
            self.range(at, "The number of soldiers", force.count, limits::SOLDIERS);
            if forces[..i].iter().any(|f| f.troop == force.troop) {
                self.error(at, "has the same soldiers twice.");
            }
        }
        if forces.is_empty() {
            self.hint(at, "its army has no soldiers.");
        }
    }

    /// Whether soldiers can stand there. `what` is empty if `at` names it.
    pub(super) fn walkable(&mut self, at: Entry, map: &Map, what: &str, (x, y): (i32, i32)) {
        let what = match what {
            "" => String::new(),
            what => format!("{what} "),
        };
        let symbol = map.ground(x, y);
        let ground = self
            .adventure
            .terrain
            .iter()
            .find(|t| Some(t.symbol) == symbol);
        match ground {
            None => self.error(at, format!("{what}is not on the map.")),
            Some(ground) if !ground.buildable => {
                let text = format!("{what}is on {}, where nobody can walk.", ground.name);
                self.error(at, text);
            }
            Some(_) => {}
        }
    }

    pub(super) fn war(&mut self) {
        let adventure = self.adventure;
        if let Some(war) = &adventure.war {
            let at = Entry(Place::War, "Battles");
            self.range(at, "What a building bears", war.toughness, limits::WALL);
            self.range(at, "The losses before giving up", war.rout, limits::NEED);
            self.range(
                at,
                "What passes in the town",
                war.field.town,
                limits::PERCENT,
            );
            self.range(
                at,
                "The harm from above",
                war.field.height,
                limits::DOWNHILL,
            );
            self.range(at, "The days to hold", war.field.capture, limits::CAPTURE);
            let mut levels = adventure.buildings.iter().flat_map(|b| &b.home);
            let gives = |h: &crate::Home| h.levels.iter().any(|l| l.levy.is_some());
            if !levels.any(gives) {
                self.hint(at, "no home gives soldiers, so the town has none.");
            }
        }
        self.list(&adventure.troops, Place::Troop);
        for (i, troop) in adventure.troops.iter().enumerate() {
            let at = Entry(Place::Troop(i), &troop.name);
            self.words(at, &troop.text);
            self.known(at, &adventure.walkers, &troop.walker);
            self.range(at, "The strength", troop.strength, limits::MIGHT);
            self.range(at, "The toughness", troop.toughness, limits::MIGHT);
            self.range(at, "The reach", troop.reach, limits::REACH);
            self.range(at, "The size of a squad", troop.squad, limits::SQUAD);
        }
        self.list(&adventure.map.landings, |_| Place::Map);
        for landing in &adventure.map.landings {
            let at = Entry(Place::Map, &landing.name);
            self.walkable(at, &adventure.map, "", landing.at);
        }
        self.list(&adventure.invasions, Place::Invasion);
        for (i, invasion) in adventure.invasions.iter().enumerate() {
            let at = Entry(Place::Invasion(i), &invasion.name);
            self.words(at, &invasion.text);
            self.warlike(at);
            self.forces(at, &invasion.forces);
            self.known(at, &adventure.map.landings, &invasion.landing);
            self.range(at, "The days of warning", invasion.days, limits::DAYS);
            self.range(at, "What it wrecks", invasion.wrecks, limits::STRUCK);
            self.fought(at, invasion.mode, &invasion.field);
            if let Some(tribute) = invasion.tribute {
                self.range(at, "The tribute", tribute, limits::COST);
            }
            if let Some(city) = &invasion.city {
                self.known(at, &adventure.cities, city);
            }
            self.effects(at, &invasion.won);
            self.effects(at, &invasion.lost);
        }
        for (i, city) in adventure.cities.iter().enumerate() {
            let at = Entry(Place::City(i), &city.name);
            let Some(army) = &city.army else { continue };
            self.warlike(at);
            self.forces(at, &army.forces);
            self.range(at, "The toughness of its walls", army.walls, limits::WALLS);
            self.range(at, "The days to march", army.days, limits::DAYS);
            self.range(at, "The tribute", army.tribute, limits::COST);
            self.fought(at, army.mode, &army.field);
            if army.mode == Some(Mode::City) {
                self.error(
                    at,
                    "a battle at another city is not on the map of the town.",
                );
            }
            self.effects(at, &army.won);
            self.effects(at, &army.lost);
            if city.founding.is_some() {
                self.error(at, "a colony belongs to the town, so it has no army.");
            }
        }
    }
}
