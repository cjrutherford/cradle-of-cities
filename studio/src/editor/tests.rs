//! Drives the whole window without a screen: finds words, clicks and types.

use super::*;
use bevy_egui::egui::{Event, PointerButton, Pos2, RawInput, Rect, Shape, vec2};
use content::{Need, find};

use crate::files::bring;

struct Screen {
    ctx: egui::Context,
    editor: Editor,
    time: f64,
    shapes: Vec<Shape>,
}

const CTRL: Modifiers = Modifiers {
    ctrl: true,
    command: true,
    ..Modifiers::NONE
};

impl Screen {
    fn new(adventure: Adventure) -> Self {
        let mut screen = Self {
            ctx: egui::Context::default(),
            editor: Editor::new(adventure),
            time: 0.0,
            shapes: Vec::new(),
        };
        // As with the window below: no list needs scrolling.
        screen.ctx.all_styles_mut(|s| {
            s.spacing.combo_height = 2000.0;
            s.spacing.default_area_size.y = 2000.0;
        });
        screen.settle();
        screen
    }

    /// New panels and lists take a few frames to find their size.
    fn settle(&mut self) {
        for _ in 0..4 {
            self.frame(vec![], Modifiers::NONE);
        }
    }

    fn frame(&mut self, mut events: Vec<Event>, modifiers: Modifiers) {
        events.insert(0, Event::ModifiersChanged(modifiers));
        self.time += 0.05;
        let input = RawInput {
            // Tall, so that nothing under test needs scrolling to.
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1400.0, 3000.0))),
            time: Some(self.time),
            events,
            focused: true,
            ..Default::default()
        };
        let editor = &mut self.editor;
        let mut output = self.ctx.run_ui(input, |ui| editor.show(ui));
        // Nothing is drawn, so the pictures are not needed.
        output.textures_delta.clear();
        self.shapes = output.shapes.into_iter().map(|s| s.shape).collect();
    }

    fn all(&self, text: &str) -> Vec<Pos2> {
        fn look(shape: &Shape, text: &str, found: &mut Vec<Pos2>) {
            match shape {
                Shape::Text(t) if t.galley.text() == text => {
                    found.push(t.visual_bounding_rect().center());
                }
                Shape::Vec(shapes) => shapes.iter().for_each(|s| look(s, text, found)),
                _ => {}
            }
        }
        let mut found = Vec::new();
        self.shapes.iter().for_each(|s| look(s, text, &mut found));
        found
    }

    fn sees(&self, text: &str) -> bool {
        !self.all(text).is_empty()
    }

    fn press(&mut self, pos: Pos2, pressed: bool) {
        let event = Event::PointerButton {
            pos,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };
        self.frame(vec![Event::PointerMoved(pos), event], Modifiers::NONE);
    }

    fn click_at(&mut self, pos: Pos2) {
        self.frame(vec![Event::PointerMoved(pos)], Modifiers::NONE);
        self.press(pos, true);
        self.press(pos, false);
        self.settle();
    }

    fn click_nth(&mut self, text: &str, n: usize) {
        let all = self.all(text);
        let pos = all.get(n).unwrap_or_else(|| panic!("no {text:?} {n}"));
        self.click_at(*pos);
    }

    fn click(&mut self, text: &str) {
        self.click_nth(text, 0);
    }

    fn key(&mut self, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            let event = Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            };
            self.frame(vec![event], modifiers);
        }
    }

    /// Replaces what the clicked box holds.
    fn write(&mut self, text: &str) {
        self.key(Key::A, CTRL);
        for letter in text.chars() {
            self.frame(vec![Event::Text(letter.into())], Modifiers::NONE);
        }
        self.settle();
    }

    fn a(&self) -> &Adventure {
        self.editor.adventure()
    }
}

