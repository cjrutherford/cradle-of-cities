//! The game. `--bench`, `?bench` in a browser, or `--ez bench true` on Android,
//! draws a crowd scene and measures its speed instead.

// Bevy systems take each thing they use as an argument.
#![allow(clippy::too_many_arguments)]

macro_rules! built_in_art {
    ($name:expr) => {{
        #[cfg(web_art)]
        let data = include_bytes!(concat!(env!("OUT_DIR"), "/", $name, ".webp"));
        #[cfg(not(web_art))]
        let data = include_bytes!(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../pictures/",
            $name,
            ".png"
        ));
        data
    }};
}
mod alone;
#[cfg(target_os = "android")]
mod android;
mod archive;
mod art;
mod bench;
mod demo;
mod draft;
mod draw;
mod edges;
mod field;
pub mod ground;
pub mod illustrations;
mod iso;
pub use art::WALKER;
pub use iso::{TILE_H, TILE_W};
mod opened;
mod place;
mod play;
mod relief;
mod route;
mod saves;
pub mod sound;
mod story;
mod trips;
mod ui;
pub mod workshop;

pub use atlas;
pub use package;

use bevy::ecs::error::{self, BevyError, ErrorContext, FallbackErrorHandler};
use bevy::ecs::schedule::ScheduleLabel;
use bevy::input::mouse::{AccumulatedMouseScroll, MouseScrollUnit};
use bevy::input::touch::TouchInput;
use bevy::input::touch::Touches;
use bevy::platform::time::Instant;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::window::{MonitorSelection, PresentMode, PrimaryWindow, WindowMode};
use bevy::winit::WinitSettings;

use bench::Bench;
use content::Adventure;
use iso::View;
use package::Package;
use sim::town::{self, Town};
use sim::{City, TICKS_PER_SECOND};

const SEED: u64 = 2026;
const BENCH_MAP_SIZE: i32 = 128;
const BENCH_WALKERS: usize = 1_500;

/// What is being simulated and drawn.
#[derive(Resource)]
enum World {
    Bench(City),
    Game(Town),
    /// The same, with the battlefield on show in the place of the town.
    Field(Town),
}

impl World {
    fn size(&self) -> i32 {
        match self {
            World::Bench(city) => city.size(),
            World::Game(town) => town.size(),
            World::Field(town) => match self.field() {
                Some((_, _, place)) => place.map.size(),
                None => town.size(),
            },
        }
    }

    /// Whatever is on show.
    fn town(&self) -> Option<&Town> {
        match self {
            World::Bench(_) => None,
            World::Game(town) | World::Field(town) => Some(town),
        }
    }

    fn town_mut(&mut self) -> Option<&mut Town> {
        match self {
            World::Bench(_) => None,
            World::Game(town) | World::Field(town) => Some(town),
        }
    }

    fn view(&self, turns: &Turns) -> View {
        View {
            turns: turns.0,
            map_size: self.size() as f32,
        }
    }
}

/// The pictures that come with the game, for any adventure to name, and the list
/// of what they are. `tools/picturegen` tells how they were made.
pub const PICTURES: &[u8] = built_in_art!("greek");
const PICTURE_LIST: &str = include_str!("../../pictures/greek.json");

pub const NILE_PICTURES: &[u8] = built_in_art!("nile");
const NILE_LIST: &str = include_str!("../../pictures/nile.json");

pub fn nile_pictures() -> atlas::Atlas {
    serde_json::from_str(NILE_LIST).expect("the Nile atlas is readable")
}

pub const HAN_PICTURES: &[u8] = built_in_art!("han");
const HAN_LIST: &str = include_str!("../../pictures/han.json");

pub fn han_pictures() -> atlas::Atlas {
    serde_json::from_str(HAN_LIST).expect("the Han atlas is readable")
}

pub const SUMER_PICTURES: &[u8] = built_in_art!("sumer");
const SUMER_LIST: &str = include_str!("../../pictures/sumer.json");

pub fn sumer_pictures() -> atlas::Atlas {
    serde_json::from_str(SUMER_LIST).expect("the Sumer atlas is readable")
}

pub fn pictures() -> atlas::Atlas {
    serde_json::from_str(PICTURE_LIST).expect("the game's own list is readable")
}

