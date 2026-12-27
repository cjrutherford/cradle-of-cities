//! What happens as time passes.

use crate::rules::{GoodId, Need};
use crate::town::{Building, FAR, Job, Tile, Town, Walker};
use crate::venture::Next;
use crate::{Dir, Rng, TILE};
use content::{Staffing, TICKS_PER_DAY};
use std::cmp::Ordering;

/// A month's money.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Books {
    pub tax: i32,
    pub wages: i32,
}

impl Books {
    pub fn left(self) -> i32 {
        self.tax.saturating_sub(self.wages)
    }
}

impl Building {
    /// Parts done per tick, out of [`Town::effort`]. A building without jobs
    /// runs by itself.
    fn pace(&self, jobs: i32) -> i32 {
        if jobs == 0 { 1 } else { self.workers }
    }
}

impl Town {
    /// A moment passes: in the town, or in a battle that it waits for.
    pub fn step(&mut self) {
        if self.choosing_colony() || !self.fight_afield() {
            return;
        }
        if self.tick == 0 {
            self.remember(0, 0);
        }
        self.tick += 1;
        if self.tick.is_multiple_of(self.rules.month as u64) {
            let Books { tax, wages } = self.books();
            self.money = self.money.saturating_add(tax).saturating_sub(wages);
            self.remember(tax, wages);
        }
        let day = TICKS_PER_DAY as u64;
        if self.tick.is_multiple_of(day) {
            self.share_workers();
            self.review_houses();
            // Before anyone new takes the room that is left.
            self.move_out();
            if self.draws_settlers() {
                self.send_settlers();
            }
            self.send_heroes();
            self.send_traders();
        }
        self.pass_month();
        let ids: Vec<u32> = self.buildings.keys().copied().collect();
        for id in ids {
            if self.kind(&self.buildings[&id]).is_home() {
                self.live(id);
                continue;
            }
            if !self.is_built(id) {
                if (self.tick + u64::from(id)).is_multiple_of(day) {
                    self.send_builder(id);
                    self.advance_site(id);
                }
                continue;
            }
            self.make(id);
            self.rest(id);
            // Once a day each, spread out so that no tick has to do them all.
            if (self.tick + u64::from(id)).is_multiple_of(day) && self.staffed(id) {
                self.send_cart(id);
                self.send_fetcher(id);
                self.send_round(id);
                self.send_rescue(id);
            }
        }
        let hunt = self.hunt();
        for mut walker in std::mem::take(&mut self.walkers) {
            (walker.prev_x, walker.prev_y) = (walker.x, walker.y);
            let centred = walker.x % TILE == TILE / 2 && walker.y % TILE == TILE / 2;
            if centred {
                match self.next(&mut walker, &hunt) {
                    Next::Go(dir) => walker.dir = dir,
                    Next::Stay => {
                        self.walkers.push(walker);
                        continue;
                    }
                    Next::Gone => continue,
                }
            }
            let (dx, dy) = walker.dir.delta();
            let speed = self.rules.speeds[walker.looks];
            walker.x += dx * speed;
            walker.y += dy * speed;
            self.walkers.push(walker);
        }
        self.fight();
        if self.tick.is_multiple_of(day) {
            self.threaten();
            self.wage_war();
            self.happen();
            self.judge();
        }
    }

    // ---- People ----

    /// Whether a service still counts for this home.
    pub(crate) fn has_service(&self, b: &Building, service: usize) -> bool {
        b.served[service].is_some_and(|t| self.tick - t <= self.rules.service_ticks[service])
    }

    /// Whether a home has this now.
    pub fn met(&self, b: &Building, need: Need) -> bool {
        match need {
            Need::Service(service) => self.has_service(b, service),
            Need::Appeal(amount) => self.appeal(b) >= amount,
            Need::Good(good, percent) => {
                let stock = i64::from(b.stock[good]);
                let month = i64::from(self.rules.adventure.goods[good].monthly_use);
                stock > 0 && stock * 10_000 >= i64::from(b.people) * month * i64::from(percent)
            }
        }
    }

