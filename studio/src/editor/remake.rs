//! Makes whole adventures that come with the game from the empty one, in the
//! Studio's own window, with nothing but the pointer and the keyboard. Were a
//! part of the game out of a creator's reach, this could not end with the same
//! adventure.

use super::*;
use content::{Colour, Effect, Event as Happening, Goal, Level, Look, Map, Shape as Form, When};

/// Finds what an entry of the original is called in the adventure being made:
/// the Studio gives every new entry an id of its own.
struct Same(Adventure);

impl Same {
    fn good(&self, id: &str) -> usize {
        find(&self.0.goods, id).unwrap()
    }

    fn building(&self, made: &Adventure, id: &str) -> String {
        made.buildings[find(&self.0.buildings, id).unwrap()]
            .id
            .clone()
    }

    fn goal(&self, made: &Adventure, goal: &Goal) -> Goal {
        let mut goal = goal.clone();
        match &mut goal {
            Goal::Homes { building, .. } | Goal::Buildings { building, .. } => {
                *building = self.building(made, building);
            }
            Goal::Stored { good, .. } => *good = made.goods[self.good(good)].id.clone(),
            Goal::People { .. } | Goal::Money { .. } => {}
        }
        goal
    }

    fn goods(&self, ids: &[String]) -> Vec<String> {
        let name = |id: &String| self.0.goods[self.good(id)].name.clone();
        ids.iter().map(name).collect()
    }

    fn services(&self, ids: &[String]) -> Vec<String> {
        let name = |id: &String| {
            self.0.services[find(&self.0.services, id).unwrap()]
                .name
                .clone()
        };
        ids.iter().map(name).collect()
    }

    fn buildings(&self, ids: &[String]) -> Vec<String> {
        let name = |id: &String| {
            self.0.buildings[find(&self.0.buildings, id).unwrap()]
                .name
                .clone()
        };
        ids.iter().map(name).collect()
    }

    fn walker(&self, id: &str) -> &str {
        &self.0.walkers[find(&self.0.walkers, id).unwrap()].name
    }
}

/// The lists on the left, in their order there.
#[derive(Clone, Copy)]
enum List {
    Terrain,
    Goods,
    Services,
    Walkers,
    Buildings,
    Events,
}

impl Screen {
    fn new_entry(&mut self, list: List) {
        self.click_nth("Add", list as usize);
    }

    /// The last of these words in the form.
    fn last(&self, word: &str) -> usize {
        let all = self.all(word);
        all.iter().filter(|p| p.x > self.list()).count() - 1
    }

    /// Every word in this row of the form, from left to right.
    fn row(&self, y: f32) -> Vec<(String, Pos2)> {
        fn look(shape: &Shape, found: &mut Vec<(String, Pos2)>) {
            match shape {
                Shape::Text(t) => {
                    let at = t.visual_bounding_rect().center();
                    found.push((t.galley.text().to_string(), at));
                }
                Shape::Vec(shapes) => shapes.iter().for_each(|s| look(s, found)),
                _ => {}
            }
        }
        let mut found = Vec::new();
        self.shapes.iter().for_each(|s| look(s, &mut found));
        found.retain(|(_, p)| p.x > self.list() && (p.y - y).abs() < 10.0);
        found.sort_by(|a, b| a.1.x.total_cmp(&b.1.x));
        found
    }

    /// Opens the box after the nth of these words and picks an entry.
    fn pick(&mut self, label: &str, n: usize, entry: &str) {
        let from = self.beside(label, n, 0.0, 0.0);
        let row = self.row(from.y);
        let (now, at) = row
            .iter()
            .find(|(_, p)| p.x > from.x)
            .expect("a box to open");
        if now != entry {
            self.click_at(*at);
            self.click_last(entry);
        }
    }

    /// Ticks what should be ticked after this word, and nothing else.
    fn tick(&mut self, label: &str, now: &[String], wanted: &[String]) {
        let changed = now.iter().filter(|n| !wanted.contains(n));
        for name in changed.chain(wanted.iter().filter(|n| !now.contains(n))) {
            let from = self.beside(label, self.last(label), 0.0, 0.0);
            let row = self.row(from.y);
            let at = row.iter().find(|(text, p)| text == name && p.x > from.x);
            self.click_at(at.unwrap_or_else(|| panic!("no {name:?} to tick")).1);
        }
    }

