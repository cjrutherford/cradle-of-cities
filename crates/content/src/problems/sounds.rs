//! What can be wrong with what is heard.

use super::{Entry, Place, Report, story::is_file};
use crate::{Adventure, find};

impl Adventure {
    /// Whatever has a sound of its own: where it is, what it is called, and the
    /// sound.
    fn sounding(&self) -> impl Iterator<Item = (Place, &str, &String)> {
        macro_rules! of {
            ($list:ident, $place:ident) => {
                self.$list.iter().enumerate().filter_map(|(i, one)| {
                    Some((Place::$place(i), &*one.name, one.sound.as_ref()?))
                })
            };
        }
        of!(buildings, Building)
            .chain(of!(walkers, Walker))
            .chain(of!(terrain, Terrain))
            .chain(of!(events, Event))
            .chain(of!(hazards, Hazard))
            .chain(of!(troops, Troop))
    }

    /// Takes out the recordings for whose files this is not so, voices and other
    /// sounds, and with them whatever would play them. The words stay.
    pub fn keep_sounds(&mut self, keeps: impl Fn(&str) -> bool) {
        self.keep_voices(|v| keeps(&v.file));
        self.sounds.retain(|s| keeps(&s.file));
        let Self { sounds, .. } = &*self;
        let ids: Vec<String> = sounds.iter().map(|s| s.id.clone()).collect();
        let gone = |sound: &mut Option<String>| {
            if sound.as_ref().is_some_and(|id| !ids.contains(id)) {
                *sound = None;
            }
        };
        self.buildings.iter_mut().for_each(|b| gone(&mut b.sound));
        self.walkers.iter_mut().for_each(|w| gone(&mut w.sound));
        self.terrain.iter_mut().for_each(|t| gone(&mut t.sound));
        self.events.iter_mut().for_each(|e| gone(&mut e.sound));
        self.hazards.iter_mut().for_each(|h| gone(&mut h.sound));
        self.troops.iter_mut().for_each(|t| gone(&mut t.sound));
        self.music.retain(|m| ids.contains(&m.sound));
        self.cues.retain(|c| ids.contains(&c.sound));
    }
}

impl Report<'_> {
    pub(super) fn sounds(&mut self) {
        let a = self.adventure;
        self.list(&a.sounds, Place::Sound);
        let music = a.music.iter().map(|m| &m.sound);
        let cues = a.cues.iter().map(|c| &c.sound);
        let mut used: Vec<&String> = music.chain(cues).collect();
        for (place, name, sound) in a.sounding() {
            self.known(Entry(place, name), &a.sounds, sound);
            used.push(sound);
        }
        for (i, sound) in a.sounds.iter().enumerate() {
            let at = Entry(Place::Sound(i), &sound.name);
            if !is_file(&sound.file, ".ogg") {
                self.error(at, format!("“{}” is no name for a file here.", sound.file));
            }
            if !used.contains(&&sound.id) {
                self.hint(at, "nothing plays this sound.");
            }
        }
        let at = Entry(Place::Music, "");
        for list in [a.music.len(), a.cues.len()] {
            if list > crate::limits::LIST {
                self.error(
                    at,
                    format!("More than {} of one kind.", crate::limits::LIST),
                );
            }
        }
        for music in &a.music {
            self.known(at, &a.sounds, &music.sound);
            if let Some(chapter) = &music.chapter {
                self.known(at, &a.chapters, chapter);
            }
        }
        for (i, cue) in a.cues.iter().enumerate() {
            self.known(at, &a.sounds, &cue.sound);
            if a.cues[..i].iter().any(|c| c.on == cue.on) {
                let name = find(&a.sounds, &cue.sound).map_or("", |s| &a.sounds[s].name);
                self.hint(at, format!("“{name}” is never heard, because another sound comes first at the same moment."));
            }
        }
    }
}
