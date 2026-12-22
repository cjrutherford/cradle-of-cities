//! Keeps the town being played, so that leaving never loses it. One town is
//! kept for each adventure. It is written every few seconds and whenever the
//! game loses the screen, because phones close games without asking.

use bevy::prelude::*;
use bevy::time::common_conditions::on_real_timer;
use bevy::window::{AppLifecycle, WindowFocused};
use content::Adventure;
use package::Package;
use sim::town::Town;
use std::time::Duration;

use crate::World;
use crate::draw::MapEdits;

/// Holds the name of the game last played.
const LAST: &str = "last";
const EVERY: Duration = Duration::from_secs(10);

/// Where the town is kept, and what was last written there.
#[derive(Resource)]
pub struct Keeper {
    name: String,
    written: Option<(u64, u32)>,
}

impl Keeper {
    /// For this adventure, which becomes the one to begin with next time.
    pub fn new(adventure: &Adventure) -> Self {
        if let Err(problem) = store::write(LAST, &adventure.name) {
            error!("SAVE failed: {problem}");
        }

        // Names may hold anything; file names may not.
        let plain = |c: char| match c.to_ascii_lowercase() {
            c if c.is_ascii_alphanumeric() => c,
            _ => '-',
        };
        let name: String = adventure.name.chars().map(plain).take(60).collect();
        Self {
            name: format!("{name}.town"),
            written: None,
        }
    }

    /// The kept town, if there is one that can still be read. One that cannot
    /// is put aside rather than written over.
    pub fn town(&self) -> Option<Town> {
        let text = store::read(&self.name)?;
        match Town::load(&text) {
            Ok(town) => Some(town),
            Err(problem) => {
                let aside = format!("{}.unreadable", self.name);
                error!("SAVE unreadable, kept as {aside}: {problem}");
                if let Err(problem) = store::write(&aside, &text) {
                    error!("SAVE failed: {problem}");
                }
                None
            }
        }
    }

    pub fn keep(&mut self, town: &Town, edits: u32) {
        let now = Some((town.ticks(), edits));
        if self.written == now {
            return;
        }
        match store::write(&self.name, &town.save()) {
            Ok(()) => {
                info!("SAVE ok at tick {}", town.ticks());
                self.written = now;
            }
            Err(problem) => error!("SAVE failed: {problem}"),
        }
    }
}

/// Position of the game last played, if it is still among these.
pub fn last(games: &[Package]) -> Option<usize> {
    let name = store::read(LAST)?;
    games.iter().position(|g| g.adventure.name == name)
}

pub fn plugin(app: &mut App) {
    // Last, because closing the window is only known by then.
    app.add_systems(Last, keep.run_if(on_real_timer(EVERY).or_else(leaving)));
}

fn leaving(
    mut focus: MessageReader<WindowFocused>,
    mut life: MessageReader<AppLifecycle>,
    mut exit: MessageReader<AppExit>,
) -> bool {
    let unfocused = focus.read().filter(|f| !f.focused).count() > 0;
    let suspended = life.read().filter(|l| **l == AppLifecycle::WillSuspend);
    let suspended = suspended.count() > 0;
    exit.read().count() > 0 || unfocused || suspended
}

fn keep(keeper: Option<ResMut<Keeper>>, world: Res<World>, edits: Res<MapEdits>) {
    if let (Some(mut keeper), World::Game(town)) = (keeper, &*world) {
        keeper.keep(town, edits.0);
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod store {
    use std::path::PathBuf;

    #[cfg(target_os = "android")]
    fn folder() -> Option<PathBuf> {
        bevy::android::ANDROID_APP.get()?.internal_data_path()
    }

    #[cfg(not(target_os = "android"))]
    fn folder() -> Option<PathBuf> {
        let from = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
        let home = || from("HOME").map(PathBuf::from);
        let data = if cfg!(windows) {
            from("APPDATA").map(PathBuf::from)
        } else if cfg!(target_os = "macos") {
            home().map(|h| h.join("Library/Application Support"))
        } else {
            let set = from("XDG_DATA_HOME").map(PathBuf::from);
            set.or_else(|| home().map(|h| h.join(".local/share")))
        };
        data.map(|d| d.join("jank-city-builder"))
    }

    pub fn read(name: &str) -> Option<String> {
        std::fs::read_to_string(folder()?.join(name)).ok()
    }

    /// Beside it first, so that stopping halfway leaves the old one whole.
    pub fn write(name: &str, text: &str) -> Result<(), String> {
        let folder = folder().ok_or("there is nowhere to keep towns")?;
        let (new, path) = (folder.join(format!("{name}.new")), folder.join(name));
        std::fs::create_dir_all(&folder)
            .and_then(|()| std::fs::write(&new, text))
            .and_then(|()| std::fs::rename(&new, &path))
            .map_err(|e| format!("{}: {e}", path.display()))
    }
}

#[cfg(target_arch = "wasm32")]
mod store {
    fn storage() -> Option<web_sys::Storage> {
        web_sys::window()?.local_storage().ok()?
    }

    pub fn read(name: &str) -> Option<String> {
        storage()?.get_item(name).ok()?
    }

    pub fn write(name: &str, text: &str) -> Result<(), String> {
        let storage = storage().ok_or("this browser keeps nothing")?;
        let full = |_| "this browser has no room left".to_string();
        storage.set_item(name, text).map_err(full)
    }
}
