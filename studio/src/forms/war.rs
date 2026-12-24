//! The forms for battles, soldiers, defences, invasions and the armies of
//! other cities.

use bevy_egui::egui::Ui;
use content::{
    Adventure, Army, Building, City, Defence, Fields, Force, Invasion, Level, Levy, Mode, Troop,
    War, limits,
};

use super::field::everywhere;
use super::{
    can, check, drag, effects, fields, first_id, long_text, number, part, pick, pick_optional,
    pick_row, text,
};

const MODES: [(&str, Mode); 3] = [
    ("out of sight", Mode::Abstract),
    ("on the map of the town", Mode::City),
    ("on a battlefield", Mode::Field),
];

pub(super) fn war(ui: &mut Ui, a: &mut Adventure) {
    ui.heading("Battles");
    ui.weak("Soldiers come from homes. Say which on each level of a home.");
    let new = || War {
        mode: Mode::City,
        toughness: 400,
        rout: 70,
        field: Fields::default(),
    };
    part(ui, "There are battles", &mut a.war, new, |ui, w| {
        fields(ui, "war", |ui| {
            ui.label("Fought");
            ui.horizontal(|ui| {
                for (name, mode) in MODES {
                    ui.radio_value(&mut w.mode, mode, name);
                }
            });
            ui.end_row();
            let bears = "harm, if it is not made for defence";
            number(
                ui,
                "A building bears",
                &mut w.toughness,
                limits::WALL,
                bears,
            );
            let rout = "of every 100 have fallen";
            number(ui, "An army gives up once", &mut w.rout, limits::NEED, rout);
        });
        everywhere(ui, &mut w.field);
    });
    ui.add_space(8.0);
    ui.weak(
        "Out of sight, the numbers decide: who is at home, how strong they are, and what walls \
         and towers add. On the map, squads land and fight, and the player says where the town's \
         own stand. On a battlefield, the player leads squads in a scene of its own. Each invasion \
         and each march can be fought differently.",
    );
}

pub(super) fn new_troop(a: &Adventure, id: String) -> Troop {
    Troop {
        sound: None,
        id,
        name: "New soldiers".into(),
        text: String::new(),
        walker: first_id(&a.walkers),
        strength: 10,
        toughness: 100,
        reach: 1,
        squad: 10,
    }
}

pub(super) fn troop(ui: &mut Ui, t: &mut Troop, a: &Adventure) {
    fields(ui, "troop", |ui| {
        text(ui, "Name", &mut t.name, limits::NAME);
        long_text(ui, "Description", &mut t.text);
        pick_row(ui, "Looks like", &mut t.walker, &a.walkers);
        let harm = "harm each, with every blow";
        number(ui, "Strength", &mut t.strength, limits::MIGHT, harm);
        let harm = "harm each, before one falls";
        number(ui, "Toughness", &mut t.toughness, limits::MIGHT, harm);
        let tiles = "tiles. 1 is hand to hand";
        number(ui, "Reaches", &mut t.reach, limits::REACH, tiles);
        let most = "at most in one squad";
        number(ui, "Together", &mut t.squad, limits::SQUAD, most);
        super::sounds::choice(ui, "Blows sound like", &mut t.sound, a, "nothing");
    });
}

/// Who fights, of those who live on this level.
pub(super) fn levy(ui: &mut Ui, level: &mut Level, a: &Adventure) {
    if a.troops.is_empty() && level.levy.is_none() {
        return;
    }
    let new = || Levy {
        troop: first_id(&a.troops),
        percent: 20,
    };
    part(ui, "Soldiers live here", &mut level.levy, new, |ui, l| {
        ui.horizontal(|ui| {
            drag(ui, &mut l.percent, limits::NEED);
            ui.label("of 100 people are");
            pick(ui, "levy", &mut l.troop, &a.troops);
        });
    });
}

pub(super) fn defence(ui: &mut Ui, b: &mut Building, a: &Adventure) {
    if a.war.is_none() && b.defence.is_none() {
        return;
    }
    let new = || Defence {
        toughness: 1000,
        strength: 0,
        reach: 1,
        gate: false,
    };
    let title = "It is made for defence";
    part(ui, title, &mut b.defence, new, |ui, d| {
        fields(ui, "defence", |ui| {
            let bears = "harm, before it is wrecked";
            number(ui, "Bears", &mut d.toughness, limits::WALL, bears);
            let shot = "harm with each shot when fully staffed, or 0 for a wall";
            number(ui, "Shoots with", &mut d.strength, limits::SHOT, shot);
            number(ui, "As far as", &mut d.reach, limits::REACH, "tiles");
            let on_road = "it stands on a road, and only the town's own pass";
            check(ui, "Gate", &mut d.gate, on_road);
        });
        ui.weak("One that takes up one tile is laid in rows. With no jobs, it needs no road.");
    });
}

