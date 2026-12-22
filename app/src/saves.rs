//! Keeps the town being played, so that leaving never loses it. One town is
//! kept for each adventure. It is written every few seconds and whenever the
//! game loses the screen, because phones close games without asking.

use bevy::prelude::*;
use bevy::time::common_conditions::on_real_timer;
use bevy::window::{AppLifecycle, WindowFocused};
use sim::town::Town;
use std::time::Duration;

use crate::draw::MapEdits;
use crate::{Games, World};
#[cfg(not(target_arch = "wasm32"))]
use {content::Adventure, package::Package, std::collections::BTreeSet};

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
    pub fn new(slot: &str) -> Self {
        if let Err(problem) = store::write(LAST, slot) {
            error!("SAVE failed: {problem}");
        }
        Self {
            name: format!("{slot}.town"),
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

/// Names may hold anything; file names may not.
fn plain(name: &str) -> String {
    let plain = |c: char| match c.to_ascii_lowercase() {
        c if c.is_ascii_alphanumeric() => c,
        _ => '-',
    };
    name.chars().map(plain).take(60).collect()
}

/// The slot of an adventure that the player brought in. It is never that of one
/// of the game's own, nor of one whose name only looks the same when plain.
fn brought(name: &str) -> String {
    let hash = package::picture::hash(name.as_bytes());
    format!("opened-{}-{hash:016x}", plain(name))
}

impl Games {
    /// What everything kept for a game is called.
    pub fn slot(&self, game: usize) -> String {
        let name = &self.all[game].adventure.name;
        match game < self.ours {
            true => plain(name),
            false => brought(name),
        }
    }

    /// Position of the game last played, if it is still there.
    pub fn last(&self) -> Option<usize> {
        // Earlier versions wrote the name itself.
        let slot = plain(&store::read(LAST)?);
        (0..self.all.len()).find(|i| self.slot(*i) == slot)
    }
}

/// Copies an adventure that the player brought in. Pictures are never replaced,
/// as their names stand for what is in them; an older town may still need them.
#[cfg(not(target_arch = "wasm32"))]
pub fn take_in(package: &Package) -> Result<(), String> {
    for (name, bytes) in &package.files {
        store::write_bytes(&format!("pictures/{name}"), bytes)?;
    }
    let name = brought(&package.adventure.name);
    store::write(&format!("opened/{name}.json"), &package.adventure.write())
}

impl Games {
    /// Removes a game that the player brought in, with its town, and with the
    /// pictures that no other one needs.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn remove(&mut self, game: usize) {
        if game < self.ours || game >= self.all.len() {
            return;
        }
        let pictures = |games: &Self, i: usize| {
            let town = format!("{}.town", games.slot(i));
            let town = store::read(&town).and_then(|t| Town::load(&t).ok());
            let begun = town.map(|t| t.rules().adventure.clone());
            let all = std::iter::once(&games.all[i].adventure).chain(&begun);
            all.flat_map(package::needed).map(String::from).collect()
        };
        let mut unused: BTreeSet<String> = pictures(self, game);
        for other in (self.ours..self.all.len()).filter(|i| *i != game) {
            let needed: BTreeSet<String> = pictures(self, other);
            unused.retain(|name| !needed.contains(name));
        }
        let slot = self.slot(game);
        store::remove(&format!("opened/{slot}.json"));
        store::remove(&format!("{slot}.town"));
        for name in unused {
            store::remove(&format!("pictures/{name}"));
        }
        self.all.remove(game);
        info!("REMOVED {slot}");
    }
}

/// The adventures brought in so far, without their pictures.
#[cfg(not(target_arch = "wasm32"))]
pub fn taken_in() -> Vec<Package> {
    let read = |text: String| Adventure::read(&text).map(Package::from);
    let adventures = store::texts("opened").into_iter().map(read);
    let readable =
        |a: Result<Package, String>| a.map_err(|e| error!("OPENED unreadable: {e}")).ok();
    adventures.filter_map(readable).collect()
}

/// Adds the pictures that the adventure needs and that were kept.
#[cfg(not(target_arch = "wasm32"))]
pub fn add_pictures(files: &mut package::Files, adventure: &Adventure) {
    for name in package::needed(adventure) {
        if !files.contains_key(name)
            && let Some(bytes) = store::read_bytes(&format!("pictures/{name}"))
        {
            files.insert(name.into(), bytes.into());
        }
    }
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
pub(crate) mod store {
    use std::path::PathBuf;

    #[cfg(target_os = "android")]
    fn folder() -> Option<PathBuf> {
        bevy::android::ANDROID_APP.get()?.internal_data_path()
    }

    /// Each test has its own, away from the player's.
    #[cfg(test)]
    pub fn folder() -> Option<PathBuf> {
        let test = format!("{:?}", std::thread::current().id());
        let run = format!("jank-city-test-{}", std::process::id());
        Some(std::env::temp_dir().join(run).join(test))
    }

    #[cfg(not(any(target_os = "android", test)))]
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
        String::from_utf8(read_bytes(name)?).ok()
    }

    pub fn read_bytes(name: &str) -> Option<Vec<u8>> {
        std::fs::read(folder()?.join(name)).ok()
    }

    /// Every `.json` file in this folder, always in the same order.
    pub fn texts(within: &str) -> Vec<String> {
        let files = folder().and_then(|f| std::fs::read_dir(f.join(within)).ok());
        let paths = files.into_iter().flatten().flatten().map(|f| f.path());
        let mut paths: Vec<_> = paths
            .filter(|p| p.extension() == Some("json".as_ref()))
            .collect();
        paths.sort();
        let read = |p: PathBuf| std::fs::read_to_string(p).ok();
        paths.into_iter().filter_map(read).collect()
    }

    pub fn remove(name: &str) {
        let path = folder().map(|f| f.join(name));
        if let Some(Err(problem)) = path.map(std::fs::remove_file)
            && problem.kind() != std::io::ErrorKind::NotFound
        {
            bevy::log::error!("cannot remove {name}: {problem}");
        }
    }

    pub fn write(name: &str, text: &str) -> Result<(), String> {
        write_bytes(name, text.as_bytes())
    }

    /// Beside it first, so that stopping halfway leaves the old one whole.
    pub fn write_bytes(name: &str, bytes: &[u8]) -> Result<(), String> {
        let folder = folder().ok_or("there is nowhere to keep towns")?;
        let (new, path) = (folder.join(format!("{name}.new")), folder.join(name));
        std::fs::create_dir_all(path.parent().unwrap_or(&folder))
            .and_then(|()| std::fs::write(&new, bytes))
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
