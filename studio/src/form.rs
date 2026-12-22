//! The building form. Drawing it never changes the building directly: it edits a
//! copy, and the differences become commands.

use bevy_egui::egui::{self, Key, KeyboardShortcut, Modifiers, RichText};

use crate::building::{Building, Category, DESCRIPTION_MAX, Field, NAME_MAX, TILES_MAX};
use crate::history::{Document, Edit, difference};

const UNDO: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Z);
const REDO: KeyboardShortcut =
    KeyboardShortcut::new(Modifiers::COMMAND.plus(Modifiers::SHIFT), Key::Z);
const REDO_TOO: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::Y);

#[derive(Default)]
pub struct Form {
    pub document: Document,
    paste: String,
    paste_problem: Option<String>,
}

impl Form {
    pub fn show(&mut self, ui: &mut egui::Ui) {
        // Taken before the text boxes see them, so that Ctrl+Z always means the
        // document's undo and never a text box's own.
        let (undo, redo) = ui.input_mut(|input| {
            // Redo first: undo's shortcut also matches with Shift held.
            let redo = input.consume_shortcut(&REDO) || input.consume_shortcut(&REDO_TOO);
            (input.consume_shortcut(&UNDO), redo)
        });
        if undo {
            self.document.undo();
        }
        if redo {
            self.document.redo();
        }

        egui::Panel::top("bar").show(ui, |ui| self.bar(ui));
        egui::Panel::right("file")
            .default_size(340.0)
            .show(ui, |ui| self.file(ui));
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| self.fields(ui));
        });
    }

    fn bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading("Building");
            ui.separator();
            if button(ui, self.document.can_undo(), "Undo").clicked() {
                self.document.undo();
            }
            if button(ui, self.document.can_redo(), "Redo").clicked() {
                self.document.redo();
            }
            ui.separator();
            match self.document.building().problems().len() {
                0 => ui.label("Ready to use"),
                1 => ui.colored_label(ui.visuals().error_fg_color, "1 problem to fix"),
                n => ui.colored_label(ui.visuals().error_fg_color, format!("{n} problems to fix")),
            };
        });
    }

    fn fields(&mut self, ui: &mut egui::Ui) {
        let mut draft = self.document.building().clone();
        let problems = draft.problems();
        let problem = |ui: &mut egui::Ui, field: Field| {
            for (_, text) in problems.iter().filter(|(f, _)| *f == field) {
                ui.colored_label(ui.visuals().error_fg_color, text);
            }
        };

        egui::Grid::new("fields")
            .num_columns(2)
            .spacing([16.0, 12.0])
            .show(ui, |ui| {
                let label = ui.label("Name");
                ui.vertical(|ui| {
                    ui.text_edit_singleline(&mut draft.name)
                        .labelled_by(label.id);
                    count(ui, &draft.name, NAME_MAX);
                    problem(ui, Field::Name);
                });
                ui.end_row();

                let label = ui.label("Description");
                ui.vertical(|ui| {
                    ui.text_edit_multiline(&mut draft.description)
                        .labelled_by(label.id);
                    count(ui, &draft.description, DESCRIPTION_MAX);
                    problem(ui, Field::Description);
                });
                ui.end_row();

                ui.label("Category");
                egui::ComboBox::from_id_salt("category")
                    .selected_text(draft.category.label())
                    .show_ui(ui, |ui| {
                        for category in Category::ALL {
                            ui.selectable_value(&mut draft.category, category, category.label());
                        }
                    });
                ui.end_row();

                ui.label("Size");
                ui.vertical(|ui| {
                    ui.add(egui::Slider::new(&mut draft.tiles, 1..=TILES_MAX).suffix(" tiles"));
                    problem(ui, Field::Tiles);
                });
                ui.end_row();

                // Cost and jobs accept too much and explain it, rather than
                // quietly changing the number that was typed.
                let label = ui.label("Cost");
                ui.vertical(|ui| {
                    ui.add(egui::DragValue::new(&mut draft.cost))
                        .labelled_by(label.id);
                    problem(ui, Field::Cost);
                });
                ui.end_row();

                let label = ui.label("Jobs");
                ui.vertical(|ui| {
                    ui.add(egui::DragValue::new(&mut draft.jobs).speed(0.2))
                        .labelled_by(label.id);
                    problem(ui, Field::Jobs);
                });
                ui.end_row();

                ui.label("Walker");
                ui.vertical(|ui| {
                    ui.checkbox(&mut draft.sends_walker, "Sends a walker along the roads");
                    problem(ui, Field::SendsWalker);
                });
                ui.end_row();
            });

        let now = ui.input(|input| input.time);
        for edit in difference(self.document.building(), &draft) {
            self.document.edit(edit, now);
        }
    }

    fn file(&mut self, ui: &mut egui::Ui) {
        ui.heading("Saved form");
        let json = self.document.building().to_json();
        let ready = self.document.building().problems().is_empty();
        if button(ui, ready, "Copy").clicked() {
            ui.ctx().copy_text(json.clone());
        }
        ui.add(egui::Label::new(RichText::new(json).monospace()).wrap());
        ui.separator();

        let label = ui.label("Paste a building here to load it");
        ui.add(
            egui::TextEdit::multiline(&mut self.paste)
                .code_editor()
                .desired_rows(6)
                .desired_width(f32::INFINITY),
        )
        .labelled_by(label.id);
        if button(ui, !self.paste.trim().is_empty(), "Load").clicked() {
            match Building::from_json(&self.paste) {
                Ok(building) => {
                    let now = ui.input(|input| input.time);
                    self.document.edit(Edit::Whole(Box::new(building)), now);
                    self.paste.clear();
                    self.paste_problem = None;
                }
                Err(problem) => self.paste_problem = Some(problem),
            }
        }
        if let Some(problem) = &self.paste_problem {
            ui.colored_label(
                ui.visuals().error_fg_color,
                format!("That is not a building: {problem}"),
            );
        }
    }
}

