//! Towns for the maps that come with the game, built the way a player would: in order, each
//! part once there is money for it. `--demo TICKS` shows it, and a test wins
//! with it.

use content::TICKS_PER_DAY;
use sim::town::{Command, Tile, Town};
use sim::world::Errand;

use crate::field::Lead;
use crate::place::Beside;
use crate::play::{Action, Page, Play, Tool, Who};
use crate::story::Stage;
use crate::ui::panel::Tab;
use crate::workshop::Stall;

fn line(a: Tile, b: Tile) -> Command {
    let steps = (b.0 - a.0).abs().max((b.1 - a.1).abs());
    let step = ((b.0 - a.0).signum(), (b.1 - a.1).signum());
    Command::Road(
        (0..=steps)
            .map(|i| (a.0 + step.0 * i, a.1 + step.1 * i))
            .collect(),
    )
}

/// Sixteen homes share a single patrol loop. The west gate admits carts,
/// buyers and settlers while keeping service walkers on the circuit.
fn quarter(town: &Town) -> Vec<Command> {
    let build = |id, x, y| {
        Command::Build(
            content::find(&town.rules().adventure.buildings, id).unwrap(),
            (x, y),
        )
    };
    let extra = if content::find(&town.rules().adventure.buildings, "basin").is_some() {
        "basin"
    } else {
        "wheat-farm"
    };
    let mut orders = vec![
        line((15, 32), (35, 32)),
        line((35, 32), (35, 26)),
        line((35, 26), (16, 26)),
        line((16, 26), (16, 32)),
        Command::Roadblock((15, 32)),
        line((7, 31), (7, 18)),
    ];
    for x in (17..33).step_by(2) {
        orders.push(build("house", x, 33));
        orders.push(build("house", x, 24));
    }
    orders.extend([
        build("wheat-farm", 4, 22),
        build("wheat-farm", 8, 22),
        build("granary", 8, 28),
        build("market", 14, 28),
        build("fountain", 17, 27),
        build("tax-office", 18, 27),
        build("watch-post", 17, 31),
        build("architects-office", 18, 30),
        build("infirmary", 20, 30),
        build(extra, 4, 19),
        build(extra, 8, 19),
        build("market", 14, 30),
        build("storehouse", 9, 33),
        line((8, 33), (8, 43)),
        build("sheep-pasture", 5, 33),
        build("sheep-pasture", 5, 36),
        build("olive-grove", 5, 39),
        build("olive-grove", 9, 39),
        build("olive-press", 9, 36),
        build("olive-press", 9, 42),
        build("watch-post", 8, 44),
        build("architects-office", 6, 42),
        build("theatre", 22, 27),
        build("gymnasium", 26, 27),
        build("academy", 29, 27),
        build("stadium", 36, 27),
        build("wheat-farm", 4, 25),
        build("watch-post", 6, 31),
        build("architects-office", 5, 29),
    ]);
    let name = town.rules().adventure.name.as_str();
    let expanded = matches!(
        name,
        "The Measure of the Nile"
            | "The Willow Canal"
            | "The First Furrow"
            | "The Long Table"
            | "The Six Steps"
            | "A Thousand Lamps"
            | "The River Fair"
            | "The Honest Measure"
            | "The Vermilion Pass"
            | "The Reed Ledger"
    );
    if expanded && extra == "basin" {
        orders.push(build("basin", 8, 25));
    }
    let district = orders.clone();
    if matches!(
        name,
        "A Thousand Lamps" | "The River Fair" | "The Honest Measure"
    ) {
        orders.extend([
            line((12, 33), (12, 44)),
            build("olive-grove", 13, 39),
            build("olive-press", 13, 36),
            build("olive-grove", 13, 42),
            build("olive-press", 13, 34),
        ]);
    }
    let stone = matches!(
        name,
        "The Six Steps"
            | "A Thousand Lamps"
            | "The River Fair"
            | "The Honest Measure"
            | "The Vermilion Pass"
            | "The Reed Ledger"
    );
    if town.size() >= 128 && expanded {
        orders.extend([line((3, 33), (3, 55)), line((4, 55), (28, 55))]);
        if stone {
            orders.push(build("quarry", 4, 45));
        }
        // The same service circuit fits each new district.
        let add = |orders: &mut Vec<Command>, dx: i32, dy: i32| {
            for mut cmd in district.clone() {
                match &mut cmd {
                    Command::Build(_, (x, y)) | Command::Roadblock((x, y)) => {
                        *x += dx;
                        *y += dy;
                    }
                    Command::Road(ts) => ts.iter_mut().for_each(|(x, y)| {
                        *x += dx;
                        *y += dy;
                    }),
                    _ => {}
                }
                orders.push(cmd);
            }
        };
        orders.extend([
            line((28, 55), (63, 55)),
            line((63, 55), (63, 32)),
            line((63, 32), (75, 32)),
        ]);
        if stone {
            orders.extend([
                build("quarry", 64, 45),
                build("storehouse", 64, 49),
                build("obelisk", 9, 53),
            ]);
            if matches!(
                name,
                "A Thousand Lamps" | "The River Fair" | "The Honest Measure"
            ) {
                orders.push(build("obelisk", 12, 53));
            }
        }
        add(&mut orders, 60, 0);
        orders.extend([line((3, 55), (3, 84)), line((4, 84), (15, 84))]);
        add(&mut orders, 0, 52);
        if stone {
            orders.push(
                if matches!(
                    name,
                    "The Six Steps" | "The Vermilion Pass" | "The Reed Ledger"
                ) {
                    build("pyramid", 16, 50)
                } else {
                    build("shrine", 23, 51)
                },
            );
        }
    }
    if town.size() >= 128
        && matches!(
            name,
            "The Measure of the Nile" | "The Willow Canal" | "The First Furrow" | "The Long Table"
        )
    {
        // Build both neighbourhoods before opening the cultural buildings.
        let late = ["gymnasium", "academy", "stadium"]
            .map(|id| content::find(&town.rules().adventure.buildings, id).unwrap());
        let south = line((3, 55), (3, 84));
        let third = orders.iter().position(|o| *o == south).unwrap();
        orders[..third].sort_by_key(|cmd| matches!(cmd,Command::Build(k,_) if late.contains(k)));
    }
    orders
}

/// Three patrol districts along the coast. Food comes entirely from the wharves.
fn salt(town: &Town) -> Vec<Command> {
    let a = &town.rules().adventure;
    let id = |s| content::find(&a.buildings, s).unwrap();
    let build = |s, x, y| Command::Build(id(s), (x, y));
    let district = |dy| {
        let mut v = Vec::new();
        if dy != 0 {
            v.extend([
                line((12, 32 + dy - 28), (12, 32 + dy)),
                line((7, 32 + dy), (15, 32 + dy)),
            ]);
        }
        for mut cmd in quarter(town) {
            if cmd == build("architects-office", 5, 29) {
                cmd = build("architects-office", 4, 30);
            }
            match &mut cmd {
                Command::Build(k, (_, y)) if *k == id("wheat-farm") => {
                    if *y == 22
                        && v.iter()
                            .all(|c| !matches!(c, Command::Build(k,_) if *k==id("fish-wharf")))
                    {
                        for row in [18, 21, 24] {
                            v.push(build("fish-wharf", 4, row + dy));
                        }
                    }
                    continue;
                }
                Command::Build(_, (_, y)) | Command::Roadblock((_, y)) => *y += dy,
                Command::Road(ts) => {
                    for (_, y) in ts {
                        *y += dy
                    }
                }
                _ => {}
            }
            v.push(cmd);
        }
        v
    };
    let mut v = district(0);
    if town.colony().is_some() {
        return v;
    }
    let join = |city| Command::Errand(Errand::Join { city });
    let sell = |city| {
        Command::Errand(Errand::Deal {
            city,
            sells: false,
            deal: 0,
            on: true,
        })
    };
    v.extend([
        build("harbour", 4, 27),
        join(0),
        join(1),
        line((7, 18), (7, 11)),
        build("saltworks", 4, 14),
        build("architects-office", 8, 12),
        build("watch-post", 8, 11),
        Command::Roadblock((7, 31)),
        sell(0),
    ]);
    v.extend(district(28));
    v.extend([build("curing-shed", 8, 17), sell(1), join(2), sell(2)]);
    v.extend(district(56));
    if let Some(city) = content::find(&a.cities, "ione") {
        v.push(join(city));
    }
    v
}

