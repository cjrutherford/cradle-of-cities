//! Answers for the player.

use crate::rules::{GoodId, Need};
use crate::town::{Building, Job, Town, Walker};
use content::Staffing;

/// What most holds a building back, for the player to act on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    /// By position in the adventure's hazards. The building is lost in so many
    /// days unless someone ends it.
    Struck {
        hazard: usize,
        days: i32,
    },
    NoRoad,
    Constructing {
        remaining: i32,
    },
    AwaitingSettlers,
    /// The next level needs this and the home has none of it. `passes` says
    /// whether someone who brings it has come by lately.
    Missing {
        need: Need,
        passes: bool,
    },
    /// The next level needs more appeal than there is around it.
    Dull {
        has: i32,
        needs: i32,
    },
    /// Has some, but too little at a time to grow further.
    Low(GoodId),
    /// Has what it needs and is about to grow.
    Improving,
    Thriving,
    NoWorkers,
    /// The player wants no work done here.
    Closed,
    FewWorkers,
    NoIngredient(GoodId),
    /// Nobody in town takes this in.
    NowhereToSend(GoodId),
    /// Everyone who takes this in is full.
    StoresFull(GoodId),
    NothingToHandOut,
    Working,
    /// A building site that still needs so much of this. `stored` says whether
    /// there is any in the stores.
    Unbuilt {
        good: GoodId,
        missing: i32,
        stored: bool,
    },
    /// Has lost something this level needs, and shrinks in so many days
    /// unless it comes back.
    Slipping {
        need: Need,
        days: i32,
    },
}

impl Town {
    pub fn status(&self, id: u32) -> Option<Status> {
        let b = self.buildings.get(&id)?;
        if let Some((hazard, days)) = self.struck(id) {
            return Some(Status::Struck { hazard, days });
        }
        let kind = self.kind(b);
        let Some(&door) = self.doors(b).first() else {
            return Some(match kind.needs_road() {
                true => Status::NoRoad,
                false => Status::Working,
            });
        };
        if let Some(missing) = self.site(id) {
            if self.positions(id, b) > 0 {
                if self.staffing(b.kind) == Staffing::Closed {
                    return Some(Status::Closed);
                }
                if b.workers == 0 {
                    return Some(Status::NoWorkers);
                }
            }
            if let Some((done, days)) = self.construction(id)
                && missing.iter().all(|&n| n == 0)
            {
                return Some(Status::Constructing {
                    remaining: days - done,
                });
            }
            // What cannot be had yet is what the player has to see to.
            let mut goods: Vec<GoodId> = (0..missing.len()).filter(|&g| missing[g] > 0).collect();
            goods.sort_by_key(|&g| self.stored(g) > 0);
            return goods.first().map(|&good| Status::Unbuilt {
                good,
                missing: missing[good],
                stored: self.stored(good) > 0,
            });
        }
        if kind.is_home() {
            return Some(self.home_status(b));
        }
        if kind.jobs > 0 && self.staffing(b.kind) == Staffing::Closed {
            return Some(Status::Closed);
        }
        if !self.staffed(id) {
            return Some(Status::NoWorkers);
        }
        if let Some(makes) = &kind.makes {
            let good = makes.good;
            let load = b.stock[good].min(makes.load);
            if load > 0 && self.taker(door, good, load).is_none() {
                let takes = |(&id, b): (&u32, &Building)| {
                    self.kind(b).takes[good] && self.staffed(id) && self.connected(b)
                };
                return Some(match self.buildings.iter().any(takes) {
                    true => Status::StoresFull(good),
                    false => Status::NowhereToSend(good),
                });
            }
            if let Some(good) = self.lacks(b) {
                return Some(Status::NoIngredient(good));
            }
        }
        if let Some(round) = &kind.round {
            let out = |w: &Walker| matches!(w.job, Job::Round { home, .. } if home == id);
            let empty = !round.goods.is_empty() && round.goods.iter().all(|&g| b.stock[g] == 0);
            if empty && round.services.is_empty() && !self.walkers.iter().any(out) {
                return Some(Status::NothingToHandOut);
            }
        }
        Some(match b.workers < kind.jobs {
            true => Status::FewWorkers,
            false => Status::Working,
        })
    }

    fn home_status(&self, b: &Building) -> Status {
        if b.people == 0 {
            return Status::AwaitingSettlers;
        }
        if let Some((need, days)) = self.slipping(b) {
            return Status::Slipping { need, days };
        }
        let deserved = self.deserved_level(b);
        let Some(next) = self.kind(b).levels.get(deserved + 1) else {
            return match b.level < deserved {
                true => Status::Improving,
                false => Status::Thriving,
            };
        };
        let lately =
            |t: &Option<u64>| t.is_some_and(|t| self.tick - t < 3 * self.rules.month as u64);
        // Some need of the next level is unmet, or the home would deserve it.
        let unmet = next.needs.iter().find(|&&n| !self.met(b, n));
        match unmet.copied() {
            Some(Need::Good(good, _)) if b.stock[good] > 0 => Status::Low(good),
            Some(Need::Appeal(needs)) => Status::Dull {
                has: self.appeal(b),
                needs,
            },
            Some(need @ Need::Good(good, _)) => Status::Missing {
                need,
                passes: lately(&b.offered[good]),
            },
            Some(need @ Need::Service(service)) => Status::Missing {
                need,
                passes: lately(&b.served[service]),
            },
            None => Status::Improving,
        }
    }

    /// What a home lacks to stay as grand as it is, and in how many days it
    /// shrinks for want of it.
    pub fn slipping(&self, b: &Building) -> Option<(Need, i32)> {
        let deserved = self.deserved_level(b);
        if b.people == 0 || b.level <= deserved {
            return None;
        }
        let needs = &self.kind(b).levels[deserved + 1].needs;
        let need = needs.iter().find(|&&n| !self.met(b, n))?;
        let days = self.rules.adventure.rules.days_to_shrink + b.trend.min(0);
        Some((*need, days.max(1)))
    }

    /// Homes past half the time that they do without. One that waits a little for
    /// the next visit is not worth a warning.
    pub fn homes_about_to_shrink(&self) -> impl Iterator<Item = u32> {
        let half = self.rules.adventure.rules.days_to_shrink / 2;
        let late = move |b: &Building| -b.trend > half && self.slipping(b).is_some();
        let homes = self.buildings.iter().filter(move |(_, b)| late(b));
        homes.map(|(&id, _)| id)
    }

    /// Whether a home pays tax, as far as collecting it goes.
    pub fn taxed(&self, b: &Building) -> bool {
        let collected = |service| self.has_service(b, service);
        self.kind(b).is_home() && self.rules.tax_service.is_none_or(collected)
    }
}
