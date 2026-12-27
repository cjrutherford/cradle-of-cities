//! What a creator does with the pointer and the keyboard: numbers, lists, goals
//! and the map.

use super::*;
use content::{Goal, Voice};

pub(super) type Tile = (i32, i32);

impl Screen {
    /// Words left of this are in the list of parts, not in the form. It is as
    /// wide as the longest name in it.
    pub(super) fn list(&self) -> f32 {
        let list = egui::containers::panel::PanelState::load(&self.ctx, "parts".into());
        list.expect("the list of parts").outer_rect.right()
    }

    /// Right of the nth of these words, as far as its number or its box.
    pub(super) fn beside(&self, word: &str, n: usize, right: f32, down: f32) -> Pos2 {
        let all = self.all(word).into_iter().filter(|p| p.x > self.list());
        let at = all
            .clone()
            .nth(n)
            .unwrap_or_else(|| panic!("no {word:?} {n}"));
        at + vec2(right, down)
    }

    /// Writes over the first number that follows the nth of these words.
    pub(super) fn number(&mut self, word: &str, n: usize, value: i32) {
        let from = self.beside(word, n, 0.0, 0.0);
        let numbers = self.numbers();
        let beside = numbers
            .iter()
            .filter(|p| (p.y - from.y).abs() < 10.0 && p.x > from.x);
        let at = beside.min_by(|a, b| a.x.total_cmp(&b.x));
        self.click_at(*at.unwrap_or_else(|| panic!("no number after {word:?} {n}")));
        self.write(&value.to_string());
        self.key(Key::Enter, Modifiers::NONE);
        self.settle();
    }

