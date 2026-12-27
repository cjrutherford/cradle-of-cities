//! What the panel of a chosen building shows: how it is, what the player can do
//! about it, and the figures behind that.

use content::Adventure;
use sim::Status;
use sim::rules::{GoodId, Need};
use sim::town::{Building, Town};

use super::words::{self, capital, wages};
use super::{army, books, economy, threats};
use crate::play::{Action, Page, Tool};

/// How good or bad something is. Its words say so too, not only its colour.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tone {
    Good,
    #[default]
    Plain,
    /// The player has to see to it.
    Bad,
}

/// One line of a panel.
#[derive(Clone, Debug, PartialEq)]
pub enum Row {
    Heading(String),
    Meter {
        name: String,
        amount: String,
        /// From 0 to 1.
        part: f32,
        tone: Tone,
    },
    /// Something needed, whether it is there, and what more there is to say.
    Check {
        met: bool,
        name: String,
        more: String,
    },
    /// A name and what belongs to it.
    Pair(String, String),
    Text(String),
    /// A line of the books.
    Sum {
        name: String,
        amount: String,
        tone: Tone,
    },
    /// One value for each month, oldest first.
    Chart {
        name: String,
        now: String,
        values: Vec<i32>,
        /// Which ones.
        months: String,
    },
}

/// What a panel can show, one at a time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Now,
    Supply,
    Costs,
    Risks,
    About,
}

impl Tab {
    pub const ALL: [Tab; 5] = [Tab::Now, Tab::Supply, Tab::Costs, Tab::Risks, Tab::About];

    pub fn name(self) -> &'static str {
        match self {
            Tab::Now => "Now",
            Tab::Supply => "Supply",
            Tab::Costs => "Money",
            Tab::Risks => "Risks",
            Tab::About => "About",
        }
    }
}

/// How a building is, in a sentence or two.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub title: String,
    pub text: String,
    pub tone: Tone,
    /// Leads to what helps: what the button says, and does.
    pub remedy: Option<(String, Action)>,
}

pub fn state(town: &Town, id: u32) -> Option<State> {
    let (b, status) = (town.building(id)?, town.status(id)?);
    let adventure = &town.rules().adventure;
    let about = &adventure.buildings[b.kind];
    let level = about.home.as_ref().map(|home| &home.levels[b.level]);
    let mut state = State {
        title: level.map_or(&about.name, |level| &level.name).clone(),
        text: words::why(town, b, status),
        tone: tone(status),
        remedy: remedy(town, status),
    };
    if town.is_built(id) && state.tone != Tone::Bad {
        if let Some((hazard, _, _)) = threats::endangered(town, id).next() {
            let hazard = &adventure.hazards[hazard];
            let who = threats::keepers(adventure, &hazard.service);
            state.text = match who {
                Some(who) => format!("{} is close. No {who} comes by.", hazard.name),
                None => format!("{} is close.", hazard.name),
            };
            state.tone = Tone::Bad;
            state.remedy = hazard.service.as_ref().and_then(|s| {
                let service = content::find(&adventure.services, s)?;
                build(town, |k| serves(town, k, Need::Service(service)))
            });
        }
        let leaving = town.crowded_out(id);
        if leaving > 0 {
            state.text += &format!(" {leaving} have to move out.");
        }
    }
    if town.soundness(id) < 100 && town.under_attack().is_some() {
        state.text = "Under attack!".into();
        (state.tone, state.remedy) = (Tone::Bad, None);
    }
    state.text = state.text.trim().into();
    Some(state)
}

fn tone(status: Status) -> Tone {
    match status {
        Status::Improving | Status::Thriving | Status::Working => Tone::Good,
        Status::Constructing { .. } | Status::AwaitingSettlers | Status::Closed => Tone::Plain,
        // It wants more, but nothing is wrong.
        Status::Missing { .. } | Status::Dull { .. } | Status::Low(_) => Tone::Plain,
        Status::NothingToHandOut | Status::Unbuilt { stored: true, .. } => Tone::Plain,
        _ => Tone::Bad,
    }
}

