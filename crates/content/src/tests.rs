use super::*;

fn starter() -> Adventure {
    Adventure::read(include_str!("../../../adventures/first-city.json")).unwrap()
}

/// The texts of problems after a change to the starter adventure.
fn after(change: impl FnOnce(&mut Adventure)) -> Vec<Problem> {
    let mut adventure = starter();
    change(&mut adventure);
    adventure.problems()
}

fn picture(id: &str, files: &[&str]) -> Picture {
    Picture {
        id: id.into(),
        name: "Shed".into(),
        files: files.iter().map(|f| f.to_string()).collect(),
        size: 100,
        walk: None,
        story: false,
    }
}

/// Placed before any the starter has, so that its position is known.
fn event(effects: Vec<Effect>) -> Event {
    Event {
        sound: None,
        id: "test".into(),
        name: "Test".into(),
        text: "Something happens.".into(),
        when: When::Month {
            month: 2,
            every: Some(3),
        },
        chapter: None,
        effects,
        ask: None,
        scene: None,
    }
}

fn chapter() -> Chapter {
    Chapter {
        sustain: None,
        mastery: None,
        colonies: Vec::new(),
        id: "test".into(),
        name: "Test".into(),
        text: String::new(),
        voice: None,
        goals: Vec::new(),
        hints: Vec::new(),
        months: None,
        effects: Vec::new(),
        buildings: Vec::new(),
        scene: None,
    }
}

#[test]
fn the_starter_adventure_has_no_problems() {
    assert_eq!(starter().problems(), []);
}

#[test]
fn writing_and_reading_changes_nothing() {
    let text = starter().write();
    assert_eq!(Adventure::read(&text).unwrap(), starter());
    let shipped = include_str!("../../../adventures/first-city.json");
    let value = |t: &str| serde_json::from_str::<serde_json::Value>(t).unwrap();
    assert_eq!(value(&text), value(shipped));
}

#[test]
fn unreadable_files_are_refused_with_a_reason() {
    let text = starter().write();
    for (bad, reason) in [
        ("{", "Not a readable adventure"),
        (&text.replace("\"format\": 1", "\"format\": 9"), "format 9"),
        (&text.replace("\"currency\"", "\"coin\""), "coin"),
        (&text.replace("#", ""), "square"),
        (&" ".repeat(LARGEST_FILE + 1), "too large"),
    ] {
        let error = Adventure::read(bad).unwrap_err();
        assert!(error.contains(reason), "{error}");
    }
}

