//! What the interface says about the town, in the adventure's own words.

use content::{Adventure, Effect, Goal};
use sim::Status;
use sim::events::{News, Omen, Telling};
use sim::rules::Need;
use sim::town::{Building, Command, Outcome, Tile, Town};

use crate::place::{self, Beside};
use crate::play::{Leaving, Play, Tool, explain, unlinked};

/// A heading, and what there is to say under it. Either may be empty.
#[derive(Default, Debug, PartialEq)]
pub struct Said {
    pub title: String,
    pub text: String,
}

impl Said {
    pub fn new(title: impl Into<String>, text: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            text: text.into(),
        }
    }
}

/// One of the numbers along the top.
pub struct Total {
    pub name: String,
    pub amount: String,
    /// Holding the town back.
    pub short: bool,
}

/// Money, people, and every good that some building stores.
pub fn totals(town: &Town) -> Vec<Total> {
    let rules = town.rules();
    let adventure = &rules.adventure;
    let (workers, jobs) = town.labour();
    let total = |name: &str, amount: String, short: bool| Total {
        name: name.into(),
        amount,
        short,
    };
    let (money, left) = (town.money(), town.books().left());
    let mut all = vec![
        total(&adventure.rules.currency, money.to_string(), money < 0),
        total("A month", format!("{left:+}"), left < 0),
        total("People", town.people().to_string(), false),
        total("Workers", workers.to_string(), workers < jobs),
        total("Jobs", jobs.to_string(), false),
    ];
    if let Some(mood) = town.mood() {
        all.push(total("Mood", mood.to_string(), !town.draws_settlers()));
    }
    for (good, g) in adventure.goods.iter().enumerate() {
        if rules.kinds.iter().any(|k| k.stores[good]) {
            all.push(total(
                &capital(&g.name),
                town.stored(good).to_string(),
                runs_short(town, good),
            ));
        }
    }
    let month = town.ticks() / rules.month as u64 + 1;
    all.push(total("Month", month.to_string(), false));
    all
}

/// Homes use more than is made, and less than a month of it is in store.
fn runs_short(town: &Town, good: usize) -> bool {
    let eaten = town.eaten(good);
    eaten > town.harvest(good) && eaten > town.stored(good)
}

/// Of the goods this building deals in, how much homes use and how much is made.
fn balance(town: &Town, b: &Building) -> String {
    let (kind, adventure) = (town.kind(b), &town.rules().adventure);
    let goods = adventure.goods.iter().enumerate();
    let deals = goods.filter(|&(g, _)| !kind.is_home() && kind.room[g] > 0);
    let each = deals.filter_map(|(g, about)| {
        let (eaten, made) = (town.eaten(g), town.harvest(g));
        (eaten > 0).then(|| format!("{eaten} {} ({made} made)", about.name))
    });
    let each: Vec<_> = each.collect();
    match each.is_empty() {
        true => String::new(),
        false => format!("Homes use, a month: {}.", each.join(", ")),
    }
}

/// What this many workers are paid each month, to the nearest whole.
pub fn wages(town: &Town, workers: i32) -> i32 {
    (workers * town.rules().adventure.rules.wages + 5) / 10
}

fn capital(text: &str) -> String {
    let mut letters = text.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(letters).collect()
}