/// The first kind that does this and that the story has come to.
fn build(town: &Town, does: impl Fn(usize) -> bool) -> Option<(String, Action)> {
    let mut kinds = 0..town.rules().kinds.len();
    let kind = kinds.find(|&k| town.is_known(k) && does(k))?;
    let name = &town.rules().adventure.buildings[kind].name;
    let build = Action::Tool(Tool::Build(kind));
    Some((format!("Build: {}", name.to_lowercase()), build))
}

fn serves(town: &Town, kind: usize, need: Need) -> bool {
    let round = town.rules().kinds[kind].round.as_ref();
    round.is_some_and(|r| match need {
        Need::Good(good, _) => r.goods.contains(&good),
        Need::Service(service) => r.services.contains(&service),
        Need::Appeal(_) => false,
    })
}

fn remedy(town: &Town, status: Status) -> Option<(String, Action)> {
    let kinds = &town.rules().kinds;
    let work = || Some(("Check staffing".to_string(), Action::Page(Page::Work)));
    let supply = |good: GoodId, stored: bool, delivery: bool| {
        if !delivery || town.stored(good) == 0 {
            let route = economy::route(town, good, stored);
            if let Some(missing) = route.missing(town) {
                return build(town, |k| k == missing);
            }
            if route.steps.iter().any(|&k| !town.has_working(k)) {
                return work();
            }
            if let Some(city) = route.import {
                return Some((format!("Trade with {city}"), Action::Page(Page::World)));
            }
        }
        if delivery {
            let delivers = |k| serves(town, k, Need::Good(good, 0));
            if !town.buildings().any(|(_, b)| delivers(b.kind)) {
                return build(town, delivers);
            }
        }
        // A complete chain can still be short of workers, stock or road access.
        // Do not prescribe another building just because a cart hasn't arrived.
        Some(("Check supply".into(), Action::Page(Page::Books)))
    };
    match status {
        Status::NoRoad => Some(("Lead a road here".into(), Action::Link)),
        Status::NoWorkers | Status::FewWorkers | Status::Closed => work(),
        Status::AwaitingSettlers if !town.draws_settlers() => work(),
        Status::Missing {
            need: Need::Good(good, _),
            passes,
        } => supply(good, true, !passes),
        Status::Slipping {
            need: Need::Good(good, _),
            ..
        } => supply(good, true, true),
        Status::Missing { passes: true, .. } => None,
        Status::Missing { need, .. } => build(town, |k| serves(town, k, need)),
        Status::Slipping {
            need: Need::Appeal(_),
            ..
        }
        | Status::Dull { .. } => {
            let gives = |k: &usize| kinds[*k].appeal.map_or(0, |a| a.amount);
            let all = (0..kinds.len()).filter(|&k| town.is_known(k));
            let best = all.filter(|k| gives(k) > 0).max_by_key(gives)?;
            build(town, |k| k == best)
        }
        Status::Slipping { need, .. } => build(town, |k| serves(town, k, need)),
        Status::NoIngredient(good) => supply(good, false, false),
        Status::Low(good)
        | Status::Unbuilt {
            good,
            stored: false,
            ..
        } => supply(good, true, false),
        Status::NowhereToSend(good) => build(town, |k| kinds[k].takes[good]),
        Status::StoresFull(good) => build(town, |k| kinds[k].stores[good]),
        _ => None,
    }
}

/// The tabs that have something to show for this building.
pub fn tabs(town: &Town, id: u32) -> Vec<Tab> {
    let all = Tab::ALL.into_iter();
    all.filter(|&t| !rows(town, id, t, &[]).is_empty() || t == Tab::Supply && deals(town, id))
        .collect()
}

fn deals(town: &Town, id: u32) -> bool {
    let kind = town.building(id).map(|b| town.kind(b));
    kind.is_some_and(|k| !k.is_home() && k.room.iter().any(|&r| r > 0))
}