    /// Writes the nth number in this row.
    fn number_in(&mut self, y: f32, n: usize, value: i32) {
        let row = self.row(y);
        let mut numbers = row.iter().filter(|(t, _)| t.parse::<i32>().is_ok());
        self.click_at(numbers.nth(n).expect("a number").1);
        self.write(&value.to_string());
        self.key(Key::Enter, Modifiers::NONE);
        self.settle();
    }

    fn label(&self, word: &str) -> f32 {
        self.beside(word, self.last(word), 0.0, 0.0).y
    }

    /// Opens a colour and writes its red, green and blue.
    fn colour(&mut self, label: &str, now: Colour, wanted: Colour) {
        fn look(shape: &Shape, fill: egui::Color32, found: &mut Vec<Pos2>) {
            match shape {
                Shape::Rect(r) if r.fill == fill => found.push(r.rect.center()),
                Shape::Vec(shapes) => shapes.iter().for_each(|s| look(s, fill, found)),
                _ => {}
            }
        }
        if now == wanted {
            return;
        }
        let from = self.beside(label, self.last(label), 0.0, 0.0);
        let [r, g, b] = now;
        let mut found = Vec::new();
        let fill = egui::Color32::from_rgb(r, g, b);
        self.shapes.iter().for_each(|s| look(s, fill, &mut found));
        found.retain(|p| p.x > from.x && (p.y - from.y).abs() < 10.0);
        self.click_at(found[0]);
        for (part, wanted) in ["R ", "G ", "B "].into_iter().zip(wanted) {
            // The letter and its number are one box.
            let letter = self.beside(part, 0, 0.0, 0.0);
            let row = self.row(letter.y);
            let number = row.iter().find(|(_, p)| p.x > letter.x).unwrap().1;
            self.click_at(number);
            self.write(&wanted.to_string());
            self.key(Key::Enter, Modifiers::NONE);
            self.settle();
        }
        self.key(Key::Escape, Modifiers::NONE);
        self.settle();
        assert!(!self.sees("R "), "still choosing");
    }

    fn set(&mut self, label: &str, now: i32, wanted: i32) {
        if now != wanted {
            self.number(label, self.last(label), wanted);
        }
    }

    fn look(&mut self, now: &Look, wanted: &Look) {
        if now.shape != wanted.shape {
            self.click(match wanted.shape {
                Form::Block => "block",
                Form::Courtyard => "courtyard",
                Form::Field => "field",
            });
        }
        let (walls, roof) = match wanted.shape {
            Form::Field => ("Crops", "Soil"),
            _ => ("Walls", "Roof"),
        };
        self.colour(walls, now.walls, wanted.walls);
        self.colour(roof, now.roof, wanted.roof);
        self.set("Height", now.height, wanted.height);
        if now.sprite != wanted.sprite {
            self.pick("Picture", 0, &wanted.sprite);
        }
    }
}

fn general(screen: &mut Screen, same: &Same) {
    let wanted = &same.0;
    screen.click("About");
    screen.fill("Name", &wanted.name);
    screen.fill("Description", &wanted.description);
}

/// These choose from the services, so they come after them.
fn rules(screen: &mut Screen, same: &Same) {
    let wanted = &same.0.rules;
    screen.click("Rules");
    screen.set("Starting money", screen.a().rules.money, wanted.money);
    screen.number("Wages", 0, wanted.wages);
    let service = wanted.tax_service.clone().unwrap();
    screen.pick("Homes pay tax", 0, &same.services(&[service])[0]);
    screen.pick("Roads look like", 0, &wanted.road_sprite);
    screen.pick("Steep hillsides look like", 0, &wanted.cliff_sprite);
}

fn small_parts(screen: &mut Screen, same: &Same) {
    for (i, t) in same.0.terrain.iter().enumerate() {
        match i {
            0 => screen.click("grass"),
            _ => screen.new_entry(List::Terrain),
        }
        let now = screen.a().terrain[i].clone();
        if now.name != t.name {
            screen.fill("Name", &t.name);
        }
        screen.colour("Colour", now.colour, t.colour);
        if now.buildable != t.buildable {
            screen.click("roads and buildings may stand here");
        }
        screen.pick("Picture", 0, &t.sprite);
    }
    for g in &same.0.goods {
        screen.new_entry(List::Goods);
        screen.fill("Name", &g.name);
        screen.number("Used up", 0, g.monthly_use);
    }
    for s in &same.0.services {
        screen.new_entry(List::Services);
        screen.fill("Name", &s.name);
        screen.number("One visit lasts", 0, s.days);
    }
    // The settler is there from the beginning.
    for w in &same.0.walkers[1..] {
        screen.new_entry(List::Walkers);
        screen.fill("Name", &w.name);
        screen.colour("Colour", [230, 220, 190], w.colour);
        screen.pick("Picture", 0, &w.sprite);
    }
}