/// Rows of a number and a kind of soldier.
fn forces(ui: &mut Ui, forces: &mut Vec<Force>, a: &Adventure) {
    let mut gone = None;
    for (i, f) in forces.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            drag(ui, &mut f.count, limits::SOLDIERS);
            pick(ui, ("force", i), &mut f.troop, &a.troops);
            if ui.button("Remove").clicked() {
                gone = Some(i);
            }
        });
    }
    if let Some(i) = gone {
        forces.remove(i);
    }
    let unused = |t: &&Troop| forces.iter().all(|f| f.troop != t.id);
    let next = a.troops.iter().find(unused).map(|t| t.id.clone());
    let room = next.is_some() && forces.len() < limits::DEALS;
    if can(ui, room, "Add soldiers")
        && let Some(troop) = next
    {
        forces.push(Force { troop, count: 10 });
    }
}

pub(super) fn new_invasion(a: &Adventure, id: String) -> Invasion {
    Invasion {
        id,
        name: "New invasion".into(),
        text: String::new(),
        city: None,
        forces: Vec::new(),
        landing: first_id(&a.map.landings),
        days: 60,
        mode: None,
        field: None,
        wrecks: 5,
        tribute: None,
        won: Vec::new(),
        lost: Vec::new(),
    }
}

fn mode_of(own: Option<Mode>, a: &Adventure) -> Mode {
    let usual = a.war.as_ref().map(|w| w.mode);
    own.or(usual).unwrap_or_default()
}

pub(super) fn invasion(ui: &mut Ui, v: &mut Invasion, a: &Adventure) {
    fields(ui, "invasion", |ui| {
        text(ui, "Name", &mut v.name, limits::NAME);
        long_text(ui, "Told when it is seen", &mut v.text);
        pick_optional(
            ui,
            "Sent by",
            &mut v.city,
            &a.cities,
            "nobody in particular",
        );
        pick_row(ui, "Lands at", &mut v.landing, &a.map.landings);
        let after = "days after it is seen";
        number(ui, "Lands", &mut v.days, limits::DAYS, after);
        ui.label("Fought");
        ui.horizontal(|ui| {
            ui.radio_value(&mut v.mode, None, "like the others");
            for (name, mode) in MODES {
                ui.radio_value(&mut v.mode, Some(mode), name);
            }
        });
        ui.end_row();
        if mode_of(v.mode, a) == Mode::Field || v.field.is_some() {
            let meant = "the one meant for where they land";
            pick_optional(ui, "Battlefield", &mut v.field, &a.battlefields, meant);
        }
        let enough = "buildings wrecked, and it has won";
        number(ui, "Enough is", &mut v.wrecks, limits::STRUCK, enough);
        let mut paid = v.tribute.is_some();
        check(ui, "Tribute", &mut paid, "it can be paid to turn back");
        if paid != v.tribute.is_some() {
            v.tribute = paid.then_some(500);
        }
        if let Some(tribute) = &mut v.tribute {
            let currency = &a.rules.currency;
            number(ui, "It asks for", tribute, limits::COST, currency);
        }
    });
    ui.add_space(8.0);
    ui.strong("Who comes");
    forces(ui, &mut v.forces, a);
    ui.add_space(8.0);
    ui.strong("If the town beats it");
    ui.push_id("won", |ui| effects(ui, &mut v.won, a));
    ui.add_space(8.0);
    ui.strong("If it beats the town");
    ui.push_id("lost", |ui| effects(ui, &mut v.lost, a));
    ui.add_space(8.0);
    ui.weak(
        "It comes when an event, a chapter or a prayer has the effect \"Invasion\". Where it can \
         land is said on the map.",
    );
}

/// What stands between the town and the rule of another city.
pub(super) fn army(ui: &mut Ui, c: &mut City, a: &Adventure) {
    if a.war.is_none() && c.army.is_none() {
        return;
    }
    let new = || Army {
        forces: Vec::new(),
        walls: 0,
        days: 30,
        tribute: 50,
        mode: None,
        field: None,
        won: Vec::new(),
        lost: Vec::new(),
    };
    let title = "It has an army, and the town can march against it";
    part(ui, title, &mut c.army, new, |ui, army| {
        fields(ui, "army", |ui| {
            let harm = "harm, before anyone is inside";
            number(ui, "Its walls bear", &mut army.walls, limits::WALLS, harm);
            let days = "days, and as many back";
            number(ui, "To march there", &mut army.days, limits::DAYS, days);
            let after = format!("{} a month, once the town rules it", a.rules.currency);
            number(ui, "It pays", &mut army.tribute, limits::COST, &after);
            ui.label("Fought");
            ui.horizontal(|ui| {
                ui.radio_value(&mut army.mode, None, "like the others");
                // The town's own map is not where they live.
                for (name, mode) in MODES.into_iter().filter(|m| m.1 != Mode::City) {
                    ui.radio_value(&mut army.mode, Some(mode), name);
                }
            });
            ui.end_row();
            if mode_of(army.mode, a) == Mode::Field || army.field.is_some() {
                let first = "the first one";
                pick_optional(ui, "Battlefield", &mut army.field, &a.battlefields, first);
            }
        });
        ui.strong("Who guards it");
        forces(ui, &mut army.forces, a);
        ui.strong("If the town wins there");
        ui.push_id("won", |ui| effects(ui, &mut army.won, a));
        ui.strong("If the town loses there");
        ui.push_id("lost", |ui| effects(ui, &mut army.lost, a));
    });
}
