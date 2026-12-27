use super::*;
use crate::events::{News, Omen};
use crate::town::{Command, build_reference};
use crate::{Status, TILE};
use content::{
    Amount, City, Deal, Effect, Event, Founding, God, Hero, Monster, Prayer, Roaming, Site, When,
};

const MONTH: u32 = 800;

fn amount(good: &str, amount: i32) -> Amount {
    Amount {
        good: good.into(),
        amount,
    }
}

fn offering(good: &str, amount: i32, favour: i32) -> Offering {
    Offering {
        good: good.into(),
        amount,
        favour,
    }
}

/// The reference adventure with a god, a hero, a monster and two cities. The
/// temple, the hall and the harbour are fountains and storehouses made over.
fn legend(change: impl FnOnce(&mut Adventure)) -> Town {
    build_reference(Roaming::Patrol, |a| {
        a.events.clear();
        a.rules.money = 20_000;
        // People eat next to nothing, so that there is plenty to give away.
        a.goods.iter_mut().for_each(|g| g.monthly_use = 1);
        let copy = |a: &Adventure, from: &str, id: &str| {
            let mut b = a.buildings[find(&a.buildings, from).unwrap()].clone();
            (b.id, b.name) = (id.into(), id.into());
            b
        };
        let mut temple = copy(a, "fountain", "temple");
        temple.round = None;
        temple.site = Some(Site {
            crew: 0,
            days: 0,
            goods: vec![amount("food", 60)],
            walker: "porter".into(),
            load: 25,
        });
        let mut hall = copy(a, "fountain", "hall");
        hall.round = None;
        let mut post = copy(a, "storehouse", "post");
        post.trades = true;
        a.buildings.extend([temple, hall, post]);
        a.gods.push(God {
            id: "demeter".into(),
            name: "Demeter".into(),
            text: String::new(),
            favour: 50,
            monthly: -3,
            sanctuary: "temple".into(),
            worship: 5,
            offering: Some(offering("food", 20, 10)),
            prayers: vec![Prayer {
                name: "Feed us".into(),
                text: String::new(),
                favour: 30,
                effects: vec![Effect::Money { amount: 700 }],
            }],
        });
        a.heroes.push(Hero {
            id: "heracles".into(),
            name: "Heracles".into(),
            text: String::new(),
            walker: "settler".into(),
            hall: "hall".into(),
            needs: vec![Goal::People { count: 20 }],
        });
        a.monsters.push(Monster {
            id: "hydra".into(),
            name: "Hydra".into(),
            text: String::new(),
            walker: "carter".into(),
            heroes: vec!["heracles".into()],
            days: 5,
            wrecks: Some(2),
        });
        let city = City {
            id: "argos".into(),
            name: "Argos".into(),
            text: String::new(),
            x: 20,
            y: 30,
            standing: 40,
            trades_from: 30,
            cost: 500,
            walker: "porter".into(),
            months: 2,
            buys: vec![Deal {
                good: "oil".into(),
                amount: 10,
                price: 90,
            }],
            sells: Vec::new(),
            gift: Some(offering("food", 20, 5)),
            founding: None,
            army: None,
        };
        let colony = City {
            id: "cyrene".into(),
            name: "Cyrene".into(),
            trades_from: 0,
            buys: Vec::new(),
            sells: vec![Deal {
                good: "oil".into(),
                amount: 15,
                price: 0,
            }],
            founding: Some(Founding {
                needs: vec![Goal::People { count: 20 }],
                goods: vec![amount("food", 30)],
            }),
            ..city.clone()
        };
        a.cities.extend([city, colony]);
        change(a);
    })
}

fn run(town: &mut Town, ticks: u32) {
    for _ in 0..ticks {
        town.step();
        for good in 0..town.totals.len() {
            let t = town.totals(good);
            assert_eq!(t.made, t.used + t.lost + town.present(good));
        }
    }
}

fn build(town: &mut Town, id: &str, at: (i32, i32)) -> u32 {
    let kind = find(&town.rules().adventure.buildings, id).unwrap();
    let (_, y) = town.entrance();
    let done = town.apply(&Command::Build(kind, (at.0, y + at.1)));
    assert!(done.is_ok(), "{id}: {done:?}");
    town.buildings().map(|(id, _)| id).max().unwrap()
}

fn ask(town: &mut Town, errand: Errand) -> Result<i32, Refusal> {
    town.apply(&Command::Errand(errand))
}

fn beast(town: &Town) -> Option<(i32, i32)> {
    let mut all = town.walkers().iter();
    let found = all.find(|w| matches!(w.job, Job::Monster { .. }))?;
    Some((found.x / TILE, found.y / TILE))
}