    /// The best level whose needs are all met.
    pub fn deserved_level(&self, b: &Building) -> usize {
        let levels = &self.kind(b).levels;
        let met = |l: &usize| levels[*l].needs.iter().all(|&n| self.met(b, n));
        match b.people {
            0 => 0,
            _ => (1..levels.len()).take_while(met).last().unwrap_or(0),
        }
    }

    /// Room for a good. Homes keep two months of what they need, and of what
    /// they would need to grow.
    pub fn room(&self, b: &Building, good: GoodId) -> i32 {
        let kind = self.kind(b);
        let Some(level) = kind.levels.get(b.level) else {
            return kind.room[good];
        };
        let next = kind.levels.get(b.level + 1).unwrap_or(level);
        let wanted = |n: &Need| matches!(n, Need::Good(g, _) if *g == good);
        if b.people == 0 || !next.needs.iter().any(wanted) {
            return 0;
        }
        let month = self.rules.adventure.goods[good].monthly_use;
        (level.room * month * 2 + 99) / 100
    }

    /// What all homes use of a good in a month.
    pub fn eaten(&self, good: GoodId) -> i32 {
        let homes = self.buildings.values().filter(|b| self.room(b, good) > 0);
        let homes = homes.filter(|b| self.kind(b).is_home());
        let people: i32 = homes.map(|b| b.people).sum();
        let each = i64::from(self.rules.adventure.goods[good].monthly_use);
        (i64::from(people) * each / 100) as i32
    }

    /// What comes of a good in a month with the workers there are now, as long
    /// as nothing runs out and there is room for it.
    pub fn harvest(&self, good: GoodId) -> i32 {
        self.monthly_batches(|m| (m.good == good).then_some(m.amount))
    }

    /// Inputs needed to run workshops at the same pace assumed by harvest.
    /// This is a forecast, independent of current stocks and actual deliveries.
    pub fn workshop_demand(&self, good: GoodId) -> i32 {
        self.monthly_batches(|m| m.uses.iter().find(|&&(g, _)| g == good).map(|&(_, n)| n))
    }

    fn monthly_batches(&self, quantity: impl Fn(&crate::rules::Makes) -> Option<i32>) -> i32 {
        let all = self.buildings.iter().filter_map(|(&id, b)| {
            let kind = self.kind(b);
            let makes = kind.makes.as_ref()?;
            let amount = quantity(makes)?;
            let worth = i64::from(b.pace(kind.jobs) * b.ground) * i64::from(self.output(b.kind));
            let done = worth * i64::from(self.rules.month) * i64::from(amount);
            let batch = kind.jobs.max(1) * kind.size * kind.size * makes.ticks;
            // In hundredths, so that small makers add up.
            self.is_built(id).then(|| done / i64::from(batch))
        });
        (all.sum::<i64>() / 100) as i32
    }

    /// What would come in and go out if the month ended now.
    pub fn books(&self) -> Books {
        let mut tax = 0;
        let mut workers = 0;
        for b in self.buildings.values() {
            workers += i64::from(b.workers);
            let paid = |service| self.has_service(b, service);
            if let Some(level) = self.kind(b).levels.get(b.level)
                && self.rules.tax_service.is_none_or(paid)
            {
                tax += level.tax * b.people / level.room;
            }
        }
        let wages = workers * i64::from(self.rules.adventure.rules.wages) / 10;
        Books {
            tax,
            wages: wages.try_into().unwrap_or(i32::MAX),
        }
    }

    /// The kinds that come first are filled first. Where workers run short,
    /// every workplace in the same turn gets the same share.
    pub(crate) fn share_workers(&mut self) {
        let mut left = self.labour().0;
        for turn in Staffing::ALL {
            let (mut jobs, mut open) = (0, Vec::new());
            for (&id, b) in &self.buildings {
                if self.staffing(b.kind) == turn {
                    let jobs_here = self.jobs(id, b);
                    open.push((id, jobs, jobs + jobs_here));
                    jobs += jobs_here;
                }
            }
            let filled = left.min(jobs);
            left -= filled;
            // Running totals, so that rounding neither adds nor loses anyone.
            let share =
                |upto: i32| (i64::from(upto) * i64::from(filled) / i64::from(jobs.max(1))) as i32;
            for (id, from, to) in open {
                if let Some(b) = self.buildings.get_mut(&id) {
                    b.workers = share(to) - share(from);
                }
            }
        }
    }

