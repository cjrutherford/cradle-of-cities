//! The playable town: roads, housing, jobs, and food from field to table.
//!
//! The only input is [`Town::apply`]. The same commands at the same ticks give
//! the same town on every platform, and undoing a command is the same as never
//! having sent it.

use crate::{Dir, Rng, TILE, WALK_SPEED};
use std::collections::{BTreeMap, VecDeque};
use std::hash::{Hash, Hasher};

pub type Tile = (i32, i32);

pub const MONTH: u64 = 800;
/// Tiles a delivery walker roams before taking the shortest way home.
pub const RANGE: usize = 40;
/// Houses use roads up to this many tiles away. Other buildings must touch one.
const HOUSE_REACH: i32 = 2;
const START_MONEY: i32 = 1_000;
const ROAD_COST: i32 = 4;
const ROADBLOCK_COST: i32 = 4;
/// Of every five people, this many work.
const WORKERS_IN_FIVE: i32 = 2;
/// Food is counted in portions: what one person eats in a month.
const HARVEST: i32 = 50;
const HARVEST_TICKS: i32 = 400;
const CART_LOAD: i32 = 50;
const BASKET_LOAD: i32 = 300;
/// Pause between deliveries when fully staffed.
const REST_TICKS: i32 = 60;
const FAR: u16 = u16::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    House,
    Farm,
    Granary,
}

impl Kind {
    pub const ALL: [Kind; 3] = [Kind::House, Kind::Farm, Kind::Granary];

    pub fn size(self) -> i32 {
        [2, 3, 4][self as usize]
    }

    pub fn cost(self) -> i32 {
        [10, 60, 100][self as usize]
    }

    pub fn jobs(self) -> i32 {
        [0, 10, 8][self as usize]
    }

    fn reach(self) -> i32 {
        if self == Kind::House { HOUSE_REACH } else { 1 }
    }
}

/// Room for people at each house level.
pub const HOUSE_ROOM: [i32; 3] = [8, 16, 24];
/// Monthly tax from a full house at each level.
const HOUSE_TAX: [i32; 3] = [0, 4, 12];
pub const TOP_LEVEL: usize = HOUSE_ROOM.len() - 1;

/// `x`, `y` is the corner nearest the map origin.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Building {
    pub kind: Kind,
    pub x: i32,
    pub y: i32,
    pub workers: i32,
    /// Food in the larder, waiting for a cart, or in store.
    pub stock: i32,
    /// Houses only.
    pub level: usize,
    pub people: i32,
    /// Towards the next harvest, delivery or portion eaten.
    progress: i32,
    /// Checks in a row that said grow (positive) or shrink (negative).
    trend: i32,
    last_visit: Option<u64>,
}

impl Building {
    /// Food a farm or granary has room for, or a house keeps in the larder.
    pub fn capacity(&self) -> i32 {
        match self.kind {
            Kind::House if self.people == 0 => 0,
            Kind::House => HOUSE_ROOM[self.level] * 2,
            Kind::Farm => 100,
            Kind::Granary => 800,
        }
    }

