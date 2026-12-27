//! The forms for gods, heroes, monsters, other cities and building sites.

use bevy_egui::egui::{self, Ui};
use content::limits::{self, Range};
use content::{
    Adventure, Amount, Building, City, Deal, Founding, God, Good, Hero, Monster, Named, Offering,
    Prayer, Site,
};

use super::{
    Known, can, check, drag, effects, fields, first_id, goal_rows, long_text, number, part, pick,
    pick_many, pick_row, text,
};

/// Rows of an amount and a good, and a button for one more.
pub(super) fn amounts(
    ui: &mut Ui,
    name: &str,
    amounts: &mut Vec<Amount>,
    goods: &[Good],
    most: usize,
) {
    let mut gone = None;
    for (i, used) in amounts.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            drag(ui, &mut used.amount, limits::AMOUNT);
            pick(ui, (name, i), &mut used.good, goods);
            if ui.button("Remove").clicked() {
                gone = Some(i);
            }
        });
    }
    if let Some(i) = gone {
        amounts.remove(i);
    }
    if can(ui, amounts.len() < most, name) {
        let unused = |g: &&Good| amounts.iter().all(|u| u.good != g.id);
        let good = goods.iter().find(unused).or(goods.first());
        amounts.push(Amount {
            good: good.map_or_else(String::new, |g| g.id.clone()),
            amount: 20,
        });
    }
}

pub(super) fn site(ui: &mut Ui, b: &mut Building, a: &Adventure) {
    let new = || Site {
        crew: 0,
        days: 0,
        goods: vec![Amount {
            good: first_id(&a.goods),
            amount: 100,
        }],
        walker: first_id(&a.walkers),
        load: 20,
    };
    part(
        ui,
        "Goods are needed to build it",
        &mut b.site,
        new,
        |ui, s| {
            fields(ui, "site", |ui| {
                ui.label("Built of");
                let most = limits::MATERIALS;
                ui.vertical(|ui| amounts(ui, "Add material", &mut s.goods, &a.goods, most));
                ui.end_row();
                pick_row(ui, "Brought by", &mut s.walker, &a.walkers);
                number(
                    ui,
                    "Construction",
                    &mut s.days,
                    limits::REST_DAYS,
                    "days (0 for deliveries only)",
                );
                number(ui, "Crew", &mut s.crew, limits::CREW, "temporary jobs");
                number(ui, "Carries", &mut s.load, limits::AMOUNT, "at once");
            });
            ui.weak("They are brought from the stores. It does nothing until all are there.");
        },
    );
    fields(ui, "shore", |ui| {
        super::pick_optional(ui, "Must touch", &mut b.beside, &a.terrain, "anywhere")
    });
    ui.checkbox(&mut b.trades, "Traders from other cities come here");
    if b.trades {
        ui.weak("They buy and sell only the goods that it stores.");
    }
}

fn offering(ui: &mut Ui, title: &str, value: &mut Option<Offering>, a: &Adventure) {
    let new = || Offering {
        good: first_id(&a.goods),
        amount: 50,
        favour: 10,
    };
    part(ui, title, value, new, |ui, o| {
        fields(ui, "offering", |ui| {
            pick_row(ui, "Good", &mut o.good, &a.goods);
            number(
                ui,
                "Takes",
                &mut o.amount,
                limits::AMOUNT,
                "from the stores",
            );
            number(ui, "Earns", &mut o.favour, limits::PERCENT, "favour");
        });
    });
}

pub(super) fn new_god(a: &Adventure, id: String) -> God {
    God {
        id,
        name: "New god".into(),
        text: String::new(),
        favour: 50,
        monthly: -2,
        sanctuary: first_id(&a.buildings),
        worship: 3,
        offering: None,
        prayers: Vec::new(),
    }
}

