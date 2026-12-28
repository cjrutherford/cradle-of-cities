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

fn nile() -> &'static Atlas {
    static LIST: OnceLock<Atlas> = OnceLock::new();
    LIST.get_or_init(app::nile_pictures)
}

fn han() -> &'static Atlas {
    static LIST: OnceLock<Atlas> = OnceLock::new();
    LIST.get_or_init(app::han_pictures)
}

fn sumer() -> &'static Atlas {
    static LIST: OnceLock<Atlas> = OnceLock::new();
    LIST.get_or_init(app::sumer_pictures)
}

fn catalogue(name: &str) -> &'static Atlas {
    if name.starts_with("nile-") {
        nile()
    } else if name.starts_with("han-") {
        han()
    } else if name.starts_with("sumer-") {
        sumer()
    } else {
        list()
    }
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
    list()
        .buildings
        .iter()
        .chain(&nile().buildings)
        .chain(&han().buildings)
        .chain(&sumer().buildings)
        .map(|b| b.name.as_str())
}

pub fn of_walkers() -> impl Iterator<Item = &'static str> {
    list()
        .walkers
        .iter()
        .chain(&nile().walkers)
        .chain(&han().walkers)
        .chain(&sumer().walkers)
        .map(|w| w.name.as_str())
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
    building_turn(ui, name, 0)
}

fn building_turn(ui: &Ui, name: &str, side: usize) -> Option<TextureHandle> {
    let atlas = catalogue(name);
    let r = atlas.buildings.iter().find(|b| b.name == name)?.turns[side];
    let id = egui::Id::new(("picture", name, side));
    if let Some(ready) = ui.data(|d| d.get_temp(id)) {
        return Some(ready);
    }
    let image = cut(name, r)?;
    let texture = ui
        .ctx()
        .load_texture(name, image, egui::TextureOptions::LINEAR);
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
    let now = step(ui, frame_count(own, name));
    walker_frame(ui, own, name, side, now)
}

fn frame_count(own: &[Picture], name: &str) -> usize {
    if let Some(i) = find(own, name) {
        return own[i].steps();
    }
    catalogue(name)
        .walkers
        .iter()
        .find(|w| w.name == name)
        .map_or(1, |w| w.headings[0].len())
}

fn walker_frame(
    ui: &Ui,
    own: &[Picture],
    name: &str,
    side: usize,
    now: usize,
) -> Option<TextureHandle> {
    if let Some(i) = find(own, name) {
        let p = &own[i];
        let at = side * p.steps() + now;
        return file(ui, p.files.get(at % p.files.len().max(1))?);
    }
    let steps = &catalogue(name)
        .walkers
        .iter()
        .find(|w| w.name == name)?
        .headings[side];
    let id = egui::Id::new(("walker", name, side, now));
    if let Some(ready) = ui.data(|d| d.get_temp(id)) {
        return Some(ready);
    }
    let image = cut(name, *steps.get(now)?)?;
    let texture = ui
        .ctx()
        .load_texture(name, image, egui::TextureOptions::LINEAR);
    ui.data_mut(|d| d.insert_temp(id, texture.clone()));
    Some(texture)
}

fn cut(name: &str, r: Rect) -> Option<ColorImage> {
    static NILE: OnceLock<Image> = OnceLock::new();
    static HAN: OnceLock<Image> = OnceLock::new();
    static SUMER: OnceLock<Image> = OnceLock::new();
    let (cache, bytes) = if name.starts_with("nile-") {
        (&NILE, app::NILE_PICTURES)
    } else if name.starts_with("han-") {
        (&HAN, app::HAN_PICTURES)
    } else if name.starts_with("sumer-") {
        (&SUMER, app::SUMER_PICTURES)
    } else {
        return region(sheet(), list(), r);
    };
    let image = cache.get_or_init(|| {
        Image::from_buffer(
            bytes,
            ImageType::Extension("png"),
            CompressedImageFormats::NONE,
            true,
            ImageSampler::Default,
            RenderAssetUsages::MAIN_WORLD,
        )
        .expect("built-in art")
    });
    region(image, catalogue(name), r)
}

