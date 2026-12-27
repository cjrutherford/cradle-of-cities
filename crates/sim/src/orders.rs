//! What the player decides about work and stores: who gets workers first, and
//! how much of each good a store takes in.

use content::Staffing;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::rules::{GoodId, KindId};
use crate::town::{Building, Refusal, Town};

/// Only what differs from how the adventure begins.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Orders {
    staffing: BTreeMap<KindId, Staffing>,
    /// By store and good, how much of its room is used, in percent.
    room: BTreeMap<u32, BTreeMap<GoodId, i32>>,
}

/// All buildings of one kind that people work in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Workplace {
    pub kind: KindId,
    pub count: i32,
    pub workers: i32,
    /// Also counted while the kind is closed.
    pub jobs: i32,
    pub staffing: Staffing,
}

impl Orders {
    pub(crate) fn fit(&self, kinds: usize, goods: usize) -> bool {
        let mut rooms = self.room.values().flatten();
        self.staffing.keys().all(|&k| k < kinds)
            && rooms.all(|(&g, share)| g < goods && (0..=100).contains(share))
    }

    pub(crate) fn forget(&mut self, id: u32) {
        self.room.remove(&id);
    }
}

impl Town {
    /// When buildings of this kind get workers.
    pub fn staffing(&self, kind: KindId) -> Staffing {
        let usual = self.rules.adventure.buildings[kind].staffing;
        self.orders.staffing.get(&kind).copied().unwrap_or(usual)
    }

    /// How much of its room for a good a store may use, in percent.
    pub fn share_kept(&self, store: u32, good: GoodId) -> i32 {
        let store = self.orders.room.get(&store);
        store.and_then(|s| s.get(&good)).copied().unwrap_or(100)
    }

    /// Room for a good that may be used, full or not.
    pub fn space(&self, id: u32, b: &Building, good: GoodId) -> i32 {
        let room = i64::from(self.room(b, good));
        (room * i64::from(self.share_kept(id, good)) / 100) as i32
    }

    /// Every kind that stands in the town and employs people.
    pub fn workplaces(&self) -> Vec<Workplace> {
        let mut all: BTreeMap<KindId, Workplace> = BTreeMap::new();
        for (&id, b) in &self.buildings {
            let jobs = self.positions(id, b);
            if jobs == 0 || !self.connected(b) {
                continue;
            }
            let place = all.entry(b.kind).or_insert(Workplace {
                kind: b.kind,
                count: 0,
                workers: 0,
                jobs: 0,
                staffing: self.staffing(b.kind),
            });
            place.count += 1;
            place.workers += b.workers;
            place.jobs += jobs;
        }
        all.into_values().collect()
    }

    pub(crate) fn check_staffing(&self, kind: KindId) -> Result<(), Refusal> {
        let works = self
            .rules
            .adventure
            .buildings
            .get(kind)
            .is_some_and(|k| k.jobs > 0 || k.site.as_ref().is_some_and(|s| s.crew > 0));
        works.then_some(()).ok_or(Refusal::NothingThere)
    }

    pub(crate) fn check_share(&self, store: u32, good: GoodId, share: i32) -> Result<(), Refusal> {
        let b = self.buildings.get(&store);
        let stores = b.and_then(|b| self.kind(b).stores.get(good));
        let fits = stores == Some(&true) && (0..=100).contains(&share);
        fits.then_some(()).ok_or(Refusal::NothingThere)
    }

    pub(crate) fn set_staffing(&mut self, kind: KindId, staffing: Staffing) {
        if self.rules.adventure.buildings[kind].staffing == staffing {
            self.orders.staffing.remove(&kind);
        } else {
            self.orders.staffing.insert(kind, staffing);
        }
        self.share_workers();
    }

    pub(crate) fn set_share(&mut self, store: u32, good: GoodId, share: i32) {
        let goods = self.orders.room.entry(store).or_default();
        if share == 100 {
            goods.remove(&good);
        } else {
            goods.insert(good, share);
        }
        if goods.is_empty() {
            self.orders.room.remove(&store);
        }
    }
}