fn button(ui: &mut egui::Ui, enabled: bool, text: &str) -> egui::Response {
    ui.add_enabled(enabled, egui::Button::new(text))
}

fn count(ui: &mut egui::Ui, text: &str, max: usize) {
    ui.weak(format!("{} / {max}", text.chars().count()));
}

/// These drive the real form with made-up key presses and clicks, without a window.
#[cfg(test)]
mod tests {
    use super::*;
    use bevy_egui::egui::{Event, PointerButton, Pos2, RawInput, Rect, Shape, vec2};

    struct Screen {
        ctx: egui::Context,
        form: Form,
        time: f64,
        shapes: Vec<Shape>,
        copied: Option<String>,
    }

    impl Screen {
        fn new() -> Self {
            let mut screen = Self {
                ctx: egui::Context::default(),
                form: Form::default(),
                time: 0.0,
                shapes: Vec::new(),
                copied: None,
            };
            // The first frame only measures.
            screen.frame(vec![], Modifiers::NONE);
            screen.frame(vec![], Modifiers::NONE);
            screen
        }

        fn frame(&mut self, mut events: Vec<Event>, modifiers: Modifiers) {
            events.insert(0, Event::ModifiersChanged(modifiers));
            self.time += 0.05;
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1000.0, 700.0))),
                time: Some(self.time),
                events,
                focused: true,
                ..Default::default()
            };
            let form = &mut self.form;
            let mut output = self.ctx.run_ui(input, |ui| form.show(ui));
            // Nothing is drawn, so the font picture is not needed.
            output.textures_delta.clear();
            self.shapes = output.shapes.into_iter().map(|s| s.shape).collect();
            for command in output.platform_output.commands {
                if let egui::OutputCommand::CopyText(text) = command {
                    self.copied = Some(text);
                }
            }
        }

        fn pause(&mut self) {
            self.time += 2.0;
            self.frame(vec![], Modifiers::NONE);
        }

        fn find(&self, text: &str) -> Option<Pos2> {
            fn look(shape: &Shape, text: &str) -> Option<Pos2> {
                match shape {
                    Shape::Text(t) if t.galley.text() == text => {
                        Some(t.visual_bounding_rect().center())
                    }
                    Shape::Vec(shapes) => shapes.iter().find_map(|s| look(s, text)),
                    _ => None,
                }
            }
            self.shapes.iter().find_map(|shape| look(shape, text))
        }

        fn click(&mut self, text: &str) {
            let pos = self.find(text).unwrap_or_else(|| panic!("no {text:?}"));
            let press = |pressed| Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            };
            self.frame(vec![Event::PointerMoved(pos)], Modifiers::NONE);
            self.frame(vec![press(true)], Modifiers::NONE);
            self.frame(vec![press(false)], Modifiers::NONE);
            self.frame(vec![], Modifiers::NONE);
        }

        fn key(&mut self, key: Key, modifiers: Modifiers) {
            for pressed in [true, false] {
                let event = Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers,
                };
                self.frame(vec![event], modifiers);
            }
        }

        fn write(&mut self, text: &str) {
            for letter in text.chars() {
                self.frame(vec![Event::Text(letter.into())], Modifiers::NONE);
            }
            self.frame(vec![], Modifiers::NONE);
        }

        fn building(&self) -> &Building {
            self.form.document.building()
        }
    }

    const CTRL: Modifiers = Modifiers {
        ctrl: true,
        command: true,
        ..Modifiers::NONE
    };

    #[test]
    fn typing_a_name_and_undoing_it() {
        let mut screen = Screen::new();
        screen.click("Workshop");
        screen.key(Key::A, CTRL);
        screen.write("Ελιά press");
        assert_eq!(screen.building().name, "Ελιά press");

        // The text box still has the keyboard, and undo still reaches the document.
        screen.key(Key::Z, CTRL);
        assert_eq!(screen.building().name, "Workshop");
        assert!(screen.find("Workshop").is_some());
        screen.key(Key::Z, CTRL.plus(Modifiers::SHIFT));
        assert_eq!(screen.building().name, "Ελιά press");
        screen.key(Key::Z, CTRL);
        screen.key(Key::Y, CTRL);
        assert_eq!(screen.building().name, "Ελιά press");
        screen.click("Undo");
        assert_eq!(screen.building().name, "Workshop");
        screen.click("Redo");
        assert_eq!(screen.building().name, "Ελιά press");
    }

    #[test]
    fn mistakes_are_explained_and_can_be_fixed() {
        let mut screen = Screen::new();
        assert!(screen.find("Ready to use").is_some());
        screen.click("Industry");
        screen.click("Housing");
        assert_eq!(screen.building().category, Category::Housing);
        assert!(screen.find("Housing cannot employ workers.").is_some());
        assert!(screen.find("1 problem to fix").is_some());

        // A form with problems cannot be copied out.
        screen.click("Copy");
        assert_eq!(screen.copied, None);

        screen.click("12");
        screen.key(Key::A, CTRL);
        screen.write("0");
        screen.key(Key::Enter, Modifiers::NONE);
        assert_eq!(screen.building().jobs, 0);
        assert!(screen.find("Ready to use").is_some());
    }

    #[test]
    fn a_copied_building_loads_again_and_nonsense_is_refused() {
        let mut screen = Screen::new();
        screen.click("Copy");
        let copied = screen.copied.clone().expect("copied");
        screen.click("Sends a walker along the roads");
        assert!(!screen.building().sends_walker);
        screen.pause();

        screen.form.paste = "{ nonsense".into();
        screen.frame(vec![], Modifiers::NONE);
        screen.click("Load");
        assert!(screen.form.paste_problem.is_some());
        assert!(!screen.building().sends_walker);

        screen.form.paste = copied;
        screen.frame(vec![], Modifiers::NONE);
        screen.click("Load");
        assert!(screen.building().sends_walker);
        assert_eq!(screen.form.paste_problem, None);
        screen.click("Undo");
        assert!(!screen.building().sends_walker);
    }
}
