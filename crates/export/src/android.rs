//! Fills the Android runtime. It is an app without a signature, whose every file
//! must begin where phones expect it to.

use image::RgbaImage;
use package::game::{self, About};
use std::io::{Cursor, Write};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use crate::{manifest, next, open, png, square};

/// The front of an icon is this wide. Phones show about its middle two thirds, cut to
/// a shape of their own, and the rest when it moves.
const FRONT: u32 = 432;
const MIDDLE: u32 = 288;

pub fn fill(
    runtime: &[u8],
    about: &About,
    data: &[u8],
    icon: &RgbaImage,
) -> Result<Vec<u8>, String> {
    let mut from = open(runtime)?;
    let mut to = ZipWriter::new(Cursor::new(Vec::new()));
    let (mut filled, mut named) = (false, false);
    for i in 0..from.len() {
        let how = from.by_index_raw(i).map(|file| file.compression());
        let how = how.map_err(|e| e.to_string())?;
        let Some((path, _, bytes)) = next(&mut from, i)? else {
            continue;
        };
        let bytes = match path.rsplit('/').next() {
            Some(game::FILE) => {
                filled = true;
                data.to_vec()
            }
            Some("front.png") => png(&front(icon))?,
            Some("AndroidManifest.xml") => {
                named = true;
                manifest::rename(&bytes, about)?
            }
            _ => bytes,
        };
        // Android loads libraries straight from the file, in pages of up to 16 KB.
        let align = match (how, path.ends_with(".so")) {
            (CompressionMethod::Stored, true) => 16 * 1024,
            (CompressionMethod::Stored, false) => 4,
            _ => 1,
        };
        let options = SimpleFileOptions::default()
            .compression_method(how)
            .last_modified_time(zip::DateTime::default())
            .with_alignment(align);
        to.start_file(path, options).map_err(|e| e.to_string())?;
        to.write_all(&bytes).map_err(|e| e.to_string())?;
    }
    match filled && named {
        true => Ok(to.finish().map_err(|e| e.to_string())?.into_inner()),
        false => Err("The Android runtime has no place for a game.".into()),
    }
}

/// The icon in the middle, and its edges drawn out to the sides.
fn front(icon: &RgbaImage) -> RgbaImage {
    let icon = square(icon, MIDDLE);
    let edge = (FRONT - MIDDLE) / 2;
    let within = |n: u32| n.saturating_sub(edge).min(MIDDLE - 1);
    RgbaImage::from_fn(FRONT, FRONT, |x, y| *icon.get_pixel(within(x), within(y)))
}
