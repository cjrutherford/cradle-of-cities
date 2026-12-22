//! Placeholder art, drawn in code, plus any sprites from the baker.

use bevy::asset::RenderAssetUsages;
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use bevy::math::{URect, UVec2, Vec2};
use bevy::prelude::{Image, TextureAtlasLayout};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use content::{Adventure, Colour, Look, Shape};

use crate::iso::{TILE_H, TILE_W};

/// Every phone and browser can use a texture this wide.
const WIDTH: u32 = 2048;
const WALKER_FRAMES: usize = 4;
const WALKER: UVec2 = UVec2::new(12, 24);

struct Canvas {
    size: UVec2,
    data: Vec<u8>,
}

impl Canvas {
    fn new(size: UVec2) -> Self {
        Self {
            size,
            data: vec![0; (size.x * size.y * 4) as usize],
        }
    }

    fn put(&mut self, x: u32, y: u32, [r, g, b]: [u8; 3]) {
        let i = ((y * self.size.x + x) * 4) as usize;
        self.data[i..i + 4].copy_from_slice(&[r, g, b, 255]);
    }

    fn copy(&mut self, from: &Image, top: u32) {
        let row = from.width() as usize * 4;
        for (y, line) in from
            .data
            .iter()
            .flat_map(|d| d.chunks_exact(row))
            .enumerate()
        {
            let at = (top as usize + y) * self.size.x as usize * 4;
            self.data[at..at + row].copy_from_slice(line);
        }
    }

    fn into_image(self) -> Image {
        Image::new(
            Extent3d {
                width: self.size.x,
                height: self.size.y,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            self.data,
            TextureFormat::Rgba8UnormSrgb,
            RenderAssetUsages::RENDER_WORLD,
        )
    }
}

/// Adds copies at a half, a quarter and so on, for the graphics card to use when
/// the view is far away: it is faster, and thin lines do not flicker.
fn add_smaller_copies(image: &mut Image) {
    const COPIES: u32 = 4;
    let Some(data) = &mut image.data else { return };
    let size = image.texture_descriptor.size;
    let (mut from, mut w, mut h) = (0, size.width as usize, size.height as usize);
    for _ in 0..COPIES {
        if w < 2 || h < 2 {
            break;
        }
        let next = data.len();
        for y in 0..h / 2 {
            for x in 0..w / 2 {
                let at = from + (y * 2 * w + x * 2) * 4;
                let four = [at, at + 4, at + w * 4, at + w * 4 + 4];
                let alpha: u32 = four.iter().map(|&i| u32::from(data[i + 3])).sum();
                // See-through pixels must not lend their colour to the rest.
                let mean = |c: usize| {
                    let sum = |&i: &usize| u32::from(data[i + c]) * u32::from(data[i + 3]);
                    four.iter().map(sum).sum::<u32>().checked_div(alpha)
                };
                let plain =
                    |c: usize| four.iter().map(|&i| u32::from(data[i + c])).sum::<u32>() / 4;
                let [r, g, b] = [0, 1, 2].map(|c| mean(c).unwrap_or_else(|| plain(c)) as u8);
                data.extend([r, g, b, (alpha / 4) as u8]);
            }
        }
        (from, w, h) = (next, w / 2, h / 2);
        image.texture_descriptor.mip_level_count += 1;
    }
}

fn shade([r, g, b]: [u8; 3], f: f32) -> [u8; 3] {
    [r, g, b].map(|c| (f32::from(c) * f).min(255.0) as u8)
}

/// Looks for the benchmark's crowd scene, by tiles along each side.
const CROWD: [(i32, Look); 3] = [
    (1, block([196, 108, 72], 10)),
    (2, block([188, 92, 64], 14)),
    (4, block([104, 140, 176], 20)),
];

const fn block(roof: Colour, height: i32) -> Look {
    Look {
        sprite: String::new(),
        shape: Shape::Block,
        walls: [232, 220, 196],
        roof,
        height,
    }
}

/// Screen pixels for a tenth of a tile straight up, in the game's view.
const RISE: f32 = 3.92;

fn wall_px(look: &Look) -> u32 {
    (look.height as f32 * RISE).round() as u32
}

/// The footprint diamond is the bottom edge.
fn block_px(tiles: i32, look: &Look) -> UVec2 {
    let n = tiles as u32;
    UVec2::new(n * TILE_W as u32, n * TILE_H as u32 + wall_px(look))
}

/// Finds room for pictures in rows, from the top down.
struct Shelves {
    at: UVec2,
    tallest: u32,
}

impl Shelves {
    fn place(&mut self, size: UVec2) -> UVec2 {
        if self.at.x + size.x > WIDTH {
            self.at = UVec2::new(0, self.at.y + self.tallest);
            self.tallest = 0;
        }
        let place = self.at;
        // Spare pixels between pictures, so filtering cannot bleed.
        self.at.x += size.x + 2;
        self.tallest = self.tallest.max(size.y + 2);
        place
    }

