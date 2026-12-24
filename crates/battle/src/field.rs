//! A battle in a scene of its own. The player leads one side, squad by squad, and
//! captains lead the other.

use crate::{BEARS, Battle, LONGEST, Report, Work, is_routed};
use content::{Adventure, Battlefield, Formation, Rng, TICKS_PER_DAY};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

pub type Tile = (i32, i32);

/// Sub-tile units per tile, as in the town.
pub const TILE: i32 = 256;
/// From corner to corner.
const ACROSS: i32 = 362;
/// How far a squad goes after an enemy without being told to.
const GUARDS: i32 = 6;
/// What it costs to cross a tile, and one with a wall that has to be broken first.
const STEP: u32 = 10;
const BREAK: u32 = 200;
/// Around a squad that stands in the way.
const CROWD: u32 = 30;

/// The eight ways a squad can go or face, clockwise.
pub const WAYS: [Tile; 8] = [
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
    (0, -1),
    (1, -1),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Target {
    Squad(u32),
    /// By position in [`Field::forts`].
    Fort(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Order {
    /// Stays where it is, whatever comes.
    Stand,
    /// Goes after enemies near this tile, and comes back to it.
    Guard(Tile),
    /// Goes there without a fight.
    Go(Tile),
    /// Goes there, and fights whoever it meets.
    Advance(Tile),
    Strike(Target),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Command {
    Go {
        squads: Vec<u32>,
        to: Tile,
        /// Fights whoever is on the way.
        fights: bool,
    },
    Strike {
        squads: Vec<u32>,
        target: Target,
    },
    /// Stops where it is. It stays there if it `stands`, and guards the place if not.
    Halt {
        squads: Vec<u32>,
        stands: bool,
    },
    /// By position in the adventure's formations.
    Form {
        squads: Vec<u32>,
        formation: usize,
    },
    /// Whether captains lead the player's side too.
    Captains(bool),
    /// Leaves the field to the enemy.
    Yield,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Squad {
    pub id: u32,
    /// Position in the adventure's troops.
    pub troop: usize,
    pub count: i32,
    pub attacks: bool,
    /// Position in the adventure's formations. 0 if there are none.
    pub formation: usize,
    pub order: Order,
    pub at: Tile,
    /// The next tile, once it has left the last.
    to: Option<Tile>,
    /// How far on the way there.
    gone: i32,
    /// Position in [`WAYS`].
    pub faces: usize,
    /// Where it was a tick ago, in sub-tile units.
    pub was: (i32, i32),
    /// It struck at something in this tick.
    pub strikes: bool,
    /// Harm borne since the last one fell, in hundredths.
    hurt: i64,
}

impl Squad {
    /// In sub-tile units.
    pub fn place(&self) -> (i32, i32) {
        let centre = |(x, y): Tile| (x * TILE + TILE / 2, y * TILE + TILE / 2);
        let from = centre(self.at);
        let Some(to) = self.to else { return from };
        let to_go = centre(to);
        let part = |a: i32, b: i32| a + (b - a) * self.gone / length(self.at, to);
        (part(from.0, to_go.0), part(from.1, to_go.1))
    }
}

/// Walls and towers that stand in one place, one behind the other.
#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fort {
    pub at: Tile,
    /// Those that still stand.
    pub works: Vec<Work>,
    /// Harm borne by the first of them.
    hurt: i64,
}

impl Fort {
    pub fn stands(&self) -> bool {
        !self.works.is_empty()
    }

    /// How much of 100 the first of its walls can still bear.
    pub fn soundness(&self) -> i32 {
        self.works.first().map_or(0, |w| {
            let whole = i64::from(w.toughness) * BEARS;
            ((whole - self.hurt).max(0) * 100 / whole.max(1)) as i32
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Field {
    battle: Battle,
    /// Position in the adventure's battlefields.
    place: usize,
    /// The player's side is that of the attackers.
    pub attacking: bool,
    pub captains: bool,
    pub tick: u64,
    seed: u64,
    pub squads: Vec<Squad>,
    pub forts: Vec<Fort>,
    fallen_attackers: Vec<i32>,
    fallen_defenders: Vec<i32>,
    wrecked: Vec<u32>,
    /// For how many ticks the attackers have held the defenders' place.
    held: i32,
    yielded: bool,
}

/// Every eighth of a turn is as far as the next.
fn apart(a: Tile, b: Tile) -> i32 {
    (a.0 - b.0).abs().max((a.1 - b.1).abs())
}

fn length(a: Tile, b: Tile) -> i32 {
    match a.0 != b.0 && a.1 != b.1 {
        true => ACROSS,
        false => TILE,
    }
}

fn towards(from: Tile, to: Tile) -> Option<usize> {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let far = dx.abs().max(dy.abs());
    // Less than half as far one way as the other counts as straight.
    let part = |d: i32| if d.abs() * 2 >= far { d.signum() } else { 0 };
    WAYS.iter().position(|&w| w == (part(dx), part(dy)))
}

/// The nearest first, so that a squad has a place as close as there is one.
fn around(size: i32, at: Tile) -> impl Iterator<Item = Tile> {
    let mut all: Vec<Tile> = (0..size)
        .flat_map(|y| (0..size).map(move |x| (x, y)))
        .collect();
    let far = |t: Tile| (t.0 - at.0).pow(2) + (t.1 - at.1).pow(2);
    all.sort_by_key(|&t| (far(t), t));
    all.into_iter()
}

/// What never changes while it is fought.
struct Ground<'a> {
    adventure: &'a Adventure,
    field: &'a Battlefield,
}

impl Ground<'_> {
    fn size(&self) -> i32 {
        self.field.map.size()
    }

    fn index(&self, (x, y): Tile) -> usize {
        (y * self.size() + x) as usize
    }

    fn is_open(&self, (x, y): Tile) -> bool {
        let symbol = self.field.map.ground(x, y);
        let mut all = self.adventure.terrain.iter();
        all.any(|t| t.buildable && Some(t.symbol) == symbol)
    }

    fn height(&self, (x, y): Tile) -> i32 {
        self.field.map.height(x, y)
    }

    /// Between two tiles side by side. Nobody squeezes through between two corners.
    fn leads(&self, from: Tile, to: Tile, closed: impl Fn(Tile) -> bool) -> bool {
        let climbs = |a, b| {
            let steps = (self.height(a) - self.height(b)).abs();
            steps <= self.adventure.rules.road_climb
        };
        let corner = |c| self.is_open(c) && !closed(c) && climbs(from, c) && climbs(c, to);
        self.is_open(to)
            && climbs(from, to)
            && (from.0 == to.0
                || from.1 == to.1
                || corner((from.0, to.1)) && corner((to.0, from.1)))
    }

    fn formation(&self, squad: &Squad) -> Option<&Formation> {
        self.adventure.formations.get(squad.formation)
    }

    /// Sub-tile units in a tick.
    fn speed(&self, squad: &Squad) -> i32 {
        let looks = &self.adventure.troops[squad.troop].walker;
        let walker = content::find(&self.adventure.walkers, looks);
        let tiles = walker.map_or(0, |w| self.adventure.walkers[w].speed.tiles());
        let percent = self.formation(squad).map_or(100, |f| f.speed);
        (tiles * TILE / (100 * TICKS_PER_DAY) * percent / 100).max(1)
    }
}

impl Field {
    /// `attacking` if the player leads the attackers. `None` if there is no such
    /// battlefield.
    pub fn new(
        adventure: &Adventure,
        place: usize,
        battle: Battle,
        attacking: bool,
        seed: u64,
    ) -> Option<Self> {
        let field = adventure.battlefields.get(place)?;
        let none = vec![0; adventure.troops.len()];
        let mut forts: Vec<Fort> = Vec::new();
        for (i, work) in battle.works.iter().enumerate() {
            if field.works.is_empty() {
                break;
            }
            match forts.get_mut(i % field.works.len()) {
                Some(fort) => fort.works.push(work.clone()),
                None => forts.push(Fort {
                    at: field.works[i],
                    works: vec![work.clone()],
                    hurt: 0,
                }),
            }
        }
        let mut new = Self {
            place,
            attacking,
            captains: false,
            tick: 0,
            seed,
            squads: Vec::new(),
            forts,
            fallen_attackers: none.clone(),
            fallen_defenders: none,
            wrecked: Vec::new(),
            held: 0,
            yielded: false,
            battle,
        };
        let ground = Ground { adventure, field };
        let landings: Vec<Tile> = field.map.landings.iter().map(|l| l.at).collect();
        let entrance = [field.map.entrance];
        for (attacks, places) in [(true, landings.as_slice()), (false, &entrance)] {
            let force = match attacks {
                true => new.battle.attackers.clone(),
                false => new.battle.defenders.clone(),
            };
            let mut next = 0;
            for (troop, mut left) in force.into_iter().enumerate() {
                while left > 0 && !places.is_empty() {
                    let count = left.min(adventure.troops[troop].squad);
                    left -= count;
                    new.line_up(&ground, attacks, troop, count, places[next % places.len()]);
                    next += 1;
                }
            }
        }
        Some(new)
    }

    fn line_up(&mut self, ground: &Ground, attacks: bool, troop: usize, count: i32, by: Tile) {
        let taken =
            |t: Tile| self.squads.iter().any(|s| s.at == t) || self.forts.iter().any(|f| f.at == t);
        let mut free = around(ground.size(), by).filter(|&t| ground.is_open(t) && !taken(t));
        let at = free.next().unwrap_or(by);
        let map = &ground.field.map;
        let enemy = match attacks {
            true => map.entrance,
            false => map.landings.first().map_or(by, |l| l.at),
        };
        let mut squad = Squad {
            id: self.squads.len() as u32 + 1,
            troop,
            count,
            attacks,
            formation: 0,
            order: Order::Guard(at),
            at,
            to: None,
            gone: 0,
            faces: towards(at, enemy).unwrap_or(0),
            was: (0, 0),
            strikes: false,
            hurt: 0,
        };
        squad.was = squad.place();
        if attacks != self.attacking {
            squad.order = usual_order(ground, &squad);
        }
        self.squads.push(squad);
    }

    /// Position in the adventure's battlefields.
    pub fn place(&self) -> usize {
        self.place
    }

    pub fn is_own(&self, squad: &Squad) -> bool {
        squad.attacks == self.attacking
    }

    /// Of the attackers and the defenders: how many are left, and how many fell.
    pub fn tally(&self, attackers: bool) -> (i32, i32) {
        let side = self.squads.iter().filter(|s| s.attacks == attackers);
        let fallen = match attackers {
            true => &self.fallen_attackers,
            false => &self.fallen_defenders,
        };
        (side.map(|s| s.count).sum(), fallen.iter().sum())
    }

    /// How much of 100 of the time it takes they have held the defenders' place.
    pub fn captured(&self, adventure: &Adventure) -> i32 {
        let takes = adventure.war.as_ref().map_or(0, |w| w.field.capture);
        match takes {
            0 => 0,
            takes => (self.held * 100 / (takes * TICKS_PER_DAY)).min(100),
        }
    }

    /// Those who came, by position in the adventure's troops.
    pub fn sent(&self, attackers: bool) -> &[i32] {
        match attackers {
            true => &self.battle.attackers,
            false => &self.battle.defenders,
        }
    }

    /// Whether everything in it exists.
    pub fn is_sound(&self, adventure: &Adventure) -> bool {
        let Some(field) = adventure.battlefields.get(self.place) else {
            return false;
        };
        let troops = adventure.troops.len();
        let on_map = |(x, y): Tile| field.map.contains(x, y);
        let counts = |all: &[i32]| all.len() == troops && all.iter().all(|&c| c >= 0);
        let order = |order: Order| match order {
            Order::Stand | Order::Strike(Target::Squad(_)) => true,
            Order::Guard(t) | Order::Go(t) | Order::Advance(t) => on_map(t),
            Order::Strike(Target::Fort(i)) => i < self.forts.len(),
        };
        let squad = |s: &Squad| {
            s.troop < troops
                && s.count > 0
                && s.hurt >= 0
                && s.faces < WAYS.len()
                && s.formation < adventure.formations.len().max(1)
                && on_map(s.at)
                && s.to.is_none_or(|to| on_map(to) && apart(s.at, to) == 1)
                && (0..=ACROSS).contains(&s.gone)
                && order(s.order)
        };
        counts(&self.battle.attackers)
            && counts(&self.battle.defenders)
            && counts(&self.fallen_attackers)
            && counts(&self.fallen_defenders)
            && self.squads.iter().all(squad)
            && self.forts.iter().all(|f| on_map(f.at))
    }

    // ---- What the player asks for ----

    fn own(&self, id: u32) -> Option<&Squad> {
        self.squads.iter().find(|s| s.id == id && self.is_own(s))
    }

    /// Whether it makes sense now.
    pub fn check(&self, adventure: &Adventure, command: &Command) -> bool {
        let Some(field) = adventure.battlefields.get(self.place) else {
            return false;
        };
        let ground = Ground { adventure, field };
        let all = |ids: &[u32]| !ids.is_empty() && ids.iter().all(|&id| self.own(id).is_some());
        match command {
            Command::Go { squads, to, .. } => all(squads) && ground.is_open(*to),
            Command::Strike { squads, target } => {
                all(squads)
                    && match *target {
                        Target::Squad(id) => {
                            let mut others = self.squads.iter().filter(|s| !self.is_own(s));
                            others.any(|s| s.id == id)
                        }
                        Target::Fort(i) => {
                            self.attacking && self.forts.get(i).is_some_and(Fort::stands)
                        }
                    }
            }
            Command::Halt { squads, .. } => all(squads),
            Command::Form { squads, formation } => {
                all(squads) && *formation < adventure.formations.len()
            }
            Command::Captains(on) => *on != self.captains,
            Command::Yield => true,
        }
    }

    /// Does nothing if [`Self::check`] refuses it.
    pub fn command(&mut self, adventure: &Adventure, command: &Command) {
        if !self.check(adventure, command) {
            return;
        }
        let ground = Ground {
            adventure,
            field: &adventure.battlefields[self.place],
        };
        let each = |squads: &mut Vec<Squad>, ids: &[u32], does: &dyn Fn(&mut Squad)| {
            let mine = squads.iter_mut().filter(|s| ids.contains(&s.id));
            mine.for_each(does);
        };
        match command {
            Command::Go { squads, to, fights } => {
                // Everyone has a place of their own there, and the nearest to it goes.
                let forts = self.forts.iter().filter(|f| f.stands());
                let forts: Vec<Tile> = forts.map(|f| f.at).collect();
                let places = around(ground.size(), *to);
                let places = places.filter(|t| ground.is_open(*t) && !forts.contains(t));
                let mut going = squads.clone();
                for place in places.take(squads.len()) {
                    let far = |&id: &u32| self.own(id).map(|s| apart(s.at, place));
                    let Some(i) = (0..going.len()).min_by_key(|&i| (far(&going[i]), i)) else {
                        break;
                    };
                    let one = [going.remove(i)];
                    let order = match fights {
                        true => Order::Advance(place),
                        false => Order::Go(place),
                    };
                    each(&mut self.squads, &one, &|s| s.order = order);
                }
            }
            Command::Strike { squads, target } => {
                each(&mut self.squads, squads, &|s| {
                    s.order = Order::Strike(*target)
                });
            }
            Command::Halt { squads, stands } => each(&mut self.squads, squads, &|s| {
                s.order = match stands {
                    true => Order::Stand,
                    false => Order::Guard(s.to.unwrap_or(s.at)),
                }
            }),
            Command::Form { squads, formation } => {
                each(&mut self.squads, squads, &|s| s.formation = *formation);
            }
            Command::Captains(on) => {
                self.captains = *on;
                let attacking = self.attacking;
                for squad in self.squads.iter_mut().filter(|s| s.attacks == attacking) {
                    squad.order = match on {
                        true => usual_order(&ground, squad),
                        false => Order::Guard(squad.to.unwrap_or(squad.at)),
                    };
                }
            }
            Command::Yield => self.yielded = true,
        }
    }

    // ---- As time passes ----

    /// The report once it is over.
    pub fn step(&mut self, adventure: &Adventure) -> Option<Report> {
        let field = adventure.battlefields.get(self.place)?;
        let ground = Ground { adventure, field };
        self.tick += 1;
        if self.tick.is_multiple_of(TICKS_PER_DAY as u64) {
            self.press_on();
        }
        let mut harm = vec![0i64; self.squads.len()];
        let mut blows: Vec<(usize, i64)> = Vec::new();
        for i in 0..self.squads.len() {
            let mut squad = self.squads[i].clone();
            squad.was = squad.place();
            squad.strikes = false;
            let hits = self.act(&ground, &mut squad);
            let troop = &adventure.troops[squad.troop];
            let percent = ground.formation(&squad).map_or(100, |f| f.strength);
            let strength =
                i64::from(troop.strength) * i64::from(squad.count) * i64::from(percent) / 100;
            match hits {
                Some(Target::Squad(id)) => {
                    if let Some(t) = self.squads.iter().position(|s| s.id == id) {
                        harm[t] += self.felt(&ground, t, squad.at, strength);
                    }
                }
                Some(Target::Fort(f)) => blows.push((f, strength)),
                None => {}
            }
            self.squads[i] = squad;
        }
        for fort in &self.forts {
            for work in fort.works.iter().filter(|w| w.strength > 0) {
                let foes = self.squads.iter().enumerate().filter(|(_, s)| s.attacks);
                let near = foes.map(|(i, s)| (apart(fort.at, s.at), i)).min();
                if let Some((_, t)) = near.filter(|n| n.0 <= work.reach) {
                    harm[t] += self.felt(&ground, t, fort.at, i64::from(work.strength));
                }
            }
        }
        for (squad, harm) in self.squads.iter_mut().zip(harm) {
            // Harm is in hundredths, because formations are in percent.
            let one = i64::from(adventure.troops[squad.troop].toughness) * BEARS * 100;
            squad.hurt += harm;
            let fell = (squad.hurt / one).min(i64::from(squad.count)) as i32;
            squad.hurt -= i64::from(fell) * one;
            squad.count -= fell;
            let fallen = match squad.attacks {
                true => &mut self.fallen_attackers,
                false => &mut self.fallen_defenders,
            };
            fallen[squad.troop] += fell;
        }
        self.squads.retain(|s| s.count > 0);
        for (at, harm) in blows {
            let fort = &mut self.forts[at];
            let Some(first) = fort.works.first() else {
                continue;
            };
            fort.hurt += harm;
            if fort.hurt >= i64::from(first.toughness) * BEARS {
                self.wrecked.extend(first.id);
                fort.works.remove(0);
                fort.hurt = 0;
            }
        }
        self.over(&ground)
    }

    /// What this harm from there comes to for a squad, in hundredths: more from above,
    /// and more or less by how it stands.
    fn felt(&self, ground: &Ground, target: usize, from: Tile, strength: i64) -> i64 {
        let squad = &self.squads[target];
        let height = ground.adventure.war.as_ref().map_or(0, |w| w.field.height);
        let above = ground.height(from) - ground.height(squad.at);
        let percent = i64::from((100 + above * height).max(10));
        let bears = ground.formation(squad).map_or(100, |f| {
            let turned = towards(squad.at, from).map_or(0, |way| way.abs_diff(squad.faces));
            match turned.min(WAYS.len() - turned) {
                0 | 1 => f.toughness,
                _ => f.flanks,
            }
        });
        strength * percent * 100 / i64::from(bears)
    }

    /// Captains with nothing left to do near them look further.
    fn press_on(&mut self) {
        let led = |s: &Squad, field: &Self| !field.is_own(s) || field.captains;
        let foes: Vec<Tile> = (self.squads.iter().filter(|s| !s.attacks))
            .map(|s| s.at)
            .collect();
        for i in 0..self.squads.len() {
            let squad = &self.squads[i];
            let idle = squad.attacks && matches!(squad.order, Order::Guard(_));
            if idle && led(squad, self) {
                let near = foes.iter().min_by_key(|&&t| (apart(squad.at, t), t));
                if let Some(&foe) = near.filter(|&&t| apart(squad.at, t) > GUARDS) {
                    self.squads[i].order = Order::Advance(foe);
                }
            }
        }
    }

    fn enemies(&self, attacks: bool) -> impl Iterator<Item = &Squad> {
        self.squads.iter().filter(move |s| s.attacks != attacks)
    }

    fn nearest(&self, squad: &Squad, from: Tile) -> Option<&Squad> {
        self.enemies(squad.attacks)
            .min_by_key(|s| (apart(from, s.at), s.id))
    }

    /// Moves it on, and says what it strikes at.
    fn act(&self, ground: &Ground, squad: &mut Squad) -> Option<Target> {
        if let Some(to) = squad.to {
            squad.gone += ground.speed(squad);
            if squad.gone < length(squad.at, to) {
                return None;
            }
            squad.gone -= length(squad.at, to);
            (squad.at, squad.to) = (to, None);
        }
        let reach = ground.adventure.troops[squad.troop].reach;
        let near = self.nearest(squad, squad.at);
        let near = near.filter(|s| apart(squad.at, s.at) <= reach);
        // Where it goes, and up to how far from there it is near enough.
        let mut goal = None;
        let mut target = near.map(|s| (Target::Squad(s.id), s.at));
        match squad.order {
            Order::Stand => {}
            Order::Guard(post) => {
                let foe = self.nearest(squad, post);
                let foe = foe.filter(|s| apart(post, s.at) <= GUARDS);
                goal = Some(foe.map_or(post, |s| s.at));
            }
            Order::Go(to) | Order::Advance(to) => {
                let fights = matches!(squad.order, Order::Advance(_));
                let full = |s: &Squad| s.id != squad.id && s.at == to && s.to.is_none();
                let full = apart(squad.at, to) == 1 && self.squads.iter().any(full);
                if squad.at == to || full {
                    squad.order = Order::Guard(squad.at);
                    goal = Some(squad.at);
                } else {
                    let foe = self.nearest(squad, squad.at);
                    let foe = foe.filter(|s| fights && apart(squad.at, s.at) <= GUARDS);
                    goal = Some(foe.map_or(to, |s| s.at));
                    if !fights {
                        target = None;
                    }
                }
            }
            Order::Strike(wanted) => {
                let at = match wanted {
                    Target::Squad(id) => self.squads.iter().find(|s| s.id == id).map(|s| s.at),
                    Target::Fort(i) => self.forts.get(i).filter(|f| f.stands()).map(|f| f.at),
                };
                match at {
                    Some(at) if apart(squad.at, at) <= reach => target = Some((wanted, at)),
                    // On its way it strikes nobody else.
                    Some(at) => (goal, target) = (Some(at), None),
                    None => {
                        squad.order = Order::Guard(squad.at);
                        goal = Some(squad.at);
                    }
                }
            }
        }
        if let Some((target, at)) = target {
            squad.gone = 0;
            squad.strikes = true;
            squad.faces = towards(squad.at, at).unwrap_or(squad.faces);
            return Some(target);
        }
        let next = goal.and_then(|goal| self.next(ground, squad, goal));
        let Some(next) = next else {
            squad.gone = 0;
            return None;
        };
        squad.faces = towards(squad.at, next).unwrap_or(squad.faces);
        if squad.attacks
            && let Some(fort) = self.fort_at(next)
        {
            squad.gone = 0;
            squad.strikes = true;
            return Some(Target::Fort(fort));
        }
        squad.to = Some(next);
        None
    }

    fn fort_at(&self, tile: Tile) -> Option<usize> {
        (self.forts.iter()).position(|f| f.at == tile && f.stands())
    }

    /// The next tile on the way there, or to the nearest it can get to it.
    // ponytail: searched afresh at every tile. Keep the way with the squad if
    // battlefields or armies grow much larger.
    fn next(&self, ground: &Ground, squad: &Squad, goal: Tile) -> Option<Tile> {
        if squad.at == goal {
            return None;
        }
        let size = ground.size();
        let mut crowd = vec![0u8; (size * size) as usize];
        for other in self.squads.iter().filter(|s| s.id != squad.id) {
            crowd[ground.index(other.at)] = if other.to.is_some() { 1 } else { 2 };
            if let Some(to) = other.to {
                crowd[ground.index(to)] = 2;
            }
        }
        for fort in self.forts.iter().filter(|f| f.stands()) {
            crowd[ground.index(fort.at)] = 3;
        }
        // The walls let their own side through.
        let closed = |t: Tile| squad.attacks && crowd[ground.index(t)] == 3;
        let start = ground.index(squad.at);
        let mut best = vec![(u32::MAX, squad.at); crowd.len()];
        best[start].0 = 0;
        let mut closest = (apart(squad.at, goal), 0, squad.at);
        let mut open = BinaryHeap::from([Reverse((0, squad.at))]);
        while let Some(Reverse((cost, here))) = open.pop() {
            let (known, first) = best[ground.index(here)];
            if cost > known {
                continue;
            }
            closest = closest.min((apart(here, goal), cost, first));
            if here == goal {
                break;
            }
            for way in WAYS {
                let to = (here.0 + way.0, here.1 + way.1);
                if !ground.field.map.contains(to.0, to.1) || !ground.leads(here, to, closed) {
                    continue;
                }
                let straight = way.0 == 0 || way.1 == 0;
                let there = crowd[ground.index(to)];
                // Whoever stands right beside it has to be gone around. An enemy
                // it goes for is where it wants to be, but not a place to step on.
                if here == squad.at && (there == 1 || there == 2) {
                    continue;
                }
                if closed(to) && !straight {
                    continue;
                }
                let step = match there {
                    3 if squad.attacks => BREAK,
                    1 | 2 if to != goal => STEP + CROWD,
                    _ => STEP,
                };
                let cost = cost + if straight { step } else { step * 14 / 10 };
                let first = if here == squad.at { to } else { first };
                let next = &mut best[ground.index(to)];
                if cost < next.0 {
                    *next = (cost, first);
                    open.push(Reverse((cost, to)));
                }
            }
        }
        Some(closest.2).filter(|&next| next != squad.at)
    }

    fn over(&mut self, ground: &Ground) -> Option<Report> {
        let place = ground.field.map.entrance;
        let near = |attacks: bool, tiles: i32| {
            let mut side = self.squads.iter().filter(|s| s.attacks == attacks);
            side.any(|s| apart(s.at, place) <= tiles)
        };
        self.held = match near(true, 1) && !near(false, 2) {
            true => self.held + 1,
            false => 0,
        };
        let war = ground.adventure.war.as_ref();
        let rout = war.map_or(100, |w| w.rout);
        let takes = war.map_or(0, |w| w.field.capture) * TICKS_PER_DAY;
        let left = |attackers: bool| i64::from(self.tally(attackers).0);
        let late = self.tick >= (LONGEST * TICKS_PER_DAY) as u64;
        let beaten = is_routed(&self.fallen_attackers, left(true), rout);
        let gone = is_routed(&self.fallen_defenders, left(false), rout);
        let held = if self.yielded {
            self.attacking
        } else if beaten || late {
            true
        } else if gone || takes > 0 && self.held >= takes {
            false
        } else {
            return None;
        };
        let mut wrecked = std::mem::take(&mut self.wrecked);
        if !held {
            wrecked.extend(self.battle.spoils(&mut Rng::new(self.seed)));
        }
        Some(Report {
            held,
            fallen_attackers: self.fallen_attackers.clone(),
            fallen_defenders: self.fallen_defenders.clone(),
            wrecked,
        })
    }
}

/// What a squad does that captains lead.
fn usual_order(ground: &Ground, squad: &Squad) -> Order {
    match squad.attacks {
        true => Order::Advance(ground.field.map.entrance),
        false => Order::Guard(squad.to.unwrap_or(squad.at)),
    }
}

#[cfg(test)]
#[path = "field_tests.rs"]
mod tests;
