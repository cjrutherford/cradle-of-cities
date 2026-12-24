use super::*;
use crate::town::{Command, build_reference};
use crate::world::Errand;
use battle::field::{Command as Lead, Order};
use content::{
    Army, Battlefield, City, Defence, Effect, Event, Fields, Goal, Landing, Levy, Map, Roaming,
    Troop, War, When,
};

const MONTH: u32 = 800;
const SHORE: Tile = (44, 32);

fn troop(id: &str, reach: i32) -> Troop {
    Troop {
        sound: None,
        id: id.into(),
        name: id.into(),
        text: String::new(),
        walker: "porter".into(),
        strength: 10,
        toughness: 10,
        reach,
        squad: 8,
    }
}

fn force(count: i32) -> Vec<Force> {
    vec![Force {
        troop: "spear".into(),
        count,
    }]
}

/// The reference adventure with two kinds of soldiers that its homes give, walls,
/// a gate, a tower, a rival, and pirates who come in the seventh month.
fn at_war(mode: Mode, pirates: i32, change: impl FnOnce(&mut Adventure)) -> Town {
    build_reference(Roaming::Patrol, |a| {
        a.rules.money = 50_000;
        a.rules.months = None;
        let open = a.terrain.iter().find(|t| t.buildable).unwrap().symbol;
        for (x, y) in square((34, 26), 14) {
            a.map.set_ground(x, y, open);
        }
        a.map.landings.push(Landing {
            id: "shore".into(),
            name: "Shore".into(),
            at: SHORE,
        });
        let mut map = Map::new(20, open);
        map.landings.push(Landing {
            id: "edge".into(),
            name: "Edge".into(),
            at: (17, 10),
        });
        map.entrance = (3, 10);
        a.battlefields.push(Battlefield {
            id: "plain".into(),
            name: "Plain".into(),
            terrain: Vec::new(),
            works: vec![(5, 10)],
            map,
        });
        a.war = Some(War {
            mode,
            toughness: 40,
            rout: 60,
            field: Fields::default(),
        });
        a.troops = vec![troop("spear", 1), troop("bow", 5)];
        let house = find(&a.buildings, "house").unwrap();
        for level in &mut a.buildings[house].home.as_mut().unwrap().levels {
            level.levy = Some(Levy {
                troop: "spear".into(),
                percent: 25,
            });
        }
        for (id, strength, gate) in [("wall", 0, false), ("gate", 0, true), ("tower", 30, false)] {
            let mut b = a.buildings[find(&a.buildings, "fountain").unwrap()].clone();
            (b.id, b.name, b.size) = (id.into(), id.into(), 1);
            (b.round, b.jobs, b.appeal) = (None, 0, None);
            b.defence = Some(Defence {
                toughness: 300,
                strength,
                reach: 6,
                gate,
            });
            a.buildings.push(b);
        }
        a.invasions = vec![Invasion {
            id: "pirates".into(),
            name: "Pirates".into(),
            text: String::new(),
            city: Some("argos".into()),
            forces: force(pirates),
            landing: "shore".into(),
            days: 10,
            mode: None,
            field: None,
            wrecks: 3,
            tribute: Some(400),
            won: vec![Effect::Money { amount: 900 }],
            lost: vec![Effect::Money { amount: -700 }],
        }];
        a.cities.push(City {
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
            buys: Vec::new(),
            sells: Vec::new(),
            gift: None,
            founding: None,
            army: Some(Army {
                forces: force(4),
                walls: 50,
                days: 20,
                tribute: 60,
                mode: None,
                field: None,
                won: vec![Effect::Money { amount: 100 }],
                lost: Vec::new(),
            }),
        });
        a.events = vec![Event {
            sound: None,
            id: "raid".into(),
            name: "Raid".into(),
            text: String::new(),
            when: When::Month {
                month: 7,
                every: None,
            },
            chapter: None,
            effects: vec![Effect::Invasion {
                invasion: "pirates".into(),
            }],
            ask: None,
            scene: None,
        }];
        change(a);
    })
}

