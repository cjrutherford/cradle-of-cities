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
/// One step of a walker, which is sharp at the largest size there is.
const STEP: (u32, u32) = (256, 192);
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
    ready(&shrink(image, (WIDE, TALL)))
}

/// The same for a picture of the story, which is shown whole and much larger.
pub fn prepare_story(bytes: &[u8]) -> Result<Ready, String> {
    if !bytes.starts_with(b"\x89PNG") {
        return Err("this is not a PNG image.".into());
    }
    if bytes.len() > BROUGHT_LARGEST {
        return Err("the file is too large.".into());
    }
    ready(&shrink(read(bytes, BROUGHT_SIDE)?, (SIDE, SIDE)))
}

/// The steps of a walk, side after side. They come as one image with a row for
/// each side and a column for each step, or, for one side, as an image for each
/// step. All are cut alike, so that the figure stays in place between them.
pub fn prepare_steps(images: &[Vec<u8>], steps: usize, sides: usize) -> Result<Vec<Ready>, String> {
    let (columns, rows) = match images.len() {
        1 => (steps as u32, sides as u32),
        n if n == steps && sides == 1 => (1, 1),
        n if sides == 1 => {
            return Err(format!(
                "{n} images were chosen for {steps} steps. Choose one for each step, or one image with all of them side by side."
            ));
        }
        _ => return Err("choose one image that has a row for each side.".into()),
    };
    let mut cells = Vec::new();
    for bytes in images {
        if !bytes.starts_with(b"\x89PNG") {
            return Err("this is not a PNG image.".into());
        }
        if bytes.len() > BROUGHT_LARGEST {
            return Err("the file is too large.".into());
        }
        let image = read(bytes, BROUGHT_SIDE)?;
        let (w, h) = image.dimensions();
        if !w.is_multiple_of(columns) || !h.is_multiple_of(rows) {
            return Err(format!(
                "it is {w} by {h} pixels, which cannot be shared out evenly over {columns} steps and {rows} sides."
            ));
        }
        let (w, h) = (w / columns, h / rows);
        for (row, column) in (0..rows).flat_map(|r| (0..columns).map(move |c| (r, c))) {
            cells.push(imageops::crop_imm(&image, column * w, row * h, w, h).to_image());
        }
    }
    let (w, h) = cells[0].dimensions();
    if cells.iter().any(|c| c.dimensions() != (w, h)) {
        return Err("the images of one walk must all have the same size.".into());
    }
    let mut all: Option<(u32, u32, u32, u32)> = None;
    for cell in &cells {
        let (l, t, r, b) = edges(cell).ok_or("one of the steps is empty.")?;
        let (l0, t0, r0, b0) = all.unwrap_or((l, t, r, b));
        all = Some((l.min(l0), t.min(t0), r.max(r0), b.max(b0)));
    }
    let (l, t, r, b) = all.ok_or("there is nothing to see in it.")?;
    // The same off both sides, because the figure stands in the middle.
    let side = l.min(w - 1 - r);
    let cut = |cell: &RgbaImage| {
        let cell = imageops::crop_imm(cell, side, t, w - 2 * side, b - t + 1).to_image();
        ready(&shrink(cell, STEP))
    };
    cells.iter().map(cut).collect()
}

fn ready(image: &RgbaImage) -> Result<Ready, String> {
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

/// Left, top, right and bottom of what can be seen.
fn edges(image: &RgbaImage) -> Option<(u32, u32, u32, u32)> {
    // Fainter than this is a leftover of cutting out, not part of the picture.
    let seen = image.enumerate_pixels().filter(|(_, _, p)| p.0[3] > 8);
    seen.fold(None, |edges, (x, y, _)| {
        let (l, t, r, b) = edges.unwrap_or((x, y, x, y));
        Some((l.min(x), t.min(y), r.max(x), b.max(y)))
    })
}

fn trim(image: &RgbaImage) -> Option<RgbaImage> {
    let (l, t, r, b) = edges(image)?;
    Some(imageops::crop_imm(image, l, t, r - l + 1, b - t + 1).to_image())
}

fn shrink(mut image: RgbaImage, (wide, tall): (u32, u32)) -> RgbaImage {
    let (w, h) = image.dimensions();
    let by = (f64::from(wide) / f64::from(w)).min(f64::from(tall) / f64::from(h));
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
