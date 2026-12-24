use super::*;
use content::{Battlefield, Landing, Map, Mode};

/// The Black Sails with a flat field of grass, 24 tiles wide. The defenders gather
/// in the west, the attackers come from the east.
fn adventure(change: impl FnOnce(&mut Adventure)) -> Adventure {
    let text = include_str!("../../../adventures/black-sails.json");
    let mut a = Adventure::read(text).unwrap();
    let mut map = Map::new(24, '.');
    map.entrance = (3, 12);
    map.landings.push(Landing {
        id: "east".into(),
        name: "East".into(),
        at: (20, 12),
    });
    let place = |x, y| (x, y);
    a.battlefields = vec![Battlefield {
        id: "plain".into(),
        name: "Plain".into(),
        terrain: Vec::new(),
        works: (8..17).map(|y| place(7, y)).collect(),
        map,
    }];
    let form = |id: &str, toughness, flanks, speed| Formation {
        id: id.into(),
        name: id.into(),
        text: String::new(),
        wide: 5,
        strength: 100,
        toughness,
        flanks,
        speed,
    };
    a.formations = vec![form("line", 100, 100, 100), form("shields", 200, 50, 50)];
    let war = a.war.as_mut().unwrap();
    war.mode = Mode::Field;
    war.field.height = 20;
    // Those that name a battlefield of the adventure's own.
    a.invasions.iter_mut().for_each(|v| v.field = None);
    let armies = a.cities.iter_mut().filter_map(|c| c.army.as_mut());
    armies.for_each(|army| army.field = None);
    change(&mut a);
    assert_eq!(a.blocking_problems(), []);
    a
}

const MILITIA: usize = 0;
const ARCHERS: usize = 1;
const HOPLITES: usize = 2;

fn force(all: &[(usize, i32)]) -> Vec<i32> {
    let mut force = vec![0; 6];
    all.iter().for_each(|&(troop, count)| force[troop] += count);
    force
}

fn battle(attackers: &[(usize, i32)], defenders: &[(usize, i32)]) -> Battle {
    Battle {
        attackers: force(attackers),
        defenders: force(defenders),
        targets: vec![5, 6, 7],
        wrecks: 2,
        ..Battle::default()
    }
}

/// Until it is over: the report, and how many ticks it took.
fn fight(a: &Adventure, field: &mut Field) -> (Report, u64) {
    loop {
        if let Some(report) = field.step(a) {
            return (report, field.tick);
        }
        assert!(field.is_sound(a));
        let mut taken: Vec<Tile> = field.squads.iter().map(|s| s.at).collect();
        taken.extend(field.squads.iter().filter_map(|s| s.to));
        let all = taken.len();
        taken.sort_unstable();
        taken.dedup();
        assert_eq!(taken.len(), all, "two squads on one tile");
    }
}

fn led(a: &Adventure, battle: Battle) -> Field {
    let mut field = Field::new(a, 0, battle, false, 7).unwrap();
    field.command(a, &Command::Captains(true));
    field
}

#[test]
fn the_larger_army_wins_and_the_fallen_are_counted() {
    let a = adventure(|_| {});
    let (held, _) = fight(&a, &mut led(&a, battle(&[(MILITIA, 20)], &[(MILITIA, 40)])));
    assert!(held.held);
    assert!(held.wrecked.is_empty());
    let (lost, ticks) = fight(&a, &mut led(&a, battle(&[(MILITIA, 40)], &[(MILITIA, 20)])));
    assert!(!lost.held);
    assert_eq!(lost.wrecked.len(), 2);
    // They give up once 70 of 100 fell.
    assert!((14..=20).contains(&lost.fallen_defenders[MILITIA]));
    assert!(lost.fallen_attackers[MILITIA] < 28);
    // At 20 ticks a second, between a quarter of a minute and four minutes.
    assert!((300..4_800).contains(&ticks), "{ticks}");
}

#[test]
fn a_battle_goes_on_the_same_from_any_moment() {
    let a = adventure(|_| {});
    let mut field = led(
        &a,
        battle(&[(MILITIA, 30), (ARCHERS, 10)], &[(HOPLITES, 14)]),
    );
    for _ in 0..200 {
        field.step(&a);
    }
    let mut copy = field.clone();
    assert_eq!(fight(&a, &mut field), fight(&a, &mut copy));
}

