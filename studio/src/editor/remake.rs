//! Makes whole adventures that come with the game from the empty one, in the
//! Studio's own window, with nothing but the pointer and the keyboard. Were a
//! part of the game out of a creator's reach, this could not end with the same
//! adventure.

use super::*;
use content::{
    Colour, Effect, Event as Happening, Feeling, Fits, Goal, Level, Look, Map, Peril,
    Shape as Form, When,
};

/// Finds what an entry of the original is called in the adventure being made:
/// the Studio gives every new entry an id of its own.
struct Same(Adventure);

/// What the entry with this id is called in the other list.
fn twin<T: content::Named>(from: &[T], to: &[T], id: &str) -> String {
    to[find(from, id).unwrap()].id().to_string()
}

fn name<'a, T: content::Named>(list: &'a [T], id: &str) -> &'a str {
    list[find(list, id).unwrap()].name()
}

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
            Goal::Residents { building, .. }
            | Goal::Homes { building, .. }
            | Goal::Working { building, .. }
            | Goal::Buildings { building, .. } => {
                *building = self.building(made, building);
            }
            Goal::Exported { good, .. }
            | Goal::Produced { good, .. }
            | Goal::Stored { good, .. } => *good = made.goods[self.good(good)].id.clone(),
            Goal::People { .. } | Goal::Money { .. } => {}
            Goal::Favour { god, .. } => *god = twin(&self.0.gods, &made.gods, god),
            Goal::Hero { hero } => *hero = twin(&self.0.heroes, &made.heroes, hero),
            Goal::Beaten { monster, .. } => {
                *monster = twin(&self.0.monsters, &made.monsters, monster);
            }
            Goal::Soldiers { troop, .. } => *troop = twin(&self.0.troops, &made.troops, troop),
            Goal::Repelled { invasion, .. } => {
                *invasion = twin(&self.0.invasions, &made.invasions, invasion);
            }
            Goal::Served { service, .. } => {
                *service = twin(&self.0.services, &made.services, service)
            }
            Goal::Shipments { city, .. }
            | Goal::TradeSurplus { city, .. }
            | Goal::Joined { city }
            | Goal::Ruled { city } => *city = twin(&self.0.cities, &made.cities, city),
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
pub(super) enum List {
    Terrain,
    Goods,
    Services,
    Walkers,
    Buildings,
    Events,
    Chapters,
    Scenes,
    Speakers,
    Sounds = 10,
    Gods,
    Heroes,
    Monsters,
    Cities,
    Hazards,
    Ruins,
    Difficulties,
    Troops,
    Invasions,
    Battlefields,
    Formations,
}

impl Screen {
    pub(super) fn new_entry(&mut self, list: List) {
        self.click_nth("Add", list as usize);
    }

