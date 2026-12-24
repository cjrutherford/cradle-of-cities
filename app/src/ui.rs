//! Buttons and text over the map. Sized for thumbs on a narrow phone.

mod army;
mod far;
mod field;
mod icons;
mod shop;
pub mod threats;
mod words;
mod work;

use bevy::asset::AssetId;
use bevy::prelude::*;
use bevy::time::Real;
use bevy::window::PrimaryWindow;
use content::Adventure;

use crate::bench::Bench;
use crate::draw::Drawn;
use crate::edges::Edge;
use crate::play::{Act, Action, Leaving, Page, Play, Solid, Tool, Who};
use crate::workshop::{Shelf, Stall};
use crate::{Art, BENCH_WALKERS, Begin, Games, World};
use icons::Icon;
use sim::town::Outcome;
use sim::world::Errand;

// Fired clay and black glaze, as on a Greek pot.
const PANEL: Color = Color::srgba(0.10, 0.07, 0.055, 0.96);
const RIM: Color = Color::srgba(0.80, 0.52, 0.28, 0.45);
const BUTTON: Color = Color::srgb(0.22, 0.16, 0.125);
const IN_USE: Color = Color::srgb(0.70, 0.36, 0.16);
const TEXT: Color = Color::srgb(0.96, 0.92, 0.84);
const QUIET: Color = Color::srgb(0.74, 0.67, 0.57);
const GOLD: Color = Color::srgb(1.0, 0.80, 0.42);
const SHORT: Color = Color::srgb(1.0, 0.52, 0.38);
const DONE: Color = Color::srgb(0.56, 0.72, 0.36);

/// How wide a card of text is where there is room.
const CARD: f32 = 420.0;

#[derive(Component, Clone, Copy)]
enum Line {
    /// One of the numbers along the top.
    Total(usize),
    Standing,
    /// How fast time passes, or that it does not.
    Speed,
    Goal(usize),
    Remark,
    /// What is going wrong.
    Warning,
    /// What people think of the town, and why.
    Mood,
    /// What the adventure suggests doing next.
    Hint,
    NewsTitle,
    News,
    MessageTitle,
    Message,
    /// What a kind of building costs now.
    Price(usize),
    /// Soldiers, and whom they have to fear.
    Army,
    Danger,
    /// People who can work, and jobs.
    Labour,
    /// How a kind of building is staffed, and when it gets workers.
    Staff(usize),
    Turn(usize),
    TurnHere,
    /// What the selected store keeps of a good.
    Keep(usize),
    Field(field::Tells),
}

/// Shows what tapping it does: stop, or go on.
#[derive(Component)]
struct PauseSign;

/// Shown only when it has something to say or do.
#[derive(Component, Clone, Copy)]
enum Needs {
    /// The town, and not a battlefield.
    Town,
    Field(field::Part),
    Aims,
    /// The goals, unless folded away.
    Goals,
    Goal(usize),
    Remark,
    Warning,
    Mood,
    /// The town begins once the player has chosen how hard it is.
    Levels,
    /// What the player builds with.
    Tools,
    Hint,
    News,
    /// The buttons for news that asks nothing, and for news that does.
    Read,
    Answer,
    Message,
    MessageTitle,
    MessageText,
    Plan,
    /// A building that is planned, and can be moved.
    Nudge,
    Games,
    /// What the workshop has.
    Shop,
    Page(Page),
    /// What can be asked of whoever the message is about.
    Asks,
    Errand(Who, Errand),
    /// To call soldiers up, or send them home.
    Muster(bool),
    Danger,
    /// This invasion can still be paid to turn back.
    Tribute(usize),
    /// Soldiers of the town are chosen.
    Squad,
    Undo,
    /// Some of this kind stand in the town, and people work there.
    Staff(usize),
    /// What the player can decide for the selected building.
    Decide,
    StaffThis,
    Keep(usize),
    /// Every goal was met.
    Won,
    Lost,
    Menu(usize),
    /// Buildings the story has come to, by kind and by category.
    Known(usize),
    KnownIn(usize),
}

