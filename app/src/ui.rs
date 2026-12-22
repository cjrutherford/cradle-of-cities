//! Buttons and text over the map. Sized for thumbs on a narrow phone.

use bevy::prelude::*;
use bevy::time::Real;
use content::{Adventure, Effect, Goal};
use sim::Status;
use sim::events::{News, Telling};
use sim::rules::Need;
use sim::town::{Building, Command, Outcome, Town};

use crate::bench::Bench;
use crate::edges::Edge;
use crate::play::{Act, Action, Leaving, Play, Solid, Tool, explain};
use crate::{BENCH_WALKERS, Begin, Games, World};

const PANEL: Color = Color::srgba(0.09, 0.08, 0.07, 0.82);
const BUTTON: Color = Color::srgb(0.27, 0.23, 0.19);
const NEWS: Color = Color::srgb(1.0, 0.86, 0.55);
const IN_USE: Color = Color::srgb(0.72, 0.42, 0.18);

#[derive(Component, Clone, Copy)]
enum Line {
    /// One of the numbers along the top.
    Total(usize),
    /// What the adventure suggests doing next.
    Hint,
    News,
    Message,
}

/// Shown only when it has something to say or do.
#[derive(Component, Clone, Copy)]
enum Needs {
    Hint,
    News,
    /// The buttons for news that asks nothing, and for news that does.
    Read,
    Answer,
    Message,
    Plan,
    Games,
    Undo,
    Menu(usize),
    /// Buildings the story has come to, by kind and by category.
    Known(usize),
    KnownIn(usize),
}

#[derive(Component)]
struct Speed;

pub fn plugin(app: &mut App) {
    app.add_systems(Begin, setup).add_systems(
        Update,
        (
            (write_lines, show_state).run_if(crate::playing),
            write_speed,
        )
            .chain(),
    );
}

fn button(label: &str, action: Action) -> impl Bundle {
    (
        Solid,
        Act(action),
        Node {
            min_width: px(44),
            height: px(48),
            padding: UiRect::horizontal(px(6)),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            border_radius: BorderRadius::all(px(6)),
            ..default()
        },
        BackgroundColor(BUTTON),
        children![(Text::new(label), TextFont::from_font_size(14.0))],
    )
}

fn row() -> Node {
    Node {
        flex_wrap: FlexWrap::Wrap,
        justify_content: JustifyContent::Center,
        align_items: AlignItems::Center,
        column_gap: px(4),
        row_gap: px(5),
        ..default()
    }
}

