//! The adventure being edited, and the way back through its changes.

use bevy_egui::egui::Id;
use content::Adventure;

/// Changes to one field closer together than this undo as one.
const TYPING_PAUSE: f64 = 1.0;
/// The largest maps take about 130 kB, so this is at most 26 MB.
const STEPS_KEPT: usize = 200;

/// What a change is part of. Several changes can undo as one step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Single,
    /// Typing or dragging in this field.
    Field(Id),
    /// One press of the map brush, however long it lasts.
    Stroke(u32),
}

pub struct Document {
    adventure: Adventure,
    undo: Vec<Adventure>,
    redo: Vec<Adventure>,
    last: Option<(Step, f64)>,
    /// Goes up with every change, undone ones included.
    pub version: u64,
}

impl Document {
    pub fn new(adventure: Adventure) -> Self {
        Self {
            adventure,
            undo: Vec::new(),
            redo: Vec::new(),
            last: None,
            version: 0,
        }
    }

    pub fn adventure(&self) -> &Adventure {
        &self.adventure
    }

    /// Does nothing if nothing changed.
    pub fn change(&mut self, new: Adventure, step: Step, now: f64) {
        if new == self.adventure {
            return;
        }
        let joins = self.last.is_some_and(|(last, at)| {
            last == step
                && match step {
                    Step::Single => false,
                    Step::Field(_) => now - at < TYPING_PAUSE,
                    Step::Stroke(_) => true,
                }
        });
        let old = std::mem::replace(&mut self.adventure, new);
        if !joins {
            self.undo.push(old);
            if self.undo.len() > STEPS_KEPT {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
        self.last = Some((step, now));
        self.version += 1;
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self) {
        if let Some(old) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.adventure, old));
            self.last = None;
            self.version += 1;
        }
    }

    pub fn redo(&mut self) {
        if let Some(new) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.adventure, new));
            self.last = None;
            self.version += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_joins_up_and_other_changes_do_not() {
        let mut document = Document::new(crate::starter());
        let field = Step::Field(Id::new("name"));
        let mut name = |text: &str, step, now| {
            let mut new = document.adventure().clone();
            new.name = text.into();
            document.change(new, step, now);
        };
        name("O", field, 0.0);
        name("Ol", field, 0.5);
        name("Oli", field, 2.0); // after a pause
        name("a", Step::Stroke(1), 2.1);
        name("b", Step::Stroke(1), 9.0); // the same press, however slow
        name("c", Step::Stroke(2), 9.1);
        name("d", Step::Single, 9.2);
        name("e", Step::Single, 9.2);
        let mut names = Vec::new();
        while document.can_undo() {
            document.undo();
            names.push(document.adventure().name.clone());
        }
        assert_eq!(names, ["d", "c", "b", "Oli", "Ol", "First City"]);
        (0..6).for_each(|_| document.redo());
        assert_eq!(document.adventure().name, "e");
        assert!(!document.can_redo());
    }
}
