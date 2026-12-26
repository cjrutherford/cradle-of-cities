//! What is beyond building: the gods and heroes, and the map of the world.

use bevy::prelude::*;
use content::{Adventure, Named};
use sim::town::Town;
use sim::world::Errand;

use super::{GOLD, IN_USE, Kit, Needs, QUIET, RIM, TEXT, button, column, strip, words};
use crate::play::{Action, Page, Who};

const SEA: Color = Color::srgb(0.16, 0.27, 0.33);

/// Some cities only fight.
fn trades(city: &content::City) -> bool {
    !city.buys.is_empty() || !city.sells.is_empty()
}

/// Everything the player can ask of someone, with what the button says.
fn errands(adventure: &Adventure) -> Vec<(Who, Errand, String)> {
    let money = &adventure.rules.currency;
    let good = |id: &String| {
        let good = content::find(&adventure.goods, id);
        good.map_or("", |g| adventure.goods[g].name.as_str())
    };
    let mut all = Vec::new();
    for (god, g) in adventure.gods.iter().enumerate() {
        if let Some(o) = &g.offering {
            let text = format!(
                "Offer {} {}: {:+} favour",
                o.amount,
                good(&o.good),
                o.favour
            );
            all.push((Who::God(god), Errand::Offer { god }, text));
        }
        for (prayer, p) in g.prayers.iter().enumerate() {
            let text = format!("{}: {:+} favour", p.name, -p.favour);
            all.push((Who::God(god), Errand::Pray { god, prayer }, text));
        }
    }
    for (hero, h) in adventure.heroes.iter().enumerate() {
        let text = format!("Call {}", h.name);
        all.push((Who::Hero(hero), Errand::Summon { hero }, text));
    }
    for (city, c) in adventure.cities.iter().enumerate() {
        let what = match c.founding {
            Some(_) => "Found it",
            None => "Open the trade route",
        };
        if c.founding.is_some() || trades(c) {
            let text = format!("{what}: {} {money}", c.cost);
            all.push((Who::City(city), Errand::Join { city }, text));
        }
        for (sells, deals) in [(false, &c.buys), (true, &c.sells)] {
            // The town never says no to what is free.
            for (deal, d) in deals.iter().enumerate().filter(|(_, d)| d.price > 0) {
                let does = if sells { "Buy" } else { "Sell" };
                let text = format!("{does} {}: {} {money} for 10", good(&d.good), d.price);
                let errand = Errand::Deal {
                    city,
                    sells,
                    deal,
                    on: true,
                };
                all.push((Who::City(city), errand, text));
            }
        }
        if c.army.is_some() {
            for (share, text) in [(100, "March with everyone"), (50, "March with half")] {
                let errand = Errand::March { city, share };
                all.push((Who::City(city), errand, text.into()));
            }
        }
        if let Some(o) = &c.gift {
            let text = format!(
                "Send {} {}: {:+} standing",
                o.amount,
                good(&o.good),
                o.favour
            );
            all.push((Who::City(city), Errand::Gift { city }, text));
        }
    }
    all
}

/// Whether it makes sense now, even if something is still missing for it.
pub fn is_offered(town: &Town, errand: Errand) -> bool {
    match errand {
        Errand::Offer { .. } | Errand::Pray { .. } => true,
        Errand::Summon { hero } => !town.has_hero(hero),
        Errand::Join { city } => !town.has_joined(city),
        Errand::March { city, .. } => {
            !town.rules_city(city) && town.marches().iter().all(|m| m.city != city)
        }
        // These have buttons elsewhere.
        Errand::Muster { .. } | Errand::Post { .. } | Errand::Tribute { .. } => false,
        Errand::Gift { city } | Errand::Deal { city, .. } => town.has_joined(city),
    }
}

/// The buttons under what is said about someone.
pub fn asks(under: &mut ChildSpawnerCommands, kit: &Kit, adventure: &Adventure) {
    under.spawn((Needs::Asks, column(4.0))).with_children(|c| {
        for (who, errand, text) in errands(adventure) {
            let button = kit.choice(&text, Action::Errand(errand));
            c.spawn((Needs::Errand(who, errand), button));
        }
    });
}

