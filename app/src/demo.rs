//! A town for the starter map, built the way a player would: in order, each
//! part once there is money for it. `--demo TICKS` shows it, and a test wins
//! with it.

use content::TICKS_PER_DAY;
use sim::town::{Command, Tile, Town};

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

    #[test]
    fn a_sensible_town_wins_the_guided_game() {
        let town = played(0, 60);
        assert!(town.outcome() == Outcome::Won, "{:?}", town.goals());
        assert_eq!(town.hint(), None, "a hint is left that cannot be met");
    }

    #[test]
    fn the_free_game_has_nothing_to_win_or_lose() {
        let town = played(1, 60);
        assert!(town.outcome() == Outcome::Open);
        assert_eq!((town.hint(), town.months_left()), (None, None));
    }

    #[test]
    fn a_sensible_town_wins_the_lean_game_in_time() {
        let town = played(2, 60);
        assert!(town.outcome() == Outcome::Won, "{:?}", town.goals());
    }
}