/// The done part of a goal's bar.
#[derive(Component)]
struct Bar(usize);

/// The building that the message is about.
#[derive(Component)]
struct Portrait;

#[derive(Component)]
struct Speed;

/// What the interface is made from.
#[derive(Resource)]
struct Kit {
    bold: Handle<Font>,
    icons: Handle<Image>,
    icon_layout: Handle<TextureAtlasLayout>,
}

pub fn plugin(app: &mut App) {
    // The font that comes with Bevy has no Greek, and no accents.
    let font = |bytes: &[u8]| Font::from_bytes(bytes.to_vec());
    let mut fonts = app.world_mut().resource_mut::<Assets<Font>>();
    let regular = font(include_bytes!("../fonts/NotoSerif-Regular.ttf"));
    let known = fonts.insert(AssetId::default(), regular);
    debug_assert!(known.is_ok());
    let bold = fonts.add(font(include_bytes!("../fonts/NotoSerif-Bold.ttf")));
    let (image, layout) = icons::sheet();
    let icons = app.world_mut().resource_mut::<Assets<Image>>().add(image);
    let mut layouts = app.world_mut().resource_mut::<Assets<TextureAtlasLayout>>();
    let icon_layout = layouts.add(layout);
    app.insert_resource(Kit {
        bold,
        icons,
        icon_layout,
    })
    .add_systems(Begin, setup.after(crate::draw::setup))
    .add_systems(
        Update,
        (
            (
                write_lines,
                show_state,
                show_pause,
                show_goals,
                show_portrait,
                far::show_dots,
                field::show_box,
                // Another game begins before, with a panel of its own.
                shop::stock.after(crate::Look),
            )
                .run_if(crate::playing),
            write_speed,
        )
            .chain(),
    );
}

impl Kit {
    fn text(&self, text: &str, size: f32, colour: Color) -> impl Bundle + use<> {
        (
            Text::new(text),
            TextFont::from_font_size(size),
            TextColor(colour),
        )
    }

    fn bold(&self, text: &str, size: f32, colour: Color) -> impl Bundle + use<> {
        let font = TextFont {
            font: self.bold.clone().into(),
            ..TextFont::from_font_size(size)
        };
        (Text::new(text), font, TextColor(colour))
    }

    fn icon(&self, icon: Icon) -> impl Bundle + use<> {
        let atlas = TextureAtlas {
            layout: self.icon_layout.clone(),
            index: icon as usize,
        };
        (
            ImageNode::from_atlas_image(self.icons.clone(), atlas).with_color(TEXT),
            Node {
                width: px(22),
                height: px(22),
                ..default()
            },
        )
    }

    /// A sign with a word under it.
    fn tool(&self, icon: Icon, label: &str, action: Action) -> impl Bundle + use<> {
        (
            button(action, UiRect::axes(px(3), px(4)), 46.0),
            children![self.icon(icon), self.text(label, 11.0, TEXT)],
        )
    }

    fn words(&self, label: &str, action: Action) -> impl Bundle + use<> {
        (
            button(action, UiRect::axes(px(14), px(6)), 64.0),
            children![self.bold(label, 14.0, TEXT)],
        )
    }
}

fn button(action: Action, padding: UiRect, least: f32) -> impl Bundle {
    (
        Solid,
        Act(action),
        Node {
            min_width: px(least),
            min_height: px(46),
            padding,
            flex_direction: FlexDirection::Column,
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            row_gap: px(1),
            border_radius: BorderRadius::all(px(7)),
            ..default()
        },
        BackgroundColor(BUTTON),
    )
}

/// A panel no larger than what it holds, so that the map shows around it.
fn card(node: Node) -> impl Bundle {
    (
        Solid,
        Node {
            border: UiRect::all(px(1)),
            border_radius: BorderRadius::all(px(11)),
            ..node
        },
        BackgroundColor(PANEL),
        BorderColor::all(RIM),
    )
}