/// The plan's cost or problem, what is selected, or how to use the tool.
pub fn message(play: &Play, town: &Town) -> Said {
    let adventure = &town.rules().adventure;
    let currency = &adventure.rules.currency;
    let name = &adventure.name;
    if play.leaving == Leaving::Asked {
        return Said::new(
            "Start again?",
            "This gives up your town and begins a new one. It cannot be brought back.",
        );
    }
    if play.leaving == Leaving::AskedRemove {
        return Said::new(
            format!("Remove {name}?"),
            "Your town in it goes too. The town cannot be brought back.",
        );
    }
    if play.shopping {
        return Said::new("", "");
    }
    if play.choosing {
        let about = format!("{}\nEvery game keeps its own town.", adventure.description);
        return Said::new(name, about);
    }
    if let Some(notice) = &play.notice {
        return Said::new("", notice);
    }
    if let Some(Command::Row(kind, tiles)) = &play.plan {
        let title = &adventure.buildings[*kind].name;
        return match town.check(&Command::Row(*kind, tiles.clone())) {
            Ok(cost) => Said::new(
                title,
                format!(
                    "{}, for {cost} {currency}. Drag from them to add more, or tap a tile to \
                     add it or leave it out. Roads stay open, for a gate.",
                    tiles.len()
                ),
            ),
            Err(refusal) => Said::new(title, explain(refusal, adventure)),
        };
    }
    if let Some(plan) = &play.plan {
        let built = play.planned_building().map(|(kind, _)| kind);
        let round = built.is_some_and(|kind| town.rules().kinds[kind].round.is_some());
        let title = built.map_or("", |kind| &adventure.buildings[kind].name);
        let appeal = play.planned_building().and_then(|(kind, at)| {
            let kind = &town.rules().kinds[kind];
            let homes = kind.is_home() && kind.minds_appeal();
            homes.then(|| town.appeal_at(at, kind.size))
        });
        let touching = play
            .planned_building()
            .map_or(String::new(), |(kind, at)| touching(town, kind, at));
        return match town.check(plan) {
            Ok(cost) if let Some(appeal) = appeal => Said::new(
                title,
                format!("{cost} {currency}.{touching} The appeal here is {appeal}."),
            ),
            Ok(cost) if play.draft().is_some() => Said::new(
                "Road",
                format!(
                    "{cost} {currency}. Drag a ring to move that end, or the road to bend it. \
                     Tap elsewhere to lead it on, drag there to look around."
                ),
            ),
            Ok(0) => Said::new(title, "Tap Confirm to do it."),
            Ok(cost) if round => Said::new(
                title,
                format!("{cost} {currency}.{touching} Blue ground: where its walker goes."),
            ),
            Ok(cost) if built.is_some() => {
                Said::new(title, format!("{cost} {currency}.{touching}"))
            }
            Ok(cost) => Said::new(title, format!("{cost} {currency}")),
            Err(refusal) => Said::new(title, explain(refusal, adventure)),
        };
    }
    if let Some(who) = play.who {
        return super::far::about(town, who);
    }
    if play.page.is_some() {
        return Said::default();
    }
    let squad = town.squads().iter().find(|s| Some(s.id) == play.squad);
    if let Some(squad) = squad {
        return super::army::squad(town, squad);
    }
    if let Some(mut said) = play.selected.and_then(|id| describe(town, id)) {
        let ways = crate::trips::words(town, &play.trips);
        if !ways.is_empty() {
            said.text += &format!("\n{ways}");
        }
        return said;
    }
    match play.tool {
        Tool::Look if play.menu.is_some() => Said::default(),
        Tool::Look if town.buildings().next().is_none() => Said::new(name, &adventure.description),
        Tool::Look => Said::default(),
        Tool::Road => {
            let about = match unlinked(town).count() {
                0 => "Drag to lay a road, or tap where it starts. You can change it before it is built.".into(),
                1 => "No road reaches the building in orange. Tap it to lead one there.".into(),
                n => format!(
                    "No road reaches the {n} buildings in orange. Tap one to lead a road there."
                ),
            };
            Said::new("Road", about)
        }
        Tool::Clear => Said::new("Clear", "Tap or drag over what to clear."),
        Tool::Roadblock => Said::new(
            "Roadblock",
            "Tap a road. Walkers on a round turn back there.",
        ),
        Tool::Build(kind) => {
            let b = &adventure.buildings[kind];
            let (price, ground) = (town.price(kind), needs_ground(town, kind));
            let mut cost = format!("{price} {currency}");
            if wages(town, b.jobs) > 0 {
                cost += &format!(", and wages of {} a month", wages(town, b.jobs));
            }
            if let Some(site) = &b.site {
                let goods: Vec<_> = site
                    .goods
                    .iter()
                    .map(|g| format!("{} {}", g.amount, name_of(&adventure.goods, &g.good)))
                    .collect();
                cost += &format!(", and {} from the stores", goods.join(", "));
            }
            let mut about = format!("{cost}. {}\n{ground}", b.description);
            if town.rules().kinds[kind].minds_appeal() {
                about += " Green ground has appeal, red ground repels.";
            }
            Said::new(&b.name, about)
        }
    }
}

