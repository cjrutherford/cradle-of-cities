//! The Studio's one window: what the adventure is made of on the left, the
//! chosen part in the middle, and what is wrong with it below.
//!
//! Drawing never changes the adventure directly: the forms edit a copy, and the
//! difference becomes one change that can be undone. Files and windows are the
//! caller's work; the editor only says what it `wants`.

use std::sync::Arc;

use bevy_egui::egui::{self, Key, KeyboardShortcut, Modifiers, RichText, Ui};
use content::{
    Adventure, Named, OWN_PICTURE, Picture, Place, Problem, Sound, Voice, find, limits, new_id,
};
use package::{Files, Package, picture};

use crate::document::{Document, Step};
use crate::files::{Brought, Recorded, Slot};
use crate::forms::voice::Words;
use crate::map_view::{MapView, Sheet};
use crate::{forms, pictures};

const fn command(key: Key) -> KeyboardShortcut {
    KeyboardShortcut::new(Modifiers::COMMAND, key)
}
const fn command_shift(key: Key) -> KeyboardShortcut {
    KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), key)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Want {
    /// A new adventure has begun, which is in no file yet.
    New,
    Open,
    Save,
    SaveAs,
    /// Images from files, for `import`.
    Import(Slot),
    /// A recording from a file for these words, which now read so.
    Voice(Words, String),
    /// Recordings from files, to be new sounds, or one for the sound with this id.
    Sound(Option<String>),
    /// To hear this recording.
    Listen(String),
    Play,
    /// To play it with this scene as its opening.
    Show(String),
    /// To show the window that publishes.
    Workshop,
    /// To show the window that makes a game of its own.
    Make,
    Quit,
}

/// What would lose unsaved changes.
#[derive(Clone)]
enum Leaving {
    New(Box<Adventure>),
    Open,
    Quit,
}

/// What to call something from this file.
fn titled(file: &str, otherwise: &str) -> String {
    let stem = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
    let title: String = stem.trim().chars().take(limits::NAME).collect();
    match title.is_empty() {
        true => otherwise.into(),
        false => title,
    }
}

pub struct Editor {
    document: Document,
    /// Its images and recordings, and all recordings of the game's own. None is taken out, so that undo finds them.
    files: Files,
    place: Place,
    map: MapView,
    /// The same for the battlefield that was looked at last, by its position.
    field: (usize, MapView),
    /// The version these were found in.
    checked: Option<u64>,
    problems: Vec<Problem>,
    unsaved: bool,
    saved: Adventure,
    leaving: Option<Leaving>,
    /// The last thing that went right or wrong with a file or a playtest.
    pub notice: String,
    pub want: Option<Want>,
    /// Whether there is a workshop to publish in.
    pub publishes: bool,
}

impl Editor {
    pub fn new(adventure: Adventure) -> Self {
        Self {
            document: Document::new(adventure.clone()),
            files: app::sound::shipped().clone(),
            place: Place::About,
            map: MapView::default(),
            field: (0, MapView::default()),
            checked: None,
            problems: Vec::new(),
            unsaved: false,
            saved: adventure,
            leaving: None,
            notice: String::new(),
            want: None,
            publishes: false,
        }
    }

    pub fn open(package: Package) -> Self {
        let mut new = Self::new(package.adventure);
        new.files.extend(package.files);
        new
    }

    pub fn package(&self) -> Package {
        Package::new(self.adventure().clone(), &self.files)
    }

    pub fn adventure(&self) -> &Adventure {
        self.document.adventure()
    }

    pub fn go(&mut self, place: Place) {
        self.place = place;
    }

    /// A browser asks before it closes the tab. A window asks through `ask_to_quit`.
    #[cfg(any(test, target_arch = "wasm32"))]
    pub fn unsaved(&self) -> bool {
        self.unsaved
    }

    /// This is what the file now holds.
    pub fn saved(&mut self, adventure: Adventure) {
        self.saved = adventure;
        self.checked = None;
    }

