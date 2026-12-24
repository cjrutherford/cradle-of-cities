//! What an adventure must be before others can see it. It comes from a stranger.

use package::Package;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::time::{Duration, Instant};

use content::Adventure;
use sim::town::Town;

/// How long an empty town of it must run without trouble.
const MONTHS: u64 = 12;
/// How long that may take here.
const PATIENCE: Duration = Duration::from_secs(20);

/// Reads the package, and plays a year of it at every level of difficulty.
pub fn check(bytes: &[u8]) -> Result<Package, String> {
    let read = catch_unwind(AssertUnwindSafe(|| Package::read(bytes)));
    let package = read.map_err(|_| "This is not an adventure.")??;
    let adventure = &package.adventure;
    if adventure.licence.trim().is_empty() {
        return Err("It needs a licence, so that others know what they may do with it. Choose one under About.".into());
    }
    let wrong = adventure.problems().into_iter();
    let wrong: Vec<_> = wrong.filter(|p| p.blocking).map(|p| p.text).collect();
    if !wrong.is_empty() {
        let first = wrong.iter().take(3).cloned().collect::<Vec<_>>().join(" ");
        return Err(format!("It cannot be played yet. {first}"));
    }
    let played = catch_unwind(AssertUnwindSafe(|| play(adventure)));
    played.unwrap_or_else(|_| Err("The game breaks down when it is played.".into()))?;
    Ok(package)
}

fn play(adventure: &Adventure) -> Result<(), String> {
    let begun = Instant::now();
    let levels = adventure.difficulties.iter().map(|d| d.id.as_str());
    for level in std::iter::once("").chain(levels) {
        let town = Town::at(adventure, level, 1);
        let mut town = town.map_err(|p| {
            let first = p.into_iter().find(|p| p.blocking).map(|p| p.text);
            format!("It cannot be played yet. {}", first.unwrap_or_default())
        })?;
        for tick in 0..MONTHS * adventure.month_ticks() as u64 {
            town.step();
            if tick % 64 == 0 && begun.elapsed() > PATIENCE {
                return Err("It is too much work for the game: a year takes far too long.".into());
            }
        }
    }
    Ok(())
}

/// The map from above, as the game shows it, as a PNG.
pub fn picture(adventure: &Adventure) -> Option<Vec<u8>> {
    const TILE: i32 = 8;
    const WIDTH: i32 = 640;
    let map = &adventure.map;
    let size = map.size();
    let (sea, road) = ([50, 97, 122], [222, 208, 176]);
    let colour = |x: i32, y: i32| {
        if !map.contains(x, y) {
            return sea;
        }
        if map.is_road(x, y) {
            return road;
        }
        let symbol = map.ground(x, y);
        let ground = (adventure.terrain.iter()).find(|t| Some(t.symbol) == symbol);
        // Higher ground is lighter.
        let lift = map.height(x, y) * 7;
        ground.map_or(sea, |t| {
            t.colour.map(|c| (i32::from(c) + lift).min(255) as u8)
        })
    };
    let image = image::RgbImage::from_fn(WIDTH as u32, WIDTH as u32 / 2, |px, py| {
        // In parts of a tile, from the top corner of the map.
        let across = (px as i32 * 2 - WIDTH) * size * TILE / WIDTH;
        let down = py as i32 * 4 * size * TILE / WIDTH;
        let (x, y) = ((down + across) / 2, (down - across) / 2);
        image::Rgb(colour(x.div_euclid(TILE), y.div_euclid(TILE)))
    });
    let mut bytes = Vec::new();
    let mut out = std::io::Cursor::new(&mut bytes);
    image.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(bytes)
}
