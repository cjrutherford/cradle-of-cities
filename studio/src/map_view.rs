//! The map painter. What is painted becomes ordinary tiles in the adventure.

use bevy_egui::egui::{self, Color32, ColorImage, Pos2, Rect, Sense, Stroke, Ui, Vec2, vec2};
use content::{Adventure, Landing, Map, Terrain, limits, new_id};

use crate::document::Step;

const ROAD: Color32 = Color32::from_rgb(214, 196, 160);
const UNKNOWN: Color32 = Color32::from_rgb(255, 0, 255);
const WIDEST_BRUSH: i32 = 15;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Tool {
    /// A position in the list of terrain.
    Ground(usize),
    Height,
    Road,
    NoRoad,
    Entrance,
    /// A position in the list of landings.
    Landing(usize),
    /// Places for walls on a battlefield.
    Work,
    NoWork,
}

/// What is painted on: the map of the town or of a battlefield.
pub struct Sheet<'a> {
    map: &'a mut Map,
    terrain: &'a [Terrain],
    /// Only on a battlefield.
    works: Option<&'a mut Vec<(i32, i32)>>,
}

impl<'a> Sheet<'a> {
    pub fn town(a: &'a mut Adventure) -> Self {
        Self {
            map: &mut a.map,
            terrain: &a.terrain,
            works: None,
        }
    }

    pub fn field(a: &'a mut Adventure, index: usize) -> Option<Self> {
        let field = a.battlefields.get_mut(index)?;
        Some(Self {
            map: &mut field.map,
            terrain: &a.terrain,
            works: Some(&mut field.works),
        })
    }
}

pub struct MapView {
    tool: Tool,
    brush: i32,
    /// What the height tool levels the ground to.
    height: i32,
    /// Where the middle of the map is, from the middle of the view.
    offset: Vec2,
    /// How wide a tile is on screen. Zero until the map has been fitted.
    tile: f32,
    /// The room it was fitted into, until the creator moves it.
    fitted: Option<Vec2>,
    picture: Option<(u64, egui::TextureHandle)>,
    stroke: u32,
    last: Option<(i32, i32)>,
    new_size: Option<i32>,
    scatter: Scatter,
    hills: Hills,
}

struct Hills {
    count: i32,
    radius: i32,
    height: i32,
    seed: u64,
}

struct Scatter {
    terrain: usize,
    patches: i32,
    radius: i32,
    seed: u64,
}

impl Default for MapView {
    fn default() -> Self {
        Self {
            tool: Tool::Ground(0),
            brush: 1,
            height: 1,
            offset: Vec2::ZERO,
            tile: 0.0,
            fitted: None,
            picture: None,
            stroke: 0,
            last: None,
            new_size: None,
            scatter: Scatter {
                terrain: 0,
                patches: 10,
                radius: 4,
                seed: 1,
            },
            hills: Hills {
                count: 4,
                radius: 10,
                height: 2,
                seed: 1,
            },
        }
    }
}

/// Between tiles and the screen, looking the same way as the game does.
#[derive(Clone, Copy)]
struct Flat {
    middle: Pos2,
    half: f32,
    tile: f32,
}

impl Flat {
    fn to_screen(self, x: f32, y: f32) -> Pos2 {
        let (x, y) = (x - self.half, y - self.half);
        self.middle + vec2(x - y, (x + y) / 2.0) * (self.tile / 2.0)
    }

    fn to_tile(self, p: Pos2) -> (i32, i32) {
        let d = (p - self.middle) / (self.tile / 2.0);
        let (x, y) = (d.y + d.x / 2.0, d.y - d.x / 2.0);
        let whole = |v: f32| (v + self.half).floor() as i32;
        (whole(x), whole(y))
    }
}

impl MapView {
    /// `version` tells when the map has to be drawn afresh. Returns how a
    /// change made here should undo.
    pub fn show(&mut self, ui: &mut Ui, a: &mut Sheet, version: u64) -> Option<Step> {
        ui.heading("Map");
        self.tools(ui, a);
        ui.add_space(4.0);
        self.canvas(ui, a, version)
    }

