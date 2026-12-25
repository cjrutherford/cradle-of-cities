use super::*;
use crate::Status;
use crate::town::build_reference;
use content::{Cause, Effect, Event, Hazard, Mood, Risk, Roaming, Ruin, Service, When};

const MONTH: u32 = 800;

/// The reference adventure where houses can burn, fountains keep fire away if
/// `watched`, and nobody minds anything.
fn fiery(watched: bool, change: impl FnOnce(&mut Adventure)) -> Town {
    build_reference(Roaming::Patrol, |a| {
        a.events.clear();
        a.rules.days_per_month = 40;
        a.rules.money = 20_000;
        a.services.push(Service {
            id: "watch".into(),
            name: "Watch".into(),
            days: 40,
        });
        a.hazards.push(Hazard {
            kind: content::HazardKind::Fire,
            sound: None,
            id: "fire".into(),
            name: "Fire".into(),
            text: String::new(),
            service: Some("watch".into()),
            days: 12,
            spreads: 0,
            colour: [230, 120, 40],
        });
        let of = |a: &Adventure, id: &str| find(&a.buildings, id).unwrap();
        let (house, fountain) = (of(a, "house"), of(a, "fountain"));
        a.buildings[house].risks.push(Risk {
            hazard: "fire".into(),
            percent: 50,
        });
        if watched {
            let round = a.buildings[fountain].round.as_mut().unwrap();
            round.services.push("watch".into());
        }
        change(a);
    })
}

fn run(town: &mut Town, ticks: u32) {
    (0..ticks).for_each(|_| town.step());
}

fn kind(town: &Town, id: &str) -> usize {
    find(&town.rules().adventure.buildings, id).unwrap()
}

fn homes(town: &Town) -> usize {
    let house = kind(town, "house");
    town.buildings().filter(|(_, b)| b.kind == house).count()
}