    fn deserved_level(&self) -> usize {
        match self.stock {
            _ if self.people == 0 => 0,
            0 => 0,
            food if food * 2 < self.people => 1,
            _ => 2,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Job {
    Settle {
        house: u32,
        people: i32,
    },
    /// `to` is `None` on the way back to the farm.
    Cart {
        farm: u32,
        to: Option<u32>,
        load: i32,
    },
    /// `trail` is where this trip has been, oldest first.
    Deliver {
        granary: u32,
        load: i32,
        trail: Vec<Tile>,
    },
}

/// Position is in sub-tile units and measured to the walker's centre.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Walker {
    pub id: u32,
    pub x: i32,
    pub y: i32,
    pub prev_x: i32,
    pub prev_y: i32,
    pub dir: Dir,
    pub job: Job,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cover {
    Empty,
    Road,
    /// A road that delivery walkers will not roam past.
    Roadblock,
    Building(u32),
}

/// How a delivery walker chooses at a junction. Set by the adventure.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Roaming {
    /// The exit it walked longest ago, so every trip takes the same route.
    Patrol,
    /// A seeded random exit.
    Classic,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Road(Vec<Tile>),
    Roadblock(Tile),
    Build(Kind, Tile),
    Remove(Vec<Tile>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    OffMap,
    Occupied,
    NeedsMeadow,
    NeedsRoad,
    NoMoney,
    NothingThere,
    /// The road settlers arrive by.
    Entrance,
}

/// What most holds a building back, for the player to act on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    NoRoad,
    AwaitingSettlers,
    /// No delivery walker has come by for months.
    NoDeliveries,
    /// Walkers come by, but the larder is empty.
    Hungry,
    /// Fed, but too little at a time to grow further.
    LowFood,
    /// Has what it needs and is about to grow.
    Improving,
    Thriving,
    NoWorkers,
    FewWorkers,
    NoGranary,
    GranariesFull,
    NothingStored,
    Working,
}

/// All food ever grown is eaten, lost, or still somewhere in the town.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Totals {
    pub grown: i64,
    pub eaten: i64,
    pub lost: i64,
}

#[derive(Clone, Hash)]
pub struct Town {
    size: i32,
    roaming: Roaming,
    meadow: Vec<bool>,
    cover: Vec<Cover>,
    /// Steps along roads from the entrance, or `FAR`.
    from_entrance: Vec<u16>,
    buildings: BTreeMap<u32, Building>,
    walkers: Vec<Walker>,
    money: i32,
    totals: Totals,
    next_id: u32,
    rng: Rng,
    tick: u64,
}

impl Town {
    /// Open country with patches of meadow and a short road in from the west.
    pub fn new(size: i32, seed: u64, roaming: Roaming) -> Self {
        assert!((16..=256).contains(&size), "unsupported map size {size}");
        let mut rng = Rng::new(seed);
        let tiles = (size * size) as usize;
        let mut meadow = vec![false; tiles];
        for _ in 0..size / 6 {
            let mut near = || rng.below(size as u32) as i32;
            let (cx, cy) = (near(), near());
            let r = 3 + rng.below(3) as i32;
            for i in 0..size * size {
                let (dx, dy) = (i % size - cx, i / size - cy);
                meadow[i as usize] |= dx * dx + dy * dy <= r * r;
            }
        }
        let mut town = Self {
            size,
            roaming,
            meadow,
            cover: vec![Cover::Empty; tiles],
            from_entrance: Vec::new(),
            buildings: BTreeMap::new(),
            walkers: Vec::new(),
            money: START_MONEY,
            totals: Totals::default(),
            next_id: 0,
            rng,
            tick: 0,
        };
        for x in 0..size / 4 {
            let at = town.index((x, town.entrance().1));
            town.cover[at] = Cover::Road;
        }
        town.roads_changed();
        town
    }

    pub fn size(&self) -> i32 {
        self.size
    }

    pub fn ticks(&self) -> u64 {
        self.tick
    }

    pub fn money(&self) -> i32 {
        self.money
    }

    pub fn totals(&self) -> Totals {
        self.totals
    }

    pub fn roaming(&self) -> Roaming {
        self.roaming
    }

    pub fn walkers(&self) -> &[Walker] {
        &self.walkers
    }

    pub fn buildings(&self) -> impl Iterator<Item = (u32, &Building)> {
        self.buildings.iter().map(|(&id, b)| (id, b))
    }

    pub fn building(&self, id: u32) -> Option<&Building> {
        self.buildings.get(&id)
    }

    pub fn people(&self) -> i32 {
        self.buildings.values().map(|b| b.people).sum()
    }

    /// People able to work, and the jobs open to them.
    pub fn labour(&self) -> (i32, i32) {
        let jobs = self.buildings.values().filter(|b| self.connected(b));
        let jobs = jobs.map(|b| b.kind.jobs()).sum();
        (self.people() * WORKERS_IN_FIVE / 5, jobs)
    }

    /// Food in all granaries.
    pub fn stored(&self) -> i32 {
        let granaries = self.buildings.values().filter(|b| b.kind == Kind::Granary);
        granaries.map(|b| b.stock).sum()
    }

    pub fn entrance(&self) -> Tile {
        (0, self.size / 2)
    }

    fn inside(&self, (x, y): Tile) -> bool {
        (0..self.size).contains(&x) && (0..self.size).contains(&y)
    }