/// The adventures that come with the game.
fn games() -> Vec<Adventure> {
    let texts = [
        include_str!("../../adventures/first-city.json"),
        include_str!("../../adventures/terraces.json"),
        include_str!("../../adventures/first-city-free.json"),
        include_str!("../../adventures/first-city-lean.json"),
        include_str!("../../adventures/vine-road.json"),
        include_str!("../../adventures/lion-hills.json"),
        include_str!("../../adventures/black-sails.json"),
        include_str!("../../adventures/long-table.json"),
        include_str!("../../adventures/last-seat.json"),
        include_str!("../../adventures/salt-kings.json"),
        include_str!("../../adventures/forge.json"),
        include_str!("../../adventures/oracle.json"),
        include_str!("../../adventures/labours.json"),
        include_str!("../../adventures/league.json"),
        include_str!("../../adventures/sunken.json"),
        include_str!("../../adventures/nile.json"),
        include_str!("../../adventures/steps.json"),
        include_str!("../../adventures/lanterns.json"),
        include_str!("../../adventures/canal.json"),
        include_str!("../../adventures/pass.json"),
        include_str!("../../adventures/reed.json"),
        include_str!("../../adventures/fair.json"),
        include_str!("../../adventures/furrow.json"),
        include_str!("../../adventures/weights.json"),
    ];
    let read = |text| Adventure::read(text).expect("the game's own adventures are readable");
    texts.map(read).into()
}

fn with_sounds(adventure: Adventure) -> Package {
    Package::new(adventure, sound::shipped())
}

/// Desktop only: `--adventure FILE` plays another one.
fn read_adventure(path: &str) -> Result<Package, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    Package::read_with(&bytes, sound::shipped()).map_err(|e| format!("{path}: {e}"))
}

/// Desktop only: `--town FILE` goes on with a saved town.
fn read_town(path: &str) -> Result<Town, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    Town::load(&text).map_err(|e| format!("{path}: {e}"))
}

fn new_town(adventure: Adventure) -> Result<Town, String> {
    Town::new(adventure, SEED).map_err(in_lines)
}

fn in_lines(problems: Vec<content::Problem>) -> String {
    let lines = problems.iter().map(|p| p.text.as_str());
    lines.collect::<Vec<_>>().join("\n")
}

fn or_exit<T>(result: Result<T, String>) -> T {
    result.unwrap_or_else(|problem| {
        eprintln!("{problem}");
        std::process::exit(1);
    })
}

/// Whether the player's town outlives the game.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Keep {
    Town,
    /// For trying things out.
    Nothing,
}

/// The adventures to choose from, and the one in play. The town may have been
/// begun with an earlier version of it.
#[derive(Resource)]
pub struct Games {
    pub all: Vec<Package>,
    pub now: usize,
    /// How many of them were there at the start. The player brought in the rest.
    pub ours: usize,
}

impl Games {
    /// The one to go on to after the one in play, and its name.
    fn next(&self) -> Option<(usize, &str)> {
        let next = self.after(self.now)?;
        Some((next, &self.all[next].adventure.name))
    }
}

/// Runs at the start and whenever another town takes the place of this one:
/// makes everything that depends on the adventure.
#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
struct Begin;

fn playing(world: Res<World>) -> bool {
    world.town().is_some()
}

#[derive(Resource)]
struct Turns(u8);

#[derive(Resource)]
/// Buildings and walkers, and the ground.
struct Art(art::Sheet, ground::Sheet);

/// Where the player is looking. Kept apart from the Bevy camera entity.
#[derive(Resource)]
pub struct Camera {
    centre: Vec2,
    /// World pixels per logical screen pixel.
    scale: f32,
    pub show_all: bool,
}

impl Camera {
    /// Where on the window a point of the picture is, in logical pixels.
    fn on_screen(&self, point: Vec2, window: Vec2) -> Vec2 {
        (point - self.centre) / self.scale * Vec2::new(1.0, -1.0) + window / 2.0
    }
}

/// Time spent simulating.
#[derive(Resource, Default)]
pub struct SimCost {
    seconds: f64,
    ticks: u32,
}

impl SimCost {
    pub fn mean_us(&self) -> f64 {
        self.seconds * 1e6 / f64::from(self.ticks.max(1))
    }
}

/// Desktop only: `--shot FILE` saves a picture, checks it and exits.
#[derive(Resource)]
struct Shot(String);

