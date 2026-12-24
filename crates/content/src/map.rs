use crate::{Landing, Rng};
use serde::{Deserialize, Serialize};

/// A square map as rows of characters, so that it can be read and compared.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Map {
    /// One terrain symbol per tile.
    pub ground: Vec<String>,
    /// `#` for a road, `.` for none.
    pub roads: Vec<String>,
    /// How high each tile lies, as a digit. Without any rows the map is flat.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub heights: Vec<String>,
    /// The road tile at the map's edge that settlers arrive by.
    pub entrance: (i32, i32),
    /// Where enemies can come from.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub landings: Vec<Landing>,
}

const ROAD: char = '#';
const NO_ROAD: char = '.';

impl Map {
    pub const SMALLEST: i32 = 16;
    pub const LARGEST: i32 = 256;
    pub const HIGHEST: i32 = 9;

    /// Empty country with a short road in from the west.
    pub fn new(size: i32, symbol: char) -> Self {
        let size = size.clamp(Self::SMALLEST, Self::LARGEST);
        let rows = |c: char| vec![c.to_string().repeat(size as usize); size as usize];
        let mut map = Self {
            ground: rows(symbol),
            roads: rows(NO_ROAD),
            heights: Vec::new(),
            entrance: (0, size / 2),
            landings: Vec::new(),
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
        let flat = self.heights.is_empty();
        if !even(&self.ground) || !even(&self.roads) || !(flat || even(&self.heights)) {
            return Err("The map's rows do not form a square.".into());
        }
        let digits = |row: &String| row.bytes().all(|b| b.is_ascii_digit());
        match self.heights.iter().all(digits) {
            true => Ok(()),
            false => Err("The map's heights are not all digits.".into()),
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

    /// 0 to [`Self::HIGHEST`]. Beyond the map's edge, 0.
    pub fn height(&self, x: i32, y: i32) -> i32 {
        let digit = Self::at(&self.heights, x, y).and_then(|c| c.to_digit(10));
        digit.map_or(0, |d| d as i32)
    }

    pub fn is_flat(&self) -> bool {
        self.heights
            .iter()
            .all(|row| row.bytes().all(|b| b == b'0'))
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

    pub fn set_height(&mut self, x: i32, y: i32, height: i32) {
        let height = height.clamp(0, Self::HIGHEST);
        if self.heights.is_empty() {
            if height == 0 {
                return;
            }
            let size = self.ground.len();
            self.heights = vec!["0".repeat(size); size];
        }
        let digit = char::from(b'0' + height as u8);
        Self::set(&mut self.heights, x, y, digit);
    }

    /// Keeps the corner at 0, 0 and fills new ground with `symbol`.
    pub fn resized(&self, size: i32, symbol: char) -> Self {
        let mut new = Self::new(size, symbol);
        for y in 0..new.size() {
            for x in 0..new.size() {
                new.set_road(x, y, self.is_road(x, y));
                new.set_height(x, y, self.height(x, y));
                if let Some(old) = self.ground(x, y) {
                    new.set_ground(x, y, old);
                }
            }
        }
        new.entrance = self.entrance;
        new.landings.clone_from(&self.landings);
        new.landings
            .retain(|l| new.ground.len() as i32 > l.at.0.max(l.at.1));
        new
    }

    /// Round patches in random places. They end up in the map as ordinary
    /// tiles, to be changed by hand like any other.
    pub fn scatter(&mut self, symbol: char, patches: i32, radius: i32, seed: u64) {
        for ((cx, cy), r) in self.places(patches, radius, seed) {
            for (x, y) in disc((cx, cy), r) {
                self.set_ground(x, y, symbol);
            }
        }
    }

    /// Round hills in random places, in steps of one level, so that a road can
    /// climb them. Where two meet, the higher one counts.
    pub fn raise_hills(&mut self, hills: i32, radius: i32, height: i32, seed: u64) {
        let height = height.clamp(1, Self::HIGHEST);
        for (centre, r) in self.places(hills, radius, seed) {
            for level in 1..=height {
                // Even the highest step has some room to build on.
                let r = r - (level - 1) * r / (height + 1);
                for (x, y) in disc(centre, r) {
                    self.set_height(x, y, self.height(x, y).max(level));
                }
            }
        }
    }

    /// Middles and radii.
    fn places(&self, count: i32, radius: i32, seed: u64) -> Vec<((i32, i32), i32)> {
        let mut rng = Rng::new(seed);
        let radius = radius.clamp(1, 32);
        let mut place = |_| {
            let mut near = || rng.below(self.size() as u32) as i32;
            let centre = (near(), near());
            let smaller = rng.below(radius as u32 / 2 + 1) as i32;
            (centre, (radius - smaller).max(1))
        };
        (0..count.clamp(0, 500)).map(&mut place).collect()
    }
}

fn disc((cx, cy): (i32, i32), r: i32) -> impl Iterator<Item = (i32, i32)> {
    let square = (-r..=r).flat_map(move |y| (-r..=r).map(move |x| (x, y)));
    let inside = square.filter(move |(x, y)| x * x + y * y <= r * r);
    inside.map(move |(x, y)| (cx + x, cy + y))
}