    fn index(&self, (x, y): Tile) -> usize {
        (y * self.size + x) as usize
    }

    /// `None` off the map.
    pub fn cover(&self, tile: Tile) -> Option<Cover> {
        self.inside(tile).then(|| self.cover[self.index(tile)])
    }

    pub fn is_meadow(&self, tile: Tile) -> bool {
        self.inside(tile) && self.meadow[self.index(tile)]
    }

    pub fn is_road(&self, tile: Tile) -> bool {
        matches!(self.cover(tile), Some(Cover::Road | Cover::Roadblock))
    }

    // ---- Commands ----

    /// What the command would cost, or why it cannot be done.
    pub fn check(&self, command: &Command) -> Result<i32, Refusal> {
        let cost = match command {
            Command::Road(tiles) => {
                let mut new: Vec<Tile> = Vec::new();
                for &tile in tiles {
                    match self.cover(tile).ok_or(Refusal::OffMap)? {
                        Cover::Building(_) => return Err(Refusal::Occupied),
                        Cover::Empty if !new.contains(&tile) => new.push(tile),
                        _ => {}
                    }
                }
                new.len() as i32 * ROAD_COST
            }
            &Command::Roadblock(tile) => match self.cover(tile).ok_or(Refusal::OffMap)? {
                Cover::Road => ROADBLOCK_COST,
                Cover::Roadblock => return Err(Refusal::Occupied),
                _ => return Err(Refusal::NeedsRoad),
            },
            &Command::Build(kind, at) => {
                let mut meadow = 0;
                for tile in square(at, kind.size()) {
                    match self.cover(tile).ok_or(Refusal::OffMap)? {
                        Cover::Empty => meadow += i32::from(self.is_meadow(tile)),
                        _ => return Err(Refusal::Occupied),
                    }
                }
                if kind == Kind::Farm && meadow == 0 {
                    return Err(Refusal::NeedsMeadow);
                }
                kind.cost()
            }
            Command::Remove(tiles) => {
                let removable = |&&t: &&Tile| {
                    t != self.entrance() && !matches!(self.cover(t), None | Some(Cover::Empty))
                };
                match tiles.iter().find(removable) {
                    Some(_) => 0,
                    None if tiles.contains(&self.entrance()) => return Err(Refusal::Entrance),
                    None => return Err(Refusal::NothingThere),
                }
            }
        };
        match cost > 0 && cost > self.money {
            true => Err(Refusal::NoMoney),
            false => Ok(cost),
        }
    }

    /// Does the command and returns its cost, or changes nothing.
    pub fn apply(&mut self, command: &Command) -> Result<i32, Refusal> {
        let cost = self.check(command)?;
        self.money -= cost;
        match command {
            Command::Road(tiles) => {
                for &tile in tiles {
                    let at = self.index(tile);
                    if self.cover[at] == Cover::Empty {
                        self.cover[at] = Cover::Road;
                    }
                }
            }
            &Command::Roadblock(tile) => {
                let at = self.index(tile);
                self.cover[at] = Cover::Roadblock;
            }
            &Command::Build(kind, (x, y)) => {
                let id = self.new_id();
                for tile in square((x, y), kind.size()) {
                    let at = self.index(tile);
                    self.cover[at] = Cover::Building(id);
                }
                let building = Building {
                    kind,
                    x,
                    y,
                    workers: 0,
                    stock: 0,
                    level: 0,
                    people: 0,
                    progress: 0,
                    trend: 0,
                    last_visit: None,
                };
                self.buildings.insert(id, building);
            }
            Command::Remove(tiles) => {
                for &tile in tiles {
                    self.remove(tile);
                }
            }
        }
        self.roads_changed();
        Ok(cost)
    }

    /// Clears a roadblock back to a road, a road to grass, or a whole building.
    fn remove(&mut self, tile: Tile) {
        let at = match self.cover(tile) {
            Some(_) if tile != self.entrance() => self.index(tile),
            _ => return,
        };
        match self.cover[at] {
            Cover::Empty => {}
            Cover::Road => self.cover[at] = Cover::Empty,
            Cover::Roadblock => self.cover[at] = Cover::Road,
            Cover::Building(id) => {
                if let Some(b) = self.buildings.remove(&id) {
                    self.totals.lost += i64::from(b.stock);
                    for tile in square((b.x, b.y), b.kind.size()) {
                        let at = self.index(tile);
                        self.cover[at] = Cover::Empty;
                    }
                }
            }
        }
    }