fn setup(
    mut commands: Commands,
    world: Res<World>,
    games: Res<Games>,
    old: Query<Entity, With<Edge>>,
) {
    old.iter().for_each(|e| commands.entity(e).despawn());
    let World::Game(town) = &*world else {
        commands.spawn((
            Speed,
            Text::default(),
            TextFont::from_font_size(14.0),
            Node {
                position_type: PositionType::Absolute,
                top: px(44),
                left: px(12),
                padding: UiRect::all(px(8)),
                ..default()
            },
            BackgroundColor(PANEL),
        ));
        return;
    };
    let adventure = &town.rules().adventure;
    let categories = categories(adventure);
    let panel = |edge: Node| {
        (
            Node {
                position_type: PositionType::Absolute,
                left: px(0),
                right: px(0),
                padding: UiRect::all(px(6)),
                flex_direction: FlexDirection::Column,
                align_items: AlignItems::Center,
                row_gap: px(6),
                ..edge
            },
            BackgroundColor(PANEL),
            Solid,
        )
    };
    let text = |line: Line| {
        (
            line,
            Text::default(),
            TextFont::from_font_size(14.0),
            TextLayout::justify(Justify::Center),
        )
    };

    commands
        .spawn((
            Edge::Top,
            panel(Node {
                top: px(0),
                ..default()
            }),
        ))
        .with_children(|top| {
            top.spawn(Node {
                column_gap: px(14),
                row_gap: px(0),
                ..row()
            })
            .with_children(|r| {
                for i in 0..totals(town).len() {
                    r.spawn(text(Line::Total(i)));
                }
            });
            top.spawn(row()).with_children(|r| {
                r.spawn(button("Pause", Action::Speed(0)));
                r.spawn(button("Play", Action::Speed(1)));
                r.spawn(button("Fast", Action::Speed(3)));
                r.spawn(button("Turn", Action::Turn));
                r.spawn((Needs::Undo, button("Undo", Action::Undo)));
                r.spawn(button("Games", Action::Games));
            });
            top.spawn((Needs::Hint, text(Line::Hint)));
            // Here, so that its coming never moves a button about to be tapped.
            top.spawn((Needs::News, text(Line::News), TextColor(NEWS)));
            top.spawn((Needs::Read, row())).with_children(|r| {
                r.spawn(button("OK", Action::Answer(false)));
            });
            top.spawn((Needs::Answer, row())).with_children(|r| {
                r.spawn(button("Agree", Action::Answer(true)));
                r.spawn(button("Refuse", Action::Answer(false)));
            });
        });
    commands
        .spawn((
            Edge::Bottom,
            panel(Node {
                bottom: px(0),
                ..default()
            }),
        ))
        .with_children(|bottom| {
            bottom.spawn((Needs::Message, text(Line::Message)));
            bottom.spawn((Needs::Plan, row())).with_children(|r| {
                r.spawn(button("Confirm", Action::Confirm));
                r.spawn(button("Cancel", Action::Cancel));
            });
            bottom.spawn((Needs::Games, row())).with_children(|r| {
                for (i, game) in games.all.iter().enumerate() {
                    if i != games.now {
                        let name = &game.adventure.name;
                        // It may be called the same as one of the game's own.
                        let name = match i < games.ours {
                            true => name.clone(),
                            false => format!("{name} (opened)"),
                        };
                        r.spawn(button(&name, Action::Open(i)));
                    }
                }
                if cfg!(target_os = "android") {
                    r.spawn(button("Open a file", Action::Pick));
                }
                r.spawn(button("Start again", Action::Restart));
                if games.now >= games.ours {
                    r.spawn(button("Remove this", Action::Remove));
                }
            });
            for (i, category) in categories.iter().enumerate() {
                bottom.spawn((Needs::Menu(i), row())).with_children(|r| {
                    for (kind, b) in adventure.buildings.iter().enumerate() {
                        if b.category == *category {
                            let build = Action::Tool(Tool::Build(kind));
                            r.spawn((Needs::Known(kind), button(&b.name, build)));
                        }
                    }
                });
            }
            bottom.spawn(row()).with_children(|r| {
                r.spawn(button("Look", Action::Tool(Tool::Look)));
                r.spawn(button("Road", Action::Tool(Tool::Road)));
                for (i, category) in categories.iter().enumerate() {
                    r.spawn((Needs::KnownIn(i), button(category, Action::Menu(i))));
                }
                r.spawn(button("Block", Action::Tool(Tool::Roadblock)));
                r.spawn(button("Clear", Action::Tool(Tool::Clear)));
            });
        });
}

/// In the order the adventure first mentions them.
fn categories(adventure: &Adventure) -> Vec<&str> {
    let mut all: Vec<&str> = Vec::new();
    for b in &adventure.buildings {
        if !all.contains(&b.category.as_str()) {
            all.push(&b.category);
        }
    }
    all
}

fn write_lines(world: Res<World>, play: Res<Play>, mut lines: Query<(&Line, &mut Text)>) {
    let World::Game(town) = &*world else { return };
    let totals = totals(town);
    for (line, mut text) in &mut lines {
        let new = match line {
            Line::Total(i) => totals[*i].clone(),
            Line::Hint => hint(town),
            Line::News => town.news().map_or_else(String::new, |n| news(town, n)),
            Line::Message => message(&play, town),
        };
        if text.0 != new {
            text.0 = new;
        }
    }
}