/// What follows a flag on the command line.
fn after(flag: &str) -> Option<String> {
    std::env::args().skip_while(|a| a != flag).nth(1)
}

fn has(flag: &str) -> bool {
    std::env::args().any(|a| a == flag)
}

/// Where a project for Xcode begins, see `app/alone/iphone/main.m`.
#[cfg(target_os = "ios")]
#[unsafe(no_mangle)]
extern "C" fn main_rs() {
    main();
}

#[bevy_main]
pub fn main() {
    let all = match (alone::game(), after("--adventure")) {
        (Some(game), _) => or_exit(game).adventures,
        (None, None) => games().into_iter().map(with_sounds).collect(),
        (None, Some(path)) => vec![or_exit(read_adventure(&path))],
    };
    run(all, "#game", Keep::Town);
}

/// Plays one of these adventures. The Studio calls this too. In a browser the game is
/// drawn on the canvas found by `canvas`.
pub fn run(all: Vec<Package>, canvas: &str, keep: Keep) {
    // Pictures and demonstrations must not touch the player's own town.
    let own = keep == Keep::Town && !has("--shot");
    let ours = all.len();
    let mut games = Games { all, now: 0, ours };
    // A creator's own game brings all it has, and takes nothing in.
    let open = own && alone::name().is_none();
    if open && !has("--adventure") {
        games.all.extend(saves::taken_in());
    }
    if own {
        games.now = games.last().unwrap_or(0);
    }
    // A game brought in long ago must not keep the player from the others.
    if games.now >= ours
        && let Err(problem) = can_begin(&games, games.now)
    {
        error!("OPENED unplayable: {problem}");
        games.now = 0;
    }
    let package = games.all[games.now].clone();
    let adventure = &package.adventure;
    // `--size 390x844` shows how it looks on a phone.
    let size = after("--size").and_then(|size| {
        let (wide, high) = size.split_once('x')?;
        Some((wide.parse::<u32>().ok()?, high.parse::<u32>().ok()?).into())
    });
    let window = Window {
        title: match alone::name() {
            Some(name) => name.into(),
            None => format!("{} - Cradle of Cities", adventure.name),
        },
        canvas: Some(canvas.into()),
        fit_canvas_to_parent: true,
        resolution: size.unwrap_or_default(),
        // An iPhone shows a corner of a window that has a size of its own.
        mode: match cfg!(target_os = "ios") {
            true => WindowMode::BorderlessFullscreen(MonitorSelection::Current),
            false => WindowMode::Windowed,
        },
        prefers_status_bar_hidden: true,
        // Uncapped shows how much room is left; phones and browsers cap anyway.
        present_mode: match has("--uncapped") {
            true => PresentMode::AutoNoVsync,
            false => PresentMode::AutoVsync,
        },
        ..default()
    };

    let mut keeper = None;
    let mut play = play::Play::default();
    let world = if has("--bench") || device_asks_for_bench() {
        World::Bench(City::generate(BENCH_MAP_SIZE, BENCH_WALKERS, SEED))
    } else if let Some(ticks) = after("--demo") {
        let mut town = match after("--level") {
            Some(level) => or_exit(Town::at(adventure, &level, SEED).map_err(in_lines)),
            None => or_exit(new_town(adventure.clone())),
        };
        demo::run(&mut town, ticks.parse().unwrap_or(0));
        if let Some(part) = after("--at") {
            if let Some(label) = part.strip_prefix("games:") {
                let (campaigns, _) = games.sorted();
                let groups = games.civilizations(&campaigns);
                let index = or_exit(
                    groups
                        .iter()
                        .position(|(name, _)| name.eq_ignore_ascii_case(label))
                        .ok_or_else(|| format!("Unknown civilization: {label}")),
                );
                or_exit(demo::show("games", &mut town, &mut play));
                play.act(play::Action::Civilization(Some(index)), &mut town);
            } else {
                or_exit(demo::show(&part, &mut town, &mut play));
            }
        }
        World::Game(town)
    } else if let Some(path) = after("--town") {
        let town = or_exit(read_town(&path));
        play = play::Play::welcome_back(&town, &town.rules().adventure);
        World::Game(town)
    } else {
        let (kept, town, old) = or_exit(settle(&games, games.now, own));
        keeper = kept;
        play = play::Play::welcome(&town);
        // Nothing should happen before the player has found their place again.
        if old {
            play = play::Play::welcome_back(&town, adventure);
        }
        if own && !has("--adventure") {
            play = play.with_title();
        }
        World::Game(town)
    };
    play.reduced_motion = saves::store::read("motion").as_deref() == Some("reduced");
    let turns = Turns(after("--turn").and_then(|t| t.parse().ok()).unwrap_or(0));
    let mut centre = first_view(&world, &turns);
    // `--look 12,30` looks at that tile.
    if let Some((x, y)) = after("--look").as_deref().and_then(|at| at.split_once(',')) {
        let at = |n: &str| n.parse().unwrap_or(0.0);
        centre = world.place(world.view(&turns), at(x), at(y));
    }
    let art = or_exit(sheet(&world, &package));
    let benchmark = matches!(world, World::Bench(_));

    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(window),
        ..default()
    }))
    .insert_resource(WinitSettings::continuous())
    .insert_resource(ClearColor(Color::srgb(0.20, 0.38, 0.48)))
    .insert_resource(Time::<Fixed>::from_hz(f64::from(TICKS_PER_SECOND)))
    .insert_resource(world)
    .insert_resource(games)
    .insert_resource(play)
    .insert_resource(art)
    .insert_resource(turns)
    .insert_resource(Camera {
        centre,
        scale: after("--zoom").and_then(|z| z.parse().ok()).unwrap_or(1.0),
        show_all: false,
    })
    .init_resource::<SimCost>()
    .init_resource::<story::Eye>()
    .init_resource::<Bench>()
    .init_schedule(Begin)
    .add_plugins((
        draw::plugin,
        play::plugin,
        ui::plugin,
        edges::plugin,
        saves::plugin,
        archive::plugin,
        sound::plugin,
    ))
    .add_systems(
        Startup,
        (check_simulation, |world: &mut bevy::ecs::world::World| {
            world.run_schedule(Begin);
        }),
    )
    // Finish replacing the old HUD before input, simulation or UI systems
    // can queue work against it. A departure requested in Update waits one frame.
    .add_systems(First, change_town.run_if(play::leaves))
    .add_systems(Last, end_transition.run_if(resource_exists::<Transition>))
    .add_systems(
        Update,
        field::change_scene.run_if(field::changes).before(Look),
    )
    .add_systems(FixedUpdate, step_world.run_if(play::running))
    .add_systems(
        Update,
        (control, story::look_there, place_camera)
            .chain()
            .in_set(Look),
    );
    if open || has("--shop") {
        app.add_plugins((opened::plugin, workshop::plugin));
    }
    if let Some(keeper) = keeper {
        app.insert_resource(keeper);
    }
    match after("--shot") {
        Some(path) => app
            .insert_resource(Shot(path))
            .add_systems(Update, take_shot),
        None if benchmark => app.add_systems(Update, bench::run.before(place_camera)),
        None => &mut app,
    };
    app.run();
}

