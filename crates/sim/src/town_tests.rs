use super::*;

const BOTH: [Roaming; 2] = [Roaming::Patrol, Roaming::Classic];

fn run(town: &mut Town, ticks: u32) {
    for _ in 0..ticks {
        town.step();
        let t = town.totals;
        assert_eq!(
            t.grown,
            t.eaten + t.lost + town.food_present(),
            "food leaked"
        );
    }
}

fn find(town: &Town, kind: Kind) -> Vec<u32> {
    let found = town.buildings().filter(|(_, b)| b.kind == kind);
    found.map(|(id, _)| id).collect()
}

fn order(town: &mut Town, command: Command) {
    town.apply(&command)
        .unwrap_or_else(|e| panic!("{command:?}: {e:?}"));
}

fn deliverer(town: &Town) -> Option<&Walker> {
    let deliver = |w: &&Walker| matches!(w.job, Job::Deliver { .. });
    town.walkers().iter().find(deliver)
}

#[test]
fn matches_the_reference_checksum() {
    let got = reference_checksum();
    assert_eq!(got, REFERENCE_CHECKSUM, "got {got:#018x}");
}

#[test]
fn a_connected_town_feeds_itself_and_grows() {
    for roaming in BOTH {
        let mut town = reference_town(roaming);
        run(&mut town, 16_000);
        assert!(town.totals.eaten > 500, "{roaming:?}: {:?}", town.totals);
        let homes = find(&town, Kind::House);
        let top = homes
            .iter()
            .filter(|id| town.buildings[id].level == TOP_LEVEL);
        let top = top.count();
        println!(
            "{roaming:?} people {} money {} stored {} top {top}/{}",
            town.people(),
            town.money(),
            town.stored(),
            homes.len()
        );
        assert!(top * 2 > homes.len(), "{roaming:?}: only {top} thrive");
        assert!(town.money() > 0);
    }
}

#[test]
fn hungry_houses_shrink_and_say_why() {
    let mut town = reference_town(Roaming::Patrol);
    run(&mut town, 16_000);
    let people = town.people();
    let granary = town.building(find(&town, Kind::Granary)[0]).unwrap();
    let at = (granary.x, granary.y);
    order(&mut town, Command::Remove(vec![at]));
    run(&mut town, 6_000);
    for id in find(&town, Kind::House) {
        assert_eq!(town.building(id).unwrap().level, 0);
        assert_eq!(town.status(id), Some(Status::NoDeliveries));
    }
    for id in find(&town, Kind::Farm) {
        assert_eq!(town.status(id), Some(Status::NoGranary));
    }
    assert!(town.people() < people);
    assert!(
        town.people() > 0,
        "huts keep their people, so a town can recover"
    );
}

#[test]
fn a_patrol_takes_the_route_it_shows_every_trip() {
    let mut town = reference_town(Roaming::Patrol);
    let route = town.reach(find(&town, Kind::Granary)[0]);
    let (mut trip, mut trips) = (Vec::new(), 0);
    for _ in 0..16_000 {
        town.step();
        match deliverer(&town) {
            Some(w) => {
                let tile = (w.prev_x / TILE, w.prev_y / TILE);
                if trip.last() != Some(&tile) {
                    trip.push(tile);
                }
            }
            None if !trip.is_empty() => {
                // A walker that runs out of food turns for home early.
                let same = trip.iter().zip(&route).take_while(|(a, b)| a == b).count();
                assert!(same * 2 >= trip.len(), "{trip:?} is not {route:?}");
                trips += usize::from(trip == route);
                trip.clear();
            }
            None => {}
        }
    }
    assert!(trips >= 3, "only {trips} whole trips");
}

#[test]
fn classic_walkers_vary_their_route() {
    let mut town = reference_town(Roaming::Classic);
    let mut ends = std::collections::BTreeSet::new();
    for _ in 0..16_000 {
        town.step();
        if let Some(Walker {
            x,
            y,
            job: Job::Deliver { trail, .. },
            ..
        }) = deliverer(&town)
            && trail.len() == 20
        {
            ends.insert((x / TILE, y / TILE));
        }
    }
    assert!(ends.len() > 1, "always at {ends:?} after 20 steps");
}