fn run(town: &mut Town, ticks: u32) {
    (0..ticks).for_each(|_| town.step());
}

fn ask(town: &mut Town, errand: Errand) -> Result<i32, Refusal> {
    town.apply(&Command::Errand(errand))
}

fn build(town: &mut Town, id: &str, at: Tile) -> Result<i32, Refusal> {
    let kind = find(&town.rules().adventure.buildings, id).unwrap();
    town.apply(&Command::Build(kind, at))
}

/// Until the pirates are seen.
fn sighted(town: &mut Town) {
    for _ in 0..8 * MONTH {
        town.step();
        if town.threats().next().is_some() {
            return;
        }
    }
    panic!("nobody came");
}

/// What came of it, once it is over.
fn outcome(town: &mut Town) -> Raid {
    for _ in 0..6 * MONTH {
        town.step();
        while let Some(news) = town.news() {
            assert!(town.apply(&Command::Answer(true)).is_ok());
            match news {
                News::Invasion { does, .. } if does != Raid::Comes => return does,
                _ => {}
            }
        }
    }
    panic!("no end: {:?}", town.squads());
}

fn sum(all: &[i32]) -> i32 {
    all.iter().sum()
}

#[test]
fn either_mode_ends_a_raid_with_the_same_kind_of_report() {
    for mode in [Mode::Abstract, Mode::City, Mode::Field] {
        let mut town = at_war(mode, 5, |_| {});
        sighted(&mut town);
        assert_eq!(town.threats().next(), Some((0, 10)));
        assert!(sum(&town.soldiers()) > 15, "{:?}", town.soldiers());
        let (people, money) = (town.people(), town.money());
        let does = outcome(&mut town);
        assert!(
            matches!(does, Raid::Beaten { theirs, .. } if theirs >= 3),
            "{mode:?} {does:?}"
        );
        assert_eq!(town.repelled(0), 1);
        assert!(town.money() > money);
        assert!(town.people() > people - 10);
        assert_eq!(
            town.progress(&Goal::Repelled {
                invasion: "pirates".into(),
                count: 1
            }),
            (1, 1)
        );

        let mut town = at_war(mode, 150, |_| {});
        sighted(&mut town);
        let (soldiers, stood) = (sum(&town.soldiers()), town.buildings().count());
        let does = outcome(&mut town);
        assert!(
            matches!(does, Raid::Wins { ours, .. } if ours > soldiers / 2),
            "{mode:?} {does:?}"
        );
        assert_eq!(town.repelled(0), 0);
        assert!(town.buildings().count() <= stood - 3);
        // They sail away, and the soldiers go home.
        run(&mut town, 2 * MONTH);
        assert_eq!(town.squads(), []);
        assert!(!town.is_mustered());
    }
}

#[test]
fn tribute_sends_them_home() {
    let mut town = at_war(Mode::City, 150, |_| {});
    assert_eq!(
        ask(&mut town, Errand::Tribute { invasion: 0 }),
        Err(Refusal::NothingThere)
    );
    sighted(&mut town);
    assert_eq!(ask(&mut town, Errand::Tribute { invasion: 0 }), Ok(400));
    assert_eq!(town.threats().next(), None);
    let stood = town.buildings().count();
    run(&mut town, MONTH);
    assert_eq!((town.squads().len(), town.buildings().count()), (0, stood));
}