/// What a building would have beside it, each part after a space.
fn touching(town: &Town, kind: usize, at: Tile) -> String {
    let edge = place::edge(town, kind, at);
    let mut said = String::new();
    if edge.iter().any(|e| e.2 == Beside::Road) {
        said += " Beside the road.";
    } else if town.rules().kinds[kind].needs_road() {
        let mut steps = town.doorsteps(kind, at).into_iter();
        said += match steps.any(|t| town.is_joined(t)) {
            true => " Close enough to the road.",
            false => " No road reaches it here yet.",
        };
    }
    let mut next: Vec<u32> = Vec::new();
    for (_, _, beside) in edge {
        if let Beside::Building(id) = beside
            && !next.contains(&id)
        {
            next.push(id);
        }
    }
    match next.len() {
        0 => {}
        1 => said += " Touching 1 building.",
        n => said += &format!(" Touching {n} buildings."),
    }
    said
}

fn needs_ground(town: &Town, kind: usize) -> String {
    let adventure = &town.rules().adventure;
    let needs_road = town.rules().kinds[kind].needs_road();
    let makes = adventure.buildings[kind].makes.as_ref();
    let id = makes.and_then(|m| m.terrain.as_ref());
    let terrain = id.and_then(|id| content::find(&adventure.terrain, id));
    match terrain {
        _ if town.rules().kinds[kind].is_gate() => {
            "Tap a road. Your people pass, and enemies have to break it.".into()
        }
        _ if crate::play::in_rows(town, kind) => "Drag to lay a row of them.".into(),
        Some(t) => format!("Tap some {} beside a road.", adventure.terrain[t].name),
        None if !needs_road => "Tap any free place.".into(),
        None => "Tap a place beside a road.".into(),
    }
}

/// What the adventure suggests doing next.
pub fn hint(town: &Town) -> String {
    let hints = town.hints();
    let shown = town.hint().map(|h| (h + 1, &hints[h].text));
    shown.map_or_else(String::new, |(n, text)| {
        format!("{n} of {}: {text}", hints.len())
    })
}

/// How the town stands: its chapter, how many goals are met, or how it ended.
pub fn standing(town: &Town) -> String {
    let reached = town.reached();
    let met = reached.iter().filter(|(have, want)| have >= want).count();
    let goals = match reached.len() {
        0 => String::new(),
        all => format!("{met} of {all} goals"),
    };
    let chapters = town.rules().adventure.chapters.len();
    if chapters == 0 {
        return goals;
    }
    let chapter = format!("Chapter {} of {}", town.chapter() + 1, chapters + 1);
    match goals.is_empty() {
        true => chapter,
        false => format!("{chapter}, {goals}"),
    }
}

/// The level the player chose.
pub fn level(town: &Town) -> Option<&str> {
    town.rules().difficulty().map(|d| d.name.as_str())
}

/// What to add under the goals: the chapter's name, the time left, or the end,
/// and any homes in trouble.
pub fn remark(town: &Town) -> String {
    let end = match town.outcome() {
        Outcome::Won => Some("You have met every goal! Play on as long as you like".to_string()),
        Outcome::Lost => {
            let why = town.ruin().map_or("Time has run out.", |r| &r.text);
            Some(format!("{why} Start again, or play on as long as you like"))
        }
        Outcome::Open => None,
    };
    let going_on = end.is_none();
    let name = town.later_chapter().filter(|_| going_on);
    let left = town.months_left().filter(|_| going_on);
    let slipping = match town.homes_about_to_shrink().count() {
        0 => None,
        1 => Some("1 home is about to shrink. Tap the red one to see why".to_string()),
        n => Some(format!(
            "{n} homes are about to shrink. Tap a red one to see why"
        )),
    };
    let parts = [
        end,
        name.map(|c| c.name.clone()),
        left.map(|m| format!("Months left: {m}")),
        level(town)
            .filter(|_| going_on)
            .map(|l| format!("Difficulty: {l}")),
        (town.money() < 0).then(|| "In debt: nothing can be bought".to_string()),
        slipping,
    ];
    let mut parts: Vec<_> = parts.into_iter().flatten().collect();
    // Whole sentences end like one.
    if parts.iter().any(|p| p.contains(". ") || p.contains('!')) {
        parts.push(String::new());
    }
    parts.join(". ").trim_end().to_string()
}

/// Each goal in words, and how much of it is done, from 0 to 1.
pub fn goals(town: &Town) -> Vec<(String, f32)> {
    worded(town, town.goals(), town.reached())
}

/// The same for any others.
pub fn goal_lines(town: &Town, goals: &[Goal]) -> Vec<(String, f32)> {
    worded(town, goals, town.measure(goals))
}

