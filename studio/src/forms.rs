//! A form for each part of an adventure. They edit a copy; the caller turns the
//! difference into one undoable change.

use bevy_egui::egui::{self, Color32, Pos2, RichText, Ui, vec2};
use content::limits::{self, Range};
use content::{
    Adventure, Amount, Appeal, Ask, Building, Chapter, City, Colour, Difficulty, Effect, Event,
    Fetches, Goal, God, Good, Hero, Hint, Home, Invasion, Level, Look, Makes, Monster, Named, Need,
    OWN_PICTURE, Page, Picture, Place, Roaming, Round, Scene, Service, Shape, Speaker, Speed,
    Staffing, Stores, Terrain, Troop, Walk, Walker, When, find, new_id,
};

use package::Files;

mod dangers;
mod field;
mod legends;
mod sayings;
pub(crate) mod sounds;
mod story;
pub mod voice;
mod war;

use crate::editor::Want;
use crate::files::Slot;
use crate::pictures;
use voice::Words;

/// The form for one part. Returns where to go next, if that changed.
pub fn show(
    ui: &mut Ui,
    a: &mut Adventure,
    place: Place,
    files: &Files,
    want: &mut Option<Want>,
) -> Option<Place> {
    match place {
        Place::About => about(ui, a, want),
        Place::Rules => rules(ui, a),
        Place::Goals => goals(ui, a),
        Place::Hints => hints(ui, a),
        Place::Map => {}
        Place::Mood => dangers::mood(ui, a),
        Place::War => war::war(ui, a),
        Place::Music => sounds::music(ui, a, want),
        Place::Terrain(i) => {
            // Its tiles must become something else when it goes.
            let gone = a.terrain.get(i).map(|t| t.symbol);
            let at = manage(ui, &mut a.terrain, i, 1, |t, id| t.id = id);
            if at.removed
                && let (Some(gone), Some(first)) = (gone, a.terrain.first())
            {
                a.map = replaced(&a.map, gone, first.symbol);
                for colony in a.chapters.iter_mut().flat_map(|c| &mut c.colonies) {
                    colony.map = replaced(&colony.map, gone, first.symbol);
                }
                for field in &mut a.battlefields {
                    field.map = replaced(&field.map, gone, first.symbol);
                }
            }
            if at.copied {
                let symbol = free_symbol(&a.terrain);
                a.terrain[at.index].symbol = symbol;
            }
            return at.go(Place::Terrain, |i| {
                let mut t = a.terrain[i].clone();
                terrain(ui, &mut t, a, i == 0);
                a.terrain[i] = t;
            });
        }
        Place::Good(i) => {
            let at = manage(ui, &mut a.goods, i, 0, |t, id| t.id = id);
            return at.go(Place::Good, |i| good(ui, &mut a.goods[i]));
        }
        Place::Service(i) => {
            let at = manage(ui, &mut a.services, i, 0, |t, id| t.id = id);
            return at.go(Place::Service, |i| service(ui, &mut a.services[i]));
        }
        Place::Walker(i) => {
            let at = manage(ui, &mut a.walkers, i, 0, |t, id| t.id = id);
            return at.go(Place::Walker, |i| {
                let mut w = a.walkers[i].clone();
                walker(ui, &mut w, a);
                a.walkers[i] = w;
                ui.add_space(12.0);
                let mut lines = std::mem::take(&mut a.walkers[i].sayings);
                sayings::sayings(ui, &mut lines, i, a, want);
                a.walkers[i].sayings = lines;
            });
        }
        Place::Building(i) => {
            let at = manage(ui, &mut a.buildings, i, 0, |t, id| t.id = id);
            return at.go(Place::Building, |i| {
                // The lists it chooses from are read while it is written.
                let mut b = a.buildings[i].clone();
                building(ui, &mut b, a);
                a.buildings[i] = b;
            });
        }
        Place::Event(i) => {
            let at = manage(ui, &mut a.events, i, 0, |t, id| t.id = id);
            return at.go(Place::Event, |i| {
                let mut e = a.events[i].clone();
                event(ui, &mut e, a);
                a.events[i] = e;
            });
        }
        Place::Chapter(i) => {
            let at = manage(ui, &mut a.chapters, i, 0, |t, id| t.id = id);
            return at.go(Place::Chapter, |i| {
                let mut c = a.chapters[i].clone();
                chapter(ui, &mut c, a, want);
                a.chapters[i] = c;
            });
        }
        Place::Picture(i) => {
            let at = manage(ui, &mut a.pictures, i, 0, |t, id| t.id = id);
            if at.copied {
                let name = format!("{OWN_PICTURE}{}", a.pictures[at.index].name);
                a.pictures[at.index].id = new_id(&a.pictures, &name);
            }
            return at.go(Place::Picture, |i| {
                own_picture(ui, &mut a.pictures[i], want);
                if let Ok(room) = package::room(a, files) {
                    let used = (room * 100).div_ceil(package::picture::ROOM);
                    ui.weak(format!(
                        "The adventure's pictures use {used}% of the room for them."
                    ));
                }
            });
        }
        Place::God(i) => {
            let at = manage(ui, &mut a.gods, i, 0, |t, id| t.id = id);
            return at.go(Place::God, |i| {
                let mut g = a.gods[i].clone();
                legends::god(ui, &mut g, a);
                a.gods[i] = g;
            });
        }
        Place::Hero(i) => {
            let at = manage(ui, &mut a.heroes, i, 0, |t, id| t.id = id);
            return at.go(Place::Hero, |i| {
                let mut h = a.heroes[i].clone();
                legends::hero(ui, &mut h, a);
                a.heroes[i] = h;
            });
        }
        Place::Monster(i) => {
            let at = manage(ui, &mut a.monsters, i, 0, |t, id| t.id = id);
            return at.go(Place::Monster, |i| {
                let mut m = a.monsters[i].clone();
                legends::monster(ui, &mut m, a);
                a.monsters[i] = m;
            });
        }
        Place::City(i) => {
            let at = manage(ui, &mut a.cities, i, 0, |t, id| t.id = id);
            return at.go(Place::City, |i| {
                let mut c = a.cities[i].clone();
                legends::city(ui, &mut c, a);
                a.cities[i] = c;
            });
        }
        Place::Hazard(i) => {
            let at = manage(ui, &mut a.hazards, i, 0, |t, id| t.id = id);
            return at.go(Place::Hazard, |i| {
                let mut h = a.hazards[i].clone();
                dangers::hazard(ui, &mut h, a);
                a.hazards[i] = h;
            });
        }
        Place::Troop(i) => {
            let at = manage(ui, &mut a.troops, i, 0, |t, id| t.id = id);
            return at.go(Place::Troop, |i| {
                let mut t = a.troops[i].clone();
                war::troop(ui, &mut t, a);
                a.troops[i] = t;
            });
        }
        Place::Invasion(i) => {
            let at = manage(ui, &mut a.invasions, i, 0, |t, id| t.id = id);
            return at.go(Place::Invasion, |i| {
                let mut v = a.invasions[i].clone();
                war::invasion(ui, &mut v, a);
                a.invasions[i] = v;
            });
        }
        Place::Battlefield(i) => {
            let at = manage(ui, &mut a.battlefields, i, 0, |t, id| t.id = id);
            return at.go(Place::Battlefield, |i| {
                field::battlefield(ui, &mut a.battlefields[i], &a.terrain);
            });
        }
        Place::Formation(i) => {
            let at = manage(ui, &mut a.formations, i, 0, |t, id| t.id = id);
            return at.go(Place::Formation, |i| {
                field::formation(ui, &mut a.formations[i]);
            });
        }
        Place::Ruin(i) => {
            let at = manage(ui, &mut a.ruins, i, 0, |t, id| t.id = id);
            return at.go(Place::Ruin, |i| {
                let mut r = a.ruins[i].clone();
                dangers::ruin(ui, &mut r, a);
                a.ruins[i] = r;
            });
        }
        Place::Speaker(i) => {
            let at = manage(ui, &mut a.speakers, i, 0, |t, id| t.id = id);
            return at.go(Place::Speaker, |i| {
                story::speaker(ui, &mut a.speakers[i], &a.pictures);
            });
        }
        Place::Sound(i) => {
            let at = manage(ui, &mut a.sounds, i, 0, |t, id| t.id = id);
            return at.go(Place::Sound, |i| {
                sounds::sound(ui, &mut a.sounds[i], want);
            });
        }
        Place::Scene(i) => {
            let at = manage(ui, &mut a.scenes, i, 0, |t, id| t.id = id);
            return at.go(Place::Scene, |i| {
                let mut s = a.scenes[i].clone();
                story::scene(ui, &mut s, a, want);
                a.scenes[i] = s;
            });
        }
        Place::Difficulty(i) => {
            let at = manage(ui, &mut a.difficulties, i, 0, |t, id| t.id = id);
            return at.go(Place::Difficulty, |i| {
                dangers::difficulty(ui, &mut a.difficulties[i]);
            });
        }
    }
    None
}

// ---- Lists ----