#[test]
fn mistakes_are_found_and_placed() {
    type Change = fn(&mut Adventure);
    let blocking: [(Change, Place, &str); 27] = [
        (
            |a| {
                a.chapters.push(chapter());
                a.chapters[0].buildings.push("palace".into());
            },
            Place::Chapter(0),
            "palace",
        ),
        (
            |a| {
                a.chapters.push(chapter());
                a.chapters[0].months = Some(0);
            },
            Place::Chapter(0),
            "number of months",
        ),
        (
            |a| {
                a.events.insert(0, event(Vec::new()));
                a.events[0].chapter = Some("test".into());
            },
            Place::Event(0),
            "test",
        ),
        (
            |a| a.pictures.push(picture("shed", &["a.png"])),
            Place::Picture(0),
            "begins with",
        ),
        (
            |a| a.pictures.push(picture("own-shed", &["a.png", "b.png"])),
            Place::Picture(0),
            "or four",
        ),
        (
            |a| a.pictures.push(picture("own-shed", &["../a.png"])),
            Place::Picture(0),
            "no name for a file",
        ),
        (
            |a| {
                a.pictures.push(picture("own-shed", &["a.png"]));
                a.pictures[0].size = 0;
            },
            Place::Picture(0),
            "size is 0",
        ),
        (
            |a| {
                a.events
                    .insert(0, event(vec![Effect::Settlers { people: 0 }]))
            },
            Place::Event(0),
            "settlers is 0",
        ),
        (
            |a| {
                a.events.insert(
                    0,
                    event(vec![Effect::Price {
                        buildings: vec!["temple".into()],
                        percent: 50,
                        months: 1,
                    }]),
                );
            },
            Place::Event(0),
            "temple",
        ),
        (
            |a| {
                a.events.insert(0, event(Vec::new()));
                a.events[0].when = When::Month {
                    month: 0,
                    every: None,
                };
            },
            Place::Event(0),
            "month is 0",
        ),
        (
            |a| {
                a.hints.push(Hint {
                    text: "Build a temple.".into(),
                    until: Goal::Buildings {
                        building: "temple".into(),
                        count: 1,
                    },
                });
            },
            Place::Hints,
            "temple",
        ),
        (|a| a.rules.months = Some(0), Place::Goals, "months"),
        (|a| a.name.clear(), Place::About, "needs a name"),
        (|a| a.rules.settler = "ghost".into(), Place::Rules, "ghost"),
        (|a| a.rules.days_per_month = 0, Place::Rules, "month is 0"),
        (
            |a| a.goods.push(a.goods[0].clone()),
            Place::Good(4),
            "has the id",
        ),
        (
            |a| a.terrain[1].symbol = '.',
            Place::Terrain(1),
            "already taken",
        ),
        (
            |a| a.buildings[1].size = 99,
            Place::Building(1),
            "size is 99",
        ),
        (|a| a.buildings[0].jobs = 5, Place::Building(0), "workplace"),
        (
            |a| {
                a.buildings[1].appeal = Some(Appeal {
                    amount: 101,
                    reach: 3,
                })
            },
            Place::Building(1),
            "appeal is 101",
        ),
        (
            |a| {
                let home = a.buildings[0].home.as_mut().unwrap();
                home.levels[1].needs.push(Need::Appeal { amount: 0 });
            },
            Place::Building(0),
            "appeal it needs is 0",
        ),
        (
            |a| a.buildings[0].home.as_mut().unwrap().workers_per_100 = Some(101),
            Place::Building(0),
            "who work is 101",
        ),
        (
            |a| a.buildings[2].makes = a.buildings[1].makes.clone(),
            Place::Building(2),
            "one way",
        ),
        (
            |a| a.buildings[7].fetches = None,
            Place::Building(7),
            "never has any",
        ),
        (|a| a.map.set_road(0, 32, false), Place::Map, "to arrive by"),
        (|a| a.map.set_ground(3, 3, '?'), Place::Map, "symbol"),
        (
            |a| {
                a.goals.push(Goal::Homes {
                    building: "granary".into(),
                    level: 0,
                    count: 1,
                });
            },
            Place::Goals,
            "no such level",
        ),
    ];
    for (change, place, text) in blocking {
        let found = after(change);
        let hit = |p: &Problem| p.blocking && p.place == place && p.text.contains(text);
        assert!(found.iter().any(hit), "{text:?} not in {found:#?}");
    }
    let hints: [(Change, &str); 10] = [
        (
            |a| {
                a.chapters = vec![
                    chapter(),
                    Chapter {
                        id: "next".into(),
                        ..chapter()
                    },
                ]
            },
            "never begins",
        ),
        (
            |a| {
                a.chapters.push(chapter());
                a.chapters[0].buildings = vec!["market".into(), "market".into()];
            },
            "could be built already",
        ),
        (
            |a| a.buildings[2].look.sprite = "own-shed".into(),
            "its picture is gone",
        ),
        (
            |a| a.pictures.push(picture("own-shed", &["a.png"])),
            "nothing uses this picture",
        ),
        (
            |a| {
                a.events.insert(
                    0,
                    event(vec![Effect::Output {
                        buildings: vec!["market".into()],
                        percent: 50,
                        months: 1,
                    }]),
                );
            },
            "makes nothing",
        ),
        (
            |a| {
                a.events.insert(0, event(Vec::new()));
                a.events[0].ask = Some(Ask {
                    days: 10,
                    refused: Vec::new(),
                });
            },
            "do the same",
        ),
        (|a| drop(a.buildings.remove(8)), "water, which nobody gives"),
        (
            |a| drop(a.buildings.remove(5)),
            "no building takes in olives",
        ),
        (|a| drop(a.buildings.remove(4)), "nobody makes olives"),
        (|a| a.map = Map::new(32, '.'), "the map has no meadow"),
    ];
    for (change, text) in hints {
        let mut changed = starter();
        // They name buildings and goods that are taken away here.
        changed.hints.clear();
        changed.events.clear();
        // One change makes the map smaller.
        let pages = changed.scenes.iter_mut().flat_map(|s| &mut s.pages);
        pages.for_each(|p| p.look_at = None);
        change(&mut changed);
        let found = changed.problems();
        let hit = |p: &Problem| !p.blocking && p.text.contains(text);
        assert!(found.iter().any(hit), "{text:?} not in {found:#?}");
        assert!(found.iter().all(|p| !p.blocking), "{found:#?}");
    }
}

