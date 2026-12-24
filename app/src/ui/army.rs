//! What is said about soldiers, those who come to attack the town, and those
//! the town can march against.

use bevy::prelude::*;
use content::{Adventure, Force, Invasion, Mode};
use sim::events::Raid;
use sim::town::Town;
use sim::war::Squad;
use sim::world::Errand;

use super::threats::days;
use super::words::{self, Said};
use super::{GOLD, Kit, Line, Needs, TEXT, card, column, row};
use crate::play::{Action, Page};

pub fn page(bottom: &mut ChildSpawnerCommands, kit: &Kit, adventure: &Adventure) {
    let page = card(Node {
        width: px(super::CARD),
        max_width: percent(100),
        padding: UiRect::all(px(10)),
        row_gap: px(8),
        ..column()
    });
    bottom
        .spawn((Needs::Page(Page::Army), page))
        .with_children(|c| {
            c.spawn((Line::Army, kit.text("", 14.0, TEXT)));
            c.spawn((Needs::Danger, Line::Danger, kit.text("", 14.0, GOLD)));
            c.spawn(row()).with_children(|r| {
                for (on, text) in [(true, "Call to arms"), (false, "Send home")] {
                    let press = kit.words(text, Action::Errand(Errand::Muster { on }));
                    r.spawn((Needs::Muster(on), press));
                }
                for (invasion, about) in adventure.invasions.iter().enumerate() {
                    if let Some(tribute) = about.tribute {
                        let money = &adventure.rules.currency;
                        let text = format!("Pay {}: {tribute} {money}", about.name);
                        let press = kit.words(&text, Action::Errand(Errand::Tribute { invasion }));
                        r.spawn((Needs::Tribute(invasion), press));
                    }
                }
            });
        });
}

/// "12 Hoplites, 3 Archers"
pub fn counts(adventure: &Adventure, all: &[i32]) -> String {
    let some = adventure.troops.iter().zip(all).filter(|(_, n)| **n > 0);
    let some: Vec<_> = some.map(|(t, n)| format!("{n} {}", t.name)).collect();
    match some.is_empty() {
        true => "nobody".into(),
        false => some.join(", "),
    }
}

fn forces(adventure: &Adventure, all: &[Force]) -> String {
    let some = all.iter().filter_map(|f| {
        let troop = content::find(&adventure.troops, &f.troop)?;
        Some(format!("{} {}", f.count, adventure.troops[troop].name))
    });
    some.collect::<Vec<_>>().join(", ")
}

/// Everyone who can fight, and where they are.
pub fn soldiers(town: &Town) -> String {
    let adventure = &town.rules().adventure;
    let mut lines = Vec::new();
    let all = town.soldiers();
    let homes = adventure.buildings.iter().filter_map(|b| b.home.as_ref());
    let levies = homes.flat_map(|h| h.levels.iter().filter_map(|l| l.levy.as_ref()));
    let ours: Vec<&str> = levies.map(|l| l.troop.as_str()).collect();
    for (troop, &count) in adventure.troops.iter().zip(&all) {
        // Others are only ever seen in the armies of enemies.
        if !ours.contains(&troop.id.as_str()) {
            continue;
        }
        lines.push(format!("{count} {}. {}", troop.name, troop.text));
    }
    if all.iter().sum::<i32>() == 0 {
        lines.push("Nobody can fight yet. Soldiers come from homes.".into());
    }
    if town.is_mustered() {
        let afield = counts(adventure, &town.soldiers_afield());
        lines.push(format!(
            "Called to arms: {afield}. They do no other work. Tap a squad on the map, \
             and then where it should stand."
        ));
    }
    lines.extend(town.marches().iter().map(|m| {
        let (city, who) = (
            &adventure.cities[m.city].name,
            counts(adventure, &m.soldiers),
        );
        let left = days_until(town, m.arrives);
        match m.back {
            false => format!("Marching on {city}: {who}. They arrive in {left}."),
            true => format!("Coming home from {city}: {who}, in {left}."),
        }
    }));
    lines.join("\n")
}

fn days_until(town: &Town, tick: u64) -> String {
    let left = tick.saturating_sub(town.ticks());
    days(left.div_ceil(content::TICKS_PER_DAY as u64) as i32)
}

/// Who is on the way, and who is here.
pub fn danger(town: &Town) -> String {
    let adventure = &town.rules().adventure;
    let mut all = Vec::new();
    if let Some(invasion) = town.under_attack() {
        let foes = town.squads().iter().filter(|s| s.foe && !s.leaving);
        let left: i32 = foes.map(|s| s.count).sum();
        let name = &adventure.invasions[invasion].name;
        all.push(format!("{name}: {left} are fighting in the town!"));
    }
    for (invasion, left) in town.threats() {
        let about = &adventure.invasions[invasion];
        let who = forces(adventure, &about.forces);
        let left = days(left as i32);
        all.push(format!("{} lands in {left}: {who}.", about.name));
    }
    all.join("\n")
}

/// Under what is said about a building.
pub fn building(town: &Town, id: u32) -> String {
    let Some(b) = town.building(id) else {
        return String::new();
    };
    let (kind, adventure) = (town.kind(b), &town.rules().adventure);
    let mut all = Vec::new();
    if let Some((troop, percent)) = kind.levels.get(b.level).and_then(|l| l.levy) {
        let (count, troop) = (b.people * percent / 100, &adventure.troops[troop]);
        all.push(format!("Gives {count} {} when called.", troop.name));
    }
    if let Some(d) = kind.defence.filter(|d| d.strength > 0) {
        all.push(format!(
            "Shoots at enemies up to {} tiles away, with a strength of {}.",
            d.reach, d.strength
        ));
    }
    if let Some(d) = kind.defence.filter(|_| adventure.war.is_some()) {
        all.push(format!("Its toughness is {}.", d.toughness));
    }
    let sound = town.soundness(id);
    if sound < 100 {
        all.push(format!("Under attack! {sound} of 100 still stands."));
    }
    all.join(" ")
}