    fn height(&self) -> u32 {
        self.at.y + self.tallest
    }
}

/// One look for a building, in four turns.
#[derive(Clone)]
pub struct BuildingArt {
    tiles: i32,
    /// The picture for each turn.
    index: [usize; 4],
    /// Size to draw each turn at, in world pixels.
    sizes: [Vec2; 4],
}

impl BuildingArt {
    /// The same pictures, drawn to fit another footprint.
    fn standing_on(&self, tiles: i32) -> Self {
        let scale = tiles as f32 / self.tiles as f32;
        Self {
            tiles,
            index: self.index,
            sizes: self.sizes.map(|s| s * scale),
        }
    }

    pub fn turn(&self, turns: u8) -> (usize, Vec2) {
        let t = usize::from(turns % 4);
        (self.index[t], self.sizes[t])
    }
}

/// One look for a walker.
#[derive(Clone)]
pub struct WalkerArt {
    /// First frame for each heading on screen.
    first: [usize; 4],
    frames: usize,
    /// Tiles walked in one pass of the frames.
    stride: f32,
    pub size: Vec2,
    /// From the feet to the middle of the sprite, in world pixels.
    pub lift: Vec2,
    /// Placeholders are white, to be coloured. Baked walkers are not tinted.
    pub tint: Option<Colour>,
}

impl WalkerArt {
    /// Steps follow the ground covered, so feet do not slide. `along` is the
    /// position in tiles, counted in the walking direction.
    pub fn frame(&self, heading: usize, along: f32) -> usize {
        let step = (along / self.stride).rem_euclid(1.0) * self.frames as f32;
        self.first[heading % 4] + (step as usize).min(self.frames - 1)
    }
}

/// All sprites share one texture, which lets the renderer batch them.
pub struct Sheet {
    pub image: Image,
    pub layout: TextureAtlasLayout,
    /// For each kind of building, a look for each level. One if it has none.
    kinds: Vec<Vec<Pictured<BuildingArt>>>,
    walkers: Vec<Pictured<WalkerArt>>,
    /// Looks for the benchmark's crowd scene.
    crowd: Vec<BuildingArt>,
    crowd_walkers: Vec<WalkerArt>,
}

/// Art, and the name of the picture that should replace it, if any.
struct Pictured<T> {
    sprite: String,
    art: T,
}

impl Sheet {
    /// A kind of building at a level, as the adventure numbers them.
    pub fn building(&self, kind: usize, level: usize) -> &BuildingArt {
        let looks = &self.kinds[kind];
        &looks[level.min(looks.len() - 1)].art
    }

    pub fn walker(&self, kind: usize) -> &WalkerArt {
        &self.walkers[kind].art
    }

    /// Any look that fits, for the benchmark. Baked art wins over placeholders.
    pub fn crowd_building(&self, tiles: i32, id: usize) -> &BuildingArt {
        let fits: Vec<_> = self.crowd.iter().filter(|b| b.tiles == tiles).collect();
        fits[id % fits.len()]
    }