fn row() -> Node {
    Node {
        flex_wrap: FlexWrap::Wrap,
        justify_content: JustifyContent::Center,
        column_gap: px(4),
        row_gap: px(4),
        ..default()
    }
}

/// A row of buttons in a card.
fn tray() -> Node {
    Node {
        padding: UiRect::all(px(6)),
        ..row()
    }
}

fn column() -> Node {
    Node {
        flex_direction: FlexDirection::Column,
        row_gap: px(4),
        ..default()
    }
}

/// A building's picture from the game, made to fit.
fn portrait(
    art: &Art,
    kind: usize,
    level: usize,
    turns: u8,
    fits: Vec2,
) -> (TextureAtlas, [Val; 2]) {
    let (index, size) = art.0.building(kind, level).turn(turns);
    let size = size * (fits / size).min_element();
    let atlas = TextureAtlas {
        layout: Handle::default(),
        index,
    };
    (atlas, [px(size.x), px(size.y)])
}

fn setup(
    mut commands: Commands,
    world: Res<World>,
    games: Res<Games>,
    desk: Option<Res<crate::opened::Desk>>,
    shelf: Option<Res<Shelf>>,
    kit: Res<Kit>,
    art: Res<Art>,
    drawn: Res<Drawn>,
    mut layouts: ResMut<Assets<TextureAtlasLayout>>,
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
    let layout = layouts.add(art.0.layout.clone());
    let picture = |kind: usize, fits: Vec2| {
        // Homes are shown at their best.
        let (mut atlas, [width, height]) = portrait(&art, kind, usize::MAX, 0, fits);
        atlas.layout = layout.clone();
        (
            ImageNode::from_atlas_image(drawn.0.clone(), atlas),
            Node {
                width,
                height,
                ..default()
            },
        )
    };
    let adventure = &town.rules().adventure;
    let categories = categories(adventure);
    let strip = |edge: Node| Node {
        position_type: PositionType::Absolute,
        left: px(0),
        right: px(0),
        padding: UiRect::all(px(6)),
        ..edge
    };

    // Whatever does not fit beside the rest goes below it.
    commands
        .spawn((
            Edge::Top,
            strip(Node {
                top: px(0),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::FlexStart,
                column_gap: px(6),
                row_gap: px(6),
                ..row()
            }),
        ))
        .with_children(|top| {
            let totals = card(Node {
                column_gap: px(6),
                row_gap: px(2),
                padding: UiRect::axes(px(8), px(5)),
                justify_content: JustifyContent::FlexStart,
                ..row()
            });
            top.spawn((Needs::Town, totals)).with_children(|totals| {
                for (i, total) in words::totals(town).iter().enumerate() {
                    totals.spawn(column_of_two()).with_children(|c| {
                        c.spawn((Line::Total(i), kit.bold("", 16.0, TEXT)));
                        c.spawn(kit.text(&total.name, 11.0, QUIET));
                    });
                }
            });
            field::sides(top, &kit, adventure);
            top.spawn(card(tray())).with_children(|r| {
                r.spawn(kit.tool(Icon::Slower, "Slower", Action::Slower));
                r.spawn((
                    button(Action::Pause, UiRect::axes(px(3), px(4)), 54.0),
                    children![
                        (PauseSign, kit.icon(Icon::Pause)),
                        (Line::Speed, kit.text("", 11.0, TEXT)),
                    ],
                ));
                r.spawn(kit.tool(Icon::Faster, "Faster", Action::Faster));
                r.spawn((Needs::Undo, kit.tool(Icon::Undo, "Undo", Action::Undo)));
                r.spawn(kit.tool(Icon::Turn, "Turn", Action::Turn));
                if Page::Work.is_in(adventure) {
                    let press = kit.tool(Icon::Work, "Work", Action::Page(Page::Work));
                    r.spawn((Needs::Town, press));
                }
                if Page::Army.is_in(adventure) {
                    let press = kit.tool(Icon::Army, "Army", Action::Page(Page::Army));
                    r.spawn((Needs::Town, press));
                }
                if Page::Gods.is_in(adventure) {
                    let press = kit.tool(Icon::Gods, "Gods", Action::Page(Page::Gods));
                    r.spawn((Needs::Town, press));
                }
                if Page::World.is_in(adventure) {
                    let press = kit.tool(Icon::World, "World", Action::Page(Page::World));
                    r.spawn((Needs::Town, press));
                }
                r.spawn((Needs::Town, kit.tool(Icon::Games, "Games", Action::Games)));
            });
            // Takes a line of its own, so that what follows is below the others.
            top.spawn(Node {
                width: percent(100),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::FlexStart,
                column_gap: px(6),
                row_gap: px(6),
                ..row()
            })
            .with_children(|below| {
                aims(below, &kit, adventure, games.next());
                field::alert(below, &kit, adventure);
                below
                    .spawn((
                        Needs::News,
                        card(Node {
                            width: px(CARD),
                            max_width: percent(100),
                            margin: UiRect::left(auto()),
                            padding: UiRect::all(px(12)),
                            row_gap: px(8),
                            ..column()
                        }),
                    ))
                    .with_children(|c| {
                        c.spawn((Line::NewsTitle, kit.bold("", 16.0, GOLD)));
                        c.spawn((Line::News, kit.text("", 14.0, TEXT)));
                        c.spawn((Needs::Read, row())).with_children(|r| {
                            r.spawn(kit.words("OK", Action::Answer(false)));
                        });
                        c.spawn((Needs::Answer, row())).with_children(|r| {
                            r.spawn(kit.words("Agree", Action::Answer(true)));
                            r.spawn(kit.words("Refuse", Action::Answer(false)));
                        });
                    });
            });
        });

    commands
        .spawn((
            Edge::Bottom,
            strip(Node {
                bottom: px(0),
                align_items: AlignItems::Center,
                row_gap: px(6),
                ..column()
            }),
        ))
        .with_children(|bottom| {
            let message = card(Node {
                width: px(CARD),
                max_width: percent(100),
                padding: UiRect::all(px(10)),
                row_gap: px(8),
                align_items: AlignItems::Center,
                ..column()
            });
            bottom.spawn((Needs::Message, message)).with_children(|c| {
                c.spawn(Node {
                    width: percent(100),
                    column_gap: px(12),
                    align_items: AlignItems::Center,
                    ..default()
                })
                .with_children(|r| {
                    r.spawn((
                        Portrait,
                        ImageNode::from_atlas_image(
                            drawn.0.clone(),
                            TextureAtlas {
                                layout: layout.clone(),
                                index: 0,
                            },
                        ),
                        Node {
                            display: Display::None,
                            flex_shrink: 0.0,
                            ..default()
                        },
                    ));
                    r.spawn(Node {
                        row_gap: px(2),
                        // What the picture leaves, however long the lines are.
                        flex_basis: px(0),
                        flex_grow: 1.0,
                        ..column()
                    })
                    .with_children(|c| {
                        let title = kit.bold("", 16.0, GOLD);
                        c.spawn((Needs::MessageTitle, Line::MessageTitle, title));
                        c.spawn((Needs::MessageText, Line::Message, kit.text("", 14.0, TEXT)));
                    });
                });
                c.spawn((Needs::Decide, row()))
                    .with_children(|r| work::decisions(r, &kit, adventure));
                c.spawn((Needs::Plan, row())).with_children(|r| {
                    let nudge = |icon: Icon, way: usize| {
                        let button = button(Action::Nudge(way), UiRect::all(px(4)), 38.0);
                        (Needs::Nudge, button, children![kit.icon(icon)])
                    };
                    r.spawn(nudge(Icon::UpLeft, 3));
                    r.spawn(nudge(Icon::DownLeft, 2));
                    r.spawn(kit.words("Confirm", Action::Confirm));
                    r.spawn(kit.words("Cancel", Action::Cancel));
                    r.spawn(nudge(Icon::DownRight, 1));
                    r.spawn(nudge(Icon::UpRight, 0));
                });
                c.spawn((Needs::Squad, row())).with_children(|r| {
                    r.spawn(kit.words("After any enemy", Action::Charge));
                    r.spawn(kit.words("Done", Action::Cancel));
                });
                far::asks(c, &kit, adventure);
            });
            far::pages(bottom, &kit, adventure);
            field::orders(bottom, &kit, adventure);
            threats::levels(bottom, &kit, adventure);
            bottom
                .spawn((Needs::Games, card(tray())))
                .with_children(|r| list_games(r, &kit, &games, desk.is_some(), shelf.is_some()));
            if shelf.is_some() {
                bottom.spawn((Needs::Shop, shop::panel()));
            }
            for (i, category) in categories.iter().enumerate() {
                bottom
                    .spawn((Needs::Menu(i), card(tray())))
                    .with_children(|r| {
                        for (kind, b) in adventure.buildings.iter().enumerate() {
                            if b.category != *category {
                                continue;
                            }
                            let build = Action::Tool(Tool::Build(kind));
                            r.spawn((
                                Needs::Known(kind),
                                button(build, UiRect::axes(px(4), px(6)), 82.0),
                            ))
                            .with_children(|c| {
                                c.spawn(picture(kind, Vec2::new(66.0, 48.0)));
                                c.spawn(kit.text(&b.name, 12.0, TEXT));
                                c.spawn((Line::Price(kind), kit.bold("", 12.0, GOLD)));
                            });
                        }
                    });
            }
            bottom
                .spawn((Needs::Tools, card(tray())))
                .with_children(|r| {
                    // On a narrow phone the second half goes below the first.
                    r.spawn(half()).with_children(|r| {
                        r.spawn(kit.tool(Icon::Look, "Look", Action::Tool(Tool::Look)));
                        r.spawn(kit.tool(Icon::Road, "Road", Action::Tool(Tool::Road)));
                        r.spawn(kit.tool(Icon::Block, "Block", Action::Tool(Tool::Roadblock)));
                        r.spawn(kit.tool(Icon::Clear, "Clear", Action::Tool(Tool::Clear)));
                    });
                    r.spawn(half()).with_children(|r| {
                        for (i, category) in categories.iter().enumerate() {
                            let all = &adventure.buildings;
                            let shown = all.iter().position(|b| b.category == *category);
                            r.spawn((
                                Needs::KnownIn(i),
                                button(Action::Menu(i), UiRect::axes(px(3), px(4)), 46.0),
                            ))
                            .with_children(|c| {
                                c.spawn(picture(shown.unwrap_or(0), Vec2::new(36.0, 24.0)));
                                c.spawn(kit.text(category, 11.0, TEXT));
                            });
                        }
                    });
                });
        });
}