#[test]
fn the_player_calls_soldiers_up_and_says_where_they_stand() {
    let mut town = at_war(Mode::City, 5, |a| a.events.clear());
    assert_eq!(
        ask(&mut town, Errand::Muster { on: true }),
        Err(Refusal::NoSoldiers)
    );
    run(&mut town, 5 * MONTH);
    let (soldiers, workers) = (sum(&town.soldiers()), town.labour().0);
    assert_eq!(ask(&mut town, Errand::Muster { on: true }), Ok(0));
    assert_eq!(sum(&town.soldiers_afield()), soldiers);
    assert_eq!(sum(&town.soldiers_free()), 0);
    assert!(town.labour().0 < workers);
    assert!(town.squads().iter().all(|s| s.count <= 8));
    let (_, y) = town.entrance();
    let post = (20, y);
    let squad = town.squads()[0].id;
    let order = |to| Errand::Post { squad, to };
    assert_eq!(ask(&mut town, order(Some((-1, 0)))), Err(Refusal::OffMap));
    assert_eq!(
        ask(&mut town, order(Some((18, y + 1)))),
        Err(Refusal::BadGround)
    );
    assert_eq!(ask(&mut town, order(Some(post))), Ok(0));
    run(&mut town, 1_000);
    assert_eq!(town.squads()[0].tile(), post);
    let mut loaded = Town::load(&town.save()).unwrap();
    assert_eq!(loaded.checksum(), town.checksum());
    assert_eq!(ask(&mut loaded, Errand::Muster { on: false }), Ok(0));
    run(&mut loaded, 2_000);
    assert_eq!(loaded.squads(), []);
}

#[test]
fn walls_and_towers_hold_what_the_soldiers_alone_would_not() {
    let raid = |walls: bool| {
        // Nobody bears arms here.
        let mut town = at_war(Mode::City, 16, |a| {
            for b in &mut a.buildings {
                let levels = b.home.iter_mut().flat_map(|h| &mut h.levels);
                levels.for_each(|l| l.levy = None);
            }
        });
        sighted(&mut town);
        if walls {
            for (x, y) in square((SHORE.0 - 5, SHORE.1 - 5), 11) {
                if apart((x, y), SHORE) == 5 {
                    let kind = if (x + y) % 3 == 0 { "tower" } else { "wall" };
                    assert!(build(&mut town, kind, (x, y)).is_ok());
                }
            }
        }
        outcome(&mut town)
    };
    assert!(matches!(raid(false), Raid::Wins { .. }));
    assert!(matches!(raid(true), Raid::Beaten { ours: 0, .. }));
}

#[test]
fn a_gate_lets_the_town_through_and_keeps_enemies_out() {
    let mut town = at_war(Mode::City, 5, |_| {});
    let (_, y) = town.entrance();
    let before = town.checksum();
    assert_eq!(
        build(&mut town, "gate", (15, y + 3)),
        Err(Refusal::Occupied)
    );
    assert_eq!(
        build(&mut town, "gate", (40, y - 12)),
        Err(Refusal::NeedsRoad)
    );
    assert_eq!(build(&mut town, "gate", (0, y)), Err(Refusal::NeedsRoad));
    assert_eq!(town.checksum(), before);
    let gate = (10, y);
    assert!(build(&mut town, "gate", gate).is_ok());
    assert!(town.is_joined((20, y)));
    let id = town.stands_at(gate).unwrap();
    assert_eq!(town.toll(gate, false), Some(STEP));
    assert_eq!(town.toll(gate, true), Some(BREAK));
    let mut loaded = Town::load(&town.save()).unwrap();
    assert_eq!(loaded.checksum(), town.checksum());
    // Settlers come through it.
    run(&mut loaded, 2 * MONTH);
    assert!(loaded.people() > 0);
    loaded.destroy(id);
    assert_eq!(loaded.cover(gate), Some(Cover::Road));
    assert_eq!(town.apply(&Command::Remove(vec![gate])), Ok(0));
    assert_eq!(town.cover(gate), Some(Cover::Road));
}

