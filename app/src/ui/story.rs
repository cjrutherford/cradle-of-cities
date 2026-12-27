//! What fills the screen instead of the town: the title, the games there are,
//! scenes, and what is written on papyrus.

use bevy::prelude::*;
use bevy::window::PrimaryWindow;
use content::Adventure;
use sim::town::{Outcome, Town};
use std::collections::HashMap;

use super::scroll::{page_on, strip_on};
use super::{BAND, GOLD, IN_USE, Kit, LOW, QUIET, RIM, Screen, TEXT};
use super::{button, card, column, icons, pictured, words};
use crate::archive::{self, Op};
use crate::draw::Drawn;
use crate::edges::Edge;
use crate::play::{Act, Action, Leaving, Play, Solid};
use crate::saves::{self, Keeper};
use crate::sound::{Dial, Level, Levels};
use crate::story::{self, Stage};
use crate::workshop::{Shelf, Stall};
use crate::{Art, Begin, Games, World};

pub(super) const PAPER: Color = Color::srgb(0.87, 0.79, 0.62);
pub(super) const INK: Color = Color::srgb(0.16, 0.09, 0.05);
const FADED: Color = Color::srgb(0.36, 0.24, 0.15);
/// Over the town, so that the words before it stand out.
const SHADE: Color = Color::srgba(0.05, 0.03, 0.02, 0.86);
const DARK: Color = Color::srgb(0.06, 0.04, 0.032);

/// As wide as lines that are easy to read.
const WIDE: f32 = 640.0;

/// Over the whole window, for as long as the game runs.
#[derive(Component)]
pub(super) struct Curtain;

/// Can be tapped, but looks like no button.
#[derive(Component)]
pub(super) struct Plain;

/// The button that goes on.
#[derive(Component)]
pub(super) struct Main;

/// All that decides what is on the curtain, so that it is made anew when any of
/// it changes and only then.
#[derive(PartialEq)]
struct Key {
    stage: Stage,
    civilization: Option<usize>,
    leaving: Leaving,
    notice: Option<String>,
    window: IVec2,
    games: (usize, usize),
    levels: Levels,
    reduced_motion: bool,
}

#[derive(Resource, Default)]
struct Shown {
    /// What the curtain shows. Unknown at first, since that of the town before may
    /// still be up.
    key: Option<Option<Key>>,
    /// Of the pictures in the town.
    layout: Handle<TextureAtlasLayout>,
    emblem: Option<Handle<Image>>,
    /// Imported files and built-in illustrations, cached separately from town sprites.
    own: HashMap<String, Option<(Handle<Image>, Vec2)>>,
}

pub(super) fn plugin(app: &mut App) {
    app.init_resource::<Shown>()
        .add_systems(Begin, anew.after(crate::draw::setup))
        // Another game begins before.
        .add_systems(
            Update,
            show.after(crate::Look)
                .before(super::show_state)
                .run_if(crate::playing),
        );
}

impl Shown {
    /// Whether the curtain has to change for this, which it is then taken to show.
    fn turns_to(&mut self, key: Option<Key>) -> bool {
        let key = Some(key);
        let changes = self.key != key;
        self.key = key;
        changes
    }
}

fn anew(
    mut commands: Commands,
    mut shown: ResMut<Shown>,
    art: Res<Art>,
    mut layouts: ResMut<Assets<TextureAtlasLayout>>,
    curtain: Query<(), With<Curtain>>,
) {
    *shown = Shown {
        layout: layouts.add(art.0.layout.clone()),
        ..default()
    };
    if curtain.is_empty() {
        let node = Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            display: Display::None,
            ..column(8.0)
        };
        let over = GlobalZIndex(5);
        commands.spawn((Curtain, Edge::All, Solid, over, node, BackgroundColor(DARK)));
    }
}

/// What the screens are written from.
type Known<'w> = (
    Res<'w, World>,
    Res<'w, Play>,
    Res<'w, Games>,
    Res<'w, Art>,
    Res<'w, Drawn>,
    Res<'w, Levels>,
);

fn show(
    mut commands: Commands,
    kit: Res<Kit>,
    (world, play, games, art, drawn, levels): Known,
    shops: Option<Res<Shelf>>,
    desk: Option<Res<crate::opened::Desk>>,
    keeper: Option<Res<Keeper>>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut shown: ResMut<Shown>,
    mut images: ResMut<Assets<Image>>,
    curtain: Single<(Entity, &mut Node, &mut BackgroundColor), With<Curtain>>,
    mut screens: Query<&mut Node, (With<Screen>, Without<Curtain>)>,
) {
    let Some(town) = world.town() else { return };
    let stage = play.stage();
    let either = |on: bool| if on { Display::Flex } else { Display::None };
    for mut screen in &mut screens {
        if screen.display != either(stage.is_none()) {
            screen.display = either(stage.is_none());
        }
    }
    let (curtain, mut node, mut colour) = curtain.into_inner();
    let key = stage.map(|stage| Key {
        stage,
        civilization: play.civilization,
        leaving: play.leaving,
        notice: play.notice.clone(),
        window: window.size().as_ivec2(),
        games: (games.all.len(), games.now),
        levels: *levels,
        reduced_motion: play.reduced_motion,
    });
    if !shown.turns_to(key) {
        return;
    }
    node.display = either(stage.is_some());
    let mut all = commands.entity(curtain);
    all.despawn_related::<Children>();
    let Some(stage) = stage else { return };

    let mut teller = Teller {
        kit: &kit,
        town,
        play: &play,
        games: &games,
        art: &art,
        drawn: &drawn,
        levels: *levels,
        size: window.size(),
        shown: &mut shown,
        images: &mut images,
        kept: keeper.is_some(),
        won: keeper.map_or_else(Vec::new, |_| saves::won()),
        opens: desk.is_some() && cfg!(any(target_os = "android", target_arch = "wasm32")),
        shops: shops.is_some(),
    };
    let asks = play.asks();
    colour.0 = match stage {
        _ if asks => DARK,
        Stage::Scene { scene, page } => {
            let page = teller.adventure().scenes[scene].pages.get(page);
            match page.is_some_and(|p| teller.find(games.now, &p.picture).is_some()) {
                true => DARK,
                false => Color::NONE,
            }
        }
        Stage::Adventures | Stage::Sound | Stage::Saves | Stage::Slot(_) | Stage::Campaign(_) => {
            DARK
        }
        _ => SHADE,
    };
    // Frame the artwork in sea blue and warm umber. Clear the backdrop
    // between pages so a speaker can point back to the live map.
    if !asks && matches!(stage, Stage::Campaign(_) | Stage::Scene { .. }) && colour.0 == DARK {
        all.insert(BackgroundGradient::from(LinearGradient::to_bottom(vec![
            ColorStop::auto(Color::srgb(0.055, 0.12, 0.15)),
            ColorStop::auto(Color::srgb(0.12, 0.15, 0.15)),
            ColorStop::auto(Color::srgb(0.16, 0.095, 0.055)),
        ])));
    } else {
        all.remove::<BackgroundGradient>();
    }
    all.with_children(|c| match stage {
        _ if asks => teller.ask(c),
        Stage::Title => teller.title(c),
        Stage::Adventures => teller.adventures(c),
        Stage::Sound => teller.sound(c),
        Stage::Saves => teller.saves(c),
        Stage::Slot(i) => teller.slot(c, i),
        Stage::Campaign(game) => teller.campaign(c, game),
        Stage::Scene { scene, page } => teller.scene(c, scene, page),
        Stage::Briefing => teller.briefing(c),
        Stage::Chapter(chapter) => teller.chapter(c, chapter),
        Stage::Ending => teller.ending(c),
    });
}