    pub fn crowd_walker(&self, id: usize) -> &WalkerArt {
        &self.crowd_walkers[id % self.crowd_walkers.len()]
    }

    /// Plain shapes in the colours the adventure gives.
    pub fn placeholders(adventure: &Adventure) -> Self {
        let mut shelves = Shelves {
            at: UVec2::ZERO,
            tallest: 0,
        };
        let mut rects = Vec::new();
        let mut place = |size: UVec2| {
            let at = shelves.place(size);
            rects.push(URect::from_corners(at, at + size));
            rects.len() - 1
        };
        for _ in 0..WALKER_FRAMES {
            place(WALKER);
        }
        // The door shows on the left, on the right, or not at all.
        let mut to_draw = Vec::new();
        let mut building = |tiles: i32, look: &Look| {
            let size = block_px(tiles, look);
            let pictures = [Some(true), Some(false), None].map(|door| {
                let index = place(size);
                to_draw.push((index, look.clone(), door));
                index
            });
            let [left, right, none] = pictures;
            BuildingArt {
                tiles,
                index: [left, none, none, right],
                sizes: [size.as_vec2(); 4],
            }
        };
        let crowd = CROWD.map(|(tiles, look)| building(tiles, &look)).into();
        let mut kinds = Vec::new();
        for b in &adventure.buildings {
            let levels = b.home.iter().flat_map(|h| h.levels.iter().map(|l| &l.look));
            let mut looks: Vec<&Look> = levels.collect();
            if looks.is_empty() {
                looks.push(&b.look);
            }
            let looks = looks.into_iter().map(|look| Pictured {
                sprite: look.sprite.clone(),
                art: building(b.size, look),
            });
            kinds.push(looks.collect());
        }
        let size = UVec2::new(WIDTH, shelves.height());
        let mut canvas = Canvas::new(size);
        for (frame, rect) in rects[..WALKER_FRAMES].iter().enumerate() {
            draw_walker(&mut canvas, rect.min, frame as u32);
        }
        for (index, look, door) in &to_draw {
            draw_building(&mut canvas, rects[*index], look, *door);
        }
        let figure = |colour: Colour| WalkerArt {
            first: [0; 4],
            frames: WALKER_FRAMES,
            stride: 0.75,
            size: WALKER.as_vec2(),
            lift: Vec2::new(0.0, WALKER.y as f32 / 2.0),
            tint: Some(colour),
        };
        let walkers = adventure.walkers.iter().map(|w| Pictured {
            sprite: w.sprite.clone(),
            art: figure(w.colour),
        });
        let tunics = [
            [255, 255, 255],
            [242, 140, 115],
            [128, 178, 242],
            [242, 217, 115],
        ];
        Self {
            image: canvas.into_image(),
            layout: TextureAtlasLayout {
                size,
                textures: rects,
            },
            kinds,
            walkers: walkers.collect(),
            crowd,
            crowd_walkers: tunics.map(figure).into(),
        }
    }

    /// The last step before it is drawn.
    pub fn ready(mut self) -> Self {
        add_smaller_copies(&mut self.image);
        self
    }