#[test]
fn a_building_site_takes_goods_from_the_stores_before_it_works() {
    let mut town = legend(|_| {});
    let temple = build(&mut town, "temple", (26, -1));
    run(&mut town, 40);
    let status = town.status(temple);
    let waits = |s| matches!(s, Some(Status::Unbuilt { stored: false, .. }));
    assert!(waits(status), "{status:?}");
    assert_eq!(town.building(temple).unwrap().workers, 0);
    let kind = town.building(temple).unwrap().kind;
    let mut ticks = 0;
    while !town.is_built(temple) {
        run(&mut town, 1);
        ticks += 1;
        assert!(ticks < 20 * MONTH, "{:?}", town.site(temple));
    }
    run(&mut town, 40);
    assert!(town.has_working(kind));
    assert_eq!(town.status(temple), Some(Status::Working));
}

#[test]
fn crewed_site_shares_workers_resumes_fractional_work_and_releases_crew() {
    let mut town = legend(|a| {
        let k = find(&a.buildings, "temple").unwrap();
        let site = a.buildings[k].site.as_mut().unwrap();
        site.days = 3;
        site.crew = 10;
    });
    let id = build(&mut town, "temple", (26, -1));
    let kind = town.buildings[&id].kind;
    town.totals[0].made += 60;
    town.build_with(id, 0, 60);
    let jobs = town.labour().1;
    town.apply(&Command::Staff(kind, content::Staffing::Closed))
        .unwrap();
    assert_eq!(town.labour().1, jobs - 10);
    town.advance_site(id);
    assert_eq!(town.construction(id), Some((0, 3)));
    town.apply(&Command::Staff(kind, content::Staffing::First))
        .unwrap();
    town.buildings.get_mut(&id).unwrap().workers = 5;
    town.advance_site(id);
    let mut town = Town::load(&town.save()).unwrap();
    assert_eq!(town.construction(id), Some((0, 3)));
    town.advance_site(id);
    assert_eq!(town.construction(id), Some((1, 3)));
    town.buildings.get_mut(&id).unwrap().workers = 10;
    town.advance_site(id);
    town.advance_site(id);
    assert!(town.is_built(id));
    assert_eq!(town.buildings[&id].workers, 0);
    assert_eq!(town.labour().1, jobs - 10 + town.rules().kinds[kind].jobs);
}

#[test]
fn phased_site_waits_for_each_load_and_resumes_work_after_saving() {
    let mut town = legend(|a| {
        let k = find(&a.buildings, "temple").unwrap();
        a.buildings[k].site.as_mut().unwrap().days = 90;
    });
    let id = build(&mut town, "temple", (26, -1));
    let supply = |town: &mut Town| {
        town.totals[0].made += 20;
        town.build_with(id, 0, 20);
    };
    for phase in 0..3 {
        for _ in 0..5 {
            town.advance_site(id);
        }
        assert_eq!(town.construction(id), Some((phase * 30, 90)));
        supply(&mut town);
        for _ in 0..15 {
            town.advance_site(id);
        }
        town = Town::load(&town.save()).unwrap();
        assert_eq!(town.construction(id), Some((phase * 30 + 15, 90)));
        assert!(!town.is_built(id));
        for _ in 0..15 {
            town.advance_site(id);
        }
    }
    assert!(town.is_built(id));
    assert_eq!(town.construction(id), None);
}

#[test]
fn a_site_pulled_down_or_saved_halfway_is_still_in_order() {
    let mut town = legend(|_| {});
    let temple = build(&mut town, "temple", (26, -1));
    while town.site(temple).unwrap()[0] == 60 {
        run(&mut town, 1);
    }
    let mut loaded = Town::load(&town.save()).unwrap();
    assert_eq!(loaded.site(temple), town.site(temple));
    let mut other = town.clone();
    run(&mut other, 3 * MONTH);
    run(&mut loaded, 3 * MONTH);
    assert_eq!(loaded.checksum(), other.checksum());
    let (_, y) = town.entrance();
    assert!(town.apply(&Command::Remove(vec![(26, y - 1)])).is_ok());
    assert_eq!(town.site(temple), None);
    run(&mut town, MONTH);
}

/// A town whose temple needs nothing to build, a few months on.
fn devout() -> Town {
    let mut town = legend(|a| {
        let temple = find(&a.buildings, "temple").unwrap();
        a.buildings[temple].site = None;
    });
    build(&mut town, "temple", (26, -1));
    run(&mut town, 6 * MONTH);
    town
}

#[test]
fn a_god_tires_of_a_town_without_its_sanctuary() {
    let mut town = legend(|_| {});
    run(&mut town, 4 * MONTH);
    assert_eq!(town.favour(0), 38);
    let sanctuary = find(&town.rules().adventure.buildings, "temple").unwrap();
    let needs = Err(Refusal::NeedsWorking(sanctuary));
    assert_eq!(ask(&mut town, Errand::Offer { god: 0 }), needs);
    // The temple earns more each month than time takes away.
    assert!(devout().favour(0) > 50);
}

