//! A town as text, and back. The adventure travels with it, so a town plays on
//! by the rules it was begun with even after the adventure has changed.

use super::*;
use crate::TILE;

/// Raise this when older saved towns can no longer be read.
const SAVE_FORMAT: u32 = 2;

/// Only what cannot be worked out again from the adventure.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    save_format: u32,
    adventure: Adventure,
    roads: Vec<Tile>,
    roadblocks: Vec<Tile>,
    buildings: BTreeMap<u32, Building>,
    walkers: Vec<Walker>,
    money: i32,
    totals: Vec<Totals>,
    next_id: u32,
    rng: Rng,
    tick: u64,
    outcome: Outcome,
    hints_done: usize,
    /// Towns saved before there were chapters are in the first.
    #[serde(default)]
    chapter: usize,
    #[serde(default)]
    chapter_began: u64,
    #[serde(default)]
    streak: i32,
    #[serde(default)]
    distinctions: Vec<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    voyage: Option<(usize, String)>,
    /// Towns saved before there were events have none.
    #[serde(default)]
    happenings: Happenings,
    /// Towns saved before there were other cities have none, nor gods.
    #[serde(default)]
    world: World,
    /// Towns saved before players could decide on work and stores have none.
    #[serde(default)]
    orders: Orders,
    /// Towns saved before there were dangers have none.
    #[serde(default)]
    dangers: Option<Dangers>,
    /// Towns saved before there were battles have none.
    #[serde(default)]
    war: Option<WarState>,
    /// Towns saved before anyone looked back have none.
    #[serde(default)]
    history: History,
    /// By id. The adventure's numbers are those of this level already.
    #[serde(default)]
    difficulty: Option<String>,
}

impl Town {
    pub fn save(&self) -> String {
        let covered = |by: Cover| {
            let tiles = square((0, 0), self.size);
            tiles.filter(|&t| self.cover(t) == Some(by)).collect()
        };
        let saved = Saved {
            save_format: SAVE_FORMAT,
            adventure: self.rules.adventure.clone(),
            roads: covered(Cover::Road),
            roadblocks: covered(Cover::Roadblock),
            buildings: self.buildings.clone(),
            walkers: self.walkers.clone(),
            money: self.money,
            totals: self.totals.clone(),
            next_id: self.next_id,
            rng: self.rng.clone(),
            tick: self.tick,
            outcome: self.outcome,
            hints_done: self.hints_done,
            chapter: self.chapter,
            chapter_began: self.chapter_began,
            streak: self.streak,
            distinctions: self.distinctions.clone(),
            voyage: self.voyage.clone(),
            happenings: self.happenings.clone(),
            world: self.world.clone(),
            orders: self.orders.clone(),
            dangers: Some(self.dangers.clone()),
            war: Some(self.war.clone()),
            history: self.history.clone(),
            difficulty: self.rules.difficulty().map(|d| d.id.clone()),
        };
        // Plain structs with number keys always convert.
        serde_json::to_string(&saved).expect("a town is always valid JSON")
    }

    pub fn load(text: &str) -> Result<Self, String> {
        Self::read_save(text, true)
    }

    pub(super) fn load_parent(text: &str) -> Result<Self, String> {
        Self::read_save(text, false)
    }