/// `trips` are those of this building.
pub fn rows(town: &Town, id: u32, tab: Tab, trips: &[crate::trips::Trip]) -> Vec<Row> {
    let Some(b) = town.building(id) else {
        return Vec::new();
    };
    match tab {
        Tab::Now if !town.is_built(id) => site(town, id, b),
        Tab::Now if town.kind(b).is_home() => home(town, b),
        Tab::Now => workplace(town, id, b),
        Tab::Supply => supply(town, b, trips),
        Tab::Costs => costs(town, id, b),
        Tab::Risks => risks(town, id),
        Tab::About => about(town, b),
    }
}

pub fn meter(name: &str, has: i32, of: i32, tone: Tone) -> Row {
    Row::Meter {
        name: capital(name),
        amount: format!("{has} of {of}"),
        part: (has as f32 / of.max(1) as f32).clamp(0.0, 1.0),
        tone,
    }
}

/// What has been brought to a building site.
fn site(town: &Town, id: u32, b: &Building) -> Vec<Row> {
    let (Some(missing), Some(site)) = (town.site(id), &town.kind(b).site) else {
        return Vec::new();
    };
    let goods = town.rules().adventure.goods.iter().enumerate();
    let needed = goods.filter(|&(g, _)| site.goods[g] > 0);
    let row = |(g, good): (usize, &content::Good)| {
        meter(
            &good.name,
            site.goods[g] - missing[g],
            site.goods[g],
            Tone::Plain,
        )
    };
    let stage = town.construction(id).map(|(done, days)| {
        let name = match done * 3 / days {
            0 => "1/3 Foundations",
            1 => "2/3 Masonry",
            _ => "3/3 Finishing",
        };
        meter(name, done, days, Tone::Plain)
    });
    let jobs = town.positions(id, b);
    let crew = (jobs > 0).then(|| {
        meter(
            "Builders",
            b.workers,
            jobs,
            if b.workers < jobs {
                Tone::Bad
            } else {
                Tone::Plain
            },
        )
    });
    stage
        .into_iter()
        .chain(crew)
        .chain(needed.map(row))
        .collect()
}

fn home(town: &Town, b: &Building) -> Vec<Row> {
    let (kind, adventure) = (town.kind(b), &town.rules().adventure);
    let level = &kind.levels[b.level];
    let mut rows = vec![meter("People", b.people, level.room, Tone::Plain)];
    let names = |level: usize| {
        let home = adventure.buildings[b.kind].home.as_ref();
        home.map_or("", |h| &h.levels[level].name)
    };
    // The level that the message is about: the first it has not earned.
    let wanted = (town.deserved_level(b) + 1).min(kind.levels.len() - 1);
    let needs = &kind.levels[wanted].needs;
    let heading = match wanted > b.level {
        true => format!("To become: {}", names(wanted)),
        false => format!("To stay: {}", names(b.level)),
    };
    if needs.is_empty() || b.people == 0 {
        return rows;
    }
    rows.push(Row::Heading(heading));
    rows.extend(needs.iter().map(|&need| check(town, b, need)));
    rows
}

fn check(town: &Town, b: &Building, need: Need) -> Row {
    let adventure = &town.rules().adventure;
    let met = town.met(b, need);
    let from = words::bringers(adventure, need).join(" or ");
    let (name, more) = match need {
        Need::Good(good, _) => {
            let stock = b.stock[good];
            let more = match (met, stock) {
                (true, _) => format!("{stock} in the house"),
                (false, 0) if from.is_empty() => "nobody brings it".into(),
                (false, 0) => {
                    let route = economy::route(town, good, true).describe(adventure);
                    if route.is_empty() {
                        format!("from the {from}")
                    } else {
                        format!("{route} > {}", capital(&from))
                    }
                }
                (false, _) => format!("only {stock} in the house"),
            };
            (&adventure.goods[good].name, more)
        }
        Need::Service(service) => {
            let more = match (met, from.is_empty()) {
                (true, _) => String::new(),
                (false, true) => "nobody brings it".into(),
                (false, false) => format!("from the {from}"),
            };
            (&adventure.services[service].name, more)
        }
        Need::Appeal(needed) => {
            let more = format!("{} of {needed}", town.appeal(b));
            return Row::Check {
                met,
                name: "Appeal".into(),
                more,
            };
        }
    };
    let (name, more) = (capital(name), more);
    Row::Check { met, name, more }
}

