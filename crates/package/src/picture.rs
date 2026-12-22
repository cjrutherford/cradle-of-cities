//! Images: checked when they come from strangers, and made ready when a creator
//! brings them in.

use std::io::Cursor;
use std::sync::Arc;

use image::codecs::png::PngDecoder;
use image::imageops::{self, FilterType};
use image::{ImageDecoder, ImageFormat, ImageReader, Limits, RgbaImage};

/// The largest file for one image.
pub const LARGEST: usize = 4 * 1024 * 1024;
/// The longest side of an image in a package.
const SIDE: u32 = 1024;
/// The game draws a tile 128 pixels wide at the closest, so this is sharp for
/// four tiles.
const WIDE: u32 = 512;
const TALL: u32 = 768;
/// Creators may bring in much larger images; those are made smaller.
const BROUGHT_SIDE: u32 = 8192;
const BROUGHT_LARGEST: usize = 64 * 1024 * 1024;
/// Every phone and browser can use a texture this wide.
pub const SHEET_WIDTH: u32 = 2048;
/// How far down the sheet an adventure's own pictures may reach.
pub const ROOM: u32 = 4096;
/// Between pictures, so that filtering cannot bleed.
const GAP: u32 = 2;

/// The size, without reading the rest.
pub fn size(png: &[u8]) -> Result<(u32, u32), String> {
    let decoder = PngDecoder::new(Cursor::new(png)).map_err(|e| e.to_string())?;
    let (w, h) = decoder.dimensions();
    match w <= SIDE && h <= SIDE {
        true => Ok((w, h)),
        false => Err(format!("the image is larger than {SIDE} pixels.")),
    }
}

pub fn decode(png: &[u8]) -> Result<RgbaImage, String> {
    read(png, SIDE)
}

fn read(png: &[u8], side: u32) -> Result<RgbaImage, String> {
    let mut reader = ImageReader::with_format(Cursor::new(png), ImageFormat::Png);
    let mut limits = Limits::default();
    limits.max_image_width = Some(side);
    limits.max_image_height = Some(side);
    reader.limits(limits);
    let image = reader.decode().map_err(|e| e.to_string())?;
    Ok(image.into_rgba8())
}

/// An image that a creator brought in, ready to go into a package.
#[derive(Clone, Debug, PartialEq)]
pub struct Ready {
    /// Follows from what is in it.
    pub file: String,
    pub png: Arc<[u8]>,
    /// Something can be seen past its edges. If not, it is a full rectangle.
    pub cut_out: bool,
}

/// Cuts off empty edges, makes it smaller if need be, and writes it again,
/// which also leaves out whatever else was in the file.
pub fn prepare(bytes: &[u8]) -> Result<Ready, String> {
    if !bytes.starts_with(b"\x89PNG") {
        return Err("this is not a PNG image.".into());
    }
    if bytes.len() > BROUGHT_LARGEST {
        return Err("the file is too large.".into());
    }
    let image = trim(&read(bytes, BROUGHT_SIDE)?).ok_or("there is nothing to see in it.")?;
    let image = shrink(image);
    let cut_out = image.pixels().any(|p| p.0[3] < 255);
    let mut png = Cursor::new(Vec::new());
    image
        .write_to(&mut png, ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    let png = png.into_inner();
    Ok(Ready {
        file: format!("{:016x}.png", hash(&png)),
        png: png.into(),
        cut_out,
    })
}

fn trim(image: &RgbaImage) -> Option<RgbaImage> {
    // Fainter than this is a leftover of cutting out, not part of the picture.
    let seen = image.enumerate_pixels().filter(|(_, _, p)| p.0[3] > 8);
    let edges = seen.fold(None, |edges, (x, y, _)| {
        let (l, t, r, b) = edges.unwrap_or((x, y, x, y));
        Some((l.min(x), t.min(y), r.max(x), b.max(y)))
    });
    let (l, t, r, b) = edges?;
    Some(imageops::crop_imm(image, l, t, r - l + 1, b - t + 1).to_image())
}

fn shrink(mut image: RgbaImage) -> RgbaImage {
    let (w, h) = image.dimensions();
    let by = (f64::from(WIDE) / f64::from(w)).min(f64::from(TALL) / f64::from(h));
    if by >= 1.0 {
        return image;
    }
    // See-through pixels must not lend their colour to the rest.
    for p in image.pixels_mut() {
        let a = u32::from(p.0[3]);
        (0..3).for_each(|c| p.0[c] = ((u32::from(p.0[c]) * a + 127) / 255) as u8);
    }
    let to = |side: u32| ((f64::from(side) * by).round() as u32).max(1);
    let mut small = imageops::resize(&image, to(w), to(h), FilterType::Triangle);
    for p in small.pixels_mut() {
        let a = u32::from(p.0[3]).max(1);
        (0..3).for_each(|c| p.0[c] = ((u32::from(p.0[c]) * 255 + a / 2) / a).min(255) as u8);
    }
    small
}

/// FNV-1a. Good for telling things apart, not for keeping anyone from forging them.
pub fn hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| {
        (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3)
    })
}

/// Finds a place for each on a sheet, in rows, the tallest first. Also tells how
/// far down they reach.
pub fn pack(sizes: &[(u32, u32)]) -> (Vec<(u32, u32)>, u32) {
    let mut order: Vec<usize> = (0..sizes.len()).collect();
    order.sort_by_key(|&i| std::cmp::Reverse(sizes[i].1));
    let mut places = vec![(0, 0); sizes.len()];
    let (mut x, mut y, mut row) = (0, 0, 0);
    for i in order {
        let (w, h) = sizes[i];
        if x + w > SHEET_WIDTH {
            (x, y, row) = (0, y + row, 0);
        }
        places[i] = (x, y);
        x += w + GAP;
        row = row.max(h + GAP);
    }
    (places, y + row)
}