fn ruin(when: Peril, months: i32) -> Ruin {
    Ruin {
        id: "end".into(),
        name: "End".into(),
        text: "It is over.".into(),
        when,
        months,
        scene: None,
    }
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
fn what_nobody_watches_burns_down_and_its_people_go_elsewhere() {
    let mut town = fiery(false, |_| {});
    let before = homes(&town);
    let (mut struck, mut told) = (false, false);
    let mut risk = 0;
    for _ in 0..4 * MONTH {
        town.step();
        for id in town.buildings().map(|(id, _)| id).collect::<Vec<_>>() {
            if let Some(Status::Struck { days, .. }) = town.status(id) {
                assert!((1..=12).contains(&days));
                assert!(!town.staffed(id));
                struck = true;
            }
            risk = risk.max(town.risks(id).first().map_or(0, |r| r.1));
        }
        told |= matches!(town.news(), Some(News::Hazard { hazard: 0, .. }));
    }
    assert!(struck && told && risk > 80, "{struck} {told} {risk}");
    let lost = town.lost_buildings();
    assert!(lost > 0);
    assert_eq!(homes(&town) + lost as usize, before);
    let of_nobody = town
        .dangers
        .threats
        .keys()
        .find(|id| town.building(**id).is_none());
    assert_eq!(of_nobody, None);
}

#[test]
fn someone_who_passes_keeps_fire_away() {
    let mut town = fiery(true, |_| {});
    run(&mut town, 6 * MONTH);
    let unwatched = town.buildings().filter(|&(id, _)| {
        let risks = town.risks(id);
        risks.iter().any(|&(_, _, kept)| !kept)
    });
    let unwatched = unwatched.count();
    // Those its round reaches are safe; the ones it does not still burn.
    assert!(unwatched < homes(&town), "{unwatched} of {}", homes(&town));
    assert!(town.lost_buildings() < 14);
    let mut alone = fiery(false, |_| {});
    run(&mut alone, 6 * MONTH);
    assert!(town.lost_buildings() < alone.lost_buildings());
}

#[test]
fn the_watch_hurries_to_a_fire_and_ends_it() {
    let mut town = fiery(true, |a| {
        let house = find(&a.buildings, "house").unwrap();
        a.buildings[house].risks[0].percent = 1;
        let fire = Effect::Strike {
            hazard: "fire".into(),
            buildings: 1,
        };
        let when = When::Month {
            month: 2,
            every: None,
        };
        a.events.push(event(when, vec![fire]));
        // Its round is over at once, so only hurrying can help.
        let fountain = find(&a.buildings, "fountain").unwrap();
        a.buildings[fountain].round.as_mut().unwrap().tiles = 1;
        a.hazards[0].days = 40;
    });
    run(&mut town, MONTH + 40);
    let burning = |town: &Town| {
        let ids = town.buildings().map(|(id, _)| id);
        ids.filter(|&id| town.struck(id).is_some()).count()
    };
    assert_eq!(burning(&town), 1);
    run(&mut town, 60);
    let hurries = |w: &Walker| matches!(w.job, Job::Rescue { to: Some(_), .. });
    assert!(town.walkers().iter().any(hurries));
    run(&mut town, 700);
    assert_eq!((burning(&town), town.lost_buildings()), (0, 0));
    assert!(!town.walkers().iter().any(hurries));
}

#[test]
fn fire_spreads_to_what_stands_close() {
    let mut town = fiery(false, |a| {
        a.hazards[0].spreads = 100;
        let house = find(&a.buildings, "house").unwrap();
        a.buildings[house].risks[0].percent = 1;
        let fire = Effect::Strike {
            hazard: "fire".into(),
            buildings: 1,
        };
        let when = When::Month {
            month: 2,
            every: None,
        };
        a.events.push(event(when, vec![fire]));
    });
    run(&mut town, 2 * MONTH);
    assert!(town.lost_buildings() > 3, "{}", town.lost_buildings());
}

#[test]
fn a_mood_follows_its_causes_and_keeps_settlers_away() {
    let cause = |when, change| Cause {
        text: String::new(),
        when,
        change,
    };
    let mut town = fiery(false, |a| {
        a.hazards.clear();
        a.buildings.iter_mut().for_each(|b| b.risks.clear());
        a.mood = Some(Mood {
            start: 50,
            settlers_from: 45,
            causes: vec![
                cause(Feeling::Always, 1),
                cause(Feeling::Poor { below: 100_000 }, -5),
                cause(Feeling::Poor { below: -100 }, -50),
            ],
        });
        let when = When::Unhappy {
            below: 45,
            percent: 100,
        };
        a.events
            .push(event(when, vec![Effect::Leave { percent: 50 }]));
    });
    assert_eq!((town.mood(), town.feelings()), (Some(50), vec![0, 1]));
    run(&mut town, MONTH);
    assert_eq!((town.mood(), town.draws_settlers()), (Some(46), true));
    run(&mut town, MONTH - 20);
    let before = town.people();
    assert!(before > 0);
    run(&mut town, 60);
    assert_eq!((town.mood(), town.draws_settlers()), (Some(42), false));
    assert!(
        town.people() <= before / 2 + 1,
        "{} of {before}",
        town.people()
    );
    let settling = |w: &Walker| matches!(w.job, Job::Settle { .. });
    run(&mut town, 400);
    assert!(!town.walkers().iter().any(settling));
}

#[test]
fn debt_ends_the_town_only_if_it_lasts() {
    let lose = |back: Option<u32>| {
        let mut town = fiery(false, |a| {
            a.hazards.clear();
            a.buildings.iter_mut().for_each(|b| b.risks.clear());
            a.ruins.push(ruin(Peril::Money { below: -50 }, 2));
        });
        run(&mut town, 100);
        assert_eq!(town.perils(), []);
        town.money = -60;
        // Only the wages and the tax of these days change it further.
        town.rules = {
            let mut a = town.rules.adventure.clone();
            a.rules.wages = 0;
            let quiet = a.buildings.iter_mut().flat_map(|b| &mut b.home);
            quiet
                .flat_map(|h| &mut h.levels)
                .for_each(|level| level.tax = 0);
            Town::new(a, 1).unwrap().rules
        };
        for day in 0..100 {
            if Some(day) == back {
                town.money = 0;
            }
            if day == 1 && back.is_none() {
                assert_eq!(town.perils(), [(0, 79)]);
            }
            run(&mut town, 20);
        }
        (town.outcome(), town.ruin().map(|r| r.name.clone()))
    };
    assert_eq!(lose(None), (Outcome::Lost, Some("End".into())));
    assert_eq!(lose(Some(70)), (Outcome::Open, None));
}

#[test]
fn a_town_is_not_empty_before_it_was_ever_full() {
    let mut town = fiery(false, |a| {
        a.buildings.iter_mut().for_each(|b| b.risks.clear());
        a.ruins.push(ruin(Peril::People { below: 20 }, 0));
    });
    run(&mut town, 40);
    assert!(town.people() < 20);
    assert_eq!(town.outcome(), Outcome::Open);
    run(&mut town, MONTH);
    assert!(town.people() >= 20);
    town.drive_out(90);
    run(&mut town, 20);
    assert_eq!(town.outcome(), Outcome::Lost);
}

#[test]
fn a_town_in_trouble_can_be_saved_and_goes_on_alike() {
    let mut town = fiery(true, |a| {
        a.hazards[0].spreads = 30;
        a.ruins.push(ruin(Peril::People { below: 20 }, 3));
    });
    for _ in 0..8 {
        run(&mut town, 613);
        let mut loaded = Town::load(&town.save()).unwrap();
        let mut original = town.clone();
        run(&mut loaded, 500);
        run(&mut original, 500);
        assert_eq!(loaded.checksum(), original.checksum());
    }
}

#[test]
fn a_level_changes_the_numbers_and_the_town_remembers_which() {
    let mut adventure = fiery(false, |_| {}).rules().adventure.clone();
    let hard = content::Difficulty {
        money: 50,
        prices: 200,
        harm: 200,
        needs: 10,
        ..content::Difficulty::normal("hard".into(), "Hard".into())
    };
    adventure.difficulties.push(hard);
    let usual = Town::new(adventure.clone(), 1).unwrap();
    let town = Town::at(&adventure, "hard", 1).unwrap();
    assert_eq!(town.money(), usual.money() / 2);
    let house = kind(&town, "house");
    assert_eq!(town.price(house), 2 * usual.price(house));
    assert_eq!(town.rules().kinds[house].risks, [(0, 100)]);
    // What is needed never becomes nothing.
    let goods = &town.rules().adventure.goods;
    assert!(goods.iter().all(|g| g.monthly_use >= 1));
    assert_eq!(usual.rules().difficulty(), None);
    let loaded = Town::load(&town.save()).unwrap();
    assert_eq!(loaded.rules().difficulty().unwrap().name, "Hard");
    assert_eq!(loaded.money(), town.money());
    let unknown = Town::at(&adventure, "gone", 1).unwrap();
    assert_eq!(unknown.money(), usual.money());
}

#[test]
fn fever_spreads_between_occupied_homes_and_treatment_preserves_residents() {
    let mut town = fiery(false, |a| {
        a.hazards[0].kind = content::HazardKind::Illness;
        a.hazards[0].spreads = 100;
        a.hazards[0].days = 2;
    });
    let ids: Vec<_> = town
        .buildings()
        .filter(|(_, b)| town.kind(b).is_home())
        .map(|(i, _)| i)
        .take(4)
        .collect();
    for &id in &ids[..3] {
        town.buildings.get_mut(&id).unwrap().people = 8;
    }
    let service = town.rules.hazards[0].service.unwrap();
    town.rescue(ids[2], service);
    town.strike(ids[0], 0);
    town.strike(ids[3], 0);
    assert_eq!(town.struck(ids[3]), None);
    town.threaten();
    assert!(town.struck(ids[1]).is_some());
    town.rescue(ids[1], service);
    town.threaten();
    assert_eq!(town.building(ids[0]).unwrap().people, 6);
    assert_eq!(town.building(ids[1]).unwrap().people, 8);
    assert_eq!(town.lost_buildings(), 0);
    assert!(ids.iter().all(|&id| town.struck(id).is_none()));
}

#[test]
fn inspector_can_save_a_cracked_building_before_the_deadline() {
    let mut town = fiery(false, |a| {
        a.hazards[0].kind = content::HazardKind::Collapse;
        a.hazards[0].days = 1;
    });
    let ids: Vec<_> = town
        .buildings()
        .filter(|(_, b)| town.kind(b).is_home())
        .map(|(i, _)| i)
        .take(2)
        .collect();
    for &id in &ids {
        town.strike(id, 0);
    }
    town.rescue(ids[0], town.rules.hazards[0].service.unwrap());
    town.threaten();
    assert!(town.building(ids[0]).is_some());
    assert!(town.building(ids[1]).is_none());
}

#[test]
fn municipal_upgrades_require_current_visits_and_survive_a_save() {
    let game = Adventure::read(include_str!("../../../adventures/first-city-free.json")).unwrap();
    let house = find(&game.buildings, "house").unwrap();
    let mut town = Town::new(game, 42).unwrap();
    town.apply(&crate::town::Command::Build(house, (6, 33)))
        .unwrap();
    let id = town.buildings().next().unwrap().0;
    let home = town.buildings.get_mut(&id).unwrap();
    home.people = 8;
    home.stock.fill(5);
    home.served.fill(Some(0));
    let last = town.kind(&town.buildings[&id]).levels.len() - 1;
    assert_eq!(town.deserved_level(&town.buildings[&id]), last);
    for (service, below) in [
        ("games", 1),
        ("learning", 2),
        ("athletics", 2),
        ("health", 3),
        ("inspection", 3),
    ] {
        let i = find(&town.rules.adventure.services, service).unwrap();
        town.buildings.get_mut(&id).unwrap().served[i] = None;
        assert_eq!(town.deserved_level(&town.buildings[&id]), last - below);
        town.buildings.get_mut(&id).unwrap().served[i] = Some(0);
    }
    let saved = town.save();
    let loaded = Town::load(&saved).unwrap();
    assert_eq!(loaded.deserved_level(&loaded.buildings[&id]), last);
}
