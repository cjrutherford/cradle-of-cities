//! What can be wrong with how the adventure is told.

use super::{Entry, Place, Report};
use crate::{Adventure, Voice, limits};

/// Every scene that something plays.
fn played(a: &Adventure) -> impl Iterator<Item = &String> {
    let ends = [&a.opening, &a.ending].into_iter();
    let chapters = a.chapters.iter().map(|c| &c.scene);
    let events = a.events.iter().map(|e| &e.scene);
    let ruins = a.ruins.iter().map(|r| &r.scene);
    ends.chain(chapters).chain(events).chain(ruins).flatten()
}

/// Whether this can be the name of a file in a package.
pub(super) fn is_file(name: &str, ending: &str) -> bool {
    let plain = |c: char| c.is_ascii_alphanumeric() || c == '-';
    let name = name.strip_suffix(ending).unwrap_or("");
    !name.is_empty() && name.len() <= limits::NAME && name.chars().all(plain)
}

impl Adventure {
    /// Every picture the story shows.
    pub fn told_with(&self) -> impl Iterator<Item = &str> {
        let campaign = self.campaign.iter().flat_map(|c| [&c.picture, &c.chart]);
        let pages = self.scenes.iter().flat_map(|s| &s.pages);
        let names = std::iter::once(&self.picture)
            .chain(campaign)
            .chain(self.speakers.iter().map(|s| &s.portrait))
            .chain(pages.map(|p| &p.picture));
        names.map(String::as_str).filter(|name| !name.is_empty())
    }
}

impl Adventure {
    /// Every recording, wherever it is heard.
    pub fn voices(&self) -> impl Iterator<Item = &Voice> {
        let pages = self.scenes.iter().flat_map(|s| &s.pages);
        let sayings = self.walkers.iter().flat_map(|w| &w.sayings);
        let all = pages.map(|p| &p.voice).chain(sayings.map(|s| &s.voice));
        let all = all.chain(self.chapters.iter().map(|c| &c.voice));
        all.flatten()
    }

    /// Takes out the voices for which this is not so. The words stay.
    pub(super) fn keep_voices(&mut self, keeps: impl Fn(&Voice) -> bool) {
        let pages = self.scenes.iter_mut().flat_map(|s| &mut s.pages);
        let sayings = self.walkers.iter_mut().flat_map(|w| &mut w.sayings);
        let all = pages
            .map(|p| &mut p.voice)
            .chain(sayings.map(|s| &mut s.voice));
        for voice in all.chain(self.chapters.iter_mut().map(|c| &mut c.voice)) {
            if voice.as_ref().is_some_and(|v| !keeps(v)) {
                *voice = None;
            }
        }
    }
}

impl Report<'_> {
    /// `text` is what is written there now.
    pub(super) fn voice(&mut self, at: Entry, what: &str, voice: &Option<Voice>, text: &str) {
        let Some(voice) = voice else { return };
        let file = &voice.file;
        if !is_file(file, ".ogg") {
            self.error(at, format!("“{file}” is no name for a file here."));
        }
        if voice.says.chars().count() > limits::DESCRIPTION {
            self.error(at, format!("the voice of {what} says too much."));
        }
        if voice.says != text {
            self.hint(
                at,
                format!("the words of {what} have changed since its voice was recorded."),
            );
        }
    }

    pub(super) fn story(&mut self) {
        let adventure = self.adventure;
        let about = Entry(Place::About, "");
        self.shown(about, &adventure.picture);
        if let Some(campaign) = &adventure.campaign {
            let name = campaign.name.chars().count();
            if campaign.name.trim().is_empty() || name > limits::NAME {
                let most = limits::NAME;
                self.error(
                    about,
                    format!("The campaign needs a name of up to {most} letters."),
                );
            }
            if campaign.text.chars().count() > limits::DESCRIPTION {
                self.error(about, "The text about the campaign is too long.");
            }
            self.shown(about, &campaign.picture);
            self.shown(about, &campaign.chart);
            if campaign.civilization.chars().count() > limits::NAME {
                self.error(about, "Shorten the campaign civilization label.");
            }
            if campaign.challenge.chars().count() > limits::NAME {
                self.error(about, "Shorten the campaign difficulty label.");
            }
            if adventure.next.is_empty() && adventure.chapters.is_empty() {
                self.hint(
                    about,
                    "The campaign has this adventure alone, because no next one is named.",
                );
            }
        }
        self.scene(about, &adventure.opening);
        self.scene(about, &adventure.ending);
        for (i, chapter) in adventure.chapters.iter().enumerate() {
            let at = Entry(Place::Chapter(i), &chapter.name);
            self.scene(at, &chapter.scene);
            self.voice(at, "the chapter", &chapter.voice, &chapter.text);
        }
        for (i, event) in adventure.events.iter().enumerate() {
            self.scene(Entry(Place::Event(i), &event.name), &event.scene);
        }
        for (i, ruin) in adventure.ruins.iter().enumerate() {
            self.scene(Entry(Place::Ruin(i), &ruin.name), &ruin.scene);
        }

        self.list(&adventure.speakers, Place::Speaker);
        let pages = || adventure.scenes.iter().flat_map(|s| &s.pages);
        for (i, speaker) in adventure.speakers.iter().enumerate() {
            let at = Entry(Place::Speaker(i), &speaker.name);
            self.shown(at, &speaker.portrait);
            if !pages().any(|p| p.speaker.as_ref() == Some(&speaker.id)) {
                self.hint(at, "never says anything.");
            }
        }

        self.list(&adventure.scenes, Place::Scene);
        let size = adventure.map.size();
        for (i, scene) in adventure.scenes.iter().enumerate() {
            let at = Entry(Place::Scene(i), &scene.name);
            if scene.pages.is_empty() {
                self.hint(at, "has no pages, so it is never shown.");
            }
            if scene.pages.len() > limits::PAGES {
                self.error(at, format!("has more than {} pages.", limits::PAGES));
            }
            if !played(adventure).any(|id| *id == scene.id) {
                self.hint(at, "nothing shows this scene.");
            }
            for (n, page) in scene.pages.iter().enumerate() {
                let n = n + 1;
                let length = page.text.chars().count();
                if length > limits::PAGE {
                    self.error(at, format!("the text of page {n} is too long."));
                }
                if length == 0 && page.picture.is_empty() && page.look_at.is_none() {
                    self.hint(at, format!("page {n} is empty."));
                }
                if let Some(speaker) = &page.speaker {
                    self.known(at, &adventure.speakers, speaker);
                }
                self.shown(at, &page.picture);
                self.voice(at, &format!("page {n}"), &page.voice, &page.text);
                let on = |n: i32| (0..size).contains(&n);
                if page.look_at.is_some_and(|(x, y)| !on(x) || !on(y)) {
                    self.error(at, format!("page {n} looks at a place outside the map."));
                }
            }
        }
    }

    fn scene(&mut self, at: Entry, scene: &Option<String>) {
        if let Some(id) = scene {
            self.known(at, &self.adventure.scenes, id);
        }
    }

    /// Only the game knows its own pictures, so only the others are checked.
    fn shown(&mut self, at: Entry, name: &str) {
        if self.gone(name) {
            self.hint(at, "its picture is gone, so none is shown.");
        }
    }
}