    pub(super) fn numbers(&self) -> Vec<Pos2> {
        let text = |shape: &Shape| match shape {
            Shape::Text(t) if t.galley.text().parse::<i32>().is_ok() => {
                Some(t.visual_bounding_rect().center())
            }
            _ => None,
        };
        fn flat<'a>(shape: &'a Shape, all: &mut Vec<&'a Shape>) {
            match shape {
                Shape::Vec(shapes) => shapes.iter().for_each(|s| flat(s, all)),
                other => all.push(other),
            }
        }
        let mut all = Vec::new();
        self.shapes.iter().for_each(|s| flat(s, &mut all));
        all.into_iter().filter_map(text).collect()
    }

    /// Opens the nth box that shows `now` and picks another entry.
    pub(super) fn choose(&mut self, now: &str, n: usize, other: &str) {
        self.click_at(self.beside(now, n, 0.0, 0.0));
        let last = self.all(other).len() - 1;
        self.click_nth(other, last);
    }

    pub(super) fn fill(&mut self, name: &str, value: &str) {
        self.click_at(self.beside(name, 0, 150.0, 0.0));
        self.write(value);
    }

    pub(super) fn appeal(&mut self, amount: i32, reach: i32) {
        self.click("It changes the appeal of what is near");
        self.number("Appeal", 0, amount);
        self.number("Reaches", 0, reach);
    }

    pub(super) fn click_last(&mut self, word: &str) {
        self.click_nth(word, self.all(word).len() - 1);
    }

    /// Brings in the voice for the words written last, if they have one.
    pub(super) fn voice(&mut self, wanted: &Option<Voice>) {
        let Some(wanted) = wanted else { return };
        self.click_last("Bring in a voice");
        let Some(Want::Voice(words, says)) = self.editor.want.take() else {
            panic!("nothing asked for a voice");
        };
        assert_eq!(says, wanted.says);
        let bytes = app::sound::shipped()[&wanted.file].to_vec();
        let recorded = ("voice.ogg".into(), package::sound::prepare(bytes));
        self.editor.voice(&words, says, recorded);
        self.settle();
        assert_eq!(self.editor.notice, "");
    }

    /// Adds a hint. What it waits for is people, homes or a building.
    pub(super) fn hint(&mut self, text: &str, until: Goal) {
        self.click("Add a hint");
        let row = format!("Hint {}", self.count("Hint "));
        self.click_at(self.beside(&row, 0, 60.0, 30.0));
        self.write(text);
        let nth = self.count("Hint ") - 1;
        let row = self.beside("until", nth, 0.0, 0.0).y;
        self.set_goal(row, "Buildings", until.clone());
        let hints = match self.editor.place {
            Place::Chapter(i) => &self.a().chapters[i].hints,
            _ => &self.a().hints,
        };
        let text = text.to_string();
        assert_eq!(hints.last(), Some(&content::Hint { text, until }));
    }

    pub(super) fn count(&self, word: &str) -> usize {
        (1..)
            .take_while(|n| self.sees(&format!("{word}{n}")))
            .count()
    }

    pub(super) fn add_goal(&mut self, goal: Goal) {
        let shown = self.all("people");
        let before = shown.iter().filter(|p| p.x > self.list()).count();
        self.click("Add a goal");
        let row = self.beside("people", before, 0.0, 0.0).y;
        self.set_goal(row, "People", goal.clone());
        let goals = match self.editor.place {
            Place::Chapter(i) => &self.a().chapters[i].goals,
            _ => &self.a().goals,
        };
        assert_eq!(goals.last(), Some(&goal));
    }

    /// The word in this row of the form, not in the list to its left.
    pub(super) fn in_row(&self, row: f32, word: &str) -> usize {
        let all = self.all(word);
        let mut all = all.iter().filter(|p| p.x > self.list());
        let at = all.position(|p| (p.y - row).abs() < 10.0);
        at.unwrap_or_else(|| panic!("no {word:?} in the row"))
    }

    pub(super) fn set_goal(&mut self, row: f32, now: &str, goal: Goal) {
        let kind = match &goal {
            Goal::People { .. } => "People",
            Goal::Money { .. } => "Money",
            Goal::Residents { .. } => "Residents by level",
            Goal::Homes { .. } => "Homes",
            Goal::Exported { .. } => "Goods exported",
            Goal::Produced { .. } => "Goods produced",
            Goal::Stored { .. } => "Goods in stores",
            Goal::Working { .. } => "Working buildings",
            Goal::Buildings { .. } => "Buildings",
            Goal::Favour { .. } => "Favour of a god",
            Goal::Hero { .. } => "A hero",
            Goal::Beaten { .. } => "Monsters beaten",
            Goal::Served { .. } => "Residents served",
            Goal::Shipments { .. } => "Deliveries received",
            Goal::TradeSurplus { .. } => "Trade surplus",
            Goal::Joined { .. } => "A city",
            Goal::Soldiers { .. } => "Soldiers",
            Goal::Repelled { .. } => "Invasions beaten",
            Goal::Ruled { .. } => "Rule over a city",
        };
        if kind != now {
            self.choose(now, self.in_row(row, now), kind);
        }
        let goods = self.a().goods.clone();
        let buildings = self.a().buildings.clone();
        // From the first one, which a new goal begins with.
        let named = |screen: &mut Self, names: Vec<String>, to: usize| {
            if to > 0 {
                let first = &names[0];
                screen.choose(first, screen.in_row(row, first), &names[to]);
            }
        };
        fn names<T: content::Named>(list: &[T]) -> Vec<String> {
            list.iter().map(|t| t.name().to_string()).collect()
        }
        match goal {
            Goal::Favour { god, amount } => {
                self.number(kind, self.in_row(row, kind), amount);
                let gods = &self.a().gods;
                let (all, to) = (names(gods), find(gods, &god).unwrap());
                named(self, all, to);
            }
            Goal::Hero { hero } => {
                let heroes = &self.a().heroes;
                let (all, to) = (names(heroes), find(heroes, &hero).unwrap());
                named(self, all, to);
            }
            Goal::Beaten { monster, count } => {
                self.number(kind, self.in_row(row, kind), count);
                let monsters = &self.a().monsters;
                let (all, to) = (names(monsters), find(monsters, &monster).unwrap());
                named(self, all, to);
            }
            Goal::Soldiers { troop, count } => {
                self.number(kind, self.in_row(row, kind), count);
                let troops = &self.a().troops;
                let (all, to) = (names(troops), find(troops, &troop).unwrap());
                named(self, all, to);
            }
            Goal::Repelled { invasion, count } => {
                self.number(kind, self.in_row(row, kind), count);
                let invasions = &self.a().invasions;
                let (all, to) = (names(invasions), find(invasions, &invasion).unwrap());
                named(self, all, to);
            }
            Goal::Served { service, count } => {
                self.number(kind, self.in_row(row, kind), count);
                let services = &self.a().services;
                let (all, to) = (names(services), find(services, &service).unwrap());
                named(self, all, to);
            }
            Goal::Shipments {
                city,
                count: amount,
            }
            | Goal::TradeSurplus { city, amount } => {
                self.number(kind, self.in_row(row, kind), amount);
                let cities = &self.a().cities;
                let (all, to) = (names(cities), find(cities, &city).unwrap());
                named(self, all, to);
            }
            Goal::Joined { city } | Goal::Ruled { city } => {
                let cities = &self.a().cities;
                let (all, to) = (names(cities), find(cities, &city).unwrap());
                named(self, all, to);
            }
            Goal::People { count } | Goal::Money { amount: count } => {
                self.number(kind, self.in_row(row, kind), count);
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
                self.number(kind, self.in_row(row, kind), count);
                let first = buildings.iter().find(|b| b.home.is_some()).unwrap();
                let home = &buildings[find(&buildings, &building).unwrap()];
                if home.id != first.id {
                    self.choose(&first.name, self.in_row(row, &first.name), &home.name);
                }
                let names = &home.home.as_ref().unwrap().levels;
                self.choose(
                    &names[0].name,
                    self.in_row(row, &names[0].name),
                    &names[level].name,
                );
            }
            Goal::Exported { good, amount }
            | Goal::Produced { good, amount }
            | Goal::Stored { good, amount } => {
                self.number(kind, self.in_row(row, kind), amount);
                let to = find(&goods, &good).unwrap();
                if to > 0 {
                    let first = &goods[0].name;
                    self.choose(first, self.in_row(row, first), &goods[to].name);
                }
            }
            Goal::Working { building, count } | Goal::Buildings { building, count } => {
                if count != 1 {
                    self.number(kind, self.in_row(row, kind), count);
                }
                let to = find(&buildings, &building).unwrap();
                if to > 0 {
                    let first = &buildings[0].name;
                    self.choose(first, self.in_row(row, first), &buildings[to].name);
                }
            }
        }
    }

    // ---- The map ----

    /// The map that is open.
    pub(super) fn map(&self) -> &content::Map {
        match self.editor.place {
            Place::Battlefield(i) => &self.a().battlefields[i].map,
            _ => &self.a().map,
        }
    }

    /// Where the middle of this tile is drawn.
    pub(super) fn tile(&self, (x, y): Tile) -> Pos2 {
        fn corners(shape: &Shape) -> Option<[Pos2; 3]> {
            match shape {
                Shape::Mesh(m)
                    if m.vertices.len() == 4 && m.texture_id != egui::TextureId::default() =>
                {
                    Some([0, 1, 3].map(|i| m.vertices[i].pos))
                }
                Shape::Vec(shapes) => shapes.iter().find_map(corners),
                _ => None,
            }
        }
        let size = self.map().size() as f32;
        let [top, right, left] = self.shapes.iter().find_map(corners).expect("the map");
        let (x, y) = ((x as f32 + 0.5) / size, (y as f32 + 0.5) / size);
        top + (right - top) * x + (left - top) * y
    }

    pub(super) fn tool(&mut self, name: &str) {
        self.click_at(self.beside(name, 0, 0.0, 0.0));
    }

    /// Draws with the chosen tool through these tiles.
    pub(super) fn stroke(&mut self, tiles: &[Tile]) {
        let points: Vec<Pos2> = tiles.iter().map(|&t| self.tile(t)).collect();
        self.frame(vec![Event::PointerMoved(points[0])], Modifiers::NONE);
        self.press(points[0], true);
        for &point in &points {
            self.frame(vec![Event::PointerMoved(point)], Modifiers::NONE);
        }
        self.press(points[points.len() - 1], false);
        self.settle();
    }
}