// Off when the Studio contains the game: a page can only start one program.
#[cfg(all(target_arch = "wasm32", feature = "web-start"))]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    wasm_bindgen_futures::spawn_local(async {
        // The game's own adventures can still be played, and opening another
        // one says that it cannot be kept.
        match saves::store::own().await {
            Ok(Some(bytes)) => {
                let _ = alone::FETCHED.set(bytes);
            }
            Ok(None) => {
                if let Err(problem) = saves::store::begin().await {
                    let problem = format!("OPENED unreadable: {problem}");
                    web_sys::console::error_1(&problem.into());
                }
            }
            Err(problem) => wasm_bindgen::throw_str(&problem),
        }
        main();
    });
}

#[cfg(target_arch = "wasm32")]
fn device_asks_for_bench() -> bool {
    let search = web_sys::window().and_then(|w| w.location().search().ok());
    search.is_some_and(|s| s.contains("bench"))
}

#[cfg(target_os = "android")]
fn device_asks_for_bench() -> bool {
    android::started_with("bench")
}

#[cfg(not(any(target_arch = "wasm32", target_os = "android")))]
fn device_asks_for_bench() -> bool {
    false
}

/// Beside the road that settlers arrive by.
fn first_view(world: &World, turns: &Turns) -> Vec2 {
    let view = world.view(turns);
    match world {
        World::Bench(_) => view.project(view.map_size / 2.0, view.map_size / 2.0),
        World::Game(town) | World::Field(town) => {
            let (x, y) = inland(town.entrance(), town.size());
            world.place(view, x as f32, y as f32)
        }
    }
}

