//! The ground's pictures, all in one texture: a square for each terrain, and one
//! each for roads, roadblocks and cliffs.

use std::sync::OnceLock;

use bevy::math::UVec2;
use bevy::prelude::Image;
use content::{Adventure, Colour, Picture, find};
use image::RgbaImage;
use image::imageops::{self, FilterType};
use package::{Files, picture};

use crate::art::{Canvas, add_smaller_copies, shade};

/// A picture covers this many tiles each way, and then repeats.
pub const TILES: i32 = 8;
/// How many tiles of a cliff's picture one level shows.
pub const PER_LEVEL: f32 = 0.5;
/// Around each picture it goes on where it began, so that its neighbours in the
/// texture do not show at its edges. Wide enough for the smallest copy.
const EDGE: u32 = 16;
/// Every phone and browser can use a texture this large.
const WIDTH: u32 = 2048;
const HEIGHT: u32 = 4096;
const PAVING: Colour = [200, 184, 150];
const BARRIER: Colour = [176, 56, 44];

/// What there is a square for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Terrain(usize),
    Road,
    Roadblock,
    Bridge {
        along_y: bool,
    },
    /// With the terrain above it, which shows if cliffs have no picture.
    Cliff(usize),
}

pub struct Sheet {
    pub image: Image,
    terrains: usize,
    cliffs: bool,
    grass_variant: Option<(usize, usize)>,
    /// Pixels along each side of a tile.
    tile: u32,
}

/// The game's own pictures of ground.
fn list() -> &'static atlas::Grounds {
    static LIST: OnceLock<atlas::Grounds> = OnceLock::new();
    LIST.get_or_init(|| {
        let text = include_str!("../../pictures/ground.json");
        serde_json::from_str(text).expect("the game's own list is readable")
    })
}

pub fn names() -> impl Iterator<Item = &'static str> {
    list()
        .grounds
        .iter()
        .map(|g| g.name.as_str())
        .chain(["nile-sand", "limestone"])
}

/// One of the game's own pictures of ground.
pub fn known(name: &str) -> Option<RgbaImage> {
    if name == "limestone" {
        let mut rock = known("stony")?;
        for pixel in rock.pixels_mut() {
            let [r, g, b, a] = pixel.0;
            let light = ((u16::from(r) + u16::from(g) + u16::from(b)) / 3) as u8;
            pixel.0 = [
                light.saturating_add(63),
                light.saturating_add(56),
                light.saturating_add(42),
                a,
            ];
        }
        return Some(rock);
    }
    if name == "nile-sand" {
        let mut sand = known("stony")?;
        for pixel in sand.pixels_mut() {
            let [r, g, b, a] = pixel.0;
            let light = (u16::from(r) + u16::from(g) + u16::from(b)) / 3;
            pixel.0 = [
                (light + 55).min(255) as u8,
                (light + 18).min(255) as u8,
                (light * 7 / 10) as u8,
                a,
            ];
        }
        return Some(sand);
    }
    static ALL: OnceLock<RgbaImage> = OnceLock::new();
    let g = list().grounds.iter().find(|g| g.name == name)?;
    let all = ALL.get_or_init(|| {
        let bytes = include_bytes!("../../pictures/ground.png");
        let image = image::load_from_memory_with_format(bytes, image::ImageFormat::Png);
        image.expect("the game's own pictures are readable").into()
    });
    let side = list().side;
    Some(imageops::crop_imm(all, g.x, g.y, side, side).to_image())
}

/// The middle of an image, as a square of this size.
fn square(image: &RgbaImage, side: u32) -> RgbaImage {
    let (w, h) = image.dimensions();
    let least = w.min(h);
    let middle = imageops::crop_imm(image, (w - least) / 2, (h - least) / 2, least, least);
    imageops::resize(&middle.to_image(), side, side, FilterType::Triangle)
}

