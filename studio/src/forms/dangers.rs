//! The forms for hazards, the mood, ways to lose, and levels of difficulty.

use bevy_egui::egui::Ui;
use content::{
    Adventure, Building, Cause, Difficulty, Feeling, Hazard, Mood, Peril, Risk, Ruin, limits,
};

use super::{can, choose, colour, drag, fields, long_text, number, pick, pick_optional, text};

pub(super) fn new_hazard(id: String) -> Hazard {
    Hazard {
        kind: content::HazardKind::Fire,
        sound: None,
        id,
        name: "New hazard".into(),
        text: String::new(),
        service: None,
        days: 10,
        spreads: 0,
        colour: [255, 120, 40],
    }
}

pub(super) fn hazard(ui: &mut Ui, h: &mut Hazard, a: &Adventure) {
    fields(ui, "hazard", |ui| {
        text(ui, "Name", &mut h.name, limits::NAME);
        long_text(ui, "Told as it strikes", &mut h.text);
        let none = "nothing";
        pick_optional(ui, "Kept away by", &mut h.service, &a.services, none);
        use content::HazardKind;
        ui.label("Hazard type");
        ui.horizontal(|ui| {
            ui.radio_value(&mut h.kind, HazardKind::Fire, "Burns down");
            ui.radio_value(&mut h.kind, HazardKind::Collapse, "Collapses");
            ui.radio_value(&mut h.kind, HazardKind::Illness, "Illness in homes");
        });
        ui.end_row();
        let after = if h.kind == HazardKind::Illness {
            "days before a quarter of the residents leave. The home survives"
        } else {
            "days until the building is lost"
        };
        number(ui, "Takes", &mut h.days, limits::DAYS, after);
        let after = "times out of 100 each day, to a building close by";
        number(ui, "Spreads", &mut h.spreads, limits::PERCENT, after);
        colour(ui, "Colour", &mut h.colour);
        super::sounds::choice(ui, "Sounds like", &mut h.sound, a, "nothing");
    });
    ui.add_space(8.0);
    ui.weak(
        "Whoever brings that service keeps it from the buildings they pass, and hurries to \
         where it has struck to end it. Each building says how much at risk it is. An event can \
         make it strike too.",
    );
}

/// What a building is at risk of.
pub(super) fn risks(ui: &mut Ui, b: &mut Building, a: &Adventure) {
    if a.hazards.is_empty() && b.risks.is_empty() {
        return;
    }
    ui.add_space(8.0);
    ui.strong("At risk of");
    let mut gone = None;
    for (i, risk) in b.risks.iter_mut().enumerate() {
        ui.push_id(("risk", i), |ui| {
            ui.horizontal(|ui| {
                pick(ui, "hazard", &mut risk.hazard, &a.hazards);
                drag(ui, &mut risk.percent, limits::RISK);
                ui.label("a month, and it strikes at 100");
                if ui.button("Remove").clicked() {
                    gone = Some(i);
                }
            });
        });
    }
    if let Some(i) = gone {
        b.risks.remove(i);
    }
    let free = a.hazards.iter();
    let mut free = free.filter(|h| b.risks.iter().all(|r| r.hazard != h.id));
    let next = free.next().map(|h| h.id.clone());
    if can(ui, next.is_some(), "Add a risk")
        && let Some(hazard) = next
    {
        let percent = 10;
        b.risks.push(Risk { hazard, percent });
    }
}

pub(super) fn mood(ui: &mut Ui, a: &mut Adventure) {
    ui.heading("Mood");
    ui.weak("What people think of the town, from 0 to 100. Events and ways to lose can go by it.");
    let mut on = a.mood.is_some();
    if ui.checkbox(&mut on, "People have a mood").changed() {
        a.mood = on.then(|| Mood {
            start: 60,
            settlers_from: 30,
            causes: Vec::new(),
        });
    }
    let currency = a.rules.currency.clone();
    let Some(mood) = &mut a.mood else { return };
    fields(ui, "mood", |ui| {
        number(ui, "Starts at", &mut mood.start, limits::PERCENT, "");
        let after = "or more, for anyone to move here";
        let from = &mut mood.settlers_from;
        number(ui, "Settlers need", from, limits::PERCENT, after);
    });
    ui.add_space(8.0);
    ui.strong("What changes it each month");
    let mut gone = None;
    for (i, cause) in mood.causes.iter_mut().enumerate() {
        ui.push_id(("cause", i), |ui| {
            ui.horizontal(|ui| {
                drag(ui, &mut cause.change, limits::FAVOUR_CHANGE);
                feeling(ui, &mut cause.when, &currency);
                if ui.button("Remove").clicked() {
                    gone = Some(i);
                }
            });
            fields(ui, "words", |ui| {
                text(ui, "People say", &mut cause.text, limits::DESCRIPTION);
            });
        });
    }
    if let Some(i) = gone {
        mood.causes.remove(i);
    }
    if can(ui, mood.causes.len() < limits::LIST, "Add a cause") {
        mood.causes.push(Cause {
            text: String::new(),
            when: Feeling::Always,
            change: 1,
        });
    }
}