fn show_state(
    world: Res<World>,
    play: Res<Play>,
    mut parts: Query<(&Needs, &mut Node)>,
    mut buttons: Query<(&Act, &mut BackgroundColor)>,
) {
    let World::Game(town) = &*world else { return };
    let news = town.news();
    let asks = news.is_some_and(|n| n.asks().is_some());
    let kinds = &town.rules().adventure.buildings;
    let categories = categories(&town.rules().adventure);
    for (needs, mut node) in &mut parts {
        let show = match needs {
            Needs::Message => !message(&play, town).is_empty(),
            Needs::Hint => town.hint().is_some(),
            Needs::News => news.is_some(),
            Needs::Read => news.is_some() && !asks,
            Needs::Answer => asks,
            Needs::Games => play.choosing,
            Needs::Plan => play.asks(),
            Needs::Undo => play.can_undo(),
            Needs::Menu(category) => play.menu == Some(*category),
            Needs::Known(kind) => town.is_known(*kind),
            Needs::KnownIn(category) => kinds
                .iter()
                .enumerate()
                .any(|(k, b)| b.category == categories[*category] && town.is_known(k)),
        };
        let display = if show { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
    }
    for (act, mut colour) in &mut buttons {
        let in_use = match act.0 {
            Action::Tool(tool) => tool == play.tool && (tool != Tool::Look || play.menu.is_none()),
            Action::Menu(category) => play.menu == Some(category),
            Action::Games => play.choosing,
            Action::Speed(speed) => speed == play.speed,
            _ => false,
        };
        colour.set_if_neq(BackgroundColor(if in_use { IN_USE } else { BUTTON }));
    }
}

/// Money, people, and every good that some building stores.
fn totals(town: &Town) -> Vec<String> {
    let rules = town.rules();
    let adventure = &rules.adventure;
    let (workers, jobs) = town.labour();
    let mut all = vec![
        format!("{} {}", town.money(), adventure.rules.currency),
        format!("People {}", town.people()),
        format!("Workers {workers}"),
        format!("Jobs {jobs}"),
    ];
    for (good, g) in adventure.goods.iter().enumerate() {
        if rules.kinds.iter().any(|k| k.stores[good]) {
            all.push(format!("{} {}", capital(&g.name), town.stored(good)));
        }
    }
    all.push(format!("Month {}", town.ticks() / rules.month as u64 + 1));
    all
}

fn capital(text: &str) -> String {
    let mut letters = text.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    first.chain(letters).collect()
}

/// The plan's cost or problem, what is selected, or how to use the tool.
fn message(play: &Play, town: &Town) -> String {
    let adventure = &town.rules().adventure;
    let currency = &adventure.rules.currency;
    if play.leaving == Leaving::Asked {
        return "Give up this town and begin a new one? It cannot be brought back.".into();
    }
    if play.leaving == Leaving::AskedRemove {
        return format!(
            "Remove {} and your town in it? The town cannot be brought back.",
            adventure.name
        );
    }
    if play.choosing {
        return format!(
            "{}. {}\nEvery game keeps its own town.",
            adventure.name, adventure.description
        );
    }
    if let Some(notice) = &play.notice {
        return notice.clone();
    }
    if let Some(plan) = &play.plan {
        let round = play.planned_building();
        let round = round.is_some_and(|(kind, _)| town.rules().kinds[kind].round.is_some());
        return match town.check(plan) {
            Ok(0) => "Tap Confirm to do it.".into(),
            Ok(cost) if round => {
                format!("{cost} {currency}. Blue: the roads and houses its walker serves.")
            }
            Ok(cost) => format!("{cost} {currency}"),
            Err(refusal) => explain(refusal, adventure),
        };
    }
    if let Some(id) = play.selected
        && let Some(text) = describe(town, id)
    {
        return text;
    }
    match play.tool {
        Tool::Look if play.menu.is_some() => String::new(),
        Tool::Look if town.buildings().next().is_none() => {
            format!("{}\n{}", adventure.description, goals(town))
        }
        Tool::Look if town.outcome() == Outcome::Won => {
            "You have met every goal! Play on as long as you like.".into()
        }
        Tool::Look if town.outcome() == Outcome::Lost => {
            "Time has run out. Play on as long as you like, or start again under Games.".into()
        }
        Tool::Look => goals(town),
        Tool::Road => "Drag to lay a road.".into(),
        Tool::Clear => "Tap or drag over what to clear.".into(),
        Tool::Roadblock => "Tap a road. Walkers on a round turn back there.".into(),
        Tool::Build(kind) => {
            let b = &adventure.buildings[kind];
            format!(
                "{} {currency}. {}\n{}",
                town.price(kind),
                b.description,
                needs_ground(adventure, kind)
            )
        }
    }
}

fn needs_ground(adventure: &Adventure, kind: usize) -> String {
    let makes = adventure.buildings[kind].makes.as_ref();
    let id = makes.and_then(|m| m.terrain.as_ref());
    let terrain = id.and_then(|id| content::find(&adventure.terrain, id));
    match terrain {
        Some(t) => format!("Tap some {} beside a road.", adventure.terrain[t].name),
        None => "Tap a place beside a road.".into(),
    }
}

fn hint(town: &Town) -> String {
    let hints = town.hints();
    let shown = town.hint().map(|h| (h + 1, &hints[h].text));
    shown.map_or_else(String::new, |(n, text)| {
        format!("{n} of {}: {text}", hints.len())
    })
}

fn goals(town: &Town) -> String {
    let adventure = &town.rules().adventure;
    let parts = town.goals().iter().zip(town.reached());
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
        };
        format!("{have} of {want} {what}")
    });
    let parts: Vec<String> = parts.collect();
    let goals = match parts.is_empty() {
        true => String::new(),
        false => {
            let left = town.months_left();
            let left = left.map_or(String::new(), |m| format!(". Months left: {m}"));
            format!("Goals: {}{left}", parts.join(", "))
        }
    };
    match adventure.chapters.len() {
        0 => goals,
        later => {
            let name = town.later_chapter().map(|c| format!(": {}", c.name));
            let (now, name) = (town.chapter() + 1, name.unwrap_or_default());
            format!("Chapter {now} of {}{name}\n{goals}", later + 1)
        }
    }
}

