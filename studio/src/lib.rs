//! M0 test of the Studio's forms: one building, on desktop and in the browser.

pub mod building;
pub mod form;
pub mod history;

use bevy::prelude::*;
use bevy::render::view::screenshot::{Screenshot, save_to_disk};
use bevy::winit::WinitSettings;
use bevy_egui::{EguiContexts, EguiPlugin, EguiPrimaryContextPass, egui};

#[derive(Resource, Default)]
struct Open(form::Form);

/// Desktop only: `--shot FILE` saves a picture of the window and exits.
#[derive(Resource)]
struct Shot(String);

pub fn main() {
    let mut args = std::env::args().skip_while(|a| a != "--shot").skip(1);
    let window = Window {
        title: "Jank City Builder Studio (M0)".into(),
        canvas: Some("#studio".into()),
        fit_canvas_to_parent: true,
        // Blocking everything would also block paste. The web page blocks the rest.
        prevent_default_event_handling: false,
        ..default()
    };
    let mut app = App::new();
    app.add_plugins(DefaultPlugins.set(WindowPlugin {
        primary_window: Some(window),
        ..default()
    }))
    .add_plugins(EguiPlugin::default())
    // A form only needs drawing when something happens to it.
    .insert_resource(WinitSettings::desktop_app())
    .init_resource::<Open>()
    .add_systems(Startup, |mut commands: Commands| {
        commands.spawn(Camera2d);
    })
    .add_systems(EguiPrimaryContextPass, show_form);
    if let Some(path) = args.next() {
        app.insert_resource(Shot(path))
            .insert_resource(WinitSettings::continuous())
            .add_systems(Update, take_shot);
    }
    app.run();
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn start() {
    main();
}

fn show_form(mut contexts: EguiContexts, mut open: ResMut<Open>) -> Result {
    let ctx = contexts.ctx_mut()?;
    let mut ui = egui::Ui::new(
        ctx.clone(),
        "window".into(),
        egui::UiBuilder::new()
            .layer_id(egui::LayerId::background())
            .max_rect(ctx.viewport_rect()),
    );
    open.0.show(&mut ui);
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
    if *frame > 60 && std::fs::metadata(&shot.0).is_ok_and(|f| f.len() > 0) && *frame > 120 {
        exit.write(AppExit::Success);
    }
}