#[test]
fn roadblocks_stop_roaming_but_not_carts_and_settlers() {
    for roaming in BOTH {
        let mut town = reference_town(roaming);
        let (_, y) = town.entrance();
        // Between the granary and the farms, and across the way to the far row.
        order(&mut town, Command::Roadblock((12, y)));
        order(&mut town, Command::Roadblock((32, y + 3)));
        let mut delivered = false;
        for _ in 0..12_000 {
            town.step();
            if let Some(w) = deliverer(&town) {
                delivered = true;
                let (x, wy) = (w.x / TILE, w.y / TILE);
                assert!(x >= 13 && wy <= y + 3, "{roaming:?} roamed to {x},{wy}");
            }
        }
        assert!(delivered, "carts bring food past the roadblock");
        let far = town
            .buildings()
            .filter(|(_, b)| b.kind == Kind::House && b.y > y + 7);
        for (_, b) in far {
            assert_eq!((b.level, b.stock), (0, 0));
            assert!(b.people > 0, "settlers pass the roadblock");
        }
    }
}

#[test]
fn nothing_works_without_a_road_and_each_building_says_so() {
    let mut town = Town::new(64, 1, Roaming::Patrol);
    town.meadow.fill(true);
    for (kind, x) in [(Kind::House, 40), (Kind::Farm, 44), (Kind::Granary, 48)] {
        order(&mut town, Command::Build(kind, (x, 10)));
    }
    run(&mut town, 2_000);
    assert!(town.walkers().is_empty());
    for (id, b) in town.buildings() {
        assert_eq!(town.status(id), Some(Status::NoRoad), "{b:?}");
    }
}

#[test]
fn refusals_change_nothing() {
    let mut town = Town::new(64, 1, Roaming::Patrol);
    let (_, y) = town.entrance();
    town.meadow.fill(false);
    let cases = [
        (Command::Build(Kind::House, (63, 63)), Refusal::OffMap),
        (Command::Build(Kind::House, (2, y - 1)), Refusal::Occupied),
        (Command::Build(Kind::Farm, (4, 4)), Refusal::NeedsMeadow),
        (Command::Roadblock((4, 4)), Refusal::NeedsRoad),
        (Command::Remove(vec![(4, 4)]), Refusal::NothingThere),
        (Command::Remove(vec![(0, y)]), Refusal::Entrance),
        (Command::Road(vec![(5, 5), (-1, 5)]), Refusal::OffMap),
        (
            Command::Road(square((20, 0), 20).collect()),
            Refusal::NoMoney,
        ),
    ];
    let before = town.checksum();
    for (command, refusal) in cases {
        assert_eq!(town.apply(&command), Err(refusal), "{command:?}");
        assert_eq!(town.checksum(), before, "{command:?} changed something");
    }
}

#[test]
fn roads_cost_only_what_is_new() {
    let mut town = Town::new(64, 1, Roaming::Patrol);
    let (_, y) = town.entrance();
    let road = Command::Road(vec![(15, y), (16, y), (17, y), (17, y)]);
    assert_eq!(town.apply(&road), Ok(2 * ROAD_COST));
    assert_eq!(town.apply(&road), Ok(0));
}

#[test]
fn workers_are_shared_without_inventing_any() {
    let mut town = reference_town(Roaming::Patrol);
    for _ in 0..4_000 {
        town.step();
        if town.ticks().is_multiple_of(20) {
            let (workers, jobs) = town.labour();
            let placed: i32 = town.buildings().map(|(_, b)| b.workers).sum();
            // Settlers may arrive after the share-out in the same tick.
            assert!(placed <= workers.min(jobs) && placed + 4 >= workers.min(jobs));
            assert!(town.buildings().all(|(_, b)| b.workers <= b.kind.jobs()));
        }
    }
}

/// Builds and demolishes at random for a long time. Nothing may panic, leak
/// food or overfill, and a second run must match exactly.
#[test]
fn survives_a_careless_player() {
    let play = |seed: u64, roaming| {
        let mut town = reference_town(roaming);
        let mut dice = Rng::new(seed);
        for _ in 0..400 {
            let mut at = || (dice.below(36) as i32, 28 + dice.below(16) as i32);
            let (a, b) = (at(), at());
            let line: Vec<Tile> = (a.0.min(b.0)..=a.0.max(b.0)).map(|x| (x, a.1)).collect();
            let command = match dice.below(8) {
                0 | 1 => Command::Road(line),
                2 => Command::Roadblock(a),
                3 | 4 => Command::Remove(vec![a, b]),
                n => Command::Build(Kind::ALL[n as usize - 5], a),
            };
            town.money += 50;
            let _ = town.apply(&command);
            run(&mut town, 40);
            for (_, b) in town.buildings() {
                assert!(b.stock >= 0 && b.people >= 0 && b.workers >= 0, "{b:?}");
                assert!(b.kind != Kind::House || b.people <= HOUSE_ROOM[b.level]);
            }
        }
        town.checksum()
    };
    for roaming in BOTH {
        assert_eq!(play(5, roaming), play(5, roaming));
        assert_ne!(play(5, roaming), play(6, roaming));
    }
}