pub(super) fn orders(town: &Town) -> Vec<Command> {
    if matches!(
        town.rules().adventure.name.as_str(),
        "The Salt Kings" | "The Sunken Kingdom"
    ) {
        return salt(town);
    }
    if matches!(
        town.rules().adventure.name.as_str(),
        "First City: at your leisure"
            | "The Long Table"
            | "The Measure of the Nile"
            | "The Willow Canal"
            | "The First Furrow"
            | "The Six Steps"
            | "A Thousand Lamps"
            | "The River Fair"
            | "The Honest Measure"
            | "The Vermilion Pass"
            | "The Reed Ledger"
    ) {
        return quarter(town);
    }
    if town.rules().adventure.name == "The Terraces" {
        return terraces(town);
    }
    if matches!(
        town.rules().adventure.name.as_str(),
        "The Vine Road" | "The Last Seat"
    ) {
        return vine_road(town);
    }
    if matches!(
        town.rules().adventure.name.as_str(),
        "The Lion of the Hills" | "The Oracle’s Warning" | "The Labours of the Crown"
    ) {
        return lion(town);
    }
    if matches!(
        town.rules().adventure.name.as_str(),
        "The Black Sails" | "The Broken League" | "Children of the Forge"
    ) {
        return sails(town);
    }
    let kinds = &town.rules().adventure.buildings;
    let lean = town.rules().adventure.name == "First City: lean years";
    let build = |id: &str, at: Tile| {
        Command::Build(content::find(kinds, id).expect("a starter building"), at)
    };
    let homes = |y: i32, from: i32, count: i32| {
        (0..count)
            .map(move |i| (from + i * 2, y))
            .map(|at| build("house", at))
    };
    let mut all = vec![line((15, 32), (36, 32)), line((7, 31), (7, 21))];
    all.extend(homes(33, 18, 6));
    all.push(build("wheat-farm", (8, 25)));
    all.push(build("wheat-farm", (4, 25)));
    all.push(build("granary", (8, 28)));
    all.push(build("market", (16, 30)));
    all.push(build("fountain", (18, 31)));
    all.push(build("tax-office", (20, 30)));
    // Only where there is fire to watch for.
    if content::find(kinds, "watch-post").is_some() {
        all.push(build("watch-post", (19, 31)));
    }
    all.push(build("wheat-farm", (8, 22)));
    all.extend(homes(33, 30, 3));
    all.push(build("storehouse", (9, 33)));
    all.push(build("sheep-pasture", (3, 33)));
    if !lean {
        all.push(build("wheat-farm", (4, 22)));
    }
    all.extend(homes(30, 23, 6));
    all.push(line((8, 33), (8, 43)));
    all.push(build("olive-grove", (5, 39)));
    all.push(build("olive-press", (9, 36)));
    all.push(build("theatre", (12, 33)));
    all.push(build("olive-grove", (9, 39)));
    all.push(build("market", (35, 30)));
    // One pasture clothes only some of the homes.
    all.push(build("sheep-pasture", (5, 36)));
    all
}

fn hard(town: &Town) -> bool {
    town.rules().difficulty().is_some_and(|d| d.id == "hard")
}

/// What a chapter brings waits until that chapter has begun.
fn terraces(town: &Town) -> Vec<Command> {
    let kinds = &town.rules().adventure.buildings;
    let build = |id: &str, x: i32, y: i32| {
        Command::Build(
            content::find(kinds, id).expect("one of its buildings"),
            (x, y),
        )
    };
    let homes =
        |y: i32, from: i32, count: i32| (0..count).map(move |i| build("house", from + i * 2, y));
    // The river road, the way up, and the first terrace.
    let mut all = vec![line((12, 45), (28, 45)), line((26, 44), (26, 38))];
    all.push(line((12, 38), (38, 38)));
    // Those who serve the homes stay among them.
    all.push(Command::Roadblock((26, 42)));
    all.extend(homes(39, 18, 4));
    all.push(build("wheat-farm", 14, 46));
    all.push(build("granary", 24, 46));
    all.push(build("market", 24, 36));
    all.push(build("fountain", 27, 37));
    all.extend(homes(39, 27, 3));
    all.push(build("wheat-farm", 17, 46));
    all.push(build("tax-office", 28, 36));
    // Inspect the first homes before investing in the upper terraces.
    if hard(town) {
        all.push(build("architects-office", 16, 39));
    }
    // The watch post: the Studio named it.
    all.push(build("new-building", 25, 41));
    all.extend(homes(36, 18, 3));
    // Olives on the second.
    all.push(line((26, 37), (26, 31)));
    all.push(line((10, 31), (36, 31)));
    all.push(build("olive-grove", 17, 28));
    all.push(build("olive-press", 24, 29));
    all.push(build("storehouse", 27, 32));
    all.extend(homes(36, 30, 4));
    all.push(build("wheat-farm", 20, 46));
    all.push(build("olive-grove", 14, 28));
    all.extend(homes(39, 33, 3));
    // More bread, and sheep.
    all.push(build("wheat-farm", 11, 46));
    all.push(build("sheep-pasture", 30, 32));
    all.push(line((26, 30), (26, 24)));
    all.push(line((18, 24), (36, 24)));
    all.extend(homes(22, 28, 4));
    all.push(build("fountain", 25, 23));
    all.push(build("market", 23, 22));
    all.push(build("wheat-farm", 8, 46));
    all.extend(homes(25, 28, 4));
    all.push(build("new-building", 25, 26));
    // Five farms do not feed them all and fill the granary too.
    all.push(line((12, 45), (7, 45)));
    all.push(line((7, 46), (7, 52)));
    all.push(build("wheat-farm", 4, 47));
    all.push(build("wheat-farm", 4, 50));
    // The theatre above them all.
    all.push(line((26, 23), (26, 19)));
    all.push(line((27, 19), (31, 19)));
    all.push(build("theatre", 27, 15));
    all
}

/// Working people near the farms, and three estates at the quiet end of the road.
fn vine_road(town: &Town) -> Vec<Command> {
    let kinds = &town.rules().adventure.buildings;
    let build = |id: &str, x: i32, y: i32| {
        Command::Build(
            content::find(kinds, id).expect("one of its buildings"),
            (x, y),
        )
    };
    let homes =
        |x: i32, from: i32, count: i32| (0..count).map(move |i| build("house", x, from + i * 2));
    let mut all = vec![line((32, 15), (32, 34)), line((31, 7), (21, 7))];
    all.extend(homes(33, 18, 6));
    all.push(build("wheat-farm", 25, 8));
    all.push(build("wheat-farm", 25, 4));
    all.push(build("granary", 28, 8));
    all.push(build("market", 30, 16));
    all.push(build("fountain", 31, 18));
    all.push(build("tax-office", 30, 20));
    all.push(build("watch-post", 31, 19));
    all.push(build("wheat-farm", 22, 8));
    if hard(town) {
        all.push(build("architects-office", 30, 12));
    }
    all.extend(homes(33, 30, 2));
    all.extend(homes(30, 22, 5));
    // Sheep, olives and vines, and somewhere to keep what they give.
    all.push(build("storehouse", 33, 9));
    all.push(build("sheep-pasture", 33, 3));
    all.push(line((33, 8), (48, 8)));
    all.push(build("vineyard", 39, 9));
    all.push(build("winery", 36, 9));
    // The first estate.
    all.push(line((32, 35), (32, 50)));
    all.push(build("fountain", 31, 37));
    all.push(build("market", 30, 34));
    all.push(build("estate", 33, 38));
    all.push(build("garden", 33, 41));
    all.push(build("statue", 33, 37));
    all.push(build("tax-office", 30, 32));
    all.push(build("watch-post", 31, 38));
    all.push(build("wheat-farm", 22, 4));
    // One market cannot carry bread to everyone, and more hands are wanted.
    all.push(build("market", 30, 14));
    all.push(build("sheep-pasture", 36, 5));
    all.push(build("statue", 34, 41));
    all.push(build("estate", 33, 42));
    all.push(build("statue", 33, 45));
    all.push(build("garden", 34, 45));
    all.push(build("olive-grove", 39, 5));
    all.push(build("olive-press", 45, 6));
    all.push(build("vineyard", 42, 9));
    all.push(build("winery", 45, 9));
    all.push(build("estate", 33, 46));
    all.push(build("statue", 33, 49));
    all.push(build("garden", 34, 49));
    all.push(build("theatre", 28, 42));
    all.push(line((32, 6), (32, 4)));
    // More people wear more fleece and eat more bread.
    all.push(line((20, 7), (18, 7)));
    all.push(build("wheat-farm", 19, 8));
    all.push(build("sheep-pasture", 29, 3));
    all
}