pub fn add(a: &mut Adventure, to: Place) -> Place {
    match to {
        Place::Terrain(_) => {
            let symbol = free_symbol(&a.terrain);
            a.terrain.push(Terrain {
                sound: None,
                id: new_id(&a.terrain, "New terrain"),
                name: "new terrain".into(),
                symbol,
                buildable: true,
                colour: [160, 160, 120],
                sprite: String::new(),
            });
            Place::Terrain(a.terrain.len() - 1)
        }
        Place::Good(_) => {
            a.goods.push(Good {
                id: new_id(&a.goods, "New good"),
                name: "new good".into(),
                monthly_use: 10,
                colour: [214, 190, 150],
            });
            Place::Good(a.goods.len() - 1)
        }
        Place::Service(_) => {
            a.services.push(Service {
                id: new_id(&a.services, "New service"),
                name: "new service".into(),
                days: 120,
            });
            Place::Service(a.services.len() - 1)
        }
        Place::Walker(_) => {
            a.walkers.push(Walker {
                sound: None,
                id: new_id(&a.walkers, "New walker"),
                name: "New walker".into(),
                speed: Speed::Normal,
                sprite: String::new(),
                colour: [230, 220, 190],
                sayings: Vec::new(),
            });
            Place::Walker(a.walkers.len() - 1)
        }
        Place::Building(_) => {
            let category = a.buildings.last().map(|b| b.category.clone());
            a.buildings.push(Building {
                sound: None,
                id: new_id(&a.buildings, "New building"),
                name: "New building".into(),
                description: String::new(),
                category: category.unwrap_or_else(|| "Buildings".into()),
                size: 2,
                cost: 50,
                jobs: 0,
                staffing: Staffing::Normal,
                road_reach: 1,
                look: plain_look(),
                home: None,
                makes: None,
                stores: None,
                fetches: None,
                round: None,
                appeal: None,
                site: None,
                trades: false,
                beside: None,
                risks: Vec::new(),
                defence: None,
            });
            Place::Building(a.buildings.len() - 1)
        }
        Place::Event(_) => {
            a.events.push(Event {
                sound: None,
                id: new_id(&a.events, "New event"),
                name: "New event".into(),
                text: String::new(),
                when: When::Month {
                    month: 3,
                    every: None,
                },
                chapter: None,
                effects: Vec::new(),
                ask: None,
                scene: None,
            });
            Place::Event(a.events.len() - 1)
        }
        Place::Chapter(_) => {
            a.chapters.push(Chapter {
                sustain: None,
                mastery: None,
                colonies: Vec::new(),
                id: new_id(&a.chapters, "New chapter"),
                name: "New chapter".into(),
                text: String::new(),
                goals: Vec::new(),
                hints: Vec::new(),
                months: None,
                effects: Vec::new(),
                buildings: Vec::new(),
                scene: None,
                voice: None,
            });
            Place::Chapter(a.chapters.len() - 1)
        }
        Place::God(_) => {
            let id = new_id(&a.gods, "New god");
            a.gods.push(legends::new_god(a, id));
            Place::God(a.gods.len() - 1)
        }
        Place::Hero(_) => {
            let id = new_id(&a.heroes, "New hero");
            a.heroes.push(legends::new_hero(a, id));
            Place::Hero(a.heroes.len() - 1)
        }
        Place::Monster(_) => {
            let id = new_id(&a.monsters, "New monster");
            a.monsters.push(legends::new_monster(a, id));
            Place::Monster(a.monsters.len() - 1)
        }
        Place::City(_) => {
            let id = new_id(&a.cities, "New city");
            a.cities.push(legends::new_city(a, id));
            Place::City(a.cities.len() - 1)
        }
        Place::Hazard(_) => {
            let id = new_id(&a.hazards, "New hazard");
            a.hazards.push(dangers::new_hazard(id));
            Place::Hazard(a.hazards.len() - 1)
        }
        Place::Troop(_) => {
            let id = new_id(&a.troops, "New soldiers");
            a.troops.push(war::new_troop(a, id));
            Place::Troop(a.troops.len() - 1)
        }
        Place::Invasion(_) => {
            let id = new_id(&a.invasions, "New invasion");
            a.invasions.push(war::new_invasion(a, id));
            Place::Invasion(a.invasions.len() - 1)
        }
        Place::Battlefield(_) => {
            let id = new_id(&a.battlefields, "New battlefield");
            a.battlefields.push(field::new_battlefield(a, id));
            Place::Battlefield(a.battlefields.len() - 1)
        }
        Place::Formation(_) => {
            let id = new_id(&a.formations, "New formation");
            a.formations.push(field::new_formation(id));
            Place::Formation(a.formations.len() - 1)
        }
        Place::Ruin(_) => {
            let id = new_id(&a.ruins, "New way to lose");
            a.ruins.push(dangers::new_ruin(id));
            Place::Ruin(a.ruins.len() - 1)
        }
        Place::Speaker(_) => {
            a.speakers.push(Speaker {
                id: new_id(&a.speakers, "New speaker"),
                name: "New speaker".into(),
                portrait: String::new(),
            });
            Place::Speaker(a.speakers.len() - 1)
        }
        Place::Scene(_) => {
            a.scenes.push(Scene {
                id: new_id(&a.scenes, "New scene"),
                name: "New scene".into(),
                pages: vec![Page::default()],
            });
            Place::Scene(a.scenes.len() - 1)
        }
        Place::Difficulty(_) => {
            let id = new_id(&a.difficulties, "New level");
            a.difficulties
                .push(Difficulty::normal(id, "New level".into()));
            Place::Difficulty(a.difficulties.len() - 1)
        }
        other => other,
    }
}

fn plain_look() -> Look {
    Look {
        sprite: String::new(),
        shape: Shape::Block,
        walls: [230, 215, 185],
        roof: [185, 100, 65],
        height: 9,
    }
}

fn free_symbol(terrain: &[Terrain]) -> char {
    let free = |c: &char| terrain.iter().all(|t| t.symbol != *c);
    ('a'..='z')
        .chain('A'..='Z')
        .chain('!'..='@')
        .find(free)
        .unwrap_or('?')
}

fn replaced(map: &content::Map, from: char, to: char) -> content::Map {
    let mut map = map.clone();
    for row in &mut map.ground {
        *row = row.replace(from, &to.to_string());
    }
    map
}

struct At {
    index: usize,
    exists: bool,
    moved: bool,
    removed: bool,
    copied: bool,
}

impl At {
    fn go(self, place: fn(usize) -> Place, form: impl FnOnce(usize)) -> Option<Place> {
        match self.exists {
            true if !self.removed => form(self.index),
            true => {}
            false => return Some(Place::About),
        }
        (self.moved || self.removed || self.copied).then(|| place(self.index))
    }
}

/// Buttons that act on one entry of a list.
fn manage<T: Named + Clone>(
    ui: &mut Ui,
    list: &mut Vec<T>,
    index: usize,
    fewest: usize,
    set_id: impl Fn(&mut T, String),
) -> At {
    let mut at = At {
        index,
        exists: index < list.len(),
        moved: false,
        removed: false,
        copied: false,
    };
    if !at.exists {
        return at;
    }
    ui.horizontal(|ui| {
        ui.heading(list[index].name());
        let can = |ui: &mut Ui, yes: bool, text: &str| {
            ui.add_enabled(yes, egui::Button::new(text)).clicked()
        };
        if can(ui, index > 0, "Move up") {
            list.swap(index, index - 1);
            at.index -= 1;
            at.moved = true;
        } else if can(ui, index + 1 < list.len(), "Move down") {
            list.swap(index, index + 1);
            at.index += 1;
            at.moved = true;
        } else if can(ui, list.len() < limits::LIST, "Duplicate") {
            let mut copy = list[index].clone();
            let id = new_id(list, copy.name());
            set_id(&mut copy, id);
            list.insert(index + 1, copy);
            at.index += 1;
            at.copied = true;
        } else if can(ui, list.len() > fewest, "Delete") {
            list.remove(index);
            at.index = index.min(list.len().saturating_sub(1));
            at.removed = true;
        }
    });
    ui.add_space(8.0);
    at
}

// ---- Fields ----

/// Rows of a label and what it labels.
fn fields(ui: &mut Ui, id: &str, rows: impl FnOnce(&mut Ui)) {
    let grid = egui::Grid::new(id).num_columns(2).spacing([16.0, 8.0]);
    grid.show(ui, rows);
}

fn text(ui: &mut Ui, name: &str, value: &mut String, most: usize) {
    let label = ui.label(name);
    ui.horizontal(|ui| {
        ui.text_edit_singleline(value).labelled_by(label.id);
        length(ui, value, most);
    });
    ui.end_row();
}

fn long_text(ui: &mut Ui, name: &str, value: &mut String) {
    let label = ui.label(name);
    ui.vertical(|ui| {
        let edit = egui::TextEdit::multiline(value).desired_rows(3);
        ui.add(edit).labelled_by(label.id);
        length(ui, value, limits::DESCRIPTION);
    });
    ui.end_row();
}

/// Only worth saying near the end.
fn length(ui: &mut Ui, value: &str, most: usize) {
    let n = value.chars().count();
    if n * 5 >= most * 4 {
        ui.weak(format!("{n} / {most}"));
    }
}

fn number(ui: &mut Ui, name: &str, value: &mut i32, range: Range, after: &str) {
    let label = ui.label(name);
    ui.horizontal(|ui| {
        drag(ui, value, range).labelled_by(label.id);
        ui.weak(after);
    });
    ui.end_row();
}