#[test]
fn a_march_wins_a_city_or_loses_an_army() {
    let march = |share| Errand::March { city: 0, share };
    let mut town = at_war(Mode::City, 5, |_| {});
    assert_eq!(ask(&mut town, march(100)), Err(Refusal::NoSoldiers));
    run(&mut town, 5 * MONTH);
    let soldiers = sum(&town.soldiers());
    assert_eq!(ask(&mut town, march(0)), Err(Refusal::NothingThere));
    assert_eq!(ask(&mut town, march(90)), Ok(0));
    assert_eq!(ask(&mut town, march(100)), Err(Refusal::Already));
    assert_eq!(sum(&town.soldiers_away()), (soldiers * 90 + 99) / 100);
    run(&mut town, 21 * TICKS_PER_DAY as u32);
    assert!(town.rules_city(0) && town.marches()[0].back);
    let loaded = Town::load(&town.save()).unwrap();
    assert_eq!(loaded.checksum(), town.checksum());
    run(&mut town, 21 * TICKS_PER_DAY as u32);
    assert_eq!(town.marches(), []);
    assert_eq!(ask(&mut town, march(100)), Err(Refusal::Already));
    // The city that sent the pirates sends none now, and pays.
    let mut tribute = 0;
    for _ in 0..3 * MONTH {
        let left = town.books().left();
        let money = town.money();
        town.step();
        if town.ticks().is_multiple_of(u64::from(MONTH)) {
            tribute += town.money() - money - left;
        }
    }
    assert!((170..=190).contains(&tribute), "{tribute}");
    assert_eq!(town.threats().next(), None);

    let mut town = at_war(Mode::City, 5, |a| {
        a.cities[0].army.as_mut().unwrap().forces = force(200);
        a.events.clear();
    });
    run(&mut town, 5 * MONTH);
    let people = town.people();
    assert_eq!(ask(&mut town, march(100)), Ok(0));
    run(&mut town, 21 * TICKS_PER_DAY as u32);
    assert!(!town.rules_city(0));
    assert!(town.people() < people);
}

#[test]
fn a_town_saved_in_the_middle_of_a_battle_goes_on_the_same() {
    let mut town = at_war(Mode::City, 30, |_| {});
    sighted(&mut town);
    run(&mut town, 10 * TICKS_PER_DAY as u32);
    assert_eq!(town.under_attack(), Some(0));
    let good: serde_json::Value = serde_json::from_str(&town.save()).unwrap();
    for _ in 0..6 {
        run(&mut town, 83);
        let mut loaded = Town::load(&town.save()).unwrap();
        let mut original = town.clone();
        run(&mut loaded, 500);
        run(&mut original, 500);
        assert_eq!(loaded.checksum(), original.checksum());
    }
    let changes: [&dyn Fn(&mut serde_json::Value); 4] = [
        &|v| v["war"]["repelled"] = serde_json::json!([]),
        &|v| v["war"]["squads"][0]["troop"] = 9.into(),
        &|v| v["war"]["squads"][0]["x"] = (-900).into(),
        &|v| v["war"]["damage"] = serde_json::json!({"9999": 3}),
    ];
    for (i, change) in changes.iter().enumerate() {
        let mut bad = good.clone();
        change(&mut bad);
        assert!(
            Town::load(&bad.to_string()).is_err(),
            "change {i} was accepted"
        );
    }
}

#[test]
fn a_row_of_walls_is_built_whole_or_not_at_all() {
    let mut town = at_war(Mode::City, 8, |_| {});
    let wall = find(&town.rules().adventure.buildings, "wall").unwrap();
    let house = find(&town.rules().adventure.buildings, "house").unwrap();
    let row = |xs: &[i32]| Command::Row(wall, xs.iter().map(|&x| (x, 27)).collect());
    let one = town.check(&row(&[36])).unwrap();
    let (money, before) = (town.money(), town.buildings().count());

    assert_eq!(town.apply(&row(&[36, 37, 38, 39])), Ok(4 * one));
    assert_eq!(town.money(), money - 4 * one);
    assert_eq!(town.buildings().count(), before + 4);

    assert_eq!(town.apply(&row(&[40, 41, 38])), Err(Refusal::Occupied));
    assert_eq!(town.apply(&row(&[40, 41, 40])), Err(Refusal::Occupied));
    assert_eq!(town.apply(&row(&[])), Err(Refusal::NothingThere));
    let large = Command::Row(house, vec![(40, 27)]);
    assert_eq!(town.apply(&large), Err(Refusal::NothingThere));
    assert_eq!(town.buildings().count(), before + 4);
    assert_eq!(town.money(), money - 4 * one);
}