#[test]
fn both_beginnings_can_be_played_and_looking_changes_nothing() {
    let sails = include_str!("../../../adventures/black-sails.json");
    let sails = Adventure::read(sails).unwrap();
    for adventure in [crate::starter(), crate::empty(), sails] {
        assert_eq!(adventure.blocking_problems(), []);
        let mut screen = Screen::new(adventure.clone());
        let mut places = vec![
            Place::About,
            Place::Rules,
            Place::Goals,
            Place::Hints,
            Place::Map,
            Place::Mood,
            Place::Music,
        ];
        places.extend((0..adventure.sounds.len()).map(Place::Sound));
        places.extend((0..adventure.terrain.len()).map(Place::Terrain));
        places.extend((0..adventure.goods.len()).map(Place::Good));
        places.extend((0..adventure.services.len()).map(Place::Service));
        places.extend((0..adventure.walkers.len()).map(Place::Walker));
        places.extend((0..adventure.buildings.len()).map(Place::Building));
        places.extend((0..adventure.events.len()).map(Place::Event));
        places.extend((0..adventure.chapters.len()).map(Place::Chapter));
        places.extend((0..adventure.pictures.len()).map(Place::Picture));
        places.extend((0..adventure.gods.len()).map(Place::God));
        places.extend((0..adventure.heroes.len()).map(Place::Hero));
        places.extend((0..adventure.monsters.len()).map(Place::Monster));
        places.extend((0..adventure.cities.len()).map(Place::City));
        places.extend((0..adventure.hazards.len()).map(Place::Hazard));
        places.extend((0..adventure.ruins.len()).map(Place::Ruin));
        places.extend((0..adventure.difficulties.len()).map(Place::Difficulty));
        places.extend((0..adventure.troops.len()).map(Place::Troop));
        places.extend((0..adventure.invasions.len()).map(Place::Invasion));
        places.extend((0..adventure.battlefields.len()).map(Place::Battlefield));
        places.extend((0..adventure.formations.len()).map(Place::Formation));
        for place in places {
            screen.editor.go(place);
            screen.settle();
        }
        assert_eq!(*screen.a(), adventure);
        assert!(!screen.editor.document.can_undo() && !screen.editor.unsaved());
    }
}

#[test]
fn a_new_good_gets_its_own_makers_and_buyers() {
    let mut screen = Screen::new(crate::empty());
    // One "Add" beside each list: terrain, goods, services, walkers, buildings.
    screen.click_nth("Add", 1);
    // In the list on the left, in the heading, and last in the text box.
    assert_eq!(screen.all("new good").len(), 3);
    screen.click_nth("new good", 2);
    screen.write("figs");
    assert_eq!(screen.a().goods[0].name, "figs");

    screen.click_nth("Add", 4);
    screen.click("It makes something");
    let makes = screen.a().buildings[1].makes.as_ref().expect("makes");
    assert_eq!(makes.good, screen.a().goods[0].id);
    assert!(screen.sees("New building: no building takes in figs."));

    screen.click("It stores what carts bring");
    assert!(
        screen.sees("New building: figs can only come in one way: made, used, stored or fetched.")
    );
    screen.click("Playtest");
    assert_eq!(screen.editor.want, None);
    screen.key(Key::Z, CTRL);
    assert!(screen.a().buildings[1].stores.is_none());

    // Clicking a problem goes to where it is.
    screen.click("About");
    screen.click("New building: no building takes in figs.");
    assert_eq!(screen.editor.place, Place::Building(1));
    screen.click("Playtest");
    assert_eq!(screen.editor.want, Some(Want::Play));
}

#[test]
fn an_event_asks_the_player_for_goods() {
    let mut screen = Screen::new(crate::starter());
    let before = screen.a().events.len();
    screen.click_nth("Add", 5);
    assert_eq!(screen.editor.place, Place::Event(before));
    screen.click("in a month");
    screen.click("by chance");
    screen.click("Add an effect");
    screen.click("Money");
    screen.click("Settlers");
    screen.click("Ask the player first");
    let event = &screen.a().events[before];
    assert_eq!(
        event.when,
        content::When::Chance {
            percent: 10,
            from: 3
        }
    );
    assert_eq!(event.effects, [content::Effect::Settlers { people: 20 }]);
    assert!(event.ask.as_ref().is_some_and(|a| a.refused.is_empty()));
    assert_eq!(screen.editor.blocking(), 0);
}