/// What happened or is asked, in the creator's words, and then what it does,
/// so that nothing happens behind the player's back.
fn news(town: &Town, news: News) -> String {
    let adventure = &town.rules().adventure;
    let (event, what) = match news {
        News::Event { event, what } => (&adventure.events[event], what),
        News::Chapter { chapter } => return begun(town, chapter),
    };
    let mut lines = vec![format!("{}. {}", event.name, event.text)];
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
            lines = vec![format!("{}. You did not answer in time.", event.name)];
            let all: Vec<_> = ask.refused.iter().map(|e| effect(town, e)).collect();
            lines.extend((!all.is_empty()).then(|| all.join(". ")));
        }
        _ => add("", &event.effects),
    }
    lines.join("\n")
}

/// The chapter's words, what it does, and what can be built from now on.
fn begun(town: &Town, chapter: usize) -> String {
    let adventure = &town.rules().adventure;
    let begun = &adventure.chapters[chapter];
    let mut lines = vec![format!("Chapter {}: {}", chapter + 2, begun.name)];
    lines.push(begun.text.clone());
    let done: Vec<_> = begun.effects.iter().map(|e| effect(town, e)).collect();
    lines.push(done.join(". "));
    let kinds = adventure.buildings.iter().zip(&town.rules().kinds);
    let new = kinds.filter(|(_, k)| k.chapter == chapter + 1);
    let new: Vec<_> = new.map(|(b, _)| b.name.as_str()).collect();
    if !new.is_empty() {
        lines.push(format!("New to build: {}", new.join(", ")));
    }
    lines.retain(|l| !l.is_empty());
    lines.join("\n")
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
    }
}