    fn tools(&mut self, ui: &mut Ui, a: &mut Sheet) {
        ui.horizontal_wrapped(|ui| {
            ui.label("Paint");
            for (i, terrain) in a.terrain.iter().enumerate() {
                let [r, g, b] = terrain.colour;
                let (area, _) = ui.allocate_exact_size(vec2(12.0, 12.0), Sense::hover());
                ui.painter()
                    .rect_filled(area, 2.0, Color32::from_rgb(r, g, b));
                ui.selectable_value(&mut self.tool, Tool::Ground(i), &terrain.name);
            }
            ui.separator();
            ui.selectable_value(&mut self.tool, Tool::Height, "Height");
            let height = egui::DragValue::new(&mut self.height);
            let height = height.range(0..=Map::HIGHEST).speed(0.05);
            if ui.add(height).changed() {
                self.tool = Tool::Height;
            }
            ui.separator();
            ui.selectable_value(&mut self.tool, Tool::Road, "Road");
            ui.selectable_value(&mut self.tool, Tool::NoRoad, "Remove road");
            ui.selectable_value(&mut self.tool, Tool::Entrance, "Entrance");
            if a.works.is_some() {
                ui.separator();
                ui.selectable_value(&mut self.tool, Tool::Work, "Place for a wall");
                ui.selectable_value(&mut self.tool, Tool::NoWork, "No wall");
            }
            ui.separator();
            ui.label("Brush");
            ui.add(
                egui::DragValue::new(&mut self.brush)
                    .range(1..=WIDEST_BRUSH)
                    .speed(0.05),
            );
            ui.label("tiles");
        });
        ui.horizontal_wrapped(|ui| self.landings(ui, a));
        ui.horizontal_wrapped(|ui| {
            ui.label("Size");
            let size = self.new_size.get_or_insert(a.map.size());
            let range = match a.works {
                Some(_) => limits::FIELD,
                None => Map::SMALLEST..=Map::LARGEST,
            };
            ui.add(egui::DragValue::new(size).range(range));
            let size = *size;
            let ground = a.terrain.first().map(|t| t.symbol);
            let differs = size != a.map.size();
            if ui
                .add_enabled(differs, egui::Button::new("Resize"))
                .clicked()
                && let Some(ground) = ground
            {
                *a.map = a.map.resized(size, ground);
                self.tile = 0.0;
            }
            ui.separator();
            let s = &mut self.scatter;
            ui.label("Scatter");
            ui.add(egui::DragValue::new(&mut s.patches).range(1..=500));
            ui.label("patches of");
            let name = a.terrain.get(s.terrain).map_or("(choose)", |t| &t.name);
            egui::ComboBox::from_id_salt("scatter")
                .selected_text(name)
                .show_ui(ui, |ui| {
                    for (i, terrain) in a.terrain.iter().enumerate() {
                        ui.selectable_value(&mut s.terrain, i, &terrain.name);
                    }
                });
            ui.label("up to");
            ui.add(egui::DragValue::new(&mut s.radius).range(1..=32).speed(0.1));
            ui.label("tiles from their middle");
            if ui.button("Scatter").clicked()
                && let Some(terrain) = a.terrain.get(s.terrain)
            {
                a.map.scatter(terrain.symbol, s.patches, s.radius, s.seed);
                s.seed += 1;
            }
            ui.separator();
            let h = &mut self.hills;
            ui.label("Raise");
            ui.add(egui::DragValue::new(&mut h.count).range(1..=500));
            ui.label("hills up to");
            ui.add(egui::DragValue::new(&mut h.radius).range(1..=32).speed(0.1));
            ui.label("tiles from their middle and");
            let height = egui::DragValue::new(&mut h.height);
            ui.add(height.range(1..=Map::HIGHEST).speed(0.05));
            ui.label("levels high");
            if ui.button("Raise").clicked() {
                a.map.raise_hills(h.count, h.radius, h.height, h.seed);
                h.seed += 1;
            }
            let flat = a.map.is_flat();
            if ui
                .add_enabled(!flat, egui::Button::new("Flatten all"))
                .clicked()
            {
                a.map.heights.clear();
            }
        });
    }

