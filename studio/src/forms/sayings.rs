//! The form for what people in the streets say.

use bevy_egui::egui::{self, Ui};
use content::limits;
use content::{Adventure, Fits, Saying};

use crate::editor::Want;

use super::voice::{Words, voice};
use super::{can, drag, first_id, length, pick};

/// Those of the walker at this position.
pub(super) fn sayings(
    ui: &mut Ui,
    sayings: &mut Vec<Saying>,
    walker: usize,
    a: &Adventure,
    want: &mut Option<Want>,
) {
    ui.strong("What it says when tapped");
    ui.weak("The first line whose time has come is said, in turn with the others for the same time. The lines for \"any time\" are for when nothing else fits.");
    // What was clicked: the line, and where it goes. None removes it.
    let mut moved: Option<(usize, Option<usize>)> = None;
    let count = sayings.len();
    for (i, saying) in sayings.iter_mut().enumerate() {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.strong(format!("Line {}", i + 1));
            when(ui, i, &mut saying.when, a);
            if can(ui, i > 0, "Up") {
                moved = Some((i, Some(i - 1)));
            }
            if can(ui, i + 1 < count, "Down") {
                moved = Some((i, Some(i + 1)));
            }
            if ui.button("Remove").clicked() {
                moved = Some((i, None));
            }
        });
        ui.add(egui::TextEdit::singleline(&mut saying.text).desired_width(520.0));
        length(ui, &saying.text, limits::SAYING);
        let words = Words::Line(a.walkers[walker].id.clone(), i);
        ui.push_id(i, |ui| {
            voice(ui, &mut saying.voice, &saying.text, words, want)
        });
    }
    match moved {
        Some((i, Some(to))) => sayings.swap(i, to),
        Some((i, None)) => drop(sayings.remove(i)),
        None => {}
    }
    ui.add_space(8.0);
    if can(ui, count < limits::LIST, "Add a line") {
        sayings.push(Saying::default());
    }
}

fn when(ui: &mut Ui, i: usize, when: &mut Option<Fits>, a: &Adventure) {
    let good = first_id(&a.goods);
    let god = first_id(&a.gods);
    // The last says whether this adventure has any such thing.
    let kinds = [
        ("at any time", None, true),
        (
            "when enemies come",
            Some(Fits::Attack),
            !a.invasions.is_empty(),
        ),
        (
            "when a monster is about",
            Some(Fits::Monster),
            !a.monsters.is_empty(),
        ),
        (
            "when a building is struck",
            Some(Fits::Struck),
            !a.hazards.is_empty(),
        ),
        ("when homes will shrink", Some(Fits::Shrinking), true),
        (
            "when goods run short",
            Some(Fits::Short { good }),
            !a.goods.is_empty(),
        ),
        ("when there is no money", Some(Fits::Debt), true),
        (
            "when a god is displeased",
            Some(Fits::Displeased { god, below: 40 }),
            !a.gods.is_empty(),
        ),
        (
            "when people are unhappy",
            Some(Fits::Unhappy { below: 40 }),
            a.mood.is_some(),
        ),
        (
            "when many have no work",
            Some(Fits::Idle { above: 25 }),
            true,
        ),
        (
            "when workers are missing",
            Some(Fits::Unfilled { below: 75 }),
            true,
        ),
    ];
    let kind = |f: &Option<Fits>| f.as_ref().map(std::mem::discriminant);
    let now = kinds.iter().find(|(_, k, _)| kind(k) == kind(when));
    egui::ComboBox::from_id_salt(("when", i))
        .width(190.0)
        .selected_text(now.map_or("", |k| k.0))
        .show_ui(ui, |ui| {
            for (name, fits, there) in kinds {
                let same = kind(&fits) == kind(when);
                let entry = egui::Button::selectable(same, name);
                if ui.add_enabled(there || same, entry).clicked() && !same {
                    *when = fits;
                }
            }
        });
    match when {
        Some(Fits::Short { good }) => pick(ui, ("short", i), good, &a.goods),
        Some(Fits::Displeased { god, below }) => {
            pick(ui, ("displeased", i), god, &a.gods);
            ui.label("below");
            drag(ui, below, limits::PERCENT);
        }
        Some(Fits::Unhappy { below }) => {
            ui.label("below");
            drag(ui, below, limits::PERCENT);
        }
        Some(Fits::Idle { above }) => {
            ui.label("more than");
            drag(ui, above, limits::PERCENT);
            ui.label("of 100");
        }
        Some(Fits::Unfilled { below }) => {
            ui.label("fewer than");
            drag(ui, below, limits::PERCENT);
            ui.label("of 100 jobs filled");
        }
        _ => {}
    }
}