/// A number already outside the range stays until it is edited, so that opening
/// a file never changes it.
fn drag(ui: &mut Ui, value: &mut i32, range: Range) -> egui::Response {
    let speed = f64::from(range.end() - range.start()).sqrt() / 40.0;
    let edit = egui::DragValue::new(value)
        .range(range)
        .clamp_existing_to_range(false)
        .speed(speed.clamp(0.05, 5.0));
    ui.add(edit)
}

fn colour(ui: &mut Ui, name: &str, value: &mut Colour) {
    ui.label(name);
    ui.color_edit_button_srgb(value);
    ui.end_row();
}

fn check(ui: &mut Ui, name: &str, value: &mut bool, explain: &str) {
    ui.label(name);
    ui.checkbox(value, explain);
    ui.end_row();
}

/// Pick one entry of a list. A missing one shows as such.
/// When a kind of building gets workers.
pub(crate) const STAFFING: [(&str, Staffing); 4] = [
    ("first", Staffing::First),
    ("in turn", Staffing::Normal),
    ("last", Staffing::Last),
    ("not at all", Staffing::Closed),
];

fn pick<T: Named>(ui: &mut Ui, salt: impl egui::AsIdSalt, id: &mut String, list: &[T]) {
    let name = find(list, id).map_or("(missing)", |i| list[i].name());
    egui::ComboBox::from_id_salt(salt)
        .selected_text(name)
        .show_ui(ui, |ui| {
            for item in list {
                ui.selectable_value(id, item.id().to_string(), item.name());
            }
        });
}

fn pick_row<T: Named>(ui: &mut Ui, name: &str, id: &mut String, list: &[T]) {
    ui.label(name);
    pick(ui, name, id, list);
    ui.end_row();
}

fn pick_optional<T: Named>(
    ui: &mut Ui,
    name: &str,
    id: &mut Option<String>,
    list: &[T],
    none: &str,
) {
    ui.label(name);
    let chosen = id.as_deref().map(|id| match find(list, id) {
        Some(i) => list[i].name(),
        None => "(missing)",
    });
    egui::ComboBox::from_id_salt(name)
        .selected_text(chosen.unwrap_or(none))
        .show_ui(ui, |ui| {
            ui.selectable_value(id, None, none);
            for item in list {
                ui.selectable_value(id, Some(item.id().to_string()), item.name());
            }
        });
    ui.end_row();
}

/// Tick any number of entries.
fn pick_many<T: Named>(ui: &mut Ui, name: &str, ids: &mut Vec<String>, list: &[T]) {
    ui.label(name);
    ui.horizontal_wrapped(|ui| {
        for item in list {
            let mut on = ids.iter().any(|id| id == item.id());
            if ui.checkbox(&mut on, item.name()).changed() {
                match on {
                    true => ids.push(item.id().to_string()),
                    false => ids.retain(|id| id != item.id()),
                }
            }
        }
        for gone in ids.clone().iter().filter(|id| find(list, id).is_none()) {
            if ui.button(format!("Remove missing \"{gone}\"")).clicked() {
                ids.retain(|id| id != gone);
            }
        }
    });
    ui.end_row();
}

fn first_id<T: Named>(list: &[T]) -> String {
    list.first()
        .map_or_else(String::new, |t| t.id().to_string())
}

// ---- The forms ----

fn about(ui: &mut Ui, a: &mut Adventure, want: &mut Option<Want>) {
    ui.heading("About");
    fields(ui, "about", |ui| {
        text(ui, "Name", &mut a.name, limits::NAME);
        long_text(ui, "Description", &mut a.description);
        text(ui, "Author", &mut a.author, limits::NAME);
        licence(ui, &mut a.licence);
        number(
            ui,
            "Version",
            &mut a.version,
            limits::VERSION,
            "0 if it was never published",
        );
        text(ui, "Next adventure", &mut a.next, limits::NAME);
    });
    ui.weak("Players who win are offered the adventure of that name, if they have it.");
    ui.add_space(12.0);
    story::introduction(ui, a, want);
}

/// Its short name and what it lets others do.
const LICENCES: [(&str, &str); 5] = [
    ("CC BY 4.0", "change and share it, if they name you"),
    (
        "CC BY-SA 4.0",
        "the same, if what they make has this licence too",
    ),
    (
        "CC BY-NC 4.0",
        "change and share it, if they name you and earn nothing",
    ),
    ("CC0 1.0", "anything at all"),
    ("All rights reserved", "only play it"),
];

fn licence(ui: &mut Ui, value: &mut String) {
    let label = ui.label("Licence");
    ui.horizontal(|ui| {
        ui.text_edit_singleline(value).labelled_by(label.id);
        length(ui, value, limits::LICENCE);
        ui.menu_button("Choose", |ui| {
            for (name, allows) in LICENCES {
                if ui.button(format!("{name}: others may {allows}")).clicked() {
                    *value = name.into();
                }
            }
        });
    });
    ui.end_row();
}

fn rules(ui: &mut Ui, a: &mut Adventure) {
    ui.heading("Rules");
    let r = &mut a.rules;
    let currency = r.currency.clone();
    fields(ui, "rules", |ui| {
        text(ui, "Money is called", &mut r.currency, limits::NAME);
        number(ui, "Starting money", &mut r.money, limits::MONEY, &currency);
        number(
            ui,
            "Road",
            &mut r.road_cost,
            limits::COST,
            &format!("{currency} a tile"),
        );
        number(
            ui,
            "Roads climb",
            &mut r.road_climb,
            limits::CLIMB,
            "levels from one tile to the next",
        );
        number(
            ui,
            "Roadblock",
            &mut r.roadblock_cost,
            limits::COST,
            &currency,
        );
        number(
            ui,
            "Month",
            &mut r.days_per_month,
            limits::MONTH_DAYS,
            "days, one second each",
        );
        number(
            ui,
            "Workers",
            &mut r.workers_per_100,
            limits::PERCENT,
            "of every 100 people",
        );
        number(
            ui,
            "Wages",
            &mut r.wages,
            limits::WAGES,
            &format!("{currency} a month for every 10 at work"),
        );
        ui.label("Walkers on a round");
        ui.vertical(|ui| {
            let choice = &mut r.roaming;
            ui.radio_value(choice, Roaming::Patrol, "take the same route every time");
            ui.radio_value(
                choice,
                Roaming::Classic,
                "choose at random, as in the old games",
            );
        });
        ui.end_row();
        pick_row(ui, "Settlers look like", &mut r.settler, &a.walkers);
        number(
            ui,
            "Settlers",
            &mut r.settlers_at_once,
            limits::SETTLERS,
            "come at once",
        );
        number(
            ui,
            "Homes grow after",
            &mut r.days_to_grow,
            limits::DAYS,
            "days of having enough",
        );
        number(
            ui,
            "Homes shrink after",
            &mut r.days_to_shrink,
            limits::DAYS,
            "days without",
        );
        pick_optional(
            ui,
            "Homes pay tax",
            &mut r.tax_service,
            &a.services,
            "always",
        );
    });
    if r.tax_service.is_some() {
        ui.weak("Homes pay only while they have that service.");
    }
    ui.add_space(8.0);
    ui.horizontal_top(|ui| {
        for (name, sprite) in [
            ("Roads look like", &mut r.road_sprite),
            ("Steep hillsides look like", &mut r.cliff_sprite),
        ] {
            ui.vertical(|ui| {
                fields(ui, name, |ui| {
                    picture(ui, name, sprite, &a.pictures, pictures::of_ground());
                });
                ground_shown(ui, &a.pictures, sprite);
            });
        }
    });
}

/// A picture of ground, and what it takes for an image to work as one.
fn ground_shown(ui: &mut Ui, own: &[Picture], sprite: &str) {
    if let Some(texture) = pictures::ground(ui, own, sprite) {
        ui.add(egui::Image::new(&texture).fit_to_exact_size(vec2(150.0, 150.0)));
    }
    if sprite.starts_with(OWN_PICTURE) {
        ui.weak(format!(
            "Seen from above. It covers {0} by {0} tiles and then repeats, so its edges should meet.",
            app::ground::TILES
        ));
    }
}

fn terrain(ui: &mut Ui, t: &mut Terrain, a: &Adventure, first: bool) {
    let own = &a.pictures;
    fields(ui, "terrain", |ui| {
        text(ui, "Name", &mut t.name, limits::NAME);
        colour(ui, "Colour", &mut t.colour);
        check(
            ui,
            "Building",
            &mut t.buildable,
            "roads and buildings may stand here",
        );
        picture(ui, "Picture", &mut t.sprite, own, pictures::of_ground());
        sounds::choice(ui, "Sounds like", &mut t.sound, a, "nothing");
    });
    ground_shown(ui, own, &t.sprite);
    ui.weak("The colour is for the map here, and for the game while no picture is chosen.");
    if first {
        ui.weak("First in the list, so new maps are made of this.");
    }
}