    /// Puts in what the creator brought, as one change.
    pub fn import(&mut self, slot: Slot, brought: Vec<Brought>) {
        let mut draft = self.adventure().clone();
        let mut files = self.files.clone();
        let mut place = None;
        let mut notes = Vec::new();
        for (n, (name, ready)) in brought.into_iter().enumerate() {
            let ready = match ready {
                Ok(ready) => ready,
                Err(problem) => {
                    notes.push(format!("{name}: {problem}"));
                    continue;
                }
            };
            let list = &mut draft.pictures;
            match &slot {
                Slot::New | Slot::Story(None) if list.len() >= content::limits::LIST => {
                    notes.push(format!("{name}: there is no room for more pictures."));
                    continue;
                }
                Slot::New | Slot::Story(None) => {
                    let title = titled(&name, "");
                    list.push(Picture {
                        id: new_id(list, &format!("{OWN_PICTURE}{title}")),
                        name: match title.is_empty() {
                            true => "New picture".into(),
                            false => title,
                        },
                        files: vec![ready.file.clone()],
                        size: 100,
                        walk: None,
                        story: slot != Slot::New,
                    });
                    place = Some(Place::Picture(list.len() - 1));
                }
                Slot::Side(..) | Slot::Story(Some(_)) => {
                    let (id, side) = match &slot {
                        Slot::Side(id, side) => (id.as_str(), side),
                        Slot::Story(Some(id)) => (id.as_str(), &0),
                        _ => continue,
                    };
                    let at = find(list, id);
                    let Some(file) = at.and_then(|i| list[i].files.get_mut(*side)) else {
                        notes.push(format!("{name}: the picture it was for is gone."));
                        continue;
                    };
                    file.clone_from(&ready.file);
                }
                Slot::Steps {
                    id, side, steps, ..
                } => {
                    let picture = find(list, id).map(|i| &mut list[i]);
                    // It may have been given other steps while the files were chosen.
                    let picture = picture.filter(|p| p.steps() == *steps);
                    let file = picture.and_then(|p| p.files.get_mut(side * steps + n));
                    let Some(file) = file else {
                        notes = vec![format!("{name}: the steps it was for are gone.")];
                        break;
                    };
                    file.clone_from(&ready.file);
                }
            }
            let full = format!("{name} has no see-through parts, so it shows as a full rectangle.");
            if !matches!(slot, Slot::Story(_)) && !ready.cut_out && !notes.contains(&full) {
                notes.push(full);
            }
            files.insert(ready.file, ready.png);
        }
        match package::room(&draft, &files) {
            Ok(room) if room <= picture::ROOM => {
                self.files = files;
                self.document.change(draft, Step::Single, 0.0);
                self.place = place.unwrap_or(self.place);
            }
            Ok(_) => {
                notes = vec!["Not added: the pictures would take more room than there is.".into()]
            }
            Err(problem) => notes = vec![format!("Not added: {problem}")],
        }
        self.notice = notes.join(" ");
    }

    /// Lets the voice that was brought in say these words.
    pub fn voice(&mut self, words: &Words, says: String, recorded: Recorded) {
        let (name, ready) = recorded;
        let mut draft = self.adventure().clone();
        self.notice = match (ready, words.find(&mut draft)) {
            (Err(problem), _) => format!("{name}: {problem}"),
            // They may have been moved or written anew in the meantime.
            (Ok((file, bytes)), Some((voice, text))) if text == says => {
                *voice = Some(Voice {
                    file: file.clone(),
                    says,
                });
                self.files.insert(file, bytes);
                self.document.change(draft, Step::Single, 0.0);
                String::new()
            }
            _ => format!("{name}: the words it was for have changed. Bring it in again."),
        };
    }