pub fn squad(town: &Town, squad: &Squad) -> Said {
    let adventure = &town.rules().adventure;
    let troop = &adventure.troops[squad.troop];
    let who = format!("{} {}", squad.count, troop.name);
    if squad.foe {
        return Said::new(format!("Enemy: {who}"), &troop.text);
    }
    let does = match (squad.leaving, squad.post) {
        (true, _) => "They are on their way home.",
        (false, None) => "They go after any enemy. Tap a place for them to hold it instead.",
        (false, Some(post)) if post == squad.tile() => {
            "They hold this place, and fight whoever comes near. Tap another to move them."
        }
        (false, Some(_)) => "They are on their way to their place, and fight whoever comes near.",
    };
    Said::new(who, format!("{}\n{does}", troop.text).trim())
}

/// What is said about another city's army, or the town's own on its way there.
pub fn city(town: &Town, city: usize) -> Vec<String> {
    let adventure = &town.rules().adventure;
    let Some(army) = &adventure.cities[city].army else {
        return Vec::new();
    };
    let money = &adventure.rules.currency;
    if town.rules_city(city) {
        return vec![format!(
            "Your town rules it, and gets {} {money} a month.",
            army.tribute
        )];
    }
    let mut lines = vec![format!(
        "Its army: {}. {}. To march there takes {}.",
        forces(adventure, &army.forces),
        match army.walls {
            0 => "It has no walls".into(),
            walls => format!("Its walls have a toughness of {walls}"),
        },
        days(army.days),
    )];
    match town.marches().iter().find(|m| m.city == city) {
        Some(m) if !m.back => lines.push(format!(
            "Your soldiers arrive in {}.",
            days_until(town, m.arrives)
        )),
        Some(m) => lines.push(format!(
            "Your soldiers are home in {}.",
            days_until(town, m.arrives)
        )),
        None => lines.push(format!(
            "Free to march: {}.",
            counts(adventure, &town.soldiers_free())
        )),
    }
    lines
}

/// Who comes, when, and what can be done about it.
fn warning(town: &Town, about: &Invasion) -> Vec<String> {
    let adventure = &town.rules().adventure;
    let from = about.city.as_ref();
    let from = from.map(|c| format!(" from {}", words::name_of(&adventure.cities, c)));
    let landing = words::name_of(&adventure.map.landings, &about.landing);
    let mut lines = vec![format!(
        "{}{} on their way. They land at {landing} in {}.",
        forces(adventure, &about.forces),
        from.unwrap_or_default(),
        days(about.days)
    )];
    lines.push(match town.mode_of(about) {
        Mode::City => "The battle is fought in the town. Call your soldiers to arms.".into(),
        Mode::Abstract => {
            "The battle is fought out of sight: soldiers at home, walls and towers count.".into()
        }
        Mode::Field => {
            let share = adventure.war.as_ref().map_or(0, |w| w.field.town);
            let town = match share {
                0 => "the town waits meanwhile",
                _ => "the town goes on meanwhile",
            };
            format!(
                "You lead the battle on a battlefield, and {town}. Soldiers at home, walls \
                 and towers count."
            )
        }
    });
    if let Some(tribute) = about.tribute {
        let money = &adventure.rules.currency;
        lines.push(format!(
            "They turn back for {tribute} {money}, paid under Army."
        ));
    }
    lines
}

fn fallen(ours: i32, theirs: i32) -> String {
    format!("Fallen: {ours} of yours, {theirs} of theirs.")
}

pub fn raid(town: &Town, invasion: usize, does: Raid) -> Said {
    let about = &town.rules().adventure.invasions[invasion];
    let lines = match does {
        Raid::Comes => {
            let mut lines = vec![about.text.clone()];
            lines.extend(warning(town, about));
            lines
        }
        Raid::Beaten { ours, theirs } => vec![
            "They are beaten back!".into(),
            fallen(ours, theirs),
            words::effects(town, &about.won),
        ],
        Raid::Wins { ours, theirs } => vec![
            "They have won, and leave with what they came for.".into(),
            fallen(ours, theirs),
            words::effects(town, &about.lost),
        ],
    };
    Said::new(&about.name, told(lines))
}

pub fn march(town: &Town, city: usize, won: bool, ours: i32, theirs: i32) -> Said {
    let adventure = &town.rules().adventure;
    let about = &adventure.cities[city];
    let army = about.army.as_ref();
    let (tribute, follows) = army.map_or((0, &[][..]), |a| {
        (a.tribute, if won { &a.won[..] } else { &a.lost[..] })
    });
    let money = &adventure.rules.currency;
    let end = match won {
        true => format!("Your soldiers have won. It pays {tribute} {money} a month from now on."),
        false => "Your soldiers were beaten back.".into(),
    };
    let lines = vec![end, fallen(ours, theirs), words::effects(town, follows)];
    Said::new(&about.name, told(lines))
}

fn told(mut lines: Vec<String>) -> String {
    lines.retain(|l| !l.is_empty());
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_soldiers_that_the_town_can_have_are_on_the_page() {
        let town = crate::new_town(crate::games().remove(6)).unwrap();
        let text = soldiers(&town);
        for (name, there) in [("Militia", true), ("Riders", true), ("Raiders", false)] {
            assert_eq!(text.contains(name), there, "{name}: {text}");
        }
    }
}