fn good(ui: &mut Ui, g: &mut Good) {
    fields(ui, "good", |ui| {
        text(ui, "Name", &mut g.name, limits::NAME);
        number(
            ui,
            "Used up",
            &mut g.monthly_use,
            limits::AMOUNT,
            "a month by 100 people, in homes that need it",
        );
        colour(ui, "Colour", &mut g.colour);
    });
    ui.weak("Whoever carries it has a ball of this colour overhead, and so does the way it goes.");
}

fn service(ui: &mut Ui, s: &mut Service) {
    fields(ui, "service", |ui| {
        text(ui, "Name", &mut s.name, limits::NAME);
        number(ui, "One visit lasts", &mut s.days, limits::DAYS, "days");
    });
}

fn walker(ui: &mut Ui, w: &mut Walker, a: &Adventure) {
    let own = &a.pictures;
    fields(ui, "walker", |ui| {
        text(ui, "Name", &mut w.name, limits::NAME);
        ui.label("Speed");
        ui.horizontal(|ui| {
            ui.radio_value(&mut w.speed, Speed::Slow, "slow");
            ui.radio_value(&mut w.speed, Speed::Normal, "normal");
            ui.radio_value(&mut w.speed, Speed::Fast, "fast");
        });
        ui.end_row();
        colour(ui, "Colour", &mut w.colour);
        picture(ui, "Picture", &mut w.sprite, own, pictures::of_walkers());
        sounds::choice(ui, "Sounds like", &mut w.sound, a, "nothing");
    });
    pictures::preview(ui, own, &w.sprite, None);
    ui.weak("The colour is used while no picture is chosen.");
}

fn building(ui: &mut Ui, b: &mut Building, a: &Adventure) {
    fields(ui, "building", |ui| {
        text(ui, "Name", &mut b.name, limits::NAME);
        long_text(ui, "Description", &mut b.description);
        text(ui, "Category", &mut b.category, limits::NAME);
        number(
            ui,
            "Size",
            &mut b.size,
            limits::SIZE,
            "tiles along each side",
        );
        number(ui, "Cost", &mut b.cost, limits::COST, &a.rules.currency);
        number(ui, "Jobs", &mut b.jobs, limits::JOBS, "workers when full");
        ui.label("Gets workers");
        ui.horizontal(|ui| {
            for (name, staffing) in STAFFING {
                ui.radio_value(&mut b.staffing, staffing, name);
            }
        })
        .response
        .on_hover_text("When there are too few. The player can decide otherwise.");
        ui.end_row();
        number(
            ui,
            "Road",
            &mut b.road_reach,
            limits::ROAD_REACH,
            "tiles away at most",
        );
        sounds::choice(ui, "Sounds like", &mut b.sound, a, "nothing");
    });
    if b.home.is_none() {
        look(ui, "look", &mut b.look, b.size, &a.pictures);
    }

    ui.add_space(8.0);
    ui.heading("What it does");
    let whose = first_id(&a.walkers);
    let what = first_id(&a.goods);
    part(ui, "People live here", &mut b.home, new_home, |ui, h| {
        home(ui, h, a, b.size)
    });
    let new = || Makes {
        good: what.clone(),
        amount: 20,
        days: 20,
        uses: Vec::new(),
        terrain: None,
        batches_kept: 2,
        walker: whose.clone(),
        load: 20,
    };
    part(ui, "It makes something", &mut b.makes, new, |ui, m| {
        makes(ui, m, a)
    });
    let new = || Stores {
        goods: vec![what.clone()],
        room: 200,
    };
    part(
        ui,
        "It stores what carts bring",
        &mut b.stores,
        new,
        |ui, s| {
            fields(ui, "stores", |ui| {
                pick_many(ui, "Goods", &mut s.goods, &a.goods);
                number(ui, "Room", &mut s.room, limits::AMOUNT, "of each");
            });
        },
    );
    let new = || Fetches {
        goods: vec![what.clone()],
        room: 200,
        walker: whose.clone(),
        load: 100,
    };
    part(
        ui,
        "It fetches from stores",
        &mut b.fetches,
        new,
        |ui, f| {
            fields(ui, "fetches", |ui| {
                pick_many(ui, "Goods", &mut f.goods, &a.goods);
                number(ui, "Room", &mut f.room, limits::AMOUNT, "of each");
                pick_row(ui, "Who goes", &mut f.walker, &a.walkers);
                number(ui, "Carries", &mut f.load, limits::AMOUNT, "at once");
            });
        },
    );
    let new = || Round {
        walker: whose.clone(),
        tiles: 60,
        rest_days: 3,
        goods: Vec::new(),
        load: 100,
        services: Vec::new(),
    };
    part(
        ui,
        "It sends someone past homes",
        &mut b.round,
        new,
        |ui, r| {
            fields(ui, "round", |ui| {
                pick_row(ui, "Who goes", &mut r.walker, &a.walkers);
                number(
                    ui,
                    "Walks",
                    &mut r.tiles,
                    limits::ROUND_TILES,
                    "tiles before going home",
                );
                number(
                    ui,
                    "Rests",
                    &mut r.rest_days,
                    limits::REST_DAYS,
                    "days in between",
                );
                pick_many(ui, "Brings services", &mut r.services, &a.services);
                pick_many(ui, "Hands out goods", &mut r.goods, &a.goods);
                if !r.goods.is_empty() {
                    number(ui, "Carries", &mut r.load, limits::AMOUNT, "of each good");
                }
            });
        },
    );
    let new = || Appeal {
        amount: 10,
        reach: 4,
    };
    let title = "It changes the appeal of what is near";
    part(ui, title, &mut b.appeal, new, |ui, appeal| {
        fields(ui, "appeal", |ui| {
            let after = "beside it, or below 0 if it repels";
            number(ui, "Appeal", &mut appeal.amount, limits::APPEAL, after);
            let after = "tiles, less with each";
            number(
                ui,
                "Reaches",
                &mut appeal.reach,
                limits::APPEAL_REACH,
                after,
            );
        });
        ui.weak("It works without a road or anyone at work.");
    });
    legends::site(ui, b, a);
    war::defence(ui, b, a);
    dangers::risks(ui, b, a);
}

/// An optional ability: a tick box, and its own fields once ticked.
fn part<T>(
    ui: &mut Ui,
    name: &str,
    value: &mut Option<T>,
    new: impl FnOnce() -> T,
    form: impl FnOnce(&mut Ui, &mut T),
) {
    let mut on = value.is_some();
    if ui.checkbox(&mut on, name).changed() {
        *value = on.then(new);
    }
    if let Some(value) = value {
        ui.indent(name, |ui| form(ui, value));
    }
}

fn makes(ui: &mut Ui, m: &mut Makes, a: &Adventure) {
    fields(ui, "makes", |ui| {
        pick_row(ui, "Makes", &mut m.good, &a.goods);
        number(ui, "Amount", &mut m.amount, limits::AMOUNT, "in a batch");
        number(
            ui,
            "A batch takes",
            &mut m.days,
            limits::DAYS,
            "days with every job filled",
        );
        pick_optional(ui, "Stands on", &mut m.terrain, &a.terrain, "any ground");
        ui.label("Uses up");
        ui.vertical(|ui| {
            let mut gone = None;
            for (i, used) in m.uses.iter_mut().enumerate() {
                ui.horizontal(|ui| {
                    drag(ui, &mut used.amount, limits::AMOUNT);
                    pick(ui, ("uses", i), &mut used.good, &a.goods);
                    if ui.button("Remove").clicked() {
                        gone = Some(i);
                    }
                });
            }
            if let Some(i) = gone {
                m.uses.remove(i);
            }
            if ui.button("Add ingredient").clicked() {
                let unused = |g: &&Good| g.id != m.good && m.uses.iter().all(|u| u.good != g.id);
                let good = a.goods.iter().find(unused).or(a.goods.first());
                m.uses.push(Amount {
                    good: good.map_or_else(String::new, |g| g.id.clone()),
                    amount: m.amount,
                });
            }
        });
        ui.end_row();
        number(
            ui,
            "Keeps",
            &mut m.batches_kept,
            limits::BATCHES,
            "batches before it stops",
        );
        pick_row(ui, "Carried by", &mut m.walker, &a.walkers);
        number(ui, "Carries", &mut m.load, limits::AMOUNT, "at once");
    });
    if m.terrain.is_some() {
        ui.weak("The more of that ground it covers, the faster it works.");
    }
}

fn new_home() -> Home {
    Home {
        levels: vec![Level {
            name: "Hut".into(),
            room: 8,
            tax: 0,
            needs: Vec::new(),
            look: plain_look(),
            levy: None,
        }],
        workers_per_100: None,
    }
}