pub fn pages(bottom: &mut ChildSpawnerCommands, kit: &Kit, adventure: &Adventure) {
    if Page::Gods.is_in(adventure) {
        fn names<T: Named>(list: &[T]) -> Vec<String> {
            list.iter().map(|t| t.name().to_string()).collect()
        }
        type Pick = fn(usize) -> Who;
        let lists: [(&str, Vec<String>, Pick); 3] = [
            ("Gods", names(&adventure.gods), Who::God),
            ("Heroes", names(&adventure.heroes), Who::Hero),
            ("Monsters", names(&adventure.monsters), Who::Monster),
        ];
        bottom
            .spawn((Needs::Page(Page::Gods), column(6.0)))
            .with_children(|c| {
                for (title, names, who) in lists {
                    if names.is_empty() {
                        continue;
                    }
                    c.spawn(kit.text(title, 12.0, QUIET));
                    strip(c, (), JustifyContent::FlexStart, |r| {
                        for (i, name) in names.iter().enumerate() {
                            r.spawn(kit.words(name, Action::About(who(i))));
                        }
                    });
                }
            });
    }
    bottom
        .spawn((Needs::Page(Page::Books), column(0.0)))
        .with_child(super::rows::list(super::rows::Rows::Books));
    if Page::Work.is_in(adventure) {
        super::work::page(bottom, kit, adventure);
    }
    if Page::Army.is_in(adventure) {
        super::army::page(bottom, kit, adventure);
    }
    if Page::World.is_in(adventure) {
        bottom
            .spawn((Needs::Page(Page::World), column(6.0)))
            .with_children(|c| {
                c.spawn((
                    Node {
                        height: px(190),
                        // Keeps the names of cities at the edge inside.
                        padding: UiRect::axes(px(46), px(26)),
                        border: UiRect::all(px(1)),
                        border_radius: BorderRadius::all(px(7)),
                        ..default()
                    },
                    BackgroundColor(SEA),
                    BorderColor::all(RIM),
                ))
                .with_children(|sea| {
                    let inside = Node {
                        flex_grow: 1.0,
                        ..default()
                    };
                    sea.spawn(inside)
                        .with_children(|sea| cities(sea, kit, adventure));
                });
            });
    }
}

/// Each a dot with its name under it, where the adventure puts it.
fn cities(sea: &mut ChildSpawnerCommands, kit: &Kit, adventure: &Adventure) {
    const WIDE: f32 = 92.0;
    const HIGH: f32 = 46.0;
    for (i, city) in adventure.cities.iter().enumerate() {
        for j in 1..10 {
            let t = j as f32 / 10.;
            sea.spawn((
                Dot(i),
                Node {
                    position_type: PositionType::Absolute,
                    left: percent(50. + (city.x as f32 - 50.) * t),
                    top: percent(50. + (city.y as f32 - 50.) * t),
                    width: px(4.),
                    height: px(4.),
                    border_radius: BorderRadius::all(px(2.)),
                    ..default()
                },
                BackgroundColor(QUIET),
            ));
        }
    }
    sea.spawn((
        Node {
            position_type: PositionType::Absolute,
            left: percent(50.),
            top: percent(50.),
            margin: UiRect::new(px(-17.), auto(), px(-10.), auto()),
            ..default()
        },
        BackgroundColor(SEA),
    ))
    .with_child(kit.bold("Home", 12., GOLD));
    for (i, city) in adventure.cities.iter().enumerate() {
        let at = Node {
            position_type: PositionType::Absolute,
            left: percent(city.x as f32),
            top: percent(city.y as f32),
            width: px(WIDE),
            height: px(HIGH),
            margin: UiRect::new(px(-WIDE / 2.0), auto(), px(-HIGH / 2.0), auto()),
            ..default()
        };
        sea.spawn(at).with_children(|c| {
            let mut spot = c.spawn(button(
                Action::About(Who::City(i)),
                UiRect::all(px(2)),
                WIDE,
            ));
            spot.insert(BackgroundColor(Color::NONE));
            spot.with_children(|c| {
                c.spawn((
                    Dot(i),
                    Node {
                        width: px(12),
                        height: px(12),
                        border: UiRect::all(px(2)),
                        border_radius: BorderRadius::all(px(6)),
                        ..default()
                    },
                    BackgroundColor(QUIET),
                    BorderColor::all(TEXT),
                ));
                c.spawn(kit.bold(&city.name, 12.0, TEXT));
            });
        });
    }
}

/// A city on the map: bright once the town deals with it, green once it rules it.
#[derive(Component)]
pub struct Dot(usize);

pub fn show_dots(world: Res<crate::World>, mut dots: Query<(&Dot, &mut BackgroundColor)>) {
    let crate::World::Game(town) = &*world else {
        return;
    };
    for (dot, mut colour) in &mut dots {
        let new = match (town.rules_city(dot.0), town.has_joined(dot.0)) {
            (true, _) => super::DONE,
            (false, true) => GOLD,
            (false, false) => QUIET,
        };
        colour.set_if_neq(BackgroundColor(new));
    }
}

/// What a button for this is coloured.
pub fn colour(town: &Town, errand: Errand) -> Color {
    let on = match errand {
        Errand::Deal {
            city, sells, deal, ..
        } => town.deals_in(city, sells, deal),
        _ => town.check(&sim::town::Command::Errand(errand)).is_ok(),
    };
    if on { IN_USE } else { super::BUTTON }
}