    /// Room for more people, less those on their way. None without a road.
    pub(crate) fn beds(&self, id: u32) -> i32 {
        let b = &self.buildings[&id];
        let Some(level) = self.kind(b).levels.get(b.level) else {
            return 0;
        };
        let coming = self.walkers.iter().map(|w| match w.job {
            Job::Settle { house, people } if house == id => people,
            _ => 0,
        });
        let free = level.room - b.people - coming.sum::<i32>();
        if free > 0 && self.connected(b) {
            free
        } else {
            0
        }
    }

    /// One group a day, to the oldest home with room.
    fn send_settlers(&mut self) {
        let room = self.buildings.keys().find_map(|&id| {
            let free = self.beds(id);
            (free > 0).then_some((id, free))
        });
        if let Some((house, free)) = room {
            let people = free.min(self.rules.adventure.rules.settlers_at_once);
            let looks = self.rules.settler;
            self.send(self.entrance(), looks, Job::Settle { house, people });
        }
    }

    fn review_houses(&mut self) {
        let rules = self.rules.clone();
        let wanted: Vec<(u32, usize)> = (self.buildings.iter())
            .filter(|(_, b)| self.kind(b).is_home())
            .map(|(&id, b)| (id, self.deserved_level(b)))
            .collect();
        for (id, wanted) in wanted {
            let Some(b) = self.buildings.get_mut(&id) else {
                continue;
            };
            b.trend = match wanted.cmp(&b.level) {
                Ordering::Greater => b.trend.max(0) + 1,
                Ordering::Equal => 0,
                Ordering::Less => b.trend.min(0) - 1,
            };
            if b.trend >= rules.adventure.rules.days_to_grow {
                b.level += 1;
                b.trend = 0;
            } else if b.trend <= -rules.adventure.rules.days_to_shrink {
                b.level -= 1;
                b.trend = 0;
            }
        }
    }

    /// Those a home has no room for since it shrank move to another, one group a
    /// day, or out of town if every home is full.
    pub(crate) fn move_out(&mut self) {
        let crowded: Vec<(u32, i32)> = (self.buildings.keys())
            .map(|&id| (id, self.crowded_out(id)))
            .filter(|&(_, people)| people > 0)
            .collect();
        for (id, too_many) in crowded {
            let door = self.doors(&self.buildings[&id]).first().copied();
            let gone = match door {
                Some(door) => self.send_away(door, too_many),
                None => too_many.min(self.rules.adventure.rules.settlers_at_once),
            };
            if let Some(b) = self.buildings.get_mut(&id) {
                b.people -= gone;
            }
        }
    }

    /// One group of these people goes from here to the nearest home with room, or
    /// out of town. Returns how many they are.
    pub(crate) fn send_away(&mut self, door: Tile, people: i32) -> i32 {
        let people = people.min(self.rules.adventure.rules.settlers_at_once);
        let (people, job) = match self.vacancy(door) {
            Some((house, free)) => {
                let people = people.min(free);
                (people, Job::Settle { house, people })
            }
            None => (people, Job::Leave { people }),
        };
        self.send(door, self.rules.settler, job);
        people
    }

    /// The nearest home by road with room for more, and how much.
    fn vacancy(&self, from: Tile) -> Option<(u32, i32)> {
        let homes = self.buildings.keys().copied();
        let free: Vec<u32> = homes.filter(|&id| self.beds(id) > 0).collect();
        let house = self.nearest(from, &free)?;
        Some((house, self.beds(house)))
    }