pub fn name_of<'a, T: content::Named>(list: &'a [T], id: &str) -> &'a str {
    content::find(list, id).map_or("", |i| list[i].name())
}

fn worded(town: &Town, goals: &[Goal], reached: Vec<(i32, i32)>) -> Vec<(String, f32)> {
    let adventure = &town.rules().adventure;
    let parts = goals.iter().zip(reached);
    let parts = parts.map(|(goal, (have, want))| {
        let what = match goal {
            Goal::People { .. } => "people".into(),
            Goal::Money { .. } => adventure.rules.currency.clone(),
            Goal::Homes {
                building, level, ..
            } => {
                let found = content::find(&adventure.buildings, building);
                let home = found.and_then(|b| adventure.buildings[b].home.as_ref());
                let level = home.and_then(|h| h.levels.get(*level));
                format!("at {} or better", level.map_or("", |l| &l.name))
            }
            Goal::Stored { good, .. } => {
                let good = content::find(&adventure.goods, good);
                format!("{} stored", good.map_or("", |g| &adventure.goods[g].name))
            }
            Goal::Buildings { building, .. } => {
                let kind = content::find(&adventure.buildings, building);
                kind.map_or(String::new(), |k| adventure.buildings[k].name.clone())
            }
            Goal::Favour { god, .. } => {
                format!("favour with {}", name_of(&adventure.gods, god))
            }
            Goal::Hero { hero } => {
                format!("{} in the town", name_of(&adventure.heroes, hero))
            }
            Goal::Beaten { monster, .. } => {
                format!("{} beaten", name_of(&adventure.monsters, monster))
            }
            Goal::Soldiers { troop, .. } => {
                format!("{} to call on", name_of(&adventure.troops, troop))
            }
            Goal::Repelled { invasion, .. } => {
                format!("{} beaten back", name_of(&adventure.invasions, invasion))
            }
            Goal::Ruled { city } => {
                format!("{} ruled by the town", name_of(&adventure.cities, city))
            }
            Goal::Joined { city } => {
                let found = content::find(&adventure.cities, city);
                let city = found.map(|c| &adventure.cities[c]);
                let does = match city.is_some_and(|c| c.founding.is_some()) {
                    true => "founded",
                    false => "trading with the town",
                };
                format!("{} {does}", city.map_or("", |c| &c.name))
            }
        };
        let done = (have as f32 / want.max(1) as f32).clamp(0.0, 1.0);
        (format!("{have} of {want} {what}"), done)
    });
    parts.collect()
}

/// What happened or is asked, in the creator's words, and then what it does,
/// so that nothing happens behind the player's back.
pub fn news(town: &Town, news: News) -> Said {
    let adventure = &town.rules().adventure;
    let (event, what) = match news {
        News::Event { event, what } => (&adventure.events[event], what),
        News::Chapter { chapter } => return begun(town, chapter),
        News::Hazard { hazard, kind } => return super::threats::news(town, hazard, kind),
        News::Invasion { invasion, does } => return super::army::raid(town, invasion, does),
        News::March {
            city,
            won,
            ours,
            theirs,
        } => return super::army::march(town, city, won, ours, theirs),
        News::Monster { monster, does } => {
            let about = &adventure.monsters[monster];
            let text = match does {
                Omen::Comes => [
                    about.text.clone(),
                    "It has come into the town, and wrecks buildings.".into(),
                    beaten_by(adventure, monster),
                ]
                .join("\n"),
                Omen::Leaves => "It has had enough, and has left the town.".into(),
                Omen::Beaten => "It is beaten! The town is safe from it.".into(),
            };
            return Said::new(&about.name, text.trim());
        }
    };
    let mut lines = vec![event.text.clone()];
    let mut add = |before: &str, effects: &[Effect]| {
        let all: Vec<_> = effects.iter().map(|e| effect(town, e)).collect();
        if !all.is_empty() {
            lines.push(format!("{before}{}", all.join(". ")));
        }
    };
    match (what, &event.ask) {
        (Telling::Asks { until }, Some(ask)) => {
            add("If you agree: ", &event.effects);
            add("If you refuse: ", &ask.refused);
            let ticks = until.saturating_sub(town.ticks());
            let days = ticks.div_ceil(content::TICKS_PER_DAY as u64);
            lines.push(format!("Days to answer: {days}"));
            if let Err(refusal) = town.check(&Command::Answer(true)) {
                lines.push(explain(refusal, adventure));
            }
        }
        (Telling::Late, Some(ask)) => {
            lines = vec!["You did not answer in time.".into()];
            let all: Vec<_> = ask.refused.iter().map(|e| effect(town, e)).collect();
            lines.extend((!all.is_empty()).then(|| all.join(". ")));
        }
        _ => add("", &event.effects),
    }
    lines.retain(|l| !l.is_empty());
    Said::new(&event.name, lines.join("\n"))
}