fn home(ui: &mut Ui, h: &mut Home, a: &Adventure, size: i32) {
    let mut own = h.workers_per_100.is_some();
    ui.horizontal(|ui| {
        let title = "Not as many work as in other homes";
        if ui.checkbox(&mut own, title).changed() {
            h.workers_per_100 = own.then_some(0);
        }
        if let Some(share) = &mut h.workers_per_100 {
            drag(ui, share, limits::PERCENT);
            ui.weak("of 100 people");
        }
    });
    ui.weak("Each level needs everything the levels above it in this list need, and more.");
    let mut change = None;
    let count = h.levels.len();
    for (i, level) in h.levels.iter_mut().enumerate() {
        let title = RichText::new(format!("{}. {}", i + 1, level.name)).strong();
        egui::CollapsingHeader::new(title)
            .id_salt(("level", i))
            .show(ui, |ui| {
                fields(ui, "level", |ui| {
                    text(ui, "Name", &mut level.name, limits::NAME);
                    number(ui, "Room", &mut level.room, limits::ROOM, "people");
                    let after = format!("{} a month when full", a.rules.currency);
                    number(ui, "Tax", &mut level.tax, limits::TAX, &after);
                    if i > 0 {
                        ui.label("Also needs");
                        ui.vertical(|ui| needs(ui, &mut level.needs, a));
                        ui.end_row();
                    }
                });
                war::levy(ui, level, a);
                look(ui, "level-look", &mut level.look, size, &a.pictures);
                ui.horizontal(|ui| {
                    if count > 1 && ui.button("Delete level").clicked() {
                        change = Some((i, true));
                    }
                    if count < limits::LEVELS && ui.button("Add a level after this").clicked() {
                        change = Some((i, false));
                    }
                });
            });
    }
    match change {
        Some((i, true)) => {
            h.levels.remove(i);
        }
        Some((i, false)) => {
            let mut new = h.levels[i].clone();
            new.name = "New level".into();
            new.needs.clear();
            h.levels.insert(i + 1, new);
        }
        None => {}
    }
}

fn needs(ui: &mut Ui, needs: &mut Vec<Need>, a: &Adventure) {
    let appeal = "appeal".to_string();
    let mut gone = None;
    for (i, need) in needs.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            let name = match need {
                Need::Good { good, .. } => find(&a.goods, good).map(|g| &a.goods[g].name),
                Need::Service { service } => {
                    find(&a.services, service).map(|s| &a.services[s].name)
                }
                Need::Appeal { .. } => Some(&appeal),
            };
            egui::ComboBox::from_id_salt(("need", i))
                .selected_text(name.map_or("(missing)", |n| n))
                .show_ui(ui, |ui| {
                    for g in &a.goods {
                        let on = matches!(&*need, Need::Good { good, .. } if *good == g.id);
                        if ui.selectable_label(on, &g.name).clicked() && !on {
                            *need = Need::Good {
                                good: g.id.clone(),
                                percent: 20,
                            };
                        }
                    }
                    for s in &a.services {
                        let on = matches!(&*need, Need::Service { service } if *service == s.id);
                        if ui.selectable_label(on, &s.name).clicked() {
                            *need = Need::Service {
                                service: s.id.clone(),
                            };
                        }
                    }
                    let on = matches!(&*need, Need::Appeal { .. });
                    if ui.selectable_label(on, &appeal).clicked() && !on {
                        *need = Need::Appeal { amount: 10 };
                    }
                });
            if let Need::Good { percent, .. } = need {
                drag(ui, percent, limits::NEED);
                ui.weak("% of a month's use, in the house");
            }
            if let Need::Appeal { amount } = need {
                drag(ui, amount, limits::APPEAL_NEED);
                ui.weak("from the buildings around it, all added up");
            }
            if ui.button("Remove").clicked() {
                gone = Some(i);
            }
        });
    }
    if let Some(i) = gone {
        needs.remove(i);
    }
    if ui.button("Add need").clicked() {
        needs.push(Need::Good {
            good: first_id(&a.goods),
            percent: 20,
        });
    }
}

fn look(ui: &mut Ui, id: &str, look: &mut Look, size: i32, own: &[Picture]) {
    ui.horizontal_wrapped(|ui| {
        ui.vertical(|ui| {
            fields(ui, id, |ui| {
                ui.label("Shape");
                ui.horizontal(|ui| {
                    ui.radio_value(&mut look.shape, Shape::Block, "block");
                    ui.radio_value(&mut look.shape, Shape::Courtyard, "courtyard");
                    ui.radio_value(&mut look.shape, Shape::Field, "field");
                });
                ui.end_row();
                let (walls, roof) = match look.shape {
                    Shape::Field => ("Crops", "Soil"),
                    _ => ("Walls", "Roof"),
                };
                colour(ui, walls, &mut look.walls);
                colour(ui, roof, &mut look.roof);
                number(
                    ui,
                    "Height",
                    &mut look.height,
                    limits::HEIGHT,
                    "tenths of a tile",
                );
                picture(
                    ui,
                    "Picture",
                    &mut look.sprite,
                    own,
                    pictures::of_buildings(),
                );
            });
        });
        ui.vertical(|ui| {
            ui.push_id(id, |ui| {
                if !pictures::preview(ui, own, &look.sprite, Some(size)) {
                    preview(ui, look, size);
                }
            });
        });
    });
}

/// Chooses one of the adventure's pictures or the game's, or none. A name that
/// has no picture stays until another is chosen.
fn picture(
    ui: &mut Ui,
    label: &str,
    sprite: &mut String,
    own: &[Picture],
    known: impl Iterator<Item = &'static str>,
) {
    ui.label(label);
    // A picture of the story is not cut out to stand in a town.
    let stands = |p: &Picture| !p.story;
    picture_box(ui, label, sprite, own, stands, known, "none, a plain shape");
    ui.end_row();
}

fn picture_box(
    ui: &mut Ui,
    label: &str,
    sprite: &mut String,
    own: &[Picture],
    fits: impl Fn(&Picture) -> bool,
    known: impl Iterator<Item = &'static str>,
    none: &str,
) {
    let known: Vec<_> = known.collect();
    let now = match sprite.as_str() {
        "" => none.into(),
        name if known.contains(&name) => name.into(),
        id if let Some(i) = find(own, id) => own[i].name.clone(),
        id if id.starts_with(OWN_PICTURE) => "(missing)".into(),
        name => format!("{name} (not in the game)"),
    };
    egui::ComboBox::from_id_salt(label)
        .selected_text(now)
        .show_ui(ui, |ui| {
            ui.selectable_value(sprite, String::new(), none);
            for p in own.iter().filter(|p| fits(p)) {
                ui.selectable_value(sprite, p.id.clone(), &p.name);
            }
            if !own.is_empty() {
                ui.separator();
            }
            for name in known {
                ui.selectable_value(sprite, name.into(), name);
            }
        });
}

/// Gives a picture as many images as its sides and steps need, from those it has.
fn arrange(p: &mut Picture, sides: bool, walk: Option<Walk>) {
    if (sides, walk) == (p.has_sides(), p.walk) || p.files.is_empty() {
        return;
    }
    let (old, before) = (p.files.clone(), p.steps());
    p.walk = walk;
    let steps = p.steps();
    let wanted = (0..if sides { 4 } else { 1 }).flat_map(|side| (0..steps).map(move |s| (side, s)));
    let from =
        |(side, step): (usize, usize)| old[(side * before + step % before) % old.len()].clone();
    p.files = wanted.map(from).collect();
}

fn own_picture(ui: &mut Ui, p: &mut Picture, want: &mut Option<Want>) {
    if p.story {
        fields(ui, "own", |ui| text(ui, "Name", &mut p.name, limits::NAME));
        ui.add_space(8.0);
        let texture = p.files.first().and_then(|f| pictures::file(ui, f));
        match texture {
            Some(t) => ui.add(egui::Image::new(&t).fit_to_exact_size(vec2(560.0, 400.0))),
            None => ui.label("(missing)"),
        };
        if ui.button("Choose image").clicked() {
            *want = Some(Want::Import(Slot::Story(Some(p.id.clone()))));
        }
        ui.weak(
            "A picture of the story. Choose it in About, for a speaker, or on a page of a scene.",
        );
        return;
    }
    fields(ui, "own", |ui| {
        text(ui, "Name", &mut p.name, limits::NAME);
        let after = "% of the width of the building, or of the height of a plain walker. Ground has no size";
        number(ui, "Size", &mut p.size, limits::PICTURE_SIZE, after);
        let (mut sides, mut walks) = (p.has_sides(), p.walk.is_some());
        check(ui, "Sides", &mut sides, "A different image for each side");
        check(
            ui,
            "Walks",
            &mut walks,
            "Several steps, for a figure that walks",
        );
        let mut walk = p.walk.unwrap_or(Walk {
            steps: 8,
            stride: 60,
        });
        if walks {
            number(ui, "Steps", &mut walk.steps, limits::STEPS, "for each side");
            let after = "% of a tile covered by one round of all steps";
            number(ui, "Round", &mut walk.stride, limits::STRIDE, after);
        }
        arrange(p, sides, walks.then_some(walk));
    });
    ui.add_space(8.0);
    const SIDES: [&str; 4] = [
        "As first seen, or walking down and right",
        "Turned once, or walking down and left",
        "Turned twice, or walking up and left",
        "Turned three times, or walking up and right",
    ];
    let steps = p.steps();
    let sides = p.files.len() / steps;
    if p.walk.is_some() {
        pictures::preview(ui, std::slice::from_ref(p), &p.id, None);
    }
    if p.walk.is_some() && sides == 4 {
        if ui.button("Choose one image with all steps").clicked() {
            *want = Some(Want::Import(Slot::Steps {
                id: p.id.clone(),
                side: 0,
                sides,
                steps,
            }));
        }
        ui.weak(format!(
            "It has 4 rows, for the sides in the order below, and {steps} columns, for the steps."
        ));
        ui.add_space(8.0);
    }
    egui::Grid::new("sides").num_columns(2).show(ui, |ui| {
        for side in 0..sides {
            ui.vertical(|ui| {
                ui.set_min_width(290.0);
                if sides > 1 {
                    ui.label(SIDES[side % 4]);
                }
                let area = vec2(260.0, 220.0);
                let now = side * steps + pictures::step(ui, steps);
                match pictures::file(ui, &p.files[now]) {
                    Some(texture) => ui.add(egui::Image::new(&texture).fit_to_exact_size(area)),
                    None => ui.label("(missing)"),
                };
                if p.walk.is_none() {
                    if ui.button("Choose image").clicked() {
                        *want = Some(Want::Import(Slot::Side(p.id.clone(), side)));
                    }
                } else if ui.button("Choose steps").clicked() {
                    *want = Some(Want::Import(Slot::Steps {
                        id: p.id.clone(),
                        side,
                        sides: 1,
                        steps,
                    }));
                }
            });
            if side % 2 == 1 {
                ui.end_row();
            }
        }
    });
    if p.walk.is_some() {
        ui.weak("For one side, choose an image for each step, or one image with all of them side by side.");
        ui.weak("The figure stands in the middle of each step, so leave the same room on both sides of it.");
    }
    ui.add_space(8.0);
    ui.label("Use a PNG with a see-through background. Empty edges are cut off.");
    ui.label(
        "Its lowest edge stands on the nearest corner of the building, or is a walker's feet.",
    );
    if p.walk.is_none() {
        ui.label("A walker with this picture glides. Tick Walks to give it steps.");
    }
    ui.label("Choose it as the picture of a building, a level of a home, or a walker.");
}