#[test]
fn a_home_gets_a_level_that_needs_a_service() {
    let mut screen = Screen::new(crate::empty());
    screen.click_nth("Add", 2);
    screen.editor.go(Place::Building(0));
    screen.settle();
    screen.click("1. Hut");
    screen.time += 1.0; // the level unfolds
    screen.settle();
    screen.click("Add a level after this");
    screen.click("2. New level");
    screen.time += 1.0;
    screen.settle();
    screen.click("Add need");
    screen.click("(missing)");
    screen.click_nth("new service", screen.all("new service").len() - 1);
    let home = screen.a().buildings[0].home.as_ref().unwrap();
    let service = screen.a().services[0].id.clone();
    assert_eq!(home.levels[1].needs, [Need::Service { service }]);
}

#[test]
fn deleting_leaves_an_explanation_and_undo_brings_it_back() {
    let mut screen = Screen::new(crate::starter());
    let before = screen.a().clone();
    let i = find(&before.goods, "food").expect("food");
    screen.editor.go(Place::Good(i));
    screen.settle();
    screen.click("Delete");
    assert_eq!(screen.a().goods.len(), before.goods.len() - 1);
    assert!(screen.editor.blocking() > 0);
    screen.click("Undo");
    assert_eq!(*screen.a(), before);
}

#[test]
fn a_painted_road_is_one_piece_and_one_undo() {
    let mut screen = Screen::new(crate::empty());
    screen.click("Map");
    screen.click("Road");
    let before = screen.a().clone();
    let roads =
        |a: &Adventure| -> usize { a.map.roads.iter().map(|r| r.matches('#').count()).sum() };
    // The middle of the map is the middle of the free space.
    let from = Pos2::new(805.0, 1200.0);
    screen.press(from, true);
    screen.frame(
        vec![Event::PointerMoved(from + vec2(0.0, 100.0))],
        Modifiers::NONE,
    );
    screen.frame(
        vec![Event::PointerMoved(from + vec2(150.0, 100.0))],
        Modifiers::NONE,
    );
    screen.press(from + vec2(150.0, 100.0), false);
    let painted = roads(screen.a()) - roads(&before);
    assert!(painted > 10, "{painted}");
    // Each new tile shares a side with another.
    let map = &screen.a().map;
    for y in 0..map.size() {
        for x in 0..map.size() {
            let beside = [(1, 0), (-1, 0), (0, 1), (0, -1)];
            let joined = beside.iter().any(|(dx, dy)| map.is_road(x + dx, y + dy));
            assert!(!map.is_road(x, y) || joined);
        }
    }
    screen.key(Key::Z, CTRL);
    assert_eq!(*screen.a(), before);
}

#[test]
fn unsaved_work_is_not_lost_without_asking() {
    let mut screen = Screen::new(crate::starter());
    screen.click_nth("Add", 0);
    let changed = screen.a().clone();
    assert!(screen.editor.unsaved());
    screen.editor.ask_to_quit();
    screen.settle();
    assert_eq!(screen.editor.want, None);
    screen.click("Keep editing");
    assert_eq!(*screen.a(), changed);

    screen.key(Key::S, CTRL);
    assert_eq!(screen.editor.want.take(), Some(Want::Save));
    screen.editor.saved(changed);
    screen.settle();
    screen.editor.ask_to_quit();
    assert_eq!(screen.editor.want, Some(Want::Quit));
}

/// A see-through image with a frame in this colour.
fn image(red: u8) -> Vec<u8> {
    let image = image::RgbaImage::from_fn(40, 30, |x, y| {
        let edge = x == 0 || y == 0 || x == 39 || y == 29;
        image::Rgba([red, 0, 0, if edge { 255 } else { 0 }])
    });
    let mut png = std::io::Cursor::new(Vec::new());
    image.write_to(&mut png, image::ImageFormat::Png).unwrap();
    png.into_inner()
}

