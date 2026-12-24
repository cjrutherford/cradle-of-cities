//! The sprite sheet description that the baker writes and the game reads.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Atlas {
    /// Width in pixels of a one-tile diamond in this sheet.
    pub px_per_tile: u32,
    pub size: [u32; 2],
    pub buildings: Vec<Building>,
    pub walkers: Vec<Walker>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Building {
    pub name: String,
    /// Side of the square footprint, in tiles.
    pub tiles: u32,
    /// One sprite per quarter turn of the view.
    pub turns: [Rect; 4],
    /// Where each of them meets the ground. Without it, the footprint is as wide
    /// as the sprite and the bottom centre is its nearest corner.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stands: Option<[Stand; 4]>,
}

/// The diamond of ground that a sprite covers, in the sprite's pixels.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Stand {
    /// From the sprite's left and bottom edges to the diamond's nearest corner.
    pub corner: [i32; 2],
    pub wide: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Walker {
    pub name: String,
    /// Tiles walked in one full cycle of frames, so that feet do not slide.
    pub stride: f32,
    /// Pixels from a sprite's left and bottom edges to the point between the feet.
    /// Every sprite of one walker has the same size.
    pub feet: [u32; 2],
    /// Frames for a walker heading along +x, +y, -x and -y in the unturned view.
    pub headings: [Vec<Rect>; 4],
}

/// Square pictures of ground seen from above, which repeat without a seam.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Grounds {
    /// Pixels along each side of every picture.
    pub side: u32,
    pub grounds: Vec<Ground>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ground {
    pub name: String,
    pub x: u32,
    pub y: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}