#[test]
fn offerings_buy_favour_and_prayers_spend_it() {
    let mut town = devout();
    let (favour, food) = (town.favour(0), town.stored(0));
    assert!(ask(&mut town, Errand::Offer { god: 0 }).is_ok());
    assert_eq!(town.favour(0), favour + 10);
    assert_eq!(town.stored(0), food - 20);
    let (favour, money) = (town.favour(0), town.money());
    let pray = Errand::Pray { god: 0, prayer: 0 };
    assert!(ask(&mut town, pray).is_ok());
    assert_eq!(town.favour(0), favour - 30);
    assert_eq!(town.money(), money + 700);
    while town.favour(0) >= 30 {
        assert!(ask(&mut town, pray).is_ok());
    }
    assert_eq!(ask(&mut town, pray), Err(Refusal::OutOfFavour));
}

fn event(when: When, effects: Vec<Effect>) -> Event {
    Event {
        sound: None,
        id: "test".into(),
        name: "Test".into(),
        text: String::new(),
        when,
        chapter: None,
        effects,
        ask: None,
        scene: None,
    }
}

#[test]
fn an_angry_god_does_what_the_adventure_says() {
    let mut town = legend(|a| {
        let when = When::Displeased {
            god: "demeter".into(),
            below: 45,
            percent: 100,
        };
        a.events = vec![event(when, vec![Effect::Money { amount: -100 }])];
    });
    run(&mut town, MONTH + 100);
    assert_eq!(town.news(), None);
    run(&mut town, MONTH);
    assert!(town.news().is_some());
}

fn haunted(change: impl FnOnce(&mut Adventure)) -> Town {
    legend(|a| {
        let when = When::Month {
            month: 7,
            every: None,
        };
        let monster = "hydra".into();
        a.events = vec![event(when, vec![Effect::Monster { monster }])];
        change(a);
    })
}

#[test]
fn a_monster_wrecks_what_it_came_for_and_leaves() {
    let mut town = haunted(|_| {});
    let before = town.buildings().count();
    run(&mut town, 6 * MONTH + 40);
    assert_eq!(town.monsters().collect::<Vec<_>>(), [0]);
    let mut loaded = Town::load(&town.save()).unwrap();
    run(&mut town, 6 * MONTH);
    run(&mut loaded, 6 * MONTH);
    assert_eq!(loaded.checksum(), town.checksum());
    assert_eq!(town.buildings().count(), before - 2);
    assert_eq!(town.monsters().count(), 0);
    assert_eq!(town.beaten(0), 0);
}

#[test]
fn a_hero_comes_when_asked_and_beats_the_monster() {
    let mut town = haunted(|a| a.monsters[0].wrecks = None);
    let hall = build(&mut town, "hall", (28, -1));
    let summon = Errand::Summon { hero: 0 };
    let hall_kind = town.building(hall).unwrap().kind;
    let needs = Err(Refusal::NeedsWorking(hall_kind));
    assert_eq!(ask(&mut town, summon), needs);
    while !town.has_working(hall_kind) {
        run(&mut town, 1);
    }
    assert_eq!(ask(&mut town, summon), Err(Refusal::NotReady));
    run(&mut town, 4 * MONTH);
    assert!(!town.has_hero(0));
    assert_eq!(ask(&mut town, summon), Ok(0));
    assert_eq!(ask(&mut town, summon), Err(Refusal::Already));
    let mut seen = false;
    for _ in 0..8 * MONTH {
        run(&mut town, 1);
        seen |= beast(&town).is_some();
    }
    assert!(seen);
    assert_eq!((beast(&town), town.beaten(0)), (None, 1));
    let goal = Goal::Beaten {
        monster: "hydra".into(),
        count: 1,
    };
    assert_eq!(town.measure(&[goal]), [(1, 1)]);
    let told = std::iter::from_fn(|| {
        let news = town.news()?;
        town.apply(&Command::Answer(true)).unwrap();
        Some(news)
    });
    let (monster, does) = (0, Omen::Beaten);
    assert_eq!(told.last(), Some(News::Monster { monster, does }));
    // It goes back to its hall, and leaves for good if that is pulled down.
    let hero = |w: &crate::town::Walker| matches!(w.job, Job::Hero { .. });
    assert!(town.has_hero(0) && !town.walkers().iter().any(hero));
    let at = town.building(hall).map(|b| (b.x, b.y)).unwrap();
    town.apply(&Command::Remove(vec![at])).unwrap();
    run(&mut town, 40);
    assert!(!town.has_hero(0));
}

