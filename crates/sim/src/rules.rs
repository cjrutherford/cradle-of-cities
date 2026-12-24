//! An adventure made ready to run: names looked up once, days turned into ticks.

use content::{Adventure, Amount, Appeal, Defence, Named, Problem, Roaming, Speed, TICKS_PER_DAY};

/// Positions in the adventure's lists.
pub type GoodId = usize;
pub type ServiceId = usize;
pub type KindId = usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    /// At least this percentage of a month's use.
    Good(GoodId, i32),
    Service(ServiceId),
    /// At least this much from the buildings around it.
    Appeal(i32),
}

#[derive(Debug)]
pub struct Level {
    pub room: i32,
    pub tax: i32,
    /// Everything needed to be at this level, the levels below included.
    pub needs: Vec<Need>,
    /// Which soldiers it gives, and how many of every 100 people.
    pub levy: Option<(usize, i32)>,
}

#[derive(Debug)]
pub struct Makes {
    pub good: GoodId,
    pub amount: i32,
    pub ticks: i32,
    pub uses: Vec<(GoodId, i32)>,
    pub terrain: Option<u8>,
    pub walker: usize,
    pub load: i32,
}

#[derive(Debug)]
pub struct Fetches {
    pub goods: Vec<GoodId>,
    pub walker: usize,
    pub load: i32,
}

#[derive(Debug)]
pub struct Round {
    pub walker: usize,
    pub tiles: usize,
    pub rest_ticks: i32,
    pub goods: Vec<GoodId>,
    pub load: i32,
    pub services: Vec<ServiceId>,
}

/// What it takes to build one, besides money.
#[derive(Debug)]
pub struct Site {
    /// By good.
    pub goods: Vec<i32>,
    pub walker: usize,
    pub load: i32,
}

#[derive(Debug)]
pub struct Hazard {
    /// Keeps it away.
    pub service: Option<ServiceId>,
    /// Out of 100 each day.
    pub spreads: i32,
}

/// What one kind of building does.
#[derive(Debug)]
pub struct Kind {
    pub size: i32,
    pub cost: i32,
    pub jobs: i32,
    pub reach: i32,
    /// The first in which it can be built, counting from 0.
    pub chapter: usize,
    /// Empty unless people live here.
    pub levels: Vec<Level>,
    /// Of 100 people who live here.
    pub workers: i32,
    pub appeal: Option<Appeal>,
    pub defence: Option<Defence>,
    pub makes: Option<Makes>,
    pub fetches: Option<Fetches>,
    pub round: Option<Round>,
    pub site: Option<Site>,
    /// Whether traders from other cities come here.
    pub trades: bool,
    /// By hazard: how much of 100 it builds up in a month.
    pub risks: Vec<(usize, i32)>,
    /// By good: room for it, whether carts may bring it, and whether it is
    /// here to be fetched by others.
    pub room: Vec<i32>,
    pub takes: Vec<bool>,
    pub stores: Vec<bool>,
}

impl Kind {
    pub fn is_home(&self) -> bool {
        !self.levels.is_empty()
    }

    /// Whether there is anything to do here that takes a road. A statue only
    /// has to stand there.
    pub fn needs_road(&self) -> bool {
        self.is_home()
            || self.jobs > 0
            || self.site.is_some()
            || self.makes.is_some()
            || self.fetches.is_some()
            || self.round.is_some()
            || self.takes.contains(&true)
    }

    /// Whether it is built on a road.
    pub fn is_gate(&self) -> bool {
        self.defence.is_some_and(|d| d.gate)
    }

    /// Whether appeal is anything to this building.
    pub fn minds_appeal(&self) -> bool {
        let needs = self.levels.iter().flat_map(|l| &l.needs);
        self.appeal.is_some() || needs.into_iter().any(|n| matches!(n, Need::Appeal(_)))
    }
}

#[derive(Debug)]
pub struct Rules {
    /// Where everything came from, for names and looks.
    pub adventure: Adventure,
    pub kinds: Vec<Kind>,
    /// Sub-tile units per tick, by walker type.
    pub speeds: Vec<i32>,
    /// What each kind of soldier looks like: positions in the walkers.
    pub troops: Vec<usize>,
    pub service_ticks: Vec<u64>,
    pub month: i32,
    pub settler: usize,
    pub tax_service: Option<ServiceId>,
    pub hazards: Vec<Hazard>,
    /// Position in the adventure's levels of the one that was chosen. The numbers
    /// in `adventure` are those of this level already.
    pub difficulty: Option<usize>,
}

