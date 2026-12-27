//! Those who walk the roads on greater errands: builders, heroes, monsters and
//! traders.

use crate::events::{News, Omen};
use crate::town::{Building, Job, Tile, Town, Walker};
use crate::{Dir, TILE};
use content::{Deal, TICKS_PER_DAY, find};

/// What a walker at the centre of a tile does.
pub(crate) enum Next {
    Go(Dir),
    Stay,
    Gone,
}

/// Where monsters and those after them are, as this tick begins.
#[derive(Default)]
pub(crate) struct Hunt {
    /// By the walker's id.
    foes: Vec<(u32, Tile)>,
    /// By the id of the monster each is after.
    hunters: Vec<(u32, Tile)>,
}

fn place(w: &Walker) -> Tile {
    (w.x / TILE, w.y / TILE)
}

fn close(a: Tile, b: Tile) -> bool {
    (a.0 - b.0).abs() + (a.1 - b.1).abs() <= 1
}

impl Town {
    pub(crate) fn hunt(&self) -> Hunt {
        let mut hunt = Hunt::default();
        for w in &self.walkers {
            match w.job {
                Job::Monster { .. } => hunt.foes.push((w.id, place(w))),
                Job::Hero { foe: Some(foe), .. } => hunt.hunters.push((foe, place(w))),
                _ => {}
            }
        }
        hunt
    }

    pub(crate) fn next(&mut self, walker: &mut Walker, hunt: &Hunt) -> Next {
        let here = place(walker);
        let go = |way: Option<Dir>| way.map_or(Next::Gone, Next::Go);
        let id = walker.id;
        match &mut walker.job {
            Job::Hero { hero, foe } => {
                let at = foe.and_then(|foe| hunt.foes.iter().find(|(id, _)| *id == foe));
                match at {
                    Some(&(_, there)) if close(here, there) => return Next::Stay,
                    Some(&(_, there)) => {
                        if let Ok(Some(dir)) = self.way_to(here, &[there]) {
                            return Next::Go(dir);
                        }
                    }
                    None => {}
                }
                *foe = None;
                let hall = self.world.halls[*hero];
                go(hall.and_then(|hall| self.homewards(here, hall)))
            }
            Job::Ship {
                city,
                post,
                lane,
                returning,
            } => {
                let Some(at) = lane.iter().position(|&tile| tile == here) else {
                    return Next::Gone;
                };
                if !*returning && at + 1 == lane.len() {
                    if self
                        .buildings
                        .get(post)
                        .is_some_and(|b| self.kind(b).trades && self.connected(b))
                        && self.staffed(*post)
                    {
                        self.trade(*city, *post);
                    }
                    *returning = true;
                    return Next::Stay;
                }
                let next = if *returning {
                    at.checked_sub(1)
                } else {
                    Some(at + 1)
                };
                let Some(&target) = next.and_then(|i| lane.get(i)) else {
                    return Next::Gone;
                };
                go(Dir::ALL
                    .into_iter()
                    .find(|&d| crate::town::ahead(here, d) == target))
            }
            Job::Trader { city, to } => {
                if let Some(post) = *to {
                    match self.way(here, post) {
                        Ok(Some(dir)) => return Next::Go(dir),
                        Ok(None) => self.trade(*city, post),
                        Err(()) => {}
                    }
                    *to = None;
                }
                go(self.way_to(here, &[self.entrance()]).ok().flatten())
            }
            Job::Monster { .. } => self.prowl(id, &mut walker.job, here, hunt),
            _ => go(self.direct(walker)),
        }
    }

    // ---- Monsters and heroes ----

    /// It comes in by the road.
    pub(crate) fn rouse(&mut self, monster: usize) {
        let walkers = &self.rules.adventure.walkers;
        let looks = find(walkers, &self.rules.adventure.monsters[monster].walker);
        let job = Job::Monster {
            monster,
            prey: None,
            spent: 0,
            wounds: 0,
            wrecked: 0,
        };
        self.send(self.entrance(), looks.unwrap_or_default(), job);
        let does = Omen::Comes;
        self.happenings.tell(News::Monster { monster, does });
    }

