//! The buttons beside words that can be heard.

use bevy_egui::egui::Ui;
use content::{Adventure, Chapter, Saying, Scene, Voice, find};

use crate::editor::Want;

/// Words that a voice can say.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Words {
    /// By the id of the scene.
    Page(String, usize),
    /// By the id of the walker.
    Line(String, usize),
    /// By its id.
    Chapter(String),
}

impl Words {
    /// The voice, and what is written there now.
    pub fn find<'a>(&self, a: &'a mut Adventure) -> Option<(&'a mut Option<Voice>, &'a str)> {
        match self {
            Self::Page(scene, i) => {
                let at = find(&a.scenes, scene)?;
                let Scene { pages, .. } = &mut a.scenes[at];
                let page = pages.get_mut(*i)?;
                Some((&mut page.voice, &page.text))
            }
            Self::Line(walker, i) => {
                let at = find(&a.walkers, walker)?;
                let Saying { voice, text, .. } = a.walkers[at].sayings.get_mut(*i)?;
                Some((voice, text))
            }
            Self::Chapter(id) => {
                let at = find(&a.chapters, id)?;
                let Chapter { voice, text, .. } = &mut a.chapters[at];
                Some((voice, text))
            }
        }
    }
}

pub(super) fn voice(
    ui: &mut Ui,
    voice: &mut Option<Voice>,
    text: &str,
    words: Words,
    want: &mut Option<Want>,
) {
    ui.horizontal(|ui| {
        let Some(now) = voice else {
            if ui.button("Bring in a voice").clicked() {
                *want = Some(Want::Voice(words, text.into()));
            }
            ui.weak("An Ogg Vorbis file of up to five minutes.");
            return;
        };
        if ui.button("Listen").clicked() {
            *want = Some(Want::Listen(now.file.clone()));
        }
        if ui.button("Another voice").clicked() {
            *want = Some(Want::Voice(words, text.into()));
        }
        if now.says != text {
            ui.weak("The words have changed since it was recorded.");
        }
        if ui.button("No voice").clicked() {
            *voice = None;
        }
    });
}