fn feeling(ui: &mut Ui, when: &mut Feeling, currency: &str) {
    let kinds = [
        ("always", Feeling::Always),
        ("while many have no work", Feeling::Idle { above: 20 }),
        ("while there is little money", Feeling::Poor { below: 0 }),
        (
            "while many homes go without",
            Feeling::Wanting { above: 20 },
        ),
        ("when a hazard took a building", Feeling::Struck),
    ];
    choose(ui, "when", when, kinds);
    match when {
        Feeling::Always | Feeling::Struck => {}
        Feeling::Idle { above } => {
            ui.label("more than");
            drag(ui, above, limits::PERCENT);
            ui.label("of 100 workers");
        }
        Feeling::Poor { below } => {
            ui.label("less than");
            drag(ui, below, limits::MONEY_CHANGE);
            ui.label(currency);
        }
        Feeling::Wanting { above } => {
            ui.label("more than");
            drag(ui, above, limits::PERCENT);
            ui.label("of 100 homes about to shrink");
        }
    }
}

pub(super) fn new_ruin(id: String) -> Ruin {
    Ruin {
        id,
        name: "New way to lose".into(),
        text: String::new(),
        when: Peril::Money { below: 0 },
        months: 6,
        scene: None,
    }
}

pub(super) fn ruin(ui: &mut Ui, r: &mut Ruin, a: &Adventure) {
    fields(ui, "ruin", |ui| {
        text(ui, "Name", &mut r.name, limits::NAME);
        long_text(ui, "Told once it is too late", &mut r.text);
        ui.label("The town is lost");
        ui.horizontal(|ui| {
            let kinds = [
                ("with less money than", Peril::Money { below: 0 }),
                ("with fewer people than", Peril::People { below: 10 }),
                ("with a mood below", Peril::Mood { below: 10 }),
            ];
            choose(ui, "when", &mut r.when, kinds);
            match &mut r.when {
                Peril::Money { below } => {
                    drag(ui, below, limits::MONEY_CHANGE);
                    ui.label(&a.rules.currency);
                }
                Peril::People { below } => {
                    drag(ui, below, limits::COUNT);
                    ui.weak("once it has had as many");
                }
                Peril::Mood { below } => {
                    drag(ui, below, limits::PERCENT);
                }
            }
        });
        ui.end_row();
        let after = "months of that, or 0 for at once";
        number(ui, "After", &mut r.months, limits::RUIN_MONTHS, after);
        pick_optional(ui, "Told by", &mut r.scene, &a.scenes, "no scene");
    });
    ui.add_space(8.0);
    ui.weak("The player is warned, and told how many days are left.");
}

pub(super) fn difficulty(ui: &mut Ui, d: &mut Difficulty) {
    fields(ui, "difficulty", |ui| {
        text(ui, "Name", &mut d.name, limits::NAME);
        long_text(ui, "Description", &mut d.text);
        for (name, percent, of) in [
            ("Money", &mut d.money, "% of what the town begins with"),
            ("Prices", &mut d.prices, "% of what building costs"),
            ("Wages", &mut d.wages, "% of the wages"),
            ("Tax", &mut d.tax, "% of what homes pay"),
            ("Needs", &mut d.needs, "% of the goods that people use"),
            (
                "Harm",
                &mut d.harm,
                "% of what events take, hazards risk and bad moods cost",
            ),
            ("Enemies", &mut d.foes, "% of the soldiers they have"),
            ("Time", &mut d.time, "% of the months there are for goals"),
        ] {
            number(ui, name, percent, limits::LEVEL, of);
        }
    });
    ui.add_space(8.0);
    ui.weak(
        "The player chooses one of these as a town begins. 100% is what the rest of the \
         adventure says. Without any, nothing is asked.",
    );
}
