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
                town.runs_short(good),
            ));
        }
    }
    let month = town.ticks() / rules.month as u64 + 1;
    // Read the calendar from the same recurring events that change farm output.
    let season = adventure
        .events
        .iter()
        .filter_map(|event| {
            let content::When::Month {
                month: start,
                every: Some(12),
            } = event.when
            else {
                return None;
            };
            if !matches!(event.id.as_str(), "akhet" | "peret" | "shemu")
                || start as u64 > (month - 1) % 12 + 1
            {
                return None;
            }
            Some((start, event.name.split('·').next()?.trim()))
        })
        .max_by_key(|&(start, _)| start);
    let date = season.map_or_else(
        || month.to_string(),
        |(_, name)| format!("{month} · {name}"),
    );
    all.push(total("Month", date, false));
    all
}

/// What this many workers are paid each month, to the nearest whole.
pub fn wages(town: &Town, workers: i32) -> i32 {
    (workers * town.rules().adventure.rules.wages + 5) / 10
}

pub fn capital(text: &str) -> String {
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
    if let Leaving::AskedArchive(op) = play.leaving {
        use crate::archive::{Op, SLOTS};
        return match op {
            Op::Save(i) => Said::new(
                format!("Overwrite {}?", SLOTS[i]),
                "The previous save in this slot will be lost.",
            ),
            Op::Delete(i) => Said::new(
                format!("Delete {}?", SLOTS[i]),
                "This removes the manual save. Your autosave stays.",
            ),
            Op::Load(i) => Said::new(
                format!("Load {}?", SLOTS[i]),
                "This replaces the autosave for the saved adventure. Any later progress in that town will be lost.",
            ),
            _ => unreachable!(),
        };
    }
    if play.leaving == Leaving::AskedReset {
        return Said::new(
            "Reset all progress?",
            "Erase all manual saves, autosaves and campaign progress here? This cannot be undone. Your imported adventures and settings will stay.",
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
            Ok(cost)
                if let Command::Road(tiles) = plan
                    && tiles.iter().any(|&t| town.water(t) && !town.is_road(t)) =>
            {
                Said::new(
                    "Bridge",
                    format!(
                        "{cost} {currency} total. Gold marks the timber deck. Ships can pass underneath."
                    ),
                )
            }
            Ok(_)
                if let Command::Remove(tiles) = plan
                    && town.bridge_removal(tiles).iter().any(|&t| town.bridge(t)) =>
            {
                Said::new(
                    "Remove bridge",
                    "Clearing a deck or its approach removes the entire span marked in red.",
                )
            }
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
            Ok(cost)
                if let Some((kind, at)) = play.planned_building()
                    && let Some(t) = place::required_ground(town, kind) =>
            {
                let n = town.rules().kinds[kind].size;
                let count = place::coverage(town, kind, at);
                Said::new(
                    title,
                    format!(
                        "{cost} {currency}. {count}/{} tiles on {}.{touching}",
                        n * n,
                        adventure.terrain[t].name
                    ),
                )
            }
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
        let mut said = super::army::squad(town, squad);
        if let Some(heard) = &play.heard {
            said.text = format!("“{}”\n{}", heard.text, said.text);
        }
        return said;
    }
    if let Some(heard) = &play.heard {
        let name = &adventure.walkers[heard.kind].name;
        return Said::new(name, format!("“{}”", heard.text));
    }
    if let Some(state) = play.selected.and_then(|id| super::panel::state(town, id)) {
        return Said::new(state.title, state.text);
    }
    match play.tool {
        Tool::Look if play.menu.is_some() => Said::default(),
        Tool::Look if town.buildings().next().is_none() => Said::new(name, &adventure.description),
        Tool::Look => Said::default(),
        Tool::Road => {
            let about = match unlinked(town).count() {
                0 => format!(
                    "Drag a road straight from bank to bank to build a bridge. Each water tile costs {} {currency}.",
                    town.rules().adventure.rules.road_cost * sim::town::BRIDGE_COST
                ),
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
                cost += &format!(" + {} {currency} a month in wages", wages(town, b.jobs));
            }
            if let Some(site) = &b.site {
                let goods: Vec<_> = site
                    .goods
                    .iter()
                    .map(|g| format!("{} {}", g.amount, name_of(&adventure.goods, &g.good)))
                    .collect();
                cost += &format!(", and {} from the stores", goods.join(", "));
                if site.crew > 0 {
                    cost += &format!(
                        ". {} builders, {} {currency} per month at full staffing",
                        site.crew,
                        wages(town, site.crew)
                    );
                }
                if site.days > 0 {
                    cost += &format!(". Three phases, {} work days", site.days);
                }
            }
            let mut about = format!("{cost}. {}\n{ground}", b.description);
            if let Some(batch) = super::economy::batch(adventure, kind) {
                about.push('\n');
                about.push_str(&batch);
            }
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
        Some(t) => {
            let n = town.rules().kinds[kind].size;
            format!(
                "Blue marks {}. Cover at least one tile with a clear, level {n}×{n} plot. More gives higher output.",
                adventure.terrain[t].name
            )
        }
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
    if let Some((held, required)) = town.streak()
        && held < required
        && reached.iter().all(|(have, want)| have >= want)
    {
        return format!(
            "Episode {} · Hold {held}/{required} days",
            town.chapter() + 1
        );
    }
    let met = reached.iter().filter(|(have, want)| have >= want).count();
    let goals = match reached.len() {
        0 => String::new(),
        all => format!("{met} of {all} goals"),
    };
    let chapters = town.rules().adventure.chapters.len();
    if chapters == 0 {
        return goals;
    }
    let chapter = format!("Episode {} of {}", town.chapter() + 1, chapters + 1);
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
    let streak = town
        .streak()
        .filter(|(have, _)| going_on && *have == 0)
        .map(|(_, need)| format!("Hold all goals for {need} days"));
    let mastery = name.and_then(|c| c.mastery.as_ref()).map(|goal| {
        let line = goal_lines(town, std::slice::from_ref(goal));
        format!("Optional mastery · {}", line[0].0)
    });
    let parts = [
        end,
        streak,
        mastery,
        town.colony()
            .map(|island| island.name.clone())
            .or_else(|| name.map(|c| c.name.clone())),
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
    counted(worded(town, town.goals(), town.reached()))
}

/// The same for any others.
pub fn goal_lines(town: &Town, goals: &[Goal]) -> Vec<(String, f32)> {
    counted(worded(town, goals, town.measure(goals)))
}

/// Goals before anything is done for them.
pub fn wanted(town: &Town, goals: &[Goal]) -> Vec<String> {
    let all = worded(town, goals, town.measure(goals)).into_iter();
    let line = |(_, want, what): (i32, i32, String)| match want {
        1 => capital(&what),
        want => format!("{want} {what}"),
    };
    all.map(line).collect()
}

/// How far each has come, in words and as a part of one.
fn counted(all: Vec<(i32, i32, String)>) -> Vec<(String, f32)> {
    let line = |(have, want, what): (i32, i32, String)| {
        let done = (have as f32 / want.max(1) as f32).clamp(0.0, 1.0);
        (format!("{have} of {want} {what}"), done)
    };
    all.into_iter().map(line).collect()
}

pub fn name_of<'a, T: content::Named>(list: &'a [T], id: &str) -> &'a str {
    content::find(list, id).map_or("", |i| list[i].name())
}

fn worded(town: &Town, goals: &[Goal], reached: Vec<(i32, i32)>) -> Vec<(i32, i32, String)> {
    let adventure = &town.rules().adventure;
    let parts = goals.iter().zip(reached);
    let parts = parts.map(|(goal, (have, want))| {
        let what = match goal {
            Goal::People { .. } => "people".into(),
            Goal::Money { .. } => adventure.rules.currency.clone(),
            Goal::Residents {
                building, level, ..
            }
            | Goal::Homes {
                building, level, ..
            } => {
                let found = content::find(&adventure.buildings, building);
                let home = found.and_then(|b| adventure.buildings[b].home.as_ref());
                let level = home.and_then(|h| h.levels.get(*level));
                let unit = if matches!(goal, Goal::Residents { .. }) {
                    "residents in"
                } else {
                    "homes at"
                };
                format!("{unit} {} or better", level.map_or("", |l| &l.name))
            }
            Goal::Exported { good, .. } => format!("{} exported", name_of(&adventure.goods, good)),
            Goal::Produced { good, .. } => {
                format!("{} made this chapter", name_of(&adventure.goods, good))
            }
            Goal::Working { building, .. } => {
                format!("fully staffed {}", name_of(&adventure.buildings, building))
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
            Goal::Served { service, .. } => {
                format!(
                    "residents receiving {}",
                    name_of(&adventure.services, service)
                )
            }
            Goal::Shipments { city, .. } => {
                format!(
                    "deliveries from {} this chapter",
                    name_of(&adventure.cities, city)
                )
            }
            Goal::TradeSurplus { city, .. } => {
                format!(
                    "{} net trade with {} this chapter",
                    adventure.rules.currency,
                    name_of(&adventure.cities, city)
                )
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
        (have, want, what)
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
    let new: Vec<_> = super::economy::order(adventure)
        .into_iter()
        .filter(|&k| town.rules().kinds[k].chapter == chapter + 1)
        .map(|k| adventure.buildings[k].name.as_str())
        .collect();
    if !new.is_empty() {
        lines.push(format!("New to build: {}", new.join(", ")));
    }
    lines.retain(|l| !l.is_empty());
    let title = format!("Episode {}: {}", chapter + 2, begun.name);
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

pub fn why(town: &Town, b: &Building, status: Status) -> String {
    let adventure = &town.rules().adventure;
    let good = |good: usize| &adventure.goods[good].name;
    let text = match status {
        Status::Constructing { remaining } => {
            return format!("All supplies delivered. {remaining} days of work left at full speed.");
        }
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
        Status::NoRoad => "Connect this building to the road into town.",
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
                    format!("Needs {what} to grow. The {from} reached this home empty-handed.")
                }
                (false, false) => format!("Needs {what} to grow. Check the route from the {from}."),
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
        Status::Thriving => "This home has reached its highest level.",
        Status::Closed => "Closed by you, so nobody works here.",
        Status::NoWorkers => "No workers here. Check staffing and available labour.",
        Status::FewWorkers => "Short of workers, so it runs slowly.",
        Status::NoIngredient(id) => {
            let route = super::economy::route(town, id, false);
            if let Some(k) = route.missing(town) {
                return format!(
                    "Waiting for {}. Build a {} on this road.",
                    good(id),
                    adventure.buildings[k].name.to_lowercase()
                );
            }
            let source = route.steps.last().map(|&k| &adventure.buildings[k].name);
            return match source {
                Some(name) => format!(
                    "Waiting for {}. Check the road and cart from the {}.",
                    good(id),
                    name.to_lowercase()
                ),
                None => format!("Waiting for {}.", good(id)),
            };
        }
        Status::NowhereToSend(id) => {
            let takers: Vec<_> = town
                .rules()
                .kinds
                .iter()
                .enumerate()
                .filter(|(k, b)| town.is_known(*k) && b.takes[id])
                .map(|(k, _)| adventure.buildings[k].name.to_lowercase())
                .collect();
            if takers.is_empty() {
                return format!("No building can take {} yet.", good(id));
            }
            return format!(
                "No delivery point for {}. Check roads and workers at the {}.",
                good(id),
                takers.join(" or ")
            );
        }
        Status::StoresFull(id) => return format!("Everywhere that takes {} is full.", good(id)),
        Status::NothingToHandOut => "Out of stock. Check supplies and the road to storage.",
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
            // This empty town never reaches later chapters or attracts settlers.
            let adventure = &town.rules().adventure;
            let scheduled = adventure.events.iter().any(|event| {
                event.chapter.is_none()
                    && matches!(event.when, content::When::Month { month: 1..=24, .. })
            });
            assert_eq!(!told.is_empty(), scheduled, "{}", adventure.name);
        }
    }

    #[test]
    fn goals_are_told_in_words() {
        let mut town = crate::new_town(crate::games().remove(0)).unwrap();
        crate::demo::run(&mut town, 10_000);
        let goals = goals(&town);
        let homes = goals.iter().find(|(text, _)| text.contains("Courtyard"));
        assert!(
            homes
                .unwrap()
                .0
                .ends_with("of 5 homes at Courtyard house or better")
        );
        assert!(goals.iter().all(|(_, done)| (0.0..=1.0).contains(done)));
    }
}