    // ponytail: it keeps to the roads, so one that the player cuts off waits
    // where it is. Let it cross open ground if players make a trick of that.
    fn prowl(&mut self, id: u32, job: &mut Job, here: Tile, hunt: &Hunt) -> Next {
        let Job::Monster {
            monster,
            prey,
            spent,
            wounds,
            wrecked,
        } = job
        else {
            return Next::Gone;
        };
        let rules = self.rules.clone();
        let about = &rules.adventure.monsters[*monster];
        let long = about.days * TICKS_PER_DAY;
        let fights = |&(foe, at): &(u32, Tile)| foe == id && close(at, here);
        if hunt.hunters.iter().any(fights) {
            *wounds += 1;
            if *wounds < long {
                return Next::Stay;
            }
            let monster = *monster;
            self.world.beaten[monster] = self.world.beaten[monster].saturating_add(1);
            let does = Omen::Beaten;
            self.happenings.tell(News::Monster { monster, does });
            return Next::Gone;
        }
        if about.wrecks.is_some_and(|most| *wrecked >= most) {
            return match self.way_to(here, &[self.entrance()]) {
                Ok(Some(dir)) => Next::Go(dir),
                Ok(None) => {
                    let (monster, does) = (*monster, Omen::Leaves);
                    self.happenings.tell(News::Monster { monster, does });
                    Next::Gone
                }
                Err(()) => Next::Stay,
            };
        }
        match prey.map(|prey| self.way(here, prey)) {
            Some(Ok(Some(dir))) => return Next::Go(dir),
            Some(Ok(None)) => {
                *spent += 1;
                if *spent < long {
                    return Next::Stay;
                }
                if let Some(b) = prey.and_then(|prey| self.buildings.get(&prey)) {
                    self.remove((b.x, b.y));
                    *wrecked += 1;
                }
            }
            _ => {}
        }
        // Once a day is often enough to look for another.
        *spent = 0;
        *prey = None;
        if self.tick.is_multiple_of(TICKS_PER_DAY as u64) {
            let near = |(&id, b): (&u32, &Building)| self.connected(b).then_some(id);
            let all: Vec<u32> = self.buildings.iter().filter_map(near).collect();
            if !all.is_empty() {
                *prey = Some(all[self.rng.below(all.len() as u32) as usize]);
            }
        }
        Next::Stay
    }

    pub(crate) fn welcome_hero(&mut self, hero: usize) {
        let adventure = &self.rules.adventure;
        let about = &adventure.heroes[hero];
        let looks = find(&adventure.walkers, &about.walker).unwrap_or_default();
        let kind = find(&adventure.buildings, &about.hall);
        let works = |&(&id, b): &(&u32, &Building)| Some(b.kind) == kind && self.staffed(id);
        let hall = self.buildings.iter().find(works).map(|(&id, _)| id);
        self.world.halls[hero] = hall;
        self.send(self.entrance(), looks, Job::Hero { hero, foe: None });
    }

    /// Once a day: whoever is at home goes after a monster it can beat.
    pub(crate) fn send_heroes(&mut self) {
        let rules = self.rules.clone();
        let adventure = &rules.adventure;
        for (i, hero) in adventure.heroes.iter().enumerate() {
            let Some(hall) = self.world.halls[i] else {
                continue;
            };
            let Some(b) = self.buildings.get(&hall) else {
                self.world.halls[i] = None;
                continue;
            };
            let out = |w: &Walker| matches!(w.job, Job::Hero { hero, .. } if hero == i);
            if self.walkers.iter().any(out) || !self.staffed(hall) {
                continue;
            }
            let Some(&door) = self.doors(b).first() else {
                continue;
            };
            let foe = self.walkers.iter().find(|w| {
                let Job::Monster { monster, .. } = w.job else {
                    return false;
                };
                adventure.monsters[monster].heroes.contains(&hero.id)
                    && self.way_to(door, &[place(w)]).is_ok()
            });
            if let Some(foe) = foe.map(|w| w.id) {
                let looks = find(&adventure.walkers, &hero.walker).unwrap_or_default();
                let foe = Some(foe);
                self.send(door, looks, Job::Hero { hero: i, foe });
            }
        }
    }

    // ---- Traders and builders ----

    /// Search outward from every berth. An enclosed lake cannot receive traders.
    pub(crate) fn sea_lane(
        &self,
        (x, y): Tile,
        n: i32,
        water: usize,
        city: usize,
    ) -> Option<Vec<Tile>> {
        let mut queue = std::collections::VecDeque::new();
        let mut parent = std::collections::BTreeMap::new();
        for k in 0..n {
            let i = (k + city as i32) % n;
            for tile in [
                (x - 1, y + i),
                (x + n, y + i),
                (x + i, y - 1),
                (x + i, y + n),
            ] {
                if self.terrain(tile) == Some(water) {
                    parent.insert(tile, tile);
                    queue.push_back(tile);
                }
            }
        }
        let last = self.size() - 1;
        while let Some(tile @ (x, y)) = queue.pop_front() {
            if x == 0 || y == 0 || x == last || y == last {
                let mut lane = vec![tile];
                let mut at = tile;
                while parent[&at] != at {
                    at = parent[&at];
                    lane.push(at);
                }
                return Some(lane);
            }
            for d in Dir::ALL {
                let next = crate::town::ahead(tile, d);
                if self.terrain(next) == Some(water) && !parent.contains_key(&next) {
                    parent.insert(next, tile);
                    queue.push_back(next);
                }
            }
        }
        None
    }