#[test]
fn a_service_should_last_until_the_walker_comes_again() {
    let round = |days: i32, speed: Speed| {
        after(|a| {
            a.services[0].days = days;
            let id = a.services[0].id.clone();
            let from = a.buildings.iter().filter_map(|b| b.round.as_ref());
            let from = from.filter(|r| r.services.contains(&id));
            let walkers: Vec<String> = from.map(|r| r.walker.clone()).collect();
            for w in a.walkers.iter_mut().filter(|w| walkers.contains(&w.id)) {
                w.speed = speed;
            }
        })
    };
    // 60 tiles at 1.25 a day, there and back, and 3 days of rest.
    assert_eq!(round(99, Speed::Normal), []);
    let found = round(98, Speed::Normal);
    assert_eq!((found.len(), found[0].place), (1, Place::Service(0)));
    assert!(!found[0].blocking && found[0].text.contains("take 99"));
    assert_eq!(round(98, Speed::Fast), []);
}

#[test]
fn ids_come_from_names_and_never_clash() {
    let goods = starter().goods;
    assert_eq!(new_id(&goods, "Goat's  cheese!"), "goat-s-cheese");
    assert_eq!(new_id(&goods, "Food"), "food-2");
    assert_eq!(new_id(&goods, "!!"), "good");
}

#[test]
fn maps_can_be_drawn_resized_and_scattered() {
    let mut map = Map::new(20, '.');
    map.set_ground(19, 19, 'w');
    map.set_ground(20, 0, 'w');
    map.set_ground(-1, 0, 'w');
    map.set_road(5, 5, true);
    assert_eq!(map.ground(19, 19), Some('w'));
    assert_eq!(map.ground(20, 0), None);
    let bigger = map.resized(30, 'm');
    assert_eq!(bigger.size(), 30);
    assert_eq!(bigger.ground(19, 19), Some('w'));
    assert_eq!(bigger.ground(29, 0), Some('m'));
    assert!(bigger.is_road(5, 5) && bigger.is_road(0, 10));
    let mut scattered = bigger.clone();
    scattered.scatter('f', 5, 3, 1);
    assert_ne!(scattered, bigger);
    assert_eq!(scattered.check_shape(), Ok(()));
}