    /// The last of these words in the form.
    pub(super) fn last(&self, word: &str) -> usize {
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
    pub(super) fn pick(&mut self, label: &str, n: usize, entry: &str) {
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
    pub(super) fn tick(&mut self, label: &str, now: &[String], wanted: &[String]) {
        let changed = now.iter().filter(|n| !wanted.contains(n));
        for name in changed.chain(wanted.iter().filter(|n| !now.contains(n))) {
            let from = self.beside(label, self.last(label), 0.0, 0.0);
            // They may go on in the rows below it.
            let all = self.all(name).into_iter();
            let mut all = all.filter(|p| p.x > from.x && p.y > from.y - 10.0);
            let at = all.next().unwrap_or_else(|| panic!("no {name:?} to tick"));
            self.click_at(at);
        }
    }

    /// Writes the nth number in this row.
    pub(super) fn number_in(&mut self, y: f32, n: usize, value: i32) {
        let row = self.row(y);
        let mut numbers = row.iter().filter(|(t, _)| t.parse::<i32>().is_ok());
        self.click_at(numbers.nth(n).expect("a number").1);
        self.write(&value.to_string());
        self.key(Key::Enter, Modifiers::NONE);
        self.settle();
    }

    /// Clicks this word in this row of the form.
    fn click_in(&mut self, y: f32, word: &str) {
        let n = self.in_row(y, word);
        self.click_at(self.beside(word, n, 0.0, 0.0));
    }

    pub(super) fn label(&self, word: &str) -> f32 {
        self.beside(word, self.last(word), 0.0, 0.0).y
    }

    /// Opens a colour and writes its red, green and blue.
    pub(super) fn colour(&mut self, label: &str, now: Colour, wanted: Colour) {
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

    /// Chooses a scene of the original, if it has one there.
    fn told_by(&mut self, label: &str, same: &Same, scene: &Option<String>) {
        if let Some(scene) = scene {
            self.pick(label, 0, name(&same.0.scenes, scene));
        }
    }

    pub(super) fn set(&mut self, label: &str, now: i32, wanted: i32) {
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
    screen.fill("Author", &wanted.author);
    screen.fill("Licence", &wanted.licence);
    screen.fill("Next adventure", &wanted.next);
}

/// Who speaks, every scene, and what the player sees before playing.
fn story(screen: &mut Screen, same: &Same) {
    let wanted = &same.0;
    // A page looks only at what is on the map.
    screen.click("Map");
    screen.number("Size", 0, wanted.map.size());
    screen.click("Resize");
    for s in &wanted.speakers {
        screen.new_entry(List::Speakers);
        screen.fill("Name", &s.name);
        screen.pick("Portrait", 0, &s.portrait);
    }
    for s in &wanted.scenes {
        screen.new_entry(List::Scenes);
        screen.fill("Name", &s.name);
        for (i, page) in s.pages.iter().enumerate() {
            if i > 0 {
                screen.click("Add a page");
            }
            if let Some(speaker) = &page.speaker {
                screen.pick("Said by", i, name(&wanted.speakers, speaker));
            }
            screen.click_at(screen.beside("Words", i, 150.0, 0.0));
            screen.write(&page.text);
            screen.voice(&page.voice);
            if !page.picture.is_empty() {
                screen.pick("Shows", i, &page.picture);
            }
            if let Some((x, y)) = page.look_at {
                let row = screen.beside("Looks at", i, 0.0, 0.0).y;
                screen.click_in(row, "a place in the town");
                screen.number_in(row, 0, x);
                screen.number_in(row, 1, y);
            }
        }
    }
    screen.click("About");
    if !wanted.picture.is_empty() {
        screen.pick("Shown with it", 0, &wanted.picture);
    }
    for (label, scene) in [
        ("Opens with", &wanted.opening),
        ("Ends with", &wanted.ending),
    ] {
        screen.told_by(label, same, scene);
    }
    if let Some(campaign) = &wanted.campaign {
        screen.click("Begins a campaign");
        screen.fill("Campaign", &campaign.name);
        screen.fill("About it", &campaign.text);
        if !campaign.civilization.is_empty() {
            screen.fill("Civilization", &campaign.civilization);
        }
        if !campaign.challenge.is_empty() {
            screen.fill("Difficulty label", &campaign.challenge);
        }
        if !campaign.chart.is_empty() {
            screen.pick("Route chart", 0, &campaign.chart);
        }
        screen.pick("Its first page shows", 0, &campaign.picture);
    }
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
        screen.colour("Colour", [214, 190, 150], g.colour);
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
        if w.speed == content::Speed::Fast {
            screen.pick("Speed", 0, "fast");
        }
        if !w.sprite.is_empty() {
            screen.pick("Picture", 0, &w.sprite);
        }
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
    if now.staffing != b.staffing {
        let name = |s| crate::forms::STAFFING.iter().find(|x| x.1 == s).unwrap().0;
        screen.tick("Gets workers", &[], &[name(b.staffing).to_string()]);
    }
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
    if let Some(s) = &b.site {
        screen.click("Goods are needed to build it");
        // The one that it begins with.
        screen.click_last("Remove");
        amounts(screen, same, "Add material", &s.goods);
        screen.pick("Brought by", 0, same.walker(&s.walker));
        screen.number("Construction", 0, s.days);
        screen.number("Crew", 0, s.crew);
        screen.number("Carries", screen.last("Carries"), s.load);
    }
    if b.trades {
        screen.click("Traders from other cities come here");
    }
}

/// The hazards, once there are buildings to be at risk of them.
fn hazards(screen: &mut Screen, same: &Same) {
    for h in &same.0.hazards {
        screen.new_entry(List::Hazards);
        screen.fill("Name", &h.name);
        screen.fill("Told as it strikes", &h.text);
        if let Some(service) = &h.service {
            screen.pick("Kept away by", 0, name(&same.0.services, service));
        }
        match h.kind {
            content::HazardKind::Fire => (),
            content::HazardKind::Collapse => screen.click("Collapses"),
            content::HazardKind::Illness => screen.click("Illness in homes"),
        }
        screen.set("Takes", 10, h.days);
        screen.set("Spreads", 0, h.spreads);
        screen.colour("Colour", [255, 120, 40], h.colour);
    }
    for (i, b) in same.0.buildings.iter().enumerate() {
        if b.risks.is_empty() {
            continue;
        }
        screen.editor.go(Place::Building(i));
        screen.settle();
        for (index, risk) in b.risks.iter().enumerate() {
            let row = screen.label("Add a risk");
            screen.click("Add a risk");
            screen.number_in(row, 0, risk.percent);
            if find(&same.0.hazards, &risk.hazard) != Some(index) {
                screen.pick("hazard", index, name(&same.0.hazards, &risk.hazard));
            }
        }
    }
}

/// Only once there is everything that they speak of.
fn sayings(screen: &mut Screen, same: &Same) {
    for (n, w) in same.0.walkers.iter().enumerate() {
        if w.sayings.is_empty() {
            continue;
        }
        screen.editor.go(Place::Walker(n));
        screen.settle();
        for (i, wanted) in w.sayings.iter().enumerate() {
            screen.click("Add a line");
            let row = format!("Line {}", i + 1);
            screen.click_at(screen.beside(&row, 0, 60.0, 24.0));
            screen.write(&wanted.text);
            screen.voice(&wanted.voice);
            let kind = match &wanted.when {
                None => continue,
                Some(Fits::Attack) => "when enemies come",
                Some(Fits::Monster) => "when a monster is about",
                Some(Fits::Struck) => "when a building is struck",
                Some(Fits::Shrinking) => "when homes will shrink",
                Some(Fits::Short { .. }) => "when goods run short",
                Some(Fits::Debt) => "when there is no money",
                Some(Fits::Displeased { .. }) => "when a god is displeased",
                Some(Fits::Unhappy { .. }) => "when people are unhappy",
                Some(Fits::Idle { .. }) => "when many have no work",
                Some(Fits::Unfilled { .. }) => "when workers are missing",
            };
            screen.pick(&row, 0, kind);
            match &wanted.when {
                Some(Fits::Short { good }) => {
                    screen.pick(kind, screen.last(kind), name(&same.0.goods, good));
                }
                Some(Fits::Displeased { god, below }) => {
                    screen.pick(kind, screen.last(kind), name(&same.0.gods, god));
                    screen.number(&row, 0, *below);
                }
                Some(Fits::Unhappy { below: n } | Fits::Idle { above: n })
                | Some(Fits::Unfilled { below: n }) => screen.number(&row, 0, *n),
                _ => {}
            }
        }
    }
}

fn mood(screen: &mut Screen, same: &Same) {
    let Some(mood) = &same.0.mood else { return };
    screen.editor.go(Place::Mood);
    screen.settle();
    screen.click("People have a mood");
    screen.number("Starts at", 0, mood.start);
    screen.number("Settlers need", 0, mood.settlers_from);
    for cause in &mood.causes {
        let row = screen.label("Add a cause");
        screen.click("Add a cause");
        screen.number_in(row, 0, cause.change);
        let (kind, number) = match cause.when {
            Feeling::Always => ("always", None),
            Feeling::Idle { above } => ("while many have no work", Some(above)),
            Feeling::Poor { below } => ("while there is little money", Some(below)),
            Feeling::Wanting { above } => ("while many homes go without", Some(above)),
            Feeling::Struck => ("when a hazard took a building", None),
        };
        if kind != "always" {
            screen.choose("always", screen.in_row(row, "always"), kind);
        }
        if let Some(number) = number {
            screen.number_in(row, 1, number);
        }
        screen.click_at(screen.beside("People say", screen.last("People say"), 150.0, 0.0));
        screen.write(&cause.text);
    }
}

fn ways_to_lose(screen: &mut Screen, same: &Same) {
    for r in &same.0.ruins {
        screen.new_entry(List::Ruins);
        screen.fill("Name", &r.name);
        screen.fill("Told once it is too late", &r.text);
        let (kind, below) = match r.when {
            Peril::Money { below } => ("with less money than", below),
            Peril::People { below } => ("with fewer people than", below),
            Peril::Mood { below } => ("with a mood below", below),
        };
        screen.pick("The town is lost", 0, kind);
        screen.number_in(screen.label("The town is lost"), 0, below);
        screen.number("After", 0, r.months);
        screen.told_by("Told by", same, &r.scene);
    }
}

fn difficulties(screen: &mut Screen, same: &Same) {
    for d in &same.0.difficulties {
        screen.new_entry(List::Difficulties);
        screen.fill("Name", &d.name);
        screen.fill("Description", &d.text);
        for (label, percent) in [
            ("Money", d.money),
            ("Prices", d.prices),
            ("Wages", d.wages),
            ("Tax", d.tax),
            ("Needs", d.needs),
            ("Harm", d.harm),
            ("Enemies", d.foes),
            ("Time", d.time),
        ] {
            screen.number(label, 0, percent);
        }
    }
}

fn forces(screen: &mut Screen, same: &Same, wanted: &[content::Force]) {
    let all = &same.0.troops;
    for (i, force) in wanted.iter().enumerate() {
        let row = screen.label("Add soldiers");
        screen.click("Add soldiers");
        screen.number_in(row, 0, force.count);
        // It begins with the first kind that is not there yet.
        let used = |t: &&content::Troop| wanted[..i].iter().all(|f| f.troop != t.id);
        let first = &all.iter().find(used).unwrap().name;
        let troop = name(all, &force.troop);
        if first != troop {
            screen.choose(first, screen.in_row(row, first), troop);
        }
    }
}

/// The nth list of effects in the form.
fn follows(screen: &mut Screen, same: &Same, n: usize, wanted: &[Effect]) {
    for effect in wanted {
        let button = screen.beside("Add an effect", n, 0.0, 0.0);
        screen.click_at(button);
        one_effect(screen, same, button.y, effect);
    }
}

/// Battles, and everything that only matters where there are some.
fn battles(screen: &mut Screen, same: &Same) {
    let Some(war) = &same.0.war else { return };
    let modes = [
        (content::Mode::Abstract, "out of sight"),
        (content::Mode::City, "on the map of the town"),
        (content::Mode::Field, "on a battlefield"),
    ];
    let called = |mode| modes.iter().find(|m| m.0 == mode).unwrap().1;
    screen.editor.go(Place::War);
    screen.settle();
    screen.click("There are battles");
    screen.click(called(war.mode));
    screen.number("A building bears", 0, war.toughness);
    screen.number("An army gives up once", 0, war.rout);
    screen.number("Meanwhile", 0, war.field.town);
    screen.number("High ground does", 0, war.field.height);
    screen.number("Attackers for", 0, war.field.capture);
    fields(screen, same);
    for t in &same.0.troops {
        screen.new_entry(List::Troops);
        screen.fill("Name", &t.name);
        screen.fill("Description", &t.text);
        screen.pick("Looks like", 0, name(&same.0.walkers, &t.walker));
        screen.number("Strength", 0, t.strength);
        screen.number("Toughness", 0, t.toughness);
        screen.number("Reaches", 0, t.reach);
        screen.number("Together", 0, t.squad);
    }
    for landing in &same.0.map.landings {
        screen.click("Map");
        screen.click("Add a landing");
        screen.click_at(screen.beside("Called", 0, 80.0, 0.0));
        screen.write(&landing.name);
    }
    for v in &same.0.invasions {
        screen.new_entry(List::Invasions);
        screen.fill("Name", &v.name);
        screen.fill("Told when it is seen", &v.text);
        if let Some(city) = &v.city {
            screen.pick("Sent by", 0, name(&same.0.cities, city));
        }
        let landing = name(&same.0.map.landings, &v.landing);
        screen.pick("Lands at", 0, landing);
        screen.number("Lands", 0, v.days);
        if let Some(mode) = v.mode {
            screen.click(called(mode));
        }
        if let Some(field) = &v.field {
            screen.pick("Battlefield", 0, name(&same.0.battlefields, field));
        }
        screen.number("Enough is", 0, v.wrecks);
        if let Some(tribute) = v.tribute {
            screen.click("it can be paid to turn back");
            screen.number("It asks for", 0, tribute);
        }
        forces(screen, same, &v.forces);
        follows(screen, same, 0, &v.won);
        follows(screen, same, 1, &v.lost);
    }
    for (i, c) in same.0.cities.iter().enumerate() {
        let Some(army) = &c.army else { continue };
        screen.editor.go(Place::City(i));
        screen.settle();
        screen.click("It has an army, and the town can march against it");
        screen.number("Its walls bear", 0, army.walls);
        screen.number("To march there", 0, army.days);
        screen.number("It pays", 0, army.tribute);
        if let Some(mode) = army.mode {
            screen.click(called(mode));
        }
        if let Some(field) = &army.field {
            screen.pick("Battlefield", 0, name(&same.0.battlefields, field));
        }
        forces(screen, same, &army.forces);
        follows(screen, same, 0, &army.won);
        follows(screen, same, 1, &army.lost);
    }
    for (i, b) in same.0.buildings.iter().enumerate() {
        let levels = b.home.iter().flat_map(|h| &h.levels);
        for (n, level) in levels.enumerate() {
            let Some(levy) = &level.levy else { continue };
            screen.editor.go(Place::Building(i));
            screen.settle();
            // The last level is still open since it was made.
            if screen.sees("Soldiers live here") {
                let levels = &b.home.as_ref().unwrap().levels;
                let last = levels.last().unwrap();
                screen.click(&format!("{}. {}", levels.len(), last.name));
            }
            let title = format!("{}. {}", n + 1, level.name);
            screen.click(&title);
            screen.click("Soldiers live here");
            let row = screen.label("of 100 people are");
            screen.number_in(row, 0, levy.percent);
            let all = &same.0.troops;
            let (first, wanted) = (&all[0].name, name(all, &levy.troop));
            if first != wanted {
                screen.choose(first, screen.in_row(row, first), wanted);
            }
            screen.click(&title);
        }
        if let Some(d) = b.defence {
            screen.editor.go(Place::Building(i));
            screen.settle();
            screen.click("It is made for defence");
            screen.number("Bears", 0, d.toughness);
            screen.number("Shoots with", 0, d.strength);
            screen.number("As far as", 0, d.reach);
            if d.gate {
                screen.click("it stands on a road, and only the town's own pass");
            }
        }
    }
}

/// The grounds that battles are led on, and how squads can stand there.
fn fields(screen: &mut Screen, same: &Same) {
    for f in &same.0.battlefields {
        screen.new_entry(List::Battlefields);
        screen.fill("Name", &f.name);
        let meant = f
            .terrain
            .iter()
            .map(|t| name(&same.0.terrain, t).to_string());
        screen.tick("Meant for landings on", &[], &meant.collect::<Vec<_>>());
        for (i, landing) in f.map.landings.iter().enumerate() {
            match i {
                0 => screen.tool("Landing: New landing"),
                _ => screen.click("Add a landing"),
            }
            screen.click_at(screen.beside("Called", 0, 80.0, 0.0));
            screen.write(&landing.name);
        }
        paint(screen, same, &f.map);
        screen.tool("Place for a wall");
        for &work in &f.works {
            screen.stroke(&[work]);
        }
    }
    for f in &same.0.formations {
        screen.new_entry(List::Formations);
        screen.fill("Name", &f.name);
        screen.fill("Description", &f.text);
        screen.number("Wide", 0, f.wide);
        screen.number("Strength", 0, f.strength);
        screen.number("Toughness ahead", 0, f.toughness);
        screen.number("And from the sides", 0, f.flanks);
        screen.number("Speed", 0, f.speed);
    }
}

/// Changes the good in this row of the form, whatever it is now.
fn good_in(screen: &mut Screen, same: &Same, row: f32, good: &str) {
    let words = screen.row(row);
    let goods = &same.0.goods;
    let (now, at) = words
        .iter()
        .find(|(word, _)| goods.iter().any(|g| g.name == *word))
        .expect("a good in the row");
    let wanted = name(goods, good);
    if now != wanted {
        screen.click_at(*at);
        screen.click_last(wanted);
    }
}

fn amounts(screen: &mut Screen, same: &Same, button: &str, wanted: &[content::Amount]) {
    for a in wanted {
        let row = screen.label(button);
        screen.click_last(button);
        screen.number_in(row, 0, a.amount);
        good_in(screen, same, row, &a.good);
    }
}

fn needs(screen: &mut Screen, same: &Same, wanted: &[Goal]) {
    for goal in wanted {
        let row = screen.label("Add a need");
        screen.click_last("Add a need");
        screen.set_goal(row, "People", same.goal(screen.a(), goal));
    }
}

fn offering(screen: &mut Screen, same: &Same, title: &str, wanted: Option<&content::Offering>) {
    if let Some(o) = wanted {
        screen.click(title);
        screen.pick("Good", 0, name(&same.0.goods, &o.good));
        screen.number("Takes", 0, o.amount);
        screen.number("Earns", 0, o.favour);
    }
}

fn legends(screen: &mut Screen, same: &Same) {
    let (buildings, walkers) = (&same.0.buildings, &same.0.walkers);
    for g in &same.0.gods {
        screen.new_entry(List::Gods);
        screen.fill("Name", &g.name);
        screen.fill("Description", &g.text);
        screen.number("Favour", 0, g.favour);
        screen.number("Changes by", 0, g.monthly);
        screen.pick("Sanctuary", 0, name(buildings, &g.sanctuary));
        screen.number("Worship adds", 0, g.worship);
        offering(screen, same, "It takes offerings", g.offering.as_ref());
        for p in &g.prayers {
            screen.click("Add a prayer");
            for (label, text) in [("Asks for", &p.name), ("What it says", &p.text)] {
                screen.click_at(screen.beside(label, screen.last(label), 150.0, 0.0));
                screen.write(text);
            }
            screen.number("Takes", screen.last("Takes"), p.favour);
            effects(screen, same, &p.effects);
        }
    }
    for h in &same.0.heroes {
        screen.new_entry(List::Heroes);
        screen.fill("Name", &h.name);
        screen.fill("Description", &h.text);
        screen.pick("Looks like", 0, name(walkers, &h.walker));
        screen.pick("Lives in", 0, name(buildings, &h.hall));
        needs(screen, same, &h.needs);
    }
    for m in &same.0.monsters {
        screen.new_entry(List::Monsters);
        screen.fill("Name", &m.name);
        screen.fill("Description", &m.text);
        screen.pick("Looks like", 0, name(walkers, &m.walker));
        let heroes = m.heroes.iter().map(|h| name(&same.0.heroes, h).to_string());
        screen.tick("Beaten by", &[], &heroes.collect::<Vec<_>>());
        screen.number("Takes", 0, m.days);
        match m.wrecks {
            Some(wrecks) => screen.number("Enough is", 0, wrecks),
            None => screen.click("after it has wrecked enough buildings"),
        }
    }
    for c in &same.0.cities {
        city(screen, same, c);
    }
}

fn city(screen: &mut Screen, same: &Same, c: &content::City) {
    screen.new_entry(List::Cities);
    screen.fill("Name", &c.name);
    screen.fill("Description", &c.text);
    screen.number("From the left", 0, c.x);
    screen.number("From the top", 0, c.y);
    screen.number("Likes the town", 0, c.standing);
    screen.number("Trades from", 0, c.trades_from);
    screen.number("Cost", 0, c.cost);
    screen.pick("Trader", 0, name(&same.0.walkers, &c.walker));
    screen.number("Comes every", 0, c.months);
    for (nth, deals) in [&c.buys, &c.sells].into_iter().enumerate() {
        for deal in deals {
            let button = screen.beside("Add a deal", nth, 0.0, 0.0);
            screen.click_at(button);
            screen.number_in(button.y, 0, deal.amount);
            screen.number_in(button.y, 1, deal.price);
            good_in(screen, same, button.y, &deal.good);
        }
    }
    offering(screen, same, "It takes gifts", c.gift.as_ref());
    if let Some(f) = &c.founding {
        screen.click("It is a colony, and the town must found it");
        amounts(screen, same, "Add a good", &f.goods);
        needs(screen, same, &f.needs);
    }
}

fn chapter(screen: &mut Screen, same: &Same, c: &content::Chapter) {
    screen.new_entry(List::Chapters);
    screen.fill("Name", &c.name);
    screen.fill("What it says", &c.text);
    screen.voice(&c.voice);
    screen.tick("New to build", &[], &same.buildings(&c.buildings));
    screen.told_by("Opens with", same, &c.scene);
    effects(screen, same, &c.effects);
    for goal in &c.goals {
        screen.add_goal(same.goal(screen.a(), goal));
    }
    if let Some(n) = c.sustain {
        screen.click("Hold all goals");
        screen.set("Hold all goals", 1, n);
    }
    if let Some(goal) = &c.mastery {
        let before = screen
            .all("people")
            .iter()
            .filter(|p| p.x > screen.list())
            .count();
        screen.click("Optional mastery");
        let row = screen.beside("people", before, 0., 0.).y;
        screen.set_goal(row, "People", same.goal(screen.a(), goal));
    }
    for hint in &c.hints {
        screen.hint(&hint.text, same.goal(screen.a(), &hint.until));
    }
    if let Some(months) = c.months {
        screen.click("Time limit");
        screen.set("Time limit", 24, months);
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
        When::Displeased { .. } => "while a god is displeased",
        When::Unhappy { .. } => "while people are unhappy",
        When::Hostile { .. } => "while a city is hostile",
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
        When::Displeased {
            god,
            below,
            percent,
        } => {
            assert_eq!(find(&same.0.gods, god), Some(0), "the one it begins with");
            screen.number_in(row, 0, *below);
            screen.number_in(row, 1, *percent);
        }
        When::Hostile {
            city,
            below,
            percent,
        } => {
            screen.pick("Happens", 0, kind);
            let (first, wanted) = (&same.0.cities[0].name, name(&same.0.cities, city));
            if first != wanted {
                screen.choose(first, screen.in_row(row, first), wanted);
            }
            screen.number_in(row, 0, *below);
            screen.number_in(row, 1, *percent);
        }
        When::Unhappy { below, percent } => {
            screen.number_in(row, 0, *below);
            screen.number_in(row, 1, *percent);
        }
    }
    if let Some(chapter) = &wanted.chapter {
        screen.pick("During", 0, name(&same.0.chapters, chapter));
    }
    screen.told_by("Told by", same, &wanted.scene);
    effects(screen, same, &wanted.effects);
    if let Some(ask) = &wanted.ask {
        screen.click("Ask the player first");
        screen.number("Time to answer", 0, ask.days);
        effects(screen, same, &ask.refused);
    }
}

fn effects(screen: &mut Screen, same: &Same, wanted: &[Effect]) {
    for effect in wanted {
        let row = screen.label("Add an effect");
        screen.click_last("Add an effect");
        one_effect(screen, same, row, effect);
    }
}

fn one_effect(screen: &mut Screen, same: &Same, row: f32, effect: &Effect) {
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
        Effect::Favour { god, change } => {
            kind("Favour of a god");
            screen.number_in(row, 0, *change);
            assert_eq!(find(&same.0.gods, god), Some(0), "the one it begins with");
        }
        Effect::Standing { city, change } => {
            kind("Standing with a city");
            screen.number_in(row, 0, *change);
            let (first, wanted) = (&same.0.cities[0].name, name(&same.0.cities, city));
            if first != wanted {
                screen.choose(first, screen.in_row(row, first), wanted);
            }
        }
        Effect::Monster { monster } => {
            kind("Monster");
            assert_eq!(find(&same.0.monsters, monster), Some(0));
        }
        Effect::Invasion { invasion } => {
            kind("Invasion");
            let all = &same.0.invasions;
            let (first, wanted) = (&all[0].name, name(all, invasion));
            if first != wanted {
                screen.choose(first, screen.in_row(row, first), wanted);
            }
        }
        Effect::Wreck { buildings } => {
            kind("Buildings wrecked");
            screen.number_in(row, 0, *buildings);
        }
        Effect::Mood { change } => {
            kind("Mood");
            screen.number_in(row, 0, *change);
        }
        Effect::Leave { percent } => {
            kind("People move away");
            screen.number_in(row, 0, *percent);
        }
        Effect::Strike { hazard, buildings } => {
            kind("Hazard");
            screen.number_in(row, 0, *buildings);
            assert_eq!(find(&same.0.hazards, hazard), Some(0));
        }
    }
}

/// Everything that can be heard, once there is all that makes a sound.
fn sounds(screen: &mut Screen, same: &Same) {
    let a = &same.0;
    let recorded = |s: &content::Sound| {
        let bytes = app::sound::shipped()[&s.file].to_vec();
        let ready = package::sound::prepare(bytes);
        (format!("{}.ogg", s.name), ready)
    };
    screen.new_entry(List::Sounds);
    assert_eq!(screen.editor.want.take(), Some(Want::Sound(None)));
    screen
        .editor
        .sound(None, a.sounds.iter().map(recorded).collect());
    screen.settle();
    assert_eq!(screen.editor.notice, "");

    macro_rules! given {
        ($list:ident, $place:ident, $label:literal) => {
            for (i, one) in a.$list.iter().enumerate() {
                if let Some(sound) = &one.sound {
                    screen.editor.go(Place::$place(i));
                    screen.settle();
                    screen.pick($label, 0, name(&a.sounds, sound));
                }
            }
        };
    }
    given!(terrain, Terrain, "Sounds like");
    given!(walkers, Walker, "Sounds like");
    given!(buildings, Building, "Sounds like");
    given!(events, Event, "Sounds like");
    given!(hazards, Hazard, "Sounds like");
    given!(troops, Troop, "Blows sound like");

    screen.click("Music and moments");
    for (i, piece) in a.music.iter().enumerate() {
        let row = screen.label("Add music");
        screen.click("Add music");
        let (first, wanted) = (&a.sounds[0].name, name(&a.sounds, &piece.sound));
        if first != wanted {
            screen.choose(first, screen.in_row(row, first), wanted);
        }
        let during = match piece.during {
            content::During::Town => None,
            content::During::Battle => Some("in battle"),
            content::During::Story => Some("in the title and scenes"),
        };
        if let Some(during) = during {
            screen.choose("in the town", screen.in_row(row, "in the town"), during);
        }
        if let Some(chapter) = &piece.chapter {
            let any = "in any chapter without its own";
            let wanted = name(&a.chapters, chapter);
            screen.choose(any, screen.in_row(row, any), wanted);
        }
        assert_eq!(screen.a().music.len(), i + 1);
    }
    for cue in &a.cues {
        let label = crate::forms::sounds::moment(cue.on);
        screen.pick(label, 0, name(&a.sounds, &cue.sound));
    }
}

fn map(screen: &mut Screen, same: &Same) {
    screen.click("Map");
    paint(screen, same, &same.0.map);
}

/// Paints every run of tiles of the open map that is not yet what it should be.
fn paint(screen: &mut Screen, same: &Same, wanted: &Map) {
    let size = wanted.size();
    screen.number("Size", 0, size);
    screen.click("Resize");
    let run = |screen: &mut Screen, wrong: &dyn Fn(&Map, i32, i32) -> bool| {
        for y in 0..size {
            let mut x = 0;
            while x < size {
                let end = (x..size).find(|&x| !wrong(screen.map(), x, y));
                let end = end.unwrap_or(size);
                if end > x {
                    screen.stroke(&[(x, y), (end - 1, y)]);
                }
                x = end + 1;
            }
        }
    };
    for (i, terrain) in same.0.terrain.iter().enumerate() {
        // A battlefield names terrain above its map too.
        let row = screen.label("Paint");
        screen.click_in(row, &terrain.name);
        run(screen, &|now, x, y| {
            let symbol = wanted.ground(x, y) == Some(terrain.symbol);
            symbol && now.ground(x, y) != Some(symbol_of(i))
        });
    }
    for height in 0..=Map::HIGHEST {
        let wrong = |now: &Map, x, y| wanted.height(x, y) == height && now.height(x, y) != height;
        let mut tiles = (0..size * size).map(|i| (i % size, i / size));
        if tiles.any(|(x, y)| wrong(screen.map(), x, y)) {
            screen.number("Height", 0, height);
            run(screen, &wrong);
        }
    }
    screen.tool("Remove road");
    run(screen, &|now, x, y| {
        now.is_road(x, y) && !wanted.is_road(x, y)
    });
    screen.tool("Road");
    run(screen, &|now, x, y| {
        !now.is_road(x, y) && wanted.is_road(x, y)
    });
    screen.tool("Entrance");
    screen.stroke(&[wanted.entrance]);
    for landing in &wanted.landings {
        screen.tool(&format!("Landing: {}", landing.name));
        screen.stroke(&[landing.at]);
    }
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
        pairs(&a.chapters, &b.chapters),
        pairs(&a.scenes, &b.scenes),
        pairs(&a.speakers, &b.speakers),
        pairs(&a.sounds, &b.sounds),
        pairs(&a.gods, &b.gods),
        pairs(&a.heroes, &b.heroes),
        pairs(&a.monsters, &b.monsters),
        pairs(&a.cities, &b.cities),
        pairs(&a.hazards, &b.hazards),
        pairs(&a.ruins, &b.ruins),
        pairs(&a.difficulties, &b.difficulties),
        pairs(&a.troops, &b.troops),
        pairs(&a.invasions, &b.invasions),
        pairs(&a.map.landings, &b.map.landings),
        pairs(&a.battlefields, &b.battlefields),
        pairs(&a.formations, &b.formations),
    ]
    .concat();
    // Landings of battlefields are called like those of the town at first, and
    // nothing refers to them.
    let mut made = made.clone();
    for (made, wanted) in made.battlefields.iter_mut().zip(&original.battlefields) {
        for (made, wanted) in made.map.landings.iter_mut().zip(&wanted.map.landings) {
            assert!(made.id.starts_with("new-"), "{}", made.id);
            made.id = wanted.id.clone();
        }
    }
    let mut text = made.write();
    for (from, to) in names.iter().filter(|(from, to)| from != to) {
        // Only new entries, and no name of anything looks like their ids.
        assert!(from.starts_with("new-"), "{from}");
        text = text.replace(&format!("\"{from}\""), &format!("\"{to}\""));
    }
    let mut made: Adventure = Adventure::read(&text).unwrap();
    let symbols: Vec<char> = made.terrain.iter().map(|t| t.symbol).collect();
    let fields = made.battlefields.iter_mut().map(|f| &mut f.map);
    let maps = fields.chain([&mut made.map]);
    for row in maps.flat_map(|m| &mut m.ground) {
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
fn all_of_the_terraces_can_be_made_in_the_window() {
    let file = include_str!("../../../adventures/terraces.json");
    remake(Adventure::read(file).unwrap());
}

#[test]
fn all_of_the_vine_road_can_be_made_in_the_window() {
    let file = include_str!("../../../adventures/vine-road.json");
    remake(Adventure::read(file).unwrap());
}

#[test]
fn all_of_the_lion_of_the_hills_can_be_made_in_the_window() {
    let file = include_str!("../../../adventures/lion-hills.json");
    remake(Adventure::read(file).unwrap());
}

#[test]
fn all_of_the_black_sails_can_be_made_in_the_window() {
    let file = include_str!("../../../adventures/black-sails.json");
    remake(Adventure::read(file).unwrap());
}

#[test]
fn the_common_crown_can_be_made_in_the_window() {
    for file in [
        include_str!("../../../adventures/long-table.json"),
        include_str!("../../../adventures/last-seat.json"),
    ] {
        remake(Adventure::read(file).unwrap());
    }
}

fn remake(original: Adventure) {
    let same = Same(original);
    let mut screen = Screen::new(crate::empty());
    general(&mut screen, &same);
    story(&mut screen, &same);
    small_parts(&mut screen, &same);
    rules(&mut screen, &same);
    for i in 0..same.0.buildings.len() {
        building(&mut screen, &same, i);
    }
    legends(&mut screen, &same);
    hazards(&mut screen, &same);
    mood(&mut screen, &same);
    ways_to_lose(&mut screen, &same);
    difficulties(&mut screen, &same);
    battles(&mut screen, &same);
    sayings(&mut screen, &same);
    screen.click("Goals");
    for goal in &same.0.goals {
        screen.add_goal(same.goal(screen.a(), goal));
    }
    screen.click("Hints");
    for hint in &same.0.hints {
        screen.hint(&hint.text, same.goal(screen.a(), &hint.until));
    }
    for wanted in &same.0.chapters {
        chapter(&mut screen, &same, wanted);
    }
    for wanted in &same.0.events {
        event(&mut screen, &same, wanted);
    }
    map(&mut screen, &same);
    sounds(&mut screen, &same);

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
    assert_eq!(made.chapters, same.0.chapters);
    assert_eq!(made.speakers, same.0.speakers);
    for (made, wanted) in made.scenes.iter().zip(&same.0.scenes) {
        for (made, wanted) in made.pages.iter().zip(&wanted.pages) {
            assert_eq!(made, wanted);
        }
        assert_eq!(made, wanted);
    }
    assert_eq!(made.campaign, same.0.campaign);
    assert_eq!(made.gods, same.0.gods);
    assert_eq!(made.heroes, same.0.heroes);
    assert_eq!(made.monsters, same.0.monsters);
    assert_eq!(made.cities, same.0.cities);
    assert_eq!(made.hazards, same.0.hazards);
    assert_eq!(made.mood, same.0.mood);
    assert_eq!(made.ruins, same.0.ruins);
    assert_eq!(made.difficulties, same.0.difficulties);
    assert_eq!(made.war, same.0.war);
    assert_eq!(made.troops, same.0.troops);
    assert_eq!(made.invasions, same.0.invasions);
    assert_eq!(made.battlefields, same.0.battlefields);
    assert_eq!(made.formations, same.0.formations);
    assert_eq!(made.map, same.0.map);
    assert_eq!(made.sounds, same.0.sounds);
    assert_eq!(made.music, same.0.music);
    assert_eq!(made.cues, same.0.cues);
    assert_eq!(made, same.0);
    assert_eq!(screen.a().problems().len(), same.0.problems().len());
}