    /// How many people this home no longer has room for.
    pub fn crowded_out(&self, id: u32) -> i32 {
        let over = |b: &Building| {
            let level = self.kind(b).levels.get(b.level);
            level.map_or(0, |level| (b.people - level.room).max(0))
        };
        self.buildings.get(&id).map_or(0, over)
    }

    /// Uses up what is in the larder.
    fn live(&mut self, id: u32) {
        let rules = self.rules.clone();
        let Some(b) = self.buildings.get_mut(&id) else {
            return;
        };
        for (good, about) in rules.adventure.goods.iter().enumerate() {
            if b.stock[good] == 0 {
                b.used[good] = 0;
                continue;
            }
            let one = i64::from(rules.month) * 100;
            let used = i64::from(b.used[good]) + i64::from(b.people) * i64::from(about.monthly_use);
            let gone = (used / one).min(i64::from(b.stock[good]));
            b.stock[good] -= gone as i32;
            b.used[good] = (used % one) as i32;
            self.totals[good].used += gone;
        }
    }

    // ---- Work ----

    pub(crate) fn staffed(&self, id: u32) -> bool {
        let staffed = |b: &Building| b.workers > 0 || self.kind(b).jobs == 0;
        self.is_built(id)
            && self.struck(id).is_none()
            && self.buildings.get(&id).is_some_and(staffed)
    }

    /// The first ingredient there is too little of for another batch.
    pub(crate) fn lacks(&self, b: &Building) -> Option<GoodId> {
        let uses = self.kind(b).makes.iter().flat_map(|m| &m.uses);
        let mut short = uses.filter(|&&(good, amount)| b.stock[good] < amount);
        short.next().map(|&(good, _)| good)
    }

    fn make(&mut self, id: u32) {
        let rules = self.rules.clone();
        let b = &self.buildings[&id];
        let kind = &rules.kinds[b.kind];
        let Some(makes) = &kind.makes else { return };
        if self.lacks(b).is_some() || b.stock[makes.good] + makes.amount > kind.room[makes.good] {
            return;
        }
        let worth = self.worth(b.kind);
        let Some(b) = self.buildings.get_mut(&id) else {
            return;
        };
        b.made += b.pace(kind.jobs) * b.ground * worth;
        let batch = kind.jobs.max(1) * kind.size * kind.size * makes.ticks;
        if b.made < batch {
            return;
        }
        b.made -= batch;
        b.stock[makes.good] += makes.amount;
        self.totals[makes.good].made += i64::from(makes.amount);
        if let Some(count) = self.world.produced.get_mut(&makes.good) {
            *count = count.saturating_add(makes.amount);
        }
        for &(good, amount) in &makes.uses {
            b.stock[good] -= amount;
            self.totals[good].used += i64::from(amount);
        }
    }

    fn rest(&mut self, id: u32) {
        let rules = self.rules.clone();
        if let Some(b) = self.buildings.get_mut(&id)
            && let Some(round) = &rules.kinds[b.kind].round
        {
            let jobs = rules.kinds[b.kind].jobs;
            let ready = jobs.max(1) * round.rest_ticks;
            b.rested = (b.rested + b.pace(jobs)).min(ready);
        }
    }

    /// Room for a good, less what is already on its way.
    pub(crate) fn free(&self, id: u32, good: GoodId) -> i32 {
        let Some(b) = self.buildings.get(&id) else {
            return 0;
        };
        let coming = self.walkers.iter().map(|w| match &w.job {
            &Job::Cart {
                to, good: g, load, ..
            } if to == Some(id) && g == good => load,
            &Job::Fetch {
                home,
                good: g,
                load,
                ..
            } if home == id && g == good => load,
            // Whoever comes back from a round returns what is left.
            Job::Round { home, loads, .. } if *home == id => loads[good],
            _ => 0,
        });
        let space = match self.site(id) {
            Some(missing) => missing[good],
            None => self.space(id, b, good) - b.stock[good],
        };
        (space - coming.sum::<i32>()).max(0)
    }