/// The same plain block that the game draws while there is no picture.
fn preview(ui: &mut Ui, look: &Look, size: i32) {
    let (area, _) = ui.allocate_exact_size(vec2(180.0, 150.0), egui::Sense::hover());
    let paint = ui.painter_at(area);
    let w = 14.0 * size.clamp(1, 6) as f32;
    let rise = look.height.clamp(0, 60) as f32 * 0.0613 * 28.0;
    let base = Pos2::new(area.center().x, area.bottom() - 6.0 - w / 2.0);
    let at = |u: f32, v: f32, up: f32| {
        Pos2::new(base.x + (u - v) * w / 2.0, base.y + (u + v) * w / 4.0 - up)
    };
    let dark = |[r, g, b]: Colour, f: f32| {
        let [r, g, b] = [r, g, b].map(|c| (f32::from(c) * f) as u8);
        Color32::from_rgb(r, g, b)
    };
    let face = |points: Vec<Pos2>, fill: Color32| {
        paint.add(egui::Shape::convex_polygon(
            points,
            fill,
            egui::Stroke::NONE,
        ));
    };
    let square = |s: f32, up: f32| vec![at(-s, -s, up), at(s, -s, up), at(s, s, up), at(-s, s, up)];
    face(
        vec![
            at(-1., 1., 0.),
            at(1., 1., 0.),
            at(1., 1., rise),
            at(-1., 1., rise),
        ],
        dark(look.walls, 0.95),
    );
    face(
        vec![
            at(1., 1., 0.),
            at(1., -1., 0.),
            at(1., -1., rise),
            at(1., 1., rise),
        ],
        dark(look.walls, 0.72),
    );
    face(square(1.0, rise), dark(look.roof, 1.0));
    match look.shape {
        Shape::Block => {}
        Shape::Courtyard => face(square(0.5, rise), dark(look.walls, 0.8)),
        Shape::Field => {
            for i in 0..8 {
                let (from, to) = (i as f32 * 0.25 - 1.0, i as f32 * 0.25 - 0.85);
                face(
                    vec![
                        at(from, -1., rise),
                        at(to, -1., rise),
                        at(to, 1., rise),
                        at(from, 1., rise),
                    ],
                    dark(look.walls, 1.0),
                );
            }
        }
    }
}

/// What goals choose from.
struct Known<'a> {
    services: &'a [Service],
    buildings: &'a [Building],
    goods: &'a [Good],
    gods: &'a [God],
    heroes: &'a [Hero],
    monsters: &'a [Monster],
    cities: &'a [City],
    troops: &'a [Troop],
    invasions: &'a [Invasion],
    currency: &'a str,
}

impl<'a> Known<'a> {
    fn of(a: &'a Adventure) -> Self {
        Known {
            services: &a.services,
            buildings: &a.buildings,
            goods: &a.goods,
            gods: &a.gods,
            heroes: &a.heroes,
            monsters: &a.monsters,
            cities: &a.cities,
            troops: &a.troops,
            invasions: &a.invasions,
            currency: &a.rules.currency,
        }
    }
}

fn goals(ui: &mut Ui, a: &mut Adventure) {
    ui.heading("Goals");
    ui.weak(match a.chapters.is_empty() {
        true => "The player wins when all of them are met at once. Leave it empty for a sandbox.",
        false => "These end the first chapter. The next one begins, in the same town, when all of them are met at once.",
    });
    // The lists they choose from are read while they are written.
    let (mut goals, mut months) = (std::mem::take(&mut a.goals), a.rules.months);
    goal_list(ui, &mut goals, &mut months, &Known::of(a));
    (a.goals, a.rules.months) = (goals, months);
}

/// The goals themselves, and a button for one more.
fn goal_rows(ui: &mut Ui, goals: &mut Vec<Goal>, known: &Known, add: &str) {
    let mut gone = None;
    for (i, g) in goals.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            goal(ui, ("goal", i), g, known);
            if ui.button("Remove").clicked() {
                gone = Some(i);
            }
        });
    }
    if let Some(i) = gone {
        goals.remove(i);
    }
    ui.add_space(8.0);
    if can(ui, goals.len() < limits::LIST, add) {
        goals.push(Goal::People { count: 100 });
    }
}

fn goal_list(ui: &mut Ui, goals: &mut Vec<Goal>, months: &mut Option<i32>, known: &Known) {
    goal_rows(ui, goals, known, "Add a goal");
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        let mut limited = months.is_some();
        if ui.checkbox(&mut limited, "Time limit").changed() {
            *months = limited.then_some(24);
        }
        if let Some(months) = months {
            drag(ui, months, limits::MONTHS);
            ui.label("months");
        }
    });
}

fn hints(ui: &mut Ui, a: &mut Adventure) {
    ui.heading("Hints");
    if !a.chapters.is_empty() {
        ui.weak("These are for the first chapter.");
    }
    let mut hints = std::mem::take(&mut a.hints);
    hint_list(ui, &mut hints, &Known::of(a));
    a.hints = hints;
}

fn hint_list(ui: &mut Ui, hints: &mut Vec<Hint>, known: &Known) {
    ui.weak("Shown one at a time, in this order. Each goes away once what follows \"until\" has been reached. Leave it empty for no help.");
    // What was clicked: the hint, and where it goes. None removes it.
    let mut moved: Option<(usize, Option<usize>)> = None;
    let count = hints.len();
    for (i, hint) in hints.iter_mut().enumerate() {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.strong(format!("Hint {}", i + 1));
            if can(ui, i > 0, "Up") {
                moved = Some((i, Some(i - 1)));
            }
            if can(ui, i + 1 < count, "Down") {
                moved = Some((i, Some(i + 1)));
            }
            if ui.button("Remove").clicked() {
                moved = Some((i, None));
            }
        });
        let edit = egui::TextEdit::multiline(&mut hint.text).desired_rows(2);
        ui.add(edit.desired_width(520.0));
        length(ui, &hint.text, limits::DESCRIPTION);
        ui.horizontal(|ui| {
            ui.label("until");
            goal(ui, ("hint", i), &mut hint.until, known);
        });
    }
    match moved {
        Some((i, Some(to))) => hints.swap(i, to),
        Some((i, None)) => drop(hints.remove(i)),
        None => {}
    }
    ui.add_space(8.0);
    if can(ui, count < limits::LIST, "Add a hint") {
        hints.push(Hint {
            text: String::new(),
            until: Goal::Buildings {
                building: first_id(known.buildings),
                count: 1,
            },
        });
    }
}

