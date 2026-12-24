//! The forms for battlefields, for how squads stand on them, and for what holds
//! on all of them. Their ground is painted like the town's map.

use bevy_egui::egui::Ui;
use content::{Adventure, Battlefield, Fields, Formation, Landing, Map, Terrain, limits};

use super::{fields, long_text, number, text};

/// Tiles along one side of a new battlefield.
const SIZE: i32 = 24;

pub(super) fn everywhere(ui: &mut Ui, f: &mut Fields) {
    ui.add_space(8.0);
    ui.strong("On battlefields");
    fields(ui, "battlefields", |ui| {
        let town = "of 100 moments pass in the town. At 0 it waits until the battle is over";
        number(ui, "Meanwhile", &mut f.town, limits::PERCENT, town);
        let height = "percent more harm for each level downhill, and as much less uphill";
        number(
            ui,
            "High ground does",
            &mut f.height,
            limits::DOWNHILL,
            height,
        );
        let days = "days hold the defenders' place, and have won. At 0 they have to beat them";
        number(ui, "Attackers for", &mut f.capture, limits::CAPTURE, days);
    });
}

pub(super) fn new_battlefield(a: &Adventure, id: String) -> Battlefield {
    let ground = a.terrain.first().map_or('.', |t| t.symbol);
    let line = |c: char| vec![c.to_string().repeat(SIZE as usize); SIZE as usize];
    Battlefield {
        id,
        name: "New battlefield".into(),
        terrain: Vec::new(),
        works: Vec::new(),
        map: Map {
            ground: line(ground),
            roads: line('.'),
            heights: Vec::new(),
            entrance: (SIZE / 2, 4),
            landings: vec![Landing {
                id: "new-landing".into(),
                name: "New landing".into(),
                at: (SIZE / 2, SIZE - 4),
            }],
        },
    }
}

/// Everything but its map, which is painted below.
pub(super) fn battlefield(ui: &mut Ui, f: &mut Battlefield, terrain: &[Terrain]) {
    fields(ui, "battlefield", |ui| {
        text(ui, "Name", &mut f.name, limits::NAME);
        ui.label("Meant for landings on");
        ui.horizontal_wrapped(|ui| {
            for t in terrain {
                let at = f.terrain.iter().position(|id| *id == t.id);
                let mut meant = at.is_some();
                if ui.checkbox(&mut meant, &t.name).changed() {
                    match at {
                        Some(i) => drop(f.terrain.remove(i)),
                        None => f.terrain.push(t.id.clone()),
                    }
                }
            }
        });
        ui.end_row();
    });
    ui.weak(
        "Defenders gather at the entrance, and attackers come from the landings. The first walls \
         and towers of the town stand on the places for walls, in the order they were placed.",
    );
}

pub(super) fn new_formation(id: String) -> Formation {
    Formation {
        id,
        name: "New formation".into(),
        text: String::new(),
        wide: 5,
        strength: 100,
        toughness: 100,
        flanks: 100,
        speed: 100,
    }
}

pub(super) fn formation(ui: &mut Ui, f: &mut Formation) {
    fields(ui, "formation", |ui| {
        text(ui, "Name", &mut f.name, limits::NAME);
        long_text(ui, "Description", &mut f.text);
        let first = "side by side in the first row";
        number(ui, "Wide", &mut f.wide, limits::WIDE, first);
        for (name, value, of) in [
            ("Strength", &mut f.strength, "percent of the harm they do"),
            (
                "Toughness ahead",
                &mut f.toughness,
                "percent of the harm they bear",
            ),
            (
                "And from the sides",
                &mut f.flanks,
                "percent of the harm they bear, and from behind",
            ),
            ("Speed", &mut f.speed, "percent"),
        ] {
            number(ui, name, value, limits::FORMATION, of);
        }
    });
    ui.weak("Squads begin in the first one. Without any, they stand plainly.");
}