    fn new_id(&mut self) -> u32 {
        self.next_id += 1;
        self.next_id
    }

    // ---- Roads ----

    fn roads_changed(&mut self) {
        self.from_entrance = self.distances(&[self.entrance()], true);
    }

    /// Steps along roads from the nearest of `starts`, or `FAR`.
    // ponytail: searched afresh whenever a walker needs its way. Cache by
    // destination if towns grow to thousands of walkers.
    fn distances(&self, starts: &[Tile], past_roadblocks: bool) -> Vec<u16> {
        let mut steps = vec![FAR; self.cover.len()];
        let mut queue = VecDeque::new();
        for &start in starts {
            steps[self.index(start)] = 0;
            queue.push_back(start);
        }
        while let Some(tile) = queue.pop_front() {
            let next = steps[self.index(tile)] + 1;
            for dir in Dir::ALL {
                let to = ahead(tile, dir);
                let open = match self.cover(to) {
                    Some(Cover::Road) => true,
                    Some(Cover::Roadblock) => past_roadblocks,
                    _ => false,
                };
                if open && steps[self.index(to)] == FAR {
                    steps[self.index(to)] = next;
                    queue.push_back(to);
                }
            }
        }
        steps
    }

    /// Roads the building can use, all joined to the entrance.
    fn doors(&self, b: &Building) -> Vec<Tile> {
        let (reach, size) = (b.kind.reach(), b.kind.size());
        let around = square((b.x - reach, b.y - reach), size + 2 * reach);
        around
            .filter(|&(x, y)| {
                let beside_x = (b.x..b.x + size).contains(&x);
                let beside_y = (b.y..b.y + size).contains(&y);
                // Workplaces need a road along a side, not at a corner.
                (reach > 1 || beside_x || beside_y)
                    && self.is_road((x, y))
                    && self.from_entrance[self.index((x, y))] != FAR
            })
            .collect()
    }

    fn connected(&self, b: &Building) -> bool {
        !self.doors(b).is_empty()
    }

    /// First step from `from` to building `to`: `Ok(None)` on arrival, `Err` if
    /// there is no way or no building.
    fn way(&self, from: Tile, to: u32) -> Result<Option<Dir>, ()> {
        let doors = self.doors(self.buildings.get(&to).ok_or(())?);
        let steps = self.distances(&doors, true);
        match steps[self.index(from)] {
            FAR => Err(()),
            0 => Ok(None),
            here => {
                let nearer = |&dir: &Dir| {
                    let to = ahead(from, dir);
                    self.inside(to) && steps[self.index(to)] == here - 1
                };
                Ok(Dir::ALL.into_iter().find(nearer))
            }
        }
    }

    // ---- Roaming ----

    /// Where a delivery walker goes next. It turns back only at a dead end or a
    /// roadblock. `None` if it is shut in.
    fn roam(&self, rng: &mut Rng, trail: &[Tile], heading: Dir) -> Option<Dir> {
        let here = *trail.last()?;
        let open = |dir: &Dir| self.cover(ahead(here, *dir)) == Some(Cover::Road);
        // Straight on, right, left: the order that settles a tie.
        let ways = [0, 1, 3].map(|turn| Dir::ALL[(heading as usize + turn) % 4]);
        let exits: Vec<Dir> = ways.into_iter().filter(open).collect();
        if exits.is_empty() {
            return Some(heading.opposite()).filter(open);
        }
        match self.roaming {
            Roaming::Classic => Some(exits[rng.below(exits.len() as u32) as usize]),
            Roaming::Patrol => exits.into_iter().min_by_key(|&dir| {
                let to = ahead(here, dir);
                trail.iter().rposition(|&t| t == to).map_or(0, |i| i + 1)
            }),
        }
    }