    /// Whether any home uses this good, or would to grow.
    pub(crate) fn wanted(&self, good: GoodId) -> bool {
        let mut buildings = self.buildings.values();
        buildings.any(|b| self.kind(b).is_home() && self.room(b, good) > 0)
    }

    /// Whether a trip is worth it: room for a full load, or for half of all
    /// that fits.
    fn worthwhile(&self, id: u32, good: GoodId, load: i32) -> bool {
        let half = (self.buildings.get(&id)).map_or(0, |b| self.space(id, b, good) / 2);
        self.free(id, good) >= load.min(half).max(1)
    }

    /// The nearest of these buildings by road.
    pub(crate) fn nearest(&self, from: Tile, among: &[u32]) -> Option<u32> {
        // Most days nobody needs anything, so do not search for nothing.
        if among.is_empty() {
            return None;
        }
        let steps = self.distances(&[from], true);
        let near = among.iter().filter_map(|&id| {
            let doors = self.doors(&self.buildings[&id]).into_iter();
            let nearest = doors.map(|t| steps[self.index(t)]).min()?;
            (nearest != FAR).then_some((nearest, id))
        });
        near.min().map(|(_, id)| id)
    }

    /// Where a cart from here should go. Whoever makes something from the
    /// good comes before whoever only stores it.
    pub(crate) fn taker(&self, from: Tile, good: GoodId, load: i32) -> Option<u32> {
        [false, true].into_iter().find_map(|stores| {
            let open = self.buildings.iter().filter(|&(&id, b)| {
                let kind = self.kind(b);
                kind.takes[good]
                    && kind.stores[good] == stores
                    && self.staffed(id)
                    && self.worthwhile(id, good, load)
            });
            let open: Vec<u32> = open.map(|(&id, _)| id).collect();
            self.nearest(from, &open)
        })
    }

    fn send_cart(&mut self, id: u32) {
        let rules = self.rules.clone();
        let b = &self.buildings[&id];
        let Some(makes) = &rules.kinds[b.kind].makes else {
            return;
        };
        let good = makes.good;
        let away = |w: &Walker| matches!(w.job, Job::Cart { home, .. } if home == id);
        let load = b.stock[good].min(makes.load);
        if load == 0 || self.walkers.iter().any(away) {
            return;
        }
        let Some(&door) = self.doors(b).first() else {
            return;
        };
        let Some(taker) = self.taker(door, good, load) else {
            return;
        };
        let load = load.min(self.free(taker, good));
        self.take(id, good, load);
        let to = Some(taker);
        let home = id;
        self.send(
            door,
            makes.walker,
            Job::Cart {
                home,
                to,
                good,
                load,
            },
        );
    }

    pub(crate) fn send_fetcher(&mut self, id: u32) {
        let rules = self.rules.clone();
        let b = &self.buildings[&id];
        let Some(fetches) = &rules.kinds[b.kind].fetches else {
            return;
        };
        let away = |w: &Walker| matches!(w.job, Job::Fetch { home, .. } if home == id);
        let Some(&door) = self.doors(b).first() else {
            return;
        };
        if self.walkers.iter().any(away) {
            return;
        }
        // What runs out soonest comes first, not what there is least of: people
        // go through far more food than oil.
        let mut goods = fetches.goods.clone();
        goods.sort_by_key(|&g| {
            let eaten = rules.adventure.goods[g].monthly_use.max(1);
            i64::from(b.stock[g]) * 1_000 / i64::from(eaten)
        });
        for good in goods {
            if !self.wanted(good) || !self.worthwhile(id, good, fetches.load) {
                continue;
            }
            if let Some(from) = self.store_with(door, good) {
                let job = Job::Fetch {
                    home: id,
                    from: Some(from),
                    good,
                    load: 0,
                };
                return self.send(door, fetches.walker, job);
            }
        }
    }