/// Keep the first stretch of the entrance road in sight on large maps.
fn inland((x, y): (i32, i32), size: i32) -> (i32, i32) {
    let (far, step) = (size - 1, (size / 4).min(16));
    match (x, y) {
        (0, _) => (step, y),
        (_, 0) => (x, step),
        _ if x == far => (far - step, y),
        _ => (x, far - step),
    }
}

/// The pictures for the adventure in play.
fn sheet(world: &World, package: &Package) -> Result<Art, String> {
    let adventure = match world {
        World::Bench(_) => &package.adventure,
        World::Game(town) | World::Field(town) => &town.rules().adventure,
    };
    let art = art::Sheet::placeholders(adventure);
    let art = match after("--art") {
        Some(prefix) => baked_art(art, &prefix),
        None => art.with_shipped(adventure),
    };
    let mut files = package.files.clone();
    saves::add_pictures(&mut files, adventure);
    let art = art?.with_own(&adventure.pictures, &files)?;
    let ground = match world {
        World::Bench(_) => ground::Sheet::of_colours(&bench::GROUND),
        World::Game(_) | World::Field(_) => ground::Sheet::new(adventure, &files)?,
    };
    Ok(Art(art.ready(), ground))
}

/// The town kept for this game or else a new one, and whether it was kept.
fn settle(
    games: &Games,
    now: usize,
    keep: bool,
) -> Result<(Option<saves::Keeper>, Town, bool), String> {
    let adventure = &games.all[now].adventure;
    let keeper = keep.then(|| saves::Keeper::new(&games.slot(now)));
    match keeper.as_ref().and_then(saves::Keeper::town) {
        Some(town) => Ok((keeper, town, true)),
        None => Ok((keeper, new_town(adventure.clone())?, false)),
    }
}

fn can_begin(games: &Games, now: usize) -> Result<(), String> {
    let package = &games.all[now];
    let kept = saves::Keeper::new(&games.slot(now)).town();
    let town = kept.map_or_else(|| new_town(package.adventure.clone()), Ok)?;
    sheet(&World::Game(town), package).map(|_| ())
}

// A command queued against an old screen can outlive it during a map swap.
// Limit recovery to an expired generation on the swap frame. Other failures,
// including references to entities not yet spawned, retain Bevy's normal severity.
#[derive(Resource)]
struct Transition(Option<FallbackErrorHandler>);

fn transition_error(err: BevyError, context: ErrorContext) {
    use bevy::ecs::{entity::EntityNotSpawnedError, world::error::EntityMutableFetchError};
    if matches!(context, ErrorContext::Command { .. })
        && matches!(
            err.downcast_ref::<EntityMutableFetchError>(),
            Some(EntityMutableFetchError::NotSpawned(
                EntityNotSpawnedError::Invalid(_)
            ))
        )
    {
        warn!("Skipped expired town command during map change: {err}");
    } else {
        error::match_severity(err, context);
    }
}

fn begin_transition(world: &mut bevy::ecs::world::World) {
    let previous = world.get_resource::<FallbackErrorHandler>().copied();
    world.insert_resource(Transition(previous));
    world.insert_resource(FallbackErrorHandler(transition_error));
}

fn end_transition(world: &mut bevy::ecs::world::World) {
    if let Some(previous) = world.remove_resource::<Transition>() {
        if let Some(handler) = previous.0 {
            world.insert_resource(handler);
        } else {
            world.remove_resource::<FallbackErrorHandler>();
        }
    }
}

/// The player begins again, or goes to another game.
fn change_town(world: &mut bevy::ecs::world::World) {
    if let Err(problem) = try_change_town(world) {
        error!("{problem}");
        let mut play = world.resource_mut::<play::Play>();
        play.notice = Some(if play.leaving == play::Leaving::Reset {
            format!("Reset incomplete. Some saves may remain. {problem}")
        } else {
            format!("That game cannot begin. {problem}")
        });
        play.leaving = play::Leaving::No;
    }
}