    /// Roads a granary's walker serves: the exact route there and back for
    /// Patrol, or everywhere it could wander for Classic.
    pub fn reach(&self, granary: u32) -> Vec<Tile> {
        let Some(b) = self.buildings.get(&granary) else {
            return Vec::new();
        };
        let Some(&door) = self.doors(b).first() else {
            return Vec::new();
        };
        if self.roaming == Roaming::Classic {
            let steps = self.distances(&[door], false);
            let near = |t: &Tile| usize::from(steps[self.index(*t)]) <= RANGE;
            return square((0, 0), self.size).filter(near).collect();
        }
        let mut trail = vec![door];
        let mut heading = Dir::East;
        let mut unused = Rng::new(0);
        while trail.len() <= RANGE
            && let Some(dir) = self.roam(&mut unused, &trail, heading)
        {
            heading = dir;
            trail.push(ahead(trail[trail.len() - 1], dir));
        }
        while let Ok(Some(dir)) = self.way(trail[trail.len() - 1], granary) {
            trail.push(ahead(trail[trail.len() - 1], dir));
        }
        trail
    }

    /// Houses that a walker on `tile` can serve.
    fn houses_near(&self, (x, y): Tile) -> Vec<u32> {
        let around = square((x - HOUSE_REACH, y - HOUSE_REACH), 2 * HOUSE_REACH + 1);
        let mut found = Vec::new();
        for tile in around {
            if let Some(Cover::Building(id)) = self.cover(tile)
                && self.buildings[&id].kind == Kind::House
                && !found.contains(&id)
            {
                found.push(id);
            }
        }
        found
    }

    /// Houses served from these roads.
    pub fn houses_along(&self, roads: &[Tile]) -> Vec<u32> {
        let mut all: Vec<u32> = roads.iter().flat_map(|&t| self.houses_near(t)).collect();
        all.sort_unstable();
        all.dedup();
        all
    }

    // ---- Time ----

    pub fn step(&mut self) {
        self.tick += 1;
        if self.tick.is_multiple_of(MONTH) {
            self.collect_tax();
        }
        if self.tick.is_multiple_of(20) {
            self.share_workers();
        }
        if self.tick.is_multiple_of(40) {
            self.send_settlers();
            self.review_houses();
        }
        let ids: Vec<u32> = self.buildings.keys().copied().collect();
        for id in ids {
            match self.buildings[&id].kind {
                Kind::House => self.eat(id),
                Kind::Farm => self.work_farm(id),
                Kind::Granary => self.work_granary(id),
            }
        }
        for mut walker in std::mem::take(&mut self.walkers) {
            (walker.prev_x, walker.prev_y) = (walker.x, walker.y);
            let centred = walker.x % TILE == TILE / 2 && walker.y % TILE == TILE / 2;
            if centred {
                match self.direct(&mut walker) {
                    Some(dir) => walker.dir = dir,
                    None => continue,
                }
            }
            let (dx, dy) = walker.dir.delta();
            walker.x += dx * WALK_SPEED;
            walker.y += dy * WALK_SPEED;
            self.walkers.push(walker);
        }
    }

    /// A stand-in until tax collectors arrive: fed houses pay by themselves.
    fn collect_tax(&mut self) {
        for b in self.buildings.values().filter(|b| b.kind == Kind::House) {
            self.money += HOUSE_TAX[b.level] * b.people / HOUSE_ROOM[b.level];
        }
    }

    /// When workers are short, every workplace gets the same share.
    fn share_workers(&mut self) {
        let (workers, jobs) = self.labour();
        let filled = workers.min(jobs);
        let (mut before, mut open) = (0, Vec::new());
        for (&id, b) in &self.buildings {
            let jobs_here = if self.connected(b) { b.kind.jobs() } else { 0 };
            open.push((id, before, before + jobs_here));
            before += jobs_here;
        }
        for (id, from, to) in open {
            // Running totals, so that rounding neither adds nor loses anyone.
            let share = |upto: i32| upto * filled / jobs.max(1);
            if let Some(b) = self.buildings.get_mut(&id) {
                b.workers = share(to) - share(from);
            }
        }
    }

