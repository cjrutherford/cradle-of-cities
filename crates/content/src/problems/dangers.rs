//! Hazards, the mood, ways to lose and levels of difficulty.

use super::{Entry, Place, Report};
use crate::{Building, Feeling, Peril, limits};

impl Report<'_> {
    pub(super) fn risks(&mut self, at: Entry, building: &Building) {
        for (i, risk) in building.risks.iter().enumerate() {
            self.known(at, &self.adventure.hazards, &risk.hazard);
            if building.home.is_none()
                && self
                    .adventure
                    .hazards
                    .iter()
                    .any(|h| h.id == risk.hazard && h.kind == crate::HazardKind::Illness)
            {
                self.error(at, "only homes can have an illness risk.");
            }
            self.range(at, "The monthly risk", risk.percent, limits::RISK);
            if building.risks[..i].iter().any(|r| r.hazard == risk.hazard) {
                self.error(at, "has the same risk twice.");
            }
        }
    }

    pub(super) fn dangers(&mut self) {
        let adventure = self.adventure;
        self.list(&adventure.hazards, Place::Hazard);
        for (i, hazard) in adventure.hazards.iter().enumerate() {
            let at = Entry(Place::Hazard(i), &hazard.name);
            self.words(at, &hazard.text);
            self.range(at, "How long it lasts", hazard.days, limits::DAYS);
            self.range(at, "The chance to spread", hazard.spreads, limits::PERCENT);
            match &hazard.service {
                None => self.hint(at, "nothing keeps it away."),
                Some(service) => {
                    if self.known(at, &adventure.services, service) && !adventure.gives(service) {
                        self.hint(at, "no building sends out whoever keeps it away.");
                    }
                }
            }
            let mut risks = adventure.buildings.iter().flat_map(|b| &b.risks);
            if !risks.any(|r| r.hazard == hazard.id) {
                self.hint(at, "no building is at risk of it by itself.");
            }
        }
        if let Some(mood) = &adventure.mood {
            let at = Entry(Place::Mood, "The mood");
            self.range(at, "The mood at the start", mood.start, limits::PERCENT);
            let from = mood.settlers_from;
            self.range(at, "The mood that settlers need", from, limits::PERCENT);
            if mood.causes.len() > limits::LIST {
                self.error(at, format!("has more than {} causes.", limits::LIST));
            }
            for cause in &mood.causes {
                self.words(at, &cause.text);
                self.range(at, "The change", cause.change, limits::FAVOUR_CHANGE);
                match cause.when {
                    Feeling::Always | Feeling::Struck => {}
                    Feeling::Poor { below } => {
                        self.range(at, "The money", below, limits::MONEY_CHANGE);
                    }
                    Feeling::Idle { above } | Feeling::Wanting { above } => {
                        self.range(at, "The share", above, limits::PERCENT);
                    }
                }
            }
        }
        self.list(&adventure.ruins, Place::Ruin);
        for (i, ruin) in adventure.ruins.iter().enumerate() {
            let at = Entry(Place::Ruin(i), &ruin.name);
            self.words(at, &ruin.text);
            self.range(at, "How long it lasts", ruin.months, limits::RUIN_MONTHS);
            match ruin.when {
                Peril::Money { below } => {
                    self.range(at, "The money", below, limits::MONEY_CHANGE);
                }
                Peril::People { below } => {
                    self.range(at, "The number of people", below, limits::COUNT);
                }
                Peril::Mood { below } => {
                    self.range(at, "The mood", below, limits::PERCENT);
                    self.moody(at);
                }
            }
        }
        self.list(&adventure.difficulties, Place::Difficulty);
        for (i, level) in adventure.difficulties.iter().enumerate() {
            let at = Entry(Place::Difficulty(i), &level.name);
            self.words(at, &level.text);
            for (what, percent) in [
                ("The starting money", level.money),
                ("The prices", level.prices),
                ("The wages", level.wages),
                ("The tax", level.tax),
                ("What people use", level.needs),
                ("The harm", level.harm),
                ("The number of enemies", level.foes),
                ("The time", level.time),
            ] {
                self.range(at, what, percent, limits::LEVEL);
            }
        }
    }

    /// Something that only makes sense where people have a mood.
    pub(super) fn moody(&mut self, at: Entry) {
        if self.adventure.mood.is_none() {
            self.hint(at, "this adventure has no mood.");
        }
    }
}
