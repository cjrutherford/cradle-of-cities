use crate::Rng;
use serde::{Deserialize, Serialize};

/// A square map as rows of characters, so that it can be read and compared.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Map {
    /// One terrain symbol per tile.
    pub ground: Vec<String>,
    /// `#` for a road, `.` for none.
    pub roads: Vec<String>,
    /// The road tile at the map's edge that settlers arrive by.
    pub entrance: (i32, i32),
}

const ROAD: char = '#';
const NO_ROAD: char = '.';

impl Map {
    pub const SMALLEST: i32 = 16;
    pub const LARGEST: i32 = 256;

    /// Empty country with a short road in from the west.
    pub fn new(size: i32, symbol: char) -> Self {
        let size = size.clamp(Self::SMALLEST, Self::LARGEST);
        let rows = |c: char| vec![c.to_string().repeat(size as usize); size as usize];
        let mut map = Self {
            ground: rows(symbol),
            roads: rows(NO_ROAD),
            entrance: (0, size / 2),
        };
        for x in 0..size / 4 {
            map.set_road(x, size / 2, true);
        }
        map
    }

    pub fn size(&self) -> i32 {
        self.ground.len() as i32
    }

    /// Everything else here relies on this: square, and one byte per tile.
    pub(crate) fn check_shape(&self) -> Result<(), String> {
        let size = self.ground.len();
        let allowed = Self::SMALLEST as usize..=Self::LARGEST as usize;
        if !allowed.contains(&size) {
            return Err(format!(
                "The map is {size} tiles wide; {} to {} are allowed.",
                Self::SMALLEST,
                Self::LARGEST
            ));
        }
        let even = |rows: &[String]| {
            rows.len() == size && rows.iter().all(|r| r.is_ascii() && r.len() == size)
        };
        match even(&self.ground) && even(&self.roads) {
            true => Ok(()),
            false => Err("The map's rows do not form a square.".into()),
        }
    }

    pub fn contains(&self, x: i32, y: i32) -> bool {
        (0..self.size()).contains(&x) && (0..self.size()).contains(&y)
    }

    fn at(rows: &[String], x: i32, y: i32) -> Option<char> {
        let row = rows.get(usize::try_from(y).ok()?)?;
        let byte = row.as_bytes().get(usize::try_from(x).ok()?)?;
        Some(char::from(*byte))
    }

    pub fn ground(&self, x: i32, y: i32) -> Option<char> {
        Self::at(&self.ground, x, y)
    }

    pub fn is_road(&self, x: i32, y: i32) -> bool {
        Self::at(&self.roads, x, y) == Some(ROAD)
    }

    fn set(rows: &mut [String], x: i32, y: i32, to: char) {
        if to.is_ascii() && Self::at(rows, x, y).is_some() {
            let x = x as usize;
            rows[y as usize].replace_range(x..=x, to.encode_utf8(&mut [0; 4]));
        }
    }

    /// Off the map, this does nothing.
    pub fn set_ground(&mut self, x: i32, y: i32, symbol: char) {
        Self::set(&mut self.ground, x, y, symbol);
    }

    pub fn set_road(&mut self, x: i32, y: i32, road: bool) {
        Self::set(&mut self.roads, x, y, if road { ROAD } else { NO_ROAD });
    }

    /// Keeps the corner at 0, 0 and fills new ground with `symbol`.
    pub fn resized(&self, size: i32, symbol: char) -> Self {
        let mut new = Self::new(size, symbol);
        for y in 0..new.size() {
            for x in 0..new.size() {
                new.set_road(x, y, self.is_road(x, y));
                if let Some(old) = self.ground(x, y) {
                    new.set_ground(x, y, old);
                }
            }
        }
        new.entrance = self.entrance;
        new
    }

    /// Round patches in random places. They end up in the map as ordinary
    /// tiles, to be changed by hand like any other.
    pub fn scatter(&mut self, symbol: char, patches: i32, radius: i32, seed: u64) {
        let mut rng = Rng::new(seed);
        let radius = radius.clamp(1, 32);
        for _ in 0..patches.clamp(0, 500) {
            let mut near = || rng.below(self.size() as u32) as i32;
            let (cx, cy) = (near(), near());
            let r = (radius - rng.below(radius as u32 / 2 + 1) as i32).max(1);
            for y in cy - r..=cy + r {
                for x in cx - r..=cx + r {
                    if (x - cx).pow(2) + (y - cy).pow(2) <= r * r {
                        self.set_ground(x, y, symbol);
                    }
                }
            }
        }
    }
}