/// A harbour town that buys marble, and deals with a goddess, a hero and a lion.
fn lion(town: &Town) -> Vec<Command> {
    let adventure = &town.rules().adventure;
    let build = |id: &str, x: i32, y: i32| {
        let kind = content::find(&adventure.buildings, id).expect("one of its buildings");
        Command::Build(kind, (x, y))
    };
    let city = |id: &str| content::find(&adventure.cities, id).expect("one of its cities");
    let deal = |id: &str, sells: bool, deal: usize| {
        let (city, on) = (city(id), true);
        Command::Errand(Errand::Deal {
            city,
            sells,
            deal,
            on,
        })
    };
    let join = |id: &str| Command::Errand(Errand::Join { city: city(id) });
    let offer = || Command::Errand(Errand::Offer { god: 0 });
    let homes =
        |y: i32, from: i32, count: i32| (0..count).map(move |i| build("house", from + i * 2, y));
    let mut all = vec![line((33, 30), (18, 30)), line((36, 29), (36, 15))];
    all.extend(homes(31, 40, 6));
    all.push(build("wheat-farm", 37, 20));
    all.push(build("wheat-farm", 33, 20));
    all.push(build("granary", 37, 26));
    all.push(build("market", 42, 28));
    all.push(build("fountain", 44, 29));
    all.push(build("tax-office", 46, 28));
    all.push(build("watch-post", 45, 29));
    let early_grain = hard(town) && adventure.name == "The Oracle’s Warning";
    let sacred = adventure.name != "The Lion of the Hills";
    if sacred {
        all.extend([
            build("architects-office", 34, 31),
            build("infirmary", 28, 31),
        ]);
        if early_grain {
            all.push(build("wheat-farm", 37, 23));
        }
        all.push(build("watch-post", 39, 31));
    }
    all.push(build("wheat-farm", 37, 17));
    all.extend(homes(28, 48, 3));
    all.push(build("storehouse", 33, 27));
    all.push(build("sheep-pasture", 30, 27));
    all.extend(homes(31, 52, 3));
    all.push(build("trading-post", 24, 31));
    all.push(build("sheep-pasture", 27, 27));
    all.push(join("paros"));
    all.push(deal("paros", false, 0));
    all.push(deal("paros", true, 0));
    all.push(build("wheat-farm", 33, 17));
    all.extend(homes(28, 54, 2));
    // Olives, on the stony ground above the meadow.
    all.push(line((36, 14), (36, 6)));
    all.push(build("olive-grove", 37, 8));
    all.push(build("olive-press", 37, 13));
    if sacred {
        all.extend([
            build("architects-office", 34, 15),
            build("watch-post", 37, 15),
            build("trading-post", 33, 12),
            build("olive-grove", 33, 8),
            build("olive-press", 37, 11),
        ]);
    }
    all.push(build("temple", 30, 31));
    all.push(offer());
    all.push(offer());
    all.push(offer());
    all.push(build("heros-hall", 36, 31));
    if !sacred {
        all.push(build("olive-grove", 33, 8));
    }
    all.extend(homes(31, 58, 2));
    all.push(Command::Errand(Errand::Summon { hero: 0 }));
    all.push(build("market", 58, 28));
    if !early_grain {
        all.push(build("wheat-farm", 37, 23));
    }
    // Corinth has to hear good things first.
    let gift = || {
        Command::Errand(Errand::Gift {
            city: city("corinth"),
        })
    };
    all.extend([gift(), gift()]);
    all.push(join("corinth"));
    all.push(deal("corinth", false, 0));
    all.push(join("kyrene"));
    all.push(offer());
    all.push(offer());
    // The original harbour is on the east side of the expanded valley.
    let offset = town.size() - 64;
    for command in &mut all {
        match command {
            Command::Build(_, (x, _)) => *x += offset,
            Command::Road(tiles) => tiles.iter_mut().for_each(|(x, _)| *x += offset),
            _ => {}
        }
    }
    all
}

/// A town that is raided, walls itself in, arms its old families and then goes
/// where the raiders come from.
fn sails(town: &Town) -> Vec<Command> {
    let adventure = &town.rules().adventure;
    let kind = |id: &str| content::find(&adventure.buildings, id).expect("one of its buildings");
    let build = |id: &str, x: i32, y: i32| Command::Build(kind(id), (x, y));
    let homes =
        |x: i32, from: i32, count: i32| (0..count).map(move |i| build("house", x, from + i * 2));
    let mut all = vec![line((32, 15), (32, 34)), line((31, 7), (21, 7))];
    all.extend(homes(33, 18, 6));
    all.push(build("wheat-farm", 25, 8));
    all.push(build("wheat-farm", 25, 4));
    all.push(build("granary", 28, 8));
    all.push(build("market", 30, 16));
    all.push(build("fountain", 31, 18));
    all.push(build("tax-office", 30, 20));
    all.push(build("watch-post", 31, 19));
    let expanded = adventure.name != "The Black Sails";
    if expanded {
        all.extend([
            build("architects-office", 30, 12),
            build("infirmary", 33, 15),
        ]);
    }
    all.push(build("wheat-farm", 22, 8));
    all.extend(homes(33, 30, 2));
    all.extend(homes(30, 22, 5));
    all.push(build("storehouse", 33, 9));
    all.push(build("sheep-pasture", 33, 3));
    // Towers by the shore, and a wall with a gate between them.
    all.push(line((32, 35), (32, 48)));
    all.push(build("tower", 31, 46));
    all.push(build("tower", 33, 46));
    let row =
        |from: i32, to: i32| Command::Row(kind("wall"), (from..=to).map(|x| (x, 47)).collect());
    all.push(row(26, 31));
    all.push(row(33, 37));
    all.push(build("gate", 32, 47));
    all.push(build("wheat-farm", 22, 4));
    all.push(build("market", 30, 14));
    all.push(build("sheep-pasture", 36, 5));
    // The old families, with wine and arms.
    all.push(line((33, 8), (52, 8)));
    if expanded {
        all.extend([
            build("architects-office", 45, 6),
            build("watch-post", 47, 7),
            Command::Roadblock((33, 8)),
        ]);
    }
    if adventure.name == "The Broken League" {
        all.push(build("trading-post", 48, 9));
        all.push(Command::Errand(Errand::Join { city: 1 }));
    }
    if adventure.name == "Children of the Forge" {
        all.push(build("copper-mine", 42, 9));
        all.push(build("smithy", 45, 9));
        all.push(build("trading-post", 48, 9));
        all.push(Command::Errand(Errand::Join { city: 1 }));
        all.push(Command::Errand(Errand::Deal {
            city: 1,
            sells: false,
            deal: 0,
            on: true,
        }));
    }
    all.push(build("vineyard", 39, 9));
    all.push(build("winery", 36, 9));
    if adventure.name != "Children of the Forge" {
        all.push(build("copper-mine", 42, 9));
        all.push(build("smithy", 45, 9));
    }
    all.push(build("fountain", 31, 37));
    all.push(build("market", 30, 34));
    all.push(build("tax-office", 30, 32));
    all.push(build("watch-post", 31, 38));
    if expanded {
        all.push(build("architects-office", 33, 35));
    }
    for y in [37, 41] {
        all.push(build("statue", 33, y));
        all.push(build("estate", 33, y + 1));
        all.push(build("garden", 36, y + 1));
        all.push(build("statue", 34, y));
    }
    all.push(build("estate", 29, 39));
    all.push(build("garden", 29, 42));
    all.push(build("statue", 31, 42));
    all.push(build("wheat-farm", 19, 8));
    if adventure.name == "Children of the Forge" {
        if let Some(city) = content::find(&adventure.cities, "doros") {
            all.push(Command::Errand(Errand::Join { city }));
            // A dedicated vineyard and winery deliver to the nearer trading post.
            all.push(build("vineyard", 42, 5));
            all.push(build("winery", 48, 6));
            all.push(Command::Staff(
                kind("trading-post"),
                content::Staffing::First,
            ));
            all.push(Command::Errand(Errand::Deal {
                city,
                sells: false,
                deal: 0,
                on: true,
            }));
        }
        return all;
    }
    if adventure.name == "The Broken League" {
        all.push(Command::Staff(kind("tower"), content::Staffing::First));
    }
    all.push(Command::Errand(Errand::March {
        city: content::find(&adventure.cities, "melaina").expect("one of its cities"),
        share: 100,
    }));
    all
}