    fn read_save(text: &str, allow_voyage: bool) -> Result<Self, String> {
        let saved: Saved =
            serde_json::from_str(text).map_err(|e| format!("Not a readable town: {e}"))?;
        if saved.save_format != SAVE_FORMAT {
            return Err(format!(
                "Saved in format {}, but this version reads format {SAVE_FORMAT}.",
                saved.save_format
            ));
        }
        saved.adventure.check_shape()?;
        let told = |problems: Vec<Problem>| {
            let texts: Vec<_> = problems.into_iter().map(|p| p.text).collect();
            texts.join("\n")
        };
        let mut rules = Rules::new(saved.adventure).map_err(told)?;
        if let Some(difficulty) = saved.difficulty {
            rules.set_difficulty(&difficulty);
        }
        let mut town = Self::begin(rules, 0).map_err(told)?;
        if let Some(dangers) = saved.dangers {
            town.dangers = dangers;
        }
        if let Some(war) = saved.war {
            town.war = war;
        }
        town.history = saved.history;
        town.money = saved.money;
        town.totals = saved.totals;
        town.next_id = saved.next_id;
        town.rng = saved.rng;
        town.tick = saved.tick;
        town.outcome = saved.outcome;
        town.hints_done = saved.hints_done;
        town.chapter = saved.chapter;
        town.chapter_began = saved.chapter_began;
        town.streak = saved.streak;
        town.distinctions = saved.distinctions;
        if let Some((index, parent)) = saved.voyage {
            if !allow_voyage {
                return Err("A colony cannot have another colony.".into());
            }
            let home = Self::load_parent(&parent)?;
            let branch = home
                .later_chapter()
                .and_then(|c| c.colonies.get(index))
                .ok_or("Unknown colony.")?;
            let mut expected = home.rules.adventure.clone();
            expected.map = branch.map.clone();
            if town.chapter != home.chapter
                || expected != town.rules.adventure
                || home.outcome != Outcome::Open
            {
                return Err("This colony belongs to another expedition.".into());
            }
            town.voyage = Some((index, parent));
        }
        town.happenings = saved.happenings;
        town.world = saved.world;
        town.orders = saved.orders;
        town.walkers = saved.walkers;
        town.buildings = saved.buildings;
        town.lay_out(&saved.roads, &saved.roadblocks)
            .filter(|()| town.is_sound())
            .ok_or("This saved town is damaged.")?;
        town.roads_changed();
        Ok(town)
    }

    /// Puts roads and buildings on the map. `None` if they do not fit.
    fn lay_out(&mut self, roads: &[Tile], roadblocks: &[Tile]) -> Option<()> {
        self.cover.fill(Cover::Empty);
        let mut all: Vec<(Tile, Cover)> = Vec::new();
        all.extend(roads.iter().map(|&t| (t, Cover::Road)));
        all.extend(roadblocks.iter().map(|&t| (t, Cover::Roadblock)));
        for (&id, b) in &self.buildings {
            let kind = self.rules.kinds.get(b.kind)?;
            let (size, gate) = (kind.size, kind.is_gate());
            // First, because adding to a wild number would overflow.
            self.cover((b.x, b.y))?;
            let cover = match gate {
                true => Cover::Gate(id),
                false => Cover::Building(id),
            };
            all.extend(square((b.x, b.y), size).map(|t| (t, cover)));
        }
        for (tile, cover) in all {
            if self.cover(tile)? != Cover::Empty {
                return None;
            }
            let at = self.index(tile);
            self.cover[at] = cover;
        }
        if roads
            .iter()
            .any(|&tile| self.water(tile) && !self.supported(tile, |t| self.is_road(t)))
        {
            return None;
        }
        self.is_road(self.entrance).then_some(())
    }

