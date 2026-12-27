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
        // One whose briefing the player is still reading. An older one that was
        // given up for it goes now.
        if crate::story::is_unbegun(town) {
            if store::read(&self.name).is_some() {
                store::remove(&self.name);
            }
            self.written = now;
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

/// Holds the slot of every adventure that the player has won, one on a line.
const WON: &str = "won";

/// Only remove save data belonging to this library. Imported packages and
/// preferences share this storage, as can other games in the same browser.
pub fn reset(games: &Games) -> Result<Keeper, String> {
    for i in (0..games.all.len())
        .filter(|&i| i != games.now)
        .chain([games.now])
    {
        let slot = games.slot(i);
        store::remove_save(&format!("{slot}.town.unreadable"))?;
        store::remove_save(&format!("{slot}.town"))?;
    }
    crate::archive::clear()?;
    store::remove_save(WON)?;
    store::remove_save(LAST)?;
    Ok(Keeper::new(&games.slot(0)))
}

#[cfg(test)]
#[test]
fn reset_preserves_imports_and_preferences() {
    let all = crate::games().into_iter().map(Package::from).collect();
    let games = Games {
        all,
        now: 1,
        ours: 1,
    };
    for i in 0..2 {
        let slot = games.slot(i);
        win(&slot);
        store::write(&format!("{slot}.town"), "save").unwrap();
    }
    store::write(LAST, &games.slot(1)).unwrap();
    store::write("motion", "reduced").unwrap();
    store::write("opened/custom.json", "custom").unwrap();
    let keeper = reset(&games).unwrap();
    assert!(won().is_empty());
    assert!((0..2).all(|i| !is_begun(&games.slot(i))));
    assert_eq!(games.last(), Some(0));
    assert_eq!(keeper.name, format!("{}.town", games.slot(0)));
    assert_eq!(store::read("motion").as_deref(), Some("reduced"));
    assert_eq!(store::read("opened/custom.json").as_deref(), Some("custom"));
}

#[cfg(test)]
#[test]
fn reset_returns_to_title_without_autosaving_the_old_town() {
    use bevy::ecs::system::RunSystemOnce;
    let all: Vec<_> = crate::games()
        .into_iter()
        .take(2)
        .map(Package::from)
        .collect();
    let games = Games {
        all,
        now: 1,
        ours: 2,
    };
    let slot = games.slot(1);
    let old = crate::new_town(games.all[1].adventure.clone()).unwrap();
    store::write(&format!("{slot}.town"), &old.save()).unwrap();
    let mut play = crate::play::Play::default();
    play.leaving = crate::play::Leaving::Reset;
    let mut app = App::new();
    app.init_schedule(crate::Begin)
        .insert_resource(games)
        .insert_resource(World::Game(old))
        .insert_resource(Keeper::new(&slot))
        .insert_resource(play)
        .insert_resource(MapEdits(0))
        .insert_resource(crate::Turns(0))
        .insert_resource(crate::Camera {
            centre: Vec2::ZERO,
            scale: 1.0,
            show_all: false,
        })
        .init_resource::<crate::story::Eye>()
        .init_resource::<Time<Fixed>>();
    let world = app.world_mut();
    crate::try_change_town(world).unwrap();
    world.run_system_once(keep).unwrap();
    let games = world.resource::<Games>();
    assert_eq!(games.now, 0);
    assert_eq!(
        world.resource::<crate::play::Play>().stage(),
        Some(crate::story::Stage::Title)
    );
    assert!(!is_begun(&slot) && !is_begun(&games.slot(0)));
}

pub fn won() -> Vec<String> {
    let all = store::read(WON).unwrap_or_default();
    all.lines().map(String::from).collect()
}

/// It stays won when the player begins it again.
pub fn win(slot: &str) {
    let mut all = won();
    if !all.iter().any(|w| w == slot) {
        all.push(slot.into());
        write_won(&all);
    }
}

fn write_won(all: &[String]) {
    if let Err(problem) = store::write(WON, &all.join("\n")) {
        error!("SAVE failed: {problem}");
    }
}

/// Whether a town is kept for it.
pub fn is_begun(slot: &str) -> bool {
    store::read(&format!("{slot}.town")).is_some()
}

/// Read only progress here. Opening the library must not change the last slot.
pub fn episode(slot: &str) -> Option<usize> {
    #[derive(serde::Deserialize)]
    struct Progress {
        chapter: usize,
    }
    let text = store::read(&format!("{slot}.town"))?;
    serde_json::from_str::<Progress>(&text)
        .ok()
        .map(|p| p.chapter)
}

pub fn distinctions(slot: &str) -> Vec<usize> {
    #[derive(serde::Deserialize)]
    struct Awards {
        distinctions: Vec<usize>,
    }
    store::read(&format!("{slot}.town"))
        .and_then(|text| serde_json::from_str::<Awards>(&text).ok())
        .map_or_else(Vec::new, |awards| awards.distinctions)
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
fn brought(adventure: &Adventure) -> String {
    let name = &adventure.name;
    let mut whole = name.clone();
    if !adventure.author.is_empty() {
        whole.extend(["\0", &adventure.author]);
    }
    let hash = package::picture::hash(whole.as_bytes());
    format!("opened-{}-{hash:016x}", plain(name))
}

impl Games {
    /// What everything kept for a game is called.
    pub fn slot(&self, game: usize) -> String {
        let adventure = &self.all[game].adventure;
        // Creators may name theirs in letters that would all become dashes.
        match game < self.ours && crate::alone::name().is_none() {
            true => plain(&adventure.name),
            false => brought(adventure),
        }
    }

    /// Position of the game last played, if it is still there.
    pub fn last(&self) -> Option<usize> {
        // Earlier versions wrote the name itself.
        let slot = plain(&store::read(LAST)?);
        (0..self.all.len()).find(|i| self.slot(*i) == slot)
    }
}

/// The files that keep an adventure which the player brought in, itself last.
/// Pictures and voices never differ from older ones of the same name, as their names stand
/// for what is in them; an older town may still need them.
fn copies(package: &Package) -> Vec<(String, Vec<u8>)> {
    let file =
        |(name, bytes): (&String, &std::sync::Arc<[u8]>)| (package::path(name), bytes.to_vec());
    let name = brought(&package.adventure);
    let adventure = package.adventure.write().into_bytes();
    let files = package.files.iter().map(file);
    files
        .chain([(format!("opened/{name}.json"), adventure)])
        .collect()
}

#[cfg(not(target_arch = "wasm32"))]
pub fn take_in(package: &Package) -> Result<(), String> {
    let write = |(name, bytes): (String, Vec<u8>)| store::write_bytes(&name, &bytes);
    copies(package).into_iter().try_for_each(write)
}

/// Browsers say only later whether there was room.
#[cfg(target_arch = "wasm32")]
pub async fn take_in(package: &Package) -> Result<(), String> {
    store::write_files(copies(package)).await
}

impl Games {
    /// Removes a game that the player brought in, with its town, and with the
    /// pictures and voices that no other one needs.
    pub fn remove(&mut self, game: usize) {
        if game < self.ours || game >= self.all.len() {
            return;
        }
        let files = |games: &Self, i: usize| {
            let town = format!("{}.town", games.slot(i));
            let town = store::read(&town).and_then(|t| Town::load(&t).ok());
            let begun = town.map(|t| t.rules().adventure.clone());
            let all = std::iter::once(&games.all[i].adventure).chain(&begun);
            all.flat_map(package::needed).map(String::from).collect()
        };
        let mut unused: BTreeSet<String> = files(self, game);
        for other in (self.ours..self.all.len()).filter(|i| *i != game) {
            let needed: BTreeSet<String> = files(self, other);
            unused.retain(|name| !needed.contains(name));
        }
        let slot = self.slot(game);
        store::remove(&format!("opened/{slot}.json"));
        store::remove(&format!("{slot}.town"));
        for name in unused {
            store::remove(&package::path(&name));
        }
        let mut won = won();
        if won.contains(&slot) {
            won.retain(|w| *w != slot);
            write_won(&won);
        }
        self.all.remove(game);
        info!("REMOVED {slot}");
    }
}

/// The adventures brought in so far, without their pictures and voices.
pub fn taken_in() -> Vec<Package> {
    let read = |text: String| Adventure::read(&text).map(Package::from);
    let adventures = store::texts("opened").into_iter().map(read);
    let readable =
        |a: Result<Package, String>| a.map_err(|e| error!("OPENED unreadable: {e}")).ok();
    adventures.filter_map(readable).collect()
}

/// A picture or a voice that was kept.
pub fn file(name: &str) -> Option<Vec<u8>> {
    store::read_bytes(&package::path(name))
}

/// Adds the pictures that the adventure needs and that were kept.
pub fn add_pictures(files: &mut package::Files, adventure: &Adventure) {
    for name in package::images(adventure) {
        if !files.contains_key(name)
            && let Some(bytes) = file(name)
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
    if let (Some(mut keeper), Some(town)) = (keeper, world.town()) {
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
        } else if cfg!(any(target_os = "macos", target_os = "ios")) {
            home().map(|h| h.join("Library/Application Support"))
        } else {
            let set = from("XDG_DATA_HOME").map(PathBuf::from);
            set.or_else(|| home().map(|h| h.join(".local/share")))
        };
        data.map(|d| d.join(crate::alone::id().unwrap_or("jank-city-builder")))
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

    pub(crate) fn remove_save(name: &str) -> Result<(), String> {
        let path = folder().ok_or("Save folder unavailable.")?.join(name);
        match std::fs::remove_file(path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        }
    }

    pub fn remove(name: &str) {
        if let Err(problem) = remove_save(name) {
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

/// Towns are text in the browser's local storage, which takes them at once, even
/// while the page closes. That has little room, so adventures brought in and
/// their pictures go to its database. All of those are read before the game
/// begins, as the database answers only later.
#[cfg(target_arch = "wasm32")]
pub(crate) mod store {
    use bevy::log::error;
    use js_sys::{Array, Uint8Array};
    use std::collections::BTreeMap;
    use std::sync::Mutex;
    use wasm_bindgen::prelude::*;

    #[wasm_bindgen(module = "/web/store.js")]
    extern "C" {
        #[wasm_bindgen(catch)]
        async fn load() -> Result<JsValue, JsValue>;
        #[wasm_bindgen(catch)]
        async fn keep(files: Array) -> Result<(), JsValue>;
        #[wasm_bindgen(catch, js_name = remove)]
        async fn forget(name: String) -> Result<(), JsValue>;
        #[wasm_bindgen(catch, js_name = own)]
        async fn own_game() -> Result<JsValue, JsValue>;
        #[wasm_bindgen(js_name = downloadTown, catch)]
        fn download_town(text: &str) -> Result<(), JsValue>;
        #[wasm_bindgen(catch, js_name = pick)]
        async fn pick(largest: usize) -> Result<JsValue, JsValue>;
    }

    /// What the database holds.
    static FILES: Mutex<BTreeMap<String, Vec<u8>>> = Mutex::new(BTreeMap::new());

    fn files() -> std::sync::MutexGuard<'static, BTreeMap<String, Vec<u8>>> {
        FILES.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn told(problem: JsValue) -> String {
        match problem.dyn_ref::<js_sys::Error>() {
            Some(error) => String::from(error.message()),
            None => format!("{problem:?}"),
        }
    }

    /// Must end before the game begins.
    #[cfg_attr(not(feature = "web-start"), allow(dead_code))]
    pub async fn begin() -> Result<(), String> {
        let all = Array::from(&load().await.map_err(told)?).to_vec();
        let kept = all.chunks_exact(2).filter_map(|file| {
            let bytes = file[1].dyn_ref::<Uint8Array>()?.to_vec();
            Some((file[0].as_string()?, bytes))
        });
        files().extend(kept);
        Ok(())
    }

    /// The creator's own game that the page is for, if it is.
    #[cfg_attr(not(feature = "web-start"), allow(dead_code))]
    pub async fn own() -> Result<Option<Vec<u8>>, String> {
        let file = own_game().await.map_err(told)?;
        Ok(file.dyn_ref::<Uint8Array>().map(Uint8Array::to_vec))
    }

    /// Every page of a site shares one storage, and one site may have many games.
    fn key(name: &str) -> String {
        match crate::alone::id() {
            Some(id) => format!("{id}/{name}"),
            None => name.into(),
        }
    }

    /// The bytes of a file that the player chooses, unless they change their mind.
    pub fn download(text: &str) -> Result<(), String> {
        download_town(text).map_err(told)
    }

    pub async fn chosen() -> Result<Option<Vec<u8>>, String> {
        let file = pick(package::LARGEST).await.map_err(told)?;
        Ok(file.dyn_ref::<Uint8Array>().map(Uint8Array::to_vec))
    }

    /// Keeps all of them or none.
    pub async fn write_files(new: Vec<(String, Vec<u8>)>) -> Result<(), String> {
        let list = Array::new();
        for (name, bytes) in &new {
            list.push(&name.as_str().into());
            list.push(&Uint8Array::from(bytes.as_slice()));
        }
        keep(list).await.map_err(told)?;
        files().extend(new);
        Ok(())
    }

    pub fn read_bytes(name: &str) -> Option<Vec<u8>> {
        files().get(name).cloned()
    }

    /// Every `.json` file in this folder, always in the same order.
    pub fn texts(within: &str) -> Vec<String> {
        let folder = format!("{within}/");
        let files = files();
        let inside = |name: &str| name.starts_with(&folder) && name.ends_with(".json");
        let texts = files.iter().filter(|(name, _)| inside(name));
        texts
            .filter_map(|(_, bytes)| String::from_utf8(bytes.clone()).ok())
            .collect()
    }

    pub fn remove(name: &str) {
        if files().remove(name).is_none() {
            // Then it is a town.
            if let Some(Err(problem)) = storage().map(|s| s.remove_item(&key(name))) {
                error!("cannot remove {name}: {}", told(problem));
            }
            return;
        }
        let name = name.to_string();
        wasm_bindgen_futures::spawn_local(async move {
            if let Err(problem) = forget(name.clone()).await {
                error!("cannot remove {name}: {}", told(problem));
            }
        });
    }

    pub(crate) fn remove_save(name: &str) -> Result<(), String> {
        storage()
            .ok_or("Browser storage unavailable.")?
            .remove_item(&key(name))
            .map_err(told)
    }

    fn storage() -> Option<web_sys::Storage> {
        web_sys::window()?.local_storage().ok()?
    }

    pub fn read(name: &str) -> Option<String> {
        storage()?.get_item(&key(name)).ok()?
    }

    pub fn write(name: &str, text: &str) -> Result<(), String> {
        let storage = storage().ok_or("this browser keeps nothing")?;
        let full = |_| "this browser has no room left".to_string();
        storage.set_item(&key(name), text).map_err(full)
    }
}