fn chapter(ui: &mut Ui, c: &mut Chapter, a: &mut Adventure, want: &mut Option<Want>) {
    ui.weak("Begins in the same town once the goals of the part before it are met.");
    fields(ui, "chapter", |ui| {
        text(ui, "Name", &mut c.name, limits::NAME);
        long_text(ui, "What it says", &mut c.text);
        ui.label("Voice");
        let words = Words::Chapter(c.id.clone());
        voice::voice(ui, &mut c.voice, &c.text, words, want);
        ui.end_row();
        pick_many(ui, "New to build", &mut c.buildings, &a.buildings);
        pick_optional(ui, "Opens with", &mut c.scene, &a.scenes, "no scene");
    });
    ui.weak("Buildings ticked here cannot be built before this chapter.");
    ui.add_space(12.0);
    ui.strong("What it does as it begins");
    ui.push_id("effects", |ui| effects(ui, &mut c.effects, a));
    ui.add_space(12.0);
    ui.strong("Goals");
    goal_list(ui, &mut c.goals, &mut c.months, &Known::of(a));
    ui.horizontal(|ui| {
        let mut hold = c.sustain.is_some();
        if ui.checkbox(&mut hold, "Hold all goals").changed() {
            c.sustain = hold.then_some(1);
        }
        if let Some(n) = &mut c.sustain {
            drag(ui, n, limits::MONTHS);
            ui.label("consecutive months");
        }
    });
    let mut award = c.mastery.is_some();
    if ui.checkbox(&mut award, "Optional mastery").changed() {
        c.mastery = award.then_some(Goal::People { count: 100 });
    }
    if let Some(g) = &mut c.mastery {
        ui.horizontal(|ui| goal(ui, ("mastery", 0), g, &Known::of(a)));
    }
    ui.add_space(12.0);
    ui.strong("Hints");
    hint_list(ui, &mut c.hints, &Known::of(a));
    ui.separator();
    ui.strong("Colony choices");
    ui.weak("The capital waits while the player meets these goals on one island. Add a following chapter for the return. Swap maps to paint an island, then swap back.");
    let mut remove = None;
    for (i, island) in c.colonies.iter_mut().enumerate() {
        ui.push_id(("island", i), |ui| {
            ui.heading(format!(
                "Island {} · {} × {}",
                i + 1,
                island.map.size(),
                island.map.size()
            ));
            fields(ui, "colony", |ui| {
                text(ui, "Island", &mut island.name, limits::NAME);
                long_text(ui, "Description", &mut island.text);
                number(
                    ui,
                    "Starting funds",
                    &mut island.money,
                    limits::MONEY,
                    &a.rules.currency,
                );
            });
            ui.horizontal(|ui| {
                if ui.button("Swap with town map").clicked() {
                    std::mem::swap(&mut island.map, &mut a.map);
                }
                if ui.button("Remove island").clicked() {
                    remove = Some(i);
                }
            });
            ui.label("Reward on return");
            effects(ui, &mut island.rewards, a);
        });
    }
    if let Some(i) = remove {
        c.colonies.remove(i);
    }
    if can(ui, c.colonies.len() < 4, "Add island from current map") {
        c.colonies.push(content::Colony {
            name: format!("Island {}", c.colonies.len() + 1),
            text: String::new(),
            money: a.rules.money,
            map: a.map.clone(),
            rewards: vec![],
        });
    }
}

fn event(ui: &mut Ui, e: &mut Event, a: &Adventure) {
    fields(ui, "event", |ui| {
        text(ui, "Name", &mut e.name, limits::NAME);
        long_text(ui, "What it says", &mut e.text);
        ui.label("Happens");
        ui.horizontal(|ui| when(ui, &mut e.when, a));
        ui.end_row();
        ui.label("During");
        let name = |id: &Option<String>| match id {
            None => "the whole game",
            Some(id) => find(&a.chapters, id).map_or("(missing)", |i| &a.chapters[i].name),
        };
        let shown = name(&e.chapter).to_string();
        egui::ComboBox::from_id_salt("during")
            .selected_text(shown)
            .show_ui(ui, |ui| {
                let chapters = a.chapters.iter().map(|c| Some(c.id.clone()));
                for id in std::iter::once(None).chain(chapters) {
                    let text = name(&id).to_string();
                    ui.selectable_value(&mut e.chapter, id, text);
                }
            });
        ui.end_row();
        pick_optional(ui, "Told by", &mut e.scene, &a.scenes, "no scene");
        let usual = "the sound of any event";
        sounds::choice(ui, "Sounds like", &mut e.sound, a, usual);
    });
    ui.add_space(8.0);
    ui.strong(match e.ask {
        Some(_) => "What agreeing does",
        None => "What it does",
    });
    ui.push_id("effects", |ui| effects(ui, &mut e.effects, a));
    ui.add_space(8.0);
    let new = || Ask {
        days: 30,
        refused: Vec::new(),
    };
    part(ui, "Ask the player first", &mut e.ask, new, |ui, ask| {
        fields(ui, "ask", |ui| {
            number(ui, "Time to answer", &mut ask.days, limits::DAYS, "days");
        });
        ui.strong("What refusing does");
        effects(ui, &mut ask.refused, a);
        ui.weak("Not answering in time is refusing. The player can only agree with enough money and goods in stores.");
    });
    ui.add_space(8.0);
    ui.weak("The player always sees what it does, below your words. Amounts below 0 are taken away. If the player is not asked, no more is taken than there is.");
}

/// The ways for an event to come about, and their numbers.
fn when(ui: &mut Ui, when: &mut When, a: &Adventure) {
    let kinds = [
        (
            "in a month",
            When::Month {
                month: 3,
                every: None,
            },
        ),
        (
            "once this is reached",
            When::Reached {
                goal: Goal::People { count: 100 },
            },
        ),
        ("once there is less money than", When::Poor { below: 100 }),
        (
            "by chance",
            When::Chance {
                percent: 10,
                from: 3,
            },
        ),
        (
            "while a god is displeased",
            When::Displeased {
                god: first_id(&a.gods),
                below: 25,
                percent: 20,
            },
        ),
        (
            "while people are unhappy",
            When::Unhappy {
                below: 30,
                percent: 20,
            },
        ),
        (
            "while a city is hostile",
            When::Hostile {
                city: first_id(&a.cities),
                below: 30,
                percent: 20,
            },
        ),
    ];
    choose(ui, "when", when, kinds);
    match when {
        When::Month { month, every } => {
            drag(ui, month, limits::MONTHS);
            ui.weak("(the first is 1)");
            let mut again = every.is_some();
            if ui.checkbox(&mut again, "and again every").changed() {
                *every = again.then_some(12);
            }
            if let Some(every) = every {
                drag(ui, every, limits::MONTHS);
                ui.label("months");
            }
        }
        When::Reached { goal: g } => {
            goal(ui, ("event", 0), g, &Known::of(a));
        }
        When::Poor { below } => {
            drag(ui, below, limits::MONEY);
            ui.label(&a.rules.currency);
        }
        When::Chance { percent, from } => {
            drag(ui, percent, limits::PERCENT);
            ui.label("times out of 100, each month from month");
            drag(ui, from, limits::MONTHS);
        }
        When::Displeased {
            god,
            below,
            percent,
        } => {
            pick(ui, "whose", god, &a.gods);
            ui.label("below");
            drag(ui, below, limits::PERCENT);
            ui.label("favour,");
            drag(ui, percent, limits::PERCENT);
            ui.label("times out of 100 each month");
        }
        When::Hostile {
            city,
            below,
            percent,
        } => {
            pick(ui, "whose", city, &a.cities);
            ui.label("below");
            drag(ui, below, limits::PERCENT);
            ui.label("standing,");
            drag(ui, percent, limits::PERCENT);
            ui.label("times out of 100 each month");
        }
        When::Unhappy { below, percent } => {
            ui.label("with a mood below");
            drag(ui, below, limits::PERCENT);
            drag(ui, percent, limits::PERCENT);
            ui.label("times out of 100 each month");
        }
    }
}

fn effects(ui: &mut Ui, effects: &mut Vec<Effect>, a: &Adventure) {
    let mut gone = None;
    for (i, e) in effects.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.horizontal(|ui| {
                effect(ui, e, a);
                if ui.button("Remove").clicked() {
                    gone = Some(i);
                }
            });
            // Too many to stand on the same line.
            if let Effect::Output { buildings, .. } = e {
                let makers: Vec<Building> = a
                    .buildings
                    .iter()
                    .filter(|b| b.makes.is_some())
                    .cloned()
                    .collect();
                fields(ui, "of", |ui| pick_many(ui, "Of", buildings, &makers));
            } else if let Effect::Price { buildings, .. } = e {
                fields(ui, "of", |ui| pick_many(ui, "Of", buildings, &a.buildings));
            }
        });
    }
    if let Some(i) = gone {
        effects.remove(i);
    }
    if can(ui, effects.len() < limits::LIST, "Add an effect") {
        effects.push(Effect::Money { amount: 100 });
    }
}

