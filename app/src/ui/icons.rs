//! The signs on the buttons, drawn when the game starts.

use bevy::asset::RenderAssetUsages;
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Pause,
    Play,
    Slower,
    Faster,
    Turn,
    Undo,
    Games,
    Look,
    Road,
    Block,
    Clear,
    Gods,
    World,
    Work,
    Army,
    UpRight,
    DownRight,
    DownLeft,
    UpLeft,
    Build,
    Coverage,
}

/// Pixels along each side of an icon.
const SIZE: u32 = 64;
/// Along each side of a pixel, to smooth the edges.
const SAMPLES: u32 = 4;

/// One white picture for each icon, in the order they are named.
pub fn sheet() -> (Image, TextureAtlasLayout) {
    use Icon::*;
    let all = [
        Pause, Play, Slower, Faster, Turn, Undo, Games, Look, Road, Block, Clear, Gods, World,
        Work, Army, UpRight, DownRight, DownLeft, UpLeft, Build, Coverage,
    ];
    let (width, height) = (SIZE * all.len() as u32, SIZE);
    let mut pixels = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            let icon = all[(x / SIZE) as usize];
            let parts = (0..SAMPLES * SAMPLES).map(|i| (i % SAMPLES, i / SAMPLES));
            let covered = parts.filter(|(i, j)| {
                let at = |pixel: u32, part: u32| {
                    (pixel as f32 + (part as f32 + 0.5) / SAMPLES as f32) * 24.0 / SIZE as f32
                };
                covers(icon, Vec2::new(at(x % SIZE, *i), at(y, *j)))
            });
            let share = covered.count() as u32 * 255 / (SAMPLES * SAMPLES);
            pixels.extend([255, 255, 255, share as u8]);
        }
    }
    let size = Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };
    let image = Image::new(
        size,
        TextureDimension::D2,
        pixels,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    let columns = all.len() as u32;
    let layout = TextureAtlasLayout::from_grid(UVec2::splat(SIZE), columns, 1, None, None);
    (image, layout)
}

/// Pixels along each side of [`band`].
pub const BAND: u32 = 56;

