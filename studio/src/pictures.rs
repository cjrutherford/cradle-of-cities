//! The game's pictures and the adventure's own, to choose from and to look at.

use std::sync::OnceLock;

use app::atlas::{Atlas, Rect};
use bevy::asset::RenderAssetUsages;
use bevy::image::{CompressedImageFormats, Image, ImageSampler, ImageType};
use bevy_egui::egui::{self, Color32, ColorImage, TextureHandle, Ui};
use content::{Picture, find};
use package::{Files, picture};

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

pub fn of_ground() -> impl Iterator<Item = &'static str> {
    app::ground::names()
}

/// A picture of ground, the adventure's own or one of the game's.
pub fn ground(ui: &Ui, list: &[Picture], name: &str) -> Option<TextureHandle> {
    if let Some(own) = own(ui, list, name) {
        return Some(own);
    }
    let id = egui::Id::new(("ground", name));
    if let Some(ready) = ui.data(|d| d.get_temp(id)) {
        return Some(ready);
    }
    let image = app::ground::known(name)?;
    let size = [image.width() as usize, image.height() as usize];
    let image = colours(size, image.as_raw());
    let texture = ui
        .ctx()
        .load_texture(name, image, egui::TextureOptions::LINEAR);
    ui.data_mut(|d| d.insert_temp(id, texture.clone()));
    Some(texture)
}

fn own_id(file: &str) -> egui::Id {
    egui::Id::new(("own picture", file))
}

/// Before the forms show them: makes the adventure's own images drawable.
pub fn prepare<'a>(ui: &Ui, needed: impl Iterator<Item = &'a str>, files: &Files) {
    for name in needed {
        let id = own_id(name);
        if ui.data(|d| d.get_temp::<TextureHandle>(id)).is_some() {
            continue;
        }
        let Some(image) = files.get(name).and_then(|f| picture::decode(f).ok()) else {
            continue;
        };
        let size = [image.width() as usize, image.height() as usize];
        let image = colours(size, image.as_raw());
        let texture = ui
            .ctx()
            .load_texture(name, image, egui::TextureOptions::LINEAR);
        ui.data_mut(|d| d.insert_temp(id, texture));
    }
}

/// One image of the adventure's own.
pub fn file(ui: &Ui, name: &str) -> Option<TextureHandle> {
    ui.data(|d| d.get_temp(own_id(name)))
}

/// The first side of one of the adventure's own pictures.
pub fn own(ui: &Ui, list: &[Picture], id: &str) -> Option<TextureHandle> {
    file(ui, list[find(list, id)?].files.first()?)
}

/// Built-in paintings are shown only in story forms.
pub fn illustration(ui: &Ui, name: &str) -> Option<TextureHandle> {
    let bytes = app::illustrations::png(name)?;
    let id = egui::Id::new(("illustration", name));
    if let Some(ready) = ui.data(|d| d.get_temp(id)) {
        return Some(ready);
    }
    let image = picture::decode(bytes).ok()?;
    let size = [image.width() as usize, image.height() as usize];
    let texture = ui.ctx().load_texture(
        name,
        colours(size, image.as_raw()),
        egui::TextureOptions::LINEAR,
    );
    ui.data_mut(|d| d.insert_temp(id, texture.clone()));
    Some(texture)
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

/// Which of its steps a figure on this page is at, one round a second.
pub fn step(ui: &Ui, steps: usize) -> usize {
    if steps < 2 {
        return 0;
    }
    let pause = std::time::Duration::from_secs_f64(1.0 / steps as f64);
    ui.ctx().request_repaint_after(pause);
    (ui.input(|i| i.time).rem_euclid(1.0) * steps as f64) as usize % steps
}

/// A walker from one side, taking its steps.
pub fn walker(ui: &Ui, own: &[Picture], name: &str, side: usize) -> Option<TextureHandle> {
    if let Some(i) = find(own, name) {
        let p = &own[i];
        let at = side * p.steps() + step(ui, p.steps());
        return file(ui, p.files.get(at % p.files.len().max(1))?);
    }
    let steps = &list().walkers.iter().find(|w| w.name == name)?.headings[side];
    let now = step(ui, steps.len());
    let id = egui::Id::new(("walker", name, side, now));
    if let Some(ready) = ui.data(|d| d.get_temp(id)) {
        return Some(ready);
    }
    let image = cut(*steps.get(now)?)?;
    let texture = ui
        .ctx()
        .load_texture(name, image, egui::TextureOptions::LINEAR);
    ui.data_mut(|d| d.insert_temp(id, texture.clone()));
    Some(texture)
}

fn cut(r: Rect) -> Option<ColorImage> {
    let (sheet, width) = (sheet().data.as_ref()?, list().size[0] as usize);
    let [x, y, w, h] = [r.x, r.y, r.w, r.h].map(|n| n as usize);
    let rows = (y..y + h).flat_map(|row| &sheet[(row * width + x) * 4..][..w * 4]);
    let bytes: Vec<u8> = rows.copied().collect();
    Some(colours([w, h], &bytes))
}

fn colours(size: [usize; 2], bytes: &[u8]) -> ColorImage {
    let pixels = bytes.as_chunks::<4>().0.iter();
    let colours = pixels.map(|&[r, g, b, a]| Color32::from_rgba_unmultiplied(r, g, b, a));
    ColorImage::new(size, colours.collect())
}