/// What it is, what it holds, and what it is waiting for.
fn describe(town: &Town, id: u32) -> Option<String> {
    let b = town.building(id)?;
    let adventure = &town.rules().adventure;
    let kind = town.kind(b);
    let about = &adventure.buildings[b.kind];
    let mut facts = match &about.home {
        Some(home) => format!(
            "{}: {} of {} people",
            home.levels[b.level].name, b.people, kind.levels[b.level].room
        ),
        None if kind.jobs > 0 => {
            format!("{}: {} of {} workers", about.name, b.workers, kind.jobs)
        }
        None => about.name.clone(),
    };
    for (good, g) in adventure.goods.iter().enumerate() {
        let wanted = kind.levels[..kind.levels.len().min(b.level + 2)].iter();
        let wanted = wanted.flat_map(|l| &l.needs);
        let wanted = wanted
            .into_iter()
            .any(|n| matches!(n, Need::Good(g, _) if *g == good));
        if b.stock[good] > 0 || wanted || !kind.is_home() && kind.room[good] > 0 {
            facts += &format!(", {} {}", g.name, b.stock[good]);
        }
    }
    let output = town.output(b.kind);
    if kind.makes.is_some() && output != 100 {
        facts += &format!(", at {output}% of the usual speed");
    }
    if kind.is_home() && !town.taxed(b) && kind.levels[b.level].tax > 0 {
        facts += ", pays no tax";
    }
    Some(format!("{facts}\n{}", why(town, b, town.status(id)?)))
}

fn why(town: &Town, b: &Building, status: Status) -> String {
    let adventure = &town.rules().adventure;
    let good = |good: usize| &adventure.goods[good].name;
    let text = match status {
        Status::NoRoad => "No road joins it to the way into town.",
        Status::AwaitingSettlers => "Waiting for settlers to arrive.",
        Status::Missing { need, passes } => {
            let what = match need {
                Need::Good(id, _) => good(id),
                Need::Service(service) => &adventure.services[service].name,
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
        Status::Low(id) => return format!("Needs more {} to grow.", good(id)),
        Status::Improving => "Has what it needs, and is about to grow.",
        Status::Thriving => "Thriving. This is as grand as it gets.",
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

/// Buildings whose walkers bring this to homes.
fn bringers(adventure: &Adventure, need: Need) -> Vec<String> {
    let brings = |b: &&content::Building| {
        b.round.as_ref().is_some_and(|r| match need {
            Need::Good(id, _) => r.goods.contains(&adventure.goods[id].id),
            Need::Service(id) => r.services.contains(&adventure.services[id].id),
        })
    };
    let all = adventure.buildings.iter().filter(brings);
    all.map(|b| b.name.to_lowercase()).collect()
}

/// The benchmark's running frame rate and results.
fn write_speed(
    time: Res<Time<Real>>,
    bench: Res<Bench>,
    text: Option<Single<&mut Text, With<Speed>>>,
    mut window: Local<(f32, u32)>,
) {
    let Some(mut text) = text else { return };
    window.0 += time.delta_secs();
    window.1 += 1;
    if window.0 < 0.5 {
        return;
    }
    let fps = window.1 as f32 / window.0;
    *window = (0.0, 0);
    let state = match bench.finished() {
        true => "done",
        false => "measuring...",
    };
    text.0 = format!(
        "{fps:.0} fps  {BENCH_WALKERS} walkers  {state}\n{}",
        bench.report
    );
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
                    let text = news(&town, n);
                    assert!(!text.contains("  ") && text.contains('\n'), "{text}");
                    told.insert(text);
                    assert!(town.apply(&Command::Answer(false)).is_ok());
                }
            }
            println!("{told:#?}");
            assert!(!told.is_empty());
        }
    }

    #[test]
    fn every_building_in_a_working_town_explains_itself() {
        let mut town = crate::new_town(crate::games().remove(0)).unwrap();
        crate::demo::run(&mut town, 10_000);
        let mut seen = std::collections::BTreeSet::new();
        for (id, _) in town.buildings() {
            let text = describe(&town, id).unwrap();
            assert!(!text.ends_with('\n'), "{text}");
            seen.insert(text);
        }
        assert!(seen.len() > 8, "{seen:#?}");
        assert_eq!(categories(&town.rules().adventure).len(), 4);
        assert!(goals(&town).contains("of 5 at Courtyard house or better"));
    }
}