fn effect(ui: &mut Ui, effect: &mut Effect, a: &Adventure) {
    let kinds = [
        ("Money", Effect::Money { amount: 100 }),
        (
            "Goods",
            Effect::Goods {
                good: first_id(&a.goods),
                amount: 20,
            },
        ),
        (
            "Speed of making goods",
            Effect::Output {
                buildings: Vec::new(),
                percent: 50,
                months: 1,
            },
        ),
        (
            "Price of buildings",
            Effect::Price {
                buildings: Vec::new(),
                percent: 50,
                months: 1,
            },
        ),
        ("Settlers", Effect::Settlers { people: 20 }),
        (
            "Favour of a god",
            Effect::Favour {
                god: first_id(&a.gods),
                change: 10,
            },
        ),
        (
            "Standing with a city",
            Effect::Standing {
                city: first_id(&a.cities),
                change: 10,
            },
        ),
        (
            "Monster",
            Effect::Monster {
                monster: first_id(&a.monsters),
            },
        ),
        ("Mood", Effect::Mood { change: 5 }),
        ("People move away", Effect::Leave { percent: 10 }),
        (
            "Hazard",
            Effect::Strike {
                hazard: first_id(&a.hazards),
                buildings: 1,
            },
        ),
        (
            "Invasion",
            Effect::Invasion {
                invasion: first_id(&a.invasions),
            },
        ),
        ("Buildings wrecked", Effect::Wreck { buildings: 1 }),
    ];
    choose(ui, "effect", effect, kinds);
    match effect {
        Effect::Money { amount } => {
            drag(ui, amount, limits::MONEY_CHANGE);
            ui.label(&a.rules.currency);
        }
        Effect::Goods { good, amount } => {
            drag(ui, amount, limits::GOODS_CHANGE);
            pick(ui, "good", good, &a.goods);
            ui.weak("in stores");
        }
        Effect::Output {
            percent, months, ..
        }
        | Effect::Price {
            percent, months, ..
        } => {
            drag(ui, percent, limits::CHANGE);
            ui.label("% of the usual, for");
            drag(ui, months, limits::MONTHS);
            ui.label("months");
        }
        Effect::Settlers { people } => {
            drag(ui, people, limits::AMOUNT);
            ui.weak("people, as far as homes have room");
        }
        Effect::Favour { god, change } => {
            drag(ui, change, limits::FAVOUR_CHANGE);
            ui.label("with");
            pick(ui, "god", god, &a.gods);
        }
        Effect::Standing { city, change } => {
            drag(ui, change, limits::FAVOUR_CHANGE);
            ui.label("with");
            pick(ui, "city", city, &a.cities);
        }
        Effect::Monster { monster } => {
            pick(ui, "monster", monster, &a.monsters);
            ui.label("comes to the town");
        }
        Effect::Invasion { invasion } => {
            pick(ui, "invasion", invasion, &a.invasions);
            ui.label("sets out");
        }
        Effect::Wreck { buildings } => {
            drag(ui, buildings, limits::STRUCK);
        }
        Effect::Mood { change } => {
            drag(ui, change, limits::FAVOUR_CHANGE);
        }
        Effect::Leave { percent } => {
            drag(ui, percent, limits::PERCENT);
            ui.label("of 100 people in every home");
        }
        Effect::Strike { hazard, buildings } => {
            pick(ui, "hazard", hazard, &a.hazards);
            ui.label("strikes");
            drag(ui, buildings, limits::STRUCK);
            ui.label("buildings");
        }
    }
}

/// Picks what kind of thing it is. Another kind starts with its own numbers.
fn choose<T, const N: usize>(
    ui: &mut Ui,
    salt: impl egui::AsIdSalt,
    value: &mut T,
    kinds: [(&str, T); N],
) {
    let same = |a: &T, b: &T| std::mem::discriminant(a) == std::mem::discriminant(b);
    let name = kinds.iter().find(|(_, k)| same(k, value));
    egui::ComboBox::from_id_salt(salt)
        .selected_text(name.map_or("", |k| k.0))
        .show_ui(ui, |ui| {
            for (name, kind) in kinds {
                let now = same(&kind, value);
                if ui.selectable_label(now, name).clicked() && !now {
                    *value = kind;
                }
            }
        });
}

/// A button that can only be clicked when `allowed`.
fn can(ui: &mut Ui, allowed: bool, text: &str) -> bool {
    ui.add_enabled(allowed, egui::Button::new(text)).clicked()
}

/// What kind of goal it is, and its numbers.
fn goal(ui: &mut Ui, salt: (&str, usize), goal: &mut Goal, known: &Known) {
    let &Known {
        services,
        buildings,
        goods,
        gods,
        heroes,
        monsters,
        cities,
        troops,
        invasions,
        currency,
    } = known;
    let homes: Vec<Building> = buildings
        .iter()
        .filter(|b| b.home.is_some())
        .cloned()
        .collect();
    let count = 10;
    let kinds = [
        ("People", Goal::People { count: 100 }),
        ("Money", Goal::Money { amount: 1000 }),
        (
            "Goods exported",
            Goal::Exported {
                good: first_id(goods),
                amount: 100,
            },
        ),
        (
            "Residents by level",
            Goal::Residents {
                building: first_id(&homes),
                level: 0,
                count,
            },
        ),
        (
            "Homes",
            Goal::Homes {
                building: first_id(&homes),
                level: 0,
                count,
            },
        ),
        (
            "Goods produced",
            Goal::Produced {
                good: first_id(goods),
                amount: 100,
            },
        ),
        (
            "Goods in stores",
            Goal::Stored {
                good: first_id(goods),
                amount: 100,
            },
        ),
        (
            "Working buildings",
            Goal::Working {
                building: first_id(buildings),
                count: 1,
            },
        ),
        (
            "Buildings",
            Goal::Buildings {
                building: first_id(buildings),
                count: 1,
            },
        ),
        (
            "Favour of a god",
            Goal::Favour {
                god: first_id(gods),
                amount: 60,
            },
        ),
        (
            "A hero",
            Goal::Hero {
                hero: first_id(heroes),
            },
        ),
        (
            "Monsters beaten",
            Goal::Beaten {
                monster: first_id(monsters),
                count: 1,
            },
        ),
        (
            "Residents served",
            Goal::Served {
                service: first_id(services),
                count,
            },
        ),
        (
            "Deliveries received",
            Goal::Shipments {
                city: first_id(cities),
                count: 3,
            },
        ),
        (
            "Trade surplus",
            Goal::TradeSurplus {
                city: first_id(cities),
                amount: 100,
            },
        ),
        (
            "A city",
            Goal::Joined {
                city: first_id(cities),
            },
        ),
        (
            "Soldiers",
            Goal::Soldiers {
                troop: first_id(troops),
                count,
            },
        ),
        (
            "Invasions beaten",
            Goal::Repelled {
                invasion: first_id(invasions),
                count: 1,
            },
        ),
        (
            "Rule over a city",
            Goal::Ruled {
                city: first_id(cities),
            },
        ),
    ];
    choose(ui, (salt, "kind"), goal, kinds);
    match goal {
        Goal::People { count } => {
            drag(ui, count, limits::COUNT);
            ui.label("people");
        }
        Goal::Money { amount } => {
            drag(ui, amount, limits::COUNT);
            ui.label(currency);
        }
        Goal::Residents {
            building,
            level,
            count,
        }
        | Goal::Homes {
            building,
            level,
            count,
        } => {
            drag(ui, count, limits::COUNT);
            pick(ui, (salt, "home"), building, &homes);
            let home = homes.iter().find(|b| b.id == *building);
            let levels = home.and_then(|b| b.home.as_ref()).map(|h| &h.levels);
            let name = levels.and_then(|l| l.get(*level));
            ui.label("at");
            egui::ComboBox::from_id_salt((salt, "level"))
                .selected_text(name.map_or("(missing)", |l| &l.name))
                .show_ui(ui, |ui| {
                    for (n, l) in levels.into_iter().flatten().enumerate() {
                        ui.selectable_value(level, n, &l.name);
                    }
                });
            ui.label("or better");
        }
        Goal::Exported { good, amount } => {
            drag(ui, amount, limits::COUNT);
            pick(ui, (salt, "good"), good, goods);
            ui.label("exported");
        }
        Goal::Produced { good, amount } => {
            drag(ui, amount, limits::COUNT);
            pick(ui, (salt, "good"), good, goods);
            ui.label("made this chapter");
        }
        Goal::Stored { good, amount } => {
            drag(ui, amount, limits::COUNT);
            pick(ui, (salt, "good"), good, goods);
            ui.label("in stores");
        }
        Goal::Working { building, count } | Goal::Buildings { building, count } => {
            drag(ui, count, limits::COUNT);
            pick(ui, (salt, "building"), building, buildings);
            ui.label("joined to the road");
        }
        Goal::Favour { god, amount } => {
            drag(ui, amount, limits::PERCENT);
            pick(ui, (salt, "god"), god, gods);
            ui.label("favour");
        }
        Goal::Hero { hero } => {
            pick(ui, (salt, "hero"), hero, heroes);
            ui.label("in the town");
        }
        Goal::Beaten { monster, count } => {
            drag(ui, count, limits::COUNT);
            pick(ui, (salt, "monster"), monster, monsters);
            ui.label("beaten");
        }
        Goal::Soldiers { troop, count } => {
            drag(ui, count, limits::COUNT);
            pick(ui, (salt, "troop"), troop, troops);
            ui.label("to call on");
        }
        Goal::Repelled { invasion, count } => {
            drag(ui, count, limits::COUNT);
            pick(ui, (salt, "invasion"), invasion, invasions);
            ui.label("beaten back");
        }
        Goal::Ruled { city } => {
            pick(ui, (salt, "ruled"), city, cities);
            ui.label("ruled by the town");
        }
        Goal::Served { service, count } => {
            drag(ui, count, limits::COUNT);
            pick(ui, (salt, "service"), service, services);
            ui.label("residents receiving service");
        }
        Goal::Shipments { city, count } => {
            drag(ui, count, limits::COUNT);
            pick(ui, (salt, "delivery"), city, cities);
            ui.label("deliveries this chapter");
        }
        Goal::TradeSurplus { city, amount } => {
            drag(ui, amount, limits::COUNT);
            pick(ui, (salt, "partner"), city, cities);
            ui.label("net sales this chapter");
        }
        Goal::Joined { city } => {
            pick(ui, (salt, "city"), city, cities);
            ui.label("traded with or founded");
        }
    }
}
