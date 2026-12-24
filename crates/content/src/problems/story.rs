//! What can be wrong with how the adventure is told.

use super::{Entry, Place, Report};
use crate::{Adventure, limits};

/// Every scene that something plays.
fn played(a: &Adventure) -> impl Iterator<Item = &String> {
    let ends = [&a.opening, &a.ending].into_iter();
    let chapters = a.chapters.iter().map(|c| &c.scene);
    let events = a.events.iter().map(|e| &e.scene);
    let ruins = a.ruins.iter().map(|r| &r.scene);
    ends.chain(chapters).chain(events).chain(ruins).flatten()
}

impl Adventure {
    /// Every picture the story shows.
    pub fn told_with(&self) -> impl Iterator<Item = &str> {
        let campaign = self.campaign.iter().map(|c| &c.picture);
        let pages = self.scenes.iter().flat_map(|s| &s.pages);
        let names = std::iter::once(&self.picture)
            .chain(campaign)
            .chain(self.speakers.iter().map(|s| &s.portrait))
            .chain(pages.map(|p| &p.picture));
        names.map(String::as_str).filter(|name| !name.is_empty())
    }
}

impl Report<'_> {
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
            if adventure.next.is_empty() {
                self.hint(
                    about,
                    "The campaign has this adventure alone, because no next one is named.",
                );
            }
        }
        self.scene(about, &adventure.opening);
        self.scene(about, &adventure.ending);
        for (i, chapter) in adventure.chapters.iter().enumerate() {
            self.scene(Entry(Place::Chapter(i), &chapter.name), &chapter.scene);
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