fn workplace(town: &Town, id: u32, b: &Building) -> Vec<Row> {
    let (kind, adventure) = (town.kind(b), &town.rules().adventure);
    let mut rows = Vec::new();
    if kind.jobs > 0 {
        let tone = match b.workers < kind.jobs {
            true => Tone::Bad,
            false => Tone::Good,
        };
        rows.push(meter("Workers", b.workers, kind.jobs, tone));
    }
    if let Some(recipe) = economy::batch(adventure, b.kind) {
        rows.push(Row::Text(recipe));
    }
    let made = kind.makes.as_ref().map(|m| m.good);
    let mut goods: Vec<_> = adventure
        .goods
        .iter()
        .enumerate()
        .filter(|(g, _)| kind.room[*g] > 0 || b.stock[*g] > 0)
        .collect();
    goods.sort_by_key(|(g, _)| Some(*g) == made);
    for (good, about) in goods {
        let room = town.space(id, b, good).max(b.stock[good]);
        let has = b.stock[good];
        let bad = if made == Some(good) {
            has >= room
        } else {
            has == 0
        };
        let tone = if bad { Tone::Bad } else { Tone::Plain };
        rows.push(meter(&about.name, has, room, tone));
    }
    if let Some((good, done)) = town.batch_done(id) {
        rows.push(Row::Meter {
            name: format!("Next {}", adventure.goods[good].name.to_lowercase()),
            amount: format!("{done}%"),
            part: done as f32 / 100.0,
            tone: Tone::Plain,
        });
    }
    let output = town.output(b.kind);
    if kind.makes.is_some() && output != 100 {
        rows.push(Row::Pair("Speed".into(), format!("{output}% of usual")));
    }
    let sound = town.soundness(id);
    if sound < 100 {
        rows.push(meter("Still stands", sound, 100, Tone::Bad));
    }
    rows
}

/// Where things come from and go to, and whether the town makes enough of them.
fn supply(town: &Town, b: &Building, trips: &[crate::trips::Trip]) -> Vec<Row> {
    let kind = town.kind(b);
    let mut rows = Vec::new();
    let ways = crate::trips::ways(town, trips);
    for (arrives, heading) in [(true, "Comes from"), (false, "Goes to")] {
        let mut some = ways.iter().filter(|w| w.arrives == arrives).peekable();
        if some.peek().is_some() {
            rows.push(Row::Heading(heading.into()));
        }
        rows.extend(some.map(|w| Row::Pair(capital(&w.good), w.places.clone())));
    }
    let dealt = |good: usize| !kind.is_home() && kind.room[good] > 0;
    rows.extend(books::goods(town, dealt));
    rows
}

fn costs(town: &Town, id: u32, b: &Building) -> Vec<Row> {
    let (kind, adventure) = (town.kind(b), &town.rules().adventure);
    let currency = &adventure.rules.currency;
    let mut rows = Vec::new();
    let mut pair = |name: &str, what: String| rows.push(Row::Pair(name.into(), what));
    if wages(town, town.positions(id, b)) > 0 {
        let now = wages(town, b.workers);
        pair("Wages", format!("{now} {currency} a month"));
    }
    if let Some(level) = kind.levels.get(b.level)
        && level.tax > 0
        && town.is_built(id)
    {
        let tax = level.tax * b.people / level.room;
        let what = match town.taxed(b) {
            true => format!("{tax} {currency} a month"),
            false => format!("none: nobody collects its {tax}"),
        };
        pair("Tax", what);
    }
    if kind.is_home() && kind.minds_appeal() {
        pair("Appeal here", town.appeal(b).to_string());
    }
    if let Some(appeal) = kind.appeal {
        let far = format!("{:+} up to {} tiles away", appeal.amount, appeal.reach);
        pair("Gives appeal", far);
    }
    rows
}

