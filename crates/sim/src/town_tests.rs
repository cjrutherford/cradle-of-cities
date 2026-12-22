use super::*;
use crate::rules::Need;
use crate::{Status, TILE};

const BOTH: [Roaming; 2] = [Roaming::Patrol, Roaming::Classic];

const FOOD: GoodId = 0;

fn run(town: &mut Town, ticks: u32) {
    for _ in 0..ticks {
        town.step();
        for good in 0..town.totals.len() {
            let t = town.totals(good);
            let accounted = t.used + t.lost + town.present(good);
            assert_eq!(t.made, accounted, "good {good} leaked");
        }
    }
}

fn adventure() -> Adventure {
    Adventure::read(include_str!("../reference.json")).unwrap()
}

/// The reference adventure without any roads but the way in.
fn empty(change: impl FnOnce(&mut Adventure)) -> Town {
    let mut adventure = adventure();
    adventure.events.clear();
    change(&mut adventure);
    Town::new(adventure, 1).unwrap()
}

fn kind(id: &str) -> KindId {
    content::find(&adventure().buildings, id).unwrap()
}

fn find(town: &Town, id: &str) -> Vec<u32> {
    let kind = kind(id);
    let found = town.buildings().filter(|(_, b)| b.kind == kind);
    found.map(|(id, _)| id).collect()
}

fn top_level(town: &Town) -> usize {
    town.rules().kinds[kind("house")].levels.len() - 1
}

fn order(town: &mut Town, command: Command) {
    town.apply(&command)
        .unwrap_or_else(|e| panic!("{command:?}: {e:?}"));
}

/// The market's seller, while out.
fn seller(town: &Town) -> Option<&Walker> {
    let market = find(town, "market")[0];
    let selling = |w: &&Walker| matches!(w.job, Job::Round { home, .. } if home == market);
    town.walkers().iter().find(selling)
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
        run(&mut town, 24_000);
        let homes = find(&town, "house");
        let top = top_level(&town);
        let levels: Vec<usize> = homes.iter().map(|id| town.buildings[id].level).collect();
        println!(
            "{roaming:?} people {} money {} levels {levels:?} totals {:?}",
            town.people(),
            town.money(),
            town.totals
        );
        for (good, about) in town.rules().adventure.goods.iter().enumerate() {
            assert!(
                town.totals(good).used > 50,
                "{roaming:?}: no {}",
                about.name
            );
        }
        let grown = levels.iter().filter(|&&l| l == top).count();
        assert!(grown * 2 > homes.len(), "{roaming:?}: only {grown} thrive");
        // What is in the granary comes and goes, so only the others are sure.
        let goals = town.goals();
        assert_eq!(goals[3], (town.stored(FOOD), 10));
        assert!(goals[..3].iter().all(|(have, want)| have >= want));
        assert_eq!(town.outcome(), Outcome::Won);
    }
}

#[test]
fn hungry_houses_shrink_and_say_why() {
    let mut town = reference_town(Roaming::Patrol);
    run(&mut town, 16_000);
    let people = town.people();
    for gone in [find(&town, "granary"), find(&town, "market")].concat() {
        let b = town.building(gone).unwrap();
        let at = (b.x, b.y);
        order(&mut town, Command::Remove(vec![at]));
    }
    run(&mut town, 9_000);
    let missing = Status::Missing {
        need: Need::Good(FOOD, 1),
        passes: false,
    };
    for id in find(&town, "house") {
        assert_eq!(town.building(id).unwrap().level, 0);
        assert_eq!(town.status(id), Some(missing));
    }
    for id in find(&town, "farm") {
        assert_eq!(town.status(id), Some(Status::NowhereToSend(FOOD)));
    }
    assert!(town.people() < people);
    assert!(
        town.people() > 0,
        "huts keep their people, so a town can recover"
    );
}

#[test]
fn makers_come_before_stores_and_stop_without_ingredients() {
    let mut town = reference_town(Roaming::Patrol);
    run(&mut town, 8_000);
    let grove = town.building(find(&town, "grove")[0]).unwrap();
    let at = (grove.x, grove.y);
    order(&mut town, Command::Remove(vec![at]));
    run(&mut town, 4_000);
    let press = find(&town, "press")[0];
    let olives = content::find(&adventure().goods, "olives").unwrap();
    assert_eq!(town.status(press), Some(Status::NoIngredient(olives)));
}