/// Kept together, unless even this is too wide.
fn half() -> Node {
    Node {
        max_width: percent(100),
        ..row()
    }
}

/// A number over its name.
fn column_of_two() -> Node {
    Node {
        min_width: px(26),
        row_gap: px(0),
        ..column()
    }
}

/// The goals of this chapter with how far each is, and what to do next.
fn aims(
    below: &mut ChildSpawnerCommands,
    kit: &Kit,
    adventure: &Adventure,
    next: Option<(usize, &str)>,
) {
    let later = adventure.chapters.iter().map(|c| c.goals.len());
    let most = later.fold(adventure.goals.len(), usize::max);
    let mut aims = below.spawn((
        Needs::Aims,
        card(Node {
            width: px(250),
            padding: UiRect::all(px(6)),
            ..column()
        }),
    ));
    aims.with_children(|c| {
        c.spawn((
            Solid,
            Act(Action::Goals),
            Node {
                min_height: px(36),
                padding: UiRect::horizontal(px(6)),
                align_items: AlignItems::Center,
                ..default()
            },
        ))
        .with_children(|r| {
            r.spawn((Line::Standing, kit.bold("", 14.0, GOLD)));
        });
        // Above the goals: seen when they are folded away, and on a phone.
        if let Some((game, name)) = next {
            c.spawn((Needs::Won, row())).with_children(|r| {
                r.spawn(kit.words(&format!("Next: {name}"), Action::Open(game)));
            });
        }
        c.spawn((Needs::Lost, row())).with_children(|r| {
            r.spawn(kit.words("Start again", Action::Restart));
        });
        // As well when the goals are folded away.
        let warning = Node {
            padding: UiRect::new(px(6), px(6), px(0), px(6)),
            ..column()
        };
        c.spawn((Needs::Warning, warning)).with_children(|c| {
            c.spawn((Line::Warning, kit.bold("", 13.0, SHORT)));
        });
        let inner = Node {
            padding: UiRect::new(px(6), px(6), px(0), px(6)),
            row_gap: px(7),
            ..column()
        };
        c.spawn((Needs::Goals, inner)).with_children(|c| {
            for i in 0..most {
                c.spawn((Needs::Goal(i), column())).with_children(|c| {
                    c.spawn((Line::Goal(i), kit.text("", 13.0, TEXT)));
                    c.spawn((
                        Node {
                            height: px(5),
                            border_radius: BorderRadius::all(px(3)),
                            ..default()
                        },
                        BackgroundColor(BUTTON),
                    ))
                    .with_children(|c| {
                        c.spawn((
                            Bar(i),
                            Node {
                                height: percent(100),
                                border_radius: BorderRadius::all(px(3)),
                                ..default()
                            },
                            BackgroundColor(IN_USE),
                        ));
                    });
                });
            }
            c.spawn((Needs::Remark, Line::Remark, kit.text("", 13.0, QUIET)));
            c.spawn((Needs::Hint, Line::Hint, kit.text("", 13.0, GOLD)));
        });
    });
}