    fn send_settlers(&mut self) {
        let coming = |id: u32| -> i32 {
            let settlers = self.walkers.iter().map(|w| match w.job {
                Job::Settle { house, people } if house == id => people,
                _ => 0,
            });
            settlers.sum()
        };
        let room = self.buildings.iter().find_map(|(&id, b)| {
            let free = HOUSE_ROOM[b.level] - b.people - coming(id);
            (b.kind == Kind::House && free > 0 && self.connected(b)).then_some((id, free))
        });
        if let Some((house, free)) = room {
            let people = free.min(4);
            self.send(self.entrance(), Dir::East, Job::Settle { house, people });
        }
    }

    fn review_houses(&mut self) {
        for b in self.buildings.values_mut() {
            if b.kind != Kind::House {
                continue;
            }
            let wanted = b.deserved_level();
            b.trend = match wanted.cmp(&b.level) {
                std::cmp::Ordering::Greater => b.trend.max(0) + 1,
                std::cmp::Ordering::Equal => 0,
                std::cmp::Ordering::Less => b.trend.min(0) - 1,
            };
            // Slower to shrink than to grow, so one late delivery does no harm.
            if b.trend >= 4 {
                b.level += 1;
                b.trend = 0;
            } else if b.trend <= -10 {
                b.level -= 1;
                b.trend = 0;
                b.people = b.people.min(HOUSE_ROOM[b.level]);
            }
        }
    }

    fn eat(&mut self, id: u32) {
        let Some(b) = self.buildings.get_mut(&id) else {
            return;
        };
        if b.stock == 0 {
            b.progress = 0;
            return;
        }
        b.progress += b.people;
        if b.progress >= MONTH as i32 {
            b.progress -= MONTH as i32;
            b.stock -= 1;
            self.totals.eaten += 1;
        }
    }

    fn work_farm(&mut self, id: u32) {
        let (x, y) = (self.buildings[&id].x, self.buildings[&id].y);
        let plot = Kind::Farm.size();
        let meadow = square((x, y), plot).filter(|&t| self.is_meadow(t)).count() as i32;
        let Some(b) = self.buildings.get_mut(&id) else {
            return;
        };
        if b.stock + HARVEST <= b.capacity() {
            b.progress += b.workers * meadow;
            let full = Kind::Farm.jobs() * plot * plot * HARVEST_TICKS;
            if b.progress >= full {
                b.progress -= full;
                b.stock += HARVEST;
                self.totals.grown += i64::from(HARVEST);
            }
        }
        let (stock, staffed) = (b.stock, b.workers > 0);
        let away = |w: &Walker| matches!(w.job, Job::Cart { farm, .. } if farm == id);
        if stock == 0 || !staffed || self.walkers.iter().any(away) {
            return;
        }
        let load = stock.min(CART_LOAD);
        let Some(&door) = self.doors(&self.buildings[&id]).first() else {
            return;
        };
        if let Some(granary) = self.granary_with_room(door, load)
            && let Some(b) = self.buildings.get_mut(&id)
        {
            b.stock -= load;
            let to = Some(granary);
            self.send(door, Dir::East, Job::Cart { farm: id, to, load });
        }
    }

    /// The nearest staffed granary with room, counting loads on their way.
    fn granary_with_room(&self, from: Tile, load: i32) -> Option<u32> {
        let steps = self.distances(&[from], true);
        let fits = |id: u32, b: &Building| {
            let coming = self.walkers.iter().map(|w| match w.job {
                Job::Cart { to, load, .. } if to == Some(id) => load,
                // A returning delivery walker puts back what is left.
                Job::Deliver { granary, load, .. } if granary == id => load,
                _ => 0,
            });
            b.stock + coming.sum::<i32>() + load <= b.capacity()
        };
        let open = self
            .buildings
            .iter()
            .filter(|&(&id, b)| b.kind == Kind::Granary && b.workers > 0 && fits(id, b));
        let near = open.filter_map(|(&id, b)| {
            let doors = self.doors(b).into_iter();
            let nearest = doors.map(|t| steps[self.index(t)]).min()?;
            (nearest != FAR).then_some((nearest, id))
        });
        near.min().map(|(_, id)| id)
    }

