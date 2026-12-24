//! The ways that goods take to and from the chosen building, for the player to
//! see. The town works them out; here they are only kept until they change.

use bevy::prelude::*;
use sim::flows::Flow;
use sim::town::{Tile, Town};

use crate::World;
use crate::play::Play;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trip {
    pub flow: Flow,
    /// Whether it ends at the chosen building, rather than begins there.
    pub arrives: bool,
    /// By road, from where the goods are to where they go.
    pub path: Vec<Tile>,
}

/// Now and then is enough: ways change only when something is built or runs out.
const SECONDS: f32 = 0.5;

pub fn follow(
    world: Res<World>,
    mut play: ResMut<Play>,
    clock: Res<Time<Real>>,
    mut last: Local<(Option<u32>, f32)>,
) {
    let World::Game(town) = &*world else { return };
    let (chosen, now) = (play.selected, clock.elapsed_secs());
    if chosen == last.0 && now - last.1 < SECONDS {
        return;
    }
    *last = (chosen, now);
    let trips = chosen.map_or_else(Vec::new, |id| of(town, id));
    // Whatever shows the choice is drawn again on a change.
    if trips != play.trips {
        play.trips = trips;
    }
}

pub fn of(town: &Town, id: u32) -> Vec<Trip> {
    let trip = |flow: Flow| Trip {
        flow,
        arrives: flow.to == id,
        path: town.road_between(flow.from, flow.to),
    };
    town.flows(id).into_iter().map(trip).collect()
}

/// Whether it arrives, the good, and how many of each kind it comes from or
/// goes to.
type Told = (bool, usize, Vec<(usize, usize)>);

/// "Gets fleece from Sheep pasture (3). Sends oil to Market."
pub fn words(town: &Town, trips: &[Trip]) -> String {
    let adventure = &town.rules().adventure;
    // Each good and way once, with every building of a kind counted.
    let mut told: Vec<Told> = Vec::new();
    for t in trips {
        let other = if t.arrives { t.flow.from } else { t.flow.to };
        let Some(b) = town.building(other) else {
            continue;
        };
        let known = |x: &&mut Told| (x.0, x.1) == (t.arrives, t.flow.good);
        let kinds = match told.iter_mut().find(known) {
            Some(x) => &mut x.2,
            None => {
                told.push((t.arrives, t.flow.good, Vec::new()));
                &mut told.last_mut().expect("just added").2
            }
        };
        match kinds.iter_mut().find(|k| k.0 == b.kind) {
            Some(k) => k.1 += 1,
            None => kinds.push((b.kind, 1)),
        }
    }
    told.sort_by_key(|x| (!x.0, x.1));
    let part = |arrives: bool| {
        let one = |(_, good, kinds): &Told| {
            let names = kinds.iter().map(|&(kind, n)| {
                let name = &adventure.buildings[kind].name;
                match n {
                    1 => name.clone(),
                    n => format!("{name} ({n})"),
                }
            });
            let way = if arrives { "from" } else { "to" };
            let names = names.collect::<Vec<_>>().join(" and ");
            format!("{} {way} {names}", adventure.goods[*good].name)
        };
        let all: Vec<_> = told.iter().filter(|x| x.0 == arrives).map(one).collect();
        match (all.is_empty(), arrives) {
            (true, _) => None,
            (_, true) => Some(format!("Gets {}.", all.join(", "))),
            (_, false) => Some(format!("Sends {}.", all.join(", "))),
        }
    };
    let both: Vec<_> = [true, false].into_iter().filter_map(part).collect();
    both.join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_store_tells_where_its_goods_come_from_and_go() {
        let mut town = Town::new(crate::games().remove(0), 1).unwrap();
        crate::demo::run(&mut town, 8_000);
        let named = |name: &str| {
            let of_kind = |b: usize| town.rules().adventure.buildings[b].name == name;
            let mut all = town.buildings();
            all.find(|(_, b)| of_kind(b.kind)).unwrap().0
        };
        let store = of(&town, named("Storehouse"));
        assert_eq!(
            words(&town, &store),
            "Gets fleece from Sheep pasture (2), oil from Olive press. \
             Sends fleece to Market (2), oil to Market (2)."
        );
        let grove = of(&town, named("Olive grove"));
        assert_eq!(words(&town, &grove), "Sends olives to Olive press.");
        for trip in store.iter().chain(&grove) {
            assert!(!trip.path.is_empty());
            let near = |w: &[Tile]| (w[0].0 - w[1].0).abs() + (w[0].1 - w[1].1).abs() == 1;
            assert!(trip.path.windows(2).all(near), "{trip:?}");
        }
    }
}