fn try_change_town(world: &mut bevy::ecs::world::World) -> Result<(), String> {
    let leaving = world.resource::<play::Play>().leaving;
    let edits = world.resource::<draw::MapEdits>().0;
    let games = world.resource::<Games>();
    let restored = match leaving {
        play::Leaving::Restore(i) => Some(archive::validate(games, &archive::read(i)?)?),
        _ => None,
    };
    let now = match leaving {
        play::Leaving::Restore(_) => restored.as_ref().unwrap().0,
        play::Leaving::To(game) => game,
        play::Leaving::Remove | play::Leaving::Reset => 0,
        _ => games.now,
    };
    let package = games.all.get(now).ok_or("There is no such game.")?.clone();
    let adventure = &package.adventure;
    let mut play = play::Play::default();
    let mut new_keeper = None;
    let town = if let Some((_, town)) = restored {
        play = play::Play::welcome_back(&town, adventure);
        town
    } else if matches!(leaving, play::Leaving::Sail(_) | play::Leaving::Home) {
        let old = world
            .resource::<World>()
            .town()
            .ok_or("No town to leave.")?;
        let next = if let play::Leaving::Sail(index) = leaving {
            let next = old.embark(index)?;
            play.stages.push(story::Stage::Briefing);
            next
        } else {
            let next = old.return_home()?;
            play.notice = Some(if next.choosing_colony() {
                "The colony failed. Choose a fresh expedition.".into()
            } else {
                format!(
                    "Back in the capital. {}",
                    old.colony()
                        .map_or_else(String::new, |c| ui::words::effects(&next, &c.rewards))
                )
            });
            next
        };
        if world.contains_resource::<saves::Keeper>() {
            new_keeper = Some(saves::Keeper::new(&games.slot(now)));
        }
        next
    } else if matches!(leaving, play::Leaving::Again | play::Leaving::Reset) {
        new_town(adventure.clone())?
    } else if let play::Leaving::At(level) = leaving {
        let level = adventure.difficulties.get(level);
        let level = level.ok_or("There is no such level.")?;
        Town::at(adventure, &level.id, SEED).map_err(in_lines)?
    } else {
        // Before reading, because the player may have chosen the same game.
        if let Some(mut keeper) = world.remove_resource::<saves::Keeper>() {
            if let Some(town) = world.resource::<World>().town() {
                keeper.keep(town, edits);
            }
            world.insert_resource(keeper);
        }
        let keeps = world.contains_resource::<saves::Keeper>();
        let (keeper, town, old) = settle(world.resource::<Games>(), now, keeps)?;
        new_keeper = keeper;
        if old {
            play = play::Play::welcome_back(&town, adventure);
        }
        town
    };
    if play.notice.is_none() && play.stages.is_empty() {
        play = play::Play::welcome(&town);
    }
    let town = World::Game(town);
    let art = sheet(&town, &package)?;
    if matches!(leaving, play::Leaving::Restore(_)) {
        let games = world.resource::<Games>();
        if games.now != now
            && let Some(old) = world.resource::<World>().town()
            && !story::is_unbegun(old)
        {
            saves::store::write(&format!("{}.town", games.slot(games.now)), &old.save())?;
        }
        let slot = games.slot(now);
        saves::store::write(&format!("{slot}.town"), &town.town().unwrap().save())?;
        new_keeper = Some(saves::Keeper::new(&slot));
    }
    // Prepare the replacement before deleting anything. Never flush the outgoing town.
    if leaving == play::Leaving::Reset {
        if !world.contains_resource::<saves::Keeper>() {
            return Err("Saving is disabled.".into());
        }
        new_keeper = Some(saves::reset(world.resource::<Games>())?);
        play = play.with_title();
        play.notice = Some("Progress reset.".into());
    }
    // Only now, or a failure would keep this town in the place of the other.
    if let Some(mut keeper) = new_keeper {
        if matches!(leaving, play::Leaving::Sail(_) | play::Leaving::Home)
            && let Some(next) = town.town()
        {
            keeper.keep(next, edits + 1);
        }
        world.insert_resource(keeper);
    }
    let centre = first_view(&town, world.resource::<Turns>());
    begin_transition(world);
    world.insert_resource(art);
    world.insert_resource(town);
    play.reduced_motion = world.resource::<play::Play>().reduced_motion;
    world.insert_resource(play);
    world.insert_resource(play::Hold::Idle);
    let mut games = world.resource_mut::<Games>();
    // Only once the player is somewhere else, so that a failure loses nothing.
    if leaving == play::Leaving::Remove {
        let gone = games.now;
        games.remove(gone);
    }
    games.now = now;
    world.resource_mut::<Camera>().centre = centre;
    world.resource_mut::<story::Eye>().0 = None;
    world.resource_mut::<draw::MapEdits>().0 += 1;
    let mut time = world.resource_mut::<Time<Fixed>>();
    time.set_timestep_hz(f64::from(TICKS_PER_SECOND));
    world.run_schedule(Begin);
    Ok(())
}

