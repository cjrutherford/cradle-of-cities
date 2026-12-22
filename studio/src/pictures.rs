//! The game's pictures, to choose from and to look at.

use std::sync::OnceLock;

use app::atlas::{Atlas, Rect};
use bevy::asset::RenderAssetUsages;
use bevy::image::{CompressedImageFormats, Image, ImageSampler, ImageType};
use bevy_egui::egui::{self, Color32, ColorImage, TextureHandle, Ui};

fn list() -> &'static Atlas {
    static LIST: OnceLock<Atlas> = OnceLock::new();
    LIST.get_or_init(app::pictures)
}

fn sheet() -> &'static Image {
    static SHEET: OnceLock<Image> = OnceLock::new();
    SHEET.get_or_init(|| {
        Image::from_buffer(
            app::PICTURES,
            ImageType::Extension("png"),
            CompressedImageFormats::NONE,
            true,
            ImageSampler::Default,
            RenderAssetUsages::MAIN_WORLD,
        )
        .expect("the game's own pictures are readable")
    })
}

pub fn of_buildings() -> impl Iterator<Item = &'static str> {
    list().buildings.iter().map(|b| b.name.as_str())
}

pub fn of_walkers() -> impl Iterator<Item = &'static str> {
    list().walkers.iter().map(|w| w.name.as_str())
}

/// A building from the front, if there is a picture of that name.
pub fn building(ui: &Ui, name: &str) -> Option<TextureHandle> {
    let r = list().buildings.iter().find(|b| b.name == name)?.turns[0];
    let id = egui::Id::new(("picture", name));
    if let Some(ready) = ui.data(|d| d.get_temp(id)) {
        return Some(ready);
    }
    let texture = ui
        .ctx()
        .load_texture(name, cut(r)?, egui::TextureOptions::LINEAR);
    ui.data_mut(|d| d.insert_temp(id, texture.clone()));
    Some(texture)
}

fn cut(r: Rect) -> Option<ColorImage> {
    let (sheet, width) = (sheet().data.as_ref()?, list().size[0] as usize);
    let [x, y, w, h] = [r.x, r.y, r.w, r.h].map(|n| n as usize);
    let rows = (y..y + h).flat_map(|row| &sheet[(row * width + x) * 4..][..w * 4]);
    let bytes: Vec<u8> = rows.copied().collect();
    let pixels = bytes.as_chunks::<4>().0.iter();
    let colours = pixels.map(|&[r, g, b, a]| Color32::from_rgba_unmultiplied(r, g, b, a));
    Some(ColorImage::new([w, h], colours.collect()))
}