/// The chapter's words, what it does, and what can be built from now on.
fn begun(town: &Town, chapter: usize) -> Said {
    let adventure = &town.rules().adventure;
    let begun = &adventure.chapters[chapter];
    let mut lines = vec![begun.text.clone()];
    let done: Vec<_> = begun.effects.iter().map(|e| effect(town, e)).collect();
    lines.push(done.join(". "));
    let kinds = adventure.buildings.iter().zip(&town.rules().kinds);
    let new = kinds.filter(|(_, k)| k.chapter == chapter + 1);
    let new: Vec<_> = new.map(|(b, _)| b.name.as_str()).collect();
    if !new.is_empty() {
        lines.push(format!("New to build: {}", new.join(", ")));
    }
    lines.retain(|l| !l.is_empty());
    let title = format!("Chapter {}: {}", chapter + 2, begun.name);
    Said::new(title, lines.join("\n"))
}

/// Which heroes can, and whether anyone can.
pub fn beaten_by(adventure: &Adventure, monster: usize) -> String {
    let heroes = adventure.monsters[monster].heroes.iter();
    let names: Vec<_> = heroes.map(|h| name_of(&adventure.heroes, h)).collect();
    match names.is_empty() {
        true => "No hero can beat it.".into(),
        false => format!("Can be beaten by: {}", names.join(", ")),
    }
}

/// What they do, one after the other.
pub fn effects(town: &Town, effects: &[Effect]) -> String {
    let all: Vec<_> = effects.iter().map(|e| effect(town, e)).collect();
    all.join(". ")
}

fn effect(town: &Town, effect: &Effect) -> String {
    let adventure = &town.rules().adventure;
    let names = |ids: &[String]| {
        let found = ids
            .iter()
            .filter_map(|b| content::find(&adventure.buildings, b));
        let names: Vec<_> = found
            .map(|b| adventure.buildings[b].name.as_str())
            .collect();
        names.join(", ")
    };
    let lasting = |months: &i32| match months {
        1 => "for a month".into(),
        n => format!("for {n} months"),
    };
    let signed = |amount: &i32, what: &str| match amount {
        0.. => format!("+{amount} {what}"),
        _ => format!("{amount} {what}"),
    };
    match effect {
        Effect::Money { amount } => signed(amount, &adventure.rules.currency),
        Effect::Goods { good, amount } => {
            let good = content::find(&adventure.goods, good);
            signed(amount, good.map_or("", |g| &adventure.goods[g].name))
        }
        Effect::Output {
            buildings,
            percent,
            months,
        } => format!(
            "{} at {percent}% of the usual speed {}",
            names(buildings),
            lasting(months)
        ),
        Effect::Price {
            buildings,
            percent,
            months,
        } => format!(
            "{} at {percent}% of the usual price {}",
            names(buildings),
            lasting(months)
        ),
        Effect::Settlers { people } => {
            format!("Up to {people} settlers, if there are homes with room")
        }
        Effect::Favour { god, change } => {
            let god = name_of(&adventure.gods, god);
            signed(change, &format!("favour with {god}"))
        }
        Effect::Standing { city, change } => {
            let city = name_of(&adventure.cities, city);
            signed(change, &format!("standing with {city}"))
        }
        Effect::Monster { monster } => {
            format!(
                "{} comes to the town",
                name_of(&adventure.monsters, monster)
            )
        }
        Effect::Invasion { invasion } => {
            let name = name_of(&adventure.invasions, invasion);
            format!("{name} sets out against the town")
        }
        Effect::Wreck { buildings } => match buildings {
            1 => "1 building is wrecked".into(),
            n => format!("{n} buildings are wrecked"),
        },
        Effect::Mood { change } => signed(change, "mood"),
        Effect::Leave { percent } => format!("{percent} of 100 people move away"),
        Effect::Strike { hazard, buildings } => {
            let hazard = name_of(&adventure.hazards, hazard);
            match buildings {
                1 => format!("{hazard} in 1 building"),
                n => format!("{hazard} in {n} buildings"),
            }
        }
    }
}

