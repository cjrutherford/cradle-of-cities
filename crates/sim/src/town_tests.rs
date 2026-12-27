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
        let goals = town.reached();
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
fn a_home_says_what_it_lacks_and_when_it_shrinks_for_it() {
    let mut town = reference_town(Roaming::Patrol);
    run(&mut town, 16_000);
    let market = find(&town, "market");
    for id in market {
        let b = town.building(id).unwrap();
        let at = (b.x, b.y);
        order(&mut town, Command::Remove(vec![at]));
    }
    let shrink = town.rules().adventure.rules.days_to_shrink;
    let homes = find(&town, "house");
    let mut warned = 0;
    for _ in 0..200 {
        let before: Vec<_> = (homes.iter())
            .map(|&id| (town.building(id).unwrap().level, town.status(id)))
            .collect();
        let soon: Vec<u32> = town.homes_about_to_shrink().collect();
        run(&mut town, content::TICKS_PER_DAY as u32);
        for (&id, (level, status)) in homes.iter().zip(before) {
            if town.building(id).unwrap().level < level {
                assert!(
                    matches!(status, Some(Status::Slipping { days: 1, .. })),
                    "{status:?}"
                );
                assert!(shrink < 2 || soon.contains(&id));
                warned += 1;
            }
        }
    }
    assert!(warned > 5, "{warned}");
}

#[test]
fn people_move_to_another_home_when_theirs_shrinks_or_out_of_town() {
    let mut town = reference_town(Roaming::Patrol);
    run(&mut town, 16_000);
    let homes = find(&town, "house");
    let home = homes[0];
    let kinds = town.rules.clone();
    for id in &homes {
        let b = town.buildings.get_mut(id).unwrap();
        b.people = kinds.kinds[b.kind].levels[b.level].room;
    }
    let level = town.building(home).unwrap().level;
    let room = town.rules().kinds[kind("house")].levels[level - 1].room;
    // Nobody else moves, so that everyone out there is from this home.
    town.walkers.clear();
    let b = town.buildings.get_mut(&home).unwrap();
    b.level -= 1;
    b.people = room + 6;
    let leaving = |town: &Town| -> i32 {
        let people = town.walkers().iter().map(|w| match w.job {
            Job::Leave { people } => people,
            _ => 0,
        });
        people.sum()
    };
    let most = town.rules().adventure.rules.settlers_at_once;
    assert_eq!((most, town.crowded_out(home)), (4, 6));
    town.move_out();
    assert_eq!((town.crowded_out(home), leaving(&town)), (2, 4));
    town.move_out();
    town.move_out();
    assert_eq!((town.crowded_out(home), leaving(&town)), (0, 6));
    let (id, start) = (town.walkers[0].id, (town.walkers[0].x, town.walkers[0].y));
    let mut last = start;
    for _ in 0..4_000 {
        town.step();
        match town.walkers().iter().find(|w| w.id == id) {
            Some(w) => last = (w.x, w.y),
            None => break,
        }
    }
    assert!(town.walkers().iter().all(|w| w.id != id), "they are gone");
    assert_ne!(last, start);
    assert_eq!((last.0 / TILE, last.1 / TILE), town.entrance());

    // With 3 places free elsewhere, 3 go there first.
    town.walkers.clear();
    for id in &homes {
        let b = town.buildings.get_mut(id).unwrap();
        b.people = kinds.kinds[b.kind].levels[b.level].room;
    }
    town.buildings.get_mut(&home).unwrap().people += 5;
    town.buildings.get_mut(&homes[5]).unwrap().people -= 3;
    town.move_out();
    let to = Job::Settle {
        house: homes[5],
        people: 3,
    };
    assert_eq!((town.walkers.len(), &town.walkers[0].job), (1, &to));
    town.move_out();
    assert_eq!((town.crowded_out(home), leaving(&town)), (0, 2));
}

#[test]
fn a_porter_brings_what_runs_out_soonest() {
    // A month of food is 10 times a month of oil.
    let brought = |food: i32, oil: i32| {
        let mut town = reference_town(Roaming::Patrol);
        run(&mut town, 16_000);
        let (market, goods) = (find(&town, "market")[0], adventure().goods);
        let oil_id = content::find(&goods, "oil").unwrap();
        town.walkers.clear();
        let granary = find(&town, "granary")[0];
        let store = find(&town, "storehouse")[0];
        town.buildings.get_mut(&granary).unwrap().stock[FOOD] = 200;
        town.buildings.get_mut(&store).unwrap().stock[oil_id] = 200;
        let b = town.buildings.get_mut(&market).unwrap();
        (b.stock[FOOD], b.stock[oil_id]) = (food, oil);
        town.send_fetcher(market);
        let good = town.walkers.iter().find_map(|w| match w.job {
            Job::Fetch { good, .. } => Some(good),
            _ => None,
        });
        good.map(|g| goods[g].id.clone())
    };
    assert_eq!(brought(100, 50).as_deref(), Some("food"));
    assert_eq!(brought(200, 5).as_deref(), Some("oil"));
}