    /// The nearest building that others can fetch this from now. A trading post
    /// keeps what the town has agreed to sell.
    pub(crate) fn store_with(&self, from: Tile, good: GoodId) -> Option<u32> {
        let has = |&(&id, b): &(&u32, &Building)| {
            let kept = self.kind(b).trades && self.is_sold(good);
            self.kind(b).stores[good] && b.stock[good] > 0 && self.staffed(id) && !kept
        };
        let stocked: Vec<u32> = self.buildings.iter().filter(has).map(|(&i, _)| i).collect();
        self.nearest(from, &stocked)
    }

    fn send_round(&mut self, id: u32) {
        let rules = self.rules.clone();
        let b = &self.buildings[&id];
        let kind = &rules.kinds[b.kind];
        let Some(round) = &kind.round else { return };
        let away = |w: &Walker| matches!(w.job, Job::Round { home, .. } if home == id);
        let empty = round.services.is_empty() && round.goods.iter().all(|&g| b.stock[g] == 0);
        if b.rested < kind.jobs.max(1) * round.rest_ticks || empty || self.walkers.iter().any(away)
        {
            return;
        }
        let Some(&door) = self.doors(b).first() else {
            return;
        };
        let mut loads = vec![0; b.stock.len()];
        for &good in &round.goods {
            loads[good] = b.stock[good].min(round.load);
        }
        for (good, load) in loads.iter().enumerate() {
            self.take(id, good, *load);
        }
        if let Some(b) = self.buildings.get_mut(&id) {
            b.rested = 0;
        }
        let job = Job::Round {
            home: id,
            loads,
            trail: Vec::new(),
            returning: false,
        };
        self.send(door, round.walker, job);
    }

    fn take(&mut self, id: u32, good: GoodId, load: i32) {
        if let Some(b) = self.buildings.get_mut(&id) {
            b.stock[good] -= load;
        }
    }

    /// The load is lost only if the building is gone.
    fn put(&mut self, id: u32, good: GoodId, load: i32) {
        if self.site(id).is_some() {
            return self.build_with(id, good, load);
        }
        match self.buildings.get_mut(&id) {
            Some(b) => b.stock[good] += load,
            None => self.totals[good].lost += i64::from(load),
        }
    }

    // ---- Walkers ----

    pub(crate) fn send(&mut self, from: Tile, looks: usize, job: Job) {
        let (x, y) = (from.0 * TILE + TILE / 2, from.1 * TILE + TILE / 2);
        let id = self.new_id();
        self.walkers.push(Walker {
            id,
            looks,
            x,
            y,
            prev_x: x,
            prev_y: y,
            dir: Dir::East,
            job,
        });
    }

