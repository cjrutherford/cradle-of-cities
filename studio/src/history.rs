//! Every edit is a command that knows how to undo itself.

use crate::building::{Building, Category};

/// Edits to one field closer together than this count as a single step.
const TYPING_PAUSE: f64 = 1.0;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Edit {
    Name(String),
    Description(String),
    Category(Category),
    Tiles(u8),
    Cost(u32),
    Jobs(u32),
    SendsWalker(bool),
    /// Loading a file replaces the lot.
    Whole(Box<Building>),
}

impl Edit {
    /// Make the change and return the edit that reverses it.
    fn apply(self, to: &mut Building) -> Self {
        use std::mem::replace;
        match self {
            Self::Name(new) => Self::Name(replace(&mut to.name, new)),
            Self::Description(new) => Self::Description(replace(&mut to.description, new)),
            Self::Category(new) => Self::Category(replace(&mut to.category, new)),
            Self::Tiles(new) => Self::Tiles(replace(&mut to.tiles, new)),
            Self::Cost(new) => Self::Cost(replace(&mut to.cost, new)),
            Self::Jobs(new) => Self::Jobs(replace(&mut to.jobs, new)),
            Self::SendsWalker(new) => Self::SendsWalker(replace(&mut to.sends_walker, new)),
            Self::Whole(new) => Self::Whole(Box::new(replace(to, *new))),
        }
    }

    /// Typing and dragging make many small edits that undo as one.
    fn merges_with(&self, earlier: &Self) -> bool {
        matches!(
            (self, earlier),
            (Self::Name(_), Self::Name(_))
                | (Self::Description(_), Self::Description(_))
                | (Self::Tiles(_), Self::Tiles(_))
                | (Self::Cost(_), Self::Cost(_))
                | (Self::Jobs(_), Self::Jobs(_))
        )
    }
}

/// The edits that turn `old` into `new`.
pub fn difference(old: &Building, new: &Building) -> Vec<Edit> {
    // Naming every field makes the compiler complain when one is added.
    let Building {
        name,
        description,
        category,
        tiles,
        cost,
        jobs,
        sends_walker,
    } = new;
    [
        (old.name != *name).then(|| Edit::Name(name.clone())),
        (old.description != *description).then(|| Edit::Description(description.clone())),
        (old.category != *category).then_some(Edit::Category(*category)),
        (old.tiles != *tiles).then_some(Edit::Tiles(*tiles)),
        (old.cost != *cost).then_some(Edit::Cost(*cost)),
        (old.jobs != *jobs).then_some(Edit::Jobs(*jobs)),
        (old.sends_walker != *sends_walker).then_some(Edit::SendsWalker(*sends_walker)),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// A building and the way back through its edits.
#[derive(Default)]
pub struct Document {
    building: Building,
    undo: Vec<Edit>,
    redo: Vec<Edit>,
    last_edit: Option<f64>,
}

impl Document {
    pub fn building(&self) -> &Building {
        &self.building
    }

    pub fn edit(&mut self, edit: Edit, now: f64) {
        let recent = self.last_edit.is_some_and(|t| now - t < TYPING_PAUSE);
        let merges = recent && self.undo.last().is_some_and(|e| edit.merges_with(e));
        let reverse = edit.apply(&mut self.building);
        // When merging, the older reverse already leads back past this edit.
        if !merges {
            self.undo.push(reverse);
        }
        self.redo.clear();
        self.last_edit = Some(now);
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self) {
        if let Some(edit) = self.undo.pop() {
            self.redo.push(edit.apply(&mut self.building));
            self.last_edit = None;
        }
    }

    pub fn redo(&mut self) {
        if let Some(edit) = self.redo.pop() {
            self.undo.push(edit.apply(&mut self.building));
            self.last_edit = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_of_edit_undoes_and_redoes() {
        let start = Building::default();
        let other = Building {
            name: "Olive press".into(),
            description: "Makes oil".into(),
            category: Category::Food,
            tiles: 3,
            cost: 90,
            jobs: 8,
            sends_walker: false,
        };
        let mut edits = difference(&start, &other);
        assert_eq!(edits.len(), 7);
        edits.push(Edit::Whole(Box::new(start.clone())));

        let mut document = Document::default();
        let mut states = vec![start];
        for edit in edits {
            document.edit(edit, 0.0);
            states.push(document.building().clone());
        }
        assert_eq!(states[7], other);
        for state in states.iter().rev().skip(1) {
            document.undo();
            assert_eq!(document.building(), state);
        }
        assert!(!document.can_undo());
        for state in &states[1..] {
            document.redo();
            assert_eq!(document.building(), state);
        }
        assert!(!document.can_redo());
    }

    #[test]
    fn a_burst_of_typing_is_one_step_and_a_pause_starts_another() {
        let mut document = Document::default();
        for (text, now) in [("O", 0.0), ("Ol", 0.4), ("Oli", 0.8), ("Oliv", 2.0)] {
            document.edit(Edit::Name(text.into()), now);
        }
        document.undo();
        assert_eq!(document.building().name, "Oli");
        // Typing straight after an undo must not join the older step.
        document.edit(Edit::Name("Olx".into()), 2.1);
        assert!(!document.can_redo());
        document.undo();
        assert_eq!(document.building().name, "Oli");
        document.undo();
        assert_eq!(document.building().name, "Workshop");
    }
}