#[test]
fn squads_go_where_they_are_sent_and_around_what_is_in_the_way() {
    let a = adventure(|a| {
        let map = &mut a.battlefields[0].map;
        (4..24).for_each(|y| map.set_ground(10, y, 'w'));
        (6..18).for_each(|x| map.set_ground(x, 3, 'w'));
        (1..3).for_each(|y| map.set_ground(10, y, '.'));
        // The way round is along the north.
        map.set_ground(10, 3, '.');
    });
    let mut field = Field::new(&a, 0, battle(&[(MILITIA, 1)], &[(MILITIA, 30)]), false, 1).unwrap();
    // The enemy stays where it is for this.
    field.squads.retain(|s| !s.attacks);
    let squads: Vec<u32> = field.squads.iter().map(|s| s.id).collect();
    let to = (14, 14);
    let go = Command::Go {
        squads: squads.clone(),
        to,
        fights: false,
    };
    assert!(field.check(&a, &go));
    field.command(&a, &go);
    field.fallen_attackers[0] = 0;
    for _ in 0..1_200 {
        // It would be over, for want of attackers.
        field.step(&a);
    }
    for squad in &field.squads {
        assert!(apart(squad.at, to) <= 1, "{squad:?}");
        assert!(matches!(squad.order, Order::Guard(_)));
    }
    let water = Command::Go {
        squads,
        to: (10, 10),
        fights: true,
    };
    assert!(!field.check(&a, &water));
}

#[test]
fn height_formations_and_flanks_change_what_is_felt() {
    let a = adventure(|a| a.battlefields[0].map.set_height(10, 10, 1));
    let mut field = Field::new(&a, 0, battle(&[(MILITIA, 1)], &[(MILITIA, 1)]), false, 1).unwrap();
    let ground = Ground {
        adventure: &a,
        field: &a.battlefields[0],
    };
    let own = field.squads.iter().position(|s| !s.attacks).unwrap();
    (field.squads[own].at, field.squads[own].faces) = ((11, 10), 0);
    let felt = |field: &Field, from| field.felt(&ground, own, from, 100) / 100;
    assert_eq!(felt(&field, (12, 10)), 100);
    assert_eq!(felt(&field, (10, 10)), 120);
    field.squads[own].formation = 1;
    assert_eq!(felt(&field, (12, 10)), 50);
    assert_eq!(felt(&field, (12, 11)), 50);
    assert_eq!(felt(&field, (11, 11)), 200);
    field.squads[own].at = (10, 10);
    assert_eq!(felt(&field, (11, 10)), 40);
}

#[test]
fn walls_hold_the_attackers_up_and_towers_shoot_them() {
    let a = adventure(|_| {});
    let plain = battle(&[(MILITIA, 30)], &[(MILITIA, 24)]);
    let mut walled = plain.clone();
    let work = |id| Work {
        id: Some(id),
        toughness: 200,
        strength: 30,
        reach: 5,
    };
    walled.works = (0..12).map(work).collect();
    let (without, _) = fight(&a, &mut led(&a, plain));
    let mut field = led(&a, walled);
    assert_eq!(field.forts.len(), 9);
    let (with, _) = fight(&a, &mut field);
    let fell = |r: &Report| r.fallen_defenders[MILITIA];
    assert!(with.held);
    assert!(fell(&with) < fell(&without), "{with:?} {without:?}");
}

#[test]
fn the_place_can_be_captured_and_the_field_be_left() {
    let a = adventure(|a| a.war.as_mut().unwrap().field.capture = 10);
    let mut field =
        Field::new(&a, 0, battle(&[(MILITIA, 10)], &[(MILITIA, 10)]), false, 1).unwrap();
    // Far away from both.
    let away = field.squads.iter_mut().find(|s| !s.attacks).unwrap();
    (away.at, away.order) = ((22, 22), Order::Stand);
    let foe = field.squads.iter_mut().find(|s| s.attacks).unwrap();
    (foe.at, foe.order) = ((3, 12), Order::Stand);
    assert!(!fight(&a, &mut field).0.held);

    for attacking in [false, true] {
        let battle = battle(&[(MILITIA, 10)], &[(MILITIA, 10)]);
        let mut field = Field::new(&a, 0, battle, attacking, 1).unwrap();
        field.command(&a, &Command::Yield);
        assert_eq!(field.step(&a).unwrap().held, attacking);
    }
}

#[test]
fn only_what_makes_sense_can_be_ordered() {
    let a = adventure(|_| {});
    let mut field =
        Field::new(&a, 0, battle(&[(MILITIA, 10)], &[(MILITIA, 10)]), false, 1).unwrap();
    let of = |attacks| {
        field
            .squads
            .iter()
            .find(|s| s.attacks == attacks)
            .unwrap()
            .id
    };
    let (own, foe) = (of(false), of(true));
    let strike = |squad, target| Command::Strike {
        squads: vec![squad],
        target,
    };
    assert!(field.check(&a, &strike(own, Target::Squad(foe))));
    for wrong in [
        strike(foe, Target::Squad(own)),
        strike(own, Target::Squad(own)),
        strike(own, Target::Fort(0)),
        Command::Halt {
            squads: Vec::new(),
            stands: true,
        },
        Command::Form {
            squads: vec![own],
            formation: 9,
        },
        Command::Captains(false),
    ] {
        assert!(!field.check(&a, &wrong), "{wrong:?}");
        let before = field.clone();
        field.command(&a, &wrong);
        assert_eq!(field, before);
    }
}
