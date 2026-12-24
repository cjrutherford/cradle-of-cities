//! What the player decides about work and stores.

use bevy::prelude::*;
use content::{Adventure, Named, Staffing};
use sim::town::Town;

use super::{GOLD, Kit, Line, Needs, QUIET, TEXT, button, card, column, row, words};
use crate::play::{Action, Page};

pub fn page(bottom: &mut ChildSpawnerCommands, kit: &Kit, adventure: &Adventure) {
    let page = card(Node {
        // Four buttons side by side where there is room, and two on a phone.
        width: px(620),
        max_width: percent(100),
        padding: UiRect::all(px(8)),
        row_gap: px(6),
        ..column()
    });
    bottom
        .spawn((Needs::Page(Page::Work), page))
        .with_children(|c| {
            c.spawn((Needs::Mood, Line::Mood, kit.text("", 13.0, GOLD)));
            c.spawn((Line::Labour, kit.text("", 13.0, TEXT)));
            c.spawn(row()).with_children(|r| {
                for (kind, b) in adventure.buildings.iter().enumerate() {
                    if b.jobs == 0 {
                        continue;
                    }
                    let press = button(Action::Staff(kind), UiRect::axes(px(8), px(4)), 146.0);
                    r.spawn((Needs::Staff(kind), press)).with_children(|b| {
                        b.spawn(kit.bold(adventure.buildings[kind].name(), 14.0, TEXT));
                        b.spawn(Node {
                            column_gap: px(8),
                            ..row()
                        })
                        .with_children(|b| {
                            b.spawn((Line::Staff(kind), kit.text("", 12.0, QUIET)));
                            b.spawn((Line::Turn(kind), kit.bold("", 12.0, GOLD)));
                        });
                    });
                }
            });
        });
}

/// The buttons under what is said about a building.
pub fn decisions(r: &mut ChildSpawnerCommands, kit: &Kit, adventure: &Adventure) {
    let press = |action| button(action, UiRect::axes(px(10), px(4)), 64.0);
    r.spawn((Needs::StaffThis, press(Action::StaffThis)))
        .with_children(|b| {
            b.spawn(kit.text("Workers", 11.0, QUIET));
            b.spawn((Line::TurnHere, kit.bold("", 13.0, TEXT)));
        });
    for (good, g) in adventure.goods.iter().enumerate() {
        r.spawn((Needs::Keep(good), press(Action::Keep(good))))
            .with_children(|b| {
                b.spawn(kit.text(&format!("Takes {}", g.name.to_lowercase()), 11.0, QUIET));
                b.spawn((Line::Keep(good), kit.bold("", 13.0, TEXT)));
            });
    }
}

pub fn labour(town: &Town) -> String {
    let (workers, jobs) = town.labour();
    let enough = match workers - jobs {
        0 => "Everyone has work.".to_string(),
        idle @ 1.. => format!("{idle} without work."),
        short => format!("{} more are needed.", -short),
    };
    let mut all = format!("{workers} people can work, and there are {jobs} jobs. {enough}");
    let wages = words::wages(town, workers.min(jobs));
    if wages > 0 {
        let currency = &town.rules().adventure.rules.currency;
        all += &format!(" Wages: {wages} {currency} a month.");
    }
    all + " Tap to change who gets workers first."
}

/// How many work in this kind, and whether it wants more.
pub fn staff(town: &Town, kind: usize) -> (String, bool) {
    let all = town.workplaces();
    let Some(w) = all.iter().find(|w| w.kind == kind) else {
        return Default::default();
    };
    let short = w.workers < w.jobs && w.staffing != Staffing::Closed;
    (format!("{} of {}", w.workers, w.jobs), short)
}

pub fn turn(town: &Town, kind: usize) -> &'static str {
    match town.staffing(kind) {
        Staffing::First => "First",
        Staffing::Normal => "In turn",
        Staffing::Last => "Last",
        Staffing::Closed => "Closed",
    }
}

pub fn turn_here(town: &Town, id: Option<u32>) -> String {
    let b = id.and_then(|id| town.building(id));
    b.map_or("", |b| turn(town, b.kind)).into()
}

pub fn kept(town: &Town, id: Option<u32>, good: usize) -> String {
    let Some((id, b)) = id.and_then(|id| Some((id, town.building(id)?))) else {
        return String::new();
    };
    match town.space(id, b, good) {
        0 => "None".into(),
        space => format!("Up to {space}"),
    }
}

pub fn stands(town: &Town, kind: usize) -> bool {
    town.workplaces().iter().any(|w| w.kind == kind)
}

pub fn has_jobs(town: &Town, id: Option<u32>) -> bool {
    let b = id.and_then(|id| town.building(id));
    b.is_some_and(|b| town.kind(b).jobs > 0)
}

pub fn stores(town: &Town, id: Option<u32>, good: usize) -> bool {
    let b = id.and_then(|id| town.building(id));
    b.is_some_and(|b| town.kind(b).stores[good])
}