/// What it is, what it holds, and what it is waiting for.
fn describe(town: &Town, id: u32) -> Option<Said> {
    let b = town.building(id)?;
    let adventure = &town.rules().adventure;
    let kind = town.kind(b);
    let about = &adventure.buildings[b.kind];
    let level = about.home.as_ref().map(|home| &home.levels[b.level]);
    let title = level.map_or(&about.name, |level| &level.name);
    if !town.is_built(id) {
        return Some(Said::new(title, why(town, b, town.status(id)?)));
    }
    let mut facts = Vec::new();
    if level.is_some() {
        let room = kind.levels[b.level].room;
        facts.push(format!("{} of {room} people", b.people));
        let leaving = town.crowded_out(id);
        if leaving > 0 {
            facts.push(format!("{leaving} moving out"));
        }
    } else if kind.jobs > 0 {
        facts.push(format!("{} of {} workers", b.workers, kind.jobs));
        if wages(town, b.workers) > 0 {
            let currency = &adventure.rules.currency;
            facts.push(format!("wages {} {currency}", wages(town, b.workers)));
        }
    }
    for (good, g) in adventure.goods.iter().enumerate() {
        let wanted = kind.levels[..kind.levels.len().min(b.level + 2)].iter();
        let wanted = wanted.flat_map(|l| &l.needs);
        let wanted = wanted
            .into_iter()
            .any(|n| matches!(n, Need::Good(g, _) if *g == good));
        if b.stock[good] > 0 || wanted || !kind.is_home() && kind.room[good] > 0 {
            facts.push(format!("{} {}", g.name, b.stock[good]));
        }
    }
    let output = town.output(b.kind);
    if kind.makes.is_some() && output != 100 {
        facts.push(format!("at {output}% of the usual speed"));
    }
    if kind.is_home() && !town.taxed(b) && kind.levels[b.level].tax > 0 {
        facts.push("pays no tax".into());
    }
    if kind.is_home() && kind.minds_appeal() {
        facts.push(format!("appeal {}", town.appeal(b)));
    }
    if let Some(appeal) = kind.appeal {
        facts.push(format!("gives {:+} appeal", appeal.amount));
    }
    let mut lines = vec![
        capital(&facts.join(", ")),
        why(town, b, town.status(id)?),
        super::army::building(town, id),
        super::threats::risks(town, id),
        balance(town, b),
    ];
    lines.retain(|l| !l.is_empty());
    Some(Said::new(title, lines.join("\n")))
}

fn why(town: &Town, b: &Building, status: Status) -> String {
    let adventure = &town.rules().adventure;
    let good = |good: usize| &adventure.goods[good].name;
    let text = match status {
        Status::Unbuilt {
            good: id,
            missing,
            stored,
        } => {
            let wait = match stored {
                false => "There is none in the stores.",
                true => "It is brought from the stores.",
            };
            return format!("Being built. Needs {missing} more {}. {wait}", good(id));
        }
        Status::Struck { hazard, days } => {
            return super::threats::struck(adventure, hazard, days);
        }
        Status::NoRoad => "No road joins it to the way into town.",
        Status::AwaitingSettlers => "Waiting for settlers to arrive.",
        Status::Missing { need, passes } => {
            let what = match need {
                Need::Good(id, _) => good(id),
                Need::Service(service) => &adventure.services[service].name,
                Need::Appeal(_) => "appeal",
            };
            let from = bringers(adventure, need).join(" or ");
            return match (passes, from.is_empty()) {
                (true, _) => {
                    format!("Needs {what} to grow. The {from} comes by with none to spare.")
                }
                (false, false) => format!("Needs {what} to grow. No {from} serves this road."),
                (false, true) => format!("Needs {what} to grow, and nothing here provides it."),
            };
        }
        Status::Dull { has, needs } => {
            return format!(
                "Needs an appeal of {needs} to grow. {}",
                finer(adventure, has)
            );
        }
        Status::Slipping { need, days } => {
            let what = match need {
                Need::Good(id, _) if b.stock[id] > 0 => format!("more {}", good(id)),
                Need::Good(id, _) => good(id).clone(),
                Need::Service(service) => adventure.services[service].name.clone(),
                Need::Appeal(_) => "more appeal".into(),
            };
            let from = bringers(adventure, need).join(" or ");
            let from = match from.is_empty() {
                true => String::new(),
                false => format!(" The {from} has to come by in time."),
            };
            let days = match days {
                1 => "a day".to_string(),
                n => format!("{n} days"),
            };
            return format!("Needs {what}, or it shrinks in {days}.{from}");
        }
        Status::Low(id) => return format!("Needs more {} to grow.", good(id)),
        Status::Improving => "Has what it needs, and is about to grow.",
        Status::Thriving => "Thriving. This is as grand as it gets.",
        Status::Closed => "Closed by you, so nobody works here.",
        Status::NoWorkers => "Nobody to work here. More people are needed.",
        Status::FewWorkers => "Short of workers, so it runs slowly.",
        Status::NoIngredient(id) => return format!("Waiting for {}.", good(id)),
        Status::NowhereToSend(id) => {
            let takers = adventure.buildings.iter();
            let takers = takers.filter(|k| k.takes().any(|g| *g == adventure.goods[id].id));
            let takers: Vec<_> = takers.map(|k| k.name.to_lowercase()).collect();
            return format!(
                "No working {} to send {} to.",
                takers.join(" or "),
                good(id)
            );
        }
        Status::StoresFull(id) => return format!("Everywhere that takes {} is full.", good(id)),
        Status::NothingToHandOut => "Has nothing to hand out yet.",
        Status::Working if town.kind(b).jobs == 0 => "",
        Status::Working => "Working well.",
    };
    text.into()
}

