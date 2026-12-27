//! The forms for how the adventure is told: who speaks, and the scenes.

use bevy_egui::egui::{self, Ui, vec2};
use content::{Adventure, Campaign, Page, Picture, Scene, Speaker, limits};

use super::voice::{Words, voice};
use super::{
    can, drag, fields, length, long_text, part, pick_optional, picture_box, pictures, text,
};
use crate::editor::Want;
use crate::files::Slot;

/// Everything the game can show, illustrations first.
fn known() -> impl Iterator<Item = &'static str> {
    app::illustrations::names()
        .chain(pictures::of_buildings())
        .chain(pictures::of_walkers())
}

fn shown(ui: &mut Ui, own: &[Picture], name: &str) {
    let picture = pictures::own(ui, own, name).or_else(|| pictures::illustration(ui, name));
    let picture = picture.or_else(|| pictures::building(ui, name));
    if let Some(texture) = picture.or_else(|| pictures::walker(ui, own, name, 0)) {
        ui.add(egui::Image::new(&texture).fit_to_exact_size(vec2(240.0, 150.0)));
    }
}

fn picture(ui: &mut Ui, label: &str, name: &mut String, own: &[Picture], none: &str) {
    ui.label(label);
    picture_box(ui, label, name, own, |_| true, known(), none);
    ui.end_row();
}

fn bring(ui: &mut Ui, want: &mut Option<Want>) {
    if ui.button("Bring in story pictures").clicked() {
        *want = Some(Want::Import(Slot::Story(None)));
    }
    ui.weak("A story picture is a whole image, such as a painting. It is not cut out, and never stands in the town.");
}

/// The part of the form about the adventure that is seen before it is played.
pub(super) fn introduction(ui: &mut Ui, a: &mut Adventure, want: &mut Option<Want>) {
    ui.strong("How it is introduced");
    fields(ui, "introduction", |ui| {
        picture(ui, "Shown with it", &mut a.picture, &a.pictures, "none");
        pick_optional(ui, "Opens with", &mut a.opening, &a.scenes, "no scene");
        pick_optional(ui, "Ends with", &mut a.ending, &a.scenes, "no scene");
    });
    shown(ui, &a.pictures, &a.picture);
    ui.add_space(8.0);
    let own = &a.pictures;
    let new = || Campaign {
        name: "New campaign".into(),
        ..Campaign::default()
    };
    part(ui, "Begins a campaign", &mut a.campaign, new, |ui, c| {
        ui.weak("The campaign is this adventure, its next one, the next one of that, and so on.");
        fields(ui, "campaign", |ui| {
            text(ui, "Campaign", &mut c.name, limits::NAME);
            long_text(ui, "About it", &mut c.text);
            text(ui, "Civilization", &mut c.civilization, limits::NAME);
            text(ui, "Difficulty label", &mut c.challenge, limits::NAME);
            picture(ui, "Route chart", &mut c.chart, own, "none");
            picture(ui, "Its first page shows", &mut c.picture, own, "none");
        });
        shown(ui, own, &c.picture);
    });
    ui.add_space(8.0);
    bring(ui, want);
}

pub(super) fn speaker(ui: &mut Ui, s: &mut Speaker, own: &[Picture]) {
    fields(ui, "speaker", |ui| {
        text(ui, "Name", &mut s.name, limits::NAME);
        picture(ui, "Portrait", &mut s.portrait, own, "none, only the name");
    });
    shown(ui, own, &s.portrait);
    ui.weak("Whoever speaks on a page of a scene.");
}

pub(super) fn scene(ui: &mut Ui, s: &mut Scene, a: &Adventure, want: &mut Option<Want>) {
    ui.weak("The town stands still while its pages are shown, one after the other. Choose it where it belongs: in About, a chapter, an event, or a way to lose.");
    fields(ui, "scene", |ui| {
        text(ui, "Name", &mut s.name, limits::NAME)
    });
    ui.horizontal(|ui| {
        if can(ui, !s.pages.is_empty(), "Show it in the game") {
            *want = Some(Want::Show(s.id.clone()));
        }
    });
    // What was clicked: the page, and where it goes. None removes it.
    let mut moved: Option<(usize, Option<usize>)> = None;
    let count = s.pages.len();
    let size = a.map.size();
    for (i, page) in s.pages.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                ui.strong(format!("Page {}", i + 1));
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
            fields(ui, "page", |ui| {
                pick_optional(
                    ui,
                    "Said by",
                    &mut page.speaker,
                    &a.speakers,
                    "nobody, it is told",
                );
                ui.label("Words");
                ui.vertical(|ui| {
                    ui.add(
                        egui::TextEdit::multiline(&mut page.text)
                            .desired_rows(3)
                            .desired_width(520.0),
                    );
                    length(ui, &page.text, limits::PAGE);
                });
                ui.end_row();
                ui.label("Voice");
                let words = Words::Page(s.id.clone(), i);
                voice(ui, &mut page.voice, &page.text, words, want);
                ui.end_row();
                picture(ui, "Shows", &mut page.picture, &a.pictures, "the town");
                ui.label("Looks at");
                ui.horizontal(|ui| look_at(ui, &mut page.look_at, size));
                ui.end_row();
            });
            shown(ui, &a.pictures, &page.picture);
        });
    }
    match moved {
        Some((i, Some(to))) => s.pages.swap(i, to),
        Some((i, None)) => drop(s.pages.remove(i)),
        None => {}
    }
    ui.add_space(12.0);
    if can(ui, count < limits::PAGES, "Add a page") {
        s.pages.push(Page::default());
    }
    ui.add_space(8.0);
    bring(ui, want);
}

fn look_at(ui: &mut Ui, tile: &mut Option<(i32, i32)>, size: i32) {
    let mut on = tile.is_some();
    if ui.checkbox(&mut on, "a place in the town").changed() {
        *tile = on.then_some((size / 2, size / 2));
    }
    if let Some((x, y)) = tile {
        let on_map = 0..=size - 1;
        ui.label("column");
        drag(ui, x, on_map.clone());
        ui.label("row");
        drag(ui, y, on_map);
        ui.weak("The map shows the numbers of the tile under the pointer.");
    }
}
