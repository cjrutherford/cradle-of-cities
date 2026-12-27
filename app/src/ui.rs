//! Buttons and text over the map. Sized for thumbs on a narrow phone.

mod army;
mod books;
mod economy;
mod far;
mod field;
mod icons;
pub mod panel;
mod rows;
pub mod scroll;
mod shop;
mod story;
pub mod threats;
pub(crate) mod words;
mod work;

use bevy::asset::AssetId;
use bevy::prelude::*;
use bevy::time::Real;
use bevy::window::PrimaryWindow;
use content::Adventure;

use crate::bench::Bench;
use crate::draw::Drawn;
use crate::edges::Edge;
use crate::play::{Act, Action, Hold, Leaving, Page, Play, Solid, Tool, Who};
use crate::story::Stage;
use crate::workshop::Shelf;
use crate::{Art, BENCH_WALKERS, Begin, Games, World};
use icons::Icon;
use panel::Tab;
use scroll::{page, rest, strip};
use sim::town::{Outcome, Town};
use sim::world::Errand;

// Aegean blue, fired clay and bronze.
const PANEL: Color = Color::srgb(0.045, 0.105, 0.14);
const RIM: Color = Color::srgb(0.73, 0.52, 0.28);
const BUTTON: Color = Color::srgb(0.105, 0.21, 0.26);
const PRESSED: Color = Color::srgb(0.42, 0.27, 0.17);
const IN_USE: Color = Color::srgb(0.61, 0.255, 0.105);
const TEXT: Color = Color::srgb(0.96, 0.92, 0.84);
const QUIET: Color = Color::srgb(0.84, 0.76, 0.64);
const GOLD: Color = Color::srgb(1.0, 0.80, 0.42);
const SHORT: Color = Color::srgb(1.0, 0.52, 0.38);
const DONE: Color = Color::srgb(0.64, 0.82, 0.45);

/// How wide a card of text is where there is room.
const CARD: f32 = 420.0;
/// How wide a button in the bar is, so that a thumb finds it.
const LEAST: f32 = 48.0;
/// How high the painted band over the bar is.
const BAND: f32 = 9.0;
/// Narrower than this is a phone held upright, and lower one on its side.
const NARROW: f32 = 600.0;
const LOW: f32 = 500.0;

/// All of the interface, over the whole window.
#[derive(Component)]
struct Screen;

/// What moves when the window has another shape.
#[derive(Component, Clone, Copy)]
enum Part {
    Middle,
    /// Goals and news.
    Above,
    /// The sheet with whatever the player is doing.
    Below,
    /// Buttons at the side of the map.
    Side,
}