    fn work_granary(&mut self, id: u32) {
        let away = |w: &Walker| matches!(w.job, Job::Deliver { granary, .. } if granary == id);
        if self.walkers.iter().any(away) {
            return;
        }
        let door = self.doors(&self.buildings[&id]).first().copied();
        let (Some(b), Some(door)) = (self.buildings.get_mut(&id), door) else {
            return;
        };
        let ready = Kind::Granary.jobs() * REST_TICKS;
        b.progress = (b.progress + b.workers).min(ready);
        if b.progress < ready || b.stock == 0 {
            return;
        }
        b.progress = 0;
        let load = b.stock.min(BASKET_LOAD);
        b.stock -= load;
        let trail = Vec::new();
        self.send(
            door,
            Dir::East,
            Job::Deliver {
                granary: id,
                load,
                trail,
            },
        );
    }

    fn send(&mut self, from: Tile, dir: Dir, job: Job) {
        let (x, y) = (from.0 * TILE + TILE / 2, from.1 * TILE + TILE / 2);
        let id = self.new_id();
        self.walkers.push(Walker {
            id,
            x,
            y,
            prev_x: x,
            prev_y: y,
            dir,
            job,
        });
    }

    /// What a walker at the centre of a tile does next. `None` when it is done.
    fn direct(&mut self, walker: &mut Walker) -> Option<Dir> {
        let here = (walker.x / TILE, walker.y / TILE);
        match &mut walker.job {
            &mut Job::Settle { house, people } => {
                let way = self.way(here, house);
                if way == Ok(None)
                    && let Some(b) = self.buildings.get_mut(&house)
                {
                    b.people = (b.people + people).min(HOUSE_ROOM[b.level]);
                }
                way.ok().flatten()
            }
            Job::Cart { farm, to, load } => {
                if let Some(granary) = *to {
                    match self.way(here, granary) {
                        Ok(Some(dir)) => return Some(dir),
                        Ok(None) => {
                            self.put_back(granary, *load);
                            (*load, *to) = (0, None);
                        }
                        Err(()) => *to = None,
                    }
                }
                self.go_home(here, *farm, *load)
            }
            Job::Deliver {
                granary,
                load,
                trail,
            } => {
                for house in self.houses_near(here) {
                    if let Some(b) = self.buildings.get_mut(&house) {
                        let given = (b.capacity() - b.stock).clamp(0, *load);
                        b.stock += given;
                        *load -= given;
                        b.last_visit = Some(self.tick);
                    }
                }
                trail.push(here);
                let roaming = trail.len() <= RANGE && *load > 0 && self.is_road(here);
                if roaming {
                    let mut rng = self.rng.clone();
                    let way = self.roam(&mut rng, trail, walker.dir);
                    self.rng = rng;
                    if way.is_some() {
                        return way;
                    }
                }
                // Stay on the way home once turned for it.
                trail.resize(RANGE + 1, here);
                self.go_home(here, *granary, *load)
            }
        }
    }

    /// The next step home. On arrival, or if home cannot be reached, the walker
    /// is done and its load goes back into stock.
    fn go_home(&mut self, here: Tile, home: u32, load: i32) -> Option<Dir> {
        let way = self.way(here, home).ok().flatten();
        if way.is_none() {
            self.put_back(home, load);
        }
        way
    }

    /// The load is lost only if the building is gone.
    fn put_back(&mut self, id: u32, load: i32) {
        match self.buildings.get_mut(&id) {
            Some(b) => b.stock += load,
            None => self.totals.lost += i64::from(load),
        }
    }

    // ---- Answers for the player ----

    pub fn status(&self, id: u32) -> Option<Status> {
        let b = self.buildings.get(&id)?;
        let Some(&door) = self.doors(b).first() else {
            return Some(Status::NoRoad);
        };
        if b.kind != Kind::House && b.workers == 0 {
            return Some(Status::NoWorkers);
        }
        let recent = |t: u64| self.tick - t < MONTH * 3;
        let granaries = self.buildings.values().filter(|b| b.kind == Kind::Granary);
        Some(match b.kind {
            Kind::House if b.people == 0 => Status::AwaitingSettlers,
            Kind::House if b.stock == 0 && !b.last_visit.is_some_and(recent) => {
                Status::NoDeliveries
            }
            Kind::House if b.stock == 0 => Status::Hungry,
            Kind::House if b.deserved_level() < TOP_LEVEL => Status::LowFood,
            Kind::House if b.level < TOP_LEVEL => Status::Improving,
            Kind::House => Status::Thriving,
            Kind::Farm if granaries.filter(|b| b.workers > 0).count() == 0 => Status::NoGranary,
            Kind::Farm
                if b.stock > 0
                    && self
                        .granary_with_room(door, b.stock.min(CART_LOAD))
                        .is_none() =>
            {
                Status::GranariesFull
            }
            Kind::Granary if b.stock == 0 && !self.has_basket_out(id) => Status::NothingStored,
            _ if b.workers < b.kind.jobs() => Status::FewWorkers,
            _ => Status::Working,
        })
    }