#[test]
fn houses_pay_only_where_tax_is_collected() {
    let paid = |service: Option<&str>, collected: bool| {
        let mut town = reference_town(Roaming::Patrol);
        let mut adventure = town.rules().adventure.clone();
        adventure.rules.tax_service = service.map(str::to_string);
        town.rules = Shared(Arc::new(Rules::new(adventure).unwrap()));
        if !collected {
            let office = town.building(find(&town, "tax-office")[0]).unwrap();
            let at = (office.x, office.y);
            order(&mut town, Command::Remove(vec![at]));
        }
        let before = town.money();
        run(&mut town, 12_000);
        town.money() - before
    };
    assert!(paid(Some("tax"), true) > 0);
    assert_eq!(paid(Some("tax"), false), 0);
    assert!(paid(None, false) > 0, "houses pay by themselves");
}

#[test]
fn an_adventure_with_a_blocking_problem_does_not_start() {
    let mut broken = adventure();
    broken.buildings[1].makes.as_mut().unwrap().good = "gold".into();
    let problems = Town::new(broken, 1).err().unwrap();
    assert!(problems[0].text.contains("gold"), "{problems:?}");
}

#[test]
fn a_patrol_takes_the_route_it_shows_every_trip() {
    let mut town = reference_town(Roaming::Patrol);
    let route = town.reach(find(&town, "market")[0]);
    let (mut trip, mut trips) = (Vec::new(), 0);
    for _ in 0..16_000 {
        town.step();
        match seller(&town) {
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
            job: Job::Round { trail, .. },
            ..
        }) = seller(&town)
            && trail.len() == 20
        {
            ends.insert((x / TILE, y / TILE));
        }
    }
    assert!(ends.len() > 1, "always at {ends:?} after 20 steps");
}

#[test]
fn roadblocks_stop_rounds_but_not_carts_and_settlers() {
    for roaming in BOTH {
        let mut town = reference_town(roaming);
        let (_, y) = town.entrance();
        // Between the market and the farms, and across the way to the far row.
        order(&mut town, Command::Roadblock((12, y)));
        order(&mut town, Command::Roadblock((32, y + 3)));
        let mut delivered = false;
        for _ in 0..12_000 {
            town.step();
            if let Some(w) = seller(&town) {
                delivered = true;
                let (x, wy) = (w.x / TILE, w.y / TILE);
                assert!(x >= 13 && wy <= y + 3, "{roaming:?} roamed to {x},{wy}");
            }
        }
        assert!(delivered, "carts bring food past the roadblock");
        let far = town
            .buildings()
            .filter(|(_, b)| b.kind == kind("house") && b.y > y + 7);
        for (_, b) in far {
            assert_eq!((b.level, b.stock[FOOD]), (0, 0));
            assert!(b.people > 0, "settlers pass the roadblock");
        }
    }
}

#[test]
fn nothing_works_without_a_road_and_each_building_says_so() {
    let mut town = empty(|_| {});
    for (id, x) in [("house", 40), ("farm", 44), ("granary", 48), ("market", 54)] {
        order(&mut town, Command::Build(kind(id), (x, 10)));
    }
    run(&mut town, 2_000);
    assert!(town.walkers().is_empty());
    for (id, b) in town.buildings() {
        assert_eq!(town.status(id), Some(Status::NoRoad), "{b:?}");
    }
}

#[test]
fn refusals_change_nothing() {
    let mut town = empty(|_| {});
    let (_, y) = town.entrance();
    let grass = (4, 4);
    for tile in square(grass, 3) {
        let at = town.index(tile);
        town.terrain[at] = 0;
    }
    let meadow = content::find(&adventure().terrain, "meadow").unwrap();
    let cases = [
        (Command::Build(kind("house"), (63, 63)), Refusal::OffMap),
        (Command::Build(kind("house"), (2, y - 1)), Refusal::Occupied),
        (
            Command::Build(kind("farm"), grass),
            Refusal::NeedsTerrain(meadow),
        ),
        (Command::Build(kind("house"), (50, 0)), Refusal::BadGround),
        (Command::Road(vec![(50, 1), (50, 0)]), Refusal::BadGround),
        (Command::Build(99, (4, 4)), Refusal::NothingThere),
        (Command::Roadblock((4, 4)), Refusal::NeedsRoad),
        (Command::Remove(vec![(4, 4)]), Refusal::NothingThere),
        (Command::Remove(vec![(0, y)]), Refusal::Entrance),
        (Command::Road(vec![(5, 5), (-1, 5)]), Refusal::OffMap),
        (
            Command::Road(square((20, 1), 25).collect()),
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
    let mut town = empty(|_| {});
    let (_, y) = town.entrance();
    let road = Command::Road(vec![(15, y), (16, y), (17, y), (17, y)]);
    assert_eq!(town.apply(&road), Ok(8));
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
            assert!(
                town.buildings()
                    .all(|(_, b)| b.workers <= town.kind(b).jobs)
            );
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
                _ => Command::Build(dice.below(9) as usize, a),
            };
            town.money += 50;
            let _ = town.apply(&command);
            run(&mut town, 40);
            for (_, b) in town.buildings() {
                let stocked = b.stock.iter().all(|&s| s >= 0);
                assert!(stocked && b.people >= 0 && b.workers >= 0, "{b:?}");
                let level = town.kind(b).levels.get(b.level);
                assert!(level.is_none_or(|l| b.people <= l.room));
            }
        }
        town.checksum()
    };
    for roaming in BOTH {
        assert_eq!(play(5, roaming), play(5, roaming));
        assert_ne!(play(5, roaming), play(6, roaming));
    }
}

