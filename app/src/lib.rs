//! The game. `--bench`, or `?bench` in a browser, draws a crowd scene and
//! measures its speed instead.

// Bevy systems take each thing they use as an argument.
#![allow(clippy::too_many_arguments)]

mod art;
mod bench;
mod demo;
mod draw;
mod edges;
mod iso;
mod play;
mod saves;
mod ui;

use bevy::ecs::schedule::ScheduleLabel;
use bevy::input::mouse::{AccumulatedMouseMotion, AccumulatedMouseScroll, MouseScrollUnit};
use bevy::input::touch::TouchInput;
use bevy::input::touch::Touches;
use bevy::platform::time::Instant;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured};
use bevy::window::{PresentMode, PrimaryWindow};
use bevy::winit::WinitSettings;

use bench::Bench;
use content::Adventure;
use iso::{TILE_H, TILE_W, View};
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
}

impl World {
    fn size(&self) -> i32 {
        match self {
            World::Bench(city) => city.size(),
            World::Game(town) => town.size(),
        }
    }

    fn view(&self, turns: &Turns) -> View {
        View {
            turns: turns.0,
            map_size: self.size() as f32,
        }
    }
}

/// The adventure that comes with the game.
fn starter() -> Adventure {
    let text = include_str!("../../adventures/first-city.json");
    Adventure::read(text).expect("the starter adventure is readable")
}

/// Desktop only: `--adventure FILE` plays another one.
fn read_adventure(path: &str) -> Result<Adventure, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    Adventure::read(&text).map_err(|e| format!("{path}: {e}"))
}

/// Desktop only: `--town FILE` goes on with a saved town.
fn read_town(path: &str) -> Result<Town, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    Town::load(&text).map_err(|e| format!("{path}: {e}"))
}