    fn has_basket_out(&self, id: u32) -> bool {
        let from_here = |w: &Walker| matches!(w.job, Job::Deliver { granary, .. } if granary == id);
        self.walkers.iter().any(from_here)
    }

    /// Food in buildings and in walkers' hands.
    pub fn food_present(&self) -> i64 {
        let kept: i32 = self.buildings.values().map(|b| b.stock).sum();
        let carried = self.walkers.iter().map(|w| match w.job {
            Job::Settle { .. } => 0,
            Job::Cart { load, .. } | Job::Deliver { load, .. } => load,
        });
        i64::from(kept) + i64::from(carried.sum::<i32>())
    }

    /// Covers the whole state, because every field takes part in `Hash`.
    pub fn checksum(&self) -> u64 {
        let mut hasher = Fnv(0xCBF2_9CE4_8422_2325);
        self.hash(&mut hasher);
        hasher.finish()
    }
}

/// FNV-1a. Lengths and enum tags are widened, so 32-bit WASM agrees with 64-bit.
struct Fnv(u64);

impl Hasher for Fnv {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 = (self.0 ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01B3);
        }
    }

    fn write_usize(&mut self, n: usize) {
        self.write_u64(n as u64);
    }

    fn write_isize(&mut self, n: isize) {
        self.write_i64(n as i64);
    }
}

fn square((x, y): Tile, size: i32) -> impl Iterator<Item = Tile> {
    (0..size * size).map(move |i| (x + i % size, y + i / size))
}

fn ahead((x, y): Tile, dir: Dir) -> Tile {
    let (dx, dy) = dir.delta();
    (x + dx, y + dy)
}

/// A small working town, played the same way on every platform to prove they
/// agree. Also the layout most tests start from.
pub fn reference_town(roaming: Roaming) -> Town {
    let mut town = Town::new(64, 2026, roaming);
    town.meadow.fill(true);
    let (_, y) = town.entrance();
    let line = |x0: i32, x1: i32, y: i32| (x0..=x1).map(move |x| (x, y));
    let mut roads: Vec<Tile> = line(0, 32, y).chain(line(12, 32, y + 7)).collect();
    roads.extend((y..=y + 7).flat_map(|y| [(12, y), (32, y)]));
    let mut orders = vec![
        Command::Road(roads),
        Command::Build(Kind::Farm, (4, y + 1)),
        Command::Build(Kind::Farm, (8, y + 1)),
        Command::Build(Kind::Granary, (13, y + 1)),
    ];
    let homes = (0..7).map(|i| Command::Build(Kind::House, (18 + i * 2, y + 1)));
    orders.extend(homes);
    let homes = (0..7).map(|i| Command::Build(Kind::House, (13 + i * 2, y + 8)));
    orders.extend(homes);
    for order in &orders {
        let done = town.apply(order);
        assert!(done.is_ok(), "{order:?}: {done:?}");
    }
    town
}

pub fn reference_checksum() -> u64 {
    let sums = [Roaming::Patrol, Roaming::Classic].map(|roaming| {
        let mut town = reference_town(roaming);
        (0..6_000).for_each(|_| town.step());
        town.checksum()
    });
    sums[0] ^ sums[1].rotate_left(1)
}

/// Expected value of [`reference_checksum`]. Changes whenever the rules do.
pub const REFERENCE_CHECKSUM: u64 = 0x875a_a27e_ffba_426b;

#[cfg(test)]
#[path = "town_tests.rs"]
mod tests;