fn building(screen: &mut Screen, same: &Same, i: usize) {
    let b = &same.0.buildings[i];
    match i {
        0 => screen.click("House"),
        _ => screen.new_entry(List::Buildings),
    }
    let now = screen.a().buildings[i].clone();
    if now.name != b.name {
        screen.fill("Name", &b.name);
    }
    screen.fill("Description", &b.description);
    if now.category != b.category {
        screen.fill("Category", &b.category);
    }
    screen.set("Size", now.size, b.size);
    screen.set("Cost", now.cost, b.cost);
    screen.set("Jobs", now.jobs, b.jobs);
    screen.set("Road", now.road_reach, b.road_reach);
    if let Some(appeal) = b.appeal {
        screen.appeal(appeal.amount, appeal.reach);
    }
    if let Some(home) = &b.home {
        if now.home.is_none() {
            screen.click("People live here");
        }
        if let Some(share) = home.workers_per_100 {
            let own = "Not as many work as in other homes";
            screen.click(own);
            screen.number(own, 0, share);
        }
        for level in 0..home.levels.len() {
            home_level(screen, same, i, level);
        }
        return;
    }
    screen.look(&now.look, &b.look);

    let first = vec![same.0.goods[0].name.clone()];
    if let Some(m) = &b.makes {
        screen.click("It makes something");
        screen.pick("Makes", 0, &same.0.goods[same.good(&m.good)].name);
        screen.number("Amount", 0, m.amount);
        screen.number("A batch takes", 0, m.days);
        if let Some(terrain) = &m.terrain {
            let terrain = find(&same.0.terrain, terrain).unwrap();
            screen.pick("Stands on", 0, &same.0.terrain[terrain].name);
        }
        for used in &m.uses {
            let row = screen.label("Add ingredient");
            screen.click("Add ingredient");
            screen.number_in(row, 0, used.amount);
            let now = screen.a().buildings[i].makes.as_ref().unwrap();
            let now = &now.uses.last().unwrap().good;
            let now = screen.a().goods[find(&screen.a().goods, now).unwrap()]
                .name
                .clone();
            let good = &same.0.goods[same.good(&used.good)].name;
            screen.choose(&now, screen.in_row(row, &now), good);
        }
        screen.number("Keeps", 0, m.batches_kept);
        screen.pick("Carried by", 0, same.walker(&m.walker));
        screen.number("Carries", 0, m.load);
    }
    if let Some(s) = &b.stores {
        screen.click("It stores what carts bring");
        screen.tick("Goods", &first, &same.goods(&s.goods));
        screen.number("Room", 0, s.room);
    }
    if let Some(f) = &b.fetches {
        screen.click("It fetches from stores");
        screen.tick("Goods", &first, &same.goods(&f.goods));
        screen.number("Room", 0, f.room);
        screen.pick("Who goes", 0, same.walker(&f.walker));
        screen.number("Carries", 0, f.load);
    }
    if let Some(r) = &b.round {
        screen.click("It sends someone past homes");
        screen.pick("Who goes", screen.last("Who goes"), same.walker(&r.walker));
        screen.number("Walks", 0, r.tiles);
        screen.number("Rests", 0, r.rest_days);
        screen.tick("Brings services", &[], &same.services(&r.services));
        screen.tick("Hands out goods", &[], &same.goods(&r.goods));
        if !r.goods.is_empty() {
            screen.number("Carries", screen.last("Carries"), r.load);
        }
    }
}

