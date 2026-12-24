//! Makes the game's adventure The Terraces the way a creator would: beginning
//! with a copy of First City, with the pointer and the keyboard, in the Studio's
//! own window. `cargo test -p studio -- --ignored the_terraces` writes the file.

use super::remake::List;
use super::*;
use content::Goal;

fn building(id: &str, count: i32) -> Goal {
    let building = id.into();
    Goal::Buildings { building, count }
}

/// The Studio names it, as it does every new building.
fn watch_post(screen: &Screen) -> String {
    let all = &screen.a().buildings;
    let post = all.iter().find(|b| b.name == "Watch post");
    post.expect("a watch post").id.clone()
}

fn homes(level: usize, count: i32) -> Goal {
    let building = "house".into();
    Goal::Homes {
        building,
        level,
        count,
    }
}

fn stored(good: &str, amount: i32) -> Goal {
    let good = good.into();
    Goal::Stored { good, amount }
}

fn draw_the_map(screen: &mut Screen) {
    screen.editor.go(Place::Map);
    screen.settle();
    screen.tool("Remove road");
    screen.brush(15);
    screen.stroke(&[(0, 32), (63, 32)]);
    screen.tool("grass");
    for y in [7, 21, 35, 49, 60] {
        screen.stroke(&[(0, y), (63, y)]);
    }

    // The slope, from its foot to its top. Every terrace is seven tiles deep.
    screen.tool("Height");
    for (height, y) in [(1, 41), (2, 34), (3, 27), (4, 20), (5, 13), (6, 7)] {
        let edge = [
            (0, y - 5),
            (4, y - 3),
            (8, y),
            (22, y),
            (24, y + 1),
            (38, y + 1),
            (41, y - 1),
            (45, y - 4),
            (50, y - 3),
            (54, y + 1),
            (59, y + 5),
            (63, y + 6),
        ];
        screen.terrace(height, &edge);
    }

    screen.tool("forest");
    screen.brush(5);
    screen.stroke(&[(0, 2), (20, 3), (30, 1), (45, 3), (63, 2)]);
    screen.stroke(&[(2, 9), (12, 7), (18, 10), (30, 8), (38, 10), (55, 8)]);
    screen.brush(3);
    screen.stroke(&[(1, 16), (6, 14), (9, 17)]);
    screen.stroke(&[(47, 15), (54, 18), (60, 16)]);
    screen.stroke(&[(1, 26), (4, 30), (2, 35)]);
    screen.stroke(&[(55, 27), (61, 31), (58, 38)]);
    screen.brush(2);
    screen.stroke(&[(43, 12), (45, 16)]);
    screen.stroke(&[(50, 37), (53, 41)]);

    screen.tool("stony ground");
    screen.brush(5);
    screen.stroke(&[(9, 31), (22, 30)]);
    screen.stroke(&[(32, 31), (42, 30)]);
    screen.brush(3);
    screen.stroke(&[(10, 23), (18, 23)]);
    screen.stroke(&[(40, 23), (48, 22), (50, 24)]);
    screen.stroke(&[(12, 15), (17, 16)]);

    screen.tool("water");
    screen.brush(5);
    screen.stroke(&[(0, 60), (12, 58), (22, 60), (34, 58), (46, 60), (63, 57)]);
    screen.stroke(&[(0, 62), (63, 62)]);

    screen.tool("meadow");
    screen.brush(5);
    screen.stroke(&[(6, 49), (12, 48), (20, 49)]);
    screen.stroke(&[(8, 52), (18, 52)]);
    screen.stroke(&[(33, 50), (42, 49), (46, 51)]);
    screen.brush(3);
    screen.stroke(&[(36, 53), (43, 54)]);

    screen.tool("Road");
    screen.stroke(&[(0, 45), (11, 45)]);
    screen.tool("Entrance");
    screen.stroke(&[(0, 45)]);
}

