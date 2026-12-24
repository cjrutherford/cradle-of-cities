//! Battlefields and formations.

use super::{Entry, Place, Report};
use crate::{Map, Mode, limits};

type Tile = (i32, i32);

/// Everywhere one can walk to from here, going straight. Soldiers can do no less.
fn within_reach(map: &Map, from: Tile, climb: i32, open: impl Fn(Tile) -> bool) -> Vec<bool> {
    let size = map.size();
    let mut seen = vec![false; (size * size) as usize];
    let mut next = vec![from];
    while let Some((x, y)) = next.pop() {
        if !map.contains(x, y) || !open((x, y)) || seen[(y * size + x) as usize] {
            continue;
        }
        seen[(y * size + x) as usize] = true;
        let around = [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)];
        let level = map.height(x, y);
        next.extend(
            around
                .iter()
                .filter(|t| (map.height(t.0, t.1) - level).abs() <= climb),
        );
    }
    seen
}

impl Report<'_> {
    /// A battle that says how and where it is fought.
    pub(super) fn fought(&mut self, at: Entry, mode: Option<Mode>, field: &Option<String>) {
        let adventure = self.adventure;
        if let Some(field) = field {
            self.known(at, &adventure.battlefields, field);
        }
        let usual = adventure.war.as_ref().map(|w| w.mode);
        if mode.or(usual) == Some(Mode::Field) && adventure.battlefields.is_empty() {
            self.error(at, "is fought on a battlefield, and there is none.");
        }
    }

    pub(super) fn fields(&mut self) {
        let adventure = self.adventure;
        self.list(&adventure.formations, Place::Formation);
        for (i, formation) in adventure.formations.iter().enumerate() {
            let at = Entry(Place::Formation(i), &formation.name);
            self.warlike(at);
            self.words(at, &formation.text);
            self.range(at, "The width", formation.wide, limits::WIDE);
            for (what, value) in [
                ("The harm they do", formation.strength),
                ("What they bear from ahead", formation.toughness),
                ("What they bear from the sides", formation.flanks),
                ("The speed", formation.speed),
            ] {
                self.range(at, what, value, limits::FORMATION);
            }
        }
        self.list(&adventure.battlefields, Place::Battlefield);
        for (i, field) in adventure.battlefields.iter().enumerate() {
            let at = Entry(Place::Battlefield(i), &field.name);
            self.warlike(at);
            for terrain in &field.terrain {
                self.known(at, &adventure.terrain, terrain);
            }
            let map = &field.map;
            if !self.drawn(at, map) {
                continue;
            }
            self.range(at, "The size", map.size(), limits::FIELD);
            self.walkable(at, map, "the place of the defenders", map.entrance);
            for &tile in &field.works {
                self.walkable(at, map, "a place for a wall or tower", tile);
            }
            if field.works.len() > limits::WORKS {
                let text = format!("has more than {} places for walls.", limits::WORKS);
                self.error(at, text);
            }
            if map.landings.is_empty() {
                self.error(at, "needs a landing for the attackers to come from.");
            }
            self.list(&map.landings, |_| Place::Battlefield(i));
            let open = |(x, y): Tile| {
                let symbol = map.ground(x, y);
                let mut all = adventure.terrain.iter();
                all.any(|t| t.buildable && Some(t.symbol) == symbol)
            };
            let seen = within_reach(map, map.entrance, adventure.rules.road_climb, open);
            for landing in &map.landings {
                let name = format!("“{}”", landing.name);
                self.walkable(at, map, &name, landing.at);
                let (x, y) = landing.at;
                let reached = map.contains(x, y) && seen[(y * map.size() + x) as usize];
                if open(landing.at) && open(map.entrance) && !reached {
                    let text = format!("no way leads from {name} to the defenders.");
                    self.error(at, text);
                }
            }
        }
    }
}
