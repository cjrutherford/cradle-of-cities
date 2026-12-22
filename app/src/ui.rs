//! Buttons and text over the map. Sized for thumbs on a narrow phone.

use bevy::prelude::*;
use bevy::time::Real;
use sim::town::{HOUSE_ROOM, Kind, MONTH, Status, Town};

use crate::bench::Bench;
use crate::edges::Edge;
use crate::play::{Act, Action, Play, Solid, Tool, explain};
use crate::{BENCH_WALKERS, World};

const PANEL: Color = Color::srgba(0.09, 0.08, 0.07, 0.82);
const BUTTON: Color = Color::srgb(0.27, 0.23, 0.19);
const IN_USE: Color = Color::srgb(0.72, 0.42, 0.18);

#[derive(Component, Clone, Copy)]
enum Line {
    /// One of the numbers along the top.
    Total(usize),
    Message,
}

/// Shown only when it has something to say or do.
#[derive(Component, Clone, Copy)]
enum Needs {
    Message,
    Plan,
    Undo,
}

#[derive(Component)]
struct Speed;

pub fn plugin(app: &mut App) {
    app.add_systems(Startup, setup).add_systems(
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

fn setup(mut commands: Commands, world: Res<World>) {
    if matches!(*world, World::Bench(_)) {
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
    }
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
                for i in 0..TOTALS {
                    r.spawn(text(Line::Total(i)));
                }
            });
            top.spawn(row()).with_children(|r| {
                r.spawn(button("Pause", Action::Speed(0)));
                r.spawn(button("Play", Action::Speed(1)));
                r.spawn(button("Fast", Action::Speed(3)));
                r.spawn(button("Turn", Action::Turn));
                r.spawn((Needs::Undo, button("Undo", Action::Undo)));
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
            bottom.spawn(row()).with_children(|r| {
                for (label, tool) in [
                    ("Look", Tool::Look),
                    ("Road", Tool::Road),
                    ("House", Tool::Build(Kind::House)),
                    ("Farm", Tool::Build(Kind::Farm)),
                    ("Granary", Tool::Build(Kind::Granary)),
                    ("Block", Tool::Roadblock),
                    ("Clear", Tool::Clear),
                ] {
                    r.spawn(button(label, Action::Tool(tool)));
                }
            });
        });
}

fn write_lines(world: Res<World>, play: Res<Play>, mut lines: Query<(&Line, &mut Text)>) {
    let World::Game(town) = &*world else { return };
    let totals = totals(town);
    for (line, mut text) in &mut lines {
        let new = match line {
            Line::Total(i) => totals[*i].clone(),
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
    for (needs, mut node) in &mut parts {
        let show = match needs {
            Needs::Message => !message(&play, town).is_empty(),
            Needs::Plan => play.plan.is_some(),
            Needs::Undo => play.can_undo(),
        };
        let display = if show { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
    }
    for (act, mut colour) in &mut buttons {
        let in_use = act.0 == Action::Tool(play.tool) || act.0 == Action::Speed(play.speed);
        colour.set_if_neq(BackgroundColor(if in_use { IN_USE } else { BUTTON }));
    }
}

const TOTALS: usize = 6;

fn totals(town: &Town) -> [String; TOTALS] {
    let (workers, jobs) = town.labour();
    [
        format!("{} dr", town.money()),
        format!("People {}", town.people()),
        format!("Workers {workers}"),
        format!("Jobs {jobs}"),
        format!("Food {}", town.stored()),
        format!("Month {}", town.ticks() / MONTH + 1),
    ]
}

/// The plan's cost or problem, what is selected, or how to use the tool.
fn message(play: &Play, town: &Town) -> String {
    if let Some(plan) = &play.plan {
        return match town.check(plan) {
            Ok(0) => "Tap Confirm to do it.".into(),
            Ok(cost) if matches!(play.tool, Tool::Build(Kind::Granary)) => {
                format!("{cost} dr. Blue: the roads and houses its walker serves.")
            }
            Ok(cost) => format!("{cost} dr"),
            Err(refusal) => explain(refusal).into(),
        };
    }
    if let Some(id) = play.selected
        && let Some(text) = describe(town, id)
    {
        return text;
    }
    match play.tool {
        Tool::Look if town.buildings().next().is_none() => {
            "Settlers come by the road. Build houses beside it.".into()
        }
        Tool::Look => String::new(),
        Tool::Road => "Drag to lay a road.".into(),
        Tool::Clear => "Tap or drag over what to clear.".into(),
        Tool::Roadblock => "Tap a road. Delivery walkers turn back there.".into(),
        Tool::Build(Kind::Farm) => "Tap a place. More meadow, more food.".into(),
        Tool::Build(_) => "Tap a place near a road.".into(),
    }
}

fn describe(town: &Town, id: u32) -> Option<String> {
    let b = town.building(id)?;
    let facts = match b.kind {
        Kind::House => format!(
            "{}: {} of {} people, food {}",
            ["Hut", "Cottage", "Homestead"][b.level],
            b.people,
            HOUSE_ROOM[b.level],
            b.stock
        ),
        Kind::Farm | Kind::Granary => format!(
            "{}: {} of {} workers, food {}",
            if b.kind == Kind::Farm {
                "Farm"
            } else {
                "Granary"
            },
            b.workers,
            b.kind.jobs(),
            b.stock
        ),
    };
    let why = match town.status(id)? {
        Status::NoRoad => "No road joins it to the way into town.",
        Status::AwaitingSettlers => "Waiting for settlers to arrive.",
        Status::NoDeliveries => "Needs food to grow. No granary's walker comes by.",
        Status::Hungry => "Walkers come by, but too little food reaches it.",
        Status::LowFood => "Needs a fuller larder to grow.",
        Status::Improving => "Well fed, and about to grow.",
        Status::Thriving => "Well fed. As grand as it gets, for now.",
        Status::NoWorkers => "Nobody to work here. More people are needed.",
        Status::FewWorkers => "Short of workers, so it runs slowly.",
        Status::NoGranary => "No working granary to send food to.",
        Status::GranariesFull => "The granaries are full.",
        Status::NothingStored => "Empty. Farms must send it food.",
        Status::Working => "Working well.",
    };
    Some(format!("{facts}\n{why}"))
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