    /// Where an enemy can come ashore. Clicking on the map moves the chosen one.
    fn landings(&mut self, ui: &mut Ui, a: &mut Sheet) {
        ui.label("Enemies land at");
        for (i, landing) in a.map.landings.iter().enumerate() {
            let name = format!("Landing: {}", landing.name);
            ui.selectable_value(&mut self.tool, Tool::Landing(i), name);
        }
        let room = a.map.landings.len() < limits::LIST;
        let add = ui.add_enabled(room, egui::Button::new("Add a landing"));
        if add.clicked() {
            a.map.landings.push(Landing {
                id: new_id(&a.map.landings, "New landing"),
                name: "New landing".into(),
                at: a.map.entrance,
            });
            self.tool = Tool::Landing(a.map.landings.len() - 1);
        }
        let Tool::Landing(chosen) = self.tool else {
            return;
        };
        let Some(landing) = a.map.landings.get_mut(chosen) else {
            self.tool = Tool::Ground(0);
            return;
        };
        ui.label("Called");
        ui.add(egui::TextEdit::singleline(&mut landing.name).char_limit(limits::NAME));
        if ui.button("Remove landing").clicked() {
            a.map.landings.remove(chosen);
            self.tool = Tool::Ground(0);
        }
    }

    fn canvas(&mut self, ui: &mut Ui, a: &mut Sheet, version: u64) -> Option<Step> {
        let room = ui.available_size().max(vec2(100.0, 100.0));
        let (area, response) = ui.allocate_exact_size(room, Sense::click_and_drag());
        let size = a.map.size();
        // Until the creator moves it, all of it is seen, however the room around
        // it changes. It stays where it is during a stroke.
        let resized = self.fitted.is_some_and(|room| room != area.size());
        if self.tile == 0.0 || (resized && self.last.is_none()) {
            self.fitted = Some(area.size());
            self.tile = (area.width() / size as f32).min(area.height() * 2.0 / size as f32);
            self.offset = Vec2::ZERO;
        }
        if response.dragged_by(egui::PointerButton::Secondary)
            || response.dragged_by(egui::PointerButton::Middle)
        {
            self.offset += response.drag_delta();
            self.fitted = None;
        }
        if let Some(pointer) = response.hover_pos() {
            let (scroll, pinch) = ui.input(|i| (i.smooth_scroll_delta().y, i.zoom_delta()));
            let tile = (self.tile * pinch * (scroll / 200.0).exp()).clamp(1.0, 80.0);
            // Keep what is under the pointer where it is.
            let from_middle = pointer - (area.center() + self.offset);
            if tile != self.tile {
                self.offset += from_middle * (1.0 - tile / self.tile);
                self.tile = tile;
                self.fitted = None;
            }
        }
        let flat = Flat {
            middle: area.center() + self.offset,
            half: size as f32 / 2.0,
            tile: self.tile,
        };

        let step = self.paint(ui, a, &response, flat);
        // A change made just now shows one frame later, with its own version.
        self.draw(ui, a, version, area, flat);
        if let Some(pointer) = response.hover_pos() {
            let (x, y) = flat.to_tile(pointer);
            if a.map.contains(x, y) {
                self.outline(ui, area, flat, self.covered(x, y), Color32::WHITE);
                let name = a.map.ground(x, y).and_then(|c| {
                    let terrain = a.terrain.iter().find(|t| t.symbol == c)?;
                    Some(terrain.name.as_str())
                });
                let name = name.unwrap_or("(missing)");
                let text = format!("{x}, {y}  {name}, height {}", a.map.height(x, y));
                let at = area.left_bottom() + vec2(8.0, -8.0);
                let font = egui::FontId::proportional(13.0);
                ui.painter_at(area)
                    .text(at, egui::Align2::LEFT_BOTTOM, text, font, Color32::WHITE);
            }
        }
        step
    }