/// A colour with a cheap fixed speckle. Paving has a kerb around each tile.
fn plain(colour: Colour, paved: bool, tile: u32) -> RgbaImage {
    let side = tile * TILES as u32;
    RgbaImage::from_fn(side, side, |x, y| {
        let (x, y) = (x % tile * 32 / tile, y % tile * 32 / tile);
        let noise = (x * 7 + y * 13 + x * y * 3) % 11;
        let kerb = paved && (x % 16 == 0 || y % 16 == 0);
        let light = 0.94 + noise as f32 * 0.01 - if kerb { 0.08 } else { 0.0 };
        let [r, g, b] = shade(colour, light);
        image::Rgba([r, g, b, 255])
    })
}

impl Sheet {
    pub fn new(adventure: &Adventure, files: &Files) -> Result<Self, String> {
        let rules = &adventure.rules;
        let terrains = adventure.terrain.iter().map(|t| (t.colour, &*t.sprite));
        let own = Some((&*adventure.pictures, files));
        Self::draw(
            terrains.collect(),
            &rules.road_sprite,
            &rules.cliff_sprite,
            own,
        )
    }

    /// Without any pictures.
    pub fn of_colours(terrains: &[Colour]) -> Self {
        let terrains = terrains.iter().map(|c| (*c, "")).collect();
        Self::draw(terrains, "", "", None).expect("there is no picture to be wrong")
    }

    fn draw(
        terrains: Vec<(Colour, &str)>,
        road: &str,
        cliff: &str,
        own: Option<(&[Picture], &Files)>,
    ) -> Result<Self, String> {
        let count = terrains.len() as u32 + 5;
        let fits = |tile: &u32| {
            let cell = tile * TILES as u32 + 2 * EDGE;
            count.div_ceil(WIDTH / cell) * cell <= HEIGHT
        };
        let tile = [64, 32, 16].into_iter().find(fits).unwrap_or(8);
        let side = tile * TILES as u32;

        let pictured = |name: &str| -> Result<Option<RgbaImage>, String> {
            let brought = own.and_then(|(list, files)| {
                let file = list[find(list, name)?].files.first()?;
                Some((file, files.get(file)?))
            });
            let image = match brought {
                Some((file, png)) => {
                    Some(picture::decode(png).map_err(|e| format!("{file}: {e}"))?)
                }
                None => known(name),
            };
            Ok(image.map(|i| square(&i, side)))
        };
        let mut squares = Vec::new();
        for (colour, name) in &terrains {
            squares.push(pictured(name)?.unwrap_or_else(|| plain(*colour, false, tile)));
        }
        let road = pictured(road)?.unwrap_or_else(|| plain(PAVING, true, tile));
        let mut block = road.clone();
        for (x, y, pixel) in block.enumerate_pixels_mut() {
            let (x, y, wide) = (x % tile, y % tile, tile * 5 / 32);
            if x.abs_diff(y) < wide || (x + y).abs_diff(tile) < wide {
                let [r, g, b] = BARRIER;
                *pixel = image::Rgba([r, g, b, 255]);
            }
        }
        squares.extend([road, block]);
        let cliff = pictured(cliff)?;
        let cliffs = cliff.is_some();
        squares.extend(cliff);

        // Lay planks across the direction of travel, keeping open water at
        // both edges. Swapping UV axes gives the other span orientation.
        let mut deck = terrains
            .iter()
            .position(|(_, name)| *name == "water")
            .map(|i| squares[i].clone())
            .unwrap_or_else(|| plain([79, 144, 172], false, tile));
        for (x, y, pixel) in deck.enumerate_pixels_mut() {
            let along = (x % tile) * 64 / tile;
            let across = (y % tile) * 64 / tile;
            let plank = ((x * 8 / tile) * 17 % 23) as u8;
            let timber = match (along, across) {
                (5..=12 | 51..=58, 5..=13 | 50..=58) => [102, 61, 36],
                (_, 8..=10 | 53..=55) => [73, 45, 33],
                (_, 11..=13 | 50..=52) => [237, 188, 112],
                (_, 14..=49) if along % 8 == 0 => [90, 55, 36],
                (_, 14..=49) if along % 8 == 1 => [231, 180, 106],
                (_, 14..=49) => [169 + plank, 109 + plank, 57 + plank],
                _ => continue,
            };
            *pixel = image::Rgba([timber[0], timber[1], timber[2], 255]);
        }
        squares.push(deck);
        let cell = side + 2 * EDGE;
        let across = WIDTH / cell;

        // Reserve a slot even when Studio turns off the grass variation.
        let mut grass_variant = None;
        let size = UVec2::new(
            across * cell,
            (squares.len() as u32 + 1).div_ceil(across) * cell,
        );
        if let Some(i) = terrains.iter().position(|(_, name)| *name == "grass")
            && let Some(flowers) = pictured("wildflowers")?
        {
            grass_variant = Some((i, squares.len()));
            squares.push(flowers);
        }
        let mut canvas = Canvas::new(size);
        for (i, square) in squares.iter().enumerate() {
            let at = UVec2::new(i as u32 % across, i as u32 / across) * cell;
            for y in 0..cell {
                for x in 0..cell {
                    let from = |n: u32| (n + side - EDGE) % side;
                    let [r, g, b, _] = square.get_pixel(from(x), from(y)).0;
                    canvas.put(at.x + x, at.y + y, [r, g, b]);
                }
            }
        }
        let mut image = canvas.into_image();
        add_smaller_copies(&mut image);
        Ok(Self {
            image,
            terrains: terrains.len(),
            grass_variant,
            cliffs,
            tile,
        })
    }

