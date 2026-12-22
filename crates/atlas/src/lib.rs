//! The sprite sheet description that the baker writes and the game reads.

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Atlas {
    /// Width in pixels of a one-tile diamond in this sheet.
    pub px_per_tile: u32,
    pub size: [u32; 2],
    pub buildings: Vec<Building>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Building {
    pub name: String,
    /// Side of the square footprint, in tiles.
    pub tiles: u32,
    /// One sprite per quarter turn of the view. The bottom centre of each is the
    /// nearest corner of the footprint.
    pub turns: [Rect; 4],
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
}