#[test]
fn a_story_picture_is_whole_and_shown_only_by_the_story() {
    let mut screen = Screen::new(crate::empty());
    screen.click("About");
    screen.click("Bring in story pictures");
    let slot = Slot::Story(None);
    assert_eq!(screen.editor.want.take(), Some(Want::Import(slot.clone())));
    let bring =
        |slot: &Slot, name: &str, bytes| crate::files::bring(slot, vec![(name.to_string(), bytes)]);
    let brought = bring(&slot, "Harbour.png", image(1));
    screen.editor.import(slot, brought);
    screen.settle();
    let made = screen.a().pictures[0].clone();
    assert!(made.story && screen.editor.notice.is_empty());
    screen.click("Choose image");
    let slot = Slot::Story(Some(made.id.clone()));
    assert_eq!(screen.editor.want.take(), Some(Want::Import(slot.clone())));
    let brought = bring(&slot, "Harbour.png", image(2));
    screen.editor.import(slot, brought);
    assert_ne!(screen.a().pictures[0].files, made.files);

    screen.editor.go(Place::Walker(0));
    screen.settle();
    screen.click("settler");
    assert!(!screen.a().pictures.is_empty() && screen.all("Harbour").len() == 1);
    screen.key(Key::Escape, Modifiers::NONE);
    screen.click("About");
    screen.pick("Shown with it", 0, "Harbour");
    assert_eq!(screen.a().picture, made.id);
    assert_eq!(screen.editor.problems, []);
}

#[test]
fn pages_of_a_scene_are_moved_removed_and_shown() {
    let mut screen = Screen::new(crate::starter());
    screen.editor.go(Place::Scene(0));
    screen.settle();
    let before = screen.a().scenes[0].clone();
    screen.click_nth("Down", 0);
    screen.click_nth("Remove", 0);
    let now = &screen.a().scenes[0].pages;
    assert_eq!(now.len(), before.pages.len() - 1);
    assert_eq!(now[..], [&before.pages[..1], &before.pages[2..]].concat());
    screen.click("Show it in the game");
    assert_eq!(screen.editor.want.take(), Some(Want::Show(before.id)));
}

#[test]
fn a_creators_own_picture_is_brought_in_used_and_saved() {
    let mut screen = Screen::new(crate::empty());
    let before = screen.a().clone();
    screen.click_nth("Add", 9);
    assert_eq!(screen.editor.want.take(), Some(Want::Import(Slot::New)));
    let bring = |name: &str, bytes: &[u8]| (name.to_string(), picture::prepare(bytes));
    let brought = vec![bring("Temple.png", &image(1)), bring("notes.txt", b"hello")];
    screen.editor.import(Slot::New, brought);
    screen.settle();
    assert_eq!(screen.editor.place, Place::Picture(0));
    assert_eq!(screen.editor.notice, "notes.txt: this is not a PNG image.");
    assert_eq!(screen.a().pictures[0].id, "own-temple");
    assert!(screen.sees("Temple: nothing uses this picture."));

    // Another image for one of its sides.
    screen.click("A different image for each side");
    assert_eq!(screen.a().pictures[0].files.len(), 4);
    screen.click_nth("Choose image", 2);
    let slot = Slot::Side("own-temple".into(), 2);
    assert_eq!(screen.editor.want.take(), Some(Want::Import(slot.clone())));
    screen
        .editor
        .import(slot, vec![bring("back.png", &image(2))]);
    screen.settle();
    let files = screen.a().pictures[0].files.clone();
    assert!(files[2] != files[0] && files[3] == files[0]);

    screen.editor.go(Place::Walker(0));
    screen.settle();
    screen.click("settler");
    screen.click_nth("Temple", 1);
    assert_eq!(screen.a().walkers[0].sprite, "own-temple");
    assert_eq!(screen.editor.problems, []);

    // What is saved opens again with its images.
    let bytes = screen.editor.package().write().unwrap();
    let opened = Editor::open(Package::read(&bytes).unwrap());
    assert_eq!(opened.adventure(), screen.a());
    assert_eq!(opened.package(), screen.editor.package());
    assert_eq!(package::images(opened.adventure()).count(), 4);

    // A copy has an id of its own, and a deleted one is missed.
    screen.editor.go(Place::Picture(0));
    screen.settle();
    screen.click("Duplicate");
    assert_eq!(screen.a().pictures[1].id, "own-temple-2");
    screen.editor.go(Place::Picture(0));
    screen.settle();
    screen.click("Delete");
    screen.editor.go(Place::Walker(0));
    screen.settle();
    assert!(screen.sees("(missing)"));
    assert_eq!(screen.editor.blocking(), 0);

    while screen.editor.document.can_undo() {
        screen.click("Undo");
    }
    assert_eq!(*screen.a(), before);
    assert_eq!(screen.editor.package().files.len(), 0);
}