#[test]
fn what_is_made_and_eaten_a_month_comes_true() {
    let mut town = reference_town(Roaming::Patrol);
    run(&mut town, 16_000);
    let (made, eaten) = (town.harvest(FOOD), town.eaten(FOOD));
    let before = town.totals(FOOD);
    let months = town.rules().month as u32 * 5;
    run(&mut town, months);
    let after = town.totals(FOOD);
    let near = |told: i32, was: i64| (i64::from(told) * 5 - was).abs() * 4 <= was;
    assert!(near(eaten, after.used - before.used), "{eaten}: {after:?}");
    // Farms also stand full for a while.
    assert!(
        i64::from(made) * 5 + 100 >= after.made - before.made,
        "{made}: {after:?}"
    );
    assert!(made > 0);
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
    assert_eq!(town.harvest(olives), 0);
    assert!(town.workshop_demand(olives) > 0);
    assert_eq!(town.workshop_demand(FOOD), 0);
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
fn everyone_at_work_is_paid_even_out_of_an_empty_chest() {
    let mut town = reference_town(Roaming::Patrol);
    let mut adventure = town.rules().adventure.clone();
    adventure.rules.wages = 30;
    adventure.rules.tax_service = Some("tax".into());
    town.rules = Shared(Arc::new(Rules::new(adventure).unwrap()));
    town.money = 0;
    let month = town.rules().month as u32;
    run(&mut town, month - 1);
    let working: i32 = town.buildings().map(|(_, b)| b.workers).sum();
    let books = town.books();
    assert_eq!(books.wages, working * 3);
    assert!(working > 0 && books.left() < 0);
    run(&mut town, 1);
    assert_eq!(town.money(), books.left());
    let road = Command::Road(vec![(0, 0), (1, 0), (2, 0)]);
    assert!(town.check(&road).is_err());
    let farm = town.building(find(&town, "farm")[0]).unwrap();
    let at = (farm.x, farm.y);
    order(&mut town, Command::Remove(vec![at]));
    let saved = Town::load(&town.save()).unwrap();
    assert_eq!(saved.money(), town.money());
}

#[test]
fn a_market_leaves_what_no_home_wants() {
    let fetched = |clear: bool| {
        let mut town = build_reference(Roaming::Patrol, |a| {
            let homes = a.buildings.iter_mut().filter_map(|b| b.home.as_mut());
            for level in homes.flat_map(|h| &mut h.levels).filter(|_| clear) {
                level.needs.clear();
            }
        });
        let market = find(&town, "market")[0];
        let mut most = 0;
        for _ in 0..8_000 {
            town.step();
            most = most.max(town.buildings[&market].stock[FOOD]);
        }
        assert!(town.totals(FOOD).made > 0 && town.people() > 0);
        most
    };
    assert_eq!(fetched(true), 0);
    assert!(fetched(false) > 0);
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
fn bridge_carries_settlers_and_keeps_the_shipping_channel_open() {
    let mut town = empty(|a| {
        for x in 18..22 {
            for y in 0..40 {
                a.map.set_ground(x, y, 'w');
            }
        }
    });
    let water = content::find(&town.rules().adventure.terrain, "water").unwrap();
    let before = town.money();
    let path = |last| Command::Road((15..=last).map(|x| (x, 32)).collect());
    assert_eq!(town.apply(&path(20)), Err(Refusal::NeedsBanks));
    assert_eq!(town.money(), before);
    let price = town.rules().adventure.rules.road_cost;
    assert_eq!(town.apply(&path(25)), Ok(price * (6 + 4 * 4)));
    assert_eq!(town.apply(&path(25)), Ok(0));
    assert!(town.is_joined((25, 32)));
    assert_eq!(
        town.check(&Command::Road(vec![(19, 31)])),
        Err(Refusal::NeedsBanks)
    );
    assert!(town.check(&Command::Roadblock((19, 32))).is_err());
    let mut town = Town::load(&town.save()).unwrap();
    let lane = town.sea_lane((17, 36), 1, water, 0).unwrap();
    assert!(lane.iter().any(|&t| town.bridge(t)));
    order(&mut town, Command::Build(kind("house"), (23, 33)));
    run(&mut town, 1500);
    assert!(town.people() > 0);
    let mut other = town.clone();
    order(&mut other, Command::Remove(vec![(17, 32)]));
    assert!(!other.is_road((20, 32)));
    order(&mut town, Command::Remove(vec![(20, 32)]));
    assert!(!town.is_joined((25, 32)));
    for x in 18..22 {
        assert!(!town.is_road((x, 32)) && town.water((x, 32)));
    }
    assert!(town.is_road((17, 32)) && town.is_road((22, 32)));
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
        (Command::Road(vec![(50, 1), (50, 0)]), Refusal::NeedsBanks),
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
fn service_coverage_counts_residents_until_the_last_visit_expires() {
    let mut town = build_reference(Roaming::Patrol, |_| {});
    let goal = Goal::Served {
        service: town.rules().adventure.services[0].id.clone(),
        count: 10,
    };
    let house = find(&town, "house")[0];
    town.buildings.get_mut(&house).unwrap().people = 6;
    assert_eq!(town.progress(&goal), (0, 10));
    town.buildings.get_mut(&house).unwrap().served[0] = Some(town.tick);
    town.tick += town.rules.service_ticks[0];
    assert_eq!(town.progress(&goal), (6, 10));
    town.tick += 1;
    assert_eq!(town.progress(&goal), (0, 10));
}

#[test]
fn district_objectives_measure_occupancy_staff_and_local_batches() {
    let output = Goal::Produced {
        good: "food".into(),
        amount: 1000,
    };
    let mut town = build_reference(Roaming::Patrol, |a| {
        a.goals = vec![output.clone()];
        a.chapters = vec![chapter("again", vec![output.clone()])];
        a.events.clear();
    });
    let people = Goal::Residents {
        building: "house".into(),
        level: 0,
        count: 100,
    };
    let active = Goal::Working {
        building: "farm".into(),
        count: 1,
    };
    assert_eq!(town.progress(&people).0, 0);
    assert_eq!(town.progress(&active).0, 0);
    let house = find(&town, "house")[0];
    town.buildings.get_mut(&house).unwrap().people = 6;
    assert_eq!(town.progress(&people).0, 6);
    assert_eq!(
        town.progress(&Goal::Residents {
            building: "house".into(),
            level: 1,
            count: 100
        })
        .0,
        0
    );
    let farm = find(&town, "farm")[0];
    town.buildings.get_mut(&farm).unwrap().workers = town.rules().kinds[kind("farm")].jobs;
    assert_eq!(town.progress(&active).0, 1);
    town.apply(&Command::Staff(kind("farm"), Staffing::Closed))
        .unwrap();
    assert_eq!(town.progress(&active).0, 0);
    town.apply(&Command::Staff(kind("farm"), Staffing::First))
        .unwrap();
    town.totals[0].made += 100;
    assert_eq!(town.progress(&output).0, 0);
    for _ in 0..5000 {
        town.step();
        if town.progress(&output).0 > 0 {
            break;
        }
    }
    assert!(town.progress(&output).0 > 0);
    let mut loaded = Town::load(&town.save()).unwrap();
    assert_eq!(loaded.progress(&output), town.progress(&output));
    loaded.advance();
    assert_eq!(loaded.progress(&output).0, 0);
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
/// Workers and jobs by kind.
fn staff(town: &Town, id: &str) -> (i32, i32) {
    let all = town.workplaces();
    let place = all.iter().find(|w| w.kind == kind(id)).unwrap();
    (place.workers, place.jobs)
}

#[test]
fn what_comes_first_is_staffed_first_and_what_is_closed_not_at_all() {
    let mut town = reference_town(Roaming::Patrol);
    run(&mut town, 1200);
    // Fewer people than jobs, by moving most of them away.
    let homes: Vec<u32> = town
        .buildings()
        .filter(|(_, b)| b.people > 0)
        .map(|b| b.0)
        .collect();
    for id in homes {
        town.buildings.get_mut(&id).unwrap().people = 9;
    }
    let (workers, jobs) = town.labour();
    let (_, farm) = staff(&town, "farm");
    assert!(farm < workers && workers < jobs, "{farm} {workers} {jobs}");
    order(&mut town, Command::Staff(kind("farm"), Staffing::First));
    assert_eq!(staff(&town, "farm"), (farm, farm));
    let all = |town: &Town| town.workplaces().iter().map(|w| w.workers).sum::<i32>();
    assert_eq!(all(&town), workers);
    order(&mut town, Command::Staff(kind("farm"), Staffing::Last));
    let others = jobs - farm;
    assert_eq!(staff(&town, "farm").0, (workers - others).max(0));
    order(&mut town, Command::Staff(kind("farm"), Staffing::Closed));
    assert_eq!(staff(&town, "farm"), (0, farm));
    assert_eq!(town.labour(), (workers, others));
    let id = find(&town, "farm")[0];
    assert_eq!(town.status(id), Some(Status::Closed));
    assert_eq!(all(&town), workers.min(others));

    // It stays so in a saved town, and a home has no jobs to decide on.
    let loaded = Town::load(&town.save()).unwrap();
    assert_eq!(loaded.staffing(kind("farm")), Staffing::Closed);
    assert_eq!(loaded.checksum(), town.checksum());
    let home = (0..town.rules().kinds.len()).find(|&k| town.rules().kinds[k].is_home());
    let order = Command::Staff(home.unwrap(), Staffing::First);
    assert_eq!(town.check(&order), Err(Refusal::NothingThere));
}

#[test]
fn the_adventure_says_who_comes_first_until_the_player_does() {
    let mut town = empty(|a| a.buildings[kind("farm")].staffing = Staffing::Last);
    assert_eq!(town.staffing(kind("farm")), Staffing::Last);
    order(&mut town, Command::Staff(kind("farm"), Staffing::First));
    assert_eq!(town.staffing(kind("farm")), Staffing::First);
}

#[test]
fn a_store_takes_no_more_than_the_player_lets_it() {
    let mut town = reference_town(Roaming::Patrol);
    let stores = |town: &Town| {
        let all = town
            .buildings()
            .filter(|(_, b)| town.kind(b).stores.contains(&true));
        all.map(|b| b.0).collect::<Vec<u32>>()
    };
    let store = stores(&town)[0];
    let b = town.building(store).unwrap();
    let good = town.kind(b).stores.iter().position(|&s| s).unwrap();
    let (at, room) = ((b.x, b.y), town.room(b, good));
    order(
        &mut town,
        Command::Keep {
            store,
            good,
            share: 25,
        },
    );
    let mut most = 0;
    for _ in 0..12_000 {
        town.step();
        most = most.max(town.building(store).unwrap().stock[good]);
    }
    assert!(0 < most && most <= room / 4, "{most} of {room}");
    let loaded = Town::load(&town.save()).unwrap();
    assert_eq!(loaded.share_kept(store, good), 25);

    // Nothing at all, and what is there may still leave.
    order(
        &mut town,
        Command::Keep {
            store,
            good,
            share: 0,
        },
    );
    let mut before = town.building(store).unwrap().stock[good];
    let coming = town
        .walkers()
        .iter()
        .flat_map(|w| w.carried())
        .map(|c| c.1)
        .sum::<i32>();
    before += coming;
    run(&mut town, 2_000);
    assert!(town.building(store).unwrap().stock[good] <= before);
    for share in [-1, 101] {
        let order = Command::Keep { store, good, share };
        assert_eq!(town.check(&order), Err(Refusal::NothingThere));
    }

    // A new store in its place starts afresh.
    order(&mut town, Command::Remove(vec![at]));
    assert_eq!(town.share_kept(store, good), 100);
}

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
                // More only while they move out of a home that shrank.
                let levels = &town.kind(b).levels;
                let room = levels.get(b.level + 1).or(levels.last());
                assert!(room.is_none_or(|l| b.people <= l.room), "{b:?}");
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

fn chapter(id: &str, goals: Vec<content::Goal>) -> content::Chapter {
    content::Chapter {
        sustain: None,
        mastery: None,
        colonies: Vec::new(),
        id: id.into(),
        name: id.into(),
        text: String::new(),
        voice: None,
        goals,
        hints: Vec::new(),
        months: None,
        effects: Vec::new(),
        buildings: Vec::new(),
        scene: None,
    }
}

/// Met by building that many fountains, so that a test says when.
fn fountains(count: i32) -> content::Goal {
    content::Goal::Buildings {
        building: "fountain".into(),
        count,
    }
}

/// Two chapters after the first. The second brings money and the market.
fn chapters() -> Town {
    let mut town = empty(|a| {
        a.goals = vec![fountains(1)];
        a.rules.months = Some(3);
        a.hints.clear();
        let mut second = chapter("second", vec![fountains(2)]);
        second.hints.push(content::Hint {
            text: "Another fountain".into(),
            until: fountains(2),
        });
        second.effects = vec![content::Effect::Money { amount: 700 }];
        second.buildings = vec!["market".into()];
        second.months = Some(2);
        a.chapters = vec![second, chapter("third", vec![fountains(3)])];
        a.events = vec![content::Event {
            sound: None,
            id: "gift".into(),
            name: "Gift".into(),
            text: String::new(),
            when: content::When::Month {
                month: 2,
                every: None,
            },
            chapter: Some("second".into()),
            effects: vec![content::Effect::Money { amount: 50 }],
            ask: None,
            scene: None,
        }];
    });
    let (x, y) = town.entrance();
    order(
        &mut town,
        Command::Road((x..x + 20).map(|x| (x, y)).collect()),
    );
    town
}

fn fountain(town: &mut Town, n: i32) {
    let (x, y) = town.entrance();
    order(town, Command::Build(kind("fountain"), (x + n * 3, y + 1)));
}

#[test]
fn a_streak_resets_survives_reload_and_mastery_is_optional() {
    for (extra, expected) in [(100, vec![1]), (500, vec![])] {
        let mut town = empty(|a| {
            a.goals = vec![Goal::Money { amount: 100 }];
            a.hints.clear();
            a.rules.money = 200;
            a.rules.days_per_month = 4;
            let mut c = chapter("reserve", vec![Goal::Money { amount: 100 }]);
            c.sustain = Some(1);
            c.mastery = Some(Goal::Money { amount: extra });
            a.chapters = vec![c];
        });
        let day = content::TICKS_PER_DAY as u32;
        run(&mut town, 3 * day);
        assert_eq!(town.streak(), Some((2, 4)));
        let mut town = Town::load(&town.save()).unwrap();
        assert_eq!(town.streak(), Some((2, 4)));
        town.money = 99;
        run(&mut town, day);
        assert_eq!(town.streak(), Some((0, 4)));
        town.money = 200;
        run(&mut town, 3 * day);
        assert_eq!(town.outcome(), Outcome::Open);
        run(&mut town, 2 * day);
        assert_eq!(town.outcome(), Outcome::Won);
        assert_eq!(Town::load(&town.save()).unwrap().distinctions(), expected);
    }
}

#[test]
fn chapters_follow_each_other_in_the_same_town() {
    let mut town = chapters();
    let month = town.rules().month as u32;
    let (x, y) = town.entrance();
    let market = Command::Build(kind("market"), (x + 12, y + 1));
    run(&mut town, month + month / 2);
    assert_eq!((town.chapter(), town.months_left()), (0, Some(2)));
    assert_eq!(town.apply(&market), Err(Refusal::NotYet(1)));
    assert!(!town.is_known(kind("market")) && town.is_known(kind("fountain")));

    fountain(&mut town, 1);
    let money = town.money();
    run(&mut town, content::TICKS_PER_DAY as u32);
    assert_eq!((town.chapter(), town.outcome()), (1, Outcome::Open));
    assert_eq!(town.money(), money + 700);
    assert_eq!(
        town.news(),
        Some(crate::events::News::Chapter { chapter: 0 })
    );
    order(&mut town, Command::Answer(true));
    assert_eq!((town.hint(), town.hints().len()), (Some(0), 1));
    assert_eq!(town.reached(), [(1, 2)]);
    // Counted from the middle of a month, when the chapter began.
    assert_eq!(town.months_left(), Some(2));
    order(&mut town, market);

    // A town saved in the middle of a chapter goes on in it.
    let mut town = Town::load(&town.save()).unwrap();
    assert_eq!(town.news(), None);
    run(&mut town, month - 100);
    assert_eq!((town.news(), town.months_left()), (None, Some(2)));
    run(&mut town, 200);
    let gift = crate::events::News::Event {
        event: 0,
        what: crate::events::Telling::Happened,
    };
    assert_eq!((town.news(), town.months_left()), (Some(gift), Some(1)));

    let mut late = town.clone();
    run(&mut late, month);
    assert_eq!(late.outcome(), Outcome::Lost);

    fountain(&mut town, 2);
    run(&mut town, content::TICKS_PER_DAY as u32);
    assert_eq!((town.chapter(), town.months_left()), (2, None));
    assert_eq!(town.outcome(), Outcome::Open);
    fountain(&mut town, 3);
    run(&mut town, content::TICKS_PER_DAY as u32);
    assert_eq!((town.chapter(), town.outcome()), (2, Outcome::Won));
}

#[test]
fn towns_from_before_chapters_load_and_impossible_ones_do_not() {
    let town = chapters();
    let mut saved: serde_json::Value = serde_json::from_str(&town.save()).unwrap();
    saved["chapter"] = 3.into();
    assert!(Town::load(&saved.to_string()).is_err());
    let saved = saved.as_object_mut().unwrap();
    saved.remove("chapter");
    saved.remove("chapter_began");
    let text = serde_json::to_string(saved).unwrap();
    assert_eq!(Town::load(&text).unwrap().chapter(), 0);
}

/// A house beside the road into town whose second level needs an appeal of 10.
/// The people in it do not work. A fountain is a statue here, a farm repels.
fn villa() -> (Town, u32) {
    let mut town = empty(|a| {
        let house = kind("house");
        let home = a.buildings[house].home.as_mut().unwrap();
        home.workers_per_100 = Some(0);
        home.levels.truncate(2);
        home.levels[1].needs = vec![content::Need::Appeal { amount: 10 }];
        let appeal = |amount, reach| Some(content::Appeal { amount, reach });
        let statue = &mut a.buildings[kind("fountain")];
        (statue.jobs, statue.round) = (0, None);
        statue.appeal = appeal(12, 4);
        a.buildings[kind("farm")].appeal = appeal(-10, 3);
        a.goals = vec![fountains(1)];
        a.rules.months = None;
    });
    let (x, y) = town.entrance();
    let road = (x..x + 20).map(|x| (x, y)).collect();
    order(&mut town, Command::Road(road));
    order(&mut town, Command::Build(kind("house"), (x + 8, y + 1)));
    let house = find(&town, "house")[0];
    (town, house)
}

#[test]
fn a_statue_far_from_any_road_makes_a_home_grow_and_a_farm_undoes_it() {
    let (mut town, house) = villa();
    let (x, y) = {
        let b = town.building(house).unwrap();
        (b.x, b.y)
    };
    run(&mut town, 2_000);
    let dull = |has| Some(Status::Dull { has, needs: 10 });
    assert_eq!(town.status(house), dull(0));
    // One tile of grass in between, so a quarter less. Then right beside it.
    order(&mut town, Command::Build(kind("fountain"), (x + 3, y + 1)));
    assert_eq!(town.status(house), dull(9));
    order(&mut town, Command::Remove(vec![(x + 3, y + 1)]));
    order(&mut town, Command::Build(kind("fountain"), (x + 2, y + 1)));
    let statue = find(&town, "fountain")[0];
    assert_eq!(town.status(statue), Some(Status::Working));
    assert_eq!(town.reached(), [(1, 1)], "it counts without a road");
    run(&mut town, 4_000);
    assert_eq!(town.building(house).unwrap().level, 1);
    assert_eq!(town.status(house), Some(Status::Thriving));

    order(&mut town, Command::Build(kind("farm"), (x, y + 3)));
    let b = town.building(house).unwrap();
    assert_eq!(town.appeal(b), 12 - 6);
    run(&mut town, 6_000);
    assert_eq!(town.building(house).unwrap().level, 0);
    assert_eq!(town.status(house), dull(6));
}

#[test]
fn the_map_of_appeal_says_what_a_home_there_would_get() {
    let (mut town, house) = villa();
    let (x, y) = {
        let b = town.building(house).unwrap();
        (b.x, b.y)
    };
    order(&mut town, Command::Build(kind("fountain"), (x + 5, y + 3)));
    order(&mut town, Command::Build(kind("farm"), (x + 1, y + 6)));
    let map = town.appeal_map();
    let size = town.size();
    for tile in square((0, 0), size) {
        if matches!(town.cover(tile), Some(Cover::Building(_))) {
            continue;
        }
        assert_eq!(map[town.index(tile)], town.appeal_at(tile, 1), "{tile:?}");
    }
    assert!(map.iter().any(|&a| a > 0) && map.iter().any(|&a| a < 0));
}

#[test]
fn people_of_leisure_live_here_and_do_not_work() {
    let (mut town, _) = villa();
    run(&mut town, 2_000);
    assert!(town.people() > 0);
    assert_eq!(town.labour().0, 0);
}