/// A picture, and how large it is.
struct Found {
    image: ImageNode,
    size: Vec2,
}

/// Everything there is to tell from.
struct Teller<'a> {
    kit: &'a Kit,
    town: &'a Town,
    play: &'a Play,
    games: &'a Games,
    art: &'a Art,
    drawn: &'a Drawn,
    levels: Levels,
    size: Vec2,
    shown: &'a mut Shown,
    images: &'a mut Assets<Image>,
    /// Towns are kept, and so is what was won.
    kept: bool,
    won: Vec<String>,
    opens: bool,
    shops: bool,
}

impl<'a> Teller<'a> {
    fn adventure(&self) -> &'a Adventure {
        &self.town.rules().adventure
    }

    /// One of the game's own pictures, or of those that came with a game.
    fn find(&mut self, game: usize, name: &str) -> Option<Found> {
        if name.is_empty() {
            return None;
        }
        let of = &self.games.all.get(game)?;
        // A town may be older than its adventure.
        let mut places = [self.adventure(), &of.adventure].into_iter();
        let own = places.find_map(|a| {
            let picture = &a.pictures[content::find(&a.pictures, name)?];
            picture.files.first()
        });
        let painting = crate::illustrations::png(name);
        if own.is_none() && painting.is_none() {
            let index = self.art.0.named(name)?;
            let size = self.art.0.layout.textures[index].size().as_vec2();
            return Some(Found {
                image: self.on_sheet(index),
                size,
            });
        };
        let images = &mut *self.images;
        let key = own.map_or(name, String::as_str);
        let decoded = self.shown.own.entry(key.to_owned()).or_insert_with(|| {
            let saved;
            let bytes = match own {
                Some(file) => match of.files.get(file) {
                    Some(bytes) => bytes.as_ref(),
                    None => {
                        saved = saves::file(file)?;
                        &saved
                    }
                },
                None => painting?,
            };
            let image = if cfg!(web_art) && own.is_none() {
                image::load_from_memory(bytes).ok()?.into_rgba8()
            } else {
                package::picture::decode(bytes).ok()?
            };
            let size = Vec2::new(image.width() as f32, image.height() as f32);
            Some((images.add(crate::art::alone(image)), size))
        });
        let (image, size) = decoded.clone()?;
        let image = ImageNode::new(image);
        Some(Found { image, size })
    }

    fn on_sheet(&self, index: usize) -> ImageNode {
        let atlas = TextureAtlas {
            layout: self.shown.layout.clone(),
            index,
        };
        ImageNode::from_atlas_image(self.drawn.0.clone(), atlas)
    }

    /// Shown whole, and not so large that it is only a blur.
    fn picture(&mut self, c: &mut ChildSpawnerCommands, game: usize, name: &str, fits: Vec2) {
        let Some(Found { image, size }) = self.find(game, name) else {
            return;
        };
        let size = size * (fits / size).min_element().min(2.0);
        let node = Node {
            width: px(size.x),
            height: px(size.y),
            flex_shrink: 0.0,
            align_self: AlignSelf::Center,
            ..default()
        };
        c.spawn((image, node));
    }

    fn notice(&self, c: &mut ChildSpawnerCommands, colour: Color) {
        if let Some(notice) = &self.play.notice {
            c.spawn(self.kit.text(notice, 14.0, colour));
        }
    }

    /// For whoever wants quiet at once.
    fn mute(&self, c: &mut ChildSpawnerCommands) {
        let label = if self.levels.on {
            "Sound: on"
        } else {
            "Sound: off"
        };
        c.spawn(self.kit.words(label, Action::Loudness(Dial::All)));
    }

    fn saves(&mut self, c: &mut ChildSpawnerCommands) {
        self.list(c, "Saved towns", |me, c| {
            c.spawn(me.kit.text(
                "Manual saves are separate from autosaves. Choose a slot to save or load.",
                15.0,
                TEXT,
            ));
            for (i, name) in archive::SLOTS.iter().enumerate() {
                let town = archive::label(i).unwrap_or_else(|| "Empty".into());
                c.spawn(
                    me.kit
                        .choice(&format!("{name}  ·  {town}"), Action::Show(Stage::Slot(i))),
                );
            }
            c.spawn(
                me.kit
                    .choice("Import a .town file", Action::Archive(Op::Import)),
            );
        });
    }

    fn slot(&mut self, c: &mut ChildSpawnerCommands, i: usize) {
        self.list(c, archive::SLOTS[i], |me, c| {
            let label = archive::label(i);
            c.spawn(
                me.kit
                    .text(label.as_deref().unwrap_or("Empty slot"), 16.0, GOLD),
            );
            if !story::is_unbegun(me.town) {
                let name = &me.town.rules().adventure.name;
                c.spawn(me.kit.choice(
                    &format!("Save current town · {name}"),
                    Action::Archive(Op::Save(i)),
                ));
            } else {
                c.spawn(me.kit.text("Begin a town to save it here.", 15.0, TEXT));
            }
            if label.is_some() {
                for (text, op) in [
                    ("Load town", Op::Load(i)),
                    ("Export .town file", Op::Export(i)),
                    ("Delete save", Op::Delete(i)),
                ] {
                    c.spawn(me.kit.choice(text, Action::Archive(op)));
                }
            }
        });
    }

    fn sound(&mut self, c: &mut ChildSpawnerCommands) {
        self.list(c, "Settings", |me, c| {
            let levels = me.levels;
            let all = if levels.on { "on" } else { "off" };
            let one = |name: &str, level: Level| format!("{name}: {}", level.name());
            for (label, dial) in [
                (format!("All sound: {all}"), Dial::All),
                (one("Music", levels.music), Dial::Music),
                (one("Effects", levels.effects), Dial::Effects),
                (one("Voices", levels.voices), Dial::Voices),
            ] {
                c.spawn(me.kit.choice(&label, Action::Loudness(dial)));
            }
            let mode = if me.play.reduced_motion {
                "reduced"
            } else {
                "full"
            };
            c.spawn(
                me.kit
                    .choice(&format!("Town effects: {mode}"), Action::ToggleMotion),
            );
            if me.kept {
                c.spawn(me.kit.choice("Saved towns", Action::Show(Stage::Saves)));
                c.spawn(me.kit.choice("Reset all progress…", Action::ResetProgress));
            }
        });
    }

    fn main(&self, c: &mut ChildSpawnerCommands, label: &str, action: Action) {
        c.spawn((Main, self.kit.words(label, action)));
    }

    /// Before a town is given up.
    fn ask(&self, c: &mut ChildSpawnerCommands) {
        let said = words::message(self.play, self.town);
        let label = match self.play.leaving {
            Leaving::AskedArchive(Op::Save(_)) => "Overwrite",
            Leaving::AskedArchive(Op::Delete(_)) => "Delete",
            Leaving::AskedArchive(Op::Load(_)) => "Load",
            Leaving::AskedReset => "Erase progress",
            Leaving::AskedRemove => "Remove",
            _ => "Start again",
        };
        let node = Node {
            width: px(420),
            max_width: percent(100),
            padding: UiRect::all(px(16)),
            ..column(12.0)
        };
        c.spawn(card(node)).with_children(|c| {
            c.spawn(self.kit.bold(&said.title, 19.0, GOLD));
            c.spawn(self.kit.text(&said.text, 15.0, TEXT));
            c.spawn(row()).with_children(|r| {
                if matches!(
                    self.play.leaving,
                    Leaving::AskedReset | Leaving::AskedArchive(_)
                ) {
                    r.spawn(self.kit.words("Cancel", Action::Cancel));
                    r.spawn(self.kit.words(label, Action::Confirm));
                    return;
                }
                r.spawn(self.kit.words(label, Action::Confirm));
                r.spawn(self.kit.words("Keep it", Action::Cancel));
            });
        });
    }

    fn title(&mut self, c: &mut ChildSpawnerCommands) {
        // Crop to cover without stretching the harbour on portrait screens.
        let cover = self
            .adventure()
            .campaign
            .as_ref()
            .map(|v| v.picture.clone())
            .filter(|name| !name.is_empty())
            .unwrap_or_else(|| self.adventure().picture.clone());
        if let Some(Found { mut image, size }) = self.find(self.games.now, &cover)
            && image.texture_atlas.is_none()
            && self.size.min_element() > 0.0
        {
            let visible = self.size / (self.size / size).max_element();
            image.rect = Some(Rect::from_center_size(size * 0.5, visible));
            c.spawn((
                image,
                Node {
                    position_type: PositionType::Absolute,
                    width: percent(100),
                    height: percent(100),
                    ..default()
                },
            ));
        }
        let name = &self.adventure().name;
        let own = "Cradle of Cities";
        let new = self.town.ticks() == 0;
        let now = self.games.now;
        let campaign = self.adventure().campaign.as_ref().filter(|_| new);
        let tall = self.size.y >= LOW;
        let node = Node {
            align_items: AlignItems::Center,
            max_width: percent(100),
            ..column(if tall { 14.0 } else { 8.0 })
        };
        let inset = if tall { 24 } else { 8 };
        c.spawn((
            Node {
                padding: UiRect::all(px(inset)),
                border: UiRect::all(px(2)),
                border_radius: BorderRadius::all(px(12)),
                ..node
            },
            BackgroundColor(super::PANEL.with_alpha(0.94)),
            BorderColor::all(RIM),
        ))
        .with_children(|c| {
            let size = (self.size.x / 11.0).clamp(30.0, 58.0);
            let size = if tall { size } else { size.min(38.0) };
            // Standalone games keep their creator's identity. Leave space for
            // the menu and notices on compact landscape screens.
            if crate::alone::name().is_none() && self.size.y >= 560.0 {
                let emblem = self.shown.emblem.get_or_insert_with(|| {
                    let png = include_bytes!("../../../pictures/brand/icon.png");
                    let pixels = package::picture::decode(png).expect("built-in emblem");
                    self.images.add(crate::art::alone(pixels))
                });
                let side = px((self.size.y * 0.12).min(96.0));
                c.spawn((
                    ImageNode::new(emblem.clone()),
                    Node {
                        width: side,
                        height: side,
                        border_radius: BorderRadius::all(percent(50)),
                        ..default()
                    },
                ));
            }
            let title = crate::alone::name().unwrap_or(own);
            c.spawn((
                self.kit.bold(title, size, GOLD),
                TextLayout::justify(Justify::Center),
            ));
            let line = Node {
                width: px(size * 6.0),
                max_width: percent(100),
                height: px(BAND),
                ..default()
            };
            c.spawn((self.band(GOLD), line));
            let standing = words::standing(self.town);
            if !standing.is_empty() && !new {
                c.spawn(self.kit.text(&format!("{name}. {standing}."), 15.0, TEXT));
            }
            if self.play.notice.is_some() {
                let node = Node {
                    max_width: px(460),
                    ..default()
                };
                c.spawn(node).with_children(|c| self.notice(c, GOLD));
            }
            let list = Node {
                width: px(300),
                max_width: percent(100),
                margin: UiRect::top(px(if tall { 22 } else { 4 })),
                ..column(8.0)
            };
            c.spawn(list).with_children(|c| {
                let (label, action) = match campaign {
                    Some(campaign) => (
                        format!("Begin {}", campaign.name),
                        Action::Show(Stage::Campaign(now)),
                    ),
                    None if new => (format!("Begin {name}"), Action::Stay),
                    None => (format!("Continue {name}"), Action::Stay),
                };
                self.main(c, &label, action);
                c.spawn(
                    self.kit
                        .words("Campaigns & adventures", Action::Show(Stage::Adventures)),
                );
                if self.shops {
                    c.spawn(self.kit.words("Workshop", Action::Workshop(Stall::Open)));
                }
                c.spawn(self.kit.words("Settings", Action::Show(Stage::Sound)));
            });
        });
    }

    fn band(&self, colour: Color) -> ImageNode {
        ImageNode::new(self.kit.band.clone())
            .with_color(colour)
            .with_mode(NodeImageMode::Tiled {
                tile_x: true,
                tile_y: false,
                stretch_value: BAND / icons::BAND as f32,
            })
    }

    /// A page of the dark part, with a title and a way back.
    fn list(
        &mut self,
        c: &mut ChildSpawnerCommands,
        title: &str,
        fill: impl FnOnce(&mut Self, &mut ChildSpawnerCommands),
    ) {
        let node = Node {
            width: px(WIDE),
            max_width: percent(100),
            height: percent(100),
            ..column(8.0)
        };
        c.spawn(node).with_children(|c| {
            let head = Node {
                column_gap: px(12),
                align_items: AlignItems::Center,
                flex_shrink: 0.0,
                ..default()
            };
            c.spawn(head).with_children(|r| {
                r.spawn(self.kit.words("Back", Action::Leave));
                let node = Node {
                    flex_shrink: 1.0,
                    ..default()
                };
                r.spawn(node).with_child(self.kit.bold(title, 21.0, GOLD));
                if self.play.stage() == Some(Stage::Adventures) {
                    let sound = Action::Show(Stage::Sound);
                    r.spawn(Node {
                        margin: UiRect::left(auto()),
                        flex_shrink: 0.0,
                        ..default()
                    })
                    .with_child(self.kit.words("Settings", sound));
                }
            });
            page_on(c, (), DARK, |c| {
                self.notice(c, GOLD);
                fill(self, c);
            });
        });
    }

    fn is_won(&self, game: usize) -> bool {
        let here = game == self.games.now && self.town.outcome() == Outcome::Won;
        here || self.won.contains(&self.games.slot(game))
    }

    fn status(&self, game: usize) -> &'static str {
        let here = game == self.games.now && self.town.ticks() > 0;
        match self.is_won(game) {
            true => "Won",
            _ if here => "You are playing this",
            _ if self.kept && saves::is_begun(&self.games.slot(game)) => "Begun",
            _ => "New",
        }
    }

    /// Goes to it, which for the one in play is only to close the list.
    fn open(&self, game: usize) -> Action {
        match game == self.games.now {
            true => Action::Stay,
            false => Action::Open(game),
        }
    }

    fn entry(&mut self, c: &mut ChildSpawnerCommands, game: usize, entry: Entry) {
        let mut open = button(entry.action, UiRect::all(px(10)), 0.0);
        open.2.flex_direction = FlexDirection::Row;
        open.2.justify_content = JustifyContent::FlexStart;
        open.2.column_gap = px(12);
        let mut one = c.spawn(open);
        if entry.main {
            one.insert(Main);
        }
        one.with_children(|r| {
            let fits = match self.size.x < 500.0 {
                true => Vec2::new(76.0, 64.0),
                false => Vec2::new(196.0, 106.0),
            };
            if self.find(game, entry.picture).is_some() {
                let node = Node {
                    width: px(fits.x),
                    flex_shrink: 0.0,
                    justify_content: JustifyContent::Center,
                    ..default()
                };
                r.spawn(node)
                    .with_children(|r| self.picture(r, game, entry.picture, fits));
            }
            let words = Node {
                flex_basis: px(0),
                flex_grow: 1.0,
                ..column(3.0)
            };
            r.spawn(words).with_children(|c| {
                c.spawn(self.kit.bold(&entry.name, 16.0, TEXT));
                if !entry.text.is_empty() {
                    c.spawn(self.kit.text(&shortened(entry.text), 13.0, TEXT));
                }
                c.spawn(self.kit.bold(&entry.status, 12.0, GOLD));
            });
        });
    }

    fn adventures(&mut self, c: &mut ChildSpawnerCommands) {
        self.list(c, "Adventures", |me, c| {
            if me.kept {
                c.spawn(me.kit.choice("Saved towns", Action::Show(Stage::Saves)));
            }
            let games = me.games;
            let (campaigns, alone) = games.sorted();
            let groups = games.civilizations(&campaigns);
            if groups.len() > 1 {
                c.spawn(me.kit.bold("CAMPAIGNS BY CIVILIZATION", 13.0, GOLD));
                c.spawn(row()).with_children(|r| {
                    r.spawn(me.kit.words("All", Action::Civilization(None)));
                    for (i, (name, _)) in groups.iter().enumerate() {
                        r.spawn(me.kit.words(name, Action::Civilization(Some(i))));
                    }
                });
            } else if !campaigns.is_empty() {
                c.spawn(me.kit.bold("CAMPAIGNS", 13.0, GOLD));
            }
            let selected = me.play.civilization.and_then(|i| groups.get(i));
            let visible = selected.map_or(&campaigns, |(_, members)| members);
            for &game in visible {
                let first = &games.all[game].adventure;
                let Some(campaign) = &first.campaign else {
                    continue;
                };
                let chain = games.chain(game);
                let episodes: usize = chain
                    .iter()
                    .map(|&g| games.all[g].adventure.chapters.len() + 1)
                    .sum();
                let completed: usize = chain.iter().map(|&g| me.completed(g)).sum();
                let mut rank = String::new();
                for label in [campaign.civilization.trim(), campaign.challenge.trim()] {
                    if !label.is_empty() {
                        rank.push_str(label);
                        rank.push_str("  ·  ");
                    }
                }
                let medal = if completed == episodes {
                    "Gold medal  ·  "
                } else {
                    ""
                };
                let entry = Entry {
                    name: campaign.name.clone(),
                    text: &campaign.text,
                    picture: &campaign.picture,
                    status: format!("{medal}{rank}{completed} / {episodes} episodes"),
                    action: Action::Show(Stage::Campaign(game)),
                    main: false,
                };
                if selected.is_some() && visible.len() == 1 && me.size.y >= 480.0 {
                    let mut card = button(entry.action, UiRect::all(px(12)), 0.0);
                    card.2.align_items = AlignItems::Stretch;
                    card.2.row_gap = px(8);
                    c.spawn(card).with_children(|c| {
                        let fits = Vec2::new((me.size.x.min(WIDE) - 48.).max(1.), me.size.y * 0.37);
                        me.picture(c, game, entry.picture, fits);
                        c.spawn(me.kit.bold(&entry.name, 20.0, TEXT));
                        c.spawn(me.kit.bold(&entry.status, 13.0, GOLD));
                        c.spawn(me.kit.text(entry.text, 15.0, TEXT));
                        let mut view = column(0.);
                        view.padding = UiRect::all(px(10));
                        view.align_items = AlignItems::Center;
                        view.border_radius = BorderRadius::all(px(6));
                        c.spawn((view, BackgroundColor(IN_USE)))
                            .with_child(me.kit.bold("View episodes", 15.0, TEXT));
                    });
                } else {
                    me.entry(c, game, entry);
                }
            }
            for (group, title) in ["OPEN PLAY", "CHALLENGES", "CUSTOM ADVENTURES"]
                .iter()
                .enumerate()
            {
                if selected.is_some() && group != 2 {
                    continue;
                }
                let mut heading = true;
                for &game in &alone {
                    let category = if game >= games.ours {
                        2
                    } else {
                        usize::from(!games.all[game].adventure.goals.is_empty())
                    };
                    if group != category {
                        continue;
                    }
                    if heading {
                        c.spawn(me.kit.bold(title, 13.0, GOLD));
                        heading = false;
                    }
                    let a = &games.all[game].adventure;
                    // It may be called the same as another.
                    let name = match (game < games.ours, a.author.is_empty()) {
                        (true, _) => a.name.clone(),
                        (false, true) => format!("{} (opened)", a.name),
                        (false, false) => format!("{}, by {}", a.name, a.author),
                    };
                    let entry = Entry {
                        name,
                        text: &a.description,
                        picture: &a.picture,
                        status: mission_summary(a, me.status(game)),
                        action: me.open(game),
                        main: false,
                    };
                    me.entry(c, game, entry);
                }
            }
            let kit = me.kit;
            if me.opens || me.shops {
                c.spawn(kit.bold("WORKSHOP", 13.0, GOLD));
            }
            if me.opens {
                c.spawn(kit.choice("Open a file", Action::Pick));
            }
            if me.shops {
                c.spawn(kit.choice("Workshop", Action::Workshop(Stall::Open)));
            }
            let name = &me.adventure().name;
            if me.town.ticks() > 0 {
                c.spawn(kit.choice(&format!("Start {name} again"), Action::Restart));
            }
            if games.now >= games.ours {
                c.spawn(kit.choice(&format!("Remove {name}"), Action::Remove));
            }
        });
    }

    fn completed(&self, game: usize) -> usize {
        let n = self.games.all[game].adventure.chapters.len() + 1;
        if self.is_won(game) {
            return n;
        }
        if game == self.games.now {
            return self.town.chapter().min(n - 1);
        }
        if self.kept {
            return saves::episode(&self.games.slot(game))
                .unwrap_or(0)
                .min(n - 1);
        }
        0
    }

    /// A numbered path through the campaign. The same numbers label the list below.
    fn chart(&mut self, c: &mut ChildSpawnerCommands, game: usize, chart: &str, chain: &[usize]) {
        let Some(Found { mut image, size }) = self.find(game, chart) else {
            return;
        };
        let mut points = Vec::new();
        for &g in chain {
            let done = self.completed(g);
            for i in 0..=self.games.all[g].adventure.chapters.len() {
                points.push(i < done);
            }
        }
        let next = points.iter().position(|p| !*p);
        let capacity = if self.size.x < 480.0 { 6 } else { 8 };
        let rows = points.len().div_ceil(capacity);
        let cols = points.len().div_ceil(rows);
        if rows > 5 {
            return;
        }
        let h = (self.size.x.min(WIDE) - 12.) * 0.40;
        // The path uses the whole panel, so crop the painting to the same aspect.
        if image.texture_atlas.is_none() {
            let panel = Vec2::new(1., 0.40);
            let visible = panel / (panel / size).max_element();
            image.rect = Some(Rect::from_center_size(size * 0.5, visible));
        }
        let pos = |i: usize| {
            let row = i / cols;
            let col = if row.is_multiple_of(2) {
                i % cols
            } else {
                cols - 1 - i % cols
            };
            let x = (col as f32 + 0.5) * 100. / cols as f32;
            let y = (row as f32 + 0.5 + 0.21 * (i as f32 * 1.7).cos()) * 100. / rows as f32;
            Vec2::new(x, y)
        };
        let dot = |at: Vec2, d: f32| Node {
            position_type: PositionType::Absolute,
            left: percent(at.x),
            top: percent(at.y),
            width: px(d),
            height: px(d),
            margin: UiRect::new(px(-d / 2.), auto(), px(-d / 2.), auto()),
            border_radius: BorderRadius::all(px(d)),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        };
        c.spawn((
            image,
            Node {
                width: percent(100.),
                height: px(h),
                flex_shrink: 0.,
                ..default()
            },
        ))
        .with_children(|map| {
            for i in 1..points.len() {
                for j in 1..10 {
                    map.spawn((
                        dot(pos(i - 1).lerp(pos(i), j as f32 / 10.), 5.),
                        BackgroundColor(PAPER),
                    ));
                }
            }
            for (i, done) in points.iter().enumerate() {
                let active = next == Some(i);
                let colour = if active {
                    IN_USE
                } else if *done {
                    Color::srgb(0.09, 0.42, 0.3)
                } else {
                    DARK
                };
                let mut node = dot(pos(i), if active { 36. } else { 29. });
                node.border = UiRect::all(px(2.));
                map.spawn((
                    node,
                    BackgroundColor(colour),
                    BorderColor::all(if active { GOLD } else { PAPER }),
                ))
                .with_child(self.kit.bold(&(i + 1).to_string(), 14., TEXT));
            }
        });
    }

    fn campaign(&mut self, c: &mut ChildSpawnerCommands, game: usize) {
        let games = self.games;
        let first = games.all.get(game).map(|g| &g.adventure);
        let Some(campaign) = first.and_then(|a| a.campaign.as_ref()) else {
            return;
        };
        self.list(c, &campaign.name, |me, c| {
            let chain = games.chain(game);
            if campaign.chart.is_empty() {
                me.picture(
                    c,
                    game,
                    &campaign.picture,
                    Vec2::new(me.size.x.min(WIDE) - 12., me.size.y * 0.34),
                );
            } else {
                me.chart(c, game, &campaign.chart, &chain);
            }
            c.spawn(me.kit.text(&campaign.text, 15.0, TEXT));
            let mut offset = 0;
            let next = chain.iter().copied().find(|&g| !me.is_won(g));
            for (i, game) in chain.into_iter().enumerate() {
                let a = &games.all[game].adventure;
                let entry = Entry {
                    name: format!("{}. {}", i + 1, a.name),
                    text: &a.description,
                    picture: &a.picture,
                    status: format!(
                        "{}  ·  {} / {} episodes",
                        me.status(game),
                        me.completed(game),
                        a.chapters.len() + 1
                    ),
                    action: me.open(game),
                    main: next == Some(game),
                };
                me.entry(c, game, entry);
                let opening = a
                    .scenes
                    .iter()
                    .find(|s| Some(&s.id) == a.opening.as_ref())
                    .map_or(a.name.as_str(), |s| s.name.as_str());
                let names =
                    std::iter::once(opening).chain(a.chapters.iter().map(|s| s.name.as_str()));
                let done = me.completed(game);
                let medals = if game == me.games.now {
                    me.town.distinctions().to_vec()
                } else if me.kept {
                    saves::distinctions(&games.slot(game))
                } else {
                    Vec::new()
                };
                for (index, name) in names.enumerate() {
                    offset += 1;
                    let state = if medals.contains(&index) {
                        "Mastered"
                    } else if index < done {
                        "Complete"
                    } else if index == done && next == Some(game) {
                        "Next"
                    } else {
                        ""
                    };
                    let colour = if matches!(state, "Next" | "Mastered") {
                        GOLD
                    } else if state == "Complete" {
                        super::DONE
                    } else {
                        TEXT
                    };
                    c.spawn(me.kit.bold(
                        &format!("   {offset:02}    {name}    {state}"),
                        14.,
                        colour,
                    ));
                }
                if game == games.now && me.town.ticks() > 0 {
                    c.spawn(me.kit.choice(
                        if me.is_won(game) {
                            "Replay adventure"
                        } else {
                            "Restart adventure"
                        },
                        Action::Restart,
                    ));
                }
            }
        });
    }

    fn scene(&mut self, c: &mut ChildSpawnerCommands, scene: usize, number: usize) {
        let scene = &self.adventure().scenes[scene];
        let last = number + 1 >= scene.pages.len();
        let empty = content::Page::default();
        let told = scene.pages.get(number).unwrap_or(&empty);
        let speaker = told.speaker.as_ref().and_then(|id| {
            let all = &self.adventure().speakers;
            Some(&all[content::find(all, id)?])
        });
        let game = self.games.now;

        let top = Node {
            width: percent(100),
            justify_content: JustifyContent::FlexEnd,
            column_gap: px(8),
            flex_shrink: 0.0,
            ..default()
        };
        c.spawn(top).with_children(|r| {
            self.mute(r);
            r.spawn(self.kit.words("Skip", Action::Leave));
        });
        let middle = Node {
            width: percent(100),
            flex_grow: 1.0,
            flex_basis: px(0),
            min_height: px(0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        };
        c.spawn((Solid, Plain, Act(Action::Next), middle))
            .with_children(|c| {
                // Reserve the controls, caption and space for wrapped dialogue.
                let height = (self.size.y - 260.0).max(self.size.y * 0.38);
                let fits = Vec2::new(self.size.x - 16.0, height);
                self.picture(c, game, &told.picture, fits);
            });
        let node = Node {
            width: px(WIDE + 40.0),
            max_width: percent(100),
            min_height: px(if self.size.y < LOW { 96 } else { 150 }),
            flex_shrink: 0.0,
            column_gap: px(14),
            padding: UiRect::all(px(14)),
            ..default()
        };
        c.spawn((card(node), Plain, Act(Action::Next)))
            .with_children(|r| {
                if let Some(speaker) = speaker {
                    let side = if self.size.x < 500.0 || self.size.y < LOW {
                        64.0
                    } else {
                        96.0
                    };
                    let fits = Vec2::new(side, 96.0);
                    self.picture(r, game, &speaker.portrait, fits);
                }
                let words = Node {
                    flex_basis: px(0),
                    flex_grow: 1.0,
                    ..column(6.0)
                };
                r.spawn(words).with_children(|c| {
                    if let Some(speaker) = speaker {
                        c.spawn(self.kit.bold(&speaker.name, 16.0, GOLD));
                    }
                    c.spawn(self.kit.text(&told.text, 17.0, TEXT));
                    let foot = Node {
                        margin: UiRect::top(auto()),
                        justify_content: JustifyContent::SpaceBetween,
                        ..default()
                    };
                    c.spawn(foot).with_children(|r| {
                        let all = scene.pages.len();
                        let place = match all {
                            0 | 1 => String::new(),
                            _ => format!("{} of {all}", number + 1),
                        };
                        r.spawn(self.kit.text(&place, 12.0, QUIET));
                        let on = if last { "Tap to end" } else { "Tap to go on" };
                        r.spawn(self.kit.text(on, 12.0, QUIET));
                    });
                });
            });
    }

    /// Something written on papyrus, with buttons that are always in sight.
    fn paper(
        &mut self,
        c: &mut ChildSpawnerCommands,
        fill: impl FnOnce(&mut Self, &mut ChildSpawnerCommands),
        foot: impl FnOnce(&mut Self, &mut ChildSpawnerCommands),
    ) {
        let node = Node {
            width: px(WIDE),
            max_width: percent(100),
            max_height: percent(100),
            min_height: px(0),
            border: UiRect::all(px(2)),
            border_radius: BorderRadius::all(px(4)),
            ..column(0.0)
        };
        let paper = (Solid, node, BackgroundColor(PAPER), BorderColor::all(RIM));
        c.spawn(paper).with_children(|c| {
            let line = Node {
                height: px(BAND),
                margin: UiRect::axes(px(6), px(6)),
                flex_shrink: 0.0,
                ..default()
            };
            c.spawn((self.band(IN_USE), line));
            let inside = Node {
                min_height: px(0),
                padding: UiRect::axes(px(20), px(4)),
                ..column(0.0)
            };
            c.spawn(inside).with_children(|c| {
                page_on(c, (), PAPER, |c| {
                    self.notice(c, FADED);
                    fill(self, c);
                });
            });
            let below = Node {
                padding: UiRect::axes(px(20), px(12)),
                flex_shrink: 0.0,
                ..column(0.0)
            };
            c.spawn(below).with_children(|c| {
                strip_on(c, (), JustifyContent::FlexStart, PAPER, |r| foot(self, r));
            });
        });
    }

    fn goals(&self, c: &mut ChildSpawnerCommands, title: &str, goals: Vec<String>) {
        if goals.is_empty() {
            return;
        }
        c.spawn(self.kit.bold(title, 15.0, FADED));
        c.spawn(column(3.0)).with_children(|c| {
            for goal in goals {
                let row = Node {
                    column_gap: px(8),
                    align_items: AlignItems::Center,
                    ..default()
                };
                c.spawn(row).with_children(|r| {
                    let dot = Node {
                        width: px(7),
                        height: px(7),
                        flex_shrink: 0.0,
                        ..default()
                    };
                    r.spawn((dot, BackgroundColor(IN_USE)));
                    r.spawn(self.kit.text(&goal, 15.0, INK));
                });
            }
        });
    }

    fn challenge(&self, c: &mut ChildSpawnerCommands, begun: &content::Chapter) {
        if let Some(months) = begun.sustain {
            let days = months * self.adventure().rules.days_per_month;
            c.spawn(self.kit.text(
                &format!(
                    "Keep all required goals for {days} consecutive days. A dip resets the count."
                ),
                15.,
                INK,
            ));
        }
        if let Some(goal) = &begun.mastery {
            let target = words::wanted(self.town, std::slice::from_ref(goal));
            c.spawn(self.kit.bold(
                &format!("Optional mastery · finish with {}", target[0]),
                15.,
                INK,
            ));
        }
    }

    fn briefing(&mut self, c: &mut ChildSpawnerCommands) {
        let a = self.adventure();
        let new = self.town.ticks() == 0;
        let chooses = story::is_unbegun(self.town);
        let game = self.games.now;
        let fill = |me: &mut Self, c: &mut ChildSpawnerCommands| {
            c.spawn(me.kit.bold(&a.name, 24.0, INK));
            let part = if me.size.y < 700.0 { 0.2 } else { 0.24 };
            let fits = Vec2::new(me.size.x.min(WIDE) - 60.0, me.size.y * part);
            me.picture(c, game, &a.picture, fits);
            if let Some(colony) = me.town.colony() {
                c.spawn(me.kit.bold(&colony.name, 20., INK));
                c.spawn(me.kit.text(&colony.text, 16., INK));
            } else if !a.description.is_empty() {
                c.spawn(me.kit.text(&a.description, 16.0, INK));
            }
            if !a.chapters.is_empty() {
                let number = format!(
                    "Episode {} of {}",
                    me.town.chapter() + 1,
                    a.chapters.len() + 1
                );
                c.spawn(me.kit.bold(&number, 15.0, FADED));
            }
            if let Some(chapter) = me.town.later_chapter() {
                c.spawn(me.kit.bold(&chapter.name, 17.0, INK));
                c.spawn(me.kit.text(&chapter.text, 16.0, INK));
            }
            let goals = match new {
                true => words::wanted(me.town, me.town.goals()),
                false => words::goals(me.town).into_iter().map(|g| g.0).collect(),
            };
            me.goals(c, "What the town needs", goals);
            if let Some(chapter) = me.town.later_chapter() {
                me.challenge(c, chapter);
            }
            if let Some(level) = words::level(me.town) {
                let level = format!("Difficulty: {level}");
                c.spawn(me.kit.text(&level, 14.0, FADED));
            }
            if chooses {
                c.spawn(me.kit.bold("How hard should it be?", 15.0, FADED));
                for (i, level) in a.difficulties.iter().enumerate() {
                    let one = super::choice(Action::Choose(i));
                    c.spawn(one).with_children(|b| {
                        b.spawn(me.kit.bold(&level.name, 15.0, TEXT));
                        if !level.text.is_empty() {
                            b.spawn(me.kit.text(&level.text, 12.0, TEXT));
                        }
                    });
                }
            }
        };
        let foot = |me: &mut Self, r: &mut ChildSpawnerCommands| {
            me.main(r, if new { "Begin" } else { "Go on" }, Action::Begin);
            if let Some(scene) = story::opening(me.town).filter(|_| !new) {
                let again = Action::Show(Stage::Scene { scene, page: 0 });
                r.spawn(me.kit.words("Watch the opening again", again));
            }
            if new {
                let others = Action::Show(Stage::Adventures);
                r.spawn(me.kit.words("Adventures", others));
            }
            me.mute(r);
        };
        self.paper(c, fill, foot);
    }

    fn chapter(&mut self, c: &mut ChildSpawnerCommands, chapter: usize) {
        let a = self.adventure();
        let begun = &a.chapters[chapter];
        let fill = |me: &mut Self, c: &mut ChildSpawnerCommands| {
            let number = format!("Episode {} of {}", chapter + 2, a.chapters.len() + 1);
            c.spawn(me.kit.bold(&number, 15.0, FADED));
            c.spawn(me.kit.bold(&begun.name, 24.0, INK));
            if !begun.text.is_empty() {
                c.spawn(me.kit.text(&begun.text, 16.0, INK));
            }
            let effects = words::effects(me.town, &begun.effects);
            if !effects.is_empty() {
                c.spawn(me.kit.text(&effects, 14.0, FADED));
            }
            let kinds = &me.town.rules().kinds;
            let mut new = super::economy::order(a)
                .into_iter()
                .filter(|&k| kinds[k].chapter == chapter + 1);
            if let Some(first) = new.next() {
                c.spawn(me.kit.bold("New to build", 15.0, FADED));
                let node = Node {
                    flex_wrap: FlexWrap::Wrap,
                    column_gap: px(14),
                    row_gap: px(8),
                    ..default()
                };
                c.spawn(node).with_children(|r| {
                    for kind in std::iter::once(first).chain(new) {
                        me.building(r, kind);
                    }
                });
            }
            let goals = words::wanted(me.town, me.town.goals());
            me.goals(c, "What the town needs now", goals);
            me.challenge(c, begun);
            if me.town.choosing_colony() {
                c.spawn(me.kit.bold("Choose an island", 18., INK));
                for island in &begun.colonies {
                    c.spawn(me.kit.text(
                        &format!(
                            "{} · {} {} · {}",
                            island.name, island.money, a.rules.currency, island.text
                        ),
                        15.,
                        INK,
                    ));
                }
            }
        };
        self.paper(c, fill, |me, r| {
            if me.town.choosing_colony() {
                for (i, island) in begun.colonies.iter().enumerate() {
                    r.spawn(
                        me.kit
                            .words(&format!("Sail to {}", island.name), Action::Sail(i)),
                    );
                }
                r.spawn(me.kit.words("Adventures", Action::Show(Stage::Adventures)));
            } else {
                me.main(r, "Go on", Action::Begin);
            }
        });
    }

    fn building(&self, r: &mut ChildSpawnerCommands, kind: usize) {
        let (index, size) = self.art.0.building(kind, usize::MAX).turn(0);
        let (atlas, [width, height]) = pictured(index, size, Vec2::new(84.0, 60.0));
        let node = Node {
            align_items: AlignItems::Center,
            justify_content: JustifyContent::FlexEnd,
            ..column(2.0)
        };
        r.spawn(node).with_children(|c| {
            let node = Node {
                width,
                height,
                ..default()
            };
            c.spawn((self.on_sheet(atlas.index), node));
            let name = &self.adventure().buildings[kind].name;
            c.spawn(self.kit.text(name, 12.0, INK));
        });
    }

    fn ending(&mut self, c: &mut ChildSpawnerCommands) {
        let a = self.adventure();
        let lost = self.town.outcome() == Outcome::Lost;
        let next = self.games.next();
        let fill = |me: &mut Self, c: &mut ChildSpawnerCommands| {
            c.spawn(me.kit.bold(&a.name, 15.0, FADED));
            let (title, text) = match (lost, me.town.ruin()) {
                (false, _) => ("Every goal is met", ""),
                (true, Some(ruin)) => (ruin.name.as_str(), ruin.text.as_str()),
                (true, None) => ("The town has failed", "Time has run out."),
            };
            c.spawn(me.kit.bold(title, 24.0, INK));
            if !text.is_empty() {
                c.spawn(me.kit.text(text, 16.0, INK));
            }
            if !lost {
                me.picture(
                    c,
                    me.games.now,
                    &a.picture,
                    Vec2::new(420.0, me.size.y * 0.25),
                );
            }
            let possible = a.chapters.iter().filter(|ch| ch.mastery.is_some()).count();
            if possible > 0 {
                let earned = me.town.distinctions().len();
                c.spawn(me.kit.bold(
                    &format!("Mastery · {earned} of {possible} distinctions"),
                    15.,
                    FADED,
                ));
            }
            let people = me.town.people();
            let months = match me.town.month() {
                1 => "a month".into(),
                n => format!("{n} months"),
            };
            let mut stood = format!("{people} people live here, after {months}.");
            if let Some(level) = words::level(me.town) {
                stood += &format!(" Difficulty: {level}.");
            }
            c.spawn(me.kit.text(&stood, 16.0, INK));
            if let Some((_, name)) = next.filter(|_| !lost) {
                let on = format!("The story goes on in {name}.");
                c.spawn(me.kit.text(&on, 16.0, INK));
            }
        };
        let foot = |me: &mut Self, r: &mut ChildSpawnerCommands| {
            let games = Action::Show(Stage::Adventures);
            match next.filter(|_| !lost) {
                Some((game, name)) => {
                    me.main(r, &format!("Go to {name}"), Action::Open(game));
                }
                None if lost => me.main(r, "Start again", Action::Restart),
                None => me.main(r, "Adventures", games),
            }
            r.spawn(me.kit.words("Stay in this town", Action::Leave));
        };
        self.paper(c, fill, foot);
    }
}