/// Desktop only: `--art PREFIX` uses PREFIX.json and PREFIX.png from the baker
/// instead of the pictures that come with the game.
fn baked_art(art: art::Sheet, prefix: &str) -> Result<art::Sheet, String> {
    let read = |ending: &str| {
        let path = format!("{prefix}.{ending}");
        std::fs::read(&path).map_err(|e| format!("{path}: {e}"))
    };
    let list = String::from_utf8(read("json")?).map_err(|e| e.to_string())?;
    art.with_baked(&list, &read("png")?)
}

/// Every platform must compute the same towns.
fn check_simulation() {
    let pairs = [
        (sim::reference_checksum(), sim::REFERENCE_CHECKSUM),
        (town::reference_checksum(), town::REFERENCE_CHECKSUM),
    ];
    for (got, expected) in pairs {
        match got == expected {
            true => info!("CHECKSUM ok {got:#018x}"),
            false => error!("CHECKSUM MISMATCH {got:#018x}"),
        }
    }
}

fn step_world(
    mut world: ResMut<World>,
    mut cost: ResMut<SimCost>,
    keeper: Option<ResMut<saves::Keeper>>,
    edits: Res<draw::MapEdits>,
) {
    let start = Instant::now();
    match &mut *world {
        World::Bench(city) => city.step(),
        World::Game(town) | World::Field(town) => {
            let before = (town.chapter(), town.outcome());
            town.step();
            // Checkpoint before the next frame loads any story art or changes city.
            if before != (town.chapter(), town.outcome())
                && let Some(mut keeper) = keeper
            {
                keeper.keep(town, edits.0);
            }
        }
    }
    cost.seconds += start.elapsed().as_secs_f64();
    cost.ticks += 1;
}

/// Where the camera moves. Runs after the player's gesture has been understood.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
struct Look;

/// Turns the view a quarter, still looking at the same place.
fn turn_view(world: &World, turns: &mut Turns, camera: &mut Camera) {
    let (x, y) = world.pick(world.view(turns), camera.centre);
    turns.0 = (turns.0 + 1) % 4;
    camera.centre = world.place(world.view(turns), x, y);
}

/// Drag to pan, pinch or scroll to zoom, R to turn.
fn control(
    world: Res<World>,
    hold: Res<play::Hold>,
    mut camera: ResMut<Camera>,
    mut turns: ResMut<Turns>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    mut pointer: MessageReader<CursorMoved>,
    scroll: Res<AccumulatedMouseScroll>,
    wheel: Res<ui::scroll::Wheel>,
    touches: Res<Touches>,
    mut touched: MessageReader<TouchInput>,
    play: Res<play::Play>,
) {
    // What the pointer did on the screen. Pens and remote desktops report
    // where they are as the movement of the device itself.
    let moves = pointer.read().filter_map(|m| m.delta).sum::<Vec2>();
    if play.stage().is_some() {
        touched.clear();
        return;
    }
    if keys.just_pressed(KeyCode::KeyR) {
        turn_view(&world, &mut turns, &mut camera);
    }

    let mut pan = Vec2::ZERO;
    let mut zoom = 1.0;
    if mouse.any_pressed([MouseButton::Right, MouseButton::Middle])
        || mouse.pressed(MouseButton::Left) && hold.pans()
    {
        pan += moves;
    }
    let fingers: Vec<_> = touches.iter().collect();
    // Bevy keeps reporting a finger's last movement until the next touch event,
    // which would slide the map under a finger held still.
    let moved = touched.read().count() > 0;
    match fingers[..] {
        _ if !moved => {}
        [one] if hold.pans() => pan += one.delta(),
        [a, b] => {
            pan += (a.delta() + b.delta()) / 2.0;
            let before = a.previous_position().distance(b.previous_position());
            let now = a.position().distance(b.position());
            if before > 1.0 && now > 1.0 {
                zoom = before / now;
            }
        }
        _ => {}
    }
    let lines = match scroll.unit {
        _ if wheel.0 => 0.0,
        MouseScrollUnit::Line => scroll.delta.y,
        MouseScrollUnit::Pixel => scroll.delta.y / 100.0,
    };
    zoom *= 0.88_f32.powf(lines);
    if pan != Vec2::ZERO || zoom != 1.0 {
        let scale = camera.scale;
        camera.centre += Vec2::new(-pan.x, pan.y) * scale;
        camera.scale = (scale * zoom).clamp(0.4, 12.0);
    }
}