    /// Once a day. A trader waits until there is a trading post to go to, and
    /// until the city thinks well enough of the town.
    pub(crate) fn send_traders(&mut self) {
        let rules = self.rules.clone();
        let adventure = &rules.adventure;
        for (i, city) in adventure.cities.iter().enumerate() {
            let due = self.world.cities[i].visit.is_some_and(|v| v <= self.tick);
            if !due || self.standing(i) < city.trades_from {
                continue;
            }
            let posts = self
                .buildings
                .iter()
                .filter(|&(&id, b)| self.kind(b).trades && self.staffed(id) && self.connected(b));
            // Where it can do the most, and the oldest of those.
            let posts = posts.filter_map(|(&id, b)| {
                let shore = adventure.buildings[b.kind]
                    .beside
                    .as_ref()
                    .and_then(|terrain| find(&adventure.terrain, terrain));
                let lane = match shore {
                    Some(water) if !adventure.terrain[water].buildable => {
                        Some(self.sea_lane((b.x, b.y), self.kind(b).size, water, i)?)
                    }
                    _ => None,
                };
                Some((self.dealings(i, id), std::cmp::Reverse(id), lane))
            });
            let Some((_, std::cmp::Reverse(post), lane)) = posts.max_by_key(|p| (p.0, p.1)) else {
                continue;
            };
            let months = city.months as u64 * rules.month as u64;
            self.world.cities[i].visit = Some(self.tick + months);
            let looks = find(&adventure.walkers, &city.walker).unwrap_or_default();
            if let Some(lane) = lane {
                self.send(
                    lane[0],
                    looks,
                    Job::Ship {
                        city: i,
                        post,
                        lane,
                        returning: false,
                    },
                );
                continue;
            }
            let job = Job::Trader {
                city: i,
                to: Some(post),
            };
            self.send(self.entrance(), looks, job);
        }
    }

    /// How much of this would change hands at this post.
    fn dealing(&self, city: usize, sells: bool, at: usize, deal: &Deal, post: u32) -> i32 {
        let good = find(&self.rules.adventure.goods, &deal.good).unwrap_or_default();
        let b = &self.buildings[&post];
        if !self.deals_in(city, sells, at) || !self.kind(b).stores[good] {
            return 0;
        }
        let most = match sells {
            true => self.free(post, good),
            false => b.stock[good],
        };
        most.min(deal.amount)
    }

    fn dealings(&self, city: usize, post: u32) -> i32 {
        let about = &self.rules.adventure.cities[city];
        [(&about.buys, false), (&about.sells, true)]
            .into_iter()
            .flat_map(|(deals, sells)| {
                let each = move |(i, deal)| self.dealing(city, sells, i, deal, post);
                deals.iter().enumerate().map(each)
            })
            .sum()
    }

    /// The city buys first, so that what it pays can go on what it sells.
    fn trade(&mut self, city: usize, post: u32) {
        let rules = self.rules.clone();
        let about = &rules.adventure.cities[city];
        let mut delivered = false;
        for (deals, sells) in [(&about.buys, false), (&about.sells, true)] {
            for (i, deal) in deals.iter().enumerate() {
                let mut amount = self.dealing(city, sells, i, deal, post);
                if sells && deal.price > 0 {
                    let most = i64::from(self.money.max(0)) * 10 / i64::from(deal.price);
                    amount = amount.min(most.try_into().unwrap_or(i32::MAX));
                }
                let good = find(&rules.adventure.goods, &deal.good).unwrap_or_default();
                let price = deal.price_of(amount);
                let Some(b) = self.buildings.get_mut(&post) else {
                    return;
                };
                if let Some(net) = self.world.surplus.get_mut(&city) {
                    *net = if sells {
                        net.saturating_sub(price)
                    } else {
                        net.saturating_add(price)
                    };
                }
                if sells {
                    delivered |= amount > 0;
                    b.stock[good] += amount;
                    self.totals[good].made += i64::from(amount);
                    self.money -= price;
                } else {
                    b.stock[good] -= amount;
                    self.totals[good].exported += i64::from(amount);
                    self.totals[good].used += i64::from(amount);
                    self.money = self.money.saturating_add(price);
                }
            }
        }
        if delivered && let Some(n) = self.world.shipments.get_mut(&city) {
            *n = n.saturating_add(1);
        }
    }

    /// Someone goes to the stores for what the site needs.
    pub(crate) fn send_builder(&mut self, id: u32) {
        if self.staffing(self.buildings[&id].kind) == content::Staffing::Closed {
            return;
        }
        let rules = self.rules.clone();
        let b = &self.buildings[&id];
        let (Some(site), Some(&door)) = (&rules.kinds[b.kind].site, self.doors(b).first()) else {
            return;
        };
        let away = |w: &Walker| matches!(w.job, Job::Fetch { home, .. } if home == id);
        if self.walkers.iter().any(away) {
            return;
        }
        let needed = (0..site.goods.len()).filter(|&good| self.free(id, good) > 0);
        let found = needed.into_iter().find_map(|good| {
            let from = self.store_with(door, good)?;
            Some((good, from))
        });
        if let Some((good, from)) = found {
            let job = Job::Fetch {
                home: id,
                from: Some(from),
                good,
                load: 0,
            };
            self.send(door, site.walker, job);
        }
    }
}