    /// Puts in the recordings that were brought in, as one change.
    pub fn sound(&mut self, of: Option<&str>, brought: Vec<Recorded>) {
        let mut draft = self.adventure().clone();
        let mut notes = Vec::new();
        let mut place = self.place;
        for (name, ready) in brought {
            let (file, bytes) = match ready {
                Ok(ready) => ready,
                Err(problem) => {
                    notes.push(format!("{name}: {problem}"));
                    continue;
                }
            };
            let list = &mut draft.sounds;
            if let Some(id) = of {
                let Some(at) = find(list, id) else {
                    notes.push(format!("{name}: the sound it was for is gone."));
                    continue;
                };
                list[at].file.clone_from(&file);
            } else if list.len() >= limits::LIST {
                notes.push(format!("{name}: there is no room for more sounds."));
                continue;
            } else {
                let title = titled(&name, "New sound");
                list.push(Sound {
                    id: new_id(list, &title),
                    name: title,
                    file: file.clone(),
                });
                place = Place::Sound(list.len() - 1);
            }
            self.files.insert(file, bytes);
        }
        self.document.change(draft, Step::Single, 0.0);
        self.place = place;
        self.notice = notes.join(" ");
    }

    pub fn recording(&self, file: &str) -> Option<Arc<[u8]>> {
        self.files.get(file).cloned()
    }

    pub fn ask_to_quit(&mut self) {
        self.leave(Leaving::Quit);
    }

    fn leave(&mut self, how: Leaving) {
        match self.unsaved {
            true => self.leaving = Some(how),
            false => self.left(how),
        }
    }

    fn left(&mut self, how: Leaving) {
        match how {
            Leaving::New(adventure) => {
                *self = Self::new(*adventure);
                self.want = Some(Want::New);
            }
            Leaving::Open => self.want = Some(Want::Open),
            Leaving::Quit => self.want = Some(Want::Quit),
        }
    }

    fn check(&mut self) {
        if self.checked != Some(self.document.version) {
            self.checked = Some(self.document.version);
            self.problems = self.adventure().problems();
            self.unsaved = *self.adventure() != self.saved;
        }
    }

