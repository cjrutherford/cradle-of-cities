//! What is said about how hard the game is, and about what can go wrong.

use bevy::prelude::*;
use content::{Adventure, Feeling, Peril};
use sim::rules::Need;
use sim::town::Town;

use super::{GOLD, Kit, Needs, QUIET, TEXT, button, card, column, words};
use crate::play::Action;
use words::Said;

/// A hazard that has built up this far is worth a warning.
const CLOSE: i32 = 75;

/// Asked as a town begins, if there is anything to choose.
pub(super) fn levels(bottom: &mut ChildSpawnerCommands, kit: &Kit, adventure: &Adventure) {
    let page = card(Node {
        width: px(super::CARD),
        max_width: percent(100),
        padding: UiRect::all(px(12)),
        row_gap: px(8),
        ..column()
    });
    bottom.spawn((Needs::Levels, page)).with_children(|c| {
        c.spawn(kit.bold("How hard should it be?", 16.0, GOLD));
        c.spawn(kit.text(
            "This town keeps to it. To choose another later, start again.",
            14.0,
            TEXT,
        ));
        for (i, level) in adventure.difficulties.iter().enumerate() {
            let press = button(Action::Level(i), UiRect::axes(px(12), px(6)), 64.0);
            c.spawn(press).with_children(|b| {
                b.spawn(kit.bold(&level.name, 15.0, TEXT));
                if !level.text.is_empty() {
                    b.spawn(kit.text(&level.text, 12.0, QUIET));
                }
            });
        }
    });
}

pub fn days(n: i32) -> String {
    match n {
        1 => "a day".into(),
        n => format!("{n} days"),
    }
}

/// The ways to lose that are going on, what has struck, and what is about to.
pub fn warnings(town: &Town) -> String {
    let adventure = &town.rules().adventure;
    let mut all = Vec::from_iter(Some(super::army::danger(town)).filter(|d| !d.is_empty()));
    for (ruin, left) in town.perils() {
        let ruin = &adventure.ruins[ruin];
        let money = &adventure.rules.currency;
        let way_out = match ruin.when {
            Peril::Money { below } => format!("Have {below} {money} or more"),
            Peril::People { below } => format!("Have {below} people or more"),
            Peril::Mood { below } => format!("Raise the mood to {below}"),
        };
        all.push(format!("{} in {}! {way_out}.", ruin.name, days(left)));
    }
    let mut struck = vec![0; adventure.hazards.len()];
    let mut close = struck.clone();
    for (id, _) in town.buildings() {
        if let Some((hazard, _)) = town.struck(id) {
            struck[hazard] += 1;
        }
        for (hazard, _, _) in endangered(town, id) {
            close[hazard] += 1;
        }
    }
    for (i, hazard) in adventure.hazards.iter().enumerate() {
        match struck[i] {
            0 => {}
            1 => all.push(format!("{} in 1 building!", hazard.name)),
            n => all.push(format!("{} in {n} buildings!", hazard.name)),
        }
        match close[i] {
            0 => {}
            1 => all.push(format!("{} is close in the orange building.", hazard.name)),
            n => all.push(format!("{} is close in {n} orange buildings.", hazard.name)),
        }
    }
    all.join("\n")
}

/// What is about to strike this building, with nobody to keep it away.
pub fn endangered(town: &Town, id: u32) -> impl Iterator<Item = (usize, i32, bool)> + use<> {
    let calm = town.struck(id).is_none();
    let risks = town.risks(id).into_iter();
    risks.filter(move |&(_, built_up, kept)| calm && !kept && built_up >= CLOSE)
}

/// The mood, and everything that moves it now.
pub fn mood(town: &Town) -> String {
    let Some(mood) = town.mood() else {
        return String::new();
    };
    let adventure = &town.rules().adventure;
    let Some(rules) = &adventure.mood else {
        return String::new();
    };
    let mut all = format!("Mood: {mood} of 100.");
    if !town.draws_settlers() {
        all += &format!(" Nobody moves here until it is {}.", rules.settlers_from);
    }
    for cause in town.feelings() {
        let cause = &rules.causes[cause];
        all += &format!("\n{:+} a month: {}", cause.change, cause.text);
        if matches!(cause.when, Feeling::Always) {
            all += " (always)";
        }
    }
    all
}

/// What may strike this building, and whether anyone keeps it away.
pub fn risks(town: &Town, id: u32) -> String {
    let adventure = &town.rules().adventure;
    let one = |(hazard, built_up, kept): (usize, i32, bool)| {
        let hazard = &adventure.hazards[hazard];
        let kept = match (kept, keepers(adventure, &hazard.service)) {
            (true, _) => "Kept away.".to_string(),
            (false, None) => String::new(),
            (false, Some(who)) => format!("No {who} comes by."),
        };
        let text = format!(
            "Risk of {}: {built_up} of 100. {kept}",
            hazard.name.to_lowercase()
        );
        text.trim().to_string()
    };
    // It has happened, and that is told already.
    if town.struck(id).is_some() {
        return String::new();
    }
    let all: Vec<_> = town.risks(id).into_iter().map(one).collect();
    all.join("\n")
}

/// What this building has been struck by, and what can still save it.
pub fn struck(adventure: &Adventure, hazard: usize, left: i32) -> String {
    let hazard = &adventure.hazards[hazard];
    let help = match keepers(adventure, &hazard.service) {
        None => String::new(),
        Some(who) => format!(" The {who} can end it by getting here in time."),
    };
    format!("{}! It is lost in {}.{help}", hazard.name, days(left))
}

/// The buildings whose people bring this service.
fn keepers(adventure: &Adventure, service: &Option<String>) -> Option<String> {
    let service = content::find(&adventure.services, service.as_ref()?)?;
    let names = words::bringers(adventure, Need::Service(service));
    (!names.is_empty()).then(|| names.join(" or "))
}

/// What is said as a hazard strikes.
pub fn news(town: &Town, hazard: usize, kind: usize) -> Said {
    let adventure = &town.rules().adventure;
    let place = &adventure.buildings[kind].name;
    let hazard = &adventure.hazards[hazard];
    let help = match keepers(adventure, &hazard.service) {
        None => String::new(),
        Some(who) => format!("Anyone free at the {who} hurries there."),
    };
    let lines = [
        hazard.text.clone(),
        format!("It has struck: {place}."),
        help,
    ];
    let lines: Vec<_> = lines.into_iter().filter(|l| !l.is_empty()).collect();
    Said::new(&hazard.name, lines.join("\n"))
}
