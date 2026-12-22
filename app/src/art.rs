//! Placeholder art, drawn in code. The baker replaces this file.

use bevy::asset::RenderAssetUsages;
use bevy::math::{URect, UVec2};
use bevy::prelude::{Image, TextureAtlasLayout};
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

use crate::iso::{TILE_H, TILE_W};

const ATLAS: UVec2 = UVec2::new(1024, 512);
pub const BUILDING_SIZES: [i32; 3] = [1, 2, 4];
const WALL_HEIGHTS: [u32; 3] = [40, 56, 80];
const ROW_Y: [u32; 3] = [0, 72, 192];
pub const WALKER_FRAMES: usize = 4;
pub const WALKER: UVec2 = UVec2::new(12, 24);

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

/// Pixel size of a building sprite. The footprint diamond is its bottom edge.
pub fn building_px(kind: usize) -> UVec2 {
    let n = BUILDING_SIZES[kind] as u32;
    UVec2::new(n * TILE_W as u32, n * TILE_H as u32 + WALL_HEIGHTS[kind])
}

pub fn building_index(kind: usize, turns: u8) -> usize {
    kind * 4 + usize::from(turns % 4)
}

pub fn walker_index(frame: usize) -> usize {
    BUILDING_SIZES.len() * 4 + frame % WALKER_FRAMES
}

/// All sprites share one texture, which lets the renderer batch them.
pub fn sprite_atlas() -> (Image, TextureAtlasLayout) {
    let mut canvas = Canvas::new(ATLAS);
    let mut layout = TextureAtlasLayout::new_empty(ATLAS);
    for kind in 0..BUILDING_SIZES.len() {
        let size = building_px(kind);
        for turn in 0..4 {
            let at = UVec2::new(turn * size.x, ROW_Y[kind]);
            draw_building(&mut canvas, at, kind, turn);
            layout.add_texture(URect::from_corners(at, at + size));
        }
    }
    for frame in 0..WALKER_FRAMES as u32 {
        // Two spare pixels between frames, so filtering cannot bleed.
        let at = UVec2::new(300 + frame * (WALKER.x + 2), 0);
        draw_walker(&mut canvas, at, frame);
        layout.add_texture(URect::from_corners(at, at + WALKER));
    }
    (canvas.into_image(), layout)
}

/// A box with a tiled roof. The door is on the world's +y side, so it comes and
/// goes as the view turns.
fn draw_building(canvas: &mut Canvas, at: UVec2, kind: usize, turn: u32) {
    const WALL: [u8; 3] = [232, 220, 196];
    const DOOR: [u8; 3] = [92, 60, 40];
    let size = building_px(kind);
    let (half_w, half_h) = (size.x as f32 / 2.0, size.x as f32 / 4.0);
    let wall = WALL_HEIGHTS[kind] as f32;
    let roof = [[196, 108, 72], [188, 92, 64], [104, 140, 176]][kind];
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
            let colour = if down < roof_bottom {
                let ridge = ((down - half_h) / half_h + across).rem_euclid(0.25) < 0.04;
                shade(roof, if ridge { 0.85 } else { 1.0 })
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

pub const GROUND_TILES: usize = 3;
const GROUND_PX: u32 = 32;

/// Square, seen from above. The ground mesh squashes each tile into a diamond.
pub fn ground_atlas() -> Image {
    let mut canvas = Canvas::new(UVec2::new(GROUND_PX * GROUND_TILES as u32, GROUND_PX));
    let colours = [[122, 158, 84], [142, 172, 88], [200, 184, 150]];
    for (tile, colour) in colours.into_iter().enumerate() {
        for y in 0..GROUND_PX {
            for x in 0..GROUND_PX {
                // A cheap fixed speckle.
                let noise = (x * 7 + y * 13 + x * y * 3) % 11;
                let kerb = tile == 2 && (x % 16 == 0 || y % 16 == 0);
                let light = 0.94 + noise as f32 * 0.01 - if kerb { 0.08 } else { 0.0 };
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
