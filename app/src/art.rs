//! Placeholder art, drawn in code, plus any sprites from the baker.

use bevy::asset::RenderAssetUsages;
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use bevy::math::{URect, UVec2, Vec2};
use bevy::prelude::{Image, TextureAtlasLayout};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::collections::HashMap;

use content::{Adventure, Colour, Look, Picture, Shape};
use package::{Files, picture};

use crate::iso::{TILE_H, TILE_W};

/// Every phone and browser can use a texture this wide.
const WIDTH: u32 = 2048;
const WALKER_FRAMES: usize = 4;
pub const WALKER: UVec2 = UVec2::new(12, 24);
/// Its place among the pictures, after the walkers.
const BALL: usize = WALKER_FRAMES;
const BALL_PX: u32 = 32;

pub struct Canvas {
    size: UVec2,
    data: Vec<u8>,
}

impl Canvas {
    pub fn new(size: UVec2) -> Self {
        Self {
            size,
            data: vec![0; (size.x * size.y * 4) as usize],
        }
    }

    pub fn put(&mut self, x: u32, y: u32, [r, g, b]: [u8; 3]) {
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

    fn put_image(&mut self, from: &image::RgbaImage, at: UVec2) {
        let row = from.width() as usize * 4;
        for (y, line) in from.as_raw().chunks_exact(row).enumerate() {
            let to = ((at.y as usize + y) * self.size.x as usize + at.x as usize) * 4;
            self.data[to..to + row].copy_from_slice(line);
        }
    }

    pub fn into_image(self) -> Image {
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

/// A picture that is shown by itself, and not in the town.
pub fn alone(picture: image::RgbaImage) -> Image {
    let mut canvas = Canvas::new(picture.dimensions().into());
    canvas.put_image(&picture, UVec2::ZERO);
    canvas.into_image()
}

/// Adds copies at a half, a quarter and so on, for the graphics card to use when
/// the view is far away: it is faster, and thin lines do not flicker.
pub fn add_smaller_copies(image: &mut Image) {
    const COPIES: u32 = 4;
    let Some(data) = &mut image.data else { return };
    let size = image.texture_descriptor.size;
    // Avoid doubling a large atlas allocation for a mip chain of at most one third.
    data.reserve_exact(data.len() / 3);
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

pub fn shade([r, g, b]: [u8; 3], f: f32) -> [u8; 3] {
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
    /// From the nearest corner of the footprint to the bottom centre of each.
    shifts: [Vec2; 4],
}

impl BuildingArt {
    /// The same pictures, drawn to fit another footprint.
    fn standing_on(&self, tiles: i32) -> Self {
        let scale = tiles as f32 / self.tiles as f32;
        Self {
            tiles,
            index: self.index,
            sizes: self.sizes.map(|s| s * scale),
            shifts: self.shifts.map(|s| s * scale),
        }
    }

    /// From the nearest corner of the footprint to the bottom centre of the
    /// picture for a turn.
    pub fn shift(&self, turns: u8) -> Vec2 {
        self.shifts[usize::from(turns % 4)]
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
    /// For each heading, its size and how far its middle is from the feet, in
    /// world pixels.
    shapes: [(Vec2, Vec2); 4],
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

    /// Offset each marcher within the cycle. A halted rank uses the planted pose.
    pub fn march(&self, heading: usize, distance: f32, slot: i32, moving: bool) -> usize {
        let along = if moving {
            distance + self.stride * slot as f32 * 0.37
        } else {
            0.0
        };
        self.frame(heading, along)
    }

    /// Its size, and from its feet to its middle.
    pub fn shape(&self, heading: usize) -> (Vec2, Vec2) {
        self.shapes[heading % 4]
    }
}

/// A walker's shape, with the feet at the middle of the bottom edge.
fn standing(size: Vec2) -> (Vec2, Vec2) {
    (size, Vec2::new(0.0, size.y / 2.0))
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
    /// Where the pictures that come with the game are, by name.
    named: HashMap<String, usize>,
    villa_styles: Vec<BuildingArt>,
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

    /// Vary the orientation of neighbouring courtyard homes. Position stays
    /// constant across camera turns, upgrades and save/load.
    pub fn placed(&self, kind: usize, level: usize, x: i32, y: i32) -> (&BuildingArt, u8) {
        let looks = &self.kinds[kind];
        let look = &looks[level.min(looks.len() - 1)];
        if !["nile-house-", "han-house-", "sumer-house-"]
            .iter()
            .any(|prefix| look.sprite.starts_with(prefix))
        {
            return (&look.art, 0);
        }
        let hash = (x as u32).wrapping_mul(0x9e3779b9) ^ (y as u32).wrapping_mul(0x85ebca6b);
        let facing = ((hash ^ (hash >> 16)) & 3) as u8;
        let art = if look.sprite == "nile-house-8" && look.art.tiles == 2 {
            let style = (hash >> 5) as usize % (self.villa_styles.len() + 1);
            self.villa_styles.get(style).unwrap_or(&look.art)
        } else {
            &look.art
        };
        (art, facing)
    }

    /// One of the game's own pictures of a building or a walker, on the sheet.
    pub fn named(&self, name: &str) -> Option<usize> {
        self.named.get(name).copied()
    }

    /// The picture of a white ball.
    pub fn ball(&self) -> usize {
        BALL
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
        place(UVec2::splat(BALL_PX));
        // The door shows on the left, on the right, or not at all.
        let mut to_draw = Vec::new();
        let mut building = |tiles: i32, look: &Look, doors: bool| {
            let size = block_px(tiles, look);
            let pictures = [Some(true), Some(false), None].map(|door| {
                let index = place(size);
                to_draw.push((index, look.clone(), door.filter(|_| doors)));
                index
            });
            let [left, right, none] = pictures;
            BuildingArt {
                tiles,
                index: [left, none, none, right],
                sizes: [size.as_vec2(); 4],
                shifts: [Vec2::ZERO; 4],
            }
        };
        let crowd = CROWD
            .map(|(tiles, look)| building(tiles, &look, true))
            .into();
        let mut kinds = Vec::new();
        for b in &adventure.buildings {
            // Nobody goes into a wall.
            let doors = b.jobs > 0 || b.defence.is_none_or(|d| d.gate);
            let looks = b.looks().map(|look| Pictured {
                sprite: look.sprite.clone(),
                art: building(b.size, look, doors),
            });
            kinds.push(looks.collect());
        }
        let size = UVec2::new(WIDTH, shelves.height());
        let mut canvas = Canvas::new(size);
        for (frame, rect) in rects[..WALKER_FRAMES].iter().enumerate() {
            draw_walker(&mut canvas, rect.min, frame as u32);
        }
        draw_ball(&mut canvas, rects[BALL].min);
        for (index, look, door) in &to_draw {
            draw_building(&mut canvas, rects[*index], look, *door);
        }
        let figure = |colour: Colour| WalkerArt {
            first: [0; 4],
            frames: WALKER_FRAMES,
            stride: 0.75,
            shapes: [standing(WALKER.as_vec2()); 4],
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
            named: HashMap::new(),
            villa_styles: Vec::new(),
        }
    }

    /// The last step before it is drawn.
    pub fn ready(mut self) -> Self {
        add_smaller_copies(&mut self.image);
        self
    }

    /// Put a baked sheet below the placeholders. Its pictures replace those of
    /// looks that name them, and the benchmark's of the same size.
    pub fn with_shipped(self, adventure: &Adventure) -> Result<Self, String> {
        let sheets = [
            ("nile-", crate::NILE_LIST, crate::NILE_PICTURES),
            ("han-", crate::HAN_LIST, crate::HAN_PICTURES),
            ("sumer-", crate::SUMER_LIST, crate::SUMER_PICTURES),
            ("", crate::PICTURE_LIST, crate::PICTURES),
        ];
        let mut names = sheets.map(|_| std::collections::HashSet::new());
        let buildings = adventure
            .buildings
            .iter()
            .flat_map(|b| b.looks())
            .map(|l| l.sprite.as_str());
        let walkers = adventure.walkers.iter().map(|w| w.sprite.as_str());
        for name in buildings.chain(walkers).chain(adventure.told_with()) {
            if !name.is_empty()
                && crate::illustrations::png(name).is_none()
                && !name.starts_with(content::OWN_PICTURE)
            {
                let index = sheets
                    .iter()
                    .position(|(prefix, _, _)| name.starts_with(prefix))
                    .unwrap();
                names[index].insert(name);
            }
        }
        let mut base = self;
        let mixed = names.iter().filter(|used| !used.is_empty()).count() > 1;
        for ((_, json, bytes), used) in sheets.into_iter().zip(names) {
            if used.is_empty() {
                continue;
            }
            if !mixed {
                return base.with_baked(json, bytes);
            }
            let mut list: atlas::Atlas = serde_json::from_str(json).map_err(|e| e.to_string())?;
            list.buildings.retain(|b| {
                used.contains(b.name.as_str())
                    || (used.contains("nile-house-8") && b.name.starts_with("nile-house-8-"))
            });
            list.walkers.retain(|w| used.contains(w.name.as_str()));
            if !list.buildings.is_empty() || !list.walkers.is_empty() {
                base = base.attach(list, bytes, true)?;
            }
        }
        Ok(base)
    }

    pub fn with_baked(self, json: &str, png: &[u8]) -> Result<Self, String> {
        let list: atlas::Atlas = serde_json::from_str(json).map_err(|e| e.to_string())?;
        self.attach(list, png, false)
    }

    fn attach(mut self, mut list: atlas::Atlas, png: &[u8], compact: bool) -> Result<Self, String> {
        let baked = Image::from_buffer(
            png,
            ImageType::Extension(if png.starts_with(b"RIFF") {
                "webp"
            } else {
                "png"
            }),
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
        // A mixed library must not append two full textures. Move only
        // referenced frames, keeping their indices and anchor points.
        let mut copies = Vec::new();
        if compact {
            let mut shelves = Shelves {
                at: UVec2::ZERO,
                tallest: 0,
            };
            let buildings = list.buildings.iter_mut().flat_map(|b| &mut b.turns);
            let walkers = list
                .walkers
                .iter_mut()
                .flat_map(|w| w.headings.iter_mut().flatten());
            for r in buildings.chain(walkers) {
                let at = shelves.place(UVec2::new(r.w, r.h));
                copies.push((*r, at));
                r.x = at.x;
                r.y = at.y;
            }
            list.size = [WIDTH, shelves.height()];
        }
        let size = UVec2::new(self.image.width().max(list.size[0]), top + list.size[1]);
        let mut canvas = Canvas::new(size);
        canvas.copy(&self.image, 0);
        if compact {
            let pixels = baked.data.as_ref().ok_or("Missing baked pixels")?;
            for (r, at) in copies {
                for dy in 0..r.h {
                    let start = (((r.y + dy) * baked.width() + r.x) * 4) as usize;
                    let dest = (((top + at.y + dy) * size.x + at.x) * 4) as usize;
                    let bytes = r.w as usize * 4;
                    canvas.data[dest..dest + bytes].copy_from_slice(&pixels[start..start + bytes]);
                }
            }
        } else {
            canvas.copy(&baked, top);
        }
        drop(baked);
        let mut layout = TextureAtlasLayout::new_empty(size);
        layout.textures = std::mem::take(&mut self.layout.textures);
        let fresh = |b: &BuildingArt| list.buildings.iter().all(|n| n.tiles as i32 != b.tiles);
        self.crowd.retain(fresh);
        let add = |layout: &mut TextureAtlasLayout, r: &atlas::Rect| {
            let at = UVec2::new(r.x, r.y + top);
            layout.add_texture(URect::from_corners(at, at + UVec2::new(r.w, r.h)));
        };
        for b in &list.buildings {
            let first = layout.textures.len();
            let stands = b.stands.unwrap_or(b.turns.map(|r| atlas::Stand {
                corner: [r.w as i32 / 2, 0],
                wide: b.tiles * list.px_per_tile,
            }));
            let scale = stands.map(|s| b.tiles as f32 * TILE_W / s.wide.max(1) as f32);
            let art = BuildingArt {
                tiles: b.tiles as i32,
                index: [0, 1, 2, 3].map(|t| first + t),
                sizes: std::array::from_fn(|t| {
                    Vec2::new(b.turns[t].w as f32, b.turns[t].h as f32) * scale[t]
                }),
                shifts: std::array::from_fn(|t| {
                    let [x, y] = stands[t].corner.map(|v| v as f32);
                    Vec2::new(b.turns[t].w as f32 / 2.0 - x, -y) * scale[t]
                }),
            };
            for r in b.turns {
                add(&mut layout, &r);
            }
            self.named.insert(b.name.clone(), art.index[0]);
            self.use_for_buildings(&b.name, &art);
            if b.name.starts_with("nile-house-8-") {
                self.villa_styles.push(art.clone());
            }
            self.crowd.push(art);
        }
        let mut crowd_walkers = Vec::new();
        let scale = TILE_W / list.px_per_tile as f32;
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
                shapes: [(size * scale, (size / 2.0 - feet) * scale); 4],
                tint: None,
            };
            for r in w.headings.iter().flatten() {
                add(&mut layout, r);
            }
            self.named.insert(w.name.clone(), art.first[0]);
            self.use_for_walkers(&w.name, &art);
            crowd_walkers.push(art);
        }
        if !crowd_walkers.is_empty() {
            self.crowd_walkers = crowd_walkers;
        }
        self.image = canvas.into_image();
        self.layout = layout;
        Ok(self)
    }

    fn use_for_buildings(&mut self, name: &str, art: &BuildingArt) {
        for look in self.kinds.iter_mut().flatten() {
            if look.sprite == name {
                look.art = art.standing_on(look.art.tiles);
            }
        }
    }

    fn use_for_walkers(&mut self, name: &str, art: &WalkerArt) {
        for look in &mut self.walkers {
            if look.sprite == name {
                look.art = art.clone();
            }
        }
    }

    /// Put the adventure's own pictures below the rest, for the looks that name
    /// them. A picture whose file is not there leaves the plain shape.
    pub fn with_own(mut self, pictures: &[Picture], files: &Files) -> Result<Self, String> {
        let there =
            |p: &&Picture| !p.files.is_empty() && p.files.iter().all(|f| files.contains_key(f));
        let drawn = |p: &&Picture| !p.story && there(p);
        let pictures: Vec<&Picture> = pictures.iter().filter(drawn).collect();
        let mut names: Vec<&String> = pictures.iter().flat_map(|p| &p.files).collect();
        names.sort();
        names.dedup();
        if names.is_empty() {
            return Ok(self);
        }
        let decode = |name: &&String| {
            let image = picture::decode(&files[*name]);
            image.map_err(|e| format!("{name}: {e}"))
        };
        let images = names.iter().map(decode).collect::<Result<Vec<_>, _>>()?;
        let sizes: Vec<_> = images.iter().map(|i| i.dimensions()).collect();
        let (places, height) = picture::pack(&sizes);
        if height > picture::ROOM {
            return Err("The adventure's pictures take more room than there is.".into());
        }

        let top = self.image.height();
        let size = UVec2::new(self.image.width().max(WIDTH), top + height);
        let mut canvas = Canvas::new(size);
        canvas.copy(&self.image, 0);
        self.layout.size = size;
        let first = self.layout.textures.len();
        for (image, (x, y)) in images.iter().zip(places) {
            let at = UVec2::new(x, y + top);
            canvas.put_image(image, at);
            let end = at + UVec2::from(image.dimensions());
            self.layout.add_texture(URect::from_corners(at, end));
        }
        self.image = canvas.into_image();

        for p in pictures {
            let place = |file| first + names.binary_search(&file).expect("listed above");
            let steps = p.steps();
            let index = [0, 1, 2, 3].map(|side| place(&p.files[side * steps % p.files.len()]));
            let part = p.size as f32 / 100.0;
            let sized = |by: fn(Vec2) -> f32| {
                index.map(|i| {
                    let size = self.layout.textures[i].size().as_vec2();
                    size * by(size) * part
                })
            };
            let building = BuildingArt {
                tiles: 1,
                index,
                sizes: sized(|s| TILE_W / s.x),
                shifts: [Vec2::ZERO; 4],
            };
            let shapes = sized(|s| WALKER.y as f32 / s.y).map(standing);
            // Its steps in a row, though images that repeat are on the sheet once.
            let start = self.layout.textures.len();
            for i in 0..4 * steps {
                let step = self.layout.textures[place(&p.files[i % p.files.len()])];
                self.layout.add_texture(step);
            }
            let walker = WalkerArt {
                first: [0, 1, 2, 3].map(|side| start + side * steps),
                frames: steps,
                stride: p.walk.map_or(1.0, |w| w.stride.max(1) as f32 / 100.0),
                shapes,
                tint: None,
            };
            self.use_for_buildings(&p.id, &building);
            self.use_for_walkers(&p.id, &walker);
        }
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

/// A white one, to be coloured.
fn draw_ball(canvas: &mut Canvas, at: UVec2) {
    let middle = BALL_PX as f32 / 2.0;
    for y in 0..BALL_PX {
        for x in 0..BALL_PX {
            let from = Vec2::new(x as f32 + 0.5 - middle, y as f32 + 0.5 - middle);
            if from.length() < middle - 1.0 {
                canvas.put(at.x + x, at.y + y, [255; 3]);
            }
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marching_uses_four_poses_and_halts_on_the_planted_foot() {
        let adventure = crate::games()
            .into_iter()
            .find(|a| a.name == "The Black Sails")
            .expect("The Black Sails fields all troop types");
        let sheet = Sheet::placeholders(&adventure)
            .with_baked(crate::PICTURE_LIST, crate::PICTURES)
            .unwrap();
        for name in [
            "militiaman",
            "archer",
            "hoplite",
            "rider",
            "raider",
            "corsair",
            "watchman",
        ] {
            let walker = sheet.walker(content::find(&adventure.walkers, name).unwrap());
            for heading in 0..4 {
                let start = walker.frame(heading, 0.0);
                let poses = [0, 1, 2, 3, 4].map(|step| {
                    walker.march(heading, (step as f32 + 0.1) * walker.stride / 4.0, 0, true)
                        - start
                });
                assert_eq!(poses, [0, 1, 2, 3, 0], "{name}");
                assert_ne!(walker.march(heading, 0.0, 1, true), start);
                assert_eq!(walker.march(heading, 0.4, 1, false), start);
            }
        }
    }

    #[test]
    fn river_walkers_have_eight_poses_in_four_directions() {
        let games = crate::games();
        for (name, prefix) in [
            ("The Measure of the Nile", "nile-"),
            ("The Willow Canal", "han-"),
            ("The Reed Ledger", "sumer-"),
        ] {
            let a = games.iter().find(|a| a.name == name).unwrap();
            let sheet = Sheet::placeholders(a).with_shipped(a).unwrap();
            for (i, walker) in a.walkers.iter().enumerate() {
                let art = sheet.walker(i);
                assert!(walker.sprite.starts_with(prefix));
                assert_eq!(art.frames, 8);
                let mut frames = std::collections::HashSet::new();
                for dir in 0..4 {
                    for step in 0..8 {
                        let frame = art.frame(dir, (step as f32 + 0.1) * art.stride / 8.);
                        assert!(frames.insert(frame));
                        let rect = sheet.layout.textures[frame];
                        assert!(rect.max.y <= sheet.image.height());
                        assert!(rect.max.x <= sheet.image.width());
                    }
                }
            }
        }
    }

    #[test]
    fn custom_adventures_can_mix_all_four_styles() {
        let mut a = crate::games()
            .into_iter()
            .find(|a| a.name == "The Measure of the Nile")
            .unwrap();
        a.walkers[1].sprite = "han-settler".into();
        a.walkers[2].sprite = "sumer-settler".into();
        a.walkers[0].sprite = "settler".into();
        let mixed = Sheet::placeholders(&a).with_shipped(&a).unwrap();
        for name in ["settler", "nile-mason", "han-settler", "sumer-settler"] {
            assert!(mixed.named(name).is_some(), "{name}");
        }
        assert!(mixed.image.height() <= 8192, "{}", mixed.image.height());
    }

    #[test]
    fn the_games_pictures_are_readable_and_everything_has_one() {
        let list = crate::pictures();
        let taken = |name: &String| name.starts_with(content::OWN_PICTURE);
        let names = list.buildings.iter().map(|b| &b.name);
        assert!(!names.chain(list.walkers.iter().map(|w| &w.name)).any(taken));
        for adventure in crate::games() {
            let sheet = Sheet::placeholders(&adventure);
            let loaded = sheet.with_shipped(&adventure).unwrap();
            assert!(loaded.image.height() <= 8192);
            if adventure.name == "The Measure of the Nile" {
                assert!(loaded.named("nile-stadium").is_some());
                let variants: std::collections::HashSet<_> = (17..33)
                    .step_by(2)
                    .map(|x| loaded.placed(0, 7, x, 24).0.turn(0).0)
                    .collect();
                assert_eq!(variants.len(), 3);
                for level in 1..8 {
                    assert_eq!(
                        loaded.placed(0, level, 17, 24).1,
                        loaded.placed(0, 0, 17, 24).1
                    );
                }
            }
            for b in &adventure.buildings {
                for look in b.looks() {
                    assert!(
                        loaded.named(&look.sprite).is_some(),
                        "{}: {:?}",
                        b.name,
                        look.sprite
                    );
                }
            }
            for w in &adventure.walkers {
                let drawn = loaded.named(&w.sprite).is_some();
                assert!(drawn, "{}: {:?}", w.name, w.sprite);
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

    /// A see-through image with one coloured column on its left edge.
    fn own(w: u32, h: u32, red: u8) -> picture::Ready {
        let image = image::RgbaImage::from_fn(w, h, |x, y| {
            image::Rgba([
                red,
                0,
                0,
                if x == 0 || y == 0 || x == w - 1 {
                    255
                } else {
                    0
                },
            ])
        });
        let mut png = std::io::Cursor::new(Vec::new());
        image.write_to(&mut png, image::ImageFormat::Png).unwrap();
        picture::prepare(png.get_ref()).unwrap()
    }

    #[test]
    fn an_adventures_own_pictures_are_drawn_where_it_names_them() {
        let mut adventure = crate::games().remove(0);
        let (one, two) = (own(100, 50, 9), own(40, 80, 7));
        let name = |f: &picture::Ready| f.file.clone();
        let picture = |id: &str, files, size| Picture {
            id: id.into(),
            name: id.into(),
            files,
            size,
            walk: None,
            story: false,
        };
        adventure.pictures = vec![
            picture(
                "own-a",
                vec![name(&one), name(&two), name(&one), name(&one)],
                100,
            ),
            picture("own-b", vec![name(&two)], 200),
            picture("own-gone", vec!["gone.png".into()], 100),
        ];
        let press = content::find(&adventure.buildings, "olive-press").unwrap();
        adventure.buildings[press].look.sprite = "own-a".into();
        adventure.buildings[press + 1].look.sprite = "own-gone".into();
        adventure.walkers[1].sprite = "own-b".into();
        let mut files = Files::new();
        files.insert(name(&one), one.png.clone());
        files.insert(name(&two), two.png.clone());
        let sheet = Sheet::placeholders(&adventure);
        let plain = sheet.building(press + 1, 0).turn(0);
        let sheet = sheet.with_own(&adventure.pictures, &files).unwrap();

        // As wide as the building, whatever the image measures.
        let wide = adventure.buildings[press].size as f32 * TILE_W;
        let (first, size) = sheet.building(press, 0).turn(0);
        assert_eq!(size, Vec2::new(wide, wide / 2.0));
        let (second, size) = sheet.building(press, 0).turn(1);
        assert_eq!(size, Vec2::new(wide, wide * 2.0));
        let red = |index: usize| {
            let at = sheet.layout.textures[index].min;
            let data = sheet.image.data.as_ref().unwrap();
            data[((at.y * sheet.image.width() + at.x) * 4) as usize]
        };
        assert_eq!((red(first), red(second)), (9, 7));
        // Twice as tall as the plain walkers, on its feet.
        let walker = sheet.walker(1);
        let tall = WALKER.y as f32 * 2.0;
        assert_eq!(
            walker.shape(3),
            (Vec2::new(tall / 2.0, tall), Vec2::new(0.0, tall / 2.0))
        );
        let step = walker.frame(2, 0.7);
        assert_eq!((red(step), walker.tint), (7, None));
        assert_eq!(sheet.building(press + 1, 0).turn(0), plain);
    }

    #[test]
    fn an_own_walker_takes_the_steps_of_the_side_it_shows() {
        let mut adventure = crate::games().remove(0);
        let steps: Vec<_> = (0..8).map(|n| own(20, 40, 10 + n)).collect();
        adventure.pictures = vec![Picture {
            id: "own-a".into(),
            name: "a".into(),
            files: steps.iter().map(|s| s.file.clone()).collect(),
            size: 100,
            walk: Some(content::Walk {
                steps: 2,
                stride: 50,
            }),
            story: false,
        }];
        adventure.walkers[1].sprite = "own-a".into();
        let files = steps.into_iter().map(|s| (s.file, s.png)).collect();
        let sheet = Sheet::placeholders(&adventure);
        let sheet = sheet.with_own(&adventure.pictures, &files).unwrap();
        let walker = sheet.walker(1);
        let red = |heading, along| {
            let at = sheet.layout.textures[walker.frame(heading, along)].min;
            let data = sheet.image.data.as_ref().unwrap();
            data[((at.y * sheet.image.width() + at.x) * 4) as usize]
        };
        // Half a tile for a round, so each step lasts a quarter.
        assert_eq!([0.0, 0.3, 0.5].map(|along| red(0, along)), [10, 11, 10]);
        assert_eq!([1, 2, 3].map(|side| red(side, 0.3)), [13, 15, 17]);
    }

    #[test]
    fn the_games_buildings_stand_on_their_tiles() {
        let sheet = Sheet::placeholders(&crate::games().remove(0));
        let plain = sheet.layout.textures.len();
        let sheet = sheet
            .with_baked(crate::PICTURE_LIST, crate::PICTURES)
            .unwrap();
        let data = sheet.image.data.as_ref().unwrap();
        let wide = sheet.image.width();
        for (i, b) in crate::pictures().buildings.iter().enumerate() {
            let stands = b.stands.expect("`tools/picturegen/stand.py` was not run");
            for (turn, stand) in stands.iter().enumerate() {
                let r = sheet.layout.textures[plain + i * 4 + turn];
                let [x, y] = stand.corner;
                // Around the corner, for a base with a chipped or rounded one.
                let columns = (x - 12).max(0)..(x + 12).min(r.width() as i32);
                let empty = columns
                    .map(|x| {
                        let solid = |up: &u32| {
                            let at = (r.max.y - 1 - up) * wide + r.min.x + x as u32;
                            data[(at * 4 + 3) as usize] >= 128
                        };
                        (0..r.height()).find(solid).unwrap_or(r.height()) as i32
                    })
                    .min();
                let off = empty.unwrap() - y;
                assert!(off.abs() <= 24, "{} turn {turn}: {off} pixels", b.name);
            }
        }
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
        assert_eq!(walker.shape(1).1, Vec2::new(6.0, 12.0) * 4.0);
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