#[test]
fn a_second_chapter_brings_a_building_and_an_event() {
    let mut screen = Screen::new(crate::starter());
    screen.click_nth("Add", 6);
    assert_eq!(screen.editor.place, Place::Chapter(0));
    screen.click_nth("Theatre", 1);
    screen.click("Add an effect");
    screen.click("Add a goal");
    screen.click("Add a hint");
    screen.click("Time limit");
    let chapter = &screen.a().chapters[0];
    assert_eq!(chapter.buildings, ["theatre"]);
    assert_eq!(chapter.effects.len(), 1);
    assert_eq!(chapter.goals, [content::Goal::People { count: 100 }]);
    assert_eq!((chapter.hints.len(), chapter.months), (1, Some(24)));

    screen.click_nth("Add", 5);
    screen.click("the whole game");
    screen.click_nth("New chapter", 1);
    let event = screen.a().events.last().unwrap();
    assert_eq!(event.chapter.as_deref(), Some("new-chapter"));
    assert_eq!(screen.editor.blocking(), 0);
}

#[test]
fn salt_kings_island_maps_swap_and_undo_in_studio() {
    let a = Adventure::read(include_str!("../../../adventures/salt-kings.json")).unwrap();
    let mut screen = Screen::new(a.clone());
    screen.editor.go(Place::Chapter(2));
    screen.settle();
    assert_eq!(screen.editor.blocking(), 0);
    screen.click("Swap with town map");
    assert_eq!(screen.a().map, a.chapters[2].colonies[0].map);
    screen.click("Undo");
    assert_eq!(screen.a(), &a);
    screen.click("Add island from current map");
    assert_eq!(screen.a().chapters[2].colonies.len(), 3);
    screen.click("Undo");
    assert_eq!(screen.a(), &a);
}

#[path = "hands.rs"]
mod hands;
#[path = "remake.rs"]
mod remake;
#[test]
fn a_creators_own_walker_is_brought_in_with_its_steps() {
    let mut screen = Screen::new(crate::empty());
    let one = |red| vec![("a.png".to_string(), image(red))];
    screen.editor.import(Slot::New, bring(&Slot::New, one(1)));
    screen.settle();
    let still = screen.a().pictures[0].files[0].clone();
    screen.click("Several steps, for a figure that walks");
    screen.click("A different image for each side");
    assert_eq!(screen.a().pictures[0].files, vec![still.clone(); 32]);

    // One image for everything: the test image cannot be cut into 8 by 4.
    screen.click("Choose one image with all steps");
    let slot = Slot::Steps {
        id: "own-a".into(),
        side: 0,
        sides: 4,
        steps: 8,
    };
    assert_eq!(screen.editor.want.take(), Some(Want::Import(slot.clone())));
    screen.editor.import(slot.clone(), bring(&slot, one(1)));
    assert!(screen.editor.notice.contains("4 sides"));
    let sheet = image::RgbaImage::from_fn(80, 80, |x, y| {
        let seen = (2..8).contains(&(x % 10)) && y % 20 > 3 && (x + y) % 9 > 0;
        image::Rgba([
            (x / 10 + y / 20 * 8) as u8,
            0,
            0,
            if seen { 255 } else { 0 },
        ])
    });
    let mut png = std::io::Cursor::new(Vec::new());
    sheet.write_to(&mut png, image::ImageFormat::Png).unwrap();
    let whole = vec![("walk.png".to_string(), png.into_inner())];
    screen.editor.import(slot.clone(), bring(&slot, whole));
    screen.settle();
    assert_eq!(screen.editor.notice, "");
    let mut files = screen.a().pictures[0].files.clone();
    let third = files[16..24].to_vec();
    files.sort();
    files.dedup();
    assert_eq!((files.len(), files.contains(&still)), (32, false));

    // One side from an image for each step, the tenth after the ninth.
    screen.click_nth("Choose steps", 2);
    let slot = screen.editor.want.take();
    let Some(Want::Import(slot @ Slot::Steps { side: 2, .. })) = slot else {
        panic!("{slot:?}");
    };
    let names = ["3", "4", "5", "6", "7", "8", "10", "9"];
    let images = names.map(|n| (format!("{n}.png"), image(n.parse().unwrap())));
    screen
        .editor
        .import(slot.clone(), bring(&slot, images.into()));
    screen.settle();
    let files = screen.a().pictures[0].files.clone();
    assert!(files[16..24].iter().all(|f| !third.contains(f)));
    let tenth = picture::prepare_steps(&vec![image(10); 8], 8, 1).unwrap();
    assert_eq!(files[23], tenth[0].file);

    // Steps chosen for a picture that has fewer by now go nowhere.
    screen.click("Several steps, for a figure that walks");
    assert_eq!(screen.a().pictures[0].files.len(), 4);
    let late = vec![("late.png".to_string(), image(9)); 8];
    screen.editor.import(slot.clone(), bring(&slot, late));
    assert!(screen.editor.notice.contains("gone"));
    assert_eq!(screen.a().pictures[0].files.len(), 4);
}