#[test]
fn hills_are_kept_with_the_map_and_flat_maps_are_as_before() {
    let mut adventure = starter();
    assert!(!adventure.write().contains("heights"));
    assert!(!adventure.write().contains("road_climb"));
    let map = &mut adventure.map;
    map.set_height(3, 4, 12);
    map.set_height(-1, 4, 5);
    assert_eq!((map.height(3, 4), map.height(4, 3)), (9, 0));
    assert_eq!((map.height(-1, 4), map.height(0, 999)), (0, 0));
    assert_eq!(map.resized(map.size() + 5, '.').height(3, 4), 9);
    map.set_height(3, 4, 0);
    assert!(map.is_flat());

    map.raise_hills(6, 9, 3, 1);
    assert!(!map.is_flat());
    let tiles = square_of(map.size());
    assert_eq!(tiles.map(|(x, y)| map.height(x, y)).max(), Some(3));
    // From any tile to the next it is one step, so roads get everywhere.
    for (x, y) in square_of(map.size() - 1) {
        let here = map.height(x, y);
        assert!((map.height(x + 1, y) - here).abs() <= 1, "{x}, {y}");
        assert!((map.height(x, y + 1) - here).abs() <= 1, "{x}, {y}");
    }
    let read = Adventure::read(&adventure.write()).unwrap();
    assert_eq!(read, adventure);

    adventure.map.heights[2].replace_range(0..1, "x");
    assert!(Adventure::read(&adventure.write()).is_err());
    adventure.map.heights.pop();
    assert!(Adventure::read(&adventure.write()).is_err());
}

fn square_of(size: i32) -> impl Iterator<Item = (i32, i32)> {
    (0..size * size).map(move |i| (i % size, i / size))
}

#[test]
fn appeal_fades_with_every_tile_and_ends() {
    let statue = Appeal {
        amount: 12,
        reach: 4,
    };
    let around: Vec<i32> = (0..6).map(|tiles| statue.at(tiles)).collect();
    assert_eq!(around, [12, 12, 9, 6, 3, 0]);
    let smithy = Appeal {
        amount: -10,
        reach: 3,
    };
    assert_eq!([1, 2, 3, 4].map(|t| smithy.at(t)), [-10, -6, -3, 0]);
}

/// Everything about gods, heroes, monsters and cities that leads nowhere is
/// found, each once.
#[test]
fn legends_that_lead_nowhere_are_found() {
    let text = r#"{
        "gods": [{"id": "zeus", "name": "Zeus", "text": "", "favour": 101,
            "monthly": 0, "sanctuary": "none", "worship": 0,
            "offering": {"good": "none", "amount": 1, "favour": 1},
            "prayers": [{"name": "", "text": "", "favour": 1, "effects": []}]}],
        "heroes": [{"id": "jason", "name": "Jason", "text": "", "walker": "none",
            "hall": "none", "needs": [{"beaten": {"monster": "none", "count": 1}}]}],
        "monsters": [{"id": "hydra", "name": "Hydra", "text": "", "walker": "none",
            "heroes": ["none"], "days": 0}],
        "cities": [{"id": "argos", "name": "Argos", "text": "", "x": 200, "y": 0,
            "standing": 0, "trades_from": 0, "cost": 0, "walker": "none", "months": 0,
            "buys": [{"good": "none", "amount": 0, "price": -1}]}]
    }"#;
    let mut whole = serde_json::to_value(starter()).unwrap();
    let parts: serde_json::Value = serde_json::from_str(text).unwrap();
    whole.as_object_mut().unwrap().extend(
        parts
            .as_object()
            .unwrap()
            .iter()
            .map(|(k, v)| (k.clone(), v.clone())),
    );
    let adventure = Adventure::read(&whole.to_string()).unwrap();
    let blocking = adventure.blocking_problems();
    let count = |place: Place| blocking.iter().filter(|p| p.place == place).count();
    assert_eq!(count(Place::God(0)), 4, "{blocking:?}");
    assert_eq!(count(Place::Hero(0)), 3, "{blocking:?}");
    assert_eq!(count(Place::Monster(0)), 3, "{blocking:?}");
    assert_eq!(count(Place::City(0)), 6, "{blocking:?}");
    assert_eq!(blocking.len(), 16);
}

#[test]
fn a_building_site_needs_goods_and_no_homes() {
    let site = Site {
        crew: 0,
        days: 0,
        goods: Vec::new(),
        walker: "none".into(),
        load: 0,
    };
    let broken = |home: bool| {
        let site = Some(site.clone());
        let found = after(|a| {
            let b = a.buildings.iter_mut().find(|b| b.home.is_some() == home);
            b.unwrap().site = site;
        });
        found.iter().filter(|p| p.blocking).count()
    };
    assert_eq!((broken(false), broken(true)), (3, 4));
}