    fn draw(&mut self, ui: &Ui, a: &Sheet, version: u64, area: Rect, flat: Flat) {
        if self
            .picture
            .as_ref()
            .is_none_or(|(drawn, _)| *drawn != version)
        {
            let picture = picture(a);
            let options = egui::TextureOptions::NEAREST;
            let texture = ui.ctx().load_texture("map", picture, options);
            self.picture = Some((version, texture));
        }
        let Some((_, texture)) = &self.picture else {
            return;
        };
        let paint = ui.painter_at(area);
        paint.rect_filled(area, 0.0, Color32::from_rgb(51, 97, 122));
        let size = flat.half * 2.0;
        let mut mesh = egui::Mesh::with_texture(texture.id());
        for (u, v) in [(0.0, 0.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
            mesh.vertices.push(egui::epaint::Vertex {
                pos: flat.to_screen(u * size, v * size),
                uv: Pos2::new(u, v),
                color: Color32::WHITE,
            });
        }
        mesh.indices = vec![0, 1, 2, 0, 2, 3];
        paint.add(mesh);
        for (i, &(x, y)) in a.works.iter().flat_map(|w| w.iter()).enumerate() {
            let grey = Color32::from_rgb(235, 235, 235);
            self.outline(ui, area, flat, (x, y, 1), grey);
            let at = flat.to_screen(x as f32 + 0.5, y as f32 + 0.5);
            let font = egui::FontId::proportional(11.0);
            let number = (i + 1).to_string();
            paint.text(at, egui::Align2::CENTER_CENTER, number, font, grey);
        }
        let (x, y) = a.map.entrance;
        self.outline(ui, area, flat, (x, y, 1), Color32::from_rgb(230, 60, 40));
        for landing in &a.map.landings {
            let ((x, y), orange) = (landing.at, Color32::from_rgb(255, 160, 40));
            self.outline(ui, area, flat, (x, y, 1), orange);
            let at = flat.to_screen(x as f32 + 0.5, y as f32 - 0.5);
            let font = egui::FontId::proportional(13.0);
            paint.text(at, egui::Align2::CENTER_BOTTOM, &landing.name, font, orange);
        }
    }

    /// The square of tiles that the tool changes: its corner and its width.
    fn covered(&self, x: i32, y: i32) -> (i32, i32, i32) {
        match self.tool {
            Tool::Road | Tool::Entrance | Tool::Landing(_) | Tool::Work => (x, y, 1),
            Tool::Ground(_) | Tool::Height | Tool::NoRoad | Tool::NoWork => {
                (x - self.brush / 2, y - self.brush / 2, self.brush)
            }
        }
    }

    fn outline(&self, ui: &Ui, area: Rect, flat: Flat, (x, y, w): (i32, i32, i32), c: Color32) {
        let at = |x: i32, y: i32| flat.to_screen(x as f32, y as f32);
        let points = vec![at(x, y), at(x + w, y), at(x + w, y + w), at(x, y + w)];
        ui.painter_at(area)
            .add(egui::Shape::closed_line(points, Stroke::new(2.0, c)));
    }

    fn paint(
        &mut self,
        ui: &Ui,
        a: &mut Sheet,
        response: &egui::Response,
        flat: Flat,
    ) -> Option<Step> {
        let down = response.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_down());
        let Some(pointer) = response.interact_pointer_pos().filter(|_| down) else {
            self.last = None;
            return None;
        };
        let (x, y) = flat.to_tile(pointer);
        let (mut px, mut py) = self.last.unwrap_or_else(|| {
            self.stroke += 1;
            (x, y)
        });
        // Every tile between here and there, by its sides, so that a road drawn
        // quickly is still one road.
        self.dab(a, px, py);
        while (px, py) != (x, y) {
            match (x - px).abs() >= (y - py).abs() {
                true => px += (x - px).signum(),
                false => py += (y - py).signum(),
            }
            self.dab(a, px, py);
        }
        self.last = Some((x, y));
        Some(Step::Stroke(self.stroke))
    }