#[test]
fn traders_pay_for_what_the_town_agreed_to_sell() {
    let mut town = legend(|a| {
        a.goals.push(Goal::TradeSurplus {
            city: a.cities[0].id.clone(),
            amount: 1000,
        });
        let store = find(&a.buildings, "storehouse").unwrap();
        a.buildings[store].stores.as_mut().unwrap().goods = vec!["olives".into()];
        let homes = a.buildings.iter_mut().filter_map(|b| b.home.as_mut());
        homes.flat_map(|h| &mut h.levels).for_each(|l| l.tax = 0);
    });
    build(&mut town, "post", (26, -3));
    assert_eq!(ask(&mut town, Errand::Join { city: 0 }), Ok(500));
    let money = town.money();
    run(&mut town, 6 * MONTH);
    assert_eq!(town.money(), money, "nothing is sold unasked");
    let deal = Errand::Deal {
        city: 0,
        sells: false,
        deal: 0,
        on: true,
    };
    assert!(ask(&mut town, deal).is_ok());
    run(&mut town, 6 * MONTH);
    let goal = town.rules().adventure.goals.last().unwrap();
    assert_eq!(town.progress(goal), (town.money() - money, 1000));
    assert_eq!(
        Town::load(&town.save()).unwrap().progress(goal),
        town.progress(goal)
    );
    let earned = town.money() - money;
    assert!(
        earned > 0 && earned % 9 == 0 && earned <= 3 * 90,
        "{earned}"
    );
}

#[test]
fn buying_from_a_partner_reduces_only_that_routes_surplus() {
    let mut town = legend(|a| {
        a.cities[0].buys.clear();
        a.cities[0].sells.push(Deal {
            good: "oil".into(),
            amount: 10,
            price: 90,
        });
        for city in &a.cities {
            a.goals.push(Goal::TradeSurplus {
                city: city.id.clone(),
                amount: 1000,
            });
        }
    });
    build(&mut town, "post", (26, -3));
    ask(&mut town, Errand::Join { city: 0 }).unwrap();
    ask(
        &mut town,
        Errand::Deal {
            city: 0,
            sells: true,
            deal: 0,
            on: true,
        },
    )
    .unwrap();
    run(&mut town, 6 * MONTH);
    assert!(town.world.surplus[&0] < 0);
    assert_eq!(town.world.surplus[&1], 0);
}

#[test]
fn a_city_that_thinks_ill_of_the_town_sends_nobody() {
    let mut town = legend(|a| a.cities[0].standing = 29);
    run(&mut town, 5 * MONTH);
    let join = Errand::Join { city: 0 };
    assert_eq!(ask(&mut town, join), Err(Refusal::OutOfFavour));
    assert!(ask(&mut town, Errand::Gift { city: 0 }).is_ok());
    assert_eq!(town.standing(0), 34);
    assert!(ask(&mut town, join).is_ok());
}

#[test]
fn a_colony_is_founded_with_goods_and_sends_some_back() {
    let mut town = legend(|a| {
        a.goals.push(Goal::Shipments {
            city: "cyrene".into(),
            count: 5,
        });
        // Only the colony has any oil.
        let press = find(&a.buildings, "press").unwrap();
        a.buildings[press].makes = None;
    });
    build(&mut town, "post", (26, -3));
    let found = Errand::Join { city: 1 };
    assert_eq!(ask(&mut town, found), Err(Refusal::NotReady));
    run(&mut town, 6 * MONTH);
    let food = town.stored(0);
    assert_eq!(ask(&mut town, found), Ok(500));
    assert_eq!(town.progress(town.goals().last().unwrap()), (0, 5));
    assert_eq!(town.stored(0), food - 30);
    run(&mut town, 6 * MONTH);
    let goal = town.goals().last().unwrap();
    let visits = town.progress(goal);
    assert_eq!(Town::load(&town.save()).unwrap().progress(goal), visits);
    assert_eq!(i64::from(visits.0) * 15, town.totals(2).made);
    let oil = town.totals(2).made;
    assert!((15..=45).contains(&oil) && oil % 15 == 0, "{oil}");
}

#[test]
fn wild_numbers_in_a_saved_town_are_refused() {
    let town = legend(|_| {});
    let good: serde_json::Value = serde_json::from_str(&town.save()).unwrap();
    assert!(Town::load(&good.to_string()).is_ok());
    for part in ["favour", "halls", "beaten", "cities"] {
        let mut bad = good.clone();
        bad["world"][part] = serde_json::json!([]);
        assert!(Town::load(&bad.to_string()).is_err(), "{part}");
    }
    let mut bad = good.clone();
    bad["world"]["sites"]["999"] = serde_json::json!([1, 1, 1]);
    assert!(Town::load(&bad.to_string()).is_err());
}