/// One turn of the band around a Greek pot, to be repeated.
pub fn band() -> Image {
    const TURN: [&str; 7] = [
        "#######", "#....#.", "#.##.#.", "#.#..#.", "#.####.", "#......", "#######",
    ];
    let cell = BAND / TURN.len() as u32;
    let pixels = (0..BAND * BAND).flat_map(|i| {
        let (x, y) = ((i % BAND / cell) as usize, (i / BAND / cell) as usize);
        let painted = TURN[y].as_bytes()[x] == b'#';
        [255, 255, 255, if painted { 255 } else { 0 }]
    });
    let size = Extent3d {
        width: BAND,
        height: BAND,
        depth_or_array_layers: 1,
    };
    Image::new(
        size,
        TextureDimension::D2,
        pixels.collect(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    )
}

/// Whether the icon covers a point of a square of 24 by 24, with y downwards.
fn covers(icon: Icon, p: Vec2) -> bool {
    let middle = Vec2::splat(12.0);
    let from_middle = p - middle;
    let boxed =
        |x: f32, y: f32, w: f32, h: f32| (x..=x + w).contains(&p.x) && (y..=y + h).contains(&p.y);
    let line = |a: Vec2, b: Vec2, width: f32| {
        let along = ((p - a).dot(b - a) / (b - a).length_squared()).clamp(0.0, 1.0);
        p.distance(a.lerp(b, along)) <= width / 2.0
    };
    let ring =
        |centre: Vec2, radius: f32, width: f32| (p.distance(centre) - radius).abs() <= width / 2.0;
    // Pointing right, from its flat side to its tip.
    let arrow = |x: f32, y: f32, long: f32, half: f32| {
        let along = (p.x - x) / long;
        (0.0..=1.0).contains(&along) && (p.y - y).abs() <= half * (1.0 - along)
    };
    match icon {
        Icon::Coverage => {
            ring(middle, 8.0, 1.8) || ring(middle, 4.5, 1.6) || from_middle.length() < 2.0
        }
        Icon::Pause => boxed(6.0, 5.0, 4.0, 14.0) || boxed(14.0, 5.0, 4.0, 14.0),
        Icon::Play => arrow(7.0, 12.0, 12.0, 8.0),
        Icon::Slower => boxed(5.0, 10.6, 14.0, 2.8),
        Icon::Faster => boxed(5.0, 10.6, 14.0, 2.8) || boxed(10.6, 5.0, 2.8, 14.0),
        // Most of a circle, and an arrow at its open end.
        Icon::Turn => {
            let open = from_middle.x > 0.0 && from_middle.y < 0.0;
            ring(middle, 7.5, 2.6) && !open || arrow(12.0, 4.5, 6.5, 4.5)
        }
        Icon::Undo => {
            let mirrored = Vec2::new(24.0 - p.x, p.y);
            let bend = Vec2::new(14.0, 13.0);
            let half = p.x >= bend.x && (p.distance(bend) - 5.0).abs() <= 1.3;
            let along = (mirrored.x - 14.0) / 6.5;
            let tip = (0.0..=1.0).contains(&along) && (p.y - 8.0).abs() <= 4.8 * (1.0 - along);
            half || tip || boxed(9.0, 6.7, 5.0, 2.6) || boxed(7.0, 16.7, 7.0, 2.6)
        }
        Icon::Games => [5.0, 10.7, 16.4].iter().any(|&y| boxed(4.0, y, 16.0, 2.6)),
        Icon::Look => {
            ring(Vec2::new(10.0, 10.0), 5.5, 2.4)
                || line(Vec2::new(14.5, 14.5), Vec2::new(19.5, 19.5), 3.2)
        }
        // A house, with its door open.
        Icon::Build => {
            let roof = (4.0..=11.0).contains(&p.y) && from_middle.x.abs() <= (p.y - 4.0) * 1.4;
            roof || boxed(5.0, 12.0, 14.0, 8.0) && !boxed(10.2, 14.5, 3.6, 6.0)
        }
        // Running into the distance, with a dashed middle.
        Icon::Road => {
            let half = 2.5 + (p.y - 4.0) * 0.4;
            let dash = from_middle.x.abs() < 0.9 && (p.y / 3.0) as i32 % 2 == 0;
            (4.0..=20.0).contains(&p.y) && from_middle.x.abs() <= half && !dash
        }
        Icon::Block => {
            let bar = from_middle.x.abs() <= 5.0 && from_middle.y.abs() <= 1.6;
            from_middle.length() <= 9.0 && !bar
        }
        Icon::Clear => {
            line(Vec2::new(6.0, 6.0), Vec2::new(18.0, 18.0), 3.2)
                || line(Vec2::new(18.0, 6.0), Vec2::new(6.0, 18.0), 3.2)
        }
        // A temple.
        Icon::Gods => {
            let roof = (3.0..=9.0).contains(&p.y) && from_middle.x.abs() <= (p.y - 3.0) * 1.6;
            let columns = [5.0, 10.7, 16.4].iter().any(|&x| boxed(x, 10.5, 2.6, 7.0));
            roof || columns || boxed(3.0, 18.5, 18.0, 2.5)
        }
        // Along the tiles, which are twice as wide as they are high.
        Icon::UpRight | Icon::DownRight | Icon::DownLeft | Icon::UpLeft => {
            let right = matches!(icon, Icon::UpRight | Icon::DownRight);
            let down = matches!(icon, Icon::DownRight | Icon::DownLeft);
            let sign = |yes: bool| if yes { 1.0 } else { -1.0 };
            let way = Vec2::new(2.0 * sign(right), sign(down)).normalize();
            let (along, across) = (from_middle.dot(way), from_middle.perp_dot(way).abs());
            let shaft = (-9.0..=2.0).contains(&along) && across <= 1.6;
            let tip = (1.0..=10.0).contains(&along) && across <= (10.0 - along) * 0.75;
            shaft || tip
        }
        // A hammer.
        Icon::Work => {
            line(Vec2::new(5.5, 19.5), Vec2::new(14.0, 10.0), 3.2)
                || line(Vec2::new(10.0, 4.5), Vec2::new(19.0, 13.0), 5.6)
        }
        // A shield with a band across.
        Icon::Army => {
            let half = match p.y {
                y if (3.5..=11.0).contains(&y) => 7.5,
                y if (11.0..=21.0).contains(&y) => 7.5 * (1.0 - ((y - 11.0) / 10.0).powi(2)),
                _ => 0.0,
            };
            from_middle.x.abs() < half && !(9.0..=11.0).contains(&p.y)
        }
        // A globe.
        Icon::World => {
            let inside = from_middle.length() <= 9.0;
            let bend = (from_middle.x * 2.2).hypot(from_middle.y);
            let lines = (bend - 9.0).abs() <= 1.4 || from_middle.y.abs() <= 0.8;
            ring(middle, 8.3, 1.8) || inside && lines
        }
    }
}