fn region(image: &Image, atlas: &Atlas, r: Rect) -> Option<ColorImage> {
    let (sheet, width) = (image.data.as_ref()?, atlas.size[0] as usize);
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

#[derive(Clone, Copy, Default)]
struct Playback {
    side: usize,
    frame: usize,
    paused: bool,
    next: f64,
}

fn controls(ui: &mut Ui, id: egui::Id, building: bool, count: usize) -> Playback {
    let mut view = ui.data(|d| d.get_temp::<Playback>(id)).unwrap_or_default();
    view.frame %= count;
    let time = ui.input(|i| i.time);
    let interval = 1.0 / count as f64;
    ui.horizontal_wrapped(|ui| {
        let labels = if building {
            ["Front", "Right", "Back", "Left"]
        } else {
            ["Down right", "Down left", "Up left", "Up right"]
        };
        for (i, label) in labels.into_iter().enumerate() {
            ui.selectable_value(&mut view.side, i, label);
        }
        if count > 1 {
            ui.separator();
            if ui
                .button(if view.paused { "Play" } else { "Pause" })
                .clicked()
            {
                view.paused = !view.paused;
                view.next = time + interval;
            }
            for (label, delta) in [("Previous frame", count - 1), ("Next frame", 1)] {
                if ui.button(label).clicked() {
                    view.paused = true;
                    view.frame = (view.frame + delta) % count;
                }
            }
            if !view.paused {
                if time >= view.next {
                    if view.next != 0.0 {
                        view.frame = (view.frame + 1) % count;
                    }
                    view.next = time + interval;
                }
                ui.ctx()
                    .request_repaint_after(std::time::Duration::from_secs_f64(view.next - time));
            }
            ui.label(format!("{} / {count}", view.frame + 1));
        }
    });
    ui.data_mut(|d| d.insert_temp(id, view));
    view
}

/// View state belongs to the inspector, never to the adventure or its undo list.
/// A footprint selects a building. Walkers stand at the centre of one tile.
pub fn preview(ui: &mut Ui, own: &[Picture], name: &str, footprint: Option<i32>) -> bool {
    let custom = find(own, name).map(|i| &own[i]);
    let atlas = catalogue(name);
    let building = atlas.buildings.iter().find(|b| b.name == name);
    let person = atlas.walkers.iter().find(|w| w.name == name);
    let baked = if footprint.is_some() {
        building.is_some()
    } else {
        person.is_some()
    };
    if custom.is_none() && !baked {
        return false;
    }
    let id = ui.make_persistent_id(("sprite-preview", name, footprint));
    let count = if footprint.is_some() {
        1
    } else {
        frame_count(own, name)
    };
    let view = controls(ui, id, footprint.is_some(), count);
    let side = view.side;
    let texture = match (footprint, custom) {
        (None, _) => walker_frame(ui, own, name, side, view.frame),
        (Some(_), Some(p)) => p
            .files
            .get(side * p.steps() % p.files.len().max(1))
            .and_then(|f| file(ui, f)),
        (Some(_), None) => building_turn(ui, name, side),
    };
    let Some(texture) = texture else {
        ui.weak("Missing image");
        return true;
    };
    let pixels = texture.size_vec2();
    let tiles = footprint.unwrap_or(1).max(1) as f32;
    let width = app::TILE_W * tiles;
    let bottom = egui::vec2(pixels.x / 2.0, 0.0);
    // Same units as the game's Sheet. Anchors are measured up from the bottom.
    let (scale, anchor) = if let Some(p) = custom {
        let base = if footprint.is_some() {
            width / pixels.x
        } else {
            app::WALKER.y as f32 / pixels.y
        };
        (base * p.size as f32 / 100.0, bottom)
    } else if let Some(b) = building.filter(|_| footprint.is_some()) {
        if let Some(stands) = b.stands {
            let s = stands[side];
            (
                width / s.wide.max(1) as f32,
                egui::vec2(s.corner[0] as f32, s.corner[1] as f32),
            )
        } else {
            (width / (b.tiles * atlas.px_per_tile) as f32, bottom)
        }
    } else if let Some(w) = person {
        (
            app::TILE_W / atlas.px_per_tile as f32,
            egui::vec2(w.feet[0] as f32, w.feet[1] as f32),
        )
    } else {
        return false;
    };
    draw_preview(
        ui,
        &texture,
        pixels * scale,
        anchor * scale,
        tiles,
        footprint.is_some(),
    );
    true
}

fn draw_preview(
    ui: &mut Ui,
    texture: &TextureHandle,
    size: egui::Vec2,
    anchor: egui::Vec2,
    tiles: f32,
    building: bool,
) {
    let pixels = texture.size_vec2();
    let width = app::TILE_W * tiles;
    let half = egui::vec2(width, app::TILE_H * tiles) * 0.5;
    let pin = if building { half.y } else { 0.0 };
    let origin = egui::vec2(-anchor.x, pin - size.y + anchor.y);
    // Keep the footprint and anchor together when an oversized import needs to fit.
    let bounds = egui::Rect::from_min_size(origin.to_pos2(), size)
        .union(egui::Rect::from_min_max((-half).to_pos2(), half.to_pos2()));
    let zoom = (196.0 / bounds.width())
        .min(140.0 / bounds.height())
        .min(1.0);
    ui.horizontal_wrapped(|ui| {
        for detail in [true, false] {
            let area = egui::vec2(208.0, 178.0);
            let (rect, _) = ui.allocate_exact_size(area, egui::Sense::hover());
            let paint = ui.painter_at(rect);
            paint.rect_filled(rect, 6.0, Color32::from_rgb(19, 39, 46));
            let gold = Color32::from_rgb(238, 202, 141);
            let centre = rect.center() + egui::vec2(0.0, 10.0);
            let target = if detail {
                let fit = (188.0 / pixels.x).min(138.0 / pixels.y);
                egui::Rect::from_center_size(centre, pixels * fit)
            } else {
                let foot = centre - bounds.center().to_vec2() * zoom;
                let dx = egui::vec2(half.x, 0.0) * zoom;
                let dy = egui::vec2(0.0, half.y) * zoom;
                paint.add(egui::Shape::convex_polygon(
                    vec![foot - dx, foot - dy, foot + dx, foot + dy],
                    Color32::from_rgb(75, 98, 80),
                    egui::Stroke::new(1.0, gold),
                ));
                egui::Rect::from_min_size(foot + origin * zoom, size * zoom)
            };
            paint.image(
                texture.id(),
                target,
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            let label = if detail {
                "Detail".to_owned()
            } else if zoom < 1.0 {
                format!("Street scale · {:.0}%", zoom * 100.0)
            } else {
                "Street scale".to_owned()
            };
            paint.text(
                rect.left_top() + egui::vec2(10.0, 7.0),
                egui::Align2::LEFT_TOP,
                label,
                egui::FontId::proportional(13.0),
                gold,
            );
        }
    });
}