impl Rules {
    /// Fails with what the creator has to fix first.
    pub fn new(adventure: Adventure) -> Result<Self, Vec<Problem>> {
        let problems = adventure.blocking_problems();
        if !problems.is_empty() {
            return Err(problems);
        }
        // `blocking_problems` has checked that everything referred to exists.
        let a = &adventure;
        let good = |id: &String| at(&a.goods, id);
        let service = |id: &String| at(&a.services, id);
        let walker = |id: &String| at(&a.walkers, id);
        let goods = |ids: &[String]| ids.iter().map(good).collect::<Vec<_>>();
        let mut kinds = Vec::new();
        for b in &a.buildings {
            let mut room = vec![0; a.goods.len()];
            let mut takes = vec![false; a.goods.len()];
            let mut stores = vec![false; a.goods.len()];
            if let Some(m) = &b.makes {
                room[good(&m.good)] = m.amount * m.batches_kept;
                for Amount { good: used, amount } in &m.uses {
                    room[good(used)] = amount * m.batches_kept;
                    takes[good(used)] = true;
                }
            }
            for g in b.stores.iter().flat_map(|s| goods(&s.goods)) {
                room[g] = b.stores.as_ref().map_or(0, |s| s.room);
                (takes[g], stores[g]) = (true, true);
            }
            for g in b.fetches.iter().flat_map(|f| goods(&f.goods)) {
                room[g] = b.fetches.as_ref().map_or(0, |f| f.room);
            }
            let mut needs: Vec<Need> = Vec::new();
            let mut levels = Vec::new();
            for (i, level) in b.home.iter().flat_map(|h| &h.levels).enumerate() {
                // Settlers move into the first level whatever it asks for.
                for need in level.needs.iter().filter(|_| i > 0) {
                    match need {
                        content::Need::Good { good: id, percent } => {
                            let g = good(id);
                            needs.retain(|n| !matches!(n, Need::Good(old, _) if *old == g));
                            needs.push(Need::Good(g, *percent));
                        }
                        content::Need::Service { service: id } => {
                            let need = Need::Service(service(id));
                            if !needs.contains(&need) {
                                needs.push(need);
                            }
                        }
                        content::Need::Appeal { amount } => {
                            needs.retain(|n| !matches!(n, Need::Appeal(_)));
                            needs.push(Need::Appeal(*amount));
                        }
                    }
                }
                levels.push(Level {
                    room: level.room,
                    tax: level.tax,
                    needs: needs.clone(),
                    levy: (level.levy.as_ref()).map(|l| (at(&a.troops, &l.troop), l.percent)),
                });
            }
            kinds.push(Kind {
                size: b.size,
                cost: b.cost,
                jobs: b.jobs,
                reach: b.road_reach,
                chapter: a
                    .chapters
                    .iter()
                    .position(|c| c.buildings.contains(&b.id))
                    .map_or(0, |c| c + 1),
                levels,
                workers: (b.home.as_ref())
                    .and_then(|h| h.workers_per_100)
                    .unwrap_or(a.rules.workers_per_100),
                appeal: b.appeal,
                defence: b.defence,
                makes: b.makes.as_ref().map(|m| Makes {
                    good: good(&m.good),
                    amount: m.amount,
                    ticks: m.days * TICKS_PER_DAY,
                    uses: m.uses.iter().map(|u| (good(&u.good), u.amount)).collect(),
                    terrain: m.terrain.as_ref().map(|t| at(&a.terrain, t) as u8),
                    walker: walker(&m.walker),
                    load: m.load,
                }),
                fetches: b.fetches.as_ref().map(|f| Fetches {
                    goods: goods(&f.goods),
                    walker: walker(&f.walker),
                    load: f.load,
                }),
                round: b.round.as_ref().map(|r| Round {
                    walker: walker(&r.walker),
                    tiles: r.tiles as usize,
                    rest_ticks: r.rest_days * TICKS_PER_DAY,
                    goods: goods(&r.goods),
                    load: r.load,
                    services: r.services.iter().map(service).collect(),
                }),
                site: b.site.as_ref().map(|s| {
                    let mut by_good = vec![0; a.goods.len()];
                    for part in &s.goods {
                        by_good[good(&part.good)] = part.amount;
                    }
                    Site {
                        goods: by_good,
                        walker: walker(&s.walker),
                        load: s.load,
                    }
                }),
                trades: b.trades,
                risks: (b.risks.iter())
                    .map(|r| (at(&a.hazards, &r.hazard), r.percent))
                    .collect(),
                room,
                takes,
                stores,
            });
        }
        let speed = |w: &content::Walker| match w.speed {
            Speed::Slow => 8,
            Speed::Normal => 16,
            Speed::Fast => 32,
        };
        let ticks = |s: &content::Service| (s.days * TICKS_PER_DAY) as u64;
        Ok(Self {
            kinds,
            speeds: a.walkers.iter().map(speed).collect(),
            troops: a.troops.iter().map(|t| walker(&t.walker)).collect(),
            service_ticks: a.services.iter().map(ticks).collect(),
            month: a.month_ticks(),
            settler: walker(&a.rules.settler),
            hazards: (a.hazards.iter())
                .map(|h| Hazard {
                    service: h.service.as_ref().map(service),
                    spreads: h.spreads,
                })
                .collect(),
            difficulty: None,
            tax_service: a.rules.tax_service.as_ref().map(service),
            adventure,
        })
    }

    pub(crate) fn set_difficulty(&mut self, id: &str) {
        self.difficulty = content::find(&self.adventure.difficulties, id);
    }

    /// The level this town is played at.
    pub fn difficulty(&self) -> Option<&content::Difficulty> {
        self.adventure.difficulties.get(self.difficulty?)
    }

    pub fn roaming(&self) -> Roaming {
        self.adventure.rules.roaming
    }
}

fn at<T: Named>(list: &[T], id: &str) -> usize {
    content::find(list, id).unwrap_or_default()
}
