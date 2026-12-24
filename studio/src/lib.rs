//! The Studio: makes everything an adventure consists of, on desktop and in the
//! browser, and plays it.

// Bevy systems take each thing they use as an argument.
#![allow(clippy::too_many_arguments)]

mod document;
mod editor;
mod files;
mod forms;
mod make;
mod map_view;
mod pictures;
mod publish;

use app::sound;
use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::window::WindowCloseRequested;
use bevy::winit::WinitSettings;
use bevy_egui::{EguiContexts, EguiPlugin, EguiPrimaryContextPass, egui};
use content::{Adventure, Place};
use package::Package;

use editor::{Editor, Want};
use files::{Answer, Files};
use make::Maker;
use publish::Stand;

const CANVAS: &str = "#studio";

#[derive(Resource)]
struct Open(Editor);

/// Desktop only: `--shot FILE` saves a picture of the window and exits.
#[derive(Resource)]
struct Shot(String);

/// The adventure that comes with the game.
fn starter() -> Adventure {
    let text = include_str!("../../adventures/first-city.json");
    Adventure::read(text).expect("the starter adventure is readable")
}

/// The least that can be played: grass, a road, and huts to settle in.
fn empty() -> Adventure {
    let text = include_str!("../../adventures/empty.json");
    Adventure::read(text).expect("the empty adventure is readable")
}

/// The Studio's second role: the game, with this adventure alone.
/// Returns what to tell about it.
fn play_it(package: &Package) -> String {
    match files::play(package) {
        Ok(()) => "The game opens in its own window".into(),
        Err(problem) => format!("Could not start the game: {problem}"),
    }
}

fn play(package: Result<Package, String>) {
    match package {
        Ok(package) => app::run(vec![package], CANVAS, app::Keep::Nothing),
        Err(problem) => error_and_exit(&problem),
    }
}

pub fn main() {
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(package) = files::to_play() {
        return play(package);
    }

    let args: Vec<String> = std::env::args().collect();
    let after = |flag: &str| {
        let at = args.iter().position(|a| a == flag)?;
        args.get(at + 1).cloned()
    };
    #[allow(unused_mut)]
    let (mut editor, mut files) = (Editor::new(starter()), Files::default());
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(path) = after("--open") {
        let bytes = std::fs::read(&path).map_err(|e| e.to_string());
        match bytes.and_then(|b| Package::read_with(&b, app::sound::shipped())) {
            Ok(package) => (editor, files) = (Editor::open(package), Files::at(&path)),
            Err(problem) => return error_and_exit(&format!("{path}: {problem}")),
        }
    }
    match after("--at").as_deref() {
        Some("scene") => editor.go(Place::Scene(0)),
        Some("sound") => editor.go(Place::Sound(0)),
        Some("music") => editor.go(Place::Music),
        Some("speaker") => editor.go(Place::Speaker(0)),
        Some("map") => editor.go(Place::Map),
        Some("rules") => editor.go(Place::Rules),
        Some("goals") => editor.go(Place::Goals),
        Some("hints") => editor.go(Place::Hints),
        Some("chapter") => editor.go(Place::Chapter(0)),
        Some("event") => editor.go(Place::Event(3)),
        Some("god") => editor.go(Place::God(0)),
        Some("city") => editor.go(Place::City(0)),
        Some("hazard") => editor.go(Place::Hazard(0)),
        Some("walker") => editor.go(Place::Walker(2)),
        Some("mood") => editor.go(Place::Mood),
        Some("war") => editor.go(Place::War),
        Some("troop") => editor.go(Place::Troop(0)),
        Some("invasion") => editor.go(Place::Invasion(0)),
        Some("battlefield") => editor.go(Place::Battlefield(0)),
        Some("formation") => editor.go(Place::Formation(0)),
        Some("ruin") => editor.go(Place::Ruin(0)),
        Some("difficulty") => editor.go(Place::Difficulty(0)),
        Some("picture") => editor.go(Place::Picture(0)),
        Some(n) => editor.go(Place::Building(n.parse().unwrap_or(0))),
        None => {}
    }

    let mut stand = Stand::default();
    // Desktop only: `--publish` begins with that window.
    stand.open = args.iter().any(|a| a == "--publish");
    let mut maker = Maker::default();
    // And `--make` with this one.
    maker.open = args.iter().any(|a| a == "--make");

    let window = Window {
        title: "Jank City Builder Studio".into(),
        canvas: Some(CANVAS.into()),
        fit_canvas_to_parent: true,
        // Blocking everything would also block paste. The web page blocks the rest.
        prevent_default_event_handling: false,
        ..default()
    };
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(window),
        // Closing may first have to ask about unsaved changes.
        close_when_requested: false,
        ..default()
    }))
    .add_plugins(EguiPlugin::default())
    // A form only needs drawing when something happens to it.
    .insert_resource(WinitSettings::desktop_app())
    .insert_resource(Open(editor))
    .insert_resource(files)
    .insert_resource(stand)
    .insert_resource(maker)
    .add_systems(Startup, |mut commands: Commands| {
        commands.spawn(Camera2d);
    })
    .add_systems(EguiPrimaryContextPass, show);
    sound::player(&mut app);
    if let Some(path) = after("--shot") {
        app.insert_resource(Shot(path))
            .insert_resource(WinitSettings::continuous())
            .add_systems(Update, take_shot);
    }
    app.run();
}