#[derive(Component, Clone, Copy)]
enum Line {
    Coverage,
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
    /// What the button that helps the selected building says.
    Remedy,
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
    /// Whatever the player is doing, or looking at.
    Sheet,
    /// The bar: what is in hand, or the kinds of buildings there are.
    Tools,
    Coverage,
    Categories,
    /// To put away what the sheet shows.
    Close,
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
    FindSite,
    ConfirmPlan,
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
    Remedy,
    /// Of the selected building's panel.
    Tabs,
    Tab(Tab),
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

/// Leads to what helps the selected building.
#[derive(Component)]
struct Remedy;

#[derive(Component)]
struct Speed;

/// What the interface is made from.
#[derive(Resource)]
struct Kit {
    bold: Handle<Font>,
    icons: Handle<Image>,
    icon_layout: Handle<TextureAtlasLayout>,
    band: Handle<Image>,
    painted: Handle<Image>,
    cells: Handle<TextureAtlasLayout>,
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
    let mut images = app.world_mut().resource_mut::<Assets<Image>>();
    let (icons, band) = (images.add(image), images.add(icons::band()));
    let painted = images.add(crate::art::alone(
        package::picture::decode(include_bytes!("../../pictures/controls.png"))
            .expect("painted interface icons"),
    ));
    let mut layouts = app.world_mut().resource_mut::<Assets<TextureAtlasLayout>>();
    let icon_layout = layouts.add(layout);
    let cells = layouts.add(TextureAtlasLayout::from_grid(
        UVec2::splat(96),
        4,
        4,
        None,
        None,
    ));
    app.insert_resource(Kit {
        bold,
        icons,
        icon_layout,
        painted,
        cells,
        band,
    })
    .add_plugins((scroll::plugin, story::plugin))
    .add_systems(Begin, setup.after(crate::draw::setup))
    .add_systems(
        Update,
        (
            (
                write_lines,
                show_state,
                fit,
                show_pause,
                show_goals,
                show_portrait,
                show_remedy.before(show_state),
                rows::show,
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
    fn painted(&self, index: usize, side: f32) -> impl Bundle + use<> {
        let atlas = TextureAtlas {
            layout: self.cells.clone(),
            index,
        };
        (
            ImageNode::from_atlas_image(self.painted.clone(), atlas),
            Node {
                width: px(side),
                height: px(side),
                flex_shrink: 0.0,
                align_self: AlignSelf::Center,
                ..default()
            },
        )
    }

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
            button(action, UiRect::axes(px(3), px(4)), LEAST),
            children![self.icon(icon), self.text(label, 13.0, TEXT)],
        )
    }

    fn words(&self, label: &str, action: Action) -> impl Bundle + use<> {
        (
            button(action, UiRect::axes(px(14), px(6)), 64.0),
            children![self.bold(label, 14.0, TEXT)],
        )
    }

    /// One of a list, as wide as the list.
    fn choice(&self, label: &str, action: Action) -> impl Bundle + use<> {
        (choice(action), children![self.bold(label, 14.0, TEXT)])
    }
}

fn choice(action: Action) -> impl Bundle {
    let mut bundle = button(action, UiRect::axes(px(12), px(6)), 0.0);
    bundle.2.align_items = AlignItems::Stretch;
    bundle
}

fn button(action: Action, padding: UiRect, least: f32) -> (Solid, Act, Node, BackgroundColor) {
    (
        Solid,
        Act(action),
        Node {
            min_width: px(least),
            min_height: px(46),
            // A row of them scrolls, and does not squeeze them.
            flex_shrink: 0.0,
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

/// Holds one thing at a time. Its page scrolls when it is long.
fn sheet() -> impl Bundle {
    card(Node {
        width: px(CARD),
        max_width: percent(100),
        min_height: px(0),
        padding: UiRect::all(px(10)),
        ..column(8.0)
    })
}

fn column(gap: f32) -> Node {
    Node {
        flex_direction: FlexDirection::Column,
        row_gap: px(gap),
        ..default()
    }
}

/// Around a button that has no panel under it.
fn over_map() -> impl Bundle {
    card(Node {
        padding: UiRect::all(px(2)),
        ..default()
    })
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
    pictured(index, size, fits)
}

fn pictured(index: usize, size: Vec2, fits: Vec2) -> (TextureAtlas, [Val; 2]) {
    let size = size * (fits / size).min_element();
    let atlas = TextureAtlas {
        layout: Handle::default(),
        index,
    };
    (atlas, [px(size.x), px(size.y)])
}

fn setup(
    mut commands: Commands,
    mut play: ResMut<Play>,
    world: Res<World>,
    games: Res<Games>,
    shelf: Option<Res<Shelf>>,
    kit: Res<Kit>,
    art: Res<Art>,
    drawn: Res<Drawn>,
    mut layouts: ResMut<Assets<TextureAtlasLayout>>,
    old: Query<Entity, With<Screen>>,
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
    let current = &games.all[games.now].adventure;
    let (categories, groups) = build_menus(adventure, current);
    play.build_groups = groups;

    let screen = Node {
        position_type: PositionType::Absolute,
        width: percent(100),
        height: percent(100),
        flex_direction: FlexDirection::Column,
        ..default()
    };
    commands.spawn((Screen, screen)).with_children(|screen| {
        let top = Node {
            padding: UiRect::all(px(6)),
            column_gap: px(8),
            align_items: AlignItems::Center,
            flex_shrink: 0.0,
            ..default()
        };
        screen
            .spawn((Edge::Top, Solid, top, BackgroundColor(PANEL)))
            .with_children(|top| {
                time_controls(top, &kit);
                rest(top, Needs::Town, |totals| {
                    // All of it is one button, that opens the books.
                    let edge = UiRect::axes(px(10), px(3));
                    let mut open = button(Action::Page(Page::Books), edge, 0.0);
                    open.2.flex_direction = FlexDirection::Row;
                    open.2.column_gap = px(12);
                    totals.spawn(open).with_children(|totals| {
                        let values = words::totals(town);
                        // Separate money, people, stores and the date. Mood is optional.
                        let stores = 5 + usize::from(town.mood().is_some());
                        for (i, total) in values.iter().enumerate() {
                            if i == 2 || i == stores || i + 1 == values.len() {
                                totals.spawn((
                                    Node {
                                        width: px(1),
                                        height: px(28),
                                        flex_shrink: 0.0,
                                        ..default()
                                    },
                                    BackgroundColor(RIM),
                                ));
                            }
                            let icon = match (i, total.name.as_str()) {
                                (0, _) => Some(0),
                                (2, _) => Some(1),
                                (_, "Food") => Some(2),
                                (_, "Fleece") => Some(3),
                                (_, "Oil") => Some(4),
                                (_, "Grapes") => Some(5),
                                (_, "Marble") => Some(6),
                                (_, "Copper") => Some(7),
                                (_, "Arms") => Some(11),
                                (_, "Wine") => Some(15),
                                _ => None,
                            };
                            let two = Node {
                                min_width: px(34),
                                ..column(0.0)
                            };
                            totals
                                .spawn(Node {
                                    column_gap: px(4),
                                    ..default()
                                })
                                .with_children(|pair| {
                                    if let Some(icon) = icon {
                                        pair.spawn(kit.painted(icon, 26.0));
                                    }
                                    pair.spawn(two).with_children(|c| {
                                        c.spawn((Line::Total(i), kit.bold("", 17.0, TEXT)));
                                        let name = kit.text(&total.name, 13.0, QUIET);
                                        c.spawn((TextLayout::no_wrap(), name));
                                    });
                                });
                        }
                    });
                });
                field::sides(top, &kit, adventure);
            });

        // What does not fit here scrolls, so that nothing covers anything else.
        let middle = Node {
            flex_grow: 1.0,
            flex_basis: px(0),
            min_height: px(0),
            padding: UiRect::all(px(6)),
            column_gap: px(6),
            row_gap: px(6),
            ..default()
        };
        screen
            .spawn((Edge::Sides, Part::Middle, middle))
            .with_children(|middle| {
                let above = Node {
                    max_width: px(CARD),
                    min_height: px(0),
                    ..column(6.0)
                };
                middle.spawn((Part::Above, above)).with_children(|above| {
                    aims(above, &kit, adventure, games.next());
                    field::alert(above, &kit, adventure);
                    news(above, &kit);
                });
                let below = Node {
                    min_height: px(0),
                    align_items: AlignItems::Center,
                    ..column(6.0)
                };
                middle.spawn((Part::Below, below)).with_children(|below| {
                    below.spawn((Needs::Sheet, sheet())).with_children(|c| {
                        page(c, (), |c| {
                            about(c, &kit, &layout, &drawn);
                            strip(c, Needs::Tabs, JustifyContent::FlexStart, |r| {
                                for tab in Tab::ALL {
                                    // All of them fit on a narrow phone.
                                    let edge = UiRect::axes(px(10), px(6));
                                    r.spawn((
                                        Needs::Tab(tab),
                                        button(Action::Tab(tab), edge, 46.0),
                                        children![kit.bold(tab.name(), 14.0, TEXT)],
                                    ));
                                }
                            });
                            c.spawn(rows::list(rows::Rows::Building));
                            strip(c, Needs::Decide, JustifyContent::Center, |r| {
                                work::decisions(r, &kit, adventure);
                            });
                            far::asks(c, &kit, adventure);
                            far::pages(c, &kit, adventure);
                            if shelf.is_some() {
                                c.spawn((Needs::Shop, shop::panel()));
                            }
                        });
                        answers(c, &kit);
                    });
                    field::orders(below, &kit, adventure);
                    for (i, group) in play.build_groups.iter().enumerate() {
                        let tray = card(Node {
                            max_width: percent(100),
                            flex_shrink: 0.0,
                            padding: UiRect::all(px(6)),
                            ..default()
                        });
                        below.spawn((Needs::Menu(i), tray)).with_children(|c| {
                            strip(c, (), JustifyContent::Center, |r| {
                                for &kind in group {
                                    let b = &adventure.buildings[kind];
                                    let build = Action::Tool(Tool::Build(kind));
                                    let press = button(build, UiRect::axes(px(4), px(6)), 88.0);
                                    r.spawn((Needs::Known(kind), press)).with_children(|c| {
                                        c.spawn(picture(kind, Vec2::new(84.0, 60.0)));
                                        c.spawn(kit.text(&b.name, 12.0, TEXT));
                                        c.spawn((Line::Price(kind), kit.bold("", 12.0, GOLD)));
                                    });
                                }
                            });
                        });
                    }
                });
                // Over the map, as they are about the map.
                let side = Node {
                    position_type: PositionType::Absolute,
                    top: px(6),
                    right: px(6),
                    ..column(6.0)
                };
                middle.spawn((Part::Side, side)).with_children(|c| {
                    let turn = kit.tool(Icon::Turn, "Turn", Action::Turn);
                    c.spawn(over_map()).with_child(turn);
                    let undo = kit.tool(Icon::Undo, "Undo", Action::Undo);
                    c.spawn((Needs::Undo, over_map())).with_child(undo);
                });
            });

        let bar = Node {
            flex_shrink: 0.0,
            padding: UiRect::all(px(6)),
            ..column(4.0)
        };
        screen
            .spawn((Edge::Bottom, Solid, bar, BackgroundColor(PANEL)))
            .with_children(|bar| {
                bar.spawn((
                    ImageNode::new(kit.band.clone())
                        .with_color(IN_USE)
                        .with_mode(NodeImageMode::Tiled {
                            tile_x: true,
                            tile_y: false,
                            stretch_value: BAND / icons::BAND as f32,
                        }),
                    Node {
                        position_type: PositionType::Absolute,
                        top: px(0),
                        left: px(0),
                        right: px(0),
                        height: px(BAND),
                        ..default()
                    },
                ));
                let below_band = Node {
                    margin: UiRect::top(px(BAND - 2.0)),
                    ..column(0.0)
                };
                bar.spawn(below_band).with_children(|bar| {
                    strip(bar, Needs::Tools, JustifyContent::Center, |r| {
                        tools(r, &kit, adventure);
                    });
                    bar.spawn((Needs::Coverage, column(3.0)))
                        .with_children(|c| {
                            c.spawn((Line::Coverage, kit.bold("", 13.0, TEXT)));
                            strip(c, (), JustifyContent::Center, |r| {
                                r.spawn(kit.words("Close", Action::Tool(Tool::Look)));
                                for (i, s) in adventure.services.iter().enumerate() {
                                    r.spawn(kit.words(&s.name, Action::Coverage(i)));
                                }
                            });
                        });
                    // In the place of the tools, and not above them.
                    strip(bar, Needs::Categories, JustifyContent::Center, |r| {
                        r.spawn(kit.tool(Icon::Clear, "Close", Action::Tool(Tool::Look)));
                        for (i, category) in categories.iter().enumerate() {
                            let shown = play.build_groups[i][0];
                            let press = button(Action::Menu(i), UiRect::axes(px(5), px(4)), LEAST);
                            r.spawn((Needs::KnownIn(i), press)).with_children(|c| {
                                let icon = match *category {
                                    "Homes" => Some(8),
                                    "Food" => Some(2),
                                    "Industry" => Some(9),
                                    "Services" => Some(15),
                                    "Defence" => Some(11),
                                    "Sacred" => Some(12),
                                    "Beauty" => Some(14),
                                    _ => None,
                                };
                                if let Some(i) = icon {
                                    c.spawn(kit.painted(i, 28.0));
                                } else {
                                    c.spawn(picture(shown, Vec2::new(38.0, 28.0)));
                                }
                                c.spawn(kit.text(category, 13.0, TEXT));
                            });
                        }
                    });
                    field::commands(bar, &kit, adventure);
                });
            });
    });
}

/// What the player has in hand, and what there is to look at.
fn tools(r: &mut ChildSpawnerCommands, kit: &Kit, adventure: &Adventure) {
    for (icon, label, action) in [
        (Icon::Look, "Look", Action::Tool(Tool::Look)),
        (Icon::Build, "Build", Action::Build),
        (Icon::Road, "Road", Action::Tool(Tool::Road)),
        (Icon::Block, "Block", Action::Tool(Tool::Roadblock)),
        (Icon::Clear, "Clear", Action::Tool(Tool::Clear)),
    ] {
        r.spawn(kit.tool(icon, label, action));
    }
    for (icon, label, page) in [
        (Icon::Work, "Work", Page::Work),
        (Icon::Army, "Army", Page::Army),
        (Icon::Gods, "Gods", Page::Gods),
        (Icon::World, "World", Page::World),
    ] {
        if page.is_in(adventure) {
            r.spawn(kit.tool(icon, label, Action::Page(page)));
        }
    }
    if !adventure.services.is_empty() {
        r.spawn(kit.tool(Icon::Coverage, "Coverage", Action::Coverage(0)));
    }
    r.spawn(kit.tool(Icon::Games, "Games", Action::Show(Stage::Adventures)));
}

fn time_controls(top: &mut ChildSpawnerCommands, kit: &Kit) {
    let node = Node {
        column_gap: px(2),
        flex_shrink: 0.0,
        ..default()
    };
    let press = |action, least| button(action, UiRect::axes(px(2), px(3)), least);
    top.spawn(node).with_children(|r| {
        r.spawn(press(Action::Slower, 36.0))
            .with_child(kit.icon(Icon::Slower));
        r.spawn((
            press(Action::Pause, 50.0),
            children![
                (PauseSign, kit.icon(Icon::Pause)),
                (Line::Speed, kit.text("", 11.0, TEXT)),
            ],
        ));
        r.spawn(press(Action::Faster, 36.0))
            .with_child(kit.icon(Icon::Faster));
    });
}

/// What the town has to tell, and to ask.
fn news(above: &mut ChildSpawnerCommands, kit: &Kit) {
    let node = Node {
        padding: UiRect::all(px(12)),
        min_height: px(0),
        ..column(8.0)
    };
    above.spawn((Needs::News, card(node))).with_children(|c| {
        c.spawn((Line::NewsTitle, kit.bold("", 16.0, GOLD)));
        page(c, (), |c| {
            c.spawn((Line::News, kit.text("", 14.0, TEXT)));
        });
        let row = || Node {
            column_gap: px(6),
            flex_shrink: 0.0,
            justify_content: JustifyContent::FlexEnd,
            ..default()
        };
        c.spawn((Needs::Read, row())).with_children(|r| {
            r.spawn(kit.words("OK", Action::Answer(false)));
        });
        c.spawn((Needs::Answer, row())).with_children(|r| {
            r.spawn(kit.words("Refuse", Action::Answer(false)));
            r.spawn(kit.words("Agree", Action::Answer(true)));
        });
    });
}

/// The building in hand or chosen, or whatever else there is to say.
fn about(
    c: &mut ChildSpawnerCommands,
    kit: &Kit,
    layout: &Handle<TextureAtlasLayout>,
    drawn: &Drawn,
) {
    let node = Node {
        column_gap: px(12),
        align_items: AlignItems::Center,
        ..default()
    };
    c.spawn((
        Needs::Message,
        Node {
            padding: UiRect::all(px(6)),
            border_radius: BorderRadius::all(px(6)),
            ..node
        },
        BackgroundColor(story::PAPER),
    ))
    .with_children(|r| {
        let atlas = TextureAtlas {
            layout: layout.clone(),
            index: 0,
        };
        r.spawn((
            Portrait,
            ImageNode::from_atlas_image(drawn.0.clone(), atlas),
            Node {
                display: Display::None,
                flex_shrink: 0.0,
                ..default()
            },
        ));
        r.spawn(Node {
            // What the picture leaves, however long the lines are.
            flex_basis: px(0),
            flex_grow: 1.0,
            ..column(2.0)
        })
        .with_children(|c| {
            let title = kit.bold("", 16.0, story::INK);
            c.spawn((Needs::MessageTitle, Line::MessageTitle, title));
            c.spawn((Needs::MessageText, Line::Message, kit.text("", 14.0, TEXT)));
            let mut helps = button(Action::Cancel, UiRect::axes(px(12), px(4)), 64.0);
            helps.2.align_self = AlignSelf::FlexStart;
            helps.2.margin.top = px(4);
            c.spawn((Needs::Remedy, Remedy, helps))
                .with_child((Line::Remedy, kit.bold("", 13.0, TEXT)));
        });
        let mut close = button(Action::Cancel, UiRect::all(px(4)), LEAST);
        close.2.align_self = AlignSelf::FlexStart;
        r.spawn((Needs::Close, close))
            .with_child(kit.icon(Icon::Clear));
    });
}

/// Under the page of a sheet, where they can always be seen.
fn answers(c: &mut ChildSpawnerCommands, kit: &Kit) {
    strip(c, Needs::Plan, JustifyContent::Center, |r| {
        let nudge = |icon: Icon, way: usize| {
            let button = button(Action::Nudge(way), UiRect::all(px(2)), 33.0);
            (Needs::Nudge, button, children![kit.icon(icon)])
        };
        r.spawn(nudge(Icon::UpLeft, 3));
        r.spawn(nudge(Icon::DownLeft, 2));
        r.spawn((Needs::ConfirmPlan, kit.words("Confirm", Action::Confirm)));
        r.spawn((Needs::FindSite, kit.words("Find site", Action::FindSite)));
        r.spawn(kit.words("Cancel", Action::Cancel));
        r.spawn(nudge(Icon::DownRight, 1));
        r.spawn(nudge(Icon::UpRight, 0));
    });
    strip(c, Needs::Squad, JustifyContent::Center, |r| {
        r.spawn(kit.words("After any enemy", Action::Charge));
    });
    strip(c, Needs::Asks, JustifyContent::Center, |r| {
        r.spawn(kit.words("Back", Action::Back));
    });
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
            max_width: percent(100),
            min_height: px(0),
            padding: UiRect::all(px(6)),
            ..column(4.0)
        }),
    ));
    aims.with_children(|c| {
        let head = Node {
            flex_shrink: 0.0,
            column_gap: px(4),
            ..default()
        };
        c.spawn(head).with_children(|r| {
            let fold = Node {
                min_height: px(36),
                flex_grow: 1.0,
                flex_basis: px(0),
                padding: UiRect::horizontal(px(6)),
                align_items: AlignItems::Center,
                ..default()
            };
            r.spawn((Solid, Act(Action::Goals), fold))
                .with_child((Line::Standing, kit.bold("", 14.0, GOLD)));
            let mut story = button(
                Action::Show(Stage::Briefing),
                UiRect::axes(px(9), px(4)),
                0.0,
            );
            story.2.min_height = px(36);
            r.spawn(story).with_child(kit.text("Story", 12.0, TEXT));
        });
        // Above the goals: seen when they are folded away, and on a phone.
        if let Some((game, name)) = next {
            c.spawn((Needs::Won, column(0.0))).with_children(|r| {
                r.spawn(kit.choice(&format!("Next: {name}"), Action::Open(game)));
            });
        }
        c.spawn((Needs::Lost, column(0.0))).with_children(|r| {
            r.spawn(kit.choice("Start again", Action::Restart));
        });
        // As well when the goals are folded away.
        let warning = Node {
            padding: UiRect::new(px(6), px(6), px(0), px(6)),
            flex_shrink: 0.0,
            ..column(0.0)
        };
        c.spawn((Needs::Warning, warning)).with_children(|c| {
            c.spawn((Line::Warning, kit.bold("", 13.0, SHORT)));
        });
        page(c, Needs::Goals, |c| {
            for i in 0..most {
                c.spawn((Needs::Goal(i), aim())).with_children(|c| {
                    c.spawn((Line::Goal(i), kit.text("", 13.0, TEXT)));
                    c.spawn((
                        Node {
                            height: px(7),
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
            c.spawn((Needs::Remark, aim()))
                .with_child((Line::Remark, kit.text("", 13.0, QUIET)));
            c.spawn((Needs::Hint, aim()))
                .with_child((Line::Hint, kit.text("", 13.0, GOLD)));
        });
    });
}

fn aim() -> Node {
    Node {
        padding: UiRect::horizontal(px(6)),
        ..column(4.0)
    }
}

/// A saved town keeps its own building IDs and unlocks. Use the current
/// adventure's menu labels for matching buildings, even after a category move.
pub(crate) fn build_menus<'a>(
    saved: &'a Adventure,
    current: &'a Adventure,
) -> (Vec<&'a str>, Vec<Vec<usize>>) {
    let mut categories = Vec::new();
    let mut indices = Vec::new();
    for b in &saved.buildings {
        let category = content::find(&current.buildings, &b.id).map_or(b.category.as_str(), |k| {
            current.buildings[k].category.as_str()
        });
        let index = categories
            .iter()
            .position(|&name| name == category)
            .unwrap_or_else(|| {
                categories.push(category);
                categories.len() - 1
            });
        indices.push(index);
    }
    let mut groups = vec![Vec::new(); categories.len()];
    for k in economy::order(saved) {
        groups[indices[k]].push(k);
    }
    (categories, groups)
}

pub fn known_categories(town: &Town, groups: &[Vec<usize>]) -> Vec<bool> {
    groups
        .iter()
        .map(|group| group.iter().any(|&k| town.is_known(k)))
        .collect()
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
    let state = play.inspected().and_then(|id| panel::state(town, id));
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
            Line::Goal(i) => goals.get(*i).map_or_else(String::new, |g| {
                colour.set_if_neq(TextColor(if g.1 >= 1.0 { DONE } else { TEXT }));
                if g.1 >= 1.0 {
                    format!("Done · {}", g.0)
                } else {
                    g.0.clone()
                }
            }),
            Line::Coverage => match play.coverage {
                Some(i) => {
                    let (_, served, total) = play.service_map(town);
                    format!(
                        "{}   {served}/{total} served · Blue provider · Green covered · Amber gap · Red danger",
                        town.rules().adventure.services[i].name
                    )
                }
                None => String::new(),
            },
            Line::Remark => words::remark(town),
            Line::Warning => threats::warnings(town),
            Line::Mood => threats::mood(town),
            Line::Hint => words::hint(town),
            Line::NewsTitle => news.title.clone(),
            Line::News => news.text.clone(),
            Line::MessageTitle => message.title.clone(),
            Line::Message => {
                let tone = state.as_ref().map_or_else(Default::default, |s| s.tone);
                colour.set_if_neq(TextColor(match tone {
                    panel::Tone::Good => Color::srgb(0.14, 0.30, 0.13),
                    panel::Tone::Bad => Color::srgb(0.52, 0.12, 0.055),
                    panel::Tone::Plain => story::INK,
                }));
                message.text.clone()
            }
            Line::Remedy => match &state {
                Some(panel::State {
                    remedy: Some(r), ..
                }) => r.0.clone(),
                _ => String::new(),
            },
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
    shelf: Option<Res<Shelf>>,
    window: Single<&Window, With<PrimaryWindow>>,
    hold: Res<Hold>,
    mut parts: Query<(&Needs, &mut Node)>,
    mut buttons: Query<
        (Entity, &Act, Has<story::Main>, &mut BackgroundColor),
        Without<story::Plain>,
    >,
) {
    let Some(town) = world.town() else { return };
    let afield = matches!(*world, World::Field(_));
    let news = town.news();
    let asks = news.is_some_and(|n| n.asks().is_some());
    let known = known_categories(town, &play.build_groups);
    let words::Said { title, text } = words::message(&play, town);
    let remark = !words::remark(town).is_empty();
    let hint = town.hint().is_some();
    let warning = !threats::warnings(town).is_empty();
    let goals = town.goals().len();
    let message = !title.is_empty() || !text.is_empty();
    let small = window.width() < NARROW || window.height() < LOW;
    let looks = play.page.is_some() || play.shopping;
    // On a phone what the player does leaves room for no more than what is urgent.
    let tapped = play.selected.is_some() || play.squad.is_some() || play.heard.is_some();
    let chosen = tapped || play.plan.is_some();
    let busy = small && (chosen || play.menu.is_some());
    let inspected = play.inspected();
    let tabs = inspected.map_or_else(Vec::new, |id| panel::tabs(town, id));
    let tab = play.tab_of(town);
    let helped = inspected.and_then(|id| panel::state(town, id)?.remedy);
    let refusal = play.plan.as_ref().and_then(|p| town.check(p).err());
    let find_site = play.planned_building().is_some_and(|(kind, _)| {
        crate::place::required_ground(town, kind).is_some()
            && matches!(
                refusal,
                Some(
                    sim::town::Refusal::NeedsTerrain(_)
                        | sim::town::Refusal::OffMap
                        | sim::town::Refusal::BadGround
                        | sim::town::Refusal::Occupied
                        | sim::town::Refusal::Uneven
                )
            )
    });
    for (needs, mut node) in &mut parts {
        let show = match needs {
            Needs::Field(part) => field::shows(*part, &world, town, &play),
            // What the town has to say waits until the player is back there.
            _ if afield => false,
            Needs::Town => true,
            Needs::Aims => {
                news.is_none() && !(small && looks) && (goals > 0 || remark || hint || warning)
            }
            Needs::Goals => !play.goals_folded && !busy,
            Needs::Goal(i) => *i < goals,
            Needs::Remark => remark,
            Needs::Warning => warning,
            Needs::Mood => town.mood().is_some(),
            Needs::Sheet => message || looks,
            Needs::Coverage => play.stages.is_empty() && play.coverage.is_some(),
            Needs::Tools => {
                play.stages.is_empty() && play.menu.is_none() && play.coverage.is_none()
            }
            Needs::Categories => play.stages.is_empty() && play.menu.is_some(),
            Needs::Close => message && !looks && !play.asks() && (tapped || play.notice.is_some()),
            Needs::Lost => town.outcome() == Outcome::Lost,
            Needs::Hint => hint,
            Needs::Won => town.outcome() == Outcome::Won,
            Needs::News => news.is_some() && !(small && looks),
            Needs::Read => news.is_some() && !asks,
            Needs::Answer => asks,
            Needs::Message => message,
            Needs::MessageTitle => !title.is_empty(),
            Needs::MessageText => !text.is_empty(),
            Needs::Shop => play.shopping,
            // The map of the world stays above whoever was chosen on it.
            Needs::Page(page) => {
                let stays = *page == Page::World && window.height() >= LOW;
                play.page == Some(*page) && (play.who.is_none() || stays)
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
            Needs::FindSite => find_site,
            Needs::ConfirmPlan => !find_site,
            Needs::Nudge => play.planned_building().is_some(),
            Needs::Undo => play.can_undo(),
            Needs::Staff(kind) => work::stands(town, *kind),
            Needs::Decide => inspected.is_some() && tab == Tab::Now,
            Needs::Remedy => helped.is_some(),
            Needs::Tabs => tabs.len() > 1,
            Needs::Tab(tab) => tabs.contains(tab),
            Needs::StaffThis => work::has_jobs(town, play.inspected()),
            Needs::Keep(good) => work::stores(town, play.inspected(), *good),
            // Out of the way while the player finds the right place.
            Needs::Menu(category) => play.menu == Some(*category) && play.plan.is_none(),
            Needs::Known(kind) => town.is_known(*kind),
            Needs::KnownIn(category) => known[*category],
        };
        let display = if show { Display::Flex } else { Display::None };
        if node.display != display {
            node.display = display;
        }
    }
    let pressed = match &*hold {
        Hold::OnPanel(press) => press.button.map(|b| b.0),
        _ => None,
    };
    for (id, act, main, mut colour) in &mut buttons {
        if pressed == Some(id) {
            colour.set_if_neq(BackgroundColor(PRESSED));
            continue;
        }
        let in_use = match act.0 {
            _ if main => true,
            // One thing at a time is in use, and a page is one.
            Action::Tool(Tool::Look) => play.tool == Tool::Look && play.menu.is_none() && !looks,
            Action::Tool(tool) => tool == play.tool,
            Action::Coverage(i) => play.coverage == Some(i),
            Action::Menu(category) => play.menu == Some(category),
            Action::Civilization(group) => group == play.civilization,
            Action::Choose(level) => level == play.chosen_level(town),
            Action::Pause => play.paused,
            Action::Confirm => refusal.is_none(),
            Action::Tab(own) => own == tab,
            // The orange of the others would hide the amounts that are short.
            Action::Page(Page::Books) => {
                let open = play.page == Some(Page::Books);
                colour.set_if_neq(BackgroundColor(if open { PRESSED } else { BUTTON }));
                continue;
            }
            Action::Page(page) => play.page == Some(page),
            Action::Staff(kind) => town.staffing(kind) == content::Staffing::First,
            // On the map of the world it has no button to colour.
            Action::Lead(lead) => field::is_on(lead, town, &play.fight),
            Action::Goals | Action::About(Who::City(_)) => {
                colour.set_if_neq(BackgroundColor(Color::NONE));
                continue;
            }
            Action::Workshop(stall) => shop::is_on(stall, shelf.as_deref()),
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

/// On its side a phone has room beside the sheet, and not above it.
fn fit(window: Single<&Window, With<PrimaryWindow>>, mut parts: Query<(&Part, &mut Node)>) {
    const SIDE: f32 = 64.0;
    let low = window.height() < LOW;
    for (part, mut node) in &mut parts {
        let mut new = node.clone();
        match part {
            Part::Middle if low => new.flex_direction = FlexDirection::Row,
            Part::Middle => new.flex_direction = FlexDirection::Column,
            Part::Above => {
                new.margin.right = if low { px(0) } else { px(SIDE) };
                new.flex_grow = if low { 1.0 } else { 0.0 };
                new.flex_basis = if low { px(0) } else { auto() };
                // The buttons at the side need this much.
                new.min_height = if low { px(0) } else { px(120) };
            }
            Part::Below => {
                new.margin = match low {
                    true => UiRect::new(auto(), px(SIDE), auto(), px(0)),
                    false => UiRect::top(auto()),
                };
                new.max_width = if low { px(CARD) } else { percent(100) };
                new.max_height = if low { percent(100) } else { auto() };
            }
            Part::Side => {}
        }
        node.set_if_neq(new);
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
        colour.set_if_neq(BackgroundColor(if done >= 1.0 { DONE } else { GOLD }));
    }
}

/// The button does what helps now.
fn show_remedy(world: Res<World>, play: Res<Play>, mut button: Query<&mut Act, With<Remedy>>) {
    let state = world.town().zip(play.inspected());
    let state = state.and_then(|(town, id)| panel::state(town, id));
    let Some((_, action)) = state.and_then(|s| s.remedy) else {
        return;
    };
    for mut act in &mut button {
        if act.0 != action {
            act.0 = action;
        }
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
    let fits = Vec2::new(84.0, 72.0);
    let shown = match (play.tool, selected) {
        _ if play.shopping
            || play.page.is_some()
            || play.leaving != Leaving::No
            || play.notice.is_some() =>
        {
            None
        }
        (_, Some(b)) => Some(portrait(&art, b.kind, b.level, turns.0, fits)),
        (Tool::Build(kind), None) => Some(portrait(&art, kind, 0, turns.0, fits)),
        _ => play.heard.as_ref().map(|heard| {
            let look = art.0.walker(heard.kind);
            // Towards the player, however the map is turned.
            const FACING: usize = 0;
            pictured(look.frame(FACING, 0.0), look.shape(FACING).0, fits)
        }),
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
    let Some((new, [width, height])) = shown else {
        return;
    };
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

#[cfg(test)]
mod menu_tests {
    use super::*;

    #[test]
    fn theatre_moves_to_culture_without_changing_saved_ids_or_unlocks() {
        let mut checked = 0;
        for current in crate::games() {
            let Some(k) = content::find(&current.buildings, "theatre") else {
                continue;
            };
            assert_eq!(current.buildings[k].category, "Culture");
            let mut saved = current.clone();
            saved.buildings[k].category = "Services".into();
            let (names, groups) = build_menus(&saved, &current);
            let culture = names.iter().position(|&s| s == "Culture").unwrap();
            assert!(groups[culture].contains(&k));
            assert_eq!(groups.iter().flatten().filter(|&&id| id == k).count(), 1);
            let town = crate::new_town(saved.clone()).unwrap();
            if current.name == "First City" {
                assert!(known_categories(&town, &groups)[culture]);
            }
            let (names, groups) = build_menus(&saved, &saved);
            assert_eq!(
                names[groups.iter().position(|g| g.contains(&k)).unwrap()],
                "Services"
            );
            checked += 1;
        }
        assert!(checked > 0);
    }
}
