//! Placeholder art, drawn in code, plus any sprites from the baker.

use bevy::asset::RenderAssetUsages;
use bevy::image::{CompressedImageFormats, ImageSampler, ImageType};
use bevy::math::{URect, UVec2, Vec2};
use bevy::prelude::{Image, TextureAtlasLayout};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::iso::{TILE_H, TILE_W};

const ATLAS: UVec2 = UVec2::new(1024, 1024);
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

fn shade([r, g, b]: [u8; 3], f: f32) -> [u8; 3] {
    [r, g, b].map(|c| (f32::from(c) * f).min(255.0) as u8)
}

/// A placeholder building: a tiled box, or a field if it has hardly any walls.
struct Shape {
    /// Empty for the benchmark's crowd scene.
    name: &'static str,
    tiles: i32,
    walls: u32,
    roof: [u8; 3],
    /// Where its four turns start in the atlas.
    at: UVec2,
}

const fn shape(name: &'static str, tiles: i32, walls: u32, roof: [u8; 3], at: [u32; 2]) -> Shape {
    Shape {
        name,
        tiles,
        walls,
        roof,
        at: UVec2::new(at[0], at[1]),
    }
}

const SHAPES: [Shape; 8] = [
    shape("", 1, 40, [196, 108, 72], [0, 0]),
    shape("", 2, 56, [188, 92, 64], [0, 72]),
    shape("", 4, 80, [104, 140, 176], [0, 192]),
    shape("hut", 2, 24, [190, 164, 104], [0, 400]),
    shape("cottage", 2, 44, [196, 108, 72], [512, 400]),
    shape("homestead", 2, 72, [172, 72, 56], [0, 510]),
    shape("farm", 3, 4, [206, 178, 84], [0, 648]),
    shape("granary", 4, 64, [104, 140, 176], [0, 750]),
];

impl Shape {
    /// The footprint diamond is the bottom edge.
    fn px(&self) -> UVec2 {
        let n = self.tiles as u32;
        UVec2::new(n * TILE_W as u32, n * TILE_H as u32 + self.walls)
    }
}

/// One look for a building, in four turns.
pub struct BuildingArt {
    name: String,
    tiles: i32,
    first: usize,
    /// Size to draw each turn at, in world pixels.
    sizes: [Vec2; 4],
}

impl BuildingArt {
    pub fn turn(&self, turns: u8) -> (usize, Vec2) {
        let t = usize::from(turns % 4);
        (self.first + t, self.sizes[t])
    }
}

/// One look for a walker.
pub struct WalkerArt {
    /// First frame for each heading on screen.
    first: [usize; 4],
    frames: usize,
    /// Tiles walked in one pass of the frames.
    stride: f32,
    pub size: Vec2,
    /// From the feet to the middle of the sprite, in world pixels.
    pub lift: Vec2,
    /// Placeholders are white, to be coloured. Baked walkers have their own.
    pub tint: bool,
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
    buildings: Vec<BuildingArt>,
    walkers: Vec<WalkerArt>,
}

impl Sheet {
    /// A building in the game, by name.
    pub fn named(&self, name: &str) -> &BuildingArt {
        let found = self.buildings.iter().find(|b| b.name == name);
        found.unwrap_or(&self.buildings[0])
    }

    /// Any look that fits, for the benchmark. Baked art wins over placeholders.
    pub fn building(&self, tiles: i32, id: usize) -> &BuildingArt {
        let own = |b: &&BuildingArt| {
            SHAPES
                .iter()
                .any(|s| !s.name.is_empty() && s.name == b.name)
        };
        let fits = self
            .buildings
            .iter()
            .filter(|b| b.tiles == tiles && !own(b));
        let fits: Vec<_> = fits.collect();
        fits.get(id % fits.len().max(1))
            .unwrap_or(&&self.buildings[0])
    }

    pub fn walker(&self, id: usize) -> &WalkerArt {
        &self.walkers[id % self.walkers.len()]
    }