fn list_games(r: &mut ChildSpawnerCommands, kit: &Kit, games: &Games, opens: bool, shops: bool) {
    for (i, game) in games.all.iter().enumerate() {
        if i != games.now {
            let content::Adventure { name, author, .. } = &game.adventure;
            // It may be called the same as another.
            let name = match (i < games.ours, author.is_empty()) {
                (true, _) => name.clone(),
                (false, true) => format!("{name} (opened)"),
                (false, false) => format!("{name}, by {author}"),
            };
            r.spawn(kit.words(&name, Action::Open(i)));
        }
    }
    if opens && cfg!(any(target_os = "android", target_arch = "wasm32")) {
        r.spawn(kit.words("Open a file", Action::Pick));
    }
    if shops {
        r.spawn(kit.words("Workshop", Action::Workshop(Stall::Open)));
    }
    r.spawn(kit.words("Start again", Action::Restart));
    if games.now >= games.ours {
        r.spawn(kit.words("Remove this", Action::Remove));
    }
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

fn write_lines(
    world: Res<World>,
    play: Res<Play>,
    mut lines: Query<(&Line, &mut Text, &mut TextColor)>,
) {
    let Some(town) = world.town() else { return };
    let totals = words::totals(town);
    let goals = words::goals(town);
    let news = town
        .news()
        .map(|n| words::news(town, n))
        .unwrap_or_default();
    let message = words::message(&play, town);
    for (line, mut text, mut colour) in &mut lines {
        let new = match line {
            Line::Total(i) => {
                let shade = if totals[*i].short { SHORT } else { TEXT };
                colour.set_if_neq(TextColor(shade));
                totals[*i].amount.clone()
            }
            Line::Standing => words::standing(town),
            Line::Speed if play.paused => "Paused".into(),
            Line::Speed => play.speed_in_words(),
            Line::Goal(i) => goals.get(*i).map_or_else(String::new, |g| g.0.clone()),
            Line::Remark => words::remark(town),
            Line::Warning => threats::warnings(town),
            Line::Mood => threats::mood(town),
            Line::Hint => words::hint(town),
            Line::NewsTitle => news.title.clone(),
            Line::News => news.text.clone(),
            Line::MessageTitle => message.title.clone(),
            Line::Message => message.text.clone(),
            Line::Army => army::soldiers(town),
            Line::Danger => army::danger(town),
            Line::Labour => work::labour(town),
            Line::Staff(kind) => {
                let (staff, short) = work::staff(town, *kind);
                colour.set_if_neq(TextColor(if short { SHORT } else { QUIET }));
                staff
            }
            Line::Turn(kind) => work::turn(town, *kind).into(),
            Line::TurnHere => work::turn_here(town, play.inspected()),
            Line::Keep(good) => work::kept(town, play.inspected(), *good),
            Line::Field(what) => field::says(*what, &world, town, &play),
            Line::Price(kind) => {
                let price = town.price(*kind);
                let short = i64::from(price) > i64::from(town.money());
                colour.set_if_neq(TextColor(if short { SHORT } else { GOLD }));
                format!("{price} {}", town.rules().adventure.rules.currency)
            }
        };
        if text.0 != new {
            text.0 = new;
        }
    }
}

fn show_state(
    world: Res<World>,
    play: Res<Play>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut parts: Query<(&Needs, &mut Node)>,
    mut buttons: Query<(&Act, &mut BackgroundColor)>,
) {
    let Some(town) = world.town() else { return };
    let afield = matches!(*world, World::Field(_));
    let news = town.news();
    let asks = news.is_some_and(|n| n.asks().is_some());
    let kinds = &town.rules().adventure.buildings;
    let categories = categories(&town.rules().adventure);
    let words::Said { title, text } = words::message(&play, town);
    let remark = !words::remark(town).is_empty();
    let hint = town.hint().is_some();
    let warning = !threats::warnings(town).is_empty();
    let levels = play.levels && !play.choosing && !play.shopping && !play.asks();
    let goals = town.goals().len();
    let message = !title.is_empty() || !text.is_empty();
    // On a phone, news and the goals do not fit together, nor on its side the
    // goals and what the player is doing.
    let crowded = news.is_some()
        || play.page.is_some()
        || play.shopping
        || levels
        || window.height() < 500.0 && (message || play.menu.is_some());
    let refused = play.plan.as_ref().is_some_and(|p| town.check(p).is_err());
    for (needs, mut node) in &mut parts {
        let show = match needs {
            Needs::Field(part) => field::shows(*part, &world, town, &play),
            // What the town has to say waits until the player is back there.
            _ if afield => false,
            Needs::Town => true,
            Needs::Aims => !crowded && (goals > 0 || remark || hint || warning),
            Needs::Goals => !play.goals_folded,
            Needs::Goal(i) => *i < goals,
            Needs::Remark => remark,
            Needs::Warning => warning,
            Needs::Mood => town.mood().is_some(),
            Needs::Levels => levels,
            Needs::Tools => !play.levels,
            Needs::Lost => town.outcome() == Outcome::Lost,
            Needs::Hint => hint,
            Needs::Won => town.outcome() == Outcome::Won,
            Needs::News => news.is_some(),
            Needs::Read => news.is_some() && !asks,
            Needs::Answer => asks,
            Needs::Message => message,
            Needs::MessageTitle => !title.is_empty(),
            Needs::MessageText => !text.is_empty(),
            Needs::Games => play.choosing,
            Needs::Shop => play.shopping,
            // On a phone on its side there is only room for one or the other.
            Needs::Page(page) => {
                play.page == Some(*page) && (play.who.is_none() || window.height() >= 500.0)
            }
            Needs::Asks => play.who.is_some(),
            Needs::Errand(who, errand) => play.who == Some(*who) && far::is_offered(town, *errand),
            Needs::Muster(on) => town.is_mustered() != *on,
            Needs::Danger => !army::danger(town).is_empty(),
            Needs::Tribute(invasion) => town.threats().any(|(i, _)| i == *invasion),
            Needs::Squad => {
                let own = |s: &sim::war::Squad| Some(s.id) == play.squad && !s.foe && !s.leaving;
                play.page.is_none() && !play.asks() && town.squads().iter().any(own)
            }
            Needs::Plan => play.asks(),
            Needs::Nudge => play.planned_building().is_some(),
            Needs::Undo => play.can_undo(),
            Needs::Staff(kind) => work::stands(town, *kind),
            Needs::Decide => play.inspected().is_some(),
            Needs::StaffThis => work::has_jobs(town, play.inspected()),
            Needs::Keep(good) => work::stores(town, play.inspected(), *good),
            // Out of the way while the player finds the right place.
            Needs::Menu(category) => play.menu == Some(*category) && play.plan.is_none(),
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
            Action::Pause => play.paused,
            Action::Confirm => !refused,
            Action::Page(page) => play.page == Some(page),
            Action::Staff(kind) => town.staffing(kind) == content::Staffing::First,
            // On the map of the world it has no button to colour.
            Action::Lead(lead) => field::is_on(lead, town, &play.fight),
            Action::Goals | Action::Workshop(_) | Action::About(Who::City(_)) => continue,
            Action::About(who) => play.who == Some(who),
            Action::Errand(errand) => {
                colour.set_if_neq(BackgroundColor(far::colour(town, errand)));
                continue;
            }
            _ => false,
        };
        colour.set_if_neq(BackgroundColor(if in_use { IN_USE } else { BUTTON }));
    }
}

fn show_pause(play: Res<Play>, mut sign: Single<&mut ImageNode, With<PauseSign>>) {
    let icon = if play.paused { Icon::Play } else { Icon::Pause };
    if let Some(atlas) = &mut sign.texture_atlas
        && atlas.index != icon as usize
    {
        atlas.index = icon as usize;
    }
}

fn show_goals(world: Res<World>, mut bars: Query<(&Bar, &mut Node, &mut BackgroundColor)>) {
    let World::Game(town) = &*world else { return };
    let goals = words::goals(town);
    for (bar, mut node, mut colour) in &mut bars {
        let done = goals.get(bar.0).map_or(0.0, |g| g.1);
        if node.width != percent(done * 100.0) {
            node.width = percent(done * 100.0);
        }
        colour.set_if_neq(BackgroundColor(if done >= 1.0 { DONE } else { IN_USE }));
    }
}

/// The building in hand or selected, seen from the same side as on the map.
fn show_portrait(
    world: Res<World>,
    play: Res<Play>,
    art: Res<Art>,
    turns: Res<crate::Turns>,
    part: Option<Single<(&mut Node, &mut ImageNode), With<Portrait>>>,
) {
    let (World::Game(town), Some(mut part)) = (&*world, part) else {
        return;
    };
    let selected = play.selected.and_then(|id| town.building(id));
    let shown = match (play.tool, selected) {
        _ if play.choosing
            || play.shopping
            || play.page.is_some()
            || play.leaving != Leaving::No
            || play.notice.is_some() =>
        {
            None
        }
        (_, Some(b)) => Some((b.kind, b.level)),
        (Tool::Build(kind), None) => Some((kind, 0)),
        _ => None,
    };
    let (node, image) = &mut *part;
    let display = if shown.is_some() {
        Display::Flex
    } else {
        Display::None
    };
    if node.display != display {
        node.display = display;
    }
    let Some((kind, level)) = shown else { return };
    let (new, [width, height]) = portrait(&art, kind, level, turns.0, Vec2::new(84.0, 72.0));
    if image
        .texture_atlas
        .as_ref()
        .is_some_and(|a| a.index != new.index)
        && let Some(atlas) = &mut image.texture_atlas
    {
        atlas.index = new.index;
    }
    if node.width != width || node.height != height {
        (node.width, node.height) = (width, height);
    }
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