/// Nobody marches while raiders are expected at home.
fn is_time(town: &Town, order: &Command) -> bool {
    // Give the first tax round time to fund the wine district.
    if let Command::Build(_, (33, 9)) = order
        && town.rules().adventure.name == "The Last Seat"
        && hard(town)
        && town.month() == 0
    {
        return false;
    }
    // Keep a reserve for food and services when opening the third district.
    if let Command::Road(path) = order
        && path.first() == Some(&(3, 55))
        && path.last() == Some(&(3, 84))
    {
        return town.chapter() == town.rules().adventure.chapters.len() && town.money() >= 2600;
    }
    let marches = matches!(order, Command::Errand(Errand::March { .. }));
    let quiet = || town.under_attack().is_none() && town.threats().next().is_none();
    let last = || {
        town.chapter() == town.rules().adventure.chapters.len()
            || town.later_chapter().is_some_and(|c| c.id == "siege")
    };
    !marches || last() && quiet() && town.soldiers_free().iter().sum::<i32>() >= 40
}

/// One moment. Nobody is there to lead a battle, so the captains do.
fn pass(town: &mut Town) {
    if town.afield().is_some_and(|a| !a.field.captains) {
        let _ = town.apply(&Command::Battle(battle::field::Command::Captains(true)));
    }
    town.step();
}

pub fn run(town: &mut Town, ticks: u64) {
    let mut orders = orders(town).into_iter().peekable();
    for tick in 0..ticks {
        if tick % TICKS_PER_DAY as u64 == 0 {
            let goes = |town: &mut Town, order: &Command| {
                is_time(town, order) && town.apply(order).is_ok()
            };
            while orders.next_if(|order| goes(town, order)).is_some() {}
        }
        pass(town);
    }
}