pub(super) fn god(ui: &mut Ui, g: &mut God, a: &Adventure) {
    fields(ui, "god", |ui| {
        text(ui, "Name", &mut g.name, limits::NAME);
        long_text(ui, "Description", &mut g.text);
        number(
            ui,
            "Favour",
            &mut g.favour,
            limits::PERCENT,
            "out of 100, at the start",
        );
        let change = limits::FAVOUR_CHANGE;
        number(
            ui,
            "Changes by",
            &mut g.monthly,
            change.clone(),
            "each month",
        );
        pick_row(ui, "Sanctuary", &mut g.sanctuary, &a.buildings);
        number(
            ui,
            "Worship adds",
            &mut g.worship,
            change,
            "each month that the sanctuary works",
        );
    });
    ui.add_space(8.0);
    offering(ui, "It takes offerings", &mut g.offering, a);
    ui.add_space(8.0);
    ui.strong("Prayers");
    ui.weak("What the player can ask of it, for favour, while the sanctuary works.");
    let mut gone = None;
    for (i, p) in g.prayers.iter_mut().enumerate() {
        ui.push_id(("prayer", i), |ui| {
            ui.separator();
            fields(ui, "prayer", |ui| {
                text(ui, "Asks for", &mut p.name, limits::NAME);
                long_text(ui, "What it says", &mut p.text);
                number(ui, "Takes", &mut p.favour, limits::PERCENT, "favour");
            });
            effects(ui, &mut p.effects, a);
            if ui.button("Remove prayer").clicked() {
                gone = Some(i);
            }
        });
    }
    if let Some(i) = gone {
        g.prayers.remove(i);
    }
    if can(ui, g.prayers.len() < limits::DEALS, "Add a prayer") {
        g.prayers.push(Prayer {
            name: "New prayer".into(),
            text: String::new(),
            favour: 30,
            effects: Vec::new(),
        });
    }
    ui.add_space(8.0);
    ui.weak("For its anger, make an event that happens \"while a god is displeased\".");
}

pub(super) fn new_hero(a: &Adventure, id: String) -> Hero {
    Hero {
        id,
        name: "New hero".into(),
        text: String::new(),
        walker: first_id(&a.walkers),
        hall: first_id(&a.buildings),
        needs: Vec::new(),
    }
}

pub(super) fn hero(ui: &mut Ui, h: &mut Hero, a: &Adventure) {
    fields(ui, "hero", |ui| {
        text(ui, "Name", &mut h.name, limits::NAME);
        long_text(ui, "Description", &mut h.text);
        pick_row(ui, "Looks like", &mut h.walker, &a.walkers);
        pick_row(ui, "Lives in", &mut h.hall, &a.buildings);
    });
    ui.add_space(8.0);
    ui.strong("What must be true before it comes");
    goal_rows(ui, &mut h.needs, &Known::of(a), "Add a need");
    ui.add_space(8.0);
    ui.weak("Where it lives must be working too. Each monster says which heroes can beat it.");
}

pub(super) fn new_monster(a: &Adventure, id: String) -> Monster {
    Monster {
        id,
        name: "New monster".into(),
        text: String::new(),
        walker: first_id(&a.walkers),
        heroes: Vec::new(),
        days: 10,
        wrecks: Some(3),
    }
}

pub(super) fn monster(ui: &mut Ui, m: &mut Monster, a: &Adventure) {
    fields(ui, "monster", |ui| {
        text(ui, "Name", &mut m.name, limits::NAME);
        long_text(ui, "Description", &mut m.text);
        pick_row(ui, "Looks like", &mut m.walker, &a.walkers);
        pick_many(ui, "Beaten by", &mut m.heroes, &a.heroes);
        number(
            ui,
            "Takes",
            &mut m.days,
            limits::DAYS,
            "days to wreck a building, or to be beaten",
        );
        let mut leaves = m.wrecks.is_some();
        check(
            ui,
            "Leaves",
            &mut leaves,
            "after it has wrecked enough buildings",
        );
        if leaves != m.wrecks.is_some() {
            m.wrecks = leaves.then_some(3);
        }
        if let Some(wrecks) = &mut m.wrecks {
            number(ui, "Enough is", wrecks, limits::COUNT, "buildings");
        }
    });
    ui.add_space(8.0);
    ui.weak("It comes when an event, a chapter or a prayer has the effect \"Monster\". It walks in by the road.");
}

pub(super) fn new_city(a: &Adventure, id: String) -> City {
    City {
        id,
        name: "New city".into(),
        text: String::new(),
        x: 50,
        y: 50,
        standing: 50,
        trades_from: 25,
        cost: 200,
        walker: first_id(&a.walkers),
        months: 2,
        buys: Vec::new(),
        sells: Vec::new(),
        gift: None,
        founding: None,
        army: None,
    }
}