    fn dab(&self, a: &mut Sheet, x: i32, y: i32) {
        let (left, top, w) = self.covered(x, y);
        let symbol = match self.tool {
            Tool::Ground(i) => a.terrain.get(i).map(|t| t.symbol),
            _ => None,
        };
        for (x, y) in (top..top + w).flat_map(|y| (left..left + w).map(move |x| (x, y))) {
            match self.tool {
                Tool::Ground(_) => {
                    if let Some(symbol) = symbol {
                        a.map.set_ground(x, y, symbol);
                    }
                }
                Tool::Height => a.map.set_height(x, y, self.height),
                Tool::Road => a.map.set_road(x, y, true),
                Tool::NoRoad => a.map.set_road(x, y, false),
                Tool::Entrance if a.map.contains(x, y) => a.map.entrance = (x, y),
                Tool::Landing(i) if a.map.contains(x, y) => {
                    if let Some(landing) = a.map.landings.get_mut(i) {
                        landing.at = (x, y);
                    }
                }
                Tool::Work => {
                    if let Some(works) = &mut a.works
                        && a.map.contains(x, y)
                        && !works.contains(&(x, y))
                        && works.len() < limits::WORKS
                    {
                        works.push((x, y));
                    }
                }
                Tool::NoWork => {
                    if let Some(works) = &mut a.works {
                        works.retain(|&w| w != (x, y));
                    }
                }
                Tool::Entrance | Tool::Landing(_) => {}
            }
        }
    }
}

/// Higher ground is lighter, and the foot of a slope lies in its shadow.
fn lit(colour: Color32, map: &Map, x: i32, y: i32) -> Color32 {
    let here = map.height(x, y);
    let above = map.height(x - 1, y).max(map.height(x, y - 1)) - here;
    let below = here - map.height(x + 1, y).min(map.height(x, y + 1));
    let edge = map.contains(x + 1, y + 1) && below > 0;
    let light = 1.0 + 0.07 * here as f32;
    let light = light * if above > 0 || edge { 0.8 } else { 1.0 };
    let part = |c: u8| (f32::from(c) * light).min(255.0) as u8;
    Color32::from_rgb(part(colour.r()), part(colour.g()), part(colour.b()))
}

/// One pixel per tile.
fn picture(a: &Sheet) -> ColorImage {
    let mut colours = [UNKNOWN; 128];
    for terrain in a.terrain {
        if let Some(colour) = colours.get_mut(terrain.symbol as usize) {
            let [r, g, b] = terrain.colour;
            *colour = Color32::from_rgb(r, g, b);
        }
    }
    let size = a.map.size();
    let tiles = (0..size).flat_map(|y| (0..size).map(move |x| (x, y)));
    let pixels = tiles.map(|(x, y)| {
        let colour = match a.map.is_road(x, y) {
            true => ROAD,
            false => {
                let symbol = a.map.ground(x, y).map_or(127, |c| c as usize);
                colours.get(symbol).copied().unwrap_or(UNKNOWN)
            }
        };
        lit(colour, a.map, x, y)
    });
    ColorImage::new([size as usize; 2], pixels.collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tile_is_found_where_it_is_drawn() {
        let flat = Flat {
            middle: Pos2::new(311.0, 207.0),
            half: 32.0,
            tile: 17.0,
        };
        for (x, y) in [(0, 0), (5, 40), (63, 63)] {
            let centre = flat.to_screen(x as f32 + 0.5, y as f32 + 0.5);
            assert_eq!(flat.to_tile(centre), (x, y));
        }
    }
}