fn place_camera(
    world: Res<World>,
    camera: Res<Camera>,
    window: Single<&Window, With<PrimaryWindow>>,
    mut target: Single<(&mut Transform, &mut Projection), With<Camera2d>>,
) {
    let (transform, projection) = &mut *target;
    let (centre, scale) = if camera.show_all {
        let map = Vec2::new(TILE_W, TILE_H) * world.size() as f32;
        let fit = map / window.size().max(Vec2::ONE);
        (Vec2::new(0.0, -map.y / 2.0), fit.max_element() * 1.02)
    } else {
        (camera.centre, camera.scale)
    };
    transform.translation = centre.extend(transform.translation.z);
    if let Projection::Orthographic(ortho) = &mut **projection {
        ortho.scale = scale;
    }
}

fn take_shot(mut commands: Commands, shot: Res<Shot>, mut frame: Local<u32>) {
    *frame += 1;
    if *frame != 90 {
        return;
    }
    let path = shot.0.clone();
    commands.spawn(Screenshot::primary_window()).observe(
        move |captured: On<ScreenshotCaptured>, mut exit: MessageWriter<AppExit>| {
            exit.write(match save_and_check(&captured.image, &path) {
                Ok(colours) => {
                    info!("SHOT ok {path} colours={colours}");
                    AppExit::Success
                }
                Err(problem) => {
                    error!("SHOT FAILED {problem}");
                    AppExit::error()
                }
            });
        },
    );
}

/// QuickRTS once called rendering done while drawing a flat fill. Never again:
/// a city has many colours, and no single one covers the screen.
fn save_and_check(image: &Image, path: &str) -> Result<usize, String> {
    let picture = image
        .clone()
        .try_into_dynamic()
        .map_err(|e| e.to_string())?
        .to_rgb8();
    picture.save(path).map_err(|e| e.to_string())?;
    let mut counts = std::collections::HashMap::new();
    for pixel in picture.pixels() {
        *counts.entry(pixel.0).or_insert(0_usize) += 1;
    }
    let total = picture.pixels().len();
    let commonest = counts.values().max().copied().unwrap_or(0);
    if counts.len() < 40 || commonest * 2 > total {
        return Err(format!(
            "{} colours, commonest {commonest}/{total}",
            counts.len()
        ));
    }
    Ok(counts.len())
}

#[cfg(test)]
mod view_tests {
    #[test]
    fn expired_hud_command_during_transition_preserves_the_replacement() {
        use bevy::prelude::*;
        let mut world = World::new();
        let old = world.spawn_empty().id();
        assert!(!world.contains_resource::<super::FallbackErrorHandler>());
        super::begin_transition(&mut world);
        world.despawn(old);
        let fresh = world.spawn(Name::new("capital")).id();
        world.commands().entity(old).insert(Name::new("island"));
        world.flush();
        assert_eq!(world.get::<Name>(fresh).unwrap().as_str(), "capital");
        super::end_transition(&mut world);
        assert!(!world.contains_resource::<super::FallbackErrorHandler>());
    }

    #[test]
    fn a_game_opens_on_land_whichever_edge_the_road_comes_from() {
        let looks = |at| super::inland(at, 64);
        assert_eq!(looks((0, 32)), (16, 32));
        assert_eq!(looks((32, 0)), (32, 16));
        assert_eq!(looks((63, 20)), (47, 20));
        assert_eq!(looks((20, 63)), (20, 47));
    }
}