fn home_level(screen: &mut Screen, same: &Same, house: usize, i: usize) {
    let level = |screen: &Screen| -> Level {
        let home = screen.a().buildings[house].home.as_ref().unwrap();
        home.levels[i].clone()
    };
    let wanted = &same.0.buildings[house].home.as_ref().unwrap().levels;
    if i > 0 {
        screen.click("Add a level after this");
        // Only one is open at a time, so that every word is there once.
        screen.click(&format!("{i}. {}", wanted[i - 1].name));
    }
    let now = level(screen);
    screen.click(&format!("{}. {}", i + 1, now.name));
    let wanted = &wanted[i];
    if now.name != wanted.name {
        let name = screen.beside("Name", 1, 100.0, 0.0);
        screen.click_at(name);
        screen.write(&wanted.name);
    }
    screen.set("Room", now.room, wanted.room);
    screen.set("Tax", now.tax, wanted.tax);
    for need in &wanted.needs {
        let row = screen.label("Add need");
        screen.click("Add need");
        let first = &same.0.goods[0].name;
        let at = screen.in_row(row, first);
        match need {
            Need::Good { good, percent } => {
                let name = &same.0.goods[same.good(good)].name;
                if name != first {
                    screen.choose(first, at, name);
                }
                screen.number_in(row, 0, *percent);
            }
            Need::Service { service } => {
                let name = &same.services(std::slice::from_ref(service))[0];
                screen.choose(first, at, name);
            }
            Need::Appeal { amount } => {
                screen.choose(first, at, "appeal");
                screen.number_in(row, 0, *amount);
            }
        }
    }
    screen.look(&now.look, &wanted.look);
}

fn event(screen: &mut Screen, same: &Same, wanted: &Happening) {
    screen.new_entry(List::Events);
    screen.fill("Name", &wanted.name);
    screen.fill("What it says", &wanted.text);
    let kind = match &wanted.when {
        When::Month { .. } => "in a month",
        When::Reached { .. } => "once this is reached",
        When::Poor { .. } => "once there is less money than",
        When::Chance { .. } => "by chance",
    };
    screen.pick("Happens", 0, kind);
    let row = screen.label("Happens");
    match &wanted.when {
        When::Month { month, every } => {
            screen.number_in(row, 0, *month);
            if let Some(every) = every {
                screen.click("and again every");
                screen.number_in(row, 1, *every);
            }
        }
        When::Reached { goal } => {
            let goal = same.goal(screen.a(), goal);
            screen.set_goal(row, "People", goal);
        }
        When::Poor { below } => screen.number_in(row, 0, *below),
        When::Chance { percent, from } => {
            screen.number_in(row, 0, *percent);
            screen.number_in(row, 1, *from);
        }
    }
    for effect in &wanted.effects {
        let row = screen.label("Add an effect");
        screen.click("Add an effect");
        let mut kind = |kind: &str| screen.choose("Money", screen.in_row(row, "Money"), kind);
        match effect {
            Effect::Money { amount } => screen.number_in(row, 0, *amount),
            Effect::Goods { good, amount } => {
                kind("Goods");
                screen.number_in(row, 0, *amount);
                let first = &same.0.goods[0].name;
                let at = screen.in_row(row, first);
                screen.choose(first, at, &same.0.goods[same.good(good)].name);
            }
            Effect::Output {
                buildings,
                percent,
                months,
            } => {
                kind("Speed of making goods");
                screen.number_in(row, 0, *percent);
                screen.number_in(row, 1, *months);
                screen.tick("Of", &[], &same.buildings(buildings));
            }
            Effect::Price {
                buildings,
                percent,
                months,
            } => {
                kind("Price of buildings");
                screen.number_in(row, 0, *percent);
                screen.number_in(row, 1, *months);
                screen.tick("Of", &[], &same.buildings(buildings));
            }
            Effect::Settlers { people } => {
                kind("Settlers");
                screen.number_in(row, 0, *people);
            }
        }
    }
    if let Some(ask) = &wanted.ask {
        screen.click("Ask the player first");
        screen.number("Time to answer", 0, ask.days);
        assert_eq!(ask.refused, []);
    }
}

/// Paints every run of tiles that is not yet what it should be.
fn map(screen: &mut Screen, same: &Same) {
    let wanted = &same.0.map;
    let size = wanted.size();
    assert!(wanted.is_flat());
    screen.click("Map");
    screen.number("Size", 0, size);
    screen.click("Resize");
    let mut paint = |tool: &str, wrong: &dyn Fn(&Map, i32, i32) -> bool| {
        screen.tool(tool);
        for y in 0..size {
            let mut x = 0;
            while x < size {
                let end = (x..size).find(|&x| !wrong(&screen.a().map, x, y));
                let end = end.unwrap_or(size);
                if end > x {
                    screen.stroke(&[(x, y), (end - 1, y)]);
                }
                x = end + 1;
            }
        }
    };
    for (i, terrain) in same.0.terrain.iter().enumerate() {
        paint(&terrain.name, &|now, x, y| {
            let symbol = wanted.ground(x, y) == Some(terrain.symbol);
            symbol && now.ground(x, y) != Some(symbol_of(i))
        });
    }
    paint("Remove road", &|now, x, y| {
        now.is_road(x, y) && !wanted.is_road(x, y)
    });
    paint("Road", &|now, x, y| {
        !now.is_road(x, y) && wanted.is_road(x, y)
    });
    screen.tool("Entrance");
    screen.stroke(&[wanted.entrance]);
}

