//! Lines of a panel as meters, checks and pairs, laid out again when they change.

use bevy::prelude::*;

use super::panel::{self, Row, Tone};
use super::{BUTTON, DONE, GOLD, IN_USE, Kit, QUIET, SHORT, TEXT};
use crate::World;
use crate::play::Play;

/// Whose rows these are.
#[derive(Component, Clone, Copy, PartialEq)]
pub enum Rows {
    Building,
}

/// What is laid out now.
#[derive(Component, Default)]
pub struct Laid(Vec<Row>);

pub fn list(of: Rows) -> impl Bundle {
    (of, Laid::default(), super::column(6.0))
}

pub fn show(
    mut commands: Commands,
    kit: Res<Kit>,
    world: Res<World>,
    play: Res<Play>,
    mut lists: Query<(Entity, &Rows, &mut Laid)>,
) {
    let World::Game(town) = &*world else { return };
    for (entity, of, mut laid) in &mut lists {
        let new = match of {
            Rows::Building => play.inspected().map_or_else(Vec::new, |id| {
                panel::rows(town, id, play.tab_of(town), &play.trips)
            }),
        };
        if laid.0 == new {
            continue;
        }
        let mut list = commands.entity(entity);
        list.despawn_related::<Children>();
        list.with_children(|c| new.iter().for_each(|row| lay(c, &kit, row)));
        laid.0 = new;
    }
}

pub fn colour(tone: Tone) -> Color {
    match tone {
        Tone::Good => DONE,
        Tone::Plain => TEXT,
        Tone::Bad => SHORT,
    }
}

fn line() -> Node {
    Node {
        column_gap: px(10),
        align_items: AlignItems::Center,
        ..default()
    }
}

/// Names are as wide as each other, so that what follows lines up.
fn name() -> Node {
    Node {
        width: px(104),
        flex_shrink: 0.0,
        ..default()
    }
}

fn rest(justify: JustifyContent) -> Node {
    Node {
        flex_grow: 1.0,
        flex_basis: px(0),
        justify_content: justify,
        ..default()
    }
}

fn lay(c: &mut ChildSpawnerCommands, kit: &Kit, row: &Row) {
    match row {
        Row::Heading(text) => {
            c.spawn(Node {
                margin: UiRect::top(px(4)),
                ..default()
            })
            .with_child(kit.bold(text, 13.0, GOLD));
        }
        Row::Meter {
            name: what,
            amount,
            part,
            tone,
        } => {
            c.spawn(line()).with_children(|c| {
                c.spawn(name()).with_child(kit.text(what, 13.0, TEXT));
                bar(c, *part, *tone);
                c.spawn(Node {
                    min_width: px(70),
                    justify_content: JustifyContent::FlexEnd,
                    ..default()
                })
                .with_child(kit.bold(amount, 13.0, colour(*tone)));
            });
        }
        Row::Check {
            met,
            name: what,
            more,
        } => {
            c.spawn(line()).with_children(|c| {
                // Full or hollow, so that it does not take a colour to tell.
                let (fill, rim) = match met {
                    true => (DONE, DONE),
                    false => (Color::NONE, SHORT),
                };
                c.spawn((
                    Node {
                        width: px(12),
                        height: px(12),
                        flex_shrink: 0.0,
                        border: UiRect::all(px(2)),
                        border_radius: BorderRadius::all(px(6)),
                        ..default()
                    },
                    BackgroundColor(fill),
                    BorderColor::all(rim),
                ));
                let shade = if *met { QUIET } else { TEXT };
                c.spawn(rest(JustifyContent::FlexStart))
                    .with_child(kit.bold(what, 13.0, shade));
                let shade = if *met { QUIET } else { SHORT };
                c.spawn(kit.text(more, 13.0, shade));
            });
        }
        Row::Pair(what, about) => {
            c.spawn(line()).with_children(|c| {
                c.spawn(name()).with_child(kit.text(what, 13.0, QUIET));
                c.spawn(rest(JustifyContent::FlexStart))
                    .with_child(kit.text(about, 13.0, TEXT));
            });
        }
        Row::Text(text) => {
            c.spawn(kit.text(text, 13.0, TEXT));
        }
    }
}

fn bar(c: &mut ChildSpawnerCommands, part: f32, tone: Tone) {
    let radius = BorderRadius::all(px(4));
    let track = Node {
        height: px(8),
        border_radius: radius,
        ..rest(JustifyContent::FlexStart)
    };
    let fill = match tone {
        Tone::Plain => IN_USE,
        tone => colour(tone),
    };
    c.spawn((track, BackgroundColor(BUTTON))).with_child((
        Node {
            width: percent(part * 100.0),
            height: percent(100),
            border_radius: radius,
            ..default()
        },
        BackgroundColor(fill),
    ));
}