/// Opens a part of the interface, so that a picture can be taken of it.
pub fn show(part: &str, town: &mut Town, play: &mut Play) -> Result<(), String> {
    // Begin one simulation tick before the island is won, so the real app
    // switches maps with the island HUD still on screen.
    if let Some(index) = part.strip_prefix("return:") {
        *town = town.embark(index.parse().map_err(|_| "expected return:index")?)?;
        // Find the first successful day, even if play continued after victory.
        let mut orders = orders(town).into_iter().peekable();
        for _ in 0..24 * 40 {
            while orders.next_if(|o| town.apply(o).is_ok()).is_some() {}
            for _ in 1..TICKS_PER_DAY {
                pass(town);
            }
            let mut next = town.clone();
            pass(&mut next);
            if next.outcome() == sim::town::Outcome::Won {
                return Ok(());
            }
            *town = next;
        }
        return Err("The demo colony did not win.".into());
    }
    // An answer that is asked for would cover the rest.
    while part != "news" && town.news().is_some() {
        town.apply(&Command::Answer(false))
            .map_err(|_| "Some news stays.")?;
    }
    // Inspect a particular illustration or line with --at scene:arrival:2.
    if let Some(at) = part.strip_prefix("scene:") {
        let (id, number) = at.rsplit_once(':').ok_or("expected scene:id:page")?;
        let scenes = &town.rules().adventure.scenes;
        let scene = content::find(scenes, id).ok_or("unknown scene")?;
        let page = number
            .parse::<usize>()
            .ok()
            .and_then(|n| n.checked_sub(1))
            .filter(|&i| i < scenes[scene].pages.len())
            .ok_or("unknown page")?;
        play.stages = vec![Stage::Scene { scene, page }];
        return Ok(());
    }
    // `walker` is anyone in the streets, `walker:carter` one of those.
    if let Some(of) = part.strip_prefix("walker") {
        let wanted = of.trim_start_matches(':');
        let kinds = &town.rules().adventure.walkers;
        let named = |w: &&sim::town::Walker| wanted.is_empty() || kinds[w.looks].id == wanted;
        let one = town.walkers().iter().find(named);
        let id = one.ok_or("nobody like that is about")?.id;
        return match play.greet(id, town) {
            true => Ok(()),
            false => Err("they have nothing to say".into()),
        };
    }
    if let Some(name) = part.strip_prefix("coverage:") {
        let service = content::find(&town.rules().adventure.services, name)
            .ok_or_else(|| format!("Unknown service {name}"))?;
        play.act(Action::Coverage(service), town);
        return Ok(());
    }
    // Open a named category without depending on the designer's menu order.
    if let Some(name) = part.strip_prefix("menu:") {
        let a = &town.rules().adventure;
        let (categories, groups) = crate::ui::build_menus(a, a);
        let known = crate::ui::known_categories(town, &groups);
        let category = categories
            .iter()
            .enumerate()
            .position(|(i, label)| known[i] && label.eq_ignore_ascii_case(name))
            .ok_or_else(|| format!("No unlocked build menu named {name}"))?;
        play.act(Action::Menu(category), town);
        return Ok(());
    }
    // `market:risks` is the market, with that tab open.
    if let Some((part, tab)) = part.split_once(':') {
        show(part, town, play)?;
        let mut all = Tab::ALL.into_iter();
        let tab = all.find(|t| t.name().eq_ignore_ascii_case(tab));
        play.tab = tab.ok_or_else(|| format!("no panel has a tab for {part}"))?;
        return Ok(());
    }
    let act = |play: &mut Play, town: &mut Town, action| play.act(action, town);
    match part {
        "news" | "goals" => {}
        // Meant for a town of zero ticks.
        "scene" => play.stages = crate::story::beginning(town),
        "briefing" | "levels" => play.stages = vec![Stage::Briefing],
        "title" => play.stages = vec![Stage::Title],
        "sound" => play.stages = vec![Stage::Sound],
        "campaign" => play.stages = vec![Stage::Campaign(0)],
        "chapter" => play.stages = vec![Stage::Chapter(0)],
        "ending" => play.end(town),
        // Nobody keeps fires away any more.
        "fire" => {
            let kinds = &town.rules().adventure;
            let watch = |b: &sim::town::Building| {
                let round = kinds.buildings[b.kind].round.as_ref();
                let serves =
                    |s: &String| kinds.hazards.iter().any(|h| h.service.as_ref() == Some(s));
                round.is_some_and(|r| r.services.iter().any(serves))
            };
            let posts = town.buildings().filter(|(_, b)| watch(b));
            let at: Vec<Tile> = posts.map(|(_, b)| (b.x, b.y)).collect();
            let _ = town.apply(&Command::Remove(at));
            let burning = |town: &Town| {
                let mut all = town.buildings().map(|(id, _)| id);
                all.find(|&id| town.struck(id).is_some())
            };
            for _ in 0..60_000 {
                if burning(town).is_some() {
                    break;
                }
                town.step();
                while town.news().is_some() && town.apply(&Command::Answer(false)).is_ok() {}
            }
            play.selected = burning(town);
        }
        // The moment both sides stand face to face.
        "battle" => {
            for _ in 0..60_000 {
                let met = |town: &Town| {
                    let foes = town.squads().iter().filter(|s| s.foe && s.strikes).count();
                    foes > 0 && town.under_attack().is_some()
                };
                if met(town) {
                    break;
                }
                town.step();
                while town.news().is_some() && town.apply(&Command::Answer(false)).is_ok() {}
            }
            play.squad = town.squads().iter().find(|s| !s.foe).map(|s| s.id);
        }
        // A battlefield, when both sides are about to meet.
        "field" | "away" => {
            for _ in 0..60_000 {
                let met = town.afield().is_some_and(|a| {
                    let strikes = |own: bool| {
                        let mut all = a.field.squads.iter();
                        all.any(|s| s.strikes && a.field.is_own(s) == own)
                    };
                    strikes(true) && strikes(false)
                });
                if met {
                    break;
                }
                town.step();
                while town.news().is_some() && town.apply(&Command::Answer(false)).is_ok() {}
            }
            act(play, town, Action::Lead(Lead::All));
            // The player has gone back to the town meanwhile.
            play.fight.met |= part == "away";
        }
        "games" => {
            act(play, town, Action::Show(Stage::Adventures));
        }
        "workshop" => {
            act(play, town, Action::Workshop(Stall::Open));
        }
        "gods" | "world" | "work" | "army" | "books" => {
            let page = match part {
                "army" => Page::Army,
                "books" => Page::Books,
                "gods" => Page::Gods,
                "work" => Page::Work,
                _ => Page::World,
            };
            act(play, town, Action::Page(page));
        }
        "god" => {
            act(play, town, Action::About(Who::God(0)));
        }
        "city" => {
            act(play, town, Action::About(Who::City(0)));
        }
        "menu" => {
            act(play, town, Action::Menu(1));
        }
        "home" => play.selected = town.buildings().find(|(_, b)| b.people > 0).map(|b| b.0),
        "store" | "market" => {
            let wanted = |b: &sim::town::Building| match part {
                "market" => town.kind(b).fetches.is_some(),
                _ => town.kind(b).stores.contains(&true),
            };
            let mut all: Vec<_> = town.buildings().filter(|(_, b)| wanted(b)).collect();
            all.sort_by_key(|(_, b)| std::cmp::Reverse(b.stock.iter().filter(|&&s| s > 0).count()));
            play.selected = all.first().map(|b| b.0);
        }
        "place" => {
            act(play, town, Action::Menu(3));
            let kind = town.rules().kinds.len() - 1;
            act(play, town, Action::Tool(Tool::Build(kind)));
            let middle = town.size() / 2;
            play.plan = Some(Command::Build(kind, (middle, middle)));
        }
        // The largest thing on the menu that can stand by the road, put down
        // carelessly close to it.
        "beside" => {
            let size = town.size();
            let rules = &town.rules().kinds;
            let mut kinds: Vec<_> = (0..rules.len()).filter(|&k| town.is_known(k)).collect();
            kinds.sort_by_key(|&k| std::cmp::Reverse(rules[k].size));
            let mut spots = kinds.into_iter().flat_map(|kind| {
                let tiles = (0..size * size).map(|i| (i % size, i / size));
                let mut tiles: Vec<Tile> = tiles.collect();
                tiles.sort_by_key(|t| (t.0 - size / 2).abs() + (t.1 - size / 2).abs());
                tiles.into_iter().map(move |at| (kind, at))
            });
            let good = |&(kind, at): &(usize, Tile)| {
                let edge = crate::place::edge(town, kind, at);
                let has = |wanted: fn(&Beside) -> bool| edge.iter().any(|e| wanted(&e.2));
                town.check(&Command::Build(kind, at)).is_ok()
                    && has(|b| *b == Beside::Road)
                    && has(|b| matches!(b, Beside::Building(_)))
            };
            let (kind, at) = spots.find(good).ok_or("there is no room by a road")?;
            act(play, town, Action::Tool(Tool::Build(kind)));
            play.plan = Some(Command::Build(kind, at));
        }
        // A farm out of the road's reach, and then the road that a tap plans to it.
        "unlinked" | "road" => {
            let size = town.size();
            let kinds = 0..town.rules().kinds.len();
            let farm = kinds.into_iter().find(|&k| {
                let makes = town.rules().kinds[k].makes.as_ref();
                town.is_known(k) && makes.is_some_and(|m| m.terrain.is_some())
            });
            let kind = farm.ok_or("there is no farm")?;
            let far = |town: &Town, at: Tile| {
                let steps = town.doorsteps(kind, at);
                !steps.iter().any(|&t| town.is_joined(t))
                    && town.check(&Command::Build(kind, at)).is_ok()
            };
            let tiles = (0..size * size).map(|i| (i % size, i / size));
            let middle = |t: &Tile| (t.0 - size / 2).abs() + (t.1 - size / 2).abs();
            if let Some(at) = tiles.filter(|&t| far(town, t)).min_by_key(middle) {
                let _ = town.apply(&Command::Build(kind, at));
            }
            act(play, town, Action::Tool(Tool::Road));
            if part == "road" {
                play.tap_unlinked(town);
            }
        }
        // The markets are gone, and people are moving out.
        "shrinking" => {
            let markets = town
                .buildings()
                .filter(|(_, b)| town.kind(b).fetches.is_some());
            let at: Vec<Tile> = markets.map(|(_, b)| (b.x, b.y)).collect();
            let _ = town.apply(&Command::Remove(at));
            let leaving = |town: &Town| {
                let out = |w: &sim::town::Walker| matches!(w.job, sim::town::Job::Leave { .. });
                town.walkers().iter().filter(|w| out(w)).count() > 4
            };
            for _ in 0..20_000 {
                if leaving(town) && town.homes_about_to_shrink().next().is_some() {
                    break;
                }
                town.step();
                while town.news().is_some() && town.apply(&Command::Answer(false)).is_ok() {}
            }
            play.selected = town.homes_about_to_shrink().last();
        }
        // The id of a kind of building taps the last one built.
        _ => {
            let kind = content::find(&town.rules().adventure.buildings, part)
                .ok_or_else(|| format!("there is no part called {part}"))?;
            play.selected = town
                .buildings()
                .filter(|(_, b)| b.kind == kind)
                .last()
                .map(|b| b.0);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::town::Outcome;

    fn play_campaign(
        a: &content::Adventure,
        level: &str,
        months: usize,
        route: &[usize],
    ) -> (Town, Vec<usize>) {
        let mut choices = route.iter().copied();
        let mut town = Town::at(a, level, crate::SEED).unwrap();
        let mut queue = orders(&town).into_iter().peekable();
        let mut capital = None;
        let mut days = 0;
        let mut durations = Vec::new();
        let mut ready = Vec::new();
        for _ in 0..months * 40 {
            let chapter = town.chapter();
            if days == 0 && town.reached().iter().all(|(n, w)| n >= w) {
                ready.push(chapter + 1);
            }
            while queue
                .next_if(|o| is_time(&town, o) && town.apply(o).is_ok())
                .is_some()
            {}
            if town
                .later_chapter()
                .is_some_and(|c| matches!(c.id.as_str(), "raid" | "wreck"))
                && !town.is_mustered()
            {
                let _ = town.apply(&Command::Errand(Errand::Muster { on: true }));
            }
            for _ in 0..TICKS_PER_DAY {
                pass(&mut town);
            }
            days += 1;
            while town.news().is_some()
                && !town.choosing_colony()
                && town.apply(&Command::Answer(false)).is_ok()
            {}
            if town.outcome() == Outcome::Lost {
                break;
            }
            if town.chapter() != chapter || town.outcome() == Outcome::Won {
                durations.push(days);
                town = Town::load(&town.save()).unwrap();
                days = 0;
                if town.choosing_colony() {
                    town = town.embark(choices.next().unwrap()).unwrap();
                    capital = Some(queue);
                    queue = orders(&town).into_iter().peekable();
                } else if town.outcome() == Outcome::Won {
                    if let Some(saved) = capital.take() {
                        town = town.return_home().unwrap();
                        queue = saved;
                    } else {
                        break;
                    }
                }
            }
        }
        if town.outcome() != Outcome::Won {
            println!(
                "next {:?}, labour {:?}, people {}, homes {}, construction {:?}",
                queue.peek().map(|c| (c, town.check(c))),
                town.labour(),
                town.people(),
                town.buildings()
                    .filter(|(_, b)| town.kind(b).is_home())
                    .count(),
                town.buildings()
                    .filter_map(|(id, b)| Some((b.kind, town.construction(id)?, town.site(id))))
                    .collect::<Vec<_>>()
            );
        }
        println!(
            "{} {level}: {:?}, days {durations:?}, met on entry {ready:?}, uncompleted days {days}, funds {}, reached {:?}, distinctions {:?}",
            a.name,
            town.outcome(),
            town.money(),
            town.reached(),
            town.distinctions()
        );

        (town, durations)
    }

    #[test]
    #[ignore = "compare expanded districts on Standard and Hard"]
    fn expansion_probe() {
        std::thread::scope(|scope| {
            for a in crate::games() {
                if !matches!(
                    a.name.as_str(),
                    "The Six Steps"
                        | "The Measure of the Nile"
                        | "The Long Table"
                        | "A Thousand Lamps"
                ) {
                    continue;
                }
                if let Ok(name) = std::env::var("CAMPAIGN")
                    && !a.name.contains(&name)
                {
                    continue;
                }
                for level in ["standard", "hard"] {
                    if std::env::var("LEVEL").is_ok_and(|l| l != level) {
                        continue;
                    }
                    let a = a.clone();
                    scope.spawn(move || {
                        let (town, days) = play_campaign(&a, level, 216, &[]);
                        assert_eq!(town.outcome(), Outcome::Won, "{} {level}", a.name);
                        assert_eq!(days.len(), 1 + a.chapters.len());
                        assert!(days.iter().all(|d| *d > 1));
                        assert!(town.people() > 2 * 16 * 44);
                        assert!((28..63).any(|x| town.bridge((x, 55))));
                    });
                }
            }
        });
    }

    #[test]
    fn six_steps_quarry_tradeoff() {
        let a = crate::games()
            .into_iter()
            .find(|a| a.name == "The Six Steps")
            .unwrap();
        let quarry = content::find(&a.buildings, "quarry").unwrap();
        let limestone = content::find(&a.goods, "limestone").unwrap();
        let town = Town::at(&a, "standard", crate::SEED).unwrap();
        let plan = orders(&town);
        let first = plan
            .iter()
            .position(|o| *o == Command::Build(quarry, (4, 45)))
            .unwrap();
        let end = plan
            .iter()
            .position(|o| *o == Command::Build(quarry, (64, 45)))
            .unwrap();
        let measure = |extra: &[Command]| {
            let mut city = town.clone();
            let mut queue = plan[..first].iter().chain(extra).peekable();
            let mut hundred = None;
            for day in 0..1800 {
                while queue.next_if(|cmd| city.apply(cmd).is_ok()).is_some() {}
                if city.totals(limestone).made >= 100 {
                    hundred.get_or_insert(day);
                }
                if city.totals(limestone).made >= 200 {
                    return (hundred.unwrap(), day);
                }
                for _ in 0..TICKS_PER_DAY {
                    city.step();
                }
            }
            panic!("No stone. Next order {:?}", queue.peek());
        };
        let compact = measure(&plan[first..=first]);
        let split = measure(&[
            Command::Build(quarry, (4, 44)),
            Command::Build(quarry, (4, 47)),
        ]);
        let east = measure(&plan[first..=end]);
        println!(
            "Days from founding to cut 100 and 200 blocks: local {compact:?}, split west {split:?}, both banks {east:?}"
        );
        assert!(east.1 < split.1 && east.1 < compact.1);
    }

    fn nile() -> content::Adventure {
        crate::games()
            .into_iter()
            .find(|a| a.name == "The Measure of the Nile")
            .unwrap()
    }

    #[test]
    fn expanded_maps_have_room_reachable_by_road() {
        for a in crate::games() {
            if a.map.size() == 112 {
                continue;
            } // existing maritime capitals
            assert_eq!(a.map.size(), 128, "{}", a.name);
            let town = Town::new(a.clone(), crate::SEED).unwrap();
            let mut seen = std::collections::HashSet::from([town.entrance()]);
            let mut queue = vec![town.entrance()];
            while let Some((x, y)) = queue.pop() {
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    let mut tile = (x + dx, y + dy);
                    if town.water(tile) {
                        while town.water(tile) {
                            tile = (tile.0 + dx, tile.1 + dy);
                        }
                        let span = crate::route::corner_path((x, y), tile);
                        if !crate::route::could_be_road(&town, &span) {
                            continue;
                        }
                    }
                    if town.terrain(tile).is_some_and(|i| a.terrain[i].buildable)
                        && town.climbs((x, y), tile)
                        && seen.insert(tile)
                    {
                        queue.push(tile);
                    }
                }
            }
            assert!(
                seen.len() >= 11000,
                "{}: {} accessible tiles",
                a.name,
                seen.len()
            );
        }
    }

    #[test]
    fn nile_seasons_repeat_across_saves() {
        let a = nile();
        let field = content::find(&a.buildings, "wheat-farm").unwrap();
        let basin = content::find(&a.buildings, "basin").unwrap();
        let mut town = Town::at(&a, "standard", crate::SEED).unwrap();
        for (month, rate) in [(1, 170), (5, 40), (9, 100), (13, 170), (17, 40)] {
            let target = (month - 1) * town.rules().month as u64 + TICKS_PER_DAY as u64;
            while town.ticks() < target {
                town.step();
            }
            town = Town::load(&town.save()).unwrap();
            assert_eq!(town.output(field), rate);
            assert_eq!(town.output(basin), 100);
        }
    }

    #[test]
    fn pyramid_deliveries_survive_a_mid_build_save() {
        let a = crate::games()
            .into_iter()
            .find(|a| a.name == "The Six Steps")
            .unwrap();
        let pyramid = content::find(&a.buildings, "pyramid").unwrap();
        let stone = content::find(&a.goods, "limestone").unwrap();
        let mut town = Town::at(&a, "standard", crate::SEED).unwrap();
        let mut orders = orders(&town).into_iter().peekable();
        let mut loaded = None;
        for _ in 0..7200 {
            while orders
                .next_if(|command| is_time(&town, command) && town.apply(command).is_ok())
                .is_some()
            {}
            for _ in 0..TICKS_PER_DAY {
                town.step();
            }
            let site = town
                .buildings()
                .find(|(_, b)| b.kind == pyramid)
                .map(|(id, _)| id);
            if let Some(id) = site {
                if loaded.is_none()
                    && let Some(needs) = town.site(id)
                    && (1..180).contains(&needs[stone])
                {
                    assert_eq!(town.reached()[0], (0, 1));
                    let restored = Town::load(&town.save()).unwrap();
                    assert_eq!(restored.site(id), Some(needs));
                    town = restored;
                    loaded = Some(id);
                }
                if town.is_built(id) {
                    assert_eq!(loaded, Some(id));
                    assert_eq!(town.reached()[0], (1, 1));
                    return;
                }
            }
        }
        panic!("the pyramid never received all its deliveries");
    }

    #[test]
    fn monument_campaigns_can_be_won() {
        let games = crate::games();
        for name in ["The Six Steps", "A Thousand Lamps", "The Long Table"] {
            let a = games.iter().find(|a| a.name == name).unwrap();
            let (town, days) = play_campaign(a, "standard", 180, &[]);
            assert_eq!(town.outcome(), Outcome::Won, "{name}");
            assert_eq!(days.len(), a.chapters.len() + 1);
        }
    }

    #[test]
    fn nile_campaign_can_be_won() {
        let a = nile();
        let (town, days) = play_campaign(&a, "standard", 180, &[]);
        assert_eq!(town.outcome(), Outcome::Won);
        assert_eq!(days.len(), 5);
    }

    #[test]
    #[ignore = "check campaign objectives and island routes on both difficulties"]
    fn objective_routes() {
        std::thread::scope(|scope| {
            let games = crate::Games::built_in();
            for id in games
                .sorted()
                .0
                .into_iter()
                .flat_map(|head| games.chain(head))
            {
                let a = &games.all[id].adventure;
                if std::env::var("CAMPAIGN")
                    .is_ok_and(|name| !name.split(',').any(|n| a.name.contains(n)))
                {
                    continue;
                }
                let mut routes = vec![Vec::new()];
                for chapter in a.chapters.iter().filter(|c| !c.colonies.is_empty()) {
                    routes = routes
                        .into_iter()
                        .flat_map(|route| {
                            (0..chapter.colonies.len()).map(move |choice| {
                                let mut next = route.clone();
                                next.push(choice);
                                next
                            })
                        })
                        .collect();
                }
                for level in ["standard", "hard"] {
                    if std::env::var("LEVEL").is_ok_and(|l| l != level) {
                        continue;
                    }
                    for route in &routes {
                        let route = route.clone();
                        let a = a.clone();
                        scope.spawn(move || {
                            let (town, days) = play_campaign(&a, level, 216, &route);
                            assert_eq!(
                                town.outcome(),
                                Outcome::Won,
                                "{} {level} {route:?} chapter {}",
                                a.name,
                                town.chapter() + 1
                            );
                            assert_eq!(days.len(), 1 + a.chapters.len());
                            assert!(days.iter().all(|&d| d > 1), "{} {days:?}", a.name);
                            assert!(town.colony().is_none());
                        });
                    }
                }
            }
        });
    }

    #[test]
    fn new_campaigns_can_be_won() {
        for a in crate::games().into_iter().filter(|a| {
            matches!(
                a.name.as_str(),
                "Children of the Forge"
                    | "The Oracle’s Warning"
                    | "The Labours of the Crown"
                    | "The Broken League"
                    | "The Sunken Kingdom"
                    | "The Willow Canal"
                    | "The First Furrow"
                    | "The River Fair"
                    | "The Honest Measure"
                    | "The Vermilion Pass"
                    | "The Reed Ledger"
            )
        }) {
            let routes: &[&[usize]] = if a.name == "The Sunken Kingdom" {
                &[&[0, 0], &[0, 1], &[1, 0], &[1, 1]]
            } else {
                &[&[]]
            };
            for route in routes {
                let (town, days) = play_campaign(&a, "standard", 180, route);
                assert_eq!(town.outcome(), Outcome::Won, "{} {route:?}", a.name);
                assert!(town.colony().is_none());
                assert_eq!(days.len(), 1 + a.chapters.len());
                assert!(days.iter().all(|&d| d > 1), "{} {days:?}", a.name);
            }
        }
    }

    /// Repeatable pacing probe. The builder knows the layout and never pauses to plan.
    #[test]
    #[ignore = "campaign pacing report, run with --ignored --nocapture"]
    fn campaign_pacing() {
        for a in crate::games().into_iter().filter(|a| !a.goals.is_empty()) {
            for level in ["standard", "hard"] {
                play_campaign(&a, level, 120, &[0, 0]);
            }
        }
    }

    /// The game at this position after this many months of the town above.
    fn played(game: usize, months: u64) -> Town {
        let mut town = crate::new_town(crate::games().remove(game)).unwrap();
        run(&mut town, months * 40 * TICKS_PER_DAY as u64);
        town
    }

    /// Whoever walks in a game we ship has something to say, and every line for
    /// a quiet day is said on one.
    #[test]
    fn everybody_speaks_and_is_heard() {
        let mut said = std::collections::BTreeSet::new();
        for game in crate::games() {
            let mut town = crate::new_town(game).unwrap();
            for _ in 0..12 * 8 {
                run(&mut town, 5 * TICKS_PER_DAY as u64);
                for kind in 0..town.rules().adventure.walkers.len() {
                    for turn in 0..9 {
                        let saying = town.saying(kind, turn).expect("has a line");
                        said.insert(saying.text.clone());
                    }
                }
            }
        }
        for game in crate::games() {
            for walker in &game.walkers {
                for saying in &walker.sayings {
                    if !said.contains(&saying.text) {
                        println!("never: {}: {:?} {}", walker.id, saying.when, saying.text);
                    }
                    assert!(saying.when.is_some() || said.contains(&saying.text));
                }
            }
        }
    }

    /// Month by month, for whoever sets the prices. Run it with
    /// `cargo test -p app --lib -- --ignored --nocapture the_books`.
    #[test]
    #[ignore = "prints, and checks nothing"]
    fn the_books() {
        // `GAME=4` for only that one.
        let one = std::env::var("GAME").ok().and_then(|n| n.parse().ok());
        for (i, game) in crate::games().into_iter().enumerate() {
            if one.is_some_and(|n: usize| n != i) {
                continue;
            }
            // `LEVEL=hard` for that level of difficulty.
            let mut town = match std::env::var("LEVEL") {
                Ok(level) => Town::at(&game, &level, crate::SEED).unwrap(),
                Err(_) => crate::new_town(game).unwrap(),
            };
            println!("\n{}", town.rules().adventure.name);
            println!("month  money  spent  people  jobs  levels  left to build");
            let mut orders = orders(&town).into_iter().peekable();
            for month in 1..=48 {
                let mut spent = 0;
                for tick in 0..40 * TICKS_PER_DAY {
                    if tick % TICKS_PER_DAY == 0 {
                        while let Some(cost) = orders
                            .peek()
                            .filter(|o| is_time(&town, o))
                            .and_then(|o| town.apply(o).ok())
                        {
                            spent += cost;
                            orders.next();
                        }
                    }
                    pass(&mut town);
                }
                let (mut levels, mut estates) = (
                    vec![
                        0;
                        town.rules()
                            .kinds
                            .iter()
                            .map(|k| k.levels.len())
                            .max()
                            .unwrap_or(0)
                    ],
                    Vec::new(),
                );
                for (_, b) in town.buildings() {
                    if town.kind(b).is_home() {
                        levels[b.level] += 1;
                    }
                    if town.kind(b).workers == 0 {
                        estates.push((b.level, town.appeal(b)));
                    }
                }
                let (left, (hands, jobs)) = (orders.clone().count(), town.labour());
                println!(
                    "{month:5} {:6} {spent:6} {:7} {hands:3}/{jobs:<3} {levels:?} {left:3} {:?} ch{} {:?} {estates:?} lost {} mood {:?} {}",
                    town.money(),
                    town.people(),
                    town.outcome(),
                    town.chapter(),
                    town.reached(),
                    town.lost_buildings(),
                    town.mood(),
                    town.ruin().map_or("", |r| &r.name),
                );
            }
        }
    }

    #[test]
    fn farms_make_what_the_town_says_they_make_a_month() {
        let mut town = played(0, 18);
        let (told, before) = (i64::from(town.harvest(0)), town.totals(0).made);
        (0..10 * 40 * TICKS_PER_DAY).for_each(|_| town.step());
        let made = (town.totals(0).made - before) / 10;
        assert!((told - made).abs() * 10 < made, "{told} told, {made} made");
    }

    #[test]
    fn a_sensible_town_wins_the_guided_game() {
        let town = played(0, 60);
        assert!(town.outcome() == Outcome::Won, "{:?}", town.reached());
        assert_eq!(town.hint(), None, "a hint is left that cannot be met");
    }

    #[test]
    fn a_sensible_town_goes_through_every_chapter_of_the_terraces() {
        let town = played(1, 54);
        assert!(town.outcome() == Outcome::Won, "{:?}", town.reached());
        assert_eq!((town.chapter(), town.hint()), (3, None));
    }

    #[test]
    fn free_city_services_reach_homes_and_coverage_closes_cleanly() {
        let mut town = played(2, 20);
        let mut play = Play::default();
        for name in [
            "watch",
            "inspection",
            "health",
            "athletics",
            "learning",
            "games",
        ] {
            let i = content::find(&town.rules().adventure.services, name).unwrap();
            play.act(Action::Coverage(i), &mut town);
            let (_, served, total) = play.service_map(&town);
            assert!(total > 0 && served > 0, "{name} {served}/{total}");
        }
        play.act(Action::Tool(crate::play::Tool::Look), &mut town);
        assert_eq!(play.coverage, None);
    }

    #[test]
    fn the_free_game_has_nothing_to_win_or_lose() {
        let town = played(2, 60);
        assert!(town.outcome() == Outcome::Open);
        assert_eq!((town.hint(), town.months_left()), (None, None));
    }

    #[test]
    fn a_sensible_town_brings_the_old_families_to_the_vine_road() {
        let town = played(4, 40);
        assert!(town.outcome() == Outcome::Won, "{:?}", town.reached());
        assert_eq!(town.hint(), None, "a hint is left that cannot be met");
    }

    #[test]
    fn a_sensible_town_beats_the_lion_and_founds_a_colony() {
        let town = played(5, 54);
        assert!(town.outcome() == Outcome::Won, "{:?}", town.reached());
        assert_eq!((town.chapter(), town.hint()), (3, None));
    }

    #[test]
    fn a_sensible_town_beats_the_black_sails_and_rules_their_rock() {
        let town = played(6, 60);
        assert!(town.outcome() == Outcome::Won, "{:?}", town.reached());
        assert_eq!((town.chapter(), town.hint()), (3, None));
        assert!(town.rules_city(0));
    }

    #[test]
    fn a_sensible_town_completes_both_common_crown_adventures() {
        for (game, last) in [(7, 4), (8, 2)] {
            let town = played(game, if game == 7 { 120 } else { 60 });
            assert_eq!(town.chapter(), last);
            assert!(
                town.outcome() == Outcome::Won,
                "{} {:?}",
                town.rules().adventure.name,
                town.reached()
            );
        }
    }

    #[test]
    fn island_completion_checkpoints_and_returns_to_the_right_briefing() {
        use crate::{World, draw::MapEdits, saves::Keeper};
        use bevy::{ecs::system::RunSystemOnce, prelude::App};
        let home = played(9, 48);
        assert!(home.choosing_colony());
        for i in 0..2 {
            let mut town = home.clone();
            show(&format!("return:{i}"), &mut town, &mut Play::default()).unwrap();
            let mut app = App::new();
            app.insert_resource(World::Game(town))
                .insert_resource(Keeper::new(&format!("island-{i}")))
                .init_resource::<crate::SimCost>()
                .init_resource::<MapEdits>();
            // Test save folders are thread-local, so keep the write and read together.
            app.world_mut().run_system_once(crate::step_world).unwrap();
            let saved = app.world().resource::<Keeper>().town().unwrap();
            assert_eq!(saved.outcome(), Outcome::Won);
            let capital = saved.return_home().unwrap();
            assert_eq!(capital.chapter(), 4);
            assert_eq!(
                capital.news(),
                Some(sim::events::News::Chapter { chapter: 3 })
            );
            assert_eq!(capital.ticks(), home.ticks());
        }
    }

    #[test]
    fn salt_kings_harbours_need_open_water_and_ships_survive_reload() {
        let mut a = crate::games().remove(9);
        a.chapters[0].buildings.clear();
        let harbour = content::find(&a.buildings, "harbour").unwrap();
        let mut town = crate::new_town(a).unwrap();
        assert!(matches!(
            town.check(&Command::Build(harbour, (24, 20))),
            Err(sim::town::Refusal::NeedsEdge(_))
        ));
        assert_eq!(
            town.check(&Command::Build(harbour, (66, 24))),
            Err(sim::town::Refusal::NoPassage)
        );
        let mut orders = salt(&town).into_iter().peekable();
        for _ in 0..8000 {
            while orders.next_if(|o| town.apply(o).is_ok()).is_some() {}
            pass(&mut town);
            if town
                .walkers()
                .iter()
                .any(|w| matches!(w.job, sim::town::Job::Ship { .. }))
            {
                let mut saved = Town::load(&town.save()).unwrap();
                for _ in 0..200 {
                    pass(&mut town);
                    pass(&mut saved);
                }
                assert_eq!(saved.checksum(), town.checksum());
                return;
            }
        }
        panic!("No ship arrived");
    }

    #[test]
    fn salt_kings_both_voyages_restore_the_capital_and_win() {
        let mut home = crate::new_town(crate::games().remove(9)).unwrap();
        let mut orders = salt(&home).into_iter().peekable();
        let advance = |town: &mut Town,
                       orders: &mut std::iter::Peekable<std::vec::IntoIter<Command>>,
                       months: usize| {
            for _ in 0..months * 40 {
                if town.choosing_colony() || town.outcome() != Outcome::Open {
                    break;
                }
                while orders.next_if(|o| town.apply(o).is_ok()).is_some() {}
                if town.chapter() == 5 && !town.is_mustered() {
                    let _ = town.apply(&Command::Errand(Errand::Muster { on: true }));
                }
                for _ in 0..TICKS_PER_DAY {
                    pass(town);
                }
                while town.news().is_some()
                    && !town.choosing_colony()
                    && town.apply(&Command::Answer(false)).is_ok()
                {}
            }
        };
        advance(&mut home, &mut orders, 48);
        let frozen = home.checksum();
        home.step();
        assert_eq!(frozen, home.checksum());
        assert!(home.embark(2).is_err());
        assert!(home.choosing_colony());
        for i in 0..2 {
            let mut child = home.embark(i).unwrap();
            if i == 0 {
                let mut failed = child.clone();
                for _ in 0..24 * 40 * TICKS_PER_DAY {
                    failed.step();
                }
                assert_eq!(failed.outcome(), Outcome::Lost);
                assert_eq!(failed.return_home().unwrap().checksum(), frozen);
            }
            let mut local = salt(&child).into_iter().peekable();
            advance(&mut child, &mut local, 1);
            let mut child = Town::load(&child.save()).unwrap();
            assert_eq!(child.return_home().unwrap().checksum(), home.checksum());
            advance(&mut child, &mut local, 24);
            assert_eq!(child.outcome(), Outcome::Won);
            let mut town = child.return_home().unwrap();
            assert_eq!(
                (town.people(), town.ticks(), town.chapter()),
                (home.people(), home.ticks(), 4)
            );
            assert_eq!(town.money(), home.money() + if i == 0 { 900 } else { 0 });
            advance(&mut town, &mut orders.clone(), 96);
            assert_eq!(town.outcome(), Outcome::Won);
            assert!(town.people() >= 2000 && town.repelled(0) >= 1);
        }
    }

    #[test]
    fn a_patrol_loop_can_sustain_sixteen_homes_for_two_years() {
        let mut town = played(2, 24);
        for (_, b) in town.buildings() {
            assert_eq!(
                b.workers,
                town.kind(b).jobs,
                "unfilled workplace at {},{}",
                b.x,
                b.y
            );
        }
        // A late visit may cost a tier briefly. Every home must remain
        // at least a Scholars’ house and the block must recover in full.
        for month in 25..=48 {
            for _ in 0..40 * TICKS_PER_DAY {
                pass(&mut town);
            }
            let (workers, jobs) = town.labour();
            assert!(
                workers >= jobs && town.books().tax > town.books().wages,
                "month {month}"
            );
            assert_eq!(town.lost_buildings(), 0);
            assert!(town.people() >= 700, "month {month}: {}", town.people());
            assert_eq!(
                town.buildings()
                    .filter(|(_, b)| town.kind(b).is_home() && b.level >= 6)
                    .count(),
                16,
                "month {month}"
            );
        }
        assert_eq!(town.people(), 704);
    }

    #[test]
    fn a_sensible_town_wins_the_lean_game_in_time() {
        let town = played(3, 60);
        assert!(town.outcome() == Outcome::Won, "{:?}", town.reached());
    }
}