fn new_town(adventure: Adventure) -> Result<Town, String> {
    Town::new(adventure, SEED).map_err(|problems| {
        let lines = problems.iter().map(|p| p.text.as_str());
        lines.collect::<Vec<_>>().join("\n")
    })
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

/// The adventure this game was started with. The town in play may have been
/// begun with an earlier version of it.
#[derive(Resource)]
struct Chosen(Adventure);

/// Runs at the start and whenever another town takes the place of this one:
/// makes everything that depends on the adventure.
#[derive(ScheduleLabel, Clone, Debug, PartialEq, Eq, Hash)]
struct Begin;

fn playing(world: Res<World>) -> bool {
    matches!(*world, World::Game(_))
}

#[derive(Resource)]
struct Turns(u8);

#[derive(Resource)]
struct Art(art::Sheet);

/// Where the player is looking. Kept apart from the Bevy camera entity.
#[derive(Resource)]
pub struct Camera {
    centre: Vec2,
    /// World pixels per logical screen pixel.
    scale: f32,
    pub show_all: bool,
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

#[bevy_main]
pub fn main() {
    let adventure = match after("--adventure") {
        None => starter(),
        Some(path) => or_exit(read_adventure(&path)),
    };
    run(adventure, "#game", Keep::Town);
}

/// Plays one adventure. The Studio calls this too. In a browser the game is
/// drawn on the canvas found by `canvas`.
pub fn run(adventure: Adventure, canvas: &str, keep: Keep) {
    let window = Window {
        title: format!("{} - Jank City Builder", adventure.name),
        canvas: Some(canvas.into()),
        fit_canvas_to_parent: true,
        // Uncapped shows how much room is left; phones and browsers cap anyway.
        present_mode: match has("--uncapped") {
            true => PresentMode::AutoNoVsync,
            false => PresentMode::AutoVsync,
        },
        ..default()
    };

    // Pictures and demonstrations must not touch the player's own town.
    let own = keep == Keep::Town && !has("--shot");
    let mut keeper = None;
    let mut play = play::Play::default();
    let world = if has("--bench") || web_asks_for_bench() {
        World::Bench(City::generate(BENCH_MAP_SIZE, BENCH_WALKERS, SEED))
    } else if let Some(ticks) = after("--demo") {
        let mut town = or_exit(new_town(starter()));
        demo::run(&mut town, ticks.parse().unwrap_or(0));
        World::Game(town)
    } else if let Some(path) = after("--town") {
        play = play::Play::welcome_back();
        World::Game(or_exit(read_town(&path)))
    } else {
        let kept = own.then(|| saves::Keeper::new(&adventure));
        let town = kept.as_ref().and_then(saves::Keeper::town);
        keeper = kept;
        // Nothing should happen before the player has found their place again.
        if town.is_some() {
            play = play::Play::welcome_back();
        }
        World::Game(town.unwrap_or_else(|| or_exit(new_town(adventure.clone()))))
    };
    let turns = Turns(after("--turn").and_then(|t| t.parse().ok()).unwrap_or(0));
    let centre = first_view(&world, &turns);
    let art = or_exit(sheet(&world, &adventure));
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
    .insert_resource(Chosen(adventure))
    .insert_resource(play)
    .insert_resource(Art(art))
    .insert_resource(turns)
    .insert_resource(Camera {
        centre,
        scale: after("--zoom").and_then(|z| z.parse().ok()).unwrap_or(1.0),
        show_all: false,
    })
    .init_resource::<SimCost>()
    .init_resource::<Bench>()
    .init_schedule(Begin)
    .add_plugins((
        draw::plugin,
        play::plugin,
        ui::plugin,
        edges::plugin,
        saves::plugin,
    ))
    .add_systems(
        Startup,
        (check_simulation, |world: &mut bevy::ecs::world::World| {
            world.run_schedule(Begin);
        }),
    )
    .add_systems(Update, start_again.run_if(play::starts_again).before(Look))
    .add_systems(FixedUpdate, step_world.run_if(play::running))
    .add_systems(Update, (control, place_camera).chain().in_set(Look));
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
    main();
}

#[cfg(target_arch = "wasm32")]
fn web_asks_for_bench() -> bool {
    let search = web_sys::window().and_then(|w| w.location().search().ok());
    search.is_some_and(|s| s.contains("bench"))
}

#[cfg(not(target_arch = "wasm32"))]
fn web_asks_for_bench() -> bool {
    false
}

/// Beside the road that settlers arrive by.
fn first_view(world: &World, turns: &Turns) -> Vec2 {
    let view = world.view(turns);
    match world {
        World::Bench(_) => view.project(view.map_size / 2.0, view.map_size / 2.0),
        World::Game(town) => {
            let (x, y) = town.entrance();
            view.project((x + town.size() / 4) as f32, y as f32)
        }
    }
}

/// The pictures for the adventure in play.
fn sheet(world: &World, chosen: &Adventure) -> Result<art::Sheet, String> {
    let art = art::Sheet::placeholders(match world {
        World::Bench(_) => chosen,
        World::Game(town) => &town.rules().adventure,
    });
    match after("--art") {
        Some(prefix) => baked_art(art, &prefix),
        None => Ok(art),
    }
}

/// The player gave up this town for a new one.
fn start_again(world: &mut bevy::ecs::world::World) {
    let adventure = world.resource::<Chosen>().0.clone();
    let town = match new_town(adventure.clone()) {
        Ok(town) => World::Game(town),
        Err(problem) => return error!("{problem}"),
    };
    match sheet(&town, &adventure) {
        Ok(art) => world.insert_resource(Art(art)),
        Err(problem) => return error!("{problem}"),
    }
    let centre = first_view(&town, world.resource::<Turns>());
    world.resource_mut::<Camera>().centre = centre;
    world.insert_resource(town);
    world.insert_resource(play::Play::default());
    world
        .resource_mut::<Time<Fixed>>()
        .set_timestep_hz(f64::from(TICKS_PER_SECOND));
    world.resource_mut::<draw::MapEdits>().0 += 1;
    world.run_schedule(Begin);
}

/// Desktop only: `--art PREFIX` uses the baker's PREFIX.json and PREFIX.png.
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

fn step_world(mut world: ResMut<World>, mut cost: ResMut<SimCost>) {
    let start = Instant::now();
    match &mut *world {
        World::Bench(city) => city.step(),
        World::Game(town) => town.step(),
    }
    cost.seconds += start.elapsed().as_secs_f64();
    cost.ticks += 1;
}

/// Where the camera moves. Runs after the player's gesture has been understood.
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
struct Look;

/// Turns the view a quarter, still looking at the same place.
fn turn_view(world: &World, turns: &mut Turns, camera: &mut Camera) {
    let (x, y) = world.view(turns).unproject(camera.centre);
    turns.0 = (turns.0 + 1) % 4;
    camera.centre = world.view(turns).project(x, y);
}

/// Drag to pan, pinch or scroll to zoom, R to turn.
fn control(
    world: Res<World>,
    hold: Res<play::Hold>,
    mut camera: ResMut<Camera>,
    mut turns: ResMut<Turns>,
    keys: Res<ButtonInput<KeyCode>>,
    mouse: Res<ButtonInput<MouseButton>>,
    motion: Res<AccumulatedMouseMotion>,
    scroll: Res<AccumulatedMouseScroll>,
    touches: Res<Touches>,
    mut touched: MessageReader<TouchInput>,
) {
    if keys.just_pressed(KeyCode::KeyR) {
        turn_view(&world, &mut turns, &mut camera);
    }

    let mut pan = Vec2::ZERO;
    let mut zoom = 1.0;
    if mouse.any_pressed([MouseButton::Right, MouseButton::Middle])
        || mouse.pressed(MouseButton::Left) && hold.pans()
    {
        pan += motion.delta;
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