#[test]
fn a_row_that_costs_too_much_builds_nothing() {
    let mut town = at_war(Mode::City, 8, |a| a.rules.money = 1500);
    let wall = find(&town.rules().adventure.buildings, "wall").unwrap();
    let one = town.check(&Command::Build(wall, (36, 27))).unwrap();
    let many = (town.money() / one + 1) as usize;
    let tiles = square((34, 26), 14).take(many).collect();
    let before = town.buildings().count();
    assert_eq!(
        town.apply(&Command::Row(wall, tiles)),
        Err(Refusal::NoMoney)
    );
    assert_eq!(town.buildings().count(), before);
}

/// Until the battle begins.
fn on_the_field(town: &mut Town) {
    for _ in 0..8 * MONTH {
        town.step();
        if town.afield().is_some() {
            return;
        }
    }
    panic!("nobody fought");
}

#[test]
fn the_town_waits_for_a_battlefield_or_goes_on_slowly() {
    for share in [0, 25] {
        let mut town = at_war(Mode::Field, 12, |a| {
            a.war.as_mut().unwrap().field.town = share;
        });
        on_the_field(&mut town);
        assert_eq!(sum(&town.soldiers_free()), 0);
        let began = town.ticks();
        run(&mut town, 100);
        assert!(town.afield().is_some());
        assert_eq!(town.ticks() - began, share as u64);
        let field = &town.afield().unwrap().field;
        assert_eq!(field.tick, 100);
        // Both scenes are in a saved town, and go on as they were.
        let mut loaded = Town::load(&town.save()).unwrap();
        assert_eq!(loaded.checksum(), town.checksum());
        run(&mut town, 3_000);
        run(&mut loaded, 3_000);
        assert_eq!(loaded.checksum(), town.checksum());
        assert!(town.afield().is_none());
        assert!(town.ticks() - began > 1_000);
    }
}

#[test]
fn the_player_leads_the_squads_and_may_leave_the_field() {
    let mut town = at_war(Mode::Field, 12, |_| {});
    let halt = |squads| {
        Command::Battle(Lead::Halt {
            squads,
            stands: true,
        })
    };
    assert_eq!(town.apply(&halt(vec![1])), Err(Refusal::NothingThere));
    on_the_field(&mut town);
    let field = &town.afield().unwrap().field;
    let own = field.squads.iter().find(|s| field.is_own(s)).unwrap().id;
    assert_eq!(town.apply(&halt(vec![own])), Ok(0));
    let field = &town.afield().unwrap().field;
    let squad = field.squads.iter().find(|s| s.id == own).unwrap();
    assert_eq!(squad.order, Order::Stand);
    let stood = town.buildings().count();
    assert_eq!(town.apply(&Command::Battle(Lead::Yield)), Ok(0));
    town.step();
    assert!(town.afield().is_none());
    assert_eq!(town.buildings().count(), stood - 3);
    assert!(sum(&town.soldiers_free()) > 0);
}

#[test]
fn a_march_ends_on_a_battlefield_too() {
    let mut town = at_war(Mode::Field, 12, |a| a.events.clear());
    run(&mut town, 5 * MONTH);
    let march = Errand::March {
        city: 0,
        share: 100,
    };
    assert_eq!(ask(&mut town, march), Ok(0));
    let sent = sum(&town.soldiers_away());
    on_the_field(&mut town);
    assert_eq!(sum(&town.soldiers_away()), sent);
    assert_eq!(ask(&mut town, march), Err(Refusal::Already));
    assert!(town.afield().unwrap().field.attacking);
    assert!(town.apply(&Command::Battle(Lead::Captains(true))).is_ok());
    run(&mut town, 4_000);
    assert!(town.afield().is_none());
    assert!(town.rules_city(0));
}
