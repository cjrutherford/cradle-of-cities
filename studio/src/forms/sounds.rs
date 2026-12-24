//! The forms for sounds, and for when music and other sounds are heard.

use std::sync::LazyLock;

use bevy_egui::egui::{self, Ui};
use content::{Adventure, Cue, During, Moment, Music, Named, Sound, find, limits, new_id};

use super::{can, choose, fields, pick, text};
use crate::editor::Want;

/// Those of the games that come with the program, for anyone to use.
static OWN: LazyLock<Vec<Sound>> = LazyLock::new(app::sound::own);

/// A row that chooses a sound, or none.
pub(super) fn choice(
    ui: &mut Ui,
    name: &str,
    sound: &mut Option<String>,
    a: &Adventure,
    none: &str,
) {
    super::pick_optional(ui, name, sound, &a.sounds, none);
}

pub(super) fn sound(ui: &mut Ui, s: &mut Sound, want: &mut Option<Want>) {
    fields(ui, "sound", |ui| {
        text(ui, "Name", &mut s.name, limits::NAME)
    });
    ui.horizontal(|ui| {
        if ui.button("Listen").clicked() {
            *want = Some(Want::Listen(s.file.clone()));
        }
        if ui.button("Another recording").clicked() {
            *want = Some(Want::Sound(Some(s.id.clone())));
        }
    });
    ui.weak("An Ogg Vorbis file of up to five minutes.");
    ui.add_space(8.0);
    ui.weak(
        "Choose it for a building, a walker, a terrain, an event, a hazard or soldiers. \
         “Music and moments” is for everything else.",
    );
}

const DURING: [(&str, During); 3] = [
    ("in the town", During::Town),
    ("in battle", During::Battle),
    ("in the title and scenes", During::Story),
];

pub(crate) fn moment(on: Moment) -> &'static str {
    match on {
        Moment::Press => "A button is pressed",
        Moment::Build => "Something is built",
        Moment::Clear => "Something is cleared",
        Moment::Better => "A home gets better",
        Moment::Worse => "A home gets worse",
        Moment::Event => "An event without its own",
        Moment::Hazard => "A hazard strikes",
        Moment::Monster => "A monster comes",
        Moment::MonsterBeaten => "A monster is beaten",
        Moment::Invasion => "Enemies come",
        Moment::Victory => "A battle is won",
        Moment::Defeat => "A battle is lost",
        Moment::Chapter => "A chapter begins",
        Moment::Won => "The game is won",
        Moment::Lost => "The game is lost",
    }
}

pub(super) fn music(ui: &mut Ui, a: &mut Adventure, want: &mut Option<Want>) {
    ui.heading("Music and moments");
    ui.horizontal(|ui| {
        if ui.button("Bring in sounds").clicked() {
            *want = Some(Want::Sound(None));
        }
        ui.menu_button("Use the game's own", |ui| {
            egui::ScrollArea::vertical().show(ui, |ui| {
                let there = |s: &&Sound| a.sounds.iter().all(|o| o.file != s.file);
                let mut new = Vec::new();
                let room = limits::LIST.saturating_sub(a.sounds.len());
                let left: Vec<&Sound> = OWN.iter().filter(there).take(room).collect();
                if !left.is_empty() && ui.button("All of them").clicked() {
                    new.clone_from(&left);
                }
                for sound in left {
                    if ui.button(sound.name()).clicked() {
                        new.push(sound);
                    }
                }
                for sound in new {
                    let id = new_id(&a.sounds, &sound.name);
                    a.sounds.push(Sound {
                        id,
                        ..sound.clone()
                    });
                }
            });
        });
        ui.weak("They join the list of sounds on the left.");
    });

    ui.add_space(12.0);
    ui.strong("Music");
    ui.weak("Pieces for the same time take turns.");
    let mut gone = None;
    for (i, piece) in a.music.iter_mut().enumerate() {
        ui.push_id(("music", i), |ui| {
            ui.horizontal(|ui| {
                pick(ui, "sound", &mut piece.sound, &a.sounds);
                choose(ui, "during", &mut piece.during, DURING);
                if !a.chapters.is_empty() || piece.chapter.is_some() {
                    let name = piece.chapter.as_deref().map(|id| {
                        find(&a.chapters, id).map_or("(missing)", |c| a.chapters[c].name())
                    });
                    let any = "in any chapter without its own";
                    egui::ComboBox::from_id_salt("chapter")
                        .selected_text(name.unwrap_or(any))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut piece.chapter, None, any);
                            for c in &a.chapters {
                                let id = Some(c.id.clone());
                                ui.selectable_value(&mut piece.chapter, id, c.name());
                            }
                        });
                }
                if ui.button("Remove").clicked() {
                    gone = Some(i);
                }
            });
        });
    }
    if let Some(i) = gone {
        a.music.remove(i);
    }
    let room = !a.sounds.is_empty() && a.music.len() < limits::LIST;
    if can(ui, room, "Add music") {
        a.music.push(Music {
            sound: super::first_id(&a.sounds),
            during: During::Town,
            chapter: None,
        });
    }

    ui.add_space(12.0);
    ui.strong("What is heard when");
    fields(ui, "moments", |ui| {
        for on in Moment::ALL {
            let at = a.cues.iter().position(|c| c.on == on);
            let was = at.map(|i| a.cues[i].sound.clone());
            let mut now = was.clone();
            super::pick_optional(ui, moment(on), &mut now, &a.sounds, "nothing");
            match (at, now) {
                (Some(i), Some(sound)) => a.cues[i].sound = sound,
                (Some(_), None) => a.cues.retain(|c| c.on != on),
                (None, Some(sound)) => a.cues.push(Cue { on, sound }),
                (None, None) => {}
            }
        }
    });
}
