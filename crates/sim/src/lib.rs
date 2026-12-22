//! City simulation. Integers only, so every platform computes the same city.
//!
//! [`town`] is the game. [`City`] is a generated crowd scene, kept to measure
//! drawing speed against the M0 results.

#![forbid(unsafe_code)]
#![deny(clippy::float_arithmetic)]

pub mod town;

/// Sub-tile units per tile.
pub const TILE: i32 = 256;
pub const TICKS_PER_SECOND: u32 = 20;
/// Sub-tile units per tick: about 1.6 tiles per second. Must divide `TILE`, so
/// that walkers land exactly on tile centres.
const WALK_SPEED: i32 = 16;

/// SplitMix64. Owned here so a dependency upgrade can never change a saved city.
#[derive(Clone, Debug, Hash)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed)
    }

    pub fn next_u32(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) >> 32) as u32
    }

    /// Uniform enough for gameplay. `n` must be non-zero.
    pub fn below(&mut self, n: u32) -> u32 {
        ((u64::from(self.next_u32()) * u64::from(n)) >> 32) as u32
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum Dir {
    East,
    South,
    West,
    North,
}

impl Dir {
    pub const ALL: [Dir; 4] = [Dir::East, Dir::South, Dir::West, Dir::North];

    pub fn delta(self) -> (i32, i32) {
        match self {
            Dir::East => (1, 0),
            Dir::South => (0, 1),
            Dir::West => (-1, 0),
            Dir::North => (0, -1),
        }
    }

    fn opposite(self) -> Dir {
        Dir::ALL[(self as usize + 2) % 4]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ground {
    Grass,
    Meadow,
    Road,
}

/// A square building. `x`, `y` is the corner nearest the map origin.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Building {
    pub x: i32,
    pub y: i32,
    pub size: i32,
}

/// Position is in sub-tile units and measured to the walker's centre.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Walker {
    pub x: i32,
    pub y: i32,
    pub prev_x: i32,
    pub prev_y: i32,
    pub dir: Dir,
}

pub struct City {
    size: i32,
    ground: Vec<Ground>,
    pub buildings: Vec<Building>,
    pub walkers: Vec<Walker>,
    rng: Rng,
    tick: u64,
}

impl City {
    /// A `size` x `size` town of road-ringed blocks, with `walkers` on the roads.
    /// Panics if `size` is too small to hold one block.
    pub fn generate(size: i32, walkers: usize, seed: u64) -> Self {
        const BLOCK: i32 = 9; // One road tile and an 8x8 plot.
        assert!(size > BLOCK, "a city needs at least {} tiles", BLOCK + 1);
        let mut rng = Rng::new(seed);
        let last = (size - 1) / BLOCK * BLOCK;

        let mut ground = Vec::with_capacity((size * size) as usize);
        for y in 0..size {
            for x in 0..size {
                let road = x <= last && y <= last && (x % BLOCK == 0 || y % BLOCK == 0);
                ground.push(match road {
                    true => Ground::Road,
                    false if rng.below(6) == 0 => Ground::Meadow,
                    false => Ground::Grass,
                });
            }
        }

        // Each plot is divided into equal lots; a few are left empty.
        let mut buildings = Vec::new();
        for by in (0..last).step_by(BLOCK as usize) {
            for bx in (0..last).step_by(BLOCK as usize) {
                let lot = [1, 2, 2, 4][rng.below(4) as usize];
                for ly in (0..BLOCK - 1).step_by(lot as usize) {
                    for lx in (0..BLOCK - 1).step_by(lot as usize) {
                        if rng.below(8) != 0 {
                            buildings.push(Building {
                                x: bx + 1 + lx,
                                y: by + 1 + ly,
                                size: lot,
                            });
                        }
                    }
                }
            }
        }

        let mut city = Self {
            size,
            ground,
            buildings,
            walkers: Vec::with_capacity(walkers),
            rng,
            tick: 0,
        };
        let roads: Vec<(i32, i32)> = (0..size * size)
            .map(|i| (i % size, i / size))
            .filter(|&(x, y)| city.is_road(x, y))
            .collect();
        for _ in 0..walkers {
            let (tx, ty) = roads[city.rng.below(roads.len() as u32) as usize];
            let (x, y) = (tx * TILE + TILE / 2, ty * TILE + TILE / 2);
            let start = Dir::ALL[city.rng.below(4) as usize];
            let dir = city.choose_dir(tx, ty, start);
            city.walkers.push(Walker {
                x,
                y,
                prev_x: x,
                prev_y: y,
                dir,
            });
        }
        city
    }

    pub fn size(&self) -> i32 {
        self.size
    }

    pub fn ticks(&self) -> u64 {
        self.tick
    }

    pub fn ground(&self, x: i32, y: i32) -> Option<Ground> {
        let inside = (0..self.size).contains(&x) && (0..self.size).contains(&y);
        inside.then(|| self.ground[(y * self.size + x) as usize])
    }

    pub fn is_road(&self, x: i32, y: i32) -> bool {
        self.ground(x, y) == Some(Ground::Road)
    }

    /// Random among the exits, turning back only at a dead end.
    fn choose_dir(&mut self, tx: i32, ty: i32, heading: Dir) -> Dir {
        let mut exits = [heading; 4];
        let mut count = 0;
        for dir in Dir::ALL {
            let (dx, dy) = dir.delta();
            if dir != heading.opposite() && self.is_road(tx + dx, ty + dy) {
                exits[count] = dir;
                count += 1;
            }
        }
        match count {
            0 => heading.opposite(),
            1 => exits[0],
            n => exits[self.rng.below(n as u32) as usize],
        }
    }

    pub fn step(&mut self) {
        for i in 0..self.walkers.len() {
            let mut w = self.walkers[i];
            let centred = w.x % TILE == TILE / 2 && w.y % TILE == TILE / 2;
            if centred {
                w.dir = self.choose_dir(w.x / TILE, w.y / TILE, w.dir);
            }
            let (dx, dy) = w.dir.delta();
            (w.prev_x, w.prev_y) = (w.x, w.y);
            w.x += dx * WALK_SPEED;
            w.y += dy * WALK_SPEED;
            self.walkers[i] = w;
        }
        self.tick += 1;
    }

    /// FNV-1a over everything that affects future ticks.
    pub fn checksum(&self) -> u64 {
        let mut hash = 0xCBF2_9CE4_8422_2325_u64;
        let mut add = |value: u64| {
            for byte in value.to_le_bytes() {
                hash = (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01B3);
            }
        };
        add(self.size as u64);
        add(self.tick);
        add(self.rng.0);
        self.ground.iter().for_each(|&g| add(g as u64));
        for b in &self.buildings {
            [b.x, b.y, b.size].into_iter().for_each(|v| add(v as u64));
        }
        for w in &self.walkers {
            [w.x, w.y, w.dir as i32]
                .into_iter()
                .for_each(|v| add(v as u64));
        }
        hash
    }
}

/// The scenario every platform runs at start-up to prove it agrees with the rest.
pub fn reference_checksum() -> u64 {
    let mut city = City::generate(64, 300, 2026);
    for _ in 0..2_000 {
        city.step();
    }
    city.checksum()
}

/// Expected value of [`reference_checksum`]. Changing it breaks saves and replays.
pub const REFERENCE_CHECKSUM: u64 = 0x5ecd_6e55_8349_1344;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_the_reference_checksum() {
        let got = reference_checksum();
        assert_eq!(got, REFERENCE_CHECKSUM, "got {got:#018x}");
    }

    #[test]
    fn different_seeds_make_different_cities() {
        let sum = |seed| City::generate(64, 300, seed).checksum();
        assert_ne!(sum(1), sum(2));
    }

    #[test]
    fn walkers_stay_on_roads_and_keep_moving() {
        let mut city = City::generate(128, 1_500, 7);
        assert_eq!(city.walkers.len(), 1_500);
        for _ in 0..1_000 {
            city.step();
            for w in &city.walkers {
                assert!(city.is_road(w.x / TILE, w.y / TILE), "{w:?} left the road");
                assert_ne!((w.x, w.y), (w.prev_x, w.prev_y), "{w:?} stopped");
            }
        }
    }

    #[test]
    fn walkers_use_every_exit_of_a_junction() {
        let mut city = City::generate(64, 1, 3);
        let mut seen = [false; 4];
        for _ in 0..200 {
            // Arriving eastbound at the crossroads at (9, 9).
            seen[city.choose_dir(9, 9, Dir::East) as usize] = true;
        }
        assert_eq!(seen, [true, true, false, true], "all but turning back");
    }

    #[test]
    fn buildings_overlap_neither_roads_nor_each_other() {
        let city = City::generate(128, 0, 7);
        let mut used = vec![false; (city.size * city.size) as usize];
        for b in &city.buildings {
            for (x, y) in (0..b.size * b.size).map(|i| (b.x + i % b.size, b.y + i / b.size)) {
                assert!(city.ground(x, y).is_some() && !city.is_road(x, y));
                let slot = &mut used[(y * city.size + x) as usize];
                assert!(!std::mem::replace(slot, true), "overlap at {x},{y}");
            }
        }
    }
}