fn error_and_exit(problem: &str) {
    #[cfg(target_arch = "wasm32")]
    wasm_bindgen::throw_str(problem);
    #[cfg(not(target_arch = "wasm32"))]
    {
        eprintln!("{problem}");
        std::process::exit(1);
    }
}

#[cfg(target_arch = "wasm32")]
mod web {
    use std::sync::atomic::AtomicBool;
    use wasm_bindgen::prelude::wasm_bindgen;

    pub static UNSAVED: AtomicBool = AtomicBool::new(false);

    /// The page asks this before it closes.
    #[wasm_bindgen]
    pub fn unsaved() -> bool {
        UNSAVED.load(std::sync::atomic::Ordering::Relaxed)
    }

    #[wasm_bindgen(start)]
    pub fn start() {
        match super::files::to_play() {
            Some(hash) => wasm_bindgen_futures::spawn_local(async {
                super::play(super::files::fetch(hash).await);
            }),
            None => super::main(),
        }
    }
}

fn show(
    mut contexts: EguiContexts,
    mut open: ResMut<Open>,
    mut files: ResMut<Files>,
    mut stand: ResMut<Stand>,
    mut maker: ResMut<Maker>,
    mut closing: MessageReader<WindowCloseRequested>,
    mut exit: MessageWriter<AppExit>,
    mut commands: Commands,
    speaking: Query<Entity, With<sound::Speaks>>,
    mut recordings: ResMut<Assets<sound::Recording>>,
) -> Result {
    let editor = &mut open.0;
    if closing.read().count() > 0 {
        editor.ask_to_quit();
    }
    match files.answer() {
        Some(Answer::Pictures(slot, brought)) => editor.import(slot, brought),
        Some(Answer::Voice(words, says, recorded)) => editor.voice(&words, says, recorded),
        Some(Answer::Sounds(of, brought)) => editor.sound(of.as_deref(), brought),
        Some(Answer::Opened(package, name)) => {
            *editor = Editor::open(*package);
            editor.notice = format!("Opened {name}");
        }
        Some(Answer::Saved(adventure, name)) => {
            editor.saved(*adventure);
            editor.notice = format!("Saved {name}");
        }
        Some(Answer::Failed(problem)) => editor.notice = problem,
        Some(Answer::Cancelled) | None => {}
    }

    let ctx = contexts.ctx_mut()?;
    let mut ui = egui::Ui::new(
        ctx.clone(),
        "window".into(),
        egui::UiBuilder::new()
            .layer_id(egui::LayerId::background())
            .max_rect(ctx.viewport_rect()),
    );
    editor.publishes = stand.exists();
    editor.show(&mut ui);
    stand.tend();
    if stand.open {
        let ready = editor.blocking() == 0;
        stand.show(ctx, ready, || editor.package());
    }
    maker.tend();
    if maker.open {
        let ready = editor.blocking() == 0;
        maker.show(ctx, ready, editor.adventure(), || editor.package());
    }
    #[cfg(target_arch = "wasm32")]
    web::UNSAVED.store(editor.unsaved(), std::sync::atomic::Ordering::Relaxed);

    match editor.want.take() {
        Some(Want::New) => files.forget(),
        Some(Want::Open) => files.open(),
        Some(Want::Save) => files.save(editor.package(), false),
        Some(Want::SaveAs) => files.save(editor.package(), true),
        Some(Want::Import(slot)) => files.import(slot),
        Some(Want::Voice(words, says)) => files.voice(words, says),
        Some(Want::Sound(of)) => files.sound(of),
        Some(Want::Listen(file)) => {
            let voice = editor.recording(&file);
            sound::say(&mut commands, &speaking, &mut recordings, voice, 1.0);
            // It begins with the next frame, which nothing else might ask for.
            ctx.request_repaint();
        }
        Some(Want::Play) => editor.notice = play_it(&editor.package()),
        Some(Want::Show(scene)) => {
            editor.notice = match editor.blocking() {
                0 => {
                    let mut package = editor.package();
                    package.adventure.opening = Some(scene);
                    play_it(&package)
                }
                _ => "Fix the errors below first".into(),
            }
        }
        Some(Want::Workshop) => stand.open = !stand.open,
        Some(Want::Make) => maker.open = !maker.open,
        Some(Want::Quit) => {
            exit.write(AppExit::Success);
        }
        None => {}
    }
    if files.busy || stand.waits() || maker.busy.is_some() {
        // The answer arrives without any event that would wake the window.
        ctx.request_repaint();
    }
    Ok(())
}

fn take_shot(
    mut commands: Commands,
    shot: Res<Shot>,
    mut frame: Local<u32>,
    mut exit: MessageWriter<AppExit>,
) {
    *frame += 1;
    if *frame == 60 {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(shot.0.clone()));
    }
    if *frame > 120 && std::fs::metadata(&shot.0).is_ok_and(|f| f.len() > 0) {
        exit.write(AppExit::Success);
    }
}