#[test]
fn sounds_are_brought_in_replaced_and_borrowed_from_the_game() {
    let mut screen = Screen::new(crate::empty());
    let mut own = app::sound::shipped().values();
    let mut ready = || package::sound::prepare(own.next().unwrap().to_vec());
    let (gulls, waves) = (ready(), ready());
    let (first, second) = (gulls.clone().unwrap().0, waves.clone().unwrap().0);
    let brought = vec![
        ("gulls.ogg".into(), gulls),
        ("notes.ogg".into(), package::sound::prepare(b"no".to_vec())),
    ];
    screen.editor.sound(None, brought);
    screen.settle();
    assert_eq!(screen.a().sounds.len(), 1);
    assert_eq!(screen.a().sounds[0].name, "gulls");
    assert_eq!(screen.a().sounds[0].file, first);
    assert!(screen.editor.notice.starts_with("notes.ogg: "));
    assert!(screen.sees("gulls: nothing plays this sound."));

    screen.click("Listen");
    assert_eq!(screen.editor.want.take(), Some(Want::Listen(first)));
    screen.click("Another recording");
    let id = screen.a().sounds[0].id.clone();
    assert_eq!(
        screen.editor.want.take(),
        Some(Want::Sound(Some(id.clone())))
    );
    screen
        .editor
        .sound(Some(&id), vec![("waves.ogg".into(), waves)]);
    assert_eq!(screen.a().sounds[0].file, second);
    // Its name is the creator's.
    assert_eq!(screen.a().sounds[0].name, "gulls");

    screen.settle();
    screen.click("Music and moments");
    screen.pick("Something is built", 0, "gulls");
    assert_eq!(screen.a().cues.len(), 1);
    screen.pick("Something is built", 0, "nothing");
    assert_eq!(screen.a().cues, []);

    screen.click("Use the game's own");
    screen.click("All of them");
    let there = |s: &content::Sound| screen.a().sounds.iter().any(|o| o.file == s.file);
    assert!(app::sound::own().iter().all(there));
    let package = screen.editor.package();
    assert!(package.write().is_ok());
}

#[test]
fn sprite_preview_controls_do_not_edit_the_game() {
    let game = Adventure::read(include_str!("../../../adventures/black-sails.json")).unwrap();
    let mut screen = Screen::new(game.clone());
    screen
        .editor
        .go(Place::Walker(find(&game.walkers, "hoplite").unwrap()));
    screen.settle();
    screen.click("Pause");
    screen.click("Up left");
    let first = (0..4)
        .find(|i| screen.sees(&format!("{} / 4", i + 1)))
        .unwrap();
    for step in 1..=4 {
        screen.click("Next frame");
        assert!(screen.sees(&format!("{} / 4", (first + step) % 4 + 1)));
    }
    screen.click("Previous frame");
    assert!(screen.sees(&format!("{} / 4", (first + 3) % 4 + 1)));
    screen.click("Play");
    assert!(screen.sees("Pause"));
    screen
        .editor
        .go(Place::Building(find(&game.buildings, "gate").unwrap()));
    screen.settle();
    screen.click("Back");
    assert!(screen.sees("Street scale"));
    assert_eq!(*screen.a(), game);
    assert!(!screen.editor.document.can_undo() && !screen.editor.unsaved());
    screen.click("Import picture");
    assert_eq!(screen.editor.want.take(), Some(Want::Import(Slot::New)));
    screen.click("Import sound");
    assert_eq!(screen.editor.want.take(), Some(Want::Sound(None)));
    screen.click("Playtest");
    assert_eq!(screen.editor.want.take(), Some(Want::Play));
}