/// Fire, and the watch that keeps it away.
fn write_the_fires(screen: &mut Screen) {
    screen.new_entry(List::Services);
    screen.fill("Name", "fire watch");
    screen.number("One visit lasts", 0, 120);

    screen.new_entry(List::Walkers);
    screen.fill("Name", "Watchman");
    screen.colour("Colour", [230, 220, 190], [176, 58, 46]);
    screen.pick("Speed", 0, "fast");
    screen.pick("Picture", 0, "trader");

    screen.new_entry(List::Buildings);
    screen.fill("Name", "Watch post");
    screen.fill(
        "Description",
        "Sends a watchman past the buildings, who keeps fire away and runs to put it out.",
    );
    screen.fill("Category", "Services");
    let new = screen.a().buildings.last().unwrap().clone();
    screen.set("Size", new.size, 1);
    screen.set("Cost", new.cost, 40);
    screen.set("Jobs", new.jobs, 3);
    screen.colour("Roof", new.look.roof, [176, 58, 46]);
    screen.click("It sends someone past homes");
    screen.pick("Who goes", 0, "Watchman");
    screen.number("Walks", 0, 60);
    screen.number("Rests", 0, 3);
    screen.tick("Brings services", &[], &["fire watch".to_string()]);

    screen.new_entry(List::Hazards);
    screen.fill("Name", "Fire");
    screen.fill(
        "Told as it strikes",
        "Smoke over the roofs! A building burns.",
    );
    screen.pick("Kept away by", 0, "fire watch");
    screen.number("Takes", 0, 12);
    screen.number("Spreads", 0, 2);
    for (building, percent) in [
        ("house", 4),
        ("granary", 8),
        ("olive-press", 12),
        ("storehouse", 8),
        ("market", 6),
        ("theatre", 8),
    ] {
        let i = find(&screen.a().buildings, building).unwrap();
        screen.editor.go(Place::Building(i));
        screen.settle();
        let row = screen.label("Add a risk");
        screen.click("Add a risk");
        screen.number_in(row, 0, percent);
    }
}

fn write_the_first_chapter(screen: &mut Screen) {
    screen.editor.go(Place::About);
    screen.settle();
    screen.fill("Name", "The Terraces");
    screen.fill("Next adventure", "The Vine Road");
    screen.fill("Description", "One town, from the first huts by the river to a theatre on the hill, in four chapters. Level ground is scarce here. Roads climb from terrace to terrace, but a building stands on one level.");

    // Roads and terraces take more than a plain does.
    screen.editor.go(Place::Rules);
    screen.settle();
    screen.number("Starting money", 0, 2200);

    screen.editor.go(Place::Goals);
    screen.settle();
    for _ in 0..screen.a().goals.len() {
        screen.click_last("Remove");
    }
    screen.add_goal(Goal::People { count: 80 });
    screen.add_goal(homes(2, 4));

    screen.editor.go(Place::Hints);
    screen.settle();
    for _ in 0..screen.a().hints.len() {
        screen.click_last("Remove");
    }
    screen.hint("Settlers come along the river road. Lead it on to the first terrace, and place four houses beside it. Keep the yellow meadow free.", building("house", 4));
    screen.hint(
        "Wheat grows only on the meadow by the river. Build a farm there, beside a road.",
        building("wheat-farm", 1),
    );
    screen.hint(
        "Build a granary on the same road. It needs four tiles by four, all on one level.",
        building("granary", 1),
    );
    screen.hint("Build a market near the houses. Its sellers climb with the road, so they reach homes on any terrace it passes.", building("market", 1));
    screen.hint(
        "Homes want water next. Place a fountain between them.",
        building("fountain", 1),
    );
    screen.hint(
        "Everyone at work is paid each month. A tax office brings money in. Build one near the homes.",
        building("tax-office", 1),
    );
    screen.hint("Fire builds up where no watchman passes. Put a watch post beside the road among your homes.", Goal::Buildings {
        building: watch_post(screen),
        count: 1,
    });
    screen.hint("Water carriers and sellers waste their time among the farms. Place a roadblock where the road leaves the homes, and they turn back there. Food and water make four homesteads.", homes(2, 4));
}

fn add_chapter(screen: &mut Screen, name: &str, text: &str, new: &[&str]) {
    screen.click_nth("Add", 6);
    screen.fill("Name", name);
    screen.fill("What it says", text);
    for name in new {
        // The first is the building itself, in the list on the left.
        screen.click_nth(name, 1);
    }
}