/// What a player can do about a dull place.
fn finer(adventure: &Adventure, has: i32) -> String {
    let names = |better: bool| {
        let gives = |b: &&content::Building| b.appeal.map_or(0, |a| a.amount);
        let mut some: Vec<_> = adventure.buildings.iter().collect();
        some.retain(|b| gives(b) != 0 && (gives(b) > 0) == better);
        some.sort_by_key(|b| -gives(b).abs());
        let names: Vec<_> = some.iter().take(3).map(|b| b.name.to_lowercase()).collect();
        names.join(", ")
    };
    let (good, bad) = (names(true), names(false));
    let mut text = Vec::new();
    if !good.is_empty() {
        text.push(format!("More of it comes from: {good}."));
    }
    if has < 0 && !bad.is_empty() {
        text.push(format!("Better further away: {bad}."));
    }
    text.join(" ")
}

/// Buildings whose walkers bring this to homes.
pub fn bringers(adventure: &Adventure, need: Need) -> Vec<String> {
    let brings = |b: &&content::Building| {
        b.round.as_ref().is_some_and(|r| match need {
            Need::Good(id, _) => r.goods.contains(&adventure.goods[id].id),
            Need::Service(id) => r.services.contains(&adventure.services[id].id),
            Need::Appeal(_) => false,
        })
    };
    let all = adventure.buildings.iter().filter(brings);
    all.map(|b| b.name.to_lowercase()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn news_says_what_it_does() {
        for game in crate::games() {
            let mut town = crate::new_town(game).unwrap();
            let mut told = std::collections::BTreeSet::new();
            for _ in 0..24 * 800 {
                town.step();
                while let Some(n) = town.news() {
                    let Said { title, text } = news(&town, n);
                    assert!(!text.contains("  ") && !title.is_empty(), "{text}");
                    assert!(!text.is_empty(), "{title}");
                    told.insert(text);
                    assert!(town.apply(&Command::Answer(false)).is_ok());
                }
            }
            println!("{told:#?}");
            // Nothing happens in this one until people have come.
            assert!(told.is_empty() == (town.rules().adventure.name == "The Lion of the Hills"));
        }
    }

    #[test]
    fn every_building_in_a_working_town_explains_itself() {
        let mut town = crate::new_town(crate::games().remove(0)).unwrap();
        crate::demo::run(&mut town, 10_000);
        let mut seen = std::collections::BTreeSet::new();
        for (id, _) in town.buildings() {
            let Said { title, text } = describe(&town, id).unwrap();
            assert!(!title.is_empty() && !text.ends_with('\n'), "{text}");
            seen.insert(title + &text);
        }
        assert!(seen.len() > 8, "{seen:#?}");
        let goals = goals(&town);
        let homes = goals.iter().find(|(text, _)| text.contains("Courtyard"));
        assert!(
            homes
                .unwrap()
                .0
                .ends_with("of 5 at Courtyard house or better")
        );
        assert!(goals.iter().all(|(_, done)| (0.0..=1.0).contains(done)));
    }
}