struct Entry<'a> {
    name: String,
    text: &'a str,
    picture: &'a str,
    status: String,
    action: Action,
    main: bool,
}

fn row() -> Node {
    Node {
        column_gap: px(8),
        row_gap: px(8),
        flex_wrap: FlexWrap::Wrap,
        ..default()
    }
}

fn mission_summary(a: &Adventure, status: &str) -> String {
    let mut parts = vec![status.to_owned()];
    if a.chapters.is_empty() {
        parts.push(match a.goals.len() {
            0 => "Open play".into(),
            1 => "1 goal".into(),
            n => format!("{n} goals"),
        });
    } else {
        let opening = a
            .scenes
            .iter()
            .find(|scene| Some(&scene.id) == a.opening.as_ref())
            .map_or("Founding", |scene| scene.name.as_str());
        parts.push(format!("1. {opening}"));
        for (i, chapter) in a.chapters.iter().enumerate() {
            parts.push(format!("{}. {}", i + 2, chapter.name));
        }
    }
    if let Some(months) = a.rules.months {
        parts.push(format!("{months} months"));
    }
    parts.join("  ·  ")
}

/// A few words of a long text. It can be read in full where it belongs.
fn shortened(text: &str) -> String {
    const LONG: usize = 130;
    if text.chars().count() <= LONG {
        return text.into();
    }
    let part: String = text.chars().take(LONG).collect();
    match part.rfind(". ") {
        Some(end) if end > LONG / 3 => part[..=end].into(),
        _ => {
            let end = part.rfind(' ').unwrap_or(part.len());
            format!("{}…", &part[..end])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_town_takes_down_the_page_of_the_one_before() {
        let mut shown = Shown::default();
        // Nothing is on the stage, but the old page may still be up.
        assert!(shown.turns_to(None));
        assert!(!shown.turns_to(None));
    }

    #[test]
    fn a_long_text_is_cut_between_words() {
        assert_eq!(shortened("Short."), "Short.");
        let sentences = "This sentence has some fifty letters, more or less. ".repeat(4);
        assert!(shortened(&sentences).ends_with("less."));
        let one = "wörd ".repeat(60);
        let cut = shortened(&one);
        assert!(cut.ends_with("wörd…") && cut.len() < one.len());
    }
}