#[test]
fn time_runs_out_only_if_the_goals_were_not_met() {
    let play = |people: i32| {
        let mut town = empty(|a| {
            a.goals = vec![Goal::People { count: people }];
            a.rules.months = Some(2);
        });
        let (x, y) = town.entrance();
        order(&mut town, Command::Build(kind("house"), (x + 1, y + 1)));
        let month = town.rules().month as u32;
        run(&mut town, 2 * month - 1);
        let before = town.outcome();
        run(&mut town, 1);
        (before, town.outcome())
    };
    assert_eq!(play(1), (Outcome::Won, Outcome::Won));
    assert_eq!(play(5_000), (Outcome::Open, Outcome::Lost));
}

#[test]
fn hints_follow_what_the_player_does_and_never_go_back() {
    let hint = |until| content::Hint {
        text: "Do it.".into(),
        until,
    };
    let house = |count| Goal::Buildings {
        building: "house".into(),
        count,
    };
    let mut town = empty(|a| {
        a.hints = vec![
            hint(house(1)),
            hint(house(2)),
            hint(Goal::People { count: 1 }),
        ];
    });
    assert_eq!(town.hint(), Some(0));
    let (x, y) = town.entrance();
    // Out of reach of the road, it does not count.
    order(&mut town, Command::Build(kind("house"), (x + 1, y + 9)));
    assert_eq!(town.hint(), Some(0));
    order(&mut town, Command::Build(kind("house"), (x + 1, y + 1)));
    assert_eq!(town.hint(), Some(1));
    order(&mut town, Command::Remove(vec![(x + 1, y + 1)]));
    assert_eq!(town.hint(), Some(1));
    order(&mut town, Command::Build(kind("house"), (x + 1, y + 1)));
    order(&mut town, Command::Build(kind("house"), (x + 3, y + 1)));
    assert_eq!(town.hint(), Some(2));
    run(&mut town, 2_000);
    assert_eq!(town.hint(), None);
}

/// A terrace two levels up beside the way in, and one tile between them that
/// lies halfway.
fn terrace(climb: i32) -> Town {
    empty(|a| {
        a.rules.road_climb = climb;
        let (_, y) = a.map.entrance;
        for (x, y) in square((16, y - 8), 16) {
            a.map.set_ground(x, y, '.');
            a.map.set_height(x, y, 2);
        }
        a.map.set_ground(15, y, '.');
        a.map.set_height(15, y, 1);
    })
}

#[test]
fn roads_climb_only_as_far_as_the_adventure_lets_them() {
    let (_, y) = terrace(1).entrance();
    let up = |town: &mut Town| {
        for x in 10..22 {
            order(town, Command::Road(vec![(x, y)]));
        }
        order(town, Command::Build(kind("house"), (19, y - 2)));
        let house = find(town, "house")[0];
        town.connected(&town.buildings[&house])
    };
    assert!(!up(&mut terrace(0)));
    assert!(up(&mut terrace(1)));

    let mut town = terrace(1);
    // Straight up the side, without the tile between.
    let steep = Command::Road(vec![(15, y + 1), (16, y + 1)]);
    assert_eq!(town.apply(&steep), Err(Refusal::TooSteep));
    let across = Command::Build(kind("house"), (15, y + 1));
    assert_eq!(town.apply(&across), Err(Refusal::Uneven));
}

#[test]
fn settlers_walk_up_and_nobody_serves_across_a_cliff() {
    let mut town = terrace(1);
    let (_, y) = town.entrance();
    for x in 10..30 {
        order(&mut town, Command::Road(vec![(x, y)]));
    }
    // Beside the lower road, but on the terrace.
    order(
        &mut town,
        Command::Road(vec![(15, y), (15, y + 1), (15, y + 2)]),
    );
    order(&mut town, Command::Build(kind("house"), (16, y + 1)));
    let house = find(&town, "house")[0];
    assert!(town.houses_near((17, y)).contains(&house));
    assert!(!town.houses_near((15, y + 2)).contains(&house));
    run(&mut town, 1500);
    assert!(town.buildings[&house].people > 0);
    for w in town.walkers() {
        assert!(town.is_road((w.x / TILE, w.y / TILE)));
    }
}