    pub fn show(&mut self, ui: &mut Ui) {
        self.shortcuts(ui);
        self.check();
        egui::Panel::top("bar").show(ui, |ui| self.bar(ui));
        egui::Panel::left("parts")
            .default_size(210.0)
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.parts(ui));
            });
        egui::Panel::bottom("problems")
            .default_size(120.0)
            .resizable(true)
            .show(ui, |ui| self.list_problems(ui));
        egui::CentralPanel::default().show(ui, |ui| self.part(ui));
        self.question(ui);
    }

    /// Taken before the text boxes see them, so that Ctrl+Z always means the
    /// document's undo and never a text box's own.
    fn shortcuts(&mut self, ui: &mut Ui) {
        if self.leaving.is_some() {
            return;
        }
        let pressed = |keys: KeyboardShortcut| ui.input_mut(|i| i.consume_shortcut(&keys));
        // With Shift first: the plain ones also match while Shift is held.
        if pressed(command_shift(Key::Z)) || pressed(command(Key::Y)) {
            self.document.redo();
        } else if pressed(command(Key::Z)) {
            self.document.undo();
        } else if pressed(command_shift(Key::S)) {
            self.want = Some(Want::SaveAs);
        } else if pressed(command(Key::S)) {
            self.want = Some(Want::Save);
        } else if pressed(command(Key::O)) {
            self.leave(Leaving::Open);
        }
    }

    pub fn blocking(&self) -> usize {
        self.problems.iter().filter(|p| p.blocking).count()
    }

    fn bar(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.menu_button("New", |ui| {
                if ui.button("Empty adventure").clicked() {
                    self.leave(Leaving::New(Box::new(crate::empty())));
                }
                if ui.button("Copy of First City").clicked() {
                    self.leave(Leaving::New(Box::new(crate::starter())));
                }
            });
            if ui.button("Open").clicked() {
                self.leave(Leaving::Open);
            }
            if ui.button("Save").clicked() {
                self.want = Some(Want::Save);
            }
            if ui.button("Save as").clicked() {
                self.want = Some(Want::SaveAs);
            }
            ui.separator();
            let can = |ui: &mut Ui, yes, text| ui.add_enabled(yes, egui::Button::new(text));
            if can(ui, self.document.can_undo(), "Undo").clicked() {
                self.document.undo();
            }
            if can(ui, self.document.can_redo(), "Redo").clicked() {
                self.document.redo();
            }
            ui.separator();
            let a = self.adventure();
            let pictures = a.pictures.len() < limits::LIST;
            let sounds = a.sounds.len() < limits::LIST;
            if can(ui, pictures, "Import picture").clicked() {
                self.want = Some(Want::Import(Slot::New));
            }
            if can(ui, sounds, "Import sound").clicked() {
                self.want = Some(Want::Sound(None));
            }
            ui.separator();
            let play = ui.add_enabled(
                self.blocking() == 0,
                egui::Button::new(
                    RichText::new("Playtest")
                        .strong()
                        .color(egui::Color32::WHITE),
                )
                .fill(egui::Color32::from_rgb(27, 102, 96)),
            );
            if play
                .on_disabled_hover_text("Fix the errors below first")
                .clicked()
            {
                self.want = Some(Want::Play);
            }
            if self.publishes && ui.button("Workshop").clicked() {
                self.want = Some(Want::Workshop);
            }
            if ui.button("Make a game").clicked() {
                self.want = Some(Want::Make);
            }
            ui.separator();
            if self.unsaved {
                ui.label("Unsaved changes");
            }
            ui.label(&self.notice);
        });
    }

    fn parts(&mut self, ui: &mut Ui) {
        let a = self.document.adventure();
        let mut go = self.place;
        let mut row = |ui: &mut Ui, place: Place, name: &str| {
            let here = |blocking| {
                let mut found = self.problems.iter();
                found.any(|p| p.place == place && p.blocking == blocking)
            };
            let mut text = RichText::new(if name.trim().is_empty() {
                "(no name)"
            } else {
                name
            });
            if here(true) {
                text = text.color(ui.visuals().error_fg_color);
            } else if here(false) {
                text = text.color(ui.visuals().warn_fg_color);
            }
            if ui.selectable_label(go == place, text).clicked() {
                go = place;
            }
        };
        row(ui, Place::About, "About");
        row(ui, Place::Rules, "Rules");
        row(ui, Place::Goals, "Goals");
        row(ui, Place::Hints, "Hints");
        row(ui, Place::Map, "Map");
        row(ui, Place::Mood, "Mood");
        row(ui, Place::War, "Battles");
        row(ui, Place::Music, "Music and moments");
        fn names<T: Named>(list: &[T]) -> Vec<String> {
            list.iter().map(|t| t.name().to_string()).collect()
        }
        type Make = fn(usize) -> Place;
        let lists: [(&str, Vec<String>, Make); 22] = [
            ("Terrain", names(&a.terrain), Place::Terrain),
            ("Goods", names(&a.goods), Place::Good),
            ("Services", names(&a.services), Place::Service),
            ("Walkers", names(&a.walkers), Place::Walker),
            ("Buildings", names(&a.buildings), Place::Building),
            ("Events", names(&a.events), Place::Event),
            ("Chapters", names(&a.chapters), Place::Chapter),
            ("Scenes", names(&a.scenes), Place::Scene),
            ("Speakers", names(&a.speakers), Place::Speaker),
            ("Pictures", names(&a.pictures), Place::Picture),
            ("Sounds", names(&a.sounds), Place::Sound),
            ("Gods", names(&a.gods), Place::God),
            ("Heroes", names(&a.heroes), Place::Hero),
            ("Monsters", names(&a.monsters), Place::Monster),
            ("Cities", names(&a.cities), Place::City),
            ("Hazards", names(&a.hazards), Place::Hazard),
            ("Ways to lose", names(&a.ruins), Place::Ruin),
            ("Difficulty", names(&a.difficulties), Place::Difficulty),
            ("Soldiers", names(&a.troops), Place::Troop),
            ("Invasions", names(&a.invasions), Place::Invasion),
            ("Battlefields", names(&a.battlefields), Place::Battlefield),
            ("Formations", names(&a.formations), Place::Formation),
        ];
        let mut add = None;
        for (title, names, place) in &lists {
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.strong(*title);
                let room = names.len() < content::limits::LIST;
                let button = egui::Button::new("Add").small();
                let button = ui.push_id(title, |ui| ui.add_enabled(room, button)).inner;
                if button.clicked() {
                    add = Some(place(0));
                }
            });
            for (i, name) in names.iter().enumerate() {
                ui.indent((title, i), |ui| row(ui, place(i), name));
            }
        }
        self.place = go;
        if let Some(Place::Picture(_)) = add {
            self.want = Some(Want::Import(Slot::New));
        } else if let Some(Place::Sound(_)) = add {
            self.want = Some(Want::Sound(None));
        } else if let Some(to) = add {
            let mut draft = self.adventure().clone();
            self.place = forms::add(&mut draft, to);
            self.document
                .change(draft, Step::Single, ui.input(|i| i.time));
        }
    }

    fn part(&mut self, ui: &mut Ui) {
        let mut draft = self.document.adventure().clone();
        let version = self.document.version;
        let mut step = None;
        pictures::prepare(ui, package::images(&draft), &self.files);
        if self.place == Place::Map {
            step = self.map.show(ui, &mut Sheet::town(&mut draft), version);
        } else if let Place::Battlefield(i) = self.place {
            let id = format!("{:?}", self.place);
            let go = ui.push_id(id, |ui| {
                forms::show(ui, &mut draft, self.place, &self.files, &mut self.want)
            });
            self.place = go.inner.unwrap_or(self.place);
            if self.field.0 != i {
                self.field = (i, MapView::default());
            }
            // While it is moved, copied or removed another one is in its place.
            if self.place == Place::Battlefield(i)
                && let Some(mut sheet) = Sheet::field(&mut draft, i)
            {
                step = self.field.1.show(ui, &mut sheet, version);
            }
        } else {
            egui::ScrollArea::vertical()
                .id_salt("part")
                .auto_shrink(false)
                .show(ui, |ui| {
                    // Fields of different parts must not share their state.
                    let id = format!("{:?}", self.place);
                    let go = ui.push_id(id, |ui| {
                        forms::show(ui, &mut draft, self.place, &self.files, &mut self.want)
                    });
                    self.place = go.inner.unwrap_or(self.place);
                });
        }
        let field = ui.memory(|m| m.focused()).or(ui.ctx().dragged_id());
        let step = step.or(field.map(Step::Field)).unwrap_or(Step::Single);
        self.document.change(draft, step, ui.input(|i| i.time));
    }

    fn list_problems(&mut self, ui: &mut Ui) {
        let errors = self.blocking();
        let hints = self.problems.len() - errors;
        let count = |n: usize, what: &str| match n {
            1 => format!("1 {what}"),
            n => format!("{n} {what}s"),
        };
        ui.horizontal(|ui| match (errors, hints) {
            (0, 0) => ui.strong("Ready to play"),
            (0, _) => ui.strong(format!("Ready to play, with {}", count(hints, "hint"))),
            _ => ui.strong(format!(
                "{} to fix before it can be played",
                count(errors, "error")
            )),
        });
        egui::ScrollArea::vertical()
            .id_salt("problems")
            .auto_shrink(false)
            .show(ui, |ui| {
                for problem in &self.problems {
                    let colour = match problem.blocking {
                        true => ui.visuals().error_fg_color,
                        false => ui.visuals().warn_fg_color,
                    };
                    let text = RichText::new(&problem.text).color(colour);
                    if ui.selectable_label(false, text).clicked() {
                        self.place = problem.place;
                    }
                }
            });
    }

    fn question(&mut self, ui: &mut Ui) {
        let Some(how) = self.leaving.clone() else {
            return;
        };
        egui::Modal::new("leaving".into()).show(ui.ctx(), |ui| {
            ui.heading("There are unsaved changes");
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.button("Keep editing").clicked() {
                    self.leaving = None;
                }
                if ui.button("Discard changes").clicked() {
                    self.leaving = None;
                    self.left(how);
                }
            });
        });
    }
}

#[cfg(test)]
mod tests;