/// How things stand with someone.
pub fn about(town: &Town, who: Who) -> words::Said {
    let adventure = &town.rules().adventure;
    let mut lines = Vec::new();
    let building = |id: &String| content::find(&adventure.buildings, id);
    let works = |id: &String, does: &str, lines: &mut Vec<String>| {
        if let Some(kind) = building(id)
            && !town.has_working(kind)
        {
            let name = &adventure.buildings[kind].name;
            lines.push(format!("{does} {}.", name.to_lowercase()));
        }
    };
    let needs = |goals: &[content::Goal], lines: &mut Vec<String>| {
        let all = words::goal_lines(town, goals);
        lines.extend(all.into_iter().map(|(text, done)| {
            let mark = if done >= 1.0 { "Done" } else { "Needs" };
            format!("{mark}: {text}")
        }));
    };
    let title = match who {
        Who::God(i) => {
            let god = &adventure.gods[i];
            lines.push(god.text.clone());
            let mut favour = format!("Favour: {} of 100", town.favour(i));
            let working = building(&god.sanctuary).is_some_and(|k| town.has_working(k));
            let change = god.monthly + if working { god.worship } else { 0 };
            favour += &format!(", {change:+} a month");
            lines.push(favour);
            let missing = "Offerings and prayers need a working";
            works(&god.sanctuary, missing, &mut lines);
            &god.name
        }
        Who::Hero(i) => {
            let hero = &adventure.heroes[i];
            lines.push(hero.text.clone());
            let foes = adventure.monsters.iter();
            let foes = foes.filter(|m| m.heroes.contains(&hero.id));
            let foes: Vec<_> = foes.map(|m| m.name.as_str()).collect();
            if !foes.is_empty() {
                lines.push(format!("Can beat: {}", foes.join(", ")));
            }
            if town.has_hero(i) {
                lines.push("In the town.".into());
            } else {
                works(&hero.hall, "To come, needs a working", &mut lines);
                needs(&hero.needs, &mut lines);
            }
            &hero.name
        }
        Who::Monster(i) => {
            let monster = &adventure.monsters[i];
            lines.push(monster.text.clone());
            lines.push(words::beaten_by(adventure, i));
            let here = town.monsters().any(|m| m == i);
            lines.push(if here { "In the town now!" } else { "" }.into());
            if town.beaten(i) > 0 {
                lines.push(format!("Beaten so far: {}", town.beaten(i)));
            }
            &monster.name
        }
        Who::City(i) => {
            let city = &adventure.cities[i];
            lines.push(city.text.clone());
            let (standing, least) = (town.standing(i), city.trades_from);
            lines.push(match standing < least && trades(city) {
                true => format!("Likes the town: {standing} of 100. It trades from {least}."),
                false => format!("Likes the town: {standing} of 100"),
            });
            let good = |id: &String| {
                let good = content::find(&adventure.goods, id);
                good.map_or("", |g| adventure.goods[g].name.as_str())
            };
            for (does, sells, deals) in [
                ("You can sell", false, &city.buys),
                ("You can buy", true, &city.sells),
            ] {
                let all: Vec<_> = deals
                    .iter()
                    .enumerate()
                    .map(|(deal, d)| match d.price {
                        0 => format!("{} {} free", d.amount, good(&d.good)),
                        _ if town.deals_in(i, sells, deal) => {
                            format!("up to {} {} (agreed)", d.amount, good(&d.good))
                        }
                        _ => format!("up to {} {}", d.amount, good(&d.good)),
                    })
                    .collect();
                if !all.is_empty() {
                    lines.push(format!("{does} on each visit: {}", all.join(", ")));
                }
            }
            if let Some(days) = town.days_to_visit(i) {
                lines.push(format!("Next visit in {days} days"));
                lines.extend(super::army::city(town, i));
                if !town.kinds_that_trade().any(|k| town.has_working(k)) {
                    let mut posts = town.kinds_that_trade();
                    let post = posts.next().map(|k| adventure.buildings[k].name.as_str());
                    let post = post.unwrap_or("trading post").to_lowercase();
                    lines.push(format!("Staff a {post} to receive traders."));
                }
            } else if city.army.is_some() {
                lines.extend(super::army::city(town, i));
            } else if let Some(founding) = &city.founding {
                for amount in &founding.goods {
                    let name = good(&amount.good);
                    lines.push(format!("Settlers take {} {name}", amount.amount));
                }
                needs(&founding.needs, &mut lines);
            }
            &city.name
        }
    };
    lines.retain(|l| !l.is_empty());
    words::Said::new(title.clone(), lines.join("\n"))
}