    pub fn placeholders() -> Self {
        let mut canvas = Canvas::new(ATLAS);
        let mut layout = TextureAtlasLayout::new_empty(ATLAS);
        for frame in 0..WALKER_FRAMES as u32 {
            // Two spare pixels between frames, so filtering cannot bleed.
            let at = UVec2::new(300 + frame * (WALKER.x + 2), 0);
            draw_walker(&mut canvas, at, frame);
            layout.add_texture(URect::from_corners(at, at + WALKER));
        }
        let walkers = vec![WalkerArt {
            first: [0; 4],
            frames: WALKER_FRAMES,
            stride: 0.75,
            size: WALKER.as_vec2(),
            lift: Vec2::new(0.0, WALKER.y as f32 / 2.0),
            tint: true,
        }];
        let mut buildings = Vec::new();
        for shape in &SHAPES {
            let size = shape.px();
            buildings.push(BuildingArt {
                name: shape.name.into(),
                tiles: shape.tiles,
                first: layout.len(),
                sizes: [size.as_vec2(); 4],
            });
            for turn in 0..4 {
                let at = shape.at + UVec2::new(turn * size.x, 0);
                draw_building(&mut canvas, at, shape, turn);
                layout.add_texture(URect::from_corners(at, at + size));
            }
        }
        Self {
            image: canvas.into_image(),
            layout,
            buildings,
            walkers,
        }
    }

    /// Put a baked sheet below the placeholders and use it for buildings
    /// of the same name, and for the benchmark's of the same size.
    pub fn with_baked(self, json: &str, png: &[u8]) -> Result<Self, String> {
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
        let size = UVec2::new(ATLAS.x.max(list.size[0]), ATLAS.y + list.size[1]);
        let mut canvas = Canvas::new(size);
        canvas.copy(&self.image, 0);
        canvas.copy(&baked, ATLAS.y);
        let mut layout = TextureAtlasLayout::new_empty(size);
        layout.textures = self.layout.textures;
        let mut buildings = self.buildings;
        buildings.retain(|b| match b.name.is_empty() {
            true => list.buildings.iter().all(|n| n.tiles as i32 != b.tiles),
            false => list
                .buildings
                .iter()
                .all(|n| (n.name != b.name) || n.tiles as i32 != b.tiles),
        });
        let add = |layout: &mut TextureAtlasLayout, r: &atlas::Rect| {
            let at = UVec2::new(r.x, r.y + ATLAS.y);
            layout.add_texture(URect::from_corners(at, at + UVec2::new(r.w, r.h)));
        };
        let scale = TILE_W / list.px_per_tile as f32;
        for b in &list.buildings {
            buildings.push(BuildingArt {
                name: b.name.clone(),
                tiles: b.tiles as i32,
                first: layout.len(),
                sizes: b.turns.map(|r| Vec2::new(r.w as f32, r.h as f32) * scale),
            });
            for r in b.turns {
                add(&mut layout, &r);
            }
        }
        let mut walkers = Vec::new();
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
            walkers.push(WalkerArt {
                first: [0, 1, 2, 3].map(|h| layout.len() + h * frames),
                frames,
                stride: w.stride,
                size: size * scale,
                lift: (size / 2.0 - feet) * scale,
                tint: false,
            });
            for r in w.headings.iter().flatten() {
                add(&mut layout, r);
            }
        }
        if walkers.is_empty() {
            walkers = self.walkers;
        }
        Ok(Self {
            image: canvas.into_image(),
            layout,
            buildings,
            walkers,
        })
    }
}