/// The Studio's symbols for terrain, in the order in which it was added.
fn symbol_of(terrain: usize) -> char {
    ['.', 'a', 'b', 'c', 'd'][terrain]
}

/// The same adventure with the original's own ids and symbols.
fn renamed(made: &Adventure, original: &Adventure) -> Adventure {
    fn pairs<T: content::Named>(a: &[T], b: &[T]) -> Vec<(String, String)> {
        assert_eq!(a.len(), b.len());
        let both = a.iter().zip(b);
        both.map(|(a, b)| (a.id().to_string(), b.id().to_string()))
            .collect()
    }
    let (a, b) = (made, original);
    let names = [
        pairs(&a.terrain, &b.terrain),
        pairs(&a.goods, &b.goods),
        pairs(&a.services, &b.services),
        pairs(&a.walkers, &b.walkers),
        pairs(&a.buildings, &b.buildings),
        pairs(&a.events, &b.events),
    ]
    .concat();
    let mut text = made.write();
    for (from, to) in names.iter().filter(|(from, to)| from != to) {
        // Only new entries, and no name of anything looks like their ids.
        assert!(from.starts_with("new-"), "{from}");
        text = text.replace(&format!("\"{from}\""), &format!("\"{to}\""));
    }
    let mut made: Adventure = Adventure::read(&text).unwrap();
    let symbols: Vec<char> = made.terrain.iter().map(|t| t.symbol).collect();
    for row in &mut made.map.ground {
        let kind = |c| symbols.iter().position(|s| *s == c).unwrap();
        *row = row
            .chars()
            .map(|c| original.terrain[kind(c)].symbol)
            .collect();
    }
    for (made, wanted) in made.terrain.iter_mut().zip(&original.terrain) {
        made.symbol = wanted.symbol;
    }
    for (made, wanted) in made.buildings.iter_mut().zip(&original.buildings) {
        // A home looks like its levels. What it would look like without any is
        // neither shown nor used.
        if made.home.is_some() {
            made.look = wanted.look.clone();
        }
    }
    made
}

#[test]
fn all_of_first_city_can_be_made_in_the_window() {
    remake(crate::starter());
}

#[test]
fn all_of_the_vine_road_can_be_made_in_the_window() {
    let file = include_str!("../../../adventures/vine-road.json");
    remake(Adventure::read(file).unwrap());
}

fn remake(original: Adventure) {
    let same = Same(original);
    let mut screen = Screen::new(crate::empty());
    general(&mut screen, &same);
    small_parts(&mut screen, &same);
    rules(&mut screen, &same);
    for i in 0..same.0.buildings.len() {
        building(&mut screen, &same, i);
    }
    screen.click("Goals");
    for goal in &same.0.goals {
        screen.add_goal(same.goal(screen.a(), goal));
    }
    screen.click("Hints");
    for hint in &same.0.hints {
        screen.hint(&hint.text, same.goal(screen.a(), &hint.until));
    }
    for wanted in &same.0.events {
        event(&mut screen, &same, wanted);
    }
    map(&mut screen, &same);

    let made = renamed(screen.a(), &same.0);
    assert_eq!(made.rules, same.0.rules);
    assert_eq!(made.terrain, same.0.terrain);
    assert_eq!(made.goods, same.0.goods);
    assert_eq!(made.services, same.0.services);
    assert_eq!(made.walkers, same.0.walkers);
    for (made, wanted) in made.buildings.iter().zip(&same.0.buildings) {
        assert_eq!(made, wanted);
    }
    assert_eq!(made.goals, same.0.goals);
    assert_eq!(made.hints, same.0.hints);
    assert_eq!(made.events, same.0.events);
    assert_eq!(made.map, same.0.map);
    assert_eq!(made, same.0);
    assert_eq!(screen.a().problems().len(), same.0.problems().len());
}
