//! Towns for the maps that come with the game, built the way a player would: in order, each
//! part once there is money for it. `--demo TICKS` shows it, and a test wins
//! with it.

use content::TICKS_PER_DAY;
use sim::town::{Command, Tile, Town};

use crate::play::{Action, Play, Tool};

fn line(a: Tile, b: Tile) -> Command {
    let steps = (b.0 - a.0).abs().max((b.1 - a.1).abs());
    let step = ((b.0 - a.0).signum(), (b.1 - a.1).signum());
    Command::Road(
        (0..=steps)
            .map(|i| (a.0 + step.0 * i, a.1 + step.1 * i))
            .collect(),
    )
}

fn orders(town: &Town) -> Vec<Command> {
    if town.rules().adventure.name == "The Terraces" {
        return terraces(town);
    }
    let kinds = &town.rules().adventure.buildings;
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
    all.push(build("wheat-farm", (8, 22)));
    all.extend(homes(33, 30, 3));
    all.push(build("storehouse", (9, 33)));
    all.push(build("sheep-pasture", (3, 33)));
    all.push(build("wheat-farm", (4, 22)));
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
    // The theatre above them all.
    all.push(line((26, 23), (26, 19)));
    all.push(line((27, 19), (31, 19)));
    all.push(build("theatre", 27, 15));
    all
}

pub fn run(town: &mut Town, ticks: u64) {
    let mut orders = orders(town).into_iter().peekable();
    for tick in 0..ticks {
        if tick % TICKS_PER_DAY as u64 == 0 {
            while orders.next_if(|order| town.apply(order).is_ok()).is_some() {}
        }
        town.step();
    }
}

/// Opens a part of the interface, so that a picture can be taken of it.
pub fn show(part: &str, town: &mut Town, play: &mut Play) -> Result<(), String> {
    // An answer that is asked for would cover the rest.
    while part != "news" && town.news().is_some() {
        town.apply(&Command::Answer(false))
            .map_err(|_| "Some news stays.")?;
    }
    let act = |play: &mut Play, town: &mut Town, action| play.act(action, town);
    match part {
        "news" | "goals" => {}
        "games" => {
            act(play, town, Action::Games);
        }
        "menu" => {
            act(play, town, Action::Menu(1));
        }
        "home" => play.selected = town.buildings().find(|(_, b)| b.people > 0).map(|b| b.0),
        "place" => {
            act(play, town, Action::Menu(3));
            let kind = town.rules().kinds.len() - 1;
            act(play, town, Action::Tool(Tool::Build(kind)));
            let middle = town.size() / 2;
            play.plan = Some(Command::Build(kind, (middle, middle)));
        }
        _ => return Err(format!("there is no part called {part}")),
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::town::Outcome;

    /// The game at this position after this many months of the town above.
    fn played(game: usize, months: u64) -> Town {
        let mut town = crate::new_town(crate::games().remove(game)).unwrap();
        run(&mut town, months * 40 * TICKS_PER_DAY as u64);
        town
    }

    /// Month by month, for whoever sets the prices. Run it with
    /// `cargo test -p app --lib -- --ignored --nocapture the_books`.
    #[test]
    #[ignore = "prints, and checks nothing"]
    fn the_books() {
        for game in crate::games() {
            let mut town = crate::new_town(game).unwrap();
            println!("\n{}", town.rules().adventure.name);
            println!("month  money  spent  people  jobs  levels  left to build");
            let mut orders = orders(&town).into_iter().peekable();
            for month in 1..=30 {
                let mut spent = 0;
                for tick in 0..40 * TICKS_PER_DAY {
                    if tick % TICKS_PER_DAY == 0 {
                        while let Some(cost) = orders.peek().and_then(|o| town.apply(o).ok()) {
                            spent += cost;
                            orders.next();
                        }
                    }
                    town.step();
                }
                let mut levels = [0; 5];
                for (_, b) in town.buildings() {
                    if town.kind(b).is_home() {
                        levels[b.level] += 1;
                    }
                }
                let (left, (hands, jobs)) = (orders.clone().count(), town.labour());
                println!(
                    "{month:5} {:6} {spent:6} {:7} {hands:3}/{jobs:<3} {levels:?} {left:3} {:?}",
                    town.money(),
                    town.people(),
                    town.outcome()
                );
            }
        }
    }

    #[test]
    fn a_sensible_town_wins_the_guided_game() {
        let town = played(0, 60);
        assert!(town.outcome() == Outcome::Won, "{:?}", town.reached());
        assert_eq!(town.hint(), None, "a hint is left that cannot be met");
    }

    #[test]
    fn a_sensible_town_goes_through_every_chapter_of_the_terraces() {
        let town = played(1, 30);
        assert!(town.outcome() == Outcome::Won, "{:?}", town.reached());
        assert_eq!((town.chapter(), town.hint()), (3, None));
    }

    #[test]
    fn the_free_game_has_nothing_to_win_or_lose() {
        let town = played(2, 60);
        assert!(town.outcome() == Outcome::Open);
        assert_eq!((town.hint(), town.months_left()), (None, None));
    }

    #[test]
    fn a_sensible_town_wins_the_lean_game_in_time() {
        let town = played(3, 60);
        assert!(town.outcome() == Outcome::Won, "{:?}", town.reached());
    }
}