fn risks(town: &Town, id: u32) -> Vec<Row> {
    let adventure = &town.rules().adventure;
    let mut rows = Vec::new();
    for (hazard, built_up, kept) in town.risks(id) {
        let hazard = &adventure.hazards[hazard];
        let tone = match (kept, built_up) {
            (true, _) => Tone::Good,
            (false, threats::CLOSE..) => Tone::Bad,
            _ => Tone::Plain,
        };
        rows.push(meter(&hazard.name, built_up, 100, tone));
        let who = threats::keepers(adventure, &hazard.service);
        rows.extend(match (kept, who) {
            (true, Some(who)) => Some(Row::Text(format!("The {who} keeps it away."))),
            (false, Some(who)) => Some(Row::Text(format!("No {who} comes by."))),
            _ => None,
        });
    }
    let army = army::building(town, id);
    if !army.is_empty() {
        rows.push(Row::Text(army));
    }
    rows
}

fn about(town: &Town, b: &Building) -> Vec<Row> {
    let adventure: &Adventure = &town.rules().adventure;
    let about = &adventure.buildings[b.kind];
    let texts = [&about.description].into_iter();
    let said = texts.filter(|t| !t.is_empty());
    said.map(|t| Row::Text(t.clone())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use sim::town::Command;

    /// Each game's town, as it grows.
    fn towns() -> impl Iterator<Item = Town> {
        crate::games().into_iter().flat_map(|game| {
            let mut town = crate::new_town(game).unwrap();
            [2_000, 6_000].into_iter().map(move |ticks| {
                crate::demo::run(&mut town, ticks);
                while town.news().is_some() && town.apply(&Command::Answer(false)).is_ok() {}
                town.clone()
            })
        })
    }

    #[test]
    fn oil_shortage_points_upstream_before_suggesting_a_market() {
        let town = crate::new_town(crate::games().remove(0)).unwrap();
        let a = &town.rules().adventure;
        let oil = content::find(&a.goods, "oil").unwrap();
        let grove = content::find(&a.buildings, "olive-grove").unwrap();
        for passes in [true, false] {
            let status = Status::Missing {
                need: Need::Good(oil, 20),
                passes,
            };
            assert_eq!(
                remedy(&town, status).unwrap().1,
                Action::Tool(Tool::Build(grove))
            );
        }
    }

    #[test]
    fn every_building_says_how_it_is_and_what_helps() {
        let (mut bad, mut helped) = (0, 0);
        for town in towns() {
            for (id, b) in town.buildings() {
                let state = state(&town, id).unwrap();
                assert!(!state.title.is_empty() && !state.text.contains("  "));
                if state.tone == Tone::Bad {
                    bad += 1;
                    assert!(!state.text.is_empty(), "{}", state.title);
                    helped += usize::from(state.remedy.is_some());
                }
                if let Some((_, Action::Tool(Tool::Build(kind)))) = state.remedy {
                    assert!(town.is_known(kind));
                }
                let tabs = tabs(&town, id);
                assert!(tabs.contains(&Tab::About), "{}", b.kind);
                let trips = crate::trips::of(&town, id);
                for row in tabs.iter().flat_map(|&t| rows(&town, id, t, &trips)) {
                    if let Row::Meter { part, name, .. } = row {
                        assert!((0.0..=1.0).contains(&part) && !name.is_empty());
                    }
                }
            }
        }
        assert!(bad > 10 && helped * 3 > bad * 2, "{helped} of {bad}");
    }

    #[test]
    fn a_home_shows_what_the_next_level_lacks() {
        let mut lacking = 0;
        for town in towns() {
            for (id, b) in town.buildings() {
                let need = match town.status(id) {
                    Some(Status::Missing { need, .. } | Status::Slipping { need, .. }) => need,
                    _ => continue,
                };
                assert!(!town.met(b, need));
                let rows = rows(&town, id, Tab::Now, &[]);
                assert!(
                    rows.iter()
                        .any(|r| matches!(r, Row::Check { met: false, .. }))
                );
                lacking += 1;
            }
        }
        assert!(lacking > 5, "{lacking}");
    }
}