    /// Whether every number that points somewhere points at something.
    fn is_sound(&self) -> bool {
        let adventure = &self.rules.adventure;
        let (goods, services) = (adventure.goods.len(), adventure.services.len());
        let orders = self.orders.fit(adventure.buildings.len(), goods) && self.history.fits(goods);
        let building = |(&id, b): (&u32, &Building)| {
            let kind = self.kind(b);
            let (by_good, by_service) = match kind.is_home() {
                true => (goods, services),
                false => (0, 0),
            };
            let site_ok = self.site(id).is_none_or(|missing| {
                kind.site.as_ref().is_some_and(|site| {
                    missing.iter().zip(&site.goods).all(|(n, total)| n <= total)
                        && self.world.work_days.get(&id).is_none_or(|&done| {
                            self.construction(id)
                                .is_some_and(|(_, days)| done < days * self.positions(id, b).max(1))
                        })
                })
            });
            site_ok
                && id <= self.next_id
                && b.stock.len() == goods
                && b.used.len() == by_good
                && b.offered.len() == by_good
                && b.served.len() == by_service
                && b.level < kind.levels.len().max(1)
        };
        let walker = |w: &Walker| {
            let job = match &w.job {
                Job::Settle { .. } | Job::Leave { .. } => true,
                Job::Hero { hero, .. } => *hero < adventure.heroes.len(),
                Job::Monster { monster, .. } => *monster < adventure.monsters.len(),
                Job::Ship { city, lane, .. } => {
                    *city < adventure.cities.len()
                        && !lane.is_empty()
                        && lane.len() <= self.terrain.len()
                        && lane.iter().all(|&t| self.inside(t))
                }
                Job::Trader { city, .. } => *city < adventure.cities.len(),
                Job::Cart { good, .. } | Job::Fetch { good, .. } => *good < goods,
                Job::Rescue { service, .. } => *service < services,
                Job::Round { loads, trail, .. } => {
                    loads.len() == goods && trail.iter().all(|&t| self.inside(t))
                }
            };
            let on_map = |x: i32, y: i32| self.inside((x.div_euclid(TILE), y.div_euclid(TILE)));
            job && w.id <= self.next_id
                && w.looks < adventure.walkers.len()
                && on_map(w.x, w.y)
                && on_map(w.prev_x, w.prev_y)
        };
        orders
            && self.totals.len() == goods
            && self.chapter <= adventure.chapters.len()
            && self.chapter_began <= self.tick
            && (0..=self.streak().map_or(0, |(_, n)| n)).contains(&self.streak)
            && self
                .distinctions
                .iter()
                .all(|&n| n > 0 && n <= self.chapter)
            && self.distinctions.windows(2).all(|pair| pair[0] < pair[1])
            && self.happenings.is_sound(adventure, self.rules.kinds.len())
            && self
                .world
                .is_sound(adventure, |id| self.buildings.contains_key(&id))
            && self
                .dangers
                .is_sound(adventure, |id| self.buildings.contains_key(&id))
            && self.war.is_sound(
                adventure,
                |tile| self.inside(tile),
                |id| self.buildings.contains_key(&id),
            )
            && self.buildings.iter().all(building)
            && self.walkers.iter().all(walker)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_loaded_town_goes_on_exactly_as_the_saved_one() {
        for roaming in [Roaming::Patrol, Roaming::Classic] {
            let mut town = eventful_town(roaming);
            let (x, y) = town.entrance();
            assert!(town.apply(&Command::Roadblock((x + 20, y))).is_ok());
            // At several moments, to catch walkers on every kind of errand.
            for _ in 0..12 {
                (0..517).for_each(|_| town.step());
                let mut loaded = Town::load(&town.save()).unwrap();
                assert_eq!(loaded.checksum(), town.checksum());
                let mut original = town.clone();
                (0..700).for_each(|_| (original.step(), loaded.step()).0);
                assert_eq!(loaded.checksum(), original.checksum());
            }
        }
    }

    #[test]
    fn a_town_saved_before_there_were_events_still_loads() {
        let town = eventful_town(Roaming::Patrol);
        let mut old: serde_json::Value = serde_json::from_str(&town.save()).unwrap();
        old.as_object_mut().unwrap().remove("happenings");
        old["adventure"].as_object_mut().unwrap().remove("events");
        let mut town = Town::load(&old.to_string()).unwrap();
        (0..2_000).for_each(|_| town.step());
        assert_eq!(town.news(), None);
    }

    #[test]
    fn damaged_towns_are_refused() {
        let mut town = eventful_town(Roaming::Patrol);
        (0..3_000).for_each(|_| town.step());
        let good: serde_json::Value = serde_json::from_str(&town.save()).unwrap();
        let load = |change: &dyn Fn(&mut serde_json::Value)| {
            let mut bad = good.clone();
            change(&mut bad);
            Town::load(&bad.to_string()).map(|_| ())
        };
        assert_eq!(load(&|_| {}), Ok(()));
        let changes: [&dyn Fn(&mut serde_json::Value); 11] = [
            &|v| v["save_format"] = 99.into(),
            &|v| v["buildings"]["1"]["kind"] = 99.into(),
            &|v| v["buildings"]["1"]["x"] = i32::MAX.into(),
            &|v| v["buildings"]["1"]["stock"] = serde_json::json!([]),
            &|v| v["buildings"]["1"]["level"] = 40.into(),
            &|v| v["buildings"]["1"] = v["buildings"]["2"].clone(),
            &|v| v["walkers"][0]["x"] = (-5000).into(),
            &|v| v["totals"] = serde_json::json!([]),
            &|v| v["happenings"]["times"] = serde_json::json!([]),
            &|v| v["happenings"]["changes"][0]["kinds"] = serde_json::json!([99]),
            &|v| v["roads"] = serde_json::json!([]),
        ];
        for (i, change) in changes.iter().enumerate() {
            assert!(load(change).is_err(), "change {i} was accepted");
        }
        assert!(Town::load("").is_err());
        assert!(Town::load(&town.save()[..2_000]).is_err());
    }
}