pub(super) fn city(ui: &mut Ui, c: &mut City, a: &Adventure) {
    let percent: Range = limits::PERCENT;
    let currency = &a.rules.currency;
    fields(ui, "city", |ui| {
        text(ui, "Name", &mut c.name, limits::NAME);
        long_text(ui, "Description", &mut c.text);
        number(
            ui,
            "From the left",
            &mut c.x,
            percent.clone(),
            "% of the world map",
        );
        number(
            ui,
            "From the top",
            &mut c.y,
            percent.clone(),
            "% of the world map",
        );
        let after = "out of 100, at the start";
        number(
            ui,
            "Likes the town",
            &mut c.standing,
            percent.clone(),
            after,
        );
        let after = "or more, or it stays away";
        number(ui, "Trades from", &mut c.trades_from, percent, after);
        let after = match c.founding {
            Some(_) => format!("{currency} to found it"),
            None => format!("{currency} to open the route"),
        };
        number(ui, "Cost", &mut c.cost, limits::MONEY, &after);
        pick_row(ui, "Trader", &mut c.walker, &a.walkers);
        number(ui, "Comes every", &mut c.months, limits::MONTHS, "months");
    });
    world(ui, c, a);
    ui.add_space(8.0);
    ui.strong("It buys");
    ui.push_id("buys", |ui| deals(ui, &mut c.buys, a));
    ui.add_space(8.0);
    ui.strong("It sells");
    ui.push_id("sells", |ui| deals(ui, &mut c.sells, a));
    ui.weak("What it sells for 0 is a tribute: it is brought without asking.");
    ui.add_space(8.0);
    offering(ui, "It takes gifts", &mut c.gift, a);
    let new = || Founding {
        needs: Vec::new(),
        goods: Vec::new(),
    };
    let title = "It is a colony, and the town must found it";
    part(ui, title, &mut c.founding, new, |ui, f| {
        ui.strong("What the settlers take with them");
        amounts(ui, "Add a good", &mut f.goods, &a.goods, limits::DEALS);
        ui.strong("What must be true before they leave");
        goal_rows(ui, &mut f.needs, &Known::of(a), "Add a need");
    });
    super::war::army(ui, c, a);
}

fn deals(ui: &mut Ui, deals: &mut Vec<Deal>, a: &Adventure) {
    let mut gone = None;
    for (i, d) in deals.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.label("up to");
            drag(ui, &mut d.amount, limits::AMOUNT);
            pick(ui, ("deal", i), &mut d.good, &a.goods);
            ui.label("a visit, at");
            drag(ui, &mut d.price, limits::PRICE);
            ui.label(format!("{} for 10", a.rules.currency));
            if ui.button("Remove").clicked() {
                gone = Some(i);
            }
        });
    }
    if let Some(i) = gone {
        deals.remove(i);
    }
    if can(ui, deals.len() < limits::DEALS, "Add a deal") {
        let unused = |g: &&Good| deals.iter().all(|d| d.good != g.id);
        let good = a.goods.iter().find(unused).or(a.goods.first());
        deals.push(Deal {
            good: good.map_or_else(String::new, |g| g.id.clone()),
            amount: 50,
            price: 20,
        });
    }
}

/// The map of the world. Clicking or dragging on it moves this city.
fn world(ui: &mut Ui, c: &mut City, a: &Adventure) {
    ui.weak("Click on the map to move it.");
    let (area, response) =
        ui.allocate_exact_size(egui::vec2(480.0, 270.0), egui::Sense::click_and_drag());
    if let Some(at) = response.interact_pointer_pos()
        && (response.clicked() || response.dragged())
    {
        let part = (at - area.min) / area.size() * 100.0;
        c.x = (part.x.round() as i32).clamp(0, 100);
        c.y = (part.y.round() as i32).clamp(0, 100);
    }
    let paint = ui.painter_at(area);
    paint.rect_filled(area, 4.0, egui::Color32::from_rgb(52, 84, 104));
    let mark = |x: i32, y: i32, name: &str, colour| {
        let at = area.min + area.size() * egui::vec2(x as f32, y as f32) / 100.0;
        paint.circle_filled(at, 5.0, colour);
        let (align, shift) = match x > 70 {
            true => (egui::Align2::RIGHT_CENTER, -9.0),
            false => (egui::Align2::LEFT_CENTER, 9.0),
        };
        let font = egui::FontId::proportional(13.0);
        paint.text(at + egui::vec2(shift, 0.0), align, name, font, colour);
    };
    for other in a.cities.iter().filter(|o| o.id != c.id) {
        mark(
            other.x,
            other.y,
            other.name(),
            egui::Color32::from_gray(190),
        );
    }
    mark(c.x, c.y, &c.name, egui::Color32::from_rgb(255, 214, 120));
}