    /// Where on the texture a place in a picture is, counted in tiles from the
    /// picture's corner.
    pub fn uv(&self, kind: Kind, at: [f32; 2]) -> [f32; 2] {
        self.tile_uv(kind, (0, 0), at)
    }

    pub fn tile_uv(&self, kind: Kind, (x, y): (i32, i32), [u, v]: [f32; 2]) -> [f32; 2] {
        let cell = match kind {
            Kind::Terrain(i) => {
                // Each complete patch has matching margins. Hash map coordinates,
                // never the camera or simulation RNG.
                if let Some((grass, other)) = self.grass_variant
                    && i == grass
                {
                    let a = (x / TILES) as u32;
                    let b = (y / TILES) as u32;
                    let seed = a.wrapping_mul(0x9e3779b9) ^ b.wrapping_mul(0x85ebca6b);
                    if (seed ^ (seed >> 16)).wrapping_mul(0x7feb352d) >> 31 == 1 {
                        other
                    } else {
                        i
                    }
                } else {
                    i
                }
            }
            Kind::Bridge { .. } => self.terrains + 2 + usize::from(self.cliffs),
            Kind::Road => self.terrains,
            Kind::Roadblock => self.terrains + 1,
            Kind::Cliff(_) if self.cliffs => self.terrains + 2,
            Kind::Cliff(i) => i,
        } as u32;
        let side = self.tile * TILES as u32 + 2 * EDGE;
        let size = self.image.size();
        let across = size.x / side;
        let at = |cell: u32, n: f32, size: u32| {
            ((cell * side + EDGE) as f32 + n * self.tile as f32) / size as f32
        };
        let (u, v) = if matches!(kind, Kind::Bridge { along_y: true }) {
            (v, u)
        } else {
            (u, v)
        };
        [at(cell % across, u, size.x), at(cell / across, v, size.y)]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pixel(sheet: &Sheet, kind: Kind, at: [f32; 2]) -> [u8; 3] {
        let [u, v] = sheet.uv(kind, at);
        let size = sheet.image.size();
        let (x, y) = ((u * size.x as f32) as u32, (v * size.y as f32) as u32);
        let i = ((y * size.x + x) * 4) as usize;
        let data = sheet.image.data.as_ref().unwrap();
        [data[i], data[i + 1], data[i + 2]]
    }

    #[test]
    fn bridge_planks_rotate_and_leave_water_visible() {
        let game = crate::games().remove(0);
        let sheet = Sheet::new(&game, &Files::new()).unwrap();
        let water = Kind::Terrain(find(&game.terrain, "water").unwrap());
        let x = Kind::Bridge { along_y: false };
        let y = Kind::Bridge { along_y: true };
        assert_eq!(
            pixel(&sheet, x, [0.5, 0.04]),
            pixel(&sheet, water, [0.5, 0.04])
        );
        assert_eq!(pixel(&sheet, x, [0.33, 0.5]), pixel(&sheet, y, [0.5, 0.33]));
        assert_ne!(
            pixel(&sheet, x, [0.33, 0.5]),
            pixel(&sheet, water, [0.33, 0.5])
        );
    }

    #[test]
    fn grass_patches_share_margins_and_fit_the_existing_sheet() {
        let game = crate::games().remove(0);
        let sheet = Sheet::new(&game, &Files::new()).unwrap();
        let (grass, _) = sheet.grass_variant.unwrap();
        let tile = |x| sheet.tile_uv(Kind::Terrain(grass), (x, 0), [0.0, 0.0]);
        assert_eq!(tile(0), tile(TILES - 1));
        assert!((1..8).any(|x| tile(x * TILES) != tile(0)));
        let base = known("grass").unwrap();
        let flowers = known("wildflowers").unwrap();
        for (x, y, pixel) in base.enumerate_pixels() {
            if x == 0 || y == 0 || x + 1 == base.width() || y + 1 == base.height() {
                assert_eq!(pixel, flowers.get_pixel(x, y));
            }
        }
        let mut plain = game;
        plain.terrain[grass].sprite.clear();
        let other = Sheet::new(&plain, &Files::new()).unwrap();
        assert_eq!(sheet.image.size(), other.image.size());
        assert!(other.grass_variant.is_none());
    }

    #[test]
    fn the_games_ground_has_pictures_and_they_repeat_without_a_seam() {
        for adventure in crate::games() {
            let rules = &adventure.rules;
            let used = adventure.terrain.iter().map(|t| &t.sprite);
            for name in used.chain([&rules.road_sprite, &rules.cliff_sprite]) {
                assert!(names().any(|n| n == name), "{name:?}");
            }
        }
        for name in names() {
            assert!(!name.starts_with(content::OWN_PICTURE));
            let image = known(name).unwrap();
            let (side, _) = image.dimensions();
            let apart = |a: u32, b: u32| -> i64 {
                let one = |y| {
                    let (a, b) = (image.get_pixel(a, y).0, image.get_pixel(b, y).0);
                    (0..3).map(|c| i64::from(a[c].abs_diff(b[c]))).sum::<i64>()
                };
                (0..side).map(one).sum()
            };
            // From the last column to the first is no greater step than others.
            let most = (0..side - 1).map(|x| apart(x, x + 1)).max().unwrap();
            assert!(apart(side - 1, 0) <= most, "{name}");
        }
    }

    #[test]
    fn terrain_roads_and_cliffs_show_the_pictures_they_name() {
        let mut adventure = crate::games().remove(0);
        for t in &mut adventure.terrain {
            t.sprite.clear();
        }
        adventure.rules.road_sprite = "own-a".into();
        adventure.rules.cliff_sprite = "own-gone".into();
        let mut png = std::io::Cursor::new(Vec::new());
        let red = RgbaImage::from_pixel(90, 50, image::Rgba([250, 1, 2, 255]));
        red.write_to(&mut png, image::ImageFormat::Png).unwrap();
        let ready = picture::prepare(png.get_ref()).unwrap();
        adventure.pictures = vec![Picture {
            id: "own-a".into(),
            name: "a".into(),
            files: vec![ready.file.clone()],
            size: 100,
            walk: None,
            story: false,
        }];
        let files = Files::from([(ready.file, ready.png)]);
        let sheet = Sheet::new(&adventure, &files).unwrap();
        assert_eq!(pixel(&sheet, Kind::Road, [7.9, 0.1]), [250, 1, 2]);
        // The barrier crosses in the middle of each tile.
        assert_eq!(pixel(&sheet, Kind::Roadblock, [3.5, 6.5]), BARRIER);
        assert_eq!(pixel(&sheet, Kind::Roadblock, [3.5, 6.1]), [250, 1, 2]);
        let plain = pixel(&sheet, Kind::Terrain(1), [2.3, 2.3]);
        assert_eq!(pixel(&sheet, Kind::Cliff(1), [2.3, 2.3]), plain);

        // However many there are, they fit.
        let many = Sheet::of_colours(&[[9, 9, 9]; 90]);
        assert!(many.image.height() <= HEIGHT && many.image.width() <= WIDTH);
        assert!(pixel(&many, Kind::Terrain(89), [7.9, 7.9])[0] < 10);
    }
}