/// A box with a tiled roof. The door is on the world's +y side, so it comes and
/// goes as the view turns.
fn draw_building(canvas: &mut Canvas, at: UVec2, shape: &Shape, turn: u32) {
    const WALL: [u8; 3] = [232, 220, 196];
    const DOOR: [u8; 3] = [92, 60, 40];
    const SOIL: [u8; 3] = [128, 96, 64];
    let size = shape.px();
    let field = shape.walls < 8;
    let (half_w, half_h) = (size.x as f32 / 2.0, size.x as f32 / 4.0);
    let wall = shape.walls as f32;
    let door_on_left = match turn {
        0 => Some(true),
        3 => Some(false),
        _ => None,
    };
    for y in 0..size.y {
        for x in 0..size.x {
            let across = (x as f32 + 0.5 - half_w) / half_w; // -1 to 1
            let down = y as f32 + 0.5;
            let edge = (1.0 - across.abs()) * half_h;
            let (roof_top, roof_bottom) = (half_h - edge, half_h + edge);
            if down < roof_top || down >= roof_bottom + wall {
                continue;
            }
            let colour = if field {
                // Furrows between rows of grain.
                let row = ((down - half_h) / half_h + across + 2.0).rem_euclid(0.2);
                let grain = shade(shape.roof, 0.9 + ((x * 7 + y * 5) % 9) as f32 * 0.02);
                if row < 0.07 { SOIL } else { grain }
            } else if down < roof_bottom {
                let ridge = ((down - half_h) / half_h + across).rem_euclid(0.25) < 0.04;
                shade(shape.roof, if ridge { 0.85 } else { 1.0 })
            } else {
                let left = across < 0.0;
                let depth = down - roof_bottom;
                let door = door_on_left == Some(left)
                    && (across.abs() - 0.5).abs() < 0.12
                    && depth > wall * 0.45;
                let light = if left { 0.95 } else { 0.72 };
                shade(if door { DOOR } else { WALL }, light)
            };
            canvas.put(at.x + x, at.y + y, colour);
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

/// Grass, meadow, road, roadblock.
pub const GROUND_TILES: usize = 4;
const GROUND_PX: u32 = 32;

/// Square, seen from above. The ground mesh squashes each tile into a diamond.
pub fn ground_atlas() -> Image {
    let mut canvas = Canvas::new(UVec2::new(GROUND_PX * GROUND_TILES as u32, GROUND_PX));
    let colours = [
        [122, 158, 84],
        [164, 178, 84],
        [200, 184, 150],
        [200, 184, 150],
    ];
    for (tile, colour) in colours.into_iter().enumerate() {
        for y in 0..GROUND_PX {
            for x in 0..GROUND_PX {
                // A cheap fixed speckle.
                let noise = (x * 7 + y * 13 + x * y * 3) % 11;
                let barrier = tile == 3 && (x.abs_diff(y) < 5 || (x + y).abs_diff(GROUND_PX) < 5);
                let kerb = tile >= 2 && (x % 16 == 0 || y % 16 == 0);
                let light = 0.94 + noise as f32 * 0.01 - if kerb { 0.08 } else { 0.0 };
                let colour = if barrier { [176, 56, 44] } else { colour };
                canvas.put(tile as u32 * GROUND_PX + x, y, shade(colour, light));
            }
        }
    }
    canvas.into_image()
}

/// Horizontal texture range of a ground tile, inset to avoid bleeding.
pub fn ground_u(tile: usize) -> (f32, f32) {
    let width = (GROUND_PX * GROUND_TILES as u32) as f32;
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
    fn baked_art_replaces_only_the_sizes_it_has() {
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
        let sheet = Sheet::placeholders()
            .with_baked(&list(64), png.get_ref())
            .unwrap();
        let (index, size) = sheet.building(2, 7).turn(3);
        // Drawn at the game's 64 pixels a tile, not the sheet's 16.
        assert_eq!(size, Vec2::new(128.0, 160.0));
        assert_eq!(sheet.layout.textures[index].min, UVec2::new(8, 4 + ATLAS.y));
        assert_eq!(sheet.building(4, 0).turn(0).1, SHAPES[2].px().as_vec2());
        assert_eq!(sheet.named("hut").turn(0).1, SHAPES[3].px().as_vec2());
        assert_eq!(sheet.named("a").turn(0).0, sheet.building(2, 0).turn(0).0);
        let walker = sheet.walker(3);
        assert_eq!(walker.lift, Vec2::new(6.0, 12.0) * 4.0);
        // Half a tile per pass of two frames; backwards positions work too.
        let start = walker.frame(2, 0.0);
        let steps = [0.2, 0.3, 0.5, -0.1].map(|at| walker.frame(2, at) - start);
        assert_eq!(steps, [0, 1, 0, 1]);
        assert_eq!(walker.frame(3, 0.0), start + 2);
        assert!(
            Sheet::placeholders()
                .with_baked(&list(32), png.get_ref())
                .is_err()
        );
    }
}
