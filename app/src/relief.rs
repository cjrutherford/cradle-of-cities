//! How high the ground lies where it is drawn, and which ground is under a
//! finger.

use bevy::math::Vec2;

use crate::World;
use crate::iso::View;

/// How far up the screen one level is.
pub const LEVEL: f32 = 16.0;

/// The way out, and the tile's corners at the side's ends together with the
/// neighbour's corners that meet them.
type Side = ((i32, i32), [usize; 2], [usize; 2]);

pub const SIDES: [Side; 4] = [
    ((1, 0), [1, 2], [0, 3]),
    ((0, 1), [3, 2], [0, 1]),
    ((-1, 0), [0, 3], [1, 2]),
    ((0, -1), [0, 1], [3, 2]),
];

/// From a tile's own position, in the order that its corners are listed.
pub const CORNERS: [(i32, i32); 4] = [(0, 0), (1, 0), (1, 1), (0, 1)];

impl World {
    pub fn is_flat(&self) -> bool {
        match self {
            World::Bench(_) => true,
            World::Game(town) => town.rules().adventure.map.is_flat(),
            World::Field(_) => self.field().is_none_or(|(_, _, f)| f.map.is_flat()),
        }
    }

    /// Of the ground itself, in levels.
    pub fn height(&self, (x, y): (i32, i32)) -> i32 {
        match self {
            World::Bench(_) => 0,
            World::Game(town) => town.height((x, y)),
            World::Field(_) => self.field().map_or(0, |(_, _, f)| f.map.height(x, y)),
        }
    }

    /// In levels. A road slopes up to the next piece of road above it.
    pub fn corners(&self, tile: (i32, i32)) -> [f32; 4] {
        let World::Game(town) = self else {
            return [self.height(tile) as f32; 4];
        };
        let here = town.height(tile);
        let mut corners = [here; 4];
        if town.is_road(tile) {
            for ((dx, dy), ends, _) in SIDES {
                let next = (tile.0 + dx, tile.1 + dy);
                if town.is_road(next) && town.climbs(tile, next) {
                    for c in ends {
                        corners[c] = corners[c].max(town.height(next));
                    }
                }
            }
        }
        corners.map(|c| c as f32)
    }

    /// In levels, anywhere on the map.
    pub fn level(&self, x: f32, y: f32) -> f32 {
        let [a, b, c, d] = self.corners((x.floor() as i32, y.floor() as i32));
        let (x, y) = (x - x.floor(), y - y.floor());
        (a + (b - a) * x) * (1.0 - y) + (d + (c - d) * x) * y
    }

    /// Where the ground at this position is drawn.
    pub fn place(&self, view: View, x: f32, y: f32) -> Vec2 {
        view.project(x, y) + Vec2::Y * LEVEL * self.level(x, y)
    }

    /// The ground seen at `p`, which may be the side of a cliff.
    pub fn pick(&self, view: View, p: Vec2) -> (f32, f32) {
        let at = |level: f32| view.unproject(p - Vec2::Y * LEVEL * level);
        if self.is_flat() {
            return at(0.0);
        }
        // Whatever is higher along the line of sight is nearer the viewer.
        let quarters = (1..=content::Map::HIGHEST * 4).rev();
        let mut levels = quarters.map(|q| q as f32 / 4.0);
        let hit = levels.find(|&level| {
            let (x, y) = at(level);
            self.level(x, y) >= level
        });
        at(hit.unwrap_or(0.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::town::{Command, Town};

    /// A hill of two steps with a road up it.
    fn hill() -> World {
        let mut adventure = crate::games().remove(0);
        let map = &mut adventure.map;
        for y in 0..map.size() {
            for x in 0..map.size() {
                map.set_ground(x, y, '.');
                map.set_road(x, y, y == map.entrance.1 && x < 3);
            }
        }
        for (low, high, level) in [(20, 40, 1), (24, 36, 2)] {
            for y in low..high {
                for x in low..high {
                    map.set_height(x, y, level);
                }
            }
        }
        let mut town = Town::new(adventure, 1).unwrap();
        let road = (16..30).map(|x| (x, 30)).collect();
        town.apply(&Command::Road(road)).unwrap();
        World::Game(town)
    }

    #[test]
    fn a_road_slopes_without_a_break_and_nothing_else_does() {
        let world = hill();
        for i in 0..1300 {
            let x = 16.0 + i as f32 / 100.0;
            let step = (world.level(x + 0.01, 30.5) - world.level(x, 30.5)).abs();
            assert!(step < 0.02, "{step} at {x}");
        }
        assert_eq!(world.level(19.5, 30.5), 0.5);
        assert_eq!(world.level(19.5, 28.5), 0.0);
        assert_eq!(world.level(25.5, 28.5), 2.0);
    }

    #[test]
    fn ground_that_can_be_seen_is_found_where_it_is_drawn() {
        let world = hill();
        let map_size = world.size() as f32;
        for turns in 0..4 {
            let view = View { turns, map_size };
            // Tops, both slopes, and low ground on the viewer's side.
            let front = [(41.5, 41.5), (41.5, 18.5), (18.5, 18.5), (18.5, 41.5)];
            let seen = [
                (30.5, 28.5),
                (21.5, 33.5),
                (19.5, 30.5),
                (23.5, 30.5),
                front[usize::from(turns)],
            ];
            for (x, y) in seen {
                let (px, py) = world.pick(view, world.place(view, x, y));
                let close = (px - x).abs() < 0.3 && (py - y).abs() < 0.3;
                assert!(close, "turns {turns}: {x}, {y} found at {px}, {py}");
            }
        }
    }
}
