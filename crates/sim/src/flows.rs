//! Which way goods go, for the player to see. Changes nothing.

use crate::rules::GoodId;
use crate::town::{Job, Tile, Town, Walker, ahead};

/// One building sends a good to another, or the other comes for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Flow {
    pub good: GoodId,
    pub from: u32,
    pub to: u32,
}

impl Walker {
    /// What it has on it.
    pub fn carried(&self) -> impl Iterator<Item = (GoodId, i32)> + '_ {
        let (one, many): (_, &[i32]) = match &self.job {
            &Job::Cart { good, load, .. } | &Job::Fetch { good, load, .. } => {
                (Some((good, load)), &[])
            }
            Job::Round { loads, .. } => (None, loads),
            _ => (None, &[]),
        };
        let all = one.into_iter().chain(many.iter().copied().enumerate());
        all.filter(|&(_, load)| load > 0)
    }
}

impl Town {
    /// Where goods come from to this building, and where they go from it.
    pub fn flows(&self, id: u32) -> Vec<Flow> {
        let of_this = |f: &Flow| f.from == id || f.to == id;
        let mut all = Vec::new();
        for (other, b) in self.buildings() {
            let kind = self.kind(b);
            // Only trips that could have to do with this building are looked for.
            let Some(this) = self.building(id).map(|b| self.kind(b)) else {
                break;
            };
            if let Some(makes) = &kind.makes
                && (other == id || this.takes[makes.good] || self.site(id).is_some())
                && let Some(to) = self.cart_goes(other)
            {
                let (good, from) = (makes.good, other);
                all.push(Flow { good, from, to });
            }
            if other == id || this.stores.contains(&true) {
                all.extend(self.fetched(other));
            }
        }
        all.retain(of_this);
        all
    }

    /// Where its cart is going or would go next.
    fn cart_goes(&self, id: u32) -> Option<u32> {
        let out = self.walkers().iter().find_map(|w| match w.job {
            Job::Cart { home, to, .. } if home == id => to,
            _ => None,
        });
        let b = self.building(id)?;
        let makes = self.kind(b).makes.as_ref()?;
        let door = *self.doors(b).first()?;
        out.or_else(|| self.taker(door, makes.good, makes.load))
            // All are full just now.
            .or_else(|| {
                [false, true].into_iter().find_map(|stores| {
                    let takes = self.buildings().filter(|&(id, b)| {
                        let kind = self.kind(b);
                        kind.takes[makes.good]
                            && kind.stores[makes.good] == stores
                            && self.staffed(id)
                    });
                    self.nearest(door, &takes.map(|(id, _)| id).collect::<Vec<_>>())
                })
            })
    }

    /// Everything it fetches, and from where.
    fn fetched(&self, id: u32) -> Vec<Flow> {
        let Some(b) = self.building(id) else {
            return Vec::new();
        };
        let goods: Vec<GoodId> = match (self.site(id), &self.kind(b).fetches) {
            (Some(missing), _) => (0..missing.len()).filter(|&g| missing[g] > 0).collect(),
            (None, Some(f)) => (f.goods.iter().copied().filter(|&g| self.wanted(g))).collect(),
            (None, None) => return Vec::new(),
        };
        let Some(&door) = self.doors(b).first() else {
            return Vec::new();
        };
        let source = |good: GoodId| {
            let out = self.walkers().iter().find_map(|w| match w.job {
                Job::Fetch {
                    home,
                    from,
                    good: g,
                    ..
                } if home == id && g == good => from,
                _ => None,
            });
            out.or_else(|| self.store_with(door, good)).or_else(|| {
                // None has any just now.
                let keeps = self.buildings().filter(|&(id, b)| {
                    let kind = self.kind(b);
                    kind.stores[good] && self.staffed(id) && !(kind.trades && self.is_sold(good))
                });
                self.nearest(door, &keeps.map(|(id, _)| id).collect::<Vec<_>>())
            })
        };
        let flow = |good| {
            let from = source(good)?;
            Some(Flow { good, from, to: id })
        };
        goods.into_iter().filter_map(flow).collect()
    }

    /// The shortest way by road between two buildings. Empty if there is none.
    pub fn road_between(&self, from: u32, to: u32) -> Vec<Tile> {
        let (Some(a), Some(b)) = (self.building(from), self.building(to)) else {
            return Vec::new();
        };
        let Some(&start) = self.doors(a).first() else {
            return Vec::new();
        };
        let mut path = vec![start];
        while let Ok(Some(dir)) = self.way(path[path.len() - 1], to) {
            path.push(ahead(path[path.len() - 1], dir));
        }
        match self.way(path[path.len() - 1], to).is_ok() && self.connected(b) {
            true => path,
            false => Vec::new(),
        }
    }
}