    /// What a walker at the centre of a tile does next. `None` when it is done.
    pub(crate) fn direct(&mut self, walker: &mut Walker) -> Option<Dir> {
        let here = (walker.x / TILE, walker.y / TILE);
        match &mut walker.job {
            &mut Job::Settle { house, people } => {
                let way = self.way(here, house);
                let rules = self.rules.clone();
                if way == Ok(None)
                    && let Some(b) = self.buildings.get_mut(&house)
                {
                    let room = rules.kinds[b.kind].levels[b.level].room;
                    let stay = people.min(room - b.people).max(0);
                    b.people += stay;
                    if stay < people {
                        // It shrank while they were on their way.
                        let people = people - stay;
                        walker.job = match self.vacancy(here) {
                            // Should they be too many there, some go on again.
                            Some((house, _)) => Job::Settle { house, people },
                            None => Job::Leave { people },
                        };
                        return self.direct(walker);
                    }
                }
                way.ok().flatten()
            }
            Job::Cart {
                home,
                to,
                good,
                load,
            } => {
                if let Some(taker) = *to {
                    match self.way(here, taker) {
                        Ok(Some(dir)) => return Some(dir),
                        Ok(None) => {
                            let b = &self.buildings[&taker];
                            let given = (self.room(b, *good) - b.stock[*good]).clamp(0, *load);
                            self.put(taker, *good, given);
                            *load -= given;
                            *to = None;
                        }
                        Err(()) => *to = None,
                    }
                }
                let way = self.homewards(here, *home);
                if way.is_none() {
                    self.put(*home, *good, *load);
                }
                way
            }
            Job::Fetch {
                home,
                from,
                good,
                load,
            } => {
                if let Some(store) = *from {
                    match self.way(here, store) {
                        Ok(Some(dir)) => return Some(dir),
                        Ok(None) => {
                            let most = self.fetch_load(*home).min(self.free(*home, *good));
                            *load = self.buildings[&store].stock[*good].min(most);
                            self.take(store, *good, *load);
                            *from = None;
                        }
                        Err(()) => *from = None,
                    }
                }
                let way = self.homewards(here, *home);
                if way.is_none() {
                    self.put(*home, *good, *load);
                }
                way
            }
            Job::Round {
                home,
                loads,
                trail,
                returning,
            } => {
                let rules = self.rules.clone();
                let kind = self.buildings.get(home).map(|b| &rules.kinds[b.kind]);
                if let Some(round) = kind.and_then(|k| k.round.as_ref()) {
                    self.serve(here, round, loads);
                    trail.push(here);
                    let done = round.services.is_empty() && loads.iter().all(|&l| l == 0);
                    *returning |= trail.len() > round.tiles || done || !self.is_road(here);
                } else {
                    *returning = true;
                }
                if !*returning {
                    let mut rng: Rng = self.rng.clone();
                    let way = self.roam(&mut rng, trail, walker.dir);
                    self.rng = rng;
                    if way.is_some() {
                        return way;
                    }
                    *returning = true;
                }
                let way = self.homewards(here, *home);
                if way.is_none() {
                    for (good, load) in loads.iter().enumerate() {
                        self.put(*home, good, *load);
                    }
                }
                way
            }
            Job::Rescue { home, to, service } => {
                if let Some(struck) = *to {
                    match self.way(here, struck) {
                        Ok(Some(dir)) => return Some(dir),
                        Ok(None) => self.rescue(struck, *service),
                        Err(()) => {}
                    }
                    *to = None;
                }
                self.homewards(here, *home)
            }
            Job::Leave { .. } => self.way_to(here, &[self.entrance()]).ok().flatten(),
            Job::Hero { .. } | Job::Monster { .. } | Job::Trader { .. } | Job::Ship { .. } => None,
        }
    }

    fn fetch_load(&self, id: u32) -> i32 {
        let load = |b: &Building| match (&self.kind(b).site, &self.kind(b).fetches) {
            (Some(site), _) if !self.is_built(id) => Some(site.load),
            (_, fetches) => fetches.as_ref().map(|f| f.load),
        };
        self.buildings.get(&id).and_then(load).unwrap_or(0)
    }

    /// Gives every home near this tile what it has room for.
    fn serve(&mut self, here: Tile, round: &crate::rules::Round, loads: &mut [i32]) {
        for house in self.houses_near(here) {
            for &good in &round.goods {
                let b = &self.buildings[&house];
                let given = (self.room(b, good) - b.stock[good]).clamp(0, loads[good]);
                loads[good] -= given;
                self.put(house, good, given);
            }
            if let Some(b) = self.buildings.get_mut(&house) {
                for &good in &round.goods {
                    b.offered[good] = Some(self.tick);
                }
                for &service in &round.services {
                    b.served[service] = Some(self.tick);
                }
            }
        }
        for &service in &round.services {
            self.guard(here, service);
        }
    }

    /// The next step home, or `None` on arrival or if there is no way.
    pub(crate) fn homewards(&self, here: Tile, home: u32) -> Option<Dir> {
        self.way(here, home).ok().flatten()
    }

    /// In buildings and in walkers' hands.
    pub fn present(&self, good: GoodId) -> i64 {
        let kept: i32 = self.buildings.values().map(|b| b.stock[good]).sum();
        let carried = self.walkers.iter().map(|w| match &w.job {
            Job::Cart { good: g, load, .. } | Job::Fetch { good: g, load, .. } if *g == good => {
                *load
            }
            Job::Round { loads, .. } => loads[good],
            _ => 0,
        });
        i64::from(kept) + i64::from(carried.sum::<i32>())
    }
}