fn write_the_other_chapters(screen: &mut Screen) {
    add_chapter(
        screen,
        "Up the slope",
        "The valley is full, and the ground above it is stony. Wheat will not grow there, but olives will. The elders send you up the hill.",
        &["Olive grove", "Olive press", "Storehouse"],
    );
    screen.add_goal(Goal::People { count: 150 });
    screen.add_goal(building("olive-grove", 2));
    screen.add_goal(stored("oil", 10));
    screen.hint(
        "Lead the road straight up the slope. Each step up costs no more than level road.",
        building("olive-grove", 1),
    );
    screen.hint(
        "A press turns olives into oil. Build one on the same road.",
        building("olive-press", 1),
    );
    screen.hint(
        "Oil is kept in a storehouse. Place one where the market's porters pass.",
        building("storehouse", 1),
    );
    screen.hint("More people means more hands. Build homes on the terraces, and a second farm to feed them.", Goal::People { count: 150 });

    add_chapter(
        screen,
        "The dry summer",
        "No rain since spring. The old people say it will get worse before it gets better. Sheep do well on dry slopes, so herders are moving in.",
        &["Sheep pasture"],
    );
    screen.click("Add an effect");
    screen.choose("Money", 0, "Settlers");
    screen.number("Settlers", 0, 16);
    screen.click("Add an effect");
    screen.choose("Money", 0, "Speed of making goods");
    screen.number("Speed of making goods", 0, 40);
    screen.number("% of the usual, for", 0, 6);
    screen.click_last("Wheat farm");
    screen.add_goal(Goal::People { count: 240 });
    screen.add_goal(stored("food", 400));
    screen.hint(
        "The wheat brings in less than half for six months. Build another farm before the granary is empty.",
        building("wheat-farm", 3),
    );
    screen.hint(
        "Homes with food and water ask for fleece. A pasture can stand on any open terrace.",
        building("sheep-pasture", 1),
    );
    screen.hint(
        "Half fill the granary, and make room for 240 people.",
        Goal::People { count: 240 },
    );

    add_chapter(
        screen,
        "The theatre on the hill",
        "The rain is back, and so are the travellers. They ask where the plays are held. Masons offer to cut a theatre into the hill, at a good price.",
        &["Theatre"],
    );
    screen.click("Add an effect");
    screen.choose("Money", 0, "Price of buildings");
    screen.number("Price of buildings", 0, 60);
    screen.number("% of the usual, for", 0, 12);
    screen.click_last("Theatre");
    screen.add_goal(building("theatre", 1));
    screen.add_goal(homes(4, 5));
    screen.add_goal(Goal::Money { amount: 600 });
    screen.hint(
        "Find four tiles by four on one level, high on the hill, and lead a road there.",
        building("theatre", 1),
    );
    screen.hint("Actors walk only so far. Homes near the theatre become courtyard houses if they also get food, water, fleece and oil. Tap a house to see what it is missing.", homes(4, 5));
}

fn write_the_events(screen: &mut Screen) {
    // The third chapter brings a drought of its own.
    let dry = find(&screen.a().events, "dry-summer").unwrap();
    screen.editor.go(Place::Event(dry));
    screen.settle();
    screen.click("Delete");

    screen.click_nth("Add", 5);
    screen.fill("Name", "Neighbours at the gate");
    screen.fill("What it says", "A village upriver has nothing left. They ask for bread, and will send their young people to you if you help.");
    screen.number("in a month", 0, 3);
    screen.choose("the whole game", 0, "The dry summer");
    screen.click("Add an effect");
    screen.choose("Money", 0, "Goods");
    screen.number("Goods", 0, -60);
    screen.click("Add an effect");
    screen.choose("Money", 0, "Settlers");
    screen.number("Settlers", 0, 24);
    screen.click("Ask the player first");
    screen.number("Time to answer", 0, 60);
}

#[test]
#[ignore = "writes adventures/terraces.json"]
fn the_terraces_are_made_in_the_studio() {
    let mut screen = Screen::new(crate::starter());
    write_the_fires(&mut screen);
    write_the_first_chapter(&mut screen);
    write_the_other_chapters(&mut screen);
    write_the_events(&mut screen);
    draw_the_map(&mut screen);
    assert_eq!(screen.editor.problems, []);
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../adventures/terraces.json");
    std::fs::write(path, screen.a().write()).unwrap();
}