#[test]
fn a_story_is_told_by_what_is_there() {
    type Change = fn(&mut Adventure);
    let cases: [(Change, Place, bool, &str); 14] = [
        (
            |a| a.scenes[0].pages[0].text = "a".repeat(321),
            Place::Scene(0),
            true,
            "too long",
        ),
        (
            |a| a.scenes[0].pages[0].look_at = Some((a.map.size(), 0)),
            Place::Scene(0),
            true,
            "outside",
        ),
        (
            |a| {
                a.scenes[0].pages = vec![
                    Page {
                        text: "a".into(),
                        ..Page::default()
                    };
                    21
                ]
            },
            Place::Scene(0),
            true,
            "more than 20",
        ),
        (
            |a| a.scenes[0].pages[0].speaker = Some("nobody".into()),
            Place::Scene(0),
            true,
            "nobody",
        ),
        (
            |a| a.opening = Some("nothing".into()),
            Place::About,
            true,
            "nothing",
        ),
        (
            |a| a.campaign.as_mut().unwrap().name.clear(),
            Place::About,
            true,
            "needs a name",
        ),
        (
            |a| a.campaign.as_mut().unwrap().text = "a".repeat(501),
            Place::About,
            true,
            "too long",
        ),
        (|a| a.next.clear(), Place::About, false, "alone"),
        (
            |a| a.opening = None,
            Place::Scene(0),
            false,
            "nothing shows",
        ),
        (
            |a| a.scenes[0].pages.push(Page::default()),
            Place::Scene(0),
            false,
            "is empty",
        ),
        (
            |a| a.scenes[1].pages.clear(),
            Place::Scene(1),
            false,
            "no pages",
        ),
        (
            |a| a.picture = "own-gone".into(),
            Place::About,
            false,
            "picture is gone",
        ),
        (
            |a| a.speakers[0].portrait = "own-gone".into(),
            Place::Speaker(0),
            false,
            "picture is gone",
        ),
        (
            |a| {
                let new = Speaker {
                    id: "new".into(),
                    name: "New".into(),
                    portrait: String::new(),
                };
                a.speakers.insert(0, new);
            },
            Place::Speaker(0),
            false,
            "never says",
        ),
    ];
    for (change, place, blocking, text) in cases {
        let found = after(change);
        let hit = |p: &Problem| p.blocking == blocking && p.place == place && p.text.contains(text);
        assert!(found.iter().any(hit), "{text:?} not in {found:#?}");
        assert!(blocking || found.iter().all(|p| !p.blocking), "{found:#?}");
    }
    // What the story shows is used.
    let found = after(|a| {
        let shed = picture("own-shed", &["a.png"]);
        a.pictures.push(Picture {
            story: true,
            ..shed
        });
        a.scenes[0].pages[0].picture = "own-shed".into();
    });
    assert_eq!(found, []);
}

#[test]
fn a_voice_says_what_is_written() {
    let mut a = starter();
    let count = a.voices().count();
    assert!(count > 20);
    let told = |a: &Adventure, word: &str| a.problems().iter().any(|p| p.text.contains(word));
    let changed = "changed since its voice was recorded";
    assert!(!told(&a, changed));
    a.scenes[0].pages[0].text.push('!');
    assert!(told(&a, changed) && a.problems().iter().all(|p| !p.blocking));
    let mut voice = a.scenes[0].pages[0].voice.clone().unwrap();
    voice.file = "../voice.ogg".into();
    a.scenes[0].pages[0].voice = Some(voice);
    assert!(told(&a, "no name for a file"));
    a.keep_sounds(|file| !file.contains('/'));
    assert_eq!(a.voices().count(), count - 1);
}