    /// Put a baked sheet below the placeholders. Its pictures replace those of
    /// looks that name them, and the benchmark's of the same size.
    pub fn with_baked(mut self, json: &str, png: &[u8]) -> Result<Self, String> {
        let list: atlas::Atlas = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let baked = Image::from_buffer(
            png,
            ImageType::Extension("png"),
            CompressedImageFormats::NONE,
            true,
            ImageSampler::Default,
            RenderAssetUsages::MAIN_WORLD,
        )
        .map_err(|e| e.to_string())?;
        if baked.size() != UVec2::from(list.size)
            || baked.texture_descriptor.format != TextureFormat::Rgba8UnormSrgb
        {
            return Err("the picture and its list do not match".into());
        }
        let top = self.image.height();
        let size = UVec2::new(WIDTH.max(list.size[0]), top + list.size[1]);
        let mut canvas = Canvas::new(size);
        canvas.copy(&self.image, 0);
        canvas.copy(&baked, top);
        let mut layout = TextureAtlasLayout::new_empty(size);
        layout.textures = std::mem::take(&mut self.layout.textures);
        let fresh = |b: &BuildingArt| list.buildings.iter().all(|n| n.tiles as i32 != b.tiles);
        self.crowd.retain(fresh);
        let add = |layout: &mut TextureAtlasLayout, r: &atlas::Rect| {
            let at = UVec2::new(r.x, r.y + top);
            layout.add_texture(URect::from_corners(at, at + UVec2::new(r.w, r.h)));
        };
        let scale = TILE_W / list.px_per_tile as f32;
        for b in &list.buildings {
            let first = layout.textures.len();
            let art = BuildingArt {
                tiles: b.tiles as i32,
                index: [0, 1, 2, 3].map(|t| first + t),
                sizes: b.turns.map(|r| Vec2::new(r.w as f32, r.h as f32) * scale),
            };
            for r in b.turns {
                add(&mut layout, &r);
            }
            for look in self.kinds.iter_mut().flatten() {
                if look.sprite == b.name {
                    look.art = art.standing_on(look.art.tiles);
                }
            }
            self.crowd.push(art);
        }
        let mut crowd_walkers = Vec::new();
        for w in &list.walkers {
            let one = w.headings[0].first().copied().unwrap_or_default();
            let frames = w.headings[0].len();
            let same = |r: &atlas::Rect| (r.w, r.h) == (one.w, one.h);
            if frames == 0
                || !w
                    .headings
                    .iter()
                    .all(|h| h.len() == frames && h.iter().all(same))
                || w.stride <= 0.0
            {
                return Err(format!("{}: its frames do not match", w.name));
            }
            let size = Vec2::new(one.w as f32, one.h as f32);
            let feet = Vec2::new(w.feet[0] as f32, w.feet[1] as f32);
            let art = WalkerArt {
                first: [0, 1, 2, 3].map(|h| layout.textures.len() + h * frames),
                frames,
                stride: w.stride,
                size: size * scale,
                lift: (size / 2.0 - feet) * scale,
                tint: None,
            };
            for r in w.headings.iter().flatten() {
                add(&mut layout, r);
            }
            for look in &mut self.walkers {
                if look.sprite == w.name {
                    look.art = art.clone();
                }
            }
            crowd_walkers.push(art);
        }
        if !crowd_walkers.is_empty() {
            self.crowd_walkers = crowd_walkers;
        }
        self.image = canvas.into_image();
        self.layout = layout;
        Ok(self)
    }
}

/// `door` is whether it shows on the left wall, on the right, or not at all.
fn draw_building(canvas: &mut Canvas, rect: URect, look: &Look, door: Option<bool>) {
    const DOOR: Colour = [92, 60, 40];
    let size = rect.size();
    let (half_w, half_h) = (size.x as f32 / 2.0, size.x as f32 / 4.0);
    let wall = wall_px(look) as f32;
    for y in 0..size.y {
        for x in 0..size.x {
            let across = (x as f32 + 0.5 - half_w) / half_w; // -1 to 1
            let down = y as f32 + 0.5;
            let edge = (1.0 - across.abs()) * half_h;
            let (roof_top, roof_bottom) = (half_h - edge, half_h + edge);
            if down < roof_top || down >= roof_bottom + wall {
                continue;
            }
            let left = across < 0.0;
            let light = if left { 0.95 } else { 0.72 };
            // From -1 to 1 along each side of the footprint, seen from above.
            let level = (down - half_h) / half_h;
            let (u, v) = (level + across, level - across);
            let colour = if down < roof_bottom {
                match look.shape {
                    Shape::Block => shade(look.roof, 1.0 - 0.15 * stripe(u, 0.25, 0.04)),
                    Shape::Courtyard if u.abs().max(v.abs()) < 0.5 => {
                        // The two inner walls that face the viewer, then the floor.
                        let inner = (level + 0.5 - across.abs() * 0.5) * half_h;
                        match inner < wall * 0.6 {
                            true => shade(look.walls, if left { 0.72 } else { 0.9 }),
                            false => shade(look.walls, 0.82),
                        }
                    }
                    Shape::Courtyard => shade(look.roof, 1.0 - 0.15 * stripe(u, 0.25, 0.04)),
                    // Furrows between rows of crops.
                    Shape::Field if stripe(u, 0.2, 0.07) > 0.0 => look.roof,
                    Shape::Field => shade(look.walls, 0.9 + ((x * 7 + y * 5) % 9) as f32 * 0.02),
                }
            } else if look.shape == Shape::Field {
                shade(look.walls, light * 0.8)
            } else {
                let is_door = door == Some(left)
                    && (across.abs() - 0.5).abs() < 0.12
                    && down - roof_bottom > wall * 0.45;
                shade(if is_door { DOOR } else { look.walls }, light)
            };
            canvas.put(rect.min.x + x, rect.min.y + y, colour);
        }
    }
}

/// 1 on lines this far apart and this wide, and 0 between them.
fn stripe(at: f32, apart: f32, wide: f32) -> f32 {
    f32::from(u8::from((at + 2.0).rem_euclid(apart) < wide))
}

/// White tunic, so that a tint can tell walkers apart.
fn draw_walker(canvas: &mut Canvas, at: UVec2, frame: u32) {
    let stride = [0, 2, 0, -2][frame as usize];
    for y in 0..WALKER.y {
        for x in 0..WALKER.x {
            let (dx, dy) = (x as i32 - 6, y as i32);
            let colour = match dy {
                0..7 if dx * dx + (dy - 3) * (dy - 3) <= 11 => [214, 160, 120],
                7..18 if dx.abs() <= 3 + dy / 9 => [250, 250, 250],
                18..24 if dx == -2 - stride / 2 || dx == 2 + stride / 2 => [150, 100, 70],
                _ => continue,
            };
            canvas.put(at.x + x, at.y + y, colour);
        }
    }
}

const GROUND_PX: u32 = 32;
/// What the ground atlas holds after the terrains.
pub const ROAD: usize = 0;
pub const ROADBLOCK: usize = 1;

/// Square, seen from above. The ground mesh squashes each tile into a diamond.
pub fn ground_atlas(terrains: &[Colour]) -> Image {
    const PAVING: Colour = [200, 184, 150];
    let colours = terrains.iter().chain([&PAVING, &PAVING]);
    let tiles = terrains.len() + 2;
    let mut canvas = Canvas::new(UVec2::new(GROUND_PX * tiles as u32, GROUND_PX));
    for (tile, &colour) in colours.enumerate() {
        let paved = tile >= terrains.len();
        let blocked = tile == terrains.len() + ROADBLOCK;
        for y in 0..GROUND_PX {
            for x in 0..GROUND_PX {
                // A cheap fixed speckle.
                let noise = (x * 7 + y * 13 + x * y * 3) % 11;
                let barrier = blocked && (x.abs_diff(y) < 5 || (x + y).abs_diff(GROUND_PX) < 5);
                let kerb = paved && (x % 16 == 0 || y % 16 == 0);
                let light = 0.94 + noise as f32 * 0.01 - if kerb { 0.08 } else { 0.0 };
                let colour = if barrier { [176, 56, 44] } else { colour };
                canvas.put(tile as u32 * GROUND_PX + x, y, shade(colour, light));
            }
        }
    }
    canvas.into_image()
}

/// Horizontal texture range of a ground tile, inset to avoid bleeding.
pub fn ground_u(tile: usize, terrains: usize) -> (f32, f32) {
    let width = (GROUND_PX * (terrains as u32 + 2)) as f32;
    let left = (tile as u32 * GROUND_PX) as f32;
    (
        (left + 0.5) / width,
        (left + GROUND_PX as f32 - 0.5) / width,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_games_pictures_are_readable_and_every_building_has_one() {
        let list = crate::pictures();
        let known = |name: &str| list.buildings.iter().any(|b| b.name == name);
        for adventure in crate::games() {
            let sheet = Sheet::placeholders(&adventure);
            sheet
                .with_baked(crate::PICTURE_LIST, crate::PICTURES)
                .unwrap();
            for b in &adventure.buildings {
                let levels = b.home.iter().flat_map(|h| h.levels.iter().map(|l| &l.look));
                for look in levels.chain([&b.look]) {
                    assert!(known(&look.sprite), "{}: {:?}", b.name, look.sprite);
                }
            }
        }
    }

    #[test]
    fn smaller_copies_keep_colours_apart_from_see_through_pixels() {
        let mut canvas = Canvas::new(UVec2::new(4, 2));
        canvas.put(0, 0, [200, 100, 50]);
        canvas.put(2, 0, [10, 20, 30]);
        canvas.put(3, 1, [30, 40, 50]);
        let mut image = canvas.into_image();
        add_smaller_copies(&mut image);
        assert_eq!(image.texture_descriptor.mip_level_count, 2);
        let data = image.data.unwrap();
        assert_eq!(data[32..], [200, 100, 50, 63, 20, 30, 40, 127]);
    }

    #[test]
    fn baked_art_replaces_only_the_looks_that_name_it() {
        let mut adventure = crate::games().remove(0);
        let sprite = |a: &mut Adventure, id: &str, name: &str| {
            let kind = content::find(&a.buildings, id).unwrap();
            a.buildings[kind].look.sprite = name.into();
            kind
        };
        let press = sprite(&mut adventure, "olive-press", "a");
        // Twice as wide as the picture was made for.
        let theatre = sprite(&mut adventure, "theatre", "a");
        adventure.walkers[1].sprite = "w".into();
        let plain = Sheet::placeholders(&adventure);
        let top = plain.image.height();
        let mut png = std::io::Cursor::new(Vec::new());
        Canvas::new(UVec2::splat(64))
            .into_image()
            .try_into_dynamic()
            .unwrap()
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        let rect = r#"{"x":8,"y":4,"w":32,"h":40}"#;
        let list = |side: u32| {
            format!(
                r#"{{"px_per_tile":16,"size":[{side},64],"buildings":[
                    {{"name":"a","tiles":2,"turns":[{rect},{rect},{rect},{rect}]}}],
                    "walkers":[{{"name":"w","stride":0.5,"feet":[10,8],
                    "headings":[[{rect},{rect}],[{rect},{rect}],[{rect},{rect}],[{rect},{rect}]]}}]}}"#
            )
        };
        let sheet = Sheet::placeholders(&adventure)
            .with_baked(&list(64), png.get_ref())
            .unwrap();
        let (index, size) = sheet.building(press, 0).turn(3);
        // Drawn at the game's 64 pixels a tile, not the sheet's 16.
        assert_eq!(size, Vec2::new(128.0, 160.0));
        assert_eq!(sheet.layout.textures[index].min, UVec2::new(8, 4 + top));
        assert_eq!(sheet.crowd_building(2, 7).turn(3).0, index);
        let large = sheet.building(theatre, 0).turn(3);
        assert_eq!(large, (index, Vec2::new(256.0, 320.0)));
        let (now, before) = (sheet.building(0, 4), plain.building(0, 4));
        assert_eq!(now.turn(1), before.turn(1));
        assert_eq!(sheet.walker(0).tint, Some(adventure.walkers[0].colour));
        let walker = sheet.walker(1);
        assert_eq!(walker.lift, Vec2::new(6.0, 12.0) * 4.0);
        // Half a tile per pass of two frames; backwards positions work too.
        let start = walker.frame(2, 0.0);
        let steps = [0.2, 0.3, 0.5, -0.1].map(|at| walker.frame(2, at) - start);
        assert_eq!(steps, [0, 1, 0, 1]);
        assert_eq!(walker.frame(3, 0.0), start + 2);
        assert!(
            Sheet::placeholders(&adventure)
                .with_baked(&list(32), png.get_ref())
                .is_err()
        );
    }
}
